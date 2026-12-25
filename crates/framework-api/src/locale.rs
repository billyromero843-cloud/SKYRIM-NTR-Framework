//! Versioned locale catalogs. Framework and package catalogs use the same envelope.
use serde::Deserialize;
use std::collections::BTreeMap;

pub const LOCALE_SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LocaleCatalog {
    pub meta: LocaleMeta,
    pub strings: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LocaleMeta {
    pub locale: String,
    pub schema_version: u32,
}
