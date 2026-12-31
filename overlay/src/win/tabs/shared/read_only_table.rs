use std::cell::Cell;

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT};
use windows::Win32::UI::Controls::{
    CDDS_ITEMPREPAINT, CDDS_PREPAINT, CDRF_DODEFAULT, CDRF_NOTIFYITEMDRAW, LVCF_TEXT, LVCOLUMNW, LVM_ENSUREVISIBLE, LVM_SETCOLUMNW, LVS_REPORT,
    LVS_SHOWSELALWAYS, LVS_SINGLESEL, NMLVCUSTOMDRAW, WC_LISTVIEWW,
};
use windows::Win32::UI::WindowsAndMessaging::{CreateWindowExW, WINDOW_STYLE, WS_CHILD, WS_EX_CLIENTEDGE, WS_TABSTOP};
use windows::core::{PCWSTR, PWSTR};

use crate::win::main_window::{send, wide};
use crate::win::tabs::shared::expected_table::{autosize_columns, colour_row, highlight_selection, insert_columns, redraw, set_cells, style_list};

pub struct ReadOnlyTable {
    pub list: HWND,
    headings: Vec<String>,
    highlight: Cell<Option<usize>>,
    total: Cell<Option<usize>>,
}

impl ReadOnlyTable {
    pub fn create(parent: HWND, instance: HINSTANCE, columns: &[(String, bool)]) -> Result<ReadOnlyTable, String> {
        let style = LVS_REPORT | LVS_SINGLESEL | LVS_SHOWSELALWAYS;
        let list = unsafe {
            CreateWindowExW(
                WS_EX_CLIENTEDGE,
                WC_LISTVIEWW,
                PCWSTR::null(),
                WS_CHILD | WS_TABSTOP | WINDOW_STYLE(style),
                0,
                0,
                0,
                0,
                Some(parent),
                None,
                Some(instance),
                None,
            )
        }
        .map_err(|e| e.to_string())?;
        style_list(list);
        let refs: Vec<(&str, bool)> = columns.iter().map(|(h, r)| (h.as_str(), *r)).collect();
        insert_columns(list, &refs);
        let table = ReadOnlyTable { list, headings: columns.iter().map(|c| c.0.clone()).collect(), highlight: Cell::new(None), total: Cell::new(None) };
        table.autosize();
        Ok(table)
    }

    pub fn show(&self, cells: &[Vec<String>]) {
        self.show_with_total(cells, None);
    }

    pub fn show_with_total(&self, cells: &[Vec<String>], total: Option<usize>) {
        self.highlight.set(None);
        self.total.set(total);
        set_cells(self.list, cells);
        self.autosize();
        redraw(self.list);
    }

    pub fn set_heading(&mut self, index: usize, heading: &str) {
        self.headings[index] = heading.to_string();
        let mut text = wide(heading);
        let column = LVCOLUMNW { mask: LVCF_TEXT, pszText: PWSTR(text.as_mut_ptr()), ..Default::default() };
        send(self.list, LVM_SETCOLUMNW, index, &column as *const LVCOLUMNW as isize);
        self.autosize();
    }

    pub fn autosize(&self) {
        let headings: Vec<&str> = self.headings.iter().map(String::as_str).collect();
        autosize_columns(self.list, &headings);
    }

    pub fn custom_draw(&self, lparam: LPARAM) -> LRESULT {
        let cd = unsafe { &mut *(lparam.0 as *mut NMLVCUSTOMDRAW) };
        if cd.nmcd.dwDrawStage == CDDS_PREPAINT {
            return LRESULT(CDRF_NOTIFYITEMDRAW as isize);
        }
        if cd.nmcd.dwDrawStage != CDDS_ITEMPREPAINT {
            return LRESULT(CDRF_DODEFAULT as isize);
        }
        colour_row(cd, self.highlight.get(), self.total.get())
    }

    pub fn refuse_selection(&self, lparam: LPARAM) -> LRESULT {
        highlight_selection(self.list, &self.highlight, lparam);
        LRESULT(1)
    }

    pub fn clear_mark(&self) {
        self.highlight.set(None);
        redraw(self.list);
    }

    pub fn mark_row(&self, row: usize) {
        self.highlight.set(Some(row));
        send(self.list, LVM_ENSUREVISIBLE, row, 0);
        redraw(self.list);
    }

    pub fn picked(&self, lparam: LPARAM) -> Option<usize> {
        highlight_selection(self.list, &self.highlight, lparam)
    }
}
