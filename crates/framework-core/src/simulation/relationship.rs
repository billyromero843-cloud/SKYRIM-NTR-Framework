use crate::{content::NEEDS, profiles::ActorProfile};
use framework_api::content::{Eligibility, Personality};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Strength {
    Weak,
    #[default]
    Medium,
    Strong,
}

impl Strength {
    fn factors(self) -> [f64; 5] {
        match self {
            Self::Weak => [0.75, 0.7, 1.6, 1.2, 1.5],
            Self::Medium => [1.; 5],
            Self::Strong => [1.25, 1.4, 0.4, 0.75, 0.5],
        }
    }
    pub fn acceptance(self, need: f64, attraction: f64, loyalty: f64) -> f64 {
        let [progress, _, _, protection, _] = self.factors();
        ((need + attraction) * 0.5 * progress - 0.4 * loyalty * protection).clamp(1., 98.)
    }
    pub fn initiative(self, value: u8) -> f64 {
        value as f64 * self.factors()[1]
    }
    pub fn intervention(self, base: u8, familiarity: f64) -> f64 {
        (base as f64 * self.factors()[2] - 0.25 * familiarity).clamp(0., 100.)
    }
    pub fn recovery(self, base: u8, conflicts: u32) -> f64 {
        base as f64 * self.factors()[4] / (1. + 0.25 * conflicts as f64)
    }
}

#[derive(Default, Clone, Serialize, Deserialize)]
pub struct Meetings {
    pub count: u64,
    pub first: f64,
    pub last: f64,
    pub confirmed: u64,
    pub last_confirmed: Option<f64>,
    pub partial: bool,
}
impl Meetings {
    pub fn record(&mut self, at: f64) {
        self.first = if self.count == 0 {
            at
        } else {
            self.first.min(at)
        };
        self.last = self.last.max(at);
        self.count = self.count.saturating_add(1);
    }
    pub fn confirm(&mut self, at: f64) {
        self.confirmed = self.confirmed.saturating_add(1);
        self.last_confirmed = Some(self.last_confirmed.map_or(at, |prev| prev.max(at)));
    }
    pub fn valid(&self, clock: f64) -> bool {
        self.confirmed <= self.count
            && self.first >= 0.
            && self.first <= self.last
            && self.last <= clock
            && (self.confirmed == 0) == self.last_confirmed.is_none()
            && self
                .last_confirmed
                .is_none_or(|t| (self.first..=self.last).contains(&t))
    }
}

#[derive(Default, Clone, Serialize, Deserialize)]
pub struct Edge {
    #[serde(default)]
    pub decision_source: Option<String>,
    #[serde(default)]
    pub last_decision: Option<String>,
    #[serde(default)]
    pub meetings: Option<Meetings>,
    pub familiarity: f64,
    pub attraction: f64,
    pub stage: u8,
    pub failures: u32,
    #[serde(default)]
    pub retry_at: f64,
    pub removed: bool,
    pub experienced: bool,
}

#[derive(Default, Clone, Serialize, Deserialize)]
pub struct Actor {
    #[serde(default)]
    pub decision_source: Option<String>,
    #[serde(default)]
    pub return_ready: BTreeSet<String>,
    #[serde(default)]
    pub married: bool,
    #[serde(default)]
    pub last_seen: f64,
    #[serde(default)]
    pub disposition: i8,
    pub suspended: bool,
    pub female: bool,
    pub tags: BTreeSet<String>,
    pub locations: BTreeSet<String>,
    pub personality: Option<Personality>,
    pub needs: BTreeMap<String, f64>,
    pub trust: f64,
    pub satisfaction: f64,
    pub conflicts: u32,
    pub primary: Option<String>,
    pub edges: BTreeMap<String, Edge>,
    pub cooldown: BTreeMap<String, f64>,
    pub completed: BTreeSet<String>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub replay: BTreeSet<String>,
    pub experience: BTreeSet<String>,
    pub time: f64,
    pub absent: f64,
    #[serde(default)]
    pub away: bool,
    #[serde(default)]
    pub recoveries: u32,
    pub next: f64,
    pub meetings: u64,
    pub confirmed: u64,
    pub last_decision: Option<String>,
}

impl Actor {
    pub fn new() -> Self {
        Self {
            trust: 70.,
            satisfaction: 70.,
            needs: NEEDS.into_iter().map(|k| (k.to_string(), 30.)).collect(),
            ..Default::default()
        }
    }
    pub fn matches(&self, id: &str, e: &Eligibility) -> bool {
        e.sex
            .as_deref()
            .is_none_or(|sex| self.female == (sex == "female"))
            && (e.any_of.is_empty() || e.any_of.iter().any(|t| self.tags.contains(t)))
            && (e.references.is_empty()
                || e.references.iter().any(|r| {
                    crate::profiles::ActorKey::parse(r).is_ok_and(|k| k.stable_id() == id)
                }))
    }
    pub fn healthy(&self, p: &ActorProfile) -> bool {
        p.affection + f64::from(self.disposition) * 4. >= 85.
            && self.trust >= 80.
            && self.satisfaction >= 80.
    }
    pub fn advance(&mut self, hours: f64, near: bool) {
        self.time += hours;
        self.away = !near;
        self.absent = if near { 0. } else { self.absent + hours };
        for (key, level) in &mut self.needs {
            let rate = match key.as_str() {
                "companionship" if near => -1.,
                "companionship" => 1.,
                "affection" if near => -0.25,
                "affection" => 0.3,
                "novelty" => 0.2,
                "security" if near => -0.15,
                "security" if self.locations.contains("LOC_DUNGEON") => 0.8,
                "security" if self.locations.contains("LOC_HOME") => -0.4,
                "material" if self.locations.contains("LOC_WORK") => -0.25,
                "material" if self.locations.contains("LOC_CAMP") => 0.25,
                "material" if self.locations.contains("LOC_HOME") => -0.1,
                "recognition" if near && self.tags.contains("current_follower") => -0.2,
                "recognition" if !near => 0.15,
                _ => 0.,
            };
            let scale = if rate > 0. {
                self.personality
                    .as_ref()
                    .and_then(|p| p.growth.get(key))
                    .copied()
                    .unwrap_or(1.)
            } else {
                1.
            };
            *level = (*level + hours * rate * scale).clamp(0., 100.);
        }
    }
    pub fn valid(&self) -> bool {
        let percent = |n: f64| (0.0..=100.).contains(&n);
        percent(self.trust)
            && percent(self.satisfaction)
            && self.time >= 0.
            && self.next >= 0.
            && self.absent >= 0.
            && self.needs.len() == NEEDS.len()
            && NEEDS
                .iter()
                .all(|k| self.needs.get(*k).is_some_and(|n| percent(*n)))
            && self.edges.values().all(|e| {
                percent(e.familiarity) && percent(e.attraction) && e.retry_at >= 0. && e.stage <= 6
            })
            && self.cooldown.values().all(|t| *t >= 0.)
            && self
                .primary
                .as_ref()
                .is_none_or(|id| self.edges.get(id).is_some_and(|e| !e.removed))
    }
}
