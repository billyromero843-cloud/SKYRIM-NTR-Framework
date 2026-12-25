//! Nearby availability is transient. Long-lived registration belongs to Simulation.
use super::*;
use std::io::Read;

#[derive(Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct ActorCircle {
    pub active_limit: usize,
    pub household: BTreeSet<String>,
}
impl Default for ActorCircle {
    fn default() -> Self {
        Self {
            active_limit: 4,
            household: Default::default(),
        }
    }
}
impl ActorCircle {
    pub fn load(root: &Path) -> Result<Self, String> {
        let Some(parent) = root.parent() else {
            return Ok(Self::default());
        };
        let file = match std::fs::File::open(parent.join("NTRFramework/actor-circle.json")) {
            Ok(f) => f,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(e) => return Err(e.to_string()),
        };
        let mut bytes = Vec::new();
        file.take(16385)
            .read_to_end(&mut bytes)
            .map_err(|e| e.to_string())?;
        if bytes.len() > 16384 {
            return Err("configuration exceeds 16 KiB".into());
        }
        let mut config: Self = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
        if !(1..=16).contains(&config.active_limit) || config.household.len() > 128 {
            return Err("activeLimit must be 1–16; household accepts up to 128 references".into());
        }
        config.household = config
            .household
            .iter()
            .map(|id| ActorKey::parse(id).map(|k| k.stable_id()))
            .collect::<Result<_, _>>()
            .map_err(|e| e.to_string())?;
        Ok(config)
    }
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ActorSample {
    #[serde(default)]
    pub remote: bool,
    #[serde(default)]
    pub disposition: i8,
    #[serde(default)]
    pub adult: bool,
    #[serde(default)]
    pub follower: bool,
    #[serde(default)]
    pub potential: bool,
    #[serde(default)]
    pub spouse: bool,
    #[serde(default)]
    pub locations: BTreeSet<String>,
    #[serde(default)]
    pub unavailable: bool,
    pub actor: String,
    #[serde(default)]
    pub name: String,
    pub reference: u32,
    pub distance: f64,
    pub eligible: bool,
    pub adult_female: bool,
}
// Use the existing vicinity radius only after the actor has been selected.
// Never add this reference to nearby, F8 candidates or witness detection.
const CONTINUE_RADIUS: f64 = 1400.;
pub(super) struct SceneTarget {
    id: String,
    reference: u32,
    cell: u32,
    distance: Option<f64>,
    started: bool,
    extended: bool,
}
impl SceneTarget {
    pub(super) fn new(s: &Subject, cell: u32) -> Self {
        Self {
            id: s.key.stable_id(),
            reference: s.reference,
            cell,
            distance: None,
            started: false,
            extended: false,
        }
    }
    pub(super) fn clear_sample(&mut self) {
        self.distance = None;
    }
    pub(super) fn continuation(&self) -> Option<(&str, u32)> {
        (self.started
            && self
                .distance
                .is_some_and(|d| d > 600. && d <= CONTINUE_RADIUS))
        .then_some((&self.id, self.reference))
    }
}
impl NativeScenes {
    pub(super) fn scene_subject_present(&mut self, native: Native, cell: u32) -> bool {
        let Some(active) = &self.active else {
            return true;
        };
        let Some(s) = &active.subject else {
            return true;
        };
        let Some(target) = &mut self.scene_target else {
            // Legacy hooks keep their own eligibility and exit hysteresis.
            return self.current.get(&s.key.stable_id()) == Some(&s.reference);
        };
        if target.reference != s.reference || target.cell != cell {
            return false;
        }
        let near = if let Some(e) = active.event_id {
            if !self.simulation.event_enabled(e, &self.graphs, &target.id) {
                return false;
            }
            self.simulation.nearby.get(&target.id)
        } else {
            self.dev.targets.get(&target.id)
        };
        let extended = near != Some(&target.reference);
        let present = (!extended || target.continuation().is_some())
            && call(native, 10, target.reference, 0, "", "") == Ok(1);
        if (present && (target.extended != extended || self.missing_ticks > 0))
            || (!present && self.missing_ticks == 0)
        {
            let state = if !present {
                "missing"
            } else if extended {
                "continue"
            } else {
                "near"
            };
            let message = format!(
                "subject={:08X} state={state} distance={:.0} limit={CONTINUE_RADIUS}",
                target.reference,
                target.distance.unwrap_or(-1.)
            );
            if let Some(run) = &self.verification {
                run.log("verify.live", false, &message);
            } else if self.log_level >= 2 {
                let _ = call(native, 27, 2, 0, &message, "scene.subject");
            }
        }
        if present {
            target.started = true;
            target.extended = extended;
        }
        present
    }
    pub fn actor_snapshot(&mut self, data: &[u8], enabled: bool) -> Result<(), ()> {
        let rows = match serde_json::from_slice::<Vec<ActorSample>>(data) {
            Ok(rows) => rows,
            Err(_) => {
                let values: Vec<Value> = serde_json::from_slice(data).map_err(|_| ())?;
                let rows: Vec<_> = values
                    .into_iter()
                    .filter_map(|v| serde_json::from_value::<ActorSample>(v).ok())
                    .collect();
                if rows.is_empty() {
                    return Err(());
                }
                rows
            }
        };
        self.simulation.nearby.clear();
        self.simulation.vicinity.clear();
        self.candidates.clear();
        self.quests.context.actors.clear();
        self.quests.sampled = true;
        self.dev.targets.clear();
        self.names
            .retain(|id, _| self.scene_target.as_ref().is_some_and(|t| t.id == *id));
        if let Some(target) = &mut self.scene_target {
            target.clear_sample();
        }
        let mut candidates = Vec::new();
        let mut seen = BTreeSet::new();
        for s in rows {
            if !s.distance.is_finite() || s.distance < 0. || s.reference == 0 {
                continue;
            }
            let Ok(key) = ActorKey::parse(&s.actor) else {
                continue;
            };
            let id = key.stable_id();
            if !seen.insert(id.clone()) {
                continue;
            }
            if s.unavailable {
                self.simulation.suspend(&id);
                self.eligible.remove(&id);
                continue;
            }
            if s.adult || s.adult_female {
                if let Some(target) = &mut self.scene_target
                    && target.reference == s.reference
                    && target.id == id
                    && !s.remote
                    && (!self.dev.running || s.adult_female)
                {
                    target.distance = Some(s.distance);
                    if !s.name.is_empty() {
                        self.names.insert(id.clone(), s.name.clone());
                    }
                }
                if s.distance <= 600. && !s.remote {
                    if !self.graphs.runtime.quests.is_empty() {
                        self.quests.context.actors.push(crate::quest::Actor {
                            id: id.clone(),
                            distance: s.distance,
                            female: s.adult_female,
                            follower: s.follower,
                            spouse: s.spouse,
                            manual: self.manual.contains(&id),
                        });
                    }
                    if !s.name.is_empty() {
                        self.names.insert(id.clone(), s.name.clone());
                    }
                    self.candidates.insert(id.clone());
                    if s.adult_female {
                        self.dev.targets.insert(id.clone(), s.reference);
                    }
                }
                if enabled && !self.graphs.runtime.definitions.is_empty() {
                    self.track(&s, &key, &id)?;
                    if !s.remote
                        && !s.name.is_empty()
                        && self.profiles.get(&key).is_some()
                        && (self.archive_names.len() < 256 || self.archive_names.contains_key(&id))
                    {
                        self.archive_names.insert(id.clone(), s.name.clone());
                    }
                }
            }
            // Format 1 keeps the incumbent and distance hysteresis semantics.
            let radius = if self.eligible.contains(&id) {
                800.
            } else {
                600.
            };
            if !s.remote
                && s.adult_female
                && (s.eligible || self.circle.household.contains(&id))
                && s.distance <= radius
            {
                candidates.push((
                    !self.current.contains_key(&id),
                    s.distance,
                    id,
                    key,
                    s.reference,
                ));
            } else {
                self.eligible.remove(&id);
            }
        }
        self.eligible
            .retain(|id| seen.contains(id) || !self.absent_once.contains(id));
        self.absent_once = self.eligible.difference(&seen).cloned().collect();
        candidates.sort_by(|a, b| {
            a.0.cmp(&b.0)
                .then_with(|| a.1.total_cmp(&b.1))
                .then_with(|| a.2.cmp(&b.2))
        });
        self.current.clear();
        let mut entered = Vec::new();
        for (_, _, id, key, r) in candidates.into_iter().take(self.circle.active_limit) {
            self.profiles
                .observe_eligible(key.clone())
                .map_err(|_| ())?;
            if self.eligible.insert(id.clone()) {
                entered.push((key, r));
            }
            self.current.insert(id, r);
        }
        if enabled {
            self.resume_followups();
            if self.eligibility_seeded {
                for (key, r) in entered {
                    self.enqueue(ENTER, &key, r, None, 0);
                }
            }
        }
        self.eligibility_seeded = true;
        Ok(())
    }
}
