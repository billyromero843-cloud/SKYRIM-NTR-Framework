//! Transient diagnostics. Only the temporary actor enters the world resource registry.
use super::*;
use crate::simulation::{Options, Rival, Simulation};

#[derive(Default)]
pub(crate) struct Developer {
    pub(super) owner: String,
    pub(crate) targets: BTreeMap<String, u32>,
    pub(super) queued: Option<Active>,
    pub(super) rival: Option<Rival>,
    pub(crate) running: bool,
    pub(super) spawned: bool,
    pub(super) started: bool,
    pub(super) ended: bool,
    pub(super) lines: u32,
    pub(super) during: u32,
    pub(super) failed: bool,
    pub(super) aborted: bool,
    expect_pair: bool,
    expected_lines: u32,
    pub(super) cleanup: Option<String>,
    pub(super) walked: u8,
    pub(super) arrived: u8,
    pub(crate) result: String,
    zh: bool,
}
impl Developer {
    pub(super) fn finish(&mut self, seq: u64, ok: bool) {
        self.running = false;
        self.failed |= !ok
            || !self.spawned
            || self.lines != self.expected_lines
            || (self.expect_pair && (!self.started || !self.ended || self.during != 2));
        self.cleanup = Some(seq.to_string());
        self.result = if self.zh {
            "等待临时角色回收"
        } else {
            "Waiting for cleanup"
        }
        .into();
    }
}

// Only captions come from the selected pack; never execute author actions as a test.
fn graph(mode: &str, pair: bool, owner: &str, captions: &[String; 5]) -> Option<SceneRunner> {
    let mut nodes = vec![
        json!({"id":"subject","action":{"type":"bind_actor","data":{"slot":"subject"}},"next":"visitor"}),
        json!({"id":"visitor","action":{"type":"bind_actor","data":{"slot":"rival"}},"next":"hello"}),
        json!({"id":"hello","action":{"type":"dialogue_line","data":{"actor_slot":"rival","target_actor_slot":"subject","text":{"owner":owner,"key":captions[0]}}},"next":"done"}),
    ];
    let mut last = 2;
    if matches!(mode, "full" | "reunion") {
        nodes[last]["next"] = json!("reply");
        nodes.push(json!({"id":"reply","action":{"type":"dialogue_line","data":{"actor_slot":"subject","target_actor_slot":"rival","text":{"owner":owner,"key":captions[1]}}},"next":"done"}));
        last += 1;
    }
    if pair {
        nodes[last]["next"] = json!("holdSubject");
        nodes.extend([
            json!({"id":"holdSubject","action":{"type":"reserve_actor","data":{"actor_slot":"subject"}},"next":"holdGuest"}),
            json!({"id":"holdGuest","action":{"type":"reserve_actor","data":{"actor_slot":"rival"}},"next":"request"}),
            json!({"id":"request","action":{"type":"request_sex_lab_scene","data":{"scene":format!("{owner}:subtitle_test"),"actor_slots":["subject","rival"],"operation_slot":"pair"}},"next":"running"}),
            json!({"id":"running","action":{"type":"wait_operation","data":{"operation_slot":"pair","status":"running","timeout_hours":1}},"next":"sub1"}),
            json!({"id":"sub1","action":{"type":"dialogue_line","data":{"actor_slot":"subject","target_actor_slot":"rival","duration_seconds":3.5,"text":{"owner":owner,"key":captions[2]}}},"next":"stillRunning","on_error":"waitEnd"}),
            json!({"id":"stillRunning","action":{"type":"branch","data":{"predicate":"sexlab:running","if_true":"sub2","if_false":"waitEnd"}}}),
            json!({"id":"sub2","action":{"type":"dialogue_line","data":{"actor_slot":"rival","target_actor_slot":"subject","duration_seconds":4,"text":{"owner":owner,"key":captions[3]}}},"next":"waitEnd","on_error":"waitEnd"}),
            json!({"id":"waitEnd","action":{"type":"wait_operation","data":{"operation_slot":"pair","status":"ended","timeout_hours":12}},"next":"after"}),
            json!({"id":"after","action":{"type":"dialogue_line","data":{"actor_slot":"subject","target_actor_slot":"rival","text":{"owner":owner,"key":captions[4]}}},"next":"done"}),
        ]);
    }
    nodes.push(json!({"id":"done","action":{"type":"end","data":{"result":"done"}}}));
    SceneRunner::new(
        serde_json::from_value(
            json!({"id":format!("{owner}:developer"),"entry":"subject","nodes":nodes}),
        )
        .ok()?,
    )
    .ok()
}

impl NativeScenes {
    pub(crate) fn test_pack(&self) -> Option<&str> {
        self.graphs
            .packages
            .iter()
            .find(|(k, m)| self.graphs.package_enabled(k) && m.story.test_captions.is_some())
            .map(|(k, _)| k.as_str())
    }
    pub(crate) fn developer_test(
        &mut self,
        mode: &str,
        target: Option<&str>,
        sexlab: bool,
        locale: &str,
    ) -> bool {
        if mode == "verify" {
            return self.verify(target, sexlab, locale);
        }
        if mode == "clear" {
            if self.dev.running || (self.dev.cleanup.is_some() && self.visit.departing) {
                self.cancel(locale);
            }
            if let (Some(scope), Some(native)) = (&self.dev.cleanup, self.native) {
                self.cleanup_failures.retain(|k, _| &k.scope != scope);
                self.resources.release_scene(&mut World(native), scope);
            }
            self.check_test_cleanup();
            return true;
        }
        if self.dev.running
            || self.awaiting_release()
            || self.visit.departing
            || self.dev.cleanup.is_some()
            || self.active.is_some()
            || self.handoff.is_some()
            || !matches!(
                mode,
                "24" | "72" | "full" | "meeting" | "spawn" | "reunion" | "pair"
            )
        {
            return false;
        }
        let (Some(id), Some(native)) = (target, self.native) else {
            return false;
        };
        let (Some(&reference), Ok(key)) = (self.dev.targets.get(id), ActorKey::parse(id)) else {
            return false;
        };
        if call(native, 10, reference, 0, "", "") != Ok(1) {
            return false;
        }
        let zh = locale == "zh-CN";
        let pair = mode == "pair" || (mode == "full" && sexlab);
        if pair && (!sexlab || call(native, 14, 0, 0, "", "") != Ok(1)) {
            return false;
        }
        let Some(owner) = self.test_pack().map(str::to_owned) else {
            return false;
        };
        let mut g = self.graphs.clone();
        g.set_disabled(
            &g.packages
                .keys()
                .filter(|s| s.as_str() != owner)
                .cloned()
                .collect(),
        );
        let mut sim = Simulation::new_session();
        let mut profiles = ProfileStore::default();
        if profiles.observe_eligible(key.clone()).is_err() {
            return false;
        }
        profiles.get_mut(&key).unwrap().stage = 2;
        let mut mask = call(native, 23, key.form_id, 0, &key.plugin, "").unwrap_or(0);
        if mask == 0 {
            return false;
        }
        // Use a shop fixture outside supported meeting areas. Never change the actual cell.
        if mask & (4 | 8 | 16 | 64 | 256 | 512) == 0 {
            mask = 3 | 256;
        }
        if !sim.observe(
            &g,
            id,
            true,
            BTreeSet::from(["manual_registration".into()]),
            BTreeSet::new(),
            None,
        ) {
            return false;
        }
        let hours = if mode == "24" { 24. } else { 72. };
        sim.advance(
            &g,
            &profiles,
            hours,
            Options::default(),
            |_| (mask, 0),
            |t, b| {
                let c = &t.criteria;
                let spec = format!(
                    "{}|{}|{}",
                    c.sex.as_deref().unwrap_or(""),
                    c.races.join(","),
                    c.voice_types.join(",")
                );
                call(native, 22, b.form_id, 0, &b.plugin, &spec) == Ok(1)
            },
        );
        let rival = sim.rival(1).cloned();
        let summary = format!(
            "{hours}h · {} · {}",
            sim.stats(),
            rival.as_ref().map_or("—", |r| r.template.as_str())
        );
        self.report(2, "test.simulation", &format!("target={id} {summary}"));
        if matches!(mode, "24" | "72" | "meeting") {
            self.dev.result = summary;
            return mode != "meeting" || rival.is_some();
        }
        let (Some(rival), Some(runner)) = (
            rival,
            graph(
                mode,
                pair,
                &owner,
                g.packages[&owner].story.test_captions.as_ref().unwrap(),
            ),
        ) else {
            return false;
        };
        let test = Active {
            persistent_scope: None,
            event_id: None,
            id: format!("{owner}:developer"),
            once: false,
            runner,
            subject: Some(Subject {
                key,
                reference,
                hook: String::new(),
                once: false,
                mode: framework_api::pack::HookMode::Observe,
                response: None,
                depth: 0,
            }),
        };
        self.dev = Developer {
            owner,
            targets: std::mem::take(&mut self.dev.targets),
            running: true,
            queued: Some(test),
            rival: Some(rival),
            expect_pair: pair,
            expected_lines: 1 + u32::from(matches!(mode, "full" | "reunion")) + 3 * u32::from(pair),
            zh,
            result: if zh {
                "已排队，关闭 F8 开始测试"
            } else {
                "Queued. Close F8 to start."
            }
            .into(),
            ..Default::default()
        };
        if mode == "reunion" {
            self.verification = Some(self.begin_run(native, target, false, locale, true));
        }
        self.report(
            2,
            "test.begin",
            &format!("mode={mode} target={id} pair={pair}"),
        );
        true
    }
    pub(super) fn check_test_cleanup(&mut self) {
        let Some(scope) = &self.dev.cleanup else {
            return;
        };
        if self.resources.entries().any(|i| &i.key.scope == scope) {
            if self.dev.aborted {
                return;
            }
            if self
                .cleanup_failures
                .iter()
                .any(|(k, n)| &k.scope == scope && *n >= 8)
            {
                self.dev.result = if self.dev.zh {
                    "回收失败，请确认角色已释放后点清理"
                } else {
                    "Cleanup suspended. Release actor and retry."
                }
                .into();
                self.abort_verification("cleanup_exhausted");
            }
            return;
        }
        let d = &mut self.dev;
        if d.aborted {
            d.cleanup = None;
            return;
        }
        let pair = if !d.expect_pair {
            "—"
        } else if d.started && d.ended {
            "OK"
        } else {
            "FAIL"
        };
        d.failed |= d.arrived == 1;
        let status = if d.failed {
            "FAIL"
        } else if d.arrived > d.walked {
            "PARTIAL"
        } else {
            "PASS"
        };
        d.result = if d.zh {
            format!(
                "{status} · NPC {} · 字幕回执 {} · SexLab {pair} · 演出内 {} · 回收完成",
                if d.spawned { "OK" } else { "FAIL" },
                d.lines,
                d.during
            )
        } else {
            format!(
                "{status} · NPC {} · captions {} · SexLab {pair} · during {} · cleanup OK",
                d.spawned, d.lines, d.during
            )
        };
        d.cleanup = None;
        d.result.push_str(&match (d.zh, d.walked) {
            (true, _) if d.arrived > d.walked => {
                format!(" · 到达 {}/2 · 实际移动 {}/2", d.arrived, d.walked)
            }
            (false, _) if d.arrived > d.walked => {
                format!(" · arrived {}/2 · moved {}/2", d.arrived, d.walked)
            }
            (true, 0) => " · 无可用入口，未测试寻路".into(),
            (false, 0) => " · no route tested".into(),
            (true, n) => format!(" · 进出场 {n}/2"),
            (false, n) => format!(" · travel {n}/2"),
        });
        d.rival = None;
        if self.verification.is_some() {
            self.finish_verification();
        } else {
            self.report(
                if self.dev.failed { 1 } else { 2 },
                "test.result",
                &self.dev.result,
            );
        }
    }
}
