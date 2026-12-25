use super::*;
impl Bridge {
    pub(super) fn story_settings(&self, out: &mut Value) {
        let zh = self.settings.locale == "zh-CN";
        let debug = self.settings.simulation.debug;
        let mut section = |id: &str, title: &str, help: &str, items: Vec<(String, String)>| {
            let intro = format!("{id}.help");
            out["strings"][id] = json!(title);
            out["strings"][&intro] = json!(help);
            let mut rows = vec![];
            for (i, (label, details)) in items.into_iter().enumerate() {
                let key = format!("{id}.{i}");
                let info = format!("{key}.info");
                out["strings"][&key] = json!(label);
                out["strings"][&info] = json!(details);
                rows.push(json!({"kind":"text","key":key,"labelKey":key,"helpKey":info}));
            }
            out["sections"]
                .as_array_mut()
                .unwrap()
                .push(json!({"id":id,"labelKey":id,"helpKey":intro,"rows":rows}));
        };
        section(
            "overview",
            if zh { "运行总览" } else { "Overview" },
            if zh {
                "当前存档 · 刷新可更新运行状态"
            } else {
                "Current save · Refresh to update status"
            },
            self.scenes.overview(self.settings.enabled, zh, debug),
        );
        let archive = self.scenes.story_rows(&self.settings.locale, debug);
        let help = match (zh, archive.is_empty()) {
            (true, true) => "还没有已知记录。阅读线索或完成剧情后再来查看。",
            (false, true) => "Read clues or complete a story to begin your journal.",
            (true, false) => {
                "附近人物优先 · 最多 48 人，每人显示最近 6 条决定或确认记录。时间按模拟小时计算。"
            }
            (false, false) => {
                "Nearby first · up to 48 people and six recent decisions or confirmations per person. Times use simulated hours."
            }
        };
        section(
            "archive",
            if zh { "剧情档案" } else { "Story journal" },
            help,
            archive,
        );
        if debug {
            section(
                "triggers",
                if zh { "触发诊断" } else { "Trigger checks" },
                if zh {
                    "含剧透 · 在运行日志页选择目标，默认查看附近人物。显示前 64 个启用的事件定义；静态条件通过后仍需调度和抽取。"
                } else {
                    "Spoilers · Select a logging target or default to a nearby actor. First 64 active rules; scheduling and selection still apply."
                },
                self.scenes
                    .trigger_rows(self.settings.logging.actor.as_deref(), zh),
            );
        }
    }
    fn visitor_settings(&self, out: &mut Value) {
        let debug = self.settings.simulation.debug;
        let zh = self.settings.locale == "zh-CN";
        let mut rows = Vec::new();
        if debug {
            let plans = self.scenes.itinerary();
            if !plans.is_empty() {
                out["strings"]["visit.plan"] = json!(if zh {
                    "赴约中 · 出发地 → 目的地 · 剩余模拟小时（0 表示未知地点）"
                } else {
                    "Appointments · origin → destination · hours remaining (0 = unknown)"
                });
                out["strings"]["visit.route"] = json!(plans.join("\n"));
                rows.push(json!({"kind":"text","key":"visit.plan","labelKey":"visit.plan","helpKey":"visit.route"}));
            }
        }
        for (i, v) in self
            .scenes
            .visitors(&self.settings.locale, debug)
            .into_iter()
            .enumerate()
        {
            let subject = self.scenes.names.get(&v.subject).unwrap_or(&v.subject);
            let title = format!("visitor:{i}");
            let detail = format!("{title}:detail");
            out["strings"][&title] = json!(format!("{} · {subject}", v.name));
            let count = if v.partial {
                format!("≥{}", v.count)
            } else {
                v.count.to_string()
            };
            let caption = match (zh, debug) {
                (true, true) => "会面",
                (true, false) => "已确认会面",
                (false, true) => "Meetings",
                (false, false) => "Confirmed meetings",
            };
            let mut text = if zh {
                format!(
                    "{caption} {count} 次 · 最近一次在 {:.1} 模拟小时前",
                    v.hours_ago
                )
            } else {
                format!(
                    "{caption}: {count} · Last {:.1} simulated hours ago",
                    v.hours_ago
                )
            };
            if let Some(d) = v.diagnostics {
                text.push('\n');
                text.push_str(&d);
            }
            out["strings"][&detail] = json!(text);
            rows.push(json!({"kind":"text","key":title,"labelKey":title,"helpKey":detail}));
        }
        let help = if debug {
            "visitors.debug"
        } else if rows.is_empty() {
            "visitors.empty"
        } else {
            "visitors.help"
        };
        out["sections"]
            .as_array_mut()
            .unwrap()
            .push(json!({"id":"visitors","labelKey":"visitors.title","helpKey":help,"rows":rows}));
    }
    pub(super) fn test_settings(&self, out: &mut Value) {
        let dev = &self.scenes.dev;
        let mut rows = vec![];
        let target = self.settings.logging.actor.as_ref();
        let ready = target.is_some_and(|id| dev.targets.contains_key(id))
            && self.scenes.test_pack().is_some()
            && self.settings.enabled;
        if !dev.result.is_empty() {
            out["strings"]["test.result"] = json!(dev.result);
            rows.push(json!({"key":"test.result","kind":"text","labelKey":"test.result"}));
        }
        rows.push(json!({"key":"test:verify","kind":"button","action":"set",
            "labelKey":if self.settings.sexlab{"test.verifyPair"}else{"test.verify"},
            "helpKey":"test.verifyHelp","enabled":self.settings.enabled&&!dev.running}));
        for id in dev.targets.keys() {
            let key = format!("sim:trace:{id}");
            rows.push(json!({"key":key,"kind":"toggle","labelKey":key,"enabled":!dev.running,"options":[{"value":true,"labelKey":"ui.common.on"},{"value":false,"labelKey":"ui.common.off"}]}));
        }
        for mode in [
            "full", "meeting", "spawn", "reunion", "pair", "24", "72", "clear",
        ] {
            let enabled = mode == "clear"
                || (ready && !dev.running && (mode != "pair" || self.settings.sexlab));
            let label = if mode == "full" && self.settings.sexlab {
                "test.fullPair".into()
            } else {
                format!("test.{mode}")
            };
            rows.push(json!({"key":format!("test:{mode}"),"labelKey":label,"kind":"button","action":"set","enabled":enabled}));
        }
        out["sections"].as_array_mut().unwrap().push(
            json!({"id":"developer","labelKey":"test.title","helpKey":"test.help","rows":rows}),
        );
    }
    pub(super) fn apply_logging(&mut self) {
        let l = &self.settings.logging;
        self.scenes.set_logging(
            if l.enabled { l.level } else { 0 },
            l.hud,
            self.settings.locale == "zh-CN",
            l.actor.as_deref(),
        );
    }
    pub(super) fn logging_settings(&self, out: &mut Value) {
        let l = &self.settings.logging;
        out["settings"]["sim:log"] = json!(l.level);
        out["settings"]["sim:hud"] = json!(l.hud);
        let mut rows = vec![
            json!({"key":"sim:log","kind":"enum","labelKey":"log.level","helpKey":"log.levelHelp",
                "options":(1..=4).map(|v| json!({"value":v,"labelKey":format!("log.{v}")})).collect::<Vec<_>>()}),
            json!({"key":"sim:hud","kind":"toggle","labelKey":"log.hud","options":[{"value":true,"labelKey":"ui.common.on"},{"value":false,"labelKey":"ui.common.off"}]}),
        ];
        let mut targets = self.scenes.candidates.clone();
        if let Some(id) = &l.actor {
            targets.insert(id.clone());
        }
        for id in targets {
            let key = format!("sim:trace:{id}");
            out["strings"][&key] = json!(
                self.scenes
                    .names
                    .get(&id)
                    .map_or_else(|| id.clone(), |n| format!("{n} · {id}"))
            );
            out["settings"][&key] = json!(l.actor.as_ref() == Some(&id));
            rows.push(json!({"key":key,"kind":"toggle","labelKey":key,"options":[{"value":true,"labelKey":"ui.common.on"},{"value":false,"labelKey":"ui.common.off"}]}));
        }
        out["sections"]
            .as_array_mut()
            .unwrap()
            .push(json!({"id":"logging","labelKey":"log.title","helpKey":"log.help","rows":rows}));
    }
    pub(super) fn simulation_settings(&self, out: &mut Value) {
        let s = self.settings.simulation;
        let mut rows = vec![];
        for (name, value) in [
            ("strength", json!(s.strength)),
            ("allowHealthy", json!(s.allow_healthy)),
            ("multiplier", json!(s.multiplier)),
            ("limit", json!(s.limit)),
            ("hints", json!(s.hints)),
            ("debug", json!(s.debug)),
        ] {
            if name == "debug" && !self.settings.developer_tools() {
                continue;
            }
            let key = format!("sim:{name}");
            out["settings"][&key] = value;
            let mut row = json!({"key":key,"labelKey":format!("sim.{name}")});
            match name {
                "multiplier" | "limit" => {
                    let (min, max, step) = if name == "limit" {
                        (1., 64., 1.)
                    } else {
                        (0.25, 4., 0.25)
                    };
                    row["kind"] = json!("number");
                    row["min"] = json!(min);
                    row["max"] = json!(max);
                    row["step"] = json!(step);
                }
                "strength" => {
                    row["kind"] = json!("enum");
                    row["options"] = json!(
                        ["weak", "medium", "strong"]
                            .map(|k| json!({"value":k,"labelKey":format!("sim.{k}")}))
                    );
                }
                _ => {
                    row["kind"] = json!("toggle");
                    row["options"] = json!([{"value":true,"labelKey":"ui.common.on"},{"value":false,"labelKey":"ui.common.off"}]);
                }
            }
            rows.push(row);
        }
        out["sections"].as_array_mut().unwrap().push(
            json!({"id":"simulation","labelKey":"sim.title","helpKey":"sim.help","rows":rows}),
        );
        let mut actors = Vec::new();
        for id in self.scenes.candidates.union(&self.scenes.manual) {
            let key = format!("sim:actor:{id}");
            out["settings"][&key] = json!(self.scenes.manual.contains(id));
            out["strings"][&key] = json!(
                self.scenes
                    .names
                    .get(id)
                    .map_or_else(|| id.clone(), |n| format!("{n} · {id}"))
            );
            actors.push(json!({"key":key,"kind":"toggle","labelKey":key,"options":[
                {"value":true,"labelKey":"ui.common.on"},{"value":false,"labelKey":"ui.common.off"}]}));
        }
        out["sections"].as_array_mut().unwrap().push(json!({"id":"registration","labelKey":"sim.register","helpKey":"sim.registerHelp","rows":actors}));
        if s.hints {
            let mut rows = vec![];
            for (i, (id, need, confirmed)) in self.scenes.hints().enumerate() {
                let key = format!("hint:{i}");
                let label = out["strings"]["sim.confirmed"].as_str().unwrap_or_default();
                let name = self.scenes.names.get(id).map_or(id, String::as_str);
                let title = format!("{name} · {label}: {confirmed}");
                out["strings"][&key] = json!(title);
                rows.push(json!({"key":key,"labelKey":key,"kind":"text","helpKey":format!("sim.need.{need}")}));
            }
            out["sections"]
                .as_array_mut()
                .unwrap()
                .push(json!({"id":"relationships","labelKey":"sim.overview","rows":rows}));
        }
        if s.hints || s.debug {
            self.visitor_settings(out);
        }
        if s.debug {
            let mut debug = vec![json!({"kind":"button","key":"sim:retry","labelKey":"sim.retry"})];
            out["strings"]["sim.isolated"] = json!(format!(
                "{}: {}",
                out["strings"]["sim.isolated"].as_str().unwrap_or_default(),
                self.scenes.isolated()
            ));
            debug.push(json!({"key":"sim.isolated","kind":"text","labelKey":"sim.isolated"}));
            for (i, (id, message)) in self.scenes.debug_rows().iter().enumerate() {
                let key = format!("diagnostic:{i}");
                out["strings"][&key] = json!(format!("{id}: {message}"));
                debug.push(json!({"labelKey":key,"key":key,"enabled":false,"kind":"text"}));
            }
            out["sections"]
                .as_array_mut()
                .unwrap()
                .push(json!({"id":"diagnostics","labelKey":"sim.debug","rows":debug}));
        }
    }
    pub(super) fn set_simulation(&mut self, key: &str, value: &Value) -> bool {
        let mut s = self.settings.simulation;
        match key {
            "sim:log"
                if self.settings.developer_tools() && matches!(value.as_u64(), Some(1..=4)) =>
            {
                self.settings.logging.level = value.as_u64().unwrap() as u8;
                return true;
            }
            "sim:hud" if self.settings.developer_tools() && value.is_boolean() => {
                self.settings.logging.hud = value == true;
                return true;
            }
            _ if self.settings.developer_tools() && key.starts_with("sim:trace:") => {
                let id = &key["sim:trace:".len()..];
                let l = &mut self.settings.logging;
                if value == true && id.len() <= 320 && self.scenes.candidates.contains(id) {
                    l.actor = Some(id.into());
                    return true;
                }
                if value == false && l.actor.as_deref() == Some(id) {
                    l.actor = None;
                    return true;
                }
                return false;
            }
            "sim:retry" if self.settings.developer_tools() && value == true && s.debug => {
                self.scenes.retry();
                return true;
            }
            "sim:strength" => match serde_json::from_value(value.clone()) {
                Ok(v) => s.strength = v,
                _ => return false,
            },
            "sim:multiplier" if value.is_number() => s.multiplier = value.as_f64().unwrap(),
            "sim:limit" if value.is_u64() => s.limit = value.as_u64().unwrap() as usize,
            "sim:allowHealthy" if value.is_boolean() => s.allow_healthy = value == true,
            "sim:debug" if self.settings.developer_tools() && value.is_boolean() => {
                s.debug = value == true
            }
            "sim:hints" if value.is_boolean() => s.hints = value == true,
            _ => {
                if let (Some(id), Some(enabled)) = (key.strip_prefix("sim:actor:"), value.as_bool())
                {
                    if enabled && self.scenes.candidates.contains(id) {
                        self.scenes.manual.insert(id.into());
                        return true;
                    }
                    if !enabled && self.scenes.manual.contains(id) {
                        return self.scenes.unregister(id);
                    }
                    return false;
                } else {
                    return false;
                }
            }
        }
        if !s.valid() {
            return false;
        }
        self.settings.simulation = s;
        self.scenes.options = s;
        true
    }
}
