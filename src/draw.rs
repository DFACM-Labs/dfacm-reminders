use crate::{calendar::Calendar, clock, model::State, wide};
use image::{RgbImage, imageops::FilterType};
use std::{
    ffi::c_void,
    path::PathBuf,
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::{Gdi::*, GdiPlus::*},
    UI::WindowsAndMessaging::*,
};

pub const W: i32 = 326;
pub const CODEX_X: i32 = 123;
pub const ACTION_X: i32 = 202;
pub const GH_MIDDLE: i32 = 108;
pub const GH_RIGHT: i32 = 225;
const RELATED_X: i32 = 204;
pub const PAD: i32 = 9;
#[derive(Clone, Copy)]
pub struct Layout {
    pub height: i32,
    pub start: i32,
    pub step: i32,
    pub rows: usize,
    pub input: i32,
}
impl Layout {
    pub fn new(compact: bool) -> Self {
        if compact {
            Self {
                height: 186,
                start: 45,
                step: 29,
                rows: 3,
                input: 132,
            }
        } else {
            Self {
                height: 326,
                start: 54,
                step: 36,
                rows: 6,
                input: 271,
            }
        }
    }
    pub fn github_hit(&self, x: i32, y: i32) -> bool {
        (156..249).contains(&x) && (self.start - 32..self.start).contains(&y)
    }
    pub fn workspace_hit(&self, x: i32, y: i32) -> bool {
        (119..151).contains(&x) && (self.start - 32..self.start).contains(&y)
    }
    pub fn related_hit(&self, x: i32, y: i32) -> bool {
        (RELATED_X..302).contains(&x) && (self.start..self.start + 22).contains(&y)
    }
    pub fn member_hit(&self, x: i32, y: i32) -> Option<bool> {
        ((212..304).contains(&x) && (self.start - 30..self.start - 2).contains(&y))
            .then_some(x >= 258)
    }
    pub fn calendar_rows(&self) -> usize {
        ((self.input - self.start) / 43) as usize
    }
    pub fn calendar_row(&self, x: i32, y: i32) -> Option<usize> {
        if !(19..307).contains(&x) || y < self.start {
            return None;
        }
        let n = ((y - self.start) / 43) as usize;
        (n < self.calendar_rows()).then_some(n)
    }
    pub fn add_hit(&self, x: i32, y: i32) -> bool {
        (20..306).contains(&x) && (self.input..self.input + 37).contains(&y)
    }
    pub fn row(&self, x: i32, y: i32) -> Option<usize> {
        if !(19..307).contains(&x)
            || !(self.start..self.start + self.rows as i32 * self.step).contains(&y)
        {
            return None;
        }
        Some(((y - self.start) / self.step) as usize)
    }
}
const PARGB: i32 = 0x000e200b;

pub struct Art {
    pub wallpaper: Option<RgbImage>,
    pub logo: Vec<u8>,
}
impl Art {
    pub fn new() -> Self {
        let mut a = Self {
            wallpaper: None,
            logo: crate::product::current()
                .icon()
                .resize_exact(48, 48, FilterType::Lanczos3)
                .to_rgba8()
                .into_raw(),
        };
        a.reload();
        a
    }
    pub fn reload(&mut self) {
        let mut p = [0u16; 1024];
        self.wallpaper = unsafe {
            (SystemParametersInfoW(
                SPI_GETDESKWALLPAPER,
                p.len() as u32,
                p.as_mut_ptr().cast(),
                0,
            ) != 0)
                .then(|| {
                    PathBuf::from(String::from_utf16_lossy(
                        &p[..p.iter().position(|&v| v == 0).unwrap_or(p.len())],
                    ))
                })
        }
        .and_then(|path| image::open(path).ok())
        .map(|im| im.resize(480, 320, FilterType::Triangle).to_rgb8());
    }
    fn tile(&self, pos: &RECT, monitor: &RECT, dark: bool, muted: bool, live: bool) -> Vec<u8> {
        let mut buf = vec![0u8; 64 * 64 * 4];
        let light = if muted {
            [245., 246., 249.]
        } else {
            [251., 251., 255.]
        };
        let dark_bg = if muted {
            [44., 45., 49.]
        } else {
            [35., 36., 46.]
        };
        let surface = if dark { dark_bg } else { light };
        for y in 0..64 {
            for x in 0..64 {
                let base = if live {
                    surface
                } else if let Some(w) = &self.wallpaper {
                    let (iw, ih) = (w.width() as f32, w.height() as f32);
                    let (mw, mh) = (
                        (monitor.right - monitor.left).max(1) as f32,
                        (monitor.bottom - monitor.top).max(1) as f32,
                    );
                    let fit = (mw / iw).max(mh / ih);
                    let sx = (((pos.left - monitor.left) as f32
                        + (pos.right - pos.left) as f32 * x as f32 / 63.
                        - mw / 2.)
                        / fit
                        + iw / 2.) as i32;
                    let sy = (((pos.top - monitor.top) as f32
                        + (pos.bottom - pos.top) as f32 * y as f32 / 63.
                        - mh / 2.)
                        / fit
                        + ih / 2.) as i32;
                    let mut avg = [0.; 3];
                    for dy in [-12, -6, 0, 6, 12] {
                        for dx in [-12, -6, 0, 6, 12] {
                            let p = w.get_pixel(
                                (sx + dx).clamp(0, iw as i32 - 1) as u32,
                                (sy + dy).clamp(0, ih as i32 - 1) as u32,
                            );
                            for c in 0..3 {
                                avg[c] += f32::from(p[c]) / 25.;
                            }
                        }
                    }
                    avg
                } else {
                    [167., 161., 201.]
                };
                let blend = if muted {
                    0.16
                } else if dark {
                    0.19
                } else {
                    0.10
                };
                let luma = (base[0] * 0.21 + base[1] * 0.72 + base[2] * 0.07) * 0.8 + 26.;
                let glare =
                    (1. - y as f32 / 63.) * (1. - x as f32 / 90.) * if dark { 14. } else { 16. };
                let i = (y * 64 + x) * 4;
                for c in 0..3 {
                    buf[i + 2 - c] = (surface[c] * (1. - blend)
                        + if muted { luma * blend } else { base[c] * blend }
                        + glare)
                        .clamp(0., 255.) as u8;
                }
                // Keep text opaque, but leave a little real desktop colour in the material.
                let opacity = if live {
                    let edge = (1. - y as f32 / 63.) * (1. - x as f32 / 80.);
                    (if dark { 151 } else { 158 })
                        + (edge * 30.) as u16
                        + if muted { 10 } else { 0 }
                } else if muted {
                    230u16
                } else if dark {
                    235
                } else {
                    241
                };
                for v in &mut buf[i..i + 3] {
                    *v = ((*v as u16 * opacity + 127) / 255) as u8;
                }
                buf[i + 3] = opacity as u8;
            }
        }
        buf
    }
}

struct Surface {
    dc: HDC,
    old: HGDIOBJ,
    bmp: HBITMAP,
    p: *mut c_void,
    w: i32,
    h: i32,
}
impl Surface {
    unsafe fn new(w: i32, h: i32) -> Option<Self> {
        unsafe {
            let dc = CreateCompatibleDC(null_mut());
            if dc.is_null() {
                return None;
            }
            let mut bi = std::mem::zeroed::<BITMAPINFO>();
            bi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
            bi.bmiHeader.biWidth = w;
            bi.bmiHeader.biHeight = -h;
            bi.bmiHeader.biPlanes = 1;
            bi.bmiHeader.biBitCount = 32;
            let mut p = null_mut();
            let bmp = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &mut p, null_mut(), 0);
            if bmp.is_null() {
                DeleteDC(dc);
                return None;
            }
            let old = SelectObject(dc, bmp);
            Some(Self {
                dc,
                old,
                bmp,
                p,
                w,
                h,
            })
        }
    }
}
impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteObject(self.bmp);
            DeleteDC(self.dc);
        }
    }
}

struct Canvas {
    g: *mut GpGraphics,
}
impl Drop for Canvas {
    fn drop(&mut self) {
        unsafe {
            GdipDeleteGraphics(self.g);
        }
    }
}
impl Canvas {
    fn path(x: f32, y: f32, w: f32, h: f32, r: f32) -> *mut GpPath {
        unsafe {
            let mut p = null_mut();
            GdipCreatePath(FillModeAlternate, &mut p);
            let d = r * 2.;
            for (a, b, c) in [
                (x, y, 180.),
                (x + w - d, y, 270.),
                (x + w - d, y + h - d, 0.),
                (x, y + h - d, 90.),
            ] {
                GdipAddPathArc(p, a, b, d, d, c, 90.);
            }
            GdipClosePathFigure(p);
            p
        }
    }
    fn brush(c: u32) -> *mut GpSolidFill {
        unsafe {
            let mut b = null_mut();
            GdipCreateSolidFill(c, &mut b);
            b
        }
    }
    fn pen(c: u32, w: f32) -> *mut GpPen {
        unsafe {
            let mut p = null_mut();
            GdipCreatePen1(c, w, UnitPixel, &mut p);
            GdipSetPenStartCap(p, LineCapRound);
            GdipSetPenEndCap(p, LineCapRound);
            p
        }
    }
    fn round(&self, r: [f32; 4], rad: f32, fill: u32, stroke: u32) {
        unsafe {
            let p = Self::path(r[0], r[1], r[2], r[3], rad);
            if fill != 0 {
                let b = Self::brush(fill);
                GdipFillPath(self.g, b.cast(), p);
                GdipDeleteBrush(b.cast());
            }
            if stroke != 0 {
                let pen = Self::pen(stroke, 1.);
                GdipDrawPath(self.g, pen, p);
                GdipDeletePen(pen);
            }
            GdipDeletePath(p);
        }
    }
    fn line(&self, x: f32, y: f32, x2: f32, y2: f32, c: u32, width: f32) {
        unsafe {
            let p = Self::pen(c, width);
            GdipDrawLine(self.g, p, x, y, x2, y2);
            GdipDeletePen(p);
        }
    }
    fn circle(&self, x: f32, y: f32, d: f32, fill: u32, stroke: u32) {
        unsafe {
            if fill != 0 {
                let b = Self::brush(fill);
                GdipFillEllipse(self.g, b.cast(), x, y, d, d);
                GdipDeleteBrush(b.cast());
            }
            if stroke != 0 {
                let p = Self::pen(stroke, 1.55);
                GdipDrawEllipse(self.g, p, x, y, d, d);
                GdipDeletePen(p);
            }
        }
    }
    fn label(&self, s: &str, r: [f32; 4], size: f32, col: u32, bold: bool, align: StringAlignment) {
        self.text(s, r, size, col, bold, Some(align));
    }
    fn text(
        &self,
        s: &str,
        r: [f32; 4],
        size: f32,
        col: u32,
        bold: bool,
        align: Option<StringAlignment>,
    ) {
        unsafe {
            let mut family = null_mut();
            let mut font = null_mut();
            let mut fmt = null_mut();
            let is_cjk = s.chars().any(|c| c as u32 >= 0x2e80);
            if GdipCreateFontFamilyFromName(
                wide(if is_cjk {
                    "Microsoft YaHei"
                } else {
                    "Segoe UI"
                })
                .as_ptr(),
                null_mut(),
                &mut family,
            ) != 0
            {
                GdipGetGenericFontFamilySansSerif(&mut family);
            }
            if GdipCreateFont(
                family,
                size,
                if bold {
                    FontStyleBold
                } else {
                    FontStyleRegular
                },
                UnitPixel,
                &mut font,
            ) == 0
            {
                GdipCreateStringFormat(
                    if align.is_some() {
                        StringFormatFlagsNoWrap
                    } else {
                        StringFormatFlagsLineLimit
                    },
                    0,
                    &mut fmt,
                );
                GdipSetStringFormatTrimming(fmt, StringTrimmingEllipsisCharacter);
                GdipSetStringFormatAlign(fmt, align.unwrap_or(StringAlignmentNear));
                GdipSetStringFormatLineAlign(
                    fmt,
                    if align.is_some() {
                        StringAlignmentCenter
                    } else {
                        StringAlignmentNear
                    },
                );
                let b = Self::brush(col);
                let v = wide(s);
                GdipDrawString(
                    self.g,
                    v.as_ptr(),
                    v.len() as i32 - 1,
                    font,
                    &RectF {
                        X: r[0],
                        Y: r[1],
                        Width: r[2],
                        Height: r[3],
                    },
                    fmt,
                    b.cast(),
                );
                GdipDeleteBrush(b.cast());
                GdipDeleteStringFormat(fmt);
                GdipDeleteFont(font);
            }
            if !family.is_null() {
                GdipDeleteFontFamily(family);
            }
        }
    }
    fn raw_image(&self, buf: &[u8], sw: i32, sh: i32, r: [i32; 4]) {
        unsafe {
            let mut im = null_mut();
            if GdipCreateBitmapFromScan0(sw, sh, sw * 4, PARGB, buf.as_ptr(), &mut im) == 0 {
                GdipDrawImageRectI(self.g, im.cast(), r[0], r[1], r[2], r[3]);
                GdipDisposeImage(im.cast());
            }
        }
    }
}

// Reorder only the visible rows. The persisted model already contains the final order.
#[derive(Clone, Copy)]
pub struct Motion {
    pub from: usize,
    pub to: usize,
    pub progress: f32,
}
impl Motion {
    fn position(self, index: usize) -> (f32, f32, f32) {
        let t = self.progress;
        if t >= 1. {
            return (index as f32, 1., 1.);
        }
        let pop = if t < 0.46 {
            1. + (t / 0.46 * std::f32::consts::PI).sin() * 0.14
        } else {
            1.
        };
        if index == self.to {
            if self.from == self.to {
                return (index as f32, 1., pop);
            }
            if t < 0.6 {
                return (self.from as f32, ((0.6 - t) / 0.30).clamp(0., 1.), pop);
            }
            return (index as f32, ((t - 0.72) / 0.28).clamp(0., 1.), 1.);
        }
        let offset = if self.from <= index && index < self.to {
            1.
        } else if self.to < index && index <= self.from {
            -1.
        } else {
            0.
        };
        let x = ((t - 0.40) / 0.60).clamp(0., 1.);
        (index as f32 + offset * (1. - x * x * (3. - 2. * x)), 1., 1.)
    }
}
fn faded(c: u32, opacity: f32) -> u32 {
    ((((c >> 24) as f32 * opacity).round() as u32) << 24) | (c & 0xffffff)
}

pub struct View<'a> {
    pub state: &'a State,
    pub art: &'a Art,
    pub pos: RECT,
    pub monitor: RECT,
    pub scale: f32,
    pub dark: bool,
    pub live: bool,
    pub muted: bool,
    pub editing: bool,
    pub calendar: &'a Calendar,
    pub codex: &'a crate::codex::Panel,
    pub github: &'a crate::github::Panel,
    pub setting_time: bool,
    pub account_title: Option<&'a str>,
    pub time_error: bool,
    pub scroll: usize,
    pub hover: Option<(i32, i32)>,
    pub failed: bool,
    pub motion: Option<Motion>,
}

impl View<'_> {
    pub fn paint(&self, hwnd: HWND, glass: &mut Option<crate::glass::Glass>) -> bool {
        unsafe {
            let w = (W as f32 * self.scale).round() as i32;
            let h = (Layout::new(self.state.compact).height as f32 * self.scale).round() as i32;
            let Some(s) = Surface::new(w, h) else {
                return false;
            };
            let px = std::slice::from_raw_parts_mut(s.p.cast::<u8>(), (w * h * 4) as usize);
            px.fill(0);
            let mut bitmap = null_mut();
            if GdipCreateBitmapFromScan0(s.w, s.h, s.w * 4, PARGB, px.as_ptr(), &mut bitmap) != 0 {
                return false;
            }
            let mut g = null_mut();
            if GdipGetImageGraphicsContext(bitmap.cast(), &mut g) != 0 {
                GdipDisposeImage(bitmap.cast());
                return false;
            }
            let c = Canvas { g };
            GdipSetPageUnit(g, UnitPixel);
            GdipScaleWorldTransform(g, self.scale, self.scale, MatrixOrderAppend);
            GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
            GdipSetPixelOffsetMode(g, PixelOffsetModeHighQuality);
            GdipSetInterpolationMode(g, InterpolationModeHighQualityBicubic);
            GdipSetTextRenderingHint(g, TextRenderingHintAntiAliasGridFit);
            self.card(&c);
            drop(c);
            GdipDisposeImage(bitmap.cast());
            if let Some(material) = glass {
                match material.draw(w, h, self.scale, px) {
                    std::result::Result::Ok(()) => {
                        // A visually transparent hit mask for the same HWND. Composition
                        // renders both the clipped backdrop and sharp foreground above it.
                        for b in px.as_chunks_mut::<4>().0 {
                            if b[3] != 0 {
                                b.copy_from_slice(&[0, 0, 0, 1]);
                            }
                        }
                    }
                    Err(e) => {
                        eprintln!("Composition failed {e:?}");
                        *glass = None;
                    }
                }
            }
            UpdateLayeredWindow(
                hwnd,
                null_mut(),
                null(),
                &SIZE { cx: w, cy: h },
                s.dc,
                &POINT { x: 0, y: 0 },
                0,
                &BLENDFUNCTION {
                    BlendOp: AC_SRC_OVER as u8,
                    BlendFlags: 0,
                    SourceConstantAlpha: 255,
                    AlphaFormat: AC_SRC_ALPHA as u8,
                },
                ULW_ALPHA,
            ) != 0
        }
    }
    fn on(&self, x: i32, y: i32, w: i32, h: i32) -> bool {
        self.hover
            .is_some_and(|(px, py)| px >= x && px < x + w && py >= y && py < y + h)
    }
    fn github_view(&self, c: &Canvas, l: Layout, palette: [u32; 5]) {
        let [fg, sub, accent, sep, hover] = palette;
        let panel = self.github;
        let head = if self.state.compact { 14. } else { 20. };
        let y = l.start as f32;
        let selected = panel.selected();
        let position = panel.position();
        let red = if self.dark { 0xffffb7ac } else { 0xffac3342 };
        let status = if panel.explaining {
            "正在提炼…".into()
        } else if panel.loading() {
            "正在更新…".into()
        } else if panel.stale {
            "未更新 · 重试".into()
        } else if panel.error.is_some() {
            "操作失败".into()
        } else if let Some(e) = selected {
            if panel.acknowledged(e) {
                "已处理".into()
            } else {
                e.label().into()
            }
        } else if panel.archive {
            format!("近期归档 {}", panel.items().len())
        } else if panel.partial {
            format!("待处理 {} · 部分", panel.count())
        } else if panel.paused() {
            "自动刷新已暂停".into()
        } else {
            format!("待办 {} 组 · {} 条 PR", panel.count(), panel.open_count())
        };
        c.label(
            &status,
            if position.is_some() {
                [101., head, 105., 31.]
            } else {
                [128., head, 172., 31.]
            },
            12.,
            if panel.error.is_some() { red } else { sub },
            true,
            StringAlignmentFar,
        );
        if let Some((index, n)) = position {
            let top = y - 30.;
            if let Some(forward) = self.hover.and_then(|(x, y)| l.member_hit(x, y)) {
                c.round(
                    [if forward { 258. } else { 212. }, top, 46., 28.],
                    7.,
                    hover,
                    0,
                );
            }
            c.label(
                &format!("‹   {index}/{n}   ›"),
                [212., top, 92., 28.],
                13.,
                accent,
                true,
                StringAlignmentCenter,
            );
        }
        let mut mid = String::new();
        let right;
        if let Some(e) = selected {
            c.label(
                &e.name(),
                [25., y, if e.related().is_some() { 176. } else { 276. }, 21.],
                14.,
                fg,
                true,
                StringAlignmentNear,
            );
            if let Some(n) = e.related() {
                if self.hover.is_some_and(|(x, y)| l.related_hit(x, y)) {
                    c.round([RELATED_X as f32, y, 98., 22.], 7., hover, 0);
                }
                c.label(
                    &format!(
                        "{} #{n} ↗",
                        if e.kind == crate::github::Kind::Upstream {
                            "修复"
                        } else {
                            "对照"
                        }
                    ),
                    [RELATED_X as f32, y, 96., 22.],
                    12.,
                    accent,
                    true,
                    StringAlignmentFar,
                );
            }
            if let Some(g) = &e.guide {
                let small = self.state.compact;
                c.label(
                    &g.action,
                    [
                        25.,
                        y + if small { 21. } else { 27. },
                        276.,
                        if small { 22. } else { 26. },
                    ],
                    if small { 13. } else { 15. },
                    accent,
                    true,
                    StringAlignmentNear,
                );
                let ai = e.summary.as_ref().map(|s| format!("AI · {s}"));
                if small {
                    let body = panel.error.or(ai.as_deref()).unwrap_or(&g.reason);
                    c.text(body, [25., y + 44., 276., 42.], 12., sub, false, None);
                } else {
                    c.text(&g.reason, [25., y + 59., 276., 44.], 12.8, sub, false, None);
                    let step = ai.as_deref().unwrap_or(&g.step);
                    c.round([26., y + 112., 3., 55.], 1.5, faded(accent, 0.65), 0);
                    c.text(step, [37., y + 109., 264., 66.], 12.8, fg, false, None);
                    c.line(25., y + 181., 300., y + 181., sep, 0.7);
                    c.label(
                        panel.error.unwrap_or(&g.checks),
                        [25., y + 185., 276., 25.],
                        11.7,
                        if panel.error.is_some() || g.checks.contains("失败") {
                            red
                        } else {
                            sub
                        },
                        false,
                        StringAlignmentNear,
                    );
                }
            } else {
                let info = if let Some(error) = panel.error {
                    format!("{error}\n{}", e.body())
                } else {
                    e.body()
                };
                c.text(
                    &info,
                    [25., y + 24., 276., (l.input - l.start - 25) as f32],
                    12.6,
                    sub,
                    false,
                    None,
                );
            }
            if e.actionable() {
                mid = if panel.alarm(e).is_some() {
                    "取消提醒"
                } else {
                    "30 分钟后提醒"
                }
                .into();
            }
            right = e.action_label();
        } else {
            let items = panel.items();
            if items.is_empty() {
                let msg = panel.error.unwrap_or(if panel.loading() {
                    "正在读取 GitHub…"
                } else if panel.archive {
                    "暂无近期归档"
                } else if panel.paused() && panel.synced == 0 {
                    "点刷新读取 GitHub"
                } else {
                    "暂无需要跟进的 PR"
                });
                c.label(
                    msg,
                    [19., y, 288., (l.input - l.start) as f32],
                    12.5,
                    sub,
                    false,
                    StringAlignmentCenter,
                );
            }
            for (i, e) in items
                .iter()
                .skip(panel.scroll)
                .take(l.calendar_rows())
                .enumerate()
            {
                let top = y + i as f32 * 43.;
                if i > 0 {
                    c.line(25., top, 298., top, sep, 0.7);
                }
                if self.on(19, top as i32, 288, 43) {
                    c.round([19., top + 1., 288., 41.], 9., hover, 0);
                }
                let ack = panel.acknowledged(e);
                let color = if ack || !e.actionable() {
                    sub
                } else if e.kind == crate::github::Kind::Ci {
                    red
                } else {
                    accent
                };
                let label = if ack {
                    "已处理"
                } else if panel.alarm(e).is_some() {
                    "已设提醒"
                } else {
                    e.label()
                };
                let title = if e.guide.is_some() {
                    e.body()
                } else {
                    e.name()
                };
                let subtitle = if e.guide.is_some() {
                    panel.row_info(e)
                } else {
                    e.body()
                };
                c.label(
                    &title,
                    [25., top + 1., 207., 21.],
                    12.8,
                    fg,
                    true,
                    StringAlignmentNear,
                );
                c.round([237., top + 3., 61., 18.], 9., faded(color, 0.12), 0);
                c.label(
                    label,
                    [237., top + 2., 61., 20.],
                    10.6,
                    color,
                    true,
                    StringAlignmentCenter,
                );
                c.label(
                    &subtitle,
                    [25., top + 21., 274., 19.],
                    11.5,
                    sub,
                    false,
                    StringAlignmentNear,
                );
            }
            self.list_scrollbar(c, l, items.len(), panel.scroll, sub);
            mid = if panel.archive {
                "开放 PR"
            } else {
                "近期归档"
            }
            .into();
            right = if panel.loading() {
                "读取中"
            } else if panel.error.is_some() {
                "重试"
            } else {
                "刷新"
            };
        }
        let bar = l.input as f32;
        for (x, w, label, ink) in [
            (
                20,
                GH_MIDDLE - 20,
                if selected.is_some() {
                    "‹  列表"
                } else if crate::product::current() == crate::product::Product::Reader {
                    "主界面"
                } else {
                    "‹  待办"
                },
                accent,
            ),
            (GH_MIDDLE, GH_RIGHT - GH_MIDDLE, mid.as_str(), sub),
            (GH_RIGHT, 306 - GH_RIGHT, right, accent),
        ] {
            if !label.is_empty() && self.on(x, l.input, w, 37) {
                c.round([x as f32, bar + 2., w as f32, 32.], 9., hover, 0);
            }
            let align = if x == 20 {
                StringAlignmentNear
            } else if x == GH_RIGHT {
                StringAlignmentFar
            } else {
                StringAlignmentCenter
            };
            c.label(
                label,
                [x as f32 + 5., bar, w as f32 - 10., 36.],
                12.5,
                ink,
                true,
                align,
            );
        }
    }
    fn codex_view(&self, c: &Canvas, l: Layout, palette: [u32; 5]) {
        use crate::codex::Status;
        let [fg, sub, accent, sep, hover] = palette;
        let panel = self.codex;
        let head = if self.state.compact { 15. } else { 21. };
        let count = panel.running();
        let total = panel.items.len();
        if total > 0 {
            c.label(
                &format!("进行中 {count}  ·  共 {total}"),
                [161., head, 139., 31.],
                12.,
                sub,
                true,
                StringAlignmentFar,
            );
        } else {
            let text = panel.error.unwrap_or(if panel.loading() {
                "正在读取本机进度…"
            } else {
                "暂无未归档的 Codex 会话"
            });
            c.label(
                text,
                [20., l.start as f32, 286., (l.input - l.start) as f32],
                13.,
                sub,
                false,
                StringAlignmentCenter,
            );
        }
        let now = clock::now();
        for (i, e) in panel
            .items
            .iter()
            .skip(panel.scroll)
            .take(l.calendar_rows())
            .enumerate()
        {
            let y = (l.start + i as i32 * 43) as f32;
            if i > 0 {
                c.line(27., y, 298., y, sep, 0.7);
            }
            if self.on(19, y as i32, 288, 43) {
                c.round([19., y + 1., 288., 41.], 10., hover, 0);
            }
            let color = match e.status {
                Status::Running => accent,
                Status::Done => {
                    if self.dark {
                        0xff7be6c6
                    } else {
                        0xff147658
                    }
                }
                Status::Failed => {
                    if self.dark {
                        0xffffaaa6
                    } else {
                        0xffb22942
                    }
                }
                Status::Stopped | Status::Quiet => {
                    if self.dark {
                        0xffffd494
                    } else {
                        0xff925012
                    }
                }
                Status::Unknown => sub,
            };
            c.circle(25., y + 9., 7., color, 0);
            c.label(
                &e.display_title(),
                [37., y + 1., 199., 22.],
                13.2,
                fg,
                true,
                StringAlignmentNear,
            );
            c.round([240., y + 3., 59., 18.], 9., faded(color, 0.12), 0);
            c.label(
                e.status.label(),
                [240., y + 2., 59., 20.],
                10.6,
                color,
                true,
                StringAlignmentCenter,
            );
            c.label(
                &e.update,
                [36., y + 21., 199., 19.],
                11.3,
                sub,
                false,
                StringAlignmentNear,
            );
            c.label(
                &e.age(now),
                [227., y + 21., 74., 19.],
                10.6,
                sub,
                false,
                StringAlignmentFar,
            );
        }
        self.list_scrollbar(c, l, total, panel.scroll, sub);
        self.list_footer(
            c,
            l,
            accent,
            hover,
            if panel.error.is_some() {
                "重试"
            } else if panel.loading() && total == 0 {
                "读取中"
            } else {
                "刷新"
            },
        );
        c.label(
            "仅本机",
            [119., l.input as f32, 85., 36.],
            11.,
            sub,
            false,
            StringAlignmentCenter,
        );
    }
    fn list_scrollbar(&self, c: &Canvas, l: Layout, len: usize, scroll: usize, sub: u32) {
        if len > l.calendar_rows() {
            let span = (l.input - l.start - 6) as f32;
            let height = (span * l.calendar_rows() as f32 / len as f32).max(10.);
            let y = l.start as f32
                + 3.
                + (span - height) * scroll as f32 / (len - l.calendar_rows()) as f32;
            c.round([305., y, 2.5, height], 1.2, faded(sub, 0.4), 0);
        }
    }
    fn calendar_view(&self, c: &Canvas, l: Layout, palette: [u32; 5]) {
        let [fg, sub, accent, sep, hover] = palette;
        let cal = self.calendar;
        let at = clock::now();
        let status = if cal.loading() {
            Some("正在读取公开赛程…")
        } else if let Some(e) = &cal.error {
            Some(e.as_str())
        } else if cal.events.is_empty() {
            Some("暂无时间已确定的赛事")
        } else {
            None
        };
        if let Some(text) = status {
            c.label(
                text,
                [20., l.start as f32, 286., (l.input - l.start) as f32],
                13.,
                sub,
                false,
                StringAlignmentCenter,
            );
        } else {
            for (i, e) in cal
                .events
                .iter()
                .skip(cal.scroll)
                .take(l.calendar_rows())
                .enumerate()
            {
                let y = (l.start + i as i32 * 43) as f32;
                if i > 0 {
                    c.line(27., y, 298., y, sep, 0.7);
                }
                if self.on(19, y as i32, 288, 43) {
                    c.round([19., y + 1., 288., 41.], 10., hover, 0);
                }
                let added = self.state.contains_event(&e.key);
                let hint = if added {
                    "已添加"
                } else if e.alarm(at) == e.at {
                    "准时提醒"
                } else if e.deadline {
                    "提前 1 小时"
                } else {
                    "提前 15 分钟"
                };
                c.label(
                    &e.title,
                    [25., y + 1., 245., 21.],
                    13.3,
                    fg,
                    true,
                    StringAlignmentNear,
                );
                let t = clock::label(e.at, at);
                let label = format!("{t}  ·  {}  ·  {hint}", e.kind());
                c.label(
                    &label,
                    [25., y + 20., 248., 20.],
                    11.5,
                    if e.deadline { accent } else { sub },
                    false,
                    StringAlignmentNear,
                );
                let cy = y + 21.;
                let cx = 287.;
                if added {
                    c.circle(cx - 9., cy - 9., 18., accent, 0);
                    let color = if self.dark { 0xff21253a } else { 0xffffffff };
                    c.line(cx - 4., cy, cx - 1., cy + 3., color, 1.8);
                    c.line(cx - 1., cy + 3., cx + 4., cy - 3., color, 1.8);
                } else {
                    c.circle(cx - 9.5, cy - 9.5, 19., faded(accent, 0.15), 0);
                    c.line(cx - 4., cy, cx + 4., cy, accent, 1.6);
                    c.line(cx, cy - 4., cx, cy + 4., accent, 1.6);
                }
            }
            self.list_scrollbar(c, l, cal.events.len(), cal.scroll, sub);
        }
        self.list_footer(
            c,
            l,
            accent,
            hover,
            if cal.loading() {
                "读取中"
            } else if cal.error.is_some() {
                "重试"
            } else {
                "刷新"
            },
        );
    }
    fn list_footer(&self, c: &Canvas, l: Layout, accent: u32, hover: u32, action: &str) {
        let y = l.input as f32;
        if self.on(20, l.input, ACTION_X - 20, 37) {
            c.round([19., y + 2., 97., 33.], 10., hover, 0);
        }
        if self.on(ACTION_X, l.input, 306 - ACTION_X, 37) {
            c.round([241., y + 2., 64., 33.], 10., hover, 0);
        }
        c.line(35., y + 12., 29., y + 18., accent, 2.);
        c.line(29., y + 18., 35., y + 24., accent, 2.);
        c.label(
            if self.codex.open && crate::product::current() == crate::product::Product::Codex {
                "主界面"
            } else {
                "待办事项"
            },
            [41., y, 130., 36.],
            13.,
            accent,
            true,
            StringAlignmentNear,
        );
        c.label(
            if self.failed { "保存失败" } else { action },
            [206., y, 94., 36.],
            12.5,
            accent,
            true,
            StringAlignmentFar,
        );
    }
    fn card(&self, c: &Canvas) {
        unsafe {
            let (fg, sub, soft, accent, stroke, sep, hover) = if self.dark {
                (
                    0xfffafbff,
                    0xffe2e4ef,
                    0xffb4b6c4,
                    if self.muted { 0xffc9c4d2 } else { 0xffa1baff },
                    0x58ffffff,
                    0x27ffffff,
                    0x1cffffff,
                )
            } else {
                (
                    0xff1b1b24,
                    0xff484957,
                    0xff6a6d78,
                    if self.muted { 0xff4f5463 } else { 0xff3a61cd },
                    0xc8ffffff,
                    0x242d3147,
                    0x64ffffff,
                )
            };
            let ww = (W - 2 * PAD) as f32;
            let l = Layout::new(self.state.compact);
            let hh = (l.height - 2 * PAD) as f32;
            for i in (1..=7).rev() {
                let n = i as f32;
                c.round(
                    [9. - n, 11. - n, ww + n * 2., hh + n * 2.],
                    25. + n,
                    ((if self.dark { 5 } else { 4 }) << 24) | 0x1a1028,
                    0,
                );
            }
            let p = Canvas::path(9., 9., ww, hh, 25.);
            let tile = self
                .art
                .tile(&self.pos, &self.monitor, self.dark, self.muted, self.live);
            // A texture brush fills the antialiased outline. Clipping a bitmap to a path hardens the edges.
            let mut bm = null_mut();
            let mut tx = null_mut();
            if GdipCreateBitmapFromScan0(64, 64, 256, PARGB, tile.as_ptr(), &mut bm) == 0 {
                if GdipCreateTexture(bm.cast(), WrapModeClamp, &mut tx) == 0 {
                    GdipScaleTextureTransform(tx, ww / 64., hh / 64., MatrixOrderAppend);
                    GdipTranslateTextureTransform(tx, 9., 9., MatrixOrderAppend);
                    GdipFillPath(c.g, tx.cast(), p);
                    GdipDeleteBrush(tx.cast());
                }
                GdipDisposeImage(bm.cast());
            }
            GdipDeletePath(p);
            c.round([9.5, 9.5, ww - 1., hh - 1.], 24.5, 0, stroke);
            let compact = self.state.compact;
            let head = if compact { 14. } else { 20. };
            c.label(
                if self.github.open {
                    "GitHub"
                } else if self.codex.open {
                    "Codex 进度"
                } else if self.calendar.open {
                    "赛事日历"
                } else if self.time_error {
                    "请输入有效的未来时间"
                } else if self.setting_time {
                    "设置提醒时间"
                } else {
                    self.account_title.unwrap_or("待办事项")
                },
                [25., head, 224., 31.],
                if self.time_error {
                    14.
                } else if self.account_title == Some("待办 · 同步失败") && !self.editing {
                    12.5
                } else if compact {
                    16.
                } else {
                    18.
                },
                if self.time_error {
                    if self.dark { 0xffffbbba } else { 0xffaa1637 }
                } else {
                    accent
                },
                true,
                StringAlignmentNear,
            );
            if self.github.open {
                self.github_view(c, l, [fg, sub, accent, sep, hover]);
                return;
            }
            if self.codex.open {
                self.codex_view(c, l, [fg, sub, accent, sep, hover]);
                return;
            }
            if self.calendar.open {
                if !self.calendar.loading()
                    && self.calendar.error.is_none()
                    && !self.calendar.events.is_empty()
                {
                    c.label(
                        &format!(
                            "{} / {}",
                            self.calendar.scroll + 1,
                            self.calendar.events.len()
                        ),
                        [182., head + 1., 118., 31.],
                        13.,
                        sub,
                        false,
                        StringAlignmentFar,
                    );
                }
                self.calendar_view(c, l, [fg, sub, accent, sep, hover]);
                return;
            }
            let pending = self.state.pending();
            if !self.editing && self.account_title != Some("正在绑定账号…") {
                {
                    let over = self.hover.is_some_and(|(x, y)| l.workspace_hit(x, y));
                    let ink = if over { accent } else { sub };
                    if over {
                        c.round([120., head + 2., 30., 27.], 9., hover, 0);
                    }
                    let y = head + 9.;
                    for (x, top, dir) in [(141., y, -1.), (129., y + 12., 1.)] {
                        c.line(x, top, x + 5. * dir, top, ink, 1.65);
                        c.line(x, top, x, top - 5. * dir, ink, 1.65);
                        c.line(x, top, x + 4. * dir, top - 4. * dir, ink, 1.65);
                    }
                }
                if self.state.integrations.enabled(
                    crate::product::current(),
                    crate::product::Integration::Github,
                ) {
                    let n = self.github.count();
                    let ink = if n > 0 { accent } else { sub };
                    let over = self.hover.is_some_and(|(x, y)| l.github_hit(x, y));
                    if over {
                        c.round([156., head + 2., 93., 27.], 10., hover, 0);
                    }
                    let top = head + 10.;
                    let x = if n > 0 || self.github.stale {
                        157.
                    } else {
                        174.
                    };
                    c.line(x + 2., top + 3., x + 2., top + 10., ink, 1.35);
                    c.line(x + 7., top + 2., x + 12., top + 2., ink, 1.35);
                    c.line(x + 7., top + 2., x + 9., top, ink, 1.35);
                    c.line(x + 7., top + 2., x + 9., top + 4., ink, 1.35);
                    c.line(x + 12., top + 2., x + 12., top + 10., ink, 1.35);
                    for (dx, dy) in [(0., 0.), (0., 9.), (10., 9.)] {
                        c.circle(x + dx, top + dy, 3.6, 0, ink);
                    }
                    c.label(
                        "GitHub",
                        [x + 17., head + 1., 55., 30.],
                        12.4,
                        ink,
                        true,
                        StringAlignmentNear,
                    );
                    if n > 0 || self.github.stale {
                        let label = if self.github.stale {
                            "!".to_string()
                        } else {
                            n.to_string()
                        };
                        c.circle(226., head + 7.5, 17., accent, 0);
                        c.label(
                            &label,
                            [225., head + 6., 19., 19.],
                            if n >= 10 { 9. } else { 11. },
                            if self.dark { 0xff18243d } else { 0xffffffff },
                            true,
                            StringAlignmentCenter,
                        );
                    }
                }
            }
            let now = clock::now();
            c.label(
                &pending.to_string(),
                [184., head - 2., 118., 34.],
                if pending >= 1000 {
                    16.
                } else if compact {
                    20.
                } else {
                    24.
                },
                accent,
                true,
                StringAlignmentFar,
            );
            if self.state.tasks.is_empty() {
                if !compact {
                    c.circle(
                        138.,
                        105.,
                        50.,
                        if self.dark { 0x25aabfff } else { 0x1a527bf2 },
                        0,
                    );
                    c.line(153., 130., 160., 137., accent, 2.5);
                    c.line(160., 137., 174., 122., accent, 2.5);
                    c.label(
                        "暂无待办",
                        [25., 169., 276., 28.],
                        15.,
                        sub,
                        true,
                        StringAlignmentCenter,
                    );
                    c.label(
                        "点击下方的加号，记下第一件事",
                        [23., 197., 280., 24.],
                        12.,
                        soft,
                        false,
                        StringAlignmentCenter,
                    );
                } else {
                    c.label(
                        "暂无待办",
                        [25., 70., 276., 30.],
                        14.,
                        soft,
                        false,
                        StringAlignmentCenter,
                    );
                }
            }
            let end = self.scroll + l.rows;
            for row in 1..l
                .rows
                .min(self.state.tasks.len().saturating_sub(self.scroll))
            {
                let y = (l.start + row as i32 * l.step) as f32;
                c.line(54., y, 296., y, sep, 0.65);
            }
            // A moved task may end outside the viewport. Keep its check visible briefly at the old location.
            let visible = self.scroll.saturating_sub(1)..(end + 1).min(self.state.tasks.len());
            let extra = self.motion.map(|m| m.to).filter(|i| !visible.contains(i));
            GdipSetClipRect(
                c.g,
                15.,
                l.start as f32,
                293.,
                (l.step * l.rows as i32) as f32,
                CombineModeReplace,
            );
            for i in visible.chain(extra) {
                let Some(t) = self.state.tasks.get(i) else {
                    continue;
                };
                let (index, opacity, pop) =
                    self.motion.map_or((i as f32, 1., 1.), |m| m.position(i));
                let row = index - self.scroll as f32;
                if row <= -1. || row >= l.rows as f32 || opacity < 0.01 {
                    continue;
                }
                let y = l.start as f32 + row * l.step as f32;
                let step = l.step as f32;
                let middle = y + step * 0.5;
                let r = if compact { 7.5 } else { 8.6 } * pop;
                if self.motion.is_none() && self.on(19, y as i32, 288, l.step) {
                    c.round([19., y + 1., 288., step - 2.], 9., hover, 0);
                }

                let cx = 36.;
                if t.done {
                    c.circle(cx - r, middle - r, 2. * r, faded(accent, opacity), 0);
                    let tick = faded(if self.dark { 0xff242633 } else { 0xffffffff }, opacity);
                    c.line(cx - 3.8, middle, cx - 1., middle + 2.8, tick, 1.75);
                    c.line(cx - 1., middle + 2.8, cx + 4.1, middle - 3., tick, 1.75);
                } else {
                    c.circle(
                        cx - r,
                        middle - r,
                        2. * r,
                        0,
                        faded(
                            if self.on(19, y as i32, 33, l.step) {
                                accent
                            } else if self.dark {
                                0x95ffffff
                            } else {
                                0x69495068
                            },
                            opacity,
                        ),
                    );
                }
                let mut width = 248.;
                if !t.done
                    && let Some(at) = t.remind_at
                {
                    let time = clock::label(at, now);
                    let col = faded(
                        if at <= now {
                            if self.dark { 0xffffb5b2 } else { 0xffb7243a }
                        } else {
                            accent
                        },
                        opacity,
                    );
                    let tw = if time.len() == 5 {
                        36.
                    } else if time.len() <= 11 {
                        75.
                    } else {
                        92.
                    };
                    width -= tw + 21.;
                    let x = 300. - tw - 8.;
                    c.circle(x - 4.8, middle - 4.8, 9.6, 0, col);
                    c.line(x, middle - 2.7, x, middle, col, 1.1);
                    c.line(x, middle, x + 2., middle + 1.3, col, 1.1);
                    c.label(
                        &time,
                        [300. - tw, y, tw, step - 1.],
                        11.8,
                        col,
                        true,
                        StringAlignmentFar,
                    );
                }
                c.label(
                    &t.title,
                    [52., y, width, step - 1.],
                    if compact { 13.5 } else { 14.5 },
                    faded(
                        if t.contest_url().is_some() && self.on(52, y as i32, 255, l.step) {
                            accent
                        } else if t.done {
                            soft
                        } else {
                            fg
                        },
                        opacity,
                    ),
                    false,
                    StringAlignmentNear,
                );
            }
            GdipResetClip(c.g);
            if self.state.tasks.len() > l.rows {
                let span = (l.rows as i32 * l.step - 8) as f32;
                let thumb = (span * l.rows as f32 / self.state.tasks.len() as f32).max(9.);
                let y = l.start as f32
                    + (span - thumb) * self.scroll as f32
                        / (self.state.tasks.len() - l.rows) as f32;
                c.round([305., y + 4., 2.5, thumb], 1.2, sep, 0);
            }
            let y = l.input as f32;
            if self.editing {
                c.round(
                    [22., y + 1., 282., 35.],
                    11.,
                    if self.dark { 0xff393b47 } else { 0xfff8f9ff },
                    0,
                );
                c.circle(272., y + 8., 21., accent, 0);
                let arrow = if self.dark { 0xff1c2236 } else { 0xffffffff };
                c.line(282.5, y + 23., 282.5, y + 14., arrow, 1.6);
                c.line(278.5, y + 18., 282.5, y + 14., arrow, 1.6);
                c.line(286.5, y + 18., 282.5, y + 14., arrow, 1.6);
            } else {
                if self.on(20, l.input, CODEX_X - 20, 37) {
                    c.round([19., y + 2., 102., 33.], 10., hover, 0);
                }
                c.circle(27., y + 9.5, 18., accent, 0);
                let plus = if self.dark { 0xff292b38 } else { 0xffffffff };
                c.line(31.8, y + 18.5, 40.2, y + 18.5, plus, 1.65);
                c.line(36., y + 14.3, 36., y + 22.7, plus, 1.65);
                c.label(
                    "添加待办",
                    [52., y, 130., 36.],
                    13.,
                    accent,
                    true,
                    StringAlignmentNear,
                );
                if self.failed {
                    c.label(
                        "保存失败",
                        [166., y, 134., 36.],
                        12.,
                        if self.dark { 0xffffb3b3 } else { 0xffb32338 },
                        true,
                        StringAlignmentFar,
                    );
                } else {
                    if self.state.integrations.enabled(
                        crate::product::current(),
                        crate::product::Integration::Codex,
                    ) {
                        let over = self.on(CODEX_X, l.input, ACTION_X - CODEX_X, 37);
                        if over {
                            c.round([124., y + 2., 76., 33.], 10., hover, 0);
                        }
                        let ink = if over { accent } else { sub };
                        c.line(132., y + 14., 136., y + 18., ink, 1.6);
                        c.line(136., y + 18., 132., y + 22., ink, 1.6);
                        c.line(138., y + 22., 143., y + 22., ink, 1.6);
                        c.label(
                            "Codex",
                            [146., y, 54., 36.],
                            12.2,
                            ink,
                            true,
                            StringAlignmentNear,
                        );
                    }
                    let mut b = self.art.logo.clone();
                    for px in b.as_chunks_mut::<4>().0 {
                        if self.muted {
                            let grey = (u32::from(px[0]) * 21
                                + u32::from(px[1]) * 72
                                + u32::from(px[2]) * 7)
                                / 100;
                            px[..3].fill(grey as u8);
                        }
                        px.swap(0, 2);
                        let a = px[3] as u16;
                        for v in &mut px[..3] {
                            *v = (u16::from(*v) * a / 255) as u8;
                        }
                    }
                    if self.on(ACTION_X, l.input, 306 - ACTION_X, 37) {
                        c.round([202., y + 2., 105., 33.], 10., hover, 0);
                    }
                    c.raw_image(&b, 48, 48, [208, l.input + 10, 17, 17]);
                    c.label(
                        "DFACM 赛事",
                        [227., y, 78., 36.],
                        10.7,
                        if self.on(ACTION_X, l.input, 306 - ACTION_X, 37) {
                            accent
                        } else {
                            sub
                        },
                        true,
                        StringAlignmentNear,
                    );
                }
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "renders example cards in target without touching the desktop"]
    fn codex_cards() {
        use crate::codex::{Entry, Panel, Status};
        let mut token = 0;
        unsafe {
            assert_eq!(
                GdiplusStartup(
                    &mut token,
                    &GdiplusStartupInput {
                        GdiplusVersion: 1,
                        ..std::mem::zeroed()
                    },
                    null_mut()
                ),
                0
            );
            let mut panel = Panel::default();
            let mut state = State::demo();
            let mut art = Art::new();
            art.wallpaper = None;
            let now = clock::now();
            for (n, (title, update, status)) in [
                (
                    "桌面磁贴接入 Codex 进度",
                    "已读到本机任务，正在检查自动刷新。",
                    Status::Running,
                ),
                ("检查赛事日历", "正在核对报名截止时间。", Status::Running),
                (
                    "修复配对码复制提示",
                    "已上线，复制和手动选择测试通过。",
                    Status::Done,
                ),
                ("整理训练计划", "已保存草稿，等待下一步。", Status::Stopped),
                ("检查首页布局", "测试环境暂时不可用。", Status::Failed),
                ("刷新预览", "等待更新。", Status::Quiet),
            ]
            .into_iter()
            .enumerate()
            {
                panel.items.push(Entry {
                    group: Default::default(),
                    title: title.into(),
                    update: update.into(),
                    status,
                    time: now - 120 * n as i64,
                    project: "demo".into(),
                });
            }
            for (name, open, compact, dark) in [
                ("codex-light", true, false, false),
                ("codex-compact", true, true, true),
                ("codex-home", false, true, false),
                ("github-list", false, true, true),
                ("github-large", false, false, false),
                ("github-detail", false, true, false),
                ("github-review", false, false, false),
                ("github-review-small", false, true, true),
                ("github-upstream", false, false, false),
                ("github-declare", false, false, true),
                ("github-archive", false, true, true),
            ] {
                let mut github = crate::github::Panel::demo();
                github.open = name.starts_with("github-");
                if name == "github-detail" {
                    github.select(0);
                }
                if name == "github-upstream" {
                    github.select(2);
                }
                if name == "github-declare" {
                    github.select(0);
                    github.switch(true);
                }
                if name.starts_with("github-review") {
                    github.select(1);
                }
                if name == "github-archive" {
                    github.toggle_archive();
                }
                panel.open = open;
                state.compact = compact;
                let view = View {
                    state: &state,
                    art: &art,
                    pos: std::mem::zeroed(),
                    monitor: std::mem::zeroed(),
                    scale: 1.5,
                    dark,
                    live: false,
                    muted: false,
                    editing: false,
                    calendar: &Calendar::default(),
                    codex: &panel,
                    github: &github,
                    setting_time: false,
                    account_title: None,
                    time_error: false,
                    scroll: 0,
                    hover: None,
                    failed: false,
                    motion: None,
                };
                let (w, h) = (
                    (W as f32 * view.scale) as i32,
                    (Layout::new(compact).height as f32 * view.scale) as i32,
                );
                let mut px = vec![0u8; (w * h * 4) as usize];
                let mut bm = null_mut();
                let mut g = null_mut();
                assert_eq!(
                    GdipCreateBitmapFromScan0(w, h, 4 * w, PARGB, px.as_mut_ptr(), &mut bm),
                    0
                );
                assert_eq!(GdipGetImageGraphicsContext(bm.cast(), &mut g), 0);
                GdipSetPageUnit(g, UnitPixel);
                GdipScaleWorldTransform(g, view.scale, view.scale, MatrixOrderAppend);
                GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
                GdipSetPixelOffsetMode(g, PixelOffsetModeHighQuality);
                GdipSetTextRenderingHint(g, TextRenderingHintAntiAliasGridFit);
                view.card(&Canvas { g });
                GdipDisposeImage(bm.cast());
                for pixel in px.as_chunks_mut::<4>().0 {
                    pixel.swap(0, 2);
                    let a = pixel[3] as u32;
                    for channel in &mut pixel[..3] {
                        *channel =
                            (*channel as u32 * 255).checked_div(a).unwrap_or(0).min(255) as u8;
                    }
                }
                image::save_buffer(
                    format!("target/{name}.png"),
                    &px,
                    w as u32,
                    h as u32,
                    image::ColorType::Rgba8,
                )
                .unwrap();
            }
            GdiplusShutdown(token);
        }
    }
    #[test]
    fn motion_starts_and_ends_at_the_right_rows() {
        for (from, to) in [(0, 4), (4, 1), (2, 2)] {
            let motion = Motion {
                from,
                to,
                progress: 0.,
            };
            assert_eq!(motion.position(to).0, from as f32);
            let mut rows = (0..5)
                .map(|i| motion.position(i).0 as i32)
                .collect::<Vec<_>>();
            rows.sort();
            assert_eq!(rows, vec![0, 1, 2, 3, 4]);
            for i in 0..5 {
                assert_eq!(
                    Motion {
                        progress: 1.,
                        ..motion
                    }
                    .position(i),
                    (i as f32, 1., 1.)
                );
            }
        }
    }
    #[test]
    fn hit_zones_for_both_sizes() {
        for compact in [false, true] {
            let l = Layout::new(compact);
            assert_eq!(l.row(30, l.start - 1), None);
            assert!(l.workspace_hit(135, l.start - 14));
            assert!(!l.workspace_hit(135, l.start));
            assert!(!l.workspace_hit(175, l.start - 14));
            assert_eq!(l.row(35, l.start), Some(0));
            assert_eq!(
                l.row(35, l.start + l.rows as i32 * l.step - 1),
                Some(l.rows - 1)
            );
            assert_eq!(l.row(35, l.input), None);
            assert!(l.add_hit(35, l.input + 18));
            assert_eq!(l.calendar_row(40, l.input), None);
            assert_eq!(l.calendar_rows(), if compact { 2 } else { 5 });
            assert_eq!(l.calendar_row(286, l.start + 42), Some(0));
            assert!(l.input + 37 <= l.height - PAD);
        }
    }
}
