//! One instance of a validated graph. Host callbacks are delivered explicitly by the adapter.
mod validation;
use framework_api::{TextRef, scene::*};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
pub(crate) use validation::valid_parameters;
pub use validation::validate_graph;

#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct GraphError(pub String);

#[derive(Debug, PartialEq, Eq)]
pub enum SceneStatus {
    Running,
    Waiting,
    Completed(String),
    Failed(String),
    Cancelled,
}

#[derive(Debug, PartialEq)]
pub enum HostCommand {
    Stage {
        actor: ActorId,
        cue: String,
        target: Option<String>,
    },
    Notify(String),
    Dialogue {
        actor: ActorId,
        text: String,
        target: Option<ActorId>,
        duration_seconds: f64,
    },
    MessageBox {
        title: String,
        body: String,
        choices: Vec<(String, String)>,
    },
    MoveWithinCell {
        actor: ActorId,
        target: String,
    },
    Travel {
        actor: ActorId,
        target: String,
        radius: f64,
        max_z: f64,
        timeout_seconds: f64,
    },
    /// Resolve the registered scene ID and validate actor availability in the host.
    RequestSexLab {
        scene: String,
        actors: Vec<ActorId>,
    },
    /// Acknowledge submission with Completed; report the outcome separately on this operation.
    StopOwnedSexLab {
        operation: OperationId,
    },
    CommitState {
        node: String,
        choice: Option<String>,
        changes: BTreeMap<String, String>,
    },
}

#[derive(Debug, PartialEq, Eq)]
pub enum HostReply {
    Completed,
    Accepted(OperationId),
}

/// Each host is scoped to the graph instance; IDs for accepted operations must be unique
/// across the active game session. Hosts must verify ownership before stopping/cancelling
/// (e.g. a unique hook plus the controller ID, never controller ID or actor alone).
/// A host that cannot stop a SexLab scene must still detach its owned operation on cancel.
pub trait SceneHost {
    fn inventory(
        &mut self,
        _actor: &ActorId,
        _item: &str,
        _mode: &str,
        _count: u16,
    ) -> Result<(), String> {
        Err("inventory unavailable".into())
    }
    fn position(
        &mut self,
        _actor: &ActorId,
        _target: &str,
        _x: i16,
        _y: i16,
    ) -> Result<(), String> {
        Err("position unavailable".into())
    }
    fn signal(&mut self, _signal: &str) -> Result<(), String> {
        Err("quest signal unavailable".into())
    }
    fn encounter(
        &mut self,
        _spec: &Encounter,
        _actors: &BTreeMap<String, ActorId>,
    ) -> Result<(), String> {
        Err("combat adapter unavailable".into())
    }
    fn guest_available(&self, _actor: &ActorId) -> bool {
        false
    }
    fn bind_participant(&mut self, slot: &str) -> Result<ActorId, String> {
        self.bind_actor(slot)
    }
    fn sexlab_capability(&self) -> SexLabCapability {
        SexLabCapability::default()
    }
    fn dispatch(&mut self, command: HostCommand) -> Result<HostReply, String>;
    fn cancel_operation(&mut self, operation: &OperationId);
    fn evaluate(&self, predicate: &str, last_choice: Option<&str>) -> Result<bool, String>;
    fn resolve_text(&self, text: &TextRef) -> Result<String, String>;
    fn bind_actor(&self, slot: &str) -> Result<ActorId, String>;
    fn bind_ref(&self, reference: &str) -> Result<String, String>;
    fn bind_actor_ref(&self, reference: &str, _allow_other_cell: bool) -> Result<ActorId, String> {
        self.bind_ref(reference).map(ActorId)
    }
    /// Host instances share a reservation registry and may not reserve actors owned by another graph.
    fn reserve_actor(&mut self, _actor: &ActorId) -> Result<(), String> {
        Err("actor reservation is unavailable in this host".into())
    }
    fn release_actor(&mut self, _actor: &ActorId) {}
    fn quest_npc(
        &mut self,
        _id: &str,
        _target: Option<&str>,
        _cross: bool,
    ) -> Result<ActorId, String> {
        Err("quest NPCs are unavailable in this host".into())
    }
    fn location_matches(&self, _actor: Option<&ActorId>, _tag: &str) -> bool {
        false
    }
    fn evaluate_wait(
        &self,
        predicate: &str,
        actors: &BTreeMap<String, ActorId>,
        refs: &BTreeMap<String, String>,
    ) -> Result<bool, String> {
        let _ = (actors, refs);
        self.evaluate(predicate, None)
    }
    /// Returns a bound actor for NPC resources; items and notes return None.
    fn place_resource(
        &mut self,
        _definition: &str,
        _slot: &str,
        _target: &str,
    ) -> Result<Option<ActorId>, String> {
        Err("dynamic placement is unavailable in this host".into())
    }
    fn release_scene_resources(&mut self) -> Result<(), String> {
        Ok(())
    }
}

#[derive(Debug)]
enum Pending {
    Group {
        ids: Vec<OperationId>,
        remaining: f64,
    },
    Interrupted,
    Delay(f64),
    Signal {
        name: String,
        remaining: Option<f64>,
    },
    Predicate {
        predicate: String,
        remaining: f64,
    },
    Operation {
        id: OperationId,
        expected: OperationStatus,
        remaining: f64,
    },
    Choice {
        id: OperationId,
        choices: Vec<String>,
        remaining: f64,
    },
}

#[derive(Debug)]
struct Operation {
    status: Option<OperationStatus>,
    choice: Option<Option<String>>,
    sexlab_scene: Option<SceneId>,
    stop_requested: bool,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) struct Checkpoint {
    #[serde(default)]
    interrupted: bool,
    #[serde(default)]
    fault: bool,
    #[serde(default)]
    committed: bool,
    #[serde(default)]
    reply: Option<String>,
    node: String,
    bindings: Vec<String>,
    last: Option<String>,
    slots: BTreeMap<String, OperationStatus>,
    delay: Option<f64>,
}

#[derive(Debug)]
pub struct SceneRunner {
    pub(crate) fault: bool,
    bindings: Vec<String>,
    restoring: VecDeque<String>,
    resume_choice: Option<(String, String)>,
    nodes: BTreeMap<String, SceneNode>,
    current: String,
    status: SceneStatus,
    pending: Option<Pending>,
    actors: BTreeMap<String, ActorId>,
    refs: BTreeMap<String, String>,
    slots: BTreeMap<String, OperationId>,
    operations: std::collections::HashMap<OperationId, Operation>,
    signals: VecDeque<Observation>,
    reserved: Vec<ActorId>,
    borrowed: Vec<ActorId>,
    last_choice: Option<String>,
    choice_committed: bool,
    last_error: Option<String>,
}

impl SceneRunner {
    pub(crate) fn checkpoint(&self) -> Checkpoint {
        let slots = self
            .slots
            .iter()
            .map(|(slot, id)| {
                let status = self
                    .operations
                    .get(id)
                    .and_then(|op| op.status.clone())
                    .filter(terminal)
                    .unwrap_or(OperationStatus::Interrupted);
                (slot.clone(), status)
            })
            .collect();
        let reply = match &self.pending {
            Some(Pending::Choice { id, .. }) => self
                .operations
                .get(id)
                .and_then(|op| op.choice.clone())
                .flatten(),
            _ => self.resume_choice.as_ref().map(|v| v.1.clone()),
        };
        Checkpoint {
            // Native tickets are session-local. Do not reissue a fight or a group on load.
            interrupted: matches!(
                self.pending,
                Some(Pending::Group { .. } | Pending::Interrupted)
            ) || matches!(&self.pending,Some(Pending::Predicate{predicate,..}) if predicate=="battle:ready"),
            fault: self.fault,
            committed: self.choice_committed,
            reply,
            node: self.current.clone(),
            bindings: self
                .bindings
                .iter()
                .chain(&self.restoring)
                .cloned()
                .collect(),
            last: self.last_choice.clone(),
            slots,
            delay: match self.pending {
                Some(Pending::Delay(t)) => Some(t),
                _ => None,
            },
        }
    }
    pub(crate) fn restore_checkpoint(&mut self, c: Checkpoint) -> Result<(), ()> {
        if !self.nodes.contains_key(&c.node)
            || (c.interrupted && !matches!(self.nodes[&c.node].action,AtomicAction::Encounter(_)|AtomicAction::Parallel{..}))
            || c.delay.is_some_and(|v| !v.is_finite() || v < 0.)
            || (c.delay.is_some() && !matches!(self.nodes[&c.node].action,AtomicAction::Delay{..}))
            || c.reply.as_ref().is_some_and(|answer|!matches!(&self.nodes[&c.node].action,AtomicAction::MessageBox{choices,..} if choices.iter().any(|choice|choice.id==*answer)))
            || c.last.as_ref().is_some_and(|answer|!self.nodes.values().any(|n|matches!(&n.action,AtomicAction::MessageBox{choices,..} if choices.iter().any(|choice|choice.id==*answer))))
            || c.bindings.iter().collect::<BTreeSet<_>>().len()!=c.bindings.len()
            || c.slots.keys().any(|slot|!self.nodes.values().any(|n|matches!(&n.action,AtomicAction::RequestTravel{operation_slot,..}|AtomicAction::RequestSexLabScene{operation_slot,..} if operation_slot==slot)))
            || c.slots.len() > 128
            || c.bindings.len() > self.nodes.len()
        {
            return Err(());
        }
        for id in &c.bindings {
            if !self.nodes.get(id).is_some_and(|n| {
                matches!(
                    n.action,
                    AtomicAction::BindActor { .. }
                        | AtomicAction::QuestNpc { .. }
                        | AtomicAction::BindGuest { .. }
                        | AtomicAction::BindCast { .. }
                        | AtomicAction::BindRef { .. }
                        | AtomicAction::ReserveActor { .. }
                        | AtomicAction::ReleaseActor { .. }
                        | AtomicAction::PlaceResource { .. }
                )
            }) {
                return Err(());
            }
        }
        self.current = c.node;
        self.fault = c.fault;
        self.choice_committed = c.committed;
        self.resume_choice = c.reply.map(|r| (self.current.clone(), r));
        self.last_choice = c.last;
        self.restoring = c.bindings.into();
        if c.interrupted {
            self.pending = Some(Pending::Interrupted);
            // The editor fallback only acknowledges failure; never recreate its temporary cast.
            let node = &self.nodes[&self.current];
            if node.on_error.is_none()
                || node.on_error.as_deref() == Some("failure")
                    && matches!(
                        &self.nodes["failure"].action,
                        AtomicAction::MessageBox { .. }
                    )
            {
                self.restoring.clear();
            }
        }
        if let Some(t) = c
            .delay
            .filter(|_| matches!(self.nodes[&self.current].action, AtomicAction::Delay { .. }))
        {
            self.pending = Some(Pending::Delay(t));
        }
        for (slot, status) in c.slots {
            if !terminal(&status) {
                return Err(());
            }
            let id = OperationId(format!("restored-{}", self.slots.len()));
            self.slots.insert(slot, id.clone());
            self.operations.insert(
                id,
                Operation {
                    status: Some(status),
                    choice: None,
                    sexlab_scene: None,
                    stop_requested: false,
                },
            );
        }
        Ok(())
    }
    // Rebind participants, but avoid replaying completed lines on the linear path
    // to a saved choice. Never restore native operation handles from a save.
    pub(crate) fn resume_at_choice(&mut self, intent: (String, String)) {
        let mut cursor = self.current.clone();
        let mut lines: Vec<(String, String)> = Vec::new();
        for _ in 0..self.nodes.len() {
            let Some(node) = self.nodes.get(&cursor) else {
                break;
            };
            if cursor == intent.0 {
                if matches!(node.action, AtomicAction::MessageBox { .. }) {
                    for (line, next) in lines.into_iter().rev() {
                        if self.current == line {
                            self.current = next.clone();
                        }
                        for n in self.nodes.values_mut() {
                            if n.next.as_ref() == Some(&line) {
                                n.next = Some(next.clone());
                            }
                        }
                    }
                }
                break;
            }
            let Some(next) = node.next.clone() else { break };
            match node.action {
                AtomicAction::BindActor { .. } => {}
                AtomicAction::DialogueLine { .. } => lines.push((cursor, next.clone())),
                _ => break,
            }
            cursor = next;
        }
        self.resume_choice = Some(intent);
    }
    pub fn new(graph: SceneGraph) -> Result<Self, GraphError> {
        validate_graph(&graph)?;
        Ok(Self {
            bindings: vec![],
            restoring: VecDeque::new(),
            resume_choice: None,
            current: graph.entry,
            nodes: graph
                .nodes
                .into_iter()
                .map(|node| (node.id.clone(), node))
                .collect(),
            status: SceneStatus::Running,
            pending: None,
            actors: BTreeMap::new(),
            refs: BTreeMap::new(),
            slots: BTreeMap::new(),
            operations: Default::default(),
            signals: VecDeque::new(),
            reserved: Vec::new(),
            borrowed: Vec::new(),
            last_choice: None,
            choice_committed: false,
            last_error: None,
            fault: false,
        })
    }

    pub fn status(&self) -> &SceneStatus {
        &self.status
    }
    pub fn last_choice(&self) -> Option<&str> {
        self.last_choice.as_deref()
    }
    pub(crate) fn accepts_choice(&self, value: &str) -> bool {
        matches!(&self.pending,Some(Pending::Choice{choices,..}) if choices.iter().any(|id|id==value))
    }
    pub(crate) fn current_node(&self) -> &str {
        &self.current
    }

    pub(crate) fn clear_last_error(&mut self) {
        self.last_error = None;
    }

    pub fn last_error(&self) -> Option<&str> {
        self.last_error.as_deref()
    }

    pub fn observe(&mut self, event: Observation) {
        if !matches!(self.status, SceneStatus::Running | SceneStatus::Waiting) {
            return;
        }
        match &event {
            Observation::OperationChanged { operation, status } => {
                self.update_status(operation, status.clone())
            }
            Observation::MessageBoxClosed { operation, choice } => {
                if let Some(item) = self.operations.get_mut(operation) {
                    item.choice.get_or_insert_with(|| choice.clone());
                }
            }
            Observation::SexLabSceneStarted {
                operation, scene, ..
            } if self.owns_sexlab_scene(operation, scene) => {
                self.update_status(operation, OperationStatus::Running)
            }
            Observation::SexLabSceneEnded {
                operation: Some(operation),
                scene,
                reason,
                ..
            } if self.owns_sexlab_scene(operation, scene) => {
                let status = match reason {
                    SexLabEndReason::Ended => OperationStatus::Ended,
                    SexLabEndReason::Completed => OperationStatus::Completed,
                    SexLabEndReason::Stopped => OperationStatus::Stopped,
                    SexLabEndReason::Interrupted => OperationStatus::Interrupted,
                    SexLabEndReason::ActorInvalid
                    | SexLabEndReason::Unknown
                    | SexLabEndReason::Failed => OperationStatus::Failed,
                };
                self.update_status(operation, status);
            }
            _ => {}
        }
        if self.signals.len() == 128 {
            self.signals.pop_front();
        }
        self.signals.push_back(event);
    }

    fn owns_sexlab_scene(&self, operation: &OperationId, scene: &SceneId) -> bool {
        self.operations
            .get(operation)
            .is_some_and(|op| op.sexlab_scene.as_ref() == Some(scene))
    }

    fn update_status(&mut self, operation: &OperationId, status: OperationStatus) {
        if let Some(item) = self.operations.get_mut(operation) {
            if !item.status.as_ref().is_some_and(terminal)
                && !(item.status == Some(OperationStatus::Running)
                    && status == OperationStatus::Accepted)
            {
                item.status = Some(status);
            }
        }
    }

    pub fn cancel(&mut self, host: &mut impl SceneHost) {
        if matches!(self.status, SceneStatus::Running | SceneStatus::Waiting) {
            self.finish(host, SceneStatus::Cancelled);
        }
    }

    /// Execute at most one node, or resume a waiting node. Clocks are supplied by the host.
    pub fn tick(&mut self, host: &mut impl SceneHost, elapsed_hours: f64) -> &SceneStatus {
        if !matches!(self.status, SceneStatus::Running | SceneStatus::Waiting) {
            return &self.status;
        }
        let elapsed = if elapsed_hours.is_finite() {
            elapsed_hours.max(0.0)
        } else {
            0.0
        };
        if let Some(id) = self.restoring.pop_front() {
            let mut node = self.nodes[&id].clone();
            // A restored placement must only reacquire its own remapped instance.
            if let AtomicAction::QuestNpc { target, .. } = &mut node.action {
                *target = None;
            }
            let target = self.current.clone();
            if let Err(reason) = self.execute(host, &node) {
                self.restoring.push_front(id);
                self.finish(host, SceneStatus::Failed(reason));
            }
            self.current = target;
            return &self.status;
        }
        let node = self.nodes[&self.current].clone();
        if let Some(mut pending) = self.pending.take() {
            match self.poll(host, &mut pending, elapsed) {
                None => self.pending = Some(pending),
                Some(Ok(())) => self.advance(node.next.as_deref()),
                Some(Err(error)) => {
                    if let Pending::Group { ids, .. } = &pending {
                        for id in ids {
                            self.abandon(host, id);
                        }
                    }
                    if let Pending::Operation { id, .. } | Pending::Choice { id, .. } = pending {
                        self.abandon(host, &id);
                    }
                    self.handle_error(host, &node, error);
                }
            }
        } else if let Err(error) = self.execute(host, &node) {
            self.handle_error(host, &node, error);
        }
        &self.status
    }

    fn cast<'a>(
        &mut self,
        host: &mut impl SceneHost,
        roles: impl Iterator<Item = (&'a String, &'a Vec<String>)>,
    ) -> Result<(), String> {
        let mut roles: Vec<_> = roles.collect();
        if roles
            .iter()
            .any(|(slot, _)| self.actors.contains_key(*slot))
        {
            return Err("guest slot in use".into());
        }
        roles.sort_by_key(|(_, v)| v.len());
        let mut held: Vec<(String, ActorId)> = vec![];
        for (slot, candidates) in roles {
            let Some(actor) = candidates.iter().find_map(|r| {
                host.bind_actor_ref(r, false).ok().filter(|a| {
                    !self.actors.values().any(|v| v == a)
                        && !held.iter().any(|(_, v)| v == a)
                        && host.guest_available(a)
                        && host.reserve_actor(a).is_ok()
                })
            }) else {
                for (_, actor) in held.into_iter().rev() {
                    host.release_actor(&actor);
                }
                return Err(format!("no eligible local guest: {slot}"));
            };
            held.push((slot.clone(), actor));
        }
        for (slot, actor) in held {
            self.reserved.push(actor.clone());
            self.borrowed.push(actor.clone());
            self.actors.insert(slot, actor);
        }
        Ok(())
    }
    fn parallel(
        &mut self,
        host: &mut impl SceneHost,
        lanes: &[ParallelLane],
        radius: f64,
        max_z: f64,
        seconds: f64,
    ) -> Result<Vec<OperationId>, String> {
        let mut actors = Vec::new();
        let mut commands = Vec::new();
        // Resolve every slot and reject aliases of the same live actor before dispatch.
        for lane in lanes {
            let actor = self.actor(&lane.actor_slot)?;
            if actors.contains(&actor)
                || self.borrowed.contains(&actor)
                || !self.reserved.contains(&actor)
            {
                return Err("parallel lanes require distinct reserved actors".into());
            }
            actors.push(actor.clone());
            let slot = lane.target_slot.as_deref().unwrap_or_default();
            commands.push(if lane.cue == "travel" {
                let target = self
                    .refs
                    .get(slot)
                    .ok_or("unbound parallel destination")?
                    .clone();
                if target == actor.0 {
                    return Err("travel targets itself".into());
                }
                HostCommand::Travel {
                    actor,
                    target,
                    radius,
                    max_z,
                    timeout_seconds: seconds,
                }
            } else {
                let target = lane
                    .target_slot
                    .as_ref()
                    .map(|s| self.actor(s).map(|a| a.0))
                    .transpose()?;
                if target.as_ref() == Some(&actor.0) {
                    return Err("stage targets itself".into());
                }
                HostCommand::Stage {
                    actor,
                    cue: lane.cue.clone(),
                    target,
                }
            });
        }
        let mut ids = Vec::new();
        for cmd in commands {
            let result = if matches!(cmd, HostCommand::Travel { .. }) {
                self.request(host, cmd).map(|id| ids.push(id))
            } else {
                dispatch_sync(host, cmd)
            };
            if let Err(e) = result {
                for id in &ids {
                    self.abandon(host, id);
                }
                return Err(e);
            }
        }
        Ok(ids)
    }
    fn execute(&mut self, host: &mut impl SceneHost, node: &SceneNode) -> Result<(), String> {
        match &node.action {
            AtomicAction::Parallel {
                lanes,
                radius,
                max_z,
                seconds,
            } => {
                let ids = self.parallel(host, lanes, *radius, *max_z, *seconds)?;
                if !ids.is_empty() {
                    return self.wait(Pending::Group {
                        ids,
                        remaining: 24.,
                    });
                }
            }
            AtomicAction::BindGuest { slot, candidates } => {
                self.cast(host, std::iter::once((slot, candidates)))?
            }
            AtomicAction::BindCast { roles } => self.cast(host, roles.iter())?,
            AtomicAction::QuestNpc {
                id,
                slot,
                target,
                allow_other_cell,
            } => {
                let actor = host.quest_npc(id, target.as_deref(), *allow_other_cell)?;
                self.actors.insert(slot.clone(), actor);
            }
            AtomicAction::BindActor {
                slot,
                reference,
                allow_other_cell,
            } => {
                let actor = match reference {
                    Some(reference) => host.bind_actor_ref(reference, *allow_other_cell)?,
                    None => host.bind_participant(slot)?,
                };
                self.actors.insert(slot.clone(), actor);
            }
            AtomicAction::Inventory {
                actor_slot,
                item,
                mode,
                count,
            } => host.inventory(&self.actor(actor_slot)?, item, mode, *count)?,
            AtomicAction::Position {
                actor_slot,
                target_slot,
                x,
                y,
            } => host.position(
                &self.actor(actor_slot)?,
                self.refs.get(target_slot).ok_or("missing marker")?,
                *x,
                *y,
            )?,
            AtomicAction::QuestSignal { signal } => host.signal(signal)?,
            AtomicAction::Encounter(spec) => {
                host.encounter(spec, &self.actors)?;
                return self.wait(Pending::Predicate {
                    predicate: "battle:ready".into(),
                    remaining: 8760.,
                });
            }
            AtomicAction::ReserveActor { actor_slot } => {
                let actor = self.actor(actor_slot)?;
                if !self.reserved.contains(&actor) {
                    host.reserve_actor(&actor)?;
                    self.reserved.push(actor);
                }
            }
            AtomicAction::ReleaseActor { actor_slot } => {
                let actor = self.actor(actor_slot)?;
                if let Some(index) = self.reserved.iter().position(|held| held == &actor) {
                    self.reserved.remove(index);
                    host.release_actor(&actor);
                }
            }
            AtomicAction::WaitUntil {
                predicate,
                timeout_hours,
            } => {
                if !host.evaluate_wait(predicate, &self.actors, &self.refs)? {
                    return self.wait(Pending::Predicate {
                        predicate: predicate.clone(),
                        remaining: *timeout_hours,
                    });
                }
            }
            AtomicAction::BindRef { slot, reference } => {
                self.refs.insert(slot.clone(), host.bind_ref(reference)?);
            }
            AtomicAction::Branch {
                predicate,
                if_true,
                if_false,
            } => {
                let available = match predicate.as_str() {
                    SEXLAB_AVAILABLE_PREDICATE => host.sexlab_capability().request_scene,
                    SEXLAB_STOP_AVAILABLE_PREDICATE => {
                        let capability = host.sexlab_capability();
                        capability.request_scene && capability.stop_owned_scene
                    }
                    _ if predicate.starts_with("location:")
                        || predicate.starts_with("near:")
                        || predicate.starts_with("stat:")
                        || predicate.starts_with("cell:") =>
                    {
                        host.evaluate_wait(predicate, &self.actors, &self.refs)?
                    }
                    _ => host.evaluate(predicate, self.last_choice())?,
                };
                self.advance(Some(if available { if_true } else { if_false }));
                return Ok(());
            }
            AtomicAction::Delay { game_hours } => return self.wait(Pending::Delay(*game_hours)),
            AtomicAction::WaitForObservation {
                observation,
                timeout_hours,
            } => {
                return self.wait(Pending::Signal {
                    name: observation.clone(),
                    remaining: *timeout_hours,
                });
            }
            AtomicAction::Notify { text } => {
                let text = host.resolve_text(text)?;
                dispatch_sync(host, HostCommand::Notify(text))?;
            }
            AtomicAction::DialogueLine {
                actor_slot,
                text,
                presentation,
                target_actor_slot,
                duration_seconds,
            } => {
                let actor = self.actor(actor_slot)?;
                let target = target_actor_slot
                    .as_deref()
                    .map(|slot| self.actor(slot))
                    .transpose()?;
                let text = host.resolve_text(text)?;
                if *presentation == DialoguePresentation::Notification {
                    dispatch_sync(host, HostCommand::Notify(text))?;
                } else {
                    return self.request_dialogue(
                        host,
                        HostCommand::Dialogue {
                            actor,
                            text,
                            target,
                            duration_seconds: *duration_seconds,
                        },
                    );
                }
            }
            AtomicAction::MessageBox {
                title,
                body,
                choices,
                timeout_hours,
            } => {
                self.last_choice = None;
                self.choice_committed = false;
                if self
                    .resume_choice
                    .as_ref()
                    .is_some_and(|(id, _)| *id == node.id)
                {
                    let (_, choice) = self.resume_choice.take().unwrap();
                    if !choices.iter().any(|c| c.id == choice) {
                        return Err("saved choice no longer exists".into());
                    }
                    self.last_choice = Some(choice);
                    self.advance(node.next.as_deref());
                    return Ok(());
                }
                let title = host.resolve_text(title)?;
                let body = host.resolve_text(body)?;
                let labels = choices
                    .iter()
                    .map(|c| Ok((c.id.clone(), host.resolve_text(&c.text)?)))
                    .collect::<Result<_, String>>()?;
                let id = self.request(
                    host,
                    HostCommand::MessageBox {
                        title,
                        body,
                        choices: labels,
                    },
                )?;
                return self.wait(Pending::Choice {
                    id,
                    choices: choices.iter().map(|c| c.id.clone()).collect(),
                    remaining: *timeout_hours,
                });
            }
            AtomicAction::Stage {
                actor_slot,
                cue,
                target_slot,
            } => {
                let actor = self.actor(actor_slot)?;
                if !self.reserved.contains(&actor) {
                    return Err("stage requires reserve_actor".into());
                }
                let target = target_slot
                    .as_ref()
                    .map(|s| {
                        if cue == "sit" {
                            self.refs
                                .get(s)
                                .cloned()
                                .ok_or_else(|| format!("unbound seat {s}"))
                        } else {
                            self.actor(s).map(|a| a.0)
                        }
                    })
                    .transpose()?;
                dispatch_sync(
                    host,
                    HostCommand::Stage {
                        actor,
                        cue: cue.clone(),
                        target,
                    },
                )?;
            }
            AtomicAction::MoveWithinCell {
                actor_slot,
                target_slot,
            } => {
                let actor = self.actor(actor_slot)?;
                let target = self
                    .refs
                    .get(target_slot)
                    .ok_or_else(|| format!("unbound target: {target_slot}"))?
                    .clone();
                dispatch_sync(host, HostCommand::MoveWithinCell { actor, target })?;
            }
            AtomicAction::RequestTravel {
                actor_slot,
                target_slot,
                operation_slot,
                radius,
                max_z,
                timeout_seconds,
            } => {
                let actor = self.actor(actor_slot)?;
                if self.borrowed.contains(&actor) {
                    return Err("travel not permitted for a borrowed guest".into());
                }
                let target = self
                    .refs
                    .get(target_slot)
                    .ok_or_else(|| format!("unbound target: {target_slot}"))?
                    .clone();
                self.request_in_slot(
                    host,
                    operation_slot,
                    HostCommand::Travel {
                        actor,
                        target,
                        radius: radius.unwrap_or(240.0),
                        max_z: max_z.unwrap_or(120.0),
                        timeout_seconds: timeout_seconds.unwrap_or(180.0),
                    },
                )?;
            }
            AtomicAction::RequestSexLabScene {
                scene,
                actor_slots,
                operation_slot,
            } => {
                if !host.sexlab_capability().request_scene {
                    return Err("SexLab scene requests are unsupported".into());
                }
                let actors = actor_slots
                    .iter()
                    .map(|slot| self.actor(slot))
                    .collect::<Result<Vec<_>, _>>()?;
                if actors.iter().any(|a| self.borrowed.contains(a)) {
                    return Err("guest is dialogue only".into());
                }
                if actors
                    .iter()
                    .map(|actor| &actor.0)
                    .collect::<BTreeSet<_>>()
                    .len()
                    != actors.len()
                {
                    return Err("SexLab scene requires distinct actors".into());
                }
                self.request_in_slot(
                    host,
                    operation_slot,
                    HostCommand::RequestSexLab {
                        scene: scene.clone(),
                        actors,
                    },
                )?;
            }
            AtomicAction::StopOwnedSexLabScene { operation_slot } => {
                let id = self
                    .slots
                    .get(operation_slot)
                    .ok_or_else(|| format!("unbound operation: {operation_slot}"))?;
                let op = self.operations.get_mut(id).unwrap();
                if op.sexlab_scene.is_none() {
                    return Err(format!("not an owned SexLab operation: {operation_slot}"));
                }
                if !op.stop_requested && !op.status.as_ref().is_some_and(terminal) {
                    if !host.sexlab_capability().stop_owned_scene {
                        return Err("stopping owned SexLab scenes is unsupported".into());
                    }
                    // Stop is not a new operation. Never cancel an ID returned by a malformed reply.
                    if host.dispatch(HostCommand::StopOwnedSexLab {
                        operation: id.clone(),
                    })? != HostReply::Completed
                    {
                        return Err("expected stop request acknowledgment".into());
                    }
                    op.stop_requested = true;
                }
            }
            AtomicAction::WaitOperation {
                operation_slot,
                status,
                timeout_hours,
            } => {
                let id = self
                    .slots
                    .get(operation_slot)
                    .ok_or_else(|| format!("unbound operation: {operation_slot}"))?
                    .clone();
                return self.wait(Pending::Operation {
                    id,
                    expected: status.clone(),
                    remaining: *timeout_hours,
                });
            }
            AtomicAction::PlaceResource {
                definition,
                slot,
                target_slot,
            } => {
                let target = self
                    .refs
                    .get(target_slot)
                    .ok_or_else(|| format!("unbound target: {target_slot}"))?;
                if let Some(actor) = host.place_resource(definition, slot, target)? {
                    self.actors.insert(slot.clone(), actor);
                }
            }
            AtomicAction::CommitState { changes } => {
                dispatch_sync(
                    host,
                    HostCommand::CommitState {
                        node: node.id.clone(),
                        choice: (!self.choice_committed)
                            .then(|| self.last_choice.clone())
                            .flatten(),
                        changes: changes.clone(),
                    },
                )?;
                self.choice_committed = true;
            }
            AtomicAction::End { result } => {
                self.finish(host, SceneStatus::Completed(result.clone()));
                return Ok(());
            }
        }
        if matches!(
            node.action,
            AtomicAction::BindActor { .. }
                | AtomicAction::QuestNpc { .. }
                | AtomicAction::BindGuest { .. }
                | AtomicAction::BindCast { .. }
                | AtomicAction::BindRef { .. }
                | AtomicAction::ReserveActor { .. }
                | AtomicAction::ReleaseActor { .. }
                | AtomicAction::PlaceResource { .. }
        ) {
            self.bindings.retain(|id| id != &node.id);
            self.bindings.push(node.id.clone());
        }
        self.advance(node.next.as_deref());
        Ok(())
    }

    fn poll(
        &mut self,
        host: &impl SceneHost,
        wait: &mut Pending,
        elapsed: f64,
    ) -> Option<Result<(), String>> {
        match wait {
            Pending::Interrupted => Some(Err("live operation interrupted by load".into())),
            Pending::Group { ids, remaining } => {
                let mut done = true;
                for id in ids {
                    match self.operations[id].status.as_ref() {
                        Some(OperationStatus::Completed) => (),
                        Some(s) if terminal(s) => {
                            return Some(Err(format!("parallel lane failed: {s:?}")));
                        }
                        _ => done = false,
                    }
                }
                if done {
                    Some(Ok(()))
                } else {
                    timeout(remaining, elapsed)
                }
            }
            Pending::Predicate {
                predicate,
                remaining,
            } => match host.evaluate_wait(predicate, &self.actors, &self.refs) {
                Ok(true) => Some(Ok(())),
                Ok(false) => timeout(remaining, elapsed),
                Err(error) => Some(Err(error)),
            },
            Pending::Delay(remaining) => expired(remaining, elapsed).then_some(Ok(())),
            Pending::Signal { name, remaining } => {
                if let Some(index) = self
                    .signals
                    .iter()
                    .position(|e| observation_name(e) == name)
                {
                    self.signals.remove(index);
                    Some(Ok(()))
                } else {
                    remaining.as_mut().and_then(|t| timeout(t, elapsed))
                }
            }
            Pending::Operation {
                id,
                expected,
                remaining,
            } => match self.operations[id].status.as_ref() {
                Some(status) if status == expected => Some(Ok(())),
                Some(status) if terminal(status) => {
                    Some(Err(format!("unexpected operation result: {status:?}")))
                }
                _ => timeout(remaining, elapsed),
            },
            Pending::Choice {
                id,
                choices,
                remaining,
            } => {
                let op = &self.operations[id];
                match &op.choice {
                    Some(Some(choice)) if choices.contains(choice) => {
                        self.fault = false;
                        self.last_choice = Some(choice.clone());
                        self.operations.get_mut(id).unwrap().status =
                            Some(OperationStatus::Completed);
                        Some(Ok(()))
                    }
                    Some(None) => {
                        self.operations.get_mut(id).unwrap().status =
                            Some(OperationStatus::Cancelled);
                        Some(Err("message box dismissed".into()))
                    }
                    Some(Some(_)) => Some(Err("invalid message box choice".into())),
                    None if matches!(
                        op.status,
                        Some(OperationStatus::Failed | OperationStatus::Cancelled)
                    ) =>
                    {
                        Some(Err("message box failed".into()))
                    }
                    None => timeout(remaining, elapsed),
                }
            }
        }
    }

    fn actor(&self, slot: &str) -> Result<ActorId, String> {
        self.actors
            .get(slot)
            .cloned()
            .ok_or_else(|| format!("unbound actor: {slot}"))
    }
    fn request_dialogue(
        &mut self,
        host: &mut impl SceneHost,
        command: HostCommand,
    ) -> Result<(), String> {
        let operation = self.request(host, command)?;
        self.wait(Pending::Operation {
            id: operation,
            expected: OperationStatus::Completed,
            remaining: 1.0,
        })
    }

    fn request(
        &mut self,
        host: &mut impl SceneHost,
        command: HostCommand,
    ) -> Result<OperationId, String> {
        if self.operations.len() >= 128 {
            return Err("operation limit reached".into());
        }
        let sexlab_scene = match &command {
            HostCommand::RequestSexLab { scene, .. } => Some(SceneId(scene.clone())),
            _ => None,
        };
        // The host must queue callbacks until the accepted ID has been registered here.
        let HostReply::Accepted(id) = host.dispatch(command)? else {
            return Err("expected an operation ID".into());
        };
        if self.operations.contains_key(&id) {
            return Err("duplicate operation ID".into());
        }
        self.operations.insert(
            id.clone(),
            Operation {
                status: Some(OperationStatus::Accepted),
                choice: None,
                sexlab_scene,
                stop_requested: false,
            },
        );
        Ok(id)
    }
    fn request_in_slot(
        &mut self,
        host: &mut impl SceneHost,
        slot: &str,
        command: HostCommand,
    ) -> Result<(), String> {
        if self.slots.contains_key(slot) {
            return Err(format!("operation slot already in use: {slot}"));
        }
        let id = self.request(host, command)?;
        self.slots.insert(slot.into(), id);
        Ok(())
    }
    fn wait(&mut self, pending: Pending) -> Result<(), String> {
        self.pending = Some(pending);
        self.status = SceneStatus::Waiting;
        Ok(())
    }
    fn advance(&mut self, target: Option<&str>) {
        self.current = target.expect("validated transition").into();
        self.status = SceneStatus::Running;
    }
    fn handle_error(&mut self, host: &mut impl SceneHost, node: &SceneNode, error: String) {
        if let AtomicAction::Parallel { lanes, .. } = &node.action {
            for lane in lanes {
                if let Some(actor) = self.actors.get(&lane.actor_slot)
                    && let Some(i) = self.reserved.iter().position(|a| a == actor)
                {
                    host.release_actor(&self.reserved.remove(i));
                }
            }
        }
        self.fault = error != "message box dismissed";
        self.last_error = Some(error.clone());
        if let Some(target) = &node.on_error {
            self.advance(Some(target));
        } else {
            self.finish(host, SceneStatus::Failed(error));
        }
    }
    fn abandon(&mut self, host: &mut impl SceneHost, id: &OperationId) {
        let op = self.operations.get_mut(id).unwrap();
        if !op.status.as_ref().is_some_and(terminal) {
            host.cancel_operation(id);
            op.status = Some(OperationStatus::Cancelled);
        }
    }
    fn finish(&mut self, host: &mut impl SceneHost, status: SceneStatus) {
        for (id, op) in &mut self.operations {
            if !op.status.as_ref().is_some_and(terminal) {
                host.cancel_operation(id);
                op.status = Some(OperationStatus::Interrupted);
            }
        }
        self.pending = None;
        self.signals.clear();
        for actor in self.reserved.drain(..) {
            host.release_actor(&actor);
        }
        self.status = match host.release_scene_resources() {
            Ok(()) => status,
            Err(error) => {
                let reason = format!("scene resource cleanup failed: {error}");
                self.last_error = Some(reason.clone());
                SceneStatus::Failed(reason)
            }
        };
    }
}

fn dispatch_sync(host: &mut impl SceneHost, command: HostCommand) -> Result<(), String> {
    match host.dispatch(command)? {
        HostReply::Completed => Ok(()),
        HostReply::Accepted(id) => {
            host.cancel_operation(&id);
            Err("expected synchronous completion".into())
        }
    }
}
fn terminal(status: &OperationStatus) -> bool {
    matches!(
        status,
        OperationStatus::Ended
            | OperationStatus::Completed
            | OperationStatus::Failed
            | OperationStatus::Cancelled
            | OperationStatus::Stopped
            | OperationStatus::Interrupted
            | OperationStatus::Stuck
            | OperationStatus::TimedOut
    )
}
fn expired(remaining: &mut f64, elapsed: f64) -> bool {
    *remaining -= elapsed;
    *remaining <= 0.0
}
fn timeout(remaining: &mut f64, elapsed: f64) -> Option<Result<(), String>> {
    expired(remaining, elapsed).then(|| Err("timeout".into()))
}

const SIGNALS: &[&str] = &[
    "core:actor.cell_changed",
    "core:actor.location_changed",
    "core:operation.changed",
    "core:message_box.closed",
    "sexlab:scene_started",
    "sexlab:scene_ended",
];
pub fn observation_name(event: &Observation) -> &'static str {
    match event {
        Observation::ActorCellChanged { .. } => SIGNALS[0],
        Observation::ActorLocationChanged { .. } => SIGNALS[1],
        Observation::OperationChanged { .. } => SIGNALS[2],
        Observation::MessageBoxClosed { .. } => SIGNALS[3],
        Observation::SexLabSceneStarted { .. } => SIGNALS[4],
        Observation::SexLabSceneEnded { .. } => SIGNALS[5],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    struct MockHost {
        next: Cell<u32>,
        commands: Vec<HostCommand>,
        arrived: bool,
        held: Vec<ActorId>,
        sexlab: SexLabCapability,
        sexlab_request_error: Option<&'static str>,
    }

    impl MockHost {
        fn new() -> Self {
            Self {
                next: Cell::new(0),
                commands: Vec::new(),
                arrived: false,
                held: Vec::new(),
                sexlab: SexLabCapability::default(),
                sexlab_request_error: None,
            }
        }

        fn with_sexlab() -> Self {
            Self {
                sexlab: SexLabCapability {
                    request_scene: true,
                    stop_owned_scene: true,
                },
                ..Self::new()
            }
        }
    }

    impl SceneHost for MockHost {
        fn guest_available(&self, a: &ActorId) -> bool {
            a.0.ends_with(":20") || a.0.ends_with(":30")
        }
        fn sexlab_capability(&self) -> SexLabCapability {
            self.sexlab
        }

        fn dispatch(&mut self, command: HostCommand) -> Result<HostReply, String> {
            self.commands.push(command);
            if matches!(
                self.commands.last(),
                Some(HostCommand::RequestSexLab { .. })
            ) {
                if let Some(error) = self.sexlab_request_error {
                    return Err(error.into());
                }
            }
            let id = self.next.get() + 1;
            self.next.set(id);
            match self.commands.last().unwrap() {
                HostCommand::MessageBox { .. }
                | HostCommand::Dialogue { .. }
                | HostCommand::Travel { .. }
                | HostCommand::RequestSexLab { .. } => {
                    Ok(HostReply::Accepted(OperationId(format!("op-{id}"))))
                }
                _ => Ok(HostReply::Completed),
            }
        }
        fn cancel_operation(&mut self, operation: &OperationId) {
            self.commands
                .push(HostCommand::Notify(format!("cancel:{operation:?}")));
        }
        fn reserve_actor(&mut self, actor: &ActorId) -> Result<(), String> {
            if self.held.contains(actor) {
                return Err("already reserved".into());
            }
            self.held.push(actor.clone());
            Ok(())
        }
        fn release_actor(&mut self, actor: &ActorId) {
            self.held.retain(|held| held != actor);
        }
        fn evaluate_wait(
            &self,
            predicate: &str,
            _: &BTreeMap<String, ActorId>,
            _: &BTreeMap<String, String>,
        ) -> Result<bool, String> {
            Ok(predicate == "arrived" && self.arrived)
        }
        fn evaluate(&self, predicate: &str, last_choice: Option<&str>) -> Result<bool, String> {
            Ok(predicate == "choice:continue" && last_choice == Some("continue"))
        }
        fn resolve_text(&self, text: &TextRef) -> Result<String, String> {
            Ok(text.key.clone())
        }
        fn bind_actor(&self, slot: &str) -> Result<ActorId, String> {
            Ok(ActorId(slot.into()))
        }
        fn bind_ref(&self, reference: &str) -> Result<String, String> {
            Ok(reference.into())
        }
    }

    #[test]
    fn cast_reserves_distinct_roles_or_rolls_back_before_fallback() {
        for (second, count) in [("Mod.esm:20", 0), ("Mod.esm:30", 2)] {
            let graph:SceneGraph=serde_json::from_value(serde_json::json!({"id":"demo:cast","entry":"cast","nodes":[
                {"id":"cast","action":{"type":"bind_cast","data":{"roles":{"a":["Mod.esm:20"],"b":[second]}}},"next":"wait","on_error":"alone"},
                {"id":"wait","action":{"type":"delay","data":{"game_hours":1}},"next":"end"},
                {"id":"alone","action":{"type":"end","data":{"result":"alone"}}},
                {"id":"end","action":{"type":"end","data":{"result":"done"}}}]})).unwrap();
            let mut runner = SceneRunner::new(graph.clone()).unwrap();
            let mut host = MockHost::new();
            runner.tick(&mut host, 0.);
            assert_eq!(host.held.len(), count);
            assert_eq!(runner.actors.len(), count);
            assert_eq!(
                runner.current_node(),
                if count == 0 { "alone" } else { "wait" }
            );
            let checkpoint = runner.checkpoint();
            runner.cancel(&mut host);
            assert!(host.held.is_empty());
            if count > 0 {
                assert_eq!(checkpoint.bindings, vec!["cast"]);
                let mut resumed = SceneRunner::new(graph).unwrap();
                resumed.restore_checkpoint(checkpoint).unwrap();
                resumed.tick(&mut host, 0.);
                assert_eq!(host.held.len(), 2);
                resumed.cancel(&mut host);
                assert!(host.held.is_empty());
            }
        }
    }
    #[test]
    fn guest_fallback_is_reserved_then_released() {
        let graph=serde_json::from_value(serde_json::json!({"id":"demo:guest","entry":"guest","nodes":[
            {"id":"guest","action":{"type":"bind_guest","data":{"slot":"friend","candidates":["Mod.esm:10","Mod.esm:20"]}},"next":"wait"},
            {"id":"wait","action":{"type":"delay","data":{"game_hours":1}},"next":"end"},
            {"id":"end","action":{"type":"end","data":{"result":"done"}}}]})).unwrap();
        let mut runner = SceneRunner::new(graph).unwrap();
        let mut host = MockHost::new();
        runner.tick(&mut host, 0.);
        assert_eq!(host.held, vec![ActorId("Mod.esm:20".into())]);
        runner.cancel(&mut host);
        assert!(host.held.is_empty());
    }
    #[test]
    fn stage_requires_reservation_and_releases_it() {
        for reserve in [true, false] {
            let mut graph:SceneGraph=serde_json::from_value(serde_json::json!({
                "id":"demo:face","entry":"actor","nodes":[
                {"id":"actor","action":{"type":"bind_actor","data":{"slot":"guest"}},"next":"target"},
                {"id":"target","action":{"type":"bind_actor","data":{"slot":"subject"}},"next":"hold"},
                {"id":"hold","action":{"type":"reserve_actor","data":{"actor_slot":"guest"}},"next":"turn"},
                {"id":"turn","action":{"type":"stage","data":{"actor_slot":"guest","cue":"face","target_slot":"subject"}},"next":"end"},
                {"id":"end","action":{"type":"end","data":{"result":"done"}}}]
            })).unwrap();
            if !reserve {
                graph.nodes.remove(2);
                graph.nodes[1].next = Some("turn".into());
            }
            let mut runner = SceneRunner::new(graph).unwrap();
            let mut host = MockHost::new();
            for _ in 0..6 {
                runner.tick(&mut host, 0.);
            }
            assert_eq!(
                host.commands
                    .iter()
                    .any(|x| matches!(x, HostCommand::Stage { .. })),
                reserve
            );
            assert!(host.held.is_empty());
        }
    }
    #[test]
    fn greeting_graph_success_dismissal_timeout_and_duplicate_reply() {
        let graph: SceneGraph = serde_json::from_str(include_str!(
            "../../../examples/author.example/graphs/greeting.json"
        ))
        .unwrap();
        for (signal, choice, expected) in [
            (true, Some("continue"), "greeted"),
            (true, None, "skipped"),
            (false, None, "skipped"),
        ] {
            let mut runner = SceneRunner::new(graph.clone()).unwrap();
            let mut host = MockHost::new();
            runner.tick(&mut host, 0.0);
            if signal {
                runner.observe(Observation::ActorCellChanged {
                    actor: ActorId("player".into()),
                    from: None,
                    to: "test".into(),
                });
                for _ in 0..3 {
                    runner.tick(&mut host, 0.0);
                }
                assert_eq!(runner.status(), &SceneStatus::Waiting);
                runner.observe(Observation::OperationChanged {
                    operation: OperationId("unrelated".into()),
                    status: OperationStatus::Completed,
                });
                assert_eq!(runner.tick(&mut host, 0.0), &SceneStatus::Waiting);
                assert_eq!(host.commands.len(), 1);
                runner.observe(Observation::OperationChanged {
                    operation: OperationId("op-1".into()),
                    status: OperationStatus::Completed,
                });
                runner.tick(&mut host, 0.0);
                runner.tick(&mut host, 0.0);
                let operation = OperationId("op-2".into());
                runner.observe(Observation::MessageBoxClosed {
                    operation: operation.clone(),
                    choice: choice.map(str::to_owned),
                });
                runner.observe(Observation::MessageBoxClosed {
                    operation,
                    choice: Some("leave".into()),
                });
            }
            for _ in 0..8 {
                runner.tick(&mut host, 1.0);
            }
            assert_eq!(runner.status(), &SceneStatus::Completed(expected.into()));
            assert_eq!(
                host.commands
                    .iter()
                    .filter(|c| matches!(c, HostCommand::MessageBox { .. }))
                    .count(),
                usize::from(signal)
            );
        }
    }

    #[test]
    fn wait_until_skips_wait_if_already_arrived_and_cancellation_releases_actor() {
        for arrived in [true, false] {
            let scene = graph(vec![
                (
                    "bind",
                    AtomicAction::BindActor {
                        slot: "a".into(),
                        reference: None,
                        allow_other_cell: false,
                    },
                    Some("reserve"),
                ),
                (
                    "reserve",
                    AtomicAction::ReserveActor {
                        actor_slot: "a".into(),
                    },
                    Some("wait"),
                ),
                (
                    "wait",
                    AtomicAction::WaitUntil {
                        predicate: "arrived".into(),
                        timeout_hours: 1.0,
                    },
                    Some("release"),
                ),
                (
                    "release",
                    AtomicAction::ReleaseActor {
                        actor_slot: "a".into(),
                    },
                    Some("end"),
                ),
                (
                    "end",
                    AtomicAction::End {
                        result: "done".into(),
                    },
                    None,
                ),
            ]);
            let mut host = MockHost::new();
            host.arrived = arrived;
            let mut runner = SceneRunner::new(scene).unwrap();
            runner.tick(&mut host, 0.0);
            runner.tick(&mut host, 0.0);
            assert_eq!(host.held, vec![ActorId("a".into())]);
            runner.tick(&mut host, 0.0);
            if arrived {
                assert_eq!(runner.status(), &SceneStatus::Running);
                runner.tick(&mut host, 0.0);
                assert!(host.held.is_empty());
                runner.tick(&mut host, 0.0);
                assert_eq!(runner.status(), &SceneStatus::Completed("done".into()));
            } else {
                assert_eq!(runner.status(), &SceneStatus::Waiting);
                runner.cancel(&mut host);
                assert_eq!(runner.status(), &SceneStatus::Cancelled);
            }
            assert!(host.held.is_empty());
        }
    }

    #[test]
    fn rejects_unreachable_and_immediate_cycles() {
        let mut scene = graph(vec![
            ("a", AtomicAction::Delay { game_hours: 0.0 }, Some("b")),
            ("b", AtomicAction::Delay { game_hours: 0.0 }, Some("a")),
        ]);
        assert!(validate_graph(&scene).unwrap_err().0.contains("cycle"));
        scene.nodes[1].action = AtomicAction::Delay { game_hours: 1.0 };
        assert!(validate_graph(&scene).is_ok());
        scene.nodes.push(SceneNode {
            id: "orphan".into(),
            action: AtomicAction::End {
                result: "end".into(),
            },
            next: None,
            on_error: None,
        });
        assert!(
            validate_graph(&scene)
                .unwrap_err()
                .0
                .contains("unreachable")
        );
    }

    fn text(key: &str) -> TextRef {
        TextRef {
            owner: "test".into(),
            key: key.into(),
            args: Default::default(),
        }
    }
    fn graph(actions: Vec<(&str, AtomicAction, Option<&str>)>) -> SceneGraph {
        SceneGraph {
            id: "test:graph".into(),
            entry: actions[0].0.into(),
            nodes: actions
                .into_iter()
                .map(|(id, action, next)| SceneNode {
                    id: id.into(),
                    action,
                    next: next.map(str::to_owned),
                    on_error: None,
                })
                .collect(),
        }
    }

    #[test]
    fn message_box_choice_advances_and_preserves_choice() {
        let scene = graph(vec![
            (
                "ask",
                AtomicAction::MessageBox {
                    title: text("title"),
                    body: text("body"),
                    choices: vec![Choice {
                        id: "continue".into(),
                        text: text("continue"),
                    }],
                    timeout_hours: 1.0,
                },
                Some("end"),
            ),
            (
                "end",
                AtomicAction::End {
                    result: "done".into(),
                },
                None,
            ),
        ]);
        let mut runner = SceneRunner::new(scene).unwrap();
        let mut host = MockHost::new();
        assert_eq!(runner.tick(&mut host, 0.0), &SceneStatus::Waiting);
        runner.observe(Observation::MessageBoxClosed {
            operation: OperationId("op-1".into()),
            choice: Some("continue".into()),
        });
        assert_eq!(runner.tick(&mut host, 0.0), &SceneStatus::Running);
        assert_eq!(runner.last_choice(), Some("continue"));
        assert_eq!(
            runner.tick(&mut host, 0.0),
            &SceneStatus::Completed("done".into())
        );
    }

    #[test]
    fn sexlab_end_signal_completes_only_owned_operation() {
        let scene = graph(vec![
            (
                "start",
                AtomicAction::RequestSexLabScene {
                    scene: "author.example:scene".into(),
                    actor_slots: vec!["a".into()],
                    operation_slot: "sex".into(),
                },
                Some("wait"),
            ),
            (
                "wait",
                AtomicAction::WaitOperation {
                    operation_slot: "sex".into(),
                    status: OperationStatus::Completed,
                    timeout_hours: 1.0,
                },
                Some("end"),
            ),
            (
                "end",
                AtomicAction::End {
                    result: "scene_done".into(),
                },
                None,
            ),
        ]);
        let mut runner = SceneRunner::new(scene).unwrap();
        let mut host = MockHost::with_sexlab();
        assert_eq!(
            runner.tick(&mut host, 0.0),
            &SceneStatus::Failed("unbound actor: a".into())
        );
        // A fresh run demonstrates the callback path after binding.
        let scene = graph(vec![
            (
                "bind",
                AtomicAction::BindActor {
                    slot: "a".into(),
                    reference: None,
                    allow_other_cell: false,
                },
                Some("start"),
            ),
            (
                "start",
                AtomicAction::RequestSexLabScene {
                    scene: "author.example:scene".into(),
                    actor_slots: vec!["a".into()],
                    operation_slot: "sex".into(),
                },
                Some("wait"),
            ),
            (
                "wait",
                AtomicAction::WaitOperation {
                    operation_slot: "sex".into(),
                    status: OperationStatus::Completed,
                    timeout_hours: 1.0,
                },
                Some("end"),
            ),
            (
                "end",
                AtomicAction::End {
                    result: "scene_done".into(),
                },
                None,
            ),
        ]);
        let mut runner = SceneRunner::new(scene).unwrap();
        assert_eq!(runner.tick(&mut host, 0.0), &SceneStatus::Running);
        assert_eq!(runner.tick(&mut host, 0.0), &SceneStatus::Running);
        assert_eq!(runner.tick(&mut host, 0.0), &SceneStatus::Waiting);
        runner.observe(Observation::SexLabSceneEnded {
            operation: Some(OperationId("op-1".into())),
            scene: SceneId("author.example:scene".into()),
            actors: vec![ActorId("a".into())],
            reason: SexLabEndReason::Completed,
        });
        assert_eq!(runner.tick(&mut host, 0.0), &SceneStatus::Running);
        assert_eq!(
            runner.tick(&mut host, 0.0),
            &SceneStatus::Completed("scene_done".into())
        );
    }

    fn sexlab_request() -> AtomicAction {
        AtomicAction::RequestSexLabScene {
            scene: "author.example:scene".into(),
            actor_slots: vec!["a".into()],
            operation_slot: "sex".into(),
        }
    }

    fn end(result: &str) -> AtomicAction {
        AtomicAction::End {
            result: result.into(),
        }
    }

    #[test]
    fn sexlab_capability_routes_to_fallback_and_failed_requests_take_error_edge() {
        let mut scene = graph(vec![
            (
                "branch",
                AtomicAction::Branch {
                    predicate: SEXLAB_AVAILABLE_PREDICATE.into(),
                    if_true: "bind".into(),
                    if_false: "fallback".into(),
                },
                None,
            ),
            (
                "bind",
                AtomicAction::BindActor {
                    slot: "a".into(),
                    reference: None,
                    allow_other_cell: false,
                },
                Some("request"),
            ),
            ("request", sexlab_request(), Some("enabled")),
            ("enabled", end("enabled"), None),
            ("fallback", end("fallback"), None),
        ]);
        scene.nodes[2].on_error = Some("fallback".into());
        for (available, error, expected, requests) in [
            (false, None, "fallback", 0),
            (true, None, "enabled", 1),
            (true, Some("busy"), "fallback", 1),
            (true, Some("rejected"), "fallback", 1),
        ] {
            let mut host = MockHost::new();
            host.sexlab.request_scene = available;
            host.sexlab_request_error = error;
            let mut runner = SceneRunner::new(scene.clone()).unwrap();
            for _ in 0..4 {
                runner.tick(&mut host, 0.0);
            }
            assert_eq!(runner.status(), &SceneStatus::Completed(expected.into()));
            assert_eq!(runner.last_error(), error);
            assert_eq!(
                host.commands
                    .iter()
                    .filter(|cmd| matches!(cmd, HostCommand::RequestSexLab { .. }))
                    .count(),
                requests
            );
        }

        scene.entry = "bind".into();
        scene.nodes.remove(0);
        let mut host = MockHost::new();
        let mut runner = SceneRunner::new(scene).unwrap();
        for _ in 0..3 {
            runner.tick(&mut host, 0.0);
        }
        assert_eq!(runner.status(), &SceneStatus::Completed("fallback".into()));
        assert_eq!(
            runner.last_error(),
            Some("SexLab scene requests are unsupported")
        );
        assert!(host.commands.is_empty());
    }

    #[test]
    fn sexlab_stop_is_owned_idempotent_and_waits_for_terminal_callback() {
        let stop = AtomicAction::StopOwnedSexLabScene {
            operation_slot: "sex".into(),
        };
        let scene = graph(vec![
            (
                "bind",
                AtomicAction::BindActor {
                    slot: "a".into(),
                    reference: None,
                    allow_other_cell: false,
                },
                Some("request"),
            ),
            ("request", sexlab_request(), Some("stop")),
            ("stop", stop.clone(), Some("repeat")),
            ("repeat", stop, Some("wait")),
            (
                "wait",
                AtomicAction::WaitOperation {
                    operation_slot: "sex".into(),
                    status: OperationStatus::Stopped,
                    timeout_hours: 1.0,
                },
                Some("end"),
            ),
            ("end", end("stopped"), None),
        ]);
        let mut runner = SceneRunner::new(scene.clone()).unwrap();
        let mut host = MockHost::with_sexlab();
        runner.tick(&mut host, 0.0);
        runner.tick(&mut host, 0.0);
        let id = OperationId("op-1".into());
        let scene_id = SceneId("author.example:scene".into());
        let end_event = |operation, scene, reason| Observation::SexLabSceneEnded {
            operation,
            scene,
            actors: vec![ActorId("a".into())],
            reason,
        };
        assert_eq!(
            runner.operations[&id].status,
            Some(OperationStatus::Accepted)
        );
        runner.observe(Observation::SexLabSceneStarted {
            operation: id.clone(),
            scene: scene_id.clone(),
            actors: vec![ActorId("a".into())],
        });
        assert_eq!(
            runner.operations[&id].status,
            Some(OperationStatus::Running)
        );
        runner.tick(&mut host, 0.0);
        runner.tick(&mut host, 0.0);
        runner.tick(&mut host, 0.0);
        assert_eq!(
            host.commands[1..],
            [HostCommand::StopOwnedSexLab {
                operation: id.clone()
            }]
        );
        for (operation, wrong_scene) in [
            (None, scene_id.clone()),
            (Some(OperationId("external".into())), scene_id.clone()),
            (Some(id.clone()), SceneId("another-scene".into())),
        ] {
            runner.observe(end_event(operation, wrong_scene, SexLabEndReason::Stopped));
            assert_eq!(runner.tick(&mut host, 0.0), &SceneStatus::Waiting);
        }
        runner.observe(end_event(
            Some(id.clone()),
            scene_id.clone(),
            SexLabEndReason::Stopped,
        ));
        runner.observe(end_event(Some(id), scene_id, SexLabEndReason::Completed));
        runner.tick(&mut host, 0.0);
        assert_eq!(
            runner.tick(&mut host, 0.0),
            &SceneStatus::Completed("stopped".into())
        );
        assert_eq!(host.commands.len(), 2);

        let mut host = MockHost::with_sexlab();
        host.sexlab.stop_owned_scene = false;
        let mut runner = SceneRunner::new(scene).unwrap();
        runner.tick(&mut host, 0.0);
        runner.tick(&mut host, 0.0);
        assert_eq!(
            runner.tick(&mut host, 0.0),
            &SceneStatus::Failed("stopping owned SexLab scenes is unsupported".into())
        );
        assert!(
            !host
                .commands
                .iter()
                .any(|cmd| matches!(cmd, HostCommand::StopOwnedSexLab { .. }))
        );
    }

    #[test]
    fn sexlab_stop_and_callbacks_cannot_use_a_travel_slot() {
        let scene = graph(vec![
            (
                "bind",
                AtomicAction::BindActor {
                    slot: "a".into(),
                    reference: None,
                    allow_other_cell: false,
                },
                Some("target"),
            ),
            (
                "target",
                AtomicAction::BindRef {
                    slot: "target".into(),
                    reference: "marker".into(),
                },
                Some("travel"),
            ),
            (
                "travel",
                AtomicAction::RequestTravel {
                    actor_slot: "a".into(),
                    target_slot: "target".into(),
                    operation_slot: "travel".into(),
                    radius: None,
                    max_z: None,
                    timeout_seconds: None,
                },
                Some("stop"),
            ),
            (
                "stop",
                AtomicAction::StopOwnedSexLabScene {
                    operation_slot: "travel".into(),
                },
                Some("end"),
            ),
            ("end", end("unexpected"), None),
        ]);
        let mut runner = SceneRunner::new(scene).unwrap();
        let mut host = MockHost::with_sexlab();
        for _ in 0..3 {
            runner.tick(&mut host, 0.0);
        }
        let id = OperationId("op-1".into());
        runner.observe(Observation::SexLabSceneEnded {
            operation: Some(id.clone()),
            scene: SceneId("author.example:scene".into()),
            actors: vec![ActorId("a".into())],
            reason: SexLabEndReason::Completed,
        });
        assert_eq!(
            runner.operations[&id].status,
            Some(OperationStatus::Accepted)
        );
        assert_eq!(
            runner.tick(&mut host, 0.0),
            &SceneStatus::Failed("not an owned SexLab operation: travel".into())
        );
        assert!(
            !host
                .commands
                .iter()
                .any(|cmd| matches!(cmd, HostCommand::StopOwnedSexLab { .. }))
        );
    }

    #[test]
    fn sexlab_terminal_reasons_are_distinct_and_do_not_cancel_finished_operations() {
        for (reason, expected) in [
            (SexLabEndReason::Completed, OperationStatus::Completed),
            (SexLabEndReason::Stopped, OperationStatus::Stopped),
            (SexLabEndReason::Interrupted, OperationStatus::Interrupted),
            (SexLabEndReason::Failed, OperationStatus::Failed),
            (SexLabEndReason::ActorInvalid, OperationStatus::Failed),
            (SexLabEndReason::Unknown, OperationStatus::Failed),
        ] {
            let scene = graph(vec![
                (
                    "bind",
                    AtomicAction::BindActor {
                        slot: "a".into(),
                        reference: None,
                        allow_other_cell: false,
                    },
                    Some("request"),
                ),
                ("request", sexlab_request(), Some("wait")),
                (
                    "wait",
                    AtomicAction::WaitOperation {
                        operation_slot: "sex".into(),
                        status: expected,
                        timeout_hours: 1.0,
                    },
                    Some("end"),
                ),
                ("end", end("observed"), None),
            ]);
            let mut runner = SceneRunner::new(scene).unwrap();
            let mut host = MockHost::with_sexlab();
            for _ in 0..3 {
                runner.tick(&mut host, 0.0);
            }
            runner.observe(Observation::SexLabSceneEnded {
                operation: Some(OperationId("op-1".into())),
                scene: SceneId("author.example:scene".into()),
                actors: vec![ActorId("a".into())],
                reason,
            });
            runner.tick(&mut host, 0.0);
            assert_eq!(
                runner.tick(&mut host, 0.0),
                &SceneStatus::Completed("observed".into())
            );
            assert_eq!(host.commands.len(), 1);
        }
    }

    #[test]
    fn sexlab_timeout_cancels_only_the_owned_operation_and_ignores_late_end() {
        let mut scene = graph(vec![
            (
                "bind",
                AtomicAction::BindActor {
                    slot: "a".into(),
                    reference: None,
                    allow_other_cell: false,
                },
                Some("request"),
            ),
            ("request", sexlab_request(), Some("wait")),
            (
                "wait",
                AtomicAction::WaitOperation {
                    operation_slot: "sex".into(),
                    status: OperationStatus::Completed,
                    timeout_hours: 1.0,
                },
                Some("end"),
            ),
            ("end", end("completed"), None),
            ("fallback", end("fallback"), None),
        ]);
        scene.nodes[2].on_error = Some("fallback".into());
        let mut runner = SceneRunner::new(scene).unwrap();
        let mut host = MockHost::with_sexlab();
        for _ in 0..3 {
            runner.tick(&mut host, 0.0);
        }
        runner.tick(&mut host, 1.0);
        let operation = OperationId("op-1".into());
        assert_eq!(runner.last_error(), Some("timeout"));
        assert_eq!(
            host.commands[1..],
            [HostCommand::Notify(format!("cancel:{operation:?}"))]
        );
        runner.observe(Observation::SexLabSceneEnded {
            operation: Some(operation.clone()),
            scene: SceneId("author.example:scene".into()),
            actors: vec![ActorId("a".into())],
            reason: SexLabEndReason::Completed,
        });
        assert_eq!(
            runner.operations[&operation].status,
            Some(OperationStatus::Cancelled)
        );
        assert_eq!(
            runner.tick(&mut host, 0.0),
            &SceneStatus::Completed("fallback".into())
        );
        assert_eq!(host.commands.len(), 2);
    }

    #[test]
    fn timeout_uses_error_edge_and_cancels_operation() {
        let scene = graph(vec![
            (
                "wait",
                AtomicAction::WaitForObservation {
                    observation: "sexlab:scene_ended".into(),
                    timeout_hours: Some(1.0),
                },
                Some("done"),
            ),
            (
                "done",
                AtomicAction::End {
                    result: "timeout".into(),
                },
                None,
            ),
        ]);
        let mut runner = SceneRunner::new(scene).unwrap();
        let mut host = MockHost::new();
        assert_eq!(runner.tick(&mut host, 0.0), &SceneStatus::Waiting);
        assert_eq!(
            runner.tick(&mut host, 1.0),
            &SceneStatus::Failed("timeout".into())
        );
    }
}
