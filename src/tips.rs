//! Native per-row tooltips. Register only the visible rows. The system handles
//! hover timing, screen edges and hiding the tip when the pointer leaves.
use crate::wide;
use std::ptr::{null, null_mut};
use windows_sys::Win32::{
    Foundation::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::{Controls::*, WindowsAndMessaging::*},
};
#[derive(PartialEq)]
pub struct Hint {
    left: i32,
    right: i32,
    top: i32,
    bottom: i32,
    text: Vec<u16>,
}
impl Hint {
    pub fn new(top: i32, bottom: i32, text: &str) -> Self {
        Self {
            left: 19,
            right: 307,
            top,
            bottom,
            text: wide(text),
        }
    }
    pub fn horizontal(mut self, left: i32, right: i32) -> Self {
        self.left = left;
        self.right = right;
        self
    }
}
pub struct Tips {
    hwnd: HWND,
    owner: HWND,
    hints: Vec<Hint>,
    scale: f32,
}
impl Tips {
    pub fn new(owner: HWND) -> Self {
        unsafe {
            InitCommonControlsEx(&INITCOMMONCONTROLSEX {
                dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32,
                dwICC: ICC_WIN95_CLASSES,
            });
            let hwnd = CreateWindowExW(
                WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
                TOOLTIPS_CLASSW,
                null(),
                WS_POPUP | TTS_ALWAYSTIP | TTS_NOPREFIX,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                owner,
                null_mut(),
                GetModuleHandleW(null()),
                null(),
            );
            if !hwnd.is_null() {
                SendMessageW(hwnd, TTM_SETDELAYTIME, TTDT_INITIAL as usize, 650);
                SendMessageW(hwnd, TTM_SETDELAYTIME, TTDT_RESHOW as usize, 300);
            }
            Self {
                hwnd,
                owner,
                hints: Vec::new(),
                scale: 0.,
            }
        }
    }
    pub fn update(&mut self, hints: Vec<Hint>, scale: f32) {
        unsafe {
            if self.hwnd.is_null() || (self.hints == hints && self.scale == scale) {
                return;
            }
            let mut info = TTTOOLINFOW {
                cbSize: size_of::<TTTOOLINFOW>() as u32,
                hwnd: self.owner,
                uFlags: TTF_SUBCLASS | TTF_TRANSPARENT,
                ..std::mem::zeroed()
            };
            SendMessageW(self.hwnd, TTM_POP, 0, 0);
            for i in 1..=self.hints.len() {
                info.uId = i;
                SendMessageW(
                    self.hwnd,
                    TTM_DELTOOLW,
                    0,
                    (&info as *const TTTOOLINFOW) as isize,
                );
            }
            self.hints = hints;
            self.scale = scale;
            let dip = |x: i32| (x as f32 * scale).round() as i32;
            SendMessageW(self.hwnd, TTM_SETMAXTIPWIDTH, 0, dip(315) as isize);
            for (i, hint) in self.hints.iter_mut().enumerate() {
                info.uId = i + 1;
                info.rect = RECT {
                    left: dip(hint.left),
                    top: dip(hint.top),
                    right: dip(hint.right),
                    bottom: dip(hint.bottom),
                };
                info.lpszText = hint.text.as_mut_ptr();
                SendMessageW(
                    self.hwnd,
                    TTM_ADDTOOLW,
                    0,
                    (&info as *const TTTOOLINFOW) as isize,
                );
            }
        }
    }
}
