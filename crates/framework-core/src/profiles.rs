//! Per-actor state and three-layer facts, evidence, and player decisions.
use framework_api::scene::ActorId;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ActorKey {
    pub plugin: String,
    pub form_id: u32,
}
impl ActorKey {
    pub fn parse(value: &str) -> Result<Self, StateError> {
        let (plugin, id) = value.rsplit_once(':').ok_or(StateError::InvalidActor)?;
        if plugin.is_empty() || plugin.contains(['/', '\\', '\0', ':']) {
            return Err(StateError::InvalidActor);
        }
        let form_id = u32::from_str_radix(id.trim_start_matches("0x"), 16)
            .map_err(|_| StateError::InvalidActor)?;
        if form_id == 0 || form_id >= 0xff00_0000 {
            return Err(StateError::InvalidActor);
        }
        Ok(Self {
            plugin: plugin.into(),
            form_id,
        })
    }
    pub fn stable_id(&self) -> String {
        format!("{}:{:06X}", self.plugin.to_ascii_lowercase(), self.form_id)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RelationshipMode {
    Secret,
    Forgive,
    Broken,
    Open,
    Share,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fact {
    pub id: String,
    pub kind: String,
    pub data: BTreeMap<String, String>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Evidence {
    pub id: String,
    pub fact_id: String,
    pub kind: String,
    pub player_knows: bool,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerDecision {
    pub id: String,
    pub event_id: String,
    pub choice: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ActorProfile {
    pub actor: ActorKey,
    pub stage: u8,
    pub affection: f64,
    pub loyalty: f64,
    pub corruption: f64,
    pub mode: RelationshipMode,
    pub cooldowns: BTreeMap<String, f64>,
    pub package_fields: BTreeMap<String, serde_json::Value>,
    pub facts: BTreeMap<String, Fact>,
    pub evidence: BTreeMap<String, Evidence>,
    pub decisions: BTreeMap<String, PlayerDecision>,
    pub operations: BTreeSet<String>,
    pub once_per_actor: BTreeSet<String>,
}
impl ActorProfile {
    pub fn new(actor: ActorKey) -> Self {
        Self {
            actor,
            stage: 1,
            affection: 50.0,
            loyalty: 100.0,
            corruption: 0.0,
            mode: RelationshipMode::Secret,
            cooldowns: BTreeMap::new(),
            package_fields: BTreeMap::new(),
            facts: BTreeMap::new(),
            evidence: BTreeMap::new(),
            decisions: BTreeMap::new(),
            operations: BTreeSet::new(),
            once_per_actor: BTreeSet::new(),
        }
    }
    pub fn validate(&self) -> Result<(), StateError> {
        if !(1..=6).contains(&self.stage)
            || ![self.affection, self.loyalty, self.corruption]
                .iter()
                .all(|n| n.is_finite() && (0.0..=100.0).contains(n))
            || self.facts.len() > 4096
            || self.evidence.len() > 4096
            || self.decisions.len() > 4096
            || self.operations.len() > 16384
            || self.cooldowns.values().any(|v| !v.is_finite() || *v < 0.)
            || self
                .facts
                .iter()
                .any(|(id, f)| id.is_empty() || *id != f.id)
            || self
                .evidence
                .iter()
                .any(|(id, e)| *id != e.id || !self.facts.contains_key(&e.fact_id))
            || self
                .decisions
                .iter()
                .any(|(id, d)| id.is_empty() || *id != d.id)
        {
            return Err(StateError::InvalidProfile);
        }
        Ok(())
    }
    pub fn commit_operation(&mut self, operation: &str) -> bool {
        !operation.is_empty()
            && operation.len() <= 128
            && self.operations.len() < 16384
            && self.operations.insert(operation.into())
    }
    fn transact<T>(
        &mut self,
        edit: impl FnOnce(&mut Self) -> Result<T, StateError>,
    ) -> Result<T, StateError> {
        let mut candidate = self.clone();
        let result = edit(&mut candidate)?;
        candidate.validate()?;
        *self = candidate;
        Ok(result)
    }
    pub fn apply_json_changes(
        &mut self,
        owner: &str,
        operation: &str,
        changes: &BTreeMap<String, String>,
        choice: Option<&str>,
    ) -> Result<bool, StateError> {
        if operation.is_empty() || operation.len() > 512 || changes.is_empty() || changes.len() > 32
        {
            return Err(StateError::InvalidChange);
        }
        if self.operations.contains(operation) {
            return Ok(false);
        }
        self.transact(|candidate| {
            candidate.edit_fields(owner, changes)?;
            if let Some(choice) = choice {
                candidate.decisions.insert(
                    operation.into(),
                    PlayerDecision {
                        id: operation.into(),
                        event_id: operation.into(),
                        choice: choice.into(),
                    },
                );
            }
            candidate.operations.insert(operation.into());
            Ok(true)
        })
    }
    fn edit_fields(
        &mut self,
        owner: &str,
        changes: &BTreeMap<String, String>,
    ) -> Result<(), StateError> {
        let candidate = self;
        for (field, value) in changes {
            if value.len() > 1024 {
                return Err(StateError::InvalidChange);
            }
            let full = field
                .strip_prefix("profile:")
                .ok_or(StateError::InvalidChange)?;
            if full.is_empty() || full.len() > 128 {
                return Err(StateError::InvalidChange);
            }
            match full {
                "stage" => {
                    candidate.stage = value.parse().map_err(|_| StateError::InvalidChange)?
                }
                "affection" => {
                    candidate.affection = value.parse().map_err(|_| StateError::InvalidChange)?
                }
                "loyalty" => {
                    candidate.loyalty = value.parse().map_err(|_| StateError::InvalidChange)?
                }
                "corruption" => {
                    candidate.corruption = value.parse().map_err(|_| StateError::InvalidChange)?
                }
                "mode" => {
                    candidate.mode =
                        serde_json::from_value(serde_json::Value::String(value.clone()))
                            .map_err(|_| StateError::InvalidChange)?
                }
                key if key.starts_with("cooldown:") && key.len() > 9 => {
                    let hours: f64 = value.parse().map_err(|_| StateError::InvalidChange)?;
                    if !hours.is_finite() || hours < 0.0 {
                        return Err(StateError::InvalidChange);
                    }
                    candidate
                        .cooldowns
                        .insert(format!("{owner}:{}", &key[9..]), hours);
                }
                key if !key.contains(':') => {
                    candidate.package_fields.insert(
                        format!("{owner}:{key}"),
                        serde_json::Value::String(value.clone()),
                    );
                }
                _ => return Err(StateError::InvalidChange),
            }
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ProfileStore {
    pub profiles: BTreeMap<String, ActorProfile>,
}
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum StateError {
    #[error("invalid stable actor reference")]
    InvalidActor,
    #[error("invalid actor profile")]
    InvalidProfile,
    #[error("invalid actor state change")]
    InvalidChange,
    #[error("unknown actor profile")]
    UnknownActor,
}

impl ProfileStore {
    pub fn observe_eligible(&mut self, actor: ActorKey) -> Result<bool, StateError> {
        let key = actor.stable_id();
        if self.profiles.contains_key(&key) {
            return Ok(false);
        }
        self.profiles.insert(key, ActorProfile::new(actor));
        Ok(true)
    }
    pub fn get(&self, actor: &ActorKey) -> Option<&ActorProfile> {
        self.profiles.get(&actor.stable_id())
    }
    pub fn get_mut(&mut self, actor: &ActorKey) -> Option<&mut ActorProfile> {
        self.profiles.get_mut(&actor.stable_id())
    }
    pub fn record_fact(&mut self, actor: &ActorKey, fact: Fact) -> Result<(), StateError> {
        if fact.id.is_empty() {
            return Err(StateError::InvalidChange);
        };
        self.get_mut(actor)
            .ok_or(StateError::UnknownActor)?
            .transact(|p| {
                p.facts.entry(fact.id.clone()).or_insert(fact);
                Ok(())
            })
    }
    pub fn record_evidence(
        &mut self,
        actor: &ActorKey,
        evidence: Evidence,
    ) -> Result<(), StateError> {
        let p = self.get_mut(actor).ok_or(StateError::UnknownActor)?;
        if !p.facts.contains_key(&evidence.fact_id) || evidence.id.is_empty() {
            return Err(StateError::InvalidChange);
        };
        p.transact(|p| {
            p.evidence.entry(evidence.id.clone()).or_insert(evidence);
            Ok(())
        })
    }
    pub fn record_decision(
        &mut self,
        actor: &ActorKey,
        operation: &str,
        decision: PlayerDecision,
    ) -> Result<bool, StateError> {
        let p = self.get_mut(actor).ok_or(StateError::UnknownActor)?;
        if p.operations.contains(operation) {
            return Ok(false);
        }
        p.transact(|p| {
            if !p.commit_operation(operation) || p.decisions.contains_key(&decision.id) {
                return Err(StateError::InvalidChange);
            }
            p.decisions.insert(decision.id.clone(), decision);
            Ok(true)
        })
    }
    pub fn commit_state(
        &mut self,
        actor: &ActorId,
        changes: &BTreeMap<String, String>,
    ) -> Result<(), String> {
        let key = ActorKey::parse(&actor.0).map_err(|e| e.to_string())?;
        let profile = self
            .get_mut(&key)
            .ok_or_else(|| "actor is not tracked".to_string())?;
        if changes
            .keys()
            .any(|k| !matches!(k.as_str(), "stage" | "affection" | "loyalty" | "corruption"))
        {
            return Err("unknown legacy state field".into());
        }
        let fields = changes
            .iter()
            .map(|(k, v)| (format!("profile:{k}"), v.clone()))
            .collect();
        profile
            .transact(|p| p.edit_fields("core", &fields))
            .map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn serana() -> ActorKey {
        ActorKey::parse("Dawnguard.esm:0x00002B74").unwrap()
    }
    #[test]
    fn eligibility_and_actor_state_are_namespaced() {
        let mut s = ProfileStore::default();
        assert!(s.observe_eligible(serana()).unwrap());
        assert!(!s.observe_eligible(serana()).unwrap());
        let other = ActorKey::parse("Skyrim.esm:0x123").unwrap();
        s.observe_eligible(other.clone()).unwrap();
        assert_eq!(s.get(&serana()).unwrap().stage, 1);
        assert_eq!(s.get(&other).unwrap().loyalty, 100.0);
    }
    #[test]
    fn fact_evidence_and_decision_are_separate_and_idempotent() {
        let mut s = ProfileStore::default();
        s.observe_eligible(serana()).unwrap();
        let fact = Fact {
            id: "fact-1".into(),
            kind: "incident".into(),
            data: Default::default(),
        };
        s.record_fact(&serana(), fact).unwrap();
        let evidence = Evidence {
            id: "evidence-1".into(),
            fact_id: "fact-1".into(),
            kind: "note".into(),
            player_knows: true,
        };
        s.record_evidence(&serana(), evidence).unwrap();
        let d = PlayerDecision {
            id: "decision-1".into(),
            event_id: "fact-1".into(),
            choice: "forgive".into(),
        };
        assert!(
            s.record_decision(&serana(), "operation-1", d.clone())
                .unwrap()
        );
        assert!(!s.record_decision(&serana(), "operation-1", d).unwrap());
    }
    #[test]
    fn state_commit_is_atomic_and_validated() {
        let mut s = ProfileStore::default();
        s.observe_eligible(serana()).unwrap();
        let id = ActorId(serana().stable_id());
        let mut bad = BTreeMap::new();
        bad.insert("stage".into(), "99".into());
        bad.insert("loyalty".into(), "-4".into());
        assert!(s.commit_state(&id, &bad).is_err());
        assert_eq!(s.get(&serana()).unwrap().stage, 1);
        let mut ok = BTreeMap::new();
        ok.insert("stage".into(), "3".into());
        ok.insert("loyalty".into(), "50".into());
        s.commit_state(&id, &ok).unwrap();
        assert_eq!(s.get(&serana()).unwrap().stage, 3);
    }
}
