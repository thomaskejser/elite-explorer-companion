use std::rc::Rc;

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, RECT, SIZE};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BeginPaint, BitBlt, CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DRAW_TEXT_FORMAT, DT_CENTER,
    DT_END_ELLIPSIS, DT_LEFT, DT_NOPREFIX, DT_RIGHT, DT_SINGLELINE, DT_VCENTER, DeleteDC, DeleteObject, DrawTextW, EndPaint, GdiFlush,
    GetTextExtentPoint32W, HDC, HFONT, HGDIOBJ, InvalidateRect, PAINTSTRUCT, SRCCOPY, SelectObject, SetBkMode, SetTextColor, TRANSPARENT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent};
use windows::Win32::UI::WindowsAndMessaging::{
    CS_DBLCLKS, CreateWindowExW, GetClientRect, IDC_ARROW, LoadCursorW, RegisterClassExW, WINDOW_EX_STYLE, WNDCLASSEXW, WNDPROC, WS_CHILD,
    WS_CLIPSIBLINGS,
};
use windows::core::PCWSTR;

use crate::database::{DENSITY_GRID, MAP_GRID, MapGrid};
use crate::theme::{
    HEADER_LINE, MAP_BORDER, MAP_FADE, MAP_GRADIENT, MAP_LABEL, MAP_SECTOR_EDGE, MAP_SELECTED, MAP_SPACE, MAP_STARS, Rgb, TABLE_ROW, TABLE_TEXT,
};

use super::expected_table::{colorref, fill};

pub const REGIONS: usize = 256;
const MARGIN_CELLS: usize = 24;
const LEGEND_BAR: i32 = 10;
const LEGEND_TICK: i32 = 4;
const LEGEND_MARK_LINE: i32 = 18;
pub const LEGEND_LINE: i32 = 20;
pub const LEGEND_HEIGHT: i32 = 2 * LEGEND_LINE + LEGEND_BAR + 8;
const HOVER_TINT: f64 = 0.18;
const SELECTED_TINT: f64 = 0.35;
const EDGE_STEPS: [(i32, i32); 4] = [(0, -1), (-1, 0), (1, 0), (0, 1)];

pub type Bounds = (usize, usize, usize, usize);

pub struct MapLayout {
    pub top: i32,
    pub right: i32,
    pub pad: i32,
    pub inset: i32,
    pub search: RECT,
}

pub struct Cache {
    w: i32,
    h: i32,
    pub ids: Vec<u8>,
    pub density: Vec<f32>,
    pub border: Vec<bool>,
}

pub struct Canvas {
    pub hwnd: HWND,
    pub grid: Option<Rc<MapGrid>>,
    pub centres: Vec<Option<(f64, f64)>>,
    pub font: HFONT,
    pub small: HFONT,
    pub layout: MapLayout,
    bounds: Bounds,
    galaxy_bounds: Bounds,
    centred: bool,
    cache: Option<Cache>,
    tracking: bool,
}

pub fn lerp(a: Rgb, b: Rgb, t: f64) -> Rgb {
    let m = |x: u8, y: u8| (x as f64 + (y as f64 - x as f64) * t).round() as u8;
    Rgb(m(a.0, b.0), m(a.1, b.1), m(a.2, b.2))
}

pub fn scale(c: Rgb, f: f64) -> Rgb {
    let m = |x: u8| (x as f64 * f).round().clamp(0.0, 255.0) as u8;
    Rgb(m(c.0), m(c.1), m(c.2))
}

pub fn gradient(t: f64) -> Rgb {
    let t = t.clamp(0.0, 1.0) * (MAP_GRADIENT.len() - 1) as f64;
    let i = (t.floor() as usize).min(MAP_GRADIENT.len() - 2);
    lerp(MAP_GRADIENT[i], MAP_GRADIENT[i + 1], t - i as f64)
}

fn dib(c: Rgb) -> u32 {
    (c.0 as u32) << 16 | (c.1 as u32) << 8 | c.2 as u32
}

pub fn text_width(dc: HDC, font: HFONT, s: &str) -> i32 {
    text_size(dc, font, s).cx
}

pub fn text_size(dc: HDC, font: HFONT, s: &str) -> SIZE {
    let t: Vec<u16> = s.encode_utf16().collect();
    let mut size = SIZE::default();
    unsafe {
        let old = SelectObject(dc, HGDIOBJ(font.0));
        let _ = GetTextExtentPoint32W(dc, &t, &mut size);
        SelectObject(dc, old);
    }
    size
}

pub fn draw_aligned(dc: HDC, font: HFONT, r: RECT, s: &str, c: Rgb, align: DRAW_TEXT_FORMAT) {
    if s.is_empty() {
        return;
    }
    let mut t: Vec<u16> = s.encode_utf16().collect();
    let mut r = r;
    unsafe {
        let old = SelectObject(dc, HGDIOBJ(font.0));
        SetTextColor(dc, colorref(c));
        DrawTextW(dc, &mut t, &mut r, DT_SINGLELINE | DT_NOPREFIX | align);
        SelectObject(dc, old);
    }
}

pub fn draw_text(dc: HDC, font: HFONT, r: RECT, s: &str, c: Rgb, centre: bool) {
    if s.is_empty() {
        return;
    }
    let mut t: Vec<u16> = s.encode_utf16().collect();
    let mut r = r;
    unsafe {
        let old = SelectObject(dc, HGDIOBJ(font.0));
        SetTextColor(dc, colorref(c));
        let align = if centre { DT_CENTER } else { DT_LEFT };
        DrawTextW(dc, &mut t, &mut r, DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX | align);
        SelectObject(dc, old);
    }
}

pub fn draw_outlined(dc: HDC, font: HFONT, r: RECT, s: &str, c: Rgb) {
    let format = DT_SINGLELINE | DT_VCENTER | DT_CENTER | DT_NOPREFIX | DT_END_ELLIPSIS;
    for (dx, dy) in EDGE_STEPS {
        let at = RECT { left: r.left + dx, right: r.right + dx, top: r.top + dy, bottom: r.bottom + dy };
        draw_aligned(dc, font, at, s, MAP_SECTOR_EDGE, format);
    }
    draw_aligned(dc, font, r, s, c, format);
}

pub fn outline(dc: HDC, r: RECT, edge: i32, c: Rgb) {
    for side in [
        RECT { bottom: r.top + edge, ..r },
        RECT { top: r.bottom - edge, ..r },
        RECT { right: r.left + edge, ..r },
        RECT { left: r.right - edge, ..r },
    ] {
        fill(dc, side, c);
    }
}

pub fn tint(base: Rgb, hovered: bool, selected: bool) -> Rgb {
    let mut base = base;
    if hovered {
        base = lerp(base, Rgb(255, 255, 255), HOVER_TINT);
    }
    if selected {
        base = lerp(base, MAP_SELECTED, SELECTED_TINT);
    }
    base
}

pub fn point(lparam: LPARAM) -> (i32, i32) {
    ((lparam.0 & 0xffff) as i16 as i32, ((lparam.0 >> 16) & 0xffff) as i16 as i32)
}

pub fn region_bounds(regions: &[u8], region: u8) -> Option<Bounds> {
    let mut found: Option<Bounds> = None;
    for (z, row) in regions.chunks(MAP_GRID).enumerate() {
        let Some(first) = row.iter().position(|&id| id == region) else { continue };
        let last = row.iter().rposition(|&id| id == region).unwrap_or(first);
        found = Some(found.map_or((first, z, last, z), |(x0, z0, x1, _)| (x0.min(first), z0, x1.max(last), z)));
    }
    found.map(widened)
}

fn widened((x0, z0, x1, z1): Bounds) -> Bounds {
    (
        x0.saturating_sub(MARGIN_CELLS),
        z0.saturating_sub(MARGIN_CELLS),
        (x1 + MARGIN_CELLS).min(MAP_GRID - 1),
        (z1 + MARGIN_CELLS).min(MAP_GRID - 1),
    )
}

impl Canvas {
    pub fn create(parent: HWND, instance: HINSTANCE, class_name: PCWSTR, proc: WNDPROC) -> Result<Canvas, String> {
        let hwnd = unsafe {
            let class = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                style: CS_DBLCLKS,
                lpfnWndProc: proc,
                hInstance: GetModuleHandleW(None).map_err(|e| e.to_string())?.into(),
                hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
                lpszClassName: class_name,
                ..Default::default()
            };
            RegisterClassExW(&class);
            CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                class_name,
                PCWSTR::null(),
                WS_CHILD | WS_CLIPSIBLINGS,
                0,
                0,
                0,
                0,
                Some(parent),
                None,
                Some(instance),
                None,
            )
            .map_err(|e| e.to_string())?
        };
        let all = (0, 0, MAP_GRID - 1, MAP_GRID - 1);
        Ok(Canvas {
            hwnd,
            grid: None,
            centres: vec![None; REGIONS],
            font: HFONT::default(),
            small: HFONT::default(),
            layout: MapLayout { top: 0, right: 0, pad: 0, inset: 0, search: RECT::default() },
            bounds: all,
            galaxy_bounds: all,
            centred: false,
            cache: None,
            tracking: false,
        })
    }

    pub fn set_fonts(&mut self, font: HFONT, small: HFONT) {
        self.font = font;
        self.small = small;
        self.invalidate();
    }

    pub fn set_layout(&mut self, layout: MapLayout) {
        self.layout = layout;
        self.cache = None;
        self.invalidate();
    }

    pub fn show_grid(&mut self, grid: Rc<MapGrid>) {
        let mut sums = vec![(0f64, 0f64, 0f64); REGIONS];
        let (mut x0, mut z0, mut x1, mut z1) = (MAP_GRID, MAP_GRID, 0, 0);
        for z in 0..MAP_GRID {
            for x in 0..MAP_GRID {
                let id = grid.regions[z * MAP_GRID + x] as usize;
                if id == 0 {
                    continue;
                }
                let s = &mut sums[id];
                s.0 += x as f64;
                s.1 += z as f64;
                s.2 += 1.0;
                (x0, z0, x1, z1) = (x0.min(x), z0.min(z), x1.max(x), z1.max(z));
            }
        }
        if x1 >= x0 {
            self.galaxy_bounds = widened((x0, z0, x1, z1));
            if !self.centred {
                self.bounds = self.galaxy_bounds;
            }
        }
        self.centres = sums.iter().map(|s| (s.2 > 0.0).then(|| (s.0 / s.2, s.1 / s.2))).collect();
        self.grid = Some(grid);
        self.cache = None;
        self.invalidate();
    }

    pub fn show_bounds(&mut self, bounds: Bounds) {
        self.bounds = bounds;
        self.centred = true;
        self.cache = None;
        self.invalidate();
    }

    pub fn show_galaxy(&mut self) {
        self.bounds = self.galaxy_bounds;
        self.centred = false;
        self.cache = None;
        self.invalidate();
    }

    pub fn invalidate(&self) {
        unsafe {
            let _ = InvalidateRect(Some(self.hwnd), None, false);
        }
    }

    fn client(&self) -> RECT {
        let mut c = RECT::default();
        unsafe {
            let _ = GetClientRect(self.hwnd, &mut c);
        }
        c
    }

    pub fn size(&self) -> (i32, i32) {
        let c = self.client();
        (c.right.max(1), c.bottom.max(1))
    }

    pub fn map_rect(&self) -> RECT {
        let c = self.client();
        RECT { top: self.layout.top, right: c.right - self.layout.right, ..c }
    }

    fn viewport(&self, r: RECT) -> (f64, f64, f64) {
        let r = RECT { top: r.top + self.layout.inset, ..r };
        let (x0, z0, x1, z1) = self.bounds;
        let span_x = (x1 - x0 + 1) as f64;
        let span_z = (z1 - z0 + 1) as f64;
        let w = (r.right - r.left).max(1) as f64;
        let h = (r.bottom - r.top).max(1) as f64;
        let s = (span_x / w).max(span_z / h);
        let ox = if self.centred { r.left as f64 + (w - span_x / s) / 2.0 } else { r.left as f64 };
        let oy = r.top as f64 + (h - span_z / s) / 2.0;
        (s, ox, oy)
    }

    pub fn to_px(&self, r: RECT, u: f64, v: f64) -> (f64, f64) {
        let (s, ox, oy) = self.viewport(r);
        let (x0, _, _, z1) = self.bounds;
        (ox + (u - x0 as f64) / s, oy + (z1 as f64 - v) / s)
    }

    pub fn grid_at(&self, r: RECT, px: i32, py: i32) -> Option<(f64, f64)> {
        if px < r.left || px >= r.right || py < r.top || py >= r.bottom {
            return None;
        }
        let (s, ox, oy) = self.viewport(r);
        let (x0, _, _, z1) = self.bounds;
        let u = x0 as f64 + (px as f64 - ox) * s;
        let v = z1 as f64 - (py as f64 - oy) * s;
        let edge = MAP_GRID as f64;
        if u < 0.0 || u >= edge || v < 0.0 || v >= edge {
            return None;
        }
        Some((u, v))
    }

    pub fn region_at(&self, px: i32, py: i32) -> Option<u8> {
        let grid = self.grid.as_ref()?;
        let (u, v) = self.grid_at(self.map_rect(), px, py)?;
        let id = grid.regions[v as usize * MAP_GRID + u as usize];
        (id != 0).then_some(id)
    }

    pub fn refresh_cache(&mut self) -> bool {
        let (w, h) = self.size();
        if self.cache.as_ref().is_some_and(|c| c.w == w && c.h == h) {
            return false;
        }
        self.cache = self.build_cache(w, h);
        true
    }

    fn build_cache(&self, w: i32, h: i32) -> Option<Cache> {
        let grid = self.grid.as_ref()?;
        let r = self.map_rect();
        let max_density = grid.density.iter().copied().max().unwrap_or(1).max(1) as f32;
        let ln_max = (1.0 + max_density).ln();
        let n = (w * h) as usize;
        let mut ids = vec![0u8; n];
        let mut density = vec![0f32; n];
        for py in 0..h {
            for px in 0..w {
                if let Some((u, v)) = self.grid_at(r, px, py) {
                    let (gx, gz) = (u as usize, v as usize);
                    let i = (py * w + px) as usize;
                    ids[i] = grid.regions[gz * MAP_GRID + gx];
                    let d = grid.density[(gz / 2) * DENSITY_GRID + gx / 2] as f32;
                    density[i] = (1.0 + d).ln() / ln_max;
                }
            }
        }
        let mut border = vec![false; n];
        for py in 0..h {
            for px in 0..w {
                let i = (py * w + px) as usize;
                let id = ids[i];
                let differs = |qx: i32, qy: i32| {
                    qx >= 0 && qy >= 0 && qx < w && qy < h && ids[(qy * w + qx) as usize] != id
                };
                border[i] = id != 0 && (differs(px + 1, py) || differs(px, py + 1) || differs(px - 1, py) || differs(px, py - 1));
            }
        }
        Some(Cache { w, h, ids, density, border })
    }

    pub fn shade(cache: &Cache, pixels: &mut [u32], selected: Option<u8>, cell: impl Fn(usize, Rgb) -> Option<Rgb>) {
        for (i, p) in pixels.iter_mut().enumerate() {
            let space = lerp(MAP_SPACE, MAP_STARS, (cache.density[i] as f64).powf(1.4));
            let rgb = if cache.border[i] {
                if Some(cache.ids[i]) == selected { MAP_SELECTED } else { MAP_BORDER }
            } else {
                cell(i, space).unwrap_or(space)
            };
            *p = dib(rgb);
        }
    }

    pub fn region_colour(space: Rgb, density: f32, colour: Rgb, opacity: f64) -> Rgb {
        lerp(space, scale(colour, 0.45 + 0.55 * density as f64), opacity)
    }

    pub fn paint(&self, shade: impl FnOnce(&Cache, &mut [u32]), text: impl FnOnce(HDC, RECT), over: impl FnOnce(&mut [u32], i32, i32)) {
        let client = self.client();
        let (w, h) = self.size();
        unsafe {
            let mut ps = PAINTSTRUCT::default();
            let hdc = BeginPaint(self.hwnd, &mut ps);
            let mem = CreateCompatibleDC(Some(hdc));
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
                let old = SelectObject(mem, HGDIOBJ(bmp.0));
                let pixels = std::slice::from_raw_parts_mut(bits as *mut u32, (w * h) as usize);
                match &self.cache {
                    Some(cache) => shade(cache, pixels),
                    None => pixels.fill(dib(MAP_SPACE)),
                }
                let _ = GdiFlush();
                self.draw_frame(mem, client);
                if self.grid.is_some() {
                    text(mem, client);
                } else {
                    draw_text(mem, self.font, self.map_rect(), "loading the galaxy\u{2026}", TABLE_TEXT, true);
                }
                let _ = GdiFlush();
                over(pixels, w, h);
                let _ = BitBlt(hdc, 0, 0, w, h, Some(mem), 0, 0, SRCCOPY);
                SelectObject(mem, old);
                let _ = DeleteObject(HGDIOBJ(bmp.0));
            }
            let _ = DeleteDC(mem);
            let _ = EndPaint(self.hwnd, &ps);
        }
    }

    fn draw_frame(&self, dc: HDC, client: RECT) {
        unsafe { SetBkMode(dc, TRANSPARENT) };
        let top = RECT { bottom: self.layout.top, ..client };
        fill(dc, top, TABLE_ROW);
        fill(dc, RECT { top: top.bottom - 1, ..top }, HEADER_LINE);
        fill(dc, RECT { left: client.right - self.layout.right, top: top.bottom, ..client }, TABLE_ROW);
    }

    pub fn panel(&self, client: RECT) -> RECT {
        RECT {
            left: client.right - self.layout.right + self.layout.pad,
            right: client.right - self.layout.pad,
            top: client.top,
            bottom: client.bottom - self.layout.pad,
        }
    }

    pub fn draw_caption(&self, dc: HDC, line: i32, lines: &[&str]) {
        let r = self.map_rect();
        let mut top = r.top + self.layout.pad;
        for text in lines {
            draw_text(dc, self.font, RECT { top, bottom: top + line, ..r }, text, MAP_LABEL, true);
            top += line;
        }
    }

    pub fn draw_region_labels<'a>(&self, dc: HDC, names: impl Iterator<Item = (usize, &'a str)>) {
        let r = self.map_rect();
        let mut placed: Vec<RECT> = Vec::new();
        for (id, name) in names {
            let Some(centre) = self.centres[id] else { continue };
            let (px, py) = self.to_px(r, centre.0, centre.1);
            let (px, py) = (px as i32, py as i32);
            let half = text_width(dc, self.small, name) / 2 + 2;
            let label = RECT { left: px - half, right: px + half, top: py - 8, bottom: py + 8 };
            let overlaps = |o: &RECT| label.left < o.right && o.left < label.right && label.top < o.bottom && o.top < label.bottom;
            if placed.iter().any(overlaps) {
                continue;
            }
            draw_text(dc, self.small, label, name, MAP_LABEL, true);
            placed.push(label);
        }
    }

    pub fn draw_legend(&self, dc: HDC, r: RECT, caption: &str, marks: [String; 3], fades: bool) {
        let bar_w = (r.right - r.left).max(1);
        let labels_top = r.bottom - LEGEND_LINE - 2;
        let bar = RECT { left: r.right - bar_w, right: r.right, top: labels_top - LEGEND_TICK - LEGEND_BAR, bottom: labels_top - LEGEND_TICK };
        let above = RECT { left: bar.left, right: bar.right, top: bar.top - LEGEND_LINE - 2, bottom: bar.top - 2 };
        draw_aligned(dc, self.font, above, caption, MAP_LABEL, DT_CENTER | DT_VCENTER);
        for i in 0..bar_w {
            let t = i as f64 / bar_w as f64;
            let c = if fades { lerp(MAP_SPACE, gradient(t), (t / MAP_FADE).min(1.0)) } else { gradient(t) };
            fill(dc, RECT { left: bar.left + i, right: bar.left + i + 1, ..bar }, c);
        }
        for ((t, align), value) in [(0.0, DT_LEFT), (0.5, DT_CENTER), (1.0, DT_RIGHT)].into_iter().zip(marks) {
            let x = bar.left + ((bar_w - 1) as f64 * t) as i32;
            fill(dc, RECT { left: x, right: x + 1, top: bar.bottom, bottom: bar.bottom + LEGEND_TICK }, MAP_LABEL);
            let row = RECT { top: bar.bottom + LEGEND_TICK, bottom: bar.bottom + LEGEND_MARK_LINE, ..bar };
            let label = match align {
                DT_LEFT => RECT { left: x, right: x + 80, ..row },
                DT_RIGHT => RECT { left: x - 80, right: x + 1, ..row },
                _ => RECT { left: x - 40, right: x + 40, ..row },
            };
            draw_aligned(dc, self.font, label, &value, MAP_LABEL, align);
        }
    }

    pub fn track_mouse(&mut self) {
        if self.tracking {
            return;
        }
        let mut track = TRACKMOUSEEVENT {
            cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
            dwFlags: TME_LEAVE,
            hwndTrack: self.hwnd,
            dwHoverTime: 0,
        };
        unsafe {
            let _ = TrackMouseEvent(&mut track);
        }
        self.tracking = true;
    }

    pub fn mouse_left(&mut self) {
        self.tracking = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn region_bounds_hold_every_cell_of_the_region_with_a_margin() {
        let mut regions = vec![0u8; MAP_GRID * MAP_GRID];
        regions[300 * MAP_GRID + 1000..300 * MAP_GRID + 1005].fill(7);
        regions[410 * MAP_GRID + 990..410 * MAP_GRID + 992].fill(7);
        regions[5 * MAP_GRID + 2040..5 * MAP_GRID + 2048].fill(8);
        assert_eq!(region_bounds(&regions, 7), Some((990 - MARGIN_CELLS, 300 - MARGIN_CELLS, 1004 + MARGIN_CELLS, 410 + MARGIN_CELLS)));
        assert_eq!(region_bounds(&regions, 8), Some((2040 - MARGIN_CELLS, 0, MAP_GRID - 1, 5 + MARGIN_CELLS)));
        assert_eq!(region_bounds(&regions, 9), None);
    }
}
