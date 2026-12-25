use super::*;
use framework_api::{
    content::Definition,
    story::{Condition, Scope},
};

fn condition(c: &Condition, read: &impl Fn(&str) -> bool, depth: u8) -> bool {
    use Condition::*;
    if depth > 12 {
        return false;
    }
    match c {
        All(v) | Any(v) => {
            !v.is_empty() && v.len() <= 64 && v.iter().all(|x| condition(x, read, depth + 1))
        }
        Not(v) => condition(v, read, depth + 1),
        After { key, hours } => read(key) && (0.0..=87600.).contains(hours),
        Skill { name, min } => {
            matches!(name.as_str(), "speech" | "sneak" | "illusion")
                || (name == "level" && *min <= 127)
        }
        State(v) => read(&v.key) && !v.value.is_empty() && v.value.len() <= 128,
        Evidence { key, min } | Trait { key, min } | Intensity { key, min } => {
            read(key) && *min <= 100
        }
        Completed(k) | Known(k) | Witnessed(k) => read(k),
        Result { event, value } => read(event) && !value.is_empty(),
        Location(k) => crate::content::LOCATIONS.contains(&k.as_str()),
        Interior(_) | Combat(_) => true,
        Weather(w) => matches!(w.as_str(), "rain" | "snow" | "dry"),
        Hours([a, b]) => *a < 24 && *b <= 24 && a != b,
        Weekday(n) => *n < 7,
        Stage(n) | PairStage(n) => *n <= 6,
        TrustBelow(n) | Familiarity(n) | Attraction(n) => (0.0..=100.0).contains(n),
        LastDecision(k) => !k.is_empty(),
        Meetings(_) => true,
    }
}
pub(super) fn validate(
    m: &PackageManifest,
    defs: &BTreeMap<String, Definition>,
    text: impl Fn(&str) -> bool,
) -> Result<(), PackageError> {
    use Definition::*;
    let s = &m.story;
    let own = |key: &str| id_owner(key) == Some(&m.id) && key.len() <= 192;
    let read = |key: &str| {
        own(key)
            || id_owner(key).is_some_and(|id| {
                s.optional.contains(id) || m.dependencies.iter().any(|d| d.id == id)
            })
    };
    let bad = |k: &str| PackageError::Reference(format!("{}: invalid story rule {k}", m.id));
    let mut pooled = BTreeSet::new();
    if s.pacing.as_ref().is_some_and(|p| {
        p.daily_limit == Some(0)
            || [p.actor_hours, p.min_hours]
                .into_iter()
                .any(|n| !(0.0..=87600.).contains(&n))
    }) {
        return Err(bad("pacing"));
    }
    if s.traits.len() > 64
        || s.traits.iter().any(|(k, t)| {
            !own(k)
                || t.base > 100
                || t.spread > 100
                || t.overrides.len() > 256
                || t.overrides
                    .iter()
                    .any(|(id, v)| *v > 100 || crate::profiles::ActorKey::parse(id).is_err())
        })
    {
        return Err(bad("traits"));
    }
    if s.records.len() > 256 {
        return Err(bad("records"));
    }
    for (key, r) in &s.records {
        if !own(key)
            || !matches!(
                r.kind.as_str(),
                "evidence" | "fact" | "belief" | "knowledge" | "mood" | "memory" | "promise"
            )
            || r.intensity
                .is_some_and(|v| v > 100 || !matches!(r.kind.as_str(), "mood" | "memory"))
            || (r.kind == "mood" && r.ttl_hours.is_none())
            || (matches!(r.kind.as_str(), "fact" | "belief") && !r.labels.is_empty())
            || r.labels.iter().any(|(v, k)| v.is_empty() || !text(k))
            || r.confidence
                .is_some_and(|v| v > 100 || r.kind != "evidence")
            || r.source.as_ref().is_some_and(|k| !text(k))
            || r.ttl_hours.is_some_and(|v| !(0.01..=87600.).contains(&v))
        {
            return Err(bad(key));
        }
    }
    for (id, key) in &s.visitor_profiles {
        if !matches!(defs.get(id), Some(RivalTemplate(_))) || !text(key) {
            return Err(bad(id));
        }
    }
    for (id, p) in &s.pools {
        if !own(id)
            || defs.contains_key(id)
            || p.events.is_empty()
            || !condition(&p.requires, &read, 0)
            || !(0.0..=1000.).contains(&p.factor)
            || p.cooldown_hours < 0.
            || p.limit == Some(0)
            || (p.avoid_repeat && p.events.len() < 2)
            || p.events
                .iter()
                .any(|k| !matches!(defs.get(k), Some(EventPrototype(_))) || !pooled.insert(k))
        {
            return Err(bad(id));
        }
    }
    for key in s.progress.iter().chain(&s.endings) {
        if !matches!(defs.get(key), Some(EventPrototype(_) | ScriptedEvent(_))) {
            return Err(bad(key));
        }
    }
    for id in &s.optional {
        validate_id(id)?;
        if id == &m.id || m.dependencies.iter().any(|d| d.id == *id) {
            return Err(bad(id));
        }
    }
    if s.exports.iter().any(|k| !own(k))
        || s.compatible_saves
            .iter()
            .any(|k| Version::parse(k).is_err())
        || s.varied_personalities
            .iter()
            .any(|k| !matches!(defs.get(k), Some(Personality(_))))
        || s.test_captions
            .as_ref()
            .is_some_and(|keys| keys.iter().any(|k| !text(k)))
    {
        return Err(bad("metadata"));
    }
    for (key, d) in defs {
        if matches!(d,ScriptedEvent(script) if script.when=="player")
            && !s.rules.get(key).is_some_and(|r| r.action.is_some())
        {
            return Err(bad(key));
        }
    }
    for (id, r) in &s.rules {
        let proto = match defs.get(id) {
            Some(EventPrototype(_)) => true,
            Some(ScriptedEvent(script)) => {
                if (script.when == "player") != r.action.is_some()
                    || r.outcomes.keys().any(|k| {
                        !script
                            .outcomes
                            .get(k)
                            .is_some_and(|o| o.retry_hours.is_none())
                    })
                {
                    return Err(bad(id));
                }
                false
            }
            _ => return Err(bad(id)),
        };
        let invalid = |field: &str| bad(&format!("{id}.{field}"));
        if let Some(s) = &r.schedule
            && (!(1.0..=87600.).contains(&s.every_hours)
                || !(0.0..s.every_hours).contains(&s.offset_hours)
                || !(0.01..=s.every_hours).contains(&s.window_hours)
                || s.venues
                    .iter()
                    .any(|k| !crate::content::LOCATIONS.contains(&k.as_str()))
                || matches!(defs.get(id),Some(ScriptedEvent(v)) if v.source_event.is_some()))
        {
            return Err(invalid("schedule"));
        }
        if proto && (r.action.is_some() || !r.outcomes.is_empty())
            || !proto
                && (r.meeting.is_some()
                    || !r.weights.is_empty()
                    || r.reveal.is_some()
                    || !r.on_witness.is_empty()
                    || r.from_event.is_some())
        {
            return Err(invalid("event type"));
        }
        if r.interaction
            .as_ref()
            .is_some_and(|k| r.action.is_none() || !text(k))
            || r.action.as_ref().is_some_and(|k| !text(k))
        {
            return Err(invalid("action"));
        }
        if r.from_event.as_ref().is_some_and(|k| {
            !read(k)
                || (own(k)
                    && !matches!(
                        defs.get(k),
                        Some(EventPrototype(_))
                            | Some(ScriptedEvent(framework_api::content::Script {
                                source_event: Some(_),
                                ..
                            }))
                    ))
        }) {
            return Err(invalid("fromEvent"));
        }
        if let Some(a) = &r.meeting {
            if !text(&a.greeting)
                || !(0.01..=720.).contains(&a.duration_hours)
                || a.appointment_hours
                    .iter()
                    .chain([&a.cross_cell_hours])
                    .any(|n| !(0.0..=720.).contains(n))
            {
                return Err(invalid("meeting"));
            }
        }
        if r.weights.iter().any(|w| !(0.0..=1000.).contains(&w.factor)) {
            return Err(invalid("weights"));
        }
        if r.variants
            .iter()
            .any(|v| v.texts.is_empty() || v.texts.values().any(|k| !text(k)))
        {
            return Err(invalid("variants"));
        }
        let conditions = r
            .requires
            .iter()
            .chain(&r.reveal)
            .chain(r.variants.iter().map(|v| &v.requires))
            .chain(r.weights.iter().map(|w| &w.requires));
        for c in conditions {
            if !condition(c, &read, 0) {
                return Err(invalid("condition"));
            }
        }
        if r.finish_on_interrupt
            .iter()
            .any(|k| !r.on_interrupt.contains_key(k))
            || r.on_interrupt.keys().any(|k| {
                !matches!(
                    k.as_str(),
                    "combat"
                        | "playerLeft"
                        | "timeout"
                        | "actorUnavailable"
                        | "travelFailed"
                        | "failed"
                        | "cancelled"
                )
            })
        {
            return Err(invalid("onInterrupt"));
        }
        let standalone =
            matches!(defs.get(id),Some(ScriptedEvent(script)) if script.source_event.is_none());
        for changes in r
            .on_interrupt
            .values()
            .chain(r.outcomes.values())
            .chain([&r.on_witness])
        {
            if changes.len() > 32
                || changes.iter().any(|c| {
                    !own(&c.key)
                        || (s.records.contains_key(&c.key) && c.scope != Scope::Actor)
                        || (s.records.get(&c.key).is_some_and(|r| r.kind == "promise")
                            && !matches!(
                                c.value.as_str(),
                                "pending" | "kept" | "broken" | "released"
                            ))
                        || c.value.is_empty()
                        || c.value.len() > 128
                        || (c.scope == Scope::Pair && standalone)
                })
            {
                return Err(invalid("changes"));
            }
        }
    }
    Ok(())
}
