use windows::Win32::Foundation::{HINSTANCE, HWND, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BeginPaint, BitBlt, CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, EndPaint,
    GdiFlush, HBITMAP, HDC, HGDIOBJ, InvalidateRect, PAINTSTRUCT, SRCCOPY, SelectObject, SetBkMode, TRANSPARENT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::SetScrollInfo;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, GetClientRect, GetScrollInfo, IDC_ARROW, LoadCursorW, RegisterClassExW, SB_BOTTOM, SB_LINEDOWN, SB_LINEUP, SB_PAGEDOWN, SB_PAGEUP,
    SB_THUMBPOSITION, SB_THUMBTRACK, SB_TOP, SB_VERT, SCROLLBAR_COMMAND, SCROLLINFO, SIF_ALL, SIF_TRACKPOS, WHEEL_DELTA, WINDOW_EX_STYLE, WM_MOUSEWHEEL,
    WM_SIZE, WM_VSCROLL, WNDCLASSEXW, WNDPROC, WS_CHILD, WS_CLIPSIBLINGS, WS_VSCROLL,
};
use windows::core::PCWSTR;

use crate::theme::Rgb;
use crate::win::tabs::shared::expected_table::fill;

const LINE_SCROLL: i32 = 40;

pub struct Page {
    pub dc: HDC,
    bmp: HBITMAP,
    old: HGDIOBJ,
    pub w: i32,
    pub h: i32,
    dpi: i32,
    bits: *mut u32,
}

impl Page {
    pub fn blank(w: i32, h: i32, dpi: i32, ground: Rgb) -> Option<Page> {
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
        unsafe {
            let bmp = CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut bits, None, 0).ok()?;
            let dc = CreateCompatibleDC(None);
            let old = SelectObject(dc, HGDIOBJ(bmp.0));
            fill(dc, RECT { left: 0, top: 0, right: w, bottom: h }, ground);
            SetBkMode(dc, TRANSPARENT);
            Some(Page { dc, bmp, old, w, h, dpi, bits: bits as *mut u32 })
        }
    }

    pub fn pixels(&mut self) -> &mut [u32] {
        unsafe {
            let _ = GdiFlush();
            std::slice::from_raw_parts_mut(self.bits, (self.w * self.h) as usize)
        }
    }
}

impl Drop for Page {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            let _ = DeleteObject(HGDIOBJ(self.bmp.0));
            let _ = DeleteDC(self.dc);
        }
    }
}

pub struct Sheet {
    pub hwnd: HWND,
    page: Option<Page>,
    ground: Rgb,
    scroll: i32,
    wheel: i32,
}

impl Sheet {
    pub fn create(parent: HWND, instance: HINSTANCE, class_name: PCWSTR, proc: WNDPROC, ground: Rgb) -> Result<Sheet, String> {
        unsafe {
            let class = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: proc,
                hInstance: GetModuleHandleW(None).map_err(|e| e.to_string())?.into(),
                hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
                lpszClassName: class_name,
                ..Default::default()
            };
            RegisterClassExW(&class);
            let style = WS_CHILD | WS_CLIPSIBLINGS | WS_VSCROLL;
            let hwnd = CreateWindowExW(WINDOW_EX_STYLE::default(), class_name, PCWSTR::null(), style, 0, 0, 0, 0, Some(parent), None, Some(instance), None)
                .map_err(|e| e.to_string())?;
            Ok(Sheet { hwnd, page: None, ground, scroll: 0, wheel: 0 })
        }
    }

    pub fn redraw(&mut self) {
        self.page = None;
        self.invalidate();
    }

    fn invalidate(&self) {
        unsafe {
            let _ = InvalidateRect(Some(self.hwnd), None, false);
        }
    }

    fn client(&self) -> RECT {
        let mut c = RECT::default();
        unsafe {
            let _ = GetClientRect(self.hwnd, &mut c);
        }
        c
    }

    pub fn paint(&mut self, draw: impl FnOnce(i32, i32) -> Option<Page>) {
        let c = self.client();
        let dpi = unsafe { GetDpiForWindow(self.hwnd) }.max(96) as i32;
        if self.page.as_ref().is_none_or(|p| p.w != c.right || p.dpi != dpi) && c.right > 0 {
            self.page = draw(c.right, dpi);
        }
        self.scroll_to(self.scroll);
        let mut ps = PAINTSTRUCT::default();
        unsafe {
            let hdc = BeginPaint(self.hwnd, &mut ps);
            let shown = self.page.as_ref().map_or(0, |p| (p.h - self.scroll).min(c.bottom));
            if let Some(p) = &self.page {
                let _ = BitBlt(hdc, 0, 0, p.w, shown, Some(p.dc), 0, self.scroll, SRCCOPY);
            }
            fill(hdc, RECT { top: shown, ..c }, self.ground);
            let _ = EndPaint(self.hwnd, &ps);
        }
    }

    pub fn on_page(&self, x: i32, y: i32) -> (i32, i32) {
        (x, y + self.scroll)
    }

    pub fn message(&mut self, msg: u32, wparam: WPARAM) -> bool {
        match msg {
            WM_SIZE => self.invalidate(),
            WM_VSCROLL => self.bar((wparam.0 & 0xffff) as i32),
            WM_MOUSEWHEEL => self.turn(((wparam.0 >> 16) & 0xffff) as u16 as i16 as i32),
            _ => return false,
        }
        true
    }

    fn scroll_to(&mut self, to: i32) {
        let c = self.client();
        let height = self.page.as_ref().map_or(0, |p| p.h);
        let to = to.clamp(0, (height - c.bottom).max(0));
        if to != self.scroll {
            self.scroll = to;
            self.invalidate();
        }
        let info = SCROLLINFO { cbSize: std::mem::size_of::<SCROLLINFO>() as u32, fMask: SIF_ALL, nMin: 0, nMax: (height - 1).max(0), nPage: c.bottom.max(0) as u32, nPos: to, nTrackPos: 0 };
        unsafe {
            SetScrollInfo(self.hwnd, SB_VERT, &info, true);
        }
    }

    fn bar(&mut self, code: i32) {
        let page = self.client().bottom;
        let mut info = SCROLLINFO { cbSize: std::mem::size_of::<SCROLLINFO>() as u32, fMask: SIF_TRACKPOS, ..Default::default() };
        let to = match SCROLLBAR_COMMAND(code) {
            SB_LINEUP => self.scroll - LINE_SCROLL,
            SB_LINEDOWN => self.scroll + LINE_SCROLL,
            SB_PAGEUP => self.scroll - page,
            SB_PAGEDOWN => self.scroll + page,
            SB_TOP => 0,
            SB_BOTTOM => i32::MAX,
            SB_THUMBTRACK | SB_THUMBPOSITION if unsafe { GetScrollInfo(self.hwnd, SB_VERT, &mut info) }.is_ok() => info.nTrackPos,
            _ => return,
        };
        self.scroll_to(to);
    }

    fn turn(&mut self, delta: i32) {
        self.wheel += delta * LINE_SCROLL * 3;
        let step = self.wheel / WHEEL_DELTA as i32;
        self.wheel -= step * WHEEL_DELTA as i32;
        self.scroll_to(self.scroll - step);
    }
}

#[cfg(test)]
pub mod testing {
    use super::*;
    use windows::Win32::Graphics::Gdi::{
        CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, CreateFontW, DEFAULT_CHARSET, FW_NORMAL, HFONT, OUT_DEFAULT_PRECIS,
    };
    use windows::core::w;

    pub fn face(pt: i32, dpi: i32) -> HFONT {
        unsafe { CreateFontW(-(pt * dpi / 72), 0, 0, 0, FW_NORMAL.0 as i32, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, 0, w!("Segoe UI")) }
    }

    impl Page {
        pub fn save(&mut self, out: &str) {
            let rgb: Vec<u8> = self.pixels().iter().flat_map(|p| [(p >> 16) as u8, (p >> 8) as u8, *p as u8]).collect();
            let mut enc = png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(out).unwrap()), self.w as u32, self.h as u32);
            enc.set_color(png::ColorType::Rgb);
            enc.set_depth(png::BitDepth::Eight);
            enc.write_header().unwrap().write_image_data(&rgb).unwrap();
        }
    }
}
