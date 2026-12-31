use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT};
use windows::Win32::Graphics::Gdi::{
    CreatePen, CreateSolidBrush, DT_LEFT, DT_RIGHT, DT_VCENTER, DeleteObject, HDC, HFONT, HGDIOBJ, PS_SOLID, Polygon, SelectObject,
};
use windows::Win32::UI::Controls::{
    CDDS_ITEMPOSTPAINT, CDDS_ITEMPREPAINT, CDRF_DODEFAULT, CDRF_NOTIFYPOSTPAINT, LVIR_BOUNDS, LVM_GETITEMRECT, NMLVCUSTOMDRAW,
};

use crate::theme::{MAP_LABEL, MAP_SPACE, Rgb, SITE_MARKS};

use crate::win::tabs::shared::canvas::draw_aligned;
use crate::win::tabs::shared::expected_table::colorref;
use crate::win::main_window::send;
use crate::win::tabs::shared::read_only_table::ReadOnlyTable;

pub const MARK: i32 = 4;
pub const MARK_INDENT: &str = "      ";
const ROW_MARK_X: i32 = 12;
const KEY_TEXT_X: i32 = 26;
const KEY_COUNT_PAD: i32 = 6;
const SQUARES: usize = 3;
const DIAMONDS: usize = 3;
const CIRCLE_CORNERS: usize = 12;

fn corners(mark: usize, x: i32, y: i32, r: i32) -> Vec<POINT> {
    let at = |dx: i32, dy: i32| POINT { x: x + dx, y: y + dy };
    if mark < SQUARES {
        return vec![at(-r, -r), at(r, -r), at(r, r), at(-r, r)];
    }
    if mark < SQUARES + DIAMONDS {
        let d = r + r / 3;
        return vec![at(0, -d), at(d, 0), at(0, d), at(-d, 0)];
    }
    (0..CIRCLE_CORNERS)
        .map(|k| {
            let t = k as f64 * std::f64::consts::TAU / CIRCLE_CORNERS as f64;
            at((r as f64 * t.cos()).round() as i32, (r as f64 * t.sin()).round() as i32)
        })
        .collect()
}

pub fn draw_mark(dc: HDC, mark: usize, x: i32, y: i32, r: i32) {
    let shape = |r: i32, c: Rgb| unsafe {
        let brush = CreateSolidBrush(colorref(c));
        let pen = CreatePen(PS_SOLID, 1, colorref(c));
        let old = (SelectObject(dc, HGDIOBJ(brush.0)), SelectObject(dc, HGDIOBJ(pen.0)));
        let _ = Polygon(dc, &corners(mark, x, y, r));
        SelectObject(dc, old.0);
        SelectObject(dc, old.1);
        let _ = DeleteObject(HGDIOBJ(brush.0));
        let _ = DeleteObject(HGDIOBJ(pen.0));
    };
    shape(r + 1, MAP_SPACE);
    shape(r, SITE_MARKS[mark]);
}

pub fn draw_key(dc: HDC, font: HFONT, dpi: i32, row: RECT, mark: usize, label: &str, count: &str) {
    let px = |v: i32| v * dpi / 96;
    draw_mark(dc, mark, row.left + px(ROW_MARK_X), (row.top + row.bottom) / 2, px(MARK));
    draw_aligned(dc, font, RECT { left: row.left + px(KEY_TEXT_X), ..row }, label, MAP_LABEL, DT_LEFT | DT_VCENTER);
    draw_aligned(dc, font, RECT { right: row.right - px(KEY_COUNT_PAD), ..row }, count, MAP_LABEL, DT_RIGHT | DT_VCENTER);
}

pub fn draw_marked_rows(table: &ReadOnlyTable, lparam: LPARAM, dpi: i32, mark_of: impl Fn(usize) -> Option<usize>) -> LRESULT {
    let cd = unsafe { &*(lparam.0 as *const NMLVCUSTOMDRAW) };
    if cd.nmcd.dwDrawStage == CDDS_ITEMPREPAINT {
        return LRESULT(table.custom_draw(lparam).0 | CDRF_NOTIFYPOSTPAINT as isize);
    }
    if cd.nmcd.dwDrawStage != CDDS_ITEMPOSTPAINT {
        return table.custom_draw(lparam);
    }
    let item = cd.nmcd.dwItemSpec;
    if let Some(mark) = mark_of(item)
        && let Some(row) = row_bounds(table.list, item)
    {
        draw_mark(cd.nmcd.hdc, mark, row.left + ROW_MARK_X * dpi / 96, (row.top + row.bottom) / 2, MARK * dpi / 96);
    }
    LRESULT(CDRF_DODEFAULT as isize)
}

fn row_bounds(list: HWND, item: usize) -> Option<RECT> {
    let mut row = RECT { left: LVIR_BOUNDS as i32, ..Default::default() };
    (send(list, LVM_GETITEMRECT, item, &mut row as *mut RECT as isize) != 0).then_some(row)
}
