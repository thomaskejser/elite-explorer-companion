use windows::Win32::Foundation::{HINSTANCE, HWND, RECT};
use windows::Win32::Graphics::Gdi::{
    DT_CENTER, DT_LEFT, DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER, HFONT, SetBkMode, TRANSPARENT,
};
use windows::Win32::UI::Controls::{DRAWITEMSTRUCT, ODS_DISABLED, ODS_SELECTED, SetWindowTheme};
use windows::Win32::UI::WindowsAndMessaging::{
    BS_OWNERDRAW, CreateWindowExW, HWND_TOP, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetWindowPos, SetWindowTextW, WINDOW_EX_STYLE, WINDOW_STYLE, WS_CHILD, WS_TABSTOP,
};
use windows::core::{PCWSTR, w};

use crate::theme::{BUTTON_OFF_TEXT, FLASH_TEXT, HEADER_BG, HEADER_LINE, HEADER_TEXT, MAP_LABEL, TABLE_FLASH, TABLE_ROW};
use crate::win::main_window::{wide, window_text};
use crate::win::tabs::shared::canvas::{draw_aligned, draw_text, outline};
use crate::win::tabs::shared::expected_table::fill;

pub const ZOOM_OUT: &str = "Zoom out";
const CHECK_BOX: i32 = 14;
const CHECK_MARK: &str = "\u{2713}";

pub struct PageLayout {
    pub page: RECT,
    pub band: i32,
    pub gap: i32,
    pub line: i32,
    pub button_w: i32,
    pub list_w: i32,
    pub dpi: i32,
}

impl PageLayout {
    pub fn px(&self, v: i32) -> i32 {
        v * self.dpi / 96
    }
}

pub fn child(parent: HWND, instance: HINSTANCE, class: PCWSTR, ex: WINDOW_EX_STYLE, style: WINDOW_STYLE, label: &str) -> Result<HWND, String> {
    let label = wide(label);
    unsafe { CreateWindowExW(ex, class, PCWSTR(label.as_ptr()), WS_CHILD | style, 0, 0, 0, 0, Some(parent), None, Some(instance), None) }
        .map_err(|e| e.to_string())
}

pub fn raise(control: HWND) {
    unsafe {
        let _ = SetWindowPos(control, Some(HWND_TOP), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
    }
}

pub fn darken(control: HWND) {
    unsafe {
        let _ = SetWindowTheme(control, w!("DarkMode_CFD"), PCWSTR::null());
    }
}

pub fn set_text(control: HWND, text: &str) {
    let text = wide(text);
    unsafe {
        let _ = SetWindowTextW(control, PCWSTR(text.as_ptr()));
    }
}

pub fn is(control: HWND, handle: isize) -> bool {
    control.0 as isize == handle
}

pub fn draw_band_button(item: &DRAWITEMSTRUCT, font: HFONT, flashing: bool) {
    let pressed = item.itemState.0 & ODS_SELECTED.0 != 0 || flashing;
    let (back, text) = if item.itemState.0 & ODS_DISABLED.0 != 0 {
        (TABLE_ROW, BUTTON_OFF_TEXT)
    } else if pressed {
        (TABLE_FLASH, FLASH_TEXT)
    } else {
        (HEADER_BG, HEADER_TEXT)
    };
    fill(item.hDC, item.rcItem, back);
    outline(item.hDC, item.rcItem, 1, HEADER_LINE);
    unsafe { SetBkMode(item.hDC, TRANSPARENT) };
    draw_aligned(item.hDC, font, item.rcItem, &window_text(item.hwndItem), text, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
}

pub fn button(parent: HWND, instance: HINSTANCE, label: &str) -> Result<HWND, String> {
    child(parent, instance, w!("BUTTON"), WINDOW_EX_STYLE::default(), WS_TABSTOP | WINDOW_STYLE(BS_OWNERDRAW as u32), label)
}

pub fn value_share(value: usize, (low, high): (usize, usize)) -> f64 {
    if high > low { (value - low) as f64 / (high - low) as f64 } else { 1.0 }
}

pub fn value_range(values: &[(u8, usize)]) -> (usize, usize) {
    let shown = || values.iter().map(|v| v.1).filter(|&n| n > 0);
    (shown().min().unwrap_or(0), shown().max().unwrap_or(0))
}

pub fn draw_check(item: &DRAWITEMSTRUCT, font: HFONT, checked: bool, label: &str) {
    let r = item.rcItem;
    let side = (CHECK_BOX * (r.bottom - r.top) / 26).max(CHECK_BOX);
    let top = r.top + (r.bottom - r.top - side) / 2;
    let square = RECT { left: r.left, right: r.left + side, top, bottom: top + side };
    fill(item.hDC, r, TABLE_ROW);
    outline(item.hDC, square, 1, HEADER_LINE);
    unsafe { SetBkMode(item.hDC, TRANSPARENT) };
    if checked {
        draw_text(item.hDC, font, square, CHECK_MARK, HEADER_TEXT, true);
    }
    let text = RECT { left: square.right + side / 2, ..r };
    draw_aligned(item.hDC, font, text, label, MAP_LABEL, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
}
