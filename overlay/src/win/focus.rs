use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowTextW};

const ELITE_TITLE_MATCH: &str = "elite - dangerous";

pub fn is_foreground() -> bool {
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.0.is_null() {
            return true;
        }
        let mut buf = [0u16; 512];
        let n = GetWindowTextW(hwnd, &mut buf).max(0) as usize;
        String::from_utf16_lossy(&buf[..n]).to_lowercase().contains(ELITE_TITLE_MATCH)
    }
}
