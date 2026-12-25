//! Validation and atomic registration of declarative content packages.
pub mod diagnostics;
mod story;
use framework_api::{
    API_VERSION, TextRef,
    pack::{HookMode, PACKAGE_SCHEMA_VERSION, PackageManifest},
    resource::{RESOURCE_SCHEMA_VERSION, ResourceDefinition, ResourceFile},
    scene::{AtomicAction, SceneGraph},
};
use semver::{Version, VersionReq};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{ErrorKind, Read},
    path::{Component, Path},
};

const MAX_JSON_BYTES: u64 = 1024 * 1024;

// Callers pass a canonical package root and a validated relative path.
fn read_resource(root: &Path, relative: &str) -> Result<String, PackageError> {
    let candidate = root.join(relative).canonicalize()?;
    if !candidate.starts_with(root) || !candidate.metadata()?.is_file() {
        return Err(PackageError::InvalidPath(relative.into()));
    }
    let mut json = String::new();
    fs::File::open(candidate)?
        .take(MAX_JSON_BYTES + 1)
        .read_to_string(&mut json)?;
    if json.len() as u64 > MAX_JSON_BYTES {
        return Err(
            std::io::Error::new(ErrorKind::InvalidData, "package JSON exceeds 1 MiB").into(),
        );
    }
    Ok(json)
}

#[derive(Debug, thiserror::Error)]
pub enum PackageError {
    #[error("cannot read package data: {0}")]
    Read(#[from] std::io::Error),
    #[error("package directory name must match manifest ID {0}")]
    DirectoryId(String),
    #[error("invalid resource {path}: {source}")]
    Resource {
        path: String,
        source: Box<PackageError>,
    },
    #[error(transparent)]
    Catalog(#[from] crate::Error),
    #[error(transparent)]
    Graph(#[from] crate::scene::GraphError),
    #[error("invalid graph trigger: {0}")]
    Trigger(String),
    #[error("invalid hook binding {id}: {reason}")]
    Hook { id: String, reason: String },
    #[error("invalid package dependency: {0}")]
    Dependency(String),
    #[error("invalid package reference: {0}")]
    Reference(String),
    #[error("invalid resource file: {0}")]
    ResourceFile(String),
    #[error("invalid resource definition: {0}")]
    ResourceDefinition(String),
    #[error("invalid package JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("unsupported manifest schema: {0}")]
    Schema(u32),
    #[error("invalid or reserved package ID: {0}")]
    InvalidId(String),
    #[error("invalid version or version requirement: {0}")]
    InvalidVersion(String),
    #[error("framework API {API_VERSION} does not satisfy {0}")]
    IncompatibleApi(String),
    #[error("default locale {0} is not declared")]
    DefaultLocale(String),
    #[error("expected a package-relative resource path, got {0:?}")]
    InvalidPath(String),
}

/// Reads and validates only manifest metadata, not the referenced resources.
pub fn load_manifest(root: impl AsRef<Path>) -> Result<PackageManifest, PackageError> {
    let root = root.as_ref().canonicalize()?;
    let mut m = parse_manifest(&read_resource(&root, "manifest.json")?)?;
    if m.chapters.len() > 32 {
        return Err(PackageError::Reference("too many chapters".into()));
    }
    for path in &m.chapters {
        let part: framework_api::quest::Quest = serde_json::from_str(&read_resource(&root, path)?)?;
        let q = m.quest.get_or_insert_default();
        if part.variables.keys().any(|k| q.variables.contains_key(k))
            || part.roles.keys().any(|k| q.roles.contains_key(k))
            || part.objectives.keys().any(|k| q.objectives.contains_key(k))
        {
            return Err(PackageError::Reference(format!(
                "duplicate chapter definition in {path}"
            )));
        }
        q.variables.extend(part.variables);
        q.roles.extend(part.roles);
        q.objectives.extend(part.objectives);
        q.panels.extend(part.panels);
        q.rules.extend(part.rules);
    }
    Ok(m)
}

/// Validates all package data before registering any of it.
pub fn load_package(
    root: impl AsRef<Path>,
    runtime: &mut crate::Runtime,
) -> Result<PackageManifest, PackageError> {
    let directory = root.as_ref();
    register_package(directory, load_manifest(directory)?, runtime)
}

pub(crate) fn register_package(
    directory: &Path,
    manifest: PackageManifest,
    runtime: &mut crate::Runtime,
) -> Result<PackageManifest, PackageError> {
    if directory.file_name().and_then(|name| name.to_str()) != Some(manifest.id.as_str()) {
        return Err(PackageError::DirectoryId(manifest.id));
    }
    let root = directory.canonicalize()?;
    let version = Version::parse(&manifest.version)
        .map_err(|_| PackageError::InvalidVersion(manifest.version.clone()))?;
    for dependency in &manifest.dependencies {
        let requirement = parse_requirement(&dependency.version)?;
        if !runtime
            .package_versions
            .get(&dependency.id)
            .is_some_and(|version| requirement.matches(version))
        {
            return Err(PackageError::Dependency(format!(
                "unavailable dependency {} {}",
                dependency.id, dependency.version
            )));
        }
    }
    let resource = |path: &str, result: Result<(), PackageError>| {
        result.map_err(|source| PackageError::Resource {
            path: path.into(),
            source: Box::new(source),
        })
    };
    let mut catalogs = BTreeMap::new();
    for (tag, strings) in &manifest.texts {
        catalogs.insert(
            tag.clone(),
            framework_api::locale::LocaleCatalog {
                meta: framework_api::locale::LocaleMeta {
                    locale: tag.clone(),
                    schema_version: 1,
                },
                strings: strings.clone(),
            },
        );
    }
    for (tag, path) in &manifest.locales {
        resource(
            path,
            (|| {
                catalogs.insert(
                    tag.clone(),
                    crate::parse_catalog(tag, &read_resource(&root, path)?)?,
                );
                Ok(())
            })(),
        )?;
    }
    let default_catalog = &catalogs[&manifest.default_locale];
    let can_reference = |owner: &str| {
        owner == manifest.id || manifest.dependencies.iter().any(|dep| dep.id == owner)
    };
    let validate_text = |text: &TextRef| {
        let exists = can_reference(&text.owner)
            && !text.key.trim().is_empty()
            && if text.owner == manifest.id {
                default_catalog.strings.contains_key(&text.key)
            } else {
                runtime.has_default_text(text)
            };
        if exists {
            Ok(())
        } else {
            Err(PackageError::Reference(format!(
                "text {}:{} is outside declared namespaces or missing from its default locale",
                text.owner, text.key
            )))
        }
    };
    for text in [&manifest.title, &manifest.description]
        .into_iter()
        .flatten()
    {
        if text.owner != manifest.id {
            return Err(PackageError::Reference(
                "package metadata must use its own locale".into(),
            ));
        }
        validate_text(text)?;
    }
    let mut resources = BTreeMap::new();
    for path in &manifest.resources {
        resource(
            path,
            (|| {
                let file: ResourceFile = serde_json::from_str(&read_resource(&root, path)?)?;
                if file.schema_version != RESOURCE_SCHEMA_VERSION {
                    return Err(PackageError::ResourceFile(format!(
                        "unsupported schema {}",
                        file.schema_version
                    )));
                }
                for definition in file.definitions {
                    crate::resources::validate_definition(&manifest.id, &definition)
                        .map_err(PackageError::ResourceDefinition)?;
                    match &definition {
                        ResourceDefinition::Npc(npc) => validate_text(&npc.name)?,
                        ResourceDefinition::Item(_) => {}
                        ResourceDefinition::Note(note) => {
                            validate_text(&note.title)?;
                            validate_text(&note.body)?;
                            if let Some(name) = &note.display_name {
                                validate_text(name)?;
                            }
                        }
                    }
                    let id = crate::resources::definition_id(&definition).to_owned();
                    if resources.insert(id.clone(), definition).is_some() {
                        return Err(PackageError::ResourceDefinition(format!(
                            "duplicate ID {id}"
                        )));
                    }
                }
                Ok(())
            })(),
        )?;
    }
    let quest_npc = |id: &str| {
        manifest.quest.is_some()
            && crate::quest::ident(id)
            && matches!(resources.get(&format!("{}:{id}",manifest.id)),Some(ResourceDefinition::Npc(n)) if n.lifetime==framework_api::resource::Lifetime::Persistent && !n.recreate_if_missing)
    };
    if let Some(q) = &manifest.quest {
        for (role, r) in &q.roles {
            if let Some(id) = &r.npc
                && !quest_npc(id)
                && !matches!(resources.get(&format!("{}:{id}",manifest.id)),Some(ResourceDefinition::Npc(n)) if n.lifetime==framework_api::resource::Lifetime::Scene)
            {
                return Err(PackageError::Reference(format!(
                    "invalid local NPC {id} for role {role}"
                )));
            }
        }
        for e in q.rules.iter().flat_map(|r| &r.effects) {
            if let framework_api::quest::Effect::DismissNpc(id) = e
                && !quest_npc(id)
            {
                return Err(PackageError::Reference(format!(
                    "unknown persistent quest NPC {id}"
                )));
            }
        }
    }
    let mut graphs = BTreeMap::new();
    for path in &manifest.graphs {
        resource(
            path,
            (|| {
                let graph: SceneGraph = serde_json::from_str(&read_resource(&root, path)?)?;
                if id_owner(&graph.id) != Some(manifest.id.as_str())
                    || graphs.contains_key(&graph.id)
                {
                    return Err(crate::scene::GraphError(format!(
                        "invalid or duplicate graph ID: {}",
                        graph.id
                    ))
                    .into());
                }
                crate::scene::validate_graph(&graph)?;
                for node in &graph.nodes {
                    let result = match &node.action {
                        AtomicAction::Notify { text } | AtomicAction::DialogueLine { text, .. } => {
                            validate_text(text)
                        }
                        AtomicAction::MessageBox {
                            title,
                            body,
                            choices,
                            ..
                        } => (|| {
                            validate_text(title)?;
                            validate_text(body)?;
                            choices
                                .iter()
                                .try_for_each(|choice| validate_text(&choice.text))
                        })(),
                        AtomicAction::QuestNpc { id, .. } if !quest_npc(id) => Err(
                            PackageError::Reference(format!("unknown persistent quest NPC {id}")),
                        ),
                        AtomicAction::PlaceResource { definition, .. } => {
                            if id_owner(definition).is_some_and(|owner| {
                                can_reference(owner)
                                    && if owner == manifest.id {
                                        resources.contains_key(definition)
                                    } else {
                                        runtime.resource(definition).is_some()
                                    }
                            }) {
                                Ok(())
                            } else {
                                Err(PackageError::Reference(format!(
                                    "resource {definition} is outside declared namespaces or missing"
                                )))
                            }
                        }
                        AtomicAction::CommitState { changes } => {
                            changes.keys().try_for_each(|key| validate_state_key(key))
                        }
                        _ => Ok(()),
                    };
                    result?;
                }
                graphs.insert(graph.id.clone(), graph);
                Ok(())
            })(),
        )?;
    }
    let mut triggers = std::collections::BTreeSet::new();
    for trigger in &manifest.triggers {
        if !matches!(
            trigger.on.as_str(),
            "core:actor.cell_changed" | "core:actor.location_changed"
        ) || !graphs.contains_key(&trigger.graph)
            || !triggers.insert((&trigger.on, &trigger.graph))
        {
            return Err(PackageError::Trigger(format!(
                "{} -> {}",
                trigger.on, trigger.graph
            )));
        }
    }
    validate_hooks(&manifest, &graphs)?;
    let mut definitions = BTreeMap::new();
    for path in &manifest.definitions {
        resource(
            path,
            (|| {
                let raw = read_resource(&root, path)?;
                if manifest.schema_version == 1 {
                    serde_json::from_str::<serde_json::Value>(&raw)?;
                    return Ok(());
                }
                let file = serde_json::from_str::<framework_api::content::File>(&raw)?;
                if file.schema_version != 2 {
                    return Err(PackageError::Schema(file.schema_version));
                }
                for d in file.definitions {
                    let id = d.id().to_string();
                    if id_owner(&id) != Some(&manifest.id)
                        || graphs.contains_key(&id)
                        || resources.contains_key(&id)
                        || definitions.insert(id.clone(), d).is_some()
                    {
                        return Err(PackageError::Reference(format!(
                            "invalid or duplicate definition {id}"
                        )));
                    }
                }
                Ok(())
            })(),
        )?;
    }
    story::validate(&manifest, &definitions, |k| {
        default_catalog.strings.contains_key(k)
    })?;
    crate::content::validate(
        &definitions,
        &graphs,
        |key| {
            if id_owner(key) == Some(&manifest.id) {
                definitions.get(key)
            } else if id_owner(key).is_some_and(can_reference) {
                runtime.definitions.get(key)
            } else {
                None
            }
        },
        validate_text,
    )?;
    for node in graphs.values().flat_map(|g| &g.nodes) {
        if let AtomicAction::QuestSignal { signal } = &node.action
            && (!crate::quest::ident(signal)
                || !manifest
                    .quest
                    .as_ref()
                    .is_some_and(|q| q.rules.iter().any(|r| r.on == format!("signal.{signal}"))))
        {
            return Err(PackageError::Reference(format!(
                "missing scene signal handler: {signal}"
            )));
        }
    }
    if let Some(q) = &manifest.quest {
        let mut program = crate::quest::Program::compile(
            q.clone(),
            &|k| default_catalog.strings.contains_key(k),
            &|g| graphs.contains_key(&format!("{}:{g}", manifest.id)),
        )
        .map_err(PackageError::Reference)?;
        for node in graphs.values().flat_map(|g| &g.nodes) {
            match &node.action {
                AtomicAction::Branch { predicate, .. }
                | AtomicAction::WaitUntil { predicate, .. } => {
                    if let Some(source) = predicate.strip_prefix("quest:") {
                        program
                            .add_condition(source)
                            .map_err(PackageError::Reference)?;
                    }
                }
                AtomicAction::BindActor {
                    reference: Some(r), ..
                } => {
                    if let Some(id) = r.strip_prefix("role:")
                        && !q
                            .roles
                            .get(id)
                            .is_some_and(|r| r.identity.is_none() || r.npc.is_some())
                    {
                        return Err(PackageError::Reference(format!("unknown scene actor {id}")));
                    }
                }
                _ => {}
            }
        }
        runtime
            .quests
            .insert(manifest.id.clone(), std::sync::Arc::new(program));
    } else {
        runtime.quests.remove(&manifest.id);
    }
    runtime
        .definitions
        .retain(|id, _| id_owner(id) != Some(&manifest.id));
    runtime.definitions.extend(definitions);
    runtime
        .catalogs
        .retain(|(owner, _), _| owner != &manifest.id);
    for (tag, catalog) in catalogs {
        runtime.catalogs.insert((manifest.id.clone(), tag), catalog);
    }
    runtime.graphs.insert(manifest.id.clone(), graphs);
    runtime.resources.insert(manifest.id.clone(), resources);
    runtime.set_default_locale(&manifest.id, &manifest.default_locale);
    runtime
        .package_versions
        .insert(manifest.id.clone(), version);
    Ok(manifest)
}

fn validate_hooks(
    manifest: &PackageManifest,
    graphs: &BTreeMap<String, SceneGraph>,
) -> Result<(), PackageError> {
    let mut ids = BTreeSet::new();
    for binding in &manifest.hooks {
        let error = |reason: &str| PackageError::Hook {
            id: binding.id.clone(),
            reason: reason.into(),
        };
        if id_owner(&binding.id) != Some(manifest.id.as_str()) || !ids.insert(&binding.id) {
            return Err(error("invalid, foreign or duplicate binding ID"));
        }
        match binding.hook.as_str() {
            "core:actor.entered" => {}
            "core:response.committed" | "core:stage.changed" => {
                if binding.mode == HookMode::Replace {
                    return Err(error("replace is not allowed for this hook"));
                }
            }
            _ => return Err(error("unknown or unsupported hook")),
        }
        if !graphs.contains_key(&binding.graph) {
            return Err(error("target must be a graph defined by this package"));
        }
    }
    Ok(())
}

fn valid_local_id(id: &str) -> bool {
    !id.is_empty()
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
}

pub(crate) fn id_owner(id: &str) -> Option<&str> {
    let (owner, local) = id.split_once(':')?;
    valid_local_id(local).then_some(owner)
}

fn validate_state_key(key: &str) -> Result<(), PackageError> {
    if key
        .strip_prefix("profile:")
        .is_some_and(|field| valid_local_id(field.strip_prefix("cooldown:").unwrap_or(field)))
    {
        Ok(())
    } else {
        Err(PackageError::Reference(format!(
            "unsupported state key {key}"
        )))
    }
}

fn manifest_field(k: &str) -> bool {
    matches!(
        k,
        "id" | "version"
            | "schemaVersion"
            | "frameworkApi"
            | "defaultLocale"
            | "title"
            | "description"
            | "author"
            | "dependencies"
            | "definitions"
            | "resources"
            | "graphs"
            | "locales"
            | "hooks"
            | "triggers"
            | "story"
            | "quest"
            | "texts"
            | "chapters"
    )
}

pub fn parse_manifest(json: &str) -> Result<PackageManifest, PackageError> {
    let manifest: PackageManifest = serde_json::from_str(json)?;
    if !matches!(manifest.schema_version, 1 | PACKAGE_SCHEMA_VERSION) {
        return Err(PackageError::Schema(manifest.schema_version));
    }
    if manifest.schema_version == 2 {
        let raw: serde_json::Map<String, serde_json::Value> = serde_json::from_str(json)?;
        if let Some(k) = raw.keys().find(|k| !manifest_field(k)) {
            return Err(PackageError::Reference(format!(
                "unknown manifest field {k}"
            )));
        }
    }
    validate_id(&manifest.id)?;
    Version::parse(&manifest.version)
        .map_err(|_| PackageError::InvalidVersion(manifest.version.clone()))?;
    let requirement = parse_requirement(&manifest.framework_api)?;
    let api = if manifest.schema_version == 1 {
        "0.1.0"
    } else {
        API_VERSION
    };
    let has_story = serde_json::from_str::<serde_json::Value>(json)?
        .get("story")
        .is_some();
    let compatible = requirement.matches(&Version::parse(api).expect("API_VERSION is SemVer"))
        || (manifest.schema_version == 2 && requirement.matches(&Version::new(0, 4, 0)))
        || (manifest.schema_version == 2 && requirement.matches(&Version::new(0, 3, 0)))
        || (manifest.schema_version == 2
            && !has_story
            && requirement.matches(&Version::new(0, 2, 0)));
    let extended =
        manifest.quest.is_some() || !manifest.chapters.is_empty() || !manifest.texts.is_empty();
    if !compatible
        || (has_story && manifest.schema_version != 2)
        || (extended
            && (manifest.schema_version != 2 || !requirement.matches(&Version::new(0, 5, 0))))
    {
        return Err(PackageError::IncompatibleApi(manifest.framework_api));
    }
    let mut dependencies = BTreeSet::new();
    for dependency in &manifest.dependencies {
        validate_id(&dependency.id)?;
        parse_requirement(&dependency.version)?;
        if dependency.id == manifest.id || !dependencies.insert(&dependency.id) {
            return Err(PackageError::Dependency(format!(
                "self or duplicate dependency {}",
                dependency.id
            )));
        }
    }
    if manifest.default_locale.is_empty()
        || !(manifest.locales.contains_key(&manifest.default_locale)
            || manifest.texts.contains_key(&manifest.default_locale))
        || manifest
            .texts
            .keys()
            .any(|k| manifest.locales.contains_key(k))
    {
        return Err(PackageError::DefaultLocale(manifest.default_locale));
    }
    let mut paths = BTreeSet::new();
    for relative in manifest
        .definitions
        .iter()
        .chain(&manifest.graphs)
        .chain(&manifest.resources)
        .chain(&manifest.chapters)
        .chain(manifest.locales.values())
    {
        // Validate portable relative paths before any future resource access.
        if (manifest.schema_version == 2 && !paths.insert(relative.to_ascii_lowercase()))
            || !portable_path(relative)
        {
            return Err(PackageError::InvalidPath(relative.clone()));
        }
    }
    Ok(manifest)
}

fn portable_path(relative: &str) -> bool {
    !relative.contains([':', '\\', '\0'])
        && !relative
            .split('/')
            .any(|part| matches!(part, "" | "." | ".."))
        && Path::new(relative)
            .components()
            .all(|part| matches!(part, Component::Normal(_)))
}

fn parse_requirement(value: &str) -> Result<VersionReq, PackageError> {
    VersionReq::parse(value).map_err(|_| PackageError::InvalidVersion(value.into()))
}

fn validate_id(id: &str) -> Result<(), PackageError> {
    if id.split('.').next() != Some("core")
        && id.len() <= 80
        && id.split('.').all(|part| {
            !part.is_empty()
                && part.bytes().all(|c| {
                    c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, b'-' | b'_')
                })
        })
    {
        Ok(())
    } else {
        Err(PackageError::InvalidId(id.into()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXAMPLE: &str = include_str!("../../../examples/author.example/manifest.json");

    #[test]
    fn accepts_example() {
        assert_eq!(parse_manifest(EXAMPLE).unwrap().id, "author.example");
    }

    #[test]
    fn registers_example_locales_and_uses_its_default() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/author.example");
        let mut runtime = crate::Runtime::default();
        let manifest = load_package(root, &mut runtime).unwrap();
        let text = framework_api::TextRef {
            owner: manifest.id,
            key: "greeting.hello".into(),
            args: Default::default(),
        };
        assert_eq!(
            runtime.resolve("zh-CN", &text).unwrap(),
            "Good to see you again."
        );
        assert!(
            runtime
                .resolve(
                    "en-US",
                    &framework_api::TextRef {
                        owner: "core".into(),
                        ..text
                    }
                )
                .is_err()
        );
    }

    #[test]
    fn failed_package_load_does_not_replace_existing_catalogs() {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root =
            std::env::temp_dir().join(format!("framework-package-{}-{nonce}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let package = root.join("author.example");
        fs::create_dir_all(package.join("locales")).unwrap();
        let mut manifest: serde_json::Value = serde_json::from_str(EXAMPLE).unwrap();
        manifest["graphs"] = serde_json::json!([]);
        manifest["resources"] = serde_json::json!([]);
        manifest["locales"]["zh-CN"] = "locales/missing.json".into();
        fs::write(package.join("manifest.json"), manifest.to_string()).unwrap();
        fs::write(
            package.join("locales/en-US.json"),
            include_str!("../../../examples/author.example/locales/en-US.json"),
        )
        .unwrap();
        let mut runtime = crate::Runtime::default();
        runtime.register_locale("author.example", "en-US", r#"{"meta":{"locale":"en-US","schemaVersion":1},"strings":{"greeting.hello":"Old"}}"#).unwrap();
        let result = load_package(&package, &mut runtime);
        fs::remove_dir_all(root).unwrap();
        assert!(
            matches!(result, Err(PackageError::Resource { path, .. }) if path == "locales/missing.json")
        );
        let text = framework_api::TextRef {
            owner: "author.example".into(),
            key: "greeting.hello".into(),
            args: Default::default(),
        };
        assert_eq!(runtime.resolve("en-US", &text).unwrap(), "Old");
    }

    #[test]
    fn rejects_invalid_hooks_and_protected_references() {
        let mut manifest = parse_manifest(EXAMPLE).unwrap();
        let graph: SceneGraph = serde_json::from_str(include_str!(
            "../../../examples/author.example/graphs/greeting.json"
        ))
        .unwrap();
        let graphs = [(graph.id.clone(), graph)].into_iter().collect();
        let valid = framework_api::pack::HookBinding {
            id: "author.example:test".into(),
            hook: "core:actor.entered".into(),
            graph: "author.example:greeting".into(),
            mode: HookMode::Append,
            priority: 0,
            once_per_actor: true,
        };
        for bindings in [
            vec![framework_api::pack::HookBinding {
                id: "core:test".into(),
                ..valid.clone()
            }],
            vec![framework_api::pack::HookBinding {
                graph: "another:greeting".into(),
                ..valid.clone()
            }],
            vec![framework_api::pack::HookBinding {
                hook: "core:unknown".into(),
                ..valid.clone()
            }],
            vec![valid.clone(), valid.clone()],
        ] {
            manifest.hooks = bindings;
            assert!(matches!(
                validate_hooks(&manifest, &graphs),
                Err(PackageError::Hook { .. })
            ));
        }
        for key in [
            "stage",
            "core:stage",
            "profile:other:field",
            "profile:cooldown:",
        ] {
            assert!(validate_state_key(key).is_err(), "{key}");
        }
        for key in [
            "profile:stage",
            "profile:package_field",
            "profile:cooldown:entry",
        ] {
            assert!(validate_state_key(key).is_ok(), "{key}");
        }
    }

    #[test]
    fn rejects_self_duplicate_and_reserved_dependencies() {
        for (dependencies, reserved) in [
            (
                serde_json::json!([{"id": "author.example", "version": "*"}]),
                false,
            ),
            (
                serde_json::json!([{"id": "other", "version": "*"}, {"id": "other", "version": "^1"}]),
                false,
            ),
            (serde_json::json!([{"id": "core", "version": "*"}]), true),
            (
                serde_json::json!([{"id": "core.content", "version": "*"}]),
                true,
            ),
        ] {
            let mut json: serde_json::Value = serde_json::from_str(EXAMPLE).unwrap();
            json["dependencies"] = dependencies;
            match parse_manifest(&json.to_string()) {
                Err(PackageError::InvalidId(_)) if reserved => {}
                Err(PackageError::Dependency(_)) if !reserved => {}
                result => panic!("unexpected dependency validation result: {result:?}"),
            }
        }
    }

    #[test]
    fn rejects_parent_and_absolute_paths() {
        for path in [
            "../en-US.json",
            "locales/../en-US.json",
            "/en-US.json",
            "C:/en-US.json",
            r"locales\\..\\en-US.json",
        ] {
            let mut json: serde_json::Value = serde_json::from_str(EXAMPLE).unwrap();
            json["locales"]["en-US"] = path.into();
            assert!(matches!(
                parse_manifest(&json.to_string()),
                Err(PackageError::InvalidPath(_))
            ));
        }
    }

    #[test]
    fn rejects_bad_versions_and_incompatible_api() {
        assert!(matches!(
            parse_manifest(&EXAMPLE.replace(">=0.1.0, <0.2.0", "banana")),
            Err(PackageError::InvalidVersion(_))
        ));
        assert!(matches!(
            parse_manifest(&EXAMPLE.replace(">=0.1.0, <0.2.0", ">=2.0.0")),
            Err(PackageError::IncompatibleApi(_))
        ));
    }

    #[test]
    fn requires_declared_default_locale_and_reserves_core() {
        assert!(matches!(
            parse_manifest(&EXAMPLE.replace(
                "\"defaultLocale\": \"en-US\"",
                "\"defaultLocale\": \"fr-FR\""
            )),
            Err(PackageError::DefaultLocale(_))
        ));
        assert!(matches!(
            parse_manifest(&EXAMPLE.replace("author.example", "core")),
            Err(PackageError::InvalidId(_))
        ));
    }
}
