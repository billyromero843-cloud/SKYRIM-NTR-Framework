//! Declarative package metadata shared with authoring tools.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const PACKAGE_SCHEMA_VERSION: u32 = 2;

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PackageManifest {
    pub id: String,
    pub version: String,
    pub schema_version: u32,
    pub framework_api: String,
    pub default_locale: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<crate::TextRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<crate::TextRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub author: Option<String>,
    #[serde(default)]
    pub dependencies: Vec<PackageDependency>,
    #[serde(default)]
    pub definitions: Vec<String>,
    #[serde(default)]
    pub resources: Vec<String>,
    #[serde(default)]
    pub graphs: Vec<String>,
    #[serde(default)]
    pub locales: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub texts: BTreeMap<String, BTreeMap<String, String>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub chapters: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quest: Option<crate::quest::Quest>,
    #[serde(default)]
    pub hooks: Vec<HookBinding>,
    #[serde(default)]
    pub triggers: Vec<GraphTrigger>,
    #[serde(default)]
    pub story: crate::story::Story,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct GraphTrigger {
    pub on: String,
    pub graph: String,
    #[serde(default, rename = "oncePerSave")]
    pub once_per_save: bool,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct PackageDependency {
    pub id: String,
    pub version: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HookBinding {
    pub id: String,
    pub hook: String,
    pub mode: HookMode,
    pub graph: String,
    #[serde(default)]
    pub priority: i32,
    #[serde(default)]
    pub once_per_actor: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum HookMode {
    Observe,
    Append,
    Replace,
}
