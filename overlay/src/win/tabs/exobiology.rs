use std::cell::RefCell;
use std::rc::Rc;

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{DT_RIGHT, DT_SINGLELINE, DT_VCENTER, HDC, HFONT, InvalidateRect};
use windows::Win32::UI::Controls::{DRAWITEMSTRUCT, NMITEMACTIVATE, WM_MOUSELEAVE};
use windows::Win32::UI::WindowsAndMessaging::{
    DefWindowProcW, HWND_TOP, SW_HIDE, SW_SHOW, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetWindowPos, ShowWindow, WM_ERASEBKGND, WM_LBUTTONDBLCLK,
    WM_LBUTTONDOWN, WM_MOUSEMOVE, WM_PAINT, WM_RBUTTONUP, WM_SETFONT,
};
use windows::core::w;

use crate::database::MapGrid;
use crate::exobio_codex::{Region, Variant, advice};
use crate::table::thousands_i;
use crate::theme::TABLE_TEXT;
use crate::unsold::Unsold;

use crate::win::tabs::shared::canvas::{Canvas, CarrierMark, LEGEND_HEIGHT, MapLayout, draw_aligned, gradient, point, region_bounds, tint};
use crate::win::tabs::shared::expected_table::{fitted_height, hold, redraw, show_first_column_only, stretch_first_column};
use crate::win::main_window::{self, place, send};
use crate::win::tabs::shared::page::{PageLayout, ZOOM_OUT, button, draw_check, value_range, value_share};
use crate::win::tabs::shared::read_only_table::ReadOnlyTable;

const PREDICTED: &str = "Show variants never reported";
const PREDICTED_WIDTH: i32 = 220;
const COLUMNS: usize = 2;
const REGION: &str = "Region";
const NOT_LOGGED: &str = "Species not logged";

enum Listing {
    Regions(Vec<u8>),
    Species,
    Variants(Vec<Variant>),
}

pub struct ExobioPage {
    pub check: HWND,
    pub zoom_out: HWND,
    pub table: ReadOnlyTable,
    pub canvas: Canvas,
    regions: Vec<Region>,
    counts: Vec<(u8, usize, usize)>,
    unsold: Option<Unsold>,
    band: RECT,
    predicted: bool,
    selected: Option<u8>,
    hover: Option<u8>,
    zoomed: bool,
    listing: Listing,
    note: RefCell<Option<Variant>>,
    list_box: (i32, i32, i32, i32),
    line: i32,
    font: HFONT,
}

impl ExobioPage {
    pub fn create(parent: HWND, instance: HINSTANCE) -> Result<ExobioPage, String> {
        let canvas = Canvas::create(parent, instance, w!("EdOverlayExobio"), Some(wndproc))?;
        let check = button(parent, instance, PREDICTED)?;
        let zoom_out = button(parent, instance, ZOOM_OUT)?;
        let table = ReadOnlyTable::create(parent, instance, &[(REGION.into(), false), (NOT_LOGGED.into(), true)])?;
        for control in [check, zoom_out, table.list] {
            unsafe {
                let _ = SetWindowPos(control, Some(HWND_TOP), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            }
        }
        Ok(ExobioPage {
            check,
            zoom_out,
            table,
            canvas,
            regions: Vec::new(),
            counts: Vec::new(),
            unsold: None,
            band: RECT::default(),
            predicted: false,
            selected: None,
            hover: None,
            zoomed: false,
            listing: Listing::Species,
            note: RefCell::new(None),
            list_box: (0, 0, 0, 0),
            line: 0,
            font: HFONT::default(),
        })
    }

    pub fn controls(&self) -> Vec<HWND> {
        vec![self.check, self.zoom_out, self.canvas.hwnd, self.table.list]
    }

    pub fn owns(&self, hwnd: HWND) -> bool {
        self.canvas.hwnd == hwnd
    }

    pub fn set_fonts(&mut self, font: HFONT, small: HFONT) {
        self.font = font;
        self.canvas.set_fonts(font, small);
        for control in [self.check, self.zoom_out, self.table.list] {
            send(control, WM_SETFONT, font.0 as usize, 1);
        }
        self.table.autosize();
    }

    pub fn layout(&mut self, l: &PageLayout) {
        let px = |v: i32| v * l.dpi / 96;
        let (w, h) = (l.page.right - l.page.left, l.page.bottom - l.page.top);
        let left = l.page.left + l.gap;
        let button_h = l.line + px(4);
        place(self.canvas.hwnd, l.page.left, l.page.top, w, h);
        place(self.check, left, l.page.top + (l.band - button_h) / 2, px(PREDICTED_WIDTH), button_h);
        place(self.zoom_out, left, l.page.top + l.band + l.gap, l.button_w, button_h);
        self.band = RECT { left: l.gap + px(PREDICTED_WIDTH) + l.gap, top: 0, right: w - l.gap, bottom: l.band };
        let top = l.page.top + l.band + l.gap;
        self.list_box = (l.page.right - l.gap - l.list_w, top, l.list_w, l.page.bottom - 2 * l.gap - LEGEND_HEIGHT - top);
        self.line = l.line;
        self.canvas.set_layout(MapLayout {
            top: l.band,
            right: l.list_w + 2 * l.gap,
            pad: l.gap,
            inset: button_h + 2 * l.gap,
            search: RECT::default(),
        });
        self.fit_list();
    }

    fn fit_list(&self) {
        let (x, y, w, most) = self.list_box;
        hold(self.table.list);
        place(self.table.list, x, y, w, most);
        self.table.autosize();
        self.size_columns();
        place(self.table.list, x, y, w, fitted_height(self.table.list).min(most));
        self.size_columns();
        redraw(self.table.list);
    }

    fn size_columns(&self) {
        if self.zoomed && !self.predicted {
            show_first_column_only(self.table.list, COLUMNS);
        } else {
            stretch_first_column(self.table.list, COLUMNS);
        }
    }

    pub fn show_grid(&mut self, grid: Rc<MapGrid>) {
        self.canvas.show_grid(grid);
    }

    pub fn show_carriers(&mut self, mark: CarrierMark, pts: &[[f64; 3]]) {
        self.canvas.show_carriers(mark, pts);
    }

    pub fn show_stations(&mut self, stations: &[([f64; 3], bool)]) {
        self.canvas.show_stations(stations);
    }

    pub fn show(&mut self, regions: Vec<Region>) {
        self.counts = regions
            .iter()
            .filter_map(|r| Some((u8::try_from(r.id).ok()?, r.missing_species().len(), r.predicted_variants().len())))
            .collect();
        self.regions = regions;
        self.refresh();
    }

    pub fn show_unsold(&mut self, unsold: &Unsold) {
        self.unsold = Some(unsold.clone());
        self.canvas.invalidate();
    }

    pub fn show_level(&self) {
        unsafe {
            let _ = ShowWindow(self.zoom_out, if self.zoomed { SW_SHOW } else { SW_HIDE });
        }
    }

    fn region(&self, id: u8) -> Option<&Region> {
        self.regions.iter().find(|r| r.id == i64::from(id))
    }

    fn values(&self) -> Vec<(u8, usize)> {
        self.counts.iter().map(|&(id, species, variants)| (id, if self.predicted { variants } else { species })).collect()
    }

    fn measure(&self) -> &'static str {
        if self.predicted { "variants never reported" } else { "species not logged" }
    }

    fn refresh(&mut self) {
        self.note.replace(None);
        self.show_list();
        self.canvas.invalidate();
    }

    fn show_list(&mut self) {
        let region = self.selected.and_then(|id| self.region(id)).cloned();
        let (heading, column, cells, listing): (String, &str, Vec<Vec<String>>, Listing) = match region {
            None => {
                let mut rows = self.values();
                rows.sort_by_key(|&(_, n)| std::cmp::Reverse(n));
                let name = |id: u8| self.region(id).map(|r| r.name.clone()).unwrap_or_default();
                let cells = rows.iter().map(|&(id, n)| vec![name(id), thousands_i(n as i64)]).collect();
                let column = if self.predicted { "Variants never reported" } else { NOT_LOGGED };
                (REGION.to_string(), column, cells, Listing::Regions(rows.into_iter().map(|r| r.0).collect()))
            }
            Some(r) if self.predicted => {
                let rows: Vec<Variant> = r.predicted_variants().into_iter().cloned().collect();
                let cells = rows.iter().map(|v| vec![v.entry.clone(), v.expected.map_or(String::new(), |e| format!("{e:.2}"))]).collect();
                (format!("Variant  \u{00B7}  {} never reported", rows.len()), "Expected", cells, Listing::Variants(rows))
            }
            Some(r) if self.zoomed => {
                let rows: Vec<Variant> = r.missing_variants().into_iter().cloned().collect();
                let cells = rows.iter().map(|v| vec![v.entry.clone(), String::new()]).collect();
                let heading = format!("Variant  \u{00B7}  {} of {} not logged", rows.len(), r.recorded_variants());
                (heading, "", cells, Listing::Variants(rows))
            }
            Some(r) => {
                let rows = r.missing_species();
                let cells = rows.iter().map(|s| vec![s.species.clone(), thousands_i(s.variants as i64)]).collect();
                let heading = format!("Species  \u{00B7}  {} of {} not logged", rows.len(), r.recorded_species());
                (heading, "Variants", cells, Listing::Species)
            }
        };
        self.listing = listing;
        self.table.set_heading(0, &heading);
        self.table.set_heading(1, column);
        self.table.show(&cells);
        self.fit_list();
    }

    fn zoom_to(&mut self, region: u8) {
        let Some(bounds) = self.canvas.grid.as_ref().and_then(|g| region_bounds(&g.regions, region)) else { return };
        self.selected = Some(region);
        self.zoomed = true;
        self.canvas.show_bounds(bounds);
        self.show_level();
        self.refresh();
    }

    pub fn go_out(&mut self) {
        if !self.zoomed {
            return;
        }
        self.zoomed = false;
        self.canvas.show_galaxy();
        self.show_level();
        self.refresh();
    }

    pub fn toggle(&mut self) {
        self.predicted = !self.predicted;
        unsafe {
            let _ = InvalidateRect(Some(self.check), None, false);
        }
        self.refresh();
    }

    pub fn picked(&self, lparam: LPARAM) -> LRESULT {
        if let Some(item) = self.table.picked(lparam)
            && let Listing::Variants(rows) = &self.listing
        {
            self.note.replace(rows.get(item).cloned());
            self.canvas.invalidate();
        }
        LRESULT(1)
    }

    pub fn activated(&mut self, lparam: LPARAM) {
        let item = unsafe { &*(lparam.0 as *const NMITEMACTIVATE) }.iItem;
        let Ok(row) = usize::try_from(item) else { return };
        let region = match &self.listing {
            Listing::Regions(ids) => ids.get(row).copied(),
            _ if self.zoomed => None,
            _ => self.selected,
        };
        if let Some(region) = region {
            self.zoom_to(region);
        }
    }

    fn click(&mut self, x: i32, y: i32) {
        if self.zoomed {
            return;
        }
        let region = self.canvas.region_at(x, y);
        if region != self.selected {
            self.selected = region;
            self.refresh();
        }
    }

    fn double_click(&mut self, x: i32, y: i32) {
        if let Some(region) = self.canvas.region_at(x, y).filter(|&r| !self.zoomed || self.selected != Some(r)) {
            self.zoom_to(region);
        }
    }

    fn mouse_move(&mut self, x: i32, y: i32) {
        self.canvas.track_mouse();
        let hover = self.canvas.region_at(x, y);
        if hover != self.hover {
            self.hover = hover;
            self.canvas.invalidate();
        }
    }

    fn mouse_leave(&mut self) {
        self.canvas.mouse_left();
        if self.hover.take().is_some() {
            self.canvas.invalidate();
        }
    }

    fn paint(&mut self) {
        self.canvas.refresh_cache();
        let values = self.values();
        let range = value_range(&values);
        let mut colours = [None; 256];
        for &(id, n) in values.iter().filter(|v| v.1 > 0) {
            colours[id as usize] = Some(tint(gradient(value_share(n, range)), self.hover == Some(id), self.selected == Some(id) && !self.zoomed));
        }
        self.canvas.paint(
            |cache, pixels| {
                Canvas::shade(cache, pixels, self.selected, |i, space| {
                    Some(Canvas::region_colour(space, cache.density[i], colours[cache.ids[i] as usize]?, 1.0))
                })
            },
            |dc, client| self.draw_text(dc, client, values.clone(), range),
            |_, _, _| {},
        );
    }

    fn draw_text(&self, dc: HDC, client: RECT, mut values: Vec<(u8, usize)>, (low, high): (usize, usize)) {
        self.canvas.draw_landmarks(dc, self.zoomed, |_, _| true);
        if let Some(unsold) = &self.unsold {
            draw_aligned(dc, self.font, self.band, &unsold_text(unsold), TABLE_TEXT, DT_RIGHT | DT_VCENTER | DT_SINGLELINE);
        }
        if !self.zoomed {
            values.sort_by_key(|&(_, n)| std::cmp::Reverse(n));
            let names = values.iter().filter_map(|&(id, _)| Some((id as usize, self.region(id)?.name.as_str())));
            self.canvas.draw_region_labels(dc, names);
        }
        let shown = if self.zoomed { self.selected } else { self.hover.or(self.selected) };
        if let Some((region, n)) = shown.and_then(|id| self.region(id).zip(values.iter().find(|v| v.0 == id).map(|v| v.1))) {
            let count = if self.zoomed && !self.predicted {
                format!("{} species, {} variants not logged", thousands_i(n as i64), thousands_i(region.missing_variants().len() as i64))
            } else {
                format!("{} {}", thousands_i(n as i64), self.measure())
            };
            self.canvas.draw_caption(dc, self.line, &[&region.name, &count]);
        }
        if high > 0 {
            let marks = [low, (low + high) / 2, high].map(|n| thousands_i(n as i64));
            let mut caption = self.measure().to_string();
            caption[..1].make_ascii_uppercase();
            self.canvas.draw_legend(dc, self.canvas.panel(client), &format!("{caption} per region"), marks, false);
        }
        if let Some(variant) = self.note.borrow().as_ref() {
            self.canvas.draw_note(dc, self.line, &variant.entry, &advice(variant));
        }
    }

    pub fn draw_check(&self, item: &DRAWITEMSTRUCT) {
        draw_check(item, self.font, self.predicted, PREDICTED);
    }
}

fn unsold_text(unsold: &Unsold) -> String {
    let count = |n: usize, one: &str, many: &str| format!("{} {}", thousands_i(n as i64), if n == 1 { one } else { many });
    let ((samples, biology), (bodies, exploration)) = (unsold.biology(), unsold.exploration());
    format!(
        "Unsold:  biology {} Cr ({})   \u{00B7}   exploration at least {} Cr ({})",
        thousands_i(biology),
        count(samples, "sample", "samples"),
        thousands_i(exploration),
        count(bodies, "body", "bodies"),
    )
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let (x, y) = point(lparam);
    let handled = match msg {
        WM_ERASEBKGND => return LRESULT(1),
        WM_PAINT => main_window::with_exobio(hwnd, |p| p.paint()),
        WM_MOUSEMOVE => main_window::with_exobio(hwnd, |p| p.mouse_move(x, y)),
        WM_MOUSELEAVE => main_window::with_exobio(hwnd, |p| p.mouse_leave()),
        WM_LBUTTONDOWN => main_window::with_exobio(hwnd, |p| p.click(x, y)),
        WM_LBUTTONDBLCLK => main_window::with_exobio(hwnd, |p| p.double_click(x, y)),
        WM_RBUTTONUP => main_window::with_exobio(hwnd, |p| p.go_out()),
        _ => None,
    };
    match handled {
        Some(()) => LRESULT(0),
        None => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_scale_runs_from_the_fewest_to_the_most_and_ignores_finished_regions() {
        let range = value_range(&[(1, 0), (2, 60), (3, 80), (4, 70)]);
        assert_eq!(range, (60, 80));
        assert_eq!([60, 70, 80].map(|n| value_share(n, range)), [0.0, 0.5, 1.0]);
        assert_eq!(value_share(5, value_range(&[(1, 5)])), 1.0);
    }
}
