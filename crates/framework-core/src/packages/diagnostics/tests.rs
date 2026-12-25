use super::*;
use serde_json::json;
use std::path::PathBuf;

struct Fixture(PathBuf);
impl Fixture {
    fn new(name: &str) -> Self {
        let root = std::env::temp_dir().join(format!("ntr-check-{name}-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        fs::create_dir(root.join("demo.check")).unwrap();
        Self(root)
    }
    fn write(&self, file: &str, v: impl AsRef<[u8]>) {
        fs::write(self.0.join("demo.check").join(file), v).unwrap()
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn malformed_story_does_not_hide_other_files_or_runtime_paths() {
    let f = Fixture::new("story");
    f.write(
        MANIFEST,
        r#"{
  "id":"demo.check","version":"1.0.0","schemaVersion":2,"frameworkApi":"^0.4.0",
  "defaultLocale":"en","locales":{"en":"en.json","zh":"zh.json"},
  "graphs":["play.json","missing.json","bad.json","../outside.json"],"definitions":["events.json"],
  "story":{"endings":["demo.check:no","demo.check:never"],"rules":{
    "demo.check:play":{"action":"ask","outcomes":{
      "cancel":{"retryHours":1}
    }}
  }}
}"#,
    );
    for lang in ["zh", "en"] {
        f.write(
            &format!("{lang}.json"),
            json!({"meta":{"locale":lang,"schemaVersion":1},"strings":{}}).to_string(),
        );
    }
    f.write("bad.json", "{\n \"id\": ]");
    f.write(
        "events.json",
        r#"{"schemaVersion":2,"definitions":[
        {"type":"scriptedEvent","id":"demo.check:play","when":"player","importance":"major",
        "graph":"demo.check:play","outcomes":{"ok":{"decision":"ok"}}}
    ]}"#,
    );
    f.write("play.json",r#"{"id":"demo.check:play","entry":"bind","nodes":[
        {"id":"bind","action":{"type":"bind_actor","data":{"slot":"subject"}},"next":"show","on_error":"show"},
        {"id":"show","action":{"type":"request_sex_lab_scene","data":{"scene":"test","actor_slots":["subject","rival"],"operation_slot":"x"}},"next":"done"},
        {"id":"done","action":{"type":"end","data":{"result":"ok"}}}
    ]}"#);
    let d = check(&f.0, &[]);
    assert_eq!(d, check(&f.0.join("demo.check"), &[]));
    for (code, count) in [
        ("event", 2),
        ("choice", 1),
        ("text", 2),
        ("actor-slot", 2),
        ("outcome-type", 1),
        ("duplicate-id", 1),
        ("importance", 1),
        ("missing-file", 1),
        ("json", 1),
        ("path", 1),
    ] {
        assert_eq!(
            d.iter().filter(|v| v.code == code).count(),
            count,
            "{code} {d:?}"
        );
    }
    let cancel = d.iter().find(|v| v.code == "outcome-type").unwrap();
    assert_eq!((cancel.line, cancel.column), (7, 16));
    assert_eq!(
        cancel.pointer,
        "/story/rules/demo.check:play/outcomes/cancel"
    );
    assert!(cancel.hint.contains("retryHours"));
    assert!(
        d.iter()
            .any(|v| v.file.ends_with("bad.json") && v.line == 2)
    );
    assert!(d.iter().all(|v| !v.hint.is_empty()));
}

#[test]
fn errors_in_chapters_and_multiple_effects_keep_original_positions() {
    let f = Fixture::new("chapters");
    f.write(
        MANIFEST,
        r#"{
        "id":"demo.check","version":"1.0.0","schemaVersion":2,"frameworkApi":"^0.5.0",
        "texts":{"en":{"x":"a","x":"b"}},"defaultLocale":"en","chapters":["intro.json"],
        "quest":{"variables":{"n":{"initial":0}},"panels":[{"label":"x","action":"bad"}]}
    }"#,
    );
    f.write(
        "intro.json",
        r#"{
        "variables":{"n":{"initial":1}},
        "rules":[{"on":"start","if":"n + 1","do":[
           {"set":{"target":"n","value":"false"}},
           {"emit":"missing"}
        ]}]
    }"#,
    );
    let d = check(&f.0, &[]);
    for code in ["duplicate-key", "chapter", "condition", "panel"] {
        assert!(d.iter().any(|v| v.code == code), "{d:?}");
    }
    assert_eq!(
        d.iter()
            .filter(|v| v.code == "effect" && v.file.ends_with("intro.json"))
            .map(|v| v.line)
            .collect::<Vec<_>>(),
        [4, 5]
    );
}

#[test]
fn persistent_npc_requires_local_persistent_definition() {
    let f = Fixture::new("npc");
    f.write(MANIFEST,json!({"id":"demo.check","version":"1.0.0","schemaVersion":2,"frameworkApi":"^0.5.0",
      "defaultLocale":"en","texts":{"en":{"name":"Keeper"}},"graphs":["scene.json"],"resources":["npc.json"],
      "quest":{"roles":{"guard":{"npc":"missing"}},"rules":[{"on":"start","do":[{"scene":"spawn"},{"dismissNpc":"other"}]}]}}).to_string());
    f.write("npc.json",json!({"schemaVersion":1,"definitions":[{"id":"demo.check:keeper","type":"npc","lifetime":"scene",
      "template":{"plugin":"Skyrim.esm","formId":95500},"name":{"owner":"demo.check","key":"name"}}]}).to_string());
    f.write("scene.json",json!({"id":"demo.check:spawn","entry":"create","nodes":[
        {"id":"create","action":{"type":"quest_npc","data":{"id":"keeper","slot":"a","target":"player"}},"next":"end"},
        {"id":"end","action":{"type":"end","data":{"result":"done"}}}]}).to_string());
    let d = check(&f.0, &[]);
    assert!(
        d.iter()
            .any(|e| e.code == "role-npc" && e.pointer == "/quest/roles/guard/npc"),
        "{d:?}"
    );
    for ptr in ["/nodes/0/action/data/id", "/quest/rules/0/do/1/dismissNpc"] {
        assert!(
            d.iter().any(|e| e.code == "quest-npc" && e.pointer == ptr),
            "{d:?}"
        );
    }
    assert!(load_package(f.0.join("demo.check"), &mut crate::Runtime::default()).is_err());
}

#[test]
fn published_examples_pass_including_legacy_graph_and_resource_namespaces() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for dir in ["docs/author/samples", "packs", "stories", "examples"] {
        let d = check(&root.join(dir), &[]);
        assert!(d.is_empty(), "{dir}: {d:?}");
    }
}
