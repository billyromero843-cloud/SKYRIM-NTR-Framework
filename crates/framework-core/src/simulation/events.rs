use super::*;
mod archive;
use framework_api::scene::SceneGraph;
use serde_json::json;

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Event {
    #[serde(default = "default_duration")]
    pub(super) duration: f64,
    #[serde(default)]
    witnessed: bool,
    pub actor: String,
    pub(super) source: String,
    #[serde(default)]
    failures: u8,
    pub(super) rival: Option<String>,
    #[serde(default)]
    pub(super) scheduled: bool,
    #[serde(default)]
    pub(super) destination: Option<u32>,
    fact: Option<String>,
    pub(super) occurred: f64,
    // Older saves have no frozen venue. Keep their original reunion available.
    #[serde(default)]
    pub(super) venue: Option<BTreeSet<String>>,
    pub(super) from_rival: bool,
    clue: Option<Entry>,
    read: bool,
    confirmed: bool,
    scripts: VecDeque<String>,
    versions: BTreeMap<String, String>,
    retry: f64,
    pub intent: Option<(String, String)>,
    #[serde(default)]
    decision: Option<String>,
    #[serde(default)]
    intervention: Option<bool>,
}
#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Summary {
    id: u64,
    actor: String,
    source: String,
    fact: Option<String>,
    rival: Option<String>,
    confirmed: bool,
    decision: Option<String>,
    #[serde(default)]
    intervention: Option<bool>,
    #[serde(default)]
    from_rival: bool,
    occurred: f64,
}
fn default_duration() -> f64 {
    Simulation::MEETING_HOURS
}
fn version(g: &GameGraphs, id: &str) -> String {
    g.packages
        .get(id)
        .map(|m| m.version.clone())
        .unwrap_or_default()
}
impl Event {
    fn freeze(&mut self, g: &GameGraphs, id: &str) {
        let Some((owner, _)) = id.split_once(':') else {
            return;
        };
        let mut queue = vec![owner];
        while let Some(k) = queue.pop() {
            if self.versions.contains_key(k) {
                continue;
            }
            self.versions.insert(k.into(), version(g, k));
            if let Some(m) = g.packages.get(k) {
                queue.extend(m.dependencies.iter().map(|d| d.id.as_str()));
            }
        }
    }
    pub fn standalone(g: &GameGraphs, actor: &str, s: &Script, occurred: f64) -> Self {
        let mut e = Self {
            actor: actor.into(),
            source: s.id.clone(),
            duration: default_duration(),
            witnessed: false,
            venue: None,
            failures: 0,
            rival: None,
            scheduled: false,
            destination: None,
            fact: None,
            occurred,
            from_rival: false,
            clue: None,
            read: true,
            confirmed: false,
            scripts: VecDeque::from([s.id.clone()]),
            versions: BTreeMap::new(),
            retry: 0.,
            intent: None,
            decision: None,
            intervention: None,
        };
        e.freeze(g, &s.id);
        e
    }
    pub fn meeting(
        g: &GameGraphs,
        actor: &str,
        key: String,
        p: &Prototype,
        item: &Entry,
        from_rival: bool,
        occurred: f64,
    ) -> Self {
        let mut e = Self {
            actor: actor.into(),
            source: p.id.clone(),
            duration: default_duration(),
            witnessed: false,
            venue: None,
            failures: 0,
            rival: Some(key.clone()),
            scheduled: false,
            destination: None,
            fact: Some(p.on_occurrence.fact.clone()),
            occurred,
            from_rival,
            clue: Some(item.clone()),
            read: false,
            confirmed: false,
            scripts: VecDeque::new(),
            versions: BTreeMap::new(),
            retry: 0.,
            intent: None,
            decision: None,
            intervention: None,
        };
        e.freeze(g, &p.id);
        e.freeze(g, &key);
        e
    }
    pub fn follow(&mut self, g: &GameGraphs, s: &Script) {
        self.freeze(g, &s.id);
        self.scripts.push_back(s.id.clone());
    }
    pub fn valid(&self, sim: &Simulation) -> bool {
        self.retry >= 0.
            && self.duration > 0.
            && self.duration <= 720.
            && (!self.scheduled || (self.rival.is_some() && !self.read))
            && self.occurred >= 0.
            && !self.versions.is_empty()
            && sim
                .actors
                .get(&self.actor)
                .is_some_and(|a| self.rival.as_ref().is_none_or(|k| a.edges.contains_key(k)))
            && (if self.read {
                !self.scripts.is_empty()
            } else {
                self.clue.is_some()
            })
    }
    pub(super) fn blocking(
        &self,
        g: &GameGraphs,
        sim: &Simulation,
        profiles: &ProfileStore,
        options: Options,
    ) -> bool {
        if !self.enabled(g) || self.failures >= 3 {
            return false;
        }
        let Some(a) = sim.actors.get(&self.actor) else {
            return false;
        };
        let Some(p) = profiles.profiles.get(&self.actor) else {
            return false;
        };
        if !self.read {
            return matches!(g.runtime.definitions.get(&self.source),Some(Definition::EventPrototype(proto)) if eligible(g,&self.actor,a,&proto.eligibility)
                && matches!(g.runtime.definitions.get(&proto.presentation.text_pool),Some(Definition::TextPool(pool)) if self.clue.as_ref().is_some_and(|c|pool.entries.iter().any(|i|i.id==c.id && i.text==c.text))));
        }
        self.script(g).is_some_and(|s| {
            eligible(g, &self.actor, a, &s.eligibility)
                && s.requires_experience
                    .iter()
                    .all(|r| a.experience.contains(r))
                && !(s.category == Category::Breach && !options.allow_healthy && a.healthy(p))
                && g.runtime.graph(&s.graph).is_some()
        })
    }
    pub(super) fn enabled(&self, g: &GameGraphs) -> bool {
        self.versions.keys().all(|k| g.package_enabled(k)) && self.compatible(g)
    }
    pub(super) fn compatible(&self, g: &GameGraphs) -> bool {
        self.versions.iter().all(|(k, v)| {
            g.packages
                .get(k)
                .is_some_and(|m| m.version == *v || m.story.compatible_saves.contains(v))
        }) && g.runtime.definitions.contains_key(&self.source)
    }
    fn script<'a>(&self, g: &'a GameGraphs) -> Option<&'a Script> {
        if !self.read {
            return None;
        }
        match g.runtime.definitions.get(self.scripts.front()?)? {
            Definition::ScriptedEvent(s) => Some(s),
            _ => None,
        }
    }
}

impl Simulation {
    pub(crate) fn witnessed(&self, id: u64) -> bool {
        self.pending.get(&id).is_some_and(|e| e.witnessed)
    }
    pub(crate) fn leads(
        &self,
        g: &GameGraphs,
        profiles: &ProfileStore,
        locale: &str,
    ) -> Vec<(String, String)> {
        let mut rows = vec![];
        for e in self.pending.values().filter(|e| e.enabled(g)) {
            let Some(actor) = self.actors.get(&e.actor) else {
                continue;
            };
            let Some(profile) = profiles.profiles.get(&e.actor) else {
                continue;
            };
            let ctx = Context {
                g,
                journal: &self.journal,
                id: &e.actor,
                actor,
                profile,
                pair: e.rival.as_deref(),
            };
            let revealed = g
                .rule(&e.source)
                .and_then(|r| r.reveal.as_ref())
                .is_some_and(|c| ctx.check(&e.source, c) == Some(true));
            if e.scheduled && revealed {
                let at = e
                    .destination
                    .map_or_else(|| "?".into(), |v| format!("{v:08X}"));
                let hours = (e.occurred - self.clock).max(0.);
                rows.push((
                    e.actor.clone(),
                    if locale == "zh-CN" {
                        format!("约定 · {hours:.1} 模拟小时后 · Cell {at}")
                    } else {
                        format!("Appointment · in {hours:.1}h · Cell {at}")
                    },
                ));
            } else if !e.scheduled
                && (e.read || e.witnessed || revealed)
                && let Some(clue) = &e.clue
                && let Ok(text) = g.runtime.resolve(locale, &clue.text)
            {
                rows.push((e.actor.clone(), text));
            }
            if rows.len() >= 16 {
                break;
            }
        }
        rows
    }
    pub(crate) fn actions(
        &self,
        g: &GameGraphs,
        profiles: &ProfileStore,
        opt: Options,
    ) -> Vec<(String, String, TextRef)> {
        let mut rows = vec![];
        for id in self.nearby.keys() {
            let (Some(a), Some(p)) = (self.actors.get(id), profiles.profiles.get(id)) else {
                continue;
            };
            if a.suspended
                || self
                    .pending
                    .values()
                    .any(|e| &e.actor == id && e.blocking(g, self, profiles, opt))
            {
                continue;
            }
            for def in selected(g, id, a) {
                let Definition::ScriptedEvent(s) = def else {
                    continue;
                };
                let ctx = Context {
                    g,
                    journal: &self.journal,
                    id,
                    actor: a,
                    profile: p,
                    pair: a.primary.as_deref(),
                };
                if s.when != "player"
                    || s.source_event.is_some()
                    || !ctx.allows(&s.id)
                    || !s
                        .requires_experience
                        .iter()
                        .all(|v| a.experience.contains(v))
                    || (s.category == Category::Breach
                        && ((!opt.allow_healthy && a.healthy(p))
                            || p.mode == crate::profiles::RelationshipMode::Broken))
                    || (if a.completed.contains(&s.id) {
                        !g.repeats(&s.id) && !a.replay.contains(&s.id)
                    } else {
                        !a.replay.contains(&s.id) && s.max_stage.is_some_and(|m| p.stage > m)
                    })
                    || self
                        .pending
                        .values()
                        .any(|e| &e.actor == id && e.source == s.id && e.compatible(g))
                {
                    continue;
                }
                let Some(key) = g.rule(&s.id).and_then(|r| r.action.as_ref()) else {
                    continue;
                };
                rows.push((
                    id.clone(),
                    s.id.clone(),
                    TextRef {
                        owner: s.id.split_once(':').unwrap().0.into(),
                        key: key.clone(),
                        args: Default::default(),
                    },
                ));
                if rows.len() >= 48 {
                    return rows;
                }
            }
        }
        rows
    }
    pub(crate) fn start_action(
        &mut self,
        g: &GameGraphs,
        profiles: &ProfileStore,
        opt: Options,
        key: &str,
    ) -> bool {
        let Some((id, script, _)) = self
            .actions(g, profiles, opt)
            .into_iter()
            .find(|(id, s, _)| format!("act:{s}|{id}") == key)
        else {
            return false;
        };
        let Some(Definition::ScriptedEvent(s)) = g.runtime.definitions.get(&script) else {
            return false;
        };
        if self.counter >= u64::MAX - 1 {
            return false;
        }
        self.counter += 1;
        self.journal.generated(g, &id, &script);
        self.pending
            .insert(self.counter, Event::standalone(g, &id, s, self.clock));
        self.next_prompt = self.clock;
        true
    }
    pub(crate) fn purge_pack(&mut self, pack: &str, reset: bool) -> BTreeSet<u64> {
        let owned = |key: &str| key.split_once(':').is_some_and(|(k, _)| k == pack);
        let mut removed = BTreeSet::new();
        self.pending.retain(|id, e| {
            if owned(&e.source) {
                removed.insert(*id);
                if e.scheduled
                    && let Some(r) = e.rival.as_ref().and_then(|k| self.rivals.get_mut(k))
                    && r.busy_until == e.occurred + e.duration
                {
                    r.busy_until = 0.;
                }
                return false;
            }
            true
        });
        self.history.retain(|e| !owned(&e.source));
        if reset {
            self.journal.reset(pack);
            for a in self.actors.values_mut() {
                if a.decision_source.as_deref().is_some_and(owned) {
                    a.last_decision = None;
                    a.decision_source = None;
                }
                for edge in a.edges.values_mut() {
                    if edge.decision_source.as_deref().is_some_and(owned) {
                        edge.last_decision = None;
                        edge.decision_source = None;
                    }
                }
                a.return_ready.retain(|k| !owned(k));
                a.replay
                    .extend(a.completed.iter().filter(|k| owned(k)).cloned());
                a.completed.retain(|k| !owned(k));
                a.cooldown.retain(|k, _| !owned(k));
                a.experience.retain(|k| !owned(k));
                if a.replay.iter().any(|k| owned(k)) {
                    a.next = a.time;
                }
            }
        }
        removed
    }
    pub(crate) fn is_preview(&self, id: u64) -> bool {
        self.pending
            .get(&id)
            .is_some_and(|e| !e.read && !e.scripts.is_empty())
    }
    pub(crate) fn meeting<'a>(
        &self,
        id: u64,
        g: &'a GameGraphs,
    ) -> Option<&'a framework_api::story::Meeting> {
        g.rule(&self.pending.get(&id)?.source)?.meeting.as_ref()
    }
    pub(crate) fn witness(&mut self, id: u64, g: &GameGraphs) -> bool {
        let Some(e) = self.pending.get_mut(&id) else {
            return false;
        };
        if e.scheduled || e.witnessed || e.rival.is_none() || !e.enabled(g) {
            return false;
        }
        e.witnessed = true;
        self.journal
            .actors
            .entry(e.actor.clone())
            .or_default()
            .witnessed
            .insert(e.source.clone());
        if let Some(rule) = g.rule(&e.source) {
            self.journal
                .apply(g, &e.actor, e.rival.as_deref(), &rule.on_witness);
        }
        true
    }
    pub(crate) fn progress(
        &self,
        m: &framework_api::pack::PackageManifest,
        locale: &str,
    ) -> String {
        let zh = locale == "zh-CN";
        let mut labels = vec![];
        for (keys, title) in [
            (&m.story.progress, if zh { "已体验" } else { "Played" }),
            (&m.story.endings, if zh { "结局" } else { "Endings" }),
        ] {
            if !keys.is_empty() {
                let n = keys
                    .iter()
                    .filter(|k| {
                        self.journal
                            .actors
                            .values()
                            .any(|a| a.completed.contains(*k))
                    })
                    .count();
                labels.push(format!("{title} {n}/{}", keys.len()));
            }
        }
        labels.join(" · ")
    }
    pub(crate) fn interrupt(&mut self, id: u64, g: &GameGraphs, reason: &str) -> bool {
        let Some(e) = self.pending.get(&id) else {
            return false;
        };
        if !e.enabled(g) {
            return false;
        }
        let script = e.script(g).map(|s| s.id.as_str()).unwrap_or(&e.source);
        let handler = [script, &e.source]
            .into_iter()
            .filter_map(|k| g.rule(k))
            .find(|r| r.on_interrupt.contains_key(reason));
        if let Some(rule) = handler {
            self.journal
                .apply(g, &e.actor, e.rival.as_deref(), &rule.on_interrupt[reason]);
            if rule.finish_on_interrupt.contains(reason) {
                self.pending.remove(&id);
                return true;
            }
        }
        false
    }
    pub(super) const MEETING_HOURS: f64 = 2.;
    pub(crate) fn meeting_open(&self, id: u64) -> bool {
        self.pending.get(&id).is_some_and(|e| {
            !e.scheduled
                && e.venue.as_ref().is_none_or(|venue| {
                    self.clock < e.occurred + e.duration
                        && self
                            .actors
                            .get(&e.actor)
                            .is_some_and(|a| !venue.is_disjoint(&a.locations))
                })
        })
    }
    pub fn is_retry(&self, id: u64, g: &GameGraphs, result: &str) -> bool {
        self.pending.get(&id).is_some_and(|e| {
            if e.read {
                e.script(g)
                    .and_then(|s| s.outcomes.get(result))
                    .is_some_and(|o| o.retry_hours.is_some())
            } else {
                result == "defer"
            }
        })
    }
    pub fn clue(&self, id: u64, g: &GameGraphs) -> Option<&TextRef> {
        let e = self.pending.get(&id)?;
        if e.scheduled || e.read || !e.enabled(g) {
            return None;
        }
        Some(&e.clue.as_ref()?.text)
    }
    pub fn unread(&self, id: u64) -> bool {
        self.pending
            .get(&id)
            .is_some_and(|e| !e.scheduled && !e.read)
    }
    pub fn intervention_result(&self, id: u64) -> Option<bool> {
        self.history.back().filter(|e| e.id == id)?.intervention
    }
    pub fn intent(&self, id: u64) -> Option<(String, String)> {
        self.pending.get(&id)?.intent.clone()
    }
    pub fn event_enabled(&self, id: u64, g: &GameGraphs, actor: &str) -> bool {
        self.pending
            .get(&id)
            .is_some_and(|e| e.enabled(g) && e.actor == actor)
    }
    pub fn rival(&self, id: u64) -> Option<&Rival> {
        self.rivals.get(self.pending.get(&id)?.rival.as_ref()?)
    }
    pub fn remember(&mut self, id: u64, node: &str, choice: &str) {
        if let Some(e) = self.pending.get_mut(&id) {
            e.intent = Some((node.into(), choice.into()));
        }
    }
    pub fn next(
        &self,
        g: &GameGraphs,
        profiles: &ProfileStore,
        options: Options,
        handoff: Option<(u64, &str, u32)>,
    ) -> Option<(u64, ActorKey, u32, SceneGraph)> {
        if self.clock < self.next_prompt {
            return None;
        }
        if self.nearby.is_empty() && handoff.is_none() {
            return None;
        }
        self.pending.iter().find_map(|(&id, e)| {
            let reference = self.nearby.get(&e.actor).copied().or_else(||{
                let (event,actor,reference)=handoff?;
                (e.read && id==event && e.actor==actor).then_some(reference)
            })?;
            if e.scheduled || !e.blocking(g,self,profiles,options) || self.clock < e.retry {
                return None;
            }
            let profile = profiles.profiles.get(&e.actor)?;
            let mut graph = if e.read {
                let s = e.script(g)?;
                g.runtime.graph(&s.graph)?.clone()
            } else {
                let clue = e.clue.as_ref()?;
                let mut clue_graph=json!({"id":e.source,"entry":"read","nodes":[
                    {"id":"read","action":{"type":"message_box","data":{
                        "title":{"owner":"core","key":"sim.clue"},"body":clue.text,
                        "choices":[{"id":"read","text":{"owner":"core","key":"sim.read"}}],"timeout_hours":1
                    }},"next":"done","on_error":"later"},
                    {"id":"done","action":{"type":"end","data":{"result":"read"}}},
                    {"id":"later","action":{"type":"end","data":{"result":"defer"}}}
                ]});
                if let Some(meeting)=self.meeting(id,g) {
                    // Keep nodes stable for saved checkpoints even if the window has expired.
                    clue_graph["entry"]=json!("arrival");
                    clue_graph["nodes"].as_array_mut()?.extend([
                        json!({"id":"arrival","action":{"type":"branch","data":{"predicate":"rival:preview","if_true":"subject","if_false":"read"}}}),
                        json!({"id":"subject","action":{"type":"bind_actor","data":{"slot":"subject"}},"next":"visitor","on_error":"read"}),
                        json!({"id":"visitor","action":{"type":"bind_actor","data":{"slot":"rival"}},"next":"greeting","on_error":"read"}),
                        json!({"id":"greeting","action":{"type":"dialogue_line","data":{"actor_slot":"rival","target_actor_slot":"subject","text":{"owner":e.source.split_once(':')?.0,"key":meeting.greeting}}},"next":"read","on_error":"read"})
                    ]);
                }
                serde_json::from_value(clue_graph).ok()?
            };
            let ctx=Context{g,journal:&self.journal,id:&e.actor,actor:self.actors.get(&e.actor)?,profile,pair:e.rival.as_deref()};
            let script=e.script(g).map(|s|&s.id);
            for key in std::iter::once(&e.source).chain(script.filter(|k|**k!=e.source)){
                let Some(variant)=g.rule(key).and_then(|r|r.variants.iter().find(|v|ctx.check(key,&v.requires)==Some(true))) else{continue};
                for node in &mut graph.nodes{
                    if let framework_api::scene::AtomicAction::DialogueLine{text,..}=&mut node.action
                        && let Some(new)=variant.texts.get(&node.id){
                        text.owner=key.split_once(':')?.0.into();
                        text.key.clone_from(new);
                    }
                }
            }
            Some((id,profile.actor.clone(),reference,graph))
        })
    }
    pub fn defer(&mut self, id: u64) {
        if let Some(e) = self.pending.get_mut(&id) {
            e.retry = self.clock + 1.;
        }
    }
    pub(crate) fn miss_visit(&mut self, id: u64) {
        if let Some(e) = self.pending.get_mut(&id) {
            e.venue = Some(BTreeSet::new());
            e.retry = self.clock;
        }
    }
    pub fn fail(&mut self, id: u64) {
        if let Some(e) = self.pending.get_mut(&id) {
            e.failures = e.failures.saturating_add(1);
            e.retry = self.clock + f64::from(e.failures);
            e.intent = None;
            self.diagnostics.insert(
                e.actor.clone(),
                format!("{}: scene failed ({}/3)", e.source, e.failures),
            );
        }
    }
    pub fn retry_failed(&mut self) {
        for e in self.pending.values_mut().filter(|e| e.failures >= 3) {
            e.failures = 0;
            e.retry = self.clock;
        }
    }
    pub fn settle(
        &mut self,
        id: u64,
        g: &GameGraphs,
        profiles: &mut ProfileStore,
        options: Options,
        result: &str,
        choice: Option<&str>,
    ) {
        let Some(e) = self.pending.get_mut(&id) else {
            return;
        };
        if e.scheduled || !e.enabled(g) {
            return;
        }
        let Some(profile) = profiles.profiles.get_mut(&e.actor) else {
            return;
        };
        let Some(a) = self.actors.get_mut(&e.actor) else {
            return;
        };
        e.retry = self.clock + 1.;
        e.failures = e.failures.saturating_add(1);
        if !e.read {
            if result != "read" || choice != Some("read") {
                if result == "defer" {
                    e.failures = 0;
                }
                return;
            }
            let Some(Definition::EventPrototype(p)) = g.runtime.definitions.get(&e.source) else {
                return;
            };
            a.experience.insert(p.presentation.on_read.clone());
            if let Some(edge) = e.rival.as_ref().and_then(|k| a.edges.get_mut(k)) {
                edge.experienced = true;
            }
            e.read = true;
        } else {
            let Some(s) = e.script(g) else { return };
            let Some(o) = s.outcomes.get(result) else {
                return;
            };
            if let Some(hours) = o.retry_hours {
                e.failures = 0;
                e.retry = self.clock + hours;
                e.intent = None;
                return;
            }
            if (o.decision.is_some() || o.intervention.is_some() || o.recovery.is_some())
                && choice != Some(o.choice.as_deref().unwrap_or(result))
            {
                return;
            }
            let protected = !options.allow_healthy && a.healthy(profile);
            if protected
                && (s.category == Category::Breach
                    || matches!(o.mode.as_deref(), Some("open" | "share")))
            {
                e.intent = None;
                return;
            }
            if !eligible(g, &e.actor, a, &s.eligibility) {
                return;
            }
            let mode = match &o.mode {
                Some(m) => {
                    match serde_json::from_value::<crate::profiles::RelationshipMode>(json!(m)) {
                        Ok(v) => Some(v),
                        Err(_) => return,
                    }
                }
                None => None,
            };
            if let Some(base) = o.intervention {
                let Some(k) = &e.rival else { return };
                let Some(edge) = a.edges.get_mut(k) else {
                    return;
                };
                let success = roll(&mut self.seed) * 100.
                    < options.strength.intervention(base, edge.familiarity);
                e.intervention = Some(success);
                if success {
                    edge.removed = true;
                    if a.primary.as_ref() == Some(k) {
                        a.primary = None;
                    }
                }
            }
            if let Some(base) = o.recovery {
                a.recoveries = a.recoveries.saturating_add(1);
                let gain = options.strength.recovery(base, a.conflicts);
                a.trust = (a.trust + gain).min(100.);
                a.satisfaction = (a.satisfaction + gain).min(100.);
                profile.affection = (profile.affection + gain).min(100.);
                profile.loyalty = (profile.loyalty + gain * 0.5).min(100.);
            }
            if let Some(mode) = mode {
                profile.mode = mode;
            }
            if let Some(stage) = o.stage {
                profile.stage = if a.completed.contains(&s.id) || a.replay.contains(&s.id) {
                    profile.stage.max(stage)
                } else {
                    stage
                };
            }
            for (key, delta) in &o.need_delta {
                if let Some(need) = a.needs.get_mut(key) {
                    *need = (*need + *delta as f64).clamp(0., 100.);
                }
            }
            if o.knowledge.as_deref() == Some("confirmed") {
                e.confirmed = true;
            }
            if let Some(edits) = g.rule(&s.id).and_then(|r| r.outcomes.get(result)) {
                self.journal.apply(g, &e.actor, e.rival.as_deref(), edits);
            }
            let mem = self.journal.actors.entry(e.actor.clone()).or_default();
            mem.completed.insert(s.id.clone());
            if o.knowledge.as_deref() == Some("confirmed") {
                mem.known.insert(s.id.clone());
            }
            mem.results.insert(s.id.clone(), result.into());
            if let Some(r) = &e.rival {
                mem.guests.insert(s.id.clone(), r.clone());
            }
            if s.once_per_actor {
                a.return_ready.remove(&s.id);
                a.replay.remove(&s.id);
                a.completed.insert(s.id.clone());
            }
            if o.decision.is_some() {
                if o.decision.as_deref() == Some("explicit_ignore") {
                    profile.loyalty = (profile.loyalty - 3.).max(0.);
                }
                e.decision = o.decision.clone();
                if let Some(edge) = e.rival.as_ref().and_then(|key| a.edges.get_mut(key)) {
                    edge.last_decision = o.decision.clone();
                    edge.decision_source = Some(s.id.clone());
                }
                a.last_decision = o.decision.clone();
                a.decision_source = Some(s.id.clone());
            }
            e.scripts.pop_front();
        }
        e.failures = 0;
        e.intent = None;
        e.retry = self.clock;
        if e.scripts.is_empty() {
            let e = self.pending.remove(&id).unwrap();
            let mem = self.journal.actors.entry(e.actor.clone()).or_default();
            mem.completed.insert(e.source.clone());
            mem.results.insert(e.source.clone(), result.into());
            if e.confirmed {
                mem.known.insert(e.source.clone());
                a.confirmed = a.confirmed.saturating_add(1);
                if let Some(m) = e
                    .rival
                    .as_ref()
                    .and_then(|key| a.edges.get_mut(key))
                    .and_then(|edge| edge.meetings.as_mut())
                {
                    m.confirm(e.occurred);
                }
            }
            a.next = a.time + 6.;
            self.next_prompt = self.clock + 0.1;
            if self.history.len() >= 128 {
                self.history.pop_front();
            }
            if self.log_level >= 2 && self.trace.len() < 256 {
                self.trace.push((
                    2,
                    format!(
                        "settled event={id} actor={} source={} clock={:.2}",
                        e.actor, e.source, self.clock
                    ),
                ));
            }
            self.history.push_back(Summary {
                id,
                actor: e.actor,
                source: e.source,
                fact: e.fact,
                rival: e.rival,
                confirmed: e.confirmed,
                decision: e.decision,
                intervention: e.intervention,
                from_rival: e.from_rival,
                occurred: e.occurred,
            });
        }
    }

    pub(super) fn recent_meetings(&self) -> impl Iterator<Item = (&str, &str, u64, f64, bool)> {
        self.history
            .iter()
            .filter_map(|e| {
                Some((
                    e.actor.as_str(),
                    e.rival.as_deref()?,
                    e.id,
                    e.occurred,
                    false,
                ))
            })
            .chain(
                self.pending
                    .iter()
                    .filter(|(_, e)| !e.scheduled)
                    .filter_map(|(id, e)| {
                        Some((e.actor.as_str(), e.rival.as_deref()?, *id, e.occurred, true))
                    }),
            )
    }

    // Reconstruct only missing pairs. Rotated history cannot yield an exact lifetime count.
    pub(crate) fn restore_visitors(&mut self, g: &GameGraphs) {
        self.journal.now = self.clock;
        // Old summaries record source/visitor, but not individual script result IDs.
        for e in self.history.iter().rev() {
            let m = self.journal.actors.entry(e.actor.clone()).or_default();
            m.completed.insert(e.source.clone());
            if e.confirmed {
                m.known.insert(e.source.clone());
            }
            if let Some(r) = &e.rival {
                m.guests
                    .entry(e.source.clone())
                    .or_insert_with(|| r.clone());
            }
        }
        for e in self.pending.values().filter(|e| !e.scheduled) {
            if let Some(r) = &e.rival {
                self.journal
                    .actors
                    .entry(e.actor.clone())
                    .or_default()
                    .guests
                    .insert(e.source.clone(), r.clone());
            }
        }
        for r in self.rivals.values_mut().filter(|r| r.wardrobe.is_none()) {
            if let Some(Definition::RivalTemplate(t)) = g.runtime.definitions.get(&r.template) {
                r.wardrobe = Some(Wardrobe {
                    items: t.outfit.clone(),
                });
            }
        }
        let mut memories = BTreeMap::new();
        for (actor, rival, at, confirmed) in self
            .history
            .iter()
            .map(|e| (&e.actor, &e.rival, e.occurred, e.confirmed))
            .chain(
                self.pending
                    .values()
                    .filter(|e| !e.scheduled)
                    .map(|e| (&e.actor, &e.rival, e.occurred, false)),
            )
        {
            let Some(key) = rival else { continue };
            let Some(edge) = self.actors.get(actor).and_then(|a| a.edges.get(key)) else {
                continue;
            };
            if edge.meetings.is_some() {
                continue;
            }
            let m = memories
                .entry((actor, key))
                .or_insert_with(|| relationship::Meetings {
                    partial: true,
                    ..Default::default()
                });
            m.record(at);
            if confirmed {
                m.confirm(at);
            }
        }
        for ((actor, key), memory) in memories {
            if let Some(edge) = self
                .actors
                .get_mut(actor)
                .and_then(|a| a.edges.get_mut(key))
            {
                edge.meetings = Some(memory);
            }
        }
    }
}
