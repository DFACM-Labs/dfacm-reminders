//! Link task cards, never edit, create or archive Codex conversations.
use super::{Db, UNAVAILABLE, clean, task_name};
use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
};

type Links = HashMap<String, String>;
#[derive(Debug, Default)]
pub(super) struct Thread {
    pub id: String,
    pub name: String,
    pub title: String,
    pub cwd: String,
    pub created: i64,
    pub updated: i64,
    pub archived: Option<i64>,
    pub first: String,
}
impl Thread {
    pub fn project(&self) -> String {
        Path::new(&self.cwd)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("Codex")
            .to_owned()
    }
    fn label(&self) -> String {
        task_name(&self.name, &self.title, &self.first, &self.project())
    }
    fn opening(&self) -> String {
        [&self.first, &self.title, &self.name]
            .into_iter()
            .map(|s| clean(s, 512))
            .find(|s| !s.is_empty())
            .unwrap_or_default()
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Target {
    pub id: String,
    pub label: String,
}
#[derive(Default, Debug, PartialEq)]
pub struct Group {
    pub id: String,
    pub count: usize,
    pub choices: Vec<Target>,
}

fn infer<'a>(current: &Thread, older: &'a [Thread]) -> Option<&'a Thread> {
    let opening = current.opening();
    let continuation = [
        "继续",
        "接着",
        "接上",
        "续接",
        "延续",
        "接续",
        "承接",
        "恢复上次",
        "从上次",
        "从上一个",
        "沿用上次",
        "请继续",
        "帮我继续",
        "接着上次",
        "resume ",
        "continue ",
    ]
    .iter()
    .any(|p| opening.starts_with(p));
    let screenshot = opening.is_empty() && current.title.starts_with("# Files mentioned");
    if !continuation && !screenshot {
        return None;
    }
    let candidates: Vec<_> = older
        .iter()
        .filter(|t| t.created < current.created)
        .collect();
    // A specific older thread ID in a continuation request is unambiguous.
    if continuation
        && let Some(t) = candidates
            .iter()
            .find(|t| t.id.len() >= 20 && opening.contains(&t.id))
    {
        return Some(*t);
    }
    let same = |t: &&Thread| !current.cwd.is_empty() && t.cwd.eq_ignore_ascii_case(&current.cwd);
    let nearby: Vec<_> = candidates
        .iter()
        .copied()
        .filter(|t| {
            t.archived
                .is_some_and(|a| a.abs_diff(current.created) <= 45)
        })
        .collect();
    let nearby_same: Vec<_> = nearby.iter().copied().filter(same).collect();
    if let [t] = nearby_same.as_slice() {
        return Some(*t);
    }
    if screenshot {
        return None;
    }
    if let [t] = nearby.as_slice()
        && matches!(
            opening.as_str(),
            "继续" | "继续干" | "继续吧" | "接着做" | "继续做" | "继续上次的任务"
        )
    {
        return Some(*t);
    }
    let recent: Vec<_> = candidates
        .into_iter()
        .filter(same)
        .filter(|t| t.archived.unwrap_or(t.updated).abs_diff(current.created) <= 86400)
        .collect();
    if let [t] = recent.as_slice()
        && (matches!(
            opening.as_str(),
            "继续" | "继续干" | "继续吧" | "继续做" | "接着做"
        ) || opening.contains("上次")
            || opening.contains("上个会话")
            || opening.contains("上一")
            || opening.contains(&t.label()))
    {
        return Some(*t);
    }
    None
}
fn path() -> Option<PathBuf> {
    std::env::var_os("DFACM_REMINDERS_DATA")
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("LOCALAPPDATA")
                .map(|base| PathBuf::from(base).join(r"DFACM\Reminders\tasks.json"))
        })
        .map(|p| p.with_file_name("codex-links.json"))
}
fn load() -> std::io::Result<Links> {
    let p = path().ok_or(std::io::ErrorKind::NotFound)?;
    match std::fs::read(p) {
        Ok(bytes) => Ok(serde_json::from_slice(&bytes)?),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Links::new()),
        Err(e) => Err(e),
    }
}
pub fn save(id: &str, previous: &str) -> std::io::Result<()> {
    let mut links = load()?;
    links.insert(id.into(), previous.into()); // Empty means explicitly keep this task separate.
    crate::model::save_json(&path().ok_or(std::io::ErrorKind::NotFound)?, &links)
}

pub(super) fn threads(db: &Db) -> Result<Vec<Thread>, &'static str> {
    let rows=db.rows::<9>(c"SELECT id,substr(name,1,200),substr(title,1,2048),cwd,created_at,updated_at,archived,archived_at,substr(first_user_message,1,2048)
        FROM threads WHERE source IN ('vscode','cli') AND agent_role IS NULL ORDER BY created_at,id",None).map_err(|_|UNAVAILABLE)?;
    rows.into_iter()
        .map(|[id, name, title, cwd, start, end, archived, at, first]| {
            let updated = end.parse().map_err(|_| UNAVAILABLE)?;
            Ok(Thread {
                id,
                name,
                title,
                cwd,
                created: start.parse().map_err(|_| UNAVAILABLE)?,
                updated,
                archived: (archived == "1").then(|| at.parse().unwrap_or(updated)),
                first,
            })
        })
        .collect()
}
pub(super) struct Card<'a> {
    pub head: &'a Thread,
    pub title: String,
    pub group: Group,
}
pub(super) fn cards(threads: &[Thread]) -> Vec<Card<'_>> {
    group(threads, &load().unwrap_or_default())
}
fn group<'a>(threads: &'a [Thread], links: &Links) -> Vec<Card<'a>> {
    // Links always point backwards, including manual choices. No cycles are possible.
    let mut roots = Vec::new();
    let mut counts = vec![0; threads.len()];
    let mut heads = HashMap::new();
    let mut positions = HashMap::new();
    for (i, t) in threads.iter().enumerate() {
        let previous = match links.get(&t.id) {
            Some(id) => positions.get(id.as_str()).copied(),
            None => {
                infer(t, &threads[..i]).and_then(|prev| positions.get(prev.id.as_str()).copied())
            }
        };
        let root = previous.map_or(i, |j: usize| roots[j]);
        roots.push(root);
        counts[root] += 1;
        positions.insert(t.id.as_str(), i);
        if t.archived.is_none() {
            heads.insert(root, i);
        }
    }
    let mut heads: Vec<_> = heads.into_iter().collect();
    heads.sort_by_key(|&(_, i)| std::cmp::Reverse(threads[i].updated));
    heads
        .into_iter()
        .take(24)
        .map(|(root, i)| {
            let head = &threads[i];
            let mut seen = HashSet::new();
            let choices = (0..i)
                .rev()
                .filter(|&j| roots[j] != root && seen.insert(roots[j]))
                .take(16)
                .map(|j| {
                    let prior = &threads[j];
                    let label = threads[roots[j]].label();
                    let short: String = label.chars().take(24).collect();
                    Target {
                        id: prior.id.clone(),
                        label: format!(
                            "{}  ·  {}",
                            short,
                            crate::clock::input_string(prior.created)
                        ),
                    }
                })
                .collect();
            let mut title = threads[root].label();
            if title == threads[root].project() {
                title = head.label();
            }
            Card {
                head,
                title,
                group: Group {
                    id: head.id.clone(),
                    count: counts[root],
                    choices,
                },
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn thread(id: &str, title: &str, time: i64) -> Thread {
        Thread {
            id: id.into(),
            title: title.into(),
            created: time,
            updated: time,
            cwd: "demo".into(),
            ..Default::default()
        }
    }
    #[test]
    fn continuation_keeps_one_card_and_newest_progress() {
        let mut list = [
            thread("a", "调整日历布局", 100),
            thread("b", "继续", 200),
            thread("c", "接着上次做", 300),
        ];
        let empty = Links::new();
        let cards = group(&list[..2], &empty);
        assert_eq!(cards.len(), 1);
        assert_eq!(cards[0].title, "调整日历布局");
        assert_eq!(cards[0].head.id, "b");
        list[0].archived = Some(201);
        list[1].archived = Some(301);
        let cards = group(&list, &empty);
        assert_eq!(cards.len(), 1);
        assert_eq!(cards[0].group.count, 3);
        assert_eq!(cards[0].title, "调整日历布局");
        assert_eq!(cards[0].head.id, "c");
    }
    #[test]
    fn separate_tasks_and_ambiguous_continue_are_independent() {
        let list = [
            thread("a", "首页", 100),
            thread("b", "日历", 200),
            thread("c", "继续", 300),
        ];
        assert_eq!(group(&list, &Links::new()).len(), 3);
        let linked = Links::from([("c".into(), "b".into())]);
        let cards = group(&list, &linked);
        assert_eq!(cards.len(), 2);
        assert_eq!(cards[0].title, "日历");
        assert_eq!(
            group(&list, &Links::from([("c".into(), String::new())])).len(),
            3
        );
    }
    #[test]
    fn screenshot_and_archive_near_each_other_can_be_split() {
        let mut list = [
            thread("a", "配对码", 100),
            thread("b", "# Files mentioned by the user:", 200),
        ];
        list[0].archived = Some(202);
        assert_eq!(group(&list, &Links::new())[0].group.count, 2);
        assert_eq!(
            group(&list, &Links::from([("b".into(), String::new())]))[0]
                .group
                .count,
            1
        );
        list[1].cwd = "another".into();
        assert_eq!(group(&list, &Links::new())[0].group.count, 1);
    }
}
