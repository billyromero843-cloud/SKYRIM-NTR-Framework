use super::*;
use framework_api::scene::SceneNode;

// A failed binding must never reach on_error as a usable slot. Preserve
// different incoming choices at a merge, just as the scene runner does.
#[derive(Default, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct State<'a> {
    choice: Option<&'a str>,
    actors: BTreeSet<&'a str>,
    guests: BTreeSet<&'a str>,
    refs: BTreeSet<&'a str>,
    ops: BTreeSet<&'a str>,
}
const EDGE: &str =
    "检查节点 ID、next、on_error 和条件分支 / Check IDs, next, on_error and both branch targets.";
const CHOICE: &str = "保持最后一个选项 ID 与结果一致，或声明 outcome.choice；关闭窗口单独走重试 / Match the last choice or set outcome.choice; route cancellations to a retry end.";
impl Pack<'_> {
    pub(super) fn graphs(&self, issues: &mut Issues) {
        for (id, doc) in &self.graphs {
            let g = &doc.value;
            let scripts: Vec<_> = self
                .defs
                .values()
                .filter(|(_, _, d)| d["graph"] == **id)
                .collect();
            let manifest = &self.manifest.value;
            if scripts.is_empty()
                && !self.defs.is_empty()
                && !["hooks", "triggers"]
                    .iter()
                    .any(|k| array(&manifest[*k]).any(|(_, v)| v["graph"] == **id))
                && manifest.get("quest").is_none()
                && manifest.get("chapters").is_none()
            {
                issues.push(doc.issue("/id","unused-graph",format!("未找到入口 / No declared entry for {id}"),
                    "检查事件 graph、hooks 或 triggers；手动测试图可忽略 / Link to an event, hook or trigger, or ignore for a manual test graph.").warning());
            }
            let mut nodes = BTreeMap::new();
            let mut ends = BTreeSet::new();
            let count = issues.len();
            for (i, n) in array(&g["nodes"]) {
                let p = format!("/nodes/{i}");
                if let Some(node) = doc.typed::<SceneNode>(&p, n, issues)
                    && !crate::scene::valid_parameters(&node)
                {
                    issues.push(doc.issue(&format!("{p}/action/data"),"parameters",format!("{}: 参数无效 / Invalid parameters for {}",node.id,n["action"]["type"]),
                        "检查时长、槽位及选项是否重复 / Verify durations, slots and unique choice IDs."));
                }
                let name = string(&n["id"]);
                if name.is_empty() || nodes.insert(name, (i, n)).is_some() {
                    issues.push(doc.issue(
                        &format!("{p}/id"),
                        "node",
                        format!("空或重复节点 / Empty or duplicate node `{name}`"),
                        EDGE,
                    ));
                }
                if n["action"]["type"] == "end" {
                    ends.insert(string(&n["action"]["data"]["result"]));
                }
            }
            let entry = string(&g["entry"]);
            if !nodes.contains_key(entry) {
                issues.push(doc.issue(
                    "/entry",
                    "entry",
                    format!("入口不存在 / Missing entry `{entry}`"),
                    EDGE,
                ));
            }
            for (name, (i, n)) in &nodes {
                let mut paths = vec![];
                match string(&n["action"]["type"]) {
                    "branch" => paths.extend(["/action/data/if_true", "/action/data/if_false"]),
                    "end" => {}
                    _ => paths.push("/next"),
                }
                if !n["on_error"].is_null() {
                    paths.push("/on_error")
                }
                for ptr in paths {
                    let target = n.pointer(ptr).and_then(Value::as_str).unwrap_or("");
                    if target == *name || !nodes.contains_key(target) {
                        issues.push(doc.issue(
                            &format!("/nodes/{i}{ptr}"),
                            "edge",
                            format!("{name}: 目标错误 / Invalid target `{target}`"),
                            EDGE,
                        ));
                    }
                }
                let d = &n["action"]["data"];
                if n["action"]["type"] == "quest_npc"
                    && (!self.quest_npcs.contains(string(&d["id"]))
                        || (manifest.get("quest").is_none() && manifest.get("chapters").is_none()))
                {
                    issues.push(doc.issue(&format!("/nodes/{i}/action/data/id"),"quest-npc",
                        format!("未声明任务 NPC / Unknown quest NPC {}",d["id"]),
                        "在本包 quest 中使用本包 persistent NPC 的局部 ID，关闭 recreateIfMissing / Use a local persistent NPC in a quest, with recreateIfMissing disabled."));
                }
                if n["action"]["type"] == "place_resource"
                    && let Some(k) = d["definition"].as_str()
                    && id_owner(k) == Some(self.id)
                    && !self.resources.contains_key(k)
                {
                    issues.push(doc.issue(
                        &format!("/nodes/{i}/action/data/definition"),
                        "resource",
                        format!("资源不存在 / Unknown resource {k}"),
                        "在 resources 中定义资源 / Declare the resource in a listed resource file.",
                    ));
                }
            }
            if issues.len() == count
                && let Ok(graph) = serde_json::from_value::<SceneGraph>(g.clone())
                && let Err(e) = crate::scene::validate_graph(&graph)
            {
                let p =
                    e.0.split_whitespace()
                        .last()
                        .and_then(|id| nodes.get(id))
                        .map_or("/nodes".into(), |(i, _)| format!("/nodes/{i}"));
                issues.push(doc.issue(&p,"graph",e.to_string(),"检查参数、不可达节点及无延时环路 / Check action parameters, reachability and cycles without a delay."));
            }
            for (file, p, d) in &scripts {
                for (k, _) in fields(&d["outcomes"]) {
                    if !ends.contains(k.as_str()) {
                        issues.push(file.issue(&format!("{p}/outcomes/{}",escape(k)),"unused-result",format!("缺少结尾 / No end for {k}"),"使 outcomes 与图中 end.result 集合一致 / Match outcomes to all graph end results."));
                    }
                }
            }
            let mut work = vec![(entry, State::default())];
            let mut visited = BTreeSet::new();
            let mut budget = 262144usize;
            while let Some((name, mut state)) = work.pop() {
                let Some(&(i, n)) = nodes.get(name) else {
                    continue;
                };
                let cost = 1 + state.actors.len() + state.refs.len() + state.ops.len();
                if cost > budget || work.len() > 65536 || visited.len() >= 65536 {
                    issues.push(
                        doc.issue(
                            "/nodes",
                            "limit",
                            "路径分析达到上限 / Path analysis incomplete",
                            "拆分场景或简化分支 / Split the graph or simplify branching.",
                        )
                        .warning(),
                    );
                    break;
                }
                if !visited.insert((name, state.clone())) {
                    continue;
                }
                budget -= cost;
                let a = &n["action"];
                let d = &a["data"];
                let kind = string(&a["type"]);
                let p = format!("/nodes/{i}/action/data");
                let message = matches!(kind, "message_box" | "present_choices");
                if let Some(err) = n["on_error"].as_str() {
                    let mut failed = state.clone();
                    if message {
                        failed.choice = None
                    }
                    work.push((err, failed));
                }
                let mut actor = |key: &str, slot: &str| {
                    if !state.actors.contains(slot) {
                        issues.push(doc.issue(&format!("{p}/{key}"),"actor-slot",format!("{name}: 人物未绑定 / Unbound actor `{slot}`"),
                            "在此路径先 bind_actor 或放置场景 NPC；检查失败分支 / Bind an actor or place an NPC on this path before use, including error paths."));
                    } else if state.guests.contains(slot)
                        && matches!(
                            kind,
                            "request_travel"
                                | "request_sex_lab_scene"
                                | "parallel"
                                | "inventory"
                                | "encounter"
                        )
                    {
                        issues.push(doc.issue(
                            &format!("{p}/{key}"),
                            "guest",
                            format!("{name}: 借用人物只允许对话 / Dialogue-only guest `{slot}`"),
                            "使用本场景管理的 NPC / Use a scene-owned NPC for this operation.",
                        ));
                    }
                };
                for k in ["actor_slot", "target_actor_slot"] {
                    if let Some(slot) = d[k].as_str() {
                        actor(k, slot)
                    }
                }
                for (j, v) in array(&d["actor_slots"]) {
                    actor(&format!("actor_slots/{j}"), string(v))
                }
                if kind == "encounter" {
                    actor("defender", string(&d["defender"]));
                    for (j, v) in array(&d["attackers"]) {
                        actor(&format!("attackers/{j}"), string(v));
                    }
                }
                for (j, lane) in array(&d["lanes"]) {
                    actor(
                        &format!("lanes/{j}/actor_slot"),
                        string(&lane["actor_slot"]),
                    );
                    if matches!(string(&lane["cue"]), "face" | "look") {
                        actor(
                            &format!("lanes/{j}/target_slot"),
                            string(&lane["target_slot"]),
                        );
                    }
                }
                if let ["stat" | "cell", slot, ..] =
                    string(&d["predicate"]).split(':').collect::<Vec<_>>()[..]
                {
                    actor("predicate", slot);
                }
                if let Some(slot) = d["target_slot"].as_str() {
                    if kind == "stage" && d["cue"] != "sit" {
                        actor("target_slot", slot)
                    } else if !state.refs.contains(slot) {
                        issues.push(doc.issue(
                            &format!("{p}/target_slot"),
                            "reference-slot",
                            format!("{name}: 未绑定目标 / Unbound reference `{slot}`"),
                            "先用 bind_ref 声明目标 / Use bind_ref before referencing this target.",
                        ));
                    }
                }
                for (j, lane) in array(&d["lanes"]) {
                    if lane["cue"] == "travel" && !state.refs.contains(string(&lane["target_slot"]))
                    {
                        issues.push(doc.issue(
                            &format!("{p}/lanes/{j}/target_slot"),
                            "reference-slot",
                            format!("{name}: 未绑定并行目的地 / Unbound parallel destination"),
                            "先绑定目的地 / Bind the destination before starting the group.",
                        ));
                    }
                }
                let slot = string(&d["slot"]);
                let op = string(&d["operation_slot"]);
                let next = string(&n["next"]);
                match kind {
                    "bind_actor" | "quest_npc" => {
                        state.actors.insert(slot);
                        state.guests.remove(slot);
                        if slot == "rival"
                            && d["reference"].is_null()
                            && scripts.iter().any(|(_, _, s)| s["sourceEvent"].is_null())
                        {
                            issues.push(doc.issue(
                                &format!("{p}/slot"),
                                "rival",
                                "独立事件没有 rival / A standalone event has no rival",
                                "改用场景 NPC 资源 / Use place_resource with a scene NPC.",
                            ));
                        }
                    }
                    "bind_guest" => {
                        state.actors.insert(slot);
                        state.guests.insert(slot);
                    }
                    "bind_cast" => {
                        for (k, _) in fields(&d["roles"]) {
                            state.actors.insert(k);
                            state.guests.insert(k);
                        }
                    }
                    "bind_ref" => {
                        state.refs.insert(slot);
                    }
                    "place_resource"
                        if self
                            .resources
                            .get(string(&d["definition"]))
                            .is_none_or(|kind| *kind == "npc") =>
                    {
                        state.actors.insert(slot);
                        state.guests.remove(slot);
                    }
                    "request_travel" | "request_sex_lab_scene" => {
                        state.ops.insert(op);
                    }
                    "wait_operation" | "stop_owned_sex_lab_scene" if !state.ops.contains(op) => {
                        issues.push(doc.issue(&format!("{p}/operation_slot"),"operation",format!("{name}: 未启动操作 / Missing operation `{op}`"),"在请求成功后再等待 / Wait only after a successful request with the same operation_slot."));
                    }
                    "message_box" | "present_choices" => {
                        for (_, c) in array(&d["choices"]) {
                            if cost > budget {
                                budget = 0;
                                break;
                            }
                            budget -= cost;
                            state.choice = c["id"].as_str();
                            work.push((next, state.clone()));
                        }
                        continue;
                    }
                    "branch" => {
                        let yes = string(&d["if_true"]);
                        let no = string(&d["if_false"]);
                        if let Some(k) = string(&d["predicate"]).strip_prefix("choice:") {
                            work.push((if state.choice == Some(k) { yes } else { no }, state));
                        } else {
                            work.push((yes, state.clone()));
                            work.push((no, state));
                        }
                        continue;
                    }
                    "end" => {
                        let result = string(&d["result"]);
                        for (_, _, script) in &scripts {
                            let out = &script["outcomes"][result];
                            let expected = out["choice"].as_str().unwrap_or(result);
                            if out.is_null() {
                                issues.push(doc.issue(&format!("{p}/result"),"result",format!("{}: 未声明结果 / Missing outcome {result}",script["id"]),"补齐事件 outcomes 或修改 end.result / Add this outcome to the event or change end.result."));
                            } else if ["decision", "intervention", "recovery"]
                                .iter()
                                .any(|k| !out[*k].is_null())
                                && state.choice != Some(expected)
                            {
                                issues.push(doc.issue(&format!("{p}/result"),"choice",format!("{}: 最后选择 / Last choice `{}`, 需要 / expected `{expected}`",script["id"],state.choice.unwrap_or("<none>")),CHOICE));
                            }
                        }
                        continue;
                    }
                    _ => {}
                }
                work.push((next, state));
            }
            let reached: BTreeSet<_> = visited.iter().map(|(k, _)| *k).collect();
            if budget > 0 && visited.len() < 65536 && work.is_empty() {
                for (id, (i, _)) in &nodes {
                    if !reached.contains(id) {
                        issues.push(
                            doc.issue(
                                &format!("/nodes/{i}/id"),
                                "unreachable",
                                format!("无法到达 / Unreachable `{id}`"),
                                EDGE,
                            )
                            .warning(),
                        );
                    }
                }
            }
        }
    }
}
