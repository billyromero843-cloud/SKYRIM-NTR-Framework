//! Settings state for the native host. No game pointers or UI dependencies.
mod simulation;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::ffi::{CString, c_char, c_void};
use std::panic::{AssertUnwindSafe, catch_unwind};

const EN: &str = include_str!("../../../resources/locales/en-US.json");
const ZH: &str = include_str!("../../../resources/locales/zh-CN.json");
const SCENE_PROBES: [(&str, &str); 4] = [
    (
        "ntr.scene-example:goldenhair_inn",
        "scene.start_goldenhair_inn",
    ),
    (
        "ntr.scene-example:serana_travel",
        "scene.start_serana_travel",
    ),
    ("ntr.scene-example:serana_test", "scene.start_courier"),
    ("ntr.scene-example:sexlab_probe", "scene.start_sexlab_probe"),
];
const SCENE_LIMIT: usize = 64 * 1024 * 1024;
const LIMIT: usize = 64 * 1024;

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Settings {
    #[serde(default)]
    logging: Logging,
    #[serde(default)]
    simulation: crate::simulation::Options,
    enabled: bool,
    #[serde(default)]
    sexlab: bool,
    locale: String,
    #[serde(default, skip_serializing)]
    disabled_packs: std::collections::BTreeSet<String>,
    #[serde(default)]
    enabled_packs: std::collections::BTreeSet<String>,
    #[serde(default)]
    repeat_packs: std::collections::BTreeSet<String>,
}
#[derive(Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Logging {
    enabled: bool,
    level: u8,
    hud: bool,
    actor: Option<String>,
}
impl Default for Logging {
    fn default() -> Self {
        Self {
            enabled: false,
            level: 2,
            hud: false,
            actor: None,
        }
    }
}
impl Settings {
    fn developer_tools(&self) -> bool {
        self.logging.enabled
    }

    fn set_debug_mode(&mut self, enabled: bool) {
        self.logging.enabled = enabled;
        if !enabled {
            self.logging.hud = false;
            self.logging.actor = None;
            self.simulation.debug = false;
        }
    }
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            logging: Logging::default(),
            enabled: true,
            simulation: Default::default(),
            sexlab: false,
            locale: "en-US".into(),
            disabled_packs: Default::default(),
            enabled_packs: Default::default(),
            repeat_packs: Default::default(),
        }
    }
}

pub struct Bridge {
    settings: Settings,
    session: u64,
    revision: u64,
    en: Value,
    zh: Value,
    probe: crate::resource_probe::Probe,
    scenes: crate::native_scenes::NativeScenes,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Request {
    protocol: u32,
    session: Option<String>,
    revision: u64,
    request_id: u64,
    action: String,
    key: Option<String>,
    value: Option<Value>,
}
impl Bridge {
    fn new() -> Self {
        Self {
            settings: Settings::default(),
            session: 1,
            revision: 0,
            en: serde_json::from_str::<Value>(EN).expect("embedded EN catalog")["strings"].take(),
            zh: serde_json::from_str::<Value>(ZH).expect("embedded ZH catalog")["strings"].take(),
            probe: crate::resource_probe::Probe::default(),
            scenes: crate::native_scenes::NativeScenes::default(),
        }
    }
    fn snapshot(&self, request: Option<u64>, error: Option<&str>) -> Value {
        let strings = if self.settings.locale == "zh-CN" {
            &self.zh
        } else {
            &self.en
        };
        let mut snapshot = json!({"protocol":1,"session":self.session.to_string(),"revision":self.revision,
        "requestId":request,"ok":error.is_none(),"errorKey":error,"locale":self.settings.locale,
        "strings":strings,"settings":{"core:enabled":self.settings.enabled,"core:sexlab":self.settings.sexlab,"core:locale":self.settings.locale,
          "core:debug":self.settings.developer_tools()},
        "sections":[{"id":"general","labelKey":"ui.settings.general","rows":[
          {"key":"core:enabled","kind":"toggle","labelKey":"ui.settings.enabled","options":[
            {"value":true,"labelKey":"ui.common.on"},{"value":false,"labelKey":"ui.common.off"}]},
          {"key":"core:sexlab","kind":"toggle","labelKey":"ui.settings.sexlab","options":[
            {"value":true,"labelKey":"ui.common.on"},{"value":false,"labelKey":"ui.common.off"}]},
          {"key":"core:locale","kind":"enum","labelKey":"ui.settings.locale","options":[
            {"value":"en-US","labelKey":"ui.locale.en"},{"value":"zh-CN","labelKey":"ui.locale.zh"}]},
          {"key":"core:debug","kind":"toggle","labelKey":"log.mode","helpKey":"log.modeHelp","options":[
            {"value":true,"labelKey":"ui.common.on"},{"value":false,"labelKey":"ui.common.off"}]}
        ]}]});
        self.simulation_settings(&mut snapshot);
        self.story_settings(&mut snapshot);
        if self.settings.enabled {
            self.scenes
                .quest_settings(&mut snapshot, &self.settings.locale);
        }
        let mut actions = vec![];
        if self.settings.enabled {
            for (key, label, button) in self.scenes.interaction_rows(&self.settings.locale) {
                snapshot["strings"][&key] = json!(label);
                actions.push(if button {
                    json!({"kind":"button","action":"set","key":key,"labelKey":key})
                } else {
                    json!({"kind":"text","key":key,"labelKey":key})
                });
            }
        }
        snapshot["sections"].as_array_mut().unwrap().push(
            json!({"id":"interactions","labelKey":"act.title","helpKey":"act.help","rows":actions}),
        );
        if self.settings.developer_tools() {
            self.logging_settings(&mut snapshot);
            self.test_settings(&mut snapshot);
        }
        let packs = self
            .scenes
            .packs(&self.settings.locale, &self.settings.enabled_packs);
        let mut rows: Vec<_> = packs.into_iter().map(|pack| {
            let id = pack["id"].as_str().unwrap();
            let key = format!("pack:{id}");
            snapshot["settings"][&key] = pack["enabled"].clone();
            json!({"key":key,"kind":"toggle","pack":pack,"options":[
                {"value":true,"labelKey":"ui.common.on"},{"value":false,"labelKey":"ui.common.off"}]})
        }).collect();
        if !rows.is_empty() {
            rows.insert(
                0,
                json!({"key":"packs:all","kind":"button","action":"set","labelKey":"ui.packs.all"}),
            );
        }
        snapshot["sections"].as_array_mut().unwrap().push(json!({
            "id":"packages","labelKey":"ui.packs.title",
            "helpKey":if rows.is_empty() {"ui.packs.empty"} else {"ui.packs.help"},
            "rows":rows
        }));
        snapshot["sections"].as_array_mut().unwrap().push(json!({
            "id":"maintenance","labelKey":"events.title","helpKey":"events.help",
            "rows":[{"kind":"button","action":"set","key":"events:clear","labelKey":"events.clear","confirmKey":"events.warning"}]
        }));
        if self.scenes.latest_note(&self.settings.locale).is_some() {
            snapshot["sections"].as_array_mut().unwrap().push(json!({"id":"scene_notes","labelKey":"scene.notes","rows":[{"key":"scene:read_latest","kind":"button","labelKey":"scene.read_latest"}]}));
        }
        if !self.settings.developer_tools() {
            return snapshot;
        }
        if self.probe_enabled() {
            snapshot["sections"].as_array_mut().unwrap().push(json!({"id":"resource_probe","labelKey":"probe.section","rows":[{"key":"probe:run","kind":"button","labelKey":"probe.run","action":"probe.run"}]}));
        }
        let rows: Vec<_> = SCENE_PROBES.iter().filter(|(graph, _)| self.scenes.graph_ids().any(|id| id == *graph)).map(|(graph, label)| {
            json!({"key":label,"kind":"button","labelKey":label,"action":"scene.start","graph":graph})
        }).collect();
        if !rows.is_empty() {
            snapshot["sections"]
                .as_array_mut()
                .unwrap()
                .push(json!({"id":"scene_control","labelKey":"scene.section","rows":rows}));
        }
        snapshot
    }
    fn decorate_note(&self, mut note: Value) -> Value {
        let strings = if self.settings.locale == "zh-CN" {
            &self.zh
        } else {
            &self.en
        };
        note["close"] = strings["ui.common.close"].clone();
        note["read"] = strings["sim.read"].clone();
        note["locale"] = json!(self.settings.locale);
        note
    }
    fn request(&mut self, data: &[u8]) -> Result<(i32, Option<Value>), ()> {
        let req: Request = serde_json::from_slice(data).map_err(|_| ())?;
        if req.protocol != 1 || req.request_id > 9_007_199_254_740_991 {
            return Err(());
        }
        if req.action == "sync" {
            let id = req
                .session
                .as_ref()
                .filter(|s| **s == self.session.to_string())
                .map(|_| req.request_id);
            return Ok((0, Some(self.snapshot(id, None))));
        }
        if req.session.as_deref() != Some(self.session.to_string().as_str()) {
            return Ok((0, Some(self.snapshot(None, None))));
        }
        if req.action == "close" {
            return Ok((1, None));
        }
        if !self.settings.developer_tools()
            && matches!(req.action.as_str(), "probe" | "scene.start")
        {
            return Ok((
                0,
                Some(self.snapshot(Some(req.request_id), Some("ui.settings.rejected"))),
            ));
        }
        if req.action == "probe" && req.key.as_deref() == Some("run") && self.probe_enabled() {
            let error = if req.revision != self.revision
                || self.probe.run(&self.settings.locale).is_err()
            {
                "probe.failed"
            } else {
                "probe.placed"
            };
            if req.revision == self.revision {
                self.revision += 1;
            }
            let mut result = self.snapshot(
                Some(req.request_id),
                (error == "probe.failed").then_some(error),
            );
            result["statusKey"] = json!(error);
            return Ok((0, Some(result)));
        }
        if req.action == "scene.start" {
            let graph = req
                .key
                .as_deref()
                .filter(|id| SCENE_PROBES.iter().any(|(allowed, _)| id == allowed))
                .ok_or(())?;
            if !self.settings.enabled
                || req.revision != self.revision
                || self.scenes.start_button(graph).is_err()
            {
                return Err(());
            }
            self.revision += 1;
            return Ok((0, Some(self.snapshot(Some(req.request_id), None))));
        }
        if req.action == "note.read_latest" {
            if req.revision == self.revision {
                if let Some(note) = self.scenes.latest_note(&self.settings.locale) {
                    return Ok((2, Some(self.decorate_note(note))));
                }
            }
            return Ok((
                0,
                Some(self.snapshot(Some(req.request_id), Some("scene.no_note"))),
            ));
        }
        if req.action != "set" {
            return Err(());
        }
        if req.revision == self.revision
            && req.value == Some(Value::Bool(true))
            && let Some(key) = req.key.as_deref()
            && (key == "events:clear"
                || ["rearm:", "purge:", "restart:", "act:"]
                    .iter()
                    .any(|k| key.starts_with(k)))
        {
            let (applied, status) = match key.split_once(':') {
                Some(("rearm", id)) => (self.scenes.maintain_events(Some(id)), "events.rearmed"),
                Some(("restart", id)) => (self.scenes.purge_pack(id, true), "events.restarted"),
                Some(("purge", id)) => (self.scenes.purge_pack(id, false), "events.purged"),
                Some(("act", _)) => (
                    self.settings.enabled && self.scenes.interact(key),
                    "act.started",
                ),
                _ => (self.scenes.maintain_events(None), "events.cleared"),
            };
            if applied {
                self.revision += 1;
            }
            let mut result =
                self.snapshot(Some(req.request_id), (!applied).then_some("events.busy"));
            if applied {
                result["statusKey"] = json!(status);
            }
            return Ok((0, Some(result)));
        }
        let applied = req.revision == self.revision
            && match (req.key.as_deref(), req.value.as_ref()) {
                (Some(key), Some(Value::Bool(true)))
                    if key.starts_with("quest:") && self.settings.enabled =>
                {
                    self.scenes.quest_action(&key[6..], &self.settings.locale)
                }
                (Some(key), Some(Value::Bool(value))) if key.starts_with("repeat:") => {
                    let id = &key["repeat:".len()..];
                    if !self.scenes.has_pack(id) {
                        false
                    } else {
                        let old = self.settings.repeat_packs.clone();
                        if *value {
                            self.settings.repeat_packs.insert(id.into());
                        } else {
                            self.settings.repeat_packs.remove(id);
                        }
                        if serde_json::to_vec(&self.settings).is_ok_and(|v| v.len() <= LIMIT - 2048)
                        {
                            self.scenes.set_repeats(&self.settings.repeat_packs);
                            true
                        } else {
                            self.settings.repeat_packs = old;
                            false
                        }
                    }
                }
                (Some(key), Some(value)) if key.starts_with("sim:") => {
                    self.set_simulation(key, value)
                }
                (Some(key), Some(Value::Bool(true)))
                    if key.starts_with("test:") && self.settings.developer_tools() =>
                {
                    let mode = &key[5..];
                    let accepted = (self.settings.enabled || mode == "clear")
                        && self.scenes.developer_test(
                            mode,
                            self.settings.logging.actor.as_deref(),
                            self.settings.sexlab,
                            &self.settings.locale,
                        );
                    if !accepted && !self.scenes.dev.running {
                        self.scenes.dev.result=if self.settings.locale=="zh-CN"{
                            "未启动：请确认剧情已结束、目标在附近、内容包已启用；双人测试还需要 SexLab 就绪。"
                        }else{"Not started. Check for active scenes, a nearby target, an enabled pack and (for pair tests) SexLab readiness."}.into();
                        self.scenes
                            .report(1, "test.reject", &format!("mode={mode}"));
                    }
                    accepted
                }
                (Some("core:enabled"), Some(Value::Bool(value))) => {
                    self.settings.enabled = *value;
                    true
                }
                (Some("core:debug"), Some(Value::Bool(value))) => {
                    self.settings.set_debug_mode(*value);
                    self.scenes.options = self.settings.simulation;
                    true
                }
                (Some("core:sexlab"), Some(Value::Bool(value))) => {
                    self.settings.sexlab = *value;
                    true
                }
                (Some("core:locale"), Some(Value::String(value)))
                    if matches!(value.as_str(), "en-US" | "zh-CN") =>
                {
                    self.settings.locale.clone_from(value);
                    true
                }
                (Some("packs:all"), Some(Value::Bool(true))) => {
                    let mut next = self.settings.enabled_packs.clone();
                    next.extend(self.scenes.pack_ids().cloned());
                    self.change_packs(next)
                }
                (Some(key), Some(Value::Bool(value))) if key.starts_with("pack:") => {
                    let id = &key["pack:".len()..];
                    if !self.scenes.has_pack(id) {
                        false
                    } else {
                        let mut next = self.settings.enabled_packs.clone();
                        if *value {
                            next.insert(id.to_owned());
                        } else {
                            next.remove(id);
                        }
                        self.change_packs(next)
                    }
                }
                _ => false,
            };
        if applied {
            self.apply_logging();
            self.revision += 1;
        }
        Ok((
            0,
            Some(self.snapshot(
                Some(req.request_id),
                (!applied).then_some("ui.settings.rejected"),
            )),
        ))
    }
    fn probe_enabled(&self) -> bool {
        self.probe.enabled() && self.settings.enabled_packs.contains("ntr.resource-probe")
    }

    fn change_packs(&mut self, next: std::collections::BTreeSet<String>) -> bool {
        let old = std::mem::replace(&mut self.settings.enabled_packs, next);
        if !serde_json::to_vec(&self.settings).is_ok_and(|v| v.len() <= LIMIT - 2048) {
            self.settings.enabled_packs = old;
            return false;
        }
        self.apply_pack_settings();
        true
    }
    fn apply_pack_settings(&mut self) {
        self.scenes.set_repeats(&self.settings.repeat_packs);
        self.apply_logging();
        self.scenes.options = self.settings.simulation;
        let disabled = self
            .scenes
            .pack_ids()
            .filter(|id| !self.settings.enabled_packs.contains(*id))
            .cloned()
            .collect();
        self.scenes
            .set_disabled_packs(&disabled, &self.settings.locale);
    }

    fn reset(&mut self) {
        self.settings = Settings::default();
        self.probe.reset();
        self.scenes.reset();
        self.apply_pack_settings();
        self.session += 1;
        self.revision = 0;
    }
    fn restore(&mut self, data: &[u8]) -> Result<(), ()> {
        let settings: Settings = serde_json::from_slice(data).map_err(|_| ())?;
        if !matches!(settings.locale.as_str(), "en-US" | "zh-CN")
            || !settings.simulation.valid()
            || settings.logging.level > 4
            || settings
                .logging
                .actor
                .as_ref()
                .is_some_and(|id| id.len() > 320 || crate::profiles::ActorKey::parse(id).is_err())
        {
            return Err(());
        }
        self.session += 1;
        self.revision = 0;
        self.settings = settings;
        // Legacy saves used level 0 for Off and did not opt into debug mode.
        if self.settings.logging.level == 0 {
            self.settings.logging = Logging::default();
        }
        if !self.settings.developer_tools() {
            self.settings.set_debug_mode(false);
        }
        for id in std::mem::take(&mut self.settings.disabled_packs) {
            self.settings.enabled_packs.remove(&id);
        }
        self.apply_pack_settings();
        Ok(())
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn ntr_probe_configure_v1(
    handle: *mut Bridge,
    input: *const u8,
    len: usize,
    spawn: crate::resource_probe::Spawn,
) -> i32 {
    if handle.is_null() || input.is_null() || len == 0 || len > LIMIT {
        return -1;
    }
    catch_unwind(AssertUnwindSafe(|| {
        let bytes = unsafe { std::slice::from_raw_parts(input, len) };
        let Ok(path) = std::str::from_utf8(bytes) else {
            return -1;
        };
        unsafe { &mut *handle }
            .probe
            .configure(std::path::Path::new(path), spawn)
            .map_or(-1, |()| 0)
    }))
    .unwrap_or(-2)
}

#[unsafe(no_mangle)]
unsafe extern "C" fn ntr_scene_configure_v1(
    handle: *mut Bridge,
    path: *const c_char,
    callback: crate::native_scenes::Native,
) -> i32 {
    if handle.is_null() || path.is_null() {
        return -1;
    }
    catch_unwind(AssertUnwindSafe(|| {
        let Ok(path) = (unsafe { std::ffi::CStr::from_ptr(path) }).to_str() else {
            return -1;
        };
        let bridge = unsafe { &mut *handle };
        bridge.scenes.background = true;
        let errors = bridge
            .scenes
            .configure(std::path::Path::new(path), callback);
        bridge.apply_pack_settings();
        for error in errors {
            if let Ok(text) = CString::new(error) {
                unsafe {
                    callback(7, 0, 0, text.as_ptr(), c"".as_ptr());
                }
            }
        }
        0
    }))
    .unwrap_or(-2)
}

#[unsafe(no_mangle)]
unsafe extern "C" fn ntr_scene_actor_snapshot_v1(
    handle: *mut Bridge,
    input: *const u8,
    len: usize,
) {
    if handle.is_null() || input.is_null() || len == 0 || len > 4 * 1024 * 1024 {
        return;
    }
    let _ = catch_unwind(AssertUnwindSafe(|| {
        let state = unsafe { &mut *handle };
        state.scenes.synchronize();
        let data = unsafe { std::slice::from_raw_parts(input, len) };
        if state
            .scenes
            .actor_snapshot(data, state.settings.enabled)
            .is_err()
        {
            state.scenes.invalid_samples = state.scenes.invalid_samples.saturating_add(1);
            if matches!(state.scenes.invalid_samples, 1 | 3) {
                state.scenes.report(1, "snapshot", "invalid actor snapshot");
            }
            if state.scenes.invalid_samples >= 3 {
                state.scenes.clear_snapshot();
            }
        } else {
            state.scenes.invalid_samples = 0;
        }
    }));
}

#[unsafe(no_mangle)]
unsafe extern "C" fn ntr_scene_tick_v1(handle: *mut Bridge, cell: u32, location: u32, hours: f64) {
    unsafe { ntr_scene_tick_v2(handle, cell, location, 1, hours) };
}

#[unsafe(no_mangle)]
unsafe extern "C" fn ntr_scene_tick_v2(
    handle: *mut Bridge,
    cell: u32,
    location: u32,
    interior: u32,
    hours: f64,
) {
    if handle.is_null() {
        return;
    }
    let _ = catch_unwind(AssertUnwindSafe(|| {
        let bridge = unsafe { &mut *handle };
        bridge.scenes.synchronize();
        bridge.scenes.set_sexlab_enabled(bridge.settings.sexlab);
        bridge.scenes.tick_world(
            cell,
            location,
            interior != 0,
            hours,
            bridge.settings.enabled,
            &bridge.settings.locale,
        );
    }));
}

#[unsafe(no_mangle)]
unsafe extern "C" fn ntr_remap_v2(
    handle: *mut Bridge,
    context: *mut c_void,
    resolve: unsafe extern "C" fn(*mut c_void, u32) -> u32,
) -> i32 {
    if handle.is_null() || context.is_null() {
        return -1;
    }
    catch_unwind(AssertUnwindSafe(|| {
        let state = unsafe { &mut *handle };
        state.scenes.remap_cells(&|old| {
            let id = unsafe { resolve(context, old) };
            (id != 0).then_some(id)
        });
        let remap = |old| {
            let id = unsafe { resolve(context, old) };
            (id > 0xff00_0000).then_some(id)
        };
        if state.scenes.remap(&remap).is_err() || state.probe.remap(&remap).is_err() {
            return -1;
        }
        0
    }))
    .unwrap_or(-2)
}

// C ABI v1: 0 success, 1 close, -1 invalid input, -2 panic. Non-null output
// is NUL-terminated UTF-8 and must be freed by ntr_string_free_v1.
#[unsafe(no_mangle)]
extern "C" fn ntr_create_v1() -> *mut Bridge {
    catch_unwind(|| Box::into_raw(Box::new(Bridge::new()))).unwrap_or(std::ptr::null_mut())
}
#[unsafe(no_mangle)]
unsafe extern "C" fn ntr_destroy_v1(handle: *mut Bridge) {
    if !handle.is_null() {
        unsafe {
            drop(Box::from_raw(handle));
        }
    }
}
#[unsafe(no_mangle)]
unsafe extern "C" fn ntr_string_free_v1(data: *mut c_char) {
    if !data.is_null() {
        unsafe {
            drop(CString::from_raw(data));
        }
    }
}
#[unsafe(no_mangle)]
unsafe extern "C" fn ntr_bridge_v1(
    handle: *mut Bridge,
    command: u32,
    input: *const u8,
    len: usize,
    output: *mut *mut c_char,
) -> i32 {
    if output.is_null() {
        return -1;
    }
    unsafe {
        *output = std::ptr::null_mut();
    }
    let limit = if command == 10 { SCENE_LIMIT } else { LIMIT };
    if handle.is_null() || len > limit || (len != 0 && input.is_null()) {
        return -1;
    }
    catch_unwind(AssertUnwindSafe(|| {
        let state = unsafe { &mut *handle };
        if command != 1 {
            state.scenes.synchronize();
        }
        let data = if len == 0 {
            &[]
        } else {
            unsafe { std::slice::from_raw_parts(input, len) }
        };
        let result = match command {
            0 => state.request(data),
            1 => {
                state.reset();
                Ok((0, None))
            }
            2 => serde_json::to_value(&state.settings)
                .map(|v| (0, Some(v)))
                .map_err(|_| ()),
            3 => state.restore(data).map(|()| (0, None)),
            4 => Ok((0, Some(state.snapshot(None, None)))),
            5 => state.probe.save().map(|value| (0, Some(value))),
            6 => state.probe.restore(data).map(|()| (0, None)),
            7 if data.len() == 4 => {
                let id = u32::from_le_bytes(data.try_into().unwrap());
                let note = state
                    .scenes
                    .note(id, &state.settings.locale)
                    .or_else(|| state.probe.note(id, &state.settings.locale))
                    .map(|note| state.decorate_note(note));
                Ok((0, note))
            }
            8 => state.scenes.reply(data).map(|()| (0, None)),
            9 => state.scenes.save().map(|v| {
                state.scenes.report_state("story.save");
                (0, Some(v))
            }),
            10 => state.scenes.restore(data).map(|()| {
                state.scenes.report_state("story.load");
                (0, None)
            }),
            11 => {
                state.scenes.cleanup_interrupted();
                Ok((0, None))
            }
            12 => state.scenes.finish_choice(None).map(|()| (0, None)),
            16 => state.scenes.travel_event(data).map(|()| (0, None)),
            18 if state.settings.enabled => std::str::from_utf8(data)
                .map_err(|_| ())
                .and_then(|line| {
                    state
                        .scenes
                        .external_quest_event(line, &state.settings.locale)
                })
                .map(|()| (0, None)),
            17 if state.settings.enabled => std::str::from_utf8(data)
                .map_err(|_| ())
                .and_then(|token| state.scenes.confirm_note(token))
                .map(|()| (0, None)),
            15 => state.scenes.sexlab_event(data).map(|()| (0, None)),
            13 | 14 => std::str::from_utf8(data)
                .map_err(|_| ())
                .and_then(|operation| state.scenes.finish_dialogue(operation, command == 13))
                .map(|()| (0, None)),
            _ => Err(()),
        };
        match result {
            Ok((code, payload)) => {
                if let Some(payload) = payload {
                    let Ok(encoded) = CString::new(payload.to_string()) else {
                        return -1;
                    };
                    unsafe {
                        *output = encoded.into_raw();
                    }
                }
                code
            }
            Err(()) => -1,
        }
    }))
    .unwrap_or(-2)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn developer_verify_button_runs_installed_fixtures_without_enabling_them() {
        unsafe extern "C" fn host(
            _: u32,
            _: u32,
            _: u32,
            _: *const c_char,
            _: *const c_char,
        ) -> u32 {
            1
        }
        let Some(root) = std::env::var_os("NTR_VERIFY_PACKAGE") else {
            return;
        };
        let mut b = Bridge::new();
        let root = std::path::Path::new(&root).join("SKSE/Plugins/NTRFrameworkPacks");
        assert!(b.scenes.configure(&root, host).is_empty());
        b.settings.locale = "zh-CN".into();
        b.settings.enabled = true;
        b.settings.set_debug_mode(true);
        assert!(b.set_simulation("sim:log", &json!(3)));
        b.apply_pack_settings();
        assert_eq!(b.scenes.pack_ids().count(), 1);
        let req = json!({"protocol":1,"requestId":1,"session":b.session.to_string(),"revision":b.revision,"action":"set","key":"test:verify","value":true});
        let reply = b.request(req.to_string().as_bytes()).unwrap().1.unwrap();
        assert_eq!(reply["ok"], true);
        assert!(
            b.scenes
                .dev
                .result
                .starts_with("PARTIAL · 通过 15 · 失败 0 · 跳过 1"),
            "{}",
            b.scenes.dev.result
        );
        assert!(b.settings.enabled_packs.is_empty());
    }
    #[test]
    fn real_snapshot_with_hints_and_diagnostics_renders_in_node() {
        unsafe extern "C" fn host(
            _: u32,
            _: u32,
            _: u32,
            _: *const c_char,
            _: *const c_char,
        ) -> u32 {
            1
        }
        let mut b = Bridge::new();
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        assert!(b.scenes.configure(&root.join("packs"), host).is_empty());
        b.settings.locale = "zh-CN".into();
        b.settings.set_debug_mode(true);
        assert!(b.set_simulation("sim:log", &json!(3)));
        assert!(b.set_simulation("sim:debug", &json!(true)));
        b.settings.enabled = true;
        b.settings.enabled_packs.insert("ntr.relationships".into());
        b.apply_pack_settings();
        b.scenes.actor_snapshot(json!([{"actor":"Skyrim.esm:0E1BA9","name":"简拉萨","reference":924585,"distance":20,"eligible":true,"adultFemale":true}]).to_string().as_bytes(),true).unwrap();
        for _ in 0..12 {
            b.scenes.tick(1, 0, 0., true, "zh-CN");
            if b.scenes.finish_choice(Some("talk".into())).is_ok() {
                break;
            }
        }
        for _ in 0..8 {
            b.scenes.tick(1, 0, 0., true, "zh-CN");
        }
        let snapshot = b.snapshot(None, None);
        for key in [
            "relationships",
            "diagnostics",
            "registration",
            "triggers",
            "archive",
            "overview",
        ] {
            assert!(
                snapshot["sections"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|s| s["id"] == key && !s["rows"].as_array().unwrap().is_empty())
            );
        }
        let result = std::process::Command::new("node")
            .current_dir(root)
            .arg("--test")
            .arg("--test-name-pattern=Rust snapshot")
            .arg("tests/settings-protocol.test.cjs")
            .env("NTR_TEST_SNAPSHOT", snapshot.to_string())
            .output();
        match result {
            Ok(out) => assert!(
                out.status.success(),
                "{}",
                String::from_utf8_lossy(&out.stdout)
            ),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                eprintln!("Node unavailable; run frontend tests separately")
            }
            Err(e) => panic!("{e}"),
        }
    }
    #[test]
    fn debug_mode_gates_logging_and_tools_independently_of_verbosity() {
        static FLAGS: std::sync::Mutex<(u32, u32)> = std::sync::Mutex::new((u32::MAX, u32::MAX));
        unsafe extern "C" fn host(
            cmd: u32,
            a: u32,
            b: u32,
            _: *const c_char,
            _: *const c_char,
        ) -> u32 {
            if cmd == 26 {
                *FLAGS.lock().unwrap() = (a, b);
            }
            1
        }
        let mut b = Bridge::new();
        assert!(
            b.scenes
                .configure(
                    &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packs"),
                    host
                )
                .is_empty()
        );
        b.apply_pack_settings();
        assert_eq!(*FLAGS.lock().unwrap(), (0, 0));
        let actor = "dawnguard.esm:002B74";
        let trace = format!("sim:trace:{actor}");
        b.scenes.candidates.insert(actor.into());
        let send = |b: &mut Bridge, action: &str, key: &str, value: Value| {
            let req = json!({"protocol":1,"session":b.session.to_string(),"requestId":1,
                "revision":b.revision,"action":action,"key":key,"value":value});
            b.request(req.to_string().as_bytes()).unwrap().1.unwrap()
        };
        let tab = |s: &Value, name: &str| {
            s["sections"]
                .as_array()
                .unwrap()
                .iter()
                .any(|t| t["id"] == name)
        };
        let start = b.snapshot(None, None);
        assert_eq!(start["settings"]["core:debug"], false);
        assert!(start["settings"].get("sim:log").is_none());
        assert!(!tab(&start, "developer"));
        assert!(!tab(&start, "logging"));
        assert_eq!(send(&mut b, "set", "sim:log", json!(4))["ok"], false);
        let on = send(&mut b, "set", "core:debug", json!(true));
        assert_eq!(on["settings"]["sim:log"], 2);
        assert_eq!(*FLAGS.lock().unwrap(), (2, 0));
        assert_eq!(send(&mut b, "set", "sim:log", json!(0))["ok"], false);
        for level in [1, 2, 3, 4] {
            let s = send(&mut b, "set", "sim:log", json!(level));
            assert_eq!(s["ok"], true);
            let sections = s["sections"].as_array().unwrap();
            let rows: Vec<_> = sections
                .iter()
                .flat_map(|t| {
                    t["rows"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .filter(|r| r["key"] == "sim:log")
                        .map(move |r| (&t["id"], r))
                })
                .collect();
            assert_eq!(rows.len(), 1);
            assert_eq!(rows[0].0, "logging");
            assert_eq!(rows[0].1["options"].as_array().unwrap().len(), 4);
            assert_eq!(s["settings"]["sim:log"], level);
            assert!(tab(&s, "logging") && tab(&s, "developer"));
            assert_eq!(send(&mut b, "set", "sim:hud", json!(true))["ok"], true);
            assert_eq!(
                send(&mut b, "set", &trace, json!(true))["settings"]["sim:log"],
                level
            );
            let debug = send(&mut b, "set", "sim:debug", json!(true));
            assert!(tab(&debug, "diagnostics") && tab(&debug, "triggers"));
            assert_eq!(*FLAGS.lock().unwrap(), (level | 256, 0x2b74));
            let s = send(&mut b, "set", "core:debug", json!(false));
            assert_eq!(*FLAGS.lock().unwrap(), (0, 0));
            assert_eq!(s["settings"]["core:debug"], false);
            assert!(!tab(&s, "logging") && !tab(&s, "developer"));
            assert!(s["settings"].get("sim:log").is_none());
            for id in [
                "archive",
                "interactions",
                "packages",
                "maintenance",
                "registration",
            ] {
                assert!(tab(&s, id));
            }
            assert!(!tab(&s, "diagnostics") && !tab(&s, "triggers"));
            assert!(!b.scenes.options.debug && !b.settings.logging.hud);
            assert!(b.settings.logging.actor.is_none());
            let revision = b.revision;
            for key in [
                "sim:debug",
                "sim:hud",
                &trace,
                "sim:retry",
                "test:clear",
                "test:verify",
            ] {
                assert!(s["settings"].get(key).is_none());
                assert_eq!(send(&mut b, "set", key, json!(true))["ok"], false);
            }
            for (action, key) in [("scene.start", SCENE_PROBES[0].0), ("probe", "run")] {
                assert_eq!(send(&mut b, action, key, json!(true))["ok"], false);
            }
            assert_eq!(b.revision, revision);
            let on = send(&mut b, "set", "core:debug", json!(true));
            assert_eq!(on["settings"]["sim:log"], level);
        }
        let raised = b.snapshot(None, None);
        assert_eq!(raised["settings"]["sim:debug"], false);
        assert_eq!(raised["settings"]["sim:hud"], false);
        assert!(!tab(&raised, "triggers"));
    }
    #[test]
    fn logging_controls_and_legacy_settings() {
        let mut b = Bridge::new();
        let mut old = serde_json::to_value(&b.settings).unwrap();
        old.as_object_mut().unwrap().remove("logging");
        let key = "sim:trace:dawnguard.esm:002B74";
        assert!(!b.set_simulation(key, &json!(true)));
        b.scenes.candidates.insert("dawnguard.esm:002B74".into());
        assert!(!b.set_simulation(key, &json!(true)));
        b.settings.set_debug_mode(true);
        assert!(b.set_simulation("sim:log", &json!(4)));
        assert!(b.set_simulation(key, &json!(true)));
        assert!(b.set_simulation("sim:hud", &json!(true)));
        assert!(b.set_simulation("sim:debug", &json!(true)));
        assert!(!b.set_simulation("sim:log", &json!(5)));
        let saved = serde_json::to_vec(&b.settings).unwrap();
        let mut legacy = serde_json::to_value(&b.settings).unwrap();
        legacy["logging"].as_object_mut().unwrap().remove("enabled");
        b.restore(&serde_json::to_vec(&legacy).unwrap()).unwrap();
        assert!(!b.settings.developer_tools());
        assert!(!b.scenes.options.debug && !b.settings.logging.hud);
        assert!(b.settings.logging.actor.is_none());
        legacy["logging"]["level"] = json!(0);
        b.restore(&serde_json::to_vec(&legacy).unwrap()).unwrap();
        assert!(!b.settings.developer_tools());
        assert_eq!(b.settings.logging.level, 2);
        b.restore(&serde_json::to_vec(&old).unwrap()).unwrap();
        assert_eq!(b.settings.logging.level, 2);
        assert!(!b.settings.logging.hud);
        b.restore(&saved).unwrap();
        let s = b.snapshot(None, None);
        assert_eq!(s["settings"]["sim:log"], 4);
        assert_eq!(s["settings"][key], true);
        assert!(b.set_simulation(key, &json!(false)));
        assert!(b.settings.logging.actor.is_none());
    }
    #[test]
    fn simulation_options_roundtrip_and_spoiler_isolation() {
        let mut b = Bridge::new();
        assert!(!b.set_simulation("sim:limit", &json!(0)));
        assert!(!b.set_simulation("sim:multiplier", &json!(0)));
        assert!(!b.set_simulation("sim:strength", &json!("broken")));
        assert!(!b.set_simulation("sim:actor:spoof", &json!(true)));
        assert!(b.set_simulation("sim:strength", &json!("strong")));
        assert!(b.set_simulation("sim:limit", &json!(8)));
        assert!(b.set_simulation("sim:multiplier", &json!(0.5)));
        assert!(b.set_simulation("sim:allowHealthy", &json!(false)));
        b.settings.set_debug_mode(true);
        assert!(b.set_simulation("sim:log", &json!(3)));
        assert!(b.set_simulation("sim:debug", &json!(true)));
        let settings = serde_json::to_vec(&b.settings).unwrap();
        b.reset();
        assert!(
            !b.snapshot(None, None)["sections"]
                .as_array()
                .unwrap()
                .iter()
                .any(|s| s["id"] == "diagnostics" || s["id"] == "triggers")
        );
        b.restore(&settings).unwrap();
        assert_eq!(
            b.scenes.options.strength,
            crate::simulation::Strength::Strong
        );
        assert_eq!(b.scenes.options.limit, 8);
        assert_eq!(b.scenes.options.multiplier, 0.5);
        assert!(!b.scenes.options.allow_healthy);
        assert!(b.scenes.options.debug);
        b.restore(br#"{"enabled":true,"locale":"zh-CN"}"#).unwrap();
        assert_eq!(b.scenes.options.multiplier, 1.);
    }
    #[test]
    fn repeat_and_cleanup_commands_respect_revision_and_save() {
        unsafe extern "C" fn host(
            _: u32,
            _: u32,
            _: u32,
            _: *const c_char,
            _: *const c_char,
        ) -> u32 {
            0
        }
        let mut b = Bridge::new();
        assert!(
            b.scenes
                .configure(
                    &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packs"),
                    host
                )
                .is_empty()
        );
        b.apply_pack_settings();
        let set = |b: &mut Bridge, key: &str, revision: u64| {
            let data = json!({"protocol":1,"requestId":1,"session":b.session.to_string(),"revision":revision,"action":"set","key":key,"value":true});
            b.request(data.to_string().as_bytes()).unwrap().1.unwrap()
        };
        assert_eq!(set(&mut b, "repeat:missing", 0)["ok"], false);
        assert_eq!(set(&mut b, "repeat:ntr.relationships", 0)["ok"], true);
        assert!(b.settings.enabled_packs.is_empty());
        assert_eq!(set(&mut b, "events:clear", 0)["ok"], false);
        assert_eq!(
            set(&mut b, "events:clear", 1)["statusKey"],
            "events.cleared"
        );
        assert_eq!(
            set(&mut b, "rearm:ntr.relationships", 2)["statusKey"],
            "events.rearmed"
        );
        let data = serde_json::to_vec(&b.settings).unwrap();
        b.reset();
        b.restore(&data).unwrap();
        assert_eq!(
            b.scenes
                .packs("zh-CN", &b.settings.enabled_packs)
                .iter()
                .find(|p| p["id"] == "ntr.relationships")
                .unwrap()["repeat"],
            true
        );
    }
    #[test]
    fn package_switch_blocks_manual_start_and_survives_restore() {
        unsafe extern "C" fn host(
            _: u32,
            _: u32,
            _: u32,
            _: *const c_char,
            _: *const c_char,
        ) -> u32 {
            0
        }

        let mut bridge = Bridge::new();
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
        assert!(bridge.scenes.configure(&root, host).is_empty());
        let graph = "ntr.scene-example:serana_travel";
        bridge.apply_pack_settings();
        assert!(bridge.scenes.start_button(graph).is_err());
        let all = json!({"protocol":1,"requestId":0,"session":"1","revision":0,"action":"set","key":"packs:all","value":true});
        bridge.request(all.to_string().as_bytes()).unwrap();
        assert!(bridge.scenes.start_button(graph).is_ok());
        let request = json!({"protocol":1,"requestId":1,"session":"1","revision":1,
            "action":"set","key":"pack:ntr.scene-example","value":false});
        let (_, snapshot) = bridge.request(request.to_string().as_bytes()).unwrap();
        let snapshot = snapshot.unwrap();
        assert_eq!(snapshot["settings"]["pack:ntr.scene-example"], false);
        assert!(
            snapshot
                .to_string()
                .contains("Manual scene tests for dialogue")
        );
        assert!(bridge.scenes.start_button(graph).is_err());
        let saved = serde_json::to_vec(&bridge.settings).unwrap();
        bridge.reset();
        assert!(!bridge.scenes.graph_ids().any(|id| id == graph));
        bridge.restore(&saved).unwrap();
        assert!(!bridge.scenes.graph_ids().any(|id| id == graph));
        assert!(
            bridge
                .scenes
                .graph_ids()
                .any(|id| id == "ntr.circle-alpha:entry")
        );
    }

    #[test]
    fn change_language_and_restore_saved_state_with_new_session() {
        let mut b = Bridge::new();
        let request = |key, value, revision, session: &str| {
            json!({"protocol":1,"requestId":9,"session":session,"revision":revision,"action":"set","key":key,"value":value}).to_string()
        };
        let result = b
            .request(request("core:locale", json!("zh-CN"), 0, "1").as_bytes())
            .unwrap()
            .1
            .unwrap();
        assert_eq!(result["locale"], "zh-CN");
        assert_eq!(result["strings"]["ui.settings.title"], "框架设置");
        let stale = b
            .request(request("core:enabled", json!(false), 0, "1").as_bytes())
            .unwrap()
            .1
            .unwrap();
        assert_eq!(stale["ok"], false);
        assert_eq!(stale["settings"]["core:enabled"], true);
        let saved = serde_json::to_vec(&b.settings).unwrap();
        b.reset();
        b.restore(&saved).unwrap();
        let new = b.snapshot(None, None);
        assert_eq!(new["locale"], "zh-CN");
        assert_ne!(new["session"], result["session"]);
        assert!(b.restore(b"{}").is_err());
    }
}
