use std::cell::RefCell;
use std::rc::Rc;

use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, BLENDFUNCTION, BeginPaint,
    CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, EndPaint, GdiFlush, GetDC,
    GetMonitorInfoW, GetTextExtentPoint32W, HDC, HGDIOBJ, MONITORINFO, MONITOR_DEFAULTTOPRIMARY,
    MonitorFromWindow, PAINTSTRUCT, ReleaseDC, SelectObject, SetBkMode, SetViewportOrgEx, TRANSPARENT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CS_HREDRAW, CS_VREDRAW, CreateWindowExW, DefWindowProcW, GetSystemMetrics, GetWindowRect,
    HWND_TOPMOST, IDC_ARROW, LoadCursorW, RegisterClassExW, SM_CXSCREEN, SM_CYSCREEN, SWP_NOACTIVATE,
    SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SW_HIDE, SW_SHOWNOACTIVATE, SetTimer, SetWindowPos, ShowWindow,
    ULW_ALPHA, UpdateLayeredWindow, WNDCLASSEXW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};
use windows::core::{PCWSTR, w};

use crate::hud::*;

pub const SHARE_MAX: u32 = 1000;

type BackdropCache = (MiniBox, [u64; 2], Rc<Backdrop>);

pub struct Overlay {
    pub hwnd: HWND,
    pub pane: Pane,
    across: Across,
    down: Down,
    point: (i32, i32),
    sample: Option<&'static str>,
    pub(in crate::hud) frame: Option<(i32, i32, i32, i32)>,
    pub(in crate::hud) backdrop: RefCell<Option<BackdropCache>>,
    pub(in crate::hud) beams: RefCell<Vec<Beam>>,
    pub(in crate::hud) icons: RefCell<Vec<Icon>>,
    pub(in crate::hud) fonts: Fonts,
    style: Style,
    shown: bool,
    size: (i32, i32),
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
                WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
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
            let (across, down) = match pane.hud().at {
                At::Screen(across, down) => (across, down),
                _ => (Across::Left, Down::Top),
            };
            let mut overlay = Overlay {
                hwnd,
                pane,
                across,
                down,
                point: (0, 0),
                sample: None,
                frame: None,
                backdrop: RefCell::new(None),
                beams: RefCell::new(Vec::new()),
                icons: RefCell::new(Vec::new()),
                fonts: make_fonts(hwnd, style.font_pt, style.scale),
                style,
                shown: false,
                size: (0, 0),
                opacity: (style.opacity.clamp(0.0, 1.0) * 255.0).round() as u8,
            };
            overlay.anchor();
            Ok(overlay)
        }
    }

    pub(in crate::hud) fn px(&self, v: i32) -> i32 {
        let scaled = (v as f64 * self.style.scale).round() as i32;
        if v > 0 { scaled.max(1) } else { scaled }
    }

    pub fn anchor(&mut self) {
        let (screen_w, screen_h) = screen::screen_size();
        self.point = prefs::place(self.pane.hud().place)
            .filter(|(x, y)| (0..=screen_w).contains(x) && (0..=screen_h).contains(y))
            .unwrap_or_else(|| self.default_point(screen_w, screen_h));
        self.size = (0, 0);
    }

    pub(in crate::hud) fn move_to(&mut self, point: (i32, i32)) {
        if point != self.point {
            self.point = point;
            self.size = (0, 0);
        }
    }

    pub fn place_under(&mut self, above: &Overlay) {
        let mut r = RECT::default();
        if unsafe { GetWindowRect(above.hwnd, &mut r) }.is_ok() {
            self.move_to(((r.left + r.right) / 2, r.bottom - above.halo() + 2 * self.px(PANEL_FEATHER)));
        }
    }

    pub(in crate::hud) fn bottom_at_top_centre(&self) -> Option<i32> {
        let mut r = RECT::default();
        unsafe { GetWindowRect(self.hwnd, &mut r).ok()? };
        let ((screen_w, screen_h), m) = (screen::screen_size(), self.halo());
        let centred = (r.left + m..r.right - m).contains(&(screen_w / 2));
        (self.shown && centred && r.top + m < screen_h / 4).then_some(r.bottom - m)
    }

    fn default_point(&self, screen_w: i32, screen_h: i32) -> (i32, i32) {
        let margin = self.px(EDGE_MARGIN);
        let x = match self.across {
            Across::Left => margin,
            Across::Centre => screen_w / 2,
            Across::Right => screen_w - margin,
            Across::BesideTables => screen_w - margin - self.column_widths(&plan_nearest_columns()).iter().sum::<i32>() - 2 * self.px(PANEL_FEATHER),
        };
        let y = match self.down {
            Down::Top => margin,
            Down::UnderClock => margin + self.bar_h() + 2 * self.px(PANEL_FEATHER),
            Down::Middle => screen_h / 2,
            Down::Bottom => screen_h - margin,
        };
        (x, y)
    }

    pub fn show_sample(&mut self, sample: Option<&'static str>) {
        self.sample = sample;
    }

    fn content(&self) -> (i32, i32) {
        (self.size.0 - 2 * self.halo(), self.size.1 - 2 * self.halo())
    }

    pub fn point_at(&self, share: (u32, u32)) -> (i32, i32) {
        let ((screen_w, screen_h), (w, h)) = (screen::screen_size(), self.content());
        let edge = |share: u32, free: i32| (f64::from(free.max(0)) * f64::from(share) / f64::from(SHARE_MAX)).round() as i32;
        (edge(share.0, screen_w - w) + self.across.offset(w), edge(share.1, screen_h - h) + self.down.offset(h))
    }

    pub fn share(&self) -> (u32, u32) {
        let ((screen_w, screen_h), (w, h)) = (screen::screen_size(), self.content());
        let share = |edge: i32, free: i32| if free <= 0 { 0 } else { (f64::from(edge.clamp(0, free)) * f64::from(SHARE_MAX) / f64::from(free)).round() as u32 };
        (share(self.point.0 - self.across.offset(w), screen_w - w), share(self.point.1 - self.down.offset(h), screen_h - h))
    }

    pub(in crate::hud) fn fit(&self, width: i32, height: i32) {
        let (m, (screen_w, screen_h)) = (self.halo(), screen::screen_size());
        let (w, h) = (width - 2 * m, height - 2 * m);
        let x = (self.point.0 - self.across.offset(w)).clamp(0, (screen_w - w).max(0));
        let y = (self.point.1 - self.down.offset(h)).clamp(0, (screen_h - h).max(0));
        unsafe {
            let _ = SetWindowPos(self.hwnd, None, x - m, y - m, width, height, SWP_NOZORDER | SWP_NOACTIVATE);
        }
    }

    pub fn restyle(&mut self, style: Style) {
        if style == self.style {
            return;
        }
        let moved = style.scale != self.style.scale;
        delete_fonts(&self.fonts);
        self.fonts = make_fonts(self.hwnd, style.font_pt, style.scale);
        self.style = style;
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
        if let (At::Spectrum, Some(b)) = (self.pane.hud().at, layout.marks) {
            self.size = (layout.width, layout.height);
            unsafe {
                let _ = SetWindowPos(self.hwnd, None, b.x, b.y, layout.width, layout.height, SWP_NOZORDER | SWP_NOACTIVATE);
            }
            self.render(scene);
            return;
        }
        if let (Some((x, y, ..)), At::Frame) = (self.frame, self.pane.hud().at) {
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
            if self.pane.hud().at == At::LowerHalf {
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

    pub(in crate::hud) fn text_w(&self, face: Face, text: &str) -> i32 {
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

    pub(in crate::hud) fn label_w(&self, face: Face, text: &str, padx: i32) -> i32 {
        self.text_w(face, text) + 2 * padx + 2 * BD
    }

    pub(in crate::hud) fn label_h(face: Face) -> i32 {
        face.line_h + 2 + 2 * BD
    }

    pub(in crate::hud) fn bar_h(&self) -> i32 {
        Self::label_h(self.fonts.bar)
    }

    pub(in crate::hud) fn layout(&self, scene: &Scene) -> Layout {
        match self.sample {
            Some(title) => Layout::sized(self.text_w(self.fonts.bar, title) + 2 * self.px(PAD_X), self.bar_h()),
            None => (self.pane.hud().layout)(self, scene),
        }
    }

    pub(in crate::hud) fn clipped(&self, face: Face, s: &str, max_w: i32) -> String {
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

    pub(in crate::hud) fn render(&self, scene: &Scene) {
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
                    fill(mem, RECT { left: 0, top: 0, right: w, bottom: h }, self.pane.hud().ground.fill().0);
                    let _ = SetViewportOrgEx(mem, m, m, None);
                }
                self.beams.borrow_mut().clear();
                self.icons.borrow_mut().clear();
                self.draw(mem, &layout, scene);
                let _ = SetViewportOrgEx(mem, 0, 0, None);
                let _ = GdiFlush();
                apply_alpha(pixels, w as usize, h as usize, m as usize, self.opacity, self.pane.hud().ground.fill(), backdrop.as_deref());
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
                    SourceConstantAlpha: (layout.alpha * 255.0).round() as u8,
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

    pub(in crate::hud) fn halo(&self) -> i32 {
        if self.pane.hud().ground.is_panel() { self.px(PANEL_FEATHER).max(0) } else { 0 }
    }

    fn draw(&self, dc: HDC, l: &Layout, scene: &Scene) {
        let hud = self.pane.hud();
        if hud.ground != Ground::Clear {
            fill(dc, RECT { left: 0, top: 0, right: l.width, bottom: l.height }, hud.ground.fill().0);
        }
        match self.sample {
            Some(title) => text(dc, self.fonts.bar, self.px(PAD_X), 1 + BD, title, CLOCK_TEXT),
            None => (hud.draw)(self, dc, l, scene),
        }
    }

    pub fn default_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nearest_and_the_galaxy_maps_tables_share_a_top_right_corner() {
        unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
            Overlay::default_proc(hwnd, msg, wparam, lparam)
        }
        let corner = |pane: Pane, width: i32, height: i32| {
            let style = Style { font_pt: FONT_PT - TOP_FONT_DROP, scale: 1.0, opacity: 1.0 };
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
    fn the_carrier_pane_opens_beside_the_galaxy_maps_tables_without_touching() {
        unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
            Overlay::default_proc(hwnd, msg, wparam, lparam)
        }
        let rect = |pane: Pane, columns: Vec<Column>, rows: usize| {
            let style = Style { font_pt: FONT_PT - TOP_FONT_DROP, scale: 1.0, opacity: 1.0 };
            let o = Overlay::create(style, pane, proc).unwrap();
            let b = o.table_box(&TargetTable::new(columns, rows, "", false, false).untitled());
            o.fit(b.width + 2 * o.halo(), b.height + 2 * o.halo());
            let mut r = RECT::default();
            unsafe { GetWindowRect(o.hwnd, &mut r).unwrap() };
            r
        };
        let plan = rect(Pane::Plan, plan_nearest_columns(), 30);
        let carrier = rect(Pane::Carrier, carrier_jump_columns(), 6);
        assert_eq!((carrier.right, carrier.top), (plan.left, plan.top));
    }

    #[test]
    fn the_planet_pane_stands_centred_under_the_surface_pane_without_touching() {
        unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
            Overlay::default_proc(hwnd, msg, wparam, lparam)
        }
        let style = Style { font_pt: FONT_PT, scale: 1.0, opacity: 1.0 };
        let mut above = Overlay::create(style, Pane::Surface, proc).unwrap();
        let mut under = Overlay::create(style, Pane::Planet, proc).unwrap();
        let rect = |o: &Overlay| {
            let mut r = RECT::default();
            unsafe { GetWindowRect(o.hwnd, &mut r).unwrap() };
            r
        };
        for point in [above.point, (500, 300)] {
            above.move_to(point);
            above.fit(400, 90);
            under.place_under(&above);
            under.fit(600, 60);
            let (a, u) = (rect(&above), rect(&under));
            assert_eq!((u.left + u.right, u.top), (a.left + a.right, a.bottom));
        }
    }

    #[test]
    fn the_terrain_pane_keeps_its_left_edge_and_its_middle_as_it_grows() {
        unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
            Overlay::default_proc(hwnd, msg, wparam, lparam)
        }
        let style = Style { font_pt: FONT_PT, scale: 1.0, opacity: 1.0 };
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

    #[test]
    fn sliders_move_a_pane_from_edge_to_edge_and_read_back_where_it_is() {
        unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
            Overlay::default_proc(hwnd, msg, wparam, lparam)
        }
        let style = Style { font_pt: FONT_PT, scale: 1.0, opacity: 1.0 };
        let (screen_w, screen_h) = screen::screen_size();
        for (pane, _) in MOVABLE {
            let mut o = Overlay::create(style, pane, proc).unwrap();
            let m = o.halo();
            o.size = (400 + 2 * m, 100 + 2 * m);
            for (share, corner) in [((0, 0), (0, 0)), ((500, 500), ((screen_w - 400) / 2, (screen_h - 100) / 2)), ((SHARE_MAX, SHARE_MAX), (screen_w - 400, screen_h - 100))] {
                o.point = o.point_at(share);
                o.fit(o.size.0, o.size.1);
                let mut r = RECT::default();
                unsafe { GetWindowRect(o.hwnd, &mut r).unwrap() };
                assert_eq!((r.left + m, r.top + m), corner, "{pane:?}");
                assert_eq!(o.share(), share, "{pane:?}");
            }
        }
    }

    #[test]
    fn a_pane_that_outgrows_its_place_stays_on_the_screen() {
        unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
            Overlay::default_proc(hwnd, msg, wparam, lparam)
        }
        let style = Style { font_pt: FONT_PT, scale: 1.0, opacity: 1.0 };
        let mut o = Overlay::create(style, Pane::System, proc).unwrap();
        o.point = (5, 0);
        o.fit(600, 300);
        let mut r = RECT::default();
        unsafe { GetWindowRect(o.hwnd, &mut r).unwrap() };
        assert_eq!(r.left + o.halo(), 0);
    }
}
