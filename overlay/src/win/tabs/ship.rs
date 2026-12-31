use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{DT_END_ELLIPSIS, DT_LEFT, DT_NOPREFIX, DT_RIGHT, DT_SINGLELINE, DT_VCENTER, HFONT, InvalidateRect};
use windows::Win32::UI::Controls::DRAWITEMSTRUCT;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{
    DefWindowProcW, KillTimer, SW_SHOWNORMAL, SetTimer, WM_ERASEBKGND, WM_LBUTTONDOWN, WM_PAINT, WM_SETCURSOR,
    WM_SETFONT,
};
use windows::core::{PCWSTR, w};

use crate::engineers::{self, Workshop};
use crate::loadout::{Fitted, Loadout};
use crate::say;
use crate::table::light_years;
use crate::theme::{HEADER_LINE, HEADER_TEXT, MAP_LABEL, Role, TABLE_ROW, TABLE_ROW_ALT, TABLE_TEXT};
use crate::win::clipboard;
use crate::win::main_window::{self, CHECK_HEIGHT, COPIED_TIMER, place, send, wide};
use crate::win::module_icon;
use crate::win::tabs::shared::canvas::{draw_aligned, point, text_size, text_width};
use crate::win::tabs::shared::copy_icon::{self, COPIED_MS};
use crate::win::tabs::shared::expected_table::fill;
use crate::win::tabs::shared::page::{PageLayout, button, draw_band_button, is, raise};
use crate::win::tabs::shared::sheet::{Page, Sheet};

const OPEN: &str = "Open in EDSY";
const COPY: &str = "Copy EDSY link";
const BUTTON_W: i32 = 130;
const LINK_PAGE: &str = "explorers-companion-ship.html";

const PAD: i32 = 8;
const COLUMN_W: i32 = 330;
const COLUMN_GAP: i32 = 24;
const ICON: i32 = 32;
const ROW_H: i32 = 42;
const SIZE_W: i32 = 34;
const GROUP_GAP: i32 = 14;
const FACT_GAP: i32 = 28;
const LINE_GAP: i32 = 4;
const GEAR: i32 = 20;
const GEAR_W: i32 = 32;
const SHOP_H: i32 = 38;
const DIST_W: i32 = 76;
const OFF_ALPHA: f64 = 0.4;
const LINE: windows::Win32::Graphics::Gdi::DRAW_TEXT_FORMAT =
    windows::Win32::Graphics::Gdi::DRAW_TEXT_FORMAT(DT_LEFT.0 | DT_VCENTER.0 | DT_SINGLELINE.0 | DT_NOPREFIX.0 | DT_END_ELLIPSIS.0);

#[derive(Clone, Copy, Default)]
struct Fonts {
    ui: HFONT,
    small: HFONT,
    big: HFONT,
}

#[derive(Clone, Debug, PartialEq)]
enum Press {
    Fold(String),
    Link,
    Copy { slot: String, system: &'static str },
}

#[derive(Clone, Debug, Default)]
struct View {
    unfolded: Vec<String>,
    copied: Option<Press>,
    pos: Option<[f64; 3]>,
}

impl View {
    fn shops(&self, m: &Fitted) -> Vec<Workshop> {
        if self.unfolded.contains(&m.slot) { m.graded.map(|g| engineers::workshops(g, self.pos)).unwrap_or_default() } else { Vec::new() }
    }
}

fn split(heights: &[i32], columns: usize) -> Vec<usize> {
    let fits = |limit: i32| {
        let mut starts = vec![0];
        let mut used = 0;
        for (i, &h) in heights.iter().enumerate() {
            if used > 0 && used + h > limit {
                starts.push(i);
                used = 0;
            }
            used += h;
        }
        starts
    };
    let mut limit = heights.iter().copied().max().unwrap_or(0);
    while fits(limit).len() > columns.max(1) {
        limit += 1;
    }
    fits(limit)
}

fn draw(loadout: &Loadout, view: &View, w: i32, dpi: i32, fonts: Fonts) -> Option<(Page, Vec<(RECT, Press)>)> {
    let px = |v: i32| v * dpi / 96;
    let scratch = Page::blank(1, 1, dpi, TABLE_ROW)?;
    let [ui, small, big] = [fonts.ui, fonts.small, fonts.big].map(|f| text_size(scratch.dc, f, "Hg").cy);
    let inner = w - 2 * px(PAD);
    let columns = ((inner + px(COLUMN_GAP)) / px(COLUMN_W + COLUMN_GAP)).clamp(1, 3) as usize;
    let heading = small + px(LINE_GAP) * 2;
    let folded: Vec<i32> = loadout.groups.iter().map(|(_, rows)| heading + rows.len() as i32 * px(ROW_H) + px(GROUP_GAP)).collect();
    let starts = split(&folded, columns);
    let menus = |rows: &[Fitted]| rows.iter().map(|m| view.shops(m).len() as i32 * px(SHOP_H)).sum::<i32>();
    let heights: Vec<i32> = loadout.groups.iter().zip(&folded).map(|((_, rows), h)| h + menus(rows)).collect();
    let column_w = (inner - (starts.len() as i32 - 1) * px(COLUMN_GAP)) / starts.len() as i32;

    let fact_w = |label: &str, value: &str| text_width(scratch.dc, fonts.small, label).max(text_width(scratch.dc, fonts.ui, value));
    let fact_h = small + ui + px(LINE_GAP) * 2;
    let mut facts = Vec::new();
    let (mut x, mut y) = (px(PAD), px(PAD) + big + px(LINE_GAP) * 2);
    for (label, value) in &loadout.facts {
        let width = fact_w(label, value);
        if x > px(PAD) && x + width > w - px(PAD) {
            (x, y) = (px(PAD), y + fact_h);
        }
        facts.push((RECT { left: x, right: x + width + 1, top: y, bottom: y + small + ui }, label, value));
        x += width + px(FACT_GAP);
    }
    let top = y + if facts.is_empty() { 0 } else { fact_h } + px(GROUP_GAP) / 2;
    let column_h = |c: usize| heights[starts[c]..starts.get(c + 1).copied().unwrap_or(heights.len())].iter().sum::<i32>();
    let h = top + (0..starts.len()).map(column_h).max().unwrap_or(0) + px(PAD);

    let mut page = Page::blank(w, h, dpi, TABLE_ROW)?;
    let dc = page.dc;
    let title = RECT { left: px(PAD), right: w - px(PAD), top: px(PAD), bottom: px(PAD) + big };
    draw_aligned(dc, fonts.big, title, &loadout.ship, HEADER_TEXT, LINE);
    let name_left = title.left + text_width(dc, fonts.big, &loadout.ship) + px(FACT_GAP) / 2;
    draw_aligned(dc, fonts.big, RECT { left: name_left, ..title }, &loadout.name, MAP_LABEL, LINE);
    for (r, label, value) in facts {
        draw_aligned(dc, fonts.small, RECT { bottom: r.top + small, ..r }, label, TABLE_TEXT, LINE);
        draw_aligned(dc, fonts.ui, RECT { top: r.top + small, ..r }, value, MAP_LABEL, LINE);
    }

    let mut icons = Vec::new();
    let mut presses = Vec::new();
    for (c, &start) in starts.iter().enumerate() {
        let left = px(PAD) + c as i32 * (column_w + px(COLUMN_GAP));
        let right = left + column_w;
        let mut y = top;
        for (name, rows) in &loadout.groups[start..starts.get(c + 1).copied().unwrap_or(loadout.groups.len())] {
            draw_aligned(dc, fonts.small, RECT { left, right, top: y, bottom: y + small }, &name.to_uppercase(), HEADER_TEXT, LINE);
            y += heading;
            fill(dc, RECT { left, right, top: y - px(LINE_GAP), bottom: y - px(LINE_GAP) + 1 }, HEADER_LINE);
            for m in rows {
                let at = |x: i32, y: i32| [x as f64 + 0.5, y as f64 + 0.5];
                for mut icon in module_icon::module(m.part, at(left + px(ICON) / 2, y + px(ROW_H) / 2), px(ICON) as f64) {
                    icon.alpha *= if m.on { 1.0 } else { OFF_ALPHA };
                    icons.push(icon);
                }
                if m.graded.is_some() {
                    let gear = RECT { left: right - px(GEAR_W), right, top: y, bottom: y + px(ROW_H) };
                    let rgb = if view.unfolded.contains(&m.slot) { MAP_LABEL } else { TABLE_TEXT };
                    icons.extend(module_icon::engineer(at(right - px(GEAR) / 2, y + px(ROW_H) / 2), px(GEAR) as f64, rgb));
                    presses.push((gear, Press::Fold(m.slot.clone())));
                }
                draw_row(&page, m, RECT { left: left + px(ICON + PAD), right: right - px(GEAR_W), top: y, bottom: y + px(ROW_H) }, px(SIZE_W), fonts, (ui, small));
                y += px(ROW_H);
                for shop in view.shops(m) {
                    let r = RECT { left: left + px(ICON + PAD + SIZE_W), right, top: y, bottom: y + px(SHOP_H) - 1 };
                    fill(dc, r, TABLE_ROW_ALT);
                    draw_shop(&page, &shop, RECT { left: r.left + px(PAD), right: right - px(GEAR_W), ..r }, px(DIST_W), fonts, (ui, small));
                    let press = Press::Copy { slot: m.slot.clone(), system: shop.system };
                    let centre = at(right - px(GEAR) / 2, (r.top + r.bottom) / 2);
                    icons.extend(copy_icon::icons(centre, dpi, view.copied.as_ref() == Some(&press)));
                    presses.push((RECT { left: right - px(GEAR_W), ..r }, press));
                    y += px(SHOP_H);
                }
            }
            y += px(GROUP_GAP);
        }
    }
    let pixels = page.pixels();
    icons.iter().for_each(|icon| icon.paint_at(pixels, w, h, 255, 0));
    Some((page, presses))
}

fn draw_shop(page: &Page, shop: &Workshop, r: RECT, dist_w: i32, fonts: Fonts, (ui, small): (i32, i32)) {
    let top = r.top + (r.bottom - r.top - ui - small) / 2;
    let text = RECT { right: r.right - dist_w, ..r };
    draw_aligned(page.dc, fonts.ui, RECT { top, bottom: top + ui, ..text }, shop.engineer, MAP_LABEL, LINE);
    let under = format!("{}  \u{00B7}  {}", shop.system, shop.station);
    draw_aligned(page.dc, fonts.small, RECT { top: top + ui, bottom: top + ui + small, ..text }, &under, TABLE_TEXT, LINE);
    let dist = shop.dist_ly.map(|d| format!("{} Ly", light_years(d))).unwrap_or_default();
    draw_aligned(page.dc, fonts.ui, RECT { left: r.right - dist_w, ..r }, &dist, HEADER_TEXT, DT_RIGHT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
}

fn draw_row(page: &Page, m: &Fitted, r: RECT, size_w: i32, fonts: Fonts, (ui, small): (i32, i32)) {
    let under: Vec<&str> = [if m.on { "" } else { "Switched off" }, &m.engineering].into_iter().filter(|s| !s.is_empty()).collect();
    let under = under.join("  \u{00B7}  ");
    let block = ui + if under.is_empty() { 0 } else { small };
    let top = r.top + (r.bottom - r.top - block) / 2;
    let line = RECT { top, bottom: top + ui, ..r };
    let (size, name) = if m.on { (HEADER_TEXT, MAP_LABEL) } else { (Role::Dim.rgb(), Role::Dim.rgb()) };
    draw_aligned(page.dc, fonts.ui, RECT { right: r.left + size_w, ..line }, &m.size, size, LINE);
    let left = r.left + size_w;
    draw_aligned(page.dc, fonts.ui, RECT { left, ..line }, &m.name, name, LINE);
    draw_aligned(page.dc, fonts.small, RECT { left, right: r.right, top: line.bottom, bottom: line.bottom + small }, &under, TABLE_TEXT, LINE);
}

fn redirect(link: &str) -> String {
    format!("<!DOCTYPE html><html><head><meta charset=\"utf-8\"><title>EDSY</title><meta http-equiv=\"refresh\" content=\"0;url={link}\"></head><body><a href=\"{link}\">Open this ship in EDSY</a></body></html>")
}

fn open(link: &str) -> Result<(), String> {
    let path = std::env::temp_dir().join(LINK_PAGE);
    std::fs::write(&path, redirect(link)).map_err(|e| e.to_string())?;
    let file = wide(&path.to_string_lossy());
    let code = unsafe { ShellExecuteW(None, w!("open"), PCWSTR(file.as_ptr()), PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL) }.0 as isize;
    if code > 32 { Ok(()) } else { Err(format!("Windows could not open the browser (code {code})")) }
}

pub struct ShipTab {
    parent: HWND,
    sheet: Sheet,
    open: HWND,
    copy: HWND,
    fonts: Fonts,
    loadout: Loadout,
    view: View,
    presses: Vec<(RECT, Press)>,
}

impl ShipTab {
    pub fn create(parent: HWND, instance: HINSTANCE) -> Result<ShipTab, String> {
        let sheet = Sheet::create(parent, instance, w!("EdOverlayShip"), Some(wndproc), TABLE_ROW)?;
        let (open, copy) = (button(parent, instance, OPEN)?, button(parent, instance, COPY)?);
        [open, copy].into_iter().for_each(raise);
        let loadout = Loadout { ship: "No ship in the journal yet".to_string(), name: String::new(), facts: Vec::new(), groups: Vec::new(), link: String::new() };
        Ok(ShipTab { parent, sheet, open, copy, fonts: Fonts::default(), loadout, view: View::default(), presses: Vec::new() })
    }

    pub fn controls(&self) -> Vec<HWND> {
        vec![self.open, self.copy, self.sheet.hwnd]
    }

    pub fn set_fonts(&mut self, ui: HFONT, small: HFONT, big: HFONT) {
        self.fonts = Fonts { ui, small, big };
        for control in [self.open, self.copy] {
            send(control, WM_SETFONT, ui.0 as usize, 1);
        }
        self.sheet.redraw();
    }

    pub fn layout(&mut self, l: &PageLayout) {
        let (left, top, h) = (l.page.left + l.gap, l.page.top + l.px(4), l.px(CHECK_HEIGHT + 4));
        place(self.open, left, top, l.px(BUTTON_W), h);
        place(self.copy, left + l.px(BUTTON_W), top, l.px(copy_icon::WIDTH), h);
        let top = l.page.top + l.band;
        place(self.sheet.hwnd, l.page.left, top, l.page.right - l.page.left, l.page.bottom - top);
    }

    pub fn show(&mut self, loadout: Loadout) {
        if loadout != self.loadout {
            if (&loadout.ship, &loadout.name) != (&self.loadout.ship, &self.loadout.name) {
                self.view.unfolded.clear();
            }
            self.loadout = loadout;
            self.sheet.redraw();
        }
    }

    pub fn show_position(&mut self, pos: [f64; 3]) {
        if self.view.pos != Some(pos) {
            self.view.pos = Some(pos);
            if !self.view.unfolded.is_empty() {
                self.sheet.redraw();
            }
        }
    }

    fn paint(&mut self) {
        let (loadout, view, presses, fonts) = (&self.loadout, &self.view, &mut self.presses, self.fonts);
        self.sheet.paint(|w, dpi| {
            let (page, hits) = draw(loadout, view, w, dpi, fonts)?;
            *presses = hits;
            Some(page)
        });
    }

    fn press_at(&self, x: i32, y: i32) -> Option<&Press> {
        let (x, y) = self.sheet.on_page(x, y);
        self.presses.iter().find(|(r, _)| x >= r.left && x < r.right && y >= r.top && y < r.bottom).map(|(_, p)| p)
    }

    fn pressed(&mut self, x: i32, y: i32) {
        let Some(press) = self.press_at(x, y).cloned() else { return };
        match &press {
            Press::Fold(slot) => match self.view.unfolded.iter().position(|s| s == slot) {
                Some(i) => {
                    self.view.unfolded.remove(i);
                }
                None => self.view.unfolded.push(slot.clone()),
            },
            Press::Link => return,
            Press::Copy { system, .. } => {
                if !clipboard::copy(system) {
                    return;
                }
                say!("copied {system} to the clipboard");
                self.mark_copied(press);
            }
        }
        self.sheet.redraw();
    }

    fn mark_copied(&mut self, press: Press) {
        self.view.copied = Some(press);
        unsafe {
            let _ = InvalidateRect(Some(self.copy), None, false);
            SetTimer(Some(self.parent), COPIED_TIMER, COPIED_MS, None);
        }
    }

    pub fn draw_item(&self, item: &DRAWITEMSTRUCT, font: HFONT) -> bool {
        if item.hwndItem == self.open {
            draw_band_button(item, font, false);
        } else if item.hwndItem == self.copy {
            let dpi = unsafe { GetDpiForWindow(self.copy) }.max(96) as i32;
            copy_icon::draw(item.hDC, item.rcItem, dpi, self.view.copied == Some(Press::Link), TABLE_ROW);
        } else {
            return false;
        }
        true
    }

    pub fn clicked(&mut self, from: isize) {
        if ![self.open, self.copy].iter().any(|b| is(*b, from)) {
            return;
        }
        if self.loadout.link.is_empty() {
            say!("no ship to send to EDSY: the journal holds no loadout yet");
        } else if is(self.open, from) {
            match open(&self.loadout.link) {
                Ok(()) => say!("opened the {} in EDSY", self.loadout.ship),
                Err(e) => say!("could not open EDSY: {e}"),
            }
        } else if clipboard::copy(&self.loadout.link) {
            say!("copied the EDSY link to the clipboard");
            self.mark_copied(Press::Link);
            self.sheet.redraw();
        }
    }

    pub fn end_copied(&mut self) {
        unsafe {
            let _ = KillTimer(Some(self.parent), COPIED_TIMER);
            let _ = InvalidateRect(Some(self.copy), None, false);
        }
        if self.view.copied.take().is_some() {
            self.sheet.redraw();
        }
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let done = match msg {
        WM_PAINT => main_window::with_ship(ShipTab::paint).is_some(),
        WM_ERASEBKGND => return LRESULT(1),
        WM_LBUTTONDOWN => {
            let (x, y) = point(lparam);
            main_window::with_ship(|s| s.pressed(x, y)).is_some()
        }
        WM_SETCURSOR if main_window::with_ship(|s| copy_icon::hand(hwnd, |x, y| s.press_at(x, y).is_some())).unwrap_or(false) => return LRESULT(1),
        _ => main_window::with_ship(|s| s.sheet.message(msg, wparam)).unwrap_or(false),
    };
    if done { LRESULT(0) } else { unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) } }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::win::tabs::shared::sheet::testing::face;

    #[test]
    fn groups_fill_the_columns_in_order_as_evenly_as_they_can() {
        assert_eq!(split(&[100, 40, 300, 420], 2), [0, 3]);
        assert_eq!(split(&[300, 420], 2), [0, 1]);
        assert_eq!(split(&[300, 420], 1), [0]);
        assert_eq!(split(&[100, 100, 100, 100], 3), [0, 2]);
        assert_eq!(split(&[], 2), [0]);
    }

    #[test]
    fn unfolding_a_module_pushes_down_what_is_under_it_and_nothing_else() {
        let module = |slot: &str, item: &str| serde_json::json!({ "Slot": slot, "Item": item, "On": true });
        let loadout = Loadout::of(&serde_json::json!({ "Ship": "explorer_nx", "Modules": [
            module("PowerPlant", "int_powerplant_size6_class5"), module("LifeSupport", "int_lifesupport_size5_class2"),
            module("Slot01_Size7", "int_fuelscoop_size7_class5"), module("Slot02_Size6", "int_cargorack_size6_class1"),
        ] }));
        let fonts = Fonts { ui: face(9, 96), small: face(8, 96), big: face(12, 96) };
        let presses = |unfolded: &[&str]| {
            let view = View { unfolded: unfolded.iter().map(|s| s.to_string()).collect(), ..View::default() };
            draw(&loadout, &view, 1070, 96, fonts).unwrap().1
        };
        let top = |all: &[(RECT, Press)], slot: &str| all.iter().find(|(_, p)| *p == Press::Fold(slot.to_string())).map(|(r, _)| (r.left, r.top));
        let (shut, open) = (presses(&[]), presses(&["PowerPlant"]));
        assert_eq!(shut.len(), 3);
        assert_eq!(top(&shut, "Slot02_Size6"), None);
        assert_eq!(top(&open, "PowerPlant"), top(&shut, "PowerPlant"));
        assert_eq!(top(&open, "Slot01_Size7"), top(&shut, "Slot01_Size7"));
        let (x, y) = top(&shut, "LifeSupport").unwrap();
        assert_eq!(top(&open, "LifeSupport"), Some((x, y + 2 * SHOP_H)));
        let copies: Vec<&str> = open.iter().filter_map(|(_, p)| if let Press::Copy { system, .. } = p { Some(*system) } else { None }).collect();
        assert_eq!(copies.len(), 2);
    }

    #[test]
    #[ignore]
    fn ship_sheet() {
        let out = std::env::var("SHIP_SHEET").expect("SHIP_SHEET=<png path>");
        let event = std::fs::read_to_string(std::env::var("SHIP_LOADOUT").expect("SHIP_LOADOUT=<file with one Loadout event>")).unwrap();
        let loadout = Loadout::of(&serde_json::from_str(&event).unwrap());
        let width: i32 = std::env::var("SHIP_WIDTH").ok().and_then(|w| w.parse().ok()).unwrap_or(1070);
        let unfolded = std::env::var("SHIP_UNFOLD").map(|s| s.split(',').map(str::to_string).collect()).unwrap_or_default();
        let view = View { unfolded, copied: None, pos: Some([0.0; 3]) };
        draw(&loadout, &view, width, 96, Fonts { ui: face(9, 96), small: face(8, 96), big: face(12, 96) }).unwrap().0.save(&out);
        std::fs::write(format!("{out}.html"), redirect(&loadout.link)).unwrap();
    }
}
