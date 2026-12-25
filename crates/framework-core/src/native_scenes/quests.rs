use super::*;
use crate::quest::{Context, Output, State};
use framework_api::quest::Scalar::*;

// Resolve a local resource, never a base form or an actor picked by the proximity scan.
pub(super) struct Npcs<'a> {
    runtime: &'a crate::Runtime,
    resources: &'a ResourceInstances,
    quarantine: &'a [Instance],
    scene: Option<&'a str>,
    native: Native,
}
impl Host<'_> {
    pub(super) fn npcs(&self) -> Npcs<'_> {
        Npcs {
            runtime: self.runtime,
            resources: self.resources,
            quarantine: self.quarantine,
            scene: Some(&self.scope),
            native: self.native,
        }
    }
}
impl Npcs<'_> {
    pub(super) fn find(&self, pack: &str, id: &str) -> Option<u32> {
        let definition = format!("{pack}:{id}");
        let ResourceDefinition::Npc(spec) = self.runtime.resource(&definition)? else {
            return None;
        };
        let i = match spec.lifetime {
            Lifetime::Persistent if !spec.recreate_if_missing => {
                let key = InstanceKey {
                    scope: format!("npc:{pack}"),
                    slot: id.into(),
                };
                let pending = InstanceKey {
                    scope: format!("retiring:{pack}"),
                    slot: id.into(),
                };
                if self.resources.get(&pending).is_some()
                    || self
                        .quarantine
                        .iter()
                        .any(|i| i.key == key || i.key == pending)
                {
                    return None;
                }
                self.resources.get(&key)?
            }
            Lifetime::Scene => {
                let scope = self.scene?;
                let mut matches = self.resources.entries().filter(|i| {
                    i.key.scope == scope
                        && matches!(&i.definition,ResourceDefinition::Npc(n) if n.id==definition)
                });
                let first = matches.next()?;
                if matches.next().is_some() {
                    return None;
                }
                first
            }
            _ => return None,
        };
        let actor = dynamic_id(&i.reference)?;
        if !matches!(&i.definition,ResourceDefinition::Npc(n) if n.id==definition&&n.template==spec.template&&n.lifetime==spec.lifetime)
            || call(
                self.native,
                41,
                actor,
                spec.template.form_id,
                &spec.template.plugin,
                "",
            ) != Ok(1)
        {
            return None;
        }
        Some(actor)
    }
}

#[derive(Default)]
pub(super) struct Session {
    pub(super) active: bool,
    pub(super) states: BTreeMap<String, State>,
    pub(super) context: Context,
    pub(super) errors: BTreeMap<String, String>,
    pub(super) sampled: bool,
    elapsed: f64,
}
impl NativeScenes {
    fn sample_npc_roles(&mut self, pack: &str) {
        let Some(native) = self.native else { return };
        let Some(p) = self.graphs.runtime.quests.get(pack) else {
            return;
        };
        let Some(s) = self.quests.states.get_mut(pack) else {
            return;
        };
        let scope = self
            .active
            .as_ref()
            .filter(|a| a.id.split_once(':').is_some_and(|(owner, _)| owner == pack))
            .map(|_| self.sequence.to_string());
        let npcs = Npcs {
            runtime: &self.graphs.runtime,
            resources: &self.resources,
            quarantine: &self.quarantine,
            scene: scope.as_deref(),
            native,
        };
        p.sample_npcs(s, |id, radius| {
            npcs.find(pack, id).is_some_and(|actor| {
                call(native, 17, actor, 20, "", &format!("{radius}:120")) == Ok(1)
            })
        });
    }
    fn place_quest_notes(&mut self, pack: &str, native: Native, locale: &str) {
        use framework_api::resource::{FormTemplate, NoteDefinition};
        let Some(s) = self.quests.states.get(pack) else {
            return;
        };
        for (slot, (title, body)) in &s.notes {
            let key = InstanceKey {
                scope: format!("quest:{pack}"),
                slot: slot.clone(),
            };
            if self
                .resources
                .entries()
                .chain(&self.quarantine)
                .any(|i| i.key == key)
            {
                continue;
            }
            let text = |k: &str| TextRef {
                owner: pack.into(),
                key: k.into(),
                args: Default::default(),
            };
            let def = ResourceDefinition::Note(NoteDefinition {
                id: format!("{pack}:{slot}"),
                title: text(title),
                body: text(body),
                display_name: Some(text(title)),
                item_template: Some(FormTemplate {
                    plugin: "Skyrim.esm".into(),
                    form_id: 0x33761,
                }),
                lifetime: Lifetime::Persistent,
                recreate_if_missing: false,
            });
            if let Err(e) = self.resources.create_definition(
                &self.graphs.runtime,
                &mut World(native),
                key,
                &def,
                "20",
                locale,
            ) {
                self.report(1, "quest.note", &e);
                self.quests.errors.insert(pack.into(), e);
                break;
            }
        }
    }
    fn quest_text(&self, pack: &str, key: &str, locale: &str) -> String {
        self.graphs
            .runtime
            .resolve(
                locale,
                &TextRef {
                    owner: pack.into(),
                    key: key.into(),
                    args: Default::default(),
                },
            )
            .unwrap_or_else(|_| key.into())
    }
    pub(crate) fn quest_settings(&self, out: &mut Value, locale: &str) {
        for (pack, p) in &self.graphs.runtime.quests {
            if !self.graphs.package_enabled(pack) {
                continue;
            }
            let Some(s) = self.quests.states.get(pack) else {
                continue;
            };
            let id = format!("quest:{pack}");
            let title = self.graphs.packages[pack]
                .title
                .as_ref()
                .and_then(|t| self.graphs.runtime.resolve(locale, t).ok())
                .unwrap_or_else(|| pack.clone());
            out["strings"][&id] = json!(if locale == "zh-CN" {
                format!("任务 · {title}")
            } else {
                format!("Quest · {title}")
            });
            let mut rows = vec![];
            if let Some(err) = self.quests.errors.get(pack) {
                let k = format!("{id}:error");
                out["strings"][&k] = json!(err);
                rows.push(json!({"kind":"text","key":k,"labelKey":k}));
            } else {
                for (i, r) in p.rows(s, &self.quests.context).into_iter().enumerate() {
                    let k = format!("{id}:{i}");
                    out["strings"][&k] = json!(self.quest_text(pack, &r.label, locale));
                    if let Some(a) = r.action {
                        rows.push(json!({"kind":"button","action":"set","key":format!("{id}:{a}"),"labelKey":k}));
                    } else {
                        let help = format!("{k}.info");
                        out["strings"][&help] = json!(r.value);
                        rows.push(json!({"kind":"text","key":k,"labelKey":k,"helpKey":help,"meter":r.meter}));
                    }
                }
            }
            if !rows.is_empty() {
                out["sections"]
                    .as_array_mut()
                    .unwrap()
                    .push(json!({"id":id,"labelKey":id,"rows":rows}));
            }
        }
    }
    pub(super) fn apply_quest(
        &mut self,
        pack: &str,
        result: Result<Vec<Output>, String>,
        locale: &str,
    ) -> bool {
        let requests = match result {
            Ok(v) => v,
            Err(e) => {
                self.report(1, "quest.error", &format!("{pack}: {e}"));
                self.quests.errors.insert(pack.into(), e);
                return false;
            }
        };
        for request in requests {
            let ok = match request {
                Output::Notify(k) => self.native.is_some_and(|n| {
                    call(n, 0, 0, 0, &self.quest_text(pack, &k, locale), "") == Ok(1)
                }),
                Output::Send(k) => self
                    .native
                    .is_some_and(|n| call(n, 40, 0, 0, pack, &k) == Ok(1)),
                Output::Scene(graph) => self.start_button(&format!("{pack}:{graph}")).is_ok(),
                Output::DismissNpc(id) => {
                    self.resources.retire_npc(pack, &id);
                    self.sample_npc_roles(pack);
                    self.quests.sampled = true;
                    self.visit.cleanup_due = 3;
                    true
                }
            };
            if !ok {
                self.report(1, "quest.host", &format!("{pack}: host request rejected"))
            }
        }
        true
    }
    pub(crate) fn quest_action(&mut self, key: &str, locale: &str) -> bool {
        let Some((pack, id)) = key.split_once(':') else {
            return false;
        };
        if !self.graphs.package_enabled(pack) || self.quests.errors.contains_key(pack) {
            return false;
        }
        self.sample_npc_roles(pack);
        let Some(p) = self.graphs.runtime.quests.get(pack) else {
            return false;
        };
        let Some(s) = self.quests.states.get_mut(pack) else {
            return false;
        };
        if self.graphs.packages[pack].version != s.version {
            return false;
        }
        match p.action(s, &self.quests.context, id) {
            Ok(v) => self.apply_quest(pack, Ok(v), locale),
            Err(e) => {
                self.report(1, "quest.action", &e);
                false
            }
        }
    }
    pub(super) fn quest_signal(&mut self, pack: &str, event: &str, data: &str, locale: &str) {
        if !self.quests.active
            || !self.graphs.package_enabled(pack)
            || self.quests.errors.contains_key(pack)
        {
            return;
        }
        self.sample_npc_roles(pack);
        let Some(p) = self.graphs.runtime.quests.get(pack) else {
            return;
        };
        let Some(s) = self.quests.states.get_mut(pack) else {
            return;
        };
        if self.graphs.packages[pack].version != s.version {
            return;
        }
        self.quests.context.data = data.into();
        let result = p.dispatch(s, &self.quests.context, event);
        self.quests.context.data.clear();
        self.apply_quest(pack, result, locale);
    }
    pub(crate) fn external_quest_event(&mut self, line: &str, locale: &str) -> Result<(), ()> {
        if line.len() > 640 || line.contains('\0') {
            return Err(());
        }
        if matches!(line, "sleep" | "wait") {
            for pack in self
                .graphs
                .runtime
                .quests
                .keys()
                .cloned()
                .collect::<Vec<_>>()
            {
                self.quest_signal(&pack, line, "", locale)
            }
        } else {
            let mut parts = line.splitn(3, '|');
            let pack = parts.next().ok_or(())?;
            let name = parts.next().filter(|n| crate::quest::ident(n)).ok_or(())?;
            let data = parts.next().unwrap_or("");
            if data.len() > 512 {
                return Err(());
            }
            self.quest_signal(pack, &format!("mod.{name}"), data, locale);
        }
        Ok(())
    }
    pub(super) fn advance_quests(
        &mut self,
        cell: u32,
        location: u32,
        elapsed: f64,
        locale: &str,
        native: Native,
    ) {
        self.quests.active = true;
        if self.graphs.runtime.quests.is_empty()
            || !self
                .graphs
                .runtime
                .quests
                .keys()
                .any(|k| self.graphs.package_enabled(k))
        {
            self.quests.elapsed = 0.;
            self.quests.context.fields.clear();
            return;
        }
        if elapsed.is_finite() && elapsed > 0. {
            self.quests.elapsed += elapsed / self.options.multiplier
        }
        // Batch game reads with nearby scans instead of evaluating every frame.
        if !self.quests.sampled
            && self.quests.elapsed < 0.05
            && !self.quests.context.fields.is_empty()
        {
            return;
        }
        self.quests.sampled = false;
        let dt = std::mem::take(&mut self.quests.elapsed);
        let w = self.graphs.world;
        let mut fields = BTreeMap::from([
            ("world.cell".into(), Int(cell.into())),
            ("world.location".into(), Int(location.into())),
            (
                "player.gold".into(),
                Int(call(native, 39, 0, 0, "", "").unwrap_or(0).into()),
            ),
        ]);
        for (name, val) in [("hour", w.hour), ("weekday", w.weekday)] {
            if let Some(v) = val {
                fields.insert(format!("world.{name}"), Int(v.into()));
            }
        }
        for skill in ["speech", "sneak", "illusion", "level"] {
            if let Some(v) = w.skill(skill) {
                fields.insert(format!("player.{skill}"), Int(v.into()));
            }
        }
        if let Some(v) = w.interior {
            fields.insert("world.interior".into(), Bool(v));
        }
        if let Some(v) = w.combat {
            fields.insert("world.combat".into(), Bool(v));
        }
        if let Some(v) = w.weather {
            fields.insert("world.weather".into(), Text(v.into()));
        }
        let mut signals = vec![];
        for key in [
            "world.cell",
            "world.location",
            "world.combat",
            "world.weather",
            "player.gold",
        ] {
            if let (Some(old), Some(now)) = (self.quests.context.fields.get(key), fields.get(key))
                && old != now
            {
                signals.push(key.split_once('.').unwrap().1.into());
            }
        }
        self.quests.context.fields = fields;
        for pack in self
            .graphs
            .runtime
            .quests
            .keys()
            .cloned()
            .collect::<Vec<_>>()
        {
            if !self.graphs.package_enabled(&pack) || self.quests.errors.contains_key(&pack) {
                continue;
            }
            self.quests.states.entry(pack.clone()).or_default();
            self.sample_npc_roles(&pack);
            let p = &self.graphs.runtime.quests[&pack];
            let state = self.quests.states.get_mut(&pack).unwrap();
            let mut draft = state.clone();
            let result = p.advance(
                &mut draft,
                &self.quests.context,
                &self.graphs.packages[&pack].version,
                dt,
                &signals,
            );
            if result.is_ok() {
                *state = draft
            }
            if self.apply_quest(&pack, result, locale) {
                self.place_quest_notes(&pack, native, locale);
            }
        }
    }
}
