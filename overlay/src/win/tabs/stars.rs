use std::cell::{Cell, RefCell};

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT};
use windows::Win32::Graphics::Gdi::{HFONT, MapWindowPoints};
use windows::Win32::UI::Controls::{NM_CUSTOMDRAW, NMHDR};
use windows::Win32::UI::WindowsAndMessaging::{
    CB_ADDSTRING, CB_GETCURSEL, CB_RESETCONTENT, CB_SETCURSEL, CB_SETEDITSEL, CB_SHOWDROPDOWN, CBN_EDITCHANGE, CBN_SELCHANGE, CBN_SELENDOK,
    CBS_AUTOHSCROLL, CBS_DROPDOWN, CBS_DROPDOWNLIST, BN_CLICKED, GetWindowRect, IDC_ARROW, IsChild, LoadCursorW, SW_HIDE, SW_SHOW, SetCursor, SetTimer,
    ShowWindow, WINDOW_EX_STYLE, WINDOW_STYLE, WM_SETFONT, WS_TABSTOP, WS_VSCROLL,
};
use windows::core::w;

use crate::codex_map::Catalogue;
use crate::database::{RegionExpected, SectorView};
use crate::kinds::KINDS;
use crate::row::Row;
use crate::say;
use crate::table::{light_years, thousands_i};
use crate::win::clipboard;
use crate::win::main_window::{self, CHECK_HEIGHT, COMBO_DROP, FLASH_MS, GAP, UiAsk, ask_codex, place, push_ask, send, wide, window_text};
use crate::win::tabs::shared::canvas::MapLayout;
use crate::win::tabs::shared::codex_page::CodexPage;
use crate::win::tabs::shared::expected_table::{ExpectedTable, fitted_height, hold, list_height, redraw, stretch_first_column, summed};
use crate::win::tabs::shared::map::{MapClick, MapView};
use crate::win::tabs::shared::page::{PageLayout, ZOOM_OUT, button, child, darken, is, raise, set_text};
use crate::win::tabs::shared::read_only_table::ReadOnlyTable;
use crate::win::tabs::shared::sector_systems::SectorSystemsTable;

const SECTOR_ROWS: usize = 20;
const CONFIRMED_ROWS: usize = 6;
const SQUARE_TOTAL: &str = "Square total";
const NO_SECTORS: &str = "<none>";
const SECTOR_HEADING: &str = "Sector";
const REGION_HEADING: &str = "Region";
const GALAXY_TOTAL: &str = "Galaxy total";
const SECTOR_ZERO: f64 = 0.05;
const COMBO_WIDTH: i32 = 220;
const CAPTION_HEIGHT: i32 = CHECK_HEIGHT;
const SEARCH_ICON_WIDTH: i32 = 24;
const SEARCH_DROP: i32 = 360;
const SEARCH_MATCHES: usize = 200;
const SECTOR_SYSTEMS_LIMIT: i64 = 20;
const MISSING_STARS: &str = "Missing from my codex";

pub struct StarsTab {
    parent: HWND,
    pub map: MapView,
    pub types: CodexPage,
    pub zoom_out: HWND,
    combo: HWND,
    search: HWND,
    sectors: ExpectedTable,
    systems: SectorSystemsTable,
    confirmed: ReadOnlyTable,
    names: Vec<String>,
    matches: Vec<String>,
    confirmed_systems: Vec<String>,
    confirmed_scope: RefCell<Option<ConfirmedScope>>,
    table_box: (i32, i32, i32, i32),
    square: bool,
    missing: bool,
    on_screen: Cell<bool>,
    dpi: i32,
}

fn confirmed_heading(kind: usize) -> String {
    format!("Confirmed {}", KINDS[kind].name)
}

fn matching(names: &[String], typed: &str) -> Vec<String> {
    let needle = typed.trim().to_lowercase();
    if needle.is_empty() {
        return Vec::new();
    }
    let lower: Vec<String> = names.iter().map(|n| n.to_lowercase()).collect();
    let prefix = names.iter().zip(&lower).filter(|(_, l)| l.starts_with(&needle));
    let inside = names.iter().zip(&lower).filter(|(_, l)| !l.starts_with(&needle) && l.contains(&needle));
    prefix.chain(inside).map(|(n, _)| n.clone()).take(SEARCH_MATCHES).collect()
}

type ConfirmedScope = (&'static str, Option<i64>, Option<String>);

impl StarsTab {
    pub fn create(parent: HWND, instance: HINSTANCE) -> Result<StarsTab, String> {
        let mut sectors = ExpectedTable::create(parent, instance, SECTOR_HEADING, 0, 1)?;
        sectors.set_empty_label(NO_SECTORS);
        let map = MapView::create(parent, instance)?;
        let types = CodexPage::create(parent, instance, Catalogue::Stars, &[])?;
        let systems = SectorSystemsTable::create(parent, instance)?;
        let zoom_out = button(parent, instance, ZOOM_OUT)?;
        let confirmed = ReadOnlyTable::create(parent, instance, &[(confirmed_heading(0), false), ("Ly".to_string(), true)])?;
        let dropdown = |style: i32| child(parent, instance, w!("COMBOBOX"), WINDOW_EX_STYLE::default(), WS_TABSTOP | WS_VSCROLL | WINDOW_STYLE(style as u32), "");
        let search = dropdown(CBS_DROPDOWN | CBS_AUTOHSCROLL)?;
        let combo = dropdown(CBS_DROPDOWNLIST)?;
        for title in KINDS.iter().map(|k| k.title()).chain([MISSING_STARS.to_string()]) {
            let title = wide(&title);
            send(combo, CB_ADDSTRING, 0, title.as_ptr() as isize);
        }
        send(combo, CB_SETCURSEL, 0, 0);
        [search, combo].into_iter().for_each(darken);
        [zoom_out, combo, sectors.list, search, systems.list, confirmed.list].into_iter().for_each(raise);
        Ok(StarsTab {
            parent,
            map,
            types,
            zoom_out,
            combo,
            search,
            sectors,
            systems,
            confirmed,
            names: Vec::new(),
            matches: Vec::new(),
            confirmed_systems: Vec::new(),
            confirmed_scope: RefCell::new(None),
            table_box: (0, 0, 0, 0),
            square: false,
            missing: false,
            on_screen: Cell::new(false),
            dpi: 96,
        })
    }

    pub fn controls(&self) -> Vec<HWND> {
        let own = [self.combo, self.zoom_out, self.search, self.map.canvas.hwnd, self.sectors.list, self.systems.list, self.confirmed.list];
        own.into_iter().chain(self.types.controls()).collect()
    }

    pub fn set_fonts(&mut self, font: HFONT, small: HFONT) {
        for control in [self.combo, self.zoom_out, self.search, self.sectors.list, self.systems.list, self.confirmed.list] {
            send(control, WM_SETFONT, font.0 as usize, 1);
        }
        self.confirmed.autosize();
        self.sectors.autosize();
        self.systems.autosize();
        self.map.canvas.set_fonts(font, small);
        self.types.set_fonts(font, small);
    }

    pub fn layout(&mut self, l: &PageLayout) {
        self.dpi = l.dpi;
        let page = l.page;
        let table_w = l.list_w;
        let table_top = page.top + l.px(main_window::MAP_BAND + GAP);
        let table_left = page.right - l.gap - table_w;
        let table_h = (self.sectors.height_for(SECTOR_ROWS + 1) + l.px(4)).min(page.bottom - table_top);
        let search_w = (table_w - l.px(SEARCH_ICON_WIDTH)).max(0);
        place(self.map.canvas.hwnd, page.left, page.top, page.right - page.left, page.bottom - page.top);
        place(self.combo, page.left + l.gap, page.top + l.px(5), l.px(COMBO_WIDTH), l.px(COMBO_DROP));
        place(self.zoom_out, page.left + l.gap, table_top, l.button_w, l.px(CHECK_HEIGHT + 4));
        place(self.search, table_left + table_w - search_w, page.top + l.px(5), search_w, l.px(SEARCH_DROP));
        place(self.sectors.list, table_left, table_top, table_w, table_h);
        self.map.canvas.set_layout(MapLayout {
            top: l.band,
            right: table_w + 2 * l.gap,
            pad: l.gap,
            inset: l.px(GAP * 2 + CHECK_HEIGHT + 4),
            search: RECT { left: table_left - page.left, ..self.search_box_on_map() },
        });
        place(self.systems.list, table_left, table_top, table_w, table_h);
        self.table_box = (table_left, table_top, table_w, (page.bottom - l.gap - table_top).max(0));
        self.types.layout(l);
        self.fit_tables();
    }

    pub fn set_on_screen(&self, on: bool) {
        self.on_screen.set(on);
        if !on {
            return;
        }
        push_ask(UiAsk::MapRegions);
        push_ask(UiAsk::MapConfirmed);
        self.confirmed_scope.replace(None);
        self.check_confirmed();
        if self.names.is_empty() {
            push_ask(UiAsk::SectorNames);
        }
    }

    pub fn shows_types(&self) -> bool {
        self.missing
    }

    pub fn show_regions(&mut self, rows: &[RegionExpected]) {
        self.map.show_regions(rows);
        if self.galaxy_level() {
            self.show_galaxy();
        }
    }

    pub fn show_names(&mut self, names: Vec<String>) {
        self.names = names;
    }

    pub fn show_sectors(&mut self, mut rows: Vec<RegionExpected>) {
        if self.square {
            return;
        }
        let kind = self.map.kind();
        rows.retain(|r| r.p[kind] >= SECTOR_ZERO);
        let total = self.map.selected_total();
        self.sectors.set_name_heading(SECTOR_HEADING);
        self.sectors.show_by_kind(rows, total, kind);
        self.fit_tables();
    }

    pub fn show_confirmed_kind(&mut self, rows: &[Row]) {
        let total = rows.first().map_or(Some(0), |r| r.kind_count);
        let mut cells: Vec<Vec<String>> =
            rows.iter().map(|r| vec![r.system.clone().unwrap_or_default(), r.dist_ly.map(light_years).unwrap_or_default()]).collect();
        let total_at = total.map(|t| {
            cells.push(vec!["Total".to_string(), thousands_i(t)]);
            cells.len() - 1
        });
        self.confirmed_systems = rows.iter().map(|r| r.system.clone().unwrap_or_default()).collect();
        self.confirmed.show_with_total(&cells, total_at);
        self.fit_tables();
    }

    pub fn map_clicked(&mut self, click: MapClick) {
        match click {
            MapClick::Region(region_id) => self.ask_sectors(Some(region_id)),
            MapClick::Zoom(region_id) => self.zoom_to(region_id),
            MapClick::Sector(sector) => self.sector_clicked(sector),
            MapClick::Square(rows) => self.show_square(rows),
            MapClick::ZoomOut => self.zoom_out(),
            MapClick::Unnamed => say!("no sector in the model is named for this cell"),
        }
    }

    pub fn command(&mut self, code: u32, from: isize) {
        match code {
            CBN_EDITCHANGE if is(self.search, from) => self.search_changed(),
            CBN_SELENDOK if is(self.search, from) => self.search_picked(),
            CBN_SELCHANGE if is(self.combo, from) => self.kind_changed(),
            BN_CLICKED if is(self.zoom_out, from) => self.zoom_out(),
            _ => {}
        }
    }

    pub fn owns_edit(&self, edit: HWND) -> bool {
        unsafe { IsChild(self.search, edit) }.as_bool()
    }

    pub fn end_flash(&mut self) {
        self.sectors.end_flash();
    }

    pub fn sort_by(&mut self, list: HWND, column: usize) {
        if self.sectors.list == list {
            self.sectors.sort_by(column);
        }
    }

    pub fn activated(&mut self, list: HWND, lparam: LPARAM) {
        if self.sectors.list != list {
            return;
        }
        let Some(name) = self.sectors.activated(lparam) else { return };
        match self.galaxy_level().then(|| self.map.region_named(&name)) {
            Some(Some(region_id)) => self.zoom_to(region_id),
            Some(None) => {}
            None => self.ask_sector_view(name, true),
        }
    }

    pub fn list_changed(&self, header: &NMHDR, lparam: LPARAM) -> Option<LRESULT> {
        let drawing = header.code == NM_CUSTOMDRAW;
        let list = header.hwndFrom;
        if list == self.systems.list {
            return Some(if drawing { self.systems.custom_draw(lparam) } else { self.systems.select(lparam) });
        }
        if list == self.confirmed.list {
            return Some(if drawing { self.confirmed.custom_draw(lparam) } else { self.confirmed_picked(lparam) });
        }
        if list != self.sectors.list {
            return None;
        }
        Some(match (drawing, self.galaxy_level()) {
            (true, _) => self.sectors.custom_draw(lparam),
            (false, true) => self.sectors.refuse_selection(lparam),
            (false, false) => self.sector_picked(lparam),
        })
    }

    fn sector_picked(&self, lparam: LPARAM) -> LRESULT {
        if let Some(sector) = self.sectors.pick(lparam) {
            let kind = &KINDS[self.map.kind()];
            push_ask(UiAsk::SectorBest { sector, column: kind.column, kind: kind.name });
            unsafe { SetTimer(Some(self.parent), main_window::FLASH_TIMER, FLASH_MS, None) };
        }
        LRESULT(1)
    }

    fn confirmed_picked(&self, lparam: LPARAM) -> LRESULT {
        if let Some(system) = self.confirmed.picked(lparam).and_then(|i| self.confirmed_systems.get(i)).filter(|s| !s.is_empty())
            && clipboard::copy(system)
        {
            say!("copied {system} to the clipboard");
        }
        LRESULT(1)
    }

    pub fn show_mode(&self) {
        let show = |on: bool| if on { SW_SHOW } else { SW_HIDE };
        for control in self.types.controls() {
            unsafe {
                let _ = ShowWindow(control, show(self.missing));
            }
        }
        for control in [self.search, self.map.canvas.hwnd, self.confirmed.list] {
            unsafe {
                let _ = ShowWindow(control, show(!self.missing));
            }
        }
        self.show_level();
    }

    fn show_level(&self) {
        self.check_confirmed();
        let zoomed = self.map.zoomed_region().is_some();
        let on_map = self.on_screen.get() && !self.missing;
        let shown = |on: bool| if on && on_map { SW_SHOW } else { SW_HIDE };
        unsafe {
            let _ = ShowWindow(self.sectors.list, shown(!zoomed || self.square));
            let _ = ShowWindow(self.systems.list, shown(zoomed && !self.square));
            let _ = ShowWindow(self.zoom_out, shown(zoomed));
        }
    }

    fn zoom_to(&mut self, region_id: i64) {
        if !self.map.zoom_to(region_id) {
            return;
        }
        self.square = false;
        self.systems.clear();
        self.fit_tables();
        push_ask(UiAsk::RegionSectors { region_id });
        self.ask_sectors(Some(region_id));
        self.show_level();
    }

    fn galaxy_level(&self) -> bool {
        self.map.zoomed_region().is_none() && self.map.selected_region().is_none() && !self.square
    }

    fn show_galaxy(&mut self) {
        let rows = self.map.region_rows();
        if rows.is_empty() {
            return;
        }
        let total = summed(GALAXY_TOTAL, &rows);
        self.sectors.set_name_heading(REGION_HEADING);
        self.sectors.show_by_kind(rows, Some(total), self.map.kind());
        self.fit_tables();
    }

    fn show_square(&mut self, rows: Vec<RegionExpected>) {
        let total = summed(SQUARE_TOTAL, &rows);
        self.square = true;
        self.sectors.show_by_kind(rows, Some(total), self.map.kind());
        self.show_level();
        self.fit_tables();
    }

    fn fit_tables(&mut self) {
        let (x, y, w, most) = self.table_box;
        let px = |v: i32| v * self.dpi / 96;
        let gap = px(GAP);
        let shown = if self.map.zoomed_region().is_some() && !self.square { self.systems.list } else { self.sectors.list };
        let confirmed_h = list_height(self.confirmed.list, CONFIRMED_ROWS);
        let reserved = gap + confirmed_h;
        let lists = [self.sectors.list, self.systems.list, self.confirmed.list];
        for list in lists {
            hold(list);
        }
        for list in [self.sectors.list, self.systems.list] {
            let h = fitted_height(list).min(self.sectors.height_for(SECTOR_ROWS + 1) + px(4)).min(most - reserved).max(0);
            place(list, x, y, w, h);
            if list != shown {
                continue;
            }
            self.map.set_caption_line(px(CAPTION_HEIGHT));
            let below = y + h + gap;
            place(self.confirmed.list, x, below, w, confirmed_h);
        }
        stretch_first_column(self.confirmed.list, 2);
        self.sectors.autosize();
        self.systems.autosize();
        for list in lists {
            redraw(list);
        }
    }

    fn zoom_out(&mut self) {
        if self.map.zoom_out() {
            if self.square {
                self.square = false;
                self.ask_sectors(self.map.selected_region());
            }
            self.show_level();
            self.fit_tables();
        }
    }

    fn ask_sector_view(&self, sector: String, locate: bool) {
        let column = KINDS[self.map.kind()].column;
        push_ask(UiAsk::SectorView { sector, column, limit: SECTOR_SYSTEMS_LIMIT, locate });
    }

    fn sector_clicked(&self, sector: String) {
        let kind = &KINDS[self.map.kind()];
        self.ask_sector_view(sector.clone(), false);
        push_ask(UiAsk::SectorBest { sector, column: kind.column, kind: kind.name });
    }

    pub fn show_sector_view(&mut self, view: SectorView, locate: bool) {
        if locate {
            let (x0, z0, x1, z1) = view.cells;
            let region = view.region_id.or_else(|| self.map.region_at_cells((x0 + x1) / 2.0, (z0 + z1) / 2.0));
            match region {
                Some(r) if self.map.zoomed_region() != Some(r) => self.zoom_to(r),
                Some(_) => {}
                None => {
                    say!("{}: it lies in no region of the map", view.sector);
                    return;
                }
            }
        }
        if self.map.zoomed_region().is_none() {
            if locate {
                say!("{}: the map has not loaded yet", view.sector);
            }
            return;
        }
        self.square = false;
        self.systems.show(&view.systems, &view.sector, view.expected, view.listed);
        self.show_level();
        self.fit_tables();
        self.map.pick_sector(&view.sector, (view.sector_id < 0).then_some(view.cells));
        self.check_confirmed();
    }

    pub fn check_confirmed(&self) {
        let sector = self.map.focused().then(|| self.map.picked_sector()).flatten();
        let region = if sector.is_some() { None } else { self.map.zoomed_region() };
        let scope = (self.map.key(), region, sector);
        if self.confirmed_scope.borrow().as_ref() == Some(&scope) {
            return;
        }
        let (kind, region, sector) = scope.clone();
        self.confirmed_scope.replace(Some(scope));
        push_ask(UiAsk::ConfirmedKind { kind, region, sector });
    }

    fn kind_changed(&mut self) {
        let Ok(kind) = usize::try_from(send(self.combo, CB_GETCURSEL, 0, 0)) else { return };
        self.missing = kind == KINDS.len();
        self.show_mode();
        if self.missing {
            self.types.show_level();
            ask_codex(&self.types);
            return;
        }
        self.map.set_kind(kind);
        self.sectors.set_kind(kind);
        self.confirmed.set_heading(0, &confirmed_heading(kind));
        self.fit_tables();
        self.check_confirmed();
        self.ask_sectors(self.map.selected_region());
        if let Some(sector) = self.map.picked_sector() {
            self.ask_sector_view(sector, false);
        }
    }

    fn ask_sectors(&self, region_id: Option<i64>) {
        if let Some(region_id) = region_id {
            let column = KINDS[self.map.kind()].column;
            push_ask(UiAsk::Sectors { region_id, column, limit: SECTOR_ROWS as i64 });
        }
    }

    fn search_changed(&mut self) {
        let typed = window_text(self.search);
        self.matches = matching(&self.names, &typed);
        send(self.search, CB_RESETCONTENT, 0, 0);
        for name in &self.matches {
            let item = wide(name);
            send(self.search, CB_ADDSTRING, 0, item.as_ptr() as isize);
        }
        send(self.search, CB_SHOWDROPDOWN, usize::from(!self.matches.is_empty()), 0);
        set_text(self.search, &typed);
        let end = typed.encode_utf16().count() as isize;
        unsafe {
            SetCursor(LoadCursorW(None, IDC_ARROW).ok());
        }
        send(self.search, CB_SETEDITSEL, 0, end | end << 16);
    }

    fn search_picked(&mut self) {
        let selected = send(self.search, CB_GETCURSEL, 0, 0);
        let typed = window_text(self.search);
        let picked = usize::try_from(selected)
            .ok()
            .and_then(|i| self.matches.get(i).cloned())
            .or_else(|| self.names.iter().find(|n| n.eq_ignore_ascii_case(typed.trim())).cloned())
            .or_else(|| self.matches.first().cloned());
        let Some(sector) = picked else { return };
        set_text(self.search, &sector);
        self.ask_sector_view(sector, true);
    }

    fn search_box_on_map(&self) -> RECT {
        let mut r = RECT::default();
        unsafe {
            let _ = GetWindowRect(self.search, &mut r);
            let mut corners = [POINT { x: r.left, y: r.top }, POINT { x: r.right, y: r.bottom }];
            MapWindowPoints(None, Some(self.map.canvas.hwnd), &mut corners);
            RECT { left: corners[0].x, top: corners[0].y, right: corners[1].x, bottom: corners[1].y }
        }
    }
}
