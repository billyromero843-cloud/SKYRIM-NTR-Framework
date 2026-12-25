//! Dynamic resource registry and host-independent instance management.
use crate::Runtime;
use framework_api::resource::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub(crate) fn valid_outfit(items: Option<&[FormTemplate]>) -> bool {
    items.is_none_or(|list| {
        list.len() <= 16
            && list.iter().enumerate().all(|(i, item)| {
                let plugin = item.plugin.to_ascii_lowercase();
                (1..=0xffffff).contains(&item.form_id)
                    && plugin.len() <= 255
                    && !plugin.contains(['|', ':', '/', '\\', '\0'])
                    && [".esp", ".esm", ".esl"]
                        .iter()
                        .any(|x| plugin.ends_with(x) && plugin.len() > 4)
                    && !list[..i].iter().any(|prev| {
                        prev.form_id == item.form_id && prev.plugin.eq_ignore_ascii_case(&plugin)
                    })
            })
    })
}
// Internal spawn ABI only. A bare plugin preserves the default wardrobe.
pub(crate) fn spawn_plugin(
    base: &FormTemplate,
    items: Option<&[FormTemplate]>,
) -> Result<String, String> {
    if base.plugin.contains('|') || !valid_outfit(items) {
        return Err("invalid outfit".into());
    }
    let mut spec = base.plugin.clone();
    if let Some(list) = items {
        if list.is_empty() {
            spec.push('|');
        }
        for item in list {
            spec.push_str(&format!("|{}:{}", item.form_id, item.plugin));
        }
    }
    Ok(spec)
}

#[test]
fn wardrobe_distinguishes_defaults_empty_and_custom() {
    let base = FormTemplate {
        plugin: "Skyrim.esm".into(),
        form_id: 95500,
    };
    let item = FormTemplate {
        plugin: "Clothes.esl".into(),
        form_id: 2048,
    };
    assert_eq!(spawn_plugin(&base, None).unwrap(), "Skyrim.esm");
    assert_eq!(spawn_plugin(&base, Some(&[])).unwrap(), "Skyrim.esm|");
    assert_eq!(
        spawn_plugin(&base, Some(std::slice::from_ref(&item))).unwrap(),
        "Skyrim.esm|2048:Clothes.esl"
    );
    assert!(spawn_plugin(&base, Some(&[item.clone(), item])).is_err());
    assert!(!valid_outfit(Some(&[FormTemplate {
        plugin: "a|b.esp".into(),
        form_id: 1
    }])));
}

pub(crate) fn definition_id(def: &ResourceDefinition) -> &str {
    match def {
        ResourceDefinition::Npc(d) => &d.id,
        ResourceDefinition::Item(d) => &d.id,
        ResourceDefinition::Note(d) => &d.id,
    }
}

pub(crate) fn validate_definition(owner: &str, def: &ResourceDefinition) -> Result<(), String> {
    let id = definition_id(def);
    let valid_id = id.split_once(':').is_some_and(|(prefix, local)| {
        prefix == owner
            && !local.is_empty()
            && local
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
    });
    let form = |f: &FormTemplate| {
        let name = f.plugin.to_ascii_lowercase();
        !f.plugin.contains(['/', '\\', ':', '\0'])
            && [".esm", ".esp", ".esl"]
                .iter()
                .any(|ext| name.ends_with(ext) && name.len() > ext.len())
            && (1..=0x00ff_ffff).contains(&f.form_id)
    };
    let text = |t: &framework_api::TextRef| t.owner == owner && !t.key.trim().is_empty();
    let valid = match def {
        ResourceDefinition::Npc(d) => {
            form(&d.template)
                && !d.template.plugin.contains('|')
                && text(&d.name)
                && valid_outfit(d.outfit.as_deref())
        }
        ResourceDefinition::Item(d) => form(&d.template) && (1..=100).contains(&d.quantity),
        ResourceDefinition::Note(d) => {
            text(&d.title)
                && text(&d.body)
                && d.display_name.as_ref().is_none_or(text)
                && d.item_template.as_ref().is_none_or(form)
        }
    };
    if valid_id && valid {
        Ok(())
    } else {
        Err(format!("invalid resource definition: {id}"))
    }
}

/// Stable key within a scene/event occurrence. The scheduler supplies a unique scope.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct InstanceKey {
    pub scope: String,
    pub slot: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Instance {
    pub key: InstanceKey,
    pub definition: ResourceDefinition,
    pub target: String,
    /// Opaque host reference, remapped by the Skyrim adapter before use after a load.
    pub reference: String,
}

/// A successful call must mean the object is usable, not merely queued. A failed spawn
/// must leave no object behind. A note with no template can use a virtual interaction.
pub trait ResourceHost {
    fn spawn(&mut self, request: Placement<'_>) -> Result<String, String>;
    fn release(&mut self, instance: &Instance) -> Result<(), String>;
}

#[derive(Debug)]
pub enum Placement<'a> {
    Actor {
        outfit: Option<&'a [FormTemplate]>,
        template: &'a FormTemplate,
        name: String,
        target: &'a str,
    },
    Item {
        template: &'a FormTemplate,
        quantity: u16,
        target: &'a str,
    },
    Note {
        template: Option<&'a FormTemplate>,
        target: &'a str,
        name: Option<String>,
    },
}

#[derive(Debug, Default)]
pub struct ResourceInstances {
    entries: BTreeMap<InstanceKey, Instance>,
}

impl ResourceInstances {
    pub(crate) fn get(&self, key: &InstanceKey) -> Option<&Instance> {
        self.entries.get(key)
    }
    // A pending dismissal survives saves and continues to block spawning a replacement.
    pub(crate) fn retire_npc(&mut self, pack: &str, id: &str) {
        let old = InstanceKey {
            scope: format!("npc:{pack}"),
            slot: id.into(),
        };
        let new = InstanceKey {
            scope: format!("retiring:{pack}"),
            slot: id.into(),
        };
        if !self.entries.contains_key(&new)
            && let Some(mut actor) = self.entries.remove(&old)
        {
            actor.key = new.clone();
            self.entries.insert(new, actor);
        }
    }
    pub(crate) fn handoff_rival(&mut self, from: String, to: String) {
        let old = InstanceKey {
            scope: from,
            slot: "rival".into(),
        };
        let new = InstanceKey {
            scope: to,
            slot: "rival".into(),
        };
        if !self.entries.contains_key(&new) {
            if let Some(mut instance) = self.entries.remove(&old) {
                instance.key = new.clone();
                self.entries.insert(new, instance);
            }
        }
    }
    pub fn entries(&self) -> impl Iterator<Item = &Instance> {
        self.entries.values()
    }

    pub fn restore(instances: Vec<Instance>) -> Result<Self, String> {
        let mut entries = BTreeMap::new();
        let mut references = std::collections::BTreeSet::new();
        for instance in instances {
            if instance.key.scope.is_empty()
                || instance.key.slot.is_empty()
                || !references.insert(instance.reference.clone())
                || entries.insert(instance.key.clone(), instance).is_some()
            {
                return Err("invalid or duplicate instance".into());
            }
        }
        Ok(Self { entries })
    }

    pub fn create<'a>(
        &'a mut self,
        runtime: &Runtime,
        host: &mut impl ResourceHost,
        key: InstanceKey,
        definition_id: &str,
        target: &str,
        locale: &str,
    ) -> Result<&'a Instance, String> {
        let definition = runtime
            .resource(definition_id)
            .ok_or("resource definition missing")?;
        self.create_definition(runtime, host, key, definition, target, locale)
    }

    pub(crate) fn create_definition<'a>(
        &'a mut self,
        runtime: &Runtime,
        host: &mut impl ResourceHost,
        key: InstanceKey,
        definition: &ResourceDefinition,
        target: &str,
        locale: &str,
    ) -> Result<&'a Instance, String> {
        if key.scope.trim().is_empty() || key.slot.trim().is_empty() || target.trim().is_empty() {
            return Err("instance scope, slot and target must not be empty".into());
        }
        if let Some(existing) = self.entries.get(&key) {
            if existing.definition != *definition || existing.target != target {
                return Err("instance key already used for another placement".into());
            }
        } else {
            let placement = match definition {
                ResourceDefinition::Npc(d) => Placement::Actor {
                    outfit: d.outfit.as_deref(),
                    template: &d.template,
                    name: runtime
                        .resolve(locale, &d.name)
                        .map_err(|e| e.to_string())?,
                    target,
                },
                ResourceDefinition::Item(d) => Placement::Item {
                    template: &d.template,
                    quantity: d.quantity,
                    target,
                },
                ResourceDefinition::Note(d) => Placement::Note {
                    template: d.item_template.as_ref(),
                    target,
                    name: d
                        .display_name
                        .as_ref()
                        .map(|name| runtime.resolve(locale, name).map_err(|e| e.to_string()))
                        .transpose()?,
                },
            };
            let reference = host.spawn(placement)?;
            self.entries.insert(
                key.clone(),
                Instance {
                    key: key.clone(),
                    definition: definition.clone(),
                    target: target.into(),
                    reference,
                },
            );
        }
        Ok(&self.entries[&key])
    }

    /// Use the instance's own text references, not a common paper template's text.
    pub fn read_note(
        &self,
        runtime: &Runtime,
        key: &InstanceKey,
        locale: &str,
    ) -> Result<(String, String), String> {
        let Some(Instance {
            definition: ResourceDefinition::Note(note),
            ..
        }) = self.entries.get(key)
        else {
            return Err("not an active note instance".into());
        };
        Ok((
            runtime
                .resolve(locale, &note.title)
                .map_err(|e| e.to_string())?,
            runtime
                .resolve(locale, &note.body)
                .map_err(|e| e.to_string())?,
        ))
    }

    pub fn release(
        &mut self,
        host: &mut impl ResourceHost,
        key: &InstanceKey,
    ) -> Result<bool, String> {
        let Some(instance) = self.entries.get(key) else {
            return Ok(false);
        };
        host.release(instance)?;
        self.entries.remove(key);
        Ok(true)
    }

    /// Releases only scene-lifetime resources in the given scope. Failures remain retryable.
    pub fn release_scene(
        &mut self,
        host: &mut impl ResourceHost,
        scope: &str,
    ) -> Vec<(InstanceKey, String)> {
        let keys: Vec<_> = self
            .entries
            .values()
            .filter(|i| i.key.scope == scope && lifetime(&i.definition) == Lifetime::Scene)
            .map(|i| i.key.clone())
            .collect();
        keys.into_iter()
            .filter_map(|key| self.release(host, &key).err().map(|e| (key, e)))
            .collect()
    }
}

fn lifetime(def: &ResourceDefinition) -> Lifetime {
    match def {
        ResourceDefinition::Npc(d) => d.lifetime,
        ResourceDefinition::Item(d) => d.lifetime,
        ResourceDefinition::Note(d) => d.lifetime,
    }
}
