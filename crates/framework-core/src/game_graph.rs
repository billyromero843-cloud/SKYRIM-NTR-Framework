//! Deterministic discovery and dependency ordering for JSON scene packages.
use crate::{
    Runtime,
    packages::{load_manifest, register_package},
    scene::{SceneRunner, observation_name},
};
use framework_api::{
    pack::{GraphTrigger, HookBinding},
    scene::{ActorId, Observation},
};
use semver::{Version, VersionReq};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

#[derive(Clone, Copy, Default)]
pub(crate) struct WorldSample {
    pub skills: u32,
    pub interior: Option<bool>,
    pub hour: Option<u8>,
    pub weekday: Option<u8>,
    pub weather: Option<&'static str>,
    pub combat: Option<bool>,
}
impl WorldSample {
    pub fn skill(self, name: &str) -> Option<u8> {
        if self.skills >> 31 == 0 {
            return None;
        }
        Some(match name {
            "speech" => self.skills as u8,
            "sneak" => (self.skills >> 8) as u8,
            "illusion" => (self.skills >> 16) as u8,
            "level" => ((self.skills >> 24) & 127) as u8,
            _ => return None,
        })
    }
    pub fn decode(n: u32, interior: bool) -> Self {
        let valid = n >> 31 != 0;
        Self {
            skills: 0,
            interior: Some(interior),
            hour: valid.then_some((n & 31) as u8),
            weekday: valid.then_some(((n >> 5) & 7) as u8),
            combat: valid.then_some(n & 1024 != 0),
            weather: match (n >> 8) & 3 {
                1 => Some("dry"),
                2 => Some("rain"),
                3 => Some("snow"),
                _ => None,
            },
        }
    }
    pub fn within(self, [a, b]: [u8; 2]) -> Option<bool> {
        let h = self.hour?;
        Some(if a < b {
            h >= a && h < b
        } else {
            h >= a || h < b
        })
    }
}
#[test]
fn skill_samples_distinguish_missing_and_zero() {
    let s = WorldSample {
        skills: 0x80000000 | (42 << 24) | (65 << 8) | 45,
        ..Default::default()
    };
    assert_eq!(s.skill("speech"), Some(45));
    assert_eq!(s.skill("level"), Some(42));
    assert_eq!(s.skill("illusion"), Some(0));
    assert_eq!(s.skill("sneak"), Some(65));
    assert_eq!(WorldSample::default().skill("speech"), None);
}
#[test]
fn calendar_window_wraps_and_missing_is_unknown() {
    for (h, yes) in [(20, true), (0, true), (2, false), (19, false)] {
        let s = WorldSample::decode(0x80000000 | h | (5 << 5) | (2 << 8), true);
        assert_eq!(
            (s.within([20, 2]), s.weekday, s.weather),
            (Some(yes), Some(5), Some("rain"))
        );
    }
    assert_eq!(WorldSample::decode(0, true).within([20, 2]), None);
}
#[derive(Default, Clone)]
pub struct GameGraphs {
    pub(crate) world: WorldSample,
    pub runtime: Runtime,
    pub(crate) packages: BTreeMap<String, framework_api::pack::PackageManifest>,
    disabled: BTreeSet<String>,
    pub(crate) repeat_packs: BTreeSet<String>,
    triggers: Vec<GraphTrigger>,
    hooks: Vec<(String, HookBinding)>,
    previous: Option<(String, String, bool)>,
}

impl GameGraphs {
    pub(crate) fn record(&self, key: &str) -> Option<&framework_api::story::Record> {
        let (owner, _) = key.split_once(':')?;
        self.packages.get(owner)?.story.records.get(key)
    }
    pub fn installed_versions(&self) -> impl Iterator<Item = (&str, &str)> {
        self.packages
            .values()
            .map(|m| (m.id.as_str(), m.version.as_str()))
    }
    pub(crate) fn pool(&self, id: &str) -> Option<(&String, &framework_api::story::Pool)> {
        self.packages
            .get(id.split_once(':')?.0)?
            .story
            .pools
            .iter()
            .find(|(_, p)| p.events.contains(id))
    }
    pub(crate) fn rule(&self, id: &str) -> Option<&framework_api::story::Rule> {
        self.packages
            .get(id.split_once(':')?.0)?
            .story
            .rules
            .get(id)
    }
    pub(crate) fn repeats(&self, id: &str) -> bool {
        id.split_once(':')
            .is_some_and(|(owner, _)| self.repeat_packs.contains(owner))
    }
    pub fn scan(root: &Path) -> (Self, Vec<String>) {
        let mut result = Self::default();
        let mut errors = Vec::new();
        let mut candidates = BTreeMap::new();
        let entries = match std::fs::read_dir(root) {
            Ok(entries) => entries,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return (result, errors),
            Err(error) => return (result, vec![error.to_string()]),
        };
        for entry in entries {
            let entry = match entry {
                Ok(entry) => entry,
                Err(error) => {
                    errors.push(error.to_string());
                    continue;
                }
            };
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            match load_manifest(&path) {
                Ok(manifest) if entry.file_name().to_str() == Some(&manifest.id) => {
                    candidates.insert(manifest.id.clone(), (path, manifest));
                }
                Ok(_) => errors.push(format!(
                    "{}: directory does not match package ID",
                    path.display()
                )),
                Err(error) => errors.push(format!("{}: {error}", path.display())),
            }
        }
        while !candidates.is_empty() {
            let before = candidates.len();
            let ids: Vec<_> = candidates.keys().cloned().collect();
            for id in ids {
                let manifest = &candidates[&id].1;
                let invalid = manifest.dependencies.iter().find(|dep| {
                    let version = result
                        .runtime
                        .package_versions
                        .get(&dep.id)
                        .cloned()
                        .or_else(|| {
                            candidates
                                .get(&dep.id)
                                .and_then(|(_, m)| Version::parse(&m.version).ok())
                        });
                    !version.is_some_and(|v| {
                        VersionReq::parse(&dep.version).is_ok_and(|r| r.matches(&v))
                    })
                });
                if let Some(dep) = invalid {
                    errors.push(format!(
                        "{id}: unavailable dependency {} {}",
                        dep.id, dep.version
                    ));
                    candidates.remove(&id);
                    continue;
                }
                if !manifest
                    .dependencies
                    .iter()
                    .all(|dep| result.runtime.package_versions.contains_key(&dep.id))
                {
                    continue;
                }
                let (path, manifest) = candidates.remove(&id).unwrap();
                match register_package(&path, manifest, &mut result.runtime) {
                    Ok(manifest) => {
                        result.triggers.extend(manifest.triggers.iter().cloned());
                        result.hooks.extend(
                            manifest
                                .hooks
                                .iter()
                                .cloned()
                                .map(|binding| (id.clone(), binding)),
                        );
                        result.packages.insert(id, manifest);
                    }
                    Err(error) => errors.push(format!("{id}: {error}")),
                }
            }
            if before == candidates.len() {
                errors.extend(
                    candidates
                        .keys()
                        .map(|id| format!("{id}: dependency cycle or depends on one")),
                );
                break;
            }
        }
        result
            .hooks
            .sort_by(|(left_owner, left), (right_owner, right)| {
                right
                    .priority
                    .cmp(&left.priority)
                    .then_with(|| left_owner.cmp(right_owner))
                    .then_with(|| left.id.cmp(&right.id))
            });
        errors.sort();
        (result, errors)
    }

    pub(crate) fn set_disabled(&mut self, preferences: &BTreeSet<String>) {
        self.disabled = preferences.clone();
        loop {
            let blocked: Vec<_> = self
                .packages
                .values()
                .filter(|pack| {
                    !self.disabled.contains(&pack.id)
                        && pack
                            .dependencies
                            .iter()
                            .any(|dep| self.disabled.contains(&dep.id))
                })
                .map(|pack| pack.id.clone())
                .collect();
            if blocked.is_empty() {
                break;
            }
            self.disabled.extend(blocked);
        }
    }

    pub(crate) fn package_enabled(&self, id: &str) -> bool {
        !self.disabled.contains(id)
    }

    pub(crate) fn graph_enabled(&self, id: &str) -> bool {
        id.split_once(':')
            .is_some_and(|(owner, _)| self.package_enabled(owner))
    }

    /// Validated bindings ordered by descending priority, then ascending owner and binding ID.
    pub fn hooks(&self) -> &[(String, HookBinding)] {
        &self.hooks
    }

    pub fn reset_snapshot(&mut self) {
        self.world = Default::default();
        self.previous = None;
    }

    /// The first valid sample after load seeds the baseline and never emits a trigger.
    #[cfg(test)]
    pub fn sample(&mut self, cell: String, location: String) -> Vec<Observation> {
        self.sample_world(cell, location, true)
    }

    pub fn sample_world(
        &mut self,
        cell: String,
        location: String,
        interior: bool,
    ) -> Vec<Observation> {
        let Some((old_cell, old_location, old_interior)) =
            self.previous
                .replace((cell.clone(), location.clone(), interior))
        else {
            return vec![];
        };
        let mut events = Vec::new();
        if old_cell != cell && (interior || old_interior) {
            events.push(Observation::ActorCellChanged {
                actor: ActorId("player".into()),
                from: Some(old_cell),
                to: cell,
            });
        }
        if old_location != location {
            events.push(Observation::ActorLocationChanged {
                actor: ActorId("player".into()),
                from: (!old_location.is_empty()).then_some(old_location),
                to: location,
            });
        }
        events
    }

    pub(crate) fn matching_triggers(
        &self,
        event: &Observation,
    ) -> impl Iterator<Item = &GraphTrigger> {
        let name = observation_name(event);
        self.triggers
            .iter()
            .filter(move |trigger| trigger.on == name && self.graph_enabled(&trigger.graph))
    }

    pub fn start(
        &self,
        event: &Observation,
        completed: &std::collections::BTreeSet<String>,
    ) -> Option<(String, bool, SceneRunner)> {
        let trigger = self.triggers.iter().find(|trigger| {
            self.graph_enabled(&trigger.graph)
                && trigger.on == observation_name(event)
                && (!trigger.once_per_save
                    || self.repeats(&trigger.graph)
                    || !completed.contains(&trigger.graph))
        })?;
        let mut runner = SceneRunner::new(self.runtime.graph(&trigger.graph)?.clone()).ok()?;
        runner.observe(event.clone());
        Some((trigger.graph.clone(), trigger.once_per_save, runner))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};
    use std::{fs, path::PathBuf};

    #[test]
    fn exterior_grid_changes_do_not_schedule_cell_events() {
        let mut graphs = GameGraphs::default();
        assert!(
            graphs
                .sample_world("1".into(), "wild".into(), false)
                .is_empty()
        );
        assert!(
            graphs
                .sample_world("2".into(), "wild".into(), false)
                .is_empty()
        );
        let changed = graphs.sample_world("3".into(), "town".into(), false);
        assert!(matches!(
            changed.as_slice(),
            [Observation::ActorLocationChanged { .. }]
        ));
        let entered = graphs.sample_world("4".into(), "town".into(), true);
        assert!(matches!(
            entered.as_slice(),
            [Observation::ActorCellChanged { .. }]
        ));
    }

    struct Packs(PathBuf);

    impl Packs {
        fn new() -> Self {
            let nonce = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let root = std::env::temp_dir().join(format!(
                "framework-discovery-{}-{nonce}-{:?}",
                std::process::id(),
                std::thread::current().id()
            ));
            fs::create_dir(&root).unwrap();
            Self(root)
        }

        fn write(&self, id: &str, dependencies: Value, hooks: Value, action: Value) {
            let path = self.0.join(id);
            fs::create_dir(&path).unwrap();
            let graph = format!("{id}:scene");
            let files = [
                (
                    "manifest.json",
                    json!({
                        "id": id, "version": "1.0.0", "schemaVersion": 1,
                        "frameworkApi": "^0.1.0", "defaultLocale": "en-US",
                        "dependencies": dependencies, "hooks": hooks,
                        "graphs": ["scene.json"], "resources": ["resources.json"],
                        "locales": {"en-US": "en.json"},
                        "triggers": [{"on": "core:actor.cell_changed", "graph": graph, "oncePerSave": true}]
                    }),
                ),
                (
                    "scene.json",
                    json!({"id": graph, "entry": "act", "nodes": [
                        {"id": "act", "action": action, "next": "end"},
                        {"id": "end", "action": {"type": "end", "data": {"result": "done"}}}
                    ]}),
                ),
                (
                    "en.json",
                    json!({"meta": {"locale": "en-US", "schemaVersion": 1}, "strings": {"greeting": id}}),
                ),
                (
                    "resources.json",
                    json!({"schemaVersion": 1, "definitions": [{
                        "type": "note", "id": format!("{id}:note"), "lifetime": "scene",
                        "title": {"owner": id, "key": "greeting"}, "body": {"owner": id, "key": "greeting"}
                    }]}),
                ),
            ];
            for (name, value) in files {
                fs::write(path.join(name), value.to_string()).unwrap();
            }
        }
    }

    impl Drop for Packs {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn hook(id: &str, on: &str, mode: &str, graph: &str, priority: i32) -> Value {
        json!({"id": id, "hook": on, "mode": mode, "graph": graph, "priority": priority})
    }

    fn notify(owner: &str, key: &str) -> Value {
        json!({"type": "notify", "data": {"text": {"owner": owner, "key": key}}})
    }

    #[test]
    fn disabled_dependency_blocks_transitive_triggers_without_changing_preferences() {
        let packs = Packs::new();
        packs.write("a.base", json!([]), json!([]), notify("a.base", "greeting"));
        packs.write(
            "b.child",
            json!([{"id":"a.base","version":"^1"}]),
            json!([]),
            notify("b.child", "greeting"),
        );
        packs.write(
            "c.child",
            json!([{"id":"b.child","version":"^1"}]),
            json!([]),
            notify("c.child", "greeting"),
        );
        let (mut graphs, errors) = GameGraphs::scan(&packs.0);
        assert!(errors.is_empty(), "{errors:?}");
        let event = Observation::ActorCellChanged {
            actor: ActorId("player".into()),
            from: None,
            to: "1".into(),
        };
        graphs.set_disabled(&BTreeSet::from(["a.base".into()]));
        assert_eq!(graphs.matching_triggers(&event).count(), 0);
        graphs.set_disabled(&BTreeSet::new());
        assert_eq!(graphs.matching_triggers(&event).count(), 3);
    }

    #[test]
    fn discovers_dependencies_sorts_hooks_and_runs_legacy_triggers() {
        let packs = Packs::new();
        let dep = json!([{"id": "z.base", "version": "^1"}]);
        packs.write(
            "a.child",
            dep.clone(),
            json!([
                hook(
                    "a.child:z",
                    "core:actor.entered",
                    "replace",
                    "a.child:scene",
                    5
                ),
                hook(
                    "a.child:a",
                    "core:actor.entered",
                    "append",
                    "a.child:scene",
                    5
                ),
                hook(
                    "a.child:tail",
                    "core:stage.changed",
                    "observe",
                    "a.child:scene",
                    -1
                )
            ]),
            notify("z.base", "greeting"),
        );
        packs.write(
            "b.resource",
            dep,
            json!([]),
            json!({"type": "place_resource", "data": {
                "definition": "z.base:note", "slot": "note", "target_slot": "target"
            }}),
        );
        packs.write(
            "z.base",
            json!([]),
            json!([
                hook(
                    "z.base:high",
                    "core:response.committed",
                    "append",
                    "z.base:scene",
                    10
                ),
                hook(
                    "z.base:tie",
                    "core:actor.entered",
                    "observe",
                    "z.base:scene",
                    5
                )
            ]),
            notify("z.base", "greeting"),
        );

        let (mut game, errors) = GameGraphs::scan(&packs.0);
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(game.runtime.graph_ids().count(), 3);
        assert_eq!(
            game.hooks()
                .iter()
                .map(|(owner, hook)| (owner.as_str(), hook.id.as_str()))
                .collect::<Vec<_>>(),
            [
                ("z.base", "z.base:high"),
                ("a.child", "a.child:a"),
                ("a.child", "a.child:z"),
                ("z.base", "z.base:tie"),
                ("a.child", "a.child:tail")
            ]
        );
        assert!(game.sample("A".into(), "".into()).is_empty());
        let events = game.sample("B".into(), "".into());
        let (graph, once, _) = game.start(&events[0], &Default::default()).unwrap();
        assert_eq!(graph, "z.base:scene");
        assert!(once);
        let (other, _, _) = game
            .start(&events[0], &[graph].into_iter().collect())
            .unwrap();
        assert_eq!(other, "a.child:scene");
    }

    #[test]
    fn example_packages_still_load() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
        let mut runtime = Runtime::default();
        for id in ["author.example", "ntr.scene-example", "ntr.resource-probe"] {
            crate::packages::load_package(root.join(id), &mut runtime).unwrap();
        }
        assert!(runtime.graph("author.example:greeting").is_some());
        assert!(runtime.graph("ntr.scene-example:courier").is_some());
        assert!(runtime.resource("ntr.resource-probe:note").is_some());
    }

    #[test]
    fn isolates_failed_packs_and_their_dependents() {
        let packs = Packs::new();
        let dependency = |id: &str, version: &str| json!([{"id": id, "version": version}]);
        packs.write("okay", json!([]), json!([]), notify("okay", "greeting"));
        packs.write(
            "bad",
            json!([]),
            json!([
                hook("bad:okay", "core:actor.entered", "append", "bad:scene", 0),
                hook(
                    "bad:invalid",
                    "core:response.committed",
                    "replace",
                    "bad:scene",
                    0
                )
            ]),
            notify("bad", "greeting"),
        );
        for (id, dependencies) in [
            ("child", dependency("bad", "^1")),
            ("incompatible", dependency("okay", "^2")),
            ("cycle-a", dependency("cycle-b", "^1")),
            ("cycle-b", dependency("cycle-a", "^1")),
            ("missing", dependency("absent", "^1")),
            ("undeclared", json!([])),
        ] {
            packs.write(id, dependencies, json!([]), notify("okay", "greeting"));
        }
        let (game, errors) = GameGraphs::scan(&packs.0);
        assert_eq!(game.runtime.graph_ids().collect::<Vec<_>>(), ["okay:scene"]);
        assert_eq!(errors.len(), 7, "{errors:?}");
        for (id, diagnostic) in [
            ("bad", "replace is not allowed"),
            ("child", "unavailable dependency bad"),
            ("incompatible", "unavailable dependency okay"),
            ("cycle-a", "dependency cycle"),
            ("cycle-b", "dependency cycle"),
            ("missing", "unavailable dependency absent"),
            ("undeclared", "outside declared namespaces"),
        ] {
            assert!(
                errors.iter().any(
                    |error| error.starts_with(&format!("{id}: ")) && error.contains(diagnostic)
                ),
                "{errors:?}"
            );
            assert!(game.runtime.resource(&format!("{id}:note")).is_none());
            let text = framework_api::TextRef {
                owner: id.into(),
                key: "greeting".into(),
                args: Default::default(),
            };
            assert!(game.runtime.resolve("en-US", &text).is_err());
        }
        assert!(game.hooks().is_empty());
    }
}
