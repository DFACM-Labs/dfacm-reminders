#![allow(unsafe_op_in_unsafe_fn)]
mod account;
mod calendar;
mod clock;
mod codex;
mod device;
mod draw;
mod github;
mod glass;
mod http;
mod model;
mod notify;
pub mod product;
mod review;
mod startup;
mod tips;
mod workspace;

use draw::{Art, Layout, View, W};
use model::{State, Theme};
use std::{
    cell::RefCell,
    ffi::c_void,
    path::PathBuf,
    ptr::{null, null_mut},
    time::Instant,
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::{Gdi::*, GdiPlus::*},
    System::{LibraryLoader::GetModuleHandleW, Threading::CreateMutexW},
    UI::{
        Controls::{EM_SETLIMITTEXT, EM_SETSEL},
        HiDpi::*,
        Input::{Ime::*, KeyboardAndMouse::*},
        Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass, ShellExecuteW},
        WindowsAndMessaging::*,
    },
};

const SUBMIT: u32 = WM_APP + 1;
const CANCEL: u32 = WM_APP + 2;
const EDIT_LOST: u32 = WM_APP + 3;
const OPEN_WORKSPACE: u32 = WM_APP + 4;
const SHELL_MS: u32 = 350;
const MENU_LIGHT: usize = 101;
const MENU_DARK: usize = 102;
const MENU_SYSTEM: usize = 103;
const MENU_CLEAR: usize = 104;
const MENU_EXIT: usize = 105;
const MENU_ADD: usize = 106;
const MENU_DELETE: usize = 107;
const MENU_EDIT: usize = 108;
const MENU_COMPACT: usize = 109;
const MENU_LARGE: usize = 110;
const MENU_TIME: usize = 111;
const MENU_SOON: usize = 112;
const MENU_UNSET: usize = 113;
const MENU_CALENDAR: usize = 114;
const MENU_GLASS: usize = 115;
const MENU_UNDO: usize = 116;
const MENU_REFRESH: usize = 117;
const MENU_STARTUP: usize = 118;
const MENU_WORKBENCH: usize = 119;
const MENU_PAIR: usize = 120;
const MENU_SYNC: usize = 121;
const MENU_IMPORT: usize = 122;
const MENU_UNBIND: usize = 123;
const MENU_CODEX: usize = 124;
const MENU_CODEX_REFRESH: usize = 125;
const MENU_CODEX_SPLIT: usize = 126;
const MENU_GITHUB: usize = 127;
const MENU_GH_REFRESH: usize = 128;
const MENU_GH_PAUSE: usize = 129;
const MENU_GH_ACK: usize = 130;
const MENU_GH_AI: usize = 131;
const MENU_GH_ALARM: usize = 132;
const MENU_GH_LINK: usize = 133;
const MENU_GH_ARCHIVE: usize = 134;
const MENU_GH_RELATED: usize = 135;
const MENU_MAIN: usize = 136;
const MENU_CODEX_LINK: usize = 300;

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
fn signed(l: LPARAM) -> (i32, i32) {
    (l as i16 as i32, (l >> 16) as i16 as i32)
}
fn rect(hwnd: HWND) -> RECT {
    unsafe {
        let mut r = std::mem::zeroed::<RECT>();
        GetWindowRect(hwnd, &mut r);
        r
    }
}
fn popup(hwnd: HWND, body: &str) {
    unsafe {
        MessageBoxW(
            hwnd,
            wide(body).as_ptr(),
            wide(product::current().title()).as_ptr(),
            MB_ICONWARNING | MB_OK,
        );
    }
}
fn has_arg(s: &str) -> bool {
    std::env::args_os().any(|a| a == s)
}

struct App {
    hwnd: HWND,
    workspace: workspace::Session,
    edit: HWND,
    font: HFONT,
    edit_brush: HBRUSH,
    editing_row: Option<usize>,
    setting_time: bool,
    time_error: bool,
    calendar: calendar::Calendar,
    codex: codex::Panel,
    github: github::Panel,
    review: review::Panel,
    sync: account::Sync,
    entering_code: bool,
    in_menu: bool,
    notifications: notify::Notifications,
    last_tick: i64,
    removed: model::Removed,
    tips: tips::Tips,
    data: State,
    path: Option<PathBuf>,
    art: Art,
    runtime: Option<glass::Runtime>,
    glass: Option<glass::Glass>,
    scroll: usize,
    hover: Option<(i32, i32)>,
    drag: Option<(POINT, RECT)>,
    dark: bool,
    muted: bool,
    failed: bool,
    scale: f32,
    shell: HWND,
    desktop: HWND,
    sample: bool,
    movement: Option<(usize, usize, Instant)>,
}
thread_local! {
    // The initializer is already const; Windows GNU's macro expansion triggers this lint.
    #[allow(clippy::missing_const_for_thread_local)]
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}
fn app<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    APP.with(|a| a.try_borrow_mut().ok().and_then(|mut o| o.as_mut().map(f)))
}

fn monitor_at(x: i32, y: i32) -> MONITORINFO {
    unsafe {
        let m = MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST);
        let mut i = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..std::mem::zeroed()
        };
        GetMonitorInfoW(m, &mut i);
        i
    }
}
fn transparency_enabled() -> bool {
    unsafe {
        use windows_sys::Win32::System::Registry::*;
        let mut value = 1u32;
        let mut size = 4;
        RegGetValueW(
            HKEY_CURRENT_USER,
            wide(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize").as_ptr(),
            wide("EnableTransparency").as_ptr(),
            RRF_RT_REG_DWORD,
            null_mut(),
            (&mut value as *mut u32).cast(),
            &mut size,
        );
        value != 0
    }
}
fn system_dark() -> bool {
    unsafe {
        use windows_sys::Win32::System::Registry::*;
        let mut value = 1u32;
        let mut size = 4;
        RegGetValueW(
            HKEY_CURRENT_USER,
            wide(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize").as_ptr(),
            wide("AppsUseLightTheme").as_ptr(),
            RRF_RT_REG_DWORD,
            null_mut(),
            (&mut value as *mut u32).cast(),
            &mut size,
        );
        value == 0
    }
}
fn desktop_class(hwnd: HWND) -> bool {
    unsafe {
        let mut b = [0u16; 64];
        let n = GetClassNameW(hwnd, b.as_mut_ptr(), b.len() as i32).max(0) as usize;
        matches!(
            String::from_utf16_lossy(&b[..n]).as_str(),
            "Progman" | "WorkerW" | "SHELLDLL_DefView" | "SysListView32"
        )
    }
}
fn desktop_window() -> HWND {
    unsafe {
        // The desktop icon view can live inside Progman or a top-level WorkerW.
        let shell = GetShellWindow();
        let c = wide("SHELLDLL_DefView");
        if !shell.is_null() && !FindWindowExW(shell, null_mut(), c.as_ptr(), null()).is_null() {
            return shell;
        }
        let class = wide("WorkerW");
        let mut w = null_mut();
        loop {
            w = FindWindowExW(null_mut(), w, class.as_ptr(), null());
            if w.is_null() {
                return shell;
            }
            if IsWindowVisible(w) != 0
                && !FindWindowExW(w, null_mut(), c.as_ptr(), null()).is_null()
            {
                return w;
            }
        }
    }
}

impl App {
    fn enabled(&self, integration: product::Integration) -> bool {
        self.data
            .integrations
            .enabled(product::current(), integration)
    }
    fn home_tile(&mut self) {
        self.github.close();
        self.codex.open = false;
        self.calendar.open = false;
        match product::current() {
            product::Product::Reader => self.github.open = true,
            product::Product::Codex => {
                self.codex.open = true;
                self.load_codex();
            }
            product::Product::Dfacm => (),
        }
    }
    fn layout(&self) -> Layout {
        Layout::new(self.data.compact)
    }
    fn actual_dark(&self) -> bool {
        match self.data.theme {
            Theme::Light => false,
            Theme::Dark => true,
            Theme::System => system_dark(),
        }
    }
    fn refresh_material(&mut self) {
        if !self.data.glass || !transparency_enabled() {
            self.glass = None;
        } else if self.glass.is_none() && self.runtime.is_some() {
            self.glass = glass::Glass::new(self.hwnd)
                .map_err(|e| eprintln!("Glass unavailable {e:?}"))
                .ok();
        }
    }
    fn hints(&self) -> Vec<tips::Hint> {
        if !self.edit.is_null() || self.movement.is_some() {
            return Vec::new();
        }
        let layout = self.layout();
        let mut hints = Vec::new();
        if self.github.open {
            if let Some(entry) = self.github.selected() {
                hints.push(tips::Hint::new(layout.start, layout.input, &entry.tip()));
            } else {
                for (i, e) in self
                    .github
                    .items()
                    .iter()
                    .skip(self.github.scroll)
                    .take(layout.calendar_rows())
                    .enumerate()
                {
                    let y = layout.start + i as i32 * 43;
                    let info = format!("{}\r\n{}", self.github.row_info(e), e.tip());
                    hints.push(tips::Hint::new(y, y + 43, &info));
                }
            }
        } else if self.codex.open {
            for (idx, task) in self
                .codex
                .items
                .iter()
                .skip(self.codex.scroll)
                .take(layout.calendar_rows())
                .enumerate()
            {
                let y = layout.start + idx as i32 * 43;
                hints.push(tips::Hint::new(y, y + 43, &task.detail()));
            }
        } else if self.calendar.open {
            if self.calendar.loading() || self.calendar.error.is_some() {
                return hints;
            }
            for (idx, e) in self
                .calendar
                .events
                .iter()
                .skip(self.calendar.scroll)
                .take(layout.calendar_rows())
                .enumerate()
            {
                let y = layout.start + idx as i32 * 43;
                let text = format!(
                    "{}\r\n{}   {}",
                    e.title,
                    e.kind(),
                    clock::input_string(e.at)
                );
                hints.push(tips::Hint::new(y, y + 43, &text));
            }
        } else {
            if !self.sync.pairing {
                hints.push(
                    tips::Hint::new(layout.start - 32, layout.start, "打开主界面")
                        .horizontal(119, 151),
                );
            }
            for (idx, t) in self
                .data
                .tasks
                .iter()
                .skip(self.scroll)
                .take(layout.rows)
                .enumerate()
            {
                let mut text = t.title.clone();
                if let Some(at) = t.event_at {
                    text.push_str(&format!("\r\n赛事时间   {}", clock::input_string(at)));
                }
                if !t.done
                    && let Some(at) = t.remind_at
                {
                    text.push_str(&format!("\r\n提醒时间   {}", clock::input_string(at)));
                }
                let y = layout.start + idx as i32 * layout.step;
                text.push_str(if t.contest_url().is_some() {
                    "\r\n单击文字打开比赛"
                } else {
                    "\r\n单击文字编辑待办"
                });
                hints.push(tips::Hint::new(y, y + layout.step, &text).horizontal(52, 307));
                hints.push(
                    tips::Hint::new(
                        y,
                        y + layout.step,
                        if t.done {
                            "恢复为未完成"
                        } else {
                            "标记为已完成"
                        },
                    )
                    .horizontal(19, 52),
                );
            }
        }
        hints
    }
    fn paint(&mut self) {
        self.tips.update(self.hints(), self.scale);
        let pos = rect(self.hwnd);
        let m = monitor_at((pos.left + pos.right) / 2, (pos.top + pos.bottom) / 2);
        View {
            state: &self.data,
            art: &self.art,
            live: self.glass.is_some(),
            pos,
            monitor: m.rcMonitor,
            scale: self.scale,
            dark: self.dark,
            muted: self.muted,
            editing: !self.edit.is_null(),
            setting_time: self.setting_time,
            account_title: if self.entering_code {
                Some("粘贴配对码并按回车")
            } else if self.sync.pairing {
                Some("正在绑定账号…")
            } else if self.data.account.is_some() && self.sync.failed {
                Some("待办 · 同步失败")
            } else if self.data.account.is_some() {
                Some("待办")
            } else {
                None
            },
            time_error: self.time_error,
            calendar: &self.calendar,
            codex: &self.codex,
            github: &self.github,
            scroll: self.scroll,
            hover: self.hover,
            failed: self.failed,
            motion: self.movement.map(|(from, to, start)| draw::Motion {
                from,
                to,
                progress: (start.elapsed().as_secs_f32() / 0.34).min(1.),
            }),
        }
        .paint(self.hwnd, &mut self.glass);
    }
    fn tick(&mut self) {
        self.update_shell();
        let mut redraw = self.enabled(product::Integration::Dfacm) && self.calendar.poll();
        if !self.in_menu {
            redraw |= self.enabled(product::Integration::Github) && self.review.poll();
            redraw |= self.enabled(product::Integration::Codex)
                && !self.sample
                && self.codex.poll(
                    self.layout().calendar_rows(),
                    self.workspace.reading_codex(),
                );
            redraw |= self.enabled(product::Integration::Github)
                && self.github.poll(self.layout().calendar_rows());
        }
        if self.enabled(product::Integration::Dfacm)
            && self.path.is_some()
            && !self.failed
            && !self.in_menu
            && self.edit.is_null()
            && self.movement.is_none()
            && self.drag.is_none()
        {
            let pairing = self.sync.pairing;
            let syncing = self.sync.busy();
            let was_failed = self.sync.failed;
            let updated = self.sync.tick(&mut self.data);
            redraw |= self.sync.failed != was_failed;
            redraw |= self.sync.busy() != syncing;
            if self.sync.expired {
                self.data.detach();
                self.sync = account::Sync::default();
                self.switch_list();
                popup(
                    self.hwnd,
                    "设备授权已失效，已恢复本机清单。重新绑定同一账号可继续同步未上传的改动。",
                );
            } else if pairing && !self.sync.pairing {
                if updated {
                    self.switch_list();
                    let uid = self.data.account.as_ref().unwrap().uid;
                    let msg = format!(
                        "已绑定 DFACM 账号 UID {uid}。现在显示待办。\n本机清单仍保留，可右键选择“导入本机待办”。"
                    );
                    unsafe {
                        MessageBoxW(
                            self.hwnd,
                            wide(&msg).as_ptr(),
                            wide("绑定成功").as_ptr(),
                            MB_OK | MB_ICONINFORMATION,
                        );
                    }
                } else {
                    self.paint();
                    popup(self.hwnd, &format!("无法绑定账号。{}", self.sync.status));
                }
            } else if updated {
                self.hover = None;
                self.commit();
            }
        }
        let now = clock::now();
        if now != self.last_tick {
            if self.last_tick / 60 != now / 60 || now < self.last_tick {
                if self.calendar.open || self.workspace.showing_calendar() {
                    self.calendar.expire(now, self.layout().calendar_rows());
                }
                redraw |= self.workspace.visible()
                    || self.github.open
                    || self.calendar.open
                    || self.data.tasks.iter().any(|t| t.remind_at.is_some());
            }
            self.last_tick = now;
            if self.enabled(product::Integration::Dfacm)
                && !self.sample
                && self
                    .notifications
                    .check(self.hwnd, &mut self.data.tasks, now)
            {
                self.commit();
                return;
            }
            redraw |= self.enabled(product::Integration::Github)
                && self.github.notify(self.hwnd, &mut self.notifications, now);
        }
        if redraw {
            self.paint();
            self.publish();
        }
    }
    fn github_page(&mut self) {
        if !self.enabled(product::Integration::Github) {
            return;
        }
        self.hover = None;
        self.stop_motion();
        self.calendar.open = false;
        self.leave_codex();
        if self.github.open {
            self.github.close()
        } else {
            self.github.open = true;
            if !self.github.paused()
                && (self.github.stale
                    || self.github.synced == 0
                    || clock::now() - self.github.synced >= 60)
            {
                self.github.refresh();
            }
        }
        self.paint();
    }
    fn github_home_hit(&self, x: i32, y: i32) -> bool {
        self.enabled(product::Integration::Github)
            && self.edit.is_null()
            && !self.codex.open
            && !self.calendar.open
            && !self.github.open
            && !self.sync.pairing
            && self.layout().github_hit(x, y)
    }
    fn workspace_hit(&self, x: i32, y: i32) -> bool {
        if product::current() != product::Product::Dfacm
            && self.edit.is_null()
            && (20..151).contains(&x)
            && (self.layout().start - 32..self.layout().start).contains(&y)
        {
            return true;
        }
        self.edit.is_null()
            && !self.codex.open
            && !self.calendar.open
            && !self.github.open
            && !self.sync.pairing
            && self.layout().workspace_hit(x, y)
    }
    fn leave_codex(&mut self) {
        if self.workspace.reading_codex() {
            self.codex.open = false;
            self.codex.scroll = 0;
        } else {
            self.codex = codex::Panel::default();
        }
    }
    fn load_codex(&mut self) {
        if !self.enabled(product::Integration::Codex) {
            return;
        }
        if self.sample {
            self.codex.items = codex::examples();
        } else {
            self.codex.refresh();
        }
    }
    fn codex_page(&mut self, refresh: bool) {
        if !self.enabled(product::Integration::Codex) {
            return;
        }
        self.github.close();
        self.hover = None;
        self.stop_motion();
        self.calendar.open = false;
        if self.codex.open && !refresh && product::current() != product::Product::Codex {
            self.leave_codex();
        } else {
            self.codex.open = true;
            self.load_codex();
        }
        self.paint();
    }
    fn calendar_page(&mut self, refresh: bool) {
        if !self.enabled(product::Integration::Dfacm) {
            return;
        }
        self.github.close();
        self.leave_codex();
        self.hover = None;
        self.stop_motion();
        if self.calendar.open && !refresh {
            self.calendar.open = false;
        } else {
            self.calendar.open = true;
            self.calendar.scroll = 0;
            if !self.sample {
                self.calendar.fetch(refresh, self.layout().calendar_rows());
            }
        }
        self.paint();
    }
    fn import_event(&mut self, row: usize) {
        if self.calendar.loading() || self.calendar.error.is_some() {
            return;
        }
        if let Some(e) = self.calendar.events.get(self.calendar.scroll + row)
            && self.data.import(e, clock::now())
        {
            self.scroll = self.data.pending().saturating_sub(self.layout().rows);
            self.commit();
        }
    }
    fn stop_motion(&mut self) {
        if self.movement.take().is_some() {
            unsafe {
                KillTimer(self.hwnd, 2);
            }
        }
    }
    fn switch_list(&mut self) {
        self.workspace.switch_list();
        self.github.close();
        self.removed.clear();
        self.hover = None;
        self.scroll = 0;
        self.calendar.open = false;
        self.leave_codex();
        self.notifications.hide(self.hwnd);
        self.commit();
    }
    fn commit(&mut self) {
        self.scroll = self
            .scroll
            .min(self.data.tasks.len().saturating_sub(self.layout().rows));
        if let Some(p) = &self.path {
            self.failed = model::save(p, &self.data).is_err();
            if !self.failed && self.enabled(product::Integration::Dfacm) {
                self.sync.changed(&self.data);
            }
        }
        self.paint();
        self.publish();
    }
    fn dip(&self, v: i32) -> i32 {
        (v as f32 * self.scale).round() as i32
    }
    fn mouse(&self, l: LPARAM) -> (i32, i32) {
        let (x, y) = signed(l);
        (
            (x as f32 / self.scale) as i32,
            (y as f32 / self.scale) as i32,
        )
    }
    fn index(&self, x: i32, y: i32) -> Option<usize> {
        if !self.enabled(product::Integration::Dfacm)
            || self.calendar.open
            || self.codex.open
            || self.github.open
        {
            return None;
        }
        let i = self.scroll + self.layout().row(x, y)?;
        (i < self.data.tasks.len()).then_some(i)
    }
    fn update_shell(&mut self) {
        unsafe {
            let fg = GetForegroundWindow();
            let muted = !fg.is_null()
                && !desktop_class(fg)
                && fg != self.hwnd
                && fg != self.edit
                && !self.sample;
            if muted != self.muted {
                self.muted = muted;
                self.paint();
            }
            if !self.edit.is_null() || self.sample {
                return;
            }
            let shell = GetShellWindow();
            if self.shell != shell
                || self.desktop.is_null()
                || IsWindow(self.desktop) == 0
                || IsWindowVisible(self.desktop) == 0
            {
                self.shell = shell;
                self.desktop = desktop_window();
            }
            let desktop = self.desktop;
            if desktop.is_null() {
                return;
            }
            let prev = GetWindow(desktop, GW_HWNDPREV);
            if prev == self.hwnd {
                return;
            }
            let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER;
            // The window immediately above Progman may belong to DWM. UIPI can reject it
            // as an insertion point. HWND_BOTTOM places a normal window above the shell
            // on this path, without covering the foreground application.
            let protected =
                !prev.is_null() && GetWindowLongPtrW(prev, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST != 0;
            if protected || SetWindowPos(self.hwnd, prev, 0, 0, 0, 0, flags) == 0 {
                SetWindowPos(self.hwnd, HWND_BOTTOM, 0, 0, 0, 0, flags);
            }
        }
    }
    fn clear_editor(&mut self) {
        self.entering_code = false;
        unsafe {
            if self.edit.is_null() {
                return;
            }
            self.time_error = false;
            self.setting_time = false;
            let edit = std::mem::replace(&mut self.edit, null_mut());
            DestroyWindow(edit);
            if !self.font.is_null() {
                DeleteObject(self.font);
                self.font = null_mut();
            }
            if !self.edit_brush.is_null() {
                DeleteObject(self.edit_brush);
                self.edit_brush = null_mut();
            }
        }
    }
    fn open_editor(&mut self, index: Option<usize>, time: bool) {
        if !self.enabled(product::Integration::Dfacm) {
            return;
        }
        unsafe {
            if !self.edit.is_null() {
                SetFocus(self.edit);
                return;
            }
            let r = rect(self.hwnd);
            self.calendar.open = false;
            self.github.close();
            self.leave_codex();
            self.editing_row = index;
            self.setting_time = time;
            self.time_error = false;
            self.edit = CreateWindowExW(
                WS_EX_TOOLWINDOW,
                wide("EDIT").as_ptr(),
                null(),
                WS_POPUP
                    | ES_AUTOHSCROLL as u32
                    | WS_VISIBLE
                    | if self.entering_code {
                        ES_PASSWORD as u32
                    } else {
                        0
                    },
                r.left + self.dip(34),
                r.top + self.dip(self.layout().input + 9),
                self.dip(230),
                self.dip(22),
                self.hwnd,
                null_mut(),
                GetModuleHandleW(null()),
                null(),
            );
            if self.edit.is_null() {
                self.setting_time = false;
                self.entering_code = false;
                return;
            }
            self.font = CreateFontW(
                -self.dip(14),
                0,
                0,
                0,
                FW_NORMAL as i32,
                0,
                0,
                0,
                DEFAULT_CHARSET as u32,
                0,
                0,
                CLEARTYPE_QUALITY as u32,
                0,
                wide("Microsoft YaHei").as_ptr(),
            );
            self.edit_brush = CreateSolidBrush(if self.dark { 0x00473b39 } else { 0x00fff9f8 });
            // GetWindowTextW synchronously re-enters this procedure via WM_GETTEXT.
            // Keep the original procedure reachable while App is mutably borrowed.
            if SetWindowSubclass(self.edit, Some(editor_proc), 1, self.hwnd as usize) == 0 {
                self.clear_editor();
                return;
            }
            SendMessageW(self.edit, WM_SETFONT, self.font as usize, 1);
            SendMessageW(self.edit, EM_SETLIMITTEXT, 120, 0);
            self.muted = false;
            self.paint();
            SetForegroundWindow(self.edit);
            SetFocus(self.edit);
            if let Some(task) = index.and_then(|i| self.data.tasks.get(i)) {
                let value = if time {
                    let now = clock::now();
                    clock::input_string(
                        task.remind_at
                            .filter(|&t| t > now + 60)
                            .unwrap_or((now / 60 + 11) * 60),
                    )
                } else {
                    task.title.clone()
                };
                SetWindowTextW(self.edit, wide(&value).as_ptr());
                SendMessageW(self.edit, EM_SETSEL, 0, -1);
            }
        }
    }
    fn submit(&mut self) {
        unsafe {
            if self.edit.is_null() {
                return;
            }
            let mut b = [0u16; 256];
            let n = GetWindowTextW(self.edit, b.as_mut_ptr(), b.len() as i32).max(0) as usize;
            let text = String::from_utf16_lossy(&b[..n]);
            if self.entering_code {
                self.clear_editor();
                if !text.trim().is_empty() {
                    self.sync.pair(text.trim().to_ascii_lowercase());
                }
                self.paint();
                self.update_shell();
                return;
            }
            if self.setting_time {
                let at = clock::parse_input(&text, clock::now());
                if at.is_none() && GetFocus() == self.edit {
                    self.time_error = true;
                    SendMessageW(self.edit, EM_SETSEL, 0, -1);
                    self.paint();
                    return;
                }
                self.clear_editor();
                if let Some(i) = self.editing_row.take()
                    && let Some(at) = at
                {
                    self.data.tasks[i].schedule(Some(at));
                    self.commit();
                } else {
                    self.paint();
                }
                self.update_shell();
                return;
            }
            self.clear_editor();
            if let Some(i) = self.editing_row.take() {
                self.data.edit(i, &text);
                self.commit();
            } else if self.data.add(&text) {
                self.scroll = self.data.pending().saturating_sub(self.layout().rows);
                self.commit();
            } else {
                self.paint();
            }
            self.update_shell();
        }
    }
    fn set_position(&mut self, x: i32, y: i32, snap: bool) {
        unsafe {
            let w = self.dip(W);
            let h = self.dip(self.layout().height);
            let r = monitor_at(x + w / 2, y + h / 2).rcWork;
            let hi_x = (r.right - w).max(r.left);
            let hi_y = (r.bottom - h).max(r.top);
            let mut x = x.clamp(r.left, hi_x);
            let mut y = y.clamp(r.top, hi_y);
            if snap {
                let margin = self.dip(17);
                let d = self.dip(22);
                for p in [r.left + margin, hi_x - margin] {
                    if (x - p).abs() < d {
                        x = p.clamp(r.left, hi_x);
                        break;
                    }
                }
                for p in [r.top + margin, hi_y - margin] {
                    if (y - p).abs() < d {
                        y = p.clamp(r.top, hi_y);
                        break;
                    }
                }
            }
            SetWindowPos(
                self.hwnd,
                null_mut(),
                x,
                y,
                w,
                h,
                SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOOWNERZORDER,
            );
        }
    }
}

unsafe extern "system" fn editor_proc(
    hwnd: HWND,
    msg: u32,
    w: WPARAM,
    l: LPARAM,
    id: usize,
    owner: usize,
) -> LRESULT {
    match msg {
        WM_KEYDOWN if w == VK_RETURN as usize => {
            let context = ImmGetContext(hwnd);
            let composing = !context.is_null()
                && ImmGetCompositionStringW(context, GCS_COMPSTR, null_mut(), 0) > 0;
            if !context.is_null() {
                ImmReleaseContext(hwnd, context);
            }
            if !composing {
                PostMessageW(owner as HWND, SUBMIT, 0, 0);
                return 0;
            }
        }
        WM_KEYDOWN if w == VK_ESCAPE as usize => {
            PostMessageW(owner as HWND, CANCEL, 0, 0);
            return 0;
        }
        WM_CHAR if w == 13 || w == 27 => return 0,
        WM_KILLFOCUS => {
            PostMessageW(owner as HWND, EDIT_LOST, 0, 0);
        }
        WM_NCDESTROY => {
            RemoveWindowSubclass(hwnd, Some(editor_proc), id);
        }
        WM_REFLECT_CTLCOLOREDIT | WM_CTLCOLOREDIT => {
            if let Some((color, back, brush)) = app(|a| {
                (
                    if a.dark { 0x00fff3f7 } else { 0x00342225 },
                    if a.dark { 0x00473b39 } else { 0x00fff9f8 },
                    a.edit_brush,
                )
            }) {
                SetTextColor(w as HDC, color);
                SetBkColor(w as HDC, back);
                return brush as LRESULT;
            }
        }
        _ => {}
    }
    DefSubclassProc(hwnd, msg, w, l)
}
const WM_REFLECT_CTLCOLOREDIT: u32 = WM_USER + 0x1d0;

unsafe fn open_url(hwnd: HWND, url: &str) {
    if ShellExecuteW(
        hwnd,
        wide("open").as_ptr(),
        wide(url).as_ptr(),
        null(),
        null(),
        SW_SHOWNORMAL,
    ) as isize
        <= 32
    {
        popup(hwnd, &format!("无法打开浏览器，请访问 {url}"));
    }
}

unsafe fn open_github(hwnd: HWND, link: github::Link) {
    if let Some(Some(url)) = app(|a| a.github.selected().and_then(|e| e.link(link))) {
        open_url(hwnd, &url);
    }
}

unsafe fn menu(hwnd: HWND, l: LPARAM) {
    let (x, y) = signed(l);
    let mut p = POINT { x, y };
    if x == -1 && y == -1 {
        GetCursorPos(&mut p);
    }
    let mut pos = p;
    ScreenToClient(hwnd, &mut pos);
    let Some((theme, compact, done, index, calendar, codex, github, glass, undo, task, live)) =
        app(|a| {
            if !a.edit.is_null() {
                a.submit();
            }
            if !a.edit.is_null() {
                a.clear_editor();
                a.paint();
            }
            let ratio = a.scale;
            let idx = a.index((pos.x as f32 / ratio) as i32, (pos.y as f32 / ratio) as i32);
            (
                a.data.theme,
                a.data.compact,
                a.data.tasks.len() != a.data.pending(),
                idx,
                a.calendar.open,
                a.codex.open,
                a.github.open,
                a.data.glass,
                !a.removed.is_empty(),
                idx.and_then(|i| a.data.tasks.get(i)).cloned(),
                a.glass.is_some(),
            )
        })
    else {
        return;
    };
    let menu = CreatePopupMenu();
    if menu.is_null() {
        return;
    }
    let add = |id, flags, s: &str| {
        AppendMenuW(menu, flags, id, wide(s).as_ptr());
    };
    let mut links = Vec::new();
    add(MENU_MAIN, MF_STRING, "打开主界面");
    AppendMenuW(menu, MF_SEPARATOR, 0, null());
    if github {
        app(|a| {
            let g = &a.github;
            if let Some(e) = g.selected() {
                add(MENU_GH_LINK, MF_STRING, "在 GitHub 打开原 PR");
                if let Some(other) = e.related() {
                    let label = if e.kind == github::Kind::Upstream {
                        format!("打开上游修复 #{other}")
                    } else {
                        format!("对照 #{other} 的改动")
                    };
                    add(MENU_GH_RELATED, MF_STRING, &label);
                }
                if e.actionable() {
                    add(
                        MENU_GH_ACK,
                        MF_STRING,
                        if g.acknowledged(e) {
                            "重新标为待处理"
                        } else {
                            "本机标为已处理"
                        },
                    );
                    add(
                        MENU_GH_ALARM,
                        MF_STRING,
                        if g.alarm(e).is_some() {
                            "取消稍后提醒"
                        } else {
                            "30 分钟后提醒"
                        },
                    );
                }
                if !e.archived() && e.public && a.path.is_some() {
                    add(
                        MENU_GH_AI,
                        if g.loading() || g.stale {
                            MF_GRAYED
                        } else {
                            MF_STRING
                        },
                        "用 AI 提炼公开评审意见…",
                    );
                }
                AppendMenuW(menu, MF_SEPARATOR, 0, null());
            }
            add(MENU_GITHUB, MF_STRING, "返回待办事项");
            add(
                MENU_GH_ARCHIVE,
                MF_STRING,
                if g.archive {
                    "查看开放的 PR"
                } else {
                    "查看近期归档"
                },
            );
            if a.path.is_some() {
                add(
                    MENU_GH_REFRESH,
                    if g.loading() { MF_GRAYED } else { MF_STRING },
                    "刷新 GitHub",
                );
                add(
                    MENU_GH_PAUSE,
                    if g.paused() { MF_STRING } else { MF_CHECKED },
                    "每 5 分钟自动刷新 GitHub",
                );
            }
        });
    } else if codex {
        app(|a| {
            let x = (pos.x as f32 / a.scale) as i32;
            let y = (pos.y as f32 / a.scale) as i32;
            if let Some(row) = a.layout().calendar_row(x, y)
                && let Some(entry) = a.codex.items.get(a.codex.scroll + row)
            {
                let group = &entry.group;
                if !group.choices.is_empty() {
                    let submenu = CreatePopupMenu();
                    if !submenu.is_null() {
                        for target in &group.choices {
                            let label = target.label.replace('&', "&&");
                            if AppendMenuW(
                                submenu,
                                MF_STRING,
                                MENU_CODEX_LINK + links.len(),
                                wide(&label).as_ptr(),
                            ) != 0
                            {
                                links.push((group.id.clone(), target.id.clone()));
                            }
                        }
                        if AppendMenuW(
                            menu,
                            MF_POPUP,
                            submenu as usize,
                            wide("续接到已有任务").as_ptr(),
                        ) == 0
                        {
                            DestroyMenu(submenu);
                        }
                    }
                }
                if group.count > 1 {
                    add(MENU_CODEX_SPLIT, MF_STRING, "拆为独立任务");
                    links.push((group.id.clone(), String::new()));
                }
                AppendMenuW(menu, MF_SEPARATOR, 0, null());
            }
        });
        add(MENU_CODEX, MF_STRING, "返回待办事项");
        add(MENU_CODEX_REFRESH, MF_STRING, "刷新 Codex 进度");
    } else if calendar {
        add(MENU_CALENDAR, MF_STRING, "返回待办事项");
        add(MENU_REFRESH, MF_STRING, "刷新赛事日历");
    } else {
        if let Some(t) = task {
            if let Some(at) = t.event_at {
                add(
                    0,
                    MF_GRAYED,
                    &format!("赛事时间    {}", clock::input_string(at)),
                );
            }
            if !t.done {
                if let Some(at) = t.remind_at {
                    add(
                        MENU_TIME,
                        MF_STRING,
                        &format!("更改提醒    {}", clock::input_string(at)),
                    );
                } else {
                    add(MENU_TIME, MF_STRING, "设置提醒时间…");
                }
                add(MENU_SOON, MF_STRING, "10 分钟后提醒");
            }
            if t.remind_at.is_some() {
                add(MENU_UNSET, MF_STRING, "取消提醒");
            }
            AppendMenuW(menu, MF_SEPARATOR, 0, null());
            add(MENU_EDIT, MF_STRING, "编辑这项待办");
            add(MENU_DELETE, MF_STRING, "删除这项待办");
            AppendMenuW(menu, MF_SEPARATOR, 0, null());
        }
        add(MENU_ADD, MF_STRING, "添加待办");
        if app(|a| a.enabled(product::Integration::Codex)).unwrap_or(false) {
            add(MENU_CODEX, MF_STRING, "Codex 任务进度（仅本机）");
        }
        if app(|a| a.enabled(product::Integration::Github)).unwrap_or(false) {
            add(MENU_GITHUB, MF_STRING, "GitHub 协作（仅本机）");
        }
        add(MENU_CALENDAR, MF_STRING, "DFACM 赛事日历");
        if undo {
            add(MENU_UNDO, MF_STRING, "撤销上次删除");
        }
        if done {
            add(MENU_CLEAR, MF_STRING, "清除已完成");
        }
    }
    AppendMenuW(menu, MF_SEPARATOR, 0, null());
    add(
        MENU_COMPACT,
        MF_STRING | if compact { MF_CHECKED } else { 0 },
        "小号",
    );
    add(
        MENU_LARGE,
        MF_STRING | if compact { 0 } else { MF_CHECKED },
        "大号",
    );
    AppendMenuW(menu, MF_SEPARATOR, 0, null());
    for (id, t, s) in [
        (MENU_SYSTEM, Theme::System, "跟随系统"),
        (MENU_LIGHT, Theme::Light, "浅色"),
        (MENU_DARK, Theme::Dark, "深色"),
    ] {
        add(id, MF_STRING | if t == theme { MF_CHECKED } else { 0 }, s);
    }
    AppendMenuW(menu, MF_SEPARATOR, 0, null());
    add(
        MENU_GLASS,
        MF_STRING | if glass { MF_CHECKED } else { 0 },
        if glass && !live {
            "实时毛玻璃（当前不可用）"
        } else {
            "实时毛玻璃"
        },
    );
    AppendMenuW(menu, MF_SEPARATOR, 0, null());
    let startup_enabled = startup::available().then(startup::enabled);
    if let Some(current) = &startup_enabled {
        let flags = match current {
            std::result::Result::Ok(true) => MF_CHECKED,
            std::result::Result::Ok(false) => 0,
            Err(_) => MF_GRAYED,
        };
        add(
            MENU_STARTUP,
            MF_STRING | flags,
            if current.is_err() {
                "开机自启动（无法读取）"
            } else {
                "开机自启动"
            },
        );
    }
    app(|a| {
        a.in_menu = true;
        if a.path.is_none() || !a.enabled(product::Integration::Dfacm) {
            return;
        }
        AppendMenuW(menu, MF_SEPARATOR, 0, null());
        add(MENU_WORKBENCH, MF_STRING, "打开 DFACM 工作台…");
        if let Some(b) = &a.data.account {
            add(
                0,
                MF_GRAYED,
                &format!("UID {} · 电脑 {} · {}", b.uid, b.device, a.sync.status),
            );
            add(
                MENU_SYNC,
                if a.sync.busy() { MF_GRAYED } else { MF_STRING },
                "立即同步",
            );
            if !b.local.is_empty() {
                add(
                    MENU_IMPORT,
                    MF_STRING,
                    &format!("导入本机待办（{} 项）…", b.local.len()),
                );
            }
            add(MENU_UNBIND, MF_STRING, "解除绑定…");
        } else if a.sync.pairing {
            add(0, MF_GRAYED, "正在绑定账号…");
        } else {
            add(MENU_PAIR, MF_STRING, "绑定 DFACM 账号（输入配对码）…");
        }
        AppendMenuW(menu, MF_SEPARATOR, 0, null());
    });
    add(
        MENU_EXIT,
        MF_STRING,
        &format!("退出 {}", product::current().title()),
    );
    SetForegroundWindow(hwnd);
    let cmd = TrackPopupMenu(
        menu,
        TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON,
        p.x,
        p.y,
        0,
        hwnd,
        null(),
    ) as usize;
    DestroyMenu(menu);
    match cmd {
        MENU_MAIN => {
            PostMessageW(hwnd, OPEN_WORKSPACE, 0, 0);
        }
        MENU_CODEX_SPLIT | MENU_CODEX_LINK.. => {
            let selection = if cmd == MENU_CODEX_SPLIT {
                links.last().filter(|(_, id)| id.is_empty())
            } else {
                links.get(cmd - MENU_CODEX_LINK)
            };
            if let Some((id, previous)) = selection {
                if let Err(error) = codex::continuity::save(id, previous) {
                    popup(hwnd, &format!("无法保存任务关联。{error}"));
                } else {
                    app(|a| {
                        a.codex = codex::Panel::default();
                        a.codex_page(true);
                    });
                }
            }
        }
        MENU_GITHUB => {
            app(|a| a.github_page());
        }
        MENU_GH_LINK => open_github(hwnd, github::Link::Original),
        MENU_GH_RELATED => open_github(hwnd, github::Link::Related),
        MENU_GH_AI => {
            let prompt = concat!(
                "将这条公开 PR 的标题、近期评论、评审意见、相关文件路径及失败检查名称",
                "发给你配置的 Codex 服务。可能产生费用。\n",
                "仅本次调用，不会向 GitHub 发送消息。继续吗？"
            );
            if MessageBoxW(
                hwnd,
                wide(prompt).as_ptr(),
                wide("提炼公开评审意见").as_ptr(),
                MB_YESNO | MB_DEFBUTTON2 | MB_ICONQUESTION,
            ) == IDYES
            {
                app(|a| {
                    a.github.explain();
                    a.paint();
                });
            }
        }
        MENU_GH_PAUSE | MENU_GH_ARCHIVE | MENU_GH_REFRESH | MENU_GH_ACK | MENU_GH_ALARM => {
            app(|a| {
                match cmd {
                    MENU_GH_PAUSE => a.github.toggle_pause(),
                    MENU_GH_ARCHIVE => a.github.toggle_archive(),
                    MENU_GH_REFRESH => a.github.refresh(),
                    _ => a.github.toggle_mark(cmd == MENU_GH_ALARM),
                }
                a.hover = None;
                a.paint();
            });
        }
        MENU_WORKBENCH => {
            if ShellExecuteW(
                hwnd,
                wide("open").as_ptr(),
                wide("https://dfacm.xyz/workbench#reminders").as_ptr(),
                null(),
                null(),
                SW_SHOWNORMAL,
            ) as isize
                <= 32
            {
                popup(hwnd, "请在浏览器打开 https://dfacm.xyz/workbench#reminders");
            }
        }
        MENU_PAIR => {
            app(|a| {
                a.entering_code = true;
                a.open_editor(None, false);
            });
        }
        MENU_SYNC => {
            app(|a| a.sync.now());
        }
        MENU_IMPORT | MENU_UNBIND => {
            let Some(Some(uid)) = app(|a| a.data.account.as_ref().map(|b| b.uid)) else {
                return;
            };
            let msg = if cmd == MENU_IMPORT {
                format!(
                    "将本机清单复制到 DFACM 账号 UID {uid} 并上传？\n包括已完成项、提醒时间和已导入赛事。本机原件会保留。"
                )
            } else {
                format!(
                    "解除 UID {uid} 的绑定并恢复本机清单？\n云端待办不会删除。未同步改动留在本机，重新绑定此账号后继续同步。离线时可在工作台撤销设备授权。"
                )
            };
            if MessageBoxW(
                hwnd,
                wide(&msg).as_ptr(),
                wide("DFACM 待办").as_ptr(),
                MB_YESNO | MB_DEFBUTTON2 | MB_ICONQUESTION,
            ) == IDYES
            {
                app(|a| {
                    if cmd == MENU_IMPORT {
                        a.data.import_local();
                        a.commit();
                    } else {
                        let binding = a.data.account.clone();
                        a.sync = account::Sync::default();
                        a.data.detach();
                        a.switch_list();
                        if let Some(b) = binding {
                            b.revoke();
                        }
                    }
                });
            }
        }
        MENU_STARTUP => {
            if let Some(std::result::Result::Ok(was_enabled)) = startup_enabled
                && let Err(error) = startup::configure(Some(!was_enabled))
            {
                popup(hwnd, &format!("无法更改开机自启动设置。\n{error}"));
            }
        }
        MENU_EXIT => {
            PostMessageW(hwnd, WM_CLOSE, 0, 0);
        }
        MENU_ADD | MENU_EDIT | MENU_TIME => {
            app(|a| a.open_editor(if cmd == MENU_ADD { None } else { index }, cmd == MENU_TIME));
        }
        MENU_CODEX | MENU_CODEX_REFRESH => {
            app(|a| a.codex_page(cmd == MENU_CODEX_REFRESH));
        }
        MENU_CALENDAR | MENU_REFRESH => {
            app(|a| a.calendar_page(cmd == MENU_REFRESH));
        }
        MENU_GLASS => {
            app(|a| {
                a.data.glass = !a.data.glass;
                a.refresh_material();
                a.commit();
            });
        }
        MENU_SOON | MENU_UNSET => {
            app(|a| {
                if let Some(i) = index {
                    a.data.tasks[i].schedule((cmd == MENU_SOON).then(|| clock::now() + 600));
                    a.commit();
                }
            });
        }
        MENU_UNDO => {
            app(|a| {
                if let Some((first, _)) = a.removed.first() {
                    a.scroll = *first;
                }
                a.data.restore(std::mem::take(&mut a.removed));
                a.commit();
            });
        }
        MENU_COMPACT | MENU_LARGE => {
            app(|a| {
                a.data.compact = cmd == MENU_COMPACT;
                a.calendar.expire(clock::now(), a.layout().calendar_rows());
                a.github.clamp_scroll(a.layout().calendar_rows());
                a.codex.scroll = a.codex.scroll.min(
                    a.codex
                        .items
                        .len()
                        .saturating_sub(a.layout().calendar_rows()),
                );
                a.hover = None;
                let r = rect(hwnd);
                a.set_position(r.left, r.top, false);
                let after = rect(hwnd);
                a.data.position = Some((after.left, after.top));
                a.commit();
            });
        }
        MENU_LIGHT | MENU_DARK | MENU_SYSTEM | MENU_CLEAR | MENU_DELETE => {
            app(|a| {
                match cmd {
                    MENU_LIGHT => a.data.theme = Theme::Light,
                    MENU_DARK => a.data.theme = Theme::Dark,
                    MENU_SYSTEM => a.data.theme = Theme::System,
                    MENU_CLEAR => a.removed = a.data.remove(None),
                    MENU_DELETE => {
                        if let Some(i) = index {
                            a.removed = a.data.remove(Some(i));
                        }
                    }
                    _ => {}
                }
                a.dark = a.actual_dark();
                a.commit();
            });
        }
        _ => {}
    }
    app(|a| {
        a.in_menu = false;
        a.publish();
    });
}

unsafe extern "system" fn window_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
        OPEN_WORKSPACE => {
            workspace::show(hwnd);
            return 0;
        }
        WM_MOUSEACTIVATE => {
            let add = app(|a| {
                let mut p = std::mem::zeroed::<POINT>();
                GetCursorPos(&mut p);
                ScreenToClient(hwnd, &mut p);
                a.layout()
                    .add_hit((p.x as f32 / a.scale) as i32, (p.y as f32 / a.scale) as i32)
            })
            .unwrap_or(false);
            return if add { MA_ACTIVATE } else { MA_NOACTIVATE } as LRESULT;
        }
        WM_TIMER if w == 2 => {
            app(|a| {
                if let Some((_, _, start)) = a.movement {
                    if start.elapsed().as_millis() >= 340 {
                        a.stop_motion();
                    }
                    a.paint();
                }
            });
            return 0;
        }
        WM_TIMER => {
            app(|a| a.tick());
            return 0;
        }
        WM_CONTEXTMENU => {
            app(|a| {
                a.stop_motion();
                a.paint();
            });
            menu(hwnd, l);
            return 0;
        }
        WM_LBUTTONDOWN => {
            let mut details = None;
            let mut open_pr = None;
            let mut open_task = None;
            app(|a| {
                a.stop_motion();
                let (x, y) = a.mouse(l);
                let layout = a.layout();
                if a.workspace_hit(x, y) {
                    PostMessageW(hwnd, OPEN_WORKSPACE, 0, 0);
                } else if a.github_home_hit(x, y) {
                    a.github_page();
                } else if a.github.open
                    && let Some(forward) = layout.member_hit(x, y)
                    && a.github.position().is_some()
                {
                    a.github.switch(forward);
                    a.hover = None;
                    a.paint();
                } else if a.github.open && layout.add_hit(x, y) {
                    if x < draw::GH_MIDDLE {
                        if a.github.selected().is_none()
                            && product::current() == product::Product::Reader
                        {
                            PostMessageW(hwnd, OPEN_WORKSPACE, 0, 0);
                        }
                        a.github.back();
                        if !a.github.open && product::current() == product::Product::Reader {
                            a.github.open = true;
                        }
                    } else if x < draw::GH_RIGHT {
                        if a.github.selected().is_some() {
                            a.github.toggle_mark(true)
                        } else {
                            a.github.toggle_archive()
                        }
                    } else if a.github.selected().is_some() {
                        open_pr = Some(github::Link::Action)
                    } else {
                        a.github.refresh()
                    }
                    a.hover = None;
                    a.paint();
                } else if a.github.open
                    && let Some(row) = layout.calendar_row(x, y)
                {
                    if let Some(entry) = a.github.selected() {
                        if entry.related().is_some() && layout.related_hit(x, y) {
                            open_pr = Some(github::Link::Related);
                        }
                    } else {
                        a.github.select(row);
                        a.hover = None;
                        a.paint()
                    }
                } else if layout.add_hit(x, y) {
                    if !a.edit.is_null() {
                        a.submit();
                    } else if a.codex.open {
                        if product::current() == product::Product::Codex && x < draw::ACTION_X {
                            PostMessageW(hwnd, OPEN_WORKSPACE, 0, 0);
                        } else {
                            a.codex_page(x >= draw::ACTION_X);
                        }
                    } else if a.calendar.open {
                        a.calendar_page(x >= draw::ACTION_X);
                    } else if x >= draw::ACTION_X && !a.failed {
                        a.calendar_page(false);
                    } else if x >= draw::CODEX_X && !a.failed {
                        a.codex_page(false);
                    } else {
                        a.open_editor(None, false);
                    }
                } else if a.codex.open
                    && let Some(row) = layout.calendar_row(x, y)
                {
                    details = a
                        .codex
                        .items
                        .get(a.codex.scroll + row)
                        .map(codex::Entry::detail);
                } else if a.calendar.open
                    && let Some(row) = layout.calendar_row(x, y)
                {
                    a.import_event(row);
                } else if let Some(i) = a.index(x, y) {
                    if !a.edit.is_null() {
                        a.submit();
                        return;
                    }
                    if x >= 52 {
                        if let Some(url) = a.data.tasks[i].contest_url() {
                            open_task = Some(url);
                        } else {
                            a.open_editor(Some(i), false);
                        }
                        return;
                    }
                    let to = if a.data.tasks[i].done {
                        a.data.pending()
                    } else {
                        a.data.tasks.len() - 1
                    };
                    a.data.toggle(i);
                    let mut animate = 1i32;
                    SystemParametersInfoW(
                        SPI_GETCLIENTAREAANIMATION,
                        0,
                        (&mut animate as *mut i32).cast(),
                        0,
                    );
                    if animate != 0 && SetTimer(hwnd, 2, 16, None) != 0 {
                        a.movement = Some((i, to, Instant::now()));
                    }
                    a.commit();
                } else if (9..a.layout().start).contains(&y) {
                    if !a.edit.is_null() {
                        a.submit();
                    }
                    let mut p = std::mem::zeroed::<POINT>();
                    GetCursorPos(&mut p);
                    a.drag = Some((p, rect(hwnd)));
                    SetCapture(hwnd);
                }
                if a.github.open {
                    a.publish();
                }
            });
            if let Some(link) = open_pr {
                open_github(hwnd, link);
            }
            if let Some(url) = open_task {
                open_url(hwnd, &url);
            }
            if let Some(detail) = details {
                MessageBoxW(
                    hwnd,
                    wide(&detail).as_ptr(),
                    wide("Codex 任务进度 · 仅本机").as_ptr(),
                    MB_OK | MB_ICONINFORMATION,
                );
            }
            return 0;
        }
        WM_MOUSEMOVE => {
            app(|a| {
                let xy = a.mouse(l);
                if let Some((start, r)) = a.drag {
                    let mut p = std::mem::zeroed::<POINT>();
                    GetCursorPos(&mut p);
                    a.set_position(r.left + p.x - start.x, r.top + p.y - start.y, false);
                    // A synchronous DPI change may arrive while this mouse callback owns App.
                    let scale = GetDpiForWindow(hwnd).max(96) as f32 / 96.;
                    if scale != a.scale {
                        a.scale = scale;
                        a.set_position(r.left + p.x - start.x, r.top + p.y - start.y, false);
                    }
                    a.paint();
                } else {
                    let zone = |p: Option<(i32, i32)>| {
                        p.and_then(|(x, y)| {
                            let l = a.layout();
                            if a.workspace_hit(x, y) {
                                Some(usize::MAX - 6)
                            } else if a.github_home_hit(x, y) {
                                Some(usize::MAX - 3)
                            } else if a.github.open {
                                if l.add_hit(x, y) {
                                    if x < draw::GH_MIDDLE {
                                        Some(usize::MAX - 1)
                                    } else if x < draw::GH_RIGHT {
                                        if a.github.selected().is_none_or(|e| e.actionable()) {
                                            Some(usize::MAX - 2)
                                        } else {
                                            None
                                        }
                                    } else {
                                        Some(usize::MAX)
                                    }
                                } else if let Some(forward) = l.member_hit(x, y)
                                    && a.github.position().is_some()
                                {
                                    Some(usize::MAX - 5 - usize::from(forward))
                                } else if l.related_hit(x, y)
                                    && a.github
                                        .selected()
                                        .and_then(github::Entry::related)
                                        .is_some()
                                {
                                    Some(usize::MAX - 4)
                                } else if a.github.selected().is_none() {
                                    l.calendar_row(x, y)
                                        .filter(|r| *r + a.github.scroll < a.github.items().len())
                                } else {
                                    None
                                }
                            } else if l.add_hit(x, y) {
                                Some(if x >= draw::ACTION_X {
                                    usize::MAX
                                } else if x >= draw::CODEX_X
                                    && !a.codex.open
                                    && !a.calendar.open
                                    && !a.failed
                                {
                                    usize::MAX - 2
                                } else {
                                    usize::MAX - 1
                                })
                            } else if a.codex.open {
                                l.calendar_row(x, y)
                                    .filter(|&n| n + a.codex.scroll < a.codex.items.len())
                            } else if a.calendar.open {
                                l.calendar_row(x, y)
                                    .filter(|&n| n + a.calendar.scroll < a.calendar.events.len())
                            } else {
                                a.index(x, y).map(|i| i * 2 + usize::from(x >= 52))
                            }
                        })
                    };
                    let next = if zone(Some(xy)).is_some() {
                        Some(xy)
                    } else {
                        None
                    };
                    if zone(next) != zone(a.hover) {
                        a.hover = next;
                        a.paint();
                    }
                    if next.is_some() {
                        let mut tracking = TRACKMOUSEEVENT {
                            cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                            dwFlags: TME_LEAVE,
                            hwndTrack: hwnd,
                            dwHoverTime: 0,
                        };
                        TrackMouseEvent(&mut tracking);
                        SetCursor(LoadCursorW(null_mut(), IDC_HAND));
                    }
                }
            });
            return 0;
        }
        0x02a3 => {
            app(|a| {
                if a.hover.take().is_some() {
                    a.paint()
                }
            });
            return 0;
        }
        WM_LBUTTONUP | WM_CAPTURECHANGED => {
            app(|a| {
                if let Some((_, before)) = a.drag.take() {
                    if msg == WM_LBUTTONUP {
                        ReleaseCapture();
                    }
                    let r = rect(hwnd);
                    if r.left == before.left && r.top == before.top {
                        return;
                    }
                    a.set_position(r.left, r.top, true);
                    let r = rect(hwnd);
                    a.data.position = Some((r.left, r.top));
                    a.commit();
                }
            });
            return 0;
        }
        WM_MOUSEWHEEL => {
            app(|a| {
                let d = (w >> 16) as i16;
                if a.calendar.open || a.codex.open || a.github.open {
                    let rows = a.layout().calendar_rows();
                    let (scroll, len) = if a.github.open {
                        if a.github.selected().is_some() {
                            if a.github.position().is_some() {
                                a.github.switch(d < 0);
                                a.hover = None;
                                a.paint();
                            }
                            return;
                        }
                        let len = a.github.items().len();
                        (&mut a.github.scroll, len)
                    } else if a.codex.open {
                        (&mut a.codex.scroll, a.codex.items.len())
                    } else {
                        (&mut a.calendar.scroll, a.calendar.events.len())
                    };
                    let max = len.saturating_sub(rows);
                    let prev = *scroll;
                    *scroll = if d > 0 {
                        prev.saturating_sub(1)
                    } else {
                        (prev + 1).min(max)
                    };
                    if prev != *scroll {
                        a.hover = None;
                        a.paint();
                    }
                    return;
                }
                let mut s = a.scroll;
                if d > 0 {
                    s = s.saturating_sub(1)
                } else if d < 0 {
                    s = (s + 1).min(a.data.tasks.len().saturating_sub(a.layout().rows));
                }
                if s != a.scroll {
                    a.stop_motion();
                    a.scroll = s;
                    a.hover = None;
                    a.paint();
                }
            });
            return 0;
        }
        WM_SETTINGCHANGE | WM_DISPLAYCHANGE => {
            app(|a| {
                a.art.reload();
                a.refresh_material();
                a.dark = a.actual_dark();
                let r = rect(hwnd);
                a.set_position(r.left, r.top, false);
                a.paint();
                a.publish();
            });
            return 0;
        }
        WM_DPICHANGED => {
            app(|a| {
                let r = *(l as *const RECT);
                a.scale = GetDpiForWindow(hwnd).max(96) as f32 / 96.;
                if !a.edit.is_null() {
                    a.submit();
                }
                a.set_position(r.left, r.top, false);
                a.paint();
            });
            return 0;
        }
        WM_CTLCOLOREDIT => {
            return SendMessageW(l as HWND, WM_REFLECT_CTLCOLOREDIT, w, l);
        }
        SUBMIT => {
            app(|a| a.submit());
            return 0;
        }
        EDIT_LOST => {
            app(|a| {
                if !a.edit.is_null() && GetFocus() != a.edit {
                    // Preserve typed text on blur. Escape is the explicit cancel action.
                    a.submit();
                }
            });
            return 0;
        }
        CANCEL => {
            app(|a| {
                a.clear_editor();
                a.paint();
                a.update_shell();
            });
            return 0;
        }
        WM_CLOSE => {
            let can_close = app(|a| {
                if !a.edit.is_null() {
                    a.submit();
                }
                if a.failed {
                    a.commit();
                }
                !a.failed
            })
            .unwrap_or(true);
            if can_close
                || MessageBoxW(
                    hwnd,
                    wide("最近的改动还没保存。仍要退出吗？").as_ptr(),
                    wide(product::current().title()).as_ptr(),
                    MB_YESNO | MB_DEFBUTTON2 | MB_ICONWARNING,
                ) == IDYES
            {
                DestroyWindow(hwnd);
            }
            return 0;
        }
        WM_DESTROY => {
            workspace::close();
            app(|a| {
                a.clear_editor();
                a.notifications.hide(hwnd);
                a.glass = None;
            });
            PostQuitMessage(0);
            return 0;
        }
        _ => {}
    }
    DefWindowProcW(hwnd, msg, w, l)
}

pub fn start(product: product::Product) {
    product::initialize(product);
    run(
        has_arg("--preview"),
        has_arg("--demo"),
        has_arg("--main") || (product != product::Product::Dfacm && !has_arg("--widget")),
    );
}

fn run(sample: bool, demo: bool, show_main: bool) {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let mutex = CreateMutexW(
            null(),
            0,
            wide(&product::current().mutex(sample, demo)).as_ptr(),
        );
        if mutex.is_null() {
            popup(
                null_mut(),
                &format!("无法启动 {}", product::current().title()),
            );
            return;
        }
        if GetLastError() == ERROR_ALREADY_EXISTS {
            workspace::activate_existing(sample, demo);
            CloseHandle(mutex);
            return;
        }
        let path = product::current().data_path();
        let path = if demo || sample { None } else { path };
        let mut data = if demo || sample {
            State::demo()
        } else if let Some(p) = &path {
            match model::load(p) {
                std::result::Result::Ok(data) => data,
                Err(e) => {
                    popup(
                        null_mut(),
                        &format!("本地待办数据无法读取，原文件已保留。\n{}\n{e}", p.display()),
                    );
                    return;
                }
            }
        } else {
            popup(null_mut(), "找不到本地数据目录");
            return;
        };
        if sample {
            #[cfg(test)]
            if std::env::var_os("DFACM_WORKSPACE_TEST").is_some()
                && std::env::var_os("DESKTOP_PRODUCT_TEST").is_none()
            {
                data.integrations = product::Integrations {
                    dfacm: true,
                    github: true,
                    codex: true,
                };
            }
            data.compact = has_arg("--compact");
            data.theme = if has_arg("--dark") {
                Theme::Dark
            } else {
                Theme::Light
            };
        }
        let mut token = 0;
        if GdiplusStartup(
            &mut token,
            &GdiplusStartupInput {
                GdiplusVersion: 1,
                ..std::mem::zeroed()
            },
            null_mut(),
        ) != 0
        {
            popup(null_mut(), "无法初始化 Windows GDI+");
            return;
        }
        let cls = wide(product::current().widget_class());
        let instance = GetModuleHandleW(null());
        let wc = WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            lpszClassName: cls.as_ptr(),
            hInstance: instance,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            ..std::mem::zeroed()
        };
        if RegisterClassW(&wc) == 0 {
            popup(null_mut(), "无法注册桌面卡片");
            return;
        }
        let r = monitor_at(0, 0).rcWork;
        let initial_scale = GetDpiForSystem().max(96) as f32 / 96.;
        let default = (
            r.right - ((W + 25) as f32 * initial_scale) as i32,
            r.top + (29.0 * initial_scale) as i32,
        );
        let (x, y) = data.position.unwrap_or(default);
        let title = wide(product::current().title());
        let hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_LAYERED,
            cls.as_ptr(),
            title.as_ptr(),
            WS_POPUP,
            x,
            y,
            1,
            1,
            null_mut(),
            null_mut(),
            instance,
            null::<c_void>(),
        );
        if hwnd.is_null() {
            popup(null_mut(), "无法创建桌面卡片");
            return;
        }
        let scale = GetDpiForWindow(hwnd).max(96) as f32 / 96.;
        let mut a = App {
            hwnd,
            workspace: workspace::Session::default(),
            edit: null_mut(),
            font: null_mut(),
            edit_brush: null_mut(),
            editing_row: None,
            setting_time: false,
            time_error: false,
            calendar: calendar::Calendar::default(),
            codex: codex::Panel::default(),
            github: if data
                .integrations
                .enabled(product::current(), product::Integration::Github)
            {
                github::Panel::new(path.as_deref())
            } else {
                github::Panel::default()
            },
            review: review::Panel::default(),
            sync: account::Sync::default(),
            entering_code: false,
            in_menu: false,
            notifications: notify::Notifications::default(),
            last_tick: 0,
            removed: Vec::new(),
            tips: tips::Tips::new(hwnd),
            data,
            path,
            art: Art::new(),
            glass: None,
            runtime: glass::Runtime::start().ok(),
            scroll: 0,
            hover: None,
            drag: None,
            dark: false,
            muted: false,
            failed: false,
            scale,
            shell: null_mut(),
            desktop: null_mut(),
            sample,
            movement: None,
        };
        a.home_tile();
        if has_arg("--github") && a.enabled(product::Integration::Github) {
            a.github.open = true;
        } else if has_arg("--codex") && a.enabled(product::Integration::Codex) {
            a.codex.open = true;
            a.load_codex();
        }
        a.dark = a.actual_dark();
        workspace::register(&mut a, demo, show_main);
        a.set_position(x, y, false);
        a.refresh_material();
        a.paint();
        APP.with(|cell| *cell.borrow_mut() = Some(a));
        if !sample {
            SetWindowPos(
                hwnd,
                HWND_BOTTOM,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }
        ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        if !sample
            && !demo
            && product::current() == product::Product::Dfacm
            && startup::available()
            && let Err(error) = startup::configure(None)
        {
            popup(
                hwnd,
                &format!("开机自启动设置失败。仍可正常使用待办。\n{error}"),
            );
        }
        SetTimer(hwnd, 1, SHELL_MS, None);
        app(|a| a.update_shell());
        if show_main {
            PostMessageW(hwnd, OPEN_WORKSPACE, 0, 0);
        }
        let mut msg = std::mem::zeroed::<MSG>();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        APP.with(|cell| *cell.borrow_mut() = None);
        GdiplusShutdown(token);
        CloseHandle(mutex);
    }
}
