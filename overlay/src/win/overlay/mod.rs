use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, CreatePen, Ellipse, IntersectClipRect, SelectClipRgn, LineTo, MoveToEx, PS_SOLID, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION, BeginPaint, CLIP_DEFAULT_PRECIS,
    CreateCompatibleDC, CreateDIBSection, CreateFontW, CreateSolidBrush, DEFAULT_CHARSET, DEFAULT_QUALITY,
    DIB_RGB_COLORS, DeleteDC, DeleteObject, EndPaint, FF_MODERN, FIXED_PITCH, FW_BOLD, FW_NORMAL, FillRect, GdiFlush,
    GetDC, GetTextExtentPoint32W, GetTextMetricsW, HDC, HFONT, HGDIOBJ, OUT_DEFAULT_PRECIS, PAINTSTRUCT, ReleaseDC,
    GetStockObject, NULL_BRUSH, SelectObject, SetBkMode, SetPixelV, SetTextColor, SetViewportOrgEx, TEXTMETRICW, TRANSPARENT, TextOutW,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN};
use crate::prefs::{self, Prefs};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTOPRIMARY, MONITORINFO, MonitorFromWindow};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetCapture, ReleaseCapture, SetCapture};
use windows::Win32::UI::WindowsAndMessaging::{
    CS_HREDRAW, CS_VREDRAW, CreateWindowExW, DefWindowProcW, GetCursorPos, GetWindowRect, HWND_TOPMOST,
    IDC_ARROW, LoadCursorW, RegisterClassExW, SW_HIDE, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
    SWP_NOZORDER, SetTimer, SetWindowPos, ShowWindow, ULW_ALPHA, UpdateLayeredWindow, WNDCLASSEXW, WS_EX_LAYERED,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};
use windows::core::{PCWSTR, w};

use crate::bands::{self, Family, Look};
use crate::win::screen;
use crate::win::vector::{self, Beam, Icon};
use crate::database::{MINIMAP_BLOCK_LY, MiniDensity};
use crate::exobio::{self, BodyLine, BodyList, RowIcon, Sheet, SurfaceLine, Surveyed};
use crate::jump::{self, HereLine, MapRoute, Panel, RoutePopup};
use crate::names;
use crate::row::{ROW_SECTOR_UNNAMED, Row};
use crate::table::{TargetTable, light_years};
use crate::theme::*;

mod tables;
mod sheets;
mod parts;
mod travel;
mod nearest;
mod status;
mod clock;
mod range;
mod left;
mod minimap;
mod system;
mod coords;
mod surface;
mod terrain;
mod carrier;
mod plan;
mod poi;
mod popup;
mod marks;

use tables::*;
use sheets::*;
use parts::*;
use travel::*;
use minimap::*;
use system::*;
use popup::*;
use marks::*;
pub use minimap::pulse_radius;
pub(super) use parts::system_icon;
pub use travel::standby_glow;

pub const TICK_TIMER: usize = 1;
pub const FLASH_TIMER: usize = 2;
pub const PULSE_TIMER: usize = 3;
pub const HYPER_TIMER: usize = 4;
pub const PLAN_TIMER: usize = 5;

const BD: i32 = 2;

fn colorref(c: Rgb) -> COLORREF {
    COLORREF(c.0 as u32 | (c.1 as u32) << 8 | (c.2 as u32) << 16)
}

fn dib_rgb(c: Rgb) -> u32 {
    (c.0 as u32) << 16 | (c.1 as u32) << 8 | c.2 as u32
}

fn mix(a: Rgb, b: Rgb, t: f64) -> Rgb {
    let m = |x: u8, y: u8| (x as f64 + (y as f64 - x as f64) * t).round() as u8;
    Rgb(m(a.0, b.0), m(a.1, b.1), m(a.2, b.2))
}

fn feather(i: usize, w: usize, h: usize, edge: usize) -> f64 {
    if edge == 0 {
        return 1.0;
    }
    let (x, y) = (i % w, i / w);
    let out_x = edge.saturating_sub(x).max(edge.saturating_sub(w - 1 - x)) as f64;
    let out_y = edge.saturating_sub(y).max(edge.saturating_sub(h - 1 - y)) as f64;
    let t = (1.0 - out_x.hypot(out_y) / edge as f64).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn apply_alpha(pixels: &mut [u32], w: usize, h: usize, edge: usize, opacity: u8, backdrop: Option<&Backdrop>) {
    let key = dib_rgb(KEY);
    let band = dib_rgb(HEADER_BG);
    let band_alpha = (opacity as f64 * HEADER_ALPHA).round() as u32;
    let panel = dib_rgb(PANEL_BG);
    let panel_alpha = (opacity as f64 * PANEL_ALPHA).round() as u32;
    for (i, p) in pixels.iter_mut().enumerate() {
        let rgb = *p & 0x00ff_ffff;
        let under = backdrop.and_then(|b| b.pixels.get(i).copied());
        let a = if let Some((_, alpha, fade)) = under.filter(|(c, ..)| *c == rgb) {
            (opacity as f64 * alpha * fade).round() as u32
        } else if let Some((_, _, fade)) = under.filter(|(_, _, fade)| *fade < 1.0 && rgb != key) {
            (opacity as f64 * fade).round() as u32
        } else if rgb == key {
            0
        } else if rgb == band {
            (band_alpha as f64 * feather(i, w, h, edge)).round() as u32
        } else if rgb == panel {
            (panel_alpha as f64 * feather(i, w, h, edge)).round() as u32
        } else {
            opacity as u32
        };
        let scale = |shift: u32| ((rgb >> shift) & 0xff) * a / 255;
        *p = a << 24 | scale(16) << 16 | scale(8) << 8 | scale(0);
    }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

#[derive(Clone, Copy)]
struct Face {
    font: HFONT,
    char_w: i32,
    line_h: i32,
}

struct Fonts {
    row: Face,
    head: Face,
    small: Face,
    title: Face,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pane {
    Left,
    Top,
    Popup,
    Map,
    Plan,
    Poi,
    Carrier,
    Marks,
    System,
    Coords,
    Surface,
    Terrain,
    Clock,
    Range,
    Nearest,
    Status,
}

impl Pane {
    fn place_name(self) -> String {
        match self {
            Pane::Nearest | Pane::Plan => "targets".to_string(),
            _ => format!("{self:?}").to_lowercase(),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Style {
    pub font_pt: i32,
    pub scale: f64,
    pub opacity: f64,
    pub draggable: bool,
}

impl Style {
    pub fn of(pane: Pane, prefs: &Prefs, game_h: i32) -> Style {
        let drop = match pane {
            Pane::Left => SECTOR_FONT_DROP,
            Pane::Popup => 0,
            Pane::Clock | Pane::Range | Pane::Status | Pane::Surface | Pane::Terrain => -BAR_FONT_RISE,
            _ => TOP_FONT_DROP,
        };
        let font_pt = FONT_PT - drop;
        Style {
            font_pt,
            scale: match pane {
                Pane::Marks => bands::length(game_h, prefs.fss_width) * FSS_RANGE_LABEL * 72.0 / 96.0 / font_pt as f64,
                _ => hud_scale(game_h, prefs.size),
            },
            opacity: if pane == Pane::Marks { 1.0 } else { prefs.opacity as f64 / 100.0 },
            draggable: prefs.draggable && matches!(pane, Pane::Left | Pane::Plan | Pane::Poi | Pane::Carrier | Pane::Top | Pane::System | Pane::Coords | Pane::Surface | Pane::Terrain | Pane::Clock | Pane::Range | Pane::Nearest | Pane::Status),
        }
    }
}

pub fn hud_scale(game_h: i32, size_pct: u32) -> f64 {
    (game_h as f64 / REFERENCE_HEIGHT as f64).max(MIN_AUTO_SCALE) * size_pct as f64 / 100.0
}

pub struct Scene<'a> {
    pub nearest: &'a TargetTable,
    pub sector: &'a TargetTable,
    pub poi: &'a TargetTable,
    pub carrier_table: &'a TargetTable,
    pub plan_nearest: &'a TargetTable,
    pub tour: &'a TargetTable,
    pub tour_line: Option<&'a str>,
    pub clock: &'a str,
    pub range: Option<&'a (String, String)>,
    pub pace: &'a (String, String),
    pub carrier: &'a str,
    pub carrier_role: Role,
    pub neutron_plot: Option<&'a str>,
    pub here_line: HereLine,
    pub jump: Option<&'a Panel>,
    pub plan_sheets: &'a [Sheet],
    pub system_sheets: &'a [Sheet],
    pub coord_sheets: &'a [Sheet],
    pub surface: Option<&'a SurfaceLine>,
    pub system_list: Option<&'a BodyList>,
    pub popup: Option<&'a RoutePopup>,
    pub sectors: &'a [Row],
    pub density: Option<&'a MiniDensity>,
    pub route: MapRoute,
    pub lit: Option<[i64; 3]>,
    pub dots: &'a [(String, [f64; 3])],
    pub carriers: &'a [[f64; 3]],
    pub carrier_path: &'a [[f64; 3]],
    pub carrier_at: Option<[f64; 3]>,
    pub ship: Option<[f64; 3]>,
    pub ship_r: i32,
    pub hyper_glow: Option<f64>,
    pub hyper_to: Option<(&'a str, Option<&'a str>)>,
}

type BackdropCache = (MiniBox, [u64; 2], Rc<Backdrop>);

struct Backdrop {
    pixels: Vec<(u32, f64, f64)>,
}

struct Layout {
    width: i32,
    height: i32,
    nearest: Option<TableBox>,
    sector: Option<TableBox>,
    poi: Option<TableBox>,
    carrier_table: Option<TableBox>,
    plan_nearest: Option<TableBox>,
    tour: Option<TableBox>,
    jump: Option<RouteBox>,
    sheets: Vec<SheetBox>,
    popup: Option<PopupBox>,
    minimap: Option<MiniBox>,
    marks: Option<MarksBox>,
    system_list: Option<ListBox>,
}

impl Layout {
    fn sized(width: i32, height: i32) -> Layout {
        Layout {
            width,
            height,
            nearest: None,
            sector: None,
            poi: None,
            carrier_table: None,
            plan_nearest: None,
            tour: None,
            jump: None,
            sheets: Vec::new(),
            popup: None,
            minimap: None,
            marks: None,
            system_list: None,
        }
    }
}

pub struct Overlay {
    pub hwnd: HWND,
    pub pane: Pane,
    centre_x: Option<i32>,
    right_x: Option<i32>,
    bottom_y: Option<i32>,
    middle_y: Option<i32>,
    frame: Option<(i32, i32, i32, i32)>,
    backdrop: RefCell<Option<BackdropCache>>,
    beams: RefCell<Vec<Beam>>,
    icons: RefCell<Vec<Icon>>,
    fonts: Fonts,
    style: Style,
    draggable: bool,
    shown: bool,
    size: (i32, i32),
    drag: Option<(POINT, RECT)>,
    opacity: u8,
}

impl Overlay {
    pub fn create(
        style: Style,
        pane: Pane,
        wndproc: unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT,
    ) -> Result<Overlay, String> {
        unsafe {
            let instance = GetModuleHandleW(None).map_err(|e| e.to_string())?;
            let class = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                style: CS_HREDRAW | CS_VREDRAW,
                lpfnWndProc: Some(wndproc),
                hInstance: instance.into(),
                hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
                lpszClassName: w!("EdOverlayHud"),
                ..Default::default()
            };
            RegisterClassExW(&class);
            let title_w: Vec<u16> = crate::app::TITLE.encode_utf16().chain(std::iter::once(0)).collect();
            let hwnd = CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                w!("EdOverlayHud"),
                PCWSTR(title_w.as_ptr()),
                WS_POPUP,
                0,
                0,
                10,
                10,
                None,
                None,
                Some(instance.into()),
                None,
            )
            .map_err(|e| e.to_string())?;
            let mut overlay = Overlay {
                hwnd,
                pane,
                centre_x: None,
                right_x: None,
                bottom_y: None,
                middle_y: None,
                frame: None,
                backdrop: RefCell::new(None),
                beams: RefCell::new(Vec::new()),
                icons: RefCell::new(Vec::new()),
                fonts: make_fonts(hwnd, style.font_pt, style.scale),
                style,
                draggable: style.draggable,
                shown: false,
                size: (0, 0),
                drag: None,
                opacity: (style.opacity.clamp(0.0, 1.0) * 255.0).round() as u8,
            };
            overlay.anchor();
            Ok(overlay)
        }
    }

    fn px(&self, v: i32) -> i32 {
        let scaled = (v as f64 * self.style.scale).round() as i32;
        if v > 0 { scaled.max(1) } else { scaled }
    }

    pub fn anchor(&mut self) {
        let (screen_w, screen_h) = unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) };
        let margin = self.px(EDGE_MARGIN);
        let game_h = screen::game_height().unwrap_or(screen_h);
        let centred = matches!(self.pane, Pane::Top | Pane::System | Pane::Coords | Pane::Surface | Pane::Status);
        let under_clock = margin + self.bar_h() + 2 * self.px(PANEL_FEATHER);
        let default_x = match self.pane {
            _ if centred => screen_w / 2,
            Pane::Nearest | Pane::Plan | Pane::Clock => screen_w - margin,
            Pane::Poi | Pane::Carrier => screen_w - margin - self.column_widths(&plan_nearest_columns()).iter().sum::<i32>() - 2 * self.px(PANEL_FEATHER),
            _ => margin,
        };
        let default_y = match self.pane {
            Pane::Nearest | Pane::Plan | Pane::Poi => under_clock,
            Pane::Carrier => under_clock + Self::label_h(self.fonts.head) + crate::app::POI_TABLE_ROWS as i32 * Self::label_h(self.fonts.row) + 2 * self.px(PANEL_FEATHER),
            Pane::Left | Pane::Coords | Pane::Top => screen_h - margin,
            Pane::System => game_h * SYSTEM_MAP_TOP / REFERENCE_HEIGHT,
            Pane::Terrain => screen_h / 2,
            _ => margin,
        };
        let (x, y) = prefs::place(&self.pane.place_name())
            .filter(|(x, y)| (0..screen_w).contains(x) && (0..screen_h).contains(y))
            .unwrap_or((default_x, default_y));
        self.centre_x = centred.then_some(x);
        self.right_x = matches!(self.pane, Pane::Nearest | Pane::Plan | Pane::Poi | Pane::Carrier | Pane::Clock).then_some(x);
        self.bottom_y = matches!(self.pane, Pane::Left | Pane::Coords | Pane::Top).then_some(y);
        self.middle_y = (self.pane == Pane::Terrain).then_some(y);
        let m = self.halo();
        unsafe {
            let _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), x - m, y - m, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE);
        }
        self.size = (0, 0);
    }

    pub fn restyle(&mut self, style: Style) {
        if style == self.style {
            return;
        }
        let moved = style.scale != self.style.scale;
        delete_fonts(&self.fonts);
        self.fonts = make_fonts(self.hwnd, style.font_pt, style.scale);
        self.style = style;
        self.draggable = style.draggable;
        self.opacity = (style.opacity.clamp(0.0, 1.0) * 255.0).round() as u8;
        if moved {
            self.anchor();
        }
        self.size = (0, 0);
    }

    pub fn start_timer(&self, id: usize, ms: u32) {
        unsafe {
            SetTimer(Some(self.hwnd), id, ms, None);
        }
    }

    pub fn stop_timer(&self, id: usize) {
        unsafe {
            let _ = windows::Win32::UI::WindowsAndMessaging::KillTimer(Some(self.hwnd), id);
        }
    }

    pub fn set_visible(&mut self, visible: bool) -> bool {
        if visible == self.shown {
            return false;
        }
        unsafe {
            if visible {
                let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
                let _ = SetWindowPos(
                    self.hwnd,
                    Some(HWND_TOPMOST),
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                );
            } else {
                let _ = ShowWindow(self.hwnd, SW_HIDE);
            }
        }
        self.shown = visible;
        true
    }

    pub fn is_shown(&self) -> bool {
        self.shown
    }

    pub fn fit_above(&mut self, below: &Overlay) {
        unsafe {
            let mut r = RECT::default();
            let _ = GetWindowRect(below.hwnd, &mut r);
            let mut screen = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
            let _ = GetMonitorInfoW(MonitorFromWindow(below.hwnd, MONITOR_DEFAULTTOPRIMARY), &mut screen);
            let gap = self.px(EDGE_MARGIN);
            let top = screen.rcMonitor.top + gap;
            let frame = Some((r.left, top, (r.right - r.left).max(1), (r.top - gap - top).max(1)));
            if frame != self.frame {
                self.frame = frame;
                self.size = (0, 0);
            }
        }
    }

    pub fn refresh(&mut self, scene: &Scene) {
        let layout = self.layout(scene);
        if let (Pane::Marks, Some(b)) = (self.pane, layout.marks) {
            self.size = (layout.width, layout.height);
            unsafe {
                let _ = SetWindowPos(self.hwnd, None, b.x, b.y, layout.width, layout.height, SWP_NOZORDER | SWP_NOACTIVATE);
            }
            self.render(scene);
            return;
        }
        if let (Some((x, y, ..)), Pane::Map) = (self.frame, self.pane) {
            if (layout.width, layout.height) != self.size {
                self.size = (layout.width, layout.height);
                unsafe {
                    let _ = SetWindowPos(self.hwnd, None, x, y, layout.width, layout.height, SWP_NOZORDER | SWP_NOACTIVATE);
                }
            }
            self.render(scene);
            return;
        }
        let m = self.halo();
        let layout = Layout { width: layout.width + 2 * m, height: layout.height + 2 * m, ..layout };
        if (layout.width, layout.height) != self.size {
            self.size = (layout.width, layout.height);
            if self.pane == Pane::Popup {
                unsafe {
                    let x = (GetSystemMetrics(SM_CXSCREEN) - layout.width) / 2;
                    let screen_h = GetSystemMetrics(SM_CYSCREEN);
                    let y = (screen_h * 3 / 4 - layout.height / 2).min(screen_h - layout.height).max(0);
                    let _ = SetWindowPos(self.hwnd, None, x, y, layout.width, layout.height, SWP_NOZORDER | SWP_NOACTIVATE);
                }
                self.render(scene);
                return;
            }
            self.fit(layout.width, layout.height);
        }
        self.render(scene);
    }

    fn fit(&self, width: i32, height: i32) {
        let m = self.halo();
        unsafe {
            let mut r = RECT::default();
            let _ = GetWindowRect(self.hwnd, &mut r);
            let x = match (self.centre_x, self.right_x) {
                (Some(cx), _) => cx - width / 2,
                (None, Some(rx)) => rx + m - width,
                _ => r.left,
            };
            let y = match (self.middle_y, self.bottom_y) {
                (Some(cy), _) => cy - height / 2,
                (None, Some(bottom)) => bottom + m - height,
                _ => r.top,
            };
            let _ = SetWindowPos(self.hwnd, None, x, y, width, height, SWP_NOZORDER | SWP_NOACTIVATE);
        }
    }

    fn text_w(&self, face: Face, text: &str) -> i32 {
        unsafe {
            let dc = GetDC(Some(self.hwnd));
            let old = SelectObject(dc, HGDIOBJ(face.font.0));
            let mut size = SIZE::default();
            let w = wide(text);
            let _ = GetTextExtentPoint32W(dc, &w, &mut size);
            SelectObject(dc, old);
            ReleaseDC(Some(self.hwnd), dc);
            size.cx
        }
    }

    fn label_w(&self, face: Face, text: &str, padx: i32) -> i32 {
        self.text_w(face, text) + 2 * padx + 2 * BD
    }

    fn label_h(face: Face) -> i32 {
        face.line_h + 2 + 2 * BD
    }

    fn bar_h(&self) -> i32 {
        let pt = self.style.font_pt.max(1);
        (self.fonts.row.line_h * (FONT_PT + BAR_FONT_RISE) + pt - 1) / pt + 2 + 2 * BD
    }

    fn layout(&self, scene: &Scene) -> Layout {
        match self.pane {
            Pane::Left => self.layout_left(scene),
            Pane::Top => self.layout_top(scene),
            Pane::Nearest => self.layout_nearest(scene),
            Pane::Status => self.layout_status(scene),
            Pane::System => self.layout_system(scene),
            Pane::Coords => self.layout_coords(scene),
            Pane::Surface => self.layout_surface(scene),
            Pane::Terrain => self.layout_terrain(scene),
            Pane::Popup => self.layout_popup(scene),
            Pane::Map => self.layout_map(scene),
            Pane::Plan => self.layout_plan(scene),
            Pane::Poi => self.layout_poi(scene),
            Pane::Carrier => self.layout_carrier(scene),
            Pane::Marks => self.layout_marks(),
            Pane::Clock => self.layout_clock(scene),
            Pane::Range => self.layout_range(scene),
        }
    }

    fn clipped(&self, face: Face, s: &str, max_w: i32) -> String {
        if self.text_w(face, s) <= max_w {
            return s.to_string();
        }
        let chars: Vec<char> = s.chars().collect();
        (0..chars.len())
            .rev()
            .map(|n| format!("{}\u{2026}", chars[..n].iter().collect::<String>().trim_end()))
            .find(|t| self.text_w(face, t) <= max_w)
            .unwrap_or_default()
    }

    pub fn paint(&self, scene: &Scene) {
        unsafe {
            let mut ps = PAINTSTRUCT::default();
            BeginPaint(self.hwnd, &mut ps);
            let _ = EndPaint(self.hwnd, &ps);
        }
        self.render(scene);
    }

    fn render(&self, scene: &Scene) {
        let layout = self.layout(scene);
        let m = self.halo();
        let (w, h) = (layout.width.max(1) + 2 * m, layout.height.max(1) + 2 * m);
        unsafe {
            let screen = GetDC(None);
            let mem = CreateCompatibleDC(Some(screen));
            let info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w,
                    biHeight: -h,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
            if let Ok(bmp) = CreateDIBSection(Some(mem), &info, DIB_RGB_COLORS, &mut bits, None, 0) {
                let old_bmp = SelectObject(mem, HGDIOBJ(bmp.0));
                fill(mem, RECT { left: 0, top: 0, right: w, bottom: h }, KEY);
                let _ = GdiFlush();
                let pixels = std::slice::from_raw_parts_mut(bits as *mut u32, (w * h) as usize);
                let backdrop = layout.minimap.map(|b| self.backdrop(b, scene.density)).filter(|b| b.pixels.len() == pixels.len());
                if let Some(b) = &backdrop {
                    for (p, (c, ..)) in pixels.iter_mut().zip(&b.pixels) {
                        *p = *c;
                    }
                }
                SetBkMode(mem, TRANSPARENT);
                if m > 0 {
                    fill(mem, RECT { left: 0, top: 0, right: w, bottom: h }, PANEL_BG);
                    let _ = SetViewportOrgEx(mem, m, m, None);
                }
                self.beams.borrow_mut().clear();
                self.icons.borrow_mut().clear();
                self.draw(mem, &layout, scene);
                let _ = SetViewportOrgEx(mem, 0, 0, None);
                let _ = GdiFlush();
                apply_alpha(pixels, w as usize, h as usize, m as usize, self.opacity, backdrop.as_deref());
                for beam in self.beams.borrow().iter() {
                    beam.paint_at(pixels, w, h, self.opacity, m);
                }
                for icon in self.icons.borrow().iter() {
                    icon.paint_at(pixels, w, h, self.opacity, m);
                }
                let size = SIZE { cx: w, cy: h };
                let origin = POINT::default();
                let blend = BLENDFUNCTION {
                    BlendOp: AC_SRC_OVER as u8,
                    BlendFlags: 0,
                    SourceConstantAlpha: 255,
                    AlphaFormat: AC_SRC_ALPHA as u8,
                };
                let _ = UpdateLayeredWindow(
                    self.hwnd,
                    Some(screen),
                    None,
                    Some(&size),
                    Some(mem),
                    Some(&origin),
                    COLORREF(0),
                    Some(&blend),
                    ULW_ALPHA,
                );
                SelectObject(mem, old_bmp);
                let _ = DeleteObject(HGDIOBJ(bmp.0));
            }
            let _ = DeleteDC(mem);
            ReleaseDC(None, screen);
        }
    }

    fn halo(&self) -> i32 {
        if self.on_panel() { self.px(PANEL_FEATHER).max(0) } else { 0 }
    }

    fn on_panel(&self) -> bool {
        matches!(self.pane, Pane::Left | Pane::Plan | Pane::Poi | Pane::Carrier | Pane::Top | Pane::System | Pane::Coords | Pane::Surface | Pane::Terrain | Pane::Clock | Pane::Range | Pane::Nearest | Pane::Status)
    }

    fn draw(&self, dc: HDC, l: &Layout, scene: &Scene) {
        if self.on_panel() || self.pane == Pane::Marks {
            fill(dc, RECT { left: 0, top: 0, right: l.width, bottom: l.height }, PANEL_BG);
        }
        if let Some(b) = &l.nearest {
            self.draw_table(dc, b, scene.nearest, false);
        }
        if let Some(b) = &l.sector {
            self.draw_table(dc, b, scene.sector, true);
        }
        if let Some(b) = &l.tour {
            self.draw_table(dc, b, scene.tour, false);
        }
        if let Some(b) = &l.plan_nearest {
            self.draw_table(dc, b, scene.plan_nearest, false);
        }
        if let Some(b) = &l.poi {
            self.draw_table(dc, b, scene.poi, false);
        }
        if let Some(b) = &l.carrier_table {
            self.draw_table(dc, b, scene.carrier_table, false);
        }
        if let (Some(b), Some(panel)) = (&l.jump, scene.jump) {
            self.draw_route(dc, b, panel, scene);
        }
        if let (Some(b), Some(p)) = (&l.popup, scene.popup) {
            self.draw_popup(dc, l.width, l.height, b, p);
        }
        if let Some(b) = &l.marks {
            self.draw_ranges(dc, b);
        }
        if let Some(b) = l.minimap {
            self.draw_minimap(dc, b, scene);
        }
        if let (Some(b), Some(list)) = (&l.system_list, scene.system_list) {
            self.draw_system_list(dc, b, list);
        }
        let sheets = match self.pane {
            Pane::Plan => scene.plan_sheets,
            Pane::Coords => scene.coord_sheets,
            _ => scene.system_sheets,
        };
        for (b, sheet) in l.sheets.iter().zip(sheets) {
            self.draw_sheet(dc, b, sheet);
        }
        match self.pane {
            Pane::Clock => self.draw_clock(dc, scene),
            Pane::Range => self.draw_range(dc, scene),
            Pane::Status => self.draw_status(dc, scene),
            Pane::Surface => self.draw_surface(dc, scene),
            Pane::Terrain => self.draw_terrain(dc, scene),
            _ => {}
        }
    }

    pub fn mouse_down(&mut self) {
        if !self.draggable {
            return;
        }
        unsafe {
            let mut p = POINT::default();
            let mut r = RECT::default();
            if GetCursorPos(&mut p).is_ok() && GetWindowRect(self.hwnd, &mut r).is_ok() {
                self.drag = Some((p, r));
                SetCapture(self.hwnd);
            }
        }
    }

    pub fn mouse_move(&mut self) {
        self.track_drag();
    }

    fn track_drag(&mut self) {
        let Some((p0, r0)) = self.drag else { return };
        unsafe {
            if GetCapture() != self.hwnd {
                self.drag = None;
                return;
            }
            let mut p = POINT::default();
            if GetCursorPos(&mut p).is_ok() {
                let left = r0.left + p.x - p0.x;
                let top = r0.top + p.y - p0.y;
                let _ = SetWindowPos(
                    self.hwnd,
                    None,
                    left,
                    top,
                    0,
                    0,
                    SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
                );
                if self.centre_x.is_some() {
                    self.centre_x = Some(left + (r0.right - r0.left) / 2);
                }
                let m = self.halo();
                if self.right_x.is_some() {
                    self.right_x = Some(left + (r0.right - r0.left) - m);
                }
                if self.bottom_y.is_some() {
                    self.bottom_y = Some(r0.bottom + p.y - p0.y - m);
                }
                if self.middle_y.is_some() {
                    self.middle_y = Some(top + (r0.bottom - r0.top) / 2);
                }
            }
        }
    }

    pub fn mouse_up(&mut self) -> Option<(String, String)> {
        let (_, r0) = self.drag.take()?;
        let mut r = RECT::default();
        unsafe {
            let _ = ReleaseCapture();
            GetWindowRect(self.hwnd, &mut r).ok()?;
        }
        if (r.left, r.top) == (r0.left, r0.top) {
            return None;
        }
        let m = self.halo();
        let x = self.centre_x.or(self.right_x).unwrap_or(r.left + m);
        let y = self.middle_y.or(self.bottom_y).unwrap_or(r.top + m);
        Some(prefs::set_place(&self.pane.place_name(), (x, y)))
    }

    pub fn default_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
    }
}

fn fill(dc: HDC, r: RECT, c: Rgb) {
    unsafe {
        let brush = CreateSolidBrush(colorref(c));
        FillRect(dc, &r, brush);
        let _ = DeleteObject(HGDIOBJ(brush.0));
    }
}

fn line(dc: HDC, a: POINT, b: POINT, width: i32, c: Rgb) {
    unsafe {
        let pen = CreatePen(PS_SOLID, width, colorref(c));
        let old = SelectObject(dc, HGDIOBJ(pen.0));
        let _ = MoveToEx(dc, a.x, a.y, None);
        let _ = LineTo(dc, b.x, b.y);
        SelectObject(dc, old);
        let _ = DeleteObject(HGDIOBJ(pen.0));
    }
}

fn ring(dc: HDC, at: POINT, r: i32, width: i32, c: Rgb) {
    unsafe {
        let pen = CreatePen(PS_SOLID, width, colorref(c));
        let old_brush = SelectObject(dc, GetStockObject(NULL_BRUSH));
        let old_pen = SelectObject(dc, HGDIOBJ(pen.0));
        let _ = Ellipse(dc, at.x - r, at.y - r, at.x + r + 1, at.y + r + 1);
        SelectObject(dc, old_pen);
        SelectObject(dc, old_brush);
        let _ = DeleteObject(HGDIOBJ(pen.0));
    }
}

pub(super) fn dot(dc: HDC, at: POINT, r: i32, c: Rgb) {
    unsafe {
        let brush = CreateSolidBrush(colorref(c));
        let pen = CreatePen(PS_SOLID, 1, colorref(c));
        let old_brush = SelectObject(dc, HGDIOBJ(brush.0));
        let old_pen = SelectObject(dc, HGDIOBJ(pen.0));
        let _ = Ellipse(dc, at.x - r, at.y - r, at.x + r + 1, at.y + r + 1);
        SelectObject(dc, old_pen);
        SelectObject(dc, old_brush);
        let _ = DeleteObject(HGDIOBJ(pen.0));
        let _ = DeleteObject(HGDIOBJ(brush.0));
    }
}

fn segment(dc: HDC, a: POINT, b: POINT, c: Rgb) {
    unsafe {
        let pen = CreatePen(PS_SOLID, 1, colorref(c));
        let old = SelectObject(dc, HGDIOBJ(pen.0));
        let _ = MoveToEx(dc, a.x, a.y, None);
        let _ = LineTo(dc, b.x, b.y);
        SelectObject(dc, old);
        let _ = DeleteObject(HGDIOBJ(pen.0));
    }
}

pub(super) fn carrier_icon(dc: HDC, cx: i32, cy: i32, h: i32, c: Rgb) {
    let unit = h as f64 / CARRIER_ICON_SPAN;
    let at = |(x, y): (f64, f64)| POINT { x: cx + (x * unit).round() as i32, y: cy + (y * unit).round() as i32 };
    let mut hull: Vec<POINT> = CARRIER_ICON_HULL.iter().map(|&p| at(p)).collect();
    hull.push(hull[0]);
    let (ox, oy, r) = CARRIER_ICON_RING;
    let ring: Vec<POINT> = (0..=CARRIER_ICON_RING_STEPS)
        .map(|k| {
            let t = k as f64 * std::f64::consts::TAU / CARRIER_ICON_RING_STEPS as f64;
            at((ox + r * t.cos(), oy + r * t.sin()))
        })
        .collect();
    let bar = [at((ox - CARRIER_ICON_BAR, oy)), at((ox + CARRIER_ICON_BAR, oy))];
    unsafe {
        let pen = CreatePen(PS_SOLID, (h / CARRIER_ICON_PEN_DIV).max(1), colorref(c));
        let old = SelectObject(dc, HGDIOBJ(pen.0));
        for stroke in [&hull[..], &ring[..], &bar[..]] {
            let _ = MoveToEx(dc, stroke[0].x, stroke[0].y, None);
            for q in &stroke[1..] {
                let _ = LineTo(dc, q.x, q.y);
            }
        }
        SelectObject(dc, old);
        let _ = DeleteObject(HGDIOBJ(pen.0));
    }
}

const EDGE: [(i32, i32); 8] = [(-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1)];

fn edged(dc: HDC, x: i32, y: i32, w: &[u16], c: Rgb) {
    unsafe {
        SetTextColor(dc, colorref(TEXT_EDGE));
        for (dx, dy) in EDGE {
            let _ = TextOutW(dc, x + dx, y + dy, w);
        }
        SetTextColor(dc, colorref(c));
        let _ = TextOutW(dc, x, y, w);
    }
}

fn text(dc: HDC, face: Face, x: i32, y: i32, s: &str, c: Rgb) {
    unsafe {
        let old = SelectObject(dc, HGDIOBJ(face.font.0));
        edged(dc, x, y, &wide(s), c);
        SelectObject(dc, old);
    }
}

#[allow(clippy::too_many_arguments)]
fn place(dc: HDC, face: Face, left: i32, right: i32, y: i32, s: &str, anchor: Anchor, pad: i32, c: Rgb) {
    unsafe {
        let old = SelectObject(dc, HGDIOBJ(face.font.0));
        let w = wide(s);
        let mut size = SIZE::default();
        let _ = GetTextExtentPoint32W(dc, &w, &mut size);
        let x = match anchor {
            Anchor::W => left + pad + BD,
            Anchor::E => right - pad - BD - size.cx,
        };
        edged(dc, x, y + 1 + BD, &w, c);
        SelectObject(dc, old);
    }
}

fn delete_fonts(f: &Fonts) {
    for face in [f.row, f.head, f.small, f.title] {
        unsafe {
            let _ = DeleteObject(HGDIOBJ(face.font.0));
        }
    }
}

fn make_fonts(hwnd: HWND, base: i32, scale: f64) -> Fonts {
    let face = |pt: i32, bold: bool| unsafe {
        let family: Vec<u16> = FONT_FAMILY.encode_utf16().chain(std::iter::once(0)).collect();
        let font = CreateFontW(
            -((pt as f64 * scale * 96.0 / 72.0).round() as i32),
            0,
            0,
            0,
            if bold { FW_BOLD.0 as i32 } else { FW_NORMAL.0 as i32 },
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            DEFAULT_QUALITY,
            (FIXED_PITCH.0 | FF_MODERN.0) as u32,
            PCWSTR(family.as_ptr()),
        );
        let dc = GetDC(Some(hwnd));
        let old = SelectObject(dc, HGDIOBJ(font.0));
        let mut tm = TEXTMETRICW::default();
        let _ = GetTextMetricsW(dc, &mut tm);
        let mut zero = SIZE::default();
        let _ = GetTextExtentPoint32W(dc, &wide("0"), &mut zero);
        SelectObject(dc, old);
        ReleaseDC(Some(hwnd), dc);
        Face { font, char_w: zero.cx, line_h: tm.tmAscent + tm.tmDescent }
    };
    Fonts {
        row: face(base, false),
        head: face(base, true),
        small: face((base - 2).max(7), false),
        title: face((base - 1).max(8), true),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_panel_fades_to_nothing_at_its_edges_and_is_whole_inside() {
        let (w, h, edge) = (100, 60, 10);
        assert_eq!(feather(0, w, h, edge), 0.0);
        assert_eq!(feather(30 * w + 50, w, h, edge), 1.0);
        let left = feather(30 * w + 5, w, h, edge);
        assert!(left > 0.0 && left < 1.0);
        assert!(feather(5 * w + 5, w, h, edge) < left);
        assert_eq!(feather(0, w, h, 0), 1.0);
    }

    #[test]
    fn nearest_and_the_galaxy_maps_tables_share_a_top_right_corner() {
        unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
            Overlay::default_proc(hwnd, msg, wparam, lparam)
        }
        let corner = |pane: Pane, width: i32, height: i32| {
            let style = Style { font_pt: FONT_PT - TOP_FONT_DROP, scale: 1.0, opacity: 1.0, draggable: true };
            let o = Overlay::create(style, pane, proc).unwrap();
            o.fit(width, height);
            let mut r = RECT::default();
            unsafe { GetWindowRect(o.hwnd, &mut r).unwrap() };
            (r.right - o.halo(), r.top)
        };
        let nearest = corner(Pane::Nearest, 340, 600);
        assert_eq!(nearest, corner(Pane::Plan, 450, 1100));
        assert_eq!(nearest.0, unsafe { GetSystemMetrics(SM_CXSCREEN) } - EDGE_MARGIN);
    }

    #[test]
    fn the_poi_and_carrier_panes_open_beside_the_galaxy_maps_tables_without_touching() {
        unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
            Overlay::default_proc(hwnd, msg, wparam, lparam)
        }
        let rect = |pane: Pane, columns: Vec<Column>, rows: usize| {
            let style = Style { font_pt: FONT_PT - TOP_FONT_DROP, scale: 1.0, opacity: 1.0, draggable: true };
            let o = Overlay::create(style, pane, proc).unwrap();
            let b = o.table_box(&TargetTable::new(columns, rows, "", false, false).untitled());
            o.fit(b.width + 2 * o.halo(), b.height + 2 * o.halo());
            let mut r = RECT::default();
            unsafe { GetWindowRect(o.hwnd, &mut r).unwrap() };
            r
        };
        let plan = rect(Pane::Plan, plan_nearest_columns(), 30);
        let poi = rect(Pane::Poi, poi_columns(), crate::app::POI_TABLE_ROWS);
        let carrier = rect(Pane::Carrier, carrier_jump_columns(), 6);
        assert_eq!((poi.right, poi.top), (plan.left, plan.top));
        assert_eq!((carrier.right, carrier.top), (poi.right, poi.bottom));
        assert_ne!(Pane::Poi.place_name(), Pane::Carrier.place_name());
    }

    #[test]
    fn the_terrain_pane_keeps_its_left_edge_and_its_middle_as_it_grows() {
        unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
            Overlay::default_proc(hwnd, msg, wparam, lparam)
        }
        let style = Style { font_pt: FONT_PT, scale: 1.0, opacity: 1.0, draggable: true };
        let pane = Overlay::create(style, Pane::Terrain, proc).unwrap();
        let rect = |height: i32| {
            pane.fit(300, height);
            let mut r = RECT::default();
            unsafe { GetWindowRect(pane.hwnd, &mut r).unwrap() };
            r
        };
        let (one, many) = (rect(60), rect(200));
        let screen_h = unsafe { GetSystemMetrics(SM_CYSCREEN) };
        assert_eq!((one.left + pane.halo(), many.left), (EDGE_MARGIN, one.left));
        assert_eq!(((one.top + one.bottom) / 2, (many.top + many.bottom) / 2), (screen_h / 2, screen_h / 2));
    }
}
