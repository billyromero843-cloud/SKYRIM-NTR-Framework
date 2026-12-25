use super::*;
use crate::simulation::Simulation;

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Legacy {
    #[serde(default)]
    persistent_scope: Option<String>,
    pub(super) graph: String,
    pub(super) version: String,
    once: bool,
    subject: Option<Subject>,
    cursor: crate::scene::Checkpoint,
}
impl Legacy {
    pub(super) fn matches_hook(&self, key: &ActorKey, hook: &str) -> bool {
        self.subject
            .as_ref()
            .is_some_and(|s| s.key == *key && s.hook == hook)
    }
}

#[derive(Serialize, Deserialize)]
struct Saved {
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    quests: BTreeMap<String, crate::quest::State>,
    #[serde(default)]
    legacy: Vec<Legacy>,
    #[serde(default)]
    checkpoints: BTreeMap<u64, (String, crate::scene::Checkpoint)>,
    #[serde(default)]
    format_version: u32,
    sequence: u64,
    completed: BTreeSet<String>,
    instances: Vec<Instance>,
    #[serde(default)]
    quarantine: Vec<Instance>,
    #[serde(default)]
    profiles: ProfileStore,
    #[serde(default)]
    simulation: Option<Simulation>,
    #[serde(default)]
    manual: BTreeSet<String>,
    #[serde(default)]
    followups: Vec<Subject>,
}

impl NativeScenes {
    pub(crate) fn report_state(&self, topic: &str) {
        if self.log_level >= 2 {
            self.report(
                2,
                topic,
                &format!(
                    "{} resources={}",
                    self.simulation.audit(),
                    self.resources.entries().count()
                ),
            );
        }
    }
    pub(super) fn legacy_checkpoint(&self, a: &Active) -> Legacy {
        Legacy {
            persistent_scope: Some(
                a.persistent_scope
                    .clone()
                    .unwrap_or_else(|| self.sequence.to_string()),
            ),
            graph: a.id.clone(),
            version: self.legacy_version(&a.id).unwrap_or_default().into(),
            once: a.once,
            subject: a.subject.clone(),
            cursor: a.runner.checkpoint(),
        }
    }
    pub(super) fn legacy_version(&self, id: &str) -> Option<&str> {
        Some(&self.graphs.packages.get(id.split_once(':')?.0)?.version)
    }
    pub(super) fn resume_legacy(&mut self) -> Option<Active> {
        let (index, subject, runner) = self.legacy.iter().enumerate().find_map(|(index, s)| {
            if !self.graphs.graph_enabled(&s.graph)
                || self.legacy_version(&s.graph) != Some(&s.version)
            {
                return None;
            }
            let mut subject = s.subject.clone();
            if let Some(sub) = subject.as_mut() {
                sub.reference = *self.current.get(&sub.key.stable_id())?;
                let (_, h) = self.graphs.hooks().iter().find(|(owner, h)| {
                    self.graphs.package_enabled(owner) && h.id == sub.hook && h.graph == s.graph
                })?;
                sub.mode = h.mode;
                sub.once = h.once_per_actor;
            }
            let mut runner = SceneRunner::new(self.graphs.runtime.graph(&s.graph)?.clone()).ok()?;
            runner.restore_checkpoint(s.cursor.clone()).ok()?;
            Some((index, subject, runner))
        })?;
        let s = self.legacy.remove(index);
        Some(Active {
            persistent_scope: s.persistent_scope,
            id: s.graph,
            once: s.once,
            subject,
            runner,
            event_id: None,
        })
    }
    pub(crate) fn remap_cells(&mut self, resolve: &impl Fn(u32) -> Option<u32>) {
        self.simulation.remap_destinations(resolve);
    }
    pub(crate) fn remap(&mut self, resolve: &impl Fn(u32) -> Option<u32>) -> Result<(), ()> {
        let mut live = Vec::new();
        let mut isolated = Vec::new();
        for mut i in self.resources.entries().cloned() {
            match dynamic_id(&i.reference).and_then(resolve) {
                Some(id) => {
                    i.reference = id.to_string();
                    live.push(i);
                }
                None => isolated.push(i),
            }
        }
        // Only retry with the resolver for this load. An older save's raw FF ID
        // must never confer ownership of an object from a different session.
        isolated.retain(|i| {
            let Some(id) = dynamic_id(&i.reference).and_then(resolve) else {
                return true;
            };
            let mut recovered = i.clone();
            recovered.reference = id.to_string();
            live.push(recovered);
            false
        });
        // A many-to-one mapping is ambiguous. Never delete the common target.
        let mut counts = BTreeMap::new();
        for i in &live {
            *counts.entry(i.reference.clone()).or_insert(0usize) += 1;
        }
        live.retain(|i| {
            if counts[&i.reference] != 1 || dynamic_id(&i.reference).is_none() {
                isolated.push(i.clone());
                return false;
            }
            true
        });
        self.resources = ResourceInstances::restore(live).map_err(|_| ())?;
        self.quarantine.extend(isolated);
        if self.awaiting_release() {
            self.visit.cleanup_due = 3;
        }
        self.report(
            if self.quarantine.is_empty() { 2 } else { 1 },
            "recovery.remap",
            &format!(
                "resources={} isolated={} checkpoints={} legacy={} awaiting_release={}",
                self.resources.entries().count(),
                self.quarantine.len(),
                self.checkpoints.len(),
                self.legacy.len(),
                self.awaiting_release()
            ),
        );
        Ok(())
    }
    pub fn save(&self) -> Result<Value, ()> {
        let mut followups = self.deferred.clone();
        let queued = self.waiting.iter().filter_map(|j| match j {
            Job::Hook { subject, .. } => Some(subject),
            _ => None,
        });
        let mut legacy = self.legacy.clone();
        if let Some(a) = self
            .active
            .as_ref()
            .filter(|a| a.event_id.is_none() && !self.dev.running)
        {
            legacy.insert(0, self.legacy_checkpoint(a));
        }
        for sub in queued {
            if sub.depth > 0
                && !self.profiles.get(&sub.key).is_some_and(|p| {
                    sub.once
                        && p.once_per_actor.contains(&sub.hook)
                        && !self.graphs.repeats(&sub.hook)
                })
            {
                followups.push(sub.clone());
            }
        }
        if !self.simulation.valid(&self.profiles)
            || self
                .profiles
                .profiles
                .values()
                .any(|p| p.validate().is_err())
        {
            return Err(());
        }
        let mut checkpoints = self.checkpoints.clone();
        if let Some((active, id)) = self
            .active
            .as_ref()
            .filter(|_| self.visit.operation.is_none() && !self.visit.interrupted)
            .and_then(|a| a.event_id.map(|id| (a, id)))
        {
            checkpoints.insert(id, (active.id.clone(), active.runner.checkpoint()));
        }
        serde_json::to_value(Saved {
            quests: self.quests.states.clone(),
            legacy,
            checkpoints,
            format_version: 2,
            sequence: self.sequence,
            completed: self.completed.clone(),
            instances: self.resources.entries().cloned().collect(),
            profiles: self.profiles.clone(),
            quarantine: self.quarantine.clone(),
            simulation: Some(self.simulation.clone()),
            manual: self.manual.clone(),
            followups,
        })
        .map_err(|_| ())
    }
    pub fn restore(&mut self, data: &[u8]) -> Result<(), ()> {
        let saved: Saved = serde_json::from_slice(data).map_err(|_| ())?;
        let mut simulation = match (saved.format_version, saved.simulation) {
            (0 | 1, None) => Simulation::new_session(),
            (2, Some(s)) => s,
            _ => return Err(()),
        };
        simulation.restore_visitors(&self.graphs);
        if !simulation.valid(&saved.profiles)
            || saved.quests.values().any(|s| !s.valid())
            || saved
                .instances
                .iter()
                .any(|i| dynamic_id(&i.reference).is_none())
            || saved.manual.iter().any(|s| ActorKey::parse(s).is_err())
            || saved
                .followups
                .iter()
                .any(|s| !(1..=4).contains(&s.depth) || saved.profiles.get(&s.key).is_none())
        {
            return Err(());
        }
        for (id, profile) in &saved.profiles.profiles {
            if ActorKey::parse(id).map_err(|_| ())?.stable_id() != *id
                || profile.actor.stable_id() != *id
                || profile.validate().is_err()
            {
                return Err(());
            }
        }
        let resources = ResourceInstances::restore(saved.instances).map_err(|_| ())?;
        self.reset();
        self.resources = resources;
        self.quarantine = saved.quarantine;
        self.sequence = self.sequence.max(saved.sequence);
        self.completed = saved.completed;
        self.profiles = saved.profiles;
        self.simulation = simulation;
        self.quests.states = saved.quests;
        self.checkpoints = saved.checkpoints;
        self.legacy = saved.legacy;
        self.manual = saved.manual;
        self.deferred = saved.followups;
        Ok(())
    }
    pub(super) fn resume_followups(&mut self) {
        self.deferred.retain_mut(|s| {
            if self.waiting.len() >= MAX_QUEUE || !self.current.contains_key(&s.key.stable_id()) {
                return true;
            }
            let Some((_, hook)) = self
                .graphs
                .hooks()
                .iter()
                .find(|(owner, h)| self.graphs.package_enabled(owner) && h.id == s.hook)
            else {
                return true;
            };
            s.mode = hook.mode;
            s.once = hook.once_per_actor;
            self.waiting.push_back(Job::Hook {
                graph: hook.graph.clone(),
                subject: s.clone(),
            });
            false
        });
    }
}
