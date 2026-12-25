use super::*;

impl Actor {
    pub(super) fn record_meeting(&mut self, key: &str, p: &Prototype, from_rival: bool, at: f64) {
        let Some(edge) = self.edges.get_mut(key) else {
            return;
        };
        edge.familiarity =
            (edge.familiarity + p.on_occurrence.familiarity_delta as f64).clamp(0., 100.);
        edge.attraction = (edge.attraction + if from_rival { 5. } else { 8. }).min(100.);
        for (name, amount) in [
            ("novelty", 15.),
            ("recognition", 8.),
            ("companionship", 10.),
        ] {
            if let Some(n) = self.needs.get_mut(name) {
                *n = (*n - amount).max(0.);
            }
        }
        edge.failures = 0;
        edge.retry_at =
            self.time + 6. + f64::from(self.personality.as_ref().map_or(50, |p| p.caution)) * 0.12;
        if p.category == Category::Breach {
            edge.stage = edge.stage.saturating_add(1).min(6);
            edge.experienced = false;
            self.conflicts = self.conflicts.saturating_add(1);
            self.trust = (self.trust - 5.).max(0.);
            self.satisfaction = (self.satisfaction - 5.).max(0.);
        }
        if self.primary.is_none() || p.category == Category::Breach {
            self.primary = Some(key.into());
        }
        self.meetings = self.meetings.saturating_add(1);
        edge.meetings.get_or_insert_default().record(at);
    }
}

impl Simulation {
    pub(crate) fn has_destination(&self, id: u64) -> bool {
        self.pending
            .get(&id)
            .is_some_and(|e| e.destination.is_some())
    }
    pub(crate) fn remap_destinations(&mut self, resolve: &impl Fn(u32) -> Option<u32>) {
        for cell in self
            .pending
            .values_mut()
            .filter_map(|e| e.destination.as_mut())
            .chain(
                self.rivals
                    .values_mut()
                    .filter_map(|r| r.last_cell.as_mut()),
            )
        {
            // Zero is a failed remap; never broaden it into a legacy wildcard.
            *cell = resolve(*cell).unwrap_or_default();
        }
    }
    pub(crate) fn at_destination(&self, id: u64, cell: u32) -> bool {
        self.pending
            .get(&id)
            .is_some_and(|e| e.destination.is_none_or(|d| d == cell && d != 0))
    }
    pub(crate) fn itinerary(&self, g: &GameGraphs) -> Vec<String> {
        self.pending
            .iter()
            .filter(|(_, e)| e.scheduled && e.enabled(g))
            .take(16)
            .map(|(id, e)| {
                format!(
                    "#{id} · {} · {} · {:08X} → {:08X} · +{:.1}h",
                    e.actor,
                    e.rival.as_deref().unwrap_or("?"),
                    e.rival
                        .as_ref()
                        .and_then(|k| self.rivals.get(k))
                        .and_then(|r| r.last_cell)
                        .unwrap_or_default(),
                    e.destination.unwrap_or_default(),
                    (e.occurred - self.clock).max(0.)
                )
            })
            .collect()
    }
    pub(super) fn resolve_appointments(
        &mut self,
        g: &GameGraphs,
        profiles: &ProfileStore,
        options: Options,
        sample: &impl Fn(&ActorKey) -> (u32, u32),
    ) {
        let due: Vec<_> = self
            .pending
            .iter()
            .filter(|(_, e)| e.scheduled && e.occurred <= self.clock && e.enabled(g))
            .map(|(&id, _)| id)
            .collect();
        for id in due {
            let e = &self.pending[&id];
            let Some(key) = e.rival.as_ref() else {
                continue;
            };
            let Some(Definition::EventPrototype(p)) = g.runtime.definitions.get(&e.source) else {
                continue;
            };
            let Some(profile) = profiles.profiles.get(&e.actor) else {
                continue;
            };
            let Some(a) = self.actors.get(&e.actor) else {
                continue;
            };
            let (mask, cell) = sample(&profile.actor);
            let valid = mask != 0
                && self.at_destination(id, cell)
                && !a.suspended
                && e.blocking(g, self, profiles, options)
                && a.edges.get(key).is_some_and(|edge| !edge.removed)
                && (p.category != Category::Breach
                    || (profile.mode != crate::profiles::RelationshipMode::Broken
                        && (options.allow_healthy || !a.healthy(profile))));
            if self.log_level >= 2 && self.trace.len() < 256 {
                self.trace.push((
                    2,
                    format!(
                        "appointment event={id} actor={} cell={cell:08X} due={:.2} met={valid}",
                        e.actor, e.occurred
                    ),
                ));
            }
            if !valid {
                if let Some(r) = self.rivals.get_mut(key)
                    && r.busy_until == e.occurred + e.duration
                {
                    r.busy_until = 0.;
                }
                self.interrupt(id, g, "actorUnavailable");
                self.pending.remove(&id);
                continue;
            }
            if let Some(a) = self.actors.get_mut(&e.actor) {
                a.record_meeting(key, p, e.from_rival, e.occurred);
            }
            if let Some(r) = self.rivals.get_mut(key) {
                r.last_cell = e.destination;
            }
            self.journal
                .actors
                .entry(e.actor.clone())
                .or_default()
                .guests
                .insert(e.source.clone(), key.clone());
            self.pending.get_mut(&id).unwrap().scheduled = false;
        }
    }
}
