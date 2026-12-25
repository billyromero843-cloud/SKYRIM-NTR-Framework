use super::*;

pub(super) const MANIFEST: &str = "manifest.json";
pub(super) fn escape(s: &str) -> String {
    s.replace('~', "~0").replace('/', "~1")
}

// Walk only after serde_json has accepted the complete document. Keeping the
// original order here avoids searching for repeated names or reformatting JSON.
#[derive(Default)]
struct Index {
    offsets: BTreeMap<String, usize>,
    lines: Vec<usize>,
    duplicates: Vec<(String, usize)>,
}
impl Index {
    fn token(bytes: &[u8], at: &mut usize) {
        while bytes
            .get(*at)
            .is_some_and(|b| b.is_ascii_whitespace() || matches!(b, b',' | b':'))
        {
            *at += 1;
        }
    }
    fn walk(&mut self, bytes: &[u8], at: &mut usize, ptr: String) -> Option<()> {
        Self::token(bytes, at);
        if self.offsets.insert(ptr.clone(), *at).is_some() {
            self.duplicates.push((ptr.clone(), *at));
        }
        let start = *bytes.get(*at)?;
        if !matches!(start, b'{' | b'[') {
            let mut stream = serde_json::Deserializer::from_slice(&bytes[*at..])
                .into_iter::<serde::de::IgnoredAny>();
            stream.next()?.ok()?;
            *at += stream.byte_offset();
            return Some(());
        }
        *at += 1;
        for i in 0usize.. {
            Self::token(bytes, at);
            if matches!(bytes.get(*at)?, b'}' | b']') {
                *at += 1;
                break;
            }
            let key = if start == b'{' {
                let mut stream =
                    serde_json::Deserializer::from_slice(&bytes[*at..]).into_iter::<String>();
                let k = stream.next()?.ok()?;
                *at += stream.byte_offset();
                escape(&k)
            } else {
                i.to_string()
            };
            self.walk(bytes, at, format!("{ptr}/{key}"))?;
        }
        Some(())
    }
    fn position(&self, offset: usize) -> (usize, usize) {
        let line = self.lines.partition_point(|&start| start <= offset);
        (line, offset - self.lines[line - 1] + 1)
    }
}

pub(super) struct Doc {
    pub file: String,
    pub value: Value,
    index: Index,
}
impl Doc {
    pub fn load(root: &Path, name: &str, issues: &mut Issues) -> Option<Self> {
        let file = root.join(name).display().to_string();
        let file = file.strip_prefix(r"\\?\").unwrap_or(&file).to_string();
        let raw = match read_resource(root, name) {
            Ok(raw) => raw,
            Err(e) => {
                issues.push(Diagnostic::new(file,"", (1,1),"file",e.to_string(),
                    "补齐文件或修正清单路径；使用包内 UTF-8 JSON / Check path, encoding and 1 MiB limit."));
                return None;
            }
        };
        let value = match serde_json::from_str(&raw) {
            Ok(v) => v,
            Err(e) => {
                issues.push(Diagnostic::new(file,"",(e.line().max(1),e.column().max(1)),"json",e.to_string(),
                    "检查此处及上一行的引号、逗号和括号 / Check quotes, commas and brackets here and on the preceding line."));
                return None;
            }
        };
        let mut index = Index::default();
        index.lines.push(0);
        index
            .lines
            .extend(raw.match_indices('\n').map(|(i, _)| i + 1));
        index.walk(raw.as_bytes(), &mut 0, String::new());
        for (ptr, at) in &index.duplicates {
            issues.push(Diagnostic::new(
                file.clone(),
                ptr,
                index.position(*at),
                "duplicate-key",
                "重复 JSON 键 / Duplicate key".into(),
                "合并或改名，避免覆盖 / Merge or rename this field.",
            ));
        }
        Some(Self { file, value, index })
    }
    pub fn issue(
        &self,
        ptr: &str,
        code: &'static str,
        msg: impl Into<String>,
        hint: &'static str,
    ) -> Diagnostic {
        let mut anchor = ptr;
        while !anchor.is_empty() && !self.index.offsets.contains_key(anchor) {
            anchor = anchor.rsplit_once('/').map_or("", |v| v.0);
        }
        let at = self.index.offsets.get(anchor).copied().unwrap_or(0);
        Diagnostic::new(
            self.file.clone(),
            ptr,
            self.index.position(at),
            code,
            msg.into(),
            hint,
        )
    }
    pub fn typed<T: serde::de::DeserializeOwned>(
        &self,
        ptr: &str,
        value: &Value,
        issues: &mut Issues,
    ) -> Option<T> {
        match serde_json::from_value(value.clone()) {
            Ok(v) => Some(v),
            Err(e) => {
                let message = e.to_string();
                let field = message
                    .split('`')
                    .nth(1)
                    .filter(|k| value.get(*k).is_some());
                let path = field.map_or_else(|| ptr.into(), |k| format!("{ptr}/{}", escape(k)));
                issues.push(self.issue(&path,"schema",message,"按 API 字段表检查必填项、类型和枚举 / Check required fields, types and enum names."));
                None
            }
        }
    }
}
