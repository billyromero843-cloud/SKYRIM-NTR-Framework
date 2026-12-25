//! Shared, serializable contracts. No Skyrim objects or runtime dependencies.
pub mod content;
pub mod locale;
pub mod pack;
pub mod quest;
pub mod story;

pub mod resource;
pub mod scene;

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const API_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TextRef {
    pub owner: String,
    pub key: String,
    #[serde(default)]
    pub args: BTreeMap<String, String>,
}

/// The adapter, not the core, knows how to show a game notification.
pub trait GameHost {
    type Error;
    fn notify(&mut self, text: &str) -> Result<(), Self::Error>;
}
