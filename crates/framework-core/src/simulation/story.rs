use super::*;
use crate::profiles::ActorProfile;
use framework_api::story::{Change, Condition, Scope};

// Stable per trait and placed reference; never consumes simulation randomness.
fn trait_score(t: &framework_api::story::Trait, key: &str, id: &str) -> u8 {
    if let Some((_, v)) = t
        .overrides
        .iter()
        .find(|(k, _)| ActorKey::parse(k).is_ok_and(|a| a.stable_id() == id))
    {
        return *v;
    }
    let hash = key
        .bytes()
        .chain(id.bytes())
        .fold(0u32, |h, c| h.wrapping_mul(31).wrapping_add(c.into()));
    let spread = i32::from(t.spread);
    let delta = (hash % (2 * spread as u32 + 1)) as i32 - spread;
    (i32::from(t.base) + delta).clamp(0, 100) as u8
}

#[derive(Default, Clone, Serialize, Deserialize)]
pub(super) struct Memory {
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pace: BTreeMap<String, (f64, u32)>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub periods: BTreeMap<String, u64>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub written: BTreeMap<String, f64>,
    #[serde(default)]
    pub pools: BTreeMap<String, (u32, String)>,
    pub values: BTreeMap<String, String>,
    pub completed: BTreeSet<String>,
    pub results: BTreeMap<String, String>,
    pub known: BTreeSet<String>,
    pub witnessed: BTreeSet<String>,
    pub guests: BTreeMap<String, String>,
}
impl Memory {
    fn intensity(&self, key: &str, r: &framework_api::story::Record, now: f64) -> Option<f64> {
        self.current(key, r, now)?;
        let age = (now - self.written.get(key)?).max(0.);
        Some(f64::from(r.intensity.unwrap_or(100)) * r.ttl_hours.map_or(1., |ttl| 1. - age / ttl))
    }
    pub fn current<'a>(
        &'a self,
        key: &str,
        r: &framework_api::story::Record,
        now: f64,
    ) -> Option<&'a str> {
        let value = self.values.get(key)?.as_str();
        if r.kind == "promise" && value != "pending" {
            return Some(value);
        }
        if let Some(ttl) = r.ttl_hours
            && now - *self.written.get(key)? >= ttl
        {
            return (r.kind == "promise").then_some("expired");
        }
        Some(value)
    }
    pub fn reset(&mut self, owner: &str) {
        let keep = |k: &String| k.split_once(':').is_none_or(|(p, _)| p != owner);
        self.values.retain(|k, _| keep(k));
        self.written.retain(|k, _| keep(k));
        self.periods.retain(|k, _| keep(k));
        self.pace.remove(owner);
        self.completed.retain(keep);
        self.results.retain(|k, _| keep(k));
        self.known.retain(keep);
        self.witnessed.retain(keep);
        self.guests.retain(|k, _| keep(k));
        self.pools.retain(|k, _| keep(k));
    }
}
// One bounded value per author key and scope, independent of the rotating timeline.
#[derive(Default, Clone, Serialize, Deserialize)]
pub(super) struct Journal {
    #[serde(skip)]
    pub now: f64,
    pub global: Memory,
    pub actors: BTreeMap<String, Memory>,
    pub pairs: BTreeMap<String, BTreeMap<String, Memory>>,
}
impl Journal {
    fn pacing<'a>(
        g: &'a GameGraphs,
        event: &str,
    ) -> Option<(&'a str, &'a framework_api::story::Pacing)> {
        if matches!(g.runtime.definitions.get(event),Some(Definition::ScriptedEvent(s)) if s.when=="player"||s.source_event.is_some())
        {
            return None;
        }
        let p = g.packages.get(event.split_once(':')?.0)?;
        Some((&p.id, p.story.pacing.as_ref()?))
    }
    pub fn paced(&self, g: &GameGraphs, id: &str, event: &str) -> bool {
        let Some((_, policy)) = Self::pacing(g, event) else {
            return false;
        };
        let mut today = 0u32;
        for (owner, (last, n)) in &self.global.pace {
            if !g.package_enabled(owner)
                || !g
                    .packages
                    .get(owner)
                    .is_some_and(|p| p.story.pacing.is_some())
            {
                continue;
            }
            if self.now - last < policy.min_hours
                || self
                    .actors
                    .get(id)
                    .and_then(|m| m.pace.get(owner))
                    .is_some_and(|(at, _)| self.now - at < policy.actor_hours)
            {
                return true;
            }
            if (last / 24.).floor() == (self.now / 24.).floor() {
                today = today.saturating_add(*n);
            }
        }
        policy.daily_limit.is_some_and(|max| today >= max)
    }
    pub fn generated(&mut self, g: &GameGraphs, id: &str, event: &str) {
        if let Some((owner, _)) = Self::pacing(g, event) {
            let entry = self.global.pace.entry(owner.into()).or_default();
            entry.1 = if (entry.0 / 24.).floor() == (self.now / 24.).floor() {
                entry.1.saturating_add(1)
            } else {
                1
            };
            entry.0 = self.now;
            self.actors
                .entry(id.into())
                .or_default()
                .pace
                .insert(owner.into(), (self.now, 1));
        }
        if let Some(schedule) = g.rule(event).and_then(|r| r.schedule.as_ref()) {
            let period = ((self.now - schedule.offset_hours) / schedule.every_hours).floor() as u64;
            self.actors
                .entry(id.into())
                .or_default()
                .periods
                .insert(event.into(), period);
        }
    }
    pub fn reset(&mut self, owner: &str) {
        self.global.reset(owner);
        for m in self
            .actors
            .values_mut()
            .chain(self.pairs.values_mut().flat_map(|p| p.values_mut()))
        {
            m.reset(owner);
        }
    }
    pub fn apply(&mut self, g: &GameGraphs, actor: &str, pair: Option<&str>, changes: &[Change]) {
        for c in changes {
            let m = match c.scope {
                Scope::Global => &mut self.global,
                Scope::Actor => self.actors.entry(actor.into()).or_default(),
                Scope::Pair => {
                    let Some(r) = pair else { continue };
                    self.pairs
                        .entry(actor.into())
                        .or_default()
                        .entry(r.into())
                        .or_default()
                }
            };
            m.values.insert(c.key.clone(), c.value.clone());
            if g.record(&c.key).is_some() {
                m.written.insert(c.key.clone(), self.now);
            }
        }
    }
    pub fn guest<'a>(&'a self, g: &GameGraphs, id: &str, event: &str) -> Option<&'a str> {
        let key = g.rule(event)?.from_event.as_ref()?;
        if !readable(g, event, key) {
            return None;
        }
        self.actors.get(id)?.guests.get(key).map(String::as_str)
    }
}
fn readable(g: &GameGraphs, event: &str, key: &str) -> bool {
    let Some((owner, _)) = key.split_once(':') else {
        return false;
    };
    let Some((current, _)) = event.split_once(':') else {
        return false;
    };
    current == owner
        || (g.package_enabled(owner)
            && g.packages
                .get(owner)
                .is_some_and(|m| m.story.exports.contains(key))
            && g.packages.get(current).is_some_and(|m| {
                m.story.optional.contains(owner) || m.dependencies.iter().any(|d| d.id == owner)
            }))
}
pub(super) struct Context<'a> {
    pub g: &'a GameGraphs,
    pub journal: &'a Journal,
    pub id: &'a str,
    pub actor: &'a Actor,
    pub profile: &'a ActorProfile,
    pub pair: Option<&'a str>,
}
impl Context<'_> {
    pub fn pool_factor(&self, event: &str) -> f64 {
        let Some((id, p)) = self.g.pool(event) else {
            return 1.;
        };
        if self
            .actor
            .cooldown
            .get(id)
            .is_some_and(|until| self.actor.time < *until)
            || self.check(event, &p.requires) != Some(true)
            || self
                .journal
                .actors
                .get(self.id)
                .and_then(|m| m.pools.get(id))
                .is_some_and(|(n, last)| {
                    p.limit.is_some_and(|max| *n >= max) || (p.avoid_repeat && last == event)
                })
        {
            return 0.;
        }
        p.factor
    }
    pub fn allows(&self, event: &str) -> bool {
        if self.journal.paced(self.g, self.id, event) {
            return false;
        }
        if let Some(s) = self.g.rule(event).and_then(|r| r.schedule.as_ref()) {
            let elapsed = self.journal.now - s.offset_hours;
            if elapsed < 0.
                || elapsed % s.every_hours >= s.window_hours
                || (!s.venues.is_empty() && s.venues.is_disjoint(&self.actor.locations))
                || self
                    .journal
                    .actors
                    .get(self.id)
                    .and_then(|m| m.periods.get(event))
                    .is_some_and(|&n| n == (elapsed / s.every_hours).floor() as u64)
            {
                return false;
            }
        }
        self.g.rule(event).is_none_or(|r| {
            r.requires
                .as_ref()
                .is_none_or(|c| self.check(event, c) == Some(true))
        })
    }
    // An unavailable dependency is unknown, including inside a negation.
    pub fn check(&self, event: &str, c: &Condition) -> Option<bool> {
        use Condition::*;
        let mem = self.journal.actors.get(self.id);
        let edge = self.pair.and_then(|k| self.actor.edges.get(k));
        let can = |k: &str| readable(self.g, event, k).then_some(());
        Some(match c {
            All(items) => {
                let mut missing = false;
                for item in items {
                    match self.check(event, item) {
                        Some(false) => return Some(false),
                        None => missing = true,
                        _ => {}
                    }
                }
                if missing {
                    return None;
                }
                true
            }
            Any(items) => {
                let mut missing = false;
                for item in items {
                    match self.check(event, item) {
                        Some(true) => return Some(true),
                        None => missing = true,
                        _ => {}
                    }
                }
                if missing {
                    return None;
                }
                false
            }
            Not(item) => !self.check(event, item)?,
            State(v) => {
                can(&v.key)?;
                let scope = match v.scope {
                    Scope::Global => Some(&self.journal.global),
                    Scope::Actor => mem,
                    Scope::Pair => self
                        .pair
                        .and_then(|k| self.journal.pairs.get(self.id)?.get(k)),
                };
                if let Some(r) = self.g.record(&v.key) {
                    scope.and_then(|m| m.current(&v.key, r, self.journal.now))
                        == Some(v.value.as_str())
                } else {
                    scope.and_then(|m| m.values.get(&v.key)) == Some(&v.value)
                }
            }
            Skill { name, min } => self.g.world.skill(name)? >= *min,
            Trait { key, min } => {
                can(key)?;
                let (owner, _) = key.split_once(':')?;
                trait_score(
                    self.g.packages.get(owner)?.story.traits.get(key)?,
                    key,
                    self.id,
                ) >= *min
            }
            Intensity { key, min } => {
                can(key)?;
                let r = self
                    .g
                    .record(key)
                    .filter(|r| matches!(r.kind.as_str(), "memory" | "mood"))?;
                mem.and_then(|m| m.intensity(key, r, self.journal.now))
                    .is_some_and(|v| v >= f64::from(*min))
            }
            Evidence { key, min } => {
                can(key)?;
                let r = self.g.record(key).filter(|r| r.kind == "evidence")?;
                r.confidence.unwrap_or(100) >= *min
                    && mem
                        .and_then(|m| m.current(key, r, self.journal.now))
                        .is_some_and(|v| r.labels.contains_key(v))
            }
            After { key, hours } => {
                can(key)?;
                self.g.record(key)?;
                mem.and_then(|m| m.written.get(key))
                    .is_some_and(|at| self.journal.now - at >= *hours)
            }
            Completed(k) => {
                can(k)?;
                self.actor.completed.contains(k) || mem.is_some_and(|m| m.completed.contains(k))
            }
            Known(k) => {
                can(k)?;
                mem.is_some_and(|m| m.known.contains(k))
            }
            Witnessed(k) => {
                can(k)?;
                mem.is_some_and(|m| m.witnessed.contains(k))
            }
            Result { event: k, value } => {
                can(k)?;
                mem.and_then(|m| m.results.get(k)) == Some(value)
            }
            LastDecision(v) => edge.and_then(|e| e.last_decision.as_ref()) == Some(v),
            Location(v) => self.actor.locations.contains(v),
            Interior(v) => self.g.world.interior? == *v,
            Combat(v) => self.g.world.combat? == *v,
            Weather(v) => self.g.world.weather? == v,
            Weekday(v) => self.g.world.weekday? == *v,
            Hours(range) => self.g.world.within(*range)?,
            Stage(v) => self.profile.stage >= *v,
            PairStage(v) => edge.is_some_and(|e| e.stage >= *v),
            Meetings(v) => {
                edge.and_then(|e| e.meetings.as_ref())
                    .map_or(0, |m| m.count)
                    >= *v
            }
            TrustBelow(v) => self.actor.trust < *v,
            Familiarity(v) => edge.is_some_and(|e| e.familiarity >= *v),
            Attraction(v) => edge.is_some_and(|e| e.attraction >= *v),
        })
    }
}

#[test]
fn pacing_uses_shared_opt_in_budget_and_resets_only_the_owner() {
    let (mut g, errors) = GameGraphs::scan(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/author/samples"),
    );
    assert!(errors.is_empty());
    let mut journal = Journal::default();
    for k in ["demo.hello", "demo.visit"] {
        g.packages.get_mut(k).unwrap().story.pacing = Some(framework_api::story::Pacing {
            actor_hours: 5.,
            min_hours: 1.,
            daily_limit: Some(2),
        });
    }
    journal.generated(&g, "a", "demo.hello:hello");
    assert!(journal.paced(&g, "b", "demo.visit:first"));
    journal.now = 2.;
    assert!(journal.paced(&g, "a", "demo.visit:first"));
    assert!(!journal.paced(&g, "b", "demo.visit:first"));
    journal.generated(&g, "b", "demo.visit:first");
    journal.now = 8.;
    assert!(journal.paced(&g, "c", "demo.hello:hello"));
    assert!(!journal.paced(&g, "c", "demo.investigate:track"));
    let mut restored: Journal =
        serde_json::from_str(&serde_json::to_string(&journal).unwrap()).unwrap();
    restored.now = 8.;
    assert!(restored.paced(&g, "c", "demo.hello:hello"));
    restored.reset("demo.visit");
    assert!(!restored.paced(&g, "c", "demo.hello:hello"));
    journal.now = 24.;
    assert!(!journal.paced(&g, "c", "demo.hello:hello"));
}
#[test]
fn promise_deadline_does_not_revoke_closed_outcomes() {
    let p = serde_json::from_value(serde_json::json!({"kind":"promise","ttlHours":10})).unwrap();
    let mut m = Memory::default();
    m.written.insert("p".into(), 2.);
    m.values.insert("p".into(), "pending".into());
    assert_eq!(m.current("p", &p, 11.), Some("pending"));
    assert_eq!(m.current("p", &p, 12.), Some("expired"));
    m.values.insert("p".into(), "kept".into());
    assert_eq!(m.current("p", &p, 22.), Some("kept"));
}
#[test]
fn stable_personality_and_linear_memory_decay() {
    let t = serde_json::from_value(
        serde_json::json!({"base":50,"spread":20,"overrides":{"Skyrim.esm:10":95}}),
    )
    .unwrap();
    assert_eq!(trait_score(&t, "demo:bold", "skyrim.esm:000010"), 95);
    let value = trait_score(&t, "demo:bold", "skyrim.esm:000011");
    assert!((30..=70).contains(&value));
    let mut m = Memory::default();
    m.written.insert("demo:hope".into(), 2.);
    m.values.insert("demo:hope".into(), "renewed".into());
    let mood =
        serde_json::from_value(serde_json::json!({"kind":"mood","intensity":80,"ttlHours":10}))
            .unwrap();
    let permanent = serde_json::from_value(serde_json::json!({"kind":"memory"})).unwrap();
    let mut restored: Memory = serde_json::from_str(&serde_json::to_string(&m).unwrap()).unwrap();
    assert_eq!(restored.intensity("demo:hope", &mood, 7.), Some(40.));
    assert_eq!(restored.intensity("demo:hope", &mood, 12.), None);
    assert_eq!(
        restored.intensity("demo:hope", &permanent, 500.),
        Some(100.)
    );
    restored.reset("demo");
    assert!(restored.written.is_empty() && restored.values.is_empty());
}
