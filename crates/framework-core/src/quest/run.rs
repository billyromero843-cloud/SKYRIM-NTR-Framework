use super::*;
use Scalar::*;
use std::collections::VecDeque;

#[derive(Default, Clone)]
pub(crate) struct Actor {
    pub id: String,
    pub distance: f64,
    pub female: bool,
    pub follower: bool,
    pub spouse: bool,
    pub manual: bool,
}
#[derive(Clone, Default)]
pub(crate) struct Context {
    pub actors: Vec<Actor>,
    pub fields: Map<String, Scalar>,
    pub data: String,
}
#[derive(Debug, PartialEq)]
pub(crate) enum Output {
    Notify(String),
    Scene(String),
    DismissNpc(String),
    Send(String),
}
pub(crate) struct Row {
    pub label: String,
    pub value: String,
    pub action: Option<String>,
    pub meter: Option<(f64, f64)>,
}
impl State {
    pub fn valid(&self) -> bool {
        self.clock.is_finite()
            && self.clock >= 0.
            && self.version.len() <= 128
            && self.values.len() <= 2048
            && self.tasks.len() <= 64
            && self.joins.len() <= 64
            && self.journal.len() <= 64
            && self.objectives.len() <= 64
            && self.bindings.len() <= 32
            && self.npc_near.len() <= 32
            && self.npc_near.iter().all(|k| ident(k))
            && self.notes.len() <= 16
            && self.notes.keys().all(|id| ident(id))
            && self.bindings.iter().all(|(k, v)| {
                ident(k)
                    && (v.strip_prefix('@').is_some_and(ident)
                        || v.strip_prefix('#').is_some_and(ident)
                        || crate::profiles::ActorKey::parse(v).is_ok())
            })
            && self
                .tasks
                .iter()
                .all(|(id, t)| ident(id) && t.is_finite() && *t >= 0.)
            && self.joins.iter().all(|(id, set)| {
                ident(id)
                    && !set.is_empty()
                    && set.len() <= 16
                    && set.iter().all(|k| self.tasks.contains_key(k))
            })
            && self
                .values
                .iter()
                .all(|(key, v)| key.len() <= 640 && !matches!(v,Text(t) if t.len()>512))
    }
    pub fn clear_tasks(&mut self) {
        self.tasks.clear();
        self.joins.clear();
    }
    pub fn binding(&self, role: &str) -> Option<&str> {
        self.bindings
            .get(role)
            .map(String::as_str)
            .filter(|s| !s.starts_with(['@', '#']))
    }
    pub(super) fn address(&self, name: &str) -> Result<String> {
        let mut parts = name.split('.').collect::<Vec<_>>();
        let key = parts.pop().unwrap();
        let mut address = String::from(key);
        for role in parts {
            let id = self
                .bindings
                .get(role)
                .ok_or_else(|| format!("unbound role {role}"))?;
            address.push_str(&format!("/{}:{id}", id.len()));
        }
        Ok(address)
    }
}
impl Program {
    pub fn npc_role(&self, role: &str) -> Option<&str> {
        self.q.roles.get(role)?.npc.as_deref()
    }
    pub fn sample_npcs(&self, s: &mut State, mut near: impl FnMut(&str, f64) -> bool) {
        s.sampled_npcs.clear();
        for (role, r) in &self.q.roles {
            if let Some(id) = &r.npc
                && near(id, r.radius.unwrap_or(600.))
            {
                s.sampled_npcs.insert(role.clone());
            }
        }
    }
    fn read(&self, s: &State, c: &Context, key: &str) -> Result<Scalar> {
        if key == "world.hours" {
            return Ok(Float(s.clock));
        }
        if key == "event.data" {
            return Ok(Text(c.data.clone()));
        }
        if let Some(v) = c.fields.get(key) {
            return Ok(v.clone());
        }
        if let Some(k) = key.strip_prefix("near.") {
            if self.npc_role(k).is_some() {
                return Ok(Bool(s.sampled_npcs.contains(k)));
            }
            return Ok(Bool(
                s.bindings
                    .get(k)
                    .is_some_and(|id| c.actors.iter().any(|a| &a.id == id)),
            ));
        }
        if let Some(k) = key.strip_prefix("busy.") {
            return Ok(Bool(s.tasks.contains_key(k)));
        }
        if let Some(k) = key.strip_prefix("objective.") {
            return Ok(Text(
                s.objectives
                    .get(k)
                    .cloned()
                    .unwrap_or_else(|| "hidden".into()),
            ));
        }
        let v = variable(&self.q, key)?;
        normalize(
            v,
            s.values.get(&s.address(key)?).unwrap_or(&v.initial).clone(),
        )
    }
    fn eval(&self, s: &State, c: &Context, expr: &str, seed: &mut u64) -> Result<Scalar> {
        self.code
            .get(expr)
            .ok_or("missing expression")?
            .eval(&|key| self.read(s, c, key), seed)
    }
    pub fn condition(&self, s: &State, c: &Context, source: &str) -> Result<bool> {
        Ok(self.eval(s, c, source, &mut s.seed.clone())? == Bool(true))
    }
    pub fn rows(&self, s: &State, c: &Context) -> Vec<Row> {
        let mut rows = vec![];
        let mut seed = s.seed;
        for (id, label) in &self.q.objectives {
            if let Some(status) = s.objectives.get(id).filter(|s| *s != "hidden") {
                rows.push(Row {
                    label: label.clone(),
                    value: match status.as_str() {
                        "done" => "✓",
                        "active" => "◇",
                        _ => "✗",
                    }
                    .into(),
                    action: None,
                    meter: None,
                })
            }
        }
        for p in &self.q.panels {
            if p.visible
                .as_ref()
                .is_some_and(|v| self.eval(s, c, v, &mut seed) != Ok(Bool(true)))
            {
                continue;
            }
            let v = p.value.as_ref().map(|e| self.eval(s, c, e, &mut seed));
            let meter = p
                .max
                .and_then(|max| Some((expr::num(v.as_ref()?.as_ref().ok()?).ok()?, max)));
            let value = match v {
                Some(Ok(Text(t))) => t,
                Some(Ok(Int(n))) => n.to_string(),
                Some(Ok(Float(n))) => format!("{n:.2}"),
                Some(Ok(Bool(b))) => b.to_string(),
                Some(Err(_)) => "—".into(),
                None => String::new(),
            };
            rows.push(Row {
                label: p.label.clone(),
                action: p.action.clone(),
                value,
                meter,
            })
        }
        for label in s.journal.iter().rev() {
            rows.push(Row {
                label: label.clone(),
                value: "•".into(),
                action: None,
                meter: None,
            });
        }
        rows
    }
    pub fn action(&self, s: &mut State, c: &Context, key: &str) -> Result<Vec<Output>> {
        if !self
            .rows(s, c)
            .iter()
            .any(|r| r.action.as_deref() == Some(key))
        {
            return Err("hidden action".into());
        }
        self.dispatch(s, c, &format!("action.{key}"))
    }
    // A failed cascade discards state, random draws, pending work and host requests together.
    pub fn dispatch(&self, state: &mut State, c: &Context, event: &str) -> Result<Vec<Output>> {
        if !self.handlers.contains_key(event) {
            return Ok(vec![]);
        }
        let mut s = state.clone();
        let mut seed = s.seed;
        let mut queue = VecDeque::from([event.to_owned()]);
        let mut output = vec![];
        let mut remaining = 256usize;
        let mut matched = false;
        while let Some(name) = queue.pop_front() {
            for &index in self.handlers.get(&name).into_iter().flatten() {
                let r = &self.q.rules[index];
                remaining = remaining.checked_sub(1).ok_or("cascade limit")?;
                if let Some(g) = &r.guard
                    && self.eval(&s, c, g, &mut seed)? != Bool(true)
                {
                    continue;
                }
                matched = true;
                for e in &r.effects {
                    remaining = remaining.checked_sub(1).ok_or("cascade limit")?;
                    match e {
                        Effect::Set { target, value } => {
                            let var = variable(&self.q, target)?;
                            let v = normalize(var, self.eval(&s, c, value, &mut seed)?)?;
                            if self.read(&s, c, target)? != v {
                                s.values.insert(s.address(target)?, v);
                                queue.push_back(format!(
                                    "change.{}",
                                    target.rsplit('.').next().unwrap()
                                ))
                            }
                        }
                        Effect::Objective { id, status } => {
                            s.objectives.insert(id.clone(), status.clone());
                        }
                        Effect::Log(k) => {
                            if s.journal.len() == 64 {
                                s.journal.remove(0);
                            }
                            s.journal.push(k.clone())
                        }
                        Effect::Notify(k) => output.push(Output::Notify(k.clone())),
                        Effect::Place { id, title, body } => {
                            s.notes.insert(id.clone(), (title.clone(), body.clone()));
                        }
                        Effect::Remove(id) => {
                            s.notes.remove(id);
                        }
                        Effect::Scene(k) => output.push(Output::Scene(k.clone())),
                        Effect::DismissNpc(k) => output.push(Output::DismissNpc(k.clone())),
                        Effect::Send(k) => output.push(Output::Send(k.clone())),
                        Effect::Emit(k) => queue.push_back(format!("signal.{k}")),
                        Effect::Fork { task, hours } => {
                            if s.tasks.insert(task.clone(), s.clock + hours).is_some() {
                                return Err(format!("task already running: {task}"));
                            }
                        }
                        Effect::Join { tasks, signal } => {
                            if !tasks.iter().all(|k| s.tasks.contains_key(k))
                                || s.joins
                                    .insert(signal.clone(), tasks.iter().cloned().collect())
                                    .is_some()
                            {
                                return Err("join requires running tasks and unique signal".into());
                            }
                        }
                        Effect::Cancel(k) => {
                            s.tasks.remove(k);
                            s.joins.retain(|_, tasks| !tasks.contains(k));
                        }
                    }
                    if output.len() > 16 {
                        return Err("host request limit".into());
                    }
                }
            }
        }
        if !matched && event.starts_with("action.") {
            return Err("action guard rejected".into());
        }
        if !s.valid() {
            return Err("quest state limit".into());
        }
        s.seed = seed;
        *state = s;
        Ok(output)
    }
    pub fn advance(
        &self,
        s: &mut State,
        c: &Context,
        version: &str,
        elapsed: f64,
        signals: &[String],
    ) -> Result<Vec<Output>> {
        if !elapsed.is_finite() || elapsed < 0. || !(s.clock + elapsed).is_finite() {
            return Err("invalid clock".into());
        }
        let first = s.version.is_empty();
        if !first && s.version != version {
            return Err("quest version changed; restart pack explicitly".into());
        }
        let mut pending = vec![];
        if first {
            s.version = version.into();
            s.seed = 0x6a09e667f3bcc909;
            pending.push("start".into());
        }
        let mut selected = Set::new();
        let mut next_bindings = Map::new();
        let mut out = vec![];
        for (role, r) in &self.q.roles {
            if r.npc.is_some() {
                // Actor and pair values belong to the authored identity, even between appearances.
                let key = r
                    .identity
                    .as_ref()
                    .map_or_else(|| format!("#{role}"), |id| format!("@{id}"));
                next_bindings.insert(role.clone(), key);
                let now = s.sampled_npcs.contains(role);
                if now != s.npc_near.contains(role) {
                    pending.push(format!("{}.{role}", if now { "enter" } else { "leave" }));
                }
                continue;
            }
            if let Some(id) = &r.identity {
                next_bindings.insert(role.clone(), format!("@{id}"));
                continue;
            }
            let pick = c
                .actors
                .iter()
                .filter(|a| {
                    !selected.contains(&a.id)
                        && a.distance <= r.radius.unwrap_or(600.)
                        && (r.references.is_empty()
                            || r.references.iter().any(|id| id.eq_ignore_ascii_case(&a.id)))
                        && match r.filter.as_deref() {
                            Some("female") => a.female,
                            Some("male") => !a.female,
                            Some("follower") => a.follower,
                            Some("manual") => a.manual,
                            Some("spouse") => a.spouse,
                            _ => true,
                        }
                })
                .min_by(|a, b| a.distance.total_cmp(&b.distance).then(a.id.cmp(&b.id)));
            let prev = s.bindings.get(role).cloned();
            let next = pick.map(|a| a.id.clone());
            if prev != next {
                if prev.is_some() {
                    out.extend(self.dispatch(s, c, &format!("leave.{role}"))?)
                }
                if next.is_some() {
                    pending.push(format!("enter.{role}"))
                }
            }
            if let Some(id) = next {
                next_bindings.insert(role.clone(), id.clone());
                selected.insert(id);
            }
        }
        s.bindings = next_bindings;
        s.npc_near.clone_from(&s.sampled_npcs);
        let old = s.clock;
        s.clock += elapsed;
        if old.floor() != s.clock.floor() {
            pending.push("hour".into())
        }
        pending.extend_from_slice(signals);
        for name in pending {
            out.extend(self.dispatch(s, c, &name)?)
        }
        let mut due: Vec<_> = s
            .tasks
            .iter()
            .filter(|(_, t)| **t <= s.clock)
            .map(|(k, t)| (*t, k.clone()))
            .collect();
        due.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        for (time, id) in due {
            if s.tasks.get(&id) != Some(&time) {
                continue;
            }
            s.tasks.remove(&id);
            let mut ready = vec![];
            s.joins.retain(|signal, tasks| {
                tasks.remove(&id);
                if tasks.is_empty() {
                    ready.push(signal.clone());
                    false
                } else {
                    true
                }
            });
            out.extend(self.dispatch(s, c, &format!("task.{id}"))?);
            for signal in ready {
                out.extend(self.dispatch(s, c, &format!("signal.{signal}"))?)
            }
        }
        Ok(out)
    }
}
