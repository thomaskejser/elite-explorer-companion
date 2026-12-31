use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, RECT};
use windows::Win32::Graphics::Gdi::HFONT;
use windows::Win32::UI::Controls::{
    NM_CUSTOMDRAW, NMHDR, TB_THUMBTRACK, TBM_SETPAGESIZE, TBM_SETPOS, TBM_SETRANGEMAX, TBM_SETRANGEMIN, TBS_NOTICKS, TCM_ADJUSTRECT, TCM_GETCURSEL,
    TRACKBAR_CLASSW, WC_TABCONTROLW,
};
use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows::Win32::UI::WindowsAndMessaging::{
    BM_GETCHECK, BM_SETCHECK, BN_CLICKED, BS_AUTOCHECKBOX, BS_PUSHBUTTON, CB_ADDSTRING, CB_GETCURSEL, CB_SETCURSEL, CBN_SELCHANGE, CBS_DROPDOWNLIST,
    ES_AUTOHSCROLL, SW_HIDE, SW_SHOW, ShowWindow, WINDOW_EX_STYLE, WINDOW_STYLE, WM_SETFONT, WS_CLIPSIBLINGS, WS_EX_CLIENTEDGE, WS_TABSTOP, WS_VSCROLL,
};
use windows::core::w;

use crate::database::OutcomeRow;
use crate::hud::{MOVABLE, SHARE_MAX};
use crate::kinds::KINDS;
use crate::table::thousands_i;
use crate::win::hotkeys::{self, BINDINGS};
use crate::win::main_window::{COMBO_DROP, CHECK_HEIGHT, GAP, UiAsk, add_tab, place, push_ask, send, wide, window_text};
use crate::win::tabs::shared::expected_table::list_height;
use crate::win::tabs::shared::page::{PageLayout, child, is, set_text};
use crate::win::tabs::shared::read_only_table::ReadOnlyTable;

const KEYS_PAGE: usize = 1;
const PLACES_PAGE: usize = 2;
const SETTINGS_PAGE_NAMES: [&str; 6] = ["General", "Keybinds", "Placement", "Mini Map", "Tour", "Publish"];
const KEY_LABEL_WIDTH: i32 = 440;
const KEY_BUTTON_WIDTH: i32 = 220;
const KEY_ROW: i32 = 30;
const FSS_WIDTH_CAPTION: i32 = 320;
const FSS_WIDTH_SLIDER: i32 = 600;
const FSS_WIDTH_PAGE: usize = 10;
const TBM_GETPOS: u32 = 0x0400;
const PLACE_LABEL_WIDTH: i32 = 260;
const PLACE_SLIDER_WIDTH: i32 = 280;
const PLACE_BUTTON_WIDTH: i32 = 90;
const PLACE_ROW: i32 = 32;
const PLACE_STEP: usize = 20;
const PLACE_HEADINGS: [&str; 2] = ["Left to right", "Top to bottom"];
const PLACE_HELP: &str = "Drag a slider and its HUD shows on the screen while it moves, over the game or without it. A HUD with nothing to show right now appears as its name. The mini map stands above the sector table and moves with it, and the Nearest tables share one place in the cockpit and on the galaxy map.";
const PLACE_HELP_LINES: i32 = 3;
const PREF_CHECKS: [&str; 4] = [
    "Play sounds",
    "Drive the VKB throttle lights",
    "Global navigation keys",
    "Show the HUD when Elite is not in front",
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
const ES_PASSWORD: u32 = 0x0020;
const EN_KILLFOCUS: u32 = 0x0200;
const WAITING: &str = "press a key\u{2026}  (Esc cancels)";

fn pref_flags(p: &crate::prefs::Prefs) -> [bool; 4] {
    [p.sound, p.lights, p.hotkeys, p.always_visible]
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

pub struct KeyBindings {
    pub labels: Vec<HWND>,
    pub buttons: Vec<HWND>,
}

fn sentence(text: &str) -> String {
    let mut c = text.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

impl KeyBindings {
    pub fn create(parent: HWND, instance: HINSTANCE) -> Result<KeyBindings, String> {
        let mut keys = KeyBindings { labels: Vec::new(), buttons: Vec::new() };
        for (_, action) in BINDINGS {
            keys.labels.push(child(parent, instance, w!("STATIC"), WINDOW_EX_STYLE::default(), WINDOW_STYLE(0), &sentence(hotkeys::description(action)))?);
            keys.buttons.push(child(parent, instance, w!("BUTTON"), WINDOW_EX_STYLE::default(), WS_TABSTOP | WINDOW_STYLE(BS_PUSHBUTTON as u32), "")?);
        }
        keys.refresh();
        Ok(keys)
    }

    pub fn refresh(&self) {
        let capturing = hotkeys::capturing();
        for (&button, (_, action)) in self.buttons.iter().zip(BINDINGS) {
            let key = if capturing == Some(action) { WAITING.to_string() } else { hotkeys::key_label(&hotkeys::binding(action)) };
            set_text(button, &key);
        }
    }

    pub fn controls(&self) -> Vec<HWND> {
        self.labels.iter().chain(&self.buttons).copied().collect()
    }

    pub fn clicked(&self, button: isize) -> bool {
        let Some(i) = self.buttons.iter().position(|b| b.0 as isize == button) else {
            return false;
        };
        hotkeys::begin_capture(BINDINGS[i].1);
        self.refresh();
        true
    }
}

struct PlaceRow {
    label: HWND,
    sliders: [HWND; 2],
    reset: HWND,
}

pub struct SettingsTab {
    parent: HWND,
    pub tabs: HWND,
    pages: Vec<Vec<HWND>>,
    keys: KeyBindings,
    outcomes: ReadOnlyTable,
    fss_label: HWND,
    fss_slider: HWND,
    place_headings: [HWND; 2],
    places: Vec<PlaceRow>,
    place_help: HWND,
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
}

impl SettingsTab {
    pub fn create(parent: HWND, instance: HINSTANCE) -> Result<SettingsTab, String> {
        let make = |class, ex, style| child(parent, instance, class, ex, style, "");
        let tabs = make(WC_TABCONTROLW, WINDOW_EX_STYLE::default(), WS_CLIPSIBLINGS | WS_TABSTOP)?;
        let keys = KeyBindings::create(parent, instance)?;
        let outcomes = outcome_table(parent, instance)?;
        let prefs = crate::prefs::get();
        let fss_label = make(w!("STATIC"), WINDOW_EX_STYLE::default(), WINDOW_STYLE(0))?;
        set_text(fss_label, &fss_caption(prefs.fss_width));
        let fss_slider = make(TRACKBAR_CLASSW, WINDOW_EX_STYLE::default(), WS_TABSTOP | WINDOW_STYLE(TBS_NOTICKS))?;
        send(fss_slider, TBM_SETRANGEMIN, 0, *crate::prefs::FSS_WIDTH_RANGE.start() as isize);
        send(fss_slider, TBM_SETRANGEMAX, 0, *crate::prefs::FSS_WIDTH_RANGE.end() as isize);
        send(fss_slider, TBM_SETPAGESIZE, 0, FSS_WIDTH_PAGE as isize);
        send(fss_slider, TBM_SETPOS, 1, prefs.fss_width as isize);
        let heading = |text: &str| child(parent, instance, w!("STATIC"), WINDOW_EX_STYLE::default(), WINDOW_STYLE(0), text);
        let place_headings = [heading(PLACE_HEADINGS[0])?, heading(PLACE_HEADINGS[1])?];
        let place_slider = || -> Result<HWND, String> {
            let slider = make(TRACKBAR_CLASSW, WINDOW_EX_STYLE::default(), WS_TABSTOP | WINDOW_STYLE(TBS_NOTICKS))?;
            send(slider, TBM_SETRANGEMAX, 0, SHARE_MAX as isize);
            send(slider, TBM_SETPAGESIZE, 0, PLACE_STEP as isize);
            Ok(slider)
        };
        let mut places = Vec::new();
        for (_, title) in MOVABLE {
            places.push(PlaceRow {
                label: heading(title)?,
                sliders: [place_slider()?, place_slider()?],
                reset: child(parent, instance, w!("BUTTON"), WINDOW_EX_STYLE::default(), WS_TABSTOP | WINDOW_STYLE(BS_PUSHBUTTON as u32), "Default")?,
            });
        }
        let place_help = heading(PLACE_HELP)?;
        let mut pref_checks = Vec::new();
        for (label, on) in PREF_CHECKS.iter().zip(pref_flags(&prefs)) {
            let check = make(w!("BUTTON"), WINDOW_EX_STYLE::default(), WS_TABSTOP | WINDOW_STYLE(BS_AUTOCHECKBOX as u32))?;
            set_text(check, label);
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
            let caption = make(w!("STATIC"), WINDOW_EX_STYLE::default(), WINDOW_STYLE(0))?;
            set_text(caption, label);
            let combo = make(w!("COMBOBOX"), WINDOW_EX_STYLE::default(), WS_TABSTOP | WS_VSCROLL | WINDOW_STYLE(CBS_DROPDOWNLIST as u32))?;
            for c in choices {
                let item = wide(&shown(*c));
                send(combo, CB_ADDSTRING, 0, item.as_ptr() as isize);
            }
            send(combo, CB_SETCURSEL, choices.iter().position(|c| *c == chosen).unwrap_or(0), 0);
            pref_labels.push(caption);
            pref_combos.push(combo);
        }
        let map_kinds_label = make(w!("STATIC"), WINDOW_EX_STYLE::default(), WINDOW_STYLE(0))?;
        set_text(map_kinds_label, MAP_KINDS_LABEL);
        let mut map_kind_checks = Vec::new();
        for (kind, on) in KINDS.iter().zip(prefs.map_kinds) {
            let check = make(w!("BUTTON"), WINDOW_EX_STYLE::default(), WS_TABSTOP | WINDOW_STYLE(BS_AUTOCHECKBOX as u32))?;
            set_text(check, &kind.title());
            send(check, BM_SETCHECK, on as usize, 0);
            map_kind_checks.push(check);
        }
        let tour_kinds_label = make(w!("STATIC"), WINDOW_EX_STYLE::default(), WINDOW_STYLE(0))?;
        set_text(tour_kinds_label, TOUR_KINDS_LABEL);
        let mut tour_kind_checks = Vec::new();
        for (i, on) in prefs.tour_kinds.into_iter().enumerate() {
            let check = make(w!("BUTTON"), WINDOW_EX_STYLE::default(), WS_TABSTOP | WINDOW_STYLE(BS_AUTOCHECKBOX as u32))?;
            set_text(check, &tour_title(i));
            send(check, BM_SETCHECK, on as usize, 0);
            tour_kind_checks.push(check);
        }
        let tour_help = make(w!("STATIC"), WINDOW_EX_STYLE::default(), WINDOW_STYLE(0))?;
        set_text(tour_help, TOUR_HELP);
        let mut publish_checks = Vec::new();
        for (label, on) in [(PUBLISH_EDSM, prefs.publish_edsm), (PUBLISH_NEUTRONS, prefs.publish_neutrons)] {
            let check = make(w!("BUTTON"), WINDOW_EX_STYLE::default(), WS_TABSTOP | WINDOW_STYLE(BS_AUTOCHECKBOX as u32))?;
            set_text(check, label);
            send(check, BM_SETCHECK, on as usize, 0);
            publish_checks.push(check);
        }
        let (commander, key) = crate::publish::edsm_account();
        let mut edsm_labels = Vec::new();
        let mut edsm_fields = Vec::new();
        for (label, value, extra) in [(EDSM_NAME_LABEL, commander, 0), (EDSM_KEY_LABEL, key, ES_PASSWORD)] {
            let caption = make(w!("STATIC"), WINDOW_EX_STYLE::default(), WINDOW_STYLE(0))?;
            set_text(caption, label);
            let field = make(w!("EDIT"), WS_EX_CLIENTEDGE, WS_TABSTOP | WINDOW_STYLE(ES_AUTOHSCROLL as u32 | extra))?;
            set_text(field, &value);
            edsm_labels.push(caption);
            edsm_fields.push(field);
        }
        let publish_help = make(w!("STATIC"), WINDOW_EX_STYLE::default(), WINDOW_STYLE(0))?;
        set_text(publish_help, PUBLISH_HELP);
        let publish_status = make(w!("STATIC"), WINDOW_EX_STYLE::default(), WINDOW_STYLE(0))?;
        set_text(publish_status, "Nothing published since the overlay started.");
        let pages = vec![
            [pref_checks.clone(), pref_labels.clone(), pref_combos.clone(), vec![fss_label, fss_slider, outcomes.list]].concat(),
            keys.controls(),
            place_headings.into_iter().chain(places.iter().flat_map(|p| [p.label, p.sliders[0], p.sliders[1], p.reset])).chain([place_help]).collect(),
            [vec![map_kinds_label], map_kind_checks.clone()].concat(),
            [vec![tour_kinds_label], tour_kind_checks.clone(), vec![tour_help]].concat(),
            [publish_checks.clone(), edsm_labels.clone(), edsm_fields.clone(), vec![publish_help, publish_status]].concat(),
        ];
        for (i, name) in SETTINGS_PAGE_NAMES.iter().enumerate() {
            add_tab(tabs, i, name);
        }
        Ok(SettingsTab {
            parent,
            tabs,
            pages,
            keys,
            outcomes,
            fss_label,
            fss_slider,
            place_headings,
            places,
            place_help,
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
        })
    }

    pub fn set_fonts(&self, font: HFONT) {
        for control in self.pages.iter().flatten().chain([&self.tabs]) {
            send(*control, WM_SETFONT, font.0 as usize, 1);
        }
        self.outcomes.autosize();
    }

    pub fn layout(&self, l: &PageLayout) {
        place(self.tabs, l.page.left, l.page.top, l.page.right - l.page.left, l.page.bottom - l.page.top);
        let mut sub = l.page;
        send(self.tabs, TCM_ADJUSTRECT, 0, &mut sub as *mut RECT as isize);
        let (left, top, sub_w) = (sub.left + l.px(GAP), sub.top + l.px(GAP), sub.right - sub.left - l.px(GAP * 2));
        let check_rows = (self.pref_checks.len() as i32 + PREF_COLUMNS - 1) / PREF_COLUMNS;
        for (i, &check) in self.pref_checks.iter().enumerate() {
            let (row, col) = (i as i32 / PREF_COLUMNS, i as i32 % PREF_COLUMNS);
            place(check, left + col * l.px(PREF_CHECK_WIDTH), top + row * l.px(CHECK_HEIGHT), l.px(PREF_CHECK_WIDTH), l.px(CHECK_HEIGHT));
        }
        let levels_top = top + check_rows * l.px(CHECK_HEIGHT) + l.px(GAP / 2);
        let step = l.px(PREF_LABEL_WIDTH) + l.px(PREF_COMBO_WIDTH) + l.px(GAP) * 3;
        let per_row = ((sub_w + l.px(GAP) * 3) / step).max(1);
        for (i, (&caption, &combo)) in self.pref_labels.iter().zip(&self.pref_combos).enumerate() {
            let (row, col) = (i as i32 / per_row, i as i32 % per_row);
            let (x, y) = (left + col * step, levels_top + row * (l.px(CHECK_HEIGHT) + l.px(GAP)));
            place(caption, x, y + l.px(3), l.px(PREF_LABEL_WIDTH), l.px(CHECK_HEIGHT));
            place(combo, x + l.px(PREF_LABEL_WIDTH) + l.px(GAP), y, l.px(PREF_COMBO_WIDTH), l.px(COMBO_DROP));
        }
        let level_rows = (self.pref_combos.len() as i32 + per_row - 1) / per_row;
        let fss_top = levels_top + level_rows * (l.px(CHECK_HEIGHT) + l.px(GAP));
        place(self.fss_label, left, fss_top + l.px(3), l.px(FSS_WIDTH_CAPTION), l.px(CHECK_HEIGHT));
        let slider_left = l.px(FSS_WIDTH_CAPTION + GAP);
        place(self.fss_slider, left + slider_left, fss_top, l.px(FSS_WIDTH_SLIDER).min(sub_w - slider_left), l.px(CHECK_HEIGHT + 4));
        let summary_top = fss_top + l.px(CHECK_HEIGHT) + l.px(GAP) * 2;
        let summary_h = (list_height(self.outcomes.list, KINDS.len()) + l.px(4)).min(sub.bottom - l.px(GAP) - summary_top);
        place(self.outcomes.list, left, summary_top, sub_w, summary_h);
        for (i, (&label, &button)) in self.keys.labels.iter().zip(&self.keys.buttons).enumerate() {
            let y = top + i as i32 * l.px(KEY_ROW);
            place(label, left, y + l.px(4), l.px(KEY_LABEL_WIDTH), l.px(CHECK_HEIGHT));
            place(button, left + l.px(KEY_LABEL_WIDTH + GAP), y, l.px(KEY_BUTTON_WIDTH), l.px(CHECK_HEIGHT + 4));
        }
        let slider_x = |i: usize| left + l.px(PLACE_LABEL_WIDTH + GAP) + i as i32 * l.px(PLACE_SLIDER_WIDTH + GAP);
        for (i, &h) in self.place_headings.iter().enumerate() {
            place(h, slider_x(i) + l.px(GAP), top, l.px(PLACE_SLIDER_WIDTH - GAP), l.px(CHECK_HEIGHT));
        }
        let rows_top = top + l.px(CHECK_HEIGHT);
        for (i, row) in self.places.iter().enumerate() {
            let y = rows_top + i as i32 * l.px(PLACE_ROW);
            place(row.label, left, y + l.px(4), l.px(PLACE_LABEL_WIDTH), l.px(CHECK_HEIGHT));
            for (c, &slider) in row.sliders.iter().enumerate() {
                place(slider, slider_x(c), y, l.px(PLACE_SLIDER_WIDTH), l.px(CHECK_HEIGHT + 4));
            }
            place(row.reset, slider_x(2), y, l.px(PLACE_BUTTON_WIDTH), l.px(CHECK_HEIGHT + 4));
        }
        let place_help_top = rows_top + self.places.len() as i32 * l.px(PLACE_ROW) + l.px(GAP);
        place(self.place_help, left, place_help_top, sub_w.min(slider_x(2) + l.px(PLACE_BUTTON_WIDTH) - left), PLACE_HELP_LINES * l.px(CHECK_HEIGHT));
        place(self.map_kinds_label, left, top, l.px(PREF_LABEL_WIDTH), l.px(CHECK_HEIGHT));
        for (i, &check) in self.map_kind_checks.iter().enumerate() {
            let (row, col) = (i as i32 / PREF_COLUMNS, i as i32 % PREF_COLUMNS);
            place(check, left + col * l.px(PREF_CHECK_WIDTH), top + l.px(CHECK_HEIGHT) + row * l.px(CHECK_HEIGHT), l.px(PREF_CHECK_WIDTH), l.px(CHECK_HEIGHT));
        }
        place(self.tour_kinds_label, left, top, l.px(PREF_LABEL_WIDTH), l.px(CHECK_HEIGHT));
        for (i, &check) in self.tour_kind_checks.iter().enumerate() {
            let (row, col) = (i as i32 / PREF_COLUMNS, i as i32 % PREF_COLUMNS);
            place(check, left + col * l.px(PREF_CHECK_WIDTH), top + l.px(CHECK_HEIGHT) + row * l.px(CHECK_HEIGHT), l.px(PREF_CHECK_WIDTH), l.px(CHECK_HEIGHT));
        }
        let tour_rows = (self.tour_kind_checks.len() as i32 + PREF_COLUMNS - 1) / PREF_COLUMNS;
        let help_top = top + (1 + tour_rows) * l.px(CHECK_HEIGHT) + l.px(GAP * 2);
        place(self.tour_help, left, help_top, sub_w.min(PREF_COLUMNS * l.px(PREF_CHECK_WIDTH)), TOUR_HELP_LINES * l.px(CHECK_HEIGHT));
        for (i, &check) in self.publish_checks.iter().enumerate() {
            place(check, left, top + i as i32 * l.px(CHECK_HEIGHT), l.px(PUBLISH_CHECK_WIDTH).min(sub_w), l.px(CHECK_HEIGHT));
        }
        let fields_top = top + 2 * l.px(CHECK_HEIGHT) + l.px(GAP);
        for (i, (&caption, &field)) in self.edsm_labels.iter().zip(&self.edsm_fields).enumerate() {
            let y = fields_top + i as i32 * (l.px(CHECK_HEIGHT) + l.px(GAP));
            place(caption, left, y + l.px(3), l.px(PREF_LABEL_WIDTH), l.px(CHECK_HEIGHT));
            place(field, left + l.px(PREF_LABEL_WIDTH + GAP), y, l.px(PUBLISH_FIELD_WIDTH), l.px(CHECK_HEIGHT + 2));
        }
        let publish_help_top = fields_top + 2 * (l.px(CHECK_HEIGHT) + l.px(GAP)) + l.px(GAP);
        let help_w = sub_w.min(l.px(PUBLISH_CHECK_WIDTH + 80));
        place(self.publish_help, left, publish_help_top, help_w, PUBLISH_HELP_LINES * l.px(CHECK_HEIGHT));
        place(self.publish_status, left, publish_help_top + (PUBLISH_HELP_LINES + 1) * l.px(CHECK_HEIGHT), help_w, 3 * l.px(CHECK_HEIGHT));
    }

    pub fn show(&self, on_screen: bool) {
        let selected = send(self.tabs, TCM_GETCURSEL, 0, 0).max(0) as usize;
        if !(on_screen && selected == KEYS_PAGE) && hotkeys::cancel_capture() {
            self.keys.refresh();
        }
        if on_screen && selected == PLACES_PAGE {
            push_ask(UiAsk::HudPlaces);
        }
        for (i, page) in self.pages.iter().enumerate() {
            for &p in page {
                unsafe {
                    let _ = ShowWindow(p, if on_screen && i == selected { SW_SHOW } else { SW_HIDE });
                }
            }
        }
    }

    pub fn refresh_keys(&self) {
        self.keys.refresh();
    }

    pub fn show_outcomes(&self, rows: &[OutcomeRow]) {
        show_outcome_summary(&self.outcomes, rows);
    }

    pub fn show_publish_status(&self, line: &str) {
        set_text(self.publish_status, line);
    }

    pub fn command(&self, code: u32, from: isize) {
        let switches = || self.pref_checks.iter().chain(&self.map_kind_checks).chain(&self.tour_kind_checks).chain(&self.publish_checks);
        match code {
            EN_KILLFOCUS if self.edsm_fields.iter().any(|f| is(*f, from)) => {
                push_ask(UiAsk::EdsmAccount { commander: window_text(self.edsm_fields[0]), key: window_text(self.edsm_fields[1]) });
            }
            CBN_SELCHANGE if self.pref_combos.iter().any(|c| is(*c, from)) => push_ask(UiAsk::Prefs(self.chosen_prefs())),
            BN_CLICKED if switches().any(|c| is(*c, from)) => push_ask(UiAsk::Prefs(self.chosen_prefs())),
            BN_CLICKED if self.places.iter().any(|p| is(p.reset, from)) => {
                if let Some(i) = self.places.iter().position(|p| is(p.reset, from)) {
                    push_ask(UiAsk::HudDefault(MOVABLE[i].0));
                }
            }
            BN_CLICKED if self.keys.clicked(from) => unsafe {
                let _ = SetFocus(Some(self.parent));
            },
            _ => {}
        }
    }

    pub fn scrolled(&self, from: isize, code: u32) {
        if is(self.fss_slider, from) {
            self.fss_width_changed(code != TB_THUMBTRACK);
        }
        if let Some(i) = self.places.iter().position(|p| p.sliders.iter().any(|s| is(*s, from))) {
            let at = |slider: HWND| send(slider, TBM_GETPOS, 0, 0) as u32;
            let [across, down] = self.places[i].sliders;
            push_ask(UiAsk::HudPlace { pane: MOVABLE[i].0, share: (at(across), at(down)), save: code != TB_THUMBTRACK });
        }
    }

    pub fn show_places(&self, shares: &[(u32, u32)]) {
        for (row, (across, down)) in self.places.iter().zip(shares) {
            send(row.sliders[0], TBM_SETPOS, 1, *across as isize);
            send(row.sliders[1], TBM_SETPOS, 1, *down as isize);
        }
    }

    pub fn list_changed(&self, header: &NMHDR, lparam: LPARAM) -> Option<LRESULT> {
        (self.outcomes.list == header.hwndFrom)
            .then(|| if header.code == NM_CUSTOMDRAW { self.outcomes.custom_draw(lparam) } else { self.outcomes.refuse_selection(lparam) })
    }

    fn fss_width(&self) -> u32 {
        send(self.fss_slider, TBM_GETPOS, 0, 0) as u32
    }

    fn fss_width_changed(&self, save: bool) {
        let permille = self.fss_width();
        set_text(self.fss_label, &fss_caption(permille));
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
}

fn percent(v: f64) -> String {
    format!("{:.1}%", 100.0 * v)
}

fn outcome_table(parent: HWND, instance: HINSTANCE) -> Result<ReadOnlyTable, String> {
    let columns: Vec<(String, bool)> = [
        ("Prediction accuracy", false),
        ("Visits", true),
        ("Predicted", true),
        ("Found", true),
        ("Fully scanned", true),
        ("Predicted (full)", true),
        ("Found (full)", true),
    ]
    .iter()
    .map(|(h, r)| (h.to_string(), *r))
    .collect();
    let table = ReadOnlyTable::create(parent, instance, &columns)?;
    show_outcome_summary(&table, &[]);
    Ok(table)
}

fn show_outcome_summary(table: &ReadOnlyTable, rows: &[OutcomeRow]) {
    let cells: Vec<Vec<String>> = KINDS
        .iter()
        .enumerate()
        .map(|(i, kind)| {
            let measure = |full: bool| -> [String; 3] {
                let kept: Vec<&OutcomeRow> = rows.iter().filter(|r| r.p[i].is_some() && (!full || r.complete)).collect();
                if kept.is_empty() {
                    return ["0".into(), "-".into(), "-".into()];
                }
                let n = kept.len() as f64;
                let predicted = kept.iter().filter_map(|r| r.p[i]).sum::<f64>() / n;
                let found = kept.iter().filter(|r| r.found[i]).count();
                [thousands_i(kept.len() as i64), percent(predicted), format!("{} ({found})", percent(found as f64 / n))]
            };
            let [n, p, f] = measure(false);
            let [nf, pf, ff] = measure(true);
            vec![kind.title(), n, p, f, nf, pf, ff]
        })
        .collect();
    table.show(&cells);
}
