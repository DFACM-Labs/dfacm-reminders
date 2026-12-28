//! Transient Shell notifications. Only mark an alarm sent when Explorer accepted it.
use crate::{clock, model::Task};
use std::{
    ptr::{null, null_mut},
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::HWND,
    System::LibraryLoader::GetModuleHandleW,
    UI::{
        Shell::*,
        WindowsAndMessaging::{IDI_INFORMATION, LoadIconW},
    },
};
fn fill(dest: &mut [u16], s: &str) {
    let mut n = 0;
    for c in s.chars() {
        if n + c.len_utf16() >= dest.len() {
            break;
        }
        n += c.encode_utf16(&mut dest[n..]).len();
    }
    dest[n] = 0;
}
fn entry(hwnd: HWND) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: 1,
        ..unsafe { std::mem::zeroed() }
    }
}
#[derive(Default)]
pub struct Notifications {
    visible: Option<Instant>,
    retry: Option<Instant>,
}
impl Notifications {
    pub fn hide(&mut self, hwnd: HWND) {
        if self.visible.take().is_some() {
            unsafe {
                Shell_NotifyIconW(NIM_DELETE, &entry(hwnd));
            }
        }
    }
    fn show(&mut self, hwnd: HWND, title: &str, body: &str) -> bool {
        unsafe {
            let mut n = entry(hwnd);
            n.hIcon = LoadIconW(GetModuleHandleW(null()), std::ptr::without_provenance(1));
            if n.hIcon.is_null() {
                n.hIcon = LoadIconW(null_mut(), IDI_INFORMATION);
            }
            fill(&mut n.szTip, crate::product::current().title());
            fill(&mut n.szInfoTitle, title);
            fill(&mut n.szInfo, body);
            n.uFlags = NIF_TIP | NIF_ICON;
            if self.visible.is_none() && Shell_NotifyIconW(NIM_ADD, &n) == 0 {
                return false;
            }
            self.visible = Some(Instant::now());
            n.uFlags = NIF_INFO;
            n.dwInfoFlags = NIIF_INFO | NIIF_RESPECT_QUIET_TIME;
            if Shell_NotifyIconW(NIM_MODIFY, &n) == 0 {
                self.hide(hwnd);
                return false;
            }
            true
        }
    }
    pub fn github(&mut self, hwnd: HWND, count: usize) -> bool {
        if self.visible.is_some() || self.retry.is_some() {
            return false;
        }
        let title = format!("GitHub · {count} 项稍后提醒");
        if self.show(hwnd, &title, "请打开桌面待办的 GitHub 面板查看。") {
            true
        } else {
            self.retry = Some(Instant::now());
            false
        }
    }
    pub fn check(&mut self, hwnd: HWND, tasks: &mut [Task], now: i64) -> bool {
        if self
            .visible
            .is_some_and(|t| t.elapsed() >= Duration::from_secs(40))
        {
            self.hide(hwnd);
        }
        if self
            .retry
            .is_some_and(|t| t.elapsed() < Duration::from_secs(30))
        {
            return false;
        }
        self.retry = None;
        let mut due = tasks.iter().filter(|t| t.due(now));
        let Some(first) = due.next() else {
            return false;
        };
        let count = due.count() + 1;
        let title = if count == 1 {
            "DFACM 待办提醒".to_owned()
        } else {
            format!("DFACM · {count} 项待办到时间了")
        };
        let body = if count > 1 {
            tasks
                .iter()
                .filter(|t| t.due(now))
                .take(3)
                .map(|t| t.title.chars().take(38).collect::<String>())
                .collect::<Vec<_>>()
                .join("\n")
        } else if let Some(at) = first.event_at {
            format!("{}   {}", clock::label(at, now), first.title)
        } else {
            first.title.clone()
        };
        if !self.show(hwnd, &title, &body) {
            self.retry = Some(Instant::now());
            return false;
        }
        for task in tasks.iter_mut().filter(|t| t.due(now)) {
            task.notified = true;
        }
        true
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn notification_does_not_split_surrogate_pairs() {
        let mut s = [0; 4];
        fill(&mut s, "测试🕓");
        assert_eq!(&s, [0x6d4b, 0x8bd5, 0, 0].as_slice());
    }
}
