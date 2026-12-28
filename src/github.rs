//! GitHub stays independent of Task, account sync and the Codex history reader.
mod bridge;
pub(crate) use bridge::rereview;
#[cfg(test)]
mod tests;
use crate::{clock, model, notify};
use bridge::{Job, Update};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashSet},
    fs,
    path::{Path, PathBuf},
    sync::mpsc::{self, Receiver, TryRecvError},
    time::{Duration, Instant},
};
use windows_sys::Win32::Foundation::HWND;

const INTERVAL: Duration = Duration::from_secs(300);
#[derive(Deserialize, PartialEq, Eq, Debug, Clone, Copy, Hash)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Changes,
    Review,
    Mention,
    Ci,
    Confirm,
    Obsolete,
    Upstream,
    Waiting,
    Merged,
    Closed,
}

#[derive(Deserialize, Debug, Clone, Copy)]
#[serde(rename_all = "lowercase")]
enum Target {
    Files,
    Checks,
    Conversation,
}

#[derive(Deserialize, Debug)]
#[serde(rename_all = "lowercase")]
enum Anchor {
    Comment(u64),
    Inline(u64),
    Review(u64),
}

#[derive(Deserialize, Debug)]
pub struct Guide {
    pub action: String,
    pub reason: String,
    pub step: String,
    pub checks: String,
    pub related: Option<u32>,
    target: Target,
    anchor: Option<Anchor>,
}

pub enum Link {
    Original,
    Action,
    Related,
}

#[derive(Deserialize, Debug)]
pub struct Entry {
    pub id: String,
    pub repo: String,
    pub number: u32,
    pub title: String,
    pub kind: Kind,
    group: Option<String>,
    pub detail: String,
    pub guide: Option<Guide>,
    pub public: bool,
    head: String,
    updated: String,
    event: String,
    #[serde(skip)]
    pub summary: Option<String>,
}
impl Entry {
    fn valid(&self) -> bool {
        let Some((owner, repo)) = self.repo.split_once('/') else {
            return false;
        };
        self.number > 0
            && !self.id.is_empty()
            && !owner.is_empty()
            && owner.len() <= 39
            && owner
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-')
            && !matches!(repo, "" | "." | "..")
            && repo.len() <= 100
            && repo
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
            && self.event.is_empty()
                == matches!(
                    self.kind,
                    Kind::Waiting | Kind::Upstream | Kind::Merged | Kind::Closed
                )
            && self.group.as_ref().is_none_or(|key| {
                key.len() == 24
                    && key.bytes().all(|b| b.is_ascii_hexdigit())
                    && self.guide.is_some()
                    && matches!(
                        self.kind,
                        Kind::Confirm | Kind::Obsolete | Kind::Ci | Kind::Upstream | Kind::Review
                    )
            })
            && (self.kind != Kind::Upstream || self.related().is_some())
            && self.detail.len() < 6000
            && self.title.len() < 600
            && self.guide.as_ref().is_none_or(|g| {
                !g.action.is_empty()
                    && g.action.len() <= 500
                    && g.reason.len() <= 1200
                    && g.step.len() <= 1200
                    && g.checks.len() <= 300
                    && g.related.is_none_or(|n| n > 0 && n != self.number)
            })
    }
    pub fn url(&self) -> String {
        format!("https://github.com/{}/pull/{}", self.repo, self.number)
    }
    pub fn related(&self) -> Option<u32> {
        self.guide.as_ref()?.related
    }
    fn destination(&self) -> Target {
        self.guide
            .as_ref()
            .map_or(Target::Conversation, |g| g.target)
    }
    pub fn action_label(&self) -> &'static str {
        match self.destination() {
            Target::Files => "看改动 ↗",
            Target::Checks => "看检查 ↗",
            Target::Conversation if self.kind == Kind::Mention => "去回复 ↗",
            Target::Conversation if self.kind == Kind::Changes => "看意见 ↗",
            Target::Conversation => "原 PR ↗",
        }
    }
    pub fn link(&self, link: Link) -> Option<String> {
        Some(match link {
            Link::Original => self.url(),
            Link::Related if self.kind == Kind::Upstream => {
                format!("https://github.com/{}/pull/{}", self.repo, self.related()?)
            }
            Link::Related => format!(
                "https://github.com/{}/pull/{}/files",
                self.repo,
                self.related()?
            ),
            Link::Action => match self.destination() {
                Target::Files => format!("{}/files", self.url()),
                Target::Checks => format!("{}/checks", self.url()),
                Target::Conversation => match self.guide.as_ref().and_then(|g| g.anchor.as_ref()) {
                    Some(Anchor::Comment(id)) => format!("{}#issuecomment-{id}", self.url()),
                    Some(Anchor::Inline(id)) => format!("{}#discussion_r{id}", self.url()),
                    Some(Anchor::Review(id)) => format!("{}#pullrequestreview-{id}", self.url()),
                    None => self.url(),
                },
            },
        })
    }
    pub fn name(&self) -> String {
        format!(
            "{} #{}",
            self.repo.split('/').next_back().unwrap_or_default(),
            self.number
        )
    }
    fn bucket(&self) -> (&str, Kind, &str) {
        (
            &self.repo,
            self.kind,
            self.group.as_deref().unwrap_or(&self.id),
        )
    }
    pub fn archived(&self) -> bool {
        matches!(self.kind, Kind::Merged | Kind::Closed)
    }
    pub fn actionable(&self) -> bool {
        !self.event.is_empty()
    }
    pub fn label(&self) -> &'static str {
        match self.kind {
            Kind::Changes => "待修改",
            Kind::Review => "待评审",
            Kind::Mention => "提到我",
            Kind::Ci => "检查失败",
            Kind::Confirm => "本人确认",
            Kind::Obsolete => "待决定",
            Kind::Upstream => "等上游",
            Kind::Waiting => "等待中",
            Kind::Merged => "已合并",
            Kind::Closed => "已关闭",
        }
    }
    pub fn body(&self) -> String {
        if let Some(g) = &self.guide {
            g.action.clone()
        } else if let Some(text) = &self.summary {
            format!("AI · {text}")
        } else {
            self.detail.replace('\n', "  ·  ")
        }
    }
    pub fn tip(&self) -> String {
        let mut text = format!(
            "{} #{}    {}\r\n{}",
            self.repo,
            self.number,
            self.label(),
            self.title
        );
        if let Some(g) = &self.guide {
            text.push_str(&format!(
                "\r\n{}\r\n{}\r\n{}\r\n{}",
                g.action, g.reason, g.step, g.checks
            ));
        }
        if self.title != self.detail && self.guide.as_ref().is_none_or(|g| g.reason != self.detail)
        {
            text.push_str(&format!("\r\n{}", self.detail));
        }
        if let Some(s) = &self.summary {
            text.push_str(&format!("\r\nAI · {s}"));
        }
        text
    }
}

#[derive(Default, Deserialize)]
struct Feed {
    version: u8,
    viewer: String,
    at: i64,
    partial: bool,
    items: Vec<Entry>,
}
impl Feed {
    fn valid(&self) -> bool {
        let mut ids = HashSet::new();
        matches!(self.version, 1 | 2)
            && !self.viewer.is_empty()
            && self.at > 0
            && self.items.len() <= 240
            && self.items.iter().all(|e| e.valid() && ids.insert(&e.id))
    }
}
#[derive(Deserialize)]
struct Summary {
    viewer: String,
    head: String,
    updated: String,
    text: String,
}

// Store only opaque IDs, event fingerprints and reminder times. No PR text.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Local {
    paused: bool,
    viewer: String,
    marks: BTreeMap<String, Mark>,
}
#[derive(Serialize, Deserialize)]
struct Mark {
    event: String,
    at: Option<i64>,
}

#[derive(Default)]
pub struct Panel {
    pub open: bool,
    pub archive: bool,
    pub scroll: usize,
    pub error: Option<&'static str>,
    pub installed: bool,
    pub explaining: bool,
    pub stale: bool,
    pub partial: bool,
    pub synced: i64,
    active: Vec<Entry>,
    recent: Vec<Entry>,
    selected: Option<String>,
    local: Local,
    path: Option<PathBuf>,
    last: Option<Instant>,
    worker: Option<Receiver<Result<Update, &'static str>>>,
}
impl Panel {
    pub fn new(path: Option<&Path>) -> Self {
        let Some(path) = path else {
            return Self::demo();
        };
        let file = path.with_file_name("github-local.json");
        let mut panel = Self {
            installed: bridge::installed(),
            ..Self::default()
        };
        match fs::read(&file) {
            Ok(raw) => match serde_json::from_slice(&raw) {
                Ok(local) => panel.local = local,
                Err(_) => {
                    panel.error = Some("GitHub 本地记录损坏，已暂停");
                    panel.local.paused = true;
                    return panel;
                }
            },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
            Err(_) => {
                panel.error = Some("无法读取 GitHub 本地记录");
                panel.local.paused = true;
                return panel;
            }
        }
        panel.path = Some(file);
        panel
    }
    pub fn demo() -> Self {
        let mut panel = Self::default();
        panel.apply(serde_json::from_str(include_str!("github/demo.json")).expect("GitHub sample"));
        panel
    }
    pub fn paused(&self) -> bool {
        self.local.paused
    }
    pub fn toggle_pause(&mut self) {
        self.local.paused = !self.local.paused;
        self.persist();
        if !self.local.paused {
            self.refresh()
        }
    }
    fn persist(&mut self) {
        if let Some(path) = &self.path
            && model::save_json(path, &self.local).is_err()
        {
            self.error = Some("本机提醒保存失败");
        }
    }
    // Group at display time. Each underlying PR task retains its own mark,
    // notification timer, original link and identity across refreshes.
    pub fn items(&self) -> Vec<&Entry> {
        self.groups(self.archive)
    }
    pub fn groups(&self, archive: bool) -> Vec<&Entry> {
        if archive {
            self.recent.iter().collect()
        } else {
            let mut seen = HashSet::new();
            self.active
                .iter()
                .filter(|e| seen.insert(e.bucket()))
                .collect()
        }
    }
    pub fn members<'a>(&'a self, e: &'a Entry) -> Vec<&'a Entry> {
        if e.archived() || e.group.is_none() {
            return vec![e];
        }
        let mut entries: Vec<_> = self
            .active
            .iter()
            .filter(|other| other.bucket() == e.bucket())
            .collect();
        entries.sort_by_key(|x| x.number);
        entries
    }
    pub fn row_info(&self, e: &Entry) -> String {
        if e.group.is_none() {
            return e.name();
        }
        let members = self.members(e);
        if members.len() < 2 {
            return e.name();
        }
        let pending = members.iter().filter(|x| !self.acknowledged(x)).count();
        let partial = pending > 0 && pending < members.len();
        let numbers = members
            .iter()
            .filter(|x| !partial || !self.acknowledged(x))
            .take(3)
            .map(|x| format!("#{}", x.number))
            .collect::<Vec<_>>()
            .join(" · ");
        let suffix = if partial {
            format!(" · 余 {}/{}", pending, members.len())
        } else if members.len() > 3 {
            format!(" 等 {} 条", members.len())
        } else {
            String::new()
        };
        format!(
            "{}  {numbers}{suffix}",
            e.repo.split('/').next_back().unwrap_or_default()
        )
    }
    pub fn position(&self) -> Option<(usize, usize)> {
        let e = self.selected().filter(|e| e.group.is_some())?;
        let group = self.members(e);
        let index = group.iter().position(|x| x.id == e.id)?;
        (group.len() > 1).then_some((index + 1, group.len()))
    }
    pub fn switch(&mut self, forward: bool) {
        if let Some((index, n)) = self.position() {
            let target = if forward {
                index % n
            } else {
                (index + n - 2) % n
            };
            let current = self.selected().unwrap();
            self.selected = Some(self.members(current)[target].id.clone());
        }
    }
    pub fn open_count(&self) -> usize {
        self.active
            .iter()
            .map(|e| (&e.repo, e.number))
            .collect::<HashSet<_>>()
            .len()
    }
    pub fn selected(&self) -> Option<&Entry> {
        let id = self.selected.as_ref()?;
        let items = if self.archive {
            &self.recent
        } else {
            &self.active
        };
        items.iter().find(|e| &e.id == id)
    }
    pub fn select(&mut self, row: usize) {
        self.selected = self.items().get(self.scroll + row).map(|e| e.id.clone());
    }
    pub fn back(&mut self) {
        if self.selected.take().is_none() {
            self.close()
        }
    }
    pub fn close(&mut self) {
        self.open = false;
        self.selected = None;
        self.archive = false;
        self.scroll = 0;
    }
    pub fn toggle_archive(&mut self) {
        self.archive = !self.archive;
        self.selected = None;
        self.scroll = 0;
    }
    pub fn clamp_scroll(&mut self, rows: usize) {
        self.scroll = self.scroll.min(self.items().len().saturating_sub(rows));
    }
    pub fn loading(&self) -> bool {
        self.worker.is_some()
    }
    fn mark(&self, entry: &Entry) -> Option<&Mark> {
        self.local
            .marks
            .get(&entry.id)
            .filter(|m| m.event == entry.event)
    }
    pub fn acknowledged(&self, entry: &Entry) -> bool {
        self.mark(entry).is_some_and(|m| m.at.is_none())
    }
    pub fn alarm(&self, entry: &Entry) -> Option<i64> {
        self.mark(entry)?.at
    }
    pub fn count(&self) -> usize {
        self.active
            .iter()
            .filter(|e| e.actionable() && !self.acknowledged(e))
            .map(Entry::bucket)
            .collect::<HashSet<_>>()
            .len()
    }
    pub fn toggle_mark(&mut self, delay: bool) {
        if let Some(id) = self.selected.clone() {
            self.mark_by_id(&id, delay);
        }
    }
    pub fn find(&self, id: &str) -> Option<&Entry> {
        self.active.iter().chain(&self.recent).find(|e| e.id == id)
    }
    pub fn mark_by_id(&mut self, id: &str, delay: bool) {
        let Some(e) = self.find(id).filter(|e| e.actionable() && !e.archived()) else {
            return;
        };
        let id = e.id.clone();
        let value = Mark {
            event: e.event.clone(),
            at: delay.then(|| clock::now() + 1800),
        };
        if self.mark(e).is_some_and(|old| old.at.is_some() == delay) {
            self.local.marks.remove(&id);
        } else {
            self.local.marks.insert(id, value);
        }
        self.sort_active();
        self.persist();
    }
    fn sort_active(&mut self) {
        let marks = &self.local.marks;
        self.active.sort_by_key(|e| {
            if marks.get(&e.id).is_some_and(|m| m.at.is_none()) {
                9
            } else {
                match e.kind {
                    Kind::Changes => 0,
                    Kind::Mention => 1,
                    Kind::Confirm => 2,
                    Kind::Ci => 3,
                    Kind::Obsolete => 4,
                    Kind::Review => 5,
                    Kind::Upstream => 7,
                    Kind::Waiting => 8,
                    Kind::Merged | Kind::Closed => 9,
                }
            }
        });
    }
    fn apply(&mut self, feed: Feed) {
        let same = self.local.viewer == feed.viewer;
        let changed_account = !same && !self.local.viewer.is_empty();
        if !same {
            self.selected = None;
            self.local.marks.clear();
            self.local.viewer = feed.viewer;
            self.scroll = 0;
        }
        let before = self.local.marks.len();
        self.local.marks.retain(|id, m| {
            feed.items
                .iter()
                .find(|e| &e.id == id)
                .map_or(feed.partial, |e| e.event == m.event && e.actionable())
        });
        if before != self.local.marks.len() || changed_account {
            self.persist();
        }
        self.synced = feed.at;
        self.partial = feed.partial;
        self.stale = false;
        let (mut active, recent): (Vec<_>, Vec<_>) =
            feed.items.into_iter().partition(|e| !e.archived());
        if same {
            for e in &mut active {
                if let Some(old) = self.active.iter_mut().find(|a| {
                    a.id == e.id
                        && a.head == e.head
                        && a.updated == e.updated
                        && a.event == e.event
                        && e.public
                }) {
                    e.summary = old.summary.take();
                }
            }
        }
        self.active = active;
        self.sort_active();
        self.recent = recent;
        if self.selected().is_none() {
            self.selected = None;
        }
    }
    pub fn refresh(&mut self) {
        self.start(Job::Sync)
    }
    pub fn explain(&mut self) {
        if let Some(e) = self.selected().filter(|e| e.public && !e.archived()) {
            self.start(Job::Explain {
                id: e.id.clone(),
                url: e.url(),
            });
        }
    }
    fn start(&mut self, job: Job) {
        if self.loading() || self.path.is_none() {
            return;
        }
        if matches!(job, Job::Sync) {
            self.last = Some(Instant::now());
        }
        self.installed = bridge::installed();
        if !self.installed {
            self.error = Some("请安装 PR Reader 本机组件");
            return;
        }
        self.explaining = matches!(job, Job::Explain { .. });
        self.error = None;
        let (tx, rx) = mpsc::channel();
        self.worker = Some(rx);
        std::thread::spawn(move || {
            let _ = tx.send(bridge::run(job));
        });
    }
    pub fn poll(&mut self, rows: usize) -> bool {
        if self.installed
            && !self.paused()
            && !self.loading()
            && self.last.is_none_or(|t| t.elapsed() >= INTERVAL)
        {
            self.refresh();
            return true;
        }
        let Some(worker) = &self.worker else {
            return false;
        };
        let result = match worker.try_recv() {
            Ok(r) => r,
            Err(TryRecvError::Empty) => return false,
            Err(_) => Err("读取中断，请重试"),
        };
        self.worker = None;
        match result {
            Ok(Update::Feed(feed)) => self.apply(feed),
            Ok(Update::Summary(id, s)) => {
                if self.local.viewer == s.viewer
                    && let Some(e) = self.active.iter_mut().find(|x| {
                        x.id == id && x.public && x.head == s.head && x.updated == s.updated
                    })
                {
                    e.summary = Some(s.text);
                } else {
                    self.error = Some("PR 已更新，请刷新后重新提炼");
                }
            }
            Err(message) => {
                self.stale |= !self.explaining;
                self.error = Some(message);
            }
        }
        self.explaining = false;
        self.clamp_scroll(rows);
        true
    }
    fn due(&self, now: i64) -> Vec<String> {
        self.active
            .iter()
            .filter(|e| self.alarm(e).is_some_and(|t| t <= now))
            .map(|e| e.id.clone())
            .collect()
    }
    pub fn notify(&mut self, hwnd: HWND, notifier: &mut notify::Notifications, now: i64) -> bool {
        if self.path.is_none()
            || self.local.marks.is_empty()
            || self.synced == 0
            || self.stale
            || (self.loading() && !self.explaining)
        {
            return false;
        }
        let due = self.due(now);
        if due.is_empty() || !notifier.github(hwnd, due.len()) {
            return false;
        }
        for id in due {
            self.local.marks.remove(&id);
        }
        self.persist();
        true
    }
}
