use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::rc::Rc;

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{HDC, HFONT, IntersectClipRect, SelectClipRgn};
use windows::Win32::UI::Controls::{NMITEMACTIVATE, WM_MOUSELEAVE};
use windows::Win32::UI::WindowsAndMessaging::{
    DefWindowProcW, HWND_TOP, SW_HIDE, SW_SHOW, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetWindowPos, ShowWindow, WM_ERASEBKGND,
    WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_MOUSEMOVE, WM_PAINT, WM_RBUTTONUP, WM_SETFONT,
};
use windows::core::w;

use crate::alien::{SITE_TYPES, Site, SiteType, sites};
use crate::database::{MAP_GRID, MapGrid};
use crate::names::{sector_at, sector_cell};
use crate::route::dist;
use crate::table::{light_years, thousands_i};
use crate::theme::{MAP_SECTOR_GRID, MAP_SELECTED};
use crate::win::clipboard;

use crate::win::tabs::shared::canvas::{Canvas, CarrierMark, MapLayout, cells, column_bounds, column_span, outline, point, region_bounds, tint};
use crate::win::tabs::shared::page::{PageLayout, ZOOM_OUT, button};
use crate::win::tabs::shared::expected_table::{fitted_height, hold, redraw, stretch_first_column};
use crate::win::main_window::{self, place, send};
use crate::win::tabs::shared::marks::{MARK, MARK_INDENT, draw_key, draw_mark, draw_marked_rows};
use crate::win::tabs::shared::read_only_table::ReadOnlyTable;

const COLUMNS: usize = 2;
const REGION: &str = "Region";
const SECTOR: &str = "Sector";
const SITE: &str = "Site";
const COUNT: &str = "Sites";
const DISTANCE: &str = "Ly";
const GALAXY_TOTAL: &str = "Galaxy total";
const REGION_TOTAL: &str = "Region total";
const UNNAMED: &str = "unnamed sector";
const SECTOR_MARGIN: f64 = 0.04;
const PICK_REACH: i32 = 7;
const PICK_RING: i32 = 4;
const PICK_EDGE: i32 = 2;
const KINDS_PER_LINE: usize = 2;

enum Listing {
    Regions(Vec<u8>),
    Sectors(Vec<i64>),
    Sites(Vec<usize>),
}

struct Focus {
    column: (i64, i64),
    sector: Option<i64>,
}

struct Spot {
    at: (f64, f64),
    sector: i64,
    column: (i64, i64),
    region: u8,
    shift: i32,
}

pub struct AliensPage {
    pub zoom_out: HWND,
    pub table: ReadOnlyTable,
    pub canvas: Canvas,
    spots: Vec<Spot>,
    paint_order: Vec<usize>,
    regions: HashMap<u8, String>,
    sectors: HashMap<i64, String>,
    ship: Option<[f64; 3]>,
    selected: Option<u8>,
    zoomed: bool,
    focus: Option<Focus>,
    hover: Option<u8>,
    hover_square: Option<(i64, i64)>,
    listing: Listing,
    picked: Cell<Option<usize>>,
    list_box: (i32, i32, i32, i32),
    line: i32,
    dpi: i32,
}

fn square_of(sector: i64) -> (i64, i64) {
    let [x, _, z] = sector_cell(sector);
    (x, z)
}

fn spots(all: &[Site]) -> Vec<Spot> {
    let mut types: BTreeMap<&str, BTreeSet<SiteType>> = BTreeMap::new();
    for s in all {
        types.entry(&s.system).or_default().insert(s.site);
    }
    all.iter()
        .map(|s| {
            let here = &types[s.system.as_str()];
            let slot = here.iter().position(|&t| t == s.site).unwrap_or(0) as i32;
            let sector = sector_at(s.pos);
            Spot { at: cells(&s.pos), sector, column: square_of(sector), region: 0, shift: 2 * slot - here.len() as i32 + 1 }
        })
        .collect()
}

fn type_counts<'a>(shown: impl Iterator<Item = &'a Site>) -> [usize; SITE_TYPES.len()] {
    let mut counts = [0; SITE_TYPES.len()];
    for s in shown {
        counts[s.site as usize] += 1;
    }
    counts
}

impl AliensPage {
    pub fn create(parent: HWND, instance: HINSTANCE) -> Result<AliensPage, String> {
        let canvas = Canvas::create(parent, instance, w!("EdOverlayAliens"), Some(wndproc))?;
        let zoom_out = button(parent, instance, ZOOM_OUT)?;
        let table = ReadOnlyTable::create(parent, instance, &[(REGION.into(), false), (COUNT.into(), true)])?;
        for control in [zoom_out, table.list] {
            unsafe {
                let _ = SetWindowPos(control, Some(HWND_TOP), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            }
        }
        let counts = type_counts(sites().iter());
        let mut paint_order: Vec<usize> = (0..sites().len()).collect();
        paint_order.sort_by_key(|&i| std::cmp::Reverse(counts[sites()[i].site as usize]));
        Ok(AliensPage {
            zoom_out,
            table,
            canvas,
            spots: spots(sites()),
            paint_order,
            regions: HashMap::new(),
            sectors: HashMap::new(),
            ship: None,
            selected: None,
            zoomed: false,
            focus: None,
            hover: None,
            hover_square: None,
            listing: Listing::Regions(Vec::new()),
            picked: Cell::new(None),
            list_box: (0, 0, 0, 0),
            line: 0,
            dpi: 96,
        })
    }

    pub fn controls(&self) -> Vec<HWND> {
        vec![self.zoom_out, self.canvas.hwnd, self.table.list]
    }

    pub fn owns(&self, hwnd: HWND) -> bool {
        self.canvas.hwnd == hwnd
    }

    pub fn set_fonts(&mut self, font: HFONT, small: HFONT) {
        self.canvas.set_fonts(font, small);
        for control in [self.zoom_out, self.table.list] {
            send(control, WM_SETFONT, font.0 as usize, 1);
        }
        self.table.autosize();
    }

    pub fn layout(&mut self, l: &PageLayout) {
        let (w, h) = (l.page.right - l.page.left, l.page.bottom - l.page.top);
        let button_h = l.line + 4 * l.dpi / 96;
        let top = l.page.top + l.gap;
        self.line = l.line;
        self.dpi = l.dpi;
        place(self.canvas.hwnd, l.page.left, l.page.top, w, h);
        place(self.zoom_out, l.page.left + l.gap, top, l.button_w, button_h);
        self.list_box = (l.page.right - l.gap - l.list_w, top, l.list_w, l.page.bottom - 2 * l.gap - self.legend_height() - top);
        self.canvas.set_layout(MapLayout { top: 0, right: l.list_w + 2 * l.gap, pad: l.gap, inset: button_h + 2 * l.gap, search: RECT::default() });
        self.fit_list();
    }

    fn px(&self, v: i32) -> i32 {
        v * self.dpi / 96
    }

    fn legend_height(&self) -> i32 {
        self.line * SITE_TYPES.len() as i32
    }

    fn fit_list(&self) {
        let (x, y, w, most) = self.list_box;
        hold(self.table.list);
        place(self.table.list, x, y, w, most);
        self.table.autosize();
        place(self.table.list, x, y, w, fitted_height(self.table.list).min(most));
        stretch_first_column(self.table.list, COLUMNS);
        redraw(self.table.list);
    }

    pub fn show_grid(&mut self, grid: Rc<MapGrid>) {
        let last = (MAP_GRID - 1) as f64;
        for spot in &mut self.spots {
            let (u, v) = (spot.at.0.clamp(0.0, last) as usize, spot.at.1.clamp(0.0, last) as usize);
            spot.region = grid.regions[v * MAP_GRID + u];
        }
        self.canvas.show_grid(grid);
        self.refresh();
    }

    pub fn show_regions(&mut self, names: impl Iterator<Item = (u8, String)>) {
        let names: HashMap<u8, String> = names.collect();
        if names != self.regions {
            self.regions = names;
            self.refresh();
        }
    }

    pub fn needs_sectors(&self) -> bool {
        self.sectors.is_empty()
    }

    pub fn show_sectors(&mut self, cells: Vec<(i64, String)>) {
        self.sectors = cells.into_iter().collect();
        self.refresh();
    }

    pub fn show_carriers(&mut self, mark: CarrierMark, pts: &[[f64; 3]]) {
        self.canvas.show_carriers(mark, pts);
    }

    pub fn show_stations(&mut self, stations: &[([f64; 3], bool)]) {
        self.canvas.show_stations(stations);
    }

    pub fn show_ship(&mut self, pos: [f64; 3]) {
        self.ship = Some(pos);
        if self.focus.is_none() {
            return;
        }
        let picked = self.picked_site();
        self.show_list();
        if let (Some(site), Listing::Sites(rows)) = (picked, &self.listing)
            && let Some(row) = rows.iter().position(|&i| i == site)
        {
            self.pick_row(row);
        }
        self.canvas.invalidate();
    }

    pub fn show_level(&self) {
        unsafe {
            let _ = ShowWindow(self.zoom_out, if self.zoomed { SW_SHOW } else { SW_HIDE });
        }
    }

    fn in_scope(&self, i: usize) -> bool {
        let spot = &self.spots[i];
        match &self.focus {
            Some(focus) => spot.column == focus.column && focus.sector.is_none_or(|s| s == spot.sector),
            None => !self.zoomed || Some(spot.region) == self.selected,
        }
    }

    fn scope(&self) -> Vec<usize> {
        (0..self.spots.len()).filter(|&i| self.in_scope(i)).collect()
    }

    fn sector_name(&self, sector: i64) -> &str {
        self.sectors.get(&sector).map_or(UNNAMED, String::as_str)
    }

    fn region_name(&self, region: u8) -> &str {
        self.regions.get(&region).map_or("", String::as_str)
    }

    fn tally<K: Ord + Copy>(&self, key: impl Fn(&Spot) -> K) -> Vec<(K, usize)> {
        let mut counts: BTreeMap<K, usize> = BTreeMap::new();
        for i in self.scope() {
            *counts.entry(key(&self.spots[i])).or_default() += 1;
        }
        let mut rows: Vec<(K, usize)> = counts.into_iter().collect();
        rows.sort_by_key(|&(_, n)| std::cmp::Reverse(n));
        rows
    }

    fn refresh(&mut self) {
        self.show_list();
        self.canvas.invalidate();
    }

    fn show_list(&mut self) {
        self.picked.set(None);
        let count = |n: usize| thousands_i(n as i64);
        let counted = |rows: Vec<(String, usize)>, label: &str| {
            let total = rows.iter().map(|r| r.1).sum();
            let mut cells: Vec<Vec<String>> = rows.into_iter().map(|(name, n)| vec![name, count(n)]).collect();
            cells.push(vec![label.to_string(), count(total)]);
            cells
        };
        let (heading, column, cells, total, listing) = if self.focus.is_some() {
            let away = |i: usize| self.ship.map(|ship| dist(&sites()[i].pos, &ship));
            let mut rows = self.scope();
            rows.sort_by(|&a, &b| {
                away(a).unwrap_or(0.0).total_cmp(&away(b).unwrap_or(0.0)).then_with(|| sites()[a].name().cmp(sites()[b].name()))
            });
            let cells: Vec<Vec<String>> = rows
                .iter()
                .map(|&i| vec![format!("{MARK_INDENT}{}", sites()[i].name()), away(i).map_or(String::new(), light_years)])
                .collect();
            (SITE, DISTANCE, cells, None, Listing::Sites(rows))
        } else if self.zoomed {
            let rows = self.tally(|s| s.sector);
            let cells = counted(rows.iter().map(|&(s, n)| (self.sector_name(s).to_string(), n)).collect(), REGION_TOTAL);
            (SECTOR, COUNT, cells, Some(rows.len()), Listing::Sectors(rows.into_iter().map(|r| r.0).collect()))
        } else {
            let rows = self.tally(|s| s.region);
            let cells = counted(rows.iter().map(|&(r, n)| (self.region_name(r).to_string(), n)).collect(), GALAXY_TOTAL);
            (REGION, COUNT, cells, Some(rows.len()), Listing::Regions(rows.into_iter().map(|r| r.0).collect()))
        };
        self.listing = listing;
        self.table.set_heading(0, heading);
        self.table.set_heading(1, column);
        self.table.show_with_total(&cells, total);
        self.fit_list();
    }

    fn zoom_to(&mut self, region: u8) {
        let Some(bounds) = self.canvas.grid.as_ref().and_then(|g| region_bounds(&g.regions, region)) else { return };
        self.selected = Some(region);
        self.zoomed = true;
        self.focus = None;
        self.canvas.show_bounds(bounds);
        self.show_level();
        self.refresh();
    }

    fn focus_on(&mut self, column: (i64, i64), sector: Option<i64>) {
        self.focus = Some(Focus { column, sector });
        self.canvas.show_bounds(column_bounds(column, column, SECTOR_MARGIN));
        self.refresh();
    }

    pub fn go_out(&mut self) {
        if !self.zoomed {
            return;
        }
        if self.focus.take().is_some()
            && let Some(region) = self.selected
        {
            self.zoom_to(region);
            return;
        }
        self.zoomed = false;
        self.canvas.show_galaxy();
        self.show_level();
        self.refresh();
    }

    fn picked_site(&self) -> Option<usize> {
        match &self.listing {
            Listing::Sites(rows) => rows.get(self.picked.get()?).copied(),
            _ => None,
        }
    }

    fn picked_square(&self) -> Option<(i64, i64)> {
        match &self.listing {
            Listing::Sectors(rows) => rows.get(self.picked.get()?).copied().map(square_of),
            _ => None,
        }
    }

    fn take_pick(&self, row: usize) {
        self.picked.set(Some(row));
        if let Some(site) = self.picked_site() {
            let system = &sites()[site].system;
            if clipboard::copy(system) {
                crate::say!("copied {system} to the clipboard");
            }
        }
        self.canvas.invalidate();
    }

    fn pick_row(&self, row: usize) {
        self.picked.set(Some(row));
        self.table.mark_row(row);
    }

    pub fn picked(&self, lparam: LPARAM) -> LRESULT {
        if let Some(row) = self.table.picked(lparam) {
            self.take_pick(row);
        }
        LRESULT(1)
    }

    pub fn activated(&mut self, lparam: LPARAM) {
        let item = unsafe { &*(lparam.0 as *const NMITEMACTIVATE) }.iItem;
        let Ok(row) = usize::try_from(item) else { return };
        match &self.listing {
            Listing::Regions(rows) => {
                if let Some(&region) = rows.get(row) {
                    self.zoom_to(region);
                }
            }
            Listing::Sectors(rows) => {
                if let Some(&sector) = rows.get(row) {
                    self.focus_on(square_of(sector), Some(sector));
                }
            }
            Listing::Sites(_) => {}
        }
    }

    pub fn custom_draw(&self, lparam: LPARAM) -> LRESULT {
        let Listing::Sites(rows) = &self.listing else { return self.table.custom_draw(lparam) };
        draw_marked_rows(&self.table, lparam, self.dpi, |row| rows.get(row).map(|&i| sites()[i].site as usize))
    }

    fn mark_at(&self, i: usize) -> (i32, i32) {
        let spot = &self.spots[i];
        let (x, y) = self.canvas.to_px(self.canvas.map_rect(), spot.at.0, spot.at.1);
        (x.round() as i32 + spot.shift * self.px(MARK + 1), y.round() as i32)
    }

    fn square_at(&self, x: i32, y: i32) -> Option<(i64, i64)> {
        if !self.zoomed {
            return None;
        }
        let (u, v) = self.canvas.grid_at(self.canvas.map_rect(), x, y)?;
        let span = column_span();
        let square = ((u / span).floor() as i64, (v / span).floor() as i64);
        self.spots.iter().any(|s| s.column == square).then_some(square)
    }

    fn click(&mut self, x: i32, y: i32) {
        if !self.zoomed {
            let region = self.canvas.region_at(x, y);
            if region != self.selected {
                self.selected = region;
                self.canvas.invalidate();
            }
            return;
        }
        let Listing::Sites(rows) = &self.listing else { return };
        let away = |i: usize| {
            let (mx, my) = self.mark_at(i);
            (mx - x).pow(2) + (my - y).pow(2)
        };
        let nearest = rows.iter().map(|&i| away(i)).min().filter(|&d| d <= self.px(PICK_REACH).pow(2));
        let Some(nearest) = nearest else { return };
        let hits: Vec<usize> = (0..rows.len()).filter(|&row| away(rows[row]) == nearest).collect();
        let after = self.picked.get().and_then(|p| hits.iter().position(|&row| row == p)).map_or(0, |at| (at + 1) % hits.len());
        self.table.mark_row(hits[after]);
        self.take_pick(hits[after]);
    }

    fn double_click(&mut self, x: i32, y: i32) {
        if let Some(square) = self.square_at(x, y) {
            if self.focus.as_ref().is_none_or(|f| f.column != square) {
                self.focus_on(square, None);
            }
            return;
        }
        if let Some(region) = self.canvas.region_at(x, y).filter(|&r| !self.zoomed || self.selected != Some(r)) {
            self.zoom_to(region);
        }
    }

    fn mouse_move(&mut self, x: i32, y: i32) {
        self.canvas.track_mouse();
        let hover = self.canvas.region_at(x, y).filter(|_| !self.zoomed);
        let square = self.square_at(x, y).filter(|_| self.focus.is_none());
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
        self.canvas.paint(
            |cache, pixels| Canvas::shade(cache, pixels, self.selected, |i, space| (Some(cache.ids[i]) == self.hover).then(|| tint(space, true, false))),
            |dc, client| self.draw(dc, client),
            |_, _, _| {},
        );
    }

    fn draw(&self, dc: HDC, client: RECT) {
        let r = self.canvas.map_rect();
        self.canvas.draw_landmarks(dc, self.zoomed, |_, _| true);
        unsafe {
            let _ = IntersectClipRect(dc, r.left, r.top, r.right, r.bottom);
        }
        if self.zoomed {
            self.draw_squares(dc, r);
        }
        for &i in &self.paint_order {
            let (x, y) = self.mark_at(i);
            if x >= r.left && x < r.right && y >= r.top && y < r.bottom {
                draw_mark(dc, sites()[i].site as usize, x, y, self.px(MARK));
            }
        }
        if let Some(site) = self.picked_site() {
            let (x, y) = self.mark_at(site);
            draw_mark(dc, sites()[site].site as usize, x, y, self.px(MARK));
            let reach = self.px(MARK + PICK_RING);
            outline(dc, RECT { left: x - reach, right: x + reach + 1, top: y - reach, bottom: y + reach + 1 }, PICK_EDGE, MAP_SELECTED);
        }
        unsafe {
            let _ = SelectClipRgn(dc, None);
        }
        self.draw_titles(dc);
        self.draw_legend(dc, self.canvas.panel(client));
        if let Some(site) = self.picked_site() {
            self.draw_note(dc, &sites()[site]);
        }
    }

    fn draw_squares(&self, dc: HDC, r: RECT) {
        let squares: BTreeSet<(i64, i64)> = self.spots.iter().map(|s| s.column).collect();
        for &square in &squares {
            outline(dc, self.canvas.column_rect(r, square), 1, MAP_SECTOR_GRID);
        }
        for square in [self.hover_square, self.picked_square()].into_iter().flatten() {
            outline(dc, self.canvas.column_rect(r, square), PICK_EDGE, MAP_SELECTED);
        }
    }

    fn draw_titles(&self, dc: HDC) {
        let counted = |n: usize| format!("{} site{}", thousands_i(n as i64), if n == 1 { "" } else { "s" });
        if let Some(focus) = &self.focus {
            let held: BTreeSet<i64> = self.scope().iter().map(|&i| self.spots[i].sector).collect();
            let names: Vec<&str> = focus.sector.map_or_else(|| held.iter().map(|&s| self.sector_name(s)).collect(), |s| vec![self.sector_name(s)]);
            self.canvas.draw_caption(dc, self.line, &[&names.join(", "), &counted(self.scope().len())]);
            return;
        }
        if !self.zoomed {
            let busiest = self.tally(|s| s.region).into_iter().map(|r| r.0);
            let mut order: Vec<u8> = busiest.collect();
            let mut rest: Vec<u8> = self.regions.keys().copied().filter(|id| !order.contains(id)).collect();
            rest.sort_unstable();
            order.extend(rest);
            self.canvas.draw_region_labels(dc, order.iter().map(|&id| (id as usize, self.region_name(id))));
        }
        let shown = if self.zoomed { self.selected } else { self.hover.or(self.selected) };
        if let Some(region) = shown {
            let n = self.spots.iter().filter(|s| s.region == region).count();
            self.canvas.draw_caption(dc, self.line, &[self.region_name(region), &counted(n)]);
        }
    }

    fn draw_legend(&self, dc: HDC, r: RECT) {
        let counts = type_counts(self.scope().into_iter().map(|i| &sites()[i]));
        for (i, (&site, n)) in SITE_TYPES.iter().zip(counts).enumerate() {
            let top = r.bottom - self.legend_height() + i as i32 * self.line;
            let row = RECT { left: r.left, right: r.right, top, bottom: top + self.line };
            draw_key(dc, self.canvas.font, self.dpi, row, site as usize, site.title(), &thousands_i(n as i64));
        }
    }

    fn draw_note(&self, dc: HDC, site: &Site) {
        let title = format!("{}: {}", site.site.title(), site.name());
        let mut lines = vec![format!("{} codex report{}, last {}", thousands_i(site.reports), if site.reports == 1 { "" } else { "s" }, site.last_reported)];
        lines.extend(site.kinds.chunks(KINDS_PER_LINE).map(|pair| pair.join(", ")));
        self.canvas.draw_note(dc, self.line, &title, &lines);
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let (x, y) = point(lparam);
    let handled = match msg {
        WM_ERASEBKGND => return LRESULT(1),
        WM_PAINT => main_window::with_aliens(hwnd, |p| p.paint()),
        WM_MOUSEMOVE => main_window::with_aliens(hwnd, |p| p.mouse_move(x, y)),
        WM_MOUSELEAVE => main_window::with_aliens(hwnd, |p| p.mouse_leave()),
        WM_LBUTTONDOWN => main_window::with_aliens(hwnd, |p| p.click(x, y)),
        WM_LBUTTONDBLCLK => main_window::with_aliens(hwnd, |p| p.double_click(x, y)),
        WM_RBUTTONUP => main_window::with_aliens(hwnd, |p| p.go_out()),
        _ => None,
    };
    match handled {
        Some(()) => LRESULT(0),
        None => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_systems_types_stand_side_by_side_around_it() {
        let placed = spots(sites());
        let mut shifts: BTreeMap<&str, BTreeSet<i32>> = BTreeMap::new();
        for (s, spot) in sites().iter().zip(&placed) {
            shifts.entry(&s.system).or_default().insert(spot.shift);
        }
        assert!(shifts.values().all(|v| v.iter().sum::<i32>() == 0));
        assert!(shifts.values().any(|v| v.len() == 2));
    }

    #[test]
    fn the_legend_counts_every_site_once() {
        assert_eq!(type_counts(sites().iter()).iter().sum::<usize>(), sites().len());
    }
}
