use windows::Win32::Foundation::{COLORREF, HWND, POINT, RECT, SIZE};
use windows::Win32::Graphics::Gdi::{
    BITMAP, CLIP_DEFAULT_PRECIS, CreateFontW, CreatePen, CreateSolidBrush, DEFAULT_CHARSET, DEFAULT_QUALITY,
    DeleteObject, Ellipse, FF_MODERN, FIXED_PITCH, FW_BOLD, FW_NORMAL, FillRect, GdiFlush, GetCurrentObject,
    GetDC, GetObjectW, GetStockObject, GetTextExtentPoint32W, GetTextMetricsW, GetViewportOrgEx, HDC, HFONT,
    HGDIOBJ, LineTo, MoveToEx, NULL_BRUSH, OBJ_BITMAP, OUT_DEFAULT_PRECIS, PS_SOLID, ReleaseDC, SelectObject,
    SetTextColor, TEXTMETRICW, TextOutW,
};
use windows::core::PCWSTR;

use crate::hud::*;

pub(in crate::hud) const BD: i32 = 2;

pub(in crate::hud) fn colorref(c: Rgb) -> COLORREF {
    COLORREF(c.0 as u32 | (c.1 as u32) << 8 | (c.2 as u32) << 16)
}

pub(in crate::hud) fn dib_rgb(c: Rgb) -> u32 {
    (c.0 as u32) << 16 | (c.1 as u32) << 8 | c.2 as u32
}

pub(in crate::hud) fn mix(a: Rgb, b: Rgb, t: f64) -> Rgb {
    let m = |x: u8, y: u8| (x as f64 + (y as f64 - x as f64) * t).round() as u8;
    Rgb(m(a.0, b.0), m(a.1, b.1), m(a.2, b.2))
}

pub(in crate::hud) fn feather(i: usize, w: usize, h: usize, edge: usize) -> f64 {
    if edge == 0 {
        return 1.0;
    }
    let (x, y) = (i % w, i / w);
    let out_x = edge.saturating_sub(x).max(edge.saturating_sub(w - 1 - x)) as f64;
    let out_y = edge.saturating_sub(y).max(edge.saturating_sub(h - 1 - y)) as f64;
    let t = (1.0 - out_x.hypot(out_y) / edge as f64).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub(in crate::hud) fn apply_alpha(pixels: &mut [u32], w: usize, h: usize, edge: usize, opacity: u8, ground: (Rgb, f64), backdrop: Option<&Backdrop>) {
    let key = dib_rgb(KEY);
    let band = dib_rgb(HEADER_BG);
    let band_alpha = (opacity as f64 * HEADER_ALPHA).round() as u32;
    let panel = dib_rgb(ground.0);
    let panel_alpha = (opacity as f64 * ground.1).round() as u32;
    for (i, p) in pixels.iter_mut().enumerate() {
        let rgb = *p & 0x00ff_ffff;
        let under = backdrop.and_then(|b| b.pixels.get(i).copied());
        let a = if let Some((_, alpha, fade)) = under.filter(|(c, ..)| *c == rgb) {
            (opacity as f64 * alpha * fade).round() as u32
        } else if let Some((_, _, fade)) = under.filter(|(_, _, fade)| *fade < 1.0 && rgb != key) {
            (opacity as f64 * fade).round() as u32
        } else if rgb == key {
            0
        } else if rgb == band {
            (band_alpha as f64 * feather(i, w, h, edge)).round() as u32
        } else if rgb == panel {
            (panel_alpha as f64 * feather(i, w, h, edge)).round() as u32
        } else {
            opacity as u32
        };
        let scale = |shift: u32| ((rgb >> shift) & 0xff) * a / 255;
        *p = a << 24 | scale(16) << 16 | scale(8) << 8 | scale(0);
    }
}

pub(in crate::hud) fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

#[derive(Clone, Copy)]
pub(in crate::hud) struct Face {
    pub(in crate::hud) font: HFONT,
    pub(in crate::hud) char_w: i32,
    pub(in crate::hud) line_h: i32,
}

pub(in crate::hud) struct Fonts {
    pub(in crate::hud) row: Face,
    pub(in crate::hud) head: Face,
    pub(in crate::hud) small: Face,
    pub(in crate::hud) title: Face,
    pub(in crate::hud) bar: Face,
}

pub(in crate::hud) fn fill(dc: HDC, r: RECT, c: Rgb) {
    unsafe {
        let brush = CreateSolidBrush(colorref(c));
        FillRect(dc, &r, brush);
        let _ = DeleteObject(HGDIOBJ(brush.0));
    }
}

pub(in crate::hud) fn line(dc: HDC, a: POINT, b: POINT, width: i32, c: Rgb) {
    unsafe {
        let pen = CreatePen(PS_SOLID, width, colorref(c));
        let old = SelectObject(dc, HGDIOBJ(pen.0));
        let _ = MoveToEx(dc, a.x, a.y, None);
        let _ = LineTo(dc, b.x, b.y);
        SelectObject(dc, old);
        let _ = DeleteObject(HGDIOBJ(pen.0));
    }
}

pub(in crate::hud) fn ring(dc: HDC, at: POINT, r: i32, width: i32, c: Rgb) {
    unsafe {
        let pen = CreatePen(PS_SOLID, width, colorref(c));
        let old_brush = SelectObject(dc, GetStockObject(NULL_BRUSH));
        let old_pen = SelectObject(dc, HGDIOBJ(pen.0));
        let _ = Ellipse(dc, at.x - r, at.y - r, at.x + r + 1, at.y + r + 1);
        SelectObject(dc, old_pen);
        SelectObject(dc, old_brush);
        let _ = DeleteObject(HGDIOBJ(pen.0));
    }
}

pub fn dot(dc: HDC, at: POINT, r: i32, c: Rgb) {
    unsafe {
        let brush = CreateSolidBrush(colorref(c));
        let pen = CreatePen(PS_SOLID, 1, colorref(c));
        let old_brush = SelectObject(dc, HGDIOBJ(brush.0));
        let old_pen = SelectObject(dc, HGDIOBJ(pen.0));
        let _ = Ellipse(dc, at.x - r, at.y - r, at.x + r + 1, at.y + r + 1);
        SelectObject(dc, old_pen);
        SelectObject(dc, old_brush);
        let _ = DeleteObject(HGDIOBJ(pen.0));
        let _ = DeleteObject(HGDIOBJ(brush.0));
    }
}

pub(in crate::hud) fn segment(dc: HDC, a: POINT, b: POINT, c: Rgb) {
    unsafe {
        let pen = CreatePen(PS_SOLID, 1, colorref(c));
        let old = SelectObject(dc, HGDIOBJ(pen.0));
        let _ = MoveToEx(dc, a.x, a.y, None);
        let _ = LineTo(dc, b.x, b.y);
        SelectObject(dc, old);
        let _ = DeleteObject(HGDIOBJ(pen.0));
    }
}

pub fn carrier_icon(dc: HDC, cx: i32, cy: i32, h: i32, c: Rgb) {
    let unit = h as f64 / CARRIER_ICON_SPAN;
    let at = |(x, y): (f64, f64)| POINT { x: cx + (x * unit).round() as i32, y: cy + (y * unit).round() as i32 };
    let mut hull: Vec<POINT> = CARRIER_ICON_HULL.iter().map(|&p| at(p)).collect();
    hull.push(hull[0]);
    let (ox, oy, r) = CARRIER_ICON_RING;
    let ring: Vec<POINT> = (0..=CARRIER_ICON_RING_STEPS)
        .map(|k| {
            let t = k as f64 * std::f64::consts::TAU / CARRIER_ICON_RING_STEPS as f64;
            at((ox + r * t.cos(), oy + r * t.sin()))
        })
        .collect();
    let bar = [at((ox - CARRIER_ICON_BAR, oy)), at((ox + CARRIER_ICON_BAR, oy))];
    unsafe {
        let pen = CreatePen(PS_SOLID, (h / CARRIER_ICON_PEN_DIV).max(1), colorref(c));
        let old = SelectObject(dc, HGDIOBJ(pen.0));
        for stroke in [&hull[..], &ring[..], &bar[..]] {
            let _ = MoveToEx(dc, stroke[0].x, stroke[0].y, None);
            for q in &stroke[1..] {
                let _ = LineTo(dc, q.x, q.y);
            }
        }
        SelectObject(dc, old);
        let _ = DeleteObject(HGDIOBJ(pen.0));
    }
}

pub fn draw_stations(dc: HDC, spots: &[(POINT, bool)], size: i32) {
    let mut bitmap = BITMAP::default();
    let mut origin = POINT::default();
    let pixels = unsafe {
        let _ = GdiFlush();
        let _ = GetViewportOrgEx(dc, &mut origin);
        GetObjectW(GetCurrentObject(dc, OBJ_BITMAP), std::mem::size_of::<BITMAP>() as i32, Some(&mut bitmap as *mut BITMAP as *mut _));
        if bitmap.bmBits.is_null() || bitmap.bmBitsPixel != 32 {
            return;
        }
        std::slice::from_raw_parts_mut(bitmap.bmBits as *mut u32, (bitmap.bmWidth * bitmap.bmHeight) as usize)
    };
    let stamps = [false, true].map(|large| vector::Stamp::new(&vector::map_station(size as f64, large)));
    for &(at, large) in spots {
        stamps[large as usize].paint(pixels, bitmap.bmWidth, bitmap.bmHeight, [at.x + origin.x, at.y + origin.y]);
    }
}

pub fn station_size(line_h: i32) -> i32 {
    line_h * STATION_MARK_PERCENT / 100
}

pub fn spread(points: impl Iterator<Item = (POINT, bool)>, gap: i32) -> Vec<(POINT, bool)> {
    let mut kept: Vec<(POINT, bool)> = Vec::new();
    for (p, large) in points {
        if kept.iter().all(|(q, _)| (p.x - q.x).abs() >= gap || (p.y - q.y).abs() >= gap) {
            kept.push((p, large));
        }
    }
    kept
}

const EDGE: [(i32, i32); 8] = [(-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1)];

pub(in crate::hud) fn edged(dc: HDC, x: i32, y: i32, w: &[u16], c: Rgb) {
    unsafe {
        SetTextColor(dc, colorref(TEXT_EDGE));
        for (dx, dy) in EDGE {
            let _ = TextOutW(dc, x + dx, y + dy, w);
        }
        SetTextColor(dc, colorref(c));
        let _ = TextOutW(dc, x, y, w);
    }
}

pub(in crate::hud) fn text(dc: HDC, face: Face, x: i32, y: i32, s: &str, c: Rgb) {
    unsafe {
        let old = SelectObject(dc, HGDIOBJ(face.font.0));
        edged(dc, x, y, &wide(s), c);
        SelectObject(dc, old);
    }
}

#[allow(clippy::too_many_arguments)]
pub(in crate::hud) fn place(dc: HDC, face: Face, left: i32, right: i32, y: i32, s: &str, anchor: Anchor, pad: i32, c: Rgb) {
    unsafe {
        let old = SelectObject(dc, HGDIOBJ(face.font.0));
        let w = wide(s);
        let mut size = SIZE::default();
        let _ = GetTextExtentPoint32W(dc, &w, &mut size);
        let x = match anchor {
            Anchor::W => left + pad + BD,
            Anchor::E => right - pad - BD - size.cx,
        };
        edged(dc, x, y + 1 + BD, &w, c);
        SelectObject(dc, old);
    }
}

pub(in crate::hud) fn delete_fonts(f: &Fonts) {
    for face in [f.row, f.head, f.small, f.title, f.bar] {
        unsafe {
            let _ = DeleteObject(HGDIOBJ(face.font.0));
        }
    }
}

pub(in crate::hud) fn make_fonts(hwnd: HWND, base: i32, scale: f64) -> Fonts {
    let face = |pt: i32, bold: bool| unsafe {
        let family: Vec<u16> = FONT_FAMILY.encode_utf16().chain(std::iter::once(0)).collect();
        let font = CreateFontW(
            -((pt as f64 * scale * 96.0 / 72.0).round() as i32),
            0,
            0,
            0,
            if bold { FW_BOLD.0 as i32 } else { FW_NORMAL.0 as i32 },
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            DEFAULT_QUALITY,
            (FIXED_PITCH.0 | FF_MODERN.0) as u32,
            PCWSTR(family.as_ptr()),
        );
        let dc = GetDC(Some(hwnd));
        let old = SelectObject(dc, HGDIOBJ(font.0));
        let mut tm = TEXTMETRICW::default();
        let _ = GetTextMetricsW(dc, &mut tm);
        let mut zero = SIZE::default();
        let _ = GetTextExtentPoint32W(dc, &wide("0"), &mut zero);
        SelectObject(dc, old);
        ReleaseDC(Some(hwnd), dc);
        Face { font, char_w: zero.cx, line_h: tm.tmAscent + tm.tmDescent }
    };
    Fonts {
        row: face(base, false),
        bar: face(FONT_PT + BAR_FONT_RISE, false),
        head: face(base, true),
        small: face((base - 2).max(7), false),
        title: face((base - 1).max(8), true),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_panel_fades_to_nothing_at_its_edges_and_is_whole_inside() {
        let (w, h, edge) = (100, 60, 10);
        assert_eq!(feather(0, w, h, edge), 0.0);
        assert_eq!(feather(30 * w + 50, w, h, edge), 1.0);
        let left = feather(30 * w + 5, w, h, edge);
        assert!(left > 0.0 && left < 1.0);
        assert!(feather(5 * w + 5, w, h, edge) < left);
        assert_eq!(feather(0, w, h, 0), 1.0);
    }
}
