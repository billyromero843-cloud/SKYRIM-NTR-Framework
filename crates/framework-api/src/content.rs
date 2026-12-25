//! Format 2. Identifiers are stable across translations and save sessions.
use crate::{TextRef, resource::FormTemplate};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct File {
    pub schema_version: u32,
    pub definitions: Vec<Definition>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum Definition {
    Eligibility(Eligibility),
    Personality(Personality),
    RivalTemplate(RivalTemplate),
    TextPool(TextPool),
    EventPrototype(Prototype),
    ScriptedEvent(Script),
}
impl Definition {
    pub fn id(&self) -> &str {
        match self {
            Self::Eligibility(d) => &d.id,
            Self::Personality(d) => &d.id,
            Self::RivalTemplate(d) => &d.id,
            Self::TextPool(d) => &d.id,
            Self::EventPrototype(d) => &d.id,
            Self::ScriptedEvent(d) => &d.id,
        }
    }
}
macro_rules! record {
    ($name:ident {$($(#[$attr:meta])* $key:ident:$ty:ty),* $(,)?}) => {
        #[derive(Debug,Clone,Deserialize,Serialize)]
        #[serde(rename_all="camelCase",deny_unknown_fields)]
        pub struct $name { $($(#[$attr])* pub $key:$ty),* }
    }
}
record!(Eligibility {id:String, sex:Option<String>, #[serde(default)] any_of:Vec<String>, #[serde(default)] references:Vec<String>});
record!(Personality {id:String,growth:BTreeMap<String,f64>,initiative:u8,caution:u8});
record!(RivalTemplate {id:String,name:TextRef,actor_bases:Vec<FormTemplate>, #[serde(rename="match")] criteria:Criteria,
    #[serde(default,skip_serializing_if="Option::is_none")] outfit:Option<Vec<FormTemplate>>,
    #[serde(default)] locations:Vec<String>,initiative:u8,shareable:bool});
record!(Criteria {adult:bool,sex:Option<String>,#[serde(default)] races:Vec<String>,#[serde(default)] voice_types:Vec<String>});
record!(TextPool {id:String,entries:Vec<Entry>});
record!(Entry {
    id: String,
    weight: u32,
    text: TextRef
});
record!(Need {
    id: String,
    min: u8
});
record!(Conditions {#[serde(default)] absence_hours:f64,last_known_location:Option<String>,need:Option<Need>,min_stage:Option<u8>});
record!(Rival {template:String,on_unavailable:Option<String>});
record!(Effect {
    fact: String,
    familiarity_delta: i16
});
record!(Presentation {
    #[serde(rename = "type")]
    kind: String,
    when: String,
    text_pool: String,
    on_read: String
});
record!(Prototype {
    id:String,eligibility:String,initial_personality:Option<String>,category:Category,importance:Importance,
    conditions:Conditions,rival:Option<Rival>,weight:u32,cooldown_hours:f64,initiator:String,
    on_occurrence:Effect,presentation:Presentation, replaces:Option<String>, #[serde(default)] priority:i32
});
record!(Script {
    id:String,eligibility:String,category:Category,importance:Importance,source_event:Option<String>,
    max_stage:Option<u8>,
    #[serde(default)] requires_experience:Vec<String>, #[serde(default)] once_per_source:bool,
    #[serde(default)] once_per_actor:bool, when:String,graph:String,outcomes:BTreeMap<String,Outcome>,
    replaces:Option<String>, #[serde(default)] priority:i32
});
record!(Outcome {decision:Option<String>,knowledge:Option<String>,retry_hours:Option<f64>,
    intervention:Option<u8>, recovery:Option<u8>, choice:Option<String>,
    #[serde(default)] need_delta:BTreeMap<String,i16>,mode:Option<String>,stage:Option<u8>});
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Category {
    Social,
    Breach,
}
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub enum Importance {
    Minor,
    Significant,
    Milestone,
}
