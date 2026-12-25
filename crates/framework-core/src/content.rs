use crate::packages::{PackageError, id_owner};
use framework_api::{
    TextRef,
    content::Definition,
    scene::{AtomicAction, SceneGraph},
};
use std::collections::{BTreeMap, BTreeSet};

pub const NEEDS: [&str; 6] = [
    "companionship",
    "security",
    "recognition",
    "affection",
    "novelty",
    "material",
];
pub const LOCATIONS: [&str; 8] = [
    "LOC_INN",
    "LOC_TAVERN",
    "LOC_HOME",
    "LOC_TEMPLE",
    "LOC_CASTLE",
    "LOC_DUNGEON",
    "LOC_WORK",
    "LOC_CAMP",
];

// Carry the most recent user choice through both success and failure edges.
fn outcome_paths(graph: &SceneGraph, script: &framework_api::content::Script) -> bool {
    let nodes: BTreeMap<_, _> = graph.nodes.iter().map(|n| (n.id.as_str(), n)).collect();
    let mut queue = vec![(graph.entry.as_str(), None::<&str>)];
    let mut seen = BTreeSet::new();
    while let Some((id, choice)) = queue.pop() {
        if !seen.insert((id, choice)) {
            continue;
        }
        if seen.len() > 65536 {
            return false;
        }
        let Some(node) = nodes.get(id) else {
            return false;
        };
        let message = matches!(node.action, AtomicAction::MessageBox { .. });
        if let Some(err) = node.on_error.as_deref() {
            queue.push((err, if message { None } else { choice }))
        }
        match &node.action {
            AtomicAction::MessageBox { choices, .. } => {
                let Some(next) = node.next.as_deref() else {
                    return false;
                };
                for c in choices {
                    queue.push((next, Some(c.id.as_str())));
                }
            }
            AtomicAction::Branch {
                predicate,
                if_true,
                if_false,
            } => {
                if let Some(expected) = predicate.strip_prefix("choice:") {
                    queue.push((
                        if choice == Some(expected) {
                            if_true
                        } else {
                            if_false
                        },
                        choice,
                    ));
                } else {
                    queue.push((if_true, choice));
                    queue.push((if_false, choice));
                }
            }
            AtomicAction::End { result } => {
                let Some(o) = script.outcomes.get(result) else {
                    return false;
                };
                if (o.decision.is_some() || o.intervention.is_some() || o.recovery.is_some())
                    && choice != Some(o.choice.as_deref().unwrap_or(result))
                {
                    return false;
                }
            }
            _ => {
                if let Some(next) = node.next.as_deref() {
                    queue.push((next, choice))
                }
            }
        }
    }
    true
}

pub fn validate<'a>(
    definitions: &BTreeMap<String, Definition>,
    graphs: &BTreeMap<String, SceneGraph>,
    find: impl Fn(&str) -> Option<&'a Definition>,
    text: impl Fn(&TextRef) -> Result<(), PackageError>,
) -> Result<(), PackageError> {
    use Definition::*;
    for (id, def) in definitions {
        let invalid =
            |field: &str| PackageError::Reference(format!("{id}: invalid or missing {field}"));
        let owned = |key: &str| id_owner(key) == id_owner(id);
        let sex = |v: &Option<String>| matches!(v.as_deref(), None | Some("male" | "female"));
        let eligibility = |key: &str| matches!(find(key), Some(Eligibility(_)));
        match def {
            Eligibility(e) => {
                if !sex(&e.sex)
                    || e.references
                        .iter()
                        .any(|r| crate::profiles::ActorKey::parse(r).is_err())
                    || e.any_of.iter().any(|s| {
                        !matches!(
                            s.as_str(),
                            "current_follower"
                                | "potential_follower"
                                | "spouse"
                                | "household"
                                | "manual_registration"
                        )
                    })
                {
                    return Err(invalid("eligibility"));
                }
            }
            Personality(p) => {
                if p.initiative > 100
                    || p.caution > 100
                    || p.growth
                        .iter()
                        .any(|(k, v)| !NEEDS.contains(&k.as_str()) || !(0.0..=100.0).contains(v))
                {
                    return Err(invalid("personality"));
                }
            }
            RivalTemplate(t) => {
                text(&t.name)?;
                if !t.criteria.adult
                    || !crate::resources::valid_outfit(t.outfit.as_deref())
                    || !sex(&t.criteria.sex)
                    || t.initiative > 100
                    || t.actor_bases.is_empty()
                    || t.actor_bases.iter().any(|b| {
                        b.plugin.is_empty()
                            || b.plugin.contains(['/', '\\', ':', '|', '\0'])
                            || !(1..=0xffffff).contains(&b.form_id)
                    })
                    || t.locations.iter().any(|s| !LOCATIONS.contains(&s.as_str()))
                    || t.criteria
                        .races
                        .iter()
                        .chain(&t.criteria.voice_types)
                        .any(|s| s.is_empty() || s.contains(['|', ',', '\0']))
                {
                    return Err(invalid("rival template"));
                }
            }
            TextPool(p) => {
                let mut ids = BTreeSet::new();
                if p.entries.is_empty() {
                    return Err(invalid("entries"));
                }
                for item in &p.entries {
                    text(&item.text)?;
                    if item.weight == 0 || item.id.is_empty() || !ids.insert(&item.id) {
                        return Err(invalid("entry id/weight"));
                    }
                }
            }
            EventPrototype(p) => {
                if !eligibility(&p.eligibility)
                    || p.initial_personality
                        .as_deref()
                        .is_some_and(|s| !matches!(find(s), Some(Personality(_))))
                {
                    return Err(invalid("eligibility or initialPersonality"));
                }
                if p.conditions
                    .need
                    .as_ref()
                    .is_some_and(|n| n.min > 100 || !NEEDS.contains(&n.id.as_str()))
                    || p.conditions
                        .last_known_location
                        .as_ref()
                        .is_some_and(|s| !LOCATIONS.contains(&s.as_str()))
                    || p.conditions.absence_hours < 0.0
                    || p.conditions
                        .min_stage
                        .is_some_and(|v| !(1..=6).contains(&v))
                    || p.weight == 0
                    || p.cooldown_hours < 0.0
                    || !matches!(p.initiator.as_str(), "either" | "subject" | "rival")
                {
                    return Err(invalid("conditions/weight/initiator"));
                }
                if p.rival.as_ref().is_some_and(|r| {
                    !matches!(find(&r.template), Some(RivalTemplate(_)))
                        || !matches!(r.on_unavailable.as_deref(), None | Some("skip" | "defer"))
                }) {
                    return Err(invalid("rival"));
                }
                if !owned(&p.on_occurrence.fact)
                    || p.on_occurrence.familiarity_delta.unsigned_abs() > 100
                    || !owned(&p.presentation.on_read)
                    || p.presentation.kind != "core:read_clue"
                    || p.presentation.when != "subject_nearby"
                    || !matches!(find(&p.presentation.text_pool), Some(TextPool(_)))
                {
                    return Err(invalid("onOccurrence/presentation"));
                }
                if p.replaces
                    .as_ref()
                    .is_some_and(|r| owned(r) || !matches!(find(r), Some(EventPrototype(_))))
                {
                    return Err(invalid("replaces"));
                }
            }
            ScriptedEvent(s) => {
                if !eligibility(&s.eligibility)
                    || s.max_stage
                        .is_some_and(|v| !(1..=6).contains(&v) || s.source_event.is_some())
                    || !(s.when == "subject_nearby"
                        || (s.when == "player" && s.source_event.is_none()))
                    || s.once_per_source != s.source_event.is_some()
                    || s.replaces
                        .as_ref()
                        .is_some_and(|r| owned(r) || !matches!(find(r), Some(ScriptedEvent(_))))
                {
                    return Err(invalid("script binding"));
                }
                if let Some(key) = &s.source_event {
                    let Some(EventPrototype(p)) = find(key) else {
                        return Err(invalid("sourceEvent"));
                    };
                    if s.requires_experience
                        .iter()
                        .any(|key| key != &p.presentation.on_read)
                    {
                        return Err(invalid("requiresExperience"));
                    }
                }
                let graph = graphs.get(&s.graph).ok_or_else(|| invalid("graph"))?;
                if !outcome_paths(graph, s) {
                    return Err(invalid("choice does not match outcome path"));
                }
                let mut ends = BTreeSet::new();
                let mut choices = BTreeSet::new();
                for n in &graph.nodes {
                    match &n.action {
                        AtomicAction::CommitState { .. } => {
                            return Err(invalid("commit_state in scripted event"));
                        }
                        AtomicAction::End { result } => {
                            ends.insert(result.as_str());
                        }
                        AtomicAction::MessageBox { choices: items, .. } => {
                            choices.extend(items.iter().map(|c| c.id.as_str()))
                        }
                        AtomicAction::BindActor {
                            reference: None,
                            slot,
                            ..
                        } if !matches!(slot.as_str(), "subject" | "player" | "rival")
                            || (slot == "rival" && s.source_event.is_none()) =>
                        {
                            return Err(invalid("actor slot"));
                        }
                        _ => {}
                    }
                }
                if ends.is_empty() || ends != s.outcomes.keys().map(String::as_str).collect() {
                    return Err(invalid("outcomes must cover all end results"));
                }
                for (key, o) in &s.outcomes {
                    if o.retry_hours.is_some_and(|h| {
                        h <= 0.0
                            || o.decision.is_some()
                            || o.knowledge.is_some()
                            || o.intervention.is_some()
                            || o.recovery.is_some()
                            || o.mode.is_some()
                            || o.stage.is_some()
                            || !o.need_delta.is_empty()
                    }) || o.mode.as_deref().is_some_and(|m| {
                        !matches!(m, "secret" | "forgive" | "broken" | "open" | "share")
                    }) || o.stage.is_some_and(|v| !(1..=6).contains(&v))
                        || (o.mode.is_some() || o.stage.is_some()) && o.decision.is_none()
                        || o.need_delta.iter().any(|(key, v)| {
                            !NEEDS.contains(&key.as_str()) || v.unsigned_abs() > 100
                        })
                        || !matches!(
                            o.knowledge.as_deref(),
                            None | Some("unchanged" | "confirmed")
                        )
                        || o.intervention
                            .is_some_and(|p| p > 100 || s.source_event.is_none())
                        || o.recovery.is_some_and(|v| v > 100)
                        || (o.decision.is_some()
                            || o.intervention.is_some()
                            || o.recovery.is_some())
                            && !choices.contains(o.choice.as_deref().unwrap_or(key))
                    {
                        return Err(invalid(&format!("outcomes.{key}")));
                    }
                }
            }
        }
    }
    Ok(())
}
