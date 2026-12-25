use super::*;

pub(crate) struct Visitor {
    pub subject: String,
    pub name: String,
    pub count: u64,
    pub partial: bool,
    pub hours_ago: f64,
    pub diagnostics: Option<String>,
}

impl Simulation {
    pub(crate) fn visitors(&self, g: &GameGraphs, locale: &str, debug: bool) -> Vec<Visitor> {
        let mut pairs = Vec::new();
        for (subject, actor) in &self.actors {
            for (key, edge) in &actor.edges {
                let (Some(r), Some(m)) = (self.rivals.get(key), &edge.meetings) else {
                    continue;
                };
                if !g.graph_enabled(&r.template)
                    || !matches!(
                        g.runtime.definitions.get(&r.template),
                        Some(Definition::RivalTemplate(_))
                    )
                {
                    continue;
                }
                // Filter before sorting and truncation so undiscovered meetings do not reorder the journal.
                let (count, last) = if debug {
                    (m.count, m.last)
                } else if let Some(last) = m.last_confirmed {
                    (m.confirmed, last)
                } else {
                    continue;
                };
                if count > 0 {
                    pairs.push((last, subject, key, r, edge, count, m));
                }
            }
        }
        pairs.sort_by(|a, b| b.0.total_cmp(&a.0));
        pairs
            .into_iter()
            .take(16)
            .map(|(last, subject, key, r, edge, count, m)| {
                let diagnostics = debug.then(|| {
                    let mut recent: Vec<_> = self
                        .recent_meetings()
                        .filter(|(a, k, ..)| a == subject && k == key)
                        .collect();
                    recent.sort_by(|a, b| b.3.total_cmp(&a.3).then(b.2.cmp(&a.2)));
                    let zh = locale == "zh-CN";
                    let times = recent
                        .iter()
                        .take(3)
                        .map(|&(_, _, id, at, pending)| {
                            let state = match (zh, pending) {
                                (true, true) => "待处理",
                                (true, false) => "已结算",
                                (false, true) => "pending",
                                (false, false) => "settled",
                            };
                            format!("#{id} · {:.1}h · {state}", self.clock - at)
                        })
                        .collect::<Vec<_>>()
                        .join(" / ");
                    let stats = if zh {
                        format!(
                            "熟悉度 {:.0} · 吸引力 {:.0} · 阶段 {}",
                            edge.familiarity, edge.attraction, edge.stage
                        )
                    } else {
                        format!(
                            "Familiarity {:.0} · Attraction {:.0} · Stage {}",
                            edge.familiarity, edge.attraction, edge.stage
                        )
                    };
                    format!(
                        "{stats}\n{key} · {}:{:06X}\n{times}",
                        r.base.plugin, r.base.form_id
                    )
                });
                let mut name = g
                    .runtime
                    .resolve(locale, &r.name)
                    .unwrap_or_else(|_| r.template.clone());
                if let Some((owner, _)) = r.template.split_once(':')
                    && let Some(key) = g
                        .packages
                        .get(owner)
                        .and_then(|p| p.story.visitor_profiles.get(&r.template))
                    && let Ok(description) = g.runtime.resolve(
                        locale,
                        &TextRef {
                            owner: owner.into(),
                            key: key.clone(),
                            args: Default::default(),
                        },
                    )
                {
                    name.push_str(&format!(" · {description}"));
                }
                Visitor {
                    subject: subject.clone(),
                    name,
                    count,
                    partial: m.partial,
                    hours_ago: self.clock - last,
                    diagnostics,
                }
            })
            .collect()
    }
}
