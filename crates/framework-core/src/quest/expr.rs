//! Bounded Pratt parser. Compile checks both arms; runtime short-circuits boolean operators.
use framework_api::quest::Scalar::{self, *};
type Result<T> = std::result::Result<T, String>;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Type {
    Int,
    Float,
    Bool,
    Text,
}
impl Type {
    pub fn of(v: &Scalar) -> Self {
        match v {
            Int(_) => Self::Int,
            Float(_) => Self::Float,
            Bool(_) => Self::Bool,
            Text(_) => Self::Text,
        }
    }
    pub fn numeric(self) -> bool {
        matches!(self, Self::Int | Self::Float)
    }
    pub fn accepts(self, t: Self) -> bool {
        self == t || self == Self::Float && t == Self::Int
    }
}
pub(super) fn num(v: &Scalar) -> Result<f64> {
    match v {
        Int(n) => Ok(*n as f64),
        Float(n) => Ok(*n),
        _ => Err("expected number".into()),
    }
}
fn finite(n: f64) -> Result<Scalar> {
    n.is_finite()
        .then_some(Float(n))
        .ok_or("non-finite result".into())
}
#[derive(Debug)]
pub(super) enum Expr {
    Literal(Scalar),
    Read(String),
    Op(String, Vec<Expr>),
}
impl Expr {
    pub fn parse(source: &str, lookup: &impl Fn(&str) -> Result<Type>) -> Result<(Self, Type)> {
        let mut p = Parser {
            input: source.trim(),
            budget: 96,
        };
        if source.len() > 512 {
            return Err("expression exceeds 512 bytes".into());
        }
        let ast = p.parse(1, 0)?;
        if !p.input.is_empty() {
            return Err(format!("unexpected token {}", p.input));
        }
        let ty = ast.check(lookup)?;
        Ok((ast, ty))
    }
    fn check(&self, lookup: &impl Fn(&str) -> Result<Type>) -> Result<Type> {
        use Type as T;
        match self {
            Self::Literal(v) => Ok(Type::of(v)),
            Self::Read(s) => lookup(s),
            Self::Op(op, args) => {
                let ts = args
                    .iter()
                    .map(|a| a.check(lookup))
                    .collect::<Result<Vec<_>>>()?;
                let numeric = ts.iter().all(|t| t.numeric());
                let common = if ts.contains(&T::Float) {
                    T::Float
                } else {
                    T::Int
                };
                match (op.as_str(), ts.as_slice()) {
                    ("!", [T::Bool]) | ("&&" | "||", [T::Bool, T::Bool]) => Ok(T::Bool),
                    ("==" | "!=", [a, b]) if a == b || numeric => Ok(T::Bool),
                    ("<" | ">" | "<=" | ">=", [_, _]) if numeric => Ok(T::Bool),
                    ("neg" | "abs", [_])
                    | ("+" | "-" | "*" | "%" | "min" | "max", [_, _])
                    | ("clamp", [_, _, _])
                        if numeric =>
                    {
                        Ok(common)
                    }
                    ("/" | "random", [_, _]) if numeric => Ok(T::Float),
                    ("round" | "floor", [_]) if numeric => Ok(T::Int),
                    _ => Err(format!("invalid operator or argument types: {op} {ts:?}")),
                }
            }
        }
    }
    pub fn eval(&self, get: &impl Fn(&str) -> Result<Scalar>, seed: &mut u64) -> Result<Scalar> {
        let (op, args) = match self {
            Self::Literal(v) => return Ok(v.clone()),
            Self::Read(s) => return get(s),
            Self::Op(op, args) => (op.as_str(), args),
        };
        let a = args[0].eval(get, seed)?;
        match (op, &a) {
            ("!", Bool(b)) => return Ok(Bool(!b)),
            ("&&", Bool(false)) | ("||", Bool(true)) => return Ok(a),
            ("&&" | "||", Bool(_)) => return args[1].eval(get, seed),
            _ => {}
        }
        let mut values = vec![a];
        for arg in &args[1..] {
            values.push(arg.eval(get, seed)?);
        }
        let vs = values.as_slice();
        if let [Int(a), Int(b)] = vs {
            let n = match op {
                "+" => a.checked_add(*b),
                "-" => a.checked_sub(*b),
                "*" => a.checked_mul(*b),
                "%" => a.checked_rem(*b),
                "min" => Some(*a.min(b)),
                "max" => Some(*a.max(b)),
                "<" => return Ok(Bool(a < b)),
                ">" => return Ok(Bool(a > b)),
                ">=" => return Ok(Bool(a >= b)),
                "<=" => return Ok(Bool(a <= b)),
                _ => Some(0),
            };
            if matches!(op, "+" | "-" | "*" | "%" | "min" | "max") {
                return n.map(Int).ok_or("integer overflow or zero divisor".into());
            }
        }
        if let [Int(a)] = vs {
            return match op {
                "neg" => a.checked_neg(),
                "abs" => a.checked_abs(),
                _ => Some(*a),
            }
            .map(Int)
            .ok_or("integer overflow".into());
        }
        if let [Int(x), Int(lo), Int(hi)] = vs {
            if lo > hi {
                return Err("inverted clamp range".into());
            }
            return Ok(Int((*x).clamp(*lo, *hi)));
        }
        if matches!(op, "==" | "!=") {
            let same = if Type::of(&vs[0]) == Type::of(&vs[1]) {
                vs[0] == vs[1]
            } else {
                num(&vs[0])? == num(&vs[1])?
            };
            return Ok(Bool(same == (op == "==")));
        }
        let x = num(&vs[0])?;
        let y = vs.get(1).map(num).transpose()?.unwrap_or_default();
        finite(match op {
            "neg" => -x,
            "abs" => x.abs(),
            "+" => x + y,
            "-" => x - y,
            "*" => x * y,
            "/" => x / y,
            "%" => x % y,
            "min" => x.min(y),
            "max" => x.max(y),
            "clamp" => {
                let hi = num(&vs[2])?;
                if y > hi {
                    return Err("inverted clamp range".into());
                }
                x.clamp(y, hi)
            }
            "<" => return Ok(Bool(x < y)),
            ">" => return Ok(Bool(x > y)),
            "<=" => return Ok(Bool(x <= y)),
            ">=" => return Ok(Bool(x >= y)),
            "round" | "floor" => {
                let n = if op == "round" { x.round() } else { x.floor() };
                if !(i64::MIN as f64..-(i64::MIN as f64)).contains(&n) {
                    return Err("integer overflow".into());
                }
                return Ok(Int(n as i64));
            }
            "random" => {
                if x > y {
                    return Err("inverted random range".into());
                }
                *seed = seed
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(1442695040888963407);
                x + (y - x) * ((*seed >> 11) as f64 / 9007199254740992.)
            }
            _ => return Err("invalid expression".into()),
        })
    }
}
struct Parser<'a> {
    input: &'a str,
    budget: usize,
}
impl Parser<'_> {
    fn take(&mut self, s: &str) -> bool {
        if let Some(rest) = self.input.strip_prefix(s) {
            self.input = rest.trim_start();
            true
        } else {
            false
        }
    }
    fn parse(&mut self, min: u8, depth: u8) -> Result<Expr> {
        if self.budget == 0 || depth >= 24 {
            return Err("expression too complex".into());
        }
        self.budget -= 1;
        let mut left = if self.take("(") {
            let a = self.parse(1, depth + 1)?;
            if !self.take(")") {
                return Err("missing )".into());
            }
            a
        } else if self.take("!") {
            Expr::Op("!".into(), vec![self.parse(7, depth + 1)?])
        } else if self.take("-") {
            Expr::Op("neg".into(), vec![self.parse(7, depth + 1)?])
        } else if self.input.starts_with('"') {
            let mut it = serde_json::Deserializer::from_str(self.input).into_iter::<String>();
            let text = it
                .next()
                .transpose()
                .map_err(|e| e.to_string())?
                .ok_or("missing string")?;
            self.input = self.input[it.byte_offset()..].trim_start();
            Expr::Literal(Text(text))
        } else {
            let n = self
                .input
                .bytes()
                .take_while(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'.'))
                .count();
            let token = &self.input[..n];
            self.input = self.input[n..].trim_start();
            match token {
                "" => return Err("missing operand".into()),
                "true" | "false" => Expr::Literal(Bool(token == "true")),
                s if s.as_bytes()[0].is_ascii_digit() => Expr::Literal(if s.contains('.') {
                    finite(s.parse().map_err(|_| "invalid float")?)?
                } else {
                    Int(s.parse().map_err(|_| "invalid integer")?)
                }),
                s if self.take("(") => {
                    let mut args = vec![self.parse(1, depth + 1)?];
                    while self.take(",") {
                        args.push(self.parse(1, depth + 1)?)
                    }
                    if !self.take(")") {
                        return Err("missing )".into());
                    }
                    Expr::Op(s.into(), args)
                }
                s => Expr::Read(s.into()),
            }
        };
        while let Some((op, p)) = [
            ("||", 1),
            ("&&", 2),
            ("==", 3),
            ("!=", 3),
            (">=", 4),
            ("<=", 4),
            (">", 4),
            ("<", 4),
            ("+", 5),
            ("-", 5),
            ("*", 6),
            ("/", 6),
            ("%", 6),
        ]
        .into_iter()
        .find(|(op, p)| *p >= min && self.input.starts_with(op))
        {
            self.take(op);
            left = Expr::Op(op.into(), vec![left, self.parse(p + 1, depth + 1)?]);
        }
        Ok(left)
    }
}
#[test]
fn typed_operations_are_bounded() {
    let run = |s| {
        Expr::parse(s, &|_| Err("unknown".into()))
            .and_then(|(e, _)| e.eval(&|_| unreachable!(), &mut 1))
    };
    assert_eq!(run("clamp(3 + 4 * 5, 0, 20)"), Ok(Int(20)));
    assert_eq!(run("false && 1 / 0 > 1 || !false"), Ok(Bool(true)));
    assert_eq!(run("\"证据\" == \"证据\""), Ok(Bool(true)));
    for s in [
        "1/0",
        "true + 2",
        "9223372036854775807+1",
        "foo(3)",
        "x",
        "clamp(0,3,2)",
        "1 1",
        &"!".repeat(30),
    ] {
        assert!(run(s).is_err(), "{s}")
    }
}
