use super::*;
impl NativeScenes {
    pub(crate) fn overview(&self, enabled: bool, zh: bool, debug: bool) -> Vec<(String, String)> {
        let tr = |cn: &str, en: &str| if zh { cn.to_string() } else { en.to_string() };
        let total = self.graphs.packages.len();
        let active = self
            .graphs
            .packages
            .keys()
            .filter(|id| self.graphs.package_enabled(id))
            .count();
        let reason = if !enabled {
            tr("已暂停，请检查常规设置", "Paused: check General")
        } else if self.dev.running {
            tr("开发测试中", "Developer test")
        } else if self.pending_choice.is_some() {
            tr("等待玩家选择", "Awaiting choice")
        } else if self.pending_dialogue.is_some() {
            tr("对白播放中", "Dialogue in progress")
        } else if active == 0 {
            tr("请在内容包页启用剧情", "Enable a pack in Packages")
        } else if self.awaiting_release() {
            tr("正在释放临时角色", "Releasing temporary actors")
        } else if !self.idle() {
            tr("正在处理剧情", "Processing a scene")
        } else {
            tr(
                "就绪，主动交互页可查看当前选项",
                "Ready. Check Interactions for available actions.",
            )
        };
        let mut rows = vec![
            (tr("运行状态", "Status"), reason),
            (
                tr("启用的内容包", "Enabled packs"),
                format!("{active} / {total}"),
            ),
        ];
        if debug {
            rows.push((
                tr("调度与回收", "Scheduling and cleanup"),
                format!(
                    "{} · queue={} · isolated={} · travel={} · worker={}",
                    self.simulation.stats(),
                    self.waiting.len(),
                    self.isolated(),
                    self.visit.operation.is_some(),
                    self.worker.is_some()
                ),
            ));
        }
        rows
    }
    pub(crate) fn interaction_rows(&self, locale: &str) -> Vec<(String, String, bool)> {
        let label =
            |id: &String, text: &str| format!("{} · {text}", self.names.get(id).unwrap_or(id));
        let mut rows: Vec<_> = self
            .simulation
            .leads(&self.graphs, &self.profiles, locale)
            .into_iter()
            .enumerate()
            .map(|(i, (id, text))| (format!("lead:{i}"), label(&id, &text), false))
            .collect();
        if self.idle() {
            for (id, s, t) in self
                .simulation
                .actions(&self.graphs, &self.profiles, self.options)
            {
                if let Ok(mut text) = self.graphs.runtime.resolve(locale, &t) {
                    if let Some(key) = self.graphs.rule(&s).and_then(|r| r.interaction.as_ref())
                        && let Ok(group) = self.graphs.runtime.resolve(
                            locale,
                            &framework_api::TextRef {
                                key: key.clone(),
                                ..t
                            },
                        )
                    {
                        text = format!("{group} · {text}");
                    }
                    rows.push((format!("act:{s}|{id}"), label(&id, &text), true));
                }
            }
        }
        rows
    }
    pub(crate) fn interact(&mut self, key: &str) -> bool {
        self.idle()
            && self
                .simulation
                .start_action(&self.graphs, &self.profiles, self.options, key)
    }
    pub(crate) fn retry(&mut self) {
        self.simulation.retry_failed();
        self.cleanup_failures.clear();
        self.cleanup_interrupted();
    }
    pub(crate) fn isolated(&self) -> usize {
        self.quarantine.len() + self.cleanup_failures.values().filter(|n| **n >= 8).count()
    }
    pub(crate) fn clear_snapshot(&mut self) {
        if let Some(target) = &mut self.scene_target {
            target.clear_sample();
        }
        self.current.clear();
        self.simulation.nearby.clear();
        self.simulation.vicinity.clear();
        self.candidates.clear();
        self.dev.targets.clear();
        self.names.clear();
    }
    pub(crate) fn unregister(&mut self, id: &str) -> bool {
        self.simulation.unregister(id);
        self.manual.remove(id)
    }
    pub(super) fn track(&mut self, s: &ActorSample, key: &ActorKey, id: &str) -> Result<(), ()> {
        let tags = [
            ("current_follower", s.follower || (s.eligible && !s.spouse)),
            ("spouse", s.spouse),
            ("potential_follower", s.potential),
            ("household", self.circle.household.contains(id)),
            ("manual_registration", self.manual.contains(id)),
        ]
        .into_iter()
        .filter(|(_, yes)| *yes)
        .map(|(k, _)| k.into())
        .collect();
        let near = (s.distance <= 600. && !s.remote).then_some(s.reference);
        if self.simulation.observe(
            &self.graphs,
            id,
            s.adult_female,
            tags,
            s.locations.clone(),
            near,
        ) {
            self.profiles
                .observe_eligible(key.clone())
                .map_err(|_| ())?;
            if self
                .simulation
                .sample(id, s.spouse, s.disposition, s.distance <= 1400.)
            {
                let p = self.profiles.get_mut(key).unwrap();
                p.stage = p.stage.max(3);
            }
        }
        Ok(())
    }
    pub(crate) fn synchronize(&mut self) {
        if let Some(job) = self.worker.take() {
            match job.join() {
                Ok(sim) => {
                    self.simulation = sim;
                    self.drain_logs();
                }
                Err(_) => {
                    if let Some(n) = self.native {
                        let _ = call(
                            n,
                            7,
                            0,
                            0,
                            "simulation worker failed; retained last snapshot",
                            "",
                        );
                    }
                }
            }
        }
    }
    pub(super) fn advance_simulation(&mut self, elapsed: f64, native: Native) {
        self.simulation.log_level = self.log_level;
        use framework_api::{
            content::{Definition, RivalTemplate},
            resource::FormTemplate,
        };
        let sample = |actor: &ActorKey| {
            (
                call(native, 23, actor.form_id, 0, &actor.plugin, "").unwrap_or(0),
                call(native, 28, actor.form_id, 0, &actor.plugin, "").unwrap_or(0),
            )
        };
        let verify = |template: &RivalTemplate, base: &FormTemplate| {
            let c = &template.criteria;
            let filters = format!(
                "{}|{}|{}",
                c.sex.as_deref().unwrap_or(""),
                c.races.join(","),
                c.voice_types.join(",")
            );
            call(native, 22, base.form_id, 0, &base.plugin, &filters) == Ok(1)
        };
        // Only immutable values cross threads; no RE pointers, callbacks or UI handles.
        if self.background
            && self.active.is_none()
            && (elapsed / self.options.multiplier >= 12. || self.simulation.backlog() >= 12.)
            && (1..=256).contains(&self.profiles.profiles.len())
        {
            let masks: BTreeMap<_, _> = self
                .simulation
                .registered()
                .filter_map(|id| {
                    self.profiles
                        .profiles
                        .get(id)
                        .map(|p| (id.clone(), sample(&p.actor)))
                })
                .collect();
            let mut verified = BTreeSet::new();
            for def in self.graphs.runtime.definitions.values() {
                if let Definition::RivalTemplate(t) = def {
                    for b in &t.actor_bases {
                        if verify(t, b) {
                            verified.insert((t.id.clone(), b.plugin.clone(), b.form_id));
                        }
                    }
                }
            }
            let (mut sim, g, p, options) = (
                self.simulation.clone(),
                self.graphs.clone(),
                self.profiles.clone(),
                self.options,
            );
            if let Ok(job) = std::thread::Builder::new()
                .name("NTR catch-up".into())
                .spawn(move || {
                    let started = std::time::Instant::now();
                    sim.advance(
                        &g,
                        &p,
                        elapsed,
                        options,
                        |a| masks.get(&a.stable_id()).copied().unwrap_or_default(),
                        |t, b| verified.contains(&(t.id.clone(), b.plugin.clone(), b.form_id)),
                    );
                    if sim.log_level >= 3 {
                        sim.trace.push((
                            3,
                            format!(
                                "worker_us={} elapsed={elapsed:.2} backlog={:.2}",
                                started.elapsed().as_micros(),
                                sim.backlog()
                            ),
                        ));
                    }
                    sim
                })
            {
                self.worker = Some(job);
                return;
            }
        }
        self.simulation.advance(
            &self.graphs,
            &self.profiles,
            elapsed,
            self.options,
            sample,
            verify,
        );
    }
    pub(super) fn next_event(&mut self) -> Option<Active> {
        let handoff = self.handoff.and_then(|event| {
            let (id, reference) = self.scene_target.as_ref()?.continuation()?;
            Some((event, id, reference))
        });
        let (eid, key, reference, graph) =
            self.simulation
                .next(&self.graphs, &self.profiles, self.options, handoff)?;
        let id = graph.id.clone();
        let mut runner = SceneRunner::new(graph).ok()?;
        if let Some((saved_graph, c)) = self.checkpoints.get(&eid) {
            if saved_graph != &id || runner.restore_checkpoint(c.clone()).is_err() {
                self.simulation.fail(eid);
                return None;
            }
            if let Some(intent) = self
                .simulation
                .intent(eid)
                .filter(|intent| runner.current_node() == intent.0)
            {
                runner.resume_at_choice(intent);
            }
        } else if let Some(intent) = self.simulation.intent(eid) {
            runner.resume_at_choice(intent);
        }
        Some(Active {
            persistent_scope: None,
            id,
            once: false,
            runner,
            event_id: Some(eid),
            subject: Some(Subject {
                key,
                reference,
                hook: String::new(),
                once: false,
                mode: framework_api::pack::HookMode::Observe,
                response: None,
                depth: 0,
            }),
        })
    }
    pub(crate) fn debug_rows(&self) -> &BTreeMap<String, String> {
        &self.simulation.diagnostics
    }
    pub(crate) fn story_rows(&self, locale: &str, debug: bool) -> Vec<(String, String)> {
        let zh = locale == "zh-CN";
        let mut rows = Vec::new();
        if let Some(active) = &self.active
            && !self.dev.running
            && (debug || self.pending_choice.is_some() || self.pending_dialogue.is_some())
        {
            let mut title = if zh { "当前剧情" } else { "Current scene" }.to_string();
            if let Some(s) = &active.subject {
                let id = s.key.stable_id();
                title.push_str(&format!(" · {}", self.names.get(&id).unwrap_or(&id)));
            }
            let status = match (zh, self.pending_choice.is_some()) {
                (true, true) => "等待选择",
                (true, false) => "演出中",
                (false, true) => "Awaiting choice",
                (false, false) => "In progress",
            };
            rows.push((
                title,
                if debug {
                    format!(
                        "{status} · {} / {}",
                        active.id,
                        active.runner.current_node()
                    )
                } else {
                    status.into()
                },
            ));
        }
        let archive = self
            .simulation
            .archive(&self.graphs, &self.profiles, locale);
        let mut people: Vec<_> = archive.into_iter().collect();
        people.sort_by_key(|(id, _)| !self.simulation.nearby.contains_key(id));
        for (id, lines) in people.into_iter().take(48) {
            let name = self.names.get(&id).or_else(|| self.archive_names.get(&id));
            rows.push((name.cloned().unwrap_or(id), lines.join("\n")));
        }
        rows
    }
    pub(crate) fn trigger_rows(&self, focus: Option<&str>, zh: bool) -> Vec<(String, String)> {
        let mut rows = Vec::new();
        for error in self.load_errors.iter().take(8) {
            rows.push((
                if zh { "加载错误" } else { "Load error" }.into(),
                error.clone(),
            ));
        }
        let suspended = self.cleanup_failures.values().filter(|v| **v >= 8).count();
        if suspended > 0 {
            rows.push((
                if zh {
                    "回收已暂停"
                } else {
                    "Cleanup suspended"
                }
                .into(),
                format!(
                    "{suspended} · {}",
                    if zh {
                        "已尝试 8 次。确认占用解除后在诊断页重试。"
                    } else {
                        "8 attempts. Retry in diagnostics after release."
                    }
                ),
            ));
        }
        if self.awaiting_release() {
            rows.push((
                if zh {
                    "等待回收"
                } else {
                    "Release pending"
                }
                .into(),
                if zh {
                    "旧演员仍被占用，请检查诊断页和 resource.defer。"
                } else {
                    "Check diagnostics and resource.defer before retrying."
                }
                .into(),
            ));
        }
        if self.visit.departing || self.visit.operation.is_some() {
            rows.push((
                if zh { "访客寻路" } else { "Visitor travel" }.into(),
                format!(
                    "{} · {:08X}",
                    self.visit.operation.as_deref().unwrap_or("reroute"),
                    self.visit.door
                ),
            ));
        }
        for (owner, m) in &self.graphs.packages {
            let missing = m
                .dependencies
                .iter()
                .filter(|d| {
                    !self.graphs.package_enabled(&d.id) || !self.graphs.packages.contains_key(&d.id)
                })
                .map(|d| d.id.as_str())
                .collect::<Vec<_>>();
            if !missing.is_empty() {
                rows.push((
                    owner.clone(),
                    format!(
                        "{} {}",
                        if zh {
                            "依赖未就绪"
                        } else {
                            "Missing dependencies"
                        },
                        missing.join(", ")
                    ),
                ));
            } else if !self.graphs.package_enabled(owner) {
                rows.push((
                    owner.clone(),
                    if zh {
                        "内容包未启用"
                    } else {
                        "Pack disabled"
                    }
                    .into(),
                ));
            }
        }
        if let Some(id) = focus
            .or_else(|| self.simulation.nearby.keys().next().map(String::as_str))
            .or_else(|| self.simulation.registered().next().map(String::as_str))
        {
            let mut report =
                self.simulation
                    .trigger_report(&self.graphs, &self.profiles, self.options, id, zh);
            if let Some(name) = self.names.get(id).or_else(|| self.archive_names.get(id)) {
                for (_, details) in &mut report {
                    *details = format!("{name} · {details}");
                }
            }
            rows.extend(report);
        } else {
            rows.push((
                if zh { "无目标" } else { "No target" }.into(),
                if zh {
                    "靠近人物或在运行日志页选择追踪对象。"
                } else {
                    "Approach an actor or select a logging target."
                }
                .into(),
            ));
        }
        rows
    }
    pub(crate) fn visitors(&self, locale: &str, debug: bool) -> Vec<crate::simulation::Visitor> {
        self.simulation.visitors(&self.graphs, locale, debug)
    }
    pub(crate) fn itinerary(&self) -> Vec<String> {
        self.simulation.itinerary(&self.graphs)
    }
    pub(crate) fn hints(&self) -> impl Iterator<Item = (&str, &str, u64)> {
        self.simulation.hints()
    }
}
