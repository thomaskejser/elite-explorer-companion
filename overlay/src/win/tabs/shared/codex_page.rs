use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::rc::Rc;

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{DT_LEFT, DT_VCENTER, HDC, HFONT, IntersectClipRect, InvalidateRect, SelectClipRgn};
use windows::Win32::UI::Controls::{DRAWITEMSTRUCT, NMITEMACTIVATE, SetWindowTheme, WM_MOUSELEAVE};
use windows::Win32::UI::WindowsAndMessaging::{
    CB_ADDSTRING, CB_GETCURSEL, CB_SETCURSEL, CBS_DROPDOWNLIST, CreateWindowExW, DefWindowProcW, HWND_TOP, SW_HIDE, SW_SHOW, SWP_NOACTIVATE,
    SWP_NOMOVE, SWP_NOSIZE, SetWindowPos, ShowWindow, WINDOW_EX_STYLE, WINDOW_STYLE, WM_ERASEBKGND, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN,
    WM_MOUSEMOVE, WM_PAINT, WM_RBUTTONUP, WM_SETFONT, WS_CHILD, WS_TABSTOP, WS_VSCROLL,
};
use windows::core::{PCWSTR, w};

use crate::kinds::GGG_TITLE;
use crate::codex_map::{CATALOG_SIGHTS, Catalogue, GreenGiant, Kind, Region, Site};
use crate::database::{MAP_GRID, MapGrid};
use crate::names::{sector_at, sector_cell};
use crate::route::dist;
use crate::table::{light_years, thousands_i};
use crate::theme::{GREEN_GAS_GIANT, MAP_LABEL, MAP_SECTOR_GRID, MAP_SELECTED, MAP_SPACE};
use crate::win::clipboard;

use crate::win::tabs::shared::canvas::{Canvas, CarrierMark, LEGEND_HEIGHT, MapLayout, cells, column_bounds, column_span, draw_aligned, gradient, outline, point, region_bounds, tint};
use crate::win::tabs::shared::page::{PageLayout, ZOOM_OUT, button, draw_check, value_range, value_share};
use crate::win::tabs::shared::expected_table::{fill, fitted_height, hold, redraw, stretch_first_column};
use crate::win::main_window::{self, place, send, wide};
use crate::win::tabs::shared::marks::{MARK, MARK_INDENT, draw_key, draw_mark, draw_marked_rows};
use crate::win::tabs::shared::read_only_table::ReadOnlyTable;

const COLUMNS: usize = 2;
const REGION: &str = "Region";
const SYSTEM: &str = "System";
const DISTANCE: &str = "Ly";
const NOT_LOGGED: &str = "Types not logged";
const NEVER_LOGGED: &str = "Types never logged";
const NEVER_ONLY: &str = "Only types never logged anywhere";
const CHECK_WIDTH: i32 = 240;
const COMBO_WIDTH: i32 = 220;
const COMBO_DROP: i32 = 220;
const COMBO_TOP: i32 = 5;
const NONE_REPORTED: &str = "<none reported in this region>";
const UNNAMED: &str = "unnamed sector";
const TOTAL: &str = "Total";
const SECTOR_MARGIN: f64 = 0.04;
const PICK_REACH: i32 = 7;
const PICK_RING: i32 = 4;
const PICK_EDGE: i32 = 2;
const DOT: i32 = 2;
const GIANT: i32 = 3;
const LABELS_PER_LINE: usize = 2;
const NOTE_LINES: usize = 6;
const GREEN_KEY: [(&str, bool); 2] = [("Reported green", false), ("~ Predicted green", true)];

enum Listing {
    Regions(Vec<u8>),
    Kinds(Vec<String>),
    Systems(Vec<String>),
    Giants(Vec<String>),
}

struct Spot {
    at: (f64, f64),
    column: (i64, i64),
    group: usize,
}

struct Giant {
    of: GreenGiant,
    at: (f64, f64),
    region: u8,
}

struct Here {
    system: String,
    pos: [f64; 3],
    marks: BTreeSet<usize>,
}

pub struct CodexPage {
    pub catalogue: Catalogue,
    pub check: HWND,
    pub zoom_out: HWND,
    pub combo: Option<HWND>,
    pub table: ReadOnlyTable,
    pub canvas: Canvas,
    regions: Vec<Region>,
    sites: Vec<Site>,
    spots: Vec<Spot>,
    giants: Vec<Giant>,
    sectors: HashMap<(i64, i64), Vec<String>>,
    ship: Option<[f64; 3]>,
    never_only: bool,
    green: bool,
    selected: Option<u8>,
    zoomed: bool,
    column: Option<(i64, i64)>,
    hover: Option<u8>,
    hover_square: Option<(i64, i64)>,
    listing: Listing,
    kind: RefCell<Option<String>>,
    system: RefCell<Option<String>>,
    list_box: (i32, i32, i32, i32),
    line: i32,
    dpi: i32,
    font: HFONT,
}

fn square_at_cells((u, v): (f64, f64)) -> (i64, i64) {
    ((u / column_span()).floor() as i64, (v / column_span()).floor() as i64)
}

fn green_dot(dc: HDC, x: i32, y: i32, r: i32, predicted: bool) {
    let square = |r: i32| RECT { left: x - r, right: x + r + 1, top: y - r, bottom: y + r + 1 };
    fill(dc, square(r + 1), MAP_SPACE);
    fill(dc, square(r), GREEN_GAS_GIANT);
    if predicted {
        fill(dc, square(r - 1), MAP_SPACE);
    }
}

fn dropdown(parent: HWND, instance: HINSTANCE, items: &[&str]) -> Result<HWND, String> {
    let combo = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            w!("COMBOBOX"),
            PCWSTR::null(),
            WS_CHILD | WS_TABSTOP | WS_VSCROLL | WINDOW_STYLE(CBS_DROPDOWNLIST as u32),
            0,
            0,
            0,
            0,
            Some(parent),
            None,
            Some(instance),
            None,
        )
    }
    .map_err(|e| e.to_string())?;
    unsafe {
        let _ = SetWindowTheme(combo, w!("DarkMode_CFD"), PCWSTR::null());
    }
    for item in items {
        let item = wide(item);
        send(combo, CB_ADDSTRING, 0, item.as_ptr() as isize);
    }
    send(combo, CB_SETCURSEL, 0, 0);
    Ok(combo)
}

impl CodexPage {
    pub fn create(parent: HWND, instance: HINSTANCE, catalogue: Catalogue, choices: &[&str]) -> Result<CodexPage, String> {
        let canvas = Canvas::create(parent, instance, w!("EdOverlayCodex"), Some(wndproc))?;
        let check = button(parent, instance, NEVER_ONLY)?;
        let zoom_out = button(parent, instance, ZOOM_OUT)?;
        let combo = (!choices.is_empty()).then(|| dropdown(parent, instance, choices)).transpose()?;
        let table = ReadOnlyTable::create(parent, instance, &[(REGION.into(), false), (NOT_LOGGED.into(), true)])?;
        for control in [check, zoom_out, table.list].into_iter().chain(combo) {
            unsafe {
                let _ = SetWindowPos(control, Some(HWND_TOP), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            }
        }
        Ok(CodexPage {
            catalogue,
            check,
            zoom_out,
            combo,
            table,
            canvas,
            regions: Vec::new(),
            sites: Vec::new(),
            spots: Vec::new(),
            giants: Vec::new(),
            sectors: HashMap::new(),
            ship: None,
            never_only: false,
            green: false,
            selected: None,
            zoomed: false,
            column: None,
            hover: None,
            hover_square: None,
            listing: Listing::Regions(Vec::new()),
            kind: RefCell::new(None),
            system: RefCell::new(None),
            list_box: (0, 0, 0, 0),
            line: 0,
            dpi: 96,
            font: HFONT::default(),
        })
    }

    pub fn controls(&self) -> Vec<HWND> {
        [self.check, self.zoom_out, self.canvas.hwnd, self.table.list].into_iter().chain(self.combo).collect()
    }

    pub fn owns(&self, hwnd: HWND) -> bool {
        self.canvas.hwnd == hwnd
    }

    pub fn set_fonts(&mut self, font: HFONT, small: HFONT) {
        self.font = font;
        self.canvas.set_fonts(font, small);
        for control in [self.check, self.zoom_out, self.table.list].into_iter().chain(self.combo) {
            send(control, WM_SETFONT, font.0 as usize, 1);
        }
        self.table.autosize();
    }

    pub fn layout(&mut self, l: &PageLayout) {
        self.line = l.line;
        self.dpi = l.dpi;
        let (w, h) = (l.page.right - l.page.left, l.page.bottom - l.page.top);
        let left = l.page.left + l.gap;
        let button_h = l.line + self.px(4);
        let top = l.page.top + l.band + l.gap;
        let has_combo = self.combo.is_some() || self.catalogue == Catalogue::Stars;
        let after_combo = if has_combo { self.px(COMBO_WIDTH) + l.gap } else { 0 };
        place(self.canvas.hwnd, l.page.left, l.page.top, w, h);
        if let Some(combo) = self.combo {
            place(combo, left, l.page.top + self.px(COMBO_TOP), self.px(COMBO_WIDTH), self.px(COMBO_DROP));
        }
        place(self.check, left + after_combo, l.page.top + (l.band - button_h) / 2, self.px(CHECK_WIDTH), button_h);
        place(self.zoom_out, left, top, l.button_w, button_h);
        self.list_box = (l.page.right - l.gap - l.list_w, top, l.list_w, l.page.bottom - 2 * l.gap - self.legend_height() - top);
        self.canvas.set_layout(MapLayout { top: l.band, right: l.list_w + 2 * l.gap, pad: l.gap, inset: button_h + 2 * l.gap, search: RECT::default() });
        self.fit_list();
    }

    fn px(&self, v: i32) -> i32 {
        v * self.dpi / 96
    }

    fn legend_height(&self) -> i32 {
        (self.line * (self.catalogue.groups().len() as i32 + 1)).max(LEGEND_HEIGHT)
    }

    fn fit_list(&self) {
        let (x, y, w, most) = self.list_box;
        hold(self.table.list);
        place(self.table.list, x, y, w, most);
        self.table.autosize();
        stretch_first_column(self.table.list, COLUMNS);
        place(self.table.list, x, y, w, fitted_height(self.table.list).min(most));
        stretch_first_column(self.table.list, COLUMNS);
        redraw(self.table.list);
    }

    pub fn show_grid(&mut self, grid: Rc<MapGrid>) {
        self.canvas.show_grid(grid);
        self.place_giants();
    }

    pub fn show_carriers(&mut self, mark: CarrierMark, pts: &[[f64; 3]]) {
        self.canvas.show_carriers(mark, pts);
    }

    pub fn show_stations(&mut self, stations: &[([f64; 3], bool)]) {
        self.canvas.show_stations(stations);
    }

    pub fn show_ship(&mut self, pos: [f64; 3]) {
        self.ship = Some(pos);
    }

    pub fn needs_sectors(&self) -> bool {
        self.catalogue.has_sectors() && self.sectors.is_empty()
    }

    pub fn show_sectors(&mut self, named: &[(i64, String)]) {
        self.sectors.clear();
        for (id, name) in named {
            let [x, _, z] = sector_cell(*id);
            self.sectors.entry((x, z)).or_default().push(name.clone());
        }
        self.canvas.invalidate();
    }

    pub fn show(&mut self, regions: Vec<Region>) {
        self.regions = regions;
        self.refresh();
    }

    pub fn show_sites(&mut self, region: u8, sites: Vec<Site>) {
        if !self.zoomed || self.selected != Some(region) {
            return;
        }
        let groups: HashMap<&str, usize> = self
            .region()
            .map(|r| r.kinds.iter().map(|k| (k.codex.as_str(), self.catalogue.group_of(&k.entry))).collect())
            .unwrap_or_default();
        self.spots = sites
            .iter()
            .map(|s| {
                let [x, _, z] = sector_cell(sector_at(s.pos));
                Spot { at: cells(&s.pos), column: (x, z), group: groups.get(s.codex.as_str()).copied().unwrap_or(0) }
            })
            .collect();
        self.sites = sites;
        self.refresh();
    }

    pub fn show_giants(&mut self, giants: Vec<GreenGiant>) {
        self.giants = giants.into_iter().map(|of| Giant { at: cells(&of.pos), region: 0, of }).collect();
        self.giants.sort_by_key(|g| !g.of.predicted);
        self.place_giants();
        self.refresh();
    }

    fn place_giants(&mut self) {
        let Some(grid) = self.canvas.grid.clone() else { return };
        let last = (MAP_GRID - 1) as f64;
        for g in &mut self.giants {
            let (u, v) = (g.at.0.clamp(0.0, last) as usize, g.at.1.clamp(0.0, last) as usize);
            g.region = grid.regions[v * MAP_GRID + u];
        }
    }

    pub fn show_level(&self) {
        unsafe {
            let _ = ShowWindow(self.zoom_out, if self.zoomed { SW_SHOW } else { SW_HIDE });
            let _ = ShowWindow(self.check, if self.green { SW_HIDE } else { SW_SHOW });
        }
    }

    pub fn is_green(&self) -> bool {
        self.green
    }

    pub fn open_region(&self) -> Option<u8> {
        self.selected.filter(|_| self.zoomed && !self.green)
    }

    pub fn choice_changed(&mut self) {
        let Some(combo) = self.combo else { return };
        self.green = send(combo, CB_GETCURSEL, 0, 0) == 1;
        self.column = None;
        self.forget_pick();
        self.show_level();
        self.refresh();
        main_window::ask_codex(self);
    }

    pub fn toggle(&mut self) {
        self.never_only = !self.never_only;
        unsafe {
            let _ = InvalidateRect(Some(self.check), None, false);
        }
        self.forget_pick();
        self.refresh();
    }

    pub fn draw_check(&self, item: &DRAWITEMSTRUCT) {
        draw_check(item, self.font, self.never_only, NEVER_ONLY);
    }

    fn forget_pick(&self) {
        self.kind.replace(None);
        self.system.replace(None);
        self.table.clear_mark();
    }

    fn region(&self) -> Option<&Region> {
        let id = self.selected?;
        self.regions.iter().find(|r| r.id == id)
    }

    fn region_name(&self) -> &str {
        self.region().map_or("", |r| r.name.as_str())
    }

    fn values(&self) -> Vec<(u8, usize)> {
        self.regions.iter().map(|r| (r.id, r.missing(self.never_only))).collect()
    }

    fn measure(&self) -> String {
        format!("{} {}", self.catalogue.noun(), if self.never_only { "never logged" } else { "not logged" })
    }

    fn wanted(&self) -> HashSet<&str> {
        let kind = self.kind.borrow();
        self.region()
            .map(|r| r.wanted(self.never_only).map(|k| k.codex.as_str()).filter(|c| kind.as_deref().is_none_or(|k| k == *c)).collect())
            .unwrap_or_default()
    }

    fn shown(&self) -> Vec<usize> {
        let wanted = self.wanted();
        (0..self.sites.len()).filter(|&i| wanted.contains(self.sites[i].codex.as_str())).collect()
    }

    fn away(&self, pos: &[f64; 3]) -> Option<f64> {
        self.ship.map(|ship| dist(pos, &ship))
    }

    fn systems_here(&self, column: (i64, i64)) -> Vec<Here> {
        let mut found: BTreeMap<&str, Here> = BTreeMap::new();
        for i in self.shown().into_iter().filter(|&i| self.spots[i].column == column) {
            let site = &self.sites[i];
            found
                .entry(&site.system)
                .or_insert_with(|| Here { system: site.system.clone(), pos: site.pos, marks: BTreeSet::new() })
                .marks
                .insert(self.catalogue.groups()[self.spots[i].group].1);
        }
        let mut rows: Vec<Here> = found.into_values().collect();
        rows.sort_by(|a, b| self.away(&a.pos).unwrap_or(0.0).total_cmp(&self.away(&b.pos).unwrap_or(0.0)));
        rows
    }

    fn giants_here(&self) -> Vec<&Giant> {
        let mut rows: Vec<&Giant> = self.giants.iter().filter(|g| self.selected.is_none_or(|r| r == g.region)).collect();
        rows.sort_by(|a, b| self.away(&a.of.pos).unwrap_or(0.0).total_cmp(&self.away(&b.of.pos).unwrap_or(0.0)).then_with(|| a.of.system.cmp(&b.of.system)));
        rows
    }

    fn refresh(&mut self) {
        self.show_list();
        self.canvas.invalidate();
    }

    fn show_list(&mut self) {
        let ly = |v: Option<f64>| v.map_or(String::new(), light_years);
        let (heading, column, cells, total, listing) = if self.green {
            let rows = self.giants_here();
            let mut cells: Vec<Vec<String>> =
                rows.iter().map(|g| vec![format!("{}{}", if g.of.predicted { "~" } else { "" }, g.of.system), ly(self.away(&g.of.pos))]).collect();
            cells.push(vec![TOTAL.to_string(), thousands_i(rows.len() as i64)]);
            (GGG_TITLE.to_string(), DISTANCE, cells, Some(rows.len()), Listing::Giants(rows.iter().map(|g| g.of.system.clone()).collect()))
        } else if let Some(column) = self.column {
            let rows = self.systems_here(column);
            let cells = rows.iter().map(|r| vec![format!("{MARK_INDENT}{}", r.system), ly(self.away(&r.pos))]).collect();
            (SYSTEM.to_string(), DISTANCE, cells, None, Listing::Systems(rows.into_iter().map(|r| r.system).collect()))
        } else if let Some(region) = self.region() {
            let mut rows: Vec<&Kind> = region.wanted(self.never_only).collect();
            rows.sort_by(|a, b| a.ly.unwrap_or(0.0).total_cmp(&b.ly.unwrap_or(0.0)));
            let mut cells: Vec<Vec<String>> = rows.iter().map(|k| vec![format!("{MARK_INDENT}{}", k.entry), ly(k.ly)]).collect();
            if cells.is_empty() {
                let known = region.reported();
                let note = if known == 0 { NONE_REPORTED.to_string() } else { format!("<all {known} logged>") };
                cells.push(vec![note, String::new()]);
            }
            let heading = format!("{} of {} {}", region.missing(self.never_only), region.reported(), if self.never_only { "never logged" } else { "not logged" });
            (heading, DISTANCE, cells, None, Listing::Kinds(rows.iter().map(|k| k.codex.clone()).collect()))
        } else {
            let mut rows = self.values();
            rows.sort_by_key(|&(_, n)| std::cmp::Reverse(n));
            let name = |id: u8| self.regions.iter().find(|r| r.id == id).map_or(String::new(), |r| r.name.clone());
            let cells = rows.iter().map(|&(id, n)| vec![name(id), thousands_i(n as i64)]).collect();
            let column = if self.never_only { NEVER_LOGGED } else { NOT_LOGGED };
            (REGION.to_string(), column, cells, None, Listing::Regions(rows.into_iter().map(|r| r.0).collect()))
        };
        self.listing = listing;
        self.table.set_heading(0, &heading);
        self.table.set_heading(1, column);
        self.table.show_with_total(&cells, total);
        self.fit_list();
        if let Some(row) = self.picked_row() {
            self.table.mark_row(row);
        }
    }

    fn picked_row(&self) -> Option<usize> {
        let (rows, picked) = match &self.listing {
            Listing::Regions(_) => return None,
            Listing::Kinds(rows) => (rows, &self.kind),
            Listing::Systems(rows) | Listing::Giants(rows) => (rows, &self.system),
        };
        let picked = picked.borrow();
        rows.iter().position(|r| Some(r) == picked.as_ref())
    }

    fn select(&mut self, region: Option<u8>) {
        if region != self.selected {
            self.selected = region;
            self.forget_pick();
            self.refresh();
        }
    }

    fn zoom_to(&mut self, region: u8) {
        let Some(bounds) = self.canvas.grid.as_ref().and_then(|g| region_bounds(&g.regions, region)) else { return };
        if self.selected != Some(region) || !self.zoomed {
            self.sites.clear();
            self.spots.clear();
            self.forget_pick();
        }
        self.selected = Some(region);
        self.zoomed = true;
        self.column = None;
        self.hover_square = None;
        self.canvas.show_bounds(bounds);
        self.show_level();
        self.refresh();
        if self.sites.is_empty() && !self.green {
            main_window::ask_codex_sites(self.catalogue, region);
        }
    }

    fn focus_on(&mut self, column: (i64, i64)) {
        self.column = Some(column);
        self.system.replace(None);
        self.canvas.show_bounds(column_bounds(column, column, SECTOR_MARGIN));
        self.refresh();
    }

    pub fn go_out(&mut self) {
        if !self.zoomed {
            return;
        }
        self.system.replace(None);
        if self.column.is_some()
            && let Some(region) = self.selected
        {
            self.zoom_to(region);
            return;
        }
        self.zoomed = false;
        self.forget_pick();
        self.canvas.show_galaxy();
        self.show_level();
        self.refresh();
    }

    fn copy(system: &str) {
        if clipboard::copy(system) {
            crate::say!("copied {system} to the clipboard");
        }
    }

    pub fn picked(&self, lparam: LPARAM) -> LRESULT {
        let Some(row) = self.table.picked(lparam) else { return LRESULT(1) };
        match &self.listing {
            Listing::Regions(_) => {}
            Listing::Kinds(rows) => {
                let Some(codex) = rows.get(row) else { return LRESULT(1) };
                self.system.replace(None);
                if self.kind.borrow().as_ref() == Some(codex) {
                    self.kind.replace(None);
                    self.table.clear_mark();
                } else {
                    self.kind.replace(Some(codex.clone()));
                    if let Some(kind) = self.region().and_then(|r| r.kinds.iter().find(|k| &k.codex == codex)) {
                        Self::copy(&kind.nearest);
                    }
                }
            }
            Listing::Systems(rows) | Listing::Giants(rows) => {
                if let Some(system) = rows.get(row) {
                    self.system.replace(Some(system.clone()));
                    Self::copy(system);
                }
            }
        }
        self.canvas.invalidate();
        LRESULT(1)
    }

    pub fn activated(&mut self, lparam: LPARAM) {
        let item = unsafe { &*(lparam.0 as *const NMITEMACTIVATE) }.iItem;
        let Ok(row) = usize::try_from(item) else { return };
        let region = match &self.listing {
            Listing::Regions(ids) => ids.get(row).copied(),
            _ if self.zoomed => None,
            _ => self.selected,
        };
        if let Some(region) = region {
            self.zoom_to(region);
        }
    }

    pub fn custom_draw(&self, lparam: LPARAM) -> LRESULT {
        match &self.listing {
            Listing::Regions(_) | Listing::Giants(_) => self.table.custom_draw(lparam),
            Listing::Kinds(rows) => draw_marked_rows(&self.table, lparam, self.dpi, |row| {
                let codex = rows.get(row)?;
                self.region()?.kinds.iter().find(|k| &k.codex == codex).map(|k| self.catalogue.mark_of(&k.entry))
            }),
            Listing::Systems(rows) => draw_marked_rows(&self.table, lparam, self.dpi, |row| {
                let system = rows.get(row)?;
                let wanted = self.wanted();
                let i = (0..self.sites.len()).find(|&i| &self.sites[i].system == system && wanted.contains(self.sites[i].codex.as_str()))?;
                Some(self.catalogue.groups()[self.spots[i].group].1)
            }),
        }
    }

    fn at_px(&self, at: (f64, f64)) -> (i32, i32) {
        let (x, y) = self.canvas.to_px(self.canvas.map_rect(), at.0, at.1);
        (x.round() as i32, y.round() as i32)
    }

    fn mark_near(&self, x: i32, y: i32) -> Option<String> {
        let reach = self.px(PICK_REACH) as i64;
        let near = |at: (f64, f64)| {
            let (mx, my) = self.at_px(at);
            let d = i64::from(mx - x).pow(2) + i64::from(my - y).pow(2);
            (d <= reach * reach).then_some(d)
        };
        if self.green {
            return self.giants.iter().filter_map(|g| Some((near(g.at)?, &g.of.system))).min().map(|(_, s)| s.clone());
        }
        if !self.zoomed {
            return None;
        }
        self.shown().into_iter().filter_map(|i| Some((near(self.spots[i].at)?, &self.sites[i].system))).min().map(|(_, s)| s.clone())
    }

    fn click(&mut self, x: i32, y: i32) {
        if self.zoomed || self.green {
            let system = self.mark_near(x, y);
            if let Some(system) = &system {
                Self::copy(system);
            }
            if system.is_some() || self.zoomed {
                self.system.replace(system);
                self.show_pick();
                return;
            }
        }
        let region = self.canvas.region_at(x, y);
        self.select(region);
    }

    fn show_pick(&self) {
        match self.picked_row() {
            Some(row) => self.table.mark_row(row),
            None => self.table.clear_mark(),
        }
        self.canvas.invalidate();
    }

    fn square_at(&self, x: i32, y: i32) -> Option<(i64, i64)> {
        if !self.catalogue.has_sectors() || !self.zoomed || self.green {
            return None;
        }
        self.canvas.grid_at(self.canvas.map_rect(), x, y).map(square_at_cells)
    }

    fn double_click(&mut self, x: i32, y: i32) {
        let square = self.square_at(x, y).filter(|s| self.column != Some(*s));
        if let Some(square) = square
            && self.shown().iter().any(|&i| self.spots[i].column == square)
        {
            self.focus_on(square);
            return;
        }
        if let Some(region) = self.canvas.region_at(x, y).filter(|&r| !self.zoomed || self.selected != Some(r)) {
            self.zoom_to(region);
        }
    }

    fn mouse_move(&mut self, x: i32, y: i32) {
        self.canvas.track_mouse();
        let hover = self.canvas.region_at(x, y).filter(|_| !self.zoomed);
        let square = self.square_at(x, y).filter(|_| self.column.is_none());
        if (hover, square) != (self.hover, self.hover_square) {
            (self.hover, self.hover_square) = (hover, square);
            self.canvas.invalidate();
        }
    }

    fn mouse_leave(&mut self) {
        self.canvas.mouse_left();
        (self.hover, self.hover_square) = (None, None);
        self.canvas.invalidate();
    }

    fn paint(&mut self) {
        self.canvas.refresh_cache();
        let values = self.values();
        let range = value_range(&values);
        let mut colours = [None; 256];
        if !self.zoomed && !self.green {
            for &(id, n) in values.iter().filter(|v| v.1 > 0) {
                colours[id as usize] = Some(tint(gradient(value_share(n, range)), self.hover == Some(id), self.selected == Some(id)));
            }
        }
        self.canvas.paint(
            |cache, pixels| {
                Canvas::shade(cache, pixels, self.selected, |i, space| match colours[cache.ids[i] as usize] {
                    Some(colour) => Some(Canvas::region_colour(space, cache.density[i], colour, 1.0)),
                    None => (self.hover.is_some() && Some(cache.ids[i]) == self.hover).then(|| tint(space, true, false)),
                })
            },
            |dc, client| self.draw(dc, client, &values, range),
            |_, _, _| {},
        );
    }

    fn draw(&self, dc: HDC, client: RECT, values: &[(u8, usize)], range: (usize, usize)) {
        let r = self.canvas.map_rect();
        self.canvas.draw_landmarks(dc, self.zoomed, |_, _| true);
        unsafe {
            let _ = IntersectClipRect(dc, r.left, r.top, r.right, r.bottom);
        }
        if self.green {
            self.draw_giants(dc);
        } else if self.zoomed {
            self.draw_sites(dc, r);
        }
        unsafe {
            let _ = SelectClipRgn(dc, None);
        }
        if !self.zoomed {
            let mut order = values.to_vec();
            order.sort_by_key(|&(_, n)| std::cmp::Reverse(n));
            let names = order.iter().filter_map(|&(id, _)| Some((id as usize, self.regions.iter().find(|r| r.id == id)?.name.as_str())));
            self.canvas.draw_region_labels(dc, names);
        }
        self.draw_title(dc);
        self.draw_legend(dc, self.canvas.panel(client), range);
        if let Some((title, lines)) = self.note() {
            self.canvas.draw_note(dc, self.line, &title, &lines);
        }
    }

    fn ring(&self, dc: HDC, at: (f64, f64)) {
        let (x, y) = self.at_px(at);
        let reach = self.px(MARK + PICK_RING);
        outline(dc, RECT { left: x - reach, right: x + reach + 1, top: y - reach, bottom: y + reach + 1 }, PICK_EDGE, MAP_SELECTED);
    }

    fn draw_giants(&self, dc: HDC) {
        for g in &self.giants {
            let (x, y) = self.at_px(g.at);
            green_dot(dc, x, y, self.px(GIANT), g.of.predicted);
        }
        let system = self.system.borrow();
        if let Some(g) = self.giants.iter().find(|g| Some(&g.of.system) == system.as_ref()) {
            self.ring(dc, g.at);
        }
    }

    fn draw_sites(&self, dc: HDC, r: RECT) {
        let shown = self.shown();
        if self.catalogue.has_sectors() {
            let squares: BTreeSet<(i64, i64)> = shown.iter().map(|&i| self.spots[i].column).collect();
            for &square in &squares {
                outline(dc, self.canvas.column_rect(r, square), 1, MAP_SECTOR_GRID);
            }
            if let Some(square) = self.hover_square.filter(|s| squares.contains(s)) {
                outline(dc, self.canvas.column_rect(r, square), PICK_EDGE, MAP_SELECTED);
            }
        }
        let size = self.px(if self.column.is_some() || self.kind.borrow().is_some() { MARK } else { DOT });
        let mut counts = vec![0usize; self.catalogue.groups().len()];
        for &i in &shown {
            counts[self.spots[i].group] += 1;
        }
        let mut drawn = HashSet::new();
        let mut marks: Vec<(usize, i32, i32)> = Vec::new();
        for &i in &shown {
            let (x, y) = self.at_px(self.spots[i].at);
            let inside = x >= r.left && x < r.right && y >= r.top && y < r.bottom;
            let group = self.spots[i].group;
            if inside && drawn.insert((group, x / size.max(1), y / size.max(1))) {
                marks.push((group, x, y));
            }
        }
        marks.sort_by_key(|m| std::cmp::Reverse(counts[m.0]));
        for (group, x, y) in marks {
            draw_mark(dc, self.catalogue.groups()[group].1, x, y, size);
        }
        let system = self.system.borrow();
        if let Some(i) = shown.iter().copied().find(|&i| Some(&self.sites[i].system) == system.as_ref()) {
            let (x, y) = self.at_px(self.spots[i].at);
            draw_mark(dc, self.catalogue.groups()[self.spots[i].group].1, x, y, self.px(MARK));
            self.ring(dc, self.spots[i].at);
        }
    }

    fn draw_title(&self, dc: HDC) {
        if let Some(column) = self.column {
            let names = self.sectors.get(&column).map_or(UNNAMED.to_string(), |n| n.join(", "));
            let systems = match &self.listing {
                Listing::Systems(rows) => rows.len(),
                _ => 0,
            };
            self.canvas.draw_caption(dc, self.line, &[&names, &format!("{} systems", thousands_i(systems as i64))]);
            return;
        }
        let shown = if self.zoomed { self.selected } else { self.hover.or(self.selected) };
        let Some(region) = self.regions.iter().find(|r| Some(r.id) == shown) else { return };
        let count = if self.green {
            format!("{} green gas giants not visited", self.giants.iter().filter(|g| g.region == region.id).count())
        } else {
            format!("{} {}", thousands_i(region.missing(self.never_only) as i64), self.measure())
        };
        self.canvas.draw_caption(dc, self.line, &[&region.name, &count]);
    }

    fn draw_legend(&self, dc: HDC, r: RECT, (low, high): (usize, usize)) {
        if self.green {
            for (i, (label, predicted)) in GREEN_KEY.into_iter().enumerate() {
                let top = r.bottom - (GREEN_KEY.len() - i) as i32 * self.line;
                green_dot(dc, r.left + self.px(12), top + self.line / 2, self.px(GIANT), predicted);
                let row = RECT { left: r.left + self.px(26), right: r.right, top, bottom: top + self.line };
                draw_aligned(dc, self.canvas.font, row, label, MAP_LABEL, DT_LEFT | DT_VCENTER);
            }
            return;
        }
        if !self.zoomed {
            if high > 0 {
                let marks = [low, (low + high) / 2, high].map(|n| thousands_i(n as i64));
                let what = self.measure();
                let caption = format!("{}{} per region", what[..1].to_ascii_uppercase(), &what[1..]);
                self.canvas.draw_legend(dc, r, &caption, marks, false);
            }
            return;
        }
        let groups = self.catalogue.groups();
        let mut counts = vec![0usize; groups.len()];
        let what = if let Some(column) = self.column {
            let mut seen = HashSet::new();
            for i in self.shown().into_iter().filter(|&i| self.spots[i].column == column) {
                if seen.insert((self.spots[i].group, &self.sites[i].system)) {
                    counts[self.spots[i].group] += 1;
                }
            }
            "Systems"
        } else {
            if let Some(region) = self.region() {
                for kind in region.wanted(self.never_only) {
                    counts[self.catalogue.group_of(&kind.entry)] += if kind.is_sight() { kind.systems as usize } else { 1 };
                }
            }
            if self.never_only { NEVER_LOGGED } else { NOT_LOGGED }
        };
        let row = |i: usize| {
            let top = r.bottom - (groups.len() + 1 - i) as i32 * self.line;
            RECT { left: r.left, right: r.right, top, bottom: top + self.line }
        };
        draw_aligned(dc, self.canvas.font, row(0), what, MAP_SELECTED, DT_LEFT | DT_VCENTER);
        for (i, (&(label, mark), n)) in groups.iter().zip(counts).enumerate() {
            draw_key(dc, self.canvas.font, self.dpi, row(i + 1), mark, label, &thousands_i(n as i64));
        }
    }

    fn note(&self) -> Option<(String, Vec<String>)> {
        let system = self.system.borrow();
        if let Some(system) = system.as_ref() {
            let away = |pos: &[f64; 3]| self.away(pos).map(|ly| format!("{} Ly away", light_years(ly)));
            if self.green {
                let giant = self.giants.iter().find(|g| &g.of.system == system)?;
                let kind = if giant.of.predicted { "Predicted green" } else { "Reported green" };
                return Some((system.clone(), [Some(format!("{kind}: {}", giant.of.detail)), away(&giant.of.pos)].into_iter().flatten().collect()));
            }
            let labels: Vec<&Site> = self.shown().into_iter().map(|i| &self.sites[i]).filter(|s| &s.system == system).collect();
            let first = labels.first()?;
            let names: Vec<&str> = labels.iter().map(|s| s.label.as_str()).collect();
            let mut lines: Vec<String> = names.chunks(LABELS_PER_LINE).map(|pair| pair.join(", ")).collect();
            if lines.len() > NOTE_LINES {
                lines.truncate(NOTE_LINES);
                lines.push(format!("and {} more", names.len() - NOTE_LINES * LABELS_PER_LINE));
            }
            lines.extend(away(&first.pos));
            return Some((system.clone(), lines));
        }
        let kind = self.kind.borrow();
        let kind = self.region()?.kinds.iter().find(|k| Some(&k.codex) == kind.as_ref())?;
        let mut lines = vec![
            format!("{} system{} in {}", thousands_i(kind.systems), if kind.systems == 1 { "" } else { "s" }, self.region_name()),
            format!("Nearest: {}{}", kind.nearest, kind.ly.map_or(String::new(), |ly| format!(", {} Ly", light_years(ly)))),
        ];
        if kind.codex != CATALOG_SIGHTS {
            lines.push(if kind.logged_anywhere { "Logged in another region" } else { "Never logged anywhere" }.to_string());
        }
        Some((kind.entry.clone(), lines))
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let (x, y) = point(lparam);
    let handled = match msg {
        WM_ERASEBKGND => return LRESULT(1),
        WM_PAINT => main_window::with_codex(hwnd, |p| p.paint()),
        WM_MOUSEMOVE => main_window::with_codex(hwnd, |p| p.mouse_move(x, y)),
        WM_MOUSELEAVE => main_window::with_codex(hwnd, |p| p.mouse_leave()),
        WM_LBUTTONDOWN => main_window::with_codex(hwnd, |p| p.click(x, y)),
        WM_LBUTTONDBLCLK => main_window::with_codex(hwnd, |p| p.double_click(x, y)),
        WM_RBUTTONUP => main_window::with_codex(hwnd, |p| p.go_out()),
        _ => None,
    };
    match handled {
        Some(()) => LRESULT(0),
        None => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}
