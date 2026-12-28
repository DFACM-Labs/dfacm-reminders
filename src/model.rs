use crate::calendar::Event;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{self, Write},
    os::windows::ffi::OsStrExt,
    path::Path,
};
use windows_sys::Win32::Storage::FileSystem::{
    MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH, MoveFileExW,
};

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct Task {
    #[serde(default = "crate::device::id")]
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub done: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remind_at: Option<i64>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub notified: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub event_key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub event_at: Option<i64>,
}
impl Task {
    pub fn contest_url(&self) -> Option<String> {
        let (domain, id) = self
            .event_key
            .as_deref()?
            .strip_prefix("contest:")?
            .split_once(':')?;
        if domain.is_empty()
            || domain.len() > 128
            || !domain
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
            || id.len() != 24
            || !id.bytes().all(|c| c.is_ascii_hexdigit())
        {
            return None;
        }
        Some(if domain == "system" {
            format!("https://dfacm.xyz/contest/{id}")
        } else {
            format!("https://dfacm.xyz/d/{domain}/contest/{id}")
        })
    }
    pub fn schedule(&mut self, at: Option<i64>) {
        self.remind_at = at;
        self.notified = false;
    }
    pub fn due(&self, now: i64) -> bool {
        !self.done && !self.notified && self.remind_at.is_some_and(|t| t <= now)
    }
}
pub type Removed = Vec<(usize, Task)>;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default)]
pub struct State {
    pub version: u32,
    pub tasks: Vec<Task>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub account: Option<crate::account::Binding>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub unsent: Vec<crate::account::Draft>,
    pub position: Option<(i32, i32)>,
    pub theme: Theme,
    pub compact: bool,
    pub glass: bool,
    pub integrations: crate::product::Integrations,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

impl Default for State {
    fn default() -> Self {
        Self {
            version: 1,
            tasks: vec![],
            account: None,
            unsent: vec![],
            position: None,
            theme: Theme::System,
            compact: true,
            glass: true,
            integrations: crate::product::Integrations::default(),
        }
    }
}

impl State {
    fn normalize(input: &str) -> String {
        input
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .chars()
            .take(120)
            .collect()
    }
    pub fn add(&mut self, input: &str) -> bool {
        let title = Self::normalize(input);
        if title.is_empty() {
            return false;
        }
        let i = self
            .tasks
            .iter()
            .position(|t| t.done)
            .unwrap_or(self.tasks.len());
        self.tasks.insert(
            i,
            Task {
                id: crate::device::id(),
                title,
                done: false,
                remind_at: None,
                notified: false,
                event_key: None,
                event_at: None,
            },
        );
        true
    }
    pub fn contains_event(&self, key: &str) -> bool {
        self.tasks
            .iter()
            .any(|t| t.event_key.as_deref() == Some(key))
    }
    pub fn import(&mut self, event: &Event, now: i64) -> bool {
        if event.at <= now || self.contains_event(&event.key) {
            return false;
        }
        let pos = self.pending();
        if !self.add(&format!("{} · {}", event.kind(), event.title)) {
            return false;
        }
        let t = &mut self.tasks[pos];
        t.event_key = Some(event.key.clone());
        t.event_at = Some(event.at);
        t.schedule(Some(event.alarm(now)));
        true
    }
    pub fn remove(&mut self, index: Option<usize>) -> Removed {
        let mut removed = Vec::new();
        for i in (0..self.tasks.len()).rev() {
            if index.map_or(self.tasks[i].done, |n| n == i) {
                removed.push((i, self.tasks.remove(i)));
            }
        }
        removed.reverse();
        removed
    }
    pub fn restore(&mut self, removed: Removed) {
        for (i, t) in removed {
            if self.tasks.iter().any(|item| item.id == t.id)
                || t.event_key
                    .as_ref()
                    .is_some_and(|key| self.contains_event(key))
            {
                continue;
            }
            self.tasks.insert(i.min(self.tasks.len()), t);
        }
        self.tasks.sort_by_key(|t| t.done);
    }
    pub fn edit(&mut self, index: usize, input: &str) -> bool {
        let title = Self::normalize(input);
        if title.is_empty() {
            return false;
        }
        if let Some(t) = self.tasks.get_mut(index) {
            t.title = title;
            return true;
        }
        false
    }
    pub fn pending(&self) -> usize {
        self.tasks.iter().filter(|t| !t.done).count()
    }
    pub fn toggle(&mut self, i: usize) {
        if i >= self.tasks.len() {
            return;
        }
        let mut task = self.tasks.remove(i);
        task.done = !task.done;
        let to = if task.done {
            self.tasks.len()
        } else {
            self.pending()
        };
        self.tasks.insert(to, task);
    }
    pub fn demo() -> Self {
        let mut s = Self::default();
        for title in [
            "整理这周的训练题单",
            "更新 DFACM 赛事日历",
            "复盘周赛的两道题",
            "同步集训队安排",
        ] {
            s.add(title);
        }
        s.toggle(3);
        s
    }
}

pub fn load(path: &Path) -> io::Result<State> {
    match fs::read(path) {
        Ok(bytes) => {
            let mut s: State = serde_json::from_slice(&bytes)?;
            if !matches!(s.version, 1 | 2) {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "数据版本不受支持",
                ));
            }
            s.tasks.sort_by_key(|t| t.done);
            Ok(s)
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(State::default()),
        Err(e) => Err(e),
    }
}

pub fn save(path: &Path, s: &State) -> io::Result<()> {
    save_json(path, s)
}
pub fn save_json(path: &Path, s: &impl Serialize) -> io::Result<()> {
    let utf16 = |p: &Path| {
        p.as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect::<Vec<_>>()
    };
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    fs::create_dir_all(parent)?;
    let tmp = path.with_extension("json.tmp");
    let mut file = fs::File::create(&tmp)?;
    serde_json::to_writer_pretty(&mut file, s)?;
    file.write_all(b"\n")?;
    file.sync_all()?;
    drop(file);
    if unsafe {
        MoveFileExW(
            utf16(&tmp).as_ptr(),
            utf16(path).as_ptr(),
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
        )
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn existing_contest_tasks_open_their_original_contest_after_completion_or_rename() {
        let mut task: Task = serde_json::from_str(
            r#"{"title":"参加比赛","done":true,"event_key":"contest:system:6b316919791d4154ab1fdfca"}"#,
        ).unwrap();
        assert_eq!(
            task.contest_url().as_deref(),
            Some("https://dfacm.xyz/contest/6b316919791d4154ab1fdfca")
        );
        task.title = "自定义比赛名称".into();
        task.event_key = Some("contest:school-team:6b316919791d4154ab1fdfca".into());
        assert_eq!(
            task.contest_url().as_deref(),
            Some("https://dfacm.xyz/d/school-team/contest/6b316919791d4154ab1fdfca")
        );
    }
    #[test]
    fn ordinary_tasks_and_invalid_event_keys_have_no_contest_link() {
        let mut state = State::demo();
        let task = &mut state.tasks[0];
        assert!(task.contest_url().is_none());
        for key in [
            "start:ai-tianchi-532515",
            "contest::6b316919791d4154ab1fdfca",
            "contest:../other:6b316919791d4154ab1fdfca",
            "contest:system:invalid",
            "contest:system:6b316919791d4154ab1fdfca/extra",
            "https://example.com/",
        ] {
            task.event_key = Some(key.into());
            assert!(task.contest_url().is_none(), "{key}");
        }
    }
    #[test]
    fn first_run_is_compact_and_contains_no_demo_tasks() {
        let s = State::default();
        assert!(s.compact && s.tasks.is_empty() && s.position.is_none());
        assert_eq!(s.theme, Theme::System);
        assert_eq!(State::normalize(&"汉".repeat(130)).chars().count(), 120);
    }
    #[test]
    fn add_toggle_and_reopen() {
        let mut s = State::default();
        assert!(!s.add(" "));
        assert!(s.add("  中文   待办  "));
        assert!(s.add("第二条"));
        s.toggle(0);
        assert_eq!(s.pending(), 1);
        assert_eq!(s.tasks[1].title, "中文 待办");
        s.add("第三条");
        assert!(s.tasks[2].done);
        s.toggle(2);
        assert_eq!(s.pending(), 3);
    }
    #[test]
    fn edit_preserves_completion_and_rejects_blank() {
        let mut s = State::demo();
        assert!(s.edit(3, "  发送题单  "));
        assert!(s.tasks[3].done);
        assert!(!s.edit(3, "  "));
        assert!(!s.edit(99, "xxx"));
        assert_eq!(s.tasks[3].title, "发送题单");
    }
    #[test]
    fn legacy_format_and_alarm_persistence() {
        let mut s: State =
            serde_json::from_str(r#"{"version":1,"tasks":[{"title":"待办","done":false}]}"#)
                .unwrap();
        assert!(s.glass && !s.tasks[0].due(11));
        s.tasks[0].schedule(Some(11));
        assert!(!s.tasks[0].due(10));
        assert!(s.tasks[0].due(11));
        s.toggle(0);
        assert!(!s.tasks[0].due(12));
        s.toggle(0);
        s.tasks[0].notified = true;
        let mut next: State = serde_json::from_slice(&serde_json::to_vec(&s).unwrap()).unwrap();
        assert!(!next.tasks[0].due(12));
        next.tasks[0].schedule(Some(15));
        assert!(next.tasks[0].due(16));
        next.tasks[0].schedule(None);
        assert!(!next.tasks[0].due(20));
    }
    #[test]
    fn event_types_distinct_and_deduplicated() {
        let mut s = State::default();
        let mut e = Event {
            key: "start:x".into(),
            title: "比赛".into(),
            at: 10000,
            deadline: false,
        };
        assert!(!s.import(&e, 10000));
        assert!(s.import(&e, 0));
        s.toggle(0);
        assert!(!s.import(&e, 0));
        e.deadline = true;
        e.key = "reg:x".into();
        assert!(s.import(&e, 0));
        assert_eq!(s.tasks[0].remind_at, Some(6400));
        assert_eq!(s.tasks[1].remind_at, Some(9100));
        let removed = s.remove(Some(0));
        s.import(&e, 0);
        s.restore(removed);
        assert_eq!(s.tasks.len(), 2);
    }
    #[test]
    fn undo_restores_deleted_items_without_losing_changes() {
        let mut s = State::demo();
        let removed = s.remove(Some(0));
        s.toggle(0);
        s.restore(removed);
        assert_eq!(s.tasks[0].title, "整理这周的训练题单");
        let removed = s.remove(None);
        assert_eq!(s.tasks.len(), 2);
        s.add("保留");
        s.restore(removed);
        assert_eq!(s.tasks.len(), 5);
        assert_eq!(s.tasks[2].title, "保留");
        assert!(s.tasks[3].done);
    }
    #[test]
    fn save_replace_and_validate() {
        let path = std::env::temp_dir()
            .join(format!("dfacm-test-{}", std::process::id()))
            .join("s.json");
        let mut s = State::demo();
        s.position = Some((-450, 220));
        save(&path, &s).unwrap();
        s.toggle(0);
        save(&path, &s).unwrap();
        let result = load(&path).unwrap();
        assert_eq!(result.pending(), 2);
        assert_eq!(result.position, Some((-450, 220)));
        fs::write(&path, b"{").unwrap();
        assert!(load(&path).is_err());
        fs::remove_file(&path).unwrap();
        fs::remove_dir(path.parent().unwrap()).unwrap();
    }
}
