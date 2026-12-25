//! Offline author diagnostics. The game loader still decides registration.
mod graphs;
mod quests;
mod source;
#[cfg(test)]
mod tests;
use super::*;
use framework_api::content::Definition;
use serde_json::Value;
use source::{Doc, MANIFEST, escape};
type Issues = Vec<Diagnostic>;

#[derive(Debug, serde::Serialize, PartialEq, Eq)]
pub struct Diagnostic {
    pub file: String,
    pub line: usize,
    pub column: usize,
    pub pointer: String,
    pub severity: &'static str,
    pub code: &'static str,
    pub message: String,
    pub hint: &'static str,
}
impl Diagnostic {
    fn new(
        file: String,
        ptr: &str,
        pos: (usize, usize),
        code: &'static str,
        message: String,
        hint: &'static str,
    ) -> Self {
        Self {
            file,
            line: pos.0,
            column: pos.1,
            pointer: ptr.into(),
            code,
            message,
            hint,
            severity: "error",
        }
    }
    fn warning(mut self) -> Self {
        self.severity = "warning";
        self
    }
}
impl std::fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{}:{}:{} [{}:{}] {} {} — {}",
            self.file,
            self.line,
            self.column,
            self.severity,
            self.code,
            self.pointer,
            self.message,
            self.hint
        )
    }
}
fn array(v: &Value) -> impl Iterator<Item = (usize, &Value)> {
    v.as_array().into_iter().flatten().enumerate()
}
fn fields(v: &Value) -> impl Iterator<Item = (&String, &Value)> {
    v.as_object().into_iter().flatten()
}
fn string(v: &Value) -> &str {
    v.as_str().unwrap_or("")
}

struct Pack<'a> {
    manifest: &'a Doc,
    id: &'a str,
    catalogs: BTreeMap<&'a str, &'a Value>,
    graphs: BTreeMap<&'a str, &'a Doc>,
    defs: BTreeMap<&'a str, (&'a Doc, String, &'a Value)>,
    resources: BTreeMap<&'a str, &'a str>,
    quest_npcs: BTreeSet<&'a str>,
    scene_npcs: BTreeSet<&'a str>,
}
impl Pack<'_> {
    fn text(&self, doc: &Doc, path: &str, key: &str, issues: &mut Issues) {
        for (lang, dict) in &self.catalogs {
            if dict.get(key).and_then(Value::as_str).is_none() {
                let d=doc.issue(path,"text",format!("{lang}: 缺少文本 / Missing text `{key}`"),
                    "在对应语言表补键或修正引用 / Add the key to the locale table or fix the reference.");
                issues.push(if **lang == self.manifest.value["defaultLocale"] {
                    d
                } else {
                    d.warning()
                });
            }
        }
    }
    fn text_refs(&self, doc: &Doc, ptr: &str, v: &Value, issues: &mut Issues) {
        if !v.is_object() && !v.is_array() {
            return;
        }
        if let (Some(owner), Some(key)) = (v["owner"].as_str(), v["key"].as_str()) {
            if owner == self.id {
                self.text(doc, &format!("{ptr}/key"), key, issues);
            } else if matches!(ptr, "/title" | "/description")
                || !array(&self.manifest.value["dependencies"]).any(|(_, d)| d["id"] == owner)
            {
                issues.push(doc.issue(&format!("{ptr}/owner"),"owner",format!("未声明文本来源 / Invalid text owner {owner}"),
                    "核对 owner 与包 ID，外部引用需声明依赖 / Check the pack ID or declare the external dependency."));
            }
        }
        for (k, x) in fields(v) {
            self.text_refs(doc, &format!("{ptr}/{}", escape(k)), x, issues)
        }
        for (i, x) in array(v) {
            self.text_refs(doc, &format!("{ptr}/{i}"), x, issues)
        }
    }
    fn story(&self, issues: &mut Issues) {
        let doc = self.manifest;
        let story = &doc.value["story"];
        let is_event = |id: &str| {
            self.defs.get(id).is_some_and(|(_, _, d)| {
                matches!(string(&d["type"]), "eventPrototype" | "scriptedEvent")
            })
        };
        for k in ["progress", "endings"] {
            for (i, v) in array(&story[k]) {
                if !is_event(string(v)) {
                    issues.push(doc.issue(&format!("/story/{k}/{i}"),"event",format!("未定义事件 / Unknown event {v}"),
                        "引用已声明的事件 ID，结局分支名不能代替事件 / Use an event ID from definitions, not a result name."));
                }
            }
        }
        for (id, rule) in fields(&story["rules"]) {
            let p = format!("/story/rules/{}", escape(id));
            if !is_event(id) {
                issues.push(doc.issue(
                    &p,
                    "rule",
                    format!("无对应事件 / No event for {id}"),
                    "在 definitions 中声明事件 / Declare this event or change the rule ID.",
                ));
            }
            for k in ["action", "interaction"] {
                if let Some(label) = rule[k].as_str() {
                    self.text(doc, &format!("{p}/{k}"), label, issues);
                }
            }
            let mut wrong_shape = false;
            for (k, outcome) in fields(&rule["outcomes"]) {
                let ptr = format!("{p}/outcomes/{}", escape(k));
                if !outcome.is_array() {
                    wrong_shape = true;
                    issues.push(doc.issue(&ptr,"outcome-type",format!("{id}.{k}: 需要修改数组 / Expected an array of changes"),
                        "修改写为 [{\"key\":\"包ID:记录\",\"value\":\"值\"}]；retryHours 仅放事件定义 / Put retryHours only in the event definition and omit this retry path here."));
                } else if let Some((_, _, def)) = self.defs.get(id.as_str())
                    && (def["outcomes"].get(k).is_none()
                        || !def["outcomes"][k]["retryHours"].is_null())
                {
                    issues.push(doc.issue(
                        &ptr,
                        "outcome",
                        format!("无有效结果 / Invalid result {k}"),
                        "只对已定义且非重试的结果写入状态 / Use a declared non-retry result.",
                    ));
                }
            }
            if !wrong_shape {
                doc.typed::<framework_api::story::Rule>(&p, rule, issues);
            }
        }
        for (id, r) in fields(&story["records"]) {
            let ptr = format!("/story/records/{}", escape(id));
            doc.typed::<framework_api::story::Record>(&ptr, r, issues);
            for (k, t) in fields(&r["labels"]) {
                self.text(
                    doc,
                    &format!("{ptr}/labels/{}", escape(k)),
                    string(t),
                    issues,
                )
            }
        }
        for (id, (file, ptr, d)) in &self.defs {
            if matches!(string(&d["type"]), "eventPrototype" | "scriptedEvent") {
                for (field, kind) in [
                    ("eligibility", "eligibility"),
                    ("sourceEvent", "eventPrototype"),
                    ("initialPersonality", "personality"),
                    ("rival/template", "rivalTemplate"),
                    ("presentation/textPool", "textPool"),
                ] {
                    if let Some(key) = d.pointer(&format!("/{field}")).and_then(Value::as_str)
                        && id_owner(key) == Some(self.id)
                        && !self
                            .defs
                            .get(key)
                            .is_some_and(|(_, _, v)| v["type"] == kind)
                    {
                        issues.push(file.issue(&format!("{ptr}/{field}"),"definition",format!("缺少定义 / Missing {kind}: {key}"),
                            "核对定义类型与 ID，确认文件列在 definitions 中 / Check the definition type, ID and manifest file list."));
                    }
                }
            }
            if d["type"] != "scriptedEvent" {
                continue;
            }
            if d["when"] == "player" && !story["rules"][*id]["action"].is_string() {
                issues.push(file.issue(&format!("{ptr}/when"),"action",format!("缺少主动交互 / Missing action for {id}"),
                    "在 story.rules 中为该事件添加 action 文本键 / Add an action text key to this event's story rule."));
            }
            if !self.graphs.contains_key(string(&d["graph"])) {
                issues.push(file.issue(&format!("{ptr}/graph"),"graph",format!("找不到场景 / Unknown graph {}",d["graph"]),
                    "在清单 graphs 中登记文件，并引用其完整 ID / Register the graph file and use its full ID."));
            }
            if !matches!(string(&d["when"]), "subject_nearby" | "player")
                || (d["when"] == "player" && !d["sourceEvent"].is_null())
            {
                issues.push(file.issue(&format!("{ptr}/when"),"when",format!("触发方式错误 / Invalid trigger for {id}"),
                    "独立事件可用 player；关联事件用 subject_nearby / Use player for a standalone action or subject_nearby for a linked event."));
            }
            for (k, o) in fields(&d["outcomes"]) {
                if !o["retryHours"].is_null()
                    && (o["retryHours"].as_f64().is_none_or(|h| h <= 0.)
                        || [
                            "decision",
                            "knowledge",
                            "intervention",
                            "recovery",
                            "mode",
                            "stage",
                        ]
                        .iter()
                        .any(|x| !o[*x].is_null())
                        || fields(&o["needDelta"]).next().is_some())
                {
                    issues.push(file.issue(&format!("{ptr}/outcomes/{}/retryHours",escape(k)),"retry",format!("无效重试 / Invalid retry {k}"),
                        "重试时长必须为正且不可同时结算 / Use a positive delay without settlement effects."));
                }
            }
        }
    }
    fn bindings(&self, issues: &mut Issues) {
        let doc = self.manifest;
        let mut seen = BTreeSet::new();
        for (i, v) in array(&doc.value["hooks"]) {
            let ptr = format!("/hooks/{i}");
            if let Some(h) = doc.typed::<framework_api::pack::HookBinding>(&ptr, v, issues) {
                if id_owner(&h.id) != Some(self.id) || !seen.insert(h.id.clone()) {
                    issues.push(doc.issue(
                        &format!("{ptr}/id"),
                        "hook-id",
                        h.id,
                        "使用本包内唯一 ID / Use a unique local hook ID.",
                    ));
                }
                if !matches!(
                    h.hook.as_str(),
                    "core:actor.entered" | "core:response.committed" | "core:stage.changed"
                ) || (h.mode == HookMode::Replace && h.hook != "core:actor.entered")
                {
                    issues.push(doc.issue(&format!("{ptr}/hook"),"hook",h.hook,"检查 hook 名称和模式，只有 core:actor.entered 支持 replace / Check hook name; only core:actor.entered supports replace."));
                }
                if !self.graphs.contains_key(h.graph.as_str()) {
                    issues.push(doc.issue(
                        &format!("{ptr}/graph"),
                        "hook-graph",
                        h.graph,
                        "引用包内场景 / Use a local graph ID.",
                    ));
                }
            }
        }
        let mut triggers = BTreeSet::new();
        for (i, v) in array(&doc.value["triggers"]) {
            let ptr = format!("/triggers/{i}");
            if let Some(t) = doc.typed::<framework_api::pack::GraphTrigger>(&ptr, v, issues)
                && (!matches!(
                    t.on.as_str(),
                    "core:actor.cell_changed" | "core:actor.location_changed"
                ) || !self.graphs.contains_key(t.graph.as_str())
                    || !triggers.insert((t.on.clone(), t.graph.clone())))
            {
                issues.push(doc.issue(&ptr,"trigger",format!("{} → {}",t.on,t.graph),
                    "使用唯一的区域或地点变化触发器和本包场景 / Use a unique core:actor.cell_changed or core:actor.location_changed with a local graph."));
            }
        }
    }
}

fn inspect(root: &Path, installed: &BTreeMap<String, Version>, issues: &mut Issues) {
    let Some(doc) = Doc::load(root, MANIFEST, issues) else {
        return;
    };
    let m = &doc.value;
    let id = string(&m["id"]);
    if validate_id(id).is_err() || root.file_name().and_then(|s| s.to_str()) != Some(id) {
        issues.push(doc.issue(
            "/id",
            "id",
            format!("包名或目录不匹配 / Invalid pack ID or directory `{id}`"),
            "使用与目录同名的小写包 ID / Match the folder name and use lowercase components.",
        ));
    }
    if Version::parse(string(&m["version"])).is_err() {
        issues.push(doc.issue(
            "/version",
            "version",
            "版本号错误 / Invalid version",
            "使用语义化版本 / Use SemVer, e.g. 1.0.0.",
        ));
    }
    if !matches!(m["schemaVersion"].as_u64(), Some(1 | 2)) {
        issues.push(doc.issue(
            "/schemaVersion",
            "schema",
            "不支持的格式 / Unsupported schema",
            "使用 1 或 2 / Use 1 or 2.",
        ));
    }
    if parse_requirement(string(&m["frameworkApi"])).is_err() {
        issues.push(doc.issue(
            "/frameworkApi",
            "api",
            "API 版本格式错误 / Invalid version range",
            "填写兼容版本 / Use a range such as ^0.5.0.",
        ));
    }
    let mut deps = BTreeSet::new();
    for (i, d) in array(&m["dependencies"]) {
        let key = string(&d["id"]);
        if key == id
            || !deps.insert(key)
            || !installed.get(key).is_some_and(|v| {
                parse_requirement(string(&d["version"])).is_ok_and(|r| r.matches(v))
            })
        {
            issues.push(doc.issue(&format!("/dependencies/{i}"),"dependency",format!("依赖不可用或重复 / Unavailable or duplicate dependency {key} {}",d["version"]),
                "将依赖包置于同一父目录并检查版本，避免自引用 / Check the parent directory with compatible sibling packs; avoid self references."));
        }
    }
    for k in [
        "graphs",
        "resources",
        "definitions",
        "chapters",
        "dependencies",
        "hooks",
        "triggers",
    ] {
        if m.get(k).is_some_and(|v| !v.is_array()) {
            issues.push(doc.issue(
                &format!("/{k}"),
                "schema",
                format!("{k}: 需要数组 / Expected array"),
                "请用 JSON 数组 / Use a JSON array [].",
            ));
        }
    }
    for (key, _) in fields(m) {
        if m["schemaVersion"] == 2 && !manifest_field(key) {
            issues.push(doc.issue(
                &format!("/{}", escape(key)),
                "manifest",
                format!("未知字段 / Unknown field {key}"),
                "检查清单字段名与大小写 / Check spelling and case against the manifest reference.",
            ));
        }
    }
    if let Err(e @ PackageError::IncompatibleApi(_)) = parse_manifest(&m.to_string()) {
        issues.push(doc.issue("/frameworkApi","manifest",e.to_string(),"检查版本；quest、texts 和 chapters 需要格式 2 和 API ^0.5.0 / Check the required schema/API."));
    }
    let mut files = Vec::new();
    let mut seen = BTreeSet::new();
    let mut read = |kind: &str, ptr: String, path: &Value| {
        let name = string(path);
        if !portable_path(name)
            || (m["schemaVersion"] == 2 && !seen.insert(name.to_ascii_lowercase()))
        {
            issues.push(doc.issue(
                &ptr,
                "path",
                format!("重复或不安全的路径 / Duplicate or unsafe path {path}"),
                "使用唯一的包内相对路径 / Use a unique package-relative path with forward slashes.",
            ));
        } else if !root.join(name).is_file() {
            issues.push(doc.issue(&ptr,"missing-file",format!("缺少文件 / Missing file {name}"),
                "补齐文件、修正拼写或移除失效声明 / Supply the file, correct the spelling or remove the stale entry."));
        } else if let Some(file) = Doc::load(root, name, issues) {
            files.push((kind.to_string(), file));
        }
    };
    for kind in ["graphs", "resources", "definitions", "chapters"] {
        for (i, v) in array(&m[kind]) {
            read(kind, format!("/{kind}/{i}"), v)
        }
    }
    for (tag, v) in fields(&m["locales"]) {
        read(
            &format!("locale:{tag}"),
            format!("/locales/{}", escape(tag)),
            v,
        )
    }
    let mut pack = Pack {
        manifest: &doc,
        id,
        catalogs: BTreeMap::new(),
        graphs: BTreeMap::new(),
        defs: BTreeMap::new(),
        resources: BTreeMap::new(),
        quest_npcs: BTreeSet::new(),
        scene_npcs: BTreeSet::new(),
    };
    for (tag, dict) in fields(&m["texts"]) {
        pack.catalogs.insert(tag, dict);
        if m["locales"].get(tag).is_some() {
            issues.push(doc.issue(
                &format!("/texts/{}", escape(tag)),
                "locale",
                format!("语言重复 / Duplicate locale {tag}"),
                "每种语言只声明一次 / Use either texts or locales for this language.",
            ));
        }
    }
    let mut declarations = BTreeMap::new();
    let mut declare = |file: &Doc, ptr: &str, key: &str, kind: &str, issues: &mut Issues| {
        if id_owner(key) != Some(id) {
            issues.push(file.issue(
                ptr,
                "namespace",
                format!("标识符错误 / Invalid ID `{key}`"),
                "使用 包ID:局部名 / Use pack.id:localName.",
            ));
        } else if let Some((prior, prev)) =
            declarations.insert(key.to_owned(), (kind.to_string(), file.file.clone()))
            && (prior == kind || kind == "definitions")
        {
            issues.push(file.issue(ptr,"duplicate-id",format!("ID 重复 / Duplicate `{key}`: {prev}"),
                "事件、资源和场景用不同 ID，并同步更新引用 / Rename the graph (e.g. add Scene) and update graph references."));
        }
    };
    for (kind, file) in &files {
        let v = &file.value;
        if let Some(tag) = kind.strip_prefix("locale:") {
            if v["meta"]["locale"] != tag || v["meta"]["schemaVersion"] != 1 {
                issues.push(file.issue("/meta","locale",format!("语言元数据错误 / Invalid locale {tag}"),"meta.locale 与清单一致，schemaVersion 为 1 / Match the locale tag and set schemaVersion to 1."));
            }
            pack.catalogs.insert(tag, &v["strings"]);
            if !v["strings"].is_object() {
                issues.push(file.issue(
                    "/strings",
                    "schema",
                    "缺少文本表 / Missing strings table",
                    "提供 strings 键值对象 / Provide a strings object.",
                ));
            }
            for (k, s) in fields(&v["strings"]) {
                if !s.is_string() {
                    issues.push(file.issue(
                        &format!("/strings/{}", escape(k)),
                        "schema",
                        "文本类型错误 / Expected text",
                        "将文本写成字符串 / Supply a JSON string.",
                    ));
                }
            }
        } else if kind == "graphs" {
            let key = string(&v["id"]);
            declare(file, "/id", key, kind, issues);
            pack.graphs.insert(key, file);
        } else if kind != "chapters" && !(kind == "definitions" && m["schemaVersion"] == 1) {
            let resource = kind == "resources";
            let schema = if resource { 1 } else { 2 };
            if v["schemaVersion"] != schema {
                issues.push(file.issue(
                    "/schemaVersion",
                    "schema",
                    format!("需要 / Expected schemaVersion {schema}"),
                    "事件定义格式为 2，资源为 1 / Use 2 for content and 1 for resources.",
                ));
            }
            for (i, d) in array(&v["definitions"]) {
                let p = format!("/definitions/{i}");
                let key = string(&d["id"]);
                declare(file, &format!("{p}/id"), key, kind, issues);
                if resource {
                    if let Some(def) = file.typed::<ResourceDefinition>(&p, d, issues)
                        && let Err(e) = crate::resources::validate_definition(id, &def)
                    {
                        issues.push(file.issue(
                            &p,
                            "resource",
                            e,
                            "检查模板、寿命和引用 / Check template, lifetime and references.",
                        ));
                    }
                    pack.resources.insert(key, string(&d["type"]));
                    if d["type"] == "npc"
                        && d["lifetime"] == "scene"
                        && let Some((owner, local)) = key.split_once(':')
                        && owner == id
                    {
                        pack.scene_npcs.insert(local);
                    }
                    if d["type"] == "npc"
                        && d["lifetime"] == "persistent"
                        && d["recreateIfMissing"] != true
                        && let Some((owner, local)) = key.split_once(':')
                        && owner == id
                    {
                        pack.quest_npcs.insert(local);
                    }
                } else {
                    if d.get("importance").is_some()
                        && !matches!(
                            string(&d["importance"]),
                            "minor" | "significant" | "milestone"
                        )
                    {
                        issues.push(file.issue(
                            &format!("{p}/importance"),
                            "importance",
                            format!("不支持 / Unsupported importance {}", d["importance"]),
                            "可选值 / Use minor, significant or milestone.",
                        ));
                    } else {
                        file.typed::<Definition>(&p, d, issues);
                    }
                    pack.defs.insert(key, (file, p, d));
                }
            }
        }
    }
    if !pack.catalogs.contains_key(string(&m["defaultLocale"])) {
        issues.push(doc.issue(
            "/defaultLocale",
            "locale",
            "缺少默认语言 / Missing default locale",
            "在 locales 或 texts 声明默认语言 / Declare the default locale in locales or texts.",
        ));
    }
    pack.text_refs(&doc, "", m, issues);
    for (kind, file) in &files {
        if !kind.starts_with("locale:") {
            pack.text_refs(file, "", &file.value, issues)
        }
    }
    pack.story(issues);
    pack.bindings(issues);
    pack.quests(&files, issues);
    pack.graphs(issues);
}

/// Keep legacy registration errors available even for checks not yet covered by
/// a field-specific diagnostic. A loader message must never be lost on success.
pub fn check(path: &Path, loader_errors: &[String]) -> Issues {
    let mut issues = vec![];
    let paths = if path.join(MANIFEST).is_file() {
        vec![path.to_owned()]
    } else {
        fs::read_dir(path)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_dir())
            .collect()
    };
    let installed = paths
        .iter()
        .filter_map(|path| {
            let m = load_manifest(path).ok()?;
            Some((m.id, Version::parse(&m.version).ok()?))
        })
        .collect();
    for dir in paths {
        if let Ok(root) = dir.canonicalize() {
            let begin = issues.len();
            inspect(&root, &installed, &mut issues);
            if issues[begin..].iter().any(|v| v.severity == "error") {
                continue;
            }
            let id = root.file_name().unwrap_or_default().to_string_lossy();
            let prefix = format!("{}: ", dir.display());
            for err in loader_errors
                .iter()
                .filter(|e| e.starts_with(&prefix) || e.starts_with(&format!("{id}: ")))
            {
                let Some(doc) = Doc::load(&root, MANIFEST, &mut issues) else {
                    continue;
                };
                let (ptr, hint) = if err.contains("dependency") {
                    (
                        "/dependencies",
                        "检查依赖版本及循环引用 / Check dependency versions and cycles.",
                    )
                } else if err.contains("story rule") {
                    (
                        "/story",
                        "核对事件的条件、状态修改和时限 / Check story conditions, changes and time bounds.",
                    )
                } else {
                    (
                        "",
                        "按加载器给出的字段或 ID 检查必填项和引用 / Check the listed field or ID against the API reference.",
                    )
                };
                issues.push(doc.issue(ptr, "loader", err.clone(), hint));
            }
        }
    }
    issues.sort_by(|a, b| {
        (&a.file, a.line, a.column, a.code, &a.message)
            .cmp(&(&b.file, b.line, b.column, b.code, &b.message))
    });
    issues.dedup();
    issues
}
