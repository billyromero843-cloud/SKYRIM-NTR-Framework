//! Content API 0.5. Expressions are data, never host language code.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap as Map;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(untagged)]
pub enum Scalar {
    Bool(bool),
    Int(i64),
    Float(f64),
    Text(String),
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Scope {
    #[default]
    Global,
    Actor,
    Pair,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Variable {
    #[serde(rename = "type")]
    pub kind: Option<String>,
    pub initial: Scalar,
    #[serde(default)]
    pub scope: Scope,
    pub min: Option<f64>,
    pub max: Option<f64>,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct Role {
    pub identity: Option<String>,
    /// Local scene or persistent NPC resource. Never falls back to a nearby actor.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub npc: Option<String>,
    pub references: Vec<String>,
    pub filter: Option<String>,
    pub radius: Option<f64>,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct Quest {
    pub variables: Map<String, Variable>,
    pub roles: Map<String, Role>,
    pub objectives: Map<String, String>,
    pub panels: Vec<Panel>,
    pub rules: Vec<Rule>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Panel {
    pub label: String,
    pub value: Option<String>,
    pub action: Option<String>,
    pub visible: Option<String>,
    pub max: Option<f64>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rule {
    pub on: String,
    #[serde(rename = "if")]
    pub guard: Option<String>,
    #[serde(rename = "do")]
    pub effects: Vec<Effect>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "lowercase")]
pub enum Effect {
    Place {
        id: String,
        title: String,
        body: String,
    },
    Remove(String),
    #[serde(rename = "dismissNpc")]
    DismissNpc(String),
    Set {
        target: String,
        value: String,
    },
    Objective {
        id: String,
        status: String,
    },
    Log(String),
    Notify(String),
    Scene(String),
    Emit(String),
    Send(String),
    Fork {
        task: String,
        hours: f64,
    },
    Join {
        tasks: Vec<String>,
        signal: String,
    },
    Cancel(String),
}
