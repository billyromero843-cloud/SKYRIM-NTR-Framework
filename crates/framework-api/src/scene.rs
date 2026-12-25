//! Versioned contracts for scene graphs and host observations.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ActorId(pub String);

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct OperationId(pub String);

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct SceneId(pub String);

/// True when the host can accept SexLab scene requests in this session.
pub const SEXLAB_AVAILABLE_PREDICATE: &str = "capability:sexlab";
/// True when the host can also stop its own SexLab scenes.
pub const SEXLAB_STOP_AVAILABLE_PREDICATE: &str = "capability:sexlab.stop_owned_scene";

/// Availability describes bridge support, not whether a particular request can succeed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SexLabCapability {
    pub request_scene: bool,
    pub stop_owned_scene: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Observation {
    ActorCellChanged {
        actor: ActorId,
        from: Option<String>,
        to: String,
    },
    ActorLocationChanged {
        actor: ActorId,
        from: Option<String>,
        to: String,
    },
    OperationChanged {
        operation: OperationId,
        status: OperationStatus,
    },
    MessageBoxClosed {
        operation: OperationId,
        choice: Option<String>,
    },
    /// Report actual start, not request acceptance. `scene` echoes the request's config ID.
    SexLabSceneStarted {
        operation: OperationId,
        scene: SceneId,
        actors: Vec<ActorId>,
    },
    /// For an owned scene, `scene` echoes its config ID and `operation` must be set.
    /// External scenes may be observed with `operation: None` but cannot complete an owned wait.
    SexLabSceneEnded {
        #[serde(default)]
        operation: Option<OperationId>,
        scene: SceneId,
        actors: Vec<ActorId>,
        reason: SexLabEndReason,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SexLabEndReason {
    /// The owned playback ended after starting. The provider did not report why.
    Ended,
    Completed,
    Stopped,
    Interrupted,
    ActorInvalid,
    Unknown,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OperationStatus {
    Accepted,
    Running,
    Ended,
    Completed,
    Failed,
    Cancelled,
    Stopped,
    Interrupted,
    Stuck,
    TimedOut,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct SceneGraph {
    pub id: String,
    pub entry: String,
    pub nodes: Vec<SceneNode>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct SceneNode {
    pub id: String,
    pub action: AtomicAction,
    #[serde(default)]
    pub next: Option<String>,
    #[serde(default)]
    pub on_error: Option<String>,
}

pub const DEFAULT_DIALOGUE_SECONDS: f64 = 4.0;
fn default_dialogue_seconds() -> f64 {
    DEFAULT_DIALOGUE_SECONDS
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DialoguePresentation {
    #[default]
    DialogueOverlay,
    Notification,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Encounter {
    pub attackers: Vec<String>,
    pub defender: String,
    pub hits: u16,
    pub health: u8,
    pub seconds: u16,
    pub protect: bool,
    #[serde(default)]
    pub count_blocked: bool,
    #[serde(default)]
    pub require_all: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ParallelLane {
    pub actor_slot: String,
    pub cue: String,
    #[serde(default)]
    pub target_slot: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", content = "data", rename_all = "snake_case")]
pub enum AtomicAction {
    Parallel {
        lanes: Vec<ParallelLane>,
        radius: f64,
        max_z: f64,
        seconds: f64,
    },
    Inventory {
        actor_slot: String,
        item: String,
        mode: String,
        count: u16,
    },
    Position {
        actor_slot: String,
        target_slot: String,
        x: i16,
        y: i16,
    },
    QuestSignal {
        signal: String,
    },
    Encounter(Encounter),
    BindCast {
        roles: BTreeMap<String, Vec<String>>,
    },
    BindGuest {
        slot: String,
        candidates: Vec<String>,
    },
    Stage {
        actor_slot: String,
        cue: String,
        target_slot: Option<String>,
    },
    BindActor {
        slot: String,
        #[serde(default)]
        reference: Option<String>,
        #[serde(default)]
        allow_other_cell: bool,
    },
    ReserveActor {
        actor_slot: String,
    },
    ReleaseActor {
        actor_slot: String,
    },
    WaitUntil {
        predicate: String,
        timeout_hours: f64,
    },
    BindRef {
        slot: String,
        reference: String,
    },
    Branch {
        predicate: String,
        if_true: String,
        if_false: String,
    },
    WaitForObservation {
        observation: String,
        timeout_hours: Option<f64>,
    },
    Delay {
        game_hours: f64,
    },
    Notify {
        text: crate::TextRef,
    },
    #[serde(alias = "present_choices")]
    MessageBox {
        title: crate::TextRef,
        body: crate::TextRef,
        choices: Vec<Choice>,
        timeout_hours: f64,
    },
    DialogueLine {
        actor_slot: String,
        text: crate::TextRef,
        #[serde(default)]
        target_actor_slot: Option<String>,
        #[serde(default = "default_dialogue_seconds")]
        duration_seconds: f64,
        #[serde(default)]
        presentation: DialoguePresentation,
    },
    MoveWithinCell {
        actor_slot: String,
        target_slot: String,
    },
    RequestTravel {
        actor_slot: String,
        target_slot: String,
        operation_slot: String,
        #[serde(default)]
        radius: Option<f64>,
        #[serde(default)]
        max_z: Option<f64>,
        #[serde(default)]
        timeout_seconds: Option<f64>,
    },
    WaitOperation {
        operation_slot: String,
        status: OperationStatus,
        timeout_hours: f64,
    },
    RequestSexLabScene {
        scene: String,
        actor_slots: Vec<String>,
        operation_slot: String,
    },
    /// Ask the host to stop the owned scene. Use WaitOperation to await Stopped.
    StopOwnedSexLabScene {
        operation_slot: String,
    },
    PlaceResource {
        definition: String,
        slot: String,
        target_slot: String,
    },
    /// Bind a pack-local persistent NPC. Only a supplied anchor permits initial creation.
    QuestNpc {
        id: String,
        slot: String,
        target: Option<String>,
        #[serde(default)]
        allow_other_cell: bool,
    },
    CommitState {
        changes: BTreeMap<String, String>,
    },
    End {
        result: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Choice {
    pub id: String,
    pub text: crate::TextRef,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sexlab_contract_is_additive_on_the_wire() {
        let old_request = serde_json::json!({
            "type": "request_sex_lab_scene",
            "data": {"scene": "author.example:scene", "actor_slots": ["a"], "operation_slot": "sex"}
        });
        let new_stop = serde_json::json!({
            "type": "stop_owned_sex_lab_scene",
            "data": {"operation_slot": "sex"}
        });
        for action in [old_request, new_stop] {
            let decoded: AtomicAction = serde_json::from_value(action.clone()).unwrap();
            assert_eq!(serde_json::to_value(decoded).unwrap(), action);
        }
        for (status, key) in [
            (OperationStatus::Accepted, "accepted"),
            (OperationStatus::Running, "running"),
            (OperationStatus::Completed, "completed"),
            (OperationStatus::Stopped, "stopped"),
            (OperationStatus::Interrupted, "interrupted"),
            (OperationStatus::Failed, "failed"),
            (OperationStatus::Cancelled, "cancelled"),
        ] {
            let wire = serde_json::json!(key);
            assert_eq!(serde_json::to_value(&status).unwrap(), wire);
            assert_eq!(
                serde_json::from_value::<OperationStatus>(wire).unwrap(),
                status
            );
        }
        assert_eq!(
            serde_json::from_str::<SexLabCapability>("{}").unwrap(),
            SexLabCapability::default()
        );
    }

    #[test]
    fn sexlab_end_is_distinct_from_operation_acceptance() {
        let accepted = OperationStatus::Accepted;
        let ended = Observation::SexLabSceneEnded {
            operation: Some(OperationId("op-1".into())),
            scene: SceneId("author.example:scene".into()),
            actors: vec![ActorId("actor-a".into()), ActorId("actor-b".into())],
            reason: SexLabEndReason::Completed,
        };
        assert_ne!(accepted, OperationStatus::Completed);
        assert_eq!(
            ended,
            serde_json::from_str(&serde_json::to_string(&ended).unwrap()).unwrap()
        );
    }
}
