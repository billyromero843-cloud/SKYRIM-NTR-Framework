//! Host-independent core. Framework and content catalogs are separate owners.
mod content;
pub mod game_graph;
pub mod native_scenes;
pub mod packages;
pub mod profiles;
mod quest;
mod resource_probe;
pub mod resources;
pub mod scene;
mod settings_bridge;
mod simulation;

use framework_api::{
    TextRef,
    locale::{LOCALE_SCHEMA_VERSION, LocaleCatalog},
};
use std::collections::BTreeMap;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("invalid locale JSON: {0}")]
    InvalidJson(#[from] serde_json::Error),
    #[error("locale metadata did not match {0} or its schema is unsupported")]
    InvalidCatalog(String),
    #[error("missing text: {owner}:{key}")]
    MissingText { owner: String, key: String },
}

pub(crate) fn parse_catalog(locale: &str, json: &str) -> Result<LocaleCatalog, Error> {
    let catalog: LocaleCatalog = serde_json::from_str(json)?;
    if catalog.meta.locale != locale || catalog.meta.schema_version != LOCALE_SCHEMA_VERSION {
        return Err(Error::InvalidCatalog(locale.into()));
    }
    Ok(catalog)
}

#[derive(Default, Clone)]
pub struct Runtime {
    quests: BTreeMap<String, std::sync::Arc<quest::Program>>,
    definitions: BTreeMap<String, framework_api::content::Definition>,
    catalogs: BTreeMap<(String, String), LocaleCatalog>,
    default_locales: BTreeMap<String, String>,
    graphs: BTreeMap<String, BTreeMap<String, framework_api::scene::SceneGraph>>,
    resources: BTreeMap<String, BTreeMap<String, framework_api::resource::ResourceDefinition>>,
    observations: Vec<framework_api::scene::Observation>,
    package_versions: BTreeMap<String, semver::Version>,
}

impl Runtime {
    pub fn register_locale(&mut self, owner: &str, locale: &str, json: &str) -> Result<(), Error> {
        let catalog = parse_catalog(locale, json)?;
        self.catalogs.insert((owner.into(), locale.into()), catalog);
        Ok(())
    }

    pub fn graph_ids(&self) -> impl Iterator<Item = &str> {
        self.graphs
            .values()
            .flat_map(|graphs| graphs.keys().map(String::as_str))
    }

    pub fn graph(&self, id: &str) -> Option<&framework_api::scene::SceneGraph> {
        let (owner, _) = id.split_once(':')?;
        self.graphs.get(owner)?.get(id)
    }

    pub fn resource(&self, id: &str) -> Option<&framework_api::resource::ResourceDefinition> {
        let (owner, _) = id.split_once(':')?;
        self.resources.get(owner)?.get(id)
    }

    pub fn ingest_observation(&mut self, observation: framework_api::scene::Observation) {
        self.observations.push(observation);
    }

    pub fn observations(&self) -> &[framework_api::scene::Observation] {
        &self.observations
    }

    pub fn take_observations(&mut self) -> Vec<framework_api::scene::Observation> {
        std::mem::take(&mut self.observations)
    }

    /// Sets the fallback for a single namespace, independent of other packages.
    pub fn set_default_locale(&mut self, owner: &str, locale: &str) {
        self.default_locales.insert(owner.into(), locale.into());
    }

    fn has_default_text(&self, text: &TextRef) -> bool {
        self.default_locales.get(&text.owner).is_some_and(|tag| {
            self.catalogs
                .get(&(text.owner.clone(), tag.clone()))
                .is_some_and(|catalog| catalog.strings.contains_key(&text.key))
        })
    }

    /// Exact language, then progressively less specific tags, then the owner's default.
    /// A script tag is preserved when falling back (e.g. zh-Hant-TW → zh-Hant).
    pub fn resolve(&self, locale: &str, text: &TextRef) -> Result<String, Error> {
        let lookup = |tag: &str| {
            self.catalogs
                .get(&(text.owner.clone(), tag.into()))
                .and_then(|catalog| catalog.strings.get(&text.key))
        };
        let mut tag = locale;
        let value = loop {
            if let Some(value) = lookup(tag) {
                break Some(value);
            }
            let Some((parent, _)) = tag.rsplit_once('-') else {
                break None;
            };
            // Do not further reduce a language-script pair to a language alone.
            if parent.len() <= 3 && tag.split('-').nth(1).is_some_and(|part| part.len() == 4) {
                break None;
            }
            tag = parent;
        }
        .or_else(|| {
            self.default_locales
                .get(&text.owner)
                .and_then(|tag| lookup(tag))
        })
        .ok_or_else(|| Error::MissingText {
            owner: text.owner.clone(),
            key: text.key.clone(),
        })?;
        // Single-pass substitution: inserted argument values are never reinterpreted.
        let mut output = String::new();
        let mut remaining = value.as_str();
        while let Some(start) = remaining.find('{') {
            output.push_str(&remaining[..start]);
            remaining = &remaining[start..];
            let Some(end) = remaining.find('}') else {
                break;
            };
            let token = &remaining[1..end];
            if let Some(argument) = text.args.get(token) {
                output.push_str(argument);
            } else {
                output.push_str(&remaining[..=end]);
            }
            remaining = &remaining[end + 1..];
        }
        output.push_str(remaining);
        Ok(output)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reference(owner: &str) -> TextRef {
        TextRef {
            owner: owner.into(),
            key: "ready".into(),
            args: BTreeMap::new(),
        }
    }

    #[test]
    fn owners_are_isolated() {
        let mut runtime = Runtime::default();
        runtime
            .register_locale(
                "core",
                "en-US",
                r#"{"meta":{"locale":"en-US","schemaVersion":1},"strings":{"ready":"Framework ready"}}"#,
            )
            .unwrap();
        runtime
            .register_locale(
                "author.example",
                "en-US",
                r#"{"meta":{"locale":"en-US","schemaVersion":1},"strings":{"ready":"Package ready"}}"#,
            )
            .unwrap();
        assert_eq!(
            runtime.resolve("en-US", &reference("core")).unwrap(),
            "Framework ready"
        );
        assert_eq!(
            runtime
                .resolve("en-US", &reference("author.example"))
                .unwrap(),
            "Package ready"
        );
        assert!(runtime.resolve("en-US", &reference("unknown")).is_err());
    }

    #[test]
    fn malformed_catalog_is_rejected() {
        assert!(
            Runtime::default()
                .register_locale("core", "en-US", "invalid")
                .is_err()
        );
    }

    #[test]
    fn arguments_are_not_recursively_expanded() {
        let mut runtime = Runtime::default();
        runtime
            .register_locale("core", "en-US", r#"{"meta":{"locale":"en-US","schemaVersion":1},"strings":{"ready":"Hello {a} {b}"}}"#)
            .unwrap();
        let mut text = reference("core");
        text.args.insert("a".into(), "{b}".into());
        text.args.insert("b".into(), "player".into());
        assert_eq!(runtime.resolve("en-US", &text).unwrap(), "Hello {b} player");
    }
}
