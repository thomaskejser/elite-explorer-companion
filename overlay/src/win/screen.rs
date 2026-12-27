use windows::Win32::Foundation::{POINT, RECT};
use windows::Win32::Graphics::Gdi::ClientToScreen;
use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, GetClientRect, GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN};
use windows::core::w;

pub fn game_area() -> Option<((i32, i32), (i32, i32))> {
    let game = unsafe { FindWindowW(None, w!("Elite - Dangerous (CLIENT)")) }.ok()?;
    let mut client = RECT::default();
    let mut origin = POINT::default();
    unsafe {
        GetClientRect(game, &mut client).ok()?;
        ClientToScreen(game, &mut origin).ok().ok()?;
    }
    let size = (client.right - client.left, client.bottom - client.top);
    (size.0 > 0 && size.1 > 0).then_some(((origin.x, origin.y), size))
}

pub fn game_height() -> Option<i32> {
    game_area().map(|(_, (_, h))| h)
}

pub fn screen_size() -> (i32, i32) {
    unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) }
}
