//! Read-only views. Keep spoiler filtering on the host, before sending any text to Magelight.
use super::*;

fn label(g: &GameGraphs, locale: &str, key: &str) -> Option<String> {
    let (owner, _) = key.split_once(':')?;
    let pack = g.packages.get(owner)?;
    if !g.package_enabled(owner) {
        return None;
    }
    Some(
        pack.title
            .as_ref()
            .and_then(|t| g.runtime.resolve(locale, t).ok())
            .unwrap_or_else(|| owner.to_string()),
    )
}

fn decision(g: &GameGraphs, e: &Summary, locale: &str) -> Option<String> {
    let decision = e.decision.as_deref()?;
    for def in g.runtime.definitions.values() {
        let Definition::ScriptedEvent(s) = def else {
            continue;
        };
        if !g.graph_enabled(&s.id) || s.source_event.as_ref().unwrap_or(&s.id) != &e.source {
            continue;
        }
        let Some(graph) = g.runtime.graph(&s.graph) else {
            continue;
        };
        for (result, outcome) in &s.outcomes {
            if outcome.decision.as_deref() != Some(decision) {
                continue;
            }
            let key = outcome.choice.as_ref().unwrap_or(result);
            for node in &graph.nodes {
                if let framework_api::scene::AtomicAction::MessageBox { choices, .. } = &node.action
                    && let Some(choice) = choices.iter().find(|c| c.id == *key)
                    && let Ok(text) = g.runtime.resolve(locale, &choice.text)
                {
                    return Some(text);
                }
            }
        }
    }
    None
}

impl Simulation {
    pub(crate) fn archive(
        &self,
        g: &GameGraphs,
        profiles: &ProfileStore,
        locale: &str,
    ) -> BTreeMap<String, Vec<String>> {
        let zh = locale == "zh-CN";
        let mut out = BTreeMap::<String, Vec<String>>::new();
        for (id, lead) in self.leads(g, profiles, locale) {
            out.entry(id)
                .or_default()
                .push(format!("{} · {lead}", if zh { "线索" } else { "Lead" }));
        }
        for v in self.visitors(g, locale, false) {
            let count = format!("{}{}", if v.partial { "≥" } else { "" }, v.count);
            out.entry(v.subject).or_default().push(if zh {
                format!("已确认访客 · {} · {count} 次", v.name)
            } else {
                format!("Confirmed guest · {} · {count}", v.name)
            });
        }
        for (id, m) in &self.journal.actors {
            for key in m.written.keys().filter(|k| g.graph_enabled(k)) {
                let Some(r) = g.record(key) else { continue };
                let Some(k) = m.current(key, r, self.clock).and_then(|v| r.labels.get(v)) else {
                    continue;
                };
                let Some((owner, _)) = key.split_once(':') else {
                    continue;
                };
                let resolve = |k: &String| {
                    g.runtime
                        .resolve(
                            locale,
                            &TextRef {
                                owner: owner.into(),
                                key: k.clone(),
                                args: Default::default(),
                            },
                        )
                        .ok()
                };
                let Some(mut text) = resolve(k) else { continue };
                if let Some(source) = r.source.as_ref().and_then(resolve) {
                    text.push_str(&format!(" · {source}"));
                }
                if let Some(n) = r.confidence {
                    text.push_str(&format!(
                        " · {} {n}/100",
                        if zh { "可信度" } else { "Confidence" }
                    ));
                }
                out.entry(id.clone()).or_default().push(text);
            }
            for pack in g.packages.values().filter(|p| g.package_enabled(&p.id)) {
                let played = pack
                    .story
                    .progress
                    .iter()
                    .filter(|k| m.completed.contains(*k))
                    .count();
                let endings = pack
                    .story
                    .endings
                    .iter()
                    .filter(|k| m.completed.contains(*k))
                    .count();
                if played + endings == 0 {
                    continue;
                }
                let title = pack
                    .title
                    .as_ref()
                    .and_then(|t| g.runtime.resolve(locale, t).ok())
                    .unwrap_or_else(|| pack.id.clone());
                let mut parts = vec![title];
                if played > 0 {
                    parts.push(format!(
                        "{} {played}/{}",
                        if zh { "已体验" } else { "Played" },
                        pack.story.progress.len()
                    ));
                }
                for key in pack
                    .story
                    .endings
                    .iter()
                    .filter(|k| m.completed.contains(*k))
                {
                    let name = g.rule(key).and_then(|r| r.action.as_ref()).and_then(|k| {
                        g.runtime
                            .resolve(
                                locale,
                                &TextRef {
                                    owner: pack.id.clone(),
                                    key: k.clone(),
                                    args: Default::default(),
                                },
                            )
                            .ok()
                    });
                    parts.push(format!(
                        "{} · {}",
                        if zh { "达成结局" } else { "Ending" },
                        name.as_deref().unwrap_or(key)
                    ));
                }
                out.entry(id.clone()).or_default().push(parts.join(" · "));
            }
        }
        let mut counts = BTreeMap::new();
        for e in self
            .history
            .iter()
            .rev()
            .filter(|e| e.confirmed || e.decision.is_some())
        {
            let Some(title) = label(g, locale, &e.source) else {
                continue;
            };
            let n = counts.entry(&e.actor).or_insert(0);
            if *n >= 6 {
                continue;
            }
            *n += 1;
            let caption = decision(g, e, locale).unwrap_or_else(|| {
                match (zh, e.confirmed) {
                    (true, true) => "已确认",
                    (true, false) => "已作出选择",
                    (false, true) => "Confirmed",
                    (false, false) => "Choice made",
                }
                .into()
            });
            let ago = (self.clock - e.occurred).max(0.);
            out.entry(e.actor.clone()).or_default().push(if zh {
                format!("{ago:.1} 小时前 · {title} · {caption}")
            } else {
                format!("{ago:.1}h ago · {title} · {caption}")
            });
        }
        out
    }

    // Explain current gates only. Do not sample randomness or advance the actor's clocks.
    pub(crate) fn trigger_report(
        &self,
        g: &GameGraphs,
        profiles: &ProfileStore,
        opt: Options,
        id: &str,
        zh: bool,
    ) -> Vec<(String, String)> {
        let tr = |cn: &str, en: &str| if zh { cn.to_owned() } else { en.to_owned() };
        let (Some(a), Some(profile)) = (self.actors.get(id), profiles.profiles.get(id)) else {
            return vec![(
                id.into(),
                tr(
                    "没有模拟档案，请检查人物资格、登记与内容包。",
                    "No profile. Check eligibility, registration and packs.",
                ),
            )];
        };
        let winners = selected(g, id, a);
        let protected = (!opt.allow_healthy && a.healthy(profile))
            || profile.mode == crate::profiles::RelationshipMode::Broken;
        let near = self.nearby.contains_key(id);
        let blocked = self
            .pending
            .values()
            .any(|e| e.actor == id && e.blocking(g, self, profiles, opt));
        let mut rows = vec![(
            id.into(),
            format!(
                "{} {} · {} {:.1}h · {}",
                tr("阶段", "Stage"),
                profile.stage,
                tr("离开", "Away"),
                a.absent,
                if near {
                    tr("在附近", "Nearby")
                } else {
                    tr("不在附近", "Distant")
                }
            ),
        )];
        for (event, e) in self.pending.iter().filter(|(_, e)| e.actor == id).take(8) {
            let status = if !e.enabled(g) {
                tr("包禁用或版本不兼容", "Disabled or incompatible")
            } else if e.failures >= 3 {
                tr(
                    "多次失败，请检查后重试",
                    "Repeated failures; inspect and retry",
                )
            } else if e.scheduled {
                format!(
                    "{} {:.1}h",
                    tr("预约倒计时", "Appointment in"),
                    (e.occurred - self.clock).max(0.)
                )
            } else if e.retry > self.clock {
                format!(
                    "{} {:.1}h",
                    tr("重试倒计时", "Retry in"),
                    e.retry - self.clock
                )
            } else {
                tr("等待演出", "Pending presentation")
            };
            rows.push((format!("#{event} · {}", e.source), status));
        }
        for d in g
            .runtime
            .definitions
            .values()
            .filter(|d| {
                matches!(
                    d,
                    Definition::EventPrototype(_) | Definition::ScriptedEvent(_)
                ) && g.graph_enabled(d.id())
            })
            .take(64)
        {
            let k = d.id();
            let mut reasons = Vec::new();
            let recalled = self.journal.guest(g, id, k);
            let ctx = Context {
                g,
                journal: &self.journal,
                id,
                actor: a,
                profile,
                pair: recalled.or(a.primary.as_deref()),
            };
            if a.suspended {
                reasons.push(tr("人物暂停", "Actor suspended"));
            }
            if !available(g, id, a, d) {
                reasons.push(tr("人物资格不符", "Ineligible actor"));
            } else if !winners.iter().any(|v| v.id() == k) {
                reasons.push(tr(
                    "替换优先级或原定义不符",
                    "Replacement or base unavailable",
                ));
            }
            if self.journal.paced(g, id, k) {
                reasons.push(tr("剧情间隔或每日上限", "Story pacing or daily limit"));
            } else if !ctx.allows(k) {
                reasons.push(tr("剧情条件未满足", "Story requirements unmet"));
            }
            if g.rule(k).is_some_and(|r| r.from_event.is_some()) && recalled.is_none() {
                reasons.push(tr("缺少历史访客", "No remembered guest"));
            }
            match d {
                Definition::ScriptedEvent(s) => {
                    if let Some(src) = &s.source_event {
                        reasons.push(format!("{} {src}", tr("跟随来源", "Follows")));
                    } else {
                        if !near {
                            reasons.push(tr("靠近至 600 内", "Approach within 600"));
                        }
                        if blocked {
                            reasons.push(tr("已有待处理事件", "Pending event"));
                        }
                        if a.completed.contains(k) && !a.replay.contains(k) {
                            if !g.repeats(k) {
                                reasons.push(tr("一次性剧情已完成", "Already played"));
                            } else if s.when == "subject_nearby" && !a.return_ready.contains(k) {
                                reasons
                                    .push(tr("离开至少 1 模拟小时再返回", "Return after 1h away"));
                            }
                        } else if !a.replay.contains(k)
                            && s.max_stage.is_some_and(|v| profile.stage > v)
                        {
                            reasons.push(tr("超过阶段上限", "Above maximum stage"));
                        }
                    }
                    if s.category == Category::Breach && protected {
                        reasons.push(tr("关系保护", "Relationship protection"));
                    }
                    if !s
                        .requires_experience
                        .iter()
                        .all(|r| a.experience.contains(r))
                    {
                        reasons.push(tr("缺少前置经历", "Missing experience"));
                    }
                    if s.when == "player" && reasons.is_empty() {
                        reasons.push(tr("由玩家在交互页发起", "Player action in Interactions"));
                    }
                }
                Definition::EventPrototype(p) => {
                    if blocked {
                        reasons.push(tr("已有待处理事件", "Pending event"));
                    }
                    if p.category == Category::Breach && protected {
                        reasons.push(tr("关系保护", "Relationship protection"));
                    }
                    if p.importance == Importance::Milestone
                        && !a
                            .edges
                            .values()
                            .any(|e| e.experienced && !e.removed && e.retry_at <= a.time)
                    {
                        reasons.push(tr("暂无符合条件的既有访客", "No eligible previous guest"));
                    }
                    let c = &p.conditions;
                    if let Some(until) = a.cooldown.get(k).filter(|v| **v > a.time) {
                        reasons.push(format!(
                            "{} {:.1}h",
                            tr("冷却剩余", "Cooldown"),
                            until - a.time
                        ));
                    }
                    if c.absence_hours > a.absent {
                        reasons.push(format!(
                            "{} {:.1}h",
                            tr("还需离开", "More time away"),
                            c.absence_hours - a.absent
                        ));
                    }
                    if let Some(stage) = c.min_stage.filter(|s| *s > profile.stage) {
                        reasons.push(format!("{} {stage}", tr("最低阶段", "Minimum stage")));
                    }
                    if let Some(location) = c
                        .last_known_location
                        .as_ref()
                        .filter(|l| !a.locations.contains(*l))
                    {
                        reasons.push(format!(
                            "{} {location}",
                            tr("要求地点", "Location required")
                        ));
                    }
                    if let Some(n) = &c.need {
                        let value = a.needs.get(&n.id).copied().unwrap_or_default();
                        if value < f64::from(n.min) {
                            let name = match (zh, n.id.as_str()) {
                                (true, "companionship") => "陪伴需求",
                                (true, "security") => "安全感需求",
                                (true, "affection") => "情感需求",
                                (true, "recognition") => "认可需求",
                                (true, "novelty") => "新鲜感需求",
                                (true, "material") => "物质需求",
                                (_, other) => other,
                            };
                            reasons.push(format!("{name} {value:.1}/{}", n.min));
                        }
                    }
                    if ctx.pool_factor(k) <= 0. {
                        reasons.push(tr("剧情池限制", "Pool restriction"));
                    }
                }
                _ => continue,
            }
            if reasons.is_empty() {
                reasons.push(tr(
                    "未发现静态阻碍，等待调度或抽取",
                    "No static blocker; awaiting scheduling or selection",
                ));
            }
            rows.push((k.into(), reasons.join(" · ")));
        }
        rows
    }
}
