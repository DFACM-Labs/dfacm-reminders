//! One workspace for the running widget. All changes go through App on its UI thread.
mod host;
use crate::product::{self, Integration};
use crate::{App, Theme, calendar, clock, codex, github, model};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::VecDeque;
use windows_sys::Win32::Foundation::HWND;

pub use host::{activate_existing, close, show};

#[derive(Clone, Copy, Default, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Page {
    #[default]
    Tasks,
    Calendar,
    Github,
    Codex,
}
impl Page {
    fn integration(self) -> Integration {
        match self {
            Self::Tasks | Self::Calendar => Integration::Dfacm,
            Self::Github => Integration::Github,
            Self::Codex => Integration::Codex,
        }
    }
    fn home() -> Self {
        match product::current() {
            product::Product::Dfacm => Self::Tasks,
            product::Product::Reader => Self::Github,
            product::Product::Codex => Self::Codex,
        }
    }
}

#[derive(Default)]
pub struct Session {
    hwnd: HWND,
    browser: Option<host::Browser>,
    ready: bool,
    page: Page,
    commands: VecDeque<Command>,
    list_id: u32,
}
impl Session {
    pub fn switch_list(&mut self) {
        self.list_id = self.list_id.wrapping_add(1);
    }
    pub fn visible(&self) -> bool {
        !self.hwnd.is_null()
    }
    pub fn showing_calendar(&self) -> bool {
        self.visible() && self.page == Page::Calendar
    }
    pub fn reading_codex(&self) -> bool {
        self.visible() && self.page == Page::Codex
    }
    fn send(&self, value: Value) {
        if let Some(b) = &self.browser {
            b.send(value);
        }
    }
}

pub fn register(a: &mut App, demo: bool, show_main: bool) {
    host::register(a.hwnd, a.sample, demo);
    if a.sample {
        let now = clock::now();
        a.calendar.events = [
            ("蓝桥杯省赛模拟训练 · 第一场", 3, false),
            ("算法设计与编程挑战赛", 27, true),
            ("程序设计新生赛", 52, false),
            ("高校算法联赛 · 冬季赛", 79, true),
            ("蓝桥杯省赛模拟训练 · 第二场", 124, false),
        ]
        .into_iter()
        .enumerate()
        .map(|(i, (title, hours, deadline))| calendar::Event {
            key: format!("preview:{i}"),
            title: title.into(),
            at: (now / 3600 + hours) * 3600,
            deadline,
        })
        .collect();
        if show_main {
            for (i, hours) in [(0, 2), (1, 6), (2, 26)] {
                a.data.tasks[i].schedule(Some((now / 3600 + hours) * 3600));
            }
        }
    }
}

#[derive(Deserialize)]
struct Original {
    title: String,
    remind_at: Option<i64>,
}
#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Site {
    Workbench,
    Calendar,
    Home,
}
#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Destination {
    Action,
    Related,
    Original,
}
#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "camelCase")]
enum Command {
    #[cfg(test)]
    Report {
        step: String,
    },
    Ready,
    Rereview {
        id: String,
        #[serde(default)]
        mark: bool,
    },
    Integration {
        integration: Integration,
        enabled: bool,
    },
    Visit {
        page: Page,
    },
    Refresh,
    Save {
        list: u32,
        id: Option<String>,
        title: String,
        at: Option<String>,
        original: Option<Original>,
    },
    Toggle {
        list: u32,
        id: String,
        done: bool,
    },
    OpenTask {
        list: u32,
        id: String,
    },
    Delete {
        list: u32,
        id: String,
    },
    Undo,
    Import {
        list: u32,
        key: String,
    },
    Theme {
        theme: Theme,
    },
    Site {
        site: Site,
    },
    Mark {
        id: String,
        delay: bool,
    },
    OpenPr {
        id: String,
        link: Destination,
    },
}

const MISSING: &str = "清单已更新，请重新选择这项待办";
type Outcome = Result<&'static str, &'static str>;
fn task_index(data: &model::State, id: &str) -> Result<usize, &'static str> {
    data.tasks.iter().position(|t| t.id == id).ok_or(MISSING)
}
// Validate the entire form before changing anything. An untouched time (including
// a past alarm) keeps the exact seconds and its original notification flag.
fn save_task(
    data: &mut model::State,
    id: Option<String>,
    title: &str,
    at: Option<String>,
    original: Option<Original>,
    now: i64,
) -> Outcome {
    if title.trim().is_empty() || title.chars().count() > 120 {
        return Err("请填写 1 至 120 个字符的待办内容");
    }
    let alarm = match at.as_deref() {
        None => None,
        Some("") => Some(None),
        Some(value) => Some(Some(
            clock::parse_input(value, now).ok_or("请选择有效的未来时间")?,
        )),
    };
    let (i, message) = if let Some(id) = id {
        let i = task_index(data, &id)?;
        let t = &data.tasks[i];
        if original.is_none_or(|old| old.title != t.title || old.remind_at != t.remind_at) {
            return Err("这项待办已在别处修改，请关闭后重新编辑");
        }
        data.edit(i, title);
        (i, "已保存更改")
    } else {
        let i = data.pending();
        if !data.add(title) {
            return Err("请输入待办内容");
        }
        (i, "已添加待办")
    };
    if let Some(at) = alarm {
        data.tasks[i].schedule(at);
    }
    Ok(message)
}

fn group(g: &github::Panel, entry: &github::Entry) -> Value {
    let members: Vec<_> = g
        .members(entry)
        .iter()
        .map(|e| {
            json!({"id":e.id, "repo":e.repo, "number":e.number, "title":e.title,
            "label":e.label(), "body":e.body(), "detail":e.detail, "summary":e.summary,
            "reason":e.guide.as_ref().map(|v| &v.reason), "step":e.guide.as_ref().map(|v| &v.step),
            "checks":e.guide.as_ref().map(|v| &v.checks), "link":e.action_label(),
            "related":e.related(), "upstream":e.kind == github::Kind::Upstream,
            "actionable":e.actionable(), "marked":g.acknowledged(e), "alarm":g.alarm(e)})
        })
        .collect();
    json!({"items":members,"archived":entry.archived(),"label":g.row_info(entry),"first":entry.id})
}
fn github_data(g: &github::Panel, sample: bool) -> Value {
    let groups = g
        .groups(false)
        .into_iter()
        .chain(g.groups(true))
        .map(|e| group(g, e))
        .collect::<Vec<_>>();
    json!({"groups":groups,"initialPr":g.selected().map(|e| &e.id),"archive":g.archive,"pending":g.count(),"open":g.open_count(),"loading":g.loading(),
        "paused":g.paused(),"error":g.error,"partial":g.partial,"stale":g.stale,
        "installed":sample || g.installed,"synced":g.synced})
}
fn codex_data(panel: &codex::Panel) -> Value {
    let items = panel.items.iter().map(|e| json!({"id":e.group.id,"title":e.display_title(),
        "status":e.status.label(),"update":e.update,"project":e.project,"time":e.time,"count":e.group.count})).collect::<Vec<_>>();
    json!({"items":items,"error":panel.error,"loading":panel.loading()})
}
impl App {
    fn enter(&mut self, page: Page, refresh: bool) {
        if !self.enabled(page.integration()) {
            return;
        }
        self.workspace.page = page;
        if !self.workspace.reading_codex() && !self.codex.open {
            self.codex = codex::Panel::default();
        }
        match page {
            Page::Tasks if refresh && self.data.account.is_some() && !self.sync.busy() => {
                self.sync.now()
            }
            Page::Calendar if !self.sample => {
                self.calendar.fetch(refresh, self.layout().calendar_rows())
            }
            Page::Codex => self.load_codex(),
            Page::Github
                if self.path.is_some()
                    && (refresh
                        || (!self.github.paused()
                            && self.github.synced == 0
                            && self.github.error.is_none())) =>
            {
                self.github.refresh()
            }
            _ => (),
        }
    }
    // Never serialize State, Binding, drafts, or closed local-only panels into the view.
    pub(super) fn publish(&self) {
        if !self.workspace.ready {
            return;
        }
        let now = clock::now();
        let mut snapshot = json!({"type":"state","list":self.workspace.list_id,"page":self.workspace.page,"dark":self.dark,
            "theme":self.data.theme,"now":now,"sample":self.path.is_none(),"failed":self.failed,
            "bound":self.data.account.is_some(),"syncing":self.sync.busy(),"sync":self.sync.status,
            "syncFailed":self.sync.failed,"prCount":self.github.count(),"undo":!self.removed.is_empty(),
            "product":product::current(),"title":product::current().title(),"pages":self.data.integrations.pages(product::current()),
            "integrations":self.data.integrations,"dfacm":self.enabled(Integration::Dfacm)});
        match self.workspace.page {
            Page::Tasks => {
                snapshot["tasks"] = json!(
                    self.data
                        .tasks
                        .iter()
                        .map(|task| {
                            let mut value = json!(task);
                            value["canOpen"] = json!(task.contest_url().is_some());
                            value
                        })
                        .collect::<Vec<_>>()
                );
            }
            Page::Calendar => {
                let events = self
                    .calendar
                    .events
                    .iter()
                    .map(|e| {
                        json!({"key":e.key,"title":e.title,"kind":e.kind(),
                    "at":e.at,"alarm":e.alarm(now),"added":self.data.contains_event(&e.key)})
                    })
                    .collect::<Vec<_>>();
                snapshot["calendar"] = json!({"events":events,"loading":self.calendar.loading(),"error":self.calendar.error});
            }
            Page::Github => {
                snapshot["github"] = github_data(&self.github, self.path.is_none());
                snapshot["review"] = self.review.snapshot();
            }
            Page::Codex => snapshot["codex"] = codex_data(&self.codex),
        }
        self.workspace.send(snapshot);
    }
    fn command(&mut self, cmd: Command) -> Outcome {
        use Command::*;
        let required = match &cmd {
            Visit { page } => Some(page.integration()),
            Site { .. } | Save { .. } | Delete { .. } | Toggle { .. } | Import { .. } | Undo => {
                Some(crate::product::Integration::Dfacm)
            }
            OpenPr { .. } | Mark { .. } | Rereview { .. } => {
                Some(crate::product::Integration::Github)
            }
            _ => None,
        };
        if required.is_some_and(|feature| !self.enabled(feature)) {
            return Err("请先在联动设置中启用此功能");
        }
        match cmd {
            Rereview { id, mark } if self.workspace.page == Page::Github => {
                let entry = self.github.find(&id).ok_or("PR 已更新，请刷新后重试")?;
                self.review.start(
                    id,
                    entry.url(),
                    self.path
                        .as_ref()
                        .and_then(|p| p.parent())
                        .map(|p| p.to_owned()),
                    mark,
                )?;
                return Ok("");
            }
            Integration {
                integration,
                enabled,
            } => {
                if product::current().owns(integration) {
                    return Err("当前产品的主要功能保持启用");
                }
                if self.in_menu
                    || !self.edit.is_null()
                    || self.sync.pairing
                    || self.sync.busy()
                    || (integration == crate::product::Integration::Github
                        && (self.github.loading() || self.review.loading()))
                    || (integration == crate::product::Integration::Codex && self.codex.loading())
                    || (integration == crate::product::Integration::Dfacm
                        && self.calendar.loading())
                {
                    return Err("正在读取或编辑，请稍后更改联动");
                }
                let previous = self.data.integrations.clone();
                self.data.integrations.set(integration, enabled);
                if let Some(path) = &self.path
                    && model::save(path, &self.data).is_err()
                {
                    self.data.integrations = previous;
                    return Err("联动设置保存失败，已保留原设置");
                }
                match integration {
                    crate::product::Integration::Github => {
                        self.review = crate::review::Panel::default();
                        self.github = if enabled {
                            github::Panel::new(self.path.as_deref())
                        } else {
                            github::Panel::default()
                        }
                    }
                    crate::product::Integration::Codex => self.codex = codex::Panel::default(),
                    crate::product::Integration::Dfacm if !enabled => {
                        self.calendar = calendar::Calendar::default();
                        self.sync = crate::account::Sync::default();
                        self.notifications.hide(self.hwnd);
                    }
                    _ => (),
                }
                self.home_tile();
                if !self.enabled(self.workspace.page.integration()) {
                    self.workspace.page = Page::home();
                }
                self.paint();
                return Ok(if enabled {
                    "已启用联动"
                } else {
                    "已关闭联动"
                });
            }
            #[cfg(test)]
            Report { step } => {
                unsafe {
                    windows_sys::Win32::UI::WindowsAndMessaging::SetWindowTextW(
                        self.workspace.hwnd,
                        crate::wide(&step).as_ptr(),
                    );
                }
                return Ok("");
            }
            Ready => {
                self.workspace.ready = true;
                self.enter(self.workspace.page, false);
                return Ok("");
            }
            Visit { page } => {
                self.enter(page, false);
                return Ok("");
            }
            Refresh => {
                self.enter(self.workspace.page, true);
                return Ok("");
            }
            Site { site } => {
                host::open(
                    self.workspace.hwnd,
                    match site {
                        self::Site::Calendar => "https://dfacm.xyz/calendar",
                        self::Site::Workbench => "https://dfacm.xyz/workbench#reminders",
                        self::Site::Home => "https://dfacm.xyz/",
                    },
                )?;
                return Ok("");
            }
            OpenPr { id, link } if self.workspace.page == Page::Github => {
                let url = self
                    .github
                    .find(&id)
                    .and_then(|e| {
                        e.link(match link {
                            Destination::Original => github::Link::Original,
                            Destination::Action => github::Link::Action,
                            Destination::Related => github::Link::Related,
                        })
                    })
                    .ok_or("PR 已更新，请重新选择")?;
                host::open(self.workspace.hwnd, &url)?;
                return Ok("");
            }
            Mark { id, delay } if self.workspace.page == Page::Github => {
                if self
                    .github
                    .find(&id)
                    .is_none_or(|e| !e.actionable() || e.archived())
                {
                    return Err("PR 已更新，请重新选择");
                }
                self.github.mark_by_id(&id, delay);
                self.paint();
                return Ok("");
            }
            _ => (),
        }
        if let Save { list, .. }
        | Delete { list, .. }
        | Toggle { list, .. }
        | Import { list, .. }
        | OpenTask { list, .. } = &cmd
            && *list != self.workspace.list_id
        {
            return Err("已切换清单，请重新确认要操作的待办");
        }
        if !self.edit.is_null() || self.in_menu || self.sync.pairing {
            return Err("请先完成磁贴上的操作");
        }
        let msg = match cmd {
            Theme { theme } => {
                self.data.theme = theme;
                self.dark = self.actual_dark();
                ""
            }
            Import { key, .. } if self.workspace.showing_calendar() => {
                if self.calendar.loading() || self.calendar.error.is_some() {
                    return Err("请先刷新日历");
                }
                let e = self
                    .calendar
                    .events
                    .iter()
                    .find(|e| e.key == key)
                    .ok_or("赛程已更新，请重新选择")?;
                if !self.data.import(e, clock::now()) {
                    return Err("该赛事已添加或时间已过");
                }
                self.scroll = self.data.pending().saturating_sub(self.layout().rows);
                "已加入待办"
            }
            _ if self.workspace.page != Page::Tasks => return Err("请返回待办页操作"),
            OpenTask { id, .. } => {
                let i = task_index(&self.data, &id)?;
                let url = self.data.tasks[i]
                    .contest_url()
                    .ok_or("这条待办没有比赛链接")?;
                host::open(self.workspace.hwnd, &url)?;
                return Ok("");
            }
            Save {
                id,
                title,
                at,
                original,
                ..
            } => {
                let new = id.is_none();
                let msg = save_task(&mut self.data, id, &title, at, original, clock::now())?;
                if new {
                    self.scroll = self.data.pending().saturating_sub(self.layout().rows);
                }
                msg
            }
            Toggle { id, done, .. } => {
                let i = task_index(&self.data, &id)?;
                if self.data.tasks[i].done != done {
                    self.data.toggle(i);
                }
                ""
            }
            Delete { id, .. } => {
                let i = task_index(&self.data, &id)?;
                self.removed = self.data.remove(Some(i));
                "已删除待办"
            }
            Undo if !self.removed.is_empty() => {
                self.data.restore(std::mem::take(&mut self.removed));
                "已撤销删除"
            }
            _ => return Err("当前操作不可用"),
        };
        self.stop_motion();
        self.commit();
        Ok(msg)
    }
    fn dispatch(&mut self, cmd: Command) {
        let form = matches!(cmd, Command::Save { .. });
        let changes_list = matches!(
            cmd,
            Command::Save { .. }
                | Command::Delete { .. }
                | Command::Toggle { .. }
                | Command::Import { .. }
                | Command::Undo
                | Command::Theme { .. }
        );
        let outcome = self.command(cmd);
        // commit() already publishes successful changes to both windows.
        if !changes_list || outcome.is_err() {
            self.publish();
        }
        if form || !matches!(outcome, Ok("")) {
            self.workspace
                .send(json!({"type":"feedback","form":form,"ok":outcome.is_ok(),
                "text":outcome.unwrap_or_else(|err|err)}));
        }
    }
}

#[cfg(test)]
mod tests;
