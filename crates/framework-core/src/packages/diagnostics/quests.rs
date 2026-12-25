use super::*;
use crate::quest::Program;
use framework_api::quest::{Effect, Panel, Quest, Rule};
const HINT: &str = "检查变量类型、作用域、文本键和订阅事件 / Check types, scope, text keys and event subscriptions.";

impl Pack<'_> {
    // Compile each independent part against the same declaration and handler
    // environment. Errors in one chapter must not hide errors in later ones.
    pub(super) fn quests(&self, files: &[(String, Doc)], issues: &mut Issues) {
        let text = |k: &str| {
            self.catalogs
                .get(string(&self.manifest.value["defaultLocale"]))
                .is_none_or(|v| v.get(k).is_some())
        };
        let graph = |g: &str| {
            self.graphs
                .contains_key(format!("{}:{g}", self.id).as_str())
        };
        let mut base = Quest::default();
        let mut rules = vec![];
        let mut panels = vec![];
        let mut declared = BTreeSet::new();
        let parts = self
            .manifest
            .value
            .get("quest")
            .map(|q| (self.manifest, "/quest", q))
            .into_iter()
            .chain(
                files
                    .iter()
                    .filter(|(k, _)| k == "chapters")
                    .map(|(_, doc)| (doc, "", &doc.value)),
            );
        for (doc, p, q) in parts {
            for field in ["roles", "variables", "objectives"] {
                for (k, v) in fields(&q[field]) {
                    let ptr = format!("{p}/{field}/{}", escape(k));
                    if field == "roles"
                        && let Some(id) = v["npc"].as_str()
                        && ((!self.quest_npcs.contains(id) && !self.scene_npcs.contains(id))
                            || base.roles.values().any(|r| r.npc.as_deref() == Some(id)))
                    {
                        issues.push(doc.issue(&format!("{ptr}/npc"),"role-npc",
                            format!("人物绑定无效或重复 / Invalid or duplicate NPC binding {id}"),
                            "选择本包未绑定的临时或永久 NPC / Choose an unassigned local scene or persistent NPC."));
                    }
                    if !declared.insert((field, k)) {
                        issues.push(doc.issue(
                            &ptr,
                            "chapter",
                            format!("重复定义 / Duplicate {field}.{k}"),
                            "跨章节只声明一次 / Declare each key only once across chapters.",
                        ));
                        continue;
                    }
                    let part = serde_json::json!({(field):{(k):v}});
                    if let Some(item) = doc.typed::<Quest>(&ptr, &part, issues) {
                        if let Err(e) = Program::compile(item.clone(), &text, &graph) {
                            issues.push(doc.issue(&ptr, "declaration", e, HINT));
                        } else {
                            base.variables.extend(item.variables);
                            base.roles.extend(item.roles);
                            base.objectives.extend(item.objectives);
                        }
                    }
                }
            }
            for (i, v) in array(&q["rules"]) {
                let ptr = format!("{p}/rules/{i}");
                for (j, e) in array(&v["do"]) {
                    if let Some(id) = e["dismissNpc"].as_str()
                        && !self.quest_npcs.contains(id)
                    {
                        issues.push(doc.issue(
                            &format!("{ptr}/do/{j}/dismissNpc"),
                            "quest-npc",
                            format!("未声明任务 NPC / Unknown quest NPC {id}"),
                            "填写本包 persistent NPC 的局部 ID / Use a local persistent NPC ID.",
                        ));
                    }
                }
                if let Some(r) = doc.typed::<Rule>(&ptr, v, issues) {
                    rules.push((doc, ptr, r))
                }
            }
            for (i, v) in array(&q["panels"]) {
                let ptr = format!("{p}/panels/{i}");
                if let Some(panel) = doc.typed::<Panel>(&ptr, v, issues) {
                    panels.push((doc, ptr, panel))
                }
            }
        }
        if rules.len() > 256
            || panels.len() > 48
            || base.variables.len() > 256
            || base.roles.len() > 32
            || base.objectives.len() > 64
        {
            issues.push(self.manifest.issue(
                "/quest",
                "limit",
                "任务超过限制 / Quest exceeds limits",
                "上限 / Max: 256 rules, 48 panels, 256 variables, 32 roles, 64 objectives.",
            ));
            return;
        }
        let mut valid = vec![];
        for (doc, ptr, r) in rules {
            let stub = Rule {
                on: r.on.clone(),
                guard: None,
                effects: vec![Effect::Send("check".into())],
            };
            let test = Quest {
                rules: vec![stub.clone()],
                ..base.clone()
            };
            if let Err(e) = Program::compile(test, &text, &graph) {
                issues.push(doc.issue(&format!("{ptr}/on"), "trigger", e, HINT));
                continue;
            }
            if r.effects.is_empty() || r.effects.len() > 32 {
                issues.push(doc.issue(
                    &format!("{ptr}/do"),
                    "effect-count",
                    "后果数量错误 / Invalid effect count",
                    "每条规则需要 1–32 个后果 / Provide 1–32 effects.",
                ));
                continue;
            }
            valid.push((doc, ptr, r));
            base.rules.push(stub);
        }
        for (doc, ptr, panel) in panels {
            base.panels.push(panel);
            if let Err(e) = Program::compile(base.clone(), &text, &graph) {
                issues.push(doc.issue(&ptr, "panel", e, HINT));
            }
            base.panels.clear();
        }
        if let Ok(mut program) = Program::compile(base.clone(), &text, &graph) {
            for doc in self.graphs.values() {
                for (i, n) in array(&doc.value["nodes"]) {
                    let data = &n["action"]["data"];
                    if let Some(expr) = string(&data["predicate"]).strip_prefix("quest:")
                        && let Err(e) = program.add_condition(expr)
                    {
                        issues.push(doc.issue(
                            &format!("/nodes/{i}/action/data/predicate"),
                            "predicate",
                            e,
                            HINT,
                        ));
                    }
                    if n["action"]["type"] == "bind_actor"
                        && let Some(id) = string(&data["reference"]).strip_prefix("role:")
                        && !base
                            .roles
                            .get(id)
                            .is_some_and(|r| r.identity.is_none() || r.npc.is_some())
                    {
                        issues.push(doc.issue(
                            &format!("/nodes/{i}/action/data/reference"),
                            "role",
                            format!("未知动态人物 / Unknown dynamic role {id}"),
                            "在 quest.roles 中声明附近人物或绑定生成的 NPC / Declare a nearby role or bind a spawned NPC.",
                        ));
                    }
                }
            }
        }
        for (i, (doc, ptr, r)) in valid.into_iter().enumerate() {
            let stub = base.rules[i].clone();
            base.rules[i] = r.clone();
            if Program::compile(base.clone(), &text, &graph).is_err() {
                base.rules[i] = stub.clone();
                base.rules[i].guard = r.guard;
                if let Err(e) = Program::compile(base.clone(), &text, &graph) {
                    issues.push(doc.issue(&format!("{ptr}/if"),"condition",e,"条件必须是布尔表达式 / Supply a boolean expression using declared variables."));
                }
                base.rules[i].guard = None;
                for (j, effect) in r.effects.into_iter().enumerate() {
                    base.rules[i].effects = vec![effect];
                    if let Err(e) = Program::compile(base.clone(), &text, &graph) {
                        issues.push(doc.issue(&format!("{ptr}/do/{j}"), "effect", e, HINT));
                    }
                }
            }
            base.rules[i] = stub;
        }
    }
}
