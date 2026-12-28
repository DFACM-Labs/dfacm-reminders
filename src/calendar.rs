//! On-demand read-only fetch without credentials or cookies.
use crate::clock;
use serde::Deserialize;
use std::{
    sync::mpsc::{self, Receiver},
    time::Instant,
};
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Event {
    pub key: String,
    pub title: String,
    pub at: i64,
    pub deadline: bool,
}
impl Event {
    pub fn kind(&self) -> &'static str {
        if self.deadline {
            "报名截止"
        } else {
            "开赛"
        }
    }
    pub fn alarm(&self, now: i64) -> i64 {
        let t = self.at - if self.deadline { 3600 } else { 900 };
        if t > now { t } else { self.at }
    }
}
#[derive(Deserialize)]
struct Feed {
    ok: bool,
    events: Vec<Record>,
}
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Record {
    id: String,
    name: String,
    registration: String,
    reg_deadline: Option<String>,
    start: Option<String>,
    date_unknown: bool,
    approx: bool,
    all_day: bool,
}
type Fetch = Result<Vec<Event>, String>;
fn parse(bytes: &[u8], now: i64) -> Fetch {
    let feed: Feed = serde_json::from_slice(bytes).map_err(|_| "日历格式有变化".to_owned())?;
    if !feed.ok {
        return Err("日历暂时不可用".to_owned());
    }
    let mut events = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for e in feed.events {
        if e.id.trim().is_empty() || e.id.len() > 256 || e.name.trim().is_empty() {
            continue;
        }
        let title = e.name.split_whitespace().collect::<Vec<_>>().join(" ");
        for (deadline, time, eligible) in [
            (true, e.reg_deadline, e.registration == "open"),
            (false, e.start, !e.date_unknown && !e.approx && !e.all_day),
        ] {
            if !eligible {
                continue;
            }
            let Some(at) = time.as_deref().and_then(clock::iso).filter(|&t| t > now) else {
                continue;
            };
            let key = format!("{}:{}", if deadline { "reg" } else { "start" }, e.id);
            if seen.insert(key.clone()) {
                events.push(Event {
                    key,
                    title: title.chars().take(160).collect(),
                    at,
                    deadline,
                });
            }
        }
    }
    events.sort_by_key(|e| e.at);
    Ok(events)
}
fn request() -> Fetch {
    let (status, data) = crate::http::request("/calendar/data", None)?;
    if status != 200 {
        return Err(format!("日历服务返回 {status}"));
    }
    parse(&data, clock::now())
}
#[derive(Default)]
pub struct Calendar {
    pub open: bool,
    pub events: Vec<Event>,
    pub scroll: usize,
    pub error: Option<String>,
    receiver: Option<Receiver<Fetch>>,
    fetched: Option<Instant>,
}
impl Calendar {
    pub fn expire(&mut self, now: i64, rows: usize) {
        self.events.retain(|e| e.at > now);
        self.scroll = self.scroll.min(self.events.len().saturating_sub(rows));
    }
    pub fn loading(&self) -> bool {
        self.receiver.is_some()
    }
    pub fn fetch(&mut self, refresh: bool, rows: usize) {
        self.expire(clock::now(), rows);
        if self.loading()
            || (!refresh
                && self.error.is_none()
                && self.fetched.is_some_and(|t| t.elapsed().as_secs() < 300))
        {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.receiver = Some(rx);
        self.error = None;
        std::thread::spawn(move || {
            let _ = tx.send(request());
        });
    }
    pub fn poll(&mut self) -> bool {
        let Some(rx) = &self.receiver else {
            return false;
        };
        let result = match rx.try_recv() {
            Ok(r) => r,
            Err(mpsc::TryRecvError::Empty) => return false,
            Err(_) => Err("读取中断".into()),
        };
        self.receiver = None;
        match result {
            Ok(v) => {
                self.events = v;
                self.fetched = Some(Instant::now());
                self.scroll = 0;
            }
            Err(msg) => self.error = Some(msg),
        }
        true
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn explicit_times_only() {
        let input=br#"{"ok":true,"events":[{"id":"a","name":"Round A","registration":"pending","regDeadline":"2028-01-01T03:00:00Z","start":"2028-01-01T03:10:00Z"},{"id":"a","name":"Round A","start":"2028-01-01T03:10:00Z"},{"id":"b","name":"Round B","registration":"open","regDeadline":"2028-01-01T02:00:00Z","approx":true,"start":"2028-01-02T00:00:00Z"},{"id":"c","name":"Round C","start":"2000-01-01T00:00:00Z"}]}"#;
        let now = clock::iso("2028-01-01T00:00:00Z").unwrap();
        let e = parse(input, now).unwrap();
        assert_eq!(e.len(), 2);
        assert!(e[0].deadline);
        assert_eq!(e[0].alarm(now), now + 3600);
        assert_eq!(e[1].key, "start:a");
        assert_eq!(e[1].alarm(e[1].at - 10), e[1].at);
    }
    #[test]
    fn invalid_feed() {
        assert!(parse(b"{}", 0).is_err());
        assert!(parse(b"<html>", 0).is_err());
    }
    #[test]
    #[ignore = "requires access to DFACM"]
    fn live_calendar() {
        let list = request().unwrap();
        println!("{} events, first {:?}", list.len(), list.first());
        assert!(list.iter().all(|e| e.at > clock::now()));
    }
}
