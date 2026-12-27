use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BeginPaint, BitBlt, CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DT_CENTER, DT_LEFT, DT_NOPREFIX,
    DT_VCENTER, DT_WORDBREAK, DeleteDC, DeleteObject, DrawTextW, EndPaint, GdiFlush, HBITMAP, HDC, HFONT, HGDIOBJ, InvalidateRect, PAINTSTRUCT, SRCCOPY,
    SelectObject, SetBkMode, SetTextColor, TRANSPARENT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::SetScrollInfo;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, GetClientRect, GetScrollInfo, IDC_ARROW, LoadCursorW, RegisterClassExW, SB_BOTTOM, SB_LINEDOWN, SB_LINEUP, SB_PAGEDOWN,
    SB_PAGEUP, SB_THUMBPOSITION, SB_THUMBTRACK, SB_TOP, SB_VERT, SCROLLINFO, SIF_ALL, SIF_TRACKPOS, WHEEL_DELTA, WINDOW_EX_STYLE, WM_ERASEBKGND,
    WM_MOUSEWHEEL, WM_PAINT, WM_SIZE, WM_VSCROLL, WNDCLASSEXW, WS_CHILD, WS_CLIPSIBLINGS, WS_VSCROLL,
};
use windows::core::{PCWSTR, w};

use crate::alien::SITE_TYPES;
use crate::bands::{Air, Family, Look};
use crate::codex_map::Catalogue;
use crate::jump;
use crate::theme::{
    CLOCK_TEXT, DSS_DART, DSS_WORLD, EXO_DNA, FIRST_FOOTFALL, GENUS_RGB, GEO_CONE, GEO_VOLCANO, HEADER_LINE, HEADER_TEXT, JUMP_CARRIER,
    JUMP_CARRIER_SHUT, MAP_CONFIRMED, MAP_LABEL, MAP_SPACE, MINIMAP_SHIP, MINIMAP_SHIP_R, NEAREST_CARRIER, NEUTRON_ICON_CORE, POI_PIN, ROUTE_ARROW_H, ROUTE_ARROW_HALF, ROUTE_NEXT,
    ROUTE_TICK, ROUTE_TICK_H, ROUTE_TICK_SHORT, Role, STATION, TEXT_EDGE, TOUR_RGB, genus_rgb,
};

use super::canvas::draw_aligned;
use super::expected_table::{colorref, fill};
use super::main_window;
use super::map::DOT;
use super::marks::{MARK, draw_mark};
use super::overlay::{carrier_icon, dot, system_icon};
use super::vector::{self, Icon};

const PAD: i32 = 12;
const CELL_W: i32 = 118;
const ICON: i32 = 36;
const LABEL_GAP: i32 = 4;
const LABEL_H: i32 = 44;
const TITLE_H: i32 = 30;
const SECTION_GAP: i32 = 8;
const LINE_SCROLL: i32 = 40;

type Draw = Box<dyn Fn([f64; 2], f64) -> Vec<Icon>>;
type Paint = Box<dyn Fn(HDC, POINT, i32, i32)>;

enum Art {
    Vector(Draw),
    Gdi(Paint),
}

struct Entry {
    label: String,
    art: Art,
}

struct Section {
    title: &'static str,
    entries: Vec<Entry>,
}

fn icon(label: &str, draw: impl Fn([f64; 2], f64) -> Vec<Icon> + 'static) -> Entry {
    Entry { label: label.to_string(), art: Art::Vector(Box::new(draw)) }
}

fn painted(label: &str, paint: impl Fn(HDC, POINT, i32, i32) + 'static) -> Entry {
    Entry { label: label.to_string(), art: Art::Gdi(Box::new(paint)) }
}

const FAMILIES: [(Family, &str, Option<Air>); 9] = [
    (Family::Rock, "Rocky body", None),
    (Family::HighMetal, "High metal content body", None),
    (Family::MetalRich, "Metal-rich body", None),
    (Family::Ice, "Icy body", None),
    (Family::RockyIce, "Rocky ice body", None),
    (Family::Gas, "Gas giant", None),
    (Family::EarthLike, "Earth-like world", Some(Air::EarthLike)),
    (Family::Water, "Water world", None),
    (Family::Ammonia, "Ammonia world", None),
];

const AIRS: [(Air, &str); 13] = [
    (Air::Ammonia, "Ammonia"),
    (Air::Argon, "Argon"),
    (Air::CarbonDioxide, "Carbon dioxide"),
    (Air::EarthLike, "Earth-like"),
    (Air::Helium, "Helium"),
    (Air::Metallic, "Metallic vapour"),
    (Air::Methane, "Methane"),
    (Air::Neon, "Neon"),
    (Air::Nitrogen, "Nitrogen"),
    (Air::Oxygen, "Oxygen"),
    (Air::Silicate, "Silicate vapour"),
    (Air::SulphurDioxide, "Sulphur dioxide"),
    (Air::Water, "Water"),
];

const STARS: [(&str, &str); 23] = [
    ("O", "O star"),
    ("B", "B star"),
    ("B_BlueWhiteSuperGiant", "B supergiant"),
    ("A", "A star"),
    ("A_BlueWhiteSuperGiant", "A supergiant"),
    ("F", "F star"),
    ("F_WhiteSuperGiant", "F supergiant"),
    ("G", "G star"),
    ("G_WhiteSuperGiant", "G supergiant"),
    ("K", "K star"),
    ("K_OrangeGiant", "K giant"),
    ("M", "M red dwarf"),
    ("M_RedGiant", "M red giant or supergiant"),
    ("L", "L brown dwarf"),
    ("T", "T brown dwarf"),
    ("Y", "Y brown dwarf"),
    ("TTS", "T Tauri star"),
    ("AeBe", "Herbig Ae/Be star"),
    ("C", "Carbon star"),
    ("W", "Wolf-Rayet star"),
    ("D", "White dwarf"),
    ("N", "Neutron star"),
    ("H", "Black hole"),
];

fn planets() -> Vec<Entry> {
    let mut out = Vec::new();
    for (family, name, air) in FAMILIES {
        for ringed in [false, true] {
            let label = if ringed { format!("{name} with rings") } else { name.to_string() };
            out.push(icon(&label, move |c, s| vector::planet(c, s / 2.0, family, Look { air, ringed })));
        }
    }
    out.push(icon("Green gas giant, found or predicted (~)", |c, s| vector::green_giant(c, s / 2.0)));
    out.push(icon("Signal source", |c, s| vector::planet(c, s / 2.0, Family::Signal, Look::default())));
    out.push(icon("Asteroid cluster", |c, s| vector::planet(c, s / 2.0, Family::Asteroid, Look::default())));
    out
}

fn atmospheres() -> Vec<Entry> {
    let rocky = |label: &str, air: Air, ringed: bool| icon(label, move |c, s| vector::planet(c, s / 2.0, Family::Rock, Look { air: Some(air), ringed }));
    AIRS.into_iter().map(|(air, label)| rocky(label, air, false)).chain([rocky("Neon, on a planet with rings", Air::Neon, true)]).collect()
}

fn stars() -> Vec<Entry> {
    let mut out: Vec<Entry> = STARS
        .into_iter()
        .map(|(class, label)| icon(label, move |c, s| vector::star(jump::star_shape(Some(class), ""), c, s, jump::target_rgb(Some(class), ""))))
        .collect();
    out.push(icon("Star of unknown type", |c, s| vector::star(jump::star_shape(None, ""), c, s, jump::target_rgb(None, ""))));
    for (class, label) in [("K", "Any star with rings"), ("Y", "Brown dwarf with rings")] {
        out.push(icon(label, move |c, s| vector::ringed_star(jump::star_shape(Some(class), ""), c, s, jump::target_rgb(Some(class), ""))));
    }
    out
}

fn system() -> Vec<Entry> {
    vec![
        painted("Bodies in the system", |dc, at, size, _| system_icon(dc, at, size, CLOCK_TEXT)),
        painted("System where you are first on a body", |dc, at, size, _| system_icon(dc, at, size, Role::Fg.rgb())),
        painted("System with every body already found", |dc, at, size, _| system_icon(dc, at, size, Role::Dim.rgb())),
        icon("Biology, genus not known yet", |c, s| vec![vector::dna(c, s, EXO_DNA)]),
        icon("Geological signals", |c, s| vector::volcano(c, s, GEO_CONE, GEO_VOLCANO)),
        icon("What a surface scan (DSS) pays", |c, s| vector::probe(c, s, DSS_WORLD, DSS_DART)),
        icon("First footfall still open", |c, s| vector::flag(c, s, CLOCK_TEXT, FIRST_FOOTFALL)),
        icon("Point of interest", |c, s| vector::poi(c, s, POI_PIN, TEXT_EDGE)),
        icon("Station", |c, s| vector::station(c, s, STATION)),
        painted("Fleet carrier", |dc, at, size, _| carrier_icon(dc, at.x, at.y, size, JUMP_CARRIER)),
        painted("Fleet carriers, none open to all", |dc, at, size, _| carrier_icon(dc, at.x, at.y, size, JUMP_CARRIER_SHUT)),
    ]
}

fn travel() -> Vec<Entry> {
    let px = |v: i32, s: f64| v as f64 * s / 24.0;
    vec![
        icon("Next jump", move |c, s| vec![vector::arrow_right([c[0] + px(ROUTE_ARROW_H, s) / 2.0, c[1]], px(ROUTE_ARROW_H, s), px(ROUTE_ARROW_HALF, s), ROUTE_NEXT)]),
        icon("Stop on the route with a star you can scoop", move |c, s| {
            vec![vector::tick(c, px(ROUTE_TICK, s), px(ROUTE_TICK_H, s), jump::target_rgb(Some("K"), ""))]
        }),
        icon("Stop on the route with a star you cannot scoop", move |c, s| {
            vec![vector::tick(c, px(ROUTE_TICK_SHORT, s), px(ROUTE_TICK_H, s), jump::target_rgb(Some("L"), ""))]
        }),
        icon("Neutron boost: jump range or plotted route", |c, s| vector::neutron(c, s, NEUTRON_ICON_CORE, Role::Neutron.rgb())),
        icon("Tour", |c, s| vector::tour(c, s, TOUR_RGB)),
    ]
}

fn maps() -> Vec<Entry> {
    vec![
        painted("Your position, pulsing", |dc, at, _, dpi| dot(dc, at, MINIMAP_SHIP_R.1 * dpi / 96, MINIMAP_SHIP)),
        painted("Confirmed find", |dc, at, _, _| fill(dc, RECT { left: at.x - DOT, right: at.x + DOT + 1, top: at.y - DOT, bottom: at.y + DOT + 1 }, MAP_CONFIRMED)),
        painted("Parked fleet carrier", |dc, at, size, _| carrier_icon(dc, at.x, at.y, size / 2, JUMP_CARRIER)),
        painted("Nearest carriers in the Nearest table", |dc, at, size, _| carrier_icon(dc, at.x, at.y, size / 2, NEAREST_CARRIER)),
        icon("Search for a sector", |c, s| vector::magnifier(c, s * 0.7, MAP_LABEL)),
    ]
}

fn marks(groups: impl Iterator<Item = (&'static str, usize)>) -> Vec<Entry> {
    groups.map(|(label, mark)| painted(label, move |dc, at, _, dpi| draw_mark(dc, mark, at.x, at.y, MARK * dpi / 96))).collect()
}

fn sections() -> Vec<Section> {
    let groups = |c: Catalogue| marks(c.groups().iter().copied());
    vec![
        Section { title: "Planets and other bodies", entries: planets() },
        Section {
            title: "Atmospheres: the colour of a planet's halo (no halo, no atmosphere)",
            entries: atmospheres(),
        },
        Section { title: "Stars", entries: stars() },
        Section { title: "In a system", entries: system() },
        Section { title: "Exobiology", entries: GENUS_RGB.iter().map(|&(g, _)| icon(g, move |c, s| vec![vector::genus(g, c, s, genus_rgb(g))])).chain([icon("Plant probably never reported here", |c, s| std::iter::once(vector::genus("Stratum", c, s, genus_rgb("Stratum"))).chain(vector::rare(c, s)).collect()), icon("Way to walk until clear of your samples", |c, s| vec![vector::way(c, s, std::f64::consts::FRAC_PI_4, Role::Warn.rgb())])]).collect() },
        Section { title: "Travel", entries: travel() },
        Section { title: "On the maps", entries: maps() },
        Section { title: "Aliens tab", entries: marks(SITE_TYPES.into_iter().map(|t| (t.title(), t as usize))) },
        Section { title: "POI tab", entries: groups(Catalogue::Poi) },
        Section { title: "Geology tab", entries: groups(Catalogue::Geology) },
        Section { title: "Bodies tab", entries: groups(Catalogue::Bodies) },
        Section { title: "Stars tab, missing from my codex", entries: groups(Catalogue::Stars) },
    ]
}

struct Page {
    dc: HDC,
    bmp: HBITMAP,
    old: HGDIOBJ,
    w: i32,
    h: i32,
    dpi: i32,
    bits: *mut u32,
}

impl Page {
    fn draw(sections: &[Section], w: i32, dpi: i32, title: HFONT, small: HFONT) -> Option<Page> {
        let px = |v: i32| v * dpi / 96;
        let columns = ((w - 2 * px(PAD)) / px(CELL_W)).max(1);
        let cell_w = (w - 2 * px(PAD)).max(px(CELL_W)) / columns;
        let cell_h = px(ICON + LABEL_GAP + LABEL_H);
        let rows = |s: &Section| (s.entries.len() as i32 + columns - 1) / columns;
        let h = 2 * px(PAD) + sections.iter().map(|s| px(TITLE_H + SECTION_GAP) + rows(s) * cell_h).sum::<i32>();
        let mut page = Page::blank(w, h, dpi)?;
        let cell = |i: usize, top: i32| (px(PAD) + (i as i32 % columns) * cell_w, top + px(TITLE_H) + (i as i32 / columns) * cell_h);
        let mut tops = Vec::new();
        let mut top = px(PAD);
        for s in sections {
            tops.push(top);
            let head = RECT { left: px(PAD), right: w - px(PAD), top, bottom: top + px(TITLE_H) - px(8) };
            draw_aligned(page.dc, title, head, s.title, HEADER_TEXT, DT_LEFT | DT_VCENTER);
            fill(page.dc, RECT { top: head.bottom, bottom: head.bottom + 1, ..head }, HEADER_LINE);
            for (i, e) in s.entries.iter().enumerate() {
                let (x, y) = cell(i, top);
                if let Art::Gdi(paint) = &e.art {
                    paint(page.dc, POINT { x: x + cell_w / 2, y: y + px(ICON) / 2 }, px(ICON), dpi);
                }
                let label_top = y + px(ICON + LABEL_GAP);
                wrapped(page.dc, small, RECT { left: x + px(3), right: x + cell_w - px(3), top: label_top, bottom: label_top + px(LABEL_H) }, &e.label);
            }
            top += px(TITLE_H + SECTION_GAP) + rows(s) * cell_h;
        }
        let pixels = page.pixels();
        for (s, top) in sections.iter().zip(tops) {
            for (i, e) in s.entries.iter().enumerate() {
                let (x, y) = cell(i, top);
                if let Art::Vector(draw) = &e.art {
                    let centre = [(x + cell_w / 2) as f64 + 0.5, (y + px(ICON) / 2) as f64 + 0.5];
                    draw(centre, px(ICON) as f64).iter().for_each(|icon| icon.paint_at(pixels, w, h, 255, 0));
                }
            }
        }
        Some(page)
    }

    fn blank(w: i32, h: i32, dpi: i32) -> Option<Page> {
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
        unsafe {
            let bmp = CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut bits, None, 0).ok()?;
            let dc = CreateCompatibleDC(None);
            let old = SelectObject(dc, HGDIOBJ(bmp.0));
            fill(dc, RECT { left: 0, top: 0, right: w, bottom: h }, MAP_SPACE);
            SetBkMode(dc, TRANSPARENT);
            Some(Page { dc, bmp, old, w, h, dpi, bits: bits as *mut u32 })
        }
    }

    fn pixels(&mut self) -> &mut [u32] {
        unsafe {
            let _ = GdiFlush();
            std::slice::from_raw_parts_mut(self.bits, (self.w * self.h) as usize)
        }
    }
}

impl Drop for Page {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            let _ = DeleteObject(HGDIOBJ(self.bmp.0));
            let _ = DeleteDC(self.dc);
        }
    }
}

fn wrapped(dc: HDC, font: HFONT, r: RECT, s: &str) {
    let mut t: Vec<u16> = s.encode_utf16().collect();
    let mut r = r;
    unsafe {
        let old = SelectObject(dc, HGDIOBJ(font.0));
        SetTextColor(dc, colorref(MAP_LABEL));
        DrawTextW(dc, &mut t, &mut r, DT_WORDBREAK | DT_CENTER | DT_NOPREFIX);
        SelectObject(dc, old);
    }
}

pub struct LegendView {
    pub hwnd: HWND,
    title: HFONT,
    small: HFONT,
    page: Option<Page>,
    scroll: i32,
    wheel: i32,
}

impl LegendView {
    pub fn create(parent: HWND, instance: HINSTANCE) -> Result<LegendView, String> {
        unsafe {
            let class = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(wndproc),
                hInstance: GetModuleHandleW(None).map_err(|e| e.to_string())?.into(),
                hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
                lpszClassName: w!("EdOverlayLegend"),
                ..Default::default()
            };
            RegisterClassExW(&class);
            let style = WS_CHILD | WS_CLIPSIBLINGS | WS_VSCROLL;
            let hwnd = CreateWindowExW(WINDOW_EX_STYLE::default(), w!("EdOverlayLegend"), PCWSTR::null(), style, 0, 0, 0, 0, Some(parent), None, Some(instance), None)
                .map_err(|e| e.to_string())?;
            Ok(LegendView { hwnd, title: HFONT::default(), small: HFONT::default(), page: None, scroll: 0, wheel: 0 })
        }
    }

    pub fn set_fonts(&mut self, title: HFONT, small: HFONT) {
        (self.title, self.small, self.page) = (title, small, None);
        self.invalidate();
    }

    fn invalidate(&self) {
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

    fn paint(&mut self) {
        let c = self.client();
        let dpi = unsafe { GetDpiForWindow(self.hwnd) }.max(96) as i32;
        if self.page.as_ref().is_none_or(|p| p.w != c.right || p.dpi != dpi) && c.right > 0 {
            self.page = Page::draw(&sections(), c.right, dpi, self.title, self.small);
        }
        self.scroll_to(self.scroll);
        let mut ps = PAINTSTRUCT::default();
        unsafe {
            let hdc = BeginPaint(self.hwnd, &mut ps);
            let shown = self.page.as_ref().map_or(0, |p| (p.h - self.scroll).min(c.bottom));
            if let Some(p) = &self.page {
                let _ = BitBlt(hdc, 0, 0, p.w, shown, Some(p.dc), 0, self.scroll, SRCCOPY);
            }
            fill(hdc, RECT { top: shown, ..c }, MAP_SPACE);
            let _ = EndPaint(self.hwnd, &ps);
        }
    }

    fn scroll_to(&mut self, to: i32) {
        let c = self.client();
        let height = self.page.as_ref().map_or(0, |p| p.h);
        let to = to.clamp(0, (height - c.bottom).max(0));
        if to != self.scroll {
            self.scroll = to;
            self.invalidate();
        }
        let info = SCROLLINFO { cbSize: std::mem::size_of::<SCROLLINFO>() as u32, fMask: SIF_ALL, nMin: 0, nMax: (height - 1).max(0), nPage: c.bottom.max(0) as u32, nPos: to, nTrackPos: 0 };
        unsafe {
            SetScrollInfo(self.hwnd, SB_VERT, &info, true);
        }
    }

    fn bar(&mut self, code: i32) {
        let page = self.client().bottom;
        let mut info = SCROLLINFO { cbSize: std::mem::size_of::<SCROLLINFO>() as u32, fMask: SIF_TRACKPOS, ..Default::default() };
        let to = match windows::Win32::UI::WindowsAndMessaging::SCROLLBAR_COMMAND(code) {
            SB_LINEUP => self.scroll - LINE_SCROLL,
            SB_LINEDOWN => self.scroll + LINE_SCROLL,
            SB_PAGEUP => self.scroll - page,
            SB_PAGEDOWN => self.scroll + page,
            SB_TOP => 0,
            SB_BOTTOM => i32::MAX,
            SB_THUMBTRACK | SB_THUMBPOSITION if unsafe { GetScrollInfo(self.hwnd, SB_VERT, &mut info) }.is_ok() => info.nTrackPos,
            _ => return,
        };
        self.scroll_to(to);
    }

    fn turn(&mut self, delta: i32) {
        self.wheel += delta * LINE_SCROLL * 3;
        let step = self.wheel / WHEEL_DELTA as i32;
        self.wheel -= step * WHEEL_DELTA as i32;
        self.scroll_to(self.scroll - step);
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let high = ((wparam.0 >> 16) & 0xffff) as u16 as i16 as i32;
    let done = match msg {
        WM_PAINT => main_window::with_legend(LegendView::paint),
        WM_ERASEBKGND => return LRESULT(1),
        WM_SIZE => main_window::with_legend(|l| l.invalidate()),
        WM_VSCROLL => main_window::with_legend(|l| l.bar((wparam.0 & 0xffff) as i32)),
        WM_MOUSEWHEEL => main_window::with_legend(|l| l.turn(high)),
        _ => None,
    };
    match done {
        Some(()) => LRESULT(0),
        None => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::discriminant;
    use windows::Win32::Graphics::Gdi::{
        CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, CreateFontW, DEFAULT_CHARSET, FW_NORMAL, OUT_DEFAULT_PRECIS,
    };

    fn face(pt: i32, dpi: i32) -> HFONT {
        unsafe { CreateFontW(-(pt * dpi / 72), 0, 0, 0, FW_NORMAL.0 as i32, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, 0, w!("Segoe UI")) }
    }

    #[test]
    fn every_star_shape_has_an_entry() {
        let shapes: Vec<_> = STARS.iter().map(|(class, _)| discriminant(&jump::star_shape(Some(class), ""))).collect();
        for class in ["O", "K", "M_RedGiant", "T", "TTS", "WC", "CN", "MS", "DA", "N", "SupermassiveBlackHole"] {
            assert!(shapes.contains(&discriminant(&jump::star_shape(Some(class), ""))), "{class}");
        }
    }

    #[test]
    fn every_entry_draws_something_and_no_two_in_a_section_look_alike() {
        for section in sections() {
            let mut seen: Vec<(String, Vec<u32>)> = Vec::new();
            for e in &section.entries {
                let mut page = Page::blank(48, 48, 96).unwrap();
                match &e.art {
                    Art::Gdi(paint) => paint(page.dc, POINT { x: 24, y: 24 }, ICON, 96),
                    Art::Vector(draw) => draw([24.5, 24.5], ICON as f64).iter().for_each(|i| i.paint_at(page.pixels(), 48, 48, 255, 0)),
                }
                let pixels: Vec<u32> = page.pixels().iter().map(|p| p & 0xff_ffff).collect();
                assert!(pixels.iter().any(|p| *p != pixels[0]), "{} draws nothing", e.label);
                if let Some((twin, _)) = seen.iter().find(|(_, other)| *other == pixels) {
                    panic!("{} looks like {twin}", e.label);
                }
                seen.push((e.label.clone(), pixels));
            }
        }
    }

    #[test]
    #[ignore]
    fn legend_sheet() {
        let out = std::env::var("LEGEND_SHEET").expect("LEGEND_SHEET=<png path>");
        let dpi: i32 = std::env::var("LEGEND_DPI").ok().and_then(|z| z.parse().ok()).unwrap_or(96);
        let mut page = Page::draw(&sections(), 1080 * dpi / 96, dpi, face(12, dpi), face(8, dpi)).unwrap();
        let rgb: Vec<u8> = page.pixels().iter().flat_map(|p| [(p >> 16) as u8, (p >> 8) as u8, *p as u8]).collect();
        let mut enc = png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(out).unwrap()), page.w as u32, page.h as u32);
        enc.set_color(png::ColorType::Rgb);
        enc.set_depth(png::BitDepth::Eight);
        enc.write_header().unwrap().write_image_data(&rgb).unwrap();
    }
}
