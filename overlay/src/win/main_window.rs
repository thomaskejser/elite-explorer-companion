use std::cell::RefCell;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    MapWindowPoints,
    GetMonitorInfoW, MONITOR_DEFAULTTOPRIMARY, MONITORINFO, MonitorFromWindow, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, COLOR_BTNFACE, CreateFontW, DEFAULT_CHARSET, DeleteObject, FF_DONTCARE,
    FF_MODERN, FIXED_PITCH, FW_NORMAL, HBRUSH, HDC, HFONT, HGDIOBJ, OUT_DEFAULT_PRECIS, VARIABLE_PITCH, CreateSolidBrush,
    SetBkColor, SetTextColor, DT_CENTER, DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER, DrawTextW, InvalidateRect, SetBkMode,
    SelectObject, TRANSPARENT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{
    EM_GETFIRSTVISIBLELINE, EM_GETSEL, EM_LINEFROMCHAR, EM_LINEINDEX, EM_LINESCROLL, EM_REPLACESEL, EM_SETLIMITTEXT,
    EM_SETSEL, ICC_BAR_CLASSES, ICC_LISTVIEW_CLASSES, ICC_STANDARD_CLASSES, ICC_TAB_CLASSES, INITCOMMONCONTROLSEX,
    DRAWITEMSTRUCT, InitCommonControlsEx, LVN_COLUMNCLICK, ODS_DISABLED, ODS_SELECTED, LVN_ITEMCHANGING, NM_CUSTOMDRAW, NM_DBLCLK, NMHDR, NMLISTVIEW, SetWindowTheme,
    TCIF_TEXT, TCITEMW, TCM_ADJUSTRECT, TCM_GETCURSEL, TCM_INSERTITEMW, TCN_SELCHANGE, WC_TABCONTROLW,
    TBM_SETPAGESIZE, TBM_SETPOS, TBM_SETRANGEMAX, TBM_SETRANGEMIN, TBS_NOTICKS, TB_THUMBTRACK, TRACKBAR_CLASSW,
};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows::Win32::UI::WindowsAndMessaging::{
    BM_GETCHECK, BM_SETCHECK, BN_CLICKED, BS_AUTOCHECKBOX, BS_OWNERDRAW, CB_ADDSTRING, CB_GETCURSEL, CB_RESETCONTENT, CB_SETCURSEL, CB_SETEDITSEL,
    CB_SHOWDROPDOWN, CBN_EDITCHANGE, CBN_SELCHANGE, CBN_SELENDOK, CBS_AUTOHSCROLL, CBS_DROPDOWN, CBS_DROPDOWNLIST, CW_USEDEFAULT,
    GetWindowTextLengthW, GetWindowTextW, IsIconic, SetCursor, CreateWindowExW, HWND_BOTTOM, HWND_TOP,
    DefWindowProcW, ES_AUTOHSCROLL, ES_AUTOVSCROLL, ES_MULTILINE, ES_NOHIDESEL, ES_READONLY, GetClientRect, GetScrollInfo,
    GetSystemMetrics, HICON, IDC_ARROW, IMAGE_ICON, KillTimer, LR_DEFAULTCOLOR, LoadCursorW, LoadImageW,
    PostQuitMessage, RegisterClassExW, SB_VERT, SCROLLINFO, SIF_ALL, SM_CXICON, SM_CXSMICON, SW_HIDE, SW_SHOW,
    SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SYSTEM_METRICS_INDEX, SendMessageW, SetTimer,
    GetWindowRect, IsChild, SetWindowPos, SetWindowTextW, ShowWindow, WINDOW_EX_STYLE, WINDOW_STYLE, WM_COMMAND, WM_CTLCOLOREDIT, WM_CTLCOLORSTATIC, WM_DESTROY, WM_DRAWITEM, WM_DPICHANGED, WM_HSCROLL, WM_NOTIFY,
    WM_SETFONT, WM_SIZE, WM_TIMER, WNDCLASSEXW, WS_CHILD, WS_CLIPCHILDREN, WS_CLIPSIBLINGS, WS_EX_CLIENTEDGE,
    WS_OVERLAPPEDWINDOW, WS_TABSTOP, WS_VISIBLE, WS_VSCROLL,
};
use windows::core::{PCWSTR, PWSTR, w};

use crate::codex_map::{self, CATALOGUES, Catalogue};
use crate::database::{MapGrid, OutcomeRow, RegionExpected, SectorView, Stats, SiteRow};
use crate::market::Quotes;
use crate::kinds::KINDS;
use crate::row::Row;
use crate::table::{light_years, thousands_i};
use crate::say;
use crate::theme::{BUTTON_OFF_TEXT, FLASH_TEXT, HEADER_BG, HEADER_LINE, HEADER_TEXT, MINIMAP_SHIP_STEP_MS, TABLE_FLASH, TABLE_ROW, TABLE_TEXT};
use crate::win::aliens_page::AliensPage;
use crate::win::canvas::{Canvas, CarrierMark, MapLayout};
use crate::win::carrier_card::{CarrierCard, Section};
use crate::win::codex_page::CodexPage;
use crate::win::exobio_page::{ExobioPage, PageLayout};
use crate::win::expected_table::{ExpectedTable, colorref, fill, fitted_height, hold, list_height, redraw, stretch_first_column, summed};
use crate::win::map::{MapClick, MapView};
use crate::win::sector_systems::SectorSystemsTable;
use crate::win::settings::{KeyBindings, ReadOnlyTable, outcome_table, show_outcome_summary};
use crate::win::legend::LegendView;
use crate::win::stats::StatsView;
use crate::win::sites::SiteTable;

pub const TITLE: &str = "Explorers Companion";

const LOG_TIMER: usize = 1;
const LOG_POLL_MS: u32 = 250;
const FLASH_TIMER: usize = 2;
const FLASH_MS: u32 = 350;
const ROUTE_FLASH_TIMER: usize = 3;
const SHIP_TIMER: usize = 4;
const LOG_BACKLOG_BYTES: u64 = 512 << 10;
const LOG_MAX_CHARS: usize = 2 << 20;
const LOG_KEEP_CHARS: usize = 1 << 20;

const STARS_TAB: usize = 0;
const EXOBIO_TAB: usize = 1;
const ALIENS_TAB: usize = 2;
const POI_TAB: usize = 3;
const GEOLOGY_TAB: usize = 4;
const BODIES_TAB: usize = 5;
const ENGINEERS_TAB: usize = 6;
const CARRIER_TAB: usize = 7;
const STATS_TAB: usize = 8;
const LEGEND_TAB: usize = 9;
const SETTINGS_TAB: usize = 10;
const LOG_TAB: usize = 11;
const TAB_NAMES: [&str; 12] = ["Stars", "Exobiology", "Aliens", "POI", "Geology", "Bodies", "Engineers", "Carrier", "Stats", "Legend", "Settings", "Log"];
const KEYS_PAGE: usize = 1;
const SETTINGS_PAGE_NAMES: [&str; 5] = ["General", "Keybinds", "Mini Map", "Tour", "Publish"];
const KEY_LABEL_WIDTH: i32 = 440;
const KEY_BUTTON_WIDTH: i32 = 220;
const KEY_ROW: i32 = 30;
const APP_ICON: u16 = 1;

const SECTOR_ROWS: usize = 20;
const CONFIRMED_ROWS: usize = 6;
const SQUARE_TOTAL: &str = "Square total";
const MAP_BAND: i32 = 34;
const SECTOR_WIDTH: i32 = 360;
const NO_SECTORS: &str = "<none>";
const SECTOR_HEADING: &str = "Sector";
const REGION_HEADING: &str = "Region";
const GALAXY_TOTAL: &str = "Galaxy total";
const SECTOR_ZERO: f64 = 0.05;
const COMBO_WIDTH: i32 = 220;
const COMBO_DROP: i32 = 220;
const CHECK_HEIGHT: i32 = 22;
const CAPTION_HEIGHT: i32 = CHECK_HEIGHT;
const FSS_WIDTH_CAPTION: i32 = 320;
const FSS_WIDTH_SLIDER: i32 = 600;
const FSS_WIDTH_PAGE: usize = 10;
const TBM_GETPOS: u32 = 0x0400;
const PREF_CHECKS: [&str; 5] = [
    "Play sounds",
    "Drive the VKB throttle lights",
    "Global navigation keys",
    "Show the HUD when Elite is not in front",
    "Drag panes with the mouse",
];
const PREF_CHECK_WIDTH: i32 = 270;
const PREF_COLUMNS: i32 = 3;
const SIZE_LABEL: &str = "HUD size (100% fits the game window)";
const OPACITY_LABEL: &str = "HUD opacity";
const DSS_LABEL: &str = "List bodies worth mapping from";
const ROUTE_WIDTH_LABEL: &str = "Travel line width (share of the screen)";
const PREF_LABEL_WIDTH: i32 = 250;
const MAP_KINDS_LABEL: &str = "Dots on the galaxy map's mini map";
const TOUR_KINDS_LABEL: &str = "Destinations in the tour";
const TOUR_HELP: &str = "The tour key (SHIFT+T unless rebound on the Keybinds page) plans the shortest route from where you are through every unvisited system within 1,000 Ly holding a ticked kind. A kind counts once you have seen the system's arrival star in a route plot or a jump target and nobody has scanned the system yet; points of interest come from the community's lists. The tour heads the galaxy map's right-hand tables, its first stop is copied to the clipboard, and each arrival at a stop copies the next. Press the key again to clear it. A change here applies to the next tour you plan, not to the one you are flying.";
const TOUR_HELP_LINES: i32 = 6;
const PREF_COMBO_WIDTH: i32 = 90;
const PUBLISH_EDSM: &str = "Publish the systems I discovered to EDSM when I sell their data at Universal Cartographics";
const PUBLISH_NEUTRONS: &str = "Publish every neutron star I scan to Spansh, sold or not";
const PUBLISH_CHECK_WIDTH: i32 = 620;
const EDSM_NAME_LABEL: &str = "EDSM commander name";
const EDSM_KEY_LABEL: &str = "EDSM API key";
const PUBLISH_FIELD_WIDTH: i32 = 360;
const PUBLISH_HELP: &str = "EDSM: on each sale the overlay looks up every sold system in your journals and sends only those whose arrival star you were the first to scan: the jump there and the scans made there, never the rest of your route. Your API key is on edsm.net under Settings, API key. Spansh takes no uploads of its own: a neutron star goes to EDDN, the public feed that Spansh, EDSM, Inara and the data dumps all read, the moment you scan it, under an anonymous id. Nothing is sent from a Legacy or beta game.";
const PUBLISH_HELP_LINES: i32 = 5;
const EN_KILLFOCUS: u32 = 0x0200;
const ES_PASSWORD: u32 = 0x0020;
const ROUTE_WIDTH: i32 = 130;
const ZOOM_OUT: &str = "Zoom out";
const ZOOM_WIDTH: i32 = 90;
const SEARCH_ICON_WIDTH: i32 = 24;
const PLOT_CARRIER: &str = "Plot carrier route";
const CARRIER_BUTTONS: [(&str, &str); 2] = [("To Shinrarta", "Shinrarta Dezhra"), ("To Colonia", "Colonia")];
const GAP: i32 = 8;
const SEARCH_WIDTH: i32 = 280;
const SEARCH_DROP: i32 = 360;
const SEARCH_MATCHES: usize = 200;
const SECTOR_SYSTEMS_LIMIT: i64 = 20;
const MISSING_STARS: &str = "Missing from my codex";

pub enum UiAsk {
    Prefs(crate::prefs::Prefs),
    EdsmAccount { commander: String, key: String },
    FssWidth { permille: u32, save: bool },
    MapRegions,
    RegionSectors { region_id: i64 },
    MapGrid,
    MapConfirmed,
    GreenGiants,
    MapCarriers,
    ConfirmedKind { kind: &'static str, region: Option<i64>, sector: Option<String> },
    Stats,
    CodexKinds { catalogue: Catalogue },
    CodexSites { catalogue: Catalogue, region: u8 },
    ExobioCodex,
    Engineers,
    Carrier,
    CarrierRoute { destination: String },
    Outcomes,
    Sectors { region_id: i64, column: &'static str, limit: i64 },
    SectorBest { sector: String, column: &'static str, kind: &'static str },
    SectorNames,
    SectorCells,
    SectorView { sector: String, column: &'static str, limit: i64, locate: bool },
}

thread_local! {
    static MAIN: RefCell<Option<MainWindow>> = const { RefCell::new(None) };
    static ASKS: RefCell<Vec<UiAsk>> = RefCell::new(vec![UiAsk::MapRegions, UiAsk::MapGrid, UiAsk::MapConfirmed, UiAsk::MapCarriers, UiAsk::Outcomes]);
}

fn pref_flags(p: &crate::prefs::Prefs) -> [bool; 5] {
    [p.sound, p.lights, p.hotkeys, p.always_visible, p.draggable]
}

pub fn take_asks() -> Vec<UiAsk> {
    ASKS.with(|q| std::mem::take(&mut *q.borrow_mut()))
}

fn push_ask(ask: UiAsk) {
    ASKS.with(|q| q.borrow_mut().push(ask));
}

pub(super) fn ask_codex(page: &CodexPage) {
    if page.is_green() {
        push_ask(UiAsk::GreenGiants);
        return;
    }
    push_ask(UiAsk::CodexKinds { catalogue: page.catalogue });
    if let Some(region) = page.open_region() {
        ask_codex_sites(page.catalogue, region);
    }
}

pub(super) fn ask_codex_sites(catalogue: Catalogue, region: u8) {
    push_ask(UiAsk::CodexSites { catalogue, region });
}

pub(super) fn plot_carrier_to(system: String) {
    push_ask(UiAsk::CarrierRoute { destination: system });
}

pub fn show_map_regions(rows: Vec<RegionExpected>) {
    with_main(|m| {
        m.map.show_regions(&rows);
        m.aliens.show_regions(rows.iter().filter_map(|r| Some((u8::try_from(r.id?).ok()?, r.region.clone()))));
        if m.galaxy_level() {
            m.show_galaxy();
        }
    });
}

pub fn show_region_sectors(region_id: i64, rows: Vec<RegionExpected>, galaxy: [f64; KINDS.len()]) {
    with_main(|m| m.map.show_region_sectors(region_id, rows, galaxy));
}

pub fn show_sector_names(names: Vec<String>) {
    with_main(|m| m.sector_names = names);
}

pub fn show_sector_view(view: SectorView, locate: bool) {
    with_main(|m| m.show_sector_view(view, locate));
}

pub fn show_sectors(mut rows: Vec<RegionExpected>) {
    with_main(|m| {
        if m.square {
            return;
        }
        let kind = m.map.kind();
        rows.retain(|r| r.p[kind] >= SECTOR_ZERO);
        let total = m.map.selected_total();
        m.sectors.set_name_heading(SECTOR_HEADING);
        m.sectors.show_by_kind(rows, total, kind);
        m.fit_tables();
    });
}

pub fn show_engineers(rows: Vec<SiteRow>) {
    with_main(|m| m.engineers.show_rows(rows));
}

pub fn show_ship(pos: [f64; 3]) {
    with_main(|m| {
        for canvas in [&mut m.map.canvas, &mut m.exobio.canvas, &mut m.aliens.canvas].into_iter().chain(m.codex.iter_mut().map(|p| &mut p.canvas)) {
            canvas.show_ship(pos);
        }
        m.aliens.show_ship(pos);
        for page in &mut m.codex {
            page.show_ship(pos);
        }
        if let Some(page) = m.shown_codex() {
            ask_codex(page);
        }
    });
}

pub fn show_sector_cells(cells: Vec<(i64, String)>) {
    with_main(|m| {
        for page in &mut m.codex {
            page.show_sectors(&cells);
        }
        m.aliens.show_sectors(cells);
    });
}

pub fn show_carrier(sections: Vec<Section>, load: Option<(i64, i64)>) {
    with_main(|m| m.carrier.show_carrier(sections, load));
}

pub fn show_tritium(quotes: Quotes) {
    with_main(|m| m.carrier.show_tritium(quotes));
}

pub fn show_publish_status(line: &str) {
    with_main(|m| {
        let text = wide(line);
        unsafe {
            let _ = SetWindowTextW(m.publish_status, PCWSTR(text.as_ptr()));
        }
    });
}

pub fn refresh_settings() {
    with_main(|m| m.keys.refresh());
}

pub fn show_outcomes(rows: Vec<OutcomeRow>) {
    with_main(|m| show_outcome_summary(&m.outcomes, &rows));
}

pub fn show_map_grid(grid: MapGrid) {
    let grid = Rc::new(grid);
    with_main(|m| {
        m.map.canvas.show_grid(grid.clone());
        m.exobio.show_grid(grid.clone());
        for page in &mut m.codex {
            page.show_grid(grid.clone());
        }
        m.aliens.show_grid(grid);
    });
}

fn confirmed_heading(kind: usize) -> String {
    format!("Confirmed {}", KINDS[kind].name)
}

pub fn show_confirmed_kind(rows: Vec<Row>) {
    let total = rows.first().map_or(Some(0), |r| r.kind_count);
    let mut cells: Vec<Vec<String>> = rows
        .iter()
        .map(|r| {
            vec![r.system.clone().unwrap_or_default(), r.dist_ly.map(light_years).unwrap_or_default()]
        })
        .collect();
    let total_at = total.map(|t| {
        cells.push(vec!["Total".to_string(), thousands_i(t)]);
        cells.len() - 1
    });
    with_main(|m| {
        m.confirmed_systems = rows.iter().map(|r| r.system.clone().unwrap_or_default()).collect();
        m.confirmed.show_with_total(&cells, total_at);
        m.fit_tables();
    });
}

pub fn show_map_confirmed(kinds: Vec<String>, pts: Vec<[f64; 3]>) {
    with_main(|m| m.map.show_confirmed(&kinds, &pts));
}

pub fn show_map_carriers(mark: CarrierMark, pts: &[[f64; 3]]) {
    with_main(|m| {
        m.map.canvas.show_carriers(mark, pts);
        m.exobio.show_carriers(mark, pts);
        m.aliens.show_carriers(mark, pts);
        for page in &mut m.codex {
            page.show_carriers(mark, pts);
        }
    });
}

pub fn show_stats(stats: Stats) {
    with_main(|m| m.stats.show(stats));
}

pub fn show_codex_kinds(catalogue: Catalogue, regions: Vec<codex_map::Region>) {
    with_main(|m| m.codex[catalogue as usize].show(regions));
}

pub fn show_codex_sites(catalogue: Catalogue, region: u8, sites: Vec<codex_map::Site>) {
    with_main(|m| m.codex[catalogue as usize].show_sites(region, sites));
}

pub fn show_green_giants(giants: Vec<codex_map::GreenGiant>) {
    with_main(|m| m.codex[Catalogue::Bodies as usize].show_giants(giants));
}

pub fn show_exobio_codex(regions: Vec<crate::exobio_codex::Region>) {
    with_main(|m| m.exobio.show(regions));
}

pub(super) fn with_exobio<R>(hwnd: HWND, f: impl FnOnce(&mut ExobioPage) -> R) -> Option<R> {
    with_main(|m| m.exobio.owns(hwnd).then(|| f(&mut m.exobio))).flatten()
}

pub(super) fn with_aliens<R>(hwnd: HWND, f: impl FnOnce(&mut AliensPage) -> R) -> Option<R> {
    with_main(|m| m.aliens.owns(hwnd).then(|| f(&mut m.aliens))).flatten()
}

pub(super) fn with_codex<R>(hwnd: HWND, f: impl FnOnce(&mut CodexPage) -> R) -> Option<R> {
    with_main(|m| m.codex.iter_mut().find(|p| p.owns(hwnd)).map(f)).flatten()
}

pub(super) fn with_stats<R>(f: impl FnOnce(&mut StatsView) -> R) -> Option<R> {
    with_main(|m| f(&mut m.stats))
}

pub(super) fn with_legend<R>(f: impl FnOnce(&mut LegendView) -> R) -> Option<R> {
    with_main(|m| f(&mut m.legend))
}

pub(super) fn with_carrier<R>(f: impl FnOnce(&mut CarrierCard) -> R) -> Option<R> {
    with_main(|m| f(&mut m.carrier))
}

pub(super) fn with_map<R>(hwnd: HWND, f: impl FnOnce(&mut MapView) -> R) -> Option<R> {
    with_main(|m| (m.map.canvas.hwnd == hwnd).then(|| f(&mut m.map))).flatten()
}

fn window_text(hwnd: HWND) -> String {
    let mut buffer = vec![0u16; unsafe { GetWindowTextLengthW(hwnd) } as usize + 1];
    let len = unsafe { GetWindowTextW(hwnd, &mut buffer) } as usize;
    String::from_utf16_lossy(&buffer[..len])
}

fn sector_matches(names: &[String], typed: &str) -> Vec<String> {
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

pub(super) fn confirmed_scope_check() {
    with_main(|m| m.check_confirmed());
}

pub(super) fn map_clicked(click: MapClick) {
    with_main(|m| match click {
        MapClick::Region(region_id) => m.ask_sectors(Some(region_id)),
        MapClick::Zoom(region_id) => m.zoom_to(region_id),
        MapClick::Sector(sector) => m.sector_clicked(sector),
        MapClick::Square(rows) => m.show_square(rows),
        MapClick::ZoomOut => m.zoom_out(),
        MapClick::Unnamed => say!("no sector in the model is named for this cell"),
    });
}

fn add_tab(tabs: HWND, index: usize, label: &str) {
    let mut text = wide(label);
    let item = TCITEMW { mask: TCIF_TEXT, pszText: PWSTR(text.as_mut_ptr()), ..Default::default() };
    send(tabs, TCM_INSERTITEMW, index, &item as *const TCITEMW as isize);
}

pub(super) fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

pub(super) fn send(hwnd: HWND, msg: u32, wparam: usize, lparam: isize) -> isize {
    unsafe { SendMessageW(hwnd, msg, Some(WPARAM(wparam)), Some(LPARAM(lparam))).0 }
}

pub(super) fn place(hwnd: HWND, x: i32, y: i32, w: i32, h: i32) {
    unsafe {
        let _ = SetWindowPos(hwnd, None, x, y, w.max(0), h.max(0), SWP_NOZORDER | SWP_NOACTIVATE);
    }
}

fn app_icon(instance: HINSTANCE, metric: SYSTEM_METRICS_INDEX) -> HICON {
    let size = unsafe { GetSystemMetrics(metric) };
    unsafe { LoadImageW(Some(instance), PCWSTR(APP_ICON as usize as *const u16), IMAGE_ICON, size, size, LR_DEFAULTCOLOR) }
        .map(|h| HICON(h.0))
        .unwrap_or_default()
}

fn font(name: &str, pt: i32, dpi: i32, family: u32) -> HFONT {
    let face = wide(name);
    unsafe {
        CreateFontW(
            -(pt * dpi / 72),
            0,
            0,
            0,
            FW_NORMAL.0 as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            CLEARTYPE_QUALITY,
            family,
            PCWSTR(face.as_ptr()),
        )
    }
}

struct Fonts {
    ui: HFONT,
    small: HFONT,
    big: HFONT,
    mono: HFONT,
}

impl Fonts {
    fn new(dpi: i32) -> Fonts {
        let sans = (VARIABLE_PITCH.0 | FF_DONTCARE.0) as u32;
        Fonts {
            ui: font("Segoe UI", 9, dpi, sans),
            small: font("Segoe UI", 8, dpi, sans),
            big: font("Segoe UI", 12, dpi, sans),
            mono: font("Consolas", 10, dpi, (FIXED_PITCH.0 | FF_MODERN.0) as u32),
        }
    }
}

impl Drop for Fonts {
    fn drop(&mut self) {
        unsafe {
            let _ = DeleteObject(HGDIOBJ(self.ui.0));
            let _ = DeleteObject(HGDIOBJ(self.small.0));
            let _ = DeleteObject(HGDIOBJ(self.big.0));
            let _ = DeleteObject(HGDIOBJ(self.mono.0));
        }
    }
}

struct LogView {
    edit: HWND,
    path: PathBuf,
    offset: u64,
    pending: Vec<u8>,
    chars: usize,
}

impl LogView {
    fn read_new(&mut self) -> Option<String> {
        let mut file = File::open(&self.path).ok()?;
        let len = file.metadata().ok()?.len();
        if len < self.offset {
            self.offset = 0;
            self.pending.clear();
        }
        if len == self.offset {
            return None;
        }
        let first = self.offset == 0 && self.chars == 0;
        let start = if first { len.saturating_sub(LOG_BACKLOG_BYTES) } else { self.offset };
        file.seek(SeekFrom::Start(start)).ok()?;
        let mut bytes = Vec::with_capacity((len - start) as usize);
        file.take(len - start).read_to_end(&mut bytes).ok()?;
        self.offset = start + bytes.len() as u64;
        if first && start > 0 {
            let cut = bytes.iter().position(|&b| b == b'\n').map_or(bytes.len(), |i| i + 1);
            bytes.drain(..cut);
        }
        self.pending.extend_from_slice(&bytes);
        let end = self.pending.iter().rposition(|&b| b == b'\n')? + 1;
        let complete: Vec<u8> = self.pending.drain(..end).collect();
        let text = String::from_utf8_lossy(&complete).replace("\r\n", "\n").replace('\n', "\r\n");
        Some(text)
    }

    fn poll(&mut self) {
        let Some(text) = self.read_new() else { return };
        let mut info = SCROLLINFO { cbSize: std::mem::size_of::<SCROLLINFO>() as u32, fMask: SIF_ALL, ..Default::default() };
        let at_bottom = unsafe { GetScrollInfo(self.edit, SB_VERT, &mut info) }.is_err()
            || info.nPos + info.nPage as i32 >= info.nMax;
        let first_line = send(self.edit, EM_GETFIRSTVISIBLELINE, 0, 0);
        let (mut sel_start, mut sel_end) = (0u32, 0u32);
        send(self.edit, EM_GETSEL, &mut sel_start as *mut u32 as usize, &mut sel_end as *mut u32 as isize);

        let removed = self.trim(text.encode_utf16().count());
        let body = wide(&text);
        send(self.edit, EM_SETSEL, self.chars, self.chars as isize);
        send(self.edit, EM_REPLACESEL, 0, body.as_ptr() as isize);
        self.chars += body.len() - 1;

        if at_bottom {
            return;
        }
        let keep = |p: u32| (p as usize).saturating_sub(removed);
        send(self.edit, EM_SETSEL, keep(sel_start), keep(sel_end) as isize);
        let removed_lines = if removed == 0 { 0 } else { send(self.edit, EM_LINEFROMCHAR, 0, 0) };
        let target = (first_line - removed_lines).max(0);
        let now = send(self.edit, EM_GETFIRSTVISIBLELINE, 0, 0);
        send(self.edit, EM_LINESCROLL, 0, target - now);
    }

    fn trim(&mut self, incoming: usize) -> usize {
        if self.chars + incoming <= LOG_MAX_CHARS {
            return 0;
        }
        let cut_at = (self.chars + incoming).saturating_sub(LOG_KEEP_CHARS).min(self.chars);
        let line = send(self.edit, EM_LINEFROMCHAR, cut_at, 0);
        let next = send(self.edit, EM_LINEINDEX, (line + 1) as usize, 0);
        let cut = if next < 0 { self.chars } else { next as usize };
        let empty = wide("");
        send(self.edit, EM_SETSEL, 0, cut as isize);
        send(self.edit, EM_REPLACESEL, 0, empty.as_ptr() as isize);
        self.chars -= cut;
        cut
    }
}

pub struct MainWindow {
    hwnd: HWND,
    tabs: HWND,
    pages: Vec<Vec<HWND>>,
    log: LogView,
    backdrop: HWND,
    sectors: ExpectedTable,
    map: MapView,
    zoom_out: HWND,
    sector_search: HWND,
    sector_systems: SectorSystemsTable,
    sector_names: Vec<String>,
    table_box: (i32, i32, i32, i32),
    square: bool,
    sector_matches: Vec<String>,
    engineers: SiteTable,
    aliens: AliensPage,
    carrier: CarrierCard,
    codex: Vec<CodexPage>,
    missing_stars: bool,
    exobio: ExobioPage,
    stats: StatsView,
    legend: LegendView,
    settings_tabs: HWND,
    settings_pages: Vec<Vec<HWND>>,
    keys: KeyBindings,
    outcomes: ReadOnlyTable,
    confirmed: ReadOnlyTable,
    confirmed_scope: RefCell<Option<ConfirmedScope>>,
    confirmed_systems: Vec<String>,
    combo: HWND,
    fss_label: HWND,
    fss_slider: HWND,
    pref_checks: Vec<HWND>,
    pref_labels: Vec<HWND>,
    pref_combos: Vec<HWND>,
    map_kinds_label: HWND,
    map_kind_checks: Vec<HWND>,
    tour_kinds_label: HWND,
    tour_kind_checks: Vec<HWND>,
    tour_help: HWND,
    publish_checks: [HWND; 2],
    edsm_labels: [HWND; 2],
    edsm_fields: [HWND; 2],
    publish_help: HWND,
    publish_status: HWND,
    routes: Vec<HWND>,
    carrier_name: HWND,
    carrier_plot: HWND,
    route_flash: Option<HWND>,
    band: HBRUSH,
    fonts: Fonts,
}

fn codex_tab(catalogue: Catalogue) -> usize {
    match catalogue {
        Catalogue::Poi => POI_TAB,
        Catalogue::Geology => GEOLOGY_TAB,
        Catalogue::Bodies => BODIES_TAB,
        Catalogue::Stars => STARS_TAB,
    }
}

fn fss_caption(permille: u32) -> String {
    format!("FSS bar width: {}", crate::prefs::share_of_height(permille))
}

fn tour_title(i: usize) -> String {
    let key = crate::prefs::tour_key(i);
    if key == crate::prefs::TOUR_POI {
        return "Points of interest".to_string();
    }
    if let Some(k) = KINDS.iter().find(|k| k.key == key) {
        return k.title();
    }
    let mut c = key.chars();
    c.next().map(|f| f.to_uppercase().chain(c.as_str().to_lowercase().chars()).collect()).unwrap_or_default()
}

impl MainWindow {
    pub fn open(log_path: &Path) -> Result<(), String> {
        let window = MainWindow::create(log_path)?;
        MAIN.with(|cell| *cell.borrow_mut() = Some(window));
        with_main(|m| {
            m.log.poll();
            unsafe {
                SetTimer(Some(m.hwnd), LOG_TIMER, LOG_POLL_MS, None);
                SetTimer(Some(m.hwnd), SHIP_TIMER, MINIMAP_SHIP_STEP_MS, None);
            }
        });
        Ok(())
    }

    fn create(log_path: &Path) -> Result<MainWindow, String> {
        unsafe {
            let controls = INITCOMMONCONTROLSEX {
                dwSize: std::mem::size_of::<INITCOMMONCONTROLSEX>() as u32,
                dwICC: ICC_BAR_CLASSES | ICC_TAB_CLASSES | ICC_LISTVIEW_CLASSES | ICC_STANDARD_CLASSES,
            };
            let _ = InitCommonControlsEx(&controls);
            let instance = GetModuleHandleW(None).map_err(|e| e.to_string())?;
            let class = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(wndproc),
                hInstance: instance.into(),
                hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
                hIcon: app_icon(instance.into(), SM_CXICON),
                hIconSm: app_icon(instance.into(), SM_CXSMICON),
                hbrBackground: HBRUSH((COLOR_BTNFACE.0 + 1) as usize as *mut _),
                lpszClassName: w!("EdOverlayMain"),
                ..Default::default()
            };
            RegisterClassExW(&class);
            let title = wide(TITLE);
            let hwnd = CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("EdOverlayMain"),
                PCWSTR(title.as_ptr()),
                WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                None,
                None,
                Some(instance.into()),
                None,
            )
            .map_err(|e| e.to_string())?;
            let dpi = GetDpiForWindow(hwnd).max(96) as i32;
            let (w, h) = (1100 * dpi / 96, 860 * dpi / 96);
            let mut monitor = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
            let work = if GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTOPRIMARY), &mut monitor).as_bool() {
                monitor.rcWork
            } else {
                RECT { right: w, bottom: h, ..Default::default() }
            };
            let _ = SetWindowPos(hwnd, None, work.right - w, work.top, w, h, SWP_NOZORDER | SWP_NOACTIVATE);
            let child = |class: PCWSTR, ex: WINDOW_EX_STYLE, style: WINDOW_STYLE| {
                CreateWindowExW(ex, class, PCWSTR::null(), WS_CHILD | style, 0, 0, 0, 0, Some(hwnd), None, Some(instance.into()), None)
                    .map_err(|e| e.to_string())
            };
            let tabs = child(WC_TABCONTROLW, WINDOW_EX_STYLE::default(), WS_VISIBLE | WS_CLIPSIBLINGS | WS_TABSTOP)?;
            let backdrop = child(w!("STATIC"), WINDOW_EX_STYLE::default(), WS_CLIPSIBLINGS)?;
            let edit = child(
                w!("EDIT"),
                WS_EX_CLIENTEDGE,
                WS_VISIBLE
                    | WS_VSCROLL
                    | WS_TABSTOP
                    | WINDOW_STYLE((ES_MULTILINE | ES_AUTOVSCROLL | ES_READONLY | ES_NOHIDESEL) as u32),
            )?;
            send(edit, EM_SETLIMITTEXT, 0x7FFF_FFFE, 0);
            let mut sectors = ExpectedTable::create(hwnd, instance.into(), SECTOR_HEADING, 0, 1)?;
            sectors.set_empty_label(NO_SECTORS);
            let map = MapView::create(hwnd, instance.into())?;
            let sector_systems = SectorSystemsTable::create(hwnd, instance.into())?;
            let zoom_out = child(w!("BUTTON"), WINDOW_EX_STYLE::default(), WS_TABSTOP | WINDOW_STYLE(BS_OWNERDRAW as u32))?;
            let zoom_label = wide(ZOOM_OUT);
            let _ = SetWindowTextW(zoom_out, PCWSTR(zoom_label.as_ptr()));
            let _ = SetWindowPos(zoom_out, Some(HWND_TOP), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            let sector_search = child(
                w!("COMBOBOX"),
                WINDOW_EX_STYLE::default(),
                WS_TABSTOP | WS_VSCROLL | WINDOW_STYLE((CBS_DROPDOWN | CBS_AUTOHSCROLL) as u32),
            )?;
            let _ = SetWindowTheme(sector_search, w!("DarkMode_CFD"), PCWSTR::null());
            let engineers = SiteTable::create(hwnd, instance.into())?;
            let aliens = AliensPage::create(hwnd, instance.into(), ZOOM_OUT)?;
            let carrier = CarrierCard::create(hwnd, instance.into())?;
            let stats = StatsView::create(hwnd, instance.into())?;
            let legend = LegendView::create(hwnd, instance.into())?;
            let codex: Vec<CodexPage> = CATALOGUES.iter().map(|&c| CodexPage::create(hwnd, instance.into(), c, ZOOM_OUT)).collect::<Result<_, _>>()?;
            let exobio = ExobioPage::create(hwnd, instance.into(), ZOOM_OUT)?;
            let settings_tabs = child(WC_TABCONTROLW, WINDOW_EX_STYLE::default(), WS_CLIPSIBLINGS | WS_TABSTOP)?;
            let keys = KeyBindings::create(hwnd, instance.into())?;
            let outcomes = outcome_table(hwnd, instance.into())?;
            let confirmed = ReadOnlyTable::create(hwnd, instance.into(), &[(confirmed_heading(0), false), ("Ly".to_string(), true)])?;
            let combo = child(w!("COMBOBOX"), WINDOW_EX_STYLE::default(), WS_TABSTOP | WS_VSCROLL | WINDOW_STYLE(CBS_DROPDOWNLIST as u32))?;
            let _ = SetWindowTheme(combo, w!("DarkMode_CFD"), PCWSTR::null());
            for kind in &KINDS {
                let name = wide(&kind.title());
                send(combo, CB_ADDSTRING, 0, name.as_ptr() as isize);
            }
            let missing = wide(MISSING_STARS);
            send(combo, CB_ADDSTRING, 0, missing.as_ptr() as isize);
            send(combo, CB_SETCURSEL, 0, 0);
            let prefs = crate::prefs::get();
            let fss_label = child(w!("STATIC"), WINDOW_EX_STYLE::default(), WINDOW_STYLE(0))?;
            let text = wide(&fss_caption(prefs.fss_width));
            let _ = SetWindowTextW(fss_label, PCWSTR(text.as_ptr()));
            let fss_slider = child(TRACKBAR_CLASSW, WINDOW_EX_STYLE::default(), WS_TABSTOP | WINDOW_STYLE(TBS_NOTICKS))?;
            send(fss_slider, TBM_SETRANGEMIN, 0, *crate::prefs::FSS_WIDTH_RANGE.start() as isize);
            send(fss_slider, TBM_SETRANGEMAX, 0, *crate::prefs::FSS_WIDTH_RANGE.end() as isize);
            send(fss_slider, TBM_SETPAGESIZE, 0, FSS_WIDTH_PAGE as isize);
            send(fss_slider, TBM_SETPOS, 1, prefs.fss_width as isize);
            let mut pref_checks = Vec::new();
            for (label, on) in PREF_CHECKS.iter().zip(pref_flags(&prefs)) {
                let check = child(w!("BUTTON"), WINDOW_EX_STYLE::default(), WS_TABSTOP | WINDOW_STYLE(BS_AUTOCHECKBOX as u32))?;
                let text = wide(label);
                let _ = SetWindowTextW(check, PCWSTR(text.as_ptr()));
                send(check, BM_SETCHECK, on as usize, 0);
                pref_checks.push(check);
            }
            let mut pref_labels = Vec::new();
            let mut pref_combos = Vec::new();
            let percent = |c: u32| format!("{c}%");
            let credits = |c: u32| crate::exobio::credits(Some(f64::from(c) * 1000.0));
            let levels: [(&str, &[u32], u32, &dyn Fn(u32) -> String); 4] = [
                (SIZE_LABEL, &crate::prefs::SIZE_CHOICES[..], prefs.size, &percent),
                (OPACITY_LABEL, &crate::prefs::OPACITY_CHOICES[..], prefs.opacity, &percent),
                (DSS_LABEL, &crate::prefs::DSS_CHOICES[..], prefs.dss_min, &credits),
                (ROUTE_WIDTH_LABEL, &crate::prefs::ROUTE_WIDTH_CHOICES[..], prefs.route_width, &percent),
            ];
            for (label, choices, chosen, shown) in levels {
                let caption = child(w!("STATIC"), WINDOW_EX_STYLE::default(), WINDOW_STYLE(0))?;
                let text = wide(label);
                let _ = SetWindowTextW(caption, PCWSTR(text.as_ptr()));
                let combo = child(w!("COMBOBOX"), WINDOW_EX_STYLE::default(), WS_TABSTOP | WS_VSCROLL | WINDOW_STYLE(CBS_DROPDOWNLIST as u32))?;
                for c in choices {
                    let item = wide(&shown(*c));
                    send(combo, CB_ADDSTRING, 0, item.as_ptr() as isize);
                }
                send(combo, CB_SETCURSEL, choices.iter().position(|c| *c == chosen).unwrap_or(0), 0);
                pref_labels.push(caption);
                pref_combos.push(combo);
            }
            let map_kinds_label = child(w!("STATIC"), WINDOW_EX_STYLE::default(), WINDOW_STYLE(0))?;
            let text = wide(MAP_KINDS_LABEL);
            let _ = SetWindowTextW(map_kinds_label, PCWSTR(text.as_ptr()));
            let mut map_kind_checks = Vec::new();
            for (kind, on) in KINDS.iter().zip(prefs.map_kinds) {
                let check = child(w!("BUTTON"), WINDOW_EX_STYLE::default(), WS_TABSTOP | WINDOW_STYLE(BS_AUTOCHECKBOX as u32))?;
                let text = wide(&kind.title());
                let _ = SetWindowTextW(check, PCWSTR(text.as_ptr()));
                send(check, BM_SETCHECK, on as usize, 0);
                map_kind_checks.push(check);
            }
            let tour_kinds_label = child(w!("STATIC"), WINDOW_EX_STYLE::default(), WINDOW_STYLE(0))?;
            let text = wide(TOUR_KINDS_LABEL);
            let _ = SetWindowTextW(tour_kinds_label, PCWSTR(text.as_ptr()));
            let mut tour_kind_checks = Vec::new();
            for (i, on) in prefs.tour_kinds.into_iter().enumerate() {
                let check = child(w!("BUTTON"), WINDOW_EX_STYLE::default(), WS_TABSTOP | WINDOW_STYLE(BS_AUTOCHECKBOX as u32))?;
                let text = wide(&tour_title(i));
                let _ = SetWindowTextW(check, PCWSTR(text.as_ptr()));
                send(check, BM_SETCHECK, on as usize, 0);
                tour_kind_checks.push(check);
            }
            let tour_help = child(w!("STATIC"), WINDOW_EX_STYLE::default(), WINDOW_STYLE(0))?;
            let text = wide(TOUR_HELP);
            let _ = SetWindowTextW(tour_help, PCWSTR(text.as_ptr()));
            let mut publish_checks = Vec::new();
            for (label, on) in [(PUBLISH_EDSM, prefs.publish_edsm), (PUBLISH_NEUTRONS, prefs.publish_neutrons)] {
                let check = child(w!("BUTTON"), WINDOW_EX_STYLE::default(), WS_TABSTOP | WINDOW_STYLE(BS_AUTOCHECKBOX as u32))?;
                let text = wide(label);
                let _ = SetWindowTextW(check, PCWSTR(text.as_ptr()));
                send(check, BM_SETCHECK, on as usize, 0);
                publish_checks.push(check);
            }
            let (commander, key) = crate::publish::edsm_account();
            let mut edsm_labels = Vec::new();
            let mut edsm_fields = Vec::new();
            for (label, value, extra) in [(EDSM_NAME_LABEL, commander, 0), (EDSM_KEY_LABEL, key, ES_PASSWORD)] {
                let caption = child(w!("STATIC"), WINDOW_EX_STYLE::default(), WINDOW_STYLE(0))?;
                let text = wide(label);
                let _ = SetWindowTextW(caption, PCWSTR(text.as_ptr()));
                let field = child(w!("EDIT"), WS_EX_CLIENTEDGE, WS_TABSTOP | WINDOW_STYLE(ES_AUTOHSCROLL as u32 | extra))?;
                let text = wide(&value);
                let _ = SetWindowTextW(field, PCWSTR(text.as_ptr()));
                edsm_labels.push(caption);
                edsm_fields.push(field);
            }
            let publish_help = child(w!("STATIC"), WINDOW_EX_STYLE::default(), WINDOW_STYLE(0))?;
            let text = wide(PUBLISH_HELP);
            let _ = SetWindowTextW(publish_help, PCWSTR(text.as_ptr()));
            let publish_status = child(w!("STATIC"), WINDOW_EX_STYLE::default(), WINDOW_STYLE(0))?;
            let text = wide("Nothing published since the overlay started.");
            let _ = SetWindowTextW(publish_status, PCWSTR(text.as_ptr()));
            let mut routes = Vec::new();
            for (label, _) in CARRIER_BUTTONS {
                let route = child(w!("BUTTON"), WINDOW_EX_STYLE::default(), WS_TABSTOP | WINDOW_STYLE(BS_OWNERDRAW as u32))?;
                let route_label = wide(label);
                let _ = SetWindowTextW(route, PCWSTR(route_label.as_ptr()));
                let _ = SetWindowPos(route, Some(HWND_TOP), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
                routes.push(route);
            }
            let carrier_name = child(w!("EDIT"), WS_EX_CLIENTEDGE, WS_TABSTOP | WINDOW_STYLE(ES_AUTOHSCROLL as u32))?;
            let _ = SetWindowTheme(carrier_name, w!("DarkMode_CFD"), PCWSTR::null());
            let carrier_plot = child(w!("BUTTON"), WINDOW_EX_STYLE::default(), WS_TABSTOP | WINDOW_STYLE(BS_OWNERDRAW as u32))?;
            let plot_label = wide(PLOT_CARRIER);
            let _ = SetWindowTextW(carrier_plot, PCWSTR(plot_label.as_ptr()));
            for c in [carrier_name, carrier_plot] {
                let _ = SetWindowPos(c, Some(HWND_TOP), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            }
            let _ = SetWindowPos(backdrop, Some(HWND_BOTTOM), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            let _ = SetWindowPos(settings_tabs, Some(HWND_BOTTOM), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            let _ = SetWindowPos(tabs, Some(HWND_BOTTOM), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            let _ = SetWindowPos(combo, Some(HWND_TOP), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            let _ = SetWindowPos(sectors.list, Some(HWND_TOP), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            let _ = SetWindowPos(sector_search, Some(HWND_TOP), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            let _ = SetWindowPos(sector_systems.list, Some(HWND_TOP), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            let _ = SetWindowPos(confirmed.list, Some(HWND_TOP), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            let window = MainWindow {
                hwnd,
                tabs,
                pages: {
                    let mut pages = vec![Vec::new(); TAB_NAMES.len()];
                    pages[STARS_TAB] = vec![combo, zoom_out, sector_search, map.canvas.hwnd, sectors.list, sector_systems.list, confirmed.list];
                    for page in &codex {
                        pages[codex_tab(page.catalogue)].extend(page.controls());
                    }
                    pages[EXOBIO_TAB] = exobio.controls();
                    pages[ENGINEERS_TAB] = vec![backdrop, engineers.list];
                    pages[ALIENS_TAB] = aliens.controls();
                    pages[CARRIER_TAB] = [vec![carrier_name, carrier_plot], routes.clone(), vec![carrier.hwnd]].concat();
                    pages[STATS_TAB] = vec![stats.hwnd];
                    pages[LEGEND_TAB] = vec![legend.hwnd];
                    pages[SETTINGS_TAB] = vec![settings_tabs];
                    pages[LOG_TAB] = vec![backdrop, edit];
                    pages
                },
                backdrop,
                log: LogView { edit, path: log_path.to_path_buf(), offset: 0, pending: Vec::new(), chars: 0 },
                sectors,
                map,
                zoom_out,
                sector_search,
                sector_systems,
                sector_names: Vec::new(),
                table_box: (0, 0, 0, 0),
                square: false,
                sector_matches: Vec::new(),
                engineers,
                aliens,
                carrier,
                codex,
                missing_stars: false,
                exobio,
                stats,
                legend,
                settings_tabs,
                settings_pages: {
                    vec![
                        [pref_checks.clone(), pref_labels.clone(), pref_combos.clone(), vec![fss_label, fss_slider, outcomes.list]].concat(),
                        keys.controls(),
                        [vec![map_kinds_label], map_kind_checks.clone()].concat(),
                        [vec![tour_kinds_label], tour_kind_checks.clone(), vec![tour_help]].concat(),
                        [publish_checks.clone(), edsm_labels.clone(), edsm_fields.clone(), vec![publish_help, publish_status]].concat(),
                    ]
                },
                keys,
                outcomes,
                confirmed,
                confirmed_scope: RefCell::new(None),
                confirmed_systems: Vec::new(),
                combo,
                fss_label,
                fss_slider,
                pref_checks,
                pref_labels,
                pref_combos,
                map_kinds_label,
                map_kind_checks,
                tour_kinds_label,
                tour_kind_checks,
                tour_help,
                publish_checks: [publish_checks[0], publish_checks[1]],
                edsm_labels: [edsm_labels[0], edsm_labels[1]],
                edsm_fields: [edsm_fields[0], edsm_fields[1]],
                publish_help,
                publish_status,
                routes,
                route_flash: None,
                carrier_name,
                carrier_plot,
                band: CreateSolidBrush(colorref(TABLE_ROW)),
                fonts: Fonts::new(dpi),
            };
            for (i, name) in TAB_NAMES.iter().enumerate() {
                add_tab(window.tabs, i, name);
            }
            for (i, name) in SETTINGS_PAGE_NAMES.iter().take(window.settings_pages.len()).enumerate() {
                add_tab(window.settings_tabs, i, name);
            }
            let mut window = window;
            window.apply_fonts();
            window.layout();
            window.show_selected();
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            Ok(window)
        }
    }

    fn fss_width(&self) -> u32 {
        send(self.fss_slider, TBM_GETPOS, 0, 0) as u32
    }

    fn fss_width_changed(&self, save: bool) {
        let permille = self.fss_width();
        let text = wide(&fss_caption(permille));
        unsafe {
            let _ = SetWindowTextW(self.fss_label, PCWSTR(text.as_ptr()));
        }
        push_ask(UiAsk::FssWidth { permille, save });
    }

    fn chosen_prefs(&self) -> crate::prefs::Prefs {
        let on: Vec<bool> = self.pref_checks.iter().map(|c| send(*c, BM_GETCHECK, 0, 0) == 1).collect();
        let pick = |i: usize, choices: &[u32], fallback: u32| {
            let at = send(self.pref_combos[i], CB_GETCURSEL, 0, 0);
            usize::try_from(at).ok().and_then(|a| choices.get(a).copied()).unwrap_or(fallback)
        };
        let was = crate::prefs::get();
        let mut map_kinds = was.map_kinds;
        for (slot, check) in map_kinds.iter_mut().zip(&self.map_kind_checks) {
            *slot = send(*check, BM_GETCHECK, 0, 0) == 1;
        }
        let mut tour_kinds = was.tour_kinds;
        for (slot, check) in tour_kinds.iter_mut().zip(&self.tour_kind_checks) {
            *slot = send(*check, BM_GETCHECK, 0, 0) == 1;
        }
        crate::prefs::Prefs {
            sound: on[0],
            lights: on[1],
            hotkeys: on[2],
            always_visible: on[3],
            draggable: on[4],
            size: pick(0, &crate::prefs::SIZE_CHOICES, was.size),
            opacity: pick(1, &crate::prefs::OPACITY_CHOICES, was.opacity),
            dss_min: pick(2, &crate::prefs::DSS_CHOICES, was.dss_min),
            route_width: pick(3, &crate::prefs::ROUTE_WIDTH_CHOICES, was.route_width),
            fss_width: self.fss_width(),
            publish_edsm: send(self.publish_checks[0], BM_GETCHECK, 0, 0) == 1,
            publish_neutrons: send(self.publish_checks[1], BM_GETCHECK, 0, 0) == 1,
            map_kinds,
            tour_kinds,
        }
    }

    fn apply_fonts(&mut self) {
        let ui = self.fonts.ui.0 as usize;
        send(self.tabs, WM_SETFONT, ui, 1);
        send(self.log.edit, WM_SETFONT, self.fonts.mono.0 as usize, 1);
        send(self.sectors.list, WM_SETFONT, ui, 1);
        send(self.engineers.list, WM_SETFONT, ui, 1);
        self.engineers.autosize();
        self.carrier.set_fonts(self.fonts.ui, self.fonts.small, self.fonts.big);
        self.stats.set_fonts(self.fonts.ui, self.fonts.small);
        self.legend.set_fonts(self.fonts.big, self.fonts.small);
        send(self.settings_tabs, WM_SETFONT, ui, 1);
        for control in self.keys.controls() {
            send(control, WM_SETFONT, ui, 1);
        }
        send(self.outcomes.list, WM_SETFONT, ui, 1);
        self.outcomes.autosize();
        send(self.confirmed.list, WM_SETFONT, ui, 1);
        self.confirmed.autosize();
        send(self.combo, WM_SETFONT, ui, 1);
        for &control in self
            .pref_checks
            .iter()
            .chain([&self.fss_label])
            .chain(&self.pref_labels)
            .chain(&self.pref_combos)
            .chain([&self.map_kinds_label])
            .chain(&self.map_kind_checks)
            .chain([&self.tour_kinds_label])
            .chain(&self.tour_kind_checks)
            .chain([&self.tour_help])
            .chain(&self.publish_checks)
            .chain(&self.edsm_labels)
            .chain(&self.edsm_fields)
            .chain([&self.publish_help, &self.publish_status])
        {
            send(control, WM_SETFONT, ui, 1);
        }
        for &control in self.routes.iter().chain([&self.carrier_name, &self.carrier_plot, &self.zoom_out]) {
            send(control, WM_SETFONT, ui, 1);
        }
        self.sectors.autosize();
        self.map.canvas.set_fonts(self.fonts.ui, self.fonts.small);
        self.exobio.set_fonts(self.fonts.ui, self.fonts.small);
        self.aliens.set_fonts(self.fonts.ui, self.fonts.small);
        for page in &mut self.codex {
            page.set_fonts(self.fonts.ui, self.fonts.small);
        }
        send(self.sector_search, WM_SETFONT, ui, 1);
        send(self.sector_systems.list, WM_SETFONT, ui, 1);
        self.sector_systems.autosize();
    }

    fn table(&self, hwnd: HWND) -> Option<&ExpectedTable> {
        (self.sectors.list == hwnd).then_some(&self.sectors)
    }

    fn table_mut(&mut self, hwnd: HWND) -> Option<&mut ExpectedTable> {
        (self.sectors.list == hwnd).then_some(&mut self.sectors)
    }

    fn layout(&mut self) {
        let mut client = RECT::default();
        unsafe {
            let _ = GetClientRect(self.hwnd, &mut client);
        }
        place(self.tabs, 0, 0, client.right, client.bottom);
        let mut page = client;
        send(self.tabs, TCM_ADJUSTRECT, 0, &mut page as *mut RECT as isize);
        let (w, h) = (page.right - page.left, page.bottom - page.top);
        let dpi = unsafe { GetDpiForWindow(self.hwnd) }.max(96) as i32;
        let px = |v: i32| v * dpi / 96;
        place(self.backdrop, page.left, page.top, w, h);
        for &p in [STATS_TAB, LEGEND_TAB].iter().flat_map(|&t| &self.pages[t]) {
            place(p, page.left, page.top, w, h);
        }
        let inset = (page.left + px(GAP), page.top + px(GAP), w - 2 * px(GAP), h - 2 * px(GAP));
        for &p in [LOG_TAB, ENGINEERS_TAB].iter().flat_map(|&t| &self.pages[t]).filter(|&&p| p != self.backdrop) {
            place(p, inset.0, inset.1, inset.2, inset.3);
        }
        place(self.settings_tabs, page.left, page.top, w, h);
        let mut sub = page;
        send(self.settings_tabs, TCM_ADJUSTRECT, 0, &mut sub as *mut RECT as isize);
        let (left, top, sub_w) = (sub.left + px(GAP), sub.top + px(GAP), sub.right - sub.left - px(GAP * 2));
        let check_rows = (self.pref_checks.len() as i32 + PREF_COLUMNS - 1) / PREF_COLUMNS;
        for (i, &check) in self.pref_checks.iter().enumerate() {
            let (row, col) = (i as i32 / PREF_COLUMNS, i as i32 % PREF_COLUMNS);
            place(check, left + col * px(PREF_CHECK_WIDTH), top + row * px(CHECK_HEIGHT), px(PREF_CHECK_WIDTH), px(CHECK_HEIGHT));
        }
        let levels_top = top + check_rows * px(CHECK_HEIGHT) + px(GAP / 2);
        let step = px(PREF_LABEL_WIDTH) + px(PREF_COMBO_WIDTH) + px(GAP) * 3;
        let per_row = ((sub_w + px(GAP) * 3) / step).max(1);
        for (i, (&caption, &combo)) in self.pref_labels.iter().zip(&self.pref_combos).enumerate() {
            let (row, col) = (i as i32 / per_row, i as i32 % per_row);
            let (x, y) = (left + col * step, levels_top + row * (px(CHECK_HEIGHT) + px(GAP)));
            place(caption, x, y + px(3), px(PREF_LABEL_WIDTH), px(CHECK_HEIGHT));
            place(combo, x + px(PREF_LABEL_WIDTH) + px(GAP), y, px(PREF_COMBO_WIDTH), px(COMBO_DROP));
        }
        let level_rows = (self.pref_combos.len() as i32 + per_row - 1) / per_row;
        let fss_top = levels_top + level_rows * (px(CHECK_HEIGHT) + px(GAP));
        place(self.fss_label, left, fss_top + px(3), px(FSS_WIDTH_CAPTION), px(CHECK_HEIGHT));
        let slider_left = px(FSS_WIDTH_CAPTION + GAP);
        place(self.fss_slider, left + slider_left, fss_top, px(FSS_WIDTH_SLIDER).min(sub_w - slider_left), px(CHECK_HEIGHT + 4));
        let summary_top = fss_top + px(CHECK_HEIGHT) + px(GAP) * 2;
        let summary_h = (list_height(self.outcomes.list, KINDS.len()) + px(4)).min(sub.bottom - px(GAP) - summary_top);
        place(self.outcomes.list, left, summary_top, sub_w, summary_h);
        for (i, (&label, &button)) in self.keys.labels.iter().zip(&self.keys.buttons).enumerate() {
            let y = top + i as i32 * px(KEY_ROW);
            place(label, left, y + px(4), px(KEY_LABEL_WIDTH), px(CHECK_HEIGHT));
            place(button, left + px(KEY_LABEL_WIDTH + GAP), y, px(KEY_BUTTON_WIDTH), px(CHECK_HEIGHT + 4));
        }
        place(self.map_kinds_label, left, top, px(PREF_LABEL_WIDTH), px(CHECK_HEIGHT));
        for (i, &check) in self.map_kind_checks.iter().enumerate() {
            let (row, col) = (i as i32 / PREF_COLUMNS, i as i32 % PREF_COLUMNS);
            place(check, left + col * px(PREF_CHECK_WIDTH), top + px(CHECK_HEIGHT) + row * px(CHECK_HEIGHT), px(PREF_CHECK_WIDTH), px(CHECK_HEIGHT));
        }
        place(self.tour_kinds_label, left, top, px(PREF_LABEL_WIDTH), px(CHECK_HEIGHT));
        for (i, &check) in self.tour_kind_checks.iter().enumerate() {
            let (row, col) = (i as i32 / PREF_COLUMNS, i as i32 % PREF_COLUMNS);
            place(check, left + col * px(PREF_CHECK_WIDTH), top + px(CHECK_HEIGHT) + row * px(CHECK_HEIGHT), px(PREF_CHECK_WIDTH), px(CHECK_HEIGHT));
        }
        let tour_rows = (self.tour_kind_checks.len() as i32 + PREF_COLUMNS - 1) / PREF_COLUMNS;
        let help_top = top + (1 + tour_rows) * px(CHECK_HEIGHT) + px(GAP * 2);
        place(self.tour_help, left, help_top, sub_w.min(PREF_COLUMNS * px(PREF_CHECK_WIDTH)), TOUR_HELP_LINES * px(CHECK_HEIGHT));
        for (i, &check) in self.publish_checks.iter().enumerate() {
            place(check, left, top + i as i32 * px(CHECK_HEIGHT), px(PUBLISH_CHECK_WIDTH).min(sub_w), px(CHECK_HEIGHT));
        }
        let fields_top = top + 2 * px(CHECK_HEIGHT) + px(GAP);
        for (i, (&caption, &field)) in self.edsm_labels.iter().zip(&self.edsm_fields).enumerate() {
            let y = fields_top + i as i32 * (px(CHECK_HEIGHT) + px(GAP));
            place(caption, left, y + px(3), px(PREF_LABEL_WIDTH), px(CHECK_HEIGHT));
            place(field, left + px(PREF_LABEL_WIDTH + GAP), y, px(PUBLISH_FIELD_WIDTH), px(CHECK_HEIGHT + 2));
        }
        let publish_help_top = fields_top + 2 * (px(CHECK_HEIGHT) + px(GAP)) + px(GAP);
        let help_w = sub_w.min(px(PUBLISH_CHECK_WIDTH + 80));
        place(self.publish_help, left, publish_help_top, help_w, PUBLISH_HELP_LINES * px(CHECK_HEIGHT));
        place(self.publish_status, left, publish_help_top + (PUBLISH_HELP_LINES + 1) * px(CHECK_HEIGHT), help_w, 3 * px(CHECK_HEIGHT));
        let table_w = px(SECTOR_WIDTH).min(w / 2);
        let table_top = page.top + px(MAP_BAND + GAP);
        let table_h = (self.sectors.height_for(SECTOR_ROWS + 1) + px(4)).min(page.bottom - table_top);
        place(self.map.canvas.hwnd, page.left, page.top, w, h);
        place(self.combo, page.left + px(GAP), page.top + px(5), px(COMBO_WIDTH), px(COMBO_DROP));
        place(self.zoom_out, page.left + px(GAP), page.top + px(MAP_BAND + GAP), px(ZOOM_WIDTH), px(CHECK_HEIGHT + 4));
        let table_left = page.right - px(GAP) - table_w;
        let search_w = (table_w - px(SEARCH_ICON_WIDTH)).max(0);
        place(self.sector_search, table_left + table_w - search_w, page.top + px(5), search_w, px(SEARCH_DROP));
        place(self.carrier_name, page.left + px(GAP), page.top + px(5), px(SEARCH_WIDTH), px(CHECK_HEIGHT + 2));
        place(self.carrier_plot, page.left + px(GAP * 2 + SEARCH_WIDTH), page.top + px(4), px(ROUTE_WIDTH), px(CHECK_HEIGHT + 4));
        for (i, &route) in self.routes.iter().enumerate() {
            let x = page.left + px(GAP * 2 + SEARCH_WIDTH + (GAP + ROUTE_WIDTH) * (i as i32 + 1));
            place(route, x, page.top + px(4), px(ROUTE_WIDTH), px(CHECK_HEIGHT + 4));
        }
        place(self.carrier.hwnd, page.left, page.top, w, h);
        self.carrier.set_top(px(MAP_BAND));
        place(self.sectors.list, table_left, table_top, table_w, table_h);
        let map_page = PageLayout {
            page,
            band: px(MAP_BAND),
            gap: px(GAP),
            line: px(CHECK_HEIGHT),
            button_w: px(ZOOM_WIDTH),
            list_w: table_w,
            dpi,
        };
        self.exobio.layout(&map_page);
        self.aliens.layout(&map_page);
        for page in &mut self.codex {
            page.layout(&map_page);
        }
        self.map.canvas.set_layout(MapLayout {
            top: px(MAP_BAND),
            right: table_w + 2 * px(GAP),
            pad: px(GAP),
            inset: px(GAP * 2 + CHECK_HEIGHT + 4),
            search: RECT { left: table_left - page.left, ..self.search_box_on_map() },
        });
        place(self.sector_systems.list, table_left, table_top, table_w, table_h);
        self.table_box = (table_left, table_top, table_w, (page.bottom - px(GAP) - table_top).max(0));
        self.fit_tables();
    }

    fn show_selected(&self) {
        let selected = send(self.tabs, TCM_GETCURSEL, 0, 0).max(0) as usize;
        if selected == STARS_TAB {
            push_ask(UiAsk::MapRegions);
            push_ask(UiAsk::MapConfirmed);
            self.confirmed_scope.replace(None);
            self.check_confirmed();
        }
        if selected == STARS_TAB && self.sector_names.is_empty() {
            push_ask(UiAsk::SectorNames);
        }
        if let Some(page) = self.shown_codex() {
            ask_codex(page);
        }
        if selected == EXOBIO_TAB {
            push_ask(UiAsk::ExobioCodex);
        }
        if selected == ENGINEERS_TAB {
            push_ask(UiAsk::Engineers);
        }
        if selected == CARRIER_TAB {
            push_ask(UiAsk::Carrier);
        }
        if (selected == ALIENS_TAB && self.aliens.needs_sectors()) || self.shown_codex().is_some_and(CodexPage::needs_sectors) {
            push_ask(UiAsk::SectorCells);
        }
        if selected == STATS_TAB {
            push_ask(UiAsk::Stats);
        }
        if selected == SETTINGS_TAB {
            push_ask(UiAsk::Outcomes);
        }
        let sub_selected = send(self.settings_tabs, TCM_GETCURSEL, 0, 0).max(0) as usize;
        let on_keys = selected == SETTINGS_TAB && sub_selected == KEYS_PAGE;
        if !on_keys && crate::win::hotkeys::cancel_capture() {
            self.keys.refresh();
        }
        for (i, page) in self.pages.iter().enumerate() {
            for &p in page.iter().filter(|&&p| p != self.backdrop) {
                unsafe {
                    let _ = ShowWindow(p, if i == selected { SW_SHOW } else { SW_HIDE });
                }
            }
        }
        let backdrop = self.pages.get(selected).is_some_and(|page| page.contains(&self.backdrop));
        unsafe {
            let _ = ShowWindow(self.backdrop, if backdrop { SW_SHOW } else { SW_HIDE });
        }
        for (i, page) in self.settings_pages.iter().enumerate() {
            for &p in page {
                unsafe {
                    let _ = ShowWindow(p, if selected == SETTINGS_TAB && i == sub_selected { SW_SHOW } else { SW_HIDE });
                }
            }
        }
        if selected == STARS_TAB {
            self.show_stars_mode();
        }
        if let Some(page) = self.shown_codex() {
            page.show_level();
        }
        if selected == EXOBIO_TAB {
            self.exobio.show_level();
        }
        if selected == ALIENS_TAB {
            self.aliens.show_level();
        }
    }

    fn shown_codex(&self) -> Option<&CodexPage> {
        let selected = send(self.tabs, TCM_GETCURSEL, 0, 0).max(0) as usize;
        self.codex.iter().find(|p| codex_tab(p.catalogue) == selected).filter(|p| p.catalogue != Catalogue::Stars || self.missing_stars)
    }

    fn show_stars_mode(&self) {
        let show = |on: bool| if on { SW_SHOW } else { SW_HIDE };
        for page in self.codex.iter().filter(|p| p.catalogue == Catalogue::Stars) {
            for control in page.controls() {
                unsafe {
                    let _ = ShowWindow(control, show(self.missing_stars));
                }
            }
        }
        for control in [self.sector_search, self.map.canvas.hwnd, self.confirmed.list] {
            unsafe {
                let _ = ShowWindow(control, show(!self.missing_stars));
            }
        }
        self.show_map_level();
    }

    fn show_map_level(&self) {
        self.check_confirmed();
        let zoomed = self.map.zoomed_region().is_some();
        let on_map = send(self.tabs, TCM_GETCURSEL, 0, 0).max(0) as usize == STARS_TAB && !self.missing_stars;
        let shown = |on: bool| if on && on_map { SW_SHOW } else { SW_HIDE };
        unsafe {
            let _ = ShowWindow(self.sectors.list, shown(!zoomed || self.square));
            let _ = ShowWindow(self.sector_systems.list, shown(zoomed && !self.square));
            let _ = ShowWindow(self.zoom_out, shown(zoomed));
        }
    }

    fn zoom_to(&mut self, region_id: i64) {
        if !self.map.zoom_to(region_id) {
            return;
        }
        self.square = false;
        self.sector_systems.clear();
        self.fit_tables();
        push_ask(UiAsk::RegionSectors { region_id });
        self.ask_sectors(Some(region_id));
        self.show_map_level();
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
        self.show_map_level();
        self.fit_tables();
    }

    fn fit_tables(&mut self) {
        let (x, y, w, most) = self.table_box;
        let dpi = unsafe { GetDpiForWindow(self.hwnd) }.max(96) as i32;
        let px = |v: i32| v * dpi / 96;
        let gap = px(GAP);
        let shown = if self.map.zoomed_region().is_some() && !self.square { self.sector_systems.list } else { self.sectors.list };
        let confirmed_h = list_height(self.confirmed.list, CONFIRMED_ROWS);
        let reserved = gap + confirmed_h;
        let lists = [self.sectors.list, self.sector_systems.list, self.confirmed.list];
        for list in lists {
            hold(list);
        }
        for list in [self.sectors.list, self.sector_systems.list] {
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
        self.sector_systems.autosize();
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
            self.show_map_level();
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

    fn show_sector_view(&mut self, view: SectorView, locate: bool) {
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
        self.sector_systems.show(&view.systems, &view.sector, view.expected, view.listed);
        self.show_map_level();
        self.fit_tables();
        self.map.pick_sector(&view.sector, (view.sector_id < 0).then_some(view.cells));
        self.check_confirmed();
    }

    fn check_confirmed(&self) {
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
        self.missing_stars = kind == KINDS.len();
        self.show_stars_mode();
        if self.missing_stars {
            if let Some(page) = self.shown_codex() {
                page.show_level();
                ask_codex(page);
            }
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
        let typed = window_text(self.sector_search);
        self.sector_matches = sector_matches(&self.sector_names, &typed);
        send(self.sector_search, CB_RESETCONTENT, 0, 0);
        for name in &self.sector_matches {
            let item = wide(name);
            send(self.sector_search, CB_ADDSTRING, 0, item.as_ptr() as isize);
        }
        send(self.sector_search, CB_SHOWDROPDOWN, usize::from(!self.sector_matches.is_empty()), 0);
        let text = wide(&typed);
        let end = typed.encode_utf16().count() as isize;
        unsafe {
            let _ = SetWindowTextW(self.sector_search, PCWSTR(text.as_ptr()));
            SetCursor(LoadCursorW(None, IDC_ARROW).ok());
        }
        send(self.sector_search, CB_SETEDITSEL, 0, end | end << 16);
    }

    fn search_picked(&mut self) {
        let selected = send(self.sector_search, CB_GETCURSEL, 0, 0);
        let typed = window_text(self.sector_search);
        let picked = usize::try_from(selected)
            .ok()
            .and_then(|i| self.sector_matches.get(i).cloned())
            .or_else(|| self.sector_names.iter().find(|n| n.eq_ignore_ascii_case(typed.trim())).cloned())
            .or_else(|| self.sector_matches.first().cloned());
        let Some(sector) = picked else { return };
        let text = wide(&sector);
        unsafe {
            let _ = SetWindowTextW(self.sector_search, PCWSTR(text.as_ptr()));
        }
        self.ask_sector_view(sector, true);
    }

    fn search_box_on_map(&self) -> RECT {
        let mut r = RECT::default();
        unsafe {
            let _ = GetWindowRect(self.sector_search, &mut r);
            let mut corners = [POINT { x: r.left, y: r.top }, POINT { x: r.right, y: r.bottom }];
            MapWindowPoints(None, Some(self.map.canvas.hwnd), &mut corners);
            RECT { left: corners[0].x, top: corners[0].y, right: corners[1].x, bottom: corners[1].y }
        }
    }

    fn draw_route(&self, item: &DRAWITEMSTRUCT) {
        let pressed = item.itemState.0 & ODS_SELECTED.0 != 0 || self.route_flash == Some(item.hwndItem);
        let (back, text) = if item.itemState.0 & ODS_DISABLED.0 != 0 {
            (TABLE_ROW, BUTTON_OFF_TEXT)
        } else if pressed {
            (TABLE_FLASH, FLASH_TEXT)
        } else {
            (HEADER_BG, HEADER_TEXT)
        };
        let r = item.rcItem;
        fill(item.hDC, r, back);
        for edge in [
            RECT { bottom: r.top + 1, ..r },
            RECT { top: r.bottom - 1, ..r },
            RECT { right: r.left + 1, ..r },
            RECT { left: r.right - 1, ..r },
        ] {
            fill(item.hDC, edge, HEADER_LINE);
        }
        let mut label: Vec<u16> = window_text(item.hwndItem).encode_utf16().collect();
        let mut area = r;
        unsafe {
            let old = SelectObject(item.hDC, HGDIOBJ(self.fonts.ui.0));
            SetBkMode(item.hDC, TRANSPARENT);
            SetTextColor(item.hDC, colorref(text));
            DrawTextW(item.hDC, &mut label, &mut area, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
            SelectObject(item.hDC, old);
        }
    }

    fn flash_route(&mut self, button: Option<HWND>) {
        let previous = std::mem::replace(&mut self.route_flash, button);
        unsafe {
            for route in previous.into_iter().chain(button) {
                let _ = InvalidateRect(Some(route), None, false);
            }
            if button.is_some() {
                SetTimer(Some(self.hwnd), ROUTE_FLASH_TIMER, FLASH_MS, None);
            } else {
                let _ = KillTimer(Some(self.hwnd), ROUTE_FLASH_TIMER);
            }
        }
    }

    fn plot_carrier(&mut self) {
        let name = window_text(self.carrier_name).trim().to_string();
        if name.is_empty() {
            say!("paste a system name into the box beside {PLOT_CARRIER} first");
            return;
        }
        self.flash_route(Some(self.carrier_plot));
        push_ask(UiAsk::CarrierRoute { destination: name });
    }

    fn colour_edit(&self, dc: HDC) -> LRESULT {
        unsafe {
            SetTextColor(dc, colorref(TABLE_TEXT));
            SetBkColor(dc, colorref(TABLE_ROW));
        }
        LRESULT(self.band.0 as isize)
    }

    fn dpi_changed(&mut self, suggested: &RECT) {
        let dpi = unsafe { GetDpiForWindow(self.hwnd) }.max(96) as i32;
        self.fonts = Fonts::new(dpi);
        self.apply_fonts();
        unsafe {
            let _ = SetWindowPos(
                self.hwnd,
                None,
                suggested.left,
                suggested.top,
                suggested.right - suggested.left,
                suggested.bottom - suggested.top,
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
        }
        self.layout();
    }
}

fn with_main<R>(f: impl FnOnce(&mut MainWindow) -> R) -> Option<R> {
    MAIN.with(|cell| match cell.try_borrow_mut() {
        Ok(mut guard) => guard.as_mut().map(f),
        Err(_) => None,
    })
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_SIZE => {
            with_main(|m| m.layout());
            LRESULT(0)
        }
        WM_TIMER if wparam.0 == ROUTE_FLASH_TIMER => {
            with_main(|m| m.flash_route(None));
            LRESULT(0)
        }
        WM_DRAWITEM => {
            let item = unsafe { &*(lparam.0 as *const DRAWITEMSTRUCT) };
            let drawn = MAIN.with(|cell| match cell.try_borrow() {
                Ok(guard) => guard
                    .as_ref()
                    .filter(|m| m.routes.contains(&item.hwndItem) || [m.carrier_plot, m.zoom_out, m.exobio.zoom_out, m.exobio.check, m.aliens.zoom_out].contains(&item.hwndItem) || m.codex.iter().any(|p| [p.check, p.zoom_out].contains(&item.hwndItem)))
                    .map(|m| match m.codex.iter().find(|p| p.check == item.hwndItem) {
                        Some(page) => page.draw_check(item),
                        None if m.exobio.check == item.hwndItem => m.exobio.draw_check(item),
                        None => m.draw_route(item),
                    }),
                Err(_) => None,
            });
            match drawn {
                Some(()) => LRESULT(1),
                None => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
            }
        }
        WM_TIMER if wparam.0 == FLASH_TIMER => {
            unsafe {
                let _ = KillTimer(Some(hwnd), FLASH_TIMER);
            }
            with_main(|m| m.sectors.end_flash());
            LRESULT(0)
        }
        WM_TIMER if wparam.0 == SHIP_TIMER => {
            with_main(|m| {
                if !unsafe { IsIconic(m.hwnd) }.as_bool() {
                    [&m.map.canvas, &m.exobio.canvas, &m.aliens.canvas].into_iter().chain(m.codex.iter().map(|p| &p.canvas)).for_each(Canvas::step_pulse);
                }
            });
            LRESULT(0)
        }
        WM_TIMER if wparam.0 == LOG_TIMER => {
            with_main(|m| m.log.poll());
            LRESULT(0)
        }
        WM_HSCROLL => {
            with_main(|m| {
                if m.fss_slider.0 as isize == lparam.0 {
                    m.fss_width_changed((wparam.0 & 0xffff) as u32 != TB_THUMBTRACK);
                }
            });
            LRESULT(0)
        }
        WM_COMMAND => {
            let code = ((wparam.0 >> 16) & 0xffff) as u32;
            if code == EN_KILLFOCUS {
                with_main(|m| {
                    if m.edsm_fields.iter().any(|f| f.0 as isize == lparam.0) {
                        push_ask(UiAsk::EdsmAccount { commander: window_text(m.edsm_fields[0]), key: window_text(m.edsm_fields[1]) });
                    }
                });
            }
            if code == CBN_EDITCHANGE || code == CBN_SELENDOK {
                with_main(|m| {
                    if m.sector_search.0 as isize == lparam.0 {
                        if code == CBN_EDITCHANGE {
                            m.search_changed();
                        } else {
                            m.search_picked();
                        }
                    }
                });
            }
            if code == CBN_SELCHANGE {
                with_main(|m| {
                    if m.combo.0 as isize == lparam.0 {
                        m.kind_changed();
                    }
                    if let Some(page) = m.codex.iter_mut().find(|p| p.combo.is_some_and(|c| c.0 as isize == lparam.0)) {
                        page.choice_changed();
                    }
                    if m.pref_combos.iter().any(|c| c.0 as isize == lparam.0) {
                        push_ask(UiAsk::Prefs(m.chosen_prefs()));
                    }
                });
            }
            if code == BN_CLICKED {
                with_main(|m| {
                    if m.pref_checks.iter().chain(&m.map_kind_checks).chain(&m.tour_kind_checks).chain(&m.publish_checks).any(|c| c.0 as isize == lparam.0) {
                        push_ask(UiAsk::Prefs(m.chosen_prefs()));
                    }
                    if m.keys.clicked(lparam.0) {
                        unsafe {
                            let _ = SetFocus(Some(m.hwnd));
                        }
                    }
                    if m.carrier_plot.0 as isize == lparam.0 {
                        m.plot_carrier();
                    }
                    if m.exobio.check.0 as isize == lparam.0 {
                        m.exobio.toggle();
                    }
                    if m.exobio.zoom_out.0 as isize == lparam.0 {
                        m.exobio.go_out();
                    }
                    if m.aliens.zoom_out.0 as isize == lparam.0 {
                        m.aliens.go_out();
                    }
                    for page in &mut m.codex {
                        if page.check.0 as isize == lparam.0 {
                            page.toggle();
                        }
                        if page.zoom_out.0 as isize == lparam.0 {
                            page.go_out();
                        }
                    }
                    if m.zoom_out.0 as isize == lparam.0 {
                        m.zoom_out();
                    }
                    if let Some(i) = m.routes.iter().position(|r| r.0 as isize == lparam.0) {
                        m.flash_route(Some(m.routes[i]));
                        push_ask(UiAsk::CarrierRoute { destination: CARRIER_BUTTONS[i].1.to_string() });
                    }
                });
            }
            LRESULT(0)
        }
        WM_CTLCOLORSTATIC => {
            let backdrop = MAIN.with(|cell| match cell.try_borrow() {
                Ok(guard) => guard.as_ref().filter(|m| m.backdrop.0 as isize == lparam.0).map(|m| LRESULT(m.band.0 as isize)),
                Err(_) => None,
            });
            backdrop.unwrap_or_else(|| unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) })
        }
        WM_CTLCOLOREDIT => {
            let coloured = MAIN.with(|cell| match cell.try_borrow() {
                Ok(guard) => guard
                    .as_ref()
                    .filter(|m| m.carrier_name.0 as isize == lparam.0 || unsafe { IsChild(m.sector_search, HWND(lparam.0 as *mut _)) }.as_bool())
                    .map(|m| m.colour_edit(HDC(wparam.0 as *mut _))),
                Err(_) => None,
            });
            coloured.unwrap_or_else(|| unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) })
        }
        WM_NOTIFY => {
            let header = unsafe { &*(lparam.0 as *const NMHDR) };
            if header.code == NM_DBLCLK {
                with_main(|m| {
                    if m.exobio.table.list == header.hwndFrom {
                        m.exobio.activated(lparam);
                    }
                    if m.aliens.table.list == header.hwndFrom {
                        m.aliens.activated(lparam);
                    }
                    if let Some(page) = m.codex.iter_mut().find(|p| p.table.list == header.hwndFrom) {
                        page.activated(lparam);
                    }
                    if m.sectors.list == header.hwndFrom
                        && let Some(name) = m.sectors.activated(lparam)
                    {
                        match m.galaxy_level().then(|| m.map.region_named(&name)) {
                            Some(Some(region_id)) => m.zoom_to(region_id),
                            Some(None) => {}
                            None => m.ask_sector_view(name, true),
                        }
                    }
                });
                return LRESULT(0);
            }
            if header.code == NM_CUSTOMDRAW || header.code == LVN_ITEMCHANGING {
                return MAIN.with(|cell| match cell.try_borrow() {
                    Ok(guard) => match guard.as_ref() {
                        Some(m) if m.codex.iter().any(|p| p.table.list == header.hwndFrom) => {
                            let page = m.codex.iter().find(|p| p.table.list == header.hwndFrom).expect("matched above");
                            if header.code == NM_CUSTOMDRAW { page.custom_draw(lparam) } else { page.picked(lparam) }
                        }
                        Some(m) if m.engineers.list == header.hwndFrom && header.code == NM_CUSTOMDRAW => {
                            m.engineers.custom_draw(lparam)
                        }
                        Some(m) if m.engineers.list == header.hwndFrom => m.engineers.select(lparam),
                        Some(m) if m.aliens.table.list == header.hwndFrom && header.code == NM_CUSTOMDRAW => m.aliens.custom_draw(lparam),
                        Some(m) if m.aliens.table.list == header.hwndFrom => m.aliens.picked(lparam),
                        Some(m) if m.sector_systems.list == header.hwndFrom && header.code == NM_CUSTOMDRAW => {
                            m.sector_systems.custom_draw(lparam)
                        }
                        Some(m) if m.sector_systems.list == header.hwndFrom => m.sector_systems.select(lparam),
                        Some(m) if m.sectors.list == header.hwndFrom && header.code != NM_CUSTOMDRAW && m.galaxy_level() => m.sectors.refuse_selection(lparam),
                        Some(m) if m.sectors.list == header.hwndFrom && header.code != NM_CUSTOMDRAW => {
                            if let Some(sector) = m.sectors.pick(lparam) {
                                let kind = &KINDS[m.map.kind()];
                                push_ask(UiAsk::SectorBest {
                                    sector,
                                    column: kind.column,
                                    kind: kind.name,
                                });
                                unsafe { SetTimer(Some(hwnd), FLASH_TIMER, FLASH_MS, None) };
                            }
                            LRESULT(1)
                        }
                        Some(m) if m.outcomes.list == header.hwndFrom && header.code == NM_CUSTOMDRAW => {
                            m.outcomes.custom_draw(lparam)
                        }
                        Some(m) if m.outcomes.list == header.hwndFrom => m.outcomes.refuse_selection(lparam),
                        Some(m) if m.exobio.table.list == header.hwndFrom && header.code == NM_CUSTOMDRAW => {
                            m.exobio.table.custom_draw(lparam)
                        }
                        Some(m) if m.exobio.table.list == header.hwndFrom => m.exobio.picked(lparam),
                        Some(m) if m.confirmed.list == header.hwndFrom && header.code == NM_CUSTOMDRAW => {
                            m.confirmed.custom_draw(lparam)
                        }
                        Some(m) if m.confirmed.list == header.hwndFrom => {
                            if let Some(system) = m.confirmed.picked(lparam).and_then(|i| m.confirmed_systems.get(i)).filter(|s| !s.is_empty())
                                && crate::win::clipboard::copy(system)
                            {
                                crate::say!("copied {system} to the clipboard");
                            }
                            LRESULT(1)
                        }
                        Some(m) => match m.table(header.hwndFrom) {
                            Some(t) if header.code == NM_CUSTOMDRAW => t.custom_draw(lparam),
                            Some(t) => t.refuse_selection(lparam),
                            None => LRESULT(0),
                        },
                        None => LRESULT(0),
                    },
                    Err(_) => {
                        if header.code == NM_CUSTOMDRAW {
                            unsafe {
                                let _ = InvalidateRect(Some(header.hwndFrom), None, false);
                            }
                        }
                        LRESULT(0)
                    }
                });
            }
            if header.code == TCN_SELCHANGE {
                with_main(|m| m.show_selected());
            } else if header.code == LVN_COLUMNCLICK {
                let column = unsafe { (*(lparam.0 as *const NMLISTVIEW)).iSubItem };
                let from = header.hwndFrom;
                with_main(|m| {
                    if let Some(t) = m.table_mut(from) {
                        t.sort_by(column as usize);
                    }
                });
            }
            LRESULT(0)
        }
        WM_DPICHANGED => {
            let suggested = unsafe { *(lparam.0 as *const RECT) };
            with_main(|m| m.dpi_changed(&suggested));
            LRESULT(0)
        }
        WM_DESTROY => {
            unsafe {
                let _ = KillTimer(Some(hwnd), LOG_TIMER);
                PostQuitMessage(0);
            }
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}
