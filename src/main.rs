#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![allow(unsafe_op_in_unsafe_fn)]
mod calendar;
mod clock;
mod draw;
mod glass;
mod model;
mod notify;
mod startup;
mod tips;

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
        Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
        WindowsAndMessaging::*,
    },
};

const NAME: &str = "DFACM.Reminders.Widget.1";
const SUBMIT: u32 = WM_APP + 1;
const CANCEL: u32 = WM_APP + 2;
const EDIT_LOST: u32 = WM_APP + 3;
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
            wide("DFACM 待办").as_ptr(),
            MB_ICONWARNING | MB_OK,
        );
    }
}
fn has_arg(s: &str) -> bool {
    std::env::args_os().any(|a| a == s)
}

struct App {
    hwnd: HWND,
    edit: HWND,
    font: HFONT,
    edit_brush: HBRUSH,
    editing_row: Option<usize>,
    setting_time: bool,
    time_error: bool,
    calendar: calendar::Calendar,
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
thread_local! { static APP:RefCell<Option<App>>=const{RefCell::new(None)}; }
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
        if self.calendar.open {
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
            for (idx, t) in self
                .data
                .tasks
                .iter()
                .skip(self.scroll)
                .take(layout.rows)
                .enumerate()
            {
                if t.remind_at.is_none() && t.event_at.is_none() && t.title.chars().count() < 16 {
                    continue;
                }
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
                hints.push(tips::Hint::new(y, y + layout.step, &text));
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
            time_error: self.time_error,
            calendar: &self.calendar,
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
        let mut redraw = self.calendar.poll();
        let now = clock::now();
        if now != self.last_tick {
            if self.last_tick / 60 != now / 60 || now < self.last_tick {
                if self.calendar.open {
                    self.calendar.expire(now, self.layout().calendar_rows());
                }
                redraw |=
                    self.calendar.open || self.data.tasks.iter().any(|t| t.remind_at.is_some());
            }
            self.last_tick = now;
            if self
                .notifications
                .check(self.hwnd, &mut self.data.tasks, now)
            {
                self.commit();
                return;
            }
        }
        if redraw {
            self.paint();
        }
    }
    fn calendar_page(&mut self, refresh: bool) {
        self.hover = None;
        self.stop_motion();
        if self.calendar.open && !refresh {
            self.calendar.open = false;
        } else {
            self.calendar.show(refresh);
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
    fn commit(&mut self) {
        self.scroll = self
            .scroll
            .min(self.data.tasks.len().saturating_sub(self.layout().rows));
        if let Some(p) = &self.path {
            self.failed = model::save(p, &self.data).is_err();
        }
        self.paint();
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
        if self.calendar.open {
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
        unsafe {
            if !self.edit.is_null() {
                SetFocus(self.edit);
                return;
            }
            let r = rect(self.hwnd);
            self.calendar.open = false;
            self.editing_row = index;
            self.setting_time = time;
            self.time_error = false;
            self.edit = CreateWindowExW(
                WS_EX_TOOLWINDOW,
                wide("EDIT").as_ptr(),
                null(),
                WS_POPUP | ES_AUTOHSCROLL as u32 | WS_VISIBLE,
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

unsafe fn menu(hwnd: HWND, l: LPARAM) {
    let (x, y) = signed(l);
    let mut p = POINT { x, y };
    if x == -1 && y == -1 {
        GetCursorPos(&mut p);
    }
    let mut pos = p;
    ScreenToClient(hwnd, &mut pos);
    let Some((theme, compact, done, index, calendar, glass, undo, task, live)) = app(|a| {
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
            a.data.glass,
            !a.removed.is_empty(),
            idx.and_then(|i| a.data.tasks.get(i)).cloned(),
            a.glass.is_some(),
        )
    }) else {
        return;
    };
    let menu = CreatePopupMenu();
    if menu.is_null() {
        return;
    }
    let add = |id, flags, s: &str| {
        AppendMenuW(menu, flags, id, wide(s).as_ptr());
    };
    if calendar {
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
    add(MENU_EXIT, MF_STRING, "退出 DFACM 待办");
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
}

unsafe extern "system" fn window_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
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
            app(|a| {
                a.stop_motion();
                let (x, y) = a.mouse(l);
                let layout = a.layout();
                if layout.add_hit(x, y) {
                    if !a.edit.is_null() {
                        a.submit();
                    } else if a.calendar.open {
                        a.calendar_page(x >= draw::ACTION_X);
                    } else if x >= draw::ACTION_X && !a.failed {
                        a.calendar_page(false);
                    } else {
                        a.open_editor(None, false);
                    }
                } else if a.calendar.open
                    && let Some(row) = layout.calendar_row(x, y)
                {
                    a.import_event(row);
                } else if let Some(i) = a.index(x, y) {
                    if !a.edit.is_null() {
                        a.submit();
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
            });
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
                            if l.add_hit(x, y) {
                                Some(if x >= draw::ACTION_X {
                                    usize::MAX
                                } else {
                                    usize::MAX - 1
                                })
                            } else if a.calendar.open {
                                l.calendar_row(x, y)
                                    .filter(|&n| n + a.calendar.scroll < a.calendar.events.len())
                            } else {
                                a.index(x, y)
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
                if a.calendar.open {
                    let max = a
                        .calendar
                        .events
                        .len()
                        .saturating_sub(a.layout().calendar_rows());
                    let prev = a.calendar.scroll;
                    a.calendar.scroll = if d > 0 {
                        prev.saturating_sub(1)
                    } else {
                        (prev + 1).min(max)
                    };
                    if prev != a.calendar.scroll {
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
                    wide("DFACM 待办").as_ptr(),
                    MB_YESNO | MB_DEFBUTTON2 | MB_ICONWARNING,
                ) == IDYES
            {
                DestroyWindow(hwnd);
            }
            return 0;
        }
        WM_DESTROY => {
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

fn main() {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let demo = has_arg("--demo");
        let sample = has_arg("--preview");
        let mutex = CreateMutexW(
            null(),
            0,
            wide(if sample {
                "Local\\DFACM.Reminders.Preview"
            } else if demo {
                "Local\\DFACM.Reminders.Demo"
            } else {
                "Local\\DFACM.Reminders.App"
            })
            .as_ptr(),
        );
        if mutex.is_null() {
            popup(null_mut(), "无法启动 DFACM 待办");
            return;
        }
        if GetLastError() == ERROR_ALREADY_EXISTS {
            CloseHandle(mutex);
            return;
        }
        let path = std::env::var_os("DFACM_REMINDERS_DATA")
            .filter(|p| !p.is_empty())
            .map(PathBuf::from)
            .or_else(|| {
                std::env::var_os("LOCALAPPDATA")
                    .map(|p| PathBuf::from(p).join(r"DFACM\Reminders\tasks.json"))
            });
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
        let cls = wide(NAME);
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
        let title = wide("DFACM 待办");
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
            edit: null_mut(),
            font: null_mut(),
            edit_brush: null_mut(),
            editing_row: None,
            setting_time: false,
            time_error: false,
            calendar: calendar::Calendar::default(),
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
        a.dark = a.actual_dark();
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
        if startup::available()
            && let Err(error) = startup::configure(None)
        {
            popup(
                hwnd,
                &format!("开机自启动设置失败。仍可正常使用待办。\n{error}"),
            );
        }
        SetTimer(hwnd, 1, SHELL_MS, None);
        app(|a| a.update_shell());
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
