// The Windows GNU thread_local! expansion still triggers this lint for const blocks.
#![allow(clippy::missing_const_for_thread_local)]
use super::*;
use crate::simulation::Strength;

const KEY: &str = "skyrim.esm:000010";
#[test]
#[ignore = "native/check-release.ps1 supplies a fresh extracted editor ZIP"]
fn editor_export_rally() {
    use std::cell::Cell;
    thread_local! {
        static NPC:Cell<u32>=const{Cell::new(0xff000000)};
        static MODE:Cell<&'static str>=const{Cell::new("")};
    }
    unsafe extern "C" fn host(cmd: u32, a: u32, b: u32, t: *const c_char, d: *const c_char) -> u32 {
        let ok = unsafe { shop_host(cmd, a, b, t, d) };
        match cmd {
            2 => {
                NPC.set(NPC.get() + 1);
                NPC.get()
            }
            21 if MODE.get() == "off" => 0,
            19 if MODE.get() == "reject" && a == 0xff000002 => 0,
            _ => ok,
        }
    }
    let root = std::env::var_os("NTR_EDITOR_FIXTURE").unwrap();
    let event = |w: &mut NativeScenes, id: &str, status: &str| {
        w.travel_event(
            json!({"operation":id,"status":status})
                .to_string()
                .as_bytes(),
        )
    };
    for mode in [
        "yes", "no", "stuck", "timeout", "reject", "off", "reload", "cancel", "deadline",
    ] {
        NPC.set(0xff000000);
        MODE.set(mode);
        let mut w = NativeScenes::default();
        let errors = w.configure(Path::new(&root), host);
        assert!(errors.is_empty(), "{errors:?}");
        w.tick(1, 0, 0., true, "en-US");
        TEST_CALLS.with_borrow_mut(Vec::clear);
        assert!(w.quest_action("demo.rally:start", "en-US"));
        for _ in 0..30 {
            w.tick(1, 0, 0.02, true, "en-US");
        }
        let ids: Vec<_> = w.pending_travel.iter().cloned().collect();
        let success = matches!(mode, "yes" | "no");
        if !matches!(mode, "off" | "reject") {
            assert_eq!(ids.len(), 2, "{mode}");
            assert!(w.pending_choice.is_none());
            match mode {
                "reload" => {
                    let saved = serde_json::to_vec(&w.save().unwrap()).unwrap();
                    w.restore(&saved).unwrap();
                    w.remap(&Some).unwrap();
                    w.cleanup_interrupted();
                }
                "cancel" => w.set_disabled_packs(&BTreeSet::from(["demo.rally".into()]), "en-US"),
                "deadline" => w.tick(1, 0, 25., true, "en-US"),
                _ if success => {
                    event(&mut w, &ids[1], "completed").unwrap();
                    assert!(event(&mut w, &ids[1], "completed").is_err());
                    w.tick(1, 0, 0.02, true, "en-US");
                    assert!(w.pending_choice.is_none());
                    TEST_CALLS.with_borrow(|v| assert!(!v.iter().any(|c| c.0 == 35)));
                    event(&mut w, &ids[0], "completed").unwrap();
                }
                _ => event(&mut w, &ids[1], mode).unwrap(),
            }
        }
        for _ in 0..45 {
            w.tick(1, 0, 0.02, true, "en-US");
            if w.pending_choice.is_some() {
                w.finish_choice(Some(if success { mode } else { "ok" }.into()))
                    .unwrap();
            }
            if let Some(id) = w.pending_dialogue.clone() {
                w.finish_dialogue(&id.0, true).unwrap();
            }
        }
        assert!(w.pending_travel.is_empty() && w.active.is_none(), "{mode}");
        assert_eq!(w.resources.entries().count(), 0, "{mode}");
        TEST_CALLS.with_borrow(|v| {
            let count = |cmd| v.iter().filter(|c| c.0 == cmd).count();
            assert_eq!(count(19), if mode == "off" { 0 } else { 2 }, "{mode}");
            assert_eq!(count(35), if success { 2 } else { 0 }, "{mode}");
            assert_eq!(count(11), usize::from(mode == "yes"), "{mode}");
            if matches!(mode, "stuck" | "timeout" | "reject") {
                assert_eq!(count(20), 1, "{mode}");
            }
            if matches!(mode, "cancel" | "deadline") {
                assert_eq!(count(20), 2, "{mode}");
            }
            if !matches!(mode, "off" | "reload") {
                assert_eq!(count(25), 2, "{mode}");
            }
        });
        if mode != "cancel" {
            let s = serde_json::to_value(&w.quests.states["demo.rally"]).unwrap();
            assert_eq!(
                s["journal"],
                json!([if success {
                    "done"
                } else if mode == "off" {
                    "off"
                } else {
                    "failed"
                }]),
                "{mode}"
            );
        }
    }
}
#[test]
#[ignore = "native/check-release.ps1 supplies a fresh extracted editor ZIP"]
fn editor_export_payday() {
    let root = std::env::var_os("NTR_EDITOR_FIXTURE").unwrap();
    let mut w = NativeScenes::default();
    let errors = w.configure(Path::new(&root), shop_host);
    assert!(errors.is_empty(), "{errors:?}");
    w.tick(1, 0, 0., true, "en-US");
    TEST_CALLS.with_borrow_mut(Vec::clear);
    assert!(w.quest_action("demo.payday:collect", "en-US"));
    let mut reloaded = false;
    for _ in 0..45 {
        w.tick(1, 0, 0.02, true, "en-US");
        if !reloaded && TEST_CALLS.with_borrow(|v| v.iter().any(|c| c.0 == 47)) {
            let saved = serde_json::to_vec(&w.save().unwrap()).unwrap();
            w.restore(&saved).unwrap();
            w.remap(&Some).unwrap();
            w.cleanup_interrupted();
            reloaded = true;
        }
        if let Some(id) = w.pending_dialogue.clone() {
            w.finish_dialogue(&id.0, true).unwrap();
        }
    }
    assert!(!w.quest_action("demo.payday:collect", "en-US"));
    assert_eq!(w.resources.entries().count(), 0);
    TEST_CALLS.with_borrow(|v| {
        assert_eq!(
            v.iter()
                .filter(|c| c.0 == 47 && c.1 == 20 && c.2 == 15)
                .count(),
            2
        );
        assert!(v.iter().any(|c| c.0 == 48 && c.3 == "150:120"));
        assert_eq!(
            v.iter()
                .filter(|c| c.0 == 35)
                .map(|c| c.3.as_str())
                .collect::<Vec<_>>(),
            ["hold", "face", "resume"]
        );
    });
}
#[test]
#[ignore = "native/check-release.ps1 supplies a fresh extracted editor ZIP"]
fn editor_export_ferry() {
    thread_local! {
        static COMBAT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    }
    unsafe extern "C" fn host(cmd: u32, a: u32, b: u32, t: *const c_char, d: *const c_char) -> u32 {
        if cmd == 34 {
            return 0x80000000 | (u32::from(COMBAT.get()) << 10);
        }
        unsafe { shop_host(cmd, a, b, t, d) }
    }
    let root = std::env::var_os("NTR_EDITOR_FIXTURE").unwrap();
    for lend in [true, false] {
        let mut w = NativeScenes::default();
        let errors = w.configure(Path::new(&root), host);
        assert!(errors.is_empty(), "{errors:?}");
        let state =
            |w: &NativeScenes| serde_json::to_value(&w.quests.states["learn.ferry"]).unwrap();
        COMBAT.set(true);
        TEST_CALLS.with_borrow_mut(Vec::clear);
        w.tick(1, 0, 0., true, "zh-CN");
        assert!(w.quest_action("learn.ferry:play1", "zh-CN"));
        present(&mut w, &[]);
        w.tick(1, 0, 0.2, true, "zh-CN");
        present(&mut w, &["ok"]);
        TEST_CALLS.with_borrow(|v| assert!(!v.iter().any(|c| c.0 == 2)));
        assert!(!w.quest_action("learn.ferry:lend", "zh-CN"));
        COMBAT.set(false);
        w.tick(1, 0, 0.2, true, "en-US");
        assert!(w.quest_action("learn.ferry:play1", "en-US"));
        present(&mut w, &[]);
        w.tick(1, 0, 0.02, true, "en-US");
        present(&mut w, &[]);
        assert_eq!(state(&w)["objectives"]["reply"], "active");
        assert_eq!(w.resources.entries().count(), 0);
        let choice = if lend {
            "learn.ferry:lend"
        } else {
            "learn.ferry:keep"
        };
        assert!(w.quest_action(choice, "en-US"));
        assert!(!w.quest_action(choice, "en-US"));
        assert_eq!(state(&w)["objectives"]["reply"], "done");
        w.tick(1, 0, 0.5, true, "en-US");
        assert_eq!(state(&w)["values"]["phase"], if lend { 2 } else { 4 });
        let save = serde_json::to_vec(&w.save().unwrap()).unwrap();
        w.restore(&save).unwrap();
        w.remap(&Some).unwrap();
        for _ in 0..3 {
            w.tick(1, 0, 1., true, "zh-CN");
        }
        let end = state(&w);
        assert_eq!(end["values"]["phase"], if lend { 3 } else { 4 });
        let expected = if lend {
            json!(["question", "waiting", "safe"])
        } else {
            json!(["question", "refused"])
        };
        assert_eq!(end["journal"], expected);
    }
}
#[test]
#[ignore = "native/check-release.ps1 supplies a fresh extracted editor ZIP"]
fn editor_export_crossroads() {
    unsafe extern "C" fn host(cmd: u32, a: u32, b: u32, t: *const c_char, d: *const c_char) -> u32 {
        if cmd == 34 {
            return 0x80000000;
        }
        unsafe { shop_host(cmd, a, b, t, d) }
    }
    let root = std::env::var_os("NTR_EDITOR_FIXTURE").unwrap();
    let mut w = NativeScenes::default();
    let errors = w.configure(Path::new(&root), host);
    assert!(errors.is_empty(), "{errors:?}");
    w.tick(1, 0, 0., true, "en-US");
    for (choice, n, line) in [("yes", 1, "beacon"), ("no", 2, "tracks")] {
        TEST_CALLS.with_borrow_mut(Vec::clear);
        assert!(w.quest_action("demo.crossroads:walk", "en-US"));
        for _ in 0..45 {
            w.tick(1, 0, 0.01, true, "en-US");
            if w.pending_choice.is_some() {
                w.finish_choice(Some(choice.into())).unwrap();
            }
            if let Some(id) = w.pending_dialogue.clone() {
                w.finish_dialogue(&id.0, true).unwrap();
            }
        }
        let s = serde_json::to_value(&w.quests.states["demo.crossroads"]).unwrap();
        assert_eq!(s["values"]["visits"], n, "{s}");
        assert_eq!(s["values"]["ridge"], choice == "yes");
        TEST_CALLS.with_borrow(|v| assert!(v.iter().any(|c| c.0 == 11 && c.3.contains(line))));
    }
}
#[test]
#[ignore = "native/check-release.ps1 supplies a fresh extracted editor ZIP"]
fn editor_export_combat() {
    use std::cell::Cell;
    thread_local! {
        static NPC:Cell<u32>=const{Cell::new(0xff000000)};
        static RESULT:Cell<u32>=const{Cell::new(0)};
    }
    unsafe extern "C" fn host(cmd: u32, a: u32, b: u32, t: *const c_char, d: *const c_char) -> u32 {
        let ok = unsafe { shop_host(cmd, a, b, t, d) };
        match cmd {
            2 => {
                NPC.set(NPC.get() + 1);
                NPC.get()
            }
            44 => RESULT.get(),
            46 => 51,
            _ => ok,
        }
    }
    let root = std::env::var_os("NTR_EDITOR_FIXTURE").unwrap();
    for code in 1..=7 {
        TEST_CALLS.with_borrow_mut(Vec::clear);
        let mut w = NativeScenes::default();
        let errors = w.configure(Path::new(&root), host);
        assert!(errors.is_empty(), "{errors:?}");
        RESULT.set(1);
        w.tick(1, 0, 0., true, "en-US");
        assert!(w.quest_action("demo.drill:start", "en-US"));
        for _ in 0..30 {
            w.tick(1, 0, 0.02, true, "en-US");
        }
        assert_eq!(w.resources.entries().count(), 3);
        assert!(w.pending_dialogue.is_none());
        if code == 1 {
            let saved = serde_json::to_vec(&w.save().unwrap()).unwrap();
            w.restore(&saved).unwrap();
            w.remap(&Some).unwrap();
            w.cleanup_interrupted();
        }
        RESULT.set(code);
        for _ in 0..30 {
            w.tick(1, 0, 0.02, true, "en-US");
            if w.pending_choice.is_some() {
                w.finish_choice(Some("ok".into())).unwrap();
            }
            if let Some(id) = w.pending_dialogue.clone() {
                w.finish_dialogue(&id.0, true).unwrap();
            }
        }
        assert!(w.active.is_none());
        assert_eq!(w.resources.entries().count(), 0);
        let s = serde_json::to_value(&w.quests.states["demo.drill"]).unwrap();
        assert_eq!(
            s["journal"],
            json!([match code {
                1 => "error",
                2 => "ok",
                _ => "stop",
            }])
        );
        TEST_CALLS.with_borrow(|v| {
            assert_eq!(v.iter().filter(|c| c.0 == 43).count(), 1);
            assert_eq!(v.iter().find(|c| c.0 == 43).unwrap().2, 1 | 8);
            assert!(v.iter().any(|c| c.0 == 45));
            assert_eq!(v.iter().any(|c| c.0 == 11), code == 2);
        });
    }
}
thread_local! {
    static TEST_CALLS: std::cell::RefCell<Vec<(u32,u32,u32,String)>> = const {std::cell::RefCell::new(Vec::new())};
}
unsafe extern "C" fn shop_host(
    cmd: u32,
    a: u32,
    b: u32,
    text: *const c_char,
    _: *const c_char,
) -> u32 {
    let line = unsafe { std::ffi::CStr::from_ptr(text) }
        .to_string_lossy()
        .into_owned();
    let result = match cmd {
        2 => 0xff000010,
        18 => u32::from(line == "LOC_WORK"),
        23 => 3 | (4 << 6),
        29 => 0,
        _ => 1,
    };
    TEST_CALLS.with_borrow_mut(|v| v.push((cmd, a, b, line)));
    result
}

#[test]
fn chapter_rule_runs_scene_and_gets_result() {
    let root = std::env::temp_dir().join(format!(
        "ntr-chapter-{}-{}",
        std::process::id(),
        next_operation()
    ));
    let path = root.join("demo.test");
    std::fs::create_dir_all(&path).unwrap();
    let write = |name: &str, v: Value| std::fs::write(path.join(name), v.to_string()).unwrap();
    write(
        "manifest.json",
        json!({"id":"demo.test","version":"1.0.0","schemaVersion":2,"frameworkApi":"^0.5.0",
        "defaultLocale":"en-US","texts":{"en-US":{"ok":"Success"}},"chapters":["intro.json"],"graphs":["graph.json"]}),
    );
    write(
        "intro.json",
        json!({"variables":{"n":{"initial":1}},"rules":[
            {"on":"start","do":[{"scene":"gate"}]},
            {"on":"scene.gate.yes","do":[{"log":"ok"}]}
        ]}),
    );
    write(
        "graph.json",
        json!({"id":"demo.test:gate","entry":"test","nodes":[
            {"id":"test","action":{"type":"branch","data":{"predicate":"quest:n == 1","if_true":"pass","if_false":"fail"}}},
            {"id":"pass","action":{"type":"end","data":{"result":"yes"}}},
            {"id":"fail","action":{"type":"end","data":{"result":"no"}}}
        ]}),
    );
    let mut w = NativeScenes::default();
    let errors = w.configure(&root, shop_host);
    std::fs::remove_dir_all(root).unwrap();
    assert!(errors.is_empty(), "{errors:?}");
    for _ in 0..4 {
        w.tick_world(1, 2, true, 0., true, "en-US");
    }
    let mut out = json!({"sections":[],"strings":{}});
    w.quest_settings(&mut out, "en-US");
    assert!(out.to_string().contains("Success"), "{out}");
}
#[test]
#[ignore = "native/check-release.ps1 supplies a fresh extracted editor ZIP"]
fn editor_export_routes() {
    unsafe extern "C" fn host(cmd: u32, a: u32, b: u32, t: *const c_char, d: *const c_char) -> u32 {
        let ok = unsafe { shop_host(cmd, a, b, t, d) };
        if cmd == 18 {
            u32::from(unsafe { std::ffi::CStr::from_ptr(t) }.to_bytes() == b"LOC_INN")
        } else {
            ok
        }
    }
    let root = std::env::var_os("NTR_EDITOR_FIXTURE").unwrap();
    for case in [
        "arrived", "stuck", "ended", "skip", "dismiss", "off", "failed",
    ] {
        let mut w = NativeScenes::default();
        let errors = w.configure(Path::new(&root), host);
        assert!(errors.is_empty(), "{errors:?}");
        w.set_sexlab_enabled(case != "off");
        w.tick(1, 0, 0., true, "zh-CN");
        let travel = matches!(case, "arrived" | "stuck");
        let button = if travel {
            "demo.meeting:meet"
        } else {
            "demo.meeting:optional"
        };
        assert!(w.quest_action(button, "zh-CN"));
        present(&mut w, &[]);
        assert_eq!(w.resources.entries().count(), 1);
        assert_eq!(
            w.quests.states["demo.meeting"]
                .sampled_npcs
                .contains("traveler"),
            travel
        );
        w.tick(1, 0, 0.02, true, "zh-CN");
        present(&mut w, &[]);
        let journal = |w: &NativeScenes| {
            serde_json::to_value(&w.quests.states["demo.meeting"]).unwrap()["journal"].clone()
        };
        if travel {
            let op = w.pending_travel.iter().next().unwrap().clone();
            assert!(w.pending_dialogue.is_none());
            assert_eq!(journal(&w), json!([]));
            let status = if case == "stuck" {
                "stuck"
            } else {
                "completed"
            };
            w.travel_event(
                json!({"operation":op,"status":status})
                    .to_string()
                    .as_bytes(),
            )
            .unwrap();
            present(&mut w, if case == "stuck" { &["ok"] } else { &[] });
        } else if case != "off" {
            assert!(w.pending_sexlab.is_none() && w.pending_choice.is_some());
            w.finish_choice(match case {
                "dismiss" => None,
                "skip" => Some("skip".into()),
                _ => Some("yes".into()),
            })
            .unwrap();
            present(&mut w, &[]);
            if matches!(case, "ended" | "failed") {
                let pending = w.pending_sexlab.as_ref().unwrap();
                assert_eq!(
                    pending.actors,
                    [ActorId("20".into()), ActorId(0xff000010u32.to_string())]
                );
                let op = pending.id.clone();
                for status in ["running", case] {
                    assert_eq!(journal(&w), json!([]));
                    w.sexlab_event(
                        json!({"operation":op,"status":status})
                            .to_string()
                            .as_bytes(),
                    )
                    .unwrap();
                    present(&mut w, if status == "failed" { &["ok"] } else { &[] });
                }
            }
        }
        let expected = match case {
            "dismiss" => "skip",
            "stuck" => "failed",
            _ => case,
        };
        assert_eq!(journal(&w), json!([expected]), "{case}");
        assert!(w.quests.states["demo.meeting"].sampled_npcs.is_empty());
        assert!(w.pending_sexlab.is_none() && w.pending_travel.is_empty() && w.active.is_none());
        assert_eq!(w.resources.entries().count(), 0);
    }
}

#[test]
#[ignore = "native/check-release.ps1 supplies a fresh extracted editor ZIP"]
fn editor_export_persistent_actor() {
    thread_local! {
        static BLOCK:std::cell::Cell<u32>=const {std::cell::Cell::new(0)};
    }
    unsafe extern "C" fn host(cmd: u32, a: u32, b: u32, t: *const c_char, d: *const c_char) -> u32 {
        let ok = unsafe { shop_host(cmd, a, b, t, d) };
        if BLOCK.get() == cmd { 0 } else { ok }
    }
    let mut w = NativeScenes::default();
    let root = std::env::var_os("NTR_EDITOR_FIXTURE").unwrap();
    let errors = w.configure(Path::new(&root), host);
    assert!(errors.is_empty(), "{errors:?}");
    let calls = |cmd| {
        TEST_CALLS.with_borrow(|v| {
            v.iter()
                .filter(|x| x.0 == cmd)
                .map(|x| x.1)
                .collect::<Vec<_>>()
        })
    };
    let play = |w: &mut NativeScenes, key: &str| {
        w.tick(1, 0, 0., true, "zh-CN");
        assert!(w.quest_action(&format!("demo.resident:{key}"), "zh-CN"));
        present(w, &[]);
    };
    let finish = |w: &mut NativeScenes| {
        w.tick(1, 0, 0.02, true, "zh-CN");
        present(w, &[]);
        assert!(w.active.is_none());
    };
    play(&mut w, "talk");
    assert!(w.pending_choice.is_some() && calls(2).is_empty());
    present(&mut w, &["ok"]);
    play(&mut w, "invite");
    let saved = serde_json::to_vec(&w.save().unwrap()).unwrap();
    // Reload in the post-spawn delay: replay must rebind instead of placing a second copy.
    w.restore(&saved).unwrap();
    w.remap(&|old| (old == 0xff000010).then_some(0xff000020))
        .unwrap();
    present(&mut w, &[]);
    finish(&mut w);
    assert_eq!(calls(11), [0xff000020]);
    play(&mut w, "invite");
    finish(&mut w);
    assert!(w.purge_pack("demo.resident", false));
    assert!(w.purge_pack("demo.meeting", true));
    w.set_disabled_packs(&BTreeSet::from(["demo.resident".into()]), "zh-CN");
    w.cleanup_interrupted();
    w.set_disabled_packs(&BTreeSet::new(), "zh-CN");
    let saved = serde_json::to_vec(&w.save().unwrap()).unwrap();
    w.restore(&saved).unwrap();
    w.remap(&|old| (old == 0xff000020).then_some(0xff000030))
        .unwrap();
    play(&mut w, "talk");
    assert_eq!(calls(11), [0xff000020, 0xff000020, 0xff000030]);
    assert_eq!(calls(5), [0xff000030]);
    assert_eq!(
        w.save().unwrap()["quests"]["demo.resident"]["journal"],
        json!(["record"])
    );
    assert_eq!(calls(2), [95500]);
    assert!(calls(4).is_empty() && calls(42).is_empty());
    BLOCK.set(41);
    play(&mut w, "talk");
    assert!(w.pending_choice.is_some());
    present(&mut w, &["ok"]);
    assert_eq!(calls(5), [0xff000030]);
    play(&mut w, "invite");
    assert!(w.pending_choice.is_some());
    present(&mut w, &["ok"]);
    assert_eq!(calls(2).len(), 1);
    BLOCK.set(42);
    play(&mut w, "dismiss");
    assert!(w.quests.states["demo.resident"].sampled_npcs.is_empty());
    assert!(
        w.resources
            .entries()
            .any(|i| i.key.scope == "retiring:demo.resident")
    );
    play(&mut w, "invite");
    assert!(w.pending_choice.is_some());
    present(&mut w, &["ok"]);
    assert_eq!(calls(2).len(), 1);
    BLOCK.set(0);
    w.cleanup_interrupted();
    assert_eq!(w.resources.entries().count(), 0);
    assert!(calls(42).iter().all(|id| *id == 0xff000030));
    play(&mut w, "invite");
    finish(&mut w);
    assert!(w.purge_pack("demo.resident", true));
    assert_eq!(calls(42).last(), Some(&0xff000010));
    assert_eq!(w.resources.entries().count(), 0);
    // A failed mapping never grants permission to replace or delete the old reference.
    w.restore(&saved).unwrap();
    w.remap(&|_| None).unwrap();
    let deletes = calls(42);
    play(&mut w, "invite");
    assert!(w.pending_choice.is_some());
    present(&mut w, &["ok"]);
    assert!(w.purge_pack("demo.resident", true));
    assert_eq!(w.quarantine.len(), 1);
    assert_eq!(calls(2).len(), 2);
    assert_eq!(calls(42), deletes);
}

#[test]
fn beacon_pack_joins_across_load_respects_disable_and_recycles_letter() {
    unsafe extern "C" fn beacon_host(
        cmd: u32,
        a: u32,
        b: u32,
        t: *const c_char,
        d: *const c_char,
    ) -> u32 {
        let ok = unsafe { shop_host(cmd, a, b, t, d) };
        if cmd == 3 { 0xff000020 } else { ok }
    }
    let mut w = NativeScenes::default();
    let errors = w.configure(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../stories"),
        beacon_host,
    );
    assert!(errors.is_empty(), "{errors:?}");
    let tick = |w: &mut NativeScenes, h: f64| {
        w.tick_world(1, 2, true, h * w.options.multiplier, true, "en-US")
    };
    let action =
        |w: &mut NativeScenes, k: &str| w.quest_action(&format!("demo.beacon:{k}"), "en-US");
    let ui = |w: &NativeScenes| {
        let mut out = json!({"sections":[],"strings":{}});
        w.quest_settings(&mut out, "en-US");
        out.to_string()
    };
    tick(&mut w, 0.);
    assert!(action(&mut w, "send"));
    assert!(!action(&mut w, "send"));
    tick(&mut w, 1.);
    let saved = serde_json::to_vec(&w.save().unwrap()).unwrap();
    w.restore(&saved).unwrap();
    w.set_disabled_packs(&BTreeSet::from(["demo.beacon".into()]), "en-US");
    tick(&mut w, 5.);
    assert!(!ui(&w).contains("demo.beacon"));
    w.set_disabled_packs(&BTreeSet::new(), "en-US");
    tick(&mut w, 1.);
    assert_eq!(w.resources.entries().count(), 1);
    assert!(
        w.note(0xff000020, "en-US").unwrap()["body"]
            .as_str()
            .unwrap()
            .contains("refugees")
    );
    w.external_quest_event("demo.beacon|witness|confirm", "en-US")
        .unwrap();
    assert!(action(&mut w, "protect"));
    assert!(!action(&mut w, "publish"));
    assert!(ui(&w).contains("70.00"));
    w.cleanup_interrupted();
    assert_eq!(w.resources.entries().count(), 0);
    assert!(w.purge_pack("demo.beacon", true));
    tick(&mut w, 0.);
    assert!(action(&mut w, "send"));
    tick(&mut w, 3.);
    assert!(action(&mut w, "copy") && action(&mut w, "publish"));
    assert!(ui(&w).contains("15.00"));
}

#[test]
fn hundred_days_with_64_actors_and_daily_responses() {
    let (g, errors) = crate::game_graph::GameGraphs::scan(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packs"),
    );
    assert!(errors.is_empty());
    let mut sim = crate::simulation::Simulation::default();
    let mut profiles = ProfileStore::default();
    let opt = crate::simulation::Options {
        limit: 64,
        ..Default::default()
    };
    for i in 1..=64 {
        let key = ActorKey::parse(&format!("Skyrim.esm:{i:06X}")).unwrap();
        profiles.observe_eligible(key.clone()).unwrap();
        profiles.get_mut(&key).unwrap().stage = 2;
        assert!(sim.observe(
            &g,
            &key.stable_id(),
            true,
            BTreeSet::from(["manual_registration".into()]),
            BTreeSet::new(),
            None
        ));
    }
    let mut answered = 0;
    for day in 0..100 {
        sim.advance(&g, &profiles, 24., opt, |_| (259, 1), |_, _| true);
        let saved = serde_json::to_value(&sim).unwrap();
        for key in saved["pending"].as_object().unwrap().keys() {
            let id = key.parse().unwrap();
            let reply = ["ask", "stop", "ignore"][answered % 3];
            for choice in ["read", reply] {
                sim.settle(id, &g, &mut profiles, opt, choice, Some(choice));
            }
            answered += 1;
        }
        if day % 10 == 9 {
            sim = serde_json::from_slice(&serde_json::to_vec(&sim).unwrap()).unwrap();
        }
        assert!(sim.valid(&profiles));
        assert_eq!(sim.backlog(), 0.);
    }
    assert!(answered > 64);
    assert_eq!(sim.registered().count(), 64);
    let saved = serde_json::to_value(&sim).unwrap();
    assert_eq!(saved["clock"], 2400.);
    assert_eq!(saved["history"].as_array().unwrap().len(), 128);
    let mut total = 0;
    for actor in saved["actors"].as_object().unwrap().values() {
        let count: u64 = actor["edges"]
            .as_object()
            .unwrap()
            .values()
            .filter_map(|edge| edge["meetings"]["count"].as_u64())
            .sum();
        assert_eq!(actor["meetings"], count);
        total += count;
    }
    assert!(total > 128);
    assert_eq!(sim.visitors(&g, "zh-CN", true).len(), 16);
}

#[test]
fn developer_isolated_run() {
    let mut w = NativeScenes::default();
    assert!(
        w.configure(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packs"),
            shop_host
        )
        .is_empty()
    );
    let id = "skyrim.esm:0E1BA9";
    w.dev.targets.insert(id.into(), 924585);
    let before = w.save().unwrap();
    for test in [
        "24", "72", "meeting", "spawn", "reunion", "full", "pair", "fullPair",
    ] {
        let pair = matches!(test, "pair" | "fullPair");
        let mode = if test == "fullPair" { "full" } else { test };
        w.set_sexlab_enabled(pair);
        assert!(
            w.developer_test(mode, Some(id), pair, "zh-CN"),
            "{mode} {}",
            w.dev.result
        );
        if matches!(mode, "24" | "72" | "meeting") {
            continue;
        }
        present(&mut w, &[]);
        if pair {
            let op = w.pending_sexlab.as_ref().unwrap().id.clone();
            for status in ["running", "ended"] {
                w.sexlab_event(
                    json!({"operation":op,"status":status})
                        .to_string()
                        .as_bytes(),
                )
                .unwrap();
                present(&mut w, &[]);
            }
        }
        assert!(
            w.dev
                .result
                .starts_with(if mode == "reunion" { "PARTIAL" } else { "PASS" }),
            "{mode} {}",
            w.dev.result
        );
        assert_eq!(w.resources.entries().count(), 0);
        assert_eq!(
            before["simulation"]["pending"],
            w.save().unwrap()["simulation"]["pending"]
        );
    }
    for started in [false, true] {
        assert!(w.developer_test("full", Some(id), false, "zh-CN"));
        if started {
            w.tick(1, 0, 0., true, "zh-CN");
        }
        assert!(w.developer_test("clear", None, false, "zh-CN"));
        present(&mut w, &[]);
        assert!(!w.dev.running && w.active.is_none());
        assert_eq!(w.resources.entries().count(), 0);
    }
}

#[test]
fn visitor_journal_old_save_confirmation_and_reloads() {
    let mut w = shop_return(true);
    let target = "skyrim.esm:0E1BA9";
    let mut old = w.save().unwrap();
    let sim = &mut old["simulation"];
    for edge in sim["actors"][target]["edges"]
        .as_object_mut()
        .unwrap()
        .values_mut()
    {
        edge.as_object_mut().unwrap().remove("meetings");
    }
    for r in sim["rivals"].as_object_mut().unwrap().values_mut() {
        r.as_object_mut().unwrap().remove("wardrobe");
    }
    w.restore(old.to_string().as_bytes()).unwrap();
    assert!(
        w.visitors("zh-CN", false)
            .iter()
            .all(|v| v.subject != target)
    );
    let debug = w
        .visitors("zh-CN", true)
        .into_iter()
        .find(|v| v.subject == target)
        .unwrap();
    assert!(debug.partial && debug.count == 1);
    assert!(debug.diagnostics.unwrap().contains("待处理"));
    w.actor_snapshot(br#"[{"actor":"Skyrim.esm:0E1BA9","reference":924585,"distance":80,"eligible":true,"adultFemale":true,"potential":true,"locations":["LOC_WORK"]}]"#,true).unwrap();
    present(&mut w, &["read", "ask"]);
    for _ in 0..2 {
        let saved = w.save().unwrap();
        w.restore(saved.to_string().as_bytes()).unwrap();
        let known = w
            .visitors("zh-CN", false)
            .into_iter()
            .find(|v| v.subject == target)
            .unwrap();
        assert_eq!(known.name, debug.name);
        assert_eq!(known.count, 1);
        assert!(known.diagnostics.is_none());
        assert!(w.visitors("en-US",true).iter().any(|v|v.subject==target && v.diagnostics.as_ref().unwrap().contains("settled")));
    }
    w.set_disabled_packs(&BTreeSet::from(["ntr.relationships".into()]), "zh-CN");
    assert!(w.visitors("zh-CN", true).is_empty());
}

#[test]
fn visitor_outfit_survives_template_changes_and_ignore_is_private() {
    use framework_api::{content::Definition, resource::FormTemplate};
    let mut w = shop_return(true);
    let mut save = w.save().unwrap();
    let rival = save["simulation"]["pending"]
        .as_object()
        .unwrap()
        .values()
        .find(|e| e["actor"] == "skyrim.esm:0E1BA9")
        .unwrap()["rival"]
        .as_str()
        .unwrap()
        .to_string();
    let record = &mut save["simulation"]["rivals"][&rival];
    let template = record["template"].as_str().unwrap().to_string();
    record.as_object_mut().unwrap().remove("wardrobe");
    let item = FormTemplate {
        plugin: "Skyrim.esm".into(),
        form_id: 133542,
    };
    for (i, outfit) in [Some(vec![item.clone()]), Some(vec![]), None]
        .into_iter()
        .enumerate()
    {
        let Some(Definition::RivalTemplate(t)) = w.graphs.runtime.definitions.get_mut(&template)
        else {
            panic!()
        };
        t.outfit = outfit;
        w.restore(save.to_string().as_bytes()).unwrap();
        save = w.save().unwrap();
        assert_eq!(
            save["simulation"]["rivals"][&rival]["wardrobe"]["items"],
            json!([item]),
            "reload {i}"
        );
    }
    w.actor_snapshot(br#"[{"actor":"Skyrim.esm:0E1BA9","reference":924585,"distance":80,"eligible":true,"adultFemale":true,"potential":true,"locations":["LOC_WORK"]}]"#,true).unwrap();
    present(&mut w, &["read", "ignore"]);
    assert!(
        w.visitors("zh-CN", false)
            .iter()
            .all(|v| v.subject != "skyrim.esm:0E1BA9")
    );
    TEST_CALLS.with_borrow(|calls| {
        assert!(
            calls
                .iter()
                .any(|r| r.0 == 2 && r.3.ends_with("|133542:Skyrim.esm"))
        )
    });
}

#[test]
fn disabled_pack_keeps_old_unread_encounter_until_opt_in() {
    let mut w = shop_return(true);
    w.set_disabled_packs(&BTreeSet::from(["ntr.relationships".into()]), "zh-CN");
    present(&mut w, &[]);
    assert!(w.pending_choice.is_none() && w.active.is_none());
    assert_eq!(w.resources.entries().count(), 0);
    w.set_disabled_packs(&BTreeSet::new(), "zh-CN");
    present(&mut w, &[]);
    assert!(w.pending_choice.is_some());
    assert_eq!(w.resources.entries().count(), 1);
}

fn shop_return(legacy: bool) -> NativeScenes {
    let mut w = NativeScenes::default();
    let errors = w.configure(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packs"),
        shop_host,
    );
    assert!(errors.is_empty(), "{errors:?}");
    let row=br#"[{"actor":"Skyrim.esm:0E1BA9","reference":924585,"distance":80,"eligible":true,"adultFemale":true,"potential":true,"locations":["LOC_WORK"]}]"#;
    let fixture = std::env::var("NTR_REPLAY_JSON").ok().filter(|_| legacy);
    let data = if let Some(file) = fixture {
        std::fs::read(file).unwrap()
    } else {
        w.actor_snapshot(row, true).unwrap();
        present(&mut w, &["talk"]);
        w.actor_snapshot(b"[]", true).unwrap();
        w.tick(2, 0, 72., true, "zh-CN");
        let mut state = w.save().unwrap();
        let e = &mut state["simulation"]["pending"]["2"];
        assert_eq!(e["venue"], json!(["LOC_WORK"]));
        if legacy {
            e.as_object_mut().unwrap().remove("venue");
            e.as_object_mut().unwrap().remove("destination");
            e["versions"]["ntr.relationships"] = json!("1.0.1");
        }
        serde_json::to_vec(&state).unwrap()
    };
    w.restore(&data).unwrap();
    TEST_CALLS.with_borrow_mut(Vec::clear);
    w.actor_snapshot(row, true).unwrap();
    w
}

#[test]
fn appointments_wait_for_arrival_and_remember_the_last_conversation() {
    let (g, errors) = GameGraphs::scan(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packs"));
    assert!(errors.is_empty());
    let mut sim = crate::simulation::Simulation::default();
    let mut profiles = ProfileStore::default();
    let key = ActorKey::parse(KEY).unwrap();
    profiles.observe_eligible(key.clone()).unwrap();
    profiles.get_mut(&key).unwrap().stage = 2;
    let opt = crate::simulation::Options::default();
    let tags = BTreeSet::from(["manual_registration".into()]);
    assert!(sim.observe(&g, KEY, true, tags.clone(), BTreeSet::new(), None));
    let advance = |s: &mut crate::simulation::Simulation, p: &ProfileStore, h, cell| {
        s.advance(
            &g,
            p,
            h,
            opt,
            |_| (259, cell),
            |t, _| t.id == "ntr.relationships:merchant",
        )
    };
    for (index, cell) in [0x165b7, 0x165b8].into_iter().enumerate() {
        for _ in 0..300 {
            advance(&mut sim, &profiles, 1., cell);
            if !sim.itinerary(&g).is_empty() {
                break;
            }
        }
        assert_eq!(sim.itinerary(&g).len(), 1);
        let data = serde_json::to_value(&sim).unwrap();
        let (id, event) = data["pending"].as_object().unwrap().iter().next().unwrap();
        let id = id.parse().unwrap();
        assert_eq!(event["destination"], cell);
        let left = event["occurred"].as_f64().unwrap() - data["clock"].as_f64().unwrap();
        assert!((1. + index as f64 * 2. ..=2. + index as f64 * 2.).contains(&left));
        assert_eq!(data["actors"][KEY]["meetings"], index);
        assert!(sim.clue(id, &g).is_none());
        sim = serde_json::from_value(data.clone()).unwrap();
        sim.settle(id, &g, &mut profiles, opt, "read", Some("read"));
        assert!(!sim.meeting_open(id));
        for remap in [None, Some(cell + 10)] {
            let mut changed = sim.clone();
            changed.remap_destinations(&|_| remap);
            advance(&mut changed, &profiles, left, cell);
            assert!(changed.rival(id).is_none());
            let snapshot = serde_json::to_value(&changed).unwrap();
            assert_eq!(
                snapshot["rivals"][event["rival"].as_str().unwrap()]["busy_until"],
                0.
            );
            if event["source"] == "ntr.relationships:contact" {
                assert_eq!(
                    snapshot["journal"]["actors"][KEY]["values"]["ntr.relationships:missed"],
                    "yes"
                );
            }
            assert_eq!(
                serde_json::to_value(changed).unwrap()["actors"][KEY]["meetings"],
                index
            );
        }
        advance(&mut sim, &profiles, left, cell);
        assert!(sim.meeting_open(id));
        assert!(sim.itinerary(&g).is_empty());
        assert!(!sim.at_destination(id, cell + 1));
        advance(&mut sim, &profiles, 0., cell);
        assert_eq!(
            serde_json::to_value(&sim).unwrap()["actors"][KEY]["meetings"],
            index + 1
        );
        sim.observe(
            &g,
            KEY,
            true,
            tags.clone(),
            BTreeSet::from(["LOC_WORK".into()]),
            Some(16),
        );
        if index == 1 {
            let graph = sim.next(&g, &profiles, opt, None).unwrap().3;
            assert!(
                serde_json::to_string(&graph)
                    .unwrap()
                    .contains("openArrival")
            );
        }
        for reply in ["read", "ask"] {
            sim.settle(id, &g, &mut profiles, opt, reply, Some(reply));
        }
        assert_eq!(sim.visitors(&g, "zh-CN", false)[0].count, index as u64 + 1);
        sim.nearby.clear();
    }
}

unsafe extern "C" fn door_host(
    cmd: u32,
    a: u32,
    b: u32,
    text: *const c_char,
    detail: *const c_char,
) -> u32 {
    match cmd {
        29 => 0x1234,
        30 => 0x5678,
        _ => unsafe { shop_host(cmd, a, b, text, detail) },
    }
}
fn travel_reply(w: &mut NativeScenes, status: &str) {
    let op = w.visit.operation.clone().unwrap();
    let data = json!({"operation":op,"status":status,"displacement":384.0}).to_string();
    w.travel_event(data.as_bytes()).unwrap();
    assert!(w.travel_event(data.as_bytes()).is_err());
}

fn moving_target(w: &mut NativeScenes, distance: f64, reference: u32, remote: bool) {
    let row = json!([{"actor":"Skyrim.esm:0E1BA9","reference":reference,"distance":distance,
        "remote":remote,"eligible":true,"adultFemale":true,"potential":true,"locations":["LOC_WORK"]}]);
    w.actor_snapshot(row.to_string().as_bytes(), true).unwrap();
}

#[test]
fn full_verification_keeps_moving_target_after_entrance_without_granting_witness() {
    unsafe extern "C" fn unseen(
        cmd: u32,
        a: u32,
        b: u32,
        text: *const c_char,
        detail: *const c_char,
    ) -> u32 {
        if cmd == 32 {
            return 0;
        }
        unsafe { door_host(cmd, a, b, text, detail) }
    }
    let mut w = NativeScenes::default();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    assert!(w.configure(&root.join("packs"), unseen).is_empty());
    w.verification_root = root.join("docs/author/samples");
    let id = "skyrim.esm:0E1BA9";
    moving_target(&mut w, 601., 924585, false);
    assert!(!w.developer_test("full", Some(id), false, "zh-CN"));
    moving_target(&mut w, 600., 924585, false);
    assert!(w.developer_test("verify", Some(id), false, "zh-CN"));
    present(&mut w, &[]);
    moving_target(&mut w, 900., 924585, false);
    assert!(w.dev.targets.is_empty() && w.simulation.nearby.is_empty());
    travel_reply(&mut w, "completed");
    // alpha6 cancelled at "hello" after 20 ticks without a nearby match.
    for _ in 0..25 {
        w.tick(1, 0, 0., true, "zh-CN");
    }
    assert!(w.pending_dialogue.is_some() && w.dev.running);
    present(&mut w, &[]);
    assert!(w.visit.departing);
    travel_reply(&mut w, "completed");
    present(&mut w, &[]);
    assert!(w.dev.result.starts_with("PARTIAL"), "{}", w.dev.result);
    assert!(w.scene_target.is_none() && w.resources.entries().count() == 0);
    TEST_CALLS.with_borrow(|v| {
        for expected in [
            "state=continue distance=900",
            "PASS check=live.travel",
            "PASS check=live.captions",
            "SKIP check=live.visibility",
        ] {
            assert!(
                v.iter().any(|x| x.0 == 27 && x.3.contains(expected)),
                "{expected}"
            );
        }
        assert!(!v.iter().any(|x| x.3.contains("cancel=playerLeft")));
    });
}

#[test]
fn distant_subject_only_continues_the_bound_meeting_and_its_handoff() {
    let mut w = shop_return(true);
    w.native = Some(door_host);
    moving_target(&mut w, 900., 924585, false);
    present(&mut w, &[]);
    assert!(w.active.is_none() && w.visit.operation.is_none());
    moving_target(&mut w, 80., 924585, false);
    present(&mut w, &[]);
    moving_target(&mut w, 1400., 924585, false);
    travel_reply(&mut w, "completed");
    present(&mut w, &["read", "ask"]);
    assert!(w.visit.departing && w.simulation.nearby.is_empty());
    travel_reply(&mut w, "completed");
    present(&mut w, &[]);
    assert!(w.active.is_none() && w.resources.entries().count() == 0);
    assert!(
        w.interaction_rows("zh-CN")
            .iter()
            .all(|(k, _, _)| !k.starts_with("act:"))
    );
    TEST_CALLS.with_borrow(|v| assert_eq!(v.iter().filter(|x| x.0 == 2).count(), 1));
}

#[test]
fn extended_range_never_keeps_an_invalid_replaced_or_unloaded_target() {
    unsafe extern "C" fn unloaded(
        cmd: u32,
        a: u32,
        b: u32,
        text: *const c_char,
        detail: *const c_char,
    ) -> u32 {
        if cmd == 10 {
            return 0;
        }
        unsafe { door_host(cmd, a, b, text, detail) }
    }
    for case in [
        "distance", "remote", "replaced", "unloaded", "empty", "cell",
    ] {
        let mut w = shop_return(true);
        w.native = Some(door_host);
        assert!(w.developer_test("reunion", Some("skyrim.esm:0E1BA9"), false, "zh-CN"));
        present(&mut w, &[]);
        moving_target(&mut w, 900., 924585, false);
        travel_reply(&mut w, "completed");
        match case {
            "distance" => moving_target(&mut w, 1401., 924585, false),
            "remote" => moving_target(&mut w, 900., 924585, true),
            "replaced" => moving_target(&mut w, 900., 924586, false),
            "unloaded" => w.native = Some(unloaded),
            "empty" => w.actor_snapshot(b"[]", true).unwrap(),
            _ => {}
        }
        let cell = if case == "cell" { 2 } else { 1 };
        for _ in 0..19 {
            w.tick(cell, 0, 0., true, "zh-CN");
        }
        assert!(w.dev.running && w.pending_dialogue.is_none(), "{case}");
        w.tick(cell, 0, 0., true, "zh-CN");
        assert!(
            !w.dev.running && w.scene_target.is_none() && w.active.is_none(),
            "{case}"
        );
        assert_eq!(w.resources.entries().count(), 0);
    }
}

#[test]
fn visitor_walks_before_dialogue_and_leaves_before_cleanup() {
    let mut w = shop_return(true);
    w.native = Some(door_host);
    present(&mut w, &[]);
    assert!(w.pending_choice.is_none());
    TEST_CALLS.with_borrow(|v| {
        assert!(v.iter().any(|x| x.0 == 2 && x.2 == 0x1234));
        assert!(
            v.iter()
                .any(|x| x.0 == 19 && x.1 == 0xff000010 && x.2 == 924585)
        );
        assert!(!v.iter().any(|x| x.0 == 11));
    });
    travel_reply(&mut w, "completed");
    present(&mut w, &["read", "ask"]);
    assert!(w.visit.departing);
    assert_eq!(w.resources.entries().count(), 1);
    TEST_CALLS.with_borrow(|v| {
        assert_eq!(v.iter().filter(|x| x.0 == 2).count(), 1);
        // The second scene must bind the same door-spawned actor again for
        // its conversation, not silently take the single-speaker fallback.
        assert!(v.iter().any(|x| x.0 == 11 && x.1 == 0xff000010));
        assert!(v.iter().any(|x| x.0 == 19 && x.2 == 0x5678));
        assert!(!v.iter().any(|x| x.0 == 4));
    });
    travel_reply(&mut w, "completed");
    present(&mut w, &[]);
    assert_eq!(w.resources.entries().count(), 0);
}
#[test]
fn alternate_exit_uses_one_new_operation_and_does_not_spawn_again() {
    unsafe extern "C" fn alternate(
        cmd: u32,
        a: u32,
        b: u32,
        text: *const c_char,
        detail: *const c_char,
    ) -> u32 {
        if cmd == 30 && unsafe { *detail } != 0 {
            return 0x5679;
        }
        unsafe { door_host(cmd, a, b, text, detail) }
    }
    let mut w = shop_return(true);
    w.native = Some(alternate);
    present(&mut w, &[]);
    w.names.insert("skyrim.esm:0E1BA9".into(), "Jenassa".into());
    moving_target(&mut w, 900., 924585, false);
    assert_eq!(w.names["skyrim.esm:0E1BA9"], "Jenassa");
    travel_reply(&mut w, "completed");
    present(&mut w, &["read", "ask"]);
    travel_reply(&mut w, "stuck");
    assert!(w.visit.reroute);
    w.tick(1, 0, 0., true, "zh-CN");
    assert_eq!(w.visit.exit, 0x5679);
    travel_reply(&mut w, "completed");
    w.tick(1, 0, 0., true, "zh-CN");
    assert_eq!(w.resources.entries().count(), 0);
    TEST_CALLS.with_borrow(|v| assert_eq!(v.iter().filter(|x| x.0 == 2).count(), 1));
}
#[test]
fn route_test_needs_motion_and_releases_after_exit_callback() {
    for (distance, status, expected) in [
        (0.0, "completed", "PARTIAL"),
        (360.0, "completed", "PASS"),
        (360.0, "stuck", "FAIL"),
    ] {
        let mut w = shop_return(true);
        w.native = Some(door_host);
        let id = "skyrim.esm:0E1BA9";
        w.dev.targets.insert(id.into(), 924585);
        assert!(w.developer_test("reunion", Some(id), true, "zh-CN"));
        present(&mut w, &[]);
        travel_reply(&mut w, "completed");
        present(&mut w, &[]);
        assert!(w.visit.departing && w.pending_sexlab.is_none());
        assert_eq!(w.resources.entries().count(), 1);
        let op = w.visit.operation.clone().unwrap();
        let data = json!({"operation":op,"status":status,"displacement":distance}).to_string();
        w.travel_event(data.as_bytes()).unwrap();
        assert_eq!(w.resources.entries().count(), 1);
        w.tick(1, 0, 0., true, "zh-CN");
        assert_eq!(w.resources.entries().count(), 0);
        assert!(w.dev.result.starts_with(expected), "{}", w.dev.result);
        assert!(w.verification.is_none());
    }
}
#[test]
fn verify_in_game_checks_log_once_after_cleanup_and_fail_on_cancel() {
    let mut w = NativeScenes::default();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    assert!(w.configure(&root.join("packs"), door_host).is_empty());
    w.verification_root = root.join("docs/author/samples");
    let target = "skyrim.esm:0E1BA9";
    w.dev.targets.insert(target.into(), 924585);
    w.set_sexlab_enabled(true);
    for cancel in [false, true] {
        TEST_CALLS.with_borrow_mut(Vec::clear);
        assert!(w.developer_test("verify", Some(target), true, "zh-CN"));
        assert!(!w.developer_test("verify", Some(target), true, "zh-CN"));
        if cancel {
            assert!(w.developer_test("clear", None, false, "zh-CN"));
            assert!(w.dev.result.starts_with("FAIL"));
        } else {
            present(&mut w, &[]);
            travel_reply(&mut w, "completed");
            present(&mut w, &[]);
            let op = w.pending_sexlab.as_ref().unwrap().id.clone();
            for status in ["running", "ended"] {
                w.sexlab_event(
                    json!({"operation":op,"status":status})
                        .to_string()
                        .as_bytes(),
                )
                .unwrap();
                present(&mut w, &[]);
            }
            assert!(w.visit.departing && w.verification.is_some());
            travel_reply(&mut w, "completed");
            w.cleanup_interrupted();
            w.check_test_cleanup();
            assert!(w.dev.result.starts_with("PARTIAL"), "{}", w.dev.result);
            TEST_CALLS.with_borrow(|v| {
                assert!(v.iter().any(|x| x.3.contains("PASS check=live.sexlab")));
                assert!(v.iter().any(|x| x.3.contains("PASS check=live.cleanup")));
                assert!(v.iter().any(|x| x.3.contains("PASS check=live.travel")));
            });
        }
        assert!(w.verification.is_none());
        assert_eq!(w.resources.entries().count(), 0);
        TEST_CALLS.with_borrow(|v| {
            assert_eq!(
                v.iter()
                    .filter(|x| {
                        x.0 == 27
                            && x.3.contains("elapsed_ms=")
                            && matches!(
                                x.3.split_whitespace().nth(1),
                                Some("PASS" | "PARTIAL" | "FAIL")
                            )
                    })
                    .count(),
                1
            )
        });
    }
}
#[test]
fn one_click_reunion_tests_both_legs_without_changing_real_events() {
    let mut w = shop_return(true);
    w.native = Some(door_host);
    let before = w.save().unwrap();
    let id = "skyrim.esm:0E1BA9";
    w.dev.targets.insert(id.into(), 924585);
    assert!(w.developer_test("full", Some(id), false, "zh-CN"));
    for _ in 0..2 {
        present(&mut w, &[]);
        travel_reply(&mut w, "completed");
    }
    w.cleanup_interrupted();
    w.check_test_cleanup();
    assert!(
        w.dev.result.contains("进出场 2/2") && w.dev.result.starts_with("PASS"),
        "{}",
        w.dev.result
    );
    assert_eq!(
        w.save().unwrap()["simulation"]["pending"],
        before["simulation"]["pending"]
    );
}

#[test]
fn change_of_cell_stops_the_entrance_and_rejects_late_callbacks() {
    let mut w = shop_return(true);
    w.native = Some(door_host);
    present(&mut w, &[]);
    let op = w.visit.operation.clone().unwrap();
    assert!(
        w.save().unwrap()["checkpoints"]
            .as_object()
            .unwrap()
            .is_empty()
    );
    w.tick(2, 0, 0., true, "zh-CN");
    assert!(w.visit.operation.is_none());
    assert!(
        w.travel_event(
            json!({"operation":op,"status":"completed"})
                .to_string()
                .as_bytes()
        )
        .is_err()
    );
    TEST_CALLS.with_borrow(|v| assert!(v.iter().any(|x| x.0 == 20 && x.3 == op)));
    assert_eq!(w.resources.entries().count(), 0);
}
#[test]
fn interrupted_entrance_keeps_clue_without_replaying_walk() {
    for status in ["stuck", "timeout", "stopped", "failed"] {
        let mut w = shop_return(true);
        w.native = Some(door_host);
        present(&mut w, &[]);
        travel_reply(&mut w, status);
        present(&mut w, &["read", "ask"]);
        assert_eq!(w.resources.entries().count(), 0);
        assert_eq!(w.visitors("zh-CN", false)[0].count, 1);
        TEST_CALLS.with_borrow(|v| assert_eq!(v.iter().filter(|x| x.0 == 19).count(), 1));
    }
}
#[test]
fn legacy_shop_reuses_one_visitor_for_two_actor_subtitles() {
    let mut w = shop_return(true);
    w.set_sexlab_enabled(true);
    present(&mut w, &[]);
    assert!(w.pending_choice.is_some());
    assert_eq!(w.resources.entries().count(), 1);
    w.finish_choice(Some("read".into())).unwrap();
    present(&mut w, &["test"]);
    let op = w.pending_sexlab.as_ref().expect("pair requested");
    assert_eq!(
        op.actors,
        vec![ActorId("924585".into()), ActorId(0xff000010u32.to_string())]
    );
    let id = op.id.clone();
    TEST_CALLS.with_borrow(|v| assert!(!v.iter().any(|x| x.3.contains("演出中"))));
    let send = |w: &mut NativeScenes, status: &str| {
        w.sexlab_event(
            json!({"operation":id,"status":status})
                .to_string()
                .as_bytes(),
        )
        .unwrap()
    };
    send(&mut w, "running");
    present(&mut w, &[]);
    assert!(w.pending_sexlab.is_some());
    assert_eq!(w.resources.entries().count(), 1);
    send(&mut w, "ended");
    present(&mut w, &[]);
    assert!(w.pending_sexlab.is_none());
    assert_eq!(w.resources.entries().count(), 0);
    TEST_CALLS.with_borrow(|v| {
        for cmd in [2, 4, 15] {
            assert_eq!(v.iter().filter(|x| x.0 == cmd).count(), 1);
        }
        let speakers: Vec<_> = v
            .iter()
            .filter(|x| x.0 == 11 && x.3.contains("演出"))
            .map(|x| x.1)
            .collect();
        assert_eq!(speakers, [924585, 0xff000010, 924585]);
    });
}

#[test]
fn expired_shop_encounter_and_disabled_test_do_not_spawn() {
    let mut w = shop_return(false);
    present(&mut w, &["read", "test"]);
    TEST_CALLS.with_borrow(|v| {
        assert!(!v.iter().any(|x| matches!(x.0, 2 | 15)));
        assert!(v.iter().any(|x| x.0 == 0 && x.3.contains("SexLab")));
    });
}

#[test]
fn journal_hides_unconfirmed_guests_and_diagnostics_are_read_only() {
    let mut w = shop_return(true);
    let id = "skyrim.esm:0E1BA9";
    let row = json!([{"actor":id,"reference":924585,"name":"Jenassa","distance":80,"eligible":true,"adultFemale":true,"potential":true,"locations":["LOC_WORK"]}]);
    w.actor_snapshot(row.to_string().as_bytes(), true).unwrap();
    let before = w.save().unwrap();
    let archive = w.story_rows("zh-CN", false);
    assert!(
        archive
            .iter()
            .any(|(name, line)| name == "Jenassa" && line.contains("已体验"))
    );
    assert!(!archive.iter().any(|(_, line)| line.contains("已确认访客")));
    let reasons = w.trigger_rows(Some(id), true);
    assert!(
        reasons
            .iter()
            .any(|(name, line)| name.ends_with(":contact") && line.contains("已有待处理事件"))
    );
    assert_eq!(before, w.save().unwrap());
    present(&mut w, &["read", "ask"]);
    w.actor_snapshot(b"[]", true).unwrap();
    assert!(
        w.story_rows("en-US", false)
            .iter()
            .any(|(name, line)| name == "Jenassa" && line.contains("Confirmed guest"))
    );
    w.set_disabled_packs(&BTreeSet::from(["ntr.relationships".into()]), "zh-CN");
    assert!(w.story_rows("zh-CN", false).is_empty());
    assert!(
        w.trigger_rows(Some(id), true)
            .iter()
            .any(|(_, s)| s.contains("未启用"))
    );
    w.reset();
    assert!(w.archive_names.is_empty());
}
#[test]
fn verification_records_slow_exit_without_losing_success() {
    let mut w = shop_return(true);
    w.native = Some(door_host);
    assert!(w.developer_test("reunion", Some("skyrim.esm:0E1BA9"), false, "zh-CN"));
    present(&mut w, &[]);
    travel_reply(&mut w, "completed");
    present(&mut w, &[]);
    let payload = json!({"operation":w.visit.operation,"status":"completed","displacement":622.8,"elapsed_ms":73256,"retries":1,"detours":1,"conflict":true});
    w.travel_event(payload.to_string().as_bytes()).unwrap();
    w.tick(1, 0, 0., true, "zh-CN");
    assert!(
        w.dev.result.starts_with("PASS") && w.dev.result.contains("质量告警 4"),
        "{}",
        w.dev.result
    );
}
#[test]
fn shop_normal_choice_never_starts_test() {
    let mut w = shop_return(true);
    w.set_sexlab_enabled(true);
    present(&mut w, &["read", "ignore"]);
    TEST_CALLS.with_borrow(|v| {
        assert!(!v.iter().any(|x| x.0 == 15));
        for cmd in [2, 4] {
            assert_eq!(v.iter().filter(|x| x.0 == cmd).count(), 1);
        }
    });
}

#[test]
fn shop_failed_start_releases_guest_without_playback_subtitles() {
    let mut w = shop_return(true);
    w.set_sexlab_enabled(true);
    present(&mut w, &["read", "test"]);
    let id = &w.pending_sexlab.as_ref().unwrap().id;
    w.sexlab_event(
        json!({"operation":id,"status":"failed"})
            .to_string()
            .as_bytes(),
    )
    .unwrap();
    present(&mut w, &[]);
    assert!(w.pending_sexlab.is_none());
    assert_eq!(w.resources.entries().count(), 0);
    TEST_CALLS.with_borrow(|v| {
        assert!(!v.iter().any(|x| x.0 == 11 && x.3.contains("演出")));
        assert_eq!(v.iter().filter(|x| x.0 == 25).count(), 2);
    });
}
unsafe extern "C" fn host(cmd: u32, _: u32, _: u32, _: *const c_char, _: *const c_char) -> u32 {
    if cmd == 2 { 0xff000010 } else { 1 }
}
fn world() -> NativeScenes {
    let mut w = NativeScenes::default();
    let errors = w.configure(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/samples"),
        host,
    );
    assert!(errors.is_empty(), "{errors:?}");
    w
}
fn visit(w: &mut NativeScenes) {
    w.actor_snapshot(br#"[{"actor":"Skyrim.esm:000010","reference":16,"distance":100,"eligible":false,"adultFemale":true,"potential":true,"locations":["LOC_INN"]}]"#,true).unwrap();
}
fn author_samples(enabled: &[&str]) -> NativeScenes {
    let mut w = NativeScenes::default();
    let errors = w.configure(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/author/samples"),
        shop_host,
    );
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(w.graphs.packages.len(), 6);
    let disabled = w
        .graphs
        .packages
        .keys()
        .filter(|id| !enabled.contains(&id.as_str()))
        .cloned()
        .collect();
    w.set_disabled_packs(&disabled, "zh-CN");
    visit(&mut w);
    w
}
#[test]
fn renamed_pack_and_new_version_load_without_original_and_route_visitors() {
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packs/ntr.relationships");
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target")
        .join(format!("pack-rename-{}", std::process::id()));
    let destination = root.join("author.elsewhere");
    std::fs::create_dir_all(&destination).unwrap();
    for file in std::fs::read_dir(source).unwrap() {
        let file = file.unwrap();
        let json = std::fs::read_to_string(file.path())
            .unwrap()
            .replace("ntr.relationships", "author.elsewhere")
            .replace("1.2.0", "2.3.4");
        std::fs::write(destination.join(file.file_name()), json).unwrap();
    }
    let mut w = NativeScenes::default();
    let errors = w.configure(&root, door_host);
    std::fs::remove_dir_all(root).unwrap();
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(w.test_pack(), Some("author.elsewhere"));
    let row=br#"[{"actor":"Skyrim.esm:000010","reference":16,"distance":80,"eligible":true,"adultFemale":true,"potential":true,"locations":["LOC_WORK"]}]"#;
    w.actor_snapshot(row, true).unwrap();
    present(&mut w, &["talk"]);
    assert!(w.interact(&format!("act:author.elsewhere:inquire|{KEY}")));
    present(&mut w, &["share"]);
    w.actor_snapshot(b"[]", true).unwrap();
    for _ in 0..80 {
        w.tick(1, 0, 1., true, "zh-CN");
        if !w.itinerary().is_empty() {
            break;
        }
    }
    assert_eq!(w.itinerary().len(), 1);
    assert!(
        w.interaction_rows("zh-CN")
            .iter()
            .any(|(_, v, _)| v.contains("约定"))
    );
    w.actor_snapshot(row, true).unwrap();
    w.tick(1, 0, 2., true, "zh-CN");
    present(&mut w, &[]);
    travel_reply(&mut w, "completed");
    present(&mut w, &[]);
    let (event, _) = w.visit.visible_since.unwrap();
    w.visit.visible_since = Some((
        event,
        std::time::Instant::now() - std::time::Duration::from_secs(2),
    ));
    present(&mut w, &["read", "ask"]);
    assert!(w.visit.departing);
    travel_reply(&mut w, "completed");
    present(&mut w, &[]);
    assert!(
        w.interaction_rows("zh-CN")
            .iter()
            .any(|(k, _, _)| k.contains("author.elsewhere:followup"))
    );
    let data = w.save().unwrap();
    assert_eq!(
        data["simulation"]["journal"]["actors"][KEY]["witnessed"][0],
        "author.elsewhere:contact"
    );
}
#[test]
fn recurring_venue_window_survives_reload_and_closes_at_boundary() {
    let mut w = author_samples(&["demo.investigate"]);
    let id = "demo.investigate:track";
    w.graphs
        .packages
        .get_mut("demo.investigate")
        .unwrap()
        .story
        .rules
        .get_mut(id)
        .unwrap()
        .schedule = Some(
        serde_json::from_value(
            json!({"everyHours":6,"offsetHours":1,"windowHours":2,"venues":["LOC_INN"]}),
        )
        .unwrap(),
    );
    let key = format!("act:{id}|{KEY}");
    assert!(!w.interact(&key));
    w.tick(1, 0, 1., true, "zh-CN");
    assert!(w.interact(&key));
    present(&mut w, &[]);
    w.set_repeats(&BTreeSet::from(["demo.investigate".into()]));
    w.restore(w.save().unwrap().to_string().as_bytes()).unwrap();
    visit(&mut w);
    assert!(!w.interact(&key));
    w.tick(1, 0, 2., true, "zh-CN");
    assert!(!w.interact(&key));
    w.tick(1, 0, 4., true, "zh-CN");
    assert!(w.interact(&key));
}
#[test]
fn inn_night_routes_resume_and_record_only_the_chosen_ending() {
    let key = |id: &str| format!("act:ntr.inn.night:{id}|{KEY}");
    let play = |w: &mut NativeScenes, id: &str, choices: &[&str]| {
        assert!(
            w.interact(&key(id)),
            "{id}: {:?}",
            w.interaction_rows("en-US")
        );
        present(w, choices);
    };
    for (branch, decision, sexlab) in [
        ("trust", "accept", false),
        ("trust", "doubt", false),
        ("press", "done", false),
        ("leave", "close", false),
        ("watch", "forgive", false),
        ("interrupt", "break", false),
        ("watch", "silent", true),
        ("watch", "break", true),
    ] {
        let mut w = NativeScenes::default();
        let errors = w.configure(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packs"),
            shop_host,
        );
        assert!(errors.is_empty(), "{errors:?}");
        w.set_disabled_packs(&BTreeSet::from(["ntr.relationships".into()]), "zh-CN");
        visit(&mut w);
        assert!(
            w.interaction_rows("en-US")
                .iter()
                .any(|(_, t, _)| t.contains("An unfamiliar scent"))
        );
        assert!(!w.interact(&key("confront")));
        if decision == "accept" {
            play(&mut w, "discover", &["next", "ignore"]);
            assert!(!w.interact(&key("confront")));
            w.tick(1, 0, 1., true, "zh-CN");
            present(&mut w, &["next", "note"]);
        } else {
            play(&mut w, "discover", &["next", "note"]);
        }
        assert!(!w.interact(&key("discover")));
        let route = if matches!(branch, "trust" | "press") {
            branch
        } else {
            "investigate"
        };
        if decision == "doubt" {
            play(&mut w, "confront", &["next"]);
            w.finish_choice(None).unwrap();
            present(&mut w, &[]);
            assert!(!w.interact(&key("trustReturn")));
            w.tick(1, 0, 1., true, "zh-CN");
            present(&mut w, &["next", route]);
        } else {
            play(&mut w, "confront", &["next", route]);
        }
        w.restore(w.save().unwrap().to_string().as_bytes()).unwrap();
        visit(&mut w);
        let ending = match branch {
            "trust" => {
                assert!(!w.interact(&key("trustReturn")));
                w.tick(1, 0, 3., true, "zh-CN");
                play(&mut w, "trustReturn", &["listen", "next", decision]);
                "trustReturn"
            }
            "press" => {
                assert!(!w.interact(&key("pressReturn")));
                w.tick(1, 0, 48., true, "zh-CN");
                play(&mut w, "pressReturn", &["next", "next", "done"]);
                "pressReturn"
            }
            _ => {
                assert!(!w.interact(&key("meeting")));
                play(&mut w, "investigate", &["search", "next", "read", "done"]);
                w.set_sexlab_enabled(sexlab);
                if branch == "leave" {
                    play(&mut w, "meeting", &["approach", "leave", "leave"]);
                    assert!(!w.interact(&key("aftermath")));
                    play(&mut w, "departure", &["close"]);
                    "departure"
                } else {
                    play(&mut w, "meeting", &["approach", "open", branch]);
                    if sexlab {
                        assert!(w.pending_sexlab.is_none());
                        w.tick(1, 0, 0.02, true, "zh-CN");
                        present(&mut w, &[]);
                        let op = w.pending_sexlab.as_ref().unwrap().id.clone();
                        assert_eq!(w.resources.entries().count(), 1);
                        for status in if decision == "silent" {
                            vec!["running", "ended"]
                        } else {
                            vec!["failed"]
                        } {
                            w.sexlab_event(
                                json!({"operation":op,"status":status})
                                    .to_string()
                                    .as_bytes(),
                            )
                            .unwrap();
                            present(&mut w, &[]);
                        }
                    }
                    present(&mut w, &[branch]);
                    assert_eq!(w.resources.entries().count(), 0);
                    assert!(!w.interact(&key("aftermath")));
                    w.tick(1, 0, 2., true, "zh-CN");
                    play(&mut w, "aftermath", &["next", "next", decision, decision]);
                    "aftermath"
                }
            }
        };
        let saved = w.save().unwrap();
        assert_eq!(
            saved["simulation"]["journal"]["actors"][KEY]["results"]
                [format!("ntr.inn.night:{ending}")],
            decision
        );
        assert_eq!(
            format!("{:?}", w.story_rows("zh-CN", false))
                .matches("达成结局")
                .count(),
            1
        );
        assert!(
            !w.interaction_rows("en-US")
                .iter()
                .any(|(id, _, _)| id.starts_with("act:ntr.inn.night:"))
        );
        assert!(w.purge_pack("ntr.inn.night", true));
        assert!(w.interact(&key("discover")));
    }
}
#[test]
fn letters_both_endings_reload_and_delayed_outcomes() {
    unsafe extern "C" fn skilled(
        cmd: u32,
        a: u32,
        b: u32,
        t: *const c_char,
        d: *const c_char,
    ) -> u32 {
        if cmd == 37 {
            return 0x80000000 | 45;
        }
        unsafe { shop_host(cmd, a, b, t, d) }
    }
    for (choice, wait, ending, reply) in [
        ("trust", 1., "quiet", "reply"),
        ("press", 48., "rush", "file"),
    ] {
        let mut w = NativeScenes::default();
        let errors = w.configure(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../stories"),
            if choice == "trust" {
                skilled
            } else {
                shop_host
            },
        );
        assert!(errors.is_empty(), "{errors:?}");
        let sample = |w: &mut NativeScenes| {
            w.actor_snapshot(json!([{"actor":"Skyrim.esm:0E1BA9","name":"简拉萨","reference":924585,"distance":80,"eligible":true,"adultFemale":true,"potential":true}]).to_string().as_bytes(),true).unwrap()
        };
        let key = |id: &str| format!("act:demo.letters:{id}|skyrim.esm:0E1BA9");
        sample(&mut w);
        assert!(!w.interact(&key("ask")));
        TEST_CALLS.with_borrow_mut(Vec::clear);
        assert!(w.interact(&key("open")));
        present(&mut w, &["read"]);
        TEST_CALLS.with_borrow(|calls| {
            assert!(calls.iter().any(|c| c.0 == 1
                && c.3.contains("简拉萨把一封")
                && !c.3.contains("{subject.name}")))
        });
        assert!(format!("{:?}", w.story_rows("en-US", false)).contains("Evidence:"));
        assert!(w.interact(&key("ask")));
        present(&mut w, &[choice]);
        TEST_CALLS.with_borrow(|calls| {
            assert_eq!(
                calls.iter().any(|c| c.0 == 0 && c.3.contains("锤柄背面")),
                choice == "trust"
            )
        });
        w.restore(w.save().unwrap().to_string().as_bytes()).unwrap();
        sample(&mut w);
        assert!(!w.interact(&key(ending)));
        w.tick(1, 0, wait, true, "zh-CN");
        assert!(!w.interact(&key(if ending == "quiet" { "rush" } else { "quiet" })));
        assert!(w.interact(&key(ending)));
        present(&mut w, &[reply]);
        assert!(!w.interact(&key(ending)));
        assert!(format!("{:?}", w.story_rows("zh-CN", false)).contains("达成结局"));
        assert!(w.purge_pack("demo.letters", false));
        assert!(!w.interact(&key("open")));
        assert!(w.purge_pack("demo.letters", true));
        w.restore(w.save().unwrap().to_string().as_bytes()).unwrap();
        sample(&mut w);
        assert!(!format!("{:?}", w.story_rows("en-US", false)).contains("Evidence:"));
        for id in ["ask", "quiet", "rush"] {
            assert!(!w.interact(&key(id)));
        }
        assert!(w.interact(&key("open")));
    }
}
#[test]
fn evidence_gates_investigation_without_leaking_private_beliefs() {
    let mut w = author_samples(&["demo.investigate"]);
    let p = w.graphs.packages.get_mut("demo.investigate").unwrap();
    p.story.records=serde_json::from_value(json!({
        "demo.investigate:stage":{"kind":"evidence","confidence":80,"ttlHours":2,"labels":{"tracks":"trackScene"}},
        "demo.investigate:secret":{"kind":"belief"}
    })).unwrap();
    p.story
        .rules
        .get_mut("demo.investigate:track")
        .unwrap()
        .outcomes
        .get_mut("done")
        .unwrap()
        .push(
            serde_json::from_value(json!({"key":"demo.investigate:secret","value":"hidden-name"}))
                .unwrap(),
        );
    p.story
        .rules
        .get_mut("demo.investigate:ask")
        .unwrap()
        .requires = Some(
        serde_json::from_value(json!({"evidence":{"key":"demo.investigate:stage","min":80}}))
            .unwrap(),
    );
    let offers = |w: &NativeScenes| {
        w.interaction_rows("zh-CN")
            .iter()
            .any(|(k, _, _)| k.contains(":ask|"))
    };
    assert!(!offers(&w));
    assert!(w.interact(&format!("act:demo.investigate:track|{KEY}")));
    present(&mut w, &[]);
    let saved = w.save().unwrap();
    w.restore(saved.to_string().as_bytes()).unwrap();
    visit(&mut w);
    let rows = format!("{:?}", w.story_rows("zh-CN", false));
    assert!(offers(&w) && rows.contains("80/100") && !rows.contains("hidden-name"));
    w.tick(1, 0, 2., true, "zh-CN");
    assert!(!offers(&w));
    assert!(!format!("{:?}", w.story_rows("zh-CN", false)).contains("80/100"));
}
#[test]
fn author_story_choices_reload_cross_pack_and_three_controls() {
    let mut w = author_samples(&["demo.mystery", "demo.news", "demo.investigate"]);
    let key = |script: &str| format!("act:demo.{script}|{KEY}");
    let show = |w: &NativeScenes, script: &str| {
        w.interaction_rows("zh-CN")
            .iter()
            .any(|(k, _, b)| *b && *k == key(script))
    };
    assert!(!show(&w, "news:news"));
    assert!(!w.interact(&key("mystery:choose")));
    assert!(w.interact(&key("mystery:search")));
    assert!(!w.interact(&key("mystery:search")));
    present(&mut w, &[]);
    assert!(w.interact(&key("mystery:choose")));
    present(&mut w, &["yes"]);
    assert!(show(&w, "mystery:return"));
    assert!(!show(&w, "mystery:keep"));
    assert!(w.interact(&key("mystery:return")));
    present(&mut w, &[]);
    assert!(show(&w, "news:news"));
    assert!(w.interact(&key("investigate:track")));
    present(&mut w, &[]);
    assert!(w.purge_pack("demo.mystery", false));
    assert_eq!(
        w.save().unwrap()["simulation"]["history"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert!(w.maintain_events(Some("demo.mystery")));
    assert!(w.maintain_events(None));
    let saved = w.save().unwrap();
    w.restore(saved.to_string().as_bytes()).unwrap();
    visit(&mut w);
    assert!(show(&w, "mystery:search"));
    assert!(show(&w, "news:news"));
    w.set_disabled_packs(&BTreeSet::from(["demo.mystery".into()]), "zh-CN");
    assert!(!show(&w, "news:news"));
    w.set_disabled_packs(&BTreeSet::new(), "zh-CN");
    assert!(w.purge_pack("demo.mystery", true));
    assert!(!show(&w, "news:news"));
    assert!(show(&w, "investigate:ask"));
    assert!(show(&w, "mystery:search"));
    assert!(!show(&w, "mystery:choose"));
}
#[test]
fn interrupted_action_unlocks_alternative_without_completion() {
    let mut w = author_samples(&["demo.mystery"]);
    assert!(w.interact(&format!("act:demo.mystery:search|{KEY}")));
    assert!(w.simulation.interrupt(1, &w.graphs, "cancelled"));
    assert!(!w.simulation.interrupt(1, &w.graphs, "cancelled"));
    assert!(w.interact(&format!("act:demo.mystery:retry|{KEY}")));
    present(&mut w, &[]);
    assert!(w.interact(&format!("act:demo.mystery:choose|{KEY}")));
    present(&mut w, &["no"]);
    assert!(w.interact(&format!("act:demo.mystery:keep|{KEY}")));
}
#[test]
fn author_visitor_recalled_after_history_cleanup_and_witness_once() {
    let mut w = author_samples(&["demo.visit"]);
    let advance = |w: &mut NativeScenes, h| {
        w.simulation.advance(
            &w.graphs,
            &w.profiles,
            h,
            w.options,
            |_| (259, 1),
            |_, _| true,
        )
    };
    w.actor_snapshot(b"[]", true).unwrap();
    advance(&mut w, 4.);
    let save = w.save().unwrap();
    let first = &save["simulation"]["pending"]["1"];
    assert_eq!(first["source"], "demo.visit:first");
    assert_eq!(first["duration"], 3.);
    advance(&mut w, 2.);
    assert!(w.simulation.witness(1, &w.graphs));
    assert!(!w.simulation.witness(1, &w.graphs));
    w.simulation.settle(
        1,
        &w.graphs,
        &mut w.profiles,
        w.options,
        "read",
        Some("read"),
    );
    assert!(w.maintain_events(None));
    advance(&mut w, 12.);
    let next = w.save().unwrap();
    let again = &next["simulation"]["pending"]["2"];
    assert_eq!(again["source"], "demo.visit:again");
    assert_eq!(again["rival"], first["rival"]);
    assert_eq!(
        next["simulation"]["journal"]["actors"][KEY]["pools"]["demo.visit:road"][0],
        2
    );
}
fn trip(hours: f64) -> NativeScenes {
    let mut w = world();
    visit(&mut w);
    w.tick(1, 0, 0., true, "zh-CN");
    w.actor_snapshot(b"[]", true).unwrap();
    w.tick(2, 0, hours, true, "zh-CN");
    assert!(w.active.is_none());
    w
}

#[test]
fn return_interval_counts_once_even_after_reload() {
    let mut w = trip(4.);
    let state = w.save().unwrap();
    w.restore(state.to_string().as_bytes()).unwrap();
    w.actor_snapshot(br#"[{"actor":"Skyrim.esm:000010","reference":16,"distance":100,"eligible":false,"adultFemale":true,"potential":true,"locations":["LOC_HOME"]}]"#,true).unwrap();
    w.tick(1, 0, 20., true, "zh-CN");
    let saved = w.save().unwrap();
    assert_eq!(saved["simulation"]["actors"][KEY]["meetings"], 1);
    assert_eq!(saved["simulation"]["actors"][KEY]["absent"], 0.);
}

#[test]
fn bundled_pack_introduction_meeting_and_intervention() {
    let mut w = NativeScenes::default();
    let errors = w.configure(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packs"),
        host,
    );
    assert!(errors.is_empty(), "{errors:?}");
    let row=br#"[{"actor":"Skyrim.esm:000010","reference":16,"distance":10,"eligible":true,"adultFemale":true,"locations":["LOC_INN"]}]"#;
    w.actor_snapshot(row, true).unwrap();
    present(&mut w, &["talk"]);
    assert_eq!(w.profiles.profiles[KEY].stage, 2);
    w.actor_snapshot(b"[]", true).unwrap();
    w.tick(2, 0, 72., true, "zh-CN");
    assert_eq!(
        w.save().unwrap()["simulation"]["pending"]["2"]["source"],
        "ntr.relationships:contact"
    );
    w.actor_snapshot(row, true).unwrap();
    w.options.strength = Strength::Weak;
    present(&mut w, &["read", "stop"]);
    assert_eq!(w.simulation.intervention_result(2), Some(true));
    assert_eq!(
        w.save().unwrap()["simulation"]["history"][1]["decision"],
        "intervene"
    );
}
fn present(w: &mut NativeScenes, choices: &[&str]) {
    let mut it = choices.iter();
    for _ in 0..50 {
        w.tick(1, 0, 0., true, "zh-CN");
        if let Some(id) = w.pending_dialogue.clone() {
            w.finish_dialogue(&id.0, true).unwrap();
        }
        if w.pending_choice.is_some() {
            let Some(answer) = it.next() else { return };
            w.finish_choice(Some((*answer).into())).unwrap();
        }
    }
    assert!(it.next().is_none());
}
#[test]
fn trip_facts_survive_cancellation_reload_and_duplicate_reply() {
    let mut w = trip(720.);
    let saved = w.save().unwrap();
    assert_eq!(saved["simulation"]["actors"][KEY]["meetings"], 1);
    assert_eq!(
        saved["simulation"]["actors"][KEY]["edges"]["author.inn:traveller"]["familiarity"],
        5.
    );
    let mut loaded = world();
    loaded.restore(saved.to_string().as_bytes()).unwrap();
    visit(&mut loaded);
    present(&mut loaded, &[]);
    assert!(loaded.pending_choice.is_some());
    assert!(loaded.finish_choice(Some("spoof".into())).is_err());
    loaded.finish_choice(None).unwrap();
    present(&mut loaded, &[]);
    assert_eq!(
        loaded.save().unwrap()["simulation"]["pending"]["1"]["read"],
        false
    );
    loaded.tick(1, 0, 1., true, "zh-CN");
    present(&mut loaded, &["read"]);
    let op = loaded.pending_choice.clone().unwrap();
    loaded.finish_choice(Some("ask".into())).unwrap();
    assert!(
        loaded
            .reply(
                json!({"operation":op,"choice":"ignore"})
                    .to_string()
                    .as_bytes()
            )
            .is_err()
    );
    let saved = loaded.save().unwrap();
    w.restore(saved.to_string().as_bytes()).unwrap();
    visit(&mut w);
    present(&mut w, &[]);
    let state = w.save().unwrap();
    assert_eq!(state["simulation"]["history"][0]["decision"], "ask");
    assert_eq!(state["simulation"]["actors"][KEY]["confirmed"], 1);
    assert_eq!(state["simulation"]["actors"][KEY]["meetings"], 1);
    assert_eq!(state["simulation"]["pending"], json!({}));
}

#[test]
fn scene_rival_is_remapped_or_quarantined_without_deleting_the_relationship() {
    let mut w = trip(24.);
    let graph = w
        .graphs
        .runtime
        .graphs
        .get_mut("author.inn")
        .unwrap()
        .get_mut("author.inn:conversation")
        .unwrap();
    graph.entry = "materialize".into();
    graph.nodes.push(serde_json::from_value(json!({"id":"materialize","action":{"type":"bind_actor","data":{"slot":"rival"}},"next":"bind"})).unwrap());
    visit(&mut w);
    present(&mut w, &["read"]);
    let saved = w.save().unwrap();
    assert_eq!(saved["instances"].as_array().unwrap().len(), 1);
    let snapshot = saved.to_string();
    for remap in [Some(0xff000011), None] {
        w.restore(snapshot.as_bytes()).unwrap();
        w.remap(&|_| remap).unwrap();
        let data = w.save().unwrap();
        if let Some(id) = remap {
            assert_eq!(data["instances"][0]["reference"], id.to_string());
        } else {
            assert_eq!(data["quarantine"].as_array().unwrap().len(), 1);
        }
        w.cleanup_interrupted();
        let data = w.save().unwrap();
        assert_eq!(data["instances"], json!([]));
        assert_eq!(data["simulation"]["rivals"], saved["simulation"]["rivals"]);
    }
    w.restore(snapshot.as_bytes()).unwrap();
    let first = std::cell::Cell::new(true);
    w.remap(&|_| (!first.replace(false)).then_some(0xff000012))
        .unwrap();
    assert_eq!(w.isolated(), 0);
    assert_eq!(
        w.save().unwrap()["instances"][0]["reference"],
        0xff000012_u32.to_string()
    );
}

#[test]
fn unavailable_actors_suspend_until_observed_again() {
    let mut w = trip(10.);
    w.actor_snapshot(br#"[{"actor":"Skyrim.esm:000010","reference":16,"distance":10,"eligible":false,"adultFemale":true,"unavailable":true}]"#,true).unwrap();
    w.tick(1, 0, 120., true, "zh-CN");
    assert_eq!(w.save().unwrap()["simulation"]["actors"][KEY]["time"], 10.);
    visit(&mut w);
    w.tick(1, 0, 0., true, "zh-CN");
    assert_eq!(
        w.save().unwrap()["simulation"]["actors"][KEY]["suspended"],
        false
    );
}
#[test]
fn disable_then_restore_does_not_reroll_or_fake_a_decision() {
    let mut w = trip(24.);
    let event = w.save().unwrap()["simulation"]["pending"].clone();
    w.set_disabled_packs(&BTreeSet::from(["author.inn".into()]), "zh-CN");
    visit(&mut w);
    w.tick(1, 0, 240., true, "en-US");
    assert_eq!(w.save().unwrap()["simulation"]["pending"], event);
    w.set_disabled_packs(&BTreeSet::new(), "zh-CN");
    visit(&mut w);
    present(&mut w, &["read", "ignore"]);
    let state = w.save().unwrap();
    assert_eq!(
        state["simulation"]["history"][0]["decision"],
        "explicit_ignore"
    );
    assert_eq!(state["simulation"]["history"][0]["confirmed"], false);
}
#[test]
fn multiplier_applied_once_and_changes_only_future_elapsed_time() {
    let mut w = trip(12.);
    assert_eq!(w.save().unwrap()["simulation"]["pending"], json!({}));
    w.options.multiplier = 2.;
    w.tick(1, 0, 22., true, "zh-CN");
    assert_eq!(
        w.save().unwrap()["simulation"]["actors"][KEY]["absent"],
        23.
    );
    w.tick(1, 0, 2., true, "zh-CN");
    assert_eq!(
        w.save().unwrap()["simulation"]["actors"][KEY]["meetings"],
        1
    );
}
#[test]
fn legacy_and_corrupt_snapshots_are_distinguished() {
    let mut w = world();
    w.restore(br#"{"sequence":19,"instances":[],"completed":["old:x"]}"#)
        .unwrap();
    let good = w.save().unwrap();
    assert_eq!(good["format_version"], 2);
    assert_eq!(good["completed"][0], "old:x");
    for (key, value) in [
        ("format_version", json!(5)),
        ("simulation", Value::Null),
        ("instances", json!([{}])),
    ] {
        let mut bad = good.clone();
        bad[key] = value;
        assert!(w.restore(bad.to_string().as_bytes()).is_err());
        assert_eq!(good, w.save().unwrap());
    }
}
#[test]
fn strength_and_protection() {
    use framework_api::content::{Category, Definition};
    for (strength, accept, block) in [
        (Strength::Weak, 16.5, 100.),
        (Strength::Medium, 40., 60.),
        (Strength::Strong, 65., 18.),
    ] {
        assert_eq!(strength.acceptance(80., 60., 75.), accept);
        assert_eq!(strength.intervention(70, 40.), block);
        let mut w = trip(12.);
        let mut data = w.save().unwrap();
        data["simulation"]["actors"][KEY]["trust"] = json!(100.);
        data["simulation"]["actors"][KEY]["satisfaction"] = json!(100.);
        w.restore(data.to_string().as_bytes()).unwrap();
        w.options.allow_healthy = false;
        w.options.strength = strength;
        let profile = w.profiles.profiles.get_mut(KEY).unwrap();
        profile.affection = 100.;
        profile.loyalty = 0.;
        let Definition::EventPrototype(p) = w
            .graphs
            .runtime
            .definitions
            .get_mut("author.inn:meeting")
            .unwrap()
        else {
            panic!()
        };
        p.category = Category::Breach;
        w.tick(1, 0, 240., true, "zh-CN");
        assert_eq!(w.save().unwrap()["simulation"]["rivals"], json!({}));
    }
}

#[test]
fn intervention_removes_only_one_edge_of_a_shared_rival() {
    use framework_api::content::Definition;
    let mut w = world();
    w.options.strength = Strength::Weak;
    let Definition::ScriptedEvent(s) = w
        .graphs
        .runtime
        .definitions
        .get_mut("author.inn:followup")
        .unwrap()
    else {
        panic!()
    };
    s.outcomes.get_mut("ask").unwrap().intervention = Some(100);
    let rows = json!([16, 17].map(
        |n| json!({"actor":format!("Skyrim.esm:{n:06X}"),"reference":n,"distance":10,
        "eligible":true,"adultFemale":true,"locations":["LOC_INN"]})
    ))
    .to_string();
    w.actor_snapshot(rows.as_bytes(), true).unwrap();
    w.actor_snapshot(b"[]", true).unwrap();
    w.tick(1, 0, 24., true, "zh-CN");
    let before = w.save().unwrap();
    assert_eq!(before["simulation"]["rivals"].as_object().unwrap().len(), 1);
    assert_eq!(
        before["simulation"]["pending"].as_object().unwrap().len(),
        1
    );
    w.tick(1, 0, 2., true, "zh-CN");
    assert_eq!(
        w.save().unwrap()["simulation"]["pending"]
            .as_object()
            .unwrap()
            .len(),
        2
    );
    w.actor_snapshot(rows.as_bytes(), true).unwrap();
    present(&mut w, &["read", "ask"]);
    let saved = w.save().unwrap();
    let actors = &saved["simulation"]["actors"];
    assert_eq!(
        actors[KEY]["edges"]["author.inn:traveller"]["removed"],
        true
    );
    assert_eq!(
        actors["skyrim.esm:000011"]["edges"]["author.inn:traveller"]["removed"],
        false
    );
    w.restore(saved.to_string().as_bytes()).unwrap();
    w.tick(1, 0, 240., true, "zh-CN");
    assert_eq!(
        w.save().unwrap()["simulation"]["actors"][KEY]["meetings"],
        1
    );
}

#[test]
fn interrupted_legacy_followups_survive_reload() {
    let mut w = NativeScenes::default();
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    assert!(w.configure(&path, host).is_empty());
    let row=br#"[{"actor":"Skyrim.esm:000010","reference":16,"distance":20,"eligible":true,"adultFemale":true}]"#;
    w.actor_snapshot(b"[]", true).unwrap();
    w.actor_snapshot(row, true).unwrap();
    for _ in 0..25 {
        w.tick(1, 0, 0., true, "en-US");
        if let Some(id) = w.pending_dialogue.clone() {
            w.finish_dialogue(&id.0, true).unwrap();
        }
        if w.pending_choice.is_some() {
            w.finish_choice(Some("yes".into())).unwrap();
        }
        if w.profiles.profiles[KEY].stage == 2 {
            break;
        }
    }
    let save = w.save().unwrap();
    assert_eq!(save["followups"].as_array().unwrap().len(), 2);
    w.restore(save.to_string().as_bytes()).unwrap();
    w.actor_snapshot(row, true).unwrap();
    present(&mut w, &[]);
    assert_eq!(w.profiles.profiles[KEY].decisions.len(), 1);
    assert_eq!(w.profiles.profiles[KEY].once_per_actor.len(), 3);
    assert_eq!(w.save().unwrap()["followups"], json!([]));
}

#[test]
fn cleanup_preserves_profiles_and_completion_without_resetting_other_settings() {
    let mut w = shop_return(true);
    let before = w.save().unwrap();
    present(&mut w, &[]);
    assert!(!w.maintain_events(None));
    assert!(!w.maintain_events(Some("ntr.relationships")));
    w.cancel("zh-CN");
    assert!(!w.checkpoints.is_empty());
    assert!(w.maintain_events(None));
    let save = w.save().unwrap();
    assert_eq!(save["simulation"]["pending"], json!({}));
    assert_eq!(save["simulation"]["history"], json!([]));
    assert_eq!(save["checkpoints"], json!({}));
    assert_eq!(save["profiles"], before["profiles"]);
    assert_eq!(
        save["simulation"]["counter"],
        before["simulation"]["counter"]
    );
    assert_eq!(save["simulation"]["rivals"], before["simulation"]["rivals"]);
    assert_eq!(save["instances"], json!([]));
    w.restore(save.to_string().as_bytes()).unwrap();
    assert_eq!(w.visitors("zh-CN", true)[0].count, 1);
}

#[test]
fn manual_and_auto_replay_are_scoped_and_do_not_loop_or_demote() {
    let mut w = NativeScenes::default();
    assert!(
        w.configure(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packs"),
            shop_host
        )
        .is_empty()
    );
    let row=br#"[{"actor":"Skyrim.esm:0E1BA9","reference":924585,"distance":80,"eligible":true,"adultFemale":true,"potential":true,"locations":["LOC_WORK"]}]"#;
    w.actor_snapshot(row, true).unwrap();
    present(&mut w, &["talk"]);
    let target = "skyrim.esm:0E1BA9";
    let profile = w.profiles.profiles.get_mut(target).unwrap();
    profile.stage = 3;
    profile.once_per_actor.extend([
        "ntr.relationships:hook".into(),
        "ntr.relationships.extra:hook".into(),
    ]);
    w.completed.extend([
        "ntr.relationships:graph".into(),
        "ntr.relationships.extra:graph".into(),
    ]);
    assert!(!w.maintain_events(Some("ntr")));
    assert!(w.maintain_events(Some("ntr.relationships")));
    assert_eq!(
        w.completed,
        BTreeSet::from(["ntr.relationships.extra:graph".into()])
    );
    assert_eq!(
        w.profiles.profiles[target].once_per_actor,
        BTreeSet::from(["ntr.relationships.extra:hook".into()])
    );
    let saved = w.save().unwrap();
    w.restore(saved.to_string().as_bytes()).unwrap();
    w.actor_snapshot(row, true).unwrap();
    w.tick(1, 0, 1., true, "zh-CN");
    present(&mut w, &["talk"]);
    assert_eq!(w.profiles.profiles[target].stage, 3);
    let history = |w: &NativeScenes| {
        w.save().unwrap()["simulation"]["history"]
            .as_array()
            .unwrap()
            .len()
    };
    assert_eq!(history(&w), 2);
    for enabled in [false, true, true, false] {
        w.set_repeats(&if enabled {
            BTreeSet::from(["ntr.relationships".into()])
        } else {
            BTreeSet::new()
        });
        let prior = history(&w);
        w.tick(1, 0, 7., true, "zh-CN");
        present(&mut w, &[]);
        assert!(w.active.is_none());
        w.actor_snapshot(b"[]", true).unwrap();
        w.tick(1, 0, 2., true, "zh-CN");
        let far = std::str::from_utf8(row).unwrap().replace(":80,", ":900,");
        w.actor_snapshot(far.as_bytes(), true).unwrap();
        w.tick(1, 0, 0.1, true, "zh-CN");
        assert!(w.active.is_none());
        w.actor_snapshot(row, true).unwrap();
        present(&mut w, if enabled { &["talk"] } else { &[] });
        assert!(w.active.is_none());
        assert_eq!(history(&w), prior + usize::from(enabled));
    }
}
#[test]
fn manual_subject_and_fixed_script_without_prototype() {
    use framework_api::content::Definition;
    let mut w = world();
    w.graphs.runtime.definitions.remove("author.inn:meeting");
    let Definition::ScriptedEvent(s) = w
        .graphs
        .runtime
        .definitions
        .get_mut("author.inn:followup")
        .unwrap()
    else {
        panic!()
    };
    s.source_event = None;
    s.requires_experience.clear();
    s.once_per_source = false;
    s.once_per_actor = true;
    let data=br#"[{"actor":"Skyrim.esm:000010","reference":16,"distance":20,"eligible":false,"adultFemale":true}]"#;
    w.actor_snapshot(data, true).unwrap();
    assert!(w.profiles.profiles.is_empty());
    w.manual.insert(KEY.into());
    w.actor_snapshot(data, true).unwrap();
    present(&mut w, &["ask"]);
    w.tick(1, 0, 240., true, "zh-CN");
    assert!(w.active.is_none());
    assert_eq!(
        w.save().unwrap()["simulation"]["history"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
}
#[test]
fn active_limit_freezes_other_actors_and_rotates() {
    let mut w = world();
    w.options.limit = 1;
    let rows = json!([16, 17].map(
        |n| json!({"actor":format!("Skyrim.esm:{n:06X}"),"reference":n,"distance":10,
        "eligible":true,"adultFemale":true,"locations":["LOC_INN"]})
    ))
    .to_string();
    w.actor_snapshot(rows.as_bytes(), true).unwrap();
    w.tick(1, 0, 1., true, "zh-CN");
    let first = w.save().unwrap();
    assert_eq!(first["simulation"]["actors"][KEY]["time"], 1.);
    assert_eq!(
        first["simulation"]["actors"]["skyrim.esm:000011"]["time"],
        0.
    );
    w.tick(1, 0, 12., true, "zh-CN");
    // The first actor owns [0,12), the second [12,13).
    assert_eq!(w.save().unwrap()["simulation"]["actors"][KEY]["time"], 12.);
    assert_eq!(
        w.save().unwrap()["simulation"]["actors"]["skyrim.esm:000011"]["time"],
        1.
    );
}

#[test]
fn weak_is_possible_and_strength_is_ordered() {
    let [weak, medium, strong] = [Strength::Weak, Strength::Medium, Strength::Strong]
        .map(|s| s.acceptance(100., 100., 100.));
    assert!(0. < weak && weak < medium && medium < strong && strong < 100.);
}

#[test]
fn legacy_travel_checkpoint_never_reissues_an_inflight_operation() {
    let mut w = NativeScenes::default();
    assert!(
        w.configure(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples"),
            host
        )
        .is_empty()
    );
    w.start_button("ntr.scene-example:serana_travel").unwrap();
    for _ in 0..5 {
        w.tick(1, 0, 0., true, "zh-CN");
    }
    assert_eq!(w.pending_travel.len(), 1);
    let state = w.save().unwrap();
    w.restore(state.to_string().as_bytes()).unwrap();
    for _ in 0..12 {
        w.tick(1, 0, 0., true, "zh-CN");
        assert!(w.pending_travel.is_empty());
    }
    assert!(w.active.is_none());
}

#[test]
fn stale_event_does_not_block_a_new_source_or_lose_the_old_fact() {
    unsafe extern "C" fn inn(cmd: u32, _: u32, _: u32, _: *const c_char, _: *const c_char) -> u32 {
        if cmd == 23 { 1 | 2 | 4 } else { 1 }
    }
    let mut w = trip(24.);
    let mut saved = w.save().unwrap();
    saved["simulation"]["pending"]["1"]["versions"]["author.inn"] = json!("missing");
    w.restore(saved.to_string().as_bytes()).unwrap();
    w.native = Some(inn);
    w.actor_snapshot(b"[]", true).unwrap();
    for _ in 0..5 {
        w.tick(2, 0, 96., true, "zh-CN");
    }
    let after = w.save().unwrap();
    assert_eq!(
        after["simulation"]["pending"]["1"],
        saved["simulation"]["pending"]["1"]
    );
    assert_eq!(after["simulation"]["actors"][KEY]["meetings"], 2);
}

#[test]
fn unresolved_location_expires_without_new_observations() {
    let mut w = trip(24.);
    for _ in 0..4 {
        w.tick(2, 0, 24., true, "zh-CN");
    }
    assert_eq!(
        w.save().unwrap()["simulation"]["actors"][KEY]["locations"],
        json!([])
    );
}

#[test]
fn existing_profile_promotes_when_married_and_tolerates_a_bad_neighbor() {
    let mut w = world();
    visit(&mut w);
    w.actor_snapshot(br#"[{},{"actor":"Skyrim.esm:000010","reference":16,"distance":20,"eligible":true,"adultFemale":true,"spouse":true,"potential":true}]"#,true).unwrap();
    assert_eq!(w.profiles.profiles[KEY].stage, 3);
    assert_eq!(w.simulation.nearby[KEY], 16);
}

#[test]
fn year_jump_and_small_ticks_allocate_equal_actor_hours() {
    let mut w = world();
    let rows:Vec<_>=(16..116).map(|n|json!({"actor":format!("Skyrim.esm:{n:06X}"),"reference":n,"distance":10,"eligible":true,"adultFemale":true,"locations":["LOC_INN"]})).collect();
    w.actor_snapshot(&serde_json::to_vec(&rows).unwrap(), true)
        .unwrap();
    w.actor_snapshot(b"[]", true).unwrap();
    let mut segmented = world();
    segmented
        .restore(w.save().unwrap().to_string().as_bytes())
        .unwrap();
    w.background = true;
    w.tick(2, 0, 8760., true, "en-US");
    assert!(w.worker.is_some());
    w.synchronize();
    for _ in 0..100 {
        if w.simulation.backlog() == 0. {
            break;
        }
        w.tick(2, 0, 0., true, "en-US");
        w.synchronize();
    }
    assert_eq!(w.simulation.backlog(), 0.);
    for step in 1..=730 {
        segmented.tick(2, 0, 12., true, "en-US");
        if matches!(step, 60 | 200) {
            let state = segmented.save().unwrap();
            assert_eq!(
                state["simulation"]["clock"].as_f64(),
                Some(f64::from(step * 12))
            );
            segmented.restore(state.to_string().as_bytes()).unwrap();
        }
    }
    let a = w.save().unwrap();
    let b = segmented.save().unwrap();
    let actors = a["simulation"]["actors"].as_object().unwrap();
    assert_eq!(actors.len(), 100);
    assert_eq!(
        actors
            .values()
            .map(|v| v["time"].as_f64().unwrap())
            .sum::<f64>(),
        8760. * 6.
    );
    for (k, v) in actors {
        assert_eq!(v["time"], b["simulation"]["actors"][k]["time"]);
    }
}

#[test]
fn dismissed_clue_requires_an_explicit_matching_receipt() {
    unsafe extern "C" fn paper(
        cmd: u32,
        _: u32,
        _: u32,
        _: *const c_char,
        _: *const c_char,
    ) -> u32 {
        if cmd == 3 { 0xff000099 } else { 1 }
    }
    let mut w = trip(24.);
    w.native = Some(paper);
    visit(&mut w);
    present(&mut w, &[]);
    w.finish_choice(None).unwrap();
    present(&mut w, &[]);
    let note = w.note(0xff000099, "zh-CN").unwrap();
    let token = note["receipt"].as_str().unwrap();
    assert!(w.confirm_note("stale").is_err());
    assert!(w.simulation.unread(1));
    w.confirm_note(token).unwrap();
    assert!(!w.simulation.unread(1));
    assert!(w.confirm_note(token).is_err());
    w.cleanup_interrupted();
    assert_eq!(w.resources.entries().count(), 0);
}

#[test]
fn host_rejection_suspends_after_three_attempts_and_can_retry() {
    unsafe extern "C" fn reject(
        cmd: u32,
        _: u32,
        _: u32,
        _: *const c_char,
        _: *const c_char,
    ) -> u32 {
        u32::from(cmd != 1)
    }
    let mut w = trip(24.);
    visit(&mut w);
    w.native = Some(reject);
    for _ in 0..5 {
        w.tick(1, 0, 4., true, "en-US");
        w.tick(1, 0, 0., true, "en-US");
    }
    assert_eq!(
        w.save().unwrap()["simulation"]["pending"]["1"]["failures"],
        3
    );
    assert_eq!(w.resources.entries().count(), 0);
    w.native = Some(host);
    w.retry();
    present(&mut w, &["read", "ask"]);
    assert!(!w.simulation.unread(1));
}

#[test]
fn loading_mid_walk_or_exit_waits_for_remapped_release_and_rejects_stale_reports() {
    unsafe extern "C" fn busy(cmd: u32, a: u32, b: u32, t: *const c_char, d: *const c_char) -> u32 {
        if cmd == 4 {
            return 0;
        }
        unsafe { door_host(cmd, a, b, t, d) }
    }
    for leaving in [false, true] {
        let mut w = shop_return(true);
        w.native = Some(door_host);
        present(&mut w, &[]);
        if leaving {
            travel_reply(&mut w, "completed");
            present(&mut w, &["read", "ask"]);
        }
        let late = json!({"operation":w.visit.operation.clone().unwrap(),"status":"completed"})
            .to_string();
        let snapshot = w.save().unwrap();
        for current in [0xff000012, 0xff000013] {
            w.restore(snapshot.to_string().as_bytes()).unwrap();
            w.remap(&|_| Some(current)).unwrap();
            w.native = Some(busy);
            moving_target(&mut w, 70., 924585, false);
            assert!(w.travel_event(late.as_bytes()).is_err());
            w.tick(1, 0, 0., true, "zh-CN");
            assert!(w.awaiting_release() && w.active.is_none() && w.visit.operation.is_none());
            assert!(!w.developer_test("reunion", Some("skyrim.esm:0E1BA9"), false, "zh-CN"));
            w.native = Some(door_host);
            w.cleanup_interrupted();
            assert!(!w.awaiting_release());
            assert_eq!(
                w.save().unwrap()["simulation"]["history"],
                snapshot["simulation"]["history"]
            );
            TEST_CALLS.with_borrow(|v| assert!(v.iter().any(|x| x.0 == 4 && x.1 == current)));
        }
    }
}

#[test]
fn switch_cell_during_exit_aborts_verification_once() {
    let mut w = shop_return(true);
    w.native = Some(door_host);
    assert!(w.developer_test("reunion", Some("skyrim.esm:0E1BA9"), false, "zh-CN"));
    present(&mut w, &[]);
    travel_reply(&mut w, "completed");
    present(&mut w, &[]);
    assert!(w.visit.departing);
    w.actor_snapshot(b"[]", true).unwrap();
    w.tick(2, 0, 0., true, "zh-CN");
    w.tick(2, 0, 0., true, "zh-CN");
    assert!(w.dev.result.starts_with("FAIL"), "{}", w.dev.result);
    assert!(w.idle());
    TEST_CALLS.with_borrow(|v| assert_eq!(v.iter().filter(|x| x.0 == 4).count(), 1));
}
#[test]
fn ambiguous_remap_never_releases_a_shared_reference() {
    let mut w = shop_return(true);
    present(&mut w, &[]);
    let mut saved = w.save().unwrap();
    let mut other = saved["instances"][0].clone();
    other["key"]["slot"] = json!("other");
    other["reference"] = json!(0xff000011u32.to_string());
    saved["instances"].as_array_mut().unwrap().push(other);
    w.restore(saved.to_string().as_bytes()).unwrap();
    w.remap(&|_| Some(0xff000012)).unwrap();
    assert_eq!(w.isolated(), 2);
    w.retry();
    assert_eq!(w.resources.entries().count(), 0);
    TEST_CALLS.with_borrow(|v| assert!(!v.iter().any(|x| x.0 == 4)));
}
#[test]
fn reload_discards_old_external_and_dialogue_callbacks() {
    let mut w = shop_return(true);
    w.set_sexlab_enabled(true);
    present(&mut w, &["read", "test"]);
    let op = w.pending_sexlab.as_ref().unwrap().id.clone();
    let callback = |status| json!({"operation":op,"status":status}).to_string();
    w.sexlab_event(callback("running").as_bytes()).unwrap();
    for _ in 0..8 {
        w.tick(1, 0, 0., true, "zh-CN");
        if w.pending_dialogue.is_some() {
            break;
        }
    }
    let line = w.pending_dialogue.clone().unwrap();
    let saved = w.save().unwrap();
    w.restore(saved.to_string().as_bytes()).unwrap();
    assert!(w.sexlab_event(callback("ended").as_bytes()).is_err());
    assert!(w.finish_dialogue(&line.0, true).is_err());
    assert!(w.pending_sexlab.is_none() && w.pending_dialogue.is_none());
    assert_eq!(
        w.save().unwrap()["simulation"]["history"],
        saved["simulation"]["history"]
    );
}
#[test]
fn delayed_release_is_retried_without_losing_ownership() {
    unsafe extern "C" fn busy(cmd: u32, _: u32, _: u32, _: *const c_char, _: *const c_char) -> u32 {
        if cmd == 4 { 0 } else { 1 }
    }
    let mut w = trip(24.);
    visit(&mut w);
    let g = w
        .graphs
        .runtime
        .graphs
        .get_mut("author.inn")
        .unwrap()
        .get_mut("author.inn:conversation")
        .unwrap();
    g.entry = "spawn".into();
    g.nodes.push(serde_json::from_value(json!({"id":"spawn","action":{"type":"bind_actor","data":{"slot":"rival"}},"next":"bind"})).unwrap());
    present(&mut w, &["read"]);
    w.native = Some(busy);
    w.finish_choice(Some("ask".into())).unwrap();
    present(&mut w, &[]);
    assert_eq!(w.resources.entries().count(), 1);
    assert_eq!(
        w.save().unwrap()["simulation"]["history"][0]["decision"],
        "ask"
    );
    for _ in 0..10 {
        w.cleanup_interrupted();
    }
    assert_eq!(w.isolated(), 1);
    w.native = Some(host);
    assert!(!w.awaiting_release());
    assert!(
        w.trigger_rows(None, false)
            .iter()
            .any(|(_, s)| s.contains("8 attempts"))
    );
    w.cleanup_interrupted();
    assert_eq!(w.resources.entries().count(), 1);
    w.retry();
    assert_eq!(w.resources.entries().count(), 0);
}
