use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    DT_CENTER, DT_LEFT, DT_NOPREFIX, DT_VCENTER, DT_WORDBREAK, DrawTextW, HDC, HFONT, HGDIOBJ, SelectObject, SetTextColor,
};
use windows::Win32::UI::WindowsAndMessaging::{DefWindowProcW, WM_ERASEBKGND, WM_PAINT};
use windows::core::w;

use crate::alien::SITE_TYPES;
use crate::bands::{Air, Family, Look};
use crate::codex_map::Catalogue;
use crate::jump;
use crate::loadout::PARTS;
use crate::theme::{
    CLOCK_TEXT, DSS_DART, DSS_WORLD, EXO_DNA, FIRST_FOOTFALL, GENUS_RGB, GEO_CONE, GEO_VOLCANO, HEADER_LINE, HEADER_TEXT, JUMP_CARRIER,
    JUMP_CARRIER_SHUT, MAP_CONFIRMED, MAP_LABEL, MAP_SPACE, MINIMAP_SHIP, MINIMAP_SHIP_R, NEAREST_CARRIER, NEUTRON_ICON_CORE, POI_PIN, ROUTE_ARROW_H, ROUTE_ARROW_HALF, ROUTE_NEXT,
    ROUTE_TICK, ROUTE_TICK_H, ROUTE_TICK_SHORT, REFUEL_RGB, Role, STATION, TABLE_TEXT, TEXT_EDGE, TOUR_RGB, genus_rgb,
};

use crate::win::tabs::shared::canvas::draw_aligned;
use crate::win::tabs::shared::expected_table::{colorref, fill};
use crate::win::main_window;
use crate::win::tabs::shared::map::DOT;
use crate::win::tabs::shared::marks::{MARK, draw_mark};
use crate::win::tabs::shared::sheet::{Page, Sheet};
use crate::hud::{carrier_icon, dot, system_icon};
use crate::win::module_icon;
use crate::win::vector::{self, Icon};

const PAD: i32 = 12;
const CELL_W: i32 = 118;
const ICON: i32 = 36;
const LABEL_GAP: i32 = 4;
const LABEL_H: i32 = 44;
const TITLE_H: i32 = 30;
const SECTION_GAP: i32 = 8;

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
    AIRS.into_iter().map(|(air, label)| rocky(label, air, false)).chain([rocky("Neon, on a planet with rings", Air::Neon, true)])
        .chain([
            icon("Atmosphere of the planet you are mapping, in the same colours (argon)", |c, s| vector::air(c, s, Some(Air::Argon))),
            icon("No atmosphere", |c, s| vector::air(c, s, None)),
        ])
        .collect()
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
        icon("Stop on the route to refuel at", |c, s| vector::fuel(c, s, REFUEL_RGB)),
        icon("Tour", |c, s| vector::tour(c, s, TOUR_RGB)),
    ]
}

fn maps() -> Vec<Entry> {
    vec![
        painted("Your position, pulsing", |dc, at, _, dpi| dot(dc, at, MINIMAP_SHIP_R.1 * dpi / 96, MINIMAP_SHIP)),
        painted("Confirmed find", |dc, at, _, _| fill(dc, RECT { left: at.x - DOT, right: at.x + DOT + 1, top: at.y - DOT, bottom: at.y + DOT + 1 }, MAP_CONFIRMED)),
        icon("Deep-space station with large pads", |c, s| vector::station(c, s, STATION)),
        icon("Deep-space station, no large pads", |c, s| vector::outpost(c, s, STATION)),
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
        Section { title: "Ship tab", entries: PARTS.iter().map(|&(part, label, _)| icon(label, move |c, s| module_icon::module(part, c, s))).collect() },
        Section { title: "In this window", entries: vec![icon("Engineers who take a module to grade 5", |c, s| module_icon::engineer(c, s, TABLE_TEXT)), icon("Copy to the clipboard", |c, s| module_icon::copy(c, s * 0.7, MAP_LABEL)), icon("Copied", |c, s| module_icon::copied(c, s * 0.7))] },
        Section { title: "On the maps", entries: maps() },
        Section { title: "Geology tab", entries: groups(Catalogue::Geology) },
        Section { title: "Aliens tab", entries: marks(SITE_TYPES.into_iter().map(|t| (t.title(), t as usize))) },
        Section { title: "POI tab", entries: groups(Catalogue::Poi) },
        Section { title: "Bodies tab", entries: groups(Catalogue::Bodies) },
        Section { title: "Stars tab, missing from my codex", entries: groups(Catalogue::Stars) },
    ]
}

fn draw(sections: &[Section], w: i32, dpi: i32, title: HFONT, small: HFONT) -> Option<Page> {
    let px = |v: i32| v * dpi / 96;
    let columns = ((w - 2 * px(PAD)) / px(CELL_W)).max(1);
    let cell_w = (w - 2 * px(PAD)).max(px(CELL_W)) / columns;
    let cell_h = px(ICON + LABEL_GAP + LABEL_H);
    let rows = |s: &Section| (s.entries.len() as i32 + columns - 1) / columns;
    let h = 2 * px(PAD) + sections.iter().map(|s| px(TITLE_H + SECTION_GAP) + rows(s) * cell_h).sum::<i32>();
    let mut page = Page::blank(w, h, dpi, MAP_SPACE)?;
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
    pub sheet: Sheet,
    title: HFONT,
    small: HFONT,
}

impl LegendView {
    pub fn create(parent: HWND, instance: HINSTANCE) -> Result<LegendView, String> {
        let sheet = Sheet::create(parent, instance, w!("EdOverlayLegend"), Some(wndproc), MAP_SPACE)?;
        Ok(LegendView { sheet, title: HFONT::default(), small: HFONT::default() })
    }

    pub fn set_fonts(&mut self, title: HFONT, small: HFONT) {
        (self.title, self.small) = (title, small);
        self.sheet.redraw();
    }

    fn paint(&mut self) {
        let (title, small) = (self.title, self.small);
        self.sheet.paint(|w, dpi| draw(&sections(), w, dpi, title, small));
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let done = match msg {
        WM_PAINT => main_window::with_legend(LegendView::paint).is_some(),
        WM_ERASEBKGND => return LRESULT(1),
        _ => main_window::with_legend(|l| l.sheet.message(msg, wparam)).unwrap_or(false),
    };
    if done { LRESULT(0) } else { unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) } }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::discriminant;
    use crate::win::tabs::shared::sheet::testing::face;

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
                let mut page = Page::blank(48, 48, 96, MAP_SPACE).unwrap();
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
        let mut page = draw(&sections(), 1080 * dpi / 96, dpi, face(12, dpi), face(8, dpi)).unwrap();
        page.save(&out);
    }
}
