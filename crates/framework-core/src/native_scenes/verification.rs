//! The sandbox never receives Skyrim's host pointer. Only the existing developer
//! scene may create a real visitor. A run is transient and never enters a save.
use super::*;
use std::time::{Duration, Instant};

const ACTOR: &str = "skyrim.esm:000010";
type Check = Result<(), String>;

pub(super) struct Run {
    pub(super) id: u64,
    native: Native,
    zh: bool,
    pass: u32,
    fail: u32,
    skip: u32,
    start: Instant,
    phase: &'static str,
    tick: Instant,
    phase_time: Duration,
    active_time: Duration,
    pub(super) released_at: Option<Instant>,
    warnings: u32,
    visible_since: Option<Instant>,
    seen: bool,
    pub(super) travel_failed: bool,
    route_only: bool,
    pair: bool,
}
impl Run {
    pub(super) fn warn(&mut self, message: &str) {
        self.warnings += 1;
        self.log("verify.quality", false, message);
    }
    fn timeout(&mut self, phase: &'static str, limit: u64, now: Instant) -> bool {
        // World updates pause in menus.
        let dt = now
            .saturating_duration_since(self.tick)
            .min(Duration::from_secs(1));
        self.tick = now;
        self.active_time += dt;
        if self.phase != phase {
            self.phase = phase;
            self.phase_time = Duration::ZERO;
            self.log(
                "verify.phase",
                false,
                &format!("phase={phase} limit_s={limit}"),
            );
        } else {
            self.phase_time += dt;
        }
        self.phase_time >= Duration::from_secs(limit)
            || self.active_time >= Duration::from_secs(2400)
    }
    pub(super) fn log(&self, topic: &str, failed: bool, line: &str) {
        let _ = call(
            self.native,
            27,
            if failed { 1 } else { 2 },
            0,
            &format!("run={} {line}", self.id),
            topic,
        );
    }
    fn check(&mut self, name: &str, ok: bool, detail: &str) {
        if ok {
            self.pass += 1;
        } else {
            self.fail += 1;
        }
        self.log(
            "verify.check",
            !ok,
            &format!("{} check={name} {detail}", if ok { "PASS" } else { "FAIL" }),
        );
    }
    fn skip(&mut self, name: &str, why: &str) {
        self.skip += 1;
        self.log(
            "verify.check",
            false,
            &format!("SKIP check={name} reason={why}"),
        );
    }
    fn summary(self) -> String {
        let status = if self.fail > 0 {
            "FAIL"
        } else if self.skip > 0 {
            "PARTIAL"
        } else {
            "PASS"
        };
        self.log(
            "verify.result",
            self.fail > 0,
            &format!(
                "{status} pass={} fail={} skip={} elapsed_ms={} warnings={}",
                self.pass,
                self.fail,
                self.skip,
                self.start.elapsed().as_millis(),
                self.warnings
            ),
        );
        if self.zh {
            format!(
                "{status} · 通过 {} · 失败 {} · 跳过 {} · 质量告警 {} · 日志 verify.* #{}",
                self.pass, self.fail, self.skip, self.warnings, self.id
            )
        } else {
            format!(
                "{status} · passed {} · failed {} · skipped {} · warnings {} · verify.* #{}",
                self.pass, self.fail, self.skip, self.warnings, self.id
            )
        }
    }
    pub(super) fn observe(&mut self, visible: bool) {
        if !visible {
            self.visible_since = None;
        } else if self
            .visible_since
            .get_or_insert_with(Instant::now)
            .elapsed()
            >= Duration::from_millis(1500)
        {
            self.seen = true;
        }
    }
}

impl NativeScenes {
    pub(super) fn begin_run(
        &self,
        native: Native,
        target: Option<&str>,
        pair: bool,
        locale: &str,
        route_only: bool,
    ) -> Run {
        let run = Run {
            id: next_operation(),
            native,
            zh: locale == "zh-CN",
            start: Instant::now(),
            pass: 0,
            fail: 0,
            skip: 0,
            phase: "",
            tick: Instant::now(),
            phase_time: Duration::ZERO,
            active_time: Duration::ZERO,
            released_at: None,
            warnings: 0,
            visible_since: None,
            seen: false,
            travel_failed: false,
            route_only,
            pair,
        };
        run.log(
            "verify.begin",
            false,
            &format!(
                "version={} mode={} target={} sexlab={pair} packs={} ordinary_log={}",
                include_str!("../../../../native/version.h")
                    .split('"')
                    .nth(1)
                    .unwrap_or("unknown"),
                if route_only { "route" } else { "full" },
                target.unwrap_or("none"),
                self.graphs.packages.len(),
                self.log_level
            ),
        );
        run
    }
    pub(super) fn verify(&mut self, target: Option<&str>, pair: bool, locale: &str) -> bool {
        let Some(native) = self.native else {
            return false;
        };
        if self.verification.is_some() || self.dev.running {
            return false;
        }
        let mut run = self.begin_run(native, target, pair, locale, false);
        run.check(
            "installed.pack_loader",
            self.load_errors.is_empty() && !self.graphs.packages.is_empty(),
            &format!(
                "loaded={} errors={} first={}",
                self.graphs.packages.len(),
                self.load_errors.len(),
                self.load_errors.first().map_or("-", String::as_str)
            ),
        );
        let mut fixture = Self::default();
        let errors = fixture.configure(&self.verification_root, sandbox_host);
        let ready = errors.is_empty()
            && ["visit", "investigate", "news", "mystery", "fixed", "hello"]
                .iter()
                .all(|s| fixture.has_pack(&format!("demo.{s}")));
        run.check(
            "sandbox.pack_loader",
            ready,
            &format!(
                "loaded={} error={}",
                fixture.graphs.packages.len(),
                errors.first().map_or("-", String::as_str)
            ),
        );
        if ready {
            for (name, packs, case) in CASES {
                let mut world = Self {
                    graphs: fixture.graphs.clone(),
                    native: Some(sandbox_host),
                    ..Default::default()
                };
                let disabled = world
                    .graphs
                    .packages
                    .keys()
                    .filter(|k| !packs.contains(&k.as_str()))
                    .cloned()
                    .collect();
                world.set_disabled_packs(&disabled, "zh-CN");
                let result = sample(&mut world, 80).and_then(|_| case(&mut world));
                run.check(name, result.is_ok(), &result.err().unwrap_or_default());
            }
        } else {
            for (name, ..) in CASES {
                run.skip(name, "missing_or_invalid_Verification_directory");
            }
        }
        run.log(
            "verify.sandbox",
            false,
            &format!(
                "finished elapsed_ms={} pass={} fail={} skip={}",
                run.start.elapsed().as_millis(),
                run.pass,
                run.fail,
                run.skip
            ),
        );
        let reason = if !self.idle() || self.dev.cleanup.is_some() {
            Some("scene_or_worker_busy")
        } else if self.test_pack().is_none() {
            Some("enable_pack_with_testCaptions")
        } else if !target.is_some_and(|id| self.dev.targets.contains_key(id)) {
            Some("select_nearby_target")
        } else {
            None
        };
        if let Some(why) = reason {
            run.skip("live.scene", why);
        } else {
            if pair && call(native, 14, 0, 0, "", "") != Ok(1) {
                run.skip("live.sexlab", "adapter_not_ready");
                run.pair = false;
            }
            if self.developer_test("full", target, run.pair, locale) {
                run.log(
                    "verify.live",
                    false,
                    &format!(
                        "queued owner={} pair={} close_F8=true",
                        self.dev.owner, run.pair
                    ),
                );
                self.verification = Some(run);
                return true;
            }
            run.check(
                "live.start",
                false,
                "target_unavailable_or_no_valid_visitor",
            );
        }
        self.dev.result = run.summary();
        true
    }
    pub(super) fn finish_verification(&mut self) {
        let Some(mut run) = self.verification.take() else {
            return;
        };
        let d = &self.dev;
        run.check("live.spawn", d.spawned, "");
        let expected = if run.pair { 5 } else { 2 };
        run.check(
            "live.captions",
            d.lines == expected,
            &format!("received={} expected={expected}", d.lines),
        );
        if run.pair {
            run.check(
                "live.sexlab",
                d.started && d.ended && d.during == 2,
                &format!(
                    "started={} ended={} captions={}",
                    d.started, d.ended, d.during
                ),
            );
        }
        if d.arrived == 0 && !run.travel_failed {
            if d.spawned {
                run.warn("no_route_observed");
            }
            run.skip("live.travel", "no_route_observed");
        } else if d.arrived == 2 && d.walked < 2 && !run.travel_failed {
            run.skip("live.travel", "insufficient_displacement");
        } else {
            run.check(
                "live.travel",
                d.walked == 2 && !run.travel_failed,
                &format!("legs={}/2 arrived={}/2", d.walked, d.arrived),
            );
        }
        if !run.route_only {
            if run.seen {
                run.check("live.visibility", true, "los_both=1 duration_ms>=1500");
            } else {
                run.skip("live.visibility", "no_continuous_los_within_600");
            }
        }
        run.check("live.scene", !d.failed, "");
        if let Some(t) = run.released_at {
            let ms = t.elapsed().as_millis();
            run.log("verify.live", false, &format!("release_ms={ms}"));
            if ms > 2000 {
                run.warn(&format!("slow_cleanup elapsed_ms={ms}"));
            }
        }
        run.check(
            "live.cleanup",
            d.cleanup.is_none() && !self.visit.departing && self.visit.operation.is_none(),
            "scope_released",
        );
        self.dev.result = run.summary();
    }
    pub(super) fn abort_verification(&mut self, why: &str) {
        if let Some(mut run) = self.verification.take() {
            run.check("live.interrupted", false, why);
            self.dev.result = format!("{} · {why}", run.summary());
            self.dev.aborted = true;
        }
    }
    pub(super) fn check_verification_time(&mut self, locale: &str) {
        let Some(run) = &mut self.verification else {
            return;
        };
        let (phase, limit) = if self.visit.departing {
            ("exit", 135)
        } else if self.visit.operation.is_some() {
            ("enter", 100)
        } else if self.pending_sexlab.is_some() {
            ("external", 1920)
        } else if self.dev.cleanup.is_some() {
            ("cleanup", 60)
        } else if self.dev.queued.is_some() {
            ("queue", 45)
        } else {
            ("dialogue", 120)
        };
        if run.timeout(phase, limit, Instant::now()) {
            let mut run = self.verification.take().unwrap();
            run.check("live.interrupted", false, &format!("timeout phase={phase}"));
            self.developer_test("clear", None, false, locale);
            self.dev.result = format!("{} · timeout: {phase}", run.summary());
            self.dev.aborted = true;
        }
    }
}

// All simulated placement, UI, travel and release requests terminate here.
unsafe extern "C" fn sandbox_host(
    cmd: u32,
    _: u32,
    _: u32,
    _: *const c_char,
    _: *const c_char,
) -> u32 {
    match cmd {
        2 => 0xff000010,
        23 => 259,
        29 | 33 => 0,
        _ => 1,
    }
}
fn sample(w: &mut NativeScenes, distance: u32) -> Check {
    let row = json!([{"actor":"Skyrim.esm:000010","reference":16,"distance":distance,"eligible":true,"adultFemale":true,"potential":true,"locations":["LOC_WORK"]}]);
    w.actor_snapshot(row.to_string().as_bytes(), true)
        .map_err(|_| "actor_snapshot".into())
}
fn require(ok: bool, why: &str) -> Check {
    if ok { Ok(()) } else { Err(why.into()) }
}
fn action(s: &str) -> String {
    format!("act:demo.{s}|{ACTOR}")
}
fn offers(w: &NativeScenes, s: &str) -> bool {
    w.interaction_rows("zh-CN")
        .iter()
        .any(|(k, _, b)| *b && *k == action(s))
}
fn drive(w: &mut NativeScenes, mut reply: Option<&str>) -> Check {
    for _ in 0..32 {
        w.tick_world(1, 0, true, 0., true, "zh-CN");
        if w.pending_choice.is_some() {
            let choice = reply.take().ok_or("unexpected_prompt")?;
            w.finish_choice(Some(choice.into()))
                .map_err(|_| "choice_rejected")?;
            require(
                w.finish_choice(Some(choice.into())).is_err(),
                "duplicate_choice_accepted",
            )?;
        }
        if w.active.is_none() && reply.is_none() {
            return Ok(());
        }
    }
    Err("missing_prompt_or_stalled_scene".into())
}
fn play(w: &mut NativeScenes, s: &str, reply: Option<&str>) -> Check {
    require(
        offers(w, s) && w.interact(&action(s)),
        &format!("not_available={s}"),
    )?;
    require(!w.interact(&action(s)), "duplicate_action_accepted")?;
    drive(w, reply)
}
fn save(w: &NativeScenes) -> Result<Value, String> {
    w.save().map_err(|_| "save_failed".into())
}
fn reload(w: &mut NativeScenes) -> Check {
    let snapshot = save(w)?;
    w.restore(snapshot.to_string().as_bytes())
        .map_err(|_| "restore_failed")?;
    sample(w, 80)
}
fn story(w: &mut NativeScenes) -> Check {
    require(
        !offers(w, "news:news") && !offers(w, "mystery:choose"),
        "premature_unlock",
    )?;
    play(w, "mystery:search", None)?;
    play(w, "mystery:choose", Some("yes"))?;
    require(!offers(w, "mystery:keep"), "opposite_ending_visible")?;
    play(w, "mystery:return", None)?;
    require(offers(w, "news:news"), "export_not_readable")?;
    w.set_disabled_packs(&BTreeSet::from(["demo.mystery".into()]), "zh-CN");
    require(!offers(w, "news:news"), "disabled_export_visible")?;
    w.set_disabled_packs(
        &BTreeSet::from(["demo.hello".into(), "demo.visit".into()]),
        "zh-CN",
    );
    require(offers(w, "news:news"), "reenable_failed")
}
fn controls(w: &mut NativeScenes) -> Check {
    story(w)?;
    play(w, "investigate:track", None)?;
    require(w.purge_pack("demo.mystery", false), "purge_rejected")?;
    require(
        save(w)?["simulation"]["history"]
            .as_array()
            .is_some_and(|h| h.len() == 1)
            && offers(w, "news:news")
            && !offers(w, "mystery:search"),
        "purge_lost_state_or_foreign_history",
    )?;
    require(
        w.maintain_events(Some("demo.mystery")) && w.maintain_events(None),
        "rearm_or_clear_rejected",
    )?;
    reload(w)?;
    require(
        offers(w, "mystery:search")
            && offers(w, "news:news")
            && save(w)?["simulation"]["history"] == json!([]),
        "reload_lost_replay_or_facts",
    )?;
    require(
        w.purge_pack("demo.mystery", true)
            && !offers(w, "news:news")
            && offers(w, "investigate:ask")
            && offers(w, "mystery:search")
            && !offers(w, "mystery:choose"),
        "restart_scope_or_stage",
    )
}
fn interruption(w: &mut NativeScenes) -> Check {
    require(
        w.interact(&action("mystery:search"))
            && w.simulation.interrupt(1, &w.graphs, "cancelled")
            && !w.simulation.interrupt(1, &w.graphs, "cancelled"),
        "interrupt_not_consumed_once",
    )?;
    play(w, "mystery:retry", None)?;
    play(w, "mystery:choose", Some("no"))?;
    require(!offers(w, "mystery:return"), "wrong_ending")?;
    play(w, "mystery:keep", None)?;
    require(!offers(w, "news:news"), "private_ending_leaked")
}
fn replay(w: &mut NativeScenes) -> Check {
    drive(w, Some("yes"))?;
    w.set_repeats(&BTreeSet::from(["demo.hello".into()]));
    w.actor_snapshot(b"[]", true).map_err(|_| "leave")?;
    w.tick_world(1, 0, true, 2., true, "zh-CN");
    sample(w, 900)?;
    w.tick_world(1, 0, true, 0.1, true, "zh-CN");
    require(w.active.is_none(), "triggered_at_900")?;
    sample(w, 80)?;
    drive(w, Some("no"))?;
    w.tick_world(1, 0, true, 7., true, "zh-CN");
    require(
        w.active.is_none()
            && save(w)?["simulation"]["history"]
                .as_array()
                .is_some_and(|h| h.len() == 2),
        "replay_count_or_loop",
    )
}
fn advance(w: &mut NativeScenes, h: f64, cell: u32) {
    w.simulation.advance(
        &w.graphs,
        &w.profiles,
        h,
        w.options,
        |_| (259, cell),
        |_, _| true,
    );
}
fn plan(w: &mut NativeScenes) -> Result<Value, String> {
    w.actor_snapshot(b"[]", true).map_err(|_| "leave")?;
    advance(w, 3., 1);
    let snapshot = save(w)?;
    let e = &snapshot["simulation"]["pending"]["1"];
    require(
        e["source"] == "demo.visit:first"
            && e["scheduled"] == true
            && e["duration"] == 3.
            && e["rival"].is_string(),
        &format!(
            "expected_pending_appointment source={} scheduled={} clock={}",
            e["source"], e["scheduled"], snapshot["simulation"]["clock"]
        ),
    )?;
    Ok(e.clone())
}
fn cancel_plan(w: &mut NativeScenes) -> Check {
    let e = plan(w)?;
    advance(w, 2., 2);
    let snapshot = save(w)?;
    let s = &snapshot["simulation"];
    require(
        s["pending"]["1"].is_null()
            && s["rivals"][e["rival"].as_str().ok_or("no_guest")?]["busy_until"] == 0.
            && s["actors"][ACTOR]["meetings"] == 0,
        "cancel_leaked_reservation_or_count",
    )
}
fn revisit(w: &mut NativeScenes) -> Check {
    let e = plan(w)?;
    advance(w, 2., 1);
    require(
        w.simulation.meeting_open(1)
            && w.simulation.witness(1, &w.graphs)
            && !w.simulation.witness(1, &w.graphs),
        "meeting_or_duplicate_witness",
    )?;
    w.simulation.settle(
        1,
        &w.graphs,
        &mut w.profiles,
        w.options,
        "read",
        Some("read"),
    );
    require(w.maintain_events(None), "cleanup_rejected")?;
    advance(w, 12., 2);
    let snapshot = save(w)?;
    let next = &snapshot["simulation"]["pending"]["2"];
    require(
        next["source"] == "demo.visit:again"
            && next["rival"] == e["rival"]
            && next["destination"] == 2
            && snapshot["simulation"]["journal"]["actors"][ACTOR]["pools"]["demo.visit:road"][0]
                == 2,
        "recall_cross_cell_or_pool",
    )
}
fn appointment_reload(w: &mut NativeScenes) -> Check {
    let e = plan(w)?;
    reload(w)?;
    require(
        save(w)?["simulation"]["pending"]["1"] == e,
        "pending_changed_after_reload",
    )?;
    advance(w, 2., 1);
    reload(w)?;
    advance(w, 0., 1);
    let snapshot = save(w)?;
    let s = &snapshot["simulation"];
    require(
        s["actors"][ACTOR]["meetings"] == 1 && s["pending"]["1"]["scheduled"] == false,
        "appointment_double_count_or_missing",
    )
}
fn natural_reload(w: &mut NativeScenes) -> Check {
    // The same world ticks used by the game, without start_action or an injected pending event.
    w.tick_world(1, 0, true, 0., true, "zh-CN");
    require(w.active.is_some(), "natural_scene_missing")?;
    reload(w)?;
    drive(w, Some("yes"))?;
    for _ in 0..2 {
        reload(w)?;
        w.tick_world(1, 0, true, 7., true, "zh-CN");
        let state = save(w)?;
        require(
            w.active.is_none()
                && state["simulation"]["history"]
                    .as_array()
                    .is_some_and(|h| h.len() == 1)
                && state["simulation"]["pending"] == json!({}),
            "natural_scene_replayed",
        )?;
    }
    Ok(())
}
fn independent_saves(w: &mut NativeScenes) -> Check {
    let before = save(w)?;
    story(w)?;
    let after = save(w)?;
    for (slot, known) in [
        (&before, false),
        (&after, true),
        (&before, false),
        (&after, true),
    ] {
        w.restore(slot.to_string().as_bytes())
            .map_err(|_| "slot_restore")?;
        sample(w, 80)?;
        let actual = save(w)?;
        require(
            offers(w, "news:news") == known
                && ["history", "journal", "pending"]
                    .iter()
                    .all(|k| actual["simulation"][*k] == slot["simulation"][*k]),
            "cross_save_state_leak",
        )?;
    }
    Ok(())
}
fn disabled_appointment(w: &mut NativeScenes) -> Check {
    let event = plan(w)?;
    w.set_disabled_packs(&w.graphs.packages.keys().cloned().collect(), "zh-CN");
    reload(w)?;
    require(
        save(w)?["simulation"]["pending"]["1"] == event,
        "disabled_plan_lost",
    )?;
    w.set_disabled_packs(
        &w.graphs
            .packages
            .keys()
            .filter(|s| s.as_str() != "demo.visit")
            .cloned()
            .collect(),
        "zh-CN",
    );
    advance(w, 2., 1);
    reload(w)?;
    require(
        w.simulation.meeting_open(1) && save(w)?["simulation"]["actors"][ACTOR]["meetings"] == 1,
        "re_enabled_meeting_count",
    )
}
fn fixed_target(w: &mut NativeScenes) -> Check {
    require(!offers(w, "fixed:work"), "fixed_action_on_wrong_actor")?;
    w.actor_snapshot(br#"[{"actor":"Skyrim.esm:0E1BA9","reference":924585,"distance":80,"eligible":true,"adultFemale":true,"potential":true,"locations":["LOC_WORK"]}]"#,true).map_err(|_|"fixed_snapshot")?;
    let key = "act:demo.fixed:work|skyrim.esm:0E1BA9";
    require(w.interact(key), "fixed_action_unavailable")?;
    drive(w, None)?;
    require(!w.interact(key), "fixed_once_repeated")
}
type Case = (
    &'static str,
    &'static [&'static str],
    fn(&mut NativeScenes) -> Check,
);
const STORY: &[&str] = &["demo.mystery", "demo.news", "demo.investigate"];
fn stale_receipts(w: &mut NativeScenes) -> Check {
    let before = save(w)?;
    require(
        w.travel_event(br#"{"operation":"expired","status":"completed"}"#)
            .is_err()
            && w.finish_choice(Some("stale".into())).is_err()
            && save(w)? == before,
        "unexpected_stale_receipt",
    )
}
fn record_window(w: &mut NativeScenes) -> Check {
    // Only the private fixture is modified. Exercise 0.4 against the same game clock and loader.
    let s = &mut w
        .graphs
        .packages
        .get_mut("demo.investigate")
        .ok_or("missing_sample")?
        .story;
    s.records=serde_json::from_value(json!({
        "demo.investigate:stage":{"kind":"evidence","ttlHours":3,"labels":{"tracks":"trackScene"},"confidence":90}
    })).map_err(|_|"record_definition")?;
    s.rules.get_mut("demo.investigate:ask").ok_or("missing_question")?.requires=
        Some(serde_json::from_value(json!({"all":[{"after":{"key":"demo.investigate:stage","hours":1}},{"evidence":{"key":"demo.investigate:stage","min":90}}]})).map_err(|_|"record_condition")?);
    play(w, "investigate:track", None)?;
    require(!offers(w, "investigate:ask"), "early_question")?;
    advance(w, 1., 1);
    reload(w)?;
    require(offers(w, "investigate:ask"), "lost_evidence")?;
    advance(w, 2., 1);
    require(!offers(w, "investigate:ask"), "expired_evidence_visible")
}
const CASES: &[Case] = &[
    (
        "sandbox.evidence_window_reload",
        &["demo.investigate"],
        record_window,
    ),
    ("sandbox.stale_receipts", &["demo.hello"], stale_receipts),
    (
        "sandbox.natural_reload_once",
        &["demo.hello"],
        natural_reload,
    ),
    ("sandbox.independent_saves", STORY, independent_saves),
    (
        "sandbox.disabled_appointment",
        &["demo.visit"],
        disabled_appointment,
    ),
    ("sandbox.fixed_target", &["demo.fixed"], fixed_target),
    (
        "sandbox.actions_conditions_endings_cross_pack",
        STORY,
        story,
    ),
    ("sandbox.purge_rearm_clear_reload_restart", STORY, controls),
    ("sandbox.interrupt_alternate_ending", STORY, interruption),
    ("sandbox.replay_900_to_80", &["demo.hello"], replay),
    ("sandbox.cancel_release", &["demo.visit"], cancel_plan),
    (
        "sandbox.appointment_reload_once",
        &["demo.visit"],
        appointment_reload,
    ),
    (
        "sandbox.witness_recall_cross_cell_pool",
        &["demo.visit"],
        revisit,
    ),
];

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn verification_clock_excludes_pauses_and_resets_on_transition() {
        let w = NativeScenes::default();
        let mut run = w.begin_run(sandbox_host, None, false, "en-US", true);
        let now = run.tick;
        assert!(!run.timeout("enter", 2, now));
        assert!(!run.timeout("enter", 2, now + Duration::from_secs(500)));
        assert!(!run.timeout("exit", 1, now + Duration::from_secs(501)));
        assert!(run.timeout("exit", 1, now + Duration::from_secs(502)));
        run.warn("slow_exit");
        assert!(
            run.summary()
                .starts_with("PASS · passed 0 · failed 0 · skipped 0 · warnings 1")
        );
    }
    #[test]
    fn verification_sandbox_preserves_game_and_reports_missing_target() {
        let mut w = crate::native_scenes::NativeScenes::default();
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        assert!(w.configure(&root.join("packs"), sandbox_host).is_empty());
        w.verification_root = root.join("docs/author/samples");
        sample(&mut w, 80).unwrap();
        let before = save(&w).unwrap();
        assert!(w.developer_test("verify", None, false, "zh-CN"));
        assert_eq!(before, save(&w).unwrap());
        assert!(
            w.dev
                .result
                .starts_with("PARTIAL · 通过 15 · 失败 0 · 跳过 1"),
            "{}",
            w.dev.result
        );
        w.verification_root = root.join("target/absent-pack-directory");
        assert!(w.developer_test("verify", None, false, "zh-CN"));
        assert!(w.dev.result.starts_with("FAIL"));
    }
    #[test]
    fn each_sandbox_case_works() {
        let mut fixture = NativeScenes::default();
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/author/samples");
        assert!(fixture.configure(&path, sandbox_host).is_empty());
        for (name, packs, case) in CASES {
            let mut w = NativeScenes {
                graphs: fixture.graphs.clone(),
                native: Some(sandbox_host),
                ..Default::default()
            };
            let disabled = w
                .graphs
                .packages
                .keys()
                .filter(|k| !packs.contains(&k.as_str()))
                .cloned()
                .collect();
            w.set_disabled_packs(&disabled, "zh-CN");
            sample(&mut w, 80).unwrap();
            assert_eq!(case(&mut w), Ok(()), "{name}");
        }
    }
}
