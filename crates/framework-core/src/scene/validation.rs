use super::*;
fn guest(slot: &str, candidates: &[String]) -> bool {
    !slot.trim().is_empty()
        && !matches!(slot, "player" | "subject" | "rival")
        && (1..=16).contains(&candidates.len())
        && candidates
            .iter()
            .all(|v| crate::profiles::ActorKey::parse(v).is_ok())
}

pub(crate) fn valid_parameters(node: &SceneNode) -> bool {
    let duration = |n: f64| n.is_finite() && n >= 0.0;
    match &node.action {
        AtomicAction::Parallel {
            lanes,
            radius,
            max_z,
            seconds,
        } => {
            (2..=5).contains(&lanes.len())
                && (1.0..=4096.0).contains(radius)
                && (1.0..=120.0).contains(max_z)
                && (1.0..=1800.0).contains(seconds)
                && lanes.iter().filter(|l| l.cue == "travel").count() <= 2
                && lanes
                    .iter()
                    .map(|l| &l.actor_slot)
                    .collect::<BTreeSet<_>>()
                    .len()
                    == lanes.len()
                && lanes.iter().all(|l| {
                    !l.actor_slot.trim().is_empty()
                        && l.actor_slot != "player"
                        && match l.cue.as_str() {
                            "travel" | "face" | "look" => l
                                .target_slot
                                .as_ref()
                                .is_some_and(|t| !t.trim().is_empty() && *t != l.actor_slot),
                            "hold" | "resume" | "draw" | "sheathe" | "wave" | "clap"
                            | "stopIdle" | "clearLook" => l.target_slot.is_none(),
                            _ => false,
                        }
                })
        }
        AtomicAction::WaitUntil { timeout_hours, .. } if !duration(*timeout_hours) => false,
        AtomicAction::Inventory {
            actor_slot,
            item,
            mode,
            count,
        } => {
            !actor_slot.is_empty()
                && matches!(mode.as_str(), "give" | "take" | "check")
                && (1..=1000).contains(count)
                && crate::profiles::ActorKey::parse(item).is_ok_and(|k| k.form_id <= 0xffffff)
        }
        AtomicAction::Position {
            actor_slot,
            target_slot,
            x,
            y,
        } => {
            !actor_slot.is_empty()
                && !target_slot.is_empty()
                && x.unsigned_abs() <= 600
                && y.unsigned_abs() <= 600
        }
        AtomicAction::WaitUntil { predicate, .. } | AtomicAction::Branch { predicate, .. }
            if predicate.starts_with("cell:") =>
        {
            predicate[5..].split_once(':').is_some_and(|(slot, id)| {
                !slot.is_empty()
                    && crate::profiles::ActorKey::parse(id).is_ok_and(|k| k.form_id <= 0xffffff)
            })
        }
        AtomicAction::Encounter(e) => {
            (1..=5).contains(&e.attackers.len())
                && !e.defender.is_empty()
                && e.attackers
                    .iter()
                    .all(|s| !s.is_empty() && s != &e.defender && s != "player")
                && e.attackers.iter().collect::<BTreeSet<_>>().len() == e.attackers.len()
                && (1..=600).contains(&e.seconds)
                && e.hits <= 1000
                && e.health <= 100
                && (e.hits > 0 || e.health > 0)
        }
        AtomicAction::WaitUntil { predicate, .. } | AtomicAction::Branch { predicate, .. }
            if predicate.starts_with("stat:") =>
        {
            matches!(&predicate.split(':').collect::<Vec<_>>()[..],
                ["stat",slot,"health"|"stamina"|"magicka","le"|"ge",value] if !slot.is_empty() && value.parse::<u8>().is_ok_and(|n|n<=100))
        }
        AtomicAction::Branch { predicate, .. } if predicate.starts_with("skill:") => {
            predicate[6..].split_once(':').is_some_and(|(k, n)| {
                n.parse::<u8>().is_ok_and(|v| {
                    matches!(k, "speech" | "sneak" | "illusion") || (k == "level" && v <= 127)
                })
            })
        }
        AtomicAction::BindCast { roles } => {
            (2..=8).contains(&roles.len()) && roles.iter().all(|(s, v)| guest(s, v))
        }
        AtomicAction::BindGuest { slot, candidates } => guest(slot, candidates),
        AtomicAction::Stage {
            actor_slot,
            cue,
            target_slot,
        } => {
            !actor_slot.trim().is_empty()
                && match cue.as_str() {
                    "face" | "look" | "sit" => target_slot
                        .as_ref()
                        .is_some_and(|s| !s.trim().is_empty() && s != actor_slot),
                    "clearLook" | "hold" | "resume" | "draw" | "sheathe" | "wave" | "clap"
                    | "stopIdle" => target_slot.is_none(),
                    _ => false,
                }
        }
        AtomicAction::Delay { game_hours } => duration(*game_hours),
        AtomicAction::QuestNpc {
            id, slot, target, ..
        } => {
            crate::quest::ident(id)
                && !slot.trim().is_empty()
                && !matches!(slot.as_str(), "player" | "subject" | "rival")
                && target.as_ref().is_none_or(|v| {
                    matches!(v.as_str(), "player" | "nearby:seat" | "nearby:door")
                        || crate::profiles::ActorKey::parse(v).is_ok_and(|k| k.form_id <= 0xffffff)
                })
        }
        AtomicAction::BindActor {
            slot,
            reference,
            allow_other_cell,
        } => {
            !slot.trim().is_empty()
                && (!allow_other_cell || reference.is_some())
                && reference.as_ref().is_none_or(|r| !r.trim().is_empty())
        }
        AtomicAction::DialogueLine {
            actor_slot,
            target_actor_slot,
            duration_seconds,
            ..
        } => {
            !actor_slot.trim().is_empty()
                && target_actor_slot
                    .as_ref()
                    .is_none_or(|slot| !slot.trim().is_empty() && slot != actor_slot)
                && (0.5..=60.0).contains(duration_seconds)
        }
        AtomicAction::RequestTravel {
            actor_slot,
            target_slot,
            operation_slot,
            radius,
            max_z,
            timeout_seconds,
        } => {
            !actor_slot.is_empty()
                && !target_slot.is_empty()
                && !operation_slot.is_empty()
                && radius.is_none_or(|n| (1.0..=4096.0).contains(&n))
                && max_z.is_none_or(|n| (1.0..=120.0).contains(&n))
                && timeout_seconds.is_none_or(|n| (1.0..=1800.0).contains(&n))
        }
        AtomicAction::WaitOperation { timeout_hours, .. } => duration(*timeout_hours),
        AtomicAction::RequestSexLabScene {
            scene,
            actor_slots,
            operation_slot,
        } => {
            let slots: BTreeSet<_> = actor_slots.iter().map(|slot| slot.trim()).collect();
            !scene.trim().is_empty()
                && !operation_slot.trim().is_empty()
                && (1..=5).contains(&actor_slots.len())
                && !slots.contains("")
                && slots.len() == actor_slots.len()
        }
        AtomicAction::StopOwnedSexLabScene { operation_slot } => !operation_slot.trim().is_empty(),
        AtomicAction::WaitUntil {
            predicate,
            timeout_hours,
        } => !predicate.trim().is_empty() && duration(*timeout_hours),
        AtomicAction::ReserveActor { actor_slot } | AtomicAction::ReleaseActor { actor_slot } => {
            !actor_slot.trim().is_empty()
        }
        AtomicAction::WaitForObservation {
            observation,
            timeout_hours,
        } => SIGNALS.contains(&observation.as_str()) && timeout_hours.is_none_or(duration),
        AtomicAction::MessageBox {
            choices,
            timeout_hours,
            ..
        } => {
            let keys: BTreeSet<_> = choices.iter().map(|c| c.id.as_str()).collect();
            duration(*timeout_hours)
                && !keys.is_empty()
                && !keys.contains("")
                && keys.len() == choices.len()
        }
        _ => true,
    }
}

pub fn validate_graph(graph: &SceneGraph) -> Result<(), GraphError> {
    let ids: BTreeSet<_> = graph.nodes.iter().map(|n| n.id.as_str()).collect();
    if ids.len() != graph.nodes.len() || ids.contains("") || !ids.contains(graph.entry.as_str()) {
        return Err(GraphError(
            "invalid entry or duplicate/empty node ID".into(),
        ));
    }
    let mut successors = BTreeMap::new();
    let mut immediate = BTreeMap::new();
    for node in &graph.nodes {
        let mut edges: Vec<&str> = node.on_error.as_deref().into_iter().collect();
        match &node.action {
            AtomicAction::Branch {
                if_true, if_false, ..
            } => edges.extend([if_true.as_str(), if_false.as_str()]),
            AtomicAction::End { .. } => (),
            _ => edges.push(
                node.next
                    .as_deref()
                    .ok_or_else(|| GraphError(format!("node {} needs next", node.id)))?,
            ),
        }
        if edges
            .iter()
            .any(|target| !ids.contains(target) || *target == node.id)
        {
            return Err(GraphError(format!("invalid target on {}", node.id)));
        }
        if !valid_parameters(node) {
            return Err(GraphError(format!("invalid parameters on {}", node.id)));
        }
        let blocking =
            matches!(node.action, AtomicAction::Delay { game_hours } if game_hours > 0.0);
        if !blocking {
            immediate.insert(node.id.as_str(), edges.clone());
        }
        successors.insert(node.id.as_str(), edges);
    }
    let mut visited = BTreeSet::new();
    let mut pending = vec![graph.entry.as_str()];
    while let Some(id) = pending.pop() {
        if visited.insert(id) {
            pending.extend(successors[id].iter().copied());
        }
    }
    if let Some(id) = ids.difference(&visited).next() {
        return Err(GraphError(format!("unreachable node: {id}")));
    }
    // Predicate/observation/operation waits can be satisfied immediately by cached state.
    // Only a positive delay guarantees that a cycle cannot run without time advancing.
    let mut degree: BTreeMap<_, usize> = immediate.keys().map(|&id| (id, 0)).collect();
    for target in immediate.values().flatten() {
        if let Some(count) = degree.get_mut(target) {
            *count += 1;
        }
    }
    let mut ready: Vec<_> = degree
        .iter()
        .filter_map(|(&id, &count)| (count == 0).then_some(id))
        .collect();
    let mut processed = 0;
    while let Some(id) = ready.pop() {
        processed += 1;
        for &target in &immediate[id] {
            if let Some(count) = degree.get_mut(target) {
                *count -= 1;
                if *count == 0 {
                    ready.push(target);
                }
            }
        }
    }
    if processed != immediate.len() {
        return Err(GraphError("cycle without a guaranteed wait".into()));
    }
    Ok(())
}
