use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTOPRIMARY, MONITORINFO, MonitorFromWindow, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, COLOR_BTNFACE, CreateFontW,
    DEFAULT_CHARSET, DeleteObject, FF_DONTCARE, FF_MODERN, FIXED_PITCH, FW_NORMAL, HBRUSH, HDC, HFONT, HGDIOBJ, OUT_DEFAULT_PRECIS, VARIABLE_PITCH,
    CreateSolidBrush, SetBkColor, SetTextColor, InvalidateRect,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{
    ICC_BAR_CLASSES, ICC_LISTVIEW_CLASSES, ICC_STANDARD_CLASSES, ICC_TAB_CLASSES, INITCOMMONCONTROLSEX, DRAWITEMSTRUCT, InitCommonControlsEx,
    LVN_COLUMNCLICK, LVN_ITEMCHANGING, NM_CUSTOMDRAW, NM_DBLCLK, NMHDR, NMLISTVIEW, TCIF_TEXT, TCITEMW, TCM_ADJUSTRECT, TCM_GETCURSEL,
    TCM_INSERTITEMW, TCN_SELCHANGE, WC_TABCONTROLW,
};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    BN_CLICKED, CBN_SELCHANGE, CW_USEDEFAULT, GetWindowTextLengthW, GetWindowTextW, IsIconic, CreateWindowExW, HWND_BOTTOM, DefWindowProcW,
    GetClientRect, GetSystemMetrics, HICON, IDC_ARROW, IMAGE_ICON, KillTimer, LR_DEFAULTCOLOR, LoadCursorW, LoadImageW, PostQuitMessage,
    RegisterClassExW, SM_CXICON, SM_CXSMICON, SW_HIDE, SW_SHOW, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER,
    SYSTEM_METRICS_INDEX, SendMessageW, SetTimer, SetWindowPos, ShowWindow, WINDOW_EX_STYLE, WM_COMMAND, WM_CTLCOLOREDIT, WM_CTLCOLORSTATIC,
    WM_DESTROY, WM_DRAWITEM, WM_DPICHANGED, WM_HSCROLL, WM_NOTIFY, WM_SETFONT, WM_SIZE, WM_TIMER, WNDCLASSEXW, WS_CLIPCHILDREN, WS_CLIPSIBLINGS,
    WS_OVERLAPPEDWINDOW, WS_TABSTOP, WS_VISIBLE,
};
use windows::core::{PCWSTR, PWSTR, w};

use crate::codex_map::{self, Catalogue};
use crate::loadout::Loadout;
use crate::database::{MapGrid, OutcomeRow, RegionExpected, SectorView, Stats};
use crate::hud::Pane;
use crate::kinds::KINDS;
use crate::market::Quotes;
use crate::row::Row;
use crate::theme::{MINIMAP_SHIP_STEP_MS, TABLE_ROW, TABLE_TEXT};
use crate::win::tabs::aliens::AliensPage;
use crate::win::tabs::carrier::{CarrierCard, CarrierTab, Section};
use crate::unsold::Unsold;
use crate::win::tabs::exobiology::ExobioPage;
use crate::win::tabs::legend::LegendView;
use crate::win::tabs::log::LogTab;
use crate::win::tabs::settings::SettingsTab;
use crate::win::tabs::ship::ShipTab;
use crate::win::tabs::shared::canvas::{Canvas, CarrierMark};
use crate::win::tabs::shared::codex_page::CodexPage;
use crate::win::tabs::shared::expected_table::colorref;
use crate::win::tabs::shared::map::{MapClick, MapView};
use crate::win::tabs::shared::page::{PageLayout, child, draw_band_button, is};
use crate::win::tabs::stars::StarsTab;
use crate::win::tabs::stats::StatsView;
use crate::win::tabs::*;

pub const TITLE: &str = "Explorers Companion";

const LOG_TIMER: usize = 1;
const LOG_POLL_MS: u32 = 250;
pub(super) const FLASH_TIMER: usize = 2;
pub(super) const FLASH_MS: u32 = 350;
pub(super) const ROUTE_FLASH_TIMER: usize = 3;
const SHIP_TIMER: usize = 4;
pub(super) const COPIED_TIMER: usize = 5;

const APP_ICON: u16 = 1;

pub(super) const MAP_BAND: i32 = 34;
const SECTOR_WIDTH: i32 = 360;
pub(super) const COMBO_DROP: i32 = 220;
pub(super) const CHECK_HEIGHT: i32 = 22;
const ZOOM_WIDTH: i32 = 90;
pub(super) const GAP: i32 = 8;

pub enum UiAsk {
    Prefs(crate::prefs::Prefs),
    EdsmAccount { commander: String, key: String },
    FssWidth { permille: u32, save: bool },
    HudPlace { pane: Pane, share: (u32, u32), save: bool },
    HudDefault(Pane),
    HudPlaces,
    MapRegions,
    RegionSectors { region_id: i64 },
    MapGrid,
    MapConfirmed,
    GreenGiants,
    MapCarriers,
    MapStations,
    ConfirmedKind { kind: &'static str, region: Option<i64>, sector: Option<String> },
    Stats,
    CodexKinds { catalogue: Catalogue },
    CodexSites { catalogue: Catalogue, region: u8 },
    ExobioCodex,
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
    static ASKS: RefCell<Vec<UiAsk>> = RefCell::new(vec![UiAsk::MapRegions, UiAsk::MapGrid, UiAsk::MapConfirmed, UiAsk::MapCarriers, UiAsk::MapStations, UiAsk::Outcomes]);
}

pub fn take_asks() -> Vec<UiAsk> {
    ASKS.with(|q| std::mem::take(&mut *q.borrow_mut()))
}

pub(super) fn push_ask(ask: UiAsk) {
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
        m.stars.show_regions(&rows);
        m.aliens.show_regions(rows.iter().filter_map(|r| Some((u8::try_from(r.id?).ok()?, r.region.clone()))));
    });
}

pub fn show_region_sectors(region_id: i64, rows: Vec<RegionExpected>, galaxy: [f64; KINDS.len()]) {
    with_main(|m| m.stars.map.show_region_sectors(region_id, rows, galaxy));
}

pub fn show_sector_names(names: Vec<String>) {
    with_main(|m| m.stars.show_names(names));
}

pub fn show_sector_view(view: SectorView, locate: bool) {
    with_main(|m| m.stars.show_sector_view(view, locate));
}

pub fn show_sectors(rows: Vec<RegionExpected>) {
    with_main(|m| m.stars.show_sectors(rows));
}

pub fn show_ship(pos: [f64; 3]) {
    with_main(|m| {
        m.stars.map.canvas.show_ship(pos);
        m.exobio.canvas.show_ship(pos);
        m.aliens.canvas.show_ship(pos);
        m.aliens.show_ship(pos);
        m.ship.show_position(pos);
        for page in m.codex_pages_mut() {
            page.canvas.show_ship(pos);
            page.show_ship(pos);
        }
        if let Some(page) = m.shown_codex() {
            ask_codex(page);
        }
    });
}

pub fn show_sector_cells(cells: Vec<(i64, String)>) {
    with_main(|m| {
        m.codex_pages_mut().for_each(|page| page.show_sectors(&cells));
        m.aliens.show_sectors(cells);
    });
}

pub fn show_carrier(sections: Vec<Section>, load: Option<(i64, i64)>) {
    with_main(|m| m.carrier.card.show_carrier(sections, load));
}

pub fn show_loadout(loadout: Loadout) {
    with_main(|m| m.ship.show(loadout));
}

pub fn show_tritium(quotes: Quotes) {
    with_main(|m| m.carrier.card.show_tritium(quotes));
}

pub fn show_publish_status(line: &str) {
    with_main(|m| m.settings.show_publish_status(line));
}

pub fn refresh_settings() {
    with_main(|m| m.settings.refresh_keys());
}

pub fn show_hud_places(shares: &[(u32, u32)]) {
    with_main(|m| m.settings.show_places(shares));
}

pub fn show_outcomes(rows: Vec<OutcomeRow>) {
    with_main(|m| m.settings.show_outcomes(&rows));
}

pub fn show_map_grid(grid: MapGrid) {
    let grid = Rc::new(grid);
    with_main(|m| {
        m.stars.map.canvas.show_grid(grid.clone());
        m.exobio.show_grid(grid.clone());
        m.codex_pages_mut().for_each(|page| page.show_grid(grid.clone()));
        m.aliens.show_grid(grid);
    });
}

pub fn show_confirmed_kind(rows: Vec<Row>) {
    with_main(|m| m.stars.show_confirmed_kind(&rows));
}

pub fn show_map_confirmed(kinds: Vec<String>, pts: Vec<[f64; 3]>) {
    with_main(|m| m.stars.map.show_confirmed(&kinds, &pts));
}

pub fn show_map_carriers(mark: CarrierMark, pts: &[[f64; 3]]) {
    with_main(|m| {
        m.stars.map.canvas.show_carriers(mark, pts);
        m.exobio.show_carriers(mark, pts);
        m.aliens.show_carriers(mark, pts);
        m.codex_pages_mut().for_each(|page| page.show_carriers(mark, pts));
    });
}

pub fn show_map_stations(stations: &[([f64; 3], bool)]) {
    with_main(|m| {
        m.stars.map.canvas.show_stations(stations);
        m.exobio.show_stations(stations);
        m.aliens.show_stations(stations);
        m.codex_pages_mut().for_each(|page| page.show_stations(stations));
    });
}

pub fn show_stats(stats: Stats) {
    with_main(|m| m.stats.show(stats));
}

pub fn show_codex_kinds(catalogue: Catalogue, regions: Vec<codex_map::Region>) {
    with_main(|m| m.codex_page_mut(catalogue).show(regions));
}

pub fn show_codex_sites(catalogue: Catalogue, region: u8, sites: Vec<codex_map::Site>) {
    with_main(|m| m.codex_page_mut(catalogue).show_sites(region, sites));
}

pub fn show_green_giants(giants: Vec<codex_map::GreenGiant>) {
    with_main(|m| m.bodies.show_giants(giants));
}

pub fn show_exobio_codex(regions: Vec<crate::exobio_codex::Region>) {
    with_main(|m| m.exobio.show(regions));
}

pub fn show_unsold(unsold: &Unsold) {
    with_main(|m| m.exobio.show_unsold(unsold));
}

pub(super) fn with_exobio<R>(hwnd: HWND, f: impl FnOnce(&mut ExobioPage) -> R) -> Option<R> {
    with_main(|m| m.exobio.owns(hwnd).then(|| f(&mut m.exobio))).flatten()
}

pub(super) fn with_aliens<R>(hwnd: HWND, f: impl FnOnce(&mut AliensPage) -> R) -> Option<R> {
    with_main(|m| m.aliens.owns(hwnd).then(|| f(&mut m.aliens))).flatten()
}

pub(super) fn with_codex<R>(hwnd: HWND, f: impl FnOnce(&mut CodexPage) -> R) -> Option<R> {
    with_main(|m| m.codex_pages_mut().find(|p| p.owns(hwnd)).map(f)).flatten()
}

pub(super) fn with_stats<R>(f: impl FnOnce(&mut StatsView) -> R) -> Option<R> {
    with_main(|m| f(&mut m.stats))
}

pub(super) fn with_legend<R>(f: impl FnOnce(&mut LegendView) -> R) -> Option<R> {
    with_main(|m| f(&mut m.legend))
}

pub(super) fn with_ship<R>(f: impl FnOnce(&mut ShipTab) -> R) -> Option<R> {
    with_main(|m| f(&mut m.ship))
}

pub(super) fn with_carrier<R>(f: impl FnOnce(&mut CarrierCard) -> R) -> Option<R> {
    with_main(|m| f(&mut m.carrier.card))
}

pub(super) fn with_map<R>(hwnd: HWND, f: impl FnOnce(&mut MapView) -> R) -> Option<R> {
    with_main(|m| (m.stars.map.canvas.hwnd == hwnd).then(|| f(&mut m.stars.map))).flatten()
}

pub(super) fn window_text(hwnd: HWND) -> String {
    let mut buffer = vec![0u16; unsafe { GetWindowTextLengthW(hwnd) } as usize + 1];
    let len = unsafe { GetWindowTextW(hwnd, &mut buffer) } as usize;
    String::from_utf16_lossy(&buffer[..len])
}

pub(super) fn confirmed_scope_check() {
    with_main(|m| m.stars.check_confirmed());
}

pub(super) fn map_clicked(click: MapClick) {
    with_main(|m| m.stars.map_clicked(click));
}

pub(super) fn add_tab(tabs: HWND, index: usize, label: &str) {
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

pub struct MainWindow {
    hwnd: HWND,
    tabs: HWND,
    pages: Vec<Vec<HWND>>,
    backdrop: HWND,
    stars: StarsTab,
    exobio: ExobioPage,
    geology: CodexPage,
    aliens: AliensPage,
    poi: CodexPage,
    bodies: CodexPage,
    carrier: CarrierTab,
    stats: StatsView,
    ship: ShipTab,
    legend: LegendView,
    settings: SettingsTab,
    log: LogTab,
    band: HBRUSH,
    fonts: Fonts,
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
            let inst: HINSTANCE = instance.into();
            let tabs = child(hwnd, inst, WC_TABCONTROLW, WINDOW_EX_STYLE::default(), WS_VISIBLE | WS_CLIPSIBLINGS | WS_TABSTOP, "")?;
            let backdrop = child(hwnd, inst, w!("STATIC"), WINDOW_EX_STYLE::default(), WS_CLIPSIBLINGS, "")?;
            let log = LogTab::create(hwnd, inst, log_path)?;
            let stars = StarsTab::create(hwnd, inst)?;
            let aliens = AliensPage::create(hwnd, inst)?;
            let carrier = CarrierTab::create(hwnd, inst)?;
            let stats = StatsView::create(hwnd, inst)?;
            let ship = ShipTab::create(hwnd, inst)?;
            let legend = LegendView::create(hwnd, inst)?;
            let poi = poi::create(hwnd, inst)?;
            let geology = geology::create(hwnd, inst)?;
            let bodies = bodies::create(hwnd, inst)?;
            let exobio = ExobioPage::create(hwnd, inst)?;
            let settings = SettingsTab::create(hwnd, inst)?;
            for control in [backdrop, settings.tabs, tabs] {
                let _ = SetWindowPos(control, Some(HWND_BOTTOM), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            }
            let mut pages = vec![Vec::new(); TAB_NAMES.len()];
            pages[STARS_TAB] = stars.controls();
            pages[EXOBIO_TAB] = exobio.controls();
            pages[GEOLOGY_TAB] = geology.controls();
            pages[ALIENS_TAB] = aliens.controls();
            pages[POI_TAB] = poi.controls();
            pages[BODIES_TAB] = bodies.controls();
            pages[SHIP_TAB] = [vec![backdrop], ship.controls()].concat();
            pages[CARRIER_TAB] = carrier.controls();
            pages[STATS_TAB] = vec![stats.hwnd];
            pages[LEGEND_TAB] = vec![legend.sheet.hwnd];
            pages[SETTINGS_TAB] = vec![settings.tabs];
            pages[LOG_TAB] = vec![backdrop, log.edit];
            let mut window = MainWindow {
                hwnd,
                tabs,
                pages,
                backdrop,
                stars,
                exobio,
                geology,
                aliens,
                poi,
                bodies,
                carrier,
                stats,
                ship,
                legend,
                settings,
                log,
                band: CreateSolidBrush(colorref(TABLE_ROW)),
                fonts: Fonts::new(dpi),
            };
            for (i, name) in TAB_NAMES.iter().enumerate() {
                add_tab(window.tabs, i, name);
            }
            window.apply_fonts();
            window.layout();
            window.show_selected();
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            Ok(window)
        }
    }

    fn codex_pages(&self) -> impl Iterator<Item = &CodexPage> {
        [&self.poi, &self.geology, &self.bodies, &self.stars.types].into_iter()
    }

    fn codex_pages_mut(&mut self) -> impl Iterator<Item = &mut CodexPage> {
        [&mut self.poi, &mut self.geology, &mut self.bodies, &mut self.stars.types].into_iter()
    }

    fn codex_page_mut(&mut self, catalogue: Catalogue) -> &mut CodexPage {
        match catalogue {
            Catalogue::Poi => &mut self.poi,
            Catalogue::Geology => &mut self.geology,
            Catalogue::Bodies => &mut self.bodies,
            Catalogue::Stars => &mut self.stars.types,
        }
    }

    fn apply_fonts(&mut self) {
        let (ui, small, big) = (self.fonts.ui, self.fonts.small, self.fonts.big);
        send(self.tabs, WM_SETFONT, ui.0 as usize, 1);
        send(self.log.edit, WM_SETFONT, self.fonts.mono.0 as usize, 1);
        self.stars.set_fonts(ui, small);
        self.exobio.set_fonts(ui, small);
        self.geology.set_fonts(ui, small);
        self.aliens.set_fonts(ui, small);
        self.poi.set_fonts(ui, small);
        self.bodies.set_fonts(ui, small);
        self.carrier.set_fonts(ui, small, big);
        self.stats.set_fonts(ui, small);
        self.ship.set_fonts(ui, small, big);
        self.legend.set_fonts(big, small);
        self.settings.set_fonts(ui);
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
        for whole in [self.backdrop, self.stats.hwnd, self.legend.sheet.hwnd] {
            place(whole, page.left, page.top, w, h);
        }
        place(self.log.edit, page.left + px(GAP), page.top + px(GAP), w - 2 * px(GAP), h - 2 * px(GAP));
        let l = PageLayout {
            page,
            band: px(MAP_BAND),
            gap: px(GAP),
            line: px(CHECK_HEIGHT),
            button_w: px(ZOOM_WIDTH),
            list_w: px(SECTOR_WIDTH).min(w / 2),
            dpi,
        };
        self.stars.layout(&l);
        self.exobio.layout(&l);
        self.geology.layout(&l);
        self.aliens.layout(&l);
        self.poi.layout(&l);
        self.bodies.layout(&l);
        self.carrier.layout(&l);
        self.ship.layout(&l);
        self.settings.layout(&l);
    }

    fn selected(&self) -> usize {
        send(self.tabs, TCM_GETCURSEL, 0, 0).max(0) as usize
    }

    fn show_selected(&self) {
        let selected = self.selected();
        self.stars.set_on_screen(selected == STARS_TAB);
        if let Some(page) = self.shown_codex() {
            ask_codex(page);
        }
        match selected {
            EXOBIO_TAB => {
                push_ask(UiAsk::ExobioCodex);
            }
            CARRIER_TAB => push_ask(UiAsk::Carrier),
            STATS_TAB => push_ask(UiAsk::Stats),
            SETTINGS_TAB => push_ask(UiAsk::Outcomes),
            _ => {}
        }
        if (selected == ALIENS_TAB && self.aliens.needs_sectors()) || self.shown_codex().is_some_and(CodexPage::needs_sectors) {
            push_ask(UiAsk::SectorCells);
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
        self.settings.show(selected == SETTINGS_TAB);
        if selected == STARS_TAB {
            self.stars.show_mode();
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
        match self.selected() {
            GEOLOGY_TAB => Some(&self.geology),
            POI_TAB => Some(&self.poi),
            BODIES_TAB => Some(&self.bodies),
            STARS_TAB if self.stars.shows_types() => Some(&self.stars.types),
            _ => None,
        }
    }

    fn draw_item(&self, item: &DRAWITEMSTRUCT) -> bool {
        let from = item.hwndItem;
        if let Some(page) = self.codex_pages().find(|p| p.check == from) {
            page.draw_check(item);
        } else if self.exobio.check == from {
            self.exobio.draw_check(item);
        } else if [self.stars.zoom_out, self.exobio.zoom_out, self.aliens.zoom_out].contains(&from) || self.codex_pages().any(|p| p.zoom_out == from) {
            draw_band_button(item, self.fonts.ui, false);
        } else {
            return self.carrier.draw_item(item, self.fonts.ui) || self.ship.draw_item(item, self.fonts.ui);
        }
        true
    }

    fn command(&mut self, code: u32, from: isize) {
        self.stars.command(code, from);
        self.settings.command(code, from);
        if code == CBN_SELCHANGE
            && let Some(page) = self.codex_pages_mut().find(|p| p.combo.is_some_and(|c| is(c, from)))
        {
            page.choice_changed();
        }
        if code != BN_CLICKED {
            return;
        }
        self.carrier.clicked(from);
        self.ship.clicked(from);
        if is(self.exobio.check, from) {
            self.exobio.toggle();
        }
        if is(self.exobio.zoom_out, from) {
            self.exobio.go_out();
        }
        if is(self.aliens.zoom_out, from) {
            self.aliens.go_out();
        }
        for page in self.codex_pages_mut() {
            if is(page.check, from) {
                page.toggle();
            }
            if is(page.zoom_out, from) {
                page.go_out();
            }
        }
    }

    fn activated(&mut self, list: HWND, lparam: LPARAM) {
        if self.exobio.table.list == list {
            self.exobio.activated(lparam);
        }
        if self.aliens.table.list == list {
            self.aliens.activated(lparam);
        }
        if let Some(page) = self.codex_pages_mut().find(|p| p.table.list == list) {
            page.activated(lparam);
        }
        self.stars.activated(list, lparam);
    }

    fn list_changed(&self, header: &NMHDR, lparam: LPARAM) -> LRESULT {
        let drawing = header.code == NM_CUSTOMDRAW;
        let list = header.hwndFrom;
        if let Some(page) = self.codex_pages().find(|p| p.table.list == list) {
            return if drawing { page.custom_draw(lparam) } else { page.picked(lparam) };
        }
        if self.aliens.table.list == list {
            return if drawing { self.aliens.custom_draw(lparam) } else { self.aliens.picked(lparam) };
        }
        if self.exobio.table.list == list {
            return if drawing { self.exobio.table.custom_draw(lparam) } else { self.exobio.picked(lparam) };
        }
        self.stars.list_changed(header, lparam).or_else(|| self.settings.list_changed(header, lparam)).unwrap_or(LRESULT(0))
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
            with_main(|m| m.carrier.flash_route(None));
            LRESULT(0)
        }
        WM_TIMER if wparam.0 == COPIED_TIMER => {
            with_main(|m| m.ship.end_copied());
            LRESULT(0)
        }
        WM_DRAWITEM => {
            let item = unsafe { &*(lparam.0 as *const DRAWITEMSTRUCT) };
            let drawn = MAIN.with(|cell| cell.try_borrow().is_ok_and(|guard| guard.as_ref().is_some_and(|m| m.draw_item(item))));
            if drawn { LRESULT(1) } else { unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) } }
        }
        WM_TIMER if wparam.0 == FLASH_TIMER => {
            unsafe {
                let _ = KillTimer(Some(hwnd), FLASH_TIMER);
            }
            with_main(|m| m.stars.end_flash());
            LRESULT(0)
        }
        WM_TIMER if wparam.0 == SHIP_TIMER => {
            with_main(|m| {
                if !unsafe { IsIconic(m.hwnd) }.as_bool() {
                    [&m.stars.map.canvas, &m.exobio.canvas, &m.aliens.canvas].into_iter().chain(m.codex_pages().map(|p| &p.canvas)).for_each(Canvas::step_pulse);
                }
            });
            LRESULT(0)
        }
        WM_TIMER if wparam.0 == LOG_TIMER => {
            with_main(|m| m.log.poll());
            LRESULT(0)
        }
        WM_HSCROLL => {
            with_main(|m| m.settings.scrolled(lparam.0, (wparam.0 & 0xffff) as u32));
            LRESULT(0)
        }
        WM_COMMAND => {
            with_main(|m| m.command(((wparam.0 >> 16) & 0xffff) as u32, lparam.0));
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
                    .filter(|m| is(m.carrier.name, lparam.0) || m.stars.owns_edit(HWND(lparam.0 as *mut _)))
                    .map(|m| m.colour_edit(HDC(wparam.0 as *mut _))),
                Err(_) => None,
            });
            coloured.unwrap_or_else(|| unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) })
        }
        WM_NOTIFY => {
            let header = unsafe { &*(lparam.0 as *const NMHDR) };
            if header.code == NM_DBLCLK {
                with_main(|m| m.activated(header.hwndFrom, lparam));
                return LRESULT(0);
            }
            if header.code == NM_CUSTOMDRAW || header.code == LVN_ITEMCHANGING {
                return MAIN.with(|cell| match cell.try_borrow() {
                    Ok(guard) => guard.as_ref().map_or(LRESULT(0), |m| m.list_changed(header, lparam)),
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
                with_main(|m| m.stars.sort_by(from, column as usize));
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
