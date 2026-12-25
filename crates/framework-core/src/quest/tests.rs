use super::*;
use serde_json::json;
fn program(v: serde_json::Value) -> Result<Program> {
    Program::compile(serde_json::from_value(v).unwrap(), &|_| true, &|_| true)
}
#[test]
fn bad_types_and_references_rejected_at_load() {
    for expr in [
        "1.5",
        "missing",
        "true",
        "world.weather",
        "1 + false",
        "random(1,2)",
    ] {
        assert!(program(json!({"variables":{"x":{"initial":0}},"rules":[{"on":"hour","do":[{"set":{"target":"x","value":expr}}]}]})).is_err());
    }
    assert!(program(json!({"rules":[{"on":"unknown","do":[{"log":"x"}]}]})).is_err());
}
#[test]
fn spawned_roles_keep_identity_and_ignore_unrelated_nearby_actors() {
    let mut p=program(json!({
        "roles":{"actor":{"identity":"keeper","npc":"traveler"},"guest":{"npc":"visitor","radius":200}},
        "variables":{"visits":{"initial":0,"scope":"actor"}},
        "rules":[{"on":"enter.actor","if":"near.actor","do":[{"set":{"target":"actor.visits","value":"actor.visits + 1"}}]},
                 {"on":"leave.actor","if":"!near.actor","do":[{"log":"left"}]}]
    })).unwrap();
    p.add_condition("near.guest").unwrap();
    let c = Context {
        actors: vec![Actor {
            id: "Skyrim.esm:000001".into(),
            ..Default::default()
        }],
        ..Default::default()
    };
    let mut s = State::default();
    let step = |s: &mut State, near: bool| {
        p.sample_npcs(s, |id, radius| near && (id == "traveler" || radius == 200.));
        p.advance(s, &c, "1", 0., &[]).unwrap();
        assert_eq!(p.condition(s, &c, "near.actor").unwrap(), near);
        assert_eq!(p.condition(s, &c, "near.guest").unwrap(), near);
        assert!(s.binding("guest").is_none() && s.valid());
    };
    step(&mut s, false);
    step(&mut s, true);
    let mut s = serde_json::from_value(serde_json::to_value(s).unwrap()).unwrap();
    step(&mut s, true);
    assert_eq!(
        s.values[&s.address("actor.visits").unwrap()],
        Scalar::Int(1)
    );
    step(&mut s, false);
    assert_eq!(s.journal, ["left"]);
    step(&mut s, true);
    assert_eq!(
        s.values[&s.address("actor.visits").unwrap()],
        Scalar::Int(2)
    );
    for roles in [
        json!({"x":{"npc":"other:id"}}),
        json!({"x":{"npc":"n","filter":"female"}}),
        json!({"x":{"npc":"n"},"y":{"npc":"n"}}),
    ] {
        assert!(program(json!({"roles":roles})).is_err());
    }
}
#[test]
fn concurrent_tasks_join_once_across_save() {
    let p=program(json!({"rules":[
        {"on":"start","do":[{"fork":{"task":"a","hours":2}},{"fork":{"task":"b","hours":1}},{"join":{"tasks":["a","b"],"signal":"end"}}]},
        {"on":"task.a","do":[{"log":"A"}]},{"on":"task.b","do":[{"log":"B"}]},
        {"on":"signal.end","do":[{"notify":"done"}]}
    ]})).unwrap();
    let mut s = State::default();
    let step = |s: &mut State, h| p.advance(s, &Context::default(), "1", h, &[]).unwrap();
    step(&mut s, 0.);
    assert!(step(&mut s, 1.).is_empty());
    assert_eq!(s.journal, ["B"]);
    let mut reload = serde_json::from_value(serde_json::to_value(&s).unwrap()).unwrap();
    assert_eq!(step(&mut reload, 1.), [Output::Notify("done".into())]);
    assert!(step(&mut reload, 1.).is_empty());
    assert_eq!(reload.journal, ["B", "A"]);
}
#[test]
fn cascades_are_atomic_and_finite() {
    for effect in [
        json!({"set":{"target":"x","value":"1 / 0"}}),
        json!({"emit":"loop"}),
    ] {
        let p=program(json!({"variables":{"x":{"initial":0.0}},"rules":[
            {"on":"signal.loop","do":[{"set":{"target":"x","value":"random(1,2)"}},{"notify":"no"},effect]}
        ]})).unwrap();
        let mut s = State::default();
        assert!(
            p.dispatch(&mut s, &Context::default(), "signal.loop")
                .is_err()
        );
        assert_eq!(s, State::default());
    }
}
#[test]
fn directed_edges_follow_identity_not_slot() {
    let p=program(json!({"roles":{"a":{"filter":"female"},"b":{"identity":"merchant"}},
        "variables":{"trust":{"initial":0,"scope":"pair","max":100}},
        "rules":[{"on":"enter.a","do":[{"set":{"target":"a.b.trust","value":"a.b.trust + 60"}}]}]
    })).unwrap();
    let mut c = Context::default();
    let mut s = State::default();
    for (id, amount) in [("a", 60), ("b", 60), ("a", 100)] {
        c.actors = vec![Actor {
            id: format!("Skyrim.esm:00000{id}"),
            female: true,
            ..Default::default()
        }];
        p.advance(&mut s, &c, "1", 0., &[]).unwrap();
        assert_eq!(
            s.values[&s.address("a.b.trust").unwrap()],
            Scalar::Int(amount)
        );
        assert!(!s.values.contains_key(&s.address("b.a.trust").unwrap()));
    }
}
