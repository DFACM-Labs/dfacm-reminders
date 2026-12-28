//! The last acknowledged snapshot is the common ancestor for offline edits.
#[cfg(test)]
mod tests;
use crate::{
    device, http,
    model::{State, Task},
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::{
    collections::{HashMap, HashSet},
    sync::mpsc::{self, Receiver, TryRecvError},
    time::{Duration, Instant},
};

const SYNC_INTERVAL: Duration = Duration::from_secs(30 * 60);

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Snapshot {
    revision: u64,
    tasks: Vec<Task>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Binding {
    pub uid: u64,
    pub device: String,
    protected: Vec<u8>,
    pub local: Vec<Task>,
    base: Snapshot,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Draft {
    uid: u64,
    tasks: Vec<Task>,
    base: Snapshot,
}

fn shared(tasks: &[Task]) -> Vec<Task> {
    let mut result = tasks.to_vec();
    for t in &mut result {
        t.notified = false;
    }
    result
}
fn index(tasks: &[Task]) -> HashMap<&str, &Task> {
    tasks.iter().map(|t| (t.id.as_str(), t)).collect()
}

fn merge(base: &[Task], current: &[Task], remote: &[Task]) -> Vec<Task> {
    let base = index(base);
    let local = shared(current);
    let mine = index(&local);
    let theirs = index(remote);
    let mut result = Vec::new();
    for t in remote {
        let id = t.id.as_str();
        let mut next = t.clone();
        if let Some(&old) = base.get(id) {
            if let Some(&edit) = mine.get(id) {
                // Preserve disjoint edits and keep both versions of a conflicting title.
                if edit.title != old.title {
                    if t.title != old.title && t.title != edit.title {
                        let mut copy = edit.clone();
                        copy.id = device::id();
                        copy.event_key = None;
                        copy.event_at = None;
                        result.push(copy);
                    } else {
                        next.title.clone_from(&edit.title);
                    }
                }
                if edit.done != old.done {
                    next.done = edit.done;
                }
                if edit.remind_at != old.remind_at {
                    next.remind_at = edit.remind_at;
                }
            } else if t == old {
                continue;
            } // locally deleted, unchanged on server
        }
        result.push(next);
    }
    // An unchanged row missing remotely was deleted. Keep a concurrent local edit.
    let mut events: HashSet<_> = result.iter().filter_map(|t| t.event_key.clone()).collect();
    for t in &local {
        if !theirs.contains_key(t.id.as_str())
            && base.get(t.id.as_str()).copied() != Some(t)
            && t.event_key
                .as_ref()
                .is_none_or(|k| events.insert(k.clone()))
        {
            result.push(t.clone());
        }
    }
    let receipts = index(current);
    for t in &mut result {
        t.notified = receipts
            .get(t.id.as_str())
            .is_some_and(|old| old.notified && old.remind_at == t.remind_at);
    }
    result.sort_by_key(|t| t.done);
    result
}

impl State {
    fn bind(&mut self, mut binding: Binding) {
        binding.local = std::mem::take(&mut self.tasks);
        self.tasks = if let Some(i) = self.unsent.iter().position(|d| d.uid == binding.uid) {
            let draft = self.unsent.remove(i);
            merge(&draft.base.tasks, &draft.tasks, &binding.base.tasks)
        } else {
            binding.base.tasks.clone()
        };
        self.version = 2;
        self.account = Some(binding);
    }
    pub fn import_local(&mut self) {
        if let Some(b) = &self.account {
            let existing = index(&self.tasks);
            let mut events: HashSet<_> = self
                .tasks
                .iter()
                .filter_map(|t| t.event_key.as_ref())
                .collect();
            let additions: Vec<_> = b
                .local
                .iter()
                .filter(|t| {
                    !existing.contains_key(t.id.as_str())
                        && t.event_key.as_ref().is_none_or(|k| events.insert(k))
                })
                .cloned()
                .collect();
            self.tasks.extend(additions);
            self.tasks.sort_by_key(|t| t.done);
        }
    }
    pub fn detach(&mut self) {
        if let Some(b) = self.account.take() {
            let tasks = std::mem::replace(&mut self.tasks, b.local);
            if shared(&tasks) != b.base.tasks {
                self.unsent.push(Draft {
                    uid: b.uid,
                    tasks,
                    base: b.base,
                });
            }
        }
    }
}

#[derive(Deserialize)]
struct Reply {
    ok: bool,
    uid: u64,
    revision: u64,
    tasks: Option<Vec<Task>>,
    token: Option<String>,
    device: Option<String>,
    #[serde(default)]
    accepted: bool,
}
const INVALID: &str = "待办服务响应异常";
const EXPIRED: &str = "授权失效，请重新绑定";
fn hex(s: &str, n: usize) -> bool {
    s.len() == n && s.bytes().all(|b| b.is_ascii_hexdigit())
}
fn post(secret: &str, body: serde_json::Value) -> Result<Vec<u8>, String> {
    let headers = format!(
        "Content-Type: application/json\r\nAccept: application/json\r\nX-DFACM-Device: {secret}\r\n"
    );
    let data = body.to_string();
    if data.len() > 800 * 1024 {
        return Err("待办内容超出同步上限".into());
    }
    let (status, data) = http::request("/reminders/device", Some((&headers, data.as_bytes())))?;
    match status {
        200 => Ok(data),
        401 => Err(EXPIRED.into()),
        400 | 413 => Err("待办格式或数量超限".into()),
        _ => Err(format!("待办服务返回 {status}")),
    }
}
fn reply(bytes: &[u8]) -> Result<Reply, String> {
    // Local legacy data may lack IDs. Remote rows must never receive a new
    // random ID while parsing a malformed response.
    let raw: serde_json::Value = serde_json::from_slice(bytes).map_err(|_| INVALID)?;
    if raw["tasks"].as_array().is_some_and(|rows| {
        rows.iter()
            .any(|t| !t["id"].is_string() || !t["done"].is_boolean())
    }) {
        return Err(INVALID.into());
    }
    let r: Reply = serde_json::from_value(raw).map_err(|_| INVALID)?;
    if !r.ok || r.uid == 0 {
        return Err(INVALID.into());
    }
    if let Some(tasks) = &r.tasks {
        let mut ids = HashSet::new();
        if tasks.len() > 1000
            || tasks.iter().any(|t| {
                !hex(&t.id, 32)
                    || !ids.insert(&t.id)
                    || t.title.trim().is_empty()
                    || t.title.chars().count() > 120
                    || t.notified
            })
        {
            return Err(INVALID.into());
        }
    }
    Ok(r)
}
impl Binding {
    fn secret(&self) -> Result<String, String> {
        let secret =
            String::from_utf8(device::protect(&self.protected, false).map_err(|_| EXPIRED)?)
                .map_err(|_| EXPIRED)?;
        if !hex(&secret, 64) {
            return Err(EXPIRED.into());
        }
        Ok(secret)
    }
    pub fn revoke(self) {
        std::thread::spawn(move || {
            if let Ok(secret) = self.secret() {
                let _ = post(&secret, json!({"action":"revoke","uid":self.uid}));
            }
        });
    }
    fn pair(
        code: &str,
        send: impl FnOnce(&str, serde_json::Value) -> Result<Vec<u8>, String>,
    ) -> Result<Self, String> {
        if !hex(code, 24) {
            return Err("请粘贴工作台生成的 24 位配对码".into());
        }
        let bytes = send(code, json!({"action":"pair"})).map_err(|e| {
            if e == EXPIRED {
                "配对码无效、已过期或设备已满".into()
            } else {
                e
            }
        })?;
        let r = reply(&bytes)?;
        let token = r.token.filter(|s| hex(s, 64)).ok_or(INVALID)?;
        Ok(Self {
            uid: r.uid,
            device: r.device.filter(|s| hex(s, 6)).ok_or(INVALID)?,
            protected: device::protect(token.as_bytes(), true)?,
            local: vec![],
            base: Snapshot {
                revision: r.revision,
                tasks: r.tasks.ok_or(INVALID)?,
            },
        })
    }
    fn sync(
        &self,
        sent: Vec<Task>,
        send: impl FnOnce(&str, serde_json::Value) -> Result<Vec<u8>, String>,
    ) -> Result<Update, String> {
        let mut body = json!({"action":"sync","uid":self.uid,"revision":self.base.revision});
        let dirty = sent != self.base.tasks;
        if dirty {
            body["tasks"] = json!(sent);
        }
        let r = reply(&send(&self.secret()?, body)?)?;
        if r.uid != self.uid
            || r.revision < self.base.revision
            || (r.accepted && (!dirty || r.revision != self.base.revision + 1))
        {
            return Err(INVALID.into());
        }
        let Some(tasks) = r.tasks else {
            if dirty || r.revision != self.base.revision {
                return Err(INVALID.into());
            }
            return Ok(Update::Unchanged);
        };
        Ok(Update::Synced(
            Snapshot {
                revision: r.revision,
                tasks,
            },
            r.accepted.then_some(sent),
        ))
    }
}
enum Update {
    Paired(Binding),
    Synced(Snapshot, Option<Vec<Task>>),
    Unchanged,
}
#[derive(Default)]
pub struct Sync {
    receiver: Option<Receiver<Result<Update, String>>>,
    next: Option<Instant>,
    pub status: String,
    pub pairing: bool,
    pub expired: bool,
    pub failed: bool,
}
impl Sync {
    pub fn busy(&self) -> bool {
        self.receiver.is_some()
    }
    fn start(&mut self, f: impl FnOnce() -> Result<Update, String> + Send + 'static) {
        let (tx, rx) = mpsc::channel();
        self.receiver = Some(rx);
        self.status = "正在同步…".into();
        std::thread::spawn(move || {
            let _ = tx.send(f());
        });
    }
    pub fn pair(&mut self, code: String) {
        self.pairing = true;
        self.start(move || Binding::pair(&code, post).map(Update::Paired));
    }
    pub fn now(&mut self) {
        self.next = None;
    }
    pub fn changed(&mut self, state: &State) {
        if !self.busy()
            && state
                .account
                .as_ref()
                .is_some_and(|b| shared(&state.tasks) != b.base.tasks)
        {
            self.next = Some(Instant::now() + Duration::from_secs(1));
            if !self.expired {
                self.status = "等待同步".into();
            }
        }
    }
    // Apply results only on the window thread and never during row interaction.
    pub fn tick(&mut self, state: &mut State) -> bool {
        let Some(rx) = &self.receiver else {
            if !self.expired
                && self.next.is_none_or(|at| Instant::now() >= at)
                && let Some(binding) = state.account.clone()
            {
                let sent = shared(&state.tasks);
                self.start(move || binding.sync(sent, post));
            }
            return false;
        };
        let update = match rx.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return false,
            Err(_) => Err("同步中断".into()),
        };
        self.receiver = None;
        self.failed = update.is_err();
        self.pairing = false;
        self.next = Some(Instant::now() + SYNC_INTERVAL);
        self.status = "已同步".into();
        match update {
            Err(e) => {
                self.expired = e == EXPIRED;
                self.status = e;
                return false;
            }
            Ok(Update::Paired(b)) => state.bind(b),
            Ok(Update::Synced(snapshot, sent)) => {
                let Some(account) = &mut state.account else {
                    return false;
                };
                let ancestor = sent.as_deref().unwrap_or(&account.base.tasks);
                state.tasks = merge(ancestor, &state.tasks, &snapshot.tasks);
                account.base = snapshot;
            }
            Ok(Update::Unchanged) => {
                self.changed(state);
                return false;
            }
        }
        true
    }
}
