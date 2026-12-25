//! Optional content API 0.4. Rules belong to the declaring package.
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Story {
    pub pacing: Option<Pacing>,
    pub traits: BTreeMap<String, Trait>,
    pub records: BTreeMap<String, Record>,
    pub visitor_profiles: BTreeMap<String, String>,
    pub compatible_saves: BTreeSet<String>,
    pub exports: BTreeSet<String>,
    pub optional: BTreeSet<String>,
    pub rules: BTreeMap<String, Rule>,
    pub varied_personalities: BTreeSet<String>,
    pub test_captions: Option<[String; 5]>,
    pub pools: BTreeMap<String, Pool>,
    pub progress: BTreeSet<String>,
    pub endings: BTreeSet<String>,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Pacing {
    pub min_hours: f64,
    pub actor_hours: f64,
    pub daily_limit: Option<u32>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Trait {
    pub base: u8,
    #[serde(default)]
    pub spread: u8,
    #[serde(default)]
    pub overrides: BTreeMap<String, u8>,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Record {
    pub intensity: Option<u8>,
    pub kind: String,
    #[serde(default)]
    pub labels: BTreeMap<String, String>,
    pub confidence: Option<u8>,
    pub source: Option<String>,
    pub ttl_hours: Option<f64>,
}
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Pool {
    pub events: BTreeSet<String>,
    pub requires: Condition,
    pub factor: f64,
    pub cooldown_hours: f64,
    pub limit: Option<u32>,
    #[serde(default)]
    pub avoid_repeat: bool,
}
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Rule {
    pub schedule: Option<Schedule>,
    pub interaction: Option<String>,
    pub requires: Option<Condition>,
    pub from_event: Option<String>,
    pub meeting: Option<Meeting>,
    pub action: Option<String>,
    pub outcomes: BTreeMap<String, Vec<Change>>,
    pub on_interrupt: BTreeMap<String, Vec<Change>>,
    pub variants: Vec<Variant>,
    pub weights: Vec<Weight>,
    pub reveal: Option<Condition>,
    pub on_witness: Vec<Change>,
    pub finish_on_interrupt: BTreeSet<String>,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Schedule {
    pub every_hours: f64,
    #[serde(default)]
    pub offset_hours: f64,
    pub window_hours: f64,
    #[serde(default)]
    pub venues: BTreeSet<String>,
}
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Meeting {
    pub appointment_hours: [f64; 2],
    pub cross_cell_hours: f64,
    pub duration_hours: f64,
    pub greeting: String,
    pub arrival: bool,
    pub departure: bool,
    pub reuse_actor: bool,
}
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Variant {
    pub requires: Condition,
    pub texts: BTreeMap<String, String>,
}
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Weight {
    pub requires: Condition,
    pub factor: f64,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq, Default, Copy)]
#[serde(rename_all = "camelCase")]
pub enum Scope {
    Global,
    #[default]
    Actor,
    Pair,
}
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Change {
    pub key: String,
    #[serde(default)]
    pub scope: Scope,
    pub value: String,
}
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub enum Condition {
    After { key: String, hours: f64 },
    Skill { name: String, min: u8 },
    Trait { key: String, min: u8 },
    Intensity { key: String, min: u8 },
    Evidence { key: String, min: u8 },
    All(Vec<Condition>),
    Any(Vec<Condition>),
    Not(Box<Condition>),
    State(Change),
    Completed(String),
    Known(String),
    Witnessed(String),
    Result { event: String, value: String },
    LastDecision(String),
    Location(String),
    Interior(bool),
    Combat(bool),
    Weather(String),
    Hours([u8; 2]),
    Weekday(u8),
    Stage(u8),
    PairStage(u8),
    Meetings(u64),
    TrustBelow(f64),
    Familiarity(f64),
    Attraction(f64),
}
