use windows::Win32::UI::Controls::DRAWITEMSTRUCT;
use windows::Win32::UI::WindowsAndMessaging::{ES_AUTOHSCROLL, WINDOW_STYLE, WM_SETFONT, WS_EX_CLIENTEDGE, WS_TABSTOP};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, RECT, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, DRAW_TEXT_FORMAT, DT_CENTER, DT_LEFT, DT_RIGHT, DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER, DT_END_ELLIPSIS, DrawTextW, EndPaint,
    GetTextExtentPoint32W, HDC, HFONT, HGDIOBJ, InvalidateRect, PAINTSTRUCT, SelectObject, SetBkMode, SetTextColor,
    TRANSPARENT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, GetClientRect, IDC_ARROW, KillTimer, LoadCursorW, RegisterClassExW, SetTimer,
    WINDOW_EX_STYLE, WM_ERASEBKGND, WM_LBUTTONDOWN, WM_PAINT, WM_SETCURSOR, WM_TIMER, WNDCLASSEXW, WS_CHILD, WS_CLIPSIBLINGS,
};
use windows::core::{PCWSTR, w};

use crate::database::CARRIER_RANGE_LY;
use crate::game_api::journal::route_tritium;
use crate::market::{BULK_SUPPLY, FRESH_DAYS, Quote, Quotes, RADIUS_LY, Search, Tritium};
use crate::table::{light_years, thousands_i};
use crate::theme::{Role, FLASH_TEXT, HEADER_BG, HEADER_LINE, HEADER_TEXT, MAP_LABEL, Rgb, TABLE_FLASH, TABLE_ROW, TABLE_TEXT};
use crate::win::clipboard;

use crate::win::tabs::shared::copy_icon::{self, COPIED_MS};
use crate::win::tabs::shared::expected_table::{colorref, fill};
use crate::say;
use crate::win::main_window::{self, CHECK_HEIGHT, GAP, UiAsk, place, push_ask, send, window_text};
use crate::win::tabs::shared::page::{PageLayout, button, child, darken, draw_band_button, is, raise};

const ROUTE_WIDTH: i32 = 130;
const PLOT_CARRIER: &str = "Plot carrier route";
const CARRIER_BUTTONS: [(&str, &str); 2] = [("To Shinrarta", "Shinrarta Dezhra"), ("To Colonia", "Colonia")];
const SEARCH_WIDTH: i32 = 280;
const ROUTE_FLASH_MS: u32 = 350;

const PAD: i32 = 8;
const LABEL_W: i32 = 96;
const ROW_GAP: i32 = 6;
const SECTION_GAP: i32 = 18;
const BUTTON_W: i32 = 64;
const ARROW_W: i32 = 32;
const CELL_GAP: i32 = 28;
const BUTTON_GAP: i32 = 12;
const FLASH_TIMER: usize = 1;
const FLASH_MS: u32 = 350;
const PLOT: &str = "Plot";
const BACK: &str = "\u{25C0}";
const FORWARD: &str = "\u{25B6}";
const DISTANCE: &str = "DISTANCE";
const TRITIUM: &str = "TRITIUM";

pub type Cell = (String, Rgb);

#[derive(Clone, Debug)]
pub struct Field {
    pub label: String,
    pub value: String,
    pub copy: bool,
    pub plot: bool,
    pub cells: Option<[Cell; 2]>,
    pub step: Option<Search>,
}

#[derive(Clone, Debug)]
enum Press {
    Copy(String),
    Plot(String),
    Step(Search, i32),
}

impl Field {
    pub fn text(label: &str, value: impl Into<String>) -> Field {
        Field { label: label.to_string(), value: value.into(), copy: false, plot: false, cells: None, step: None }
    }

    pub fn system(label: &str, value: impl Into<String>) -> Field {
        let value = value.into();
        Field { copy: !value.is_empty(), ..Field::text(label, value) }
    }

    pub fn destination(label: &str, value: impl Into<String>) -> Field {
        Field { plot: true, ..Field::system(label, value) }
    }

    pub fn with(self, distance: Cell, tritium: Cell) -> Field {
        Field { cells: Some([distance, tritium]), ..self }
    }
}

pub fn ly_cell(ly: Option<f64>) -> Cell {
    (ly.map(|d| format!("{} Ly", light_years(d))).unwrap_or_default(), TABLE_TEXT)
}

pub fn tons_cell(need: Option<(i64, i64)>) -> Cell {
    match need {
        Some((need, tank)) if need > tank => (format!("{need} t"), Role::Hot.rgb()),
        Some((need, _)) => (format!("{need} t"), TABLE_TEXT),
        None => ("unknown".to_string(), TABLE_TEXT),
    }}

#[derive(Clone, Debug)]
pub struct Section {
    pub heading: String,
    pub fields: Vec<Field>,
}

pub struct CarrierCard {
    pub hwnd: HWND,
    carrier: Vec<Section>,
    load: Option<(i64, i64)>,
    tritium: Quotes,
    picks: [usize; 2],
    buttons: Vec<(RECT, Press)>,
    flash: Option<usize>,
    font: HFONT,
    small: HFONT,
    big: HFONT,
    top: i32,
}

pub fn trip_tritium(dist_ly: f64, load: Option<(i64, i64)>) -> Option<(i64, i64)> {
    let jumps = (dist_ly / CARRIER_RANGE_LY).ceil().max(1.0);
    load.map(|(used, tank)| (route_tritium(std::iter::repeat_n(dist_ly / jumps, jumps as usize), used, tank), tank))
}

fn slot(search: Search) -> usize {
    match search {
        Search::Cheapest => 0,
        Search::Bulk => 1,
    }
}

fn age(q: &Quote) -> String {
    match q.age_days {
        Some(0) => "updated today".to_string(),
        Some(1) => "updated 1 day ago".to_string(),
        Some(d) => format!("updated {d} days ago"),
        None => "update time unknown".to_string(),
    }
}

fn tritium_section(heading: String, t: &Tritium, none: String, load: Option<(i64, i64)>, search: Search, pick: usize) -> Section {
    let status = |s: String| Section { heading: heading.clone(), fields: vec![Field::text("Status", s)] };
    match t {
        Tritium::Waiting => status("waiting for the carrier's position".into()),
        Tritium::Searching => status("asking Spansh\u{2026}".into()),
        Tritium::NoneNear => status(format!("{none} (prices from the last {FRESH_DAYS} days)")),
        Tritium::Failed(e) => status(format!("Spansh did not answer: {e}")),
        Tritium::Found(all) => {
            let pick = pick.min(all.len() - 1);
            let q = &all[pick];
            let heading = if all.len() > 1 { format!("{heading}  \u{00B7}  {} of {}", pick + 1, all.len()) } else { heading };
            let system = Field { step: (all.len() > 1).then_some(search), ..Field::destination("System", q.system.clone()) }
                .with(ly_cell(Some(q.dist_ly)), tons_cell(trip_tritium(q.dist_ly, load)));
            let fields = vec![
                system,
                Field::text("Station", format!("{}  \u{00B7}  {}", q.station, q.station_type)),
                Field::text("Price", format!("{} Cr  \u{00B7}  {} t in stock  \u{00B7}  {}", thousands_i(q.price), thousands_i(q.supply), age(q))),
            ];
            Section { heading, fields }
        }
    }
}

fn extent(dc: HDC, text: &str) -> SIZE {
    let wide: Vec<u16> = text.encode_utf16().collect();
    let mut size = SIZE::default();
    unsafe {
        let _ = GetTextExtentPoint32W(dc, &wide, &mut size);
    }
    size
}

fn text(dc: HDC, font: HFONT, s: &str, colour: Rgb, mut area: RECT, format: DRAW_TEXT_FORMAT) {
    let mut wide: Vec<u16> = s.encode_utf16().collect();
    unsafe {
        SelectObject(dc, HGDIOBJ(font.0));
        SetTextColor(dc, colorref(colour));
        DrawTextW(dc, &mut wide, &mut area, format | DT_SINGLELINE | DT_NOPREFIX);
    }
}

impl CarrierCard {
    pub fn create(parent: HWND, instance: HINSTANCE) -> Result<CarrierCard, String> {
        unsafe {
            let class = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(wndproc),
                hInstance: GetModuleHandleW(None).map_err(|e| e.to_string())?.into(),
                hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
                lpszClassName: w!("EdOverlayCarrier"),
                ..Default::default()
            };
            RegisterClassExW(&class);
            let hwnd = CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("EdOverlayCarrier"),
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
            .map_err(|e| e.to_string())?;
            Ok(CarrierCard {
                hwnd,
                carrier: Vec::new(),
                load: None,
                tritium: Quotes::all(Tritium::Waiting),
                picks: [0, 0],
                buttons: Vec::new(),
                flash: None,
                font: HFONT::default(),
                small: HFONT::default(),
                big: HFONT::default(),
                top: 0,
            })
        }
    }

    pub fn set_top(&mut self, top: i32) {
        if top != self.top {
            self.top = top;
            self.invalidate();
        }
    }

    pub fn set_fonts(&mut self, font: HFONT, small: HFONT, big: HFONT) {
        (self.font, self.small, self.big) = (font, small, big);
        self.invalidate();
    }

    pub fn show_carrier(&mut self, sections: Vec<Section>, load: Option<(i64, i64)>) {
        self.carrier = sections;
        self.load = load;
        self.invalidate();
    }

    pub fn show_tritium(&mut self, quotes: Quotes) {
        self.tritium = quotes;
        self.picks = [0, 0];
        self.invalidate();
    }

    fn invalidate(&self) {
        unsafe {
            let _ = InvalidateRect(Some(self.hwnd), None, false);
        }
    }

    fn sections(&self) -> Vec<Section> {
        let mut all = self.carrier.clone();
        all.push(tritium_section(
            "Tritium, cheapest".into(),
            &self.tritium.cheapest,
            format!("no station sells it within {} Ly", light_years(RADIUS_LY.into())),
            self.load,
            Search::Cheapest,
            self.picks[0],
        ));
        all.push(tritium_section(
            format!("Tritium, {} t or more", thousands_i(BULK_SUPPLY)),
            &self.tritium.bulk,
            format!("no station holds {} t", thousands_i(BULK_SUPPLY)),
            self.load,
            Search::Bulk,
            self.picks[1],
        ));
        all
    }

    fn paint(&mut self) {
        let dpi = unsafe { GetDpiForWindow(self.hwnd) }.max(96) as i32;
        let px = |v: i32| v * dpi / 96;
        let mut client = RECT::default();
        let mut ps = PAINTSTRUCT::default();
        let sections = self.sections();
        let mut buttons = Vec::new();
        unsafe {
            let _ = GetClientRect(self.hwnd, &mut client);
            let dc = BeginPaint(self.hwnd, &mut ps);
            fill(dc, client, TABLE_ROW);
            SetBkMode(dc, TRANSPARENT);
            let old = SelectObject(dc, HGDIOBJ(self.big.0));
            let line_big = extent(dc, "Hg").cy + px(ROW_GAP);
            SelectObject(dc, HGDIOBJ(self.small.0));
            let line_small = extent(dc, "Hg").cy;
            let (left, right) = (client.left + px(PAD), client.right - px(PAD));
            let value_left = left + px(LABEL_W);
            let head_w = |s: &str| extent(dc, s).cx;
            let (dist_head, trit_head) = (head_w(DISTANCE), head_w(TRITIUM));
            SelectObject(dc, HGDIOBJ(self.big.0));
            let rows: Vec<(&Field, &[Cell; 2])> = sections.iter().flat_map(|s| &s.fields).filter_map(|f| Some((f, f.cells.as_ref()?))).collect();
            let name_w = rows.iter().map(|(f, _)| extent(dc, &f.value).cx).max().unwrap_or(0);
            let cell_w = |i: usize, head: i32| rows.iter().map(|(_, c)| extent(dc, &c[i].0).cx).max().unwrap_or(0).max(head);
            let (dist_w, trit_w) = (cell_w(0, dist_head), cell_w(1, trit_head));
            let dist_left = value_left + name_w + px(CELL_GAP);
            let trit_left = dist_left + dist_w + px(CELL_GAP);
            let cell_rects = [(dist_left, dist_left + dist_w), (trit_left, trit_left + trit_w)];
            let mut y = client.top + self.top + px(PAD);
            for (i, section) in sections.iter().enumerate() {
                if i > 0 {
                    y += px(SECTION_GAP) / 2;
                    fill(dc, RECT { left, right, top: y, bottom: y + 1 }, HEADER_LINE);
                    y += px(SECTION_GAP) / 2;
                }
                let heading = section.heading.to_uppercase();
                let head = RECT { left, right, top: y, bottom: y + line_small };
                text(dc, self.small, &heading, HEADER_TEXT, head, DT_LEFT);
                if section.fields.iter().any(|f| f.cells.is_some()) {
                    for ((l, r), label) in cell_rects.iter().zip([DISTANCE, TRITIUM]) {
                        text(dc, self.small, label, HEADER_TEXT, RECT { left: *l, right: *r, ..head }, DT_RIGHT);
                    }
                }
                y += line_small + px(ROW_GAP);
                for field in &section.fields {
                    let row = RECT { left, right, top: y, bottom: y + line_big - px(ROW_GAP) };
                    text(dc, self.font, &field.label, TABLE_TEXT, RECT { right: value_left, ..row }, DT_LEFT | DT_VCENTER);
                    let mut presses = Vec::new();
                    if let Some(search) = field.step {
                        presses.push((BACK, ARROW_W, Press::Step(search, -1)));
                        presses.push((FORWARD, ARROW_W, Press::Step(search, 1)));
                    }
                    if field.plot && field.copy {
                        presses.push((PLOT, BUTTON_W, Press::Plot(field.value.clone())));
                    }
                    if field.copy {
                        presses.push(("", copy_icon::WIDTH, Press::Copy(field.value.clone())));
                    }
                    let buttons_left = right - presses.iter().map(|(_, w, _)| px(w + BUTTON_GAP)).sum::<i32>();
                    let colour = if field.copy { MAP_LABEL } else { TABLE_TEXT };
                    let value_right = if field.cells.is_some() { dist_left - px(CELL_GAP) / 2 } else { buttons_left };
                    text(dc, self.big, &field.value, colour, RECT { left: value_left, right: value_right.min(buttons_left), ..row }, DT_LEFT | DT_VCENTER | DT_END_ELLIPSIS);
                    for ((l, r), (s, rgb)) in cell_rects.iter().zip(field.cells.iter().flatten()) {
                        text(dc, self.big, s, *rgb, RECT { left: *l, right: *r, ..row }, DT_RIGHT | DT_VCENTER);
                    }
                    let mut bx = buttons_left + px(BUTTON_GAP);
                    for (label, w, press) in presses {
                        let button = RECT { left: bx, right: bx + px(w), top: row.top, bottom: row.bottom };
                        let pressed = self.flash == Some(buttons.len());
                        if matches!(press, Press::Copy(_)) {
                            copy_icon::draw(dc, button, dpi, pressed, TABLE_ROW);
                        } else {
                            draw_button(dc, self.font, button, label, pressed);
                        }
                        buttons.push((button, press));
                        bx += px(w + BUTTON_GAP);
                    }
                    y += line_big;
                }
            }
            SelectObject(dc, old);
            let _ = EndPaint(self.hwnd, &ps);
        }
        self.buttons = buttons;
    }

    fn button_at(&self, x: i32, y: i32) -> Option<usize> {
        self.buttons.iter().position(|(r, _)| x >= r.left && x < r.right && y >= r.top && y < r.bottom)
    }

    fn click(&mut self, x: i32, y: i32) {
        let Some(i) = self.button_at(x, y) else { return };
        let flash_ms = if matches!(self.buttons[i].1, Press::Copy(_)) { COPIED_MS } else { FLASH_MS };
        match self.buttons[i].1.clone() {
            Press::Copy(system) => {
                if !clipboard::copy(&system) {
                    return;
                }
                say!("copied {system} to the clipboard");
            }
            Press::Plot(system) => main_window::plot_carrier_to(system),
            Press::Step(search, d) => {
                let list = match search {
                    Search::Cheapest => &self.tritium.cheapest,
                    Search::Bulk => &self.tritium.bulk,
                };
                if let Tritium::Found(all) = list {
                    let pick = &mut self.picks[slot(search)];
                    *pick = (*pick as i32 + d).rem_euclid(all.len() as i32) as usize;
                }
            }
        }
        self.flash = Some(i);
        self.invalidate();
        unsafe {
            SetTimer(Some(self.hwnd), FLASH_TIMER, flash_ms, None);
        }
    }

    fn end_flash(&mut self) {
        unsafe {
            let _ = KillTimer(Some(self.hwnd), FLASH_TIMER);
        }
        self.flash = None;
        self.invalidate();
    }
}

fn draw_button(dc: HDC, font: HFONT, r: RECT, label_text: &str, pressed: bool) {
    let (back, label) = if pressed { (TABLE_FLASH, FLASH_TEXT) } else { (HEADER_BG, HEADER_TEXT) };
    fill(dc, r, back);
    for edge in [
        RECT { bottom: r.top + 1, ..r },
        RECT { top: r.bottom - 1, ..r },
        RECT { right: r.left + 1, ..r },
        RECT { left: r.right - 1, ..r },
    ] {
        fill(dc, edge, HEADER_LINE);
    }
    text(dc, font, label_text, label, r, DT_CENTER | DT_VCENTER);
}

fn point(lparam: LPARAM) -> (i32, i32) {
    ((lparam.0 & 0xffff) as i16 as i32, ((lparam.0 >> 16) & 0xffff) as i16 as i32)
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => {
            if main_window::with_carrier(|c| c.paint()).is_none() {
                return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
            }
            LRESULT(0)
        }
        WM_ERASEBKGND => LRESULT(1),
        WM_SETCURSOR if main_window::with_carrier(|c| copy_icon::hand(hwnd, |x, y| c.button_at(x, y).is_some())).unwrap_or(false) => LRESULT(1),
        WM_LBUTTONDOWN => {
            let (x, y) = point(lparam);
            main_window::with_carrier(|c| c.click(x, y));
            LRESULT(0)
        }
        WM_TIMER if wparam.0 == FLASH_TIMER => {
            main_window::with_carrier(|c| c.end_flash());
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

pub struct CarrierTab {
    parent: HWND,
    pub card: CarrierCard,
    pub name: HWND,
    plot: HWND,
    routes: Vec<HWND>,
    flash: Option<HWND>,
}

impl CarrierTab {
    pub fn create(parent: HWND, instance: HINSTANCE) -> Result<CarrierTab, String> {
        let card = CarrierCard::create(parent, instance)?;
        let routes = CARRIER_BUTTONS.iter().map(|(label, _)| button(parent, instance, label)).collect::<Result<Vec<_>, _>>()?;
        let name = child(parent, instance, w!("EDIT"), WS_EX_CLIENTEDGE, WS_TABSTOP | WINDOW_STYLE(ES_AUTOHSCROLL as u32), "")?;
        darken(name);
        let plot = button(parent, instance, PLOT_CARRIER)?;
        routes.iter().chain([&name, &plot]).for_each(|c| raise(*c));
        Ok(CarrierTab { parent, card, name, plot, routes, flash: None })
    }

    pub fn controls(&self) -> Vec<HWND> {
        [vec![self.name, self.plot], self.routes.clone(), vec![self.card.hwnd]].concat()
    }

    pub fn set_fonts(&mut self, font: HFONT, small: HFONT, big: HFONT) {
        self.card.set_fonts(font, small, big);
        for control in self.routes.iter().chain([&self.name, &self.plot]) {
            send(*control, WM_SETFONT, font.0 as usize, 1);
        }
    }

    pub fn layout(&mut self, l: &PageLayout) {
        let (left, top) = (l.page.left, l.page.top);
        place(self.name, left + l.gap, top + l.px(5), l.px(SEARCH_WIDTH), l.px(CHECK_HEIGHT + 2));
        place(self.plot, left + l.px(GAP * 2 + SEARCH_WIDTH), top + l.px(4), l.px(ROUTE_WIDTH), l.px(CHECK_HEIGHT + 4));
        for (i, &route) in self.routes.iter().enumerate() {
            let x = left + l.px(GAP * 2 + SEARCH_WIDTH + (GAP + ROUTE_WIDTH) * (i as i32 + 1));
            place(route, x, top + l.px(4), l.px(ROUTE_WIDTH), l.px(CHECK_HEIGHT + 4));
        }
        place(self.card.hwnd, left, top, l.page.right - left, l.page.bottom - top);
        self.card.set_top(l.band);
    }

    pub fn draw_item(&self, item: &DRAWITEMSTRUCT, font: HFONT) -> bool {
        let ours = self.routes.contains(&item.hwndItem) || self.plot == item.hwndItem;
        if ours {
            draw_band_button(item, font, self.flash == Some(item.hwndItem));
        }
        ours
    }

    pub fn clicked(&mut self, from: isize) {
        if is(self.plot, from) {
            self.plot_carrier();
        }
        if let Some(i) = self.routes.iter().position(|r| is(*r, from)) {
            self.flash_route(Some(self.routes[i]));
            push_ask(UiAsk::CarrierRoute { destination: CARRIER_BUTTONS[i].1.to_string() });
        }
    }

    pub fn flash_route(&mut self, button: Option<HWND>) {
        let previous = std::mem::replace(&mut self.flash, button);
        unsafe {
            for route in previous.into_iter().chain(button) {
                let _ = InvalidateRect(Some(route), None, false);
            }
            if button.is_some() {
                SetTimer(Some(self.parent), main_window::ROUTE_FLASH_TIMER, ROUTE_FLASH_MS, None);
            } else {
                let _ = KillTimer(Some(self.parent), main_window::ROUTE_FLASH_TIMER);
            }
        }
    }

    fn plot_carrier(&mut self) {
        let name = window_text(self.name).trim().to_string();
        if name.is_empty() {
            say!("paste a system name into the box beside {PLOT_CARRIER} first");
            return;
        }
        self.flash_route(Some(self.plot));
        push_ask(UiAsk::CarrierRoute { destination: name });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game_api::journal::carrier_tritium;

    #[test]
    fn the_trip_splits_into_equal_jumps_of_at_most_the_carrier_range() {
        assert_eq!(trip_tritium(120.0, Some((6_426, 500))), Some((carrier_tritium(120.0, 6_426, 500), 500)));
        let one = carrier_tritium(400.0, 6_426, 100);
        let two = one + carrier_tritium(400.0, 6_426, 100 - one);
        assert_eq!(trip_tritium(800.0, Some((6_426, 100))), Some((two, 100)));
        assert_eq!(trip_tritium(1_200.0, Some((0, 1_000))), Some((route_tritium([400.0; 3], 0, 1_000), 1_000)));
        assert_eq!(trip_tritium(10.0, None), None);
    }

    #[test]
    fn a_trip_the_tank_cannot_cover_is_red() {
        assert_eq!(tons_cell(Some((120, 100))), ("120 t".to_string(), Role::Hot.rgb()));
        assert_eq!(tons_cell(Some((30, 500))), ("30 t".to_string(), TABLE_TEXT));
        assert_eq!(tons_cell(None).0, "unknown");
    }
}
