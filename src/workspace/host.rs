//! Resizable Win32 owner of an offline, private WebView2. Closing this window
//! releases the renderer. The widget remains the sole owner of application data.
use super::{Command, Page, Session};
use crate::{OPEN_WORKSPACE, app, monitor_at, product, rect, wide};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::Value;
use std::ptr::{null, null_mut};
use webview_windows::{
    Win32::Foundation::{HWND as Parent, RECT as Bounds},
    core::{Interface, PCWSTR, PWSTR, Result},
};
use webview2_com::{Microsoft::Web::WebView2::Win32::*, *};
use windows_sys::Win32::{
    Foundation::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::{HiDpi::GetDpiForWindow, Shell::ShellExecuteW, WindowsAndMessaging::*},
};

const MESSAGE: u32 = WM_APP + 21;
const FAILED: u32 = WM_APP + 22;

fn html() -> String {
    let mut page = include_str!("index.html")
        .replace("/*STYLE*/", include_str!("main.css"))
        .replace("/*SCRIPT*/", include_str!("main.js"));
    page = page
        .replace("@title@", product::current().title())
        .replace("@product@", product::current().slug());
    if product::current() != product::Product::Dfacm {
        page = page
            .replace(
                "data-site=\"home\" title=\"访问 d&f 算法网\"",
                "title=\"返回首页\" data-click=\"home\"",
            )
            .replace(
                "<strong>d&amp;f</strong><span>算法网</span>",
                &format!("<strong>{}</strong>", product::current().title()),
            );
        let mut icon = std::io::Cursor::new(Vec::new());
        product::current()
            .icon()
            .write_to(&mut icon, image::ImageFormat::Png)
            .expect("icon PNG");
        page = page.replace("@logo@", &STANDARD.encode(icon.into_inner()));
    }
    for (name, bytes) in [
        ("logo", include_bytes!("logo.png").as_slice()),
        ("team", include_bytes!("team.webp")),
        ("lake", include_bytes!("lake.webp")),
        ("moon", include_bytes!("moon.webp")),
        ("calendar", include_bytes!("calendar.webp")),
        ("contest", include_bytes!("contest.webp")),
        ("ai", include_bytes!("ai.webp")),
        ("problems", include_bytes!("problems.webp")),
    ] {
        page = page.replace(&format!("@{name}@"), &STANDARD.encode(bytes));
    }
    #[cfg(test)]
    let page = page.replace(
        "</body>",
        &format!(
            "<script>{}</script></body>",
            if std::env::var_os("DESKTOP_PRODUCT_TEST").is_some() {
                include_str!("../../tests/product_scenario.js")
            } else {
                include_str!("../../tests/workspace_scenario.js")
            }
        ),
    );
    page
}

pub(super) struct Browser {
    controller: ICoreWebView2Controller,
    web: ICoreWebView2,
}
impl Drop for Browser {
    fn drop(&mut self) {
        unsafe {
            let _ = self.controller.Close();
        }
    }
}
impl Browser {
    pub(super) fn send(&self, value: Value) {
        unsafe {
            let _ = self
                .web
                .PostWebMessageAsJson(PCWSTR(wide(&value.to_string()).as_ptr()));
        }
    }
    unsafe fn attach(hwnd: HWND, controller: ICoreWebView2Controller) -> Result<()> {
        let web = controller.CoreWebView2()?;
        let browser = Self { controller, web };
        let web = &browser.web;
        let settings: ICoreWebView2Settings4 = web.Settings()?.cast()?;
        settings.SetAreDefaultContextMenusEnabled(false)?;
        settings.SetAreDevToolsEnabled(false)?;
        settings.SetIsStatusBarEnabled(false)?;
        settings.SetAreHostObjectsAllowed(false)?;
        settings.SetAreBrowserAcceleratorKeysEnabled(false)?;
        settings.SetIsPasswordAutosaveEnabled(false)?;
        settings.SetIsGeneralAutofillEnabled(false)?;
        settings.SetIsZoomControlEnabled(false)?;
        browser
            .controller
            .cast::<ICoreWebView2Controller4>()?
            .SetAllowExternalDrop(false)?;
        let mut token = 0;
        let mut first = true;
        web.add_NavigationStarting(
            &NavigationStartingEventHandler::create(Box::new(move |_, args| {
                // Only our initial NavigateToString is allowed in the privileged view.
                if let Some(args) = args {
                    args.SetCancel(!first)?;
                    first = false;
                }
                Ok(())
            })),
            &mut token,
        )?;
        web.add_NewWindowRequested(
            &NewWindowRequestedEventHandler::create(Box::new(|_, args| {
                if let Some(args) = args {
                    args.SetHandled(true)?;
                }
                Ok(())
            })),
            &mut token,
        )?;
        web.add_WebMessageReceived(
            &WebMessageReceivedEventHandler::create(Box::new(move |_, args| {
                let Some(args) = args else { return Ok(()) };
                let mut raw = PWSTR::null();
                args.Source(&mut raw)?;
                if CoTaskMemPWSTR::from(raw).to_string() != "about:blank" {
                    return Ok(());
                }
                args.WebMessageAsJson(&mut raw)?;
                let json = CoTaskMemPWSTR::from(raw).to_string();
                if json.len() <= 16384
                    && let Ok(command) = serde_json::from_str::<Command>(&json)
                {
                    app(|a| {
                        if a.workspace.hwnd == hwnd && a.workspace.commands.len() < 64 {
                            a.workspace.commands.push_back(command);
                            PostMessageW(hwnd, MESSAGE, 0, 0);
                        }
                    });
                }
                Ok(())
            })),
            &mut token,
        )?;
        let mut r = std::mem::zeroed();
        GetClientRect(hwnd, &mut r);
        browser.controller.SetBounds(Bounds {
            right: r.right,
            bottom: r.bottom,
            ..Default::default()
        })?;
        browser.controller.SetIsVisible(true)?;
        web.NavigateToString(PCWSTR(wide(&html()).as_ptr()))?;
        app(|a| {
            if a.workspace.hwnd == hwnd {
                a.workspace.browser = Some(browser);
            }
        });
        Ok(())
    }
}

fn current(hwnd: HWND) -> bool {
    app(|a| a.workspace.hwnd == hwnd).unwrap_or(false)
}
unsafe fn create_browser(hwnd: HWND, preview: bool) -> Result<()> {
    let folder = std::env::var_os("LOCALAPPDATA")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join(product::current().relative_directory())
        .join(if preview {
            "PreviewWebView"
        } else {
            "WorkspaceWebView"
        });
    let created =
        CreateCoreWebView2ControllerCompletedHandler::create(Box::new(move |hr, controller| {
            if current(hwnd) {
                if let Some(c) = controller.filter(|_| hr.is_ok()) {
                    if Browser::attach(hwnd, c).is_err() {
                        PostMessageW(hwnd, FAILED, 0, 0);
                    }
                } else {
                    PostMessageW(hwnd, FAILED, 0, 0);
                }
            } else if let Some(c) = controller {
                let _ = c.Close();
            }
            Ok(())
        }));
    let handler =
        CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(move |hr, env| {
            if !current(hwnd) {
                return Ok(());
            }
            let init = |env: ICoreWebView2Environment| -> Result<()> {
                let env: ICoreWebView2Environment10 = env.cast()?;
                let options = env.CreateCoreWebView2ControllerOptions()?;
                options.SetIsInPrivateModeEnabled(true)?;
                env.CreateCoreWebView2ControllerWithOptions(Parent(hwnd), &options, &created)
            };
            if hr.is_err() || env.is_none_or(|e| init(e).is_err()) {
                PostMessageW(hwnd, FAILED, 0, 0);
            }
            Ok(())
        }));
    CreateCoreWebView2EnvironmentWithOptions(
        PCWSTR::null(),
        PCWSTR(wide(&folder.to_string_lossy()).as_ptr()),
        None,
        &handler,
    )
}

fn mode(sample: bool, demo: bool) -> usize {
    if sample {
        2
    } else if demo {
        3
    } else {
        1
    }
}
pub(super) fn register(hwnd: HWND, sample: bool, demo: bool) {
    unsafe {
        SetPropW(
            hwnd,
            wide(&format!("{}.Instance", product::current().identity())).as_ptr(),
            mode(sample, demo) as HANDLE,
        );
    }
}
pub fn activate_existing(sample: bool, demo: bool) {
    unsafe {
        let mut found = null_mut();
        loop {
            found = FindWindowExW(
                null_mut(),
                found,
                wide(product::current().widget_class()).as_ptr(),
                null(),
            );
            if found.is_null() {
                break;
            }
            if GetPropW(
                found,
                wide(&format!("{}.Instance", product::current().identity())).as_ptr(),
            ) as usize
                == mode(sample, demo)
            {
                let mut pid = 0;
                GetWindowThreadProcessId(found, &mut pid);
                AllowSetForegroundWindow(pid);
                PostMessageW(found, OPEN_WORKSPACE, 0, 0);
                break;
            }
        }
    }
}
pub fn close() {
    if let Some(hwnd) = app(|a| a.workspace.hwnd).filter(|h| !h.is_null()) {
        unsafe {
            DestroyWindow(hwnd);
        }
    }
}
pub(super) fn open(hwnd: HWND, url: &str) -> std::result::Result<(), &'static str> {
    let result = unsafe {
        ShellExecuteW(
            hwnd,
            wide("open").as_ptr(),
            wide(url).as_ptr(),
            null(),
            null(),
            SW_SHOWNORMAL,
        )
    };
    if result as isize <= 32 {
        Err("浏览器未打开，请检查默认浏览器设置")
    } else {
        Ok(())
    }
}

pub unsafe fn show(widget: HWND) {
    let Some((existing, preview, page)) = app(|a| {
        if !a.edit.is_null() {
            a.submit();
        }
        let page = if a.github.open {
            Page::Github
        } else if a.codex.open {
            Page::Codex
        } else if a.calendar.open {
            Page::Calendar
        } else {
            Page::Tasks
        };
        (a.workspace.hwnd, a.path.is_none(), page)
    }) else {
        return;
    };
    if !existing.is_null() {
        if IsIconic(existing) != 0 {
            ShowWindow(existing, SW_RESTORE);
        }
        SetForegroundWindow(existing);
        return;
    }
    let cls = wide(product::current().window_class());
    let instance = GetModuleHandleW(null());
    let wc = WNDCLASSW {
        lpfnWndProc: Some(window_proc),
        lpszClassName: cls.as_ptr(),
        hInstance: instance,
        hCursor: LoadCursorW(null_mut(), IDC_ARROW),
        hIcon: LoadIconW(instance, std::ptr::without_provenance(1)),
        hbrBackground: (windows_sys::Win32::Graphics::Gdi::COLOR_WINDOW + 1) as _,
        ..std::mem::zeroed()
    };
    RegisterClassW(&wc);
    let pos = rect(widget);
    let r = monitor_at((pos.left + pos.right) / 2, (pos.top + pos.bottom) / 2).rcWork;
    let scale = GetDpiForWindow(widget).max(96) as f32 / 96.;
    let width = ((1220. * scale) as i32).min(r.right - r.left - 24);
    let height = ((850. * scale) as i32).min(r.bottom - r.top - 24);
    let title = format!(
        "{}{}",
        product::current().title(),
        if preview { " · 演示" } else { "" }
    );
    let hwnd = CreateWindowExW(
        WS_EX_APPWINDOW,
        cls.as_ptr(),
        wide(&title).as_ptr(),
        WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
        (r.left + r.right - width) / 2,
        (r.top + r.bottom - height) / 2,
        width,
        height,
        null_mut(),
        null_mut(),
        instance,
        null(),
    );
    if hwnd.is_null() {
        crate::popup(widget, "无法创建待办主界面");
        return;
    }
    app(|a| {
        a.workspace = Session {
            hwnd,
            page,
            ..Session::default()
        }
    });
    ShowWindow(hwnd, SW_SHOWNORMAL);
    SetForegroundWindow(hwnd);
    if create_browser(hwnd, preview).is_err() {
        PostMessageW(hwnd, FAILED, 0, 0);
    }
}

unsafe extern "system" fn window_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
        MESSAGE => {
            app(|a| {
                if a.workspace.hwnd == hwnd
                    && let Some(cmd) = a.workspace.commands.pop_front()
                {
                    a.dispatch(cmd);
                }
            });
            return 0;
        }
        FAILED => {
            if current(hwnd) {
                crate::popup(
                    hwnd,
                    "主界面初始化失败，请检查 Microsoft Edge WebView2 运行时。桌面磁贴仍可使用。",
                );
                DestroyWindow(hwnd);
            }
            return 0;
        }
        WM_GETMINMAXINFO => {
            let scale = GetDpiForWindow(hwnd).max(96) as f32 / 96.;
            (*(l as *mut MINMAXINFO)).ptMinTrackSize = POINT {
                x: (510. * scale) as i32,
                y: (490. * scale) as i32,
            };
            return 0;
        }
        WM_DPICHANGED => {
            let r = *(l as *const RECT);
            SetWindowPos(
                hwnd,
                null_mut(),
                r.left,
                r.top,
                r.right - r.left,
                r.bottom - r.top,
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
            return 0;
        }
        WM_SIZE | WM_MOVE | WM_SETFOCUS => {
            if let Some(c) =
                app(|a| a.workspace.browser.as_ref().map(|b| b.controller.clone())).flatten()
            {
                match msg {
                    WM_SIZE => {
                        let _ = c.SetIsVisible(w != SIZE_MINIMIZED as usize);
                        if w != SIZE_MINIMIZED as usize {
                            let mut r = std::mem::zeroed();
                            GetClientRect(hwnd, &mut r);
                            let _ = c.SetBounds(Bounds {
                                right: r.right,
                                bottom: r.bottom,
                                ..Default::default()
                            });
                        }
                    }
                    WM_MOVE => {
                        let _ = c.NotifyParentWindowPositionChanged();
                    }
                    _ => {
                        let _ = c.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC);
                    }
                }
            }
            return 0;
        }
        WM_DESTROY => {
            let old = app(|a| {
                if !a.codex.open {
                    a.codex = crate::codex::Panel::default();
                }
                std::mem::take(&mut a.workspace)
            });
            drop(old);
            return 0;
        }
        _ => (),
    }
    DefWindowProcW(hwnd, msg, w, l)
}

#[test]
fn offline_document_fits_webview() {
    let page = html();
    assert!(page.len() < 2_000_000);
    assert!(!page.contains("/*SCRIPT*/") && !page.contains("@team@"));
    assert!(page.contains("default-src 'none'"));
}
