//! Local display only. Nothing from this module enters State, Task or account sync.
pub mod continuity;
mod sqlite;
use crate::clock;
use sqlite::Db;
use std::{
    env,
    path::{Path, PathBuf},
    sync::mpsc::{self, Receiver, TryRecvError},
    time::{Duration, Instant},
};

const MISSING: &str = "未找到本机 Codex 记录";
const UNAVAILABLE: &str = "暂时无法读取，稍后自动重试";
const REFRESH: Duration = Duration::from_secs(10);
const QUIET: i64 = 15 * 60;
type Snapshot = Result<Vec<Entry>, &'static str>;
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum Status {
    Running,
    Done,
    Failed,
    Stopped,
    Quiet,
    Unknown,
}
impl Status {
    fn parse(status: &str, age: i64) -> Self {
        match status {
            "inProgress" if age >= QUIET => Self::Quiet,
            "inProgress" => Self::Running,
            "completed" => Self::Done,
            "failed" => Self::Failed,
            "interrupted" => Self::Stopped,
            _ => Self::Unknown,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Running => "进行中",
            Self::Done => "已回复",
            Self::Failed => "失败",
            Self::Stopped => "已中断",
            Self::Quiet => "久未更新",
            Self::Unknown => "状态未知",
        }
    }
}
#[derive(Debug, PartialEq)]
pub struct Entry {
    pub group: continuity::Group,
    pub title: String,
    pub update: String,
    pub status: Status,
    pub time: i64,
    pub project: String,
}
impl Entry {
    pub fn display_title(&self) -> String {
        if self.group.count > 1 {
            format!("续 · {}", self.title)
        } else {
            self.title.clone()
        }
    }
    pub fn detail(&self) -> String {
        format!(
            "{}\r\n{}  ·  {}  ·  {}\r\n\r\n{}",
            self.display_title(),
            self.project,
            self.status.label(),
            clock::input_string(self.time),
            self.update
        )
    }
    pub fn age(&self, now: i64) -> String {
        let m = now.saturating_sub(self.time).max(0) / 60;
        match m {
            0 => "刚刚".into(),
            1..60 => format!("{m}分钟前"),
            60..1440 => format!("{}小时前", m / 60),
            _ => format!("{}天前", m / 1440),
        }
    }
}
fn clean(raw: &str, limit: usize) -> String {
    let raw = raw.rsplit("## My request:").next().unwrap_or("").trim();
    if [
        "# Files mentioned",
        "<image",
        "<environment_context",
        "<send_user_message",
        "# AGENTS.md",
        "<app-context",
    ]
    .iter()
    .any(|s| raw.starts_with(s))
    {
        return String::new();
    }
    let text = raw
        .replace(['*', char::from(96)], "")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let lower = text.to_ascii_lowercase();
    if [
        "password=",
        "password:",
        "api_key",
        "api-key:",
        "bearer ",
        "sk-proj-",
        "ghp_",
        "token=",
        "密码是",
        "密钥是",
    ]
    .iter()
    .any(|word| lower.contains(word))
        || text
            .split(|c: char| !c.is_ascii_hexdigit())
            .any(|s| s.len() >= 24)
    {
        return String::from("内容已隐藏，请在 Codex 查看");
    }
    let mut result: String = text
        .chars()
        .filter(|c| !c.is_control())
        .take(limit)
        .collect();
    if text.chars().count() > limit {
        result.truncate(result.trim_end().len());
        result.push('…');
    }
    result
}
fn task_name(name: &str, title: &str, request: &str, project: &str) -> String {
    [name, request, title]
        .into_iter()
        .map(|s| clean(s, 70))
        .find(|s| {
            !matches!(
                s.as_str(),
                "" | "继续" | "继续干" | "好的" | "好" | "继续做" | "继续吧"
            )
        })
        .unwrap_or_else(|| project.to_owned())
}
fn home() -> Option<PathBuf> {
    env::var_os("CODEX_HOME")
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .or_else(|| env::var_os("USERPROFILE").map(|p| PathBuf::from(p).join(".codex")))
}
fn read(home: &Path) -> Snapshot {
    let state = home.join("state_5.sqlite");
    let history = home.join("thread_history_1.sqlite");
    if !state.is_file() || !history.is_file() {
        return Err(MISSING);
    }
    let db = Db::open(&state).map_err(|_| UNAVAILABLE)?;
    let h = Db::open(&history).map_err(|_| UNAVAILABLE)?;
    let threads = continuity::threads(&db)?;
    let now = clock::now();
    let mut result = Vec::new();
    for card in continuity::cards(&threads) {
        let head = card.head;
        let id = &head.id;
        // Select only the newest turn. Never load tool payloads, commands or internal messages.
        let row = h
            .rows::<4>(
                c"SELECT t.status,t.completed_at,
        (SELECT substr(json_extract(i.item_json,'$.text'),1,1200) FROM thread_items i
            WHERE i.thread_id=t.thread_id AND i.turn_id=t.turn_id AND i.item_type='agentMessage'
            AND json_extract(i.item_json,'$.phase') IN ('commentary','final_answer')
            ORDER BY i.rollout_ordinal DESC LIMIT 1),
        (SELECT substr(json_extract(i.item_json,'$.content[0].text'),1,2048) FROM thread_items i
            WHERE i.thread_id=t.thread_id AND i.turn_id=t.turn_id AND i.item_type='userMessage'
            ORDER BY i.rollout_ordinal DESC LIMIT 1)
        FROM thread_turns t WHERE t.thread_id=?1 ORDER BY t.rollout_ordinal DESC LIMIT 1",
                Some(id),
            )
            .map_err(|_| UNAVAILABLE)?;
        let Some([status, end, message, request]) = row.first() else {
            continue;
        };
        let time = end.parse().unwrap_or(head.updated);
        let status = Status::parse(status, now.saturating_sub(time));
        let project = head.project();
        let title = if card.title == project {
            task_name(&head.name, &head.title, request, &project)
        } else {
            card.title
        };
        let mut update = clean(message, 420);
        if update.is_empty() {
            update = match status {
                Status::Running => "正在处理，等待首条进度消息",
                Status::Failed => "本轮运行失败，请在 Codex 查看",
                Status::Stopped => "本轮已中断",
                _ => "本轮暂无进度消息",
            }
            .into()
        }
        result.push(Entry {
            group: card.group,
            title,
            project,
            time,
            status,
            update,
        });
    }
    result.sort_by_key(|e| (e.status != Status::Running, std::cmp::Reverse(e.time)));
    Ok(result)
}
pub fn examples() -> Vec<Entry> {
    let now = clock::now();
    [
        (
            "调整训练详情页布局",
            "dfacm-site",
            Status::Running,
            120,
            "正在核对不同屏幕宽度下，题目列表与侧栏之间的间距。",
        ),
        (
            "同步赛事日历",
            "dfacm-calendar",
            Status::Done,
            1900,
            "已核对开赛时间和报名截止时间，完成离线验证。",
        ),
        (
            "整理周赛题解",
            "study-notes",
            Status::Done,
            5200,
            "已整理两道题的思路和复杂度分析。",
        ),
    ]
    .into_iter()
    .map(|(title, project, status, age, update)| Entry {
        group: continuity::Group {
            id: project.into(),
            count: 1,
            choices: Vec::new(),
        },
        title: title.into(),
        project: project.into(),
        status,
        time: now - age,
        update: update.into(),
    })
    .collect()
}

#[derive(Default)]
pub struct Panel {
    pub open: bool,
    pub items: Vec<Entry>,
    pub scroll: usize,
    pub error: Option<&'static str>,
    last: Option<Instant>,
    pending: Option<Receiver<Snapshot>>,
}
impl Panel {
    pub fn running(&self) -> usize {
        self.items
            .iter()
            .filter(|e| e.status == Status::Running)
            .count()
    }
    pub fn loading(&self) -> bool {
        self.pending.is_some()
    }
    pub fn refresh(&mut self) {
        if self.loading() {
            return;
        }
        self.last = Some(Instant::now());
        let (send, receive) = mpsc::channel();
        self.pending = Some(receive);
        let _ = std::thread::Builder::new()
            .name("local-codex".into())
            .spawn(move || {
                let _ = send.send(home().ok_or(MISSING).and_then(|path| read(&path)));
            });
    }
    pub fn poll(&mut self, visible: usize, workspace_open: bool) -> bool {
        if !self.open && !workspace_open {
            return false;
        }
        if let Some(receiver) = &self.pending {
            let result = match receiver.try_recv() {
                Ok(v) => v,
                Err(TryRecvError::Disconnected) => Err(UNAVAILABLE),
                Err(TryRecvError::Empty) => return false,
            };
            self.pending = None;
            self.error = result.as_ref().err().copied();
            self.items = result.unwrap_or_default();
            self.scroll = self.scroll.min(self.items.len().saturating_sub(visible));
            return true;
        }
        if self.last.is_none_or(|t| t.elapsed() >= REFRESH) {
            self.refresh()
        }
        false
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn labels_and_titles() {
        assert_eq!(Status::parse("inProgress", 899), Status::Running);
        assert_eq!(Status::parse("inProgress", 900), Status::Quiet);
        assert_eq!(Status::parse("completed", 9999), Status::Done);
        assert_eq!(Status::parse("interrupted", 0), Status::Stopped);
        assert_eq!(Status::parse("failed", 0), Status::Failed);
        assert_eq!(Status::parse("other", 0), Status::Unknown);
        assert_eq!(
            task_name(
                "继续",
                "# Files mentioned by the user:\n## My request:\n",
                "修复首页",
                "new-chat-1"
            ),
            "修复首页"
        );
        assert_eq!(
            task_name("", "# Files mentioned by the user:", "", "project"),
            "project"
        );
        assert_eq!(clean("**正在**\n验证", 3), "正在…");
        assert!(!clean("token=example", 100).contains("example"));
    }
    #[test]
    fn missing_database_is_not_created() {
        let path = env::temp_dir().join("dfacm-codex-missing-db-1231.sqlite");
        assert!(Db::open(&path).is_err());
        assert!(!path.exists());
    }
    #[test]
    fn closed_panel_stops_polling_and_refresh_clamps_scroll() {
        let mut panel = Panel::default();
        assert!(!panel.poll(5, false));
        assert!(!panel.loading());
        panel.open = true;
        panel.scroll = 8;
        let (tx, rx) = mpsc::channel();
        panel.pending = Some(rx);
        tx.send(Ok(vec![])).unwrap();
        assert!(panel.poll(5, false));
        assert_eq!(panel.scroll, 0);
        assert!(panel.items.is_empty());
        assert!(!panel.loading());
    }
    #[test]
    #[ignore = "uses an isolated Python SQLite fixture via tests/codex_fixture.py"]
    fn codex_fixture() {
        let dir = PathBuf::from(env::var_os("DFACM_CODEX_FIXTURE").unwrap());
        let entries = read(&dir).unwrap();
        assert_eq!(entries.len(), 4);
        assert_eq!(entries[0].title, "测试当前任务");
        assert_eq!(entries[0].status, Status::Running);
        assert_eq!(entries[0].update, "正在核对");
        assert_eq!(entries[1].status, Status::Done);
        assert_eq!(entries[1].update, "已核对");
        assert_eq!(entries[2].status, Status::Failed);
        assert!(!entries[2].update.contains("上一轮"));
        assert_eq!(entries[3].status, Status::Quiet);
    }
    #[test]
    #[ignore = "reads local Codex state, prints counts only"]
    fn installed_codex() {
        let entries = read(&home().unwrap()).unwrap();
        assert!(!entries.is_empty());
        assert!(
            entries
                .iter()
                .all(|e| !e.title.is_empty() && !e.update.is_empty())
        );
        println!(
            "local tasks {}, running {}, continued {}",
            entries.len(),
            entries
                .iter()
                .filter(|e| e.status == Status::Running)
                .count(),
            entries.iter().filter(|e| e.group.count > 1).count()
        );
    }
}
