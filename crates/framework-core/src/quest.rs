//! One compiled, immutable program per pack. Only State is serialized.
mod expr;
mod run;
#[cfg(test)]
mod tests;
use expr::{Expr, Type};
use framework_api::quest::*;
pub(crate) use run::{Actor, Context, Output};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap as Map, BTreeSet as Set};
type Result<T> = std::result::Result<T, String>;

#[derive(Default, Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct State {
    pub version: String,
    pub clock: f64,
    seed: u64,
    bindings: Map<String, String>,
    #[serde(skip_serializing_if = "Set::is_empty")]
    npc_near: Set<String>,
    // Live samples are rebuilt from the remapped resources, never from saved FormIDs.
    #[serde(skip)]
    pub(crate) sampled_npcs: Set<String>,
    values: Map<String, Scalar>,
    objectives: Map<String, String>,
    journal: Vec<String>,
    pub notes: Map<String, (String, String)>,
    tasks: Map<String, f64>,
    joins: Map<String, Set<String>>,
}
#[derive(Debug)]
pub(crate) struct Program {
    q: Quest,
    code: Map<String, Expr>,
    handlers: Map<String, Vec<usize>>,
}
pub(crate) fn ident(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 48
        && !s.as_bytes()[0].is_ascii_digit()
        && s.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
        && !matches!(s, "true" | "false")
}
fn variable<'a>(q: &'a Quest, name: &str) -> Result<&'a Variable> {
    let mut parts = name.split('.').collect::<Vec<_>>();
    let key = parts.pop().unwrap();
    let var = q
        .variables
        .get(key)
        .ok_or_else(|| format!("unknown variable {name}"))?;
    let count = match var.scope {
        Scope::Global => 0,
        Scope::Actor => 1,
        Scope::Pair => 2,
    };
    if parts.len() != count || parts.iter().any(|r| !q.roles.contains_key(*r)) {
        return Err(format!("bad scope {name}"));
    }
    Ok(var)
}
fn field(q: &Quest, name: &str) -> Result<Type> {
    use Type::*;
    Ok(match name {
        "world.cell" | "world.location" | "world.hour" | "world.weekday" | "player.gold"
        | "player.speech" | "player.level" | "player.sneak" | "player.illusion" => Int,
        "world.hours" => Float,
        "world.combat" | "world.interior" => Bool,
        "world.weather" | "event.data" => Text,
        _ if name
            .strip_prefix("near.")
            .is_some_and(|r| q.roles.contains_key(r)) =>
        {
            Bool
        }
        _ if name.strip_prefix("busy.").is_some_and(ident) => Bool,
        _ if name
            .strip_prefix("objective.")
            .is_some_and(|id| q.objectives.contains_key(id)) =>
        {
            Text
        }
        _ => Type::of(&variable(q, name)?.initial),
    })
}
fn normalize(var: &Variable, v: Scalar) -> Result<Scalar> {
    if !Type::of(&var.initial).accepts(Type::of(&v)) {
        return Err("variable type mismatch".into());
    }
    let lo = var.min.unwrap_or(f64::MIN);
    let hi = var.max.unwrap_or(f64::MAX);
    if lo > hi {
        return Err("invalid bounds".into());
    }
    Ok(match v {
        Scalar::Int(x) if matches!(var.initial, Scalar::Int(_)) => {
            Scalar::Int(x.clamp(lo as i64, hi as i64))
        }
        Scalar::Int(x) => Scalar::Float((x as f64).clamp(lo, hi)),
        Scalar::Float(x) if x.is_finite() => Scalar::Float(x.clamp(lo, hi)),
        Scalar::Float(_) => return Err("non-finite value".into()),
        Scalar::Text(ref s) if s.len() > 512 => return Err("text exceeds 512 bytes".into()),
        _ => v,
    })
}
impl Program {
    pub fn add_condition(&mut self, source: &str) -> Result<()> {
        let (expr, ty) = Expr::parse(source, &|k| field(&self.q, k))?;
        if ty != Type::Bool {
            return Err(format!("expected boolean scene condition: {source}"));
        }
        self.code.insert(source.into(), expr);
        Ok(())
    }
    pub fn compile(
        mut q: Quest,
        text: &impl Fn(&str) -> bool,
        graph: &impl Fn(&str) -> bool,
    ) -> Result<Self> {
        if q.variables.len() > 256
            || q.roles.len() > 32
            || q.objectives.len() > 64
            || q.rules.len() > 256
            || q.panels.len() > 48
        {
            return Err("quest limits exceeded".into());
        }
        let mut code = Map::new();
        let mut handlers: Map<String, Vec<usize>> = Map::new();
        for (name, v) in &mut q.variables {
            match (&v.initial, v.kind.as_deref()) {
                (Scalar::Int(n), Some("float")) => v.initial = Scalar::Float(*n as f64),
                (_, None)
                | (Scalar::Int(_), Some("int"))
                | (Scalar::Float(_), Some("float"))
                | (Scalar::Bool(_), Some("bool"))
                | (Scalar::Text(_), Some("string")) => {}
                _ => return Err(format!("incorrect initial type: {name}")),
            }
            let ty = Type::of(&v.initial);
            if !ident(name)
                || v.min
                    .into_iter()
                    .chain(v.max)
                    .any(|x| !ty.numeric() || (ty == Type::Int && x.fract() != 0.))
                || normalize(v, v.initial.clone())? != v.initial
            {
                return Err(format!("invalid variable {name}"));
            }
        }
        let mut assigned = Set::new();
        for (name, r) in &mut q.roles {
            if !ident(name)
                || matches!(
                    name.as_str(),
                    "world" | "player" | "event" | "near" | "busy" | "objective"
                )
                || r.identity.as_ref().is_some_and(|s| {
                    !ident(s)
                        || !r.references.is_empty()
                        || r.filter.is_some()
                        || (r.radius.is_some() && r.npc.is_none())
                })
                || r.npc.as_ref().is_some_and(|id| {
                    !ident(id)
                        || !assigned.insert(id.clone())
                        || !r.references.is_empty()
                        || r.filter.is_some()
                })
                || r.references.len() > 64
                || r.references
                    .iter()
                    .any(|s| crate::profiles::ActorKey::parse(s).is_err())
                || r.radius.is_some_and(|v| !(1.0..=600.).contains(&v))
                || !matches!(
                    r.filter.as_deref(),
                    None | Some("female" | "male" | "follower" | "spouse" | "manual")
                )
            {
                return Err(format!("invalid role {name}"));
            }
            for id in &mut r.references {
                *id = crate::profiles::ActorKey::parse(id)
                    .map_err(|_| "invalid actor")?
                    .stable_id();
            }
        }
        for (id, label) in &q.objectives {
            if !ident(id) || !text(label) {
                return Err(format!("invalid objective {id}"));
            }
        }
        for (i, r) in q.rules.iter().enumerate() {
            let ok = match r.on.split_once('.') {
                None => matches!(
                    r.on.as_str(),
                    "start"
                        | "hour"
                        | "cell"
                        | "location"
                        | "weather"
                        | "combat"
                        | "sleep"
                        | "wait"
                        | "gold"
                ),
                Some(("enter" | "leave", key)) => q.roles.contains_key(key),
                Some(("change", key)) => q.variables.contains_key(key),
                Some(("action" | "signal" | "task" | "mod" | "note", key)) => ident(key),
                Some(("scene", key)) => key
                    .split_once('.')
                    .is_some_and(|(g, result)| graph(g) && !result.is_empty()),
                _ => false,
            };
            if !ok || r.effects.is_empty() || r.effects.len() > 32 {
                return Err(format!("invalid rule {i}: {}", r.on));
            }
            handlers.entry(r.on.clone()).or_default().push(i);
        }
        let mut compile = |s: &str, expected: Option<Type>| -> Result<Type> {
            let (expr, t) =
                Expr::parse(s, &|key| field(&q, key)).map_err(|e| format!("{s}: {e}"))?;
            if expected.is_some_and(|want| !want.accepts(t)) {
                return Err(format!("wrong expression type: {s}"));
            }
            code.insert(s.into(), expr);
            Ok(t)
        };
        for p in &q.panels {
            if !text(&p.label)
                || p.action.as_ref().is_some_and(|s| {
                    !handlers.contains_key(&format!("action.{s}")) || p.value.is_some()
                })
            {
                return Err(format!("invalid panel {}", p.label));
            }
            if let Some(s) = &p.visible {
                compile(s, Some(Type::Bool))?;
            }
            let ty = p.value.as_deref().map(|s| compile(s, None)).transpose()?;
            if p.max
                .is_some_and(|n| n <= 0. || !ty.is_some_and(Type::numeric))
            {
                return Err("invalid progress meter".into());
            }
        }
        let has = |prefix: &str, name: &str| handlers.contains_key(&format!("{prefix}.{name}"));
        for r in &q.rules {
            if let Some(s) = &r.guard {
                compile(s, Some(Type::Bool))?;
            }
            for e in &r.effects {
                use Effect::*;
                let valid = match e {
                    Place { id, title, body } => ident(id) && text(title) && text(body),
                    Remove(id) | DismissNpc(id) => ident(id),
                    Set { target, value } => {
                        let ty = Type::of(&variable(&q, target)?.initial);
                        compile(value, Some(ty))?;
                        true
                    }
                    Objective { id, status } => {
                        q.objectives.contains_key(id)
                            && matches!(status.as_str(), "active" | "done" | "failed" | "hidden")
                    }
                    Log(s) | Notify(s) => text(s),
                    Scene(s) => graph(s),
                    Emit(s) => has("signal", s),
                    Send(s) => ident(s),
                    Fork { task, hours } => has("task", task) && (0.0..=87600.).contains(hours),
                    Join { tasks, signal } => {
                        !tasks.is_empty()
                            && tasks.len() <= 16
                            && tasks.iter().all(|s| has("task", s))
                            && has("signal", signal)
                    }
                    Cancel(s) => has("task", s),
                };
                if !valid {
                    return Err(format!("{}: invalid effect {e:?}", r.on));
                }
            }
        }
        Ok(Self { q, code, handlers })
    }
}
