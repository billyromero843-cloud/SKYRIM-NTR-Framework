//! Single active SceneRunner driven by the Skyrim main-thread adapter.
mod developer;
mod director;
mod persistence;
mod quests;
mod tracking;
mod verification;
mod visit;
use tracking::{ActorCircle, ActorSample, SceneTarget};
#[cfg(test)]
mod integration;
use crate::{
    game_graph::GameGraphs,
    profiles::{ActorKey, ProfileStore},
    resources::{Instance, InstanceKey, Placement, ResourceHost, ResourceInstances},
    scene::{HostCommand, HostReply, SceneHost, SceneRunner, SceneStatus},
};
use framework_api::{
    TextRef,
    resource::{Lifetime, ResourceDefinition},
    scene::{ActorId, Observation, OperationId, SceneId, SexLabCapability, SexLabEndReason},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    ffi::{CString, c_char},
    path::Path,
};

// All pointers are borrowed for one call. No callback may re-enter Rust.
pub(crate) type Native = unsafe extern "C" fn(u32, u32, u32, *const c_char, *const c_char) -> u32;

#[derive(Default)]
pub(crate) struct NativeScenes {
    quests: quests::Session,
    verification_root: std::path::PathBuf,
    load_errors: Vec<String>,
    verification: Option<verification::Run>,
    visit: visit::Visit,
    pub(crate) dev: developer::Developer,
    handoff: Option<u64>,
    log_level: u8,
    last_node: Option<(u64, String)>,
    simulation: crate::simulation::Simulation,
    worker: Option<std::thread::JoinHandle<crate::simulation::Simulation>>,
    pub(crate) background: bool,
    pub(crate) invalid_samples: u8,
    checkpoints: BTreeMap<u64, (String, crate::scene::Checkpoint)>,
    legacy: Vec<persistence::Legacy>,
    note_receipt: Option<(String, u64, u32)>,
    pub(crate) options: crate::simulation::Options,
    pub(crate) manual: BTreeSet<String>,
    pub(crate) candidates: BTreeSet<String>,
    pub(crate) names: BTreeMap<String, String>,
    archive_names: BTreeMap<String, String>,
    deferred: Vec<Subject>,
    graphs: GameGraphs,
    native: Option<Native>,
    resources: ResourceInstances,
    quarantine: Vec<Instance>,
    profiles: crate::profiles::ProfileStore,
    completed: BTreeSet<String>,
    sequence: u64,
    active: Option<Active>,
    // Session-only, for a running scene and its immediate visitor handoff.
    scene_target: Option<SceneTarget>,
    pending_choice: Option<OperationId>,
    pending_dialogue: Option<OperationId>,
    pending_sexlab: Option<SexLabOperation>,
    pending_travel: BTreeSet<String>,
    cleanup_ticks: u32,
    cleanup_failures: BTreeMap<InstanceKey, u8>,
    missing_ticks: u32,
    sexlab_enabled: bool,
    eligible: BTreeSet<String>,
    absent_once: BTreeSet<String>,
    current: BTreeMap<String, u32>,
    eligibility_seeded: bool,
    waiting: VecDeque<Job>,
    circle: ActorCircle,
}
const ENTER: &str = "core:actor.entered";
const RESPONSE: &str = "core:response.committed";
const STAGE: &str = "core:stage.changed";
const MAX_QUEUE: usize = 128;

struct SexLabOperation {
    id: OperationId,
    scene: SceneId,
    actors: Vec<ActorId>,
    running: bool,
}

#[derive(Clone, Serialize, Deserialize)]
struct Subject {
    key: ActorKey,
    #[serde(skip)]
    reference: u32,
    hook: String,
    once: bool,
    mode: framework_api::pack::HookMode,
    response: Option<String>,
    depth: u8,
}
enum Job {
    Hook {
        graph: String,
        subject: Subject,
    },
    Scene {
        graph: String,
        once: bool,
        event: Option<Observation>,
    },
}
struct Active {
    persistent_scope: Option<String>,
    event_id: Option<u64>,
    id: String,
    once: bool,
    runner: SceneRunner,
    subject: Option<Subject>,
}

impl NativeScenes {
    pub(crate) fn set_logging(&mut self, level: u8, hud: bool, zh: bool, target: Option<&str>) {
        self.log_level = level;
        self.simulation.log_level = level;
        if level == 0 {
            self.simulation.trace.clear();
            self.simulation.lost_trace = 0;
        }
        let Some(n) = self.native else { return };
        let key = target.and_then(|s| ActorKey::parse(s).ok());
        let flags = u32::from(level) | (u32::from(hud) << 8) | (u32::from(zh) << 9);
        let _ = call(
            n,
            26,
            flags,
            key.as_ref().map_or(0, |k| k.form_id),
            key.as_ref().map_or("", |k| k.plugin.as_str()),
            "",
        );
    }
    pub(crate) fn report(&self, level: u32, topic: &str, message: &str) {
        if let Some(n) = self.native.filter(|_| u32::from(self.log_level) >= level) {
            let _ = call(n, 27, level, 0, message, topic);
        }
    }
    fn drain_logs(&mut self) {
        if let Some(n) = self.native {
            for (level, line) in self.simulation.trace.drain(..) {
                let _ = call(n, 27, level, 0, &line, "sim.decision");
            }
            let lost = std::mem::take(&mut self.simulation.lost_trace);
            if lost > 0 {
                self.report(2, "sim.limit", &format!("suppressed={lost}"));
            }
        }
    }
    pub fn configure(&mut self, root: &Path, native: Native) -> Vec<String> {
        self.verification_root = root.with_file_name("NTRFramework").join("Verification");
        let (mut graphs, mut errors) = GameGraphs::scan(root);
        for (tag, raw) in [
            (
                "zh-CN",
                include_str!("../../../resources/locales/zh-CN.json"),
            ),
            (
                "en-US",
                include_str!("../../../resources/locales/en-US.json"),
            ),
        ] {
            graphs
                .runtime
                .register_locale("core", tag, raw)
                .expect("embedded catalog");
        }
        graphs.runtime.set_default_locale("core", "en-US");
        self.circle = ActorCircle::load(root).unwrap_or_else(|error| {
            errors.push(format!("actor-circle.json: {error}; using defaults"));
            ActorCircle::default()
        });
        self.graphs = graphs;
        self.load_errors.clone_from(&errors);
        self.native = Some(native);
        errors
    }

    fn enqueue(
        &mut self,
        event: &str,
        key: &ActorKey,
        reference: u32,
        response: Option<&str>,
        depth: u8,
    ) {
        use framework_api::pack::HookMode::*;
        if depth > 4 {
            if let Some(n) = self.native {
                let _ = call(n, 7, 0, 0, "hook recursion limit reached", event);
            }
            return;
        }
        let Some(profile) = self.profiles.get(key) else {
            return;
        };
        let candidates =
            self.graphs
                .hooks()
                .iter()
                .filter(|(owner, hook)| self.graphs.package_enabled(owner) && self.graphs.graph_enabled(&hook.graph))
                .map(|(_, hook)| hook)
                .filter(|hook| {
                    hook.hook == event
                        && !self.legacy.iter().any(|l|l.matches_hook(key,&hook.id))
                        && (!hook.once_per_actor
                             || ((!profile.once_per_actor.contains(&hook.id) || self.graphs.repeats(&hook.id))
                                && !self.waiting.iter().any(|job| {
                                    matches!(job, Job::Hook { subject, .. } if subject.key == *key && subject.hook == hook.id)
                                })
                                && !self
                                    .active
                                    .as_ref()
                                    .and_then(|a| a.subject.as_ref())
                                    .is_some_and(|sub| sub.key == *key && sub.hook == hook.id)))
                })
                .collect::<Vec<_>>();
        let replacement = candidates
            .iter()
            .find(|hook| hook.mode == Replace)
            .map(|hook| hook.id.as_str());
        for hook in candidates.into_iter().filter(|hook| match hook.mode {
            Observe => true,
            Append => replacement.is_none(),
            Replace => replacement == Some(hook.id.as_str()),
        }) {
            let subject = Subject {
                key: key.clone(),
                reference,
                hook: hook.id.clone(),
                once: hook.once_per_actor,
                mode: hook.mode,
                response: response.map(str::to_owned),
                depth,
            };
            if self.waiting.len() >= MAX_QUEUE {
                if let Some(n) = self.native {
                    let _ = call(n, 7, 0, 0, "hook queue full", event);
                }
                if depth > 0 {
                    self.deferred.push(subject);
                }
                continue;
            }
            self.waiting.push_back(Job::Hook {
                graph: hook.graph.clone(),
                subject,
            });
        }
    }

    fn next_scene(&mut self) -> Option<Active> {
        if self.awaiting_release() {
            return None;
        }
        if let Some(test) = self.dev.queued.take() {
            return Some(test);
        }
        if let Some(resumed) = self.resume_legacy() {
            return Some(resumed);
        }
        while let Some(job) = self.waiting.pop_front() {
            let (graph, once, event, subject) = match job {
                Job::Hook { graph, mut subject } => {
                    let Some(&reference) = self.current.get(&subject.key.stable_id()) else {
                        if subject.depth > 0 {
                            self.deferred.push(subject);
                        }
                        continue;
                    };
                    let Some(profile) = self.profiles.get(&subject.key) else {
                        continue;
                    };
                    if subject.once
                        && profile.once_per_actor.contains(&subject.hook)
                        && !self.graphs.repeats(&subject.hook)
                    {
                        continue;
                    }
                    subject.reference = reference;
                    (graph, false, None, Some(subject))
                }
                Job::Scene { graph, once, event } => {
                    if once && self.completed.contains(&graph) && !self.graphs.repeats(&graph) {
                        continue;
                    }
                    (graph, once, event, None)
                }
            };
            let Some(definition) = self.graphs.runtime.graph(&graph) else {
                continue;
            };
            let Ok(mut runner) = SceneRunner::new(definition.clone()) else {
                continue;
            };
            if let Some(event) = event {
                runner.observe(event);
            }
            return Some(Active {
                persistent_scope: None,
                event_id: None,
                id: graph,
                once,
                runner,
                subject,
            });
        }
        self.next_event()
    }

    #[cfg(test)]
    pub fn tick(&mut self, cell: u32, location: u32, elapsed: f64, enabled: bool, locale: &str) {
        self.tick_world(cell, location, true, elapsed, enabled, locale);
    }

    pub fn tick_world(
        &mut self,
        cell: u32,
        location: u32,
        interior: bool,
        elapsed: f64,
        enabled: bool,
        locale: &str,
    ) {
        if cell == 0 {
            return;
        }
        let events = self.graphs.sample_world(
            cell.to_string(),
            if location == 0 {
                String::new()
            } else {
                location.to_string()
            },
            interior,
        );
        self.cleanup_ticks = self.cleanup_ticks.wrapping_add(1);
        if self.visit.cleanup_due > 0 || self.cleanup_ticks % 25 == 0 {
            self.visit.cleanup_due = self.visit.cleanup_due.saturating_sub(1);
            self.cleanup_interrupted();
        }
        self.check_test_cleanup();
        self.check_verification_time(locale);
        if !enabled {
            self.quests.active = false;
            self.quests.context.fields.clear();
            if self.handoff.take().is_some() {
                if let Some(native) = self.native {
                    self.resources
                        .release_scene(&mut World(native), &self.sequence.to_string());
                }
            }
            for job in self.waiting.drain(..) {
                match job {
                    Job::Hook { subject, .. } if subject.depth > 0 => self.deferred.push(subject),
                    _ => {}
                }
            }
            self.cancel(locale);
            return;
        }
        let Some(native) = self.native else { return };
        self.graphs.world = crate::game_graph::WorldSample::decode(
            call(native, 34, 0, 0, "", "").unwrap_or_default(),
            interior,
        );
        self.graphs.world.skills = call(native, 37, 0, 0, "", "").unwrap_or_default();
        self.advance_quests(cell, location, elapsed, locale, native);
        self.advance_simulation(elapsed, native);
        self.drain_logs();
        if self.log_level >= 2 && (self.cleanup_ticks % 10 == 1 || elapsed >= 1.) {
            self.report(
                2,
                "sim.stats",
                &format!(
                    "{} queue={} resources={} isolated={} worker={}",
                    self.simulation.stats(),
                    self.waiting.len(),
                    self.resources.entries().count(),
                    self.isolated(),
                    self.worker.is_some()
                ),
            );
        }
        for event in events {
            if let Some(active) = &mut self.active {
                active.runner.observe(event.clone());
            }
            for trigger in self.graphs.matching_triggers(&event) {
                if self.waiting.len() >= MAX_QUEUE {
                    let _ = call(
                        native,
                        7,
                        0,
                        0,
                        "trigger queue full; event skipped",
                        &trigger.graph,
                    );
                    break;
                }
                if (trigger.once_per_save
                    && self.completed.contains(&trigger.graph)
                    && !self.graphs.repeats(&trigger.graph))
                    || self.legacy.iter().any(|l| l.graph == trigger.graph)
                    || self
                        .active
                        .as_ref()
                        .is_some_and(|active| active.id == trigger.graph)
                    || self.waiting.iter().any(
                        |job| matches!(job, Job::Scene { graph, .. } if graph == &trigger.graph),
                    )
                {
                    continue;
                }
                self.waiting.push_back(Job::Scene {
                    graph: trigger.graph.clone(),
                    once: trigger.once_per_save,
                    event: Some(event.clone()),
                });
            }
        }
        if self.visit.departing {
            if self.visit.cell != cell {
                self.cancel_reason(locale, "playerLeft");
            } else if std::mem::take(&mut self.visit.reroute) {
                // Wait for the old Papyrus slot to be released before assigning again.
                let run = self
                    .verification
                    .as_ref()
                    .map(|r| r.id.to_string())
                    .unwrap_or_default();
                let v = &mut self.visit;
                v.retried = true;
                let alt = call(native, 30, v.door, v.actor, &run, &v.exit.to_string())
                    .unwrap_or_default();
                if alt == v.exit || !v.walk(native, v.actor, alt, true) {
                    self.visit_result("alternate_unavailable", false, 0., false);
                    self.cleanup_interrupted();
                    self.check_test_cleanup();
                }
            }
            return;
        }
        let invalid_trip = self.visit.operation.is_some()
            && (self.visit.cell != cell
                || self.active.as_ref().is_none_or(|a| {
                    a.subject
                        .as_ref()
                        .is_none_or(|s| call(native, 31, s.reference, 0, "", "") != Ok(1))
                        || a.event_id
                            .is_some_and(|id| !self.simulation.meeting_open(id))
                }));
        if self.visit.interrupted || invalid_trip {
            let event = self.active.as_ref().and_then(|a| a.event_id);
            let reason = if self.visit.interrupted {
                "travelFailed"
            } else if self.visit.cell != cell {
                "playerLeft"
            } else if event.is_some_and(|id| !self.simulation.meeting_open(id)) {
                "timeout"
            } else if self
                .active
                .as_ref()
                .and_then(|a| a.subject.as_ref())
                .is_some_and(|s| call(native, 33, s.reference, 0, "", "") == Ok(1))
            {
                "combat"
            } else {
                "actorUnavailable"
            };
            self.cancel_reason(locale, reason);
            if let Some(id) = event {
                self.checkpoints.remove(&id);
                self.simulation.miss_visit(id);
            }
            return;
        }
        if self.visit.operation.is_some() {
            return;
        }
        if self.active.is_none() && self.worker.is_none() {
            if let Some(active) = self.next_scene() {
                let Some(sequence) = self.sequence.checked_add(1) else {
                    return;
                };
                let mut continued = false;
                if let Some(event) = self.handoff.take() {
                    if active.event_id == Some(event) && !self.simulation.unread(event) {
                        continued = true;
                        self.resources
                            .handoff_rival(self.sequence.to_string(), sequence.to_string());
                    } else {
                        self.visit.stop(native);
                        self.resources
                            .release_scene(&mut World(native), &self.sequence.to_string());
                    }
                }
                if !continued {
                    self.scene_target = active
                        .subject
                        .as_ref()
                        .filter(|_| self.dev.running || active.event_id.is_some())
                        .map(|s| SceneTarget::new(s, cell));
                }
                self.sequence = sequence;
                if self.dev.running {
                    if let Some(run) = &self.verification {
                        run.log(
                            "verify.live",
                            false,
                            &format!("stage=start seq={sequence} cell={cell:08X}"),
                        );
                    }
                    self.dev.result = if locale == "zh-CN" {
                        "测试进行中"
                    } else {
                        "Running test"
                    }
                    .into();
                }
                if self.log_level >= 2 {
                    self.report(
                        2,
                        "scene.start",
                        &format!(
                            "seq={sequence} graph={} event={:?} actor={:?}",
                            active.id,
                            active.event_id,
                            active.subject.as_ref().map(|s| s.key.stable_id())
                        ),
                    );
                }
                self.missing_ticks = 0;
                self.active = Some(active);
            } else if self.handoff.take().is_some() {
                self.scene_target = None;
                self.visit.stop(native);
                self.resources
                    .release_scene(&mut World(native), &self.sequence.to_string());
            }
        }
        if self.pending_travel.is_empty()
            && self.pending_sexlab.is_none()
            && !self.scene_subject_present(native, cell)
        {
            self.visit.visible_since = None;
            if let Some(run) = &mut self.verification {
                run.observe(false);
            }
            self.missing_ticks += 1;
            if self.missing_ticks >= 20 {
                self.cancel_reason(locale, "playerLeft");
            }
            return;
        }
        self.missing_ticks = 0;
        let Some(active) = &mut self.active else {
            return;
        };
        let node = active.runner.current_node().to_owned();
        if self.log_level >= 3
            && !self
                .last_node
                .as_ref()
                .is_some_and(|(seq, n)| *seq == self.sequence && n == &node)
        {
            let _ = call(
                native,
                27,
                3,
                0,
                &format!("seq={} graph={} node={node}", self.sequence, active.id),
                "scene.node",
            );
            self.last_node = Some((self.sequence, node.clone()));
        }
        active.runner.clear_last_error();
        if let Some(id) = active.event_id
            && !self.simulation.witnessed(id)
            && self.simulation.meeting_open(id)
            && let Some(subject) = &active.subject
            && let Some(guest) = self
                .resources
                .entries()
                .find(|i| i.key.slot == "rival" && i.key.scope == self.sequence.to_string())
                .and_then(|i| dynamic_id(&i.reference))
            && call(native, 32, subject.reference, guest, "", "") == Ok(1)
        {
            match self.visit.visible_since {
                Some((event, t)) if event == id => {
                    if t.elapsed().as_secs_f32() >= 1.5 {
                        self.simulation.witness(id, &self.graphs);
                    }
                }
                _ => self.visit.visible_since = Some((id, std::time::Instant::now())),
            }
        } else {
            self.visit.visible_since = None;
        }
        let mut transition = None;
        let meeting = active
            .event_id
            .and_then(|id| self.simulation.meeting(id, &self.graphs));
        let mut effects = None;
        let mut host = Host {
            effects: &mut effects,
            resample: &mut self.quests.sampled,
            quest_context: &self.quests.context,
            quests: &mut self.quests.states,
            world: self.graphs.world,
            verification_id: self.verification.as_ref().map(|run| run.id),
            require_door: active
                .event_id
                .is_some_and(|id| self.simulation.has_destination(id)),
            visit: Some(&mut self.visit),
            cell,
            route: self.dev.running || meeting.is_some_and(|m| m.arrival),
            witnessed: active
                .event_id
                .is_some_and(|id| self.simulation.witnessed(id)),
            departure: self.dev.running || meeting.is_some_and(|m| m.departure),
            meeting_open: active.event_id.is_some_and(|id| {
                self.simulation.meeting_open(id) && self.simulation.at_destination(id, cell)
            }),
            handoff: if node == "done"
                && meeting.is_some_and(|m| m.reuse_actor)
                && active
                    .event_id
                    .is_some_and(|id| self.simulation.is_preview(id))
            {
                Some(&mut self.handoff)
            } else {
                None
            },
            log_level: self.log_level,
            persistent_scope: active.persistent_scope.as_deref(),
            event_id: active.event_id,
            names: &self.names,
            rival: if self.dev.running {
                self.dev.rival.as_ref()
            } else {
                active.event_id.and_then(|id| self.simulation.rival(id))
            },
            runtime: &self.graphs.runtime,
            resources: &mut self.resources,
            quarantine: &self.quarantine,
            native,
            locale,
            pending_choice: &mut self.pending_choice,
            pending_dialogue: &mut self.pending_dialogue,
            pending_sexlab: &mut self.pending_sexlab,
            pending_travel: &mut self.pending_travel,
            sexlab_enabled: self.sexlab_enabled,
            profile: &mut self.profiles,
            subject: active.subject.as_ref(),
            owner: active.id.split_once(':').map_or("core", |(owner, _)| owner),
            transition: &mut transition,
            scope: self.sequence.to_string(),
        };
        active.runner.tick(&mut host, elapsed);
        if self.dev.running {
            self.dev.spawned |= self
                .resources
                .entries()
                .any(|i| i.key.scope == self.sequence.to_string() && i.key.slot == "rival");
            self.dev.failed |= active.runner.last_error().is_some();
            if let Some(run) = &mut self.verification
                && let Some(sub) = &active.subject
                && let Some(guest) = self
                    .resources
                    .entries()
                    .find(|i| i.key.scope == self.sequence.to_string() && i.key.slot == "rival")
                    .and_then(|i| dynamic_id(&i.reference))
            {
                run.observe(call(native, 32, sub.reference, guest, "", "") == Ok(1));
            }
        }
        if let Some(error) = active.runner.last_error() {
            if let Some(run) = &self.verification {
                run.log("verify.live", true, &format!("node={node} error={error:?}"));
            }
            let _ = call(
                native,
                7,
                0,
                0,
                &format!("{}: node={node} error={error:?}", active.id),
                "",
            );
        }
        let status = active.runner.status();
        if !matches!(status, SceneStatus::Waiting | SceneStatus::Running) {
            if matches!(status, SceneStatus::Completed(result) if result == "done") && active.once {
                self.completed.insert(active.id.clone());
            }
            let status_text = format!("{}: {status:?}", active.id);
            if let Some(id) = active.event_id {
                if let SceneStatus::Completed(result) = status {
                    self.checkpoints.remove(&id);
                    // A dismissed clue leaves an optional physical copy. The prompt remains
                    // available even if placement fails or the player leaves the area.
                    if let Some(body) = self.simulation.clue(id, &self.graphs).filter(|_| {
                        result == "defer"
                            && !active.runner.fault
                            && !self
                                .resources
                                .entries()
                                .any(|i| i.key.scope == format!("clue:{id}"))
                    }) {
                        use framework_api::resource::{FormTemplate, NoteDefinition};
                        let title = TextRef {
                            owner: "core".into(),
                            key: "sim.clue".into(),
                            args: Default::default(),
                        };
                        let def = ResourceDefinition::Note(NoteDefinition {
                            id: format!("core:clue_{id}"),
                            title: title.clone(),
                            display_name: Some(title),
                            body: body.clone(),
                            item_template: Some(FormTemplate {
                                plugin: "Skyrim.esm".into(),
                                form_id: 0x33761,
                            }),
                            lifetime: Lifetime::Event,
                            recreate_if_missing: false,
                        });
                        let key = InstanceKey {
                            scope: format!("clue:{id}"),
                            slot: "paper".into(),
                        };
                        let _ = self.resources.create_definition(
                            &self.graphs.runtime,
                            &mut World(native),
                            key,
                            &def,
                            "20",
                            locale,
                        );
                    }
                    if active.runner.fault && self.simulation.is_retry(id, &self.graphs, result) {
                        self.simulation.interrupt(id, &self.graphs, "failed");
                        self.simulation.fail(id);
                    } else {
                        self.simulation.settle(
                            id,
                            &self.graphs,
                            &mut self.profiles,
                            self.options,
                            result,
                            active.runner.last_choice(),
                        );
                    }
                    if let Some(success) = self.simulation.intervention_result(id) {
                        let key = if success { "sim.stopped" } else { "sim.failed" };
                        if let Ok(text) = self.graphs.runtime.resolve(
                            locale,
                            &TextRef {
                                owner: "core".into(),
                                key: key.into(),
                                args: Default::default(),
                            },
                        ) {
                            let _ = call(native, 0, 0, 0, &text, "");
                        }
                    }
                    if self.log_level >= 3 {
                        if let Some(info) = active
                            .subject
                            .as_ref()
                            .and_then(|s| self.simulation.relationship(&s.key.stable_id()))
                        {
                            let _ = call(
                                native,
                                27,
                                3,
                                0,
                                &format!(
                                    "event={id} result={result} choice={:?} intervention={:?} {info}",
                                    active.runner.last_choice(),
                                    self.simulation.intervention_result(id)
                                ),
                                "sim.result",
                            );
                        }
                    }
                } else {
                    // Retry the failed node without reissuing earlier external operations.
                    self.checkpoints
                        .insert(id, (active.id.clone(), active.runner.checkpoint()));
                    if self.simulation.interrupt(id, &self.graphs, "failed") {
                        self.checkpoints.remove(&id);
                    } else {
                        self.simulation.fail(id);
                    }
                }
            }
            let _ = call(native, 7, 0, 0, &status_text, "");
            if matches!(status, SceneStatus::Completed(result) if result == "done") {
                if let Some(sub) = &active.subject {
                    if sub.once {
                        if let Some(profile) = self.profiles.get_mut(&sub.key) {
                            profile.once_per_actor.insert(sub.hook.clone());
                        }
                    }
                }
            }
            if self.dev.running {
                let ok = matches!(status,SceneStatus::Completed(result) if result=="done" || result=="tested");
                self.dev.finish(self.sequence, ok);
            }
            let signal = match status {
                SceneStatus::Completed(result) if !active.runner.fault => active
                    .id
                    .split_once(':')
                    .filter(|(p, _)| self.quests.states.contains_key(*p))
                    .map(|(p, g)| (p.to_string(), format!("scene.{g}.{result}"))),
                _ => None,
            };
            self.active = None;
            if let Some((pack, event)) = signal {
                self.quests.sampled = true;
                self.quest_signal(&pack, &event, "", locale);
            }
            if self.handoff.is_none() {
                self.scene_target = None;
            }
        }
        if let Some((pack, requests)) = effects {
            self.apply_quest(&pack, Ok(requests), locale);
        }
        if let Some((sub, response, stage_changed)) = transition {
            if let Some(choice) = response.as_deref() {
                self.enqueue(
                    RESPONSE,
                    &sub.key,
                    sub.reference,
                    Some(choice),
                    sub.depth + 1,
                );
            }
            if stage_changed {
                self.enqueue(STAGE, &sub.key, sub.reference, None, sub.depth + 1);
            }
        }
    }
    pub fn set_sexlab_enabled(&mut self, enabled: bool) {
        self.sexlab_enabled = enabled;
    }

    pub fn travel_event(&mut self, data: &[u8]) -> Result<(), ()> {
        use framework_api::scene::OperationStatus;
        #[derive(Deserialize)]
        struct Event {
            operation: OperationId,
            status: String,
            #[serde(default)]
            displacement: f32,
            #[serde(default)]
            crossed: bool,
            #[serde(default)]
            elapsed_ms: u64,
            #[serde(default)]
            retries: u32,
            #[serde(default)]
            detours: u32,
            #[serde(default)]
            conflict: bool,
        }
        let Event {
            operation,
            status,
            displacement,
            crossed,
            elapsed_ms,
            retries,
            detours,
            conflict,
        } = serde_json::from_slice(data).map_err(|_| ())?;
        let status = match status.as_str() {
            "completed" => OperationStatus::Completed,
            "failed" => OperationStatus::Failed,
            "stuck" => OperationStatus::Stuck,
            "timeout" => OperationStatus::TimedOut,
            "stopped" => OperationStatus::Stopped,
            _ => return Err(()),
        };
        if self.visit.operation.as_ref() == Some(&operation.0) {
            if let Some(run) = &mut self.verification {
                let details = format!(
                    "op={} elapsed_ms={elapsed_ms} retries={retries} detours={detours} conflict={conflict} crossed={crossed}",
                    operation.0
                );
                run.log("verify.live", false, &details);
                for (fire, reason) in [
                    (elapsed_ms > 30000, "slow_leg"),
                    (retries > 0, "retry"),
                    (detours > 0, "detour"),
                    (conflict, "package_conflict"),
                ] {
                    if fire {
                        run.warn(&format!("{reason} {details}"));
                    }
                }
            }
            if self.visit.departing
                && !self.visit.retried
                && !crossed
                && matches!(status, OperationStatus::Stuck | OperationStatus::TimedOut)
            {
                self.visit.operation = None;
                self.visit.reroute = true;
                if let Some(run) = &mut self.verification {
                    run.warn("alternate_exit");
                }
                self.report(
                    2,
                    "visit.reroute",
                    &format!("op={} status={status:?}", operation.0),
                );
                return Ok(());
            }
            self.visit_result(
                &operation.0,
                status == OperationStatus::Completed,
                displacement,
                crossed,
            );
            return Ok(());
        }
        if !self.pending_travel.remove(&operation.0) {
            return Err(());
        }
        self.active
            .as_mut()
            .ok_or(())?
            .runner
            .observe(Observation::OperationChanged { operation, status });
        Ok(())
    }

    pub fn sexlab_event(&mut self, data: &[u8]) -> Result<(), ()> {
        #[derive(Deserialize)]
        struct Event {
            operation: OperationId,
            status: String,
        }
        let Event { operation, status } = serde_json::from_slice(data).map_err(|_| ())?;
        let pending = self
            .pending_sexlab
            .as_mut()
            .filter(|pending| pending.id == operation)
            .ok_or(())?;
        let runner = &mut self.active.as_mut().ok_or(())?.runner;
        if let Some(run) = &self.verification {
            run.log(
                "verify.live",
                !matches!(status.as_str(), "running" | "ended" | "completed"),
                &format!("sexlab={status} op={}", operation.0),
            );
        }
        if status == "running" {
            if self.dev.running {
                self.dev.started = true;
            }
            if !pending.running {
                pending.running = true;
                runner.observe(Observation::SexLabSceneStarted {
                    operation,
                    scene: pending.scene.clone(),
                    actors: pending.actors.clone(),
                });
            }
        } else {
            let reason = match status.as_str() {
                "ended" if pending.running => SexLabEndReason::Ended,
                "completed" if pending.running => SexLabEndReason::Completed,
                "ended" | "completed" | "failed" => SexLabEndReason::Failed,
                "stopped" => SexLabEndReason::Stopped,
                "interrupted" => SexLabEndReason::Interrupted,
                _ => return Err(()),
            };
            let pending = self.pending_sexlab.take().unwrap();
            if self.dev.running {
                self.dev.ended =
                    matches!(status.as_str(), "ended" | "completed") && pending.running;
            }
            runner.observe(Observation::SexLabSceneEnded {
                operation: Some(operation),
                scene: pending.scene,
                actors: pending.actors,
                reason,
            });
        }
        Ok(())
    }

    pub fn reply(&mut self, data: &[u8]) -> Result<(), ()> {
        #[derive(Deserialize)]
        struct Reply {
            operation: OperationId,
            choice: Option<String>,
            #[serde(default)]
            failed: bool,
        }
        let Reply {
            operation,
            choice,
            failed,
        } = serde_json::from_slice(data).map_err(|_| ())?;
        if self.pending_choice.as_ref() != Some(&operation) {
            return Err(());
        }
        if failed {
            self.active
                .as_mut()
                .ok_or(())?
                .runner
                .observe(Observation::OperationChanged {
                    operation,
                    status: framework_api::scene::OperationStatus::Failed,
                });
            self.pending_choice = None;
            return Ok(());
        }
        self.finish_choice(choice)
    }
    pub fn finish_choice(&mut self, choice: Option<String>) -> Result<(), ()> {
        let active = self.active.as_mut().ok_or(())?;
        if choice
            .as_deref()
            .is_some_and(|c| !active.runner.accepts_choice(c))
        {
            return Err(());
        }
        let operation = self.pending_choice.take().ok_or(())?;
        if let (Some(id), Some(c)) = (active.event_id, choice.as_deref()) {
            self.simulation
                .remember(id, active.runner.current_node(), c);
        }
        active
            .runner
            .observe(Observation::MessageBoxClosed { operation, choice });
        Ok(())
    }
    /// Host reports a real-time completion or an interruption for the current line only.
    pub fn finish_dialogue(&mut self, operation: &str, completed: bool) -> Result<(), ()> {
        if self
            .pending_dialogue
            .as_ref()
            .is_none_or(|id| id.0 != operation)
        {
            return Err(());
        }
        let runner = &mut self.active.as_mut().ok_or(())?.runner;
        if let Some(run) = &self.verification {
            run.log(
                "verify.live",
                !completed,
                &format!(
                    "caption={} completed={completed} op={operation}",
                    self.dev.lines + 1
                ),
            );
        }
        if self.dev.running && completed {
            self.dev.lines += 1;
            if self.pending_sexlab.as_ref().is_some_and(|op| op.running) {
                self.dev.during += 1;
            }
        }
        runner.observe(Observation::OperationChanged {
            operation: self.pending_dialogue.take().unwrap(),
            status: if completed {
                framework_api::scene::OperationStatus::Completed
            } else {
                framework_api::scene::OperationStatus::Cancelled
            },
        });
        Ok(())
    }

    pub fn cancel(&mut self, locale: &str) {
        self.cancel_reason(locale, "cancelled");
    }
    fn cancel_reason(&mut self, locale: &str, reason: &str) {
        self.scene_target = None;
        let cancelling_handoff = self.handoff.take().is_some();
        let cancelling_exit = self.visit.departing;
        if cancelling_exit && self.dev.cleanup.is_some() {
            self.dev.failed = true;
            if let Some(run) = &mut self.verification {
                run.travel_failed = true;
            }
        }
        if let Some(native) = self.native {
            self.visit.stop(native);
            if cancelling_exit || cancelling_handoff {
                self.cleanup_interrupted();
                self.visit.cleanup_due = 2;
            }
        }
        if self.dev.queued.take().is_some() {
            self.dev.running = false;
            self.dev.rival = None;
            self.dev.result = if locale == "zh-CN" {
                "已取消排队"
            } else {
                "Queue cancelled"
            }
            .into();
            self.abort_verification("queue_cancelled");
        } else if self.dev.running {
            if let Some(run) = &self.verification {
                run.log("verify.live", true, &format!("cancel={reason}"));
            }
            self.dev.finish(self.sequence, false);
        }
        if let (Some(mut active), Some(native)) = (self.active.take(), self.native) {
            self.report(
                2,
                "scene.cancel",
                &format!(
                    "seq={} graph={} node={} reason={reason} missing_ticks={}",
                    self.sequence,
                    active.id,
                    active.runner.current_node(),
                    self.missing_ticks
                ),
            );
            if active.event_id.is_none() && active.subject.as_ref().is_some_and(|s| s.depth > 0) {
                self.legacy.push(self.legacy_checkpoint(&active));
            }
            if let Some(id) = active.event_id {
                if self.simulation.interrupt(id, &self.graphs, reason) {
                    self.checkpoints.remove(&id);
                } else {
                    self.checkpoints
                        .insert(id, (active.id.clone(), active.runner.checkpoint()));
                    self.simulation.defer(id);
                }
            }
            let mut transition = None;
            let mut host = Host {
                resample: &mut self.quests.sampled,
                quest_context: &self.quests.context,
                effects: &mut None,
                quests: &mut self.quests.states,
                world: self.graphs.world,
                verification_id: None,
                require_door: false,
                visit: None,
                cell: 0,
                route: false,
                witnessed: false,
                departure: false,
                meeting_open: false,
                handoff: None,
                log_level: self.log_level,
                persistent_scope: active.persistent_scope.as_deref(),
                event_id: active.event_id,
                names: &self.names,
                rival: None,
                runtime: &self.graphs.runtime,
                resources: &mut self.resources,
                quarantine: &self.quarantine,
                native,
                locale,
                pending_choice: &mut self.pending_choice,
                pending_dialogue: &mut self.pending_dialogue,
                pending_sexlab: &mut self.pending_sexlab,
                pending_travel: &mut self.pending_travel,
                sexlab_enabled: self.sexlab_enabled,
                profile: &mut self.profiles,
                subject: active.subject.as_ref(),
                owner: "core",
                transition: &mut transition,
                scope: self.sequence.to_string(),
            };
            active.runner.cancel(&mut host);
        }
        if cancelling_exit {
            self.check_test_cleanup();
        }
    }
    pub fn reset(&mut self) {
        self.quests = Default::default();
        self.abort_verification("load_or_revert");
        self.visit = Default::default();
        self.dev = Default::default();
        self.handoff = None;
        self.scene_target = None;
        // The game owns the outgoing save's refs. Never delete them during load/revert.
        self.active = None;
        self.checkpoints.clear();
        self.legacy.clear();
        self.last_node = None;
        self.worker = None;
        self.invalid_samples = 0;
        self.missing_ticks = 0;
        self.cleanup_ticks = 0;
        self.note_receipt = None;
        self.pending_choice = None;
        self.pending_dialogue = None;
        self.pending_sexlab = None;
        self.pending_travel.clear();
        self.sexlab_enabled = false;
        self.profiles = crate::profiles::ProfileStore::default();
        self.simulation = crate::simulation::Simulation::new_session();
        self.manual.clear();
        self.candidates.clear();
        self.names.clear();
        self.archive_names.clear();
        self.deferred.clear();
        self.eligible.clear();
        self.absent_once.clear();
        self.current.clear();
        self.waiting.clear();
        self.eligibility_seeded = false;
        self.graphs.reset_snapshot();
        self.resources = ResourceInstances::default();
        self.quarantine.clear();
        self.cleanup_failures.clear();
        self.completed.clear();
        // Keep operation identifiers unique across in-process save switches.
    }
    // A restored session owns the remapped references, but no live operation.
    // Wait for the native release receipt before replaying any bindings.
    fn awaiting_release(&self) -> bool {
        self.handoff.is_none()
            && self.active.is_none()
            && self.resources.entries().any(|i| {
                matches!(&i.definition,ResourceDefinition::Npc(n) if n.lifetime==Lifetime::Scene)
                    && self
                        .cleanup_failures
                        .get(&i.key)
                        .copied()
                        .unwrap_or_default()
                        < 8
            })
    }
    pub fn cleanup_interrupted(&mut self) {
        let Some(native) = self.native else { return };
        let current = self.sequence.to_string();
        let spent: Vec<_> = self
            .resources
            .entries()
            .filter_map(|i| {
                if self.cleanup_failures.get(&i.key).copied().unwrap_or(0) >= 8 {
                    return None;
                }
                let stale = match &i.definition {
                    ResourceDefinition::Npc(n) => n.lifetime == Lifetime::Scene,
                    ResourceDefinition::Note(n) => n.lifetime == Lifetime::Scene,
                    ResourceDefinition::Item(n) => n.lifetime == Lifetime::Scene,
                } && ((self.active.is_none()
                    && self.handoff.is_none()
                    && !self.visit.departing)
                    || i.key.scope != current);
                let read = i
                    .key
                    .scope
                    .strip_prefix("clue:")
                    .and_then(|s| s.parse().ok())
                    .is_some_and(|id| !self.simulation.unread(id));
                let removed = i.key.scope.strip_prefix("quest:").is_some_and(|id| {
                    !self.graphs.package_enabled(id)
                        || !self.graphs.runtime.quests.contains_key(id)
                        || !self
                            .quests
                            .states
                            .get(id)
                            .is_some_and(|s| s.notes.contains_key(&i.key.slot))
                });
                let dismissed = i.key.scope.starts_with("retiring:") && self.active.is_none();
                (stale || read || removed || dismissed).then(|| i.key.clone())
            })
            .take(32)
            .collect();
        for k in spent {
            if self.resources.release(&mut World(native), &k).is_err() {
                let count = self.cleanup_failures.entry(k).or_default();
                *count += 1;
                if *count == 8 {
                    let _ = call(
                        native,
                        7,
                        0,
                        0,
                        "reference cleanup suspended; retry via diagnostics",
                        "",
                    );
                }
            } else {
                self.cleanup_failures.remove(&k);
            }
        }
    }
    pub(crate) fn set_disabled_packs(&mut self, preferences: &BTreeSet<String>, locale: &str) {
        self.quests.sampled = true;
        self.simulation.invalidate();
        self.graphs.set_disabled(preferences);
        if (self.dev.running && !self.graphs.package_enabled(&self.dev.owner))
            || (self.visit.departing && !self.graphs.package_enabled(&self.visit.owner))
        {
            self.cancel(locale);
        }
        self.waiting.retain(|job| {
            let graph = match job {
                Job::Hook { graph, .. } | Job::Scene { graph, .. } => graph,
            };
            let keep = self.graphs.graph_enabled(graph);
            if !keep {
                if let Job::Hook { subject, .. } = job {
                    if subject.depth > 0 {
                        self.deferred.push(subject.clone());
                    }
                }
            }
            keep
        });
        if self
            .active
            .as_ref()
            .is_some_and(|active| !self.graphs.graph_enabled(&active.id))
        {
            self.cancel(locale);
        }
    }

    pub(crate) fn set_repeats(&mut self, packs: &BTreeSet<String>) {
        self.graphs.repeat_packs.clone_from(packs);
    }
    pub(crate) fn purge_pack(&mut self, pack: &str, reset: bool) -> bool {
        if !self.idle() || !self.has_pack(pack) {
            return false;
        }
        let owned = |s: &str| s.split_once(':').is_some_and(|(k, _)| k == pack);
        let removed = self.simulation.purge_pack(pack, reset);
        if reset {
            self.quests.states.remove(pack);
            let scope = format!("npc:{pack}");
            let ids: Vec<_> = self
                .resources
                .entries()
                .filter(|i| i.key.scope == scope)
                .map(|i| i.key.slot.clone())
                .collect();
            for id in ids {
                self.resources.retire_npc(pack, &id);
            }
            self.quests.sampled = true;
            self.quests.errors.remove(pack);
        } else if let Some(s) = self.quests.states.get_mut(pack) {
            s.clear_tasks();
        }
        self.checkpoints.retain(|id, _| !removed.contains(id));
        if self
            .note_receipt
            .as_ref()
            .is_some_and(|(_, id, _)| removed.contains(id))
        {
            self.note_receipt = None;
        }
        self.waiting.retain(|j| match j {
            Job::Scene { graph, .. } => !owned(graph),
            Job::Hook { subject, .. } => !owned(&subject.hook),
        });
        self.legacy.retain(|l| !owned(&l.graph));
        self.deferred.retain(|s| !owned(&s.hook));
        if reset {
            self.completed.retain(|s| !owned(s));
            for p in self.profiles.profiles.values_mut() {
                p.once_per_actor.retain(|s| !owned(s));
                p.cooldowns.retain(|s, _| !owned(s));
                p.package_fields.retain(|s, _| !owned(s));
                p.operations.retain(|s| !owned(s));
                p.decisions.retain(|s, _| !owned(s));
            }
        }
        self.cleanup_interrupted();
        self.report(2, if reset { "story.reset" } else { "events.purge" }, pack);
        true
    }
    fn idle(&self) -> bool {
        self.active.is_none()
            && self.handoff.is_none()
            && !self.dev.running
            && !self.visit.departing
            && !self.awaiting_release()
            && self.visit.operation.is_none()
            && self.pending_sexlab.is_none()
            && self.pending_travel.is_empty()
            && self.worker.is_none()
    }
    pub(crate) fn maintain_events(&mut self, pack: Option<&str>) -> bool {
        if !self.idle() {
            return false;
        }
        if let Some(pack) = pack {
            if !self.has_pack(pack) {
                return false;
            }
            let keep = |id: &String| !id.split_once(':').is_some_and(|(owner, _)| owner == pack);
            self.completed.retain(keep);
            for p in self.profiles.profiles.values_mut() {
                p.once_per_actor.retain(keep);
                p.cooldowns.retain(|k, _| keep(k));
            }
            self.simulation.rearm(pack);
            self.report(2, "events.rearm", pack);
        } else {
            self.waiting.clear();
            self.note_receipt = None;
            self.deferred.clear();
            self.legacy.clear();
            self.checkpoints.clear();
            self.simulation.clear_events();
            for s in self.quests.states.values_mut() {
                s.clear_tasks();
            }
            self.cleanup_interrupted();
            self.report(
                2,
                "events.clear",
                "cleared event queue, checkpoints and history",
            );
        }
        true
    }
    pub(crate) fn packs(&self, locale: &str, preferences: &BTreeSet<String>) -> Vec<Value> {
        self.graphs
            .packages
            .values()
            .map(|pack| {
                let resolve =
                    |text: &framework_api::TextRef| self.graphs.runtime.resolve(locale, text).ok();
                let blocked: Vec<_> = pack
                    .dependencies
                    .iter()
                    .filter(|dep| !self.graphs.package_enabled(&dep.id))
                    .map(|dep| dep.id.as_str())
                    .collect();
                serde_json::json!({
                    "id": pack.id, "version": pack.version, "author": pack.author,
                    "progress":self.simulation.progress(pack,locale),
                    "title": pack.title.as_ref().and_then(resolve),
                    "description": pack.description.as_ref().and_then(resolve),
                    "enabled": preferences.contains(&pack.id), "blocked": blocked,
                    "repeat":self.graphs.repeat_packs.contains(&pack.id)
                })
            })
            .collect()
    }

    pub(crate) fn has_pack(&self, id: &str) -> bool {
        self.graphs.packages.contains_key(id)
    }
    pub(crate) fn pack_ids(&self) -> impl Iterator<Item = &String> {
        self.graphs.packages.keys()
    }

    pub fn graph_ids(&self) -> impl Iterator<Item = &str> {
        self.graphs
            .runtime
            .graph_ids()
            .filter(|id| self.graphs.graph_enabled(id))
    }

    pub fn start_button(&mut self, graph_id: &str) -> Result<(), ()> {
        if self.waiting.len() >= MAX_QUEUE
            || self
                .legacy
                .iter()
                .any(|l| l.graph == graph_id && self.legacy_version(graph_id) == Some(&l.version))
            || !self.graphs.graph_enabled(graph_id)
            || self.graphs.runtime.graph(graph_id).is_none()
        {
            return Err(());
        }
        if !self
            .active
            .as_ref()
            .is_some_and(|active| active.id == graph_id)
            && !self
                .waiting
                .iter()
                .any(|job| matches!(job, Job::Scene { graph, .. } if graph == graph_id))
        {
            self.waiting.push_back(Job::Scene {
                graph: graph_id.into(),
                once: false,
                event: None,
            });
        }
        Ok(())
    }

    pub fn latest_note(&self, locale: &str) -> Option<Value> {
        // Isolated text can still be read without interacting with the old FormID.
        let instance = self.resources.entries().chain(&self.quarantine)
            .filter(|i| matches!(&i.definition, ResourceDefinition::Note(n) if n.lifetime == Lifetime::Persistent))
            .max_by_key(|i| i.key.scope.rsplit(':').next().and_then(|v|v.parse::<u64>().ok()).unwrap_or(0))?;
        let ResourceDefinition::Note(note) = &instance.definition else {
            return None;
        };
        let title = self.graphs.runtime.resolve(locale, &note.title).ok()?;
        let body = self.graphs.runtime.resolve(locale, &note.body).ok()?;
        Some(json!({"title":title,"body":body}))
    }

    pub fn confirm_note(&mut self, token: &str) -> Result<(), ()> {
        let Some((current, eid, reference)) = &self.note_receipt else {
            return Err(());
        };
        if token != current
            || self.active.is_some()
            || self.simulation.clue(*eid, &self.graphs).is_none()
            || call(
                self.native.ok_or(())?,
                6,
                *reference,
                0x33761,
                "Skyrim.esm",
                "",
            ) != Ok(1)
        {
            return Err(());
        }
        let id = *eid;
        self.note_receipt = None;
        self.checkpoints.remove(&id);
        self.simulation.settle(
            id,
            &self.graphs,
            &mut self.profiles,
            self.options,
            "read",
            Some("read"),
        );
        Ok(())
    }
    pub fn note(&mut self, id: u32, locale: &str) -> Option<Value> {
        self.note_receipt = None;
        let instance = self
            .resources
            .entries()
            .find(|i| dynamic_id(&i.reference) == Some(id))?;
        let ResourceDefinition::Note(note) = &instance.definition else {
            return None;
        };
        let template = note.item_template.as_ref()?;
        if call(self.native?, 6, id, template.form_id, &template.plugin, "").ok()? == 0 {
            return None;
        }
        let (title, body) = self
            .resources
            .read_note(&self.graphs.runtime, &instance.key, locale)
            .ok()?;
        if let Some(owner) = instance.key.scope.strip_prefix("quest:") {
            let pack = owner.to_owned();
            let event = format!("note.{}", instance.key.slot);
            self.quest_signal(&pack, &event, "", locale);
            return Some(json!({"title":title,"body":body}));
        }
        if let Some(eid) = instance
            .key
            .scope
            .strip_prefix("clue:")
            .and_then(|s| s.parse::<u64>().ok())
        {
            if self.simulation.clue(eid, &self.graphs) != Some(&note.body) || self.active.is_some()
            {
                return None;
            }
            let token = format!("read-{}", next_operation());
            self.note_receipt = Some((token.clone(), eid, id));
            return Some(json!({"title":title,"body":body,"receipt":token}));
        }
        Some(json!({"title":title,"body":body}))
    }
}

fn dynamic_id(text: &str) -> Option<u32> {
    text.parse().ok().filter(|id| *id > 0xff00_0000)
}
fn call(native: Native, cmd: u32, a: u32, b: u32, text: &str, detail: &str) -> Result<u32, String> {
    let text = CString::new(text).map_err(|e| e.to_string())?;
    let detail = CString::new(detail).map_err(|e| e.to_string())?;
    Ok(unsafe { native(cmd, a, b, text.as_ptr(), detail.as_ptr()) })
}
struct World(Native);
impl ResourceHost for World {
    fn spawn(&mut self, placement: Placement<'_>) -> Result<String, String> {
        let (cmd, template, target, name, plugin) = match placement {
            Placement::Actor {
                outfit,
                template,
                name,
                target,
            } => (
                2,
                template,
                target,
                name,
                crate::resources::spawn_plugin(template, outfit)?,
            ),
            Placement::Note {
                template: Some(template),
                target,
                name,
            } => (
                3,
                template,
                target,
                name.unwrap_or_default(),
                template.plugin.clone(),
            ),
            _ => return Err("unsupported Skyrim resource placement".into()),
        };
        let target = target.parse().map_err(|_| "invalid placement target")?;
        let id = call(self.0, cmd, template.form_id, target, &plugin, &name)?;
        if id > 0xff00_0000 {
            Ok(id.to_string())
        } else {
            Err("Skyrim refused resource placement".into())
        }
    }
    fn release(&mut self, instance: &Instance) -> Result<(), String> {
        let id = dynamic_id(&instance.reference).ok_or("invalid resource reference")?;
        let template = match &instance.definition {
            ResourceDefinition::Npc(npc) => &npc.template,
            ResourceDefinition::Note(note) => {
                note.item_template.as_ref().ok_or("missing note template")?
            }
            ResourceDefinition::Item(item) => &item.template,
        };
        let command = if instance.key.scope.starts_with("retiring:") {
            42
        } else {
            4
        };
        if call(self.0, command, id, template.form_id, &template.plugin, "")? != 0 {
            Ok(())
        } else {
            Err("Skyrim refused resource cleanup".into())
        }
    }
}
struct Host<'a> {
    resample: &'a mut bool,
    quest_context: &'a crate::quest::Context,
    effects: &'a mut Option<(String, Vec<crate::quest::Output>)>,
    quests: &'a mut BTreeMap<String, crate::quest::State>,
    world: crate::game_graph::WorldSample,
    verification_id: Option<u64>,
    require_door: bool,
    visit: Option<&'a mut visit::Visit>,
    cell: u32,
    route: bool,
    witnessed: bool,
    departure: bool,
    meeting_open: bool,
    handoff: Option<&'a mut Option<u64>>,
    log_level: u8,
    persistent_scope: Option<&'a str>,
    event_id: Option<u64>,
    names: &'a BTreeMap<String, String>,
    rival: Option<&'a crate::simulation::Rival>,
    runtime: &'a crate::Runtime,
    resources: &'a mut ResourceInstances,
    quarantine: &'a [Instance],
    native: Native,
    locale: &'a str,
    pending_choice: &'a mut Option<OperationId>,
    pending_dialogue: &'a mut Option<OperationId>,
    pending_sexlab: &'a mut Option<SexLabOperation>,
    pending_travel: &'a mut BTreeSet<String>,
    sexlab_enabled: bool,
    profile: &'a mut ProfileStore,
    subject: Option<&'a Subject>,
    owner: &'a str,
    transition: &'a mut Option<(Subject, Option<String>, bool)>,
    scope: String,
}
impl Host<'_> {
    fn owns_actor(&self, actor: &ActorId) -> bool {
        self.resources.entries().any(|i| {
            if i.reference != actor.0 {
                return false;
            }
            let ResourceDefinition::Npc(n) = &i.definition else {
                return false;
            };
            if n.lifetime == Lifetime::Scene {
                return i.key.scope == self.scope;
            }
            n.lifetime == Lifetime::Persistent
                && i.key.scope == format!("npc:{}", self.owner)
                && self.quests.contains_key(self.owner)
                && self.npcs().find(self.owner, &i.key.slot) == dynamic_id(&actor.0)
        })
    }
}
impl SceneHost for Host<'_> {
    fn inventory(
        &mut self,
        actor: &ActorId,
        item: &str,
        mode: &str,
        count: u16,
    ) -> Result<(), String> {
        let key = ActorKey::parse(item).map_err(|_| "invalid item")?;
        if call(
            self.native,
            47,
            actor.0.parse().map_err(|_| "invalid actor")?,
            key.form_id,
            &key.plugin,
            &format!("{mode}:{count}"),
        )? != 1
        {
            return Err("inventory check or transfer failed".into());
        }
        Ok(())
    }
    fn position(&mut self, actor: &ActorId, target: &str, x: i16, y: i16) -> Result<(), String> {
        if !self.owns_actor(actor)
            || call(
                self.native,
                48,
                dynamic_id(&actor.0).ok_or("not dynamic")?,
                target.parse().map_err(|_| "invalid marker")?,
                &format!("{x}:{y}"),
                "",
            )? != 1
        {
            return Err("unsafe position or unavailable actor".into());
        }
        *self.resample = true;
        Ok(())
    }
    fn signal(&mut self, signal: &str) -> Result<(), String> {
        let program = self
            .runtime
            .quests
            .get(self.owner)
            .ok_or("quest program missing")?;
        let state = self.quests.get_mut(self.owner).ok_or("inactive quest")?;
        let requests = program.dispatch(state, self.quest_context, &format!("signal.{signal}"))?;
        *self.effects = Some((self.owner.to_owned(), requests));
        Ok(())
    }
    fn guest_available(&self, a: &ActorId) -> bool {
        a.0.parse::<u32>().is_ok_and(|id| {
            self.subject.is_none_or(|s| s.reference != id)
                && call(self.native, 36, id, 0, "", "") == Ok(1)
        })
    }
    fn sexlab_capability(&self) -> SexLabCapability {
        let available = self.sexlab_enabled && call(self.native, 14, 0, 0, "", "") == Ok(1);
        SexLabCapability {
            request_scene: available,
            stop_owned_scene: available,
        }
    }
    fn dispatch(&mut self, cmd: HostCommand) -> Result<HostReply, String> {
        let success = match cmd {
            HostCommand::Notify(text) => call(self.native, 0, 0, 0, &text, "")?,
            HostCommand::Dialogue {
                actor,
                text,
                target,
                duration_seconds,
            } => {
                let target = target
                    .map(|target| {
                        target
                            .0
                            .parse::<u32>()
                            .map_err(|_| "invalid target actor ID")
                    })
                    .transpose()?
                    .unwrap_or(0);
                let speaker = actor.0.parse::<u32>().map_err(|_| "invalid speaker ID")?;
                let operation =
                    OperationId(format!("dialogue-{}-{}", self.scope, next_operation()));
                let payload = json!({"operation":operation,"text":text,"locale":self.locale});
                let detail = format!(
                    "{}:{}",
                    operation.0,
                    (duration_seconds * 1000.0).round() as u32
                );
                if call(
                    self.native,
                    11,
                    speaker,
                    target,
                    &payload.to_string(),
                    &detail,
                )? != 0
                {
                    *self.pending_dialogue = Some(operation.clone());
                    return Ok(HostReply::Accepted(operation));
                }
                return Err("could not open dialogue overlay".into());
            }
            HostCommand::MessageBox {
                title,
                body,
                choices,
            } => {
                let choices: Vec<_> = choices
                    .into_iter()
                    .map(|(id, label)| json!({"id":id,"label":label}))
                    .collect();
                let operation = OperationId(format!("graph-{}-{}", self.scope, next_operation()));
                let title = match self.subject.filter(|s| s.hook.is_empty()) {
                    Some(s) => {
                        let id = s.key.stable_id();
                        format!("{} · {title}", self.names.get(&id).unwrap_or(&id))
                    }
                    None => title,
                };
                let payload = json!({"operation":operation,"title":title,"body":body,"choices":choices,"locale":self.locale,"close":if self.locale == "zh-CN" { "关闭" } else { "Close" }});
                if call(self.native, 1, 0, 0, &payload.to_string(), &operation.0)? != 0 {
                    *self.pending_choice = Some(operation.clone());
                    return Ok(HostReply::Accepted(operation));
                }
                return Err("could not open scene choice view".into());
            }
            HostCommand::Stage { actor, cue, target } => {
                if !matches!(cue.as_str(), "face" | "look" | "clearLook")
                    && !self.owns_actor(&actor)
                {
                    return Err("cue requires an owned NPC".into());
                }
                if cue=="sit" && !self.resources.entries().any(|i|i.key.scope==self.scope && i.reference==actor.0 && matches!(&i.definition,ResourceDefinition::Npc(n) if n.lifetime==Lifetime::Scene)){
                    return Err("seat requires an owned scene NPC".into());
                }
                call(
                    self.native,
                    35,
                    actor.0.parse().map_err(|_| "invalid actor")?,
                    target
                        .as_deref()
                        .unwrap_or("0")
                        .parse()
                        .map_err(|_| "invalid target")?,
                    &cue,
                    "",
                )?
            }
            HostCommand::MoveWithinCell { actor, target } => {
                if !self.owns_actor(&actor) {
                    return Err("move requires an NPC owned by this scene or quest".into());
                }
                *self.resample = true;
                call(
                    self.native,
                    5,
                    dynamic_id(&actor.0).ok_or("move requires an owned actor")?,
                    target.parse().map_err(|_| "invalid target")?,
                    "",
                    "",
                )?
            }
            HostCommand::Travel {
                actor,
                target,
                radius,
                max_z,
                timeout_seconds,
            } => {
                let actor = actor.0.parse::<u32>().map_err(|_| "invalid travel actor")?;
                let target = target.parse::<u32>().map_err(|_| "invalid travel target")?;
                let id = OperationId(format!("travel-{}-{}", self.scope, next_operation()));
                let options = format!("{radius}:{max_z}:{timeout_seconds}");
                if call(self.native, 19, actor, target, &id.0, &options)? != 1 {
                    return Err("travel unavailable or request rejected".into());
                }
                self.pending_travel.insert(id.0.clone());
                return Ok(HostReply::Accepted(id));
            }
            HostCommand::CommitState {
                node,
                choice,
                changes,
            } => {
                let subject = self
                    .subject
                    .ok_or("no actor scope assigned to scene state commit")?;
                if subject.mode == framework_api::pack::HookMode::Observe {
                    return Err("observe hooks cannot commit state".into());
                }
                if choice.is_none()
                    && changes.keys().any(|key| {
                        matches!(
                            key.as_str(),
                            "profile:stage"
                                | "profile:mode"
                                | "profile:affection"
                                | "profile:loyalty"
                                | "profile:corruption"
                        )
                    })
                {
                    return Err("core profile changes require a player choice in this scene".into());
                }
                let profile = self
                    .profile
                    .get_mut(&subject.key)
                    .ok_or("actor profile unavailable")?;
                let prior_stage = profile.stage;
                let operation = format!("{}:{}:{node}", self.owner, self.scope);
                if profile
                    .apply_json_changes(self.owner, &operation, &changes, choice.as_deref())
                    .map_err(|error| error.to_string())?
                {
                    if subject.once {
                        profile.once_per_actor.insert(subject.hook.clone());
                    }
                    *self.transition =
                        Some((subject.clone(), choice, profile.stage != prior_stage));
                    let _ = call(
                        self.native,
                        7,
                        0,
                        0,
                        &format!(
                            "profile committed: {} operation={operation} stage={}",
                            subject.key.stable_id(),
                            profile.stage
                        ),
                        "",
                    );
                }
                return Ok(HostReply::Completed);
            }
            HostCommand::RequestSexLab { scene, actors } => {
                if !self.sexlab_capability().request_scene || self.pending_sexlab.is_some() {
                    return Err("SexLab is unavailable or busy".into());
                }
                let mut ids = Vec::with_capacity(actors.len());
                for actor in &actors {
                    let id = actor.0.parse::<u32>().map_err(|_| "invalid SexLab actor")?;
                    if id == 0 || ids.contains(&id) {
                        return Err("duplicate or invalid SexLab actor".into());
                    }
                    ids.push(id);
                }
                let detail = ids.iter().map(u32::to_string).collect::<Vec<_>>().join(",");
                let id = OperationId(format!("sexlab-{}-{}", self.scope, next_operation()));
                if call(self.native, 15, 0, 0, &id.0, &detail)? == 0 {
                    return Err("SexLab rejected the request".into());
                }
                *self.pending_sexlab = Some(SexLabOperation {
                    id: id.clone(),
                    scene: SceneId(scene),
                    actors,
                    running: false,
                });
                return Ok(HostReply::Accepted(id));
            }
            HostCommand::StopOwnedSexLab { operation } => {
                if self
                    .pending_sexlab
                    .as_ref()
                    .is_none_or(|pending| pending.id != operation)
                {
                    return Err("operation does not own an active SexLab thread".into());
                }
                call(self.native, 16, 0, 0, &operation.0, "")?
            }
        };
        if success != 0 {
            Ok(HostReply::Completed)
        } else {
            Err("Skyrim refused scene command".into())
        }
    }
    fn cancel_operation(&mut self, id: &OperationId) {
        if self.pending_travel.remove(&id.0) {
            let _ = call(self.native, 20, 0, 0, &id.0, "");
        } else if self.pending_choice.as_ref() == Some(id) {
            *self.pending_choice = None;
            let _ = call(self.native, 8, 0, 0, &id.0, "");
        } else if self.pending_dialogue.as_ref() == Some(id) {
            *self.pending_dialogue = None;
            let _ = call(self.native, 12, 0, 0, &id.0, "");
        } else if self
            .pending_sexlab
            .as_ref()
            .is_some_and(|pending| &pending.id == id)
        {
            *self.pending_sexlab = None;
            let _ = call(self.native, 16, 0, 0, &id.0, "");
        }
    }
    fn evaluate(&self, predicate: &str, last: Option<&str>) -> Result<bool, String> {
        if let Some(result) = predicate.strip_prefix("battle:") {
            let code = call(self.native, 44, 0, 0, "", "")?;
            if !(1..=7).contains(&code) {
                return Err("combat unavailable or could not disengage".into());
            }
            return Ok(match result {
                "ready" => code != 1,
                "condition" => code == 2,
                "timeout" => code == 3,
                "interrupted" => code == 4,
                "victory" => code == 5,
                "defeat" => code == 6,
                "escaped" => code == 7,
                _ => return Err("unknown battle result".into()),
            });
        }
        if let Some(source) = predicate.strip_prefix("quest:") {
            let p = self
                .runtime
                .quests
                .get(self.owner)
                .ok_or("quest program missing")?;
            return p.condition(
                self.quests.get(self.owner).ok_or("quest not active")?,
                self.quest_context,
                source,
            );
        }
        if let Some(skill) = predicate.strip_prefix("skill:") {
            let (name, min) = skill.split_once(':').ok_or("invalid check")?;
            return Ok(self.world.skill(name).ok_or("skill unavailable")?
                >= min.parse::<u8>().map_err(|_| "invalid threshold")?);
        }
        if predicate == "rival:witnessed" {
            return Ok(self.witnessed);
        }
        if predicate == "sexlab:running" {
            return Ok(self.pending_sexlab.as_ref().is_some_and(|op| op.running));
        }
        if matches!(predicate, "rival:meeting" | "rival:preview" | "rival:venue") {
            let Some(r) = self.rival else {
                return Ok(false);
            };
            let Some(subject) = self.subject else {
                return Ok(false);
            };
            let Some(framework_api::content::Definition::RivalTemplate(template)) =
                self.runtime.definitions.get(&r.template)
            else {
                return Ok(false);
            };
            let actor = ActorId(subject.reference.to_string());
            let matched = template
                .locations
                .iter()
                .find(|tag| self.location_matches(Some(&actor), tag));
            let retained = self
                .resources
                .entries()
                .any(|i| i.key.scope == self.scope && i.key.slot == "rival");
            let allow = (matched.is_some() || template.locations.is_empty())
                && (predicate == "rival:venue" || self.meeting_open || retained);
            if self.log_level >= 3 {
                let _ = call(
                    self.native,
                    27,
                    3,
                    0,
                    &format!(
                        "event={:?} actor={:08X} predicate={predicate} template={} allowed={:?} matched={matched:?} open={} retained={retained} result={allow}",
                        self.event_id,
                        subject.reference,
                        r.template,
                        template.locations,
                        self.meeting_open
                    ),
                    "scene.branch",
                );
            }
            return Ok(allow);
        }
        if predicate == "capability:travel" {
            return Ok(call(self.native, 21, 0, 0, "", "")? == 1);
        }
        if predicate.starts_with("response:") {
            return Ok(self
                .subject
                .and_then(|sub| sub.response.as_deref())
                .is_some_and(|choice| predicate.strip_prefix("response:") == Some(choice)));
        }
        if let Some(stage) = predicate.strip_prefix("stage:") {
            let stage: u8 = stage.parse().map_err(|_| "invalid stage predicate")?;
            return Ok(self
                .subject
                .and_then(|sub| self.profile.get(&sub.key))
                .is_some_and(|profile| profile.stage == stage));
        }
        Ok(last.is_some_and(|choice| predicate.strip_prefix("choice:") == Some(choice)))
    }
    fn resolve_text(&self, text: &TextRef) -> Result<String, String> {
        let mut text = text.clone();
        let subject = self
            .subject
            .and_then(|s| self.names.get(&s.key.stable_id()))
            .cloned();
        let visitor = self
            .rival
            .and_then(|r| self.runtime.resolve(self.locale, &r.name).ok());
        for (key, value) in [
            ("subject.name", subject),
            ("visitor.name", visitor),
            ("hour", self.world.hour.map(|h| format!("{h:02}"))),
            ("weekday", self.world.weekday.map(|d| d.to_string())),
        ] {
            text.args
                .entry(key.into())
                .or_insert_with(|| value.unwrap_or_else(|| "—".into()));
        }
        self.runtime
            .resolve(self.locale, &text)
            .map_err(|e| e.to_string())
    }
    fn bind_actor(&self, slot: &str) -> Result<ActorId, String> {
        if slot == "player" {
            Ok(ActorId("20".into()))
        } else if slot == "subject" {
            self.subject
                .map(|subject| ActorId(subject.reference.to_string()))
                .ok_or_else(|| "scene has no hook subject".into())
        } else {
            Err("actor slot must use an explicit reference or a spawned resource".into())
        }
    }
    fn bind_participant(&mut self, slot: &str) -> Result<ActorId, String> {
        if slot != "rival" {
            return self.bind_actor(slot);
        }
        let r = self.rival.ok_or("event has no rival")?;
        if self.resources.entries().any(|i|i.key.scope!=self.scope && matches!(&i.definition,ResourceDefinition::Npc(n) if n.lifetime==Lifetime::Scene&&n.id==r.template)){
            return Err("previous visitor of this template is still awaiting release".into());
        }
        if self
            .resources
            .entries()
            .filter(|i| i.key.scope == self.scope)
            .count()
            >= 128
        {
            return Err("scene resource capacity reached".into());
        }
        let subject = self.subject.ok_or("missing event subject")?.reference;
        let def = ResourceDefinition::Npc(framework_api::resource::NpcDefinition {
            id: r.template.clone(),
            outfit: r.wardrobe.as_ref().and_then(|w| w.items.clone()),
            template: r.base.clone(),
            name: r.name.clone(),
            lifetime: Lifetime::Scene,
            recreate_if_missing: false,
        });
        let existing_anchor = self
            .resources
            .entries()
            .find(|i| i.key.scope == self.scope && i.key.slot == "rival")
            .map(|i| i.target.clone());
        let existing = existing_anchor.is_some();
        let door = if (self.route || self.departure) && !existing {
            if self.event_id.is_some() && !self.meeting_open {
                return Err("meeting expired or wrong cell".into());
            }
            let run = self
                .verification_id
                .map(|id| id.to_string())
                .unwrap_or_default();
            call(self.native, 29, subject, 0, &run, "")?
        } else {
            0
        };
        if self.require_door && self.route && !existing && door == 0 {
            return Err("no accessible entrance; continue with clue".into());
        }
        // A reused visitor keeps the original placement anchor across scene handoff.
        let anchor = existing_anchor.unwrap_or_else(|| {
            if self.route && door != 0 {
                door
            } else {
                subject
            }
            .to_string()
        });
        let instance = self.resources.create_definition(
            self.runtime,
            &mut World(self.native),
            InstanceKey {
                scope: self.scope.clone(),
                slot: "rival".into(),
            },
            &def,
            &anchor,
            self.locale,
        )?;
        if door != 0 {
            let visit = self.visit.as_deref_mut().ok_or("visit cancelled")?;
            visit.door = door;
            visit.owner = self.owner.into();
            visit.cell = self.cell;
            if self.route
                && !visit.walk(
                    self.native,
                    dynamic_id(&instance.reference).ok_or("invalid visitor")?,
                    subject,
                    false,
                )
            {
                visit.interrupted = true;
                return Err("visitor could not start walking".into());
            }
        }
        Ok(ActorId(instance.reference.clone()))
    }
    fn bind_ref(&self, reference: &str) -> Result<String, String> {
        if matches!(reference, "nearby:seat" | "nearby:door") {
            let anchor = self.subject.map_or(20, |s| s.reference);
            let id = call(self.native, 38, anchor, 0, reference, "")?;
            if id == 0 {
                return Err("nearby anchor unavailable".into());
            }
            return Ok(id.to_string());
        }
        if reference == "player" {
            return Ok("20".into());
        }
        let (plugin, form) = reference
            .rsplit_once(':')
            .ok_or("expected plugin:hexFormId")?;
        let form = u32::from_str_radix(form.trim_start_matches("0x"), 16)
            .map_err(|_| "invalid local FormID")?;
        let id = call(self.native, 9, form, 0, plugin, "")?;
        if id == 0 {
            Err("target reference not found".into())
        } else {
            Ok(id.to_string())
        }
    }
    fn bind_actor_ref(&self, reference: &str, allow_other_cell: bool) -> Result<ActorId, String> {
        let reference = if let Some(role) = reference.strip_prefix("role:") {
            if let Some(id) = self
                .runtime
                .quests
                .get(self.owner)
                .and_then(|p| p.npc_role(role))
            {
                let actor = self
                    .npcs()
                    .find(self.owner, id)
                    .ok_or("spawned role is unavailable")?;
                if call(self.native, 10, actor, u32::from(allow_other_cell), "", "")? != 1 {
                    return Err("spawned role is outside the allowed area".into());
                }
                return Ok(ActorId(actor.to_string()));
            }
            self.quests
                .get(self.owner)
                .and_then(|s| s.binding(role))
                .ok_or("quest role unavailable")?
        } else {
            reference
        };
        let id = self.bind_ref(reference)?;
        if call(
            self.native,
            10,
            id.parse().map_err(|_| "invalid actor ID")?,
            u32::from(allow_other_cell),
            "",
            "",
        )? == 0
        {
            return Err(if allow_other_cell {
                "specified actor is unavailable"
            } else {
                "specified actor is not available in the player's cell"
            }
            .into());
        }
        Ok(ActorId(id))
    }
    fn location_matches(&self, actor: Option<&ActorId>, tag: &str) -> bool {
        let Some(id) = actor.map_or(Some(20), |actor| actor.0.parse::<u32>().ok()) else {
            return false;
        };
        call(self.native, 18, id, 0, tag, "").is_ok_and(|result| result != 0)
    }
    fn encounter(
        &mut self,
        e: &framework_api::scene::Encounter,
        actors: &BTreeMap<String, ActorId>,
    ) -> Result<(), String> {
        let id = |slot: &str| {
            actors
                .get(slot)
                .and_then(|a| a.0.parse::<u32>().ok())
                .ok_or("unbound combat actor")
        };
        let target = id(&e.defender)?;
        // A dynamic reference alone cannot distinguish a scene NPC from a
        // persistent character or an actor created by another mod.
        let temporary = |actor| {
            self.resources.entries().any(|i| {
                i.key.scope == self.scope
                    && dynamic_id(&i.reference) == Some(actor)
                    && matches!(&i.definition,ResourceDefinition::Npc(n) if n.lifetime == Lifetime::Scene)
            })
        };
        let mut ids = BTreeSet::new();
        for slot in &e.attackers {
            let actor = id(slot)?;
            if actor == target || !ids.insert(actor) || !temporary(actor) {
                return Err(
                    "attackers must be distinct temporary actors owned by this scene".into(),
                );
            }
        }
        let flags = u32::from(e.protect)
            | u32::from(e.count_blocked) << 1
            | u32::from(e.require_all) << 2
            | u32::from(temporary(target)) << 3;
        let list = ids.iter().map(u32::to_string).collect::<Vec<_>>().join(",");
        if call(
            self.native,
            43,
            target,
            flags,
            &list,
            &format!("{}:{}:{}", e.hits, e.health, e.seconds),
        )? != 1
        {
            return Err("combat participants unavailable".into());
        }
        Ok(())
    }
    fn evaluate_wait(
        &self,
        predicate: &str,
        actors: &std::collections::BTreeMap<String, ActorId>,
        refs: &std::collections::BTreeMap<String, String>,
    ) -> Result<bool, String> {
        let fields: Vec<_> = predicate.split(':').collect();
        match fields.as_slice() {
            ["cell", slot, plugin, hex] => {
                let key =
                    ActorKey::parse(&format!("{plugin}:{hex}")).map_err(|_| "invalid cell")?;
                let actor = actors
                    .get(*slot)
                    .ok_or("unbound cell actor")?
                    .0
                    .parse()
                    .map_err(|_| "invalid actor")?;
                match call(self.native, 49, actor, key.form_id, &key.plugin, "")? {
                    1 => Ok(true),
                    2 => Ok(false),
                    _ => Err("cell unavailable".into()),
                }
            }
            ["stat", slot, name, op, value] => {
                let actor = actors
                    .get(*slot)
                    .ok_or("unbound stat actor")?
                    .0
                    .parse()
                    .map_err(|_| "invalid actor")?;
                let pct = call(self.native, 46, actor, 0, name, "")?
                    .checked_sub(1)
                    .ok_or("stat unavailable")?;
                let threshold = value.parse::<u32>().map_err(|_| "invalid percentage")?;
                Ok(if *op == "le" {
                    pct <= threshold
                } else {
                    pct >= threshold
                })
            }
            ["location", tag] => Ok(self.location_matches(None, tag)),
            ["location", slot, tag] => {
                Ok(self.location_matches(Some(actors.get(*slot).ok_or("unbound actor")?), tag))
            }
            ["near", actor, target, options @ ..] if options.is_empty() || options.len() == 2 => {
                let (radius, z) = match options {
                    [] => ("240", "120"),
                    [radius, z] => (*radius, *z),
                    _ => unreachable!(),
                };
                let valid = |value: &str, max: f64| {
                    value
                        .parse::<f64>()
                        .is_ok_and(|n| n.is_finite() && n > 0.0 && n <= max)
                };
                if !valid(radius, 4096.0) || !valid(z, 1024.0) {
                    return Err("invalid arrival radius or height".into());
                }
                let actor = actors
                    .get(*actor)
                    .ok_or("unbound actor")?
                    .0
                    .parse()
                    .map_err(|_| "invalid actor ID")?;
                let target = refs
                    .get(*target)
                    .ok_or("unbound target")?
                    .parse()
                    .map_err(|_| "invalid target ID")?;
                Ok(call(self.native, 17, actor, target, "", &format!("{radius}:{z}"))? == 1)
            }
            _ => self.evaluate(predicate, None),
        }
    }
    fn reserve_actor(&mut self, actor: &ActorId) -> Result<(), String> {
        if call(
            self.native,
            24,
            actor.0.parse().map_err(|_| "invalid actor")?,
            0,
            "",
            "",
        )? == 1
        {
            Ok(())
        } else {
            Err("actor busy or unavailable".into())
        }
    }
    fn release_actor(&mut self, actor: &ActorId) {
        if let Ok(id) = actor.0.parse() {
            let _ = call(self.native, 25, id, 0, "", "");
        }
    }
    fn quest_npc(
        &mut self,
        id: &str,
        target: Option<&str>,
        cross: bool,
    ) -> Result<ActorId, String> {
        let definition = format!("{}:{id}", self.owner);
        let Some(ResourceDefinition::Npc(spec)) = self.runtime.resource(&definition) else {
            return Err("unknown quest NPC".into());
        };
        if !self.runtime.quests.contains_key(self.owner)
            || !self.quests.contains_key(self.owner)
            || !crate::quest::ident(id)
            || spec.lifetime != Lifetime::Persistent
            || spec.recreate_if_missing
        {
            return Err("invalid quest NPC owner or lifetime".into());
        }
        let key = InstanceKey {
            scope: format!("npc:{}", self.owner),
            slot: id.into(),
        };
        let pending = InstanceKey {
            scope: format!("retiring:{}", self.owner),
            slot: id.into(),
        };
        if self
            .quarantine
            .iter()
            .any(|i| i.key == key || i.key == pending)
            || self.resources.get(&pending).is_some()
        {
            return Err("quest NPC awaiting cleanup or isolated after load".into());
        }
        if self.resources.get(&key).is_some() {
            let actor = self
                .npcs()
                .find(self.owner, id)
                .ok_or("invalid quest NPC reference")?;
            if call(self.native, 10, actor, u32::from(cross), "", "")? != 1 {
                return Err("quest NPC unavailable or template changed".into());
            }
            return Ok(ActorId(actor.to_string()));
        }
        let target = target.ok_or("quest NPC has not been created")?;
        if self
            .resources
            .entries()
            .chain(self.quarantine)
            .filter(|i| i.key.scope == key.scope || i.key.scope == pending.scope)
            .count()
            >= 32
        {
            return Err("quest NPC limit reached".into());
        }
        let anchor = self.bind_ref(target)?;
        *self.resample = true;
        let actor = self.resources.create(
            self.runtime,
            &mut World(self.native),
            key,
            &definition,
            &anchor,
            self.locale,
        )?;
        Ok(ActorId(actor.reference.clone()))
    }
    fn place_resource(
        &mut self,
        definition: &str,
        slot: &str,
        target: &str,
    ) -> Result<Option<ActorId>, String> {
        let definition_record = self
            .runtime
            .resource(definition)
            .ok_or("resource definition missing")?;
        if self.resources.entries().any(|i|i.key.scope!=self.scope && matches!(&i.definition,ResourceDefinition::Npc(n) if n.lifetime==Lifetime::Scene&&n.id==definition)){
            return Err("previous scene actor of this template is still awaiting release".into());
        }
        if !matches!(definition_record, ResourceDefinition::Npc(n) if n.lifetime == Lifetime::Scene)
            && !matches!(definition_record, ResourceDefinition::Note(n) if matches!(n.lifetime, Lifetime::Scene | Lifetime::Persistent))
        {
            return Err("this host supports scene NPCs and scene/persistent notes".into());
        }
        let scope = if matches!(definition_record,ResourceDefinition::Note(n) if n.lifetime==Lifetime::Persistent)
        {
            if let Some(scope) = self
                .event_id
                .map(|eid| format!("event:{eid}"))
                .or_else(|| self.persistent_scope.map(str::to_owned))
            {
                if self.resources.entries().any(|i| {
                    i.key.scope == scope && i.key.slot == slot && i.definition == *definition_record
                }) {
                    return Ok(None);
                }
                scope
            } else {
                self.scope.clone()
            }
        } else {
            self.scope.clone()
        };
        if self
            .resources
            .entries()
            .filter(|i| i.key.scope == scope)
            .count()
            >= 128
        {
            return Err("resource scope capacity reached".into());
        }
        if matches!(definition_record, ResourceDefinition::Npc(_)) {
            *self.resample = true;
        }
        let id = self.resources.create(
            self.runtime,
            &mut World(self.native),
            InstanceKey {
                scope,
                slot: slot.into(),
            },
            definition,
            target,
            self.locale,
        )?;
        Ok(matches!(id.definition, ResourceDefinition::Npc(_))
            .then(|| ActorId(id.reference.clone())))
    }
    fn release_scene_resources(&mut self) -> Result<(), String> {
        let _ = call(self.native, 45, 0, 0, "", "");
        if let Some(next) = self.handoff.take() {
            if self
                .resources
                .entries()
                .any(|i| i.key.scope == self.scope && i.key.slot == "rival")
            {
                *next = self.event_id;
                return Ok(());
            }
        }
        if let Some(visit) = self.visit.as_deref_mut().filter(|v| v.door != 0) {
            let actor = self
                .resources
                .entries()
                .find(|i| i.key.scope == self.scope && i.key.slot == "rival")
                .and_then(|i| dynamic_id(&i.reference));
            if let Some(actor) =
                actor.filter(|_| self.departure && !visit.interrupted && self.cell == visit.cell)
            {
                let run = self
                    .verification_id
                    .map(|id| id.to_string())
                    .unwrap_or_default();
                let exit = call(self.native, 30, visit.door, actor, &run, "").unwrap_or_default();
                if visit.walk(self.native, actor, exit, true) {
                    return Ok(());
                }
            }
            visit.stop(self.native);
        }
        let pending = self
            .resources
            .release_scene(&mut World(self.native), &self.scope);
        // A deferred deletion must never replay a completed event. Retained
        // instances are retried by cleanup_interrupted after the lease expires.
        if !pending.is_empty() {
            let _ = call(self.native, 7, 0, 0, "scene cleanup deferred", &self.scope);
        }
        Ok(())
    }
}
fn next_operation() -> u64 {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

#[cfg(test)]
mod tests {
    // Clippy 1.100 also flags the Windows TLS macro expansion of the const initializer.
    #![allow(clippy::missing_const_for_thread_local)]
    use super::*;
    use std::cell::RefCell;
    use std::ffi::CStr;

    thread_local! { static LOG: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) }; }
    unsafe extern "C" fn native(
        cmd: u32,
        _: u32,
        _: u32,
        text: *const c_char,
        _: *const c_char,
    ) -> u32 {
        if cmd == 2 {
            return 0xff00_0123;
        }
        if matches!(cmd, 0 | 1 | 7 | 11) {
            let text = unsafe { CStr::from_ptr(text) }
                .to_string_lossy()
                .into_owned();
            LOG.with(|log| log.borrow_mut().push(text));
        }
        1
    }
    fn configure() -> NativeScenes {
        let mut scenes = NativeScenes::default();
        let errors = scenes.configure(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples"),
            native,
        );
        assert!(errors.is_empty(), "{errors:?}");
        scenes
    }
    fn sample(scenes: &mut NativeScenes, distance: f64) {
        let data = json!([{"actor":"Dawnguard.esm:002B74","reference":33565556,"distance":distance,"eligible":true,"adultFemale":true}]);
        scenes
            .actor_snapshot(data.to_string().as_bytes(), true)
            .unwrap();
    }
    fn run(scenes: &mut NativeScenes, choice: Option<&str>) {
        for _ in 0..60 {
            scenes.tick(1, 0, 0.0, true, "zh-CN");
            if let Some(id) = scenes.pending_dialogue.clone() {
                scenes.finish_dialogue(&id.0, true).unwrap();
            }
            if let Some(id) = scenes.pending_choice.clone() {
                let payload = json!({"operation":id,"choice":choice}).to_string();
                scenes.reply(payload.as_bytes()).unwrap();
                assert!(scenes.reply(payload.as_bytes()).is_err());
            }
        }
        assert!(scenes.active.is_none());
        assert!(scenes.waiting.is_empty());
    }
    #[test]
    fn sexlab_probe_advances_only_after_owned_start_and_end() {
        for (enabled, status, started, expected) in [
            (true, "ended", true, "演出结束了。我们可以继续。"),
            (true, "ended", false, "未提交结果"),
            (true, "stopped", true, "未提交结果"),
            (false, "ended", false, "替代场景已完成"),
        ] {
            let mut scenes = configure();
            LOG.with(|log| log.borrow_mut().clear());
            scenes.set_sexlab_enabled(enabled);
            scenes
                .start_button("ntr.scene-example:sexlab_probe")
                .unwrap();
            for _ in 0..10 {
                scenes.tick(1, 0, 0.0, true, "zh-CN");
            }
            if enabled {
                let id = scenes.pending_sexlab.as_ref().unwrap().id.clone();
                let event =
                    |id: &OperationId, status| json!({"operation":id,"status":status}).to_string();
                assert!(
                    scenes
                        .sexlab_event(event(&OperationId("external".into()), "ended").as_bytes())
                        .is_err()
                );
                if started {
                    scenes
                        .sexlab_event(event(&id, "running").as_bytes())
                        .unwrap();
                    for _ in 0..3 {
                        scenes.tick(1, 0, 0.0, true, "zh-CN");
                    }
                    let line = scenes
                        .pending_dialogue
                        .clone()
                        .expect("subtitle during playback");
                    assert!(scenes.pending_sexlab.is_some());
                    scenes.finish_dialogue(&line.0, true).unwrap();
                    LOG.with(|log| {
                        assert!(log.borrow().iter().any(|line| line.contains("演出途中")))
                    });
                }
                scenes.sexlab_event(event(&id, status).as_bytes()).unwrap();
                assert!(scenes.sexlab_event(event(&id, status).as_bytes()).is_err());
            } else {
                assert!(scenes.pending_sexlab.is_none());
            }
            run(&mut scenes, None);
            LOG.with(|log| {
                assert!(
                    log.borrow().iter().any(|line| line.contains(expected)),
                    "{expected}: {:?}",
                    log.borrow()
                )
            });
        }
    }

    #[test]
    fn travel_probe_submits_with_actor_outside_player_cell() {
        unsafe extern "C" fn cross_cell_native(
            cmd: u32,
            actor: u32,
            flag: u32,
            text: *const c_char,
            detail: *const c_char,
        ) -> u32 {
            if cmd == 10 {
                return u32::from(actor == 0x02002B74 && flag == 1);
            }
            if cmd == 9 {
                return if actor == 0x2B74 { 0x02002B74 } else { actor };
            }
            unsafe { native(cmd, actor, flag, text, detail) }
        }
        let mut scenes = configure();
        scenes.native = Some(cross_cell_native);
        scenes
            .start_button("ntr.scene-example:serana_travel")
            .unwrap();
        for _ in 0..8 {
            scenes.tick(1, 0, 0.0, true, "en-US");
        }
        let id = scenes
            .pending_travel
            .iter()
            .next()
            .expect("travel request reached host");
        let event = json!({"operation":id,"status":"completed"}).to_string();
        scenes.travel_event(event.as_bytes()).unwrap();
        run(&mut scenes, None);
    }

    #[test]
    fn inn_probe_binds_named_npc_and_plays_both_lines_before_end() {
        let mut scenes = configure();
        LOG.with(|log| log.borrow_mut().clear());
        scenes.set_sexlab_enabled(true);
        scenes
            .start_button("ntr.scene-example:goldenhair_inn")
            .unwrap();
        for _ in 0..30 {
            scenes.tick(1, 0, 0.0, true, "zh-CN");
            if let Some(line) = scenes.pending_dialogue.clone() {
                scenes.finish_dialogue(&line.0, true).unwrap();
            }
            if scenes.pending_sexlab.is_some() {
                break;
            }
        }
        let pending = scenes.pending_sexlab.as_ref().unwrap();
        assert_eq!(pending.actors[0].0, 0xff00_0123u32.to_string());
        let event = |status| json!({"operation":pending.id,"status":status}).to_string();
        let (running, ended) = (event("running"), event("ended"));
        scenes.sexlab_event(running.as_bytes()).unwrap();
        for _ in 0..15 {
            scenes.tick(1, 0, 0.0, true, "zh-CN");
            if let Some(line) = scenes.pending_dialogue.clone() {
                scenes.finish_dialogue(&line.0, true).unwrap();
            }
        }
        LOG.with(|log| {
            let log = log.borrow();
            assert!(log.iter().any(|line| line.contains("你还听得见我说话吗")));
            assert!(log.iter().any(|line| line.contains("不用那么大声")));
        });
        assert!(scenes.active.is_some());
        scenes.sexlab_event(ended.as_bytes()).unwrap();
        run(&mut scenes, None);
        assert_eq!(scenes.resources.entries().count(), 0);
    }

    #[test]
    fn resetting_drops_sexlab_callbacks_and_does_not_replay() {
        let mut scenes = configure();
        scenes.set_sexlab_enabled(true);
        scenes
            .start_button("ntr.scene-example:sexlab_probe")
            .unwrap();
        for _ in 0..10 {
            scenes.tick(1, 0, 0.0, true, "zh-CN");
        }
        let id = scenes.pending_sexlab.as_ref().unwrap().id.clone();
        scenes.reset();
        let callback = json!({"operation":id,"status":"ended"}).to_string();
        assert!(scenes.sexlab_event(callback.as_bytes()).is_err());
        run(&mut scenes, None);
        assert!(scenes.pending_sexlab.is_none());
    }

    #[test]
    fn two_packs_commit_separately_and_once_survives_restart() {
        let mut scenes = configure();
        LOG.with(|log| log.borrow_mut().clear());
        sample(&mut scenes, 900.0);
        sample(&mut scenes, 590.0);
        run(&mut scenes, Some("yes"));
        let key = ActorKey::parse("Dawnguard.esm:002B74").unwrap();
        let profile = scenes.profiles.get(&key).unwrap();
        assert_eq!(profile.stage, 2);
        assert_eq!(profile.package_fields["ntr.circle-alpha:marker"], "alpha");
        assert_eq!(profile.package_fields["ntr.circle-beta:marker"], "beta");
        assert_eq!(profile.decisions.len(), 1);
        assert_eq!(profile.once_per_actor.len(), 4);
        LOG.with(|log| {
            let output = log.borrow().join("\n");
            assert!(output.find("【甲包】你有话").unwrap() < output.find("【乙包】如果").unwrap());
            assert!(output.contains("【甲包】回应已提交"));
            assert!(output.contains("【乙包】关系阶段已改变"));
        });
        let saved = scenes.save().unwrap();
        let mut restored = configure();
        restored.restore(saved.to_string().as_bytes()).unwrap();
        sample(&mut restored, 590.0); // Loading beside the actor does not synthesize entry.
        assert!(restored.waiting.is_empty());
        sample(&mut restored, 900.0);
        sample(&mut restored, 590.0);
        assert!(restored.waiting.is_empty());
        run(&mut restored, Some("yes"));
        assert_eq!(restored.save().unwrap(), saved);
    }
    #[test]
    fn circle_retains_incumbents_and_filters_before_applying_cap() {
        let mut scenes = configure();
        scenes.circle.active_limit = 2;
        scenes.circle.household.insert("skyrim.esm:000004".into());
        scenes.circle.household.insert("skyrim.esm:000005".into());
        let update = |scenes: &mut NativeScenes, rows: &[(u32, f64, bool, bool)]| {
            let samples = rows.iter().map(|&(id, distance, eligible, adult_female)| {
                json!({"actor":format!("Skyrim.esm:{id:06X}"),"reference":id,"distance":distance,"eligible":eligible,"adultFemale":adult_female})
            }).collect::<Vec<_>>();
            scenes
                .actor_snapshot(serde_json::to_string(&samples).unwrap().as_bytes(), true)
                .unwrap();
        };
        update(
            &mut scenes,
            &[
                (3, 400.0, true, true),
                (2, 300.0, true, true),
                (1, 200.0, true, true),
                (4, 100.0, false, true),
                (5, 50.0, true, false),
                (6, 60.0, false, true),
            ],
        );
        assert_eq!(scenes.current.values().copied().collect::<Vec<_>>(), [1, 4]);
        assert_eq!(scenes.profiles.profiles.len(), 2);
        assert!(scenes.waiting.is_empty());
        update(
            &mut scenes,
            &[
                (2, 30.0, true, true),
                (1, 750.0, true, true),
                (4, 100.0, false, true),
            ],
        );
        assert_eq!(scenes.current.values().copied().collect::<Vec<_>>(), [1, 4]);
        update(
            &mut scenes,
            &[
                (1, 900.0, true, true),
                (2, 30.0, true, true),
                (4, 100.0, false, true),
            ],
        );
        assert_eq!(scenes.current.values().copied().collect::<Vec<_>>(), [2, 4]);
        assert_eq!(scenes.waiting.len(), 2);
    }

    #[test]
    fn manual_scene_waits_behind_an_active_ui_scene() {
        let mut scenes = configure();
        sample(&mut scenes, 900.0);
        sample(&mut scenes, 590.0);
        for _ in 0..4 {
            scenes.tick(1, 0, 0.0, true, "en-US");
        }
        assert!(scenes.pending_dialogue.is_some());
        let graph = "ntr.scene-example:serana_test";
        scenes.start_button(graph).unwrap();
        scenes.start_button(graph).unwrap();
        assert_eq!(
            scenes
                .waiting
                .iter()
                .filter(|job| matches!(job, Job::Scene { graph: id, .. } if id == graph))
                .count(),
            1
        );
        assert_eq!(scenes.active.as_ref().unwrap().id, "ntr.circle-alpha:entry");
        scenes.reset();
        assert!(scenes.waiting.is_empty());
    }

    #[test]
    fn dismissing_a_choice_does_not_commit_or_fire_followups() {
        let mut scenes = configure();
        sample(&mut scenes, 900.0);
        sample(&mut scenes, 590.0);
        run(&mut scenes, None);
        let key = ActorKey::parse("Dawnguard.esm:002B74").unwrap();
        let profile = scenes.profiles.get(&key).unwrap();
        assert_eq!(profile.stage, 1);
        assert!(
            !profile
                .package_fields
                .contains_key("ntr.circle-alpha:marker")
        );
        assert_eq!(profile.package_fields["ntr.circle-beta:marker"], "beta");
        assert!(profile.decisions.is_empty());
        assert_eq!(profile.once_per_actor.len(), 1);
        sample(&mut scenes, 750.0);
        sample(&mut scenes, 590.0);
        assert!(scenes.waiting.is_empty());
        scenes.actor_snapshot(b"[]", true).unwrap();
        sample(&mut scenes, 590.0);
        assert!(scenes.waiting.is_empty());
        sample(&mut scenes, 900.0);
        sample(&mut scenes, 590.0);
        assert_eq!(scenes.waiting.len(), 1);
    }
}
