//! JSON-only dynamic resource contracts. Skyrim handles the actual host objects.
use crate::TextRef;
use serde::{Deserialize, Serialize};

pub const RESOURCE_SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResourceFile {
    pub schema_version: u32,
    pub definitions: Vec<ResourceDefinition>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ResourceDefinition {
    Npc(NpcDefinition),
    Item(ItemDefinition),
    Note(NoteDefinition),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FormTemplate {
    pub plugin: String,
    pub form_id: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NpcDefinition {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outfit: Option<Vec<FormTemplate>>,
    pub template: FormTemplate,
    pub name: TextRef,
    pub lifetime: Lifetime,
    #[serde(default)]
    pub recreate_if_missing: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemDefinition {
    pub id: String,
    pub template: FormTemplate,
    pub quantity: u16,
    pub lifetime: Lifetime,
    #[serde(default)]
    pub recreate_if_missing: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NoteDefinition {
    pub id: String,
    pub title: TextRef,
    pub body: TextRef,
    /// Optional name of the placed reference; independent of the reader title.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display_name: Option<TextRef>,
    #[serde(default)]
    pub item_template: Option<FormTemplate>,
    pub lifetime: Lifetime,
    #[serde(default)]
    pub recreate_if_missing: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Lifetime {
    Scene,
    Event,
    Persistent,
    UntilExplicitRelease,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ResourceInstanceId(pub String);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResourceState {
    Requested,
    Active,
    Missing,
    Orphaned,
    Released,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResourceObservation {
    Changed {
        instance: ResourceInstanceId,
        state: ResourceState,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResourceCommand {
    SpawnActorFromTemplate {
        instance: ResourceInstanceId,
        template: FormTemplate,
    },
    SetActorDisplayName {
        instance: ResourceInstanceId,
        name: String,
    },
    SpawnItemFromTemplate {
        instance: ResourceInstanceId,
        template: FormTemplate,
    },
    PlaceItem {
        instance: ResourceInstanceId,
        target: String,
    },
    ShowDynamicNote {
        instance: ResourceInstanceId,
    },
    DestroyOwnedInstance {
        instance: ResourceInstanceId,
    },
    ResolveFormTemplate {
        template: FormTemplate,
    },
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn resource_file_round_trips() {
        let file = ResourceFile {
            schema_version: 1,
            definitions: vec![ResourceDefinition::Npc(NpcDefinition {
                id: "author.example:elf".into(),
                outfit: None,
                template: FormTemplate {
                    plugin: "Skyrim.esm".into(),
                    form_id: 0x13BBD,
                },
                name: TextRef {
                    owner: "author.example".into(),
                    key: "npc.elf".into(),
                    args: Default::default(),
                },
                lifetime: Lifetime::Scene,
                recreate_if_missing: false,
            })],
        };
        assert_eq!(
            file,
            serde_json::from_str(&serde_json::to_string(&file).unwrap()).unwrap()
        );
    }
}
