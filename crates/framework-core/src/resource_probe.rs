//! Fixed, opt-in native resource smoke test. No automatic story or world changes.
use crate::{Runtime, packages::load_package};
use framework_api::resource::{FormTemplate, ResourceDefinition};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    ffi::{CString, c_char},
    path::Path,
};

const PACKAGE: &str = "ntr.resource-probe";
const ACTOR: &str = "ntr.resource-probe:actor";
const NOTE: &str = "ntr.resource-probe:note";

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ProbeRefs {
    actor: Option<u32>,
    note: Option<u32>,
}
impl ProbeRefs {
    fn valid(&self) -> bool {
        [self.actor, self.note]
            .into_iter()
            .flatten()
            .all(|id| id > 0xff00_0000)
            && (self.actor.is_none() || self.actor != self.note)
    }
}

// Returns the actual reference FormID, or zero on failure. C++ owns its game operations.
pub(super) type Spawn = unsafe extern "C" fn(u32, *const c_char, u32, *const c_char, u32) -> u32;

#[derive(Default)]
pub(super) struct Probe {
    runtime: Option<Runtime>,
    refs: ProbeRefs,
    spawn: Option<Spawn>,
}
impl Probe {
    pub(super) fn remap(&mut self, resolve: &impl Fn(u32) -> Option<u32>) -> Result<(), ()> {
        let refs = ProbeRefs {
            actor: self.refs.actor.and_then(resolve),
            note: self.refs.note.and_then(resolve),
        };
        if !refs.valid() {
            return Err(());
        }
        self.refs = refs;
        Ok(())
    }
    pub fn configure(&mut self, packages: &Path, spawn: Spawn) -> Result<(), ()> {
        let mut runtime = Runtime::default();
        load_package(packages.join(PACKAGE), &mut runtime).map_err(|_| ())?;
        if !matches!(runtime.resource(ACTOR), Some(ResourceDefinition::Npc(_)))
            || !matches!(runtime.resource(NOTE), Some(ResourceDefinition::Note(n)) if n.item_template.is_some())
        {
            return Err(());
        }
        self.runtime = Some(runtime);
        self.spawn = Some(spawn);
        Ok(())
    }
    pub fn enabled(&self) -> bool {
        self.runtime.is_some()
    }
    pub fn reset(&mut self) {
        self.refs = ProbeRefs::default();
    }
    pub fn save(&self) -> Result<Value, ()> {
        serde_json::to_value(&self.refs).map_err(|_| ())
    }
    pub fn restore(&mut self, bytes: &[u8]) -> Result<(), ()> {
        let refs: ProbeRefs = serde_json::from_slice(bytes).map_err(|_| ())?;
        if !refs.valid() {
            return Err(());
        }
        self.refs = refs;
        Ok(())
    }
    pub fn run(&mut self, locale: &str) -> Result<(), ()> {
        let runtime = self.runtime.as_ref().ok_or(())?;
        let spawn = self.spawn.ok_or(())?;
        let Some(ResourceDefinition::Npc(actor)) = runtime.resource(ACTOR) else {
            return Err(());
        };
        let Some(ResourceDefinition::Note(note)) = runtime.resource(NOTE) else {
            return Err(());
        };
        let template = note.item_template.as_ref().ok_or(())?;
        // Resolve all required text before creating world objects.
        let name = runtime.resolve(locale, &actor.name).map_err(|_| ())?;
        let title = runtime.resolve(locale, &note.title).map_err(|_| ())?;
        runtime.resolve(locale, &note.body).map_err(|_| ())?;
        let place = |kind, template: &FormTemplate, name: String, old: Option<u32>| {
            let spec = if kind == 0 {
                crate::resources::spawn_plugin(template, actor.outfit.as_deref()).map_err(|_| ())?
            } else {
                template.plugin.clone()
            };
            let plugin = CString::new(spec).map_err(|_| ())?;
            let name = CString::new(name).map_err(|_| ())?;
            let id = unsafe {
                spawn(
                    kind,
                    plugin.as_ptr(),
                    template.form_id,
                    name.as_ptr(),
                    old.unwrap_or(0),
                )
            };
            (id > 0xff00_0000 && old.is_none_or(|old| id == old))
                .then_some(id)
                .ok_or(())
        };
        // Commit each success immediately. If note placement fails, retry must not clone the actor.
        self.refs.actor = Some(place(0, &actor.template, name, self.refs.actor)?);
        self.refs.note = Some(place(1, template, title, self.refs.note)?);
        Ok(())
    }
    pub fn note(&self, reference: u32, locale: &str) -> Option<Value> {
        if self.refs.note != Some(reference) {
            return None;
        }
        let runtime = self.runtime.as_ref()?;
        let ResourceDefinition::Note(note) = runtime.resource(NOTE)? else {
            return None;
        };
        Some(
            json!({"title":runtime.resolve(locale, &note.title).ok()?,"body":runtime.resolve(locale, &note.body).ok()?}),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    unsafe extern "C" fn mock(
        kind: u32,
        _: *const c_char,
        _: u32,
        _: *const c_char,
        old: u32,
    ) -> u32 {
        if old != 0 { old } else { 0xff00_0001 + kind }
    }
    #[test]
    fn probe_localizes_and_restores_instance_mapping() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
        let mut probe = Probe::default();
        probe.configure(&root, mock).unwrap();
        probe.run("en-US").unwrap();
        let saved = probe.save().unwrap();
        assert!(probe.note(0xff00_0001, "en-US").is_none());
        let en = probe.note(0xff00_0002, "en-US").unwrap();
        probe.reset();
        assert!(probe.note(0xff00_0002, "en-US").is_none());
        probe.restore(saved.to_string().as_bytes()).unwrap();
        probe.run("zh-CN").unwrap();
        assert_eq!(probe.save().unwrap(), saved);
        assert_ne!(
            probe.note(0xff00_0002, "zh-CN").unwrap()["body"],
            en["body"]
        );
        assert!(probe.restore(br#"{"actor":12,"note":null}"#).is_err());
    }
}
