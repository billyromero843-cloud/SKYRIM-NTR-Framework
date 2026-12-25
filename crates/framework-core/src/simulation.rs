//! Pure gameplay state. Only presentation and template verification require a host.
mod appointments;
mod events;
mod visitors;
pub(crate) use visitors::Visitor;
mod relationship;
mod story;
use crate::{
    content::NEEDS,
    game_graph::GameGraphs,
    profiles::{ActorKey, ProfileStore},
};
use framework_api::{TextRef, content::*, resource::FormTemplate};
use relationship::Actor;
pub use relationship::Strength;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use story::Context;

#[derive(Debug, Copy, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Options {
    pub strength: Strength,
    pub multiplier: f64,
    pub limit: usize,
    pub allow_healthy: bool,
    pub debug: bool,
    pub hints: bool,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            strength: Strength::Medium,
            multiplier: 1.,
            limit: 6,
            allow_healthy: true,
            debug: false,
            hints: true,
        }
    }
}
impl Options {
    pub fn valid(&self) -> bool {
        (0.25..=4.).contains(&self.multiplier) && (1..=64).contains(&self.limit)
    }
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Wardrobe {
    pub items: Option<Vec<FormTemplate>>,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Rival {
    #[serde(default)]
    last_cell: Option<u32>,
    // None means a legacy record. A stored default outfit must stay default.
    #[serde(default)]
    pub wardrobe: Option<Wardrobe>,
    #[serde(default)]
    busy_until: f64,
    #[serde(default)]
    area: BTreeSet<String>,
    pub template: String,
    pub base: FormTemplate,
    pub name: TextRef,
}

#[derive(Serialize, Deserialize, Default, Clone)]
pub struct Simulation {
    #[serde(default)]
    journal: story::Journal,
    #[serde(skip)]
    pub trace: Vec<(u32, String)>,
    #[serde(skip)]
    pub log_level: u8,
    #[serde(skip)]
    pub lost_trace: usize,
    actors: BTreeMap<String, Actor>,
    rivals: BTreeMap<String, Rival>,
    pending: BTreeMap<u64, events::Event>,
    history: VecDeque<events::Summary>,
    counter: u64,
    seed: u64,
    clock: f64,
    next_prompt: f64,
    cursor: usize,
    rotate_at: f64,
    #[serde(skip)]
    pub nearby: BTreeMap<String, u32>,
    #[serde(skip)]
    pub vicinity: BTreeSet<String>,
    #[serde(default)]
    backlog: f64,
    #[serde(skip)]
    pub diagnostics: BTreeMap<String, String>,
    #[serde(skip)]
    active: Vec<String>,
    #[serde(skip)]
    last_limit: usize,
}

fn roll(seed: &mut u64) -> f64 {
    *seed = seed
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407);
    (*seed >> 11) as f64 / 9007199254740992.
}
fn pick<T>(seed: &mut u64, values: Vec<(T, f64)>) -> Option<T> {
    let total: f64 = values.iter().map(|v| v.1).sum();
    let mut point = roll(seed) * total;
    for (v, w) in values {
        point -= w;
        if point < 0. {
            return Some(v);
        }
    }
    None
}
fn eligible(g: &GameGraphs, id: &str, a: &Actor, key: &str) -> bool {
    matches!(g.runtime.definitions.get(key),Some(Definition::Eligibility(e)) if g.graph_enabled(key)&&a.matches(id,e))
}
fn available(g: &GameGraphs, id: &str, a: &Actor, d: &Definition) -> bool {
    let rule = match d {
        Definition::EventPrototype(p) => &p.eligibility,
        Definition::ScriptedEvent(s) => &s.eligibility,
        _ => return false,
    };
    g.graph_enabled(d.id()) && eligible(g, id, a, rule)
}
fn selected<'a>(g: &'a GameGraphs, id: &str, a: &Actor) -> Vec<&'a Definition> {
    let mut winners = BTreeMap::new();
    for d in g
        .runtime
        .definitions
        .values()
        .filter(|d| available(g, id, a, d))
    {
        let (target, priority) = match d {
            Definition::EventPrototype(p) => (p.replaces.as_deref(), p.priority),
            Definition::ScriptedEvent(s) => (s.replaces.as_deref(), s.priority),
            _ => continue,
        };
        if let Some(key) = target {
            if !g
                .runtime
                .definitions
                .get(key)
                .is_some_and(|base| available(g, id, a, base))
            {
                continue;
            }
        }
        let rank = (target.is_some(), priority);
        let entry = winners.entry(target.unwrap_or(d.id())).or_insert((rank, d));
        if rank > entry.0 {
            *entry = (rank, d)
        }
    }
    winners.into_values().map(|(_, d)| d).collect()
}

impl Simulation {
    pub(crate) fn clear_events(&mut self) {
        for e in self.pending.values().filter(|e| e.scheduled) {
            if let Some(r) = e.rival.as_ref().and_then(|id| self.rivals.get_mut(id)) {
                if r.busy_until == e.occurred + e.duration {
                    r.busy_until = 0.;
                }
            }
        }
        self.pending.clear();
        self.history.clear();
        self.diagnostics.clear();
        self.next_prompt = self.clock;
        for a in self.actors.values_mut() {
            a.next = a.time + 1.;
        }
    }
    pub(crate) fn rearm(&mut self, pack: &str) {
        let owned = |id: &str| id.split_once(':').is_some_and(|(owner, _)| owner == pack);
        for (id, a) in &mut self.actors {
            a.replay
                .extend(a.completed.iter().filter(|id| owned(id)).cloned());
            a.cooldown.retain(|id, _| !owned(id));
            if let Some(m) = self.journal.actors.get_mut(id) {
                m.pools.retain(|k, _| !owned(k));
                m.periods.retain(|k, _| !owned(k));
            }
            if a.replay.iter().any(|id| owned(id)) {
                a.next = a.time;
            }
        }
    }
    pub fn new_session() -> Self {
        use std::hash::{BuildHasher, Hasher};
        let seed = std::collections::hash_map::RandomState::new()
            .build_hasher()
            .finish();
        Self {
            seed,
            ..Default::default()
        }
    }
    pub fn backlog(&self) -> f64 {
        self.backlog
    }
    pub(crate) fn audit(&self) -> String {
        format!(
            "clock={:.3} events={} pending={} scheduled={} history={} actors={} guests={} memories={} pairs={}",
            self.clock,
            self.counter,
            self.pending.len(),
            self.pending.values().filter(|e| e.scheduled).count(),
            self.history.len(),
            self.actors.len(),
            self.rivals.len(),
            self.journal.actors.len(),
            self.journal.pairs.values().map(|p| p.len()).sum::<usize>()
        )
    }
    pub fn stats(&self) -> String {
        format!(
            "clock={:.2} registered={} active={} nearby={} pending={} backlog={:.2}",
            self.clock,
            self.actors.len(),
            self.active.len(),
            self.nearby.len(),
            self.pending.len(),
            self.backlog
        )
    }
    pub fn relationship(&self, id: &str) -> Option<String> {
        let a = self.actors.get(id)?;
        Some(format!(
            "actor={id} trust={:.1} satisfaction={:.1} rank={} meetings={} conflicts={} primary={:?} needs={:?}",
            a.trust, a.satisfaction, a.disposition, a.meetings, a.conflicts, a.primary, a.needs
        ))
    }
    pub fn registered(&self) -> impl Iterator<Item = &String> {
        self.actors.keys()
    }
    pub fn sample(&mut self, id: &str, spouse: bool, rank: i8, close: bool) -> bool {
        let Some(a) = self.actors.get_mut(id) else {
            return false;
        };
        a.last_seen = self.clock;
        a.disposition = rank.clamp(-4, 4);
        if close {
            self.vicinity.insert(id.into());
        }
        let married = spouse && !a.married;
        a.married = spouse;
        married
    }
    pub fn hints(&self) -> impl Iterator<Item = (&str, &str, u64)> {
        self.actors.iter().filter_map(|(id, a)| {
            if a.suspended || !self.nearby.contains_key(id) {
                return None;
            }
            let need = a
                .needs
                .iter()
                .filter(|(_, v)| **v >= 60.)
                .max_by(|a, b| a.1.total_cmp(b.1))
                .map_or("steady", |(k, _)| k.as_str());
            Some((id.as_str(), need, a.confirmed))
        })
    }
    pub fn invalidate(&mut self) {
        self.last_limit = 0;
    }
    pub fn suspend(&mut self, id: &str) {
        if let Some(a) = self.actors.get_mut(id) {
            if !a.suspended {
                a.suspended = true;
                self.invalidate();
            }
        }
    }
    pub fn unregister(&mut self, id: &str) {
        if let Some(a) = self.actors.get_mut(id) {
            a.tags.remove("manual_registration");
            self.invalidate();
        }
    }
    pub fn observe(
        &mut self,
        g: &GameGraphs,
        key: &str,
        female: bool,
        tags: BTreeSet<String>,
        locations: BTreeSet<String>,
        reference: Option<u32>,
    ) -> bool {
        let mut fresh = Actor::default();
        let a = self.actors.get_mut(key).unwrap_or(&mut fresh);
        if !a.needs.is_empty()
            && !a.suspended
            && a.tags == tags
            && a.female == female
            && self.last_limit != 0
        {
            if !a.away || reference.is_none() {
                a.locations = locations;
            }
            if let Some(r) = reference {
                self.nearby.insert(key.into(), r);
            }
            return true;
        }
        if !a.needs.is_empty() {
            self.last_limit = 0;
        }
        a.suspended = false;
        a.tags = tags;
        a.female = female;
        if !a.away || reference.is_none() {
            a.locations = locations;
        }
        let defs = selected(g, key, a);
        if defs.is_empty() {
            return false;
        }
        if a.personality.is_none() {
            a.personality = defs.iter().find_map(|d| {
                let Definition::EventPrototype(p) = d else {
                    return None;
                };
                match g.runtime.definitions.get(p.initial_personality.as_ref()?)? {
                    Definition::Personality(p) => {
                        let mut p = p.clone();
                        if p.id
                            .split_once(':')
                            .and_then(|(k, _)| g.packages.get(k))
                            .is_some_and(|m| m.story.varied_personalities.contains(&p.id))
                        {
                            let v = key
                                .bytes()
                                .fold(self.seed, |h, b| h.wrapping_mul(31).wrapping_add(b as u64));
                            p.initiative = 35 + (v % 51) as u8;
                            p.caution = 25 + ((v >> 8) % 51) as u8;
                            p.growth.insert(
                                "companionship".into(),
                                1. + ((v >> 16) % 51) as f64 / 100.,
                            );
                        }
                        Some(p)
                    }
                    _ => None,
                }
            });
        }
        if let Some(r) = reference {
            self.nearby.insert(key.into(), r);
        }
        if !self.actors.contains_key(key) {
            self.last_limit = 0;
            self.actors.insert(
                key.into(),
                Actor {
                    tags: fresh.tags,
                    female,
                    locations: fresh.locations,
                    personality: fresh.personality,
                    ..Actor::new()
                },
            );
        }
        true
    }
    pub fn valid(&self, profiles: &ProfileStore) -> bool {
        self.backlog.is_finite()
            && self.backlog >= 0.
            && self.counter < u64::MAX
            && self.clock >= 0.
            && self.next_prompt >= 0.
            && self.actors.iter().all(|(k, a)| {
                profiles.profiles.contains_key(k)
                    && a.valid()
                    && a.edges.iter().all(|(r, e)| {
                        self.rivals.contains_key(r)
                            && e.meetings.as_ref().is_none_or(|m| m.valid(self.clock))
                    })
            })
            && self.rivals.values().all(|r| {
                r.wardrobe
                    .as_ref()
                    .is_none_or(|w| crate::resources::valid_outfit(w.items.as_deref()))
            })
            && self
                .pending
                .iter()
                .all(|(id, e)| *id <= self.counter && e.valid(self))
            && self.history.len() <= 128
    }
    pub fn advance(
        &mut self,
        g: &GameGraphs,
        profiles: &ProfileStore,
        hours: f64,
        options: Options,
        alive: impl Fn(&ActorKey) -> (u32, u32),
        verify: impl Fn(&RivalTemplate, &FormTemplate) -> bool,
    ) {
        if self.actors.is_empty() || !hours.is_finite() || hours < 0. || !options.valid() {
            return;
        }
        let total = self.backlog + hours / options.multiplier;
        if !total.is_finite() {
            return;
        }
        self.backlog = total;
        macro_rules! record{
            ($level:literal,$($arg:tt)*)=>{
                if self.log_level>=$level {
                    if self.trace.len()<256{
                        self.trace.push(($level,format!("clock={:.2} {}",self.clock,format_args!($($arg)*))));
                    }else{self.lost_trace+=1;}
                }
            }
        }
        let mut lives = BTreeMap::new();
        let mut bases = BTreeMap::new();
        let mut blocked = BTreeSet::new();
        let mut sources: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for e in self.pending.values() {
            if e.blocking(g, self, profiles, options) {
                blocked.insert(e.actor.clone());
            } else if e.compatible(g) {
                // Disabled packages can return; incompatible versions must not block a new event.
                sources
                    .entry(e.actor.clone())
                    .or_default()
                    .insert(e.source.clone());
            }
        }
        // Keep large calendar jumps bounded per frame. Rotate before allocating the next hour.
        for _ in 0..96 {
            let dt = self.backlog.min(1.).min(if self.rotate_at > self.clock {
                self.rotate_at - self.clock
            } else {
                1.
            });
            self.backlog = (self.backlog - dt).max(0.);
            if self.last_limit != options.limit || self.clock >= self.rotate_at {
                let mut keys: Vec<_> = self
                    .actors
                    .iter()
                    .filter(|(id, a)| {
                        !a.suspended
                            && g.runtime
                                .definitions
                                .values()
                                .any(|d| available(g, id, a, d))
                    })
                    .map(|(k, _)| k.clone())
                    .collect();
                if !keys.is_empty() {
                    let count = options.limit.min(keys.len());
                    if self.clock >= self.rotate_at && self.rotate_at > 0. {
                        self.cursor = self.cursor.wrapping_add(count) % keys.len();
                    }
                    let offset = self.cursor % keys.len();
                    keys.rotate_left(offset);
                    keys.truncate(count);
                }
                self.active = keys;
                self.last_limit = options.limit;
                if self.clock >= self.rotate_at {
                    self.rotate_at = self.clock + 12.;
                }
            }
            self.clock += dt;
            self.journal.now = self.clock;
            self.resolve_appointments(g, profiles, options, &alive);
            for id in &self.active {
                let Some(profile) = profiles.profiles.get(id) else {
                    continue;
                };
                let Some(a) = self.actors.get_mut(id) else {
                    continue;
                };
                let near = self.nearby.contains_key(id) && (!a.away || self.backlog == 0.);
                let close = near || (self.vicinity.contains(id) && (!a.away || self.backlog == 0.));
                if !close && self.clock - a.last_seen > 72. && !self.nearby.contains_key(id) {
                    a.locations.clear();
                }
                if !close && !blocked.contains(id) && (!a.away || a.time + dt >= a.next) {
                    let (mask, _) = *lives
                        .entry(id.clone())
                        .or_insert_with(|| alive(&profile.actor));
                    if mask == 0 {
                        if !a.away || dt >= 1. {
                            record!(4, "actor={id} unavailable");
                        }
                        continue;
                    }
                    if mask & 2 != 0 && !self.nearby.contains_key(id) {
                        a.locations = crate::content::LOCATIONS
                            .iter()
                            .enumerate()
                            .filter(|(i, _)| mask & (4 << i) != 0)
                            .map(|(_, s)| s.to_string())
                            .collect();
                        a.last_seen = self.clock;
                    }
                }
                // On return the elapsed interval still belongs to the previous absence.
                let returning = close && a.away;
                a.advance(dt, close && !returning);
                let elapsed_absence = a.absent;
                if returning {
                    a.return_ready.clear();
                    if elapsed_absence >= 1. {
                        a.return_ready.extend(a.completed.iter().filter(|key|
                            g.repeats(key)&&g.graph_enabled(key)&&matches!(g.runtime.definitions.get(*key),
                                Some(Definition::ScriptedEvent(s)) if s.source_event.is_none()&&s.when=="subject_nearby")).cloned());
                    }
                    a.away = false;
                    a.absent = 0.;
                    a.next = a.time;
                }
                if !close {
                    a.return_ready.clear();
                }
                if self.counter == u64::MAX
                    || (a.time < a.next && (!near || a.return_ready.is_empty()))
                    || blocked.contains(id)
                {
                    continue;
                }
                a.next = a.time + 1.;
                let protected = (!options.allow_healthy && a.healthy(profile))
                    || profile.mode == crate::profiles::RelationshipMode::Broken;
                let defs = selected(g, id, a);
                let mut candidates = Vec::new();
                for d in &defs {
                    if sources.get(id).is_some_and(|s| s.contains(d.id())) {
                        continue;
                    }
                    let recalled = self.journal.guest(g, id, d.id());
                    let ctx = Context {
                        g,
                        journal: &self.journal,
                        id,
                        actor: a,
                        profile,
                        pair: recalled.or(a.primary.as_deref()),
                    };
                    if !ctx.allows(d.id())
                        || (g.rule(d.id()).is_some_and(|r| r.from_event.is_some())
                            && recalled.is_none())
                    {
                        continue;
                    }
                    match d {
                        Definition::ScriptedEvent(s)
                            if s.source_event.is_none()
                                && s.when == "subject_nearby"
                                && (if a.completed.contains(&s.id) {
                                    a.replay.contains(&s.id)
                                        || (g.repeats(&s.id) && a.return_ready.contains(&s.id))
                                } else {
                                    a.replay.contains(&s.id)
                                        || s.max_stage.is_none_or(|v| profile.stage <= v)
                                })
                                && near
                                && !(s.category == Category::Breach && protected)
                                && s.requires_experience
                                    .iter()
                                    .all(|r| a.experience.contains(r)) =>
                        {
                            blocked.insert(id.clone());
                            a.return_ready.remove(&s.id);
                            self.counter += 1;
                            record!(2, "event={} actor={id} script={}", self.counter, s.id);
                            self.journal.generated(g, id, &s.id);
                            self.pending.insert(
                                self.counter,
                                events::Event::standalone(g, id, s, self.clock),
                            );
                            break;
                        }
                        Definition::EventPrototype(p) => {
                            let c = &p.conditions;
                            if (p.category == Category::Breach && protected)
                                || (p.importance == Importance::Milestone
                                    && !a.edges.values().any(|e| {
                                        e.experienced && !e.removed && e.retry_at <= a.time
                                    }))
                                || elapsed_absence < c.absence_hours
                                || c.min_stage.is_some_and(|s| profile.stage < s)
                                || c.last_known_location
                                    .as_ref()
                                    .is_some_and(|l| !a.locations.contains(l))
                                || a.cooldown.get(&p.id).is_some_and(|until| a.time < *until)
                            {
                                continue;
                            }
                            let need = c.need.as_ref().map_or(0., |n| a.needs[&n.id]);
                            if c.need.as_ref().is_some_and(|n| need < n.min as f64) {
                                continue;
                            }
                            let factor = g
                                .rule(&p.id)
                                .and_then(|r| {
                                    r.weights
                                        .iter()
                                        .find(|w| ctx.check(&p.id, &w.requires) == Some(true))
                                })
                                .map_or(1., |w| w.factor);
                            let factor = factor * ctx.pool_factor(&p.id);
                            if factor > 0. {
                                candidates.push((p, p.weight as f64 * (1. + need / 100.) * factor));
                            }
                        }
                        _ => {}
                    }
                }
                if blocked.contains(id) {
                    continue;
                }
                let Some(p) = pick(&mut self.seed, candidates) else {
                    record!(
                        3,
                        "actor={id} no_event absent={elapsed_absence:.1} protected={protected} locations={:?} needs={:?}",
                        a.locations,
                        a.needs
                    );
                    if options.debug {
                        self.diagnostics.insert(
                            id.clone(),
                            format!(
                                "absence={:.1} needs={:?} protected={protected}: no eligible event",
                                a.absent, a.needs
                            ),
                        );
                    }
                    continue;
                };
                let mut templates = Vec::new();
                let owner = p.id.split_once(':').map_or("", |(owner, _)| owner);
                for d in g.runtime.definitions.values() {
                    let Definition::RivalTemplate(t) = d else {
                        continue;
                    };
                    if !g.graph_enabled(&t.id)
                        || !t.id.split_once(':').is_some_and(|(pack, _)| {
                            pack == owner
                                || g.packages.get(owner).is_some_and(|m| {
                                    m.dependencies.iter().any(|dep| dep.id == pack)
                                })
                        })
                        || p.rival.as_ref().is_some_and(|r| r.template != t.id)
                        || (p.rival.is_none()
                            && self.journal.guest(g, id, &p.id).is_none()
                            && !t.locations.is_empty()
                            && !t.locations.iter().any(|l| a.locations.contains(l)))
                    {
                        continue;
                    }
                    let key = if t.shareable {
                        t.id.clone()
                    } else {
                        format!("{}@{id}", t.id)
                    };
                    let edge = a.edges.get(&key);
                    if self.journal.guest(g, id, &p.id).is_some_and(|r| r != key) {
                        continue;
                    }
                    if edge.is_some_and(|e| e.removed || e.retry_at > a.time)
                        || p.importance == Importance::Milestone
                            && !edge.is_some_and(|e| e.experienced)
                    {
                        continue;
                    }
                    let mut verified = |b: &FormTemplate| {
                        *bases
                            .entry((&t.id, b.plugin.clone(), b.form_id))
                            .or_insert_with(|| verify(t, b))
                    };
                    let base = if let Some(r) = self.rivals.get(&key) {
                        if r.busy_until
                            + if r.area.is_disjoint(&a.locations) {
                                2.
                            } else {
                                0.
                            }
                            > self.clock
                            && r.busy_until > 0.
                        {
                            continue;
                        }
                        t.actor_bases.iter().find(|b| **b == r.base && verified(b))
                    } else {
                        t.actor_bases.iter().find(|b| verified(b))
                    };
                    let Some(base) = base else { continue };
                    let rank = if a.primary.as_ref() == Some(&key) {
                        3
                    } else if edge.is_some() {
                        2
                    } else {
                        0
                    };
                    templates.push((
                        (key, t, rank, base),
                        (1. + rank as f64)
                            * (1. + t.initiative as f64 * a.needs["companionship"] / 10000.),
                    ));
                }
                let Some((key, t, _, base)) = pick(&mut self.seed, templates) else {
                    record!(
                        3,
                        "actor={id} source={} no_eligible_rival locations={:?}",
                        p.id,
                        a.locations
                    );
                    if p.rival.as_ref().and_then(|r| r.on_unavailable.as_deref()) == Some("skip") {
                        a.cooldown.insert(p.id.clone(), a.time + p.cooldown_hours);
                    }
                    continue;
                };
                let own = a.personality.as_ref().map_or(50., |p| p.initiative as f64);
                let other = options.strength.initiative(t.initiative);
                let from_rival = match p.initiator.as_str() {
                    "subject" => false,
                    "rival" => true,
                    _ if own + other == 0. => continue,
                    _ => roll(&mut self.seed) * (own + other) < other,
                };
                self.rivals.entry(key.clone()).or_insert_with(|| Rival {
                    last_cell: None,
                    wardrobe: None,
                    busy_until: 0.,
                    area: Default::default(),
                    template: t.id.clone(),
                    base: base.clone(),
                    name: t.name.clone(),
                });
                let edge = a.edges.entry(key.clone()).or_default();
                let need = p
                    .conditions
                    .need
                    .as_ref()
                    .map_or(a.needs[NEEDS[0]], |n| a.needs[&n.id]);
                use crate::profiles::RelationshipMode::*;
                let bias = match profile.mode {
                    Open | Share => 10.,
                    Forgive => -8.,
                    _ => 0.,
                };
                let chance = (options
                    .strength
                    .acceptance(need, edge.attraction, profile.loyalty)
                    + bias)
                    .clamp(1., 98.);
                let draw = (p.category == Category::Breach).then(|| roll(&mut self.seed) * 100.);
                record!(
                    3,
                    "actor={id} source={} rival={key} initiator={} need={need:.1} loyalty={:.1} attraction={:.1} chance={chance:.2} roll={draw:?}",
                    p.id,
                    if from_rival { "rival" } else { "subject" },
                    profile.loyalty,
                    edge.attraction
                );
                if draw.is_some_and(|v| v >= chance) {
                    if options.debug {
                        self.diagnostics.insert(
                            id.clone(),
                            format!("{}: rejected, need={need:.1}, chance={chance:.1}%", p.id),
                        );
                    }
                    edge.failures = edge.failures.saturating_add(1);
                    edge.retry_at = a.time + 12. * edge.failures.min(10) as f64;
                    record!(
                        3,
                        "actor={id} rival={key} rejected failures={} retry_at={:.2}",
                        edge.failures,
                        edge.retry_at
                    );
                    a.cooldown.insert(p.id.clone(), a.time + p.cooldown_hours);
                    continue;
                }
                let Some(Definition::TextPool(pool)) =
                    g.runtime.definitions.get(&p.presentation.text_pool)
                else {
                    continue;
                };
                let Some(item) = pick(
                    &mut self.seed,
                    pool.entries.iter().map(|e| (e, e.weight as f64)).collect(),
                ) else {
                    continue;
                };
                let meeting = g.rule(&p.id).and_then(|r| r.meeting.as_ref());
                let planned = meeting.is_some();
                let duration = meeting.map_or(Self::MEETING_HOURS, |m| m.duration_hours);
                let destination = if planned {
                    lives
                        .entry(id.clone())
                        .or_insert_with(|| alive(&profile.actor))
                        .1
                } else {
                    0
                };
                let crossing = self.rivals[&key]
                    .last_cell
                    .is_some_and(|c| c != destination && c != 0);
                let due = self.clock
                    + meeting.map_or(0., |m| {
                        m.appointment_hours[usize::from(!from_rival)]
                            + if crossing { m.cross_cell_hours } else { 0. }
                    });
                if let Some(r) = self.rivals.get_mut(&key) {
                    r.wardrobe.get_or_insert_with(|| Wardrobe {
                        items: t.outfit.clone(),
                    });
                    r.busy_until = due + duration;
                    r.area.clone_from(&a.locations);
                }
                if !planned {
                    a.record_meeting(&key, p, from_rival, due);
                    self.journal
                        .actors
                        .entry(id.clone())
                        .or_default()
                        .guests
                        .insert(p.id.clone(), key.clone());
                }
                a.cooldown.insert(p.id.clone(), a.time + p.cooldown_hours);
                self.counter += 1;
                record!(
                    2,
                    "event={} actor={id} scheduled={planned} due={due:.2} cell={destination:08X} source={}",
                    self.counter,
                    p.id
                );
                record!(
                    3,
                    "event={} source={} clue={} rival={key} familiarity={:.1} attraction={:.1} trust={:.1} needs={:?}",
                    self.counter,
                    p.id,
                    item.id,
                    a.edges[&key].familiarity,
                    a.edges[&key].attraction,
                    a.trust,
                    a.needs
                );
                let mut event = events::Event::meeting(g, id, key, p, item, from_rival, due);
                if let Some((pool, config)) = g.pool(&p.id) {
                    let entry = self
                        .journal
                        .actors
                        .entry(id.clone())
                        .or_default()
                        .pools
                        .entry(pool.clone())
                        .or_default();
                    entry.0 = entry.0.saturating_add(1);
                    entry.1.clone_from(&p.id);
                    a.cooldown
                        .insert(pool.clone(), a.time + config.cooldown_hours);
                }
                event.scheduled = planned;
                event.duration = duration;
                event.destination = (destination != 0).then_some(destination);
                event.venue = Some(a.locations.clone());
                record!(
                    3,
                    "event={} venue={:?} until={:.2}",
                    self.counter,
                    a.locations,
                    due + duration
                );
                for def in defs {
                    if let Definition::ScriptedEvent(s) = def {
                        if s.source_event.as_ref() == Some(&p.id)
                            && (Context {
                                g,
                                journal: &self.journal,
                                id,
                                actor: a,
                                profile,
                                pair: event.rival.as_deref(),
                            })
                            .allows(&s.id)
                            && (!a.completed.contains(&s.id)
                                || a.replay.contains(&s.id)
                                || g.repeats(&s.id))
                        {
                            event.follow(g, s);
                        }
                    }
                }
                blocked.insert(id.clone());
                self.journal.generated(g, id, &p.id);
                self.pending.insert(self.counter, event);
                if options.debug {
                    self.diagnostics.insert(
                        id.clone(),
                        format!(
                            "{}: need={need:.1}, acceptance={chance:.1}, clue={}",
                            p.id, item.id
                        ),
                    );
                }
            }
            if self.backlog == 0. {
                break;
            }
        }
    }
}
