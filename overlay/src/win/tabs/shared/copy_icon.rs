use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::Graphics::Gdi::{BitBlt, HDC, SRCCOPY, ScreenToClient};
use windows::Win32::UI::WindowsAndMessaging::{GetCursorPos, IDC_HAND, LoadCursorW, SetCursor};

use crate::theme::{MAP_LABEL, Rgb};
use crate::win::module_icon;
use crate::win::tabs::shared::sheet::Page;
use crate::win::vector::Icon;

pub const COPIED_MS: u32 = 1500;
pub const WIDTH: i32 = 32;
const SIZE: i32 = 14;

pub fn icons(centre: [f64; 2], dpi: i32, copied: bool) -> Vec<Icon> {
    let size = (SIZE * dpi / 96) as f64;
    if copied { module_icon::copied(centre, size) } else { module_icon::copy(centre, size, MAP_LABEL) }
}

pub fn draw(dc: HDC, r: RECT, dpi: i32, copied: bool, ground: Rgb) {
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    let Some(mut page) = Page::blank(w, h, dpi, ground) else { return };
    let centre = [(w / 2) as f64 + 0.5, (h / 2) as f64 + 0.5];
    let pixels = page.pixels();
    icons(centre, dpi, copied).iter().for_each(|i| i.paint_at(pixels, w, h, 255, 0));
    unsafe {
        let _ = BitBlt(dc, r.left, r.top, w, h, Some(page.dc), 0, 0, SRCCOPY);
    }
}

pub fn hand(hwnd: HWND, over: impl Fn(i32, i32) -> bool) -> bool {
    let mut at = POINT::default();
    unsafe {
        let _ = GetCursorPos(&mut at);
        let _ = ScreenToClient(hwnd, &mut at);
        let over = over(at.x, at.y);
        if over {
            SetCursor(LoadCursorW(None, IDC_HAND).ok());
        }
        over
    }
}
