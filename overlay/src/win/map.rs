use std::collections::{BTreeSet, HashMap, HashSet};
use std::ops::RangeInclusive;

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, CreateFontW, DEFAULT_CHARSET, DT_CENTER, DT_LEFT, DT_VCENTER, DeleteObject, FF_DONTCARE, FW_NORMAL,
    GetDC, HDC, HFONT, HGDIOBJ, IntersectClipRect, OUT_DEFAULT_PRECIS, ReleaseDC, SelectClipRgn, VARIABLE_PITCH,
};
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::WindowsAndMessaging::{
    DefWindowProcW, WM_ERASEBKGND, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_MOUSEMOVE, WM_PAINT, WM_RBUTTONUP,
};
use windows::core::{PCWSTR, w};

use crate::database::{MAP_GRID, REGION_CELL_LY, RegionExpected};
use crate::kinds::{GGG_KEY, GGG_PREDICTED, KINDS};
use crate::names::{SECTOR_LY, sector_cell};
use crate::table::{thousands, thousands_i};
use crate::theme::{
    GREEN_GAS_GIANT, JUMP_CARRIER, MAP_CONFIRMED, MAP_FADE, MAP_LABEL, MAP_SECTOR_ALPHA, MAP_SECTOR_GRID, MAP_SECTOR_NAME, MAP_SECTOR_ZERO,
    MAP_SELECTED, MAP_SPACE, MAP_ZERO, Rgb,
};

use super::canvas::{Cache, Canvas, LEGEND_LINE, REGIONS, draw_aligned, draw_outlined, draw_text, gradient, lerp, outline, point, text_size, text_width, tint};
use super::expected_table::fill;
use super::main_window;
use super::vector;
use super::overlay::carrier_icon;

const ZOOM_MARGIN_COLUMNS: f64 = 0.5;
const PICK_EDGE: i32 = 2;
const DOT: i32 = 1;
const GGG_DOT: i32 = 3;
const LABEL_PAD: i32 = 4;
const LABEL_MIN_PERCENT: i32 = 75;
const LABEL_MAX_PERCENT: i32 = 160;
const LABEL_FACE: &str = "Segoe UI";
const COLUMN_EPSILON: f64 = 1e-4;
const FOCUS_REACH: i64 = 1;
const FOCUS_MARGIN_COLUMNS: f64 = 1.0;

pub enum MapClick {
    Region(i64),
    Zoom(i64),
    Sector(String),
    Square(Vec<RegionExpected>),
    ZoomOut,
    Unnamed,
}

struct Region {
    name: String,
    systems: i64,
    known: i64,
    p: [f64; KINDS.len()],
    conf: [i64; KINDS.len()],
    sectors: i64,
}

fn region_row(id: i64, r: &Region) -> RegionExpected {
    RegionExpected { region: r.name.clone(), id: Some(id), systems: r.systems, known: r.known, p: r.p, conf: r.conf, sectors: r.sectors }
}

struct Zoom {
    region: u8,
    columns: Vec<(i64, i64)>,
    index: HashMap<(i64, i64), usize>,
    sectors: Vec<RegionExpected>,
    by_column: Vec<Vec<usize>>,
    loaded: bool,
    picked: Option<String>,
    outline: Option<(String, (f64, f64, f64, f64))>,
    hover: Option<usize>,
    galaxy: [f64; KINDS.len()],
    bounds: (usize, usize, usize, usize),
    focus: Option<(i64, i64)>,
    marked: Option<usize>,
}

impl Zoom {
    fn in_focus(&self, (x, z): (i64, i64)) -> bool {
        self.focus.is_some_and(|(fx, fz)| (x - fx).abs() <= FOCUS_REACH && (z - fz).abs() <= FOCUS_REACH)
    }

    fn focus_cells(&self) -> Vec<(i64, i64)> {
        let Some((fx, fz)) = self.focus else { return Vec::new() };
        (-FOCUS_REACH..=FOCUS_REACH).flat_map(|dz| (-FOCUS_REACH..=FOCUS_REACH).map(move |dx| (fx + dx, fz + dz))).collect()
    }

    fn lit_column(&self) -> Option<usize> {
        self.marked.or_else(|| self.picked_column())
    }

    fn picked_column(&self) -> Option<usize> {
        let picked = self.picked.as_deref()?;
        self.by_column.iter().position(|members| members.iter().any(|&i| self.sectors[i].region == picked))
    }

    fn value(&self, col: usize, kind: usize) -> f64 {
        self.by_column[col].iter().map(|&i| self.sectors[i].p[kind]).sum()
    }
}

struct Lines {
    first: i32,
    line: i32,
    shown: usize,
}

pub struct MapView {
    pub canvas: Canvas,
    regions: Vec<Option<Region>>,
    columns: Vec<i32>,
    kind: usize,
    selected: Option<u8>,
    hover: Option<u8>,
    caption_line: i32,
    zoom: Option<Zoom>,
    confirmed: Vec<(usize, f64, f64)>,
    ggg: bool,
    ggg_points: Vec<(bool, f64, f64)>,
    carriers: Vec<(f64, f64)>,
    label: (i32, HFONT),
}

const GGG_LEGEND: &str = "Green gas giants not visited";
const GGG_LEGEND_CONFIRMED: &str = "reported green";
const GGG_LEGEND_PREDICTED: &str = "~ predicted green";

fn ggg_dot(dc: HDC, px: i32, py: i32, predicted: bool) {
    let rim = GGG_DOT + 1;
    fill(dc, RECT { left: px - rim, right: px + rim + 1, top: py - rim, bottom: py + rim + 1 }, MAP_SPACE);
    fill(dc, RECT { left: px - GGG_DOT, right: px + GGG_DOT + 1, top: py - GGG_DOT, bottom: py + GGG_DOT + 1 }, GREEN_GAS_GIANT);
    if predicted {
        let hole = GGG_DOT - 1;
        fill(dc, RECT { left: px - hole, right: px + hole + 1, top: py - hole, bottom: py + hole + 1 }, MAP_SPACE);
    }
}

fn column_span() -> f64 {
    SECTOR_LY / REGION_CELL_LY
}

fn column_range(cell: usize) -> RangeInclusive<i64> {
    let span = column_span();
    let lo = (cell as f64 / span).floor() as i64;
    let hi = ((cell as f64 + 1.0 - COLUMN_EPSILON) / span).floor() as i64;
    lo..=hi
}

fn column_bounds((cx0, cz0): (i64, i64), (cx1, cz1): (i64, i64), margin: f64) -> (usize, usize, usize, usize) {
    let span = column_span();
    let last = (MAP_GRID - 1) as f64;
    let lo = |c: i64| ((c as f64 - margin) * span).floor().clamp(0.0, last) as usize;
    let hi = |c: i64| ((c as f64 + 1.0 + margin) * span).ceil().clamp(0.0, last) as usize;
    (lo(cx0), lo(cz0), hi(cx1), hi(cz1))
}

fn region_columns(regions: &[u8], region: u8) -> Vec<(i64, i64)> {
    let mut set = BTreeSet::new();
    for z in 0..MAP_GRID {
        let row = &regions[z * MAP_GRID..(z + 1) * MAP_GRID];
        let mut x = 0;
        while x < MAP_GRID {
            if row[x] != region {
                x += 1;
                continue;
            }
            let start = x;
            while x < MAP_GRID && row[x] == region {
                x += 1;
            }
            let (from, to) = (*column_range(start).start(), *column_range(x - 1).end());
            for cz in column_range(z) {
                for cx in from..=to {
                    set.insert((cx, cz));
                }
            }
        }
    }
    set.into_iter().collect()
}

fn label_font(line: i32) -> HFONT {
    let face: Vec<u16> = LABEL_FACE.encode_utf16().chain(Some(0)).collect();
    unsafe {
        CreateFontW(
            line,
            0,
            0,
            0,
            FW_NORMAL.0 as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            CLEARTYPE_QUALITY,
            (VARIABLE_PITCH.0 | FF_DONTCARE.0) as u32,
            PCWSTR(face.as_ptr()),
        )
    }
}

fn tone(v: f64, max: f64, zero: f64) -> (Rgb, f64) {
    let t = if max > 0.0 { (v / max).sqrt() } else { 0.0 };
    let opacity = if v < zero { 0.0 } else { (t / MAP_FADE).min(1.0) };
    (gradient(t), opacity)
}

impl MapView {
    pub fn create(parent: HWND, instance: HINSTANCE) -> Result<MapView, String> {
        Ok(MapView {
            canvas: Canvas::create(parent, instance, w!("EdOverlayMap"), Some(wndproc))?,
            regions: (0..REGIONS).map(|_| None).collect(),
            columns: Vec::new(),
            kind: 0,
            selected: None,
            hover: None,
            caption_line: 0,
            zoom: None,
            confirmed: Vec::new(),
            ggg: false,
            ggg_points: Vec::new(),
            carriers: Vec::new(),
            label: (0, HFONT::default()),
        })
    }

    pub fn set_kind(&mut self, kind: usize) {
        self.kind = kind;
        self.invalidate();
    }

    pub fn kind(&self) -> usize {
        self.kind
    }

    pub fn set_ggg(&mut self, on: bool) {
        self.ggg = on;
        self.invalidate();
    }

    pub fn key(&self) -> &'static str {
        if self.ggg { GGG_KEY } else { KINDS[self.kind].key }
    }

    pub fn selected_region(&self) -> Option<i64> {
        self.selected.map(i64::from)
    }

    pub fn set_caption_line(&mut self, height: i32) {
        if height != self.caption_line {
            self.caption_line = height;
            self.invalidate();
        }
    }

    fn caption_region(&self) -> Option<&Region> {
        let id = self.zoom.as_ref().map(|z| z.region).or(self.hover).or(self.selected)?;
        self.regions[id as usize].as_ref().filter(|r| !r.name.is_empty())
    }

    pub fn zoomed_region(&self) -> Option<i64> {
        self.zoom.as_ref().map(|z| i64::from(z.region))
    }

    pub fn selected_total(&self) -> Option<RegionExpected> {
        let id = self.selected?;
        self.regions[id as usize].as_ref().map(|r| region_row(id as i64, r))
    }

    pub fn region_rows(&self) -> Vec<RegionExpected> {
        self.regions.iter().enumerate().filter_map(|(id, r)| r.as_ref().filter(|r| !r.name.is_empty()).map(|r| region_row(id as i64, r))).collect()
    }

    pub fn region_named(&self, name: &str) -> Option<i64> {
        self.regions.iter().position(|r| r.as_ref().is_some_and(|r| r.name == name)).map(|id| id as i64)
    }

    pub fn region_at_cells(&self, u: f64, v: f64) -> Option<i64> {
        let grid = self.canvas.grid.as_ref()?;
        let last = (MAP_GRID - 1) as f64;
        let (x, z) = (u.floor().clamp(0.0, last) as usize, v.floor().clamp(0.0, last) as usize);
        let id = grid.regions[z * MAP_GRID + x];
        (id != 0).then_some(i64::from(id))
    }

    pub fn zoom_to(&mut self, region: i64) -> bool {
        let Ok(region) = u8::try_from(region) else { return false };
        let Some(grid) = self.canvas.grid.as_ref() else { return false };
        let columns = region_columns(&grid.regions, region);
        let (Some(cx0), Some(cx1)) = (columns.iter().map(|c| c.0).min(), columns.iter().map(|c| c.0).max()) else {
            return false;
        };
        let (cz0, cz1) = (columns.iter().map(|c| c.1).min().unwrap_or(0), columns.iter().map(|c| c.1).max().unwrap_or(0));
        let bounds = column_bounds((cx0, cz0), (cx1, cz1), ZOOM_MARGIN_COLUMNS);
        let index = columns.iter().enumerate().map(|(i, c)| (*c, i)).collect();
        let by_column = vec![Vec::new(); columns.len()];
        self.zoom = Some(Zoom {
            region,
            columns,
            index,
            sectors: Vec::new(),
            by_column,
            loaded: false,
            picked: None,
            outline: None,
            hover: None,
            galaxy: [0.0; KINDS.len()],
            bounds,
            focus: None,
            marked: None,
        });
        self.canvas.show_bounds(bounds);
        self.selected = Some(region);
        true
    }

    pub fn focus_on(&mut self, column: (i64, i64)) {
        let Some(zoom) = self.zoom.as_mut() else { return };
        zoom.focus = Some(column);
        let reach = (FOCUS_REACH, FOCUS_REACH);
        let bounds = column_bounds((column.0 - reach.0, column.1 - reach.1), (column.0 + reach.0, column.1 + reach.1), FOCUS_MARGIN_COLUMNS);
        self.canvas.show_bounds(bounds);
    }

    fn focus_picked(&mut self) {
        let Some(zoom) = self.zoom.as_ref() else { return };
        if let Some(col) = zoom.picked_column().filter(|&c| !zoom.in_focus(zoom.columns[c])) {
            self.focus_on(zoom.columns[col]);
        }
    }

    pub fn zoom_out(&mut self) -> bool {
        if let Some(zoom) = self.zoom.as_mut().filter(|z| z.focus.is_some()) {
            zoom.focus = None;
            self.canvas.show_bounds(zoom.bounds);
            return true;
        }
        if self.zoom.take().is_none() {
            return false;
        }
        self.canvas.show_galaxy();
        true
    }

    pub fn show_region_sectors(&mut self, region: i64, rows: Vec<RegionExpected>, galaxy: [f64; KINDS.len()]) {
        let Some(zoom) = self.zoom.as_mut().filter(|z| i64::from(z.region) == region) else { return };
        let mut by_column = vec![Vec::new(); zoom.columns.len()];
        for (i, row) in rows.iter().enumerate() {
            let Some(id) = row.id else { continue };
            let [x, _, z] = sector_cell(id);
            if let Some(&col) = zoom.index.get(&(x, z)) {
                by_column[col].push(i);
            }
        }
        for members in &mut by_column {
            members.sort_by_key(|&i| std::cmp::Reverse(rows[i].id.map(|id| sector_cell(id)[1])));
        }
        zoom.sectors = rows;
        zoom.by_column = by_column;
        zoom.galaxy = galaxy;
        zoom.loaded = true;
        self.focus_picked();
        self.invalidate();
    }

    pub fn pick_sector(&mut self, name: &str, crafted_box: Option<(f64, f64, f64, f64)>) {
        let Some(zoom) = self.zoom.as_mut() else { return };
        zoom.picked = Some(name.to_string());
        zoom.marked = None;
        zoom.outline = crafted_box.map(|b| (name.to_string(), b));
        self.focus_picked();
        self.invalidate();
    }

    pub fn focused(&self) -> bool {
        self.zoom.as_ref().is_some_and(|z| z.focus.is_some())
    }

    pub fn picked_sector(&self) -> Option<String> {
        self.zoom.as_ref()?.picked.clone()
    }

    fn empty_region() -> Region {
        Region { name: String::new(), systems: 0, known: 0, p: [0.0; KINDS.len()], conf: [0; KINDS.len()], sectors: 0 }
    }

    pub fn show_regions(&mut self, rows: &[RegionExpected]) {
        for row in rows {
            let Some(id) = row.id.filter(|&i| (1..REGIONS as i64).contains(&i)) else { continue };
            let r = self.regions[id as usize].get_or_insert_with(Self::empty_region);
            r.name = row.region.clone();
            r.systems = row.systems;
            r.known = row.known;
            r.p = row.p;
            r.conf = row.conf;
            r.sectors = row.sectors;
        }
        self.invalidate();
    }

    pub fn show_confirmed(&mut self, kinds: &[String], pts: &[[f64; 3]]) {
        self.confirmed = kinds
            .iter()
            .zip(pts)
            .filter_map(|(k, p)| {
                let kind = KINDS.iter().position(|d| d.key == k)?;
                Some((kind, (p[0] + 49985.0) / REGION_CELL_LY, (p[2] + 24105.0) / REGION_CELL_LY))
            })
            .collect();
        self.invalidate();
    }

    pub fn show_ggg(&mut self, labels: &[String], pts: &[[f64; 3]]) {
        let mut points: Vec<(bool, f64, f64)> =
            labels.iter().zip(pts).map(|(l, p)| (l == GGG_PREDICTED, (p[0] + 49985.0) / REGION_CELL_LY, (p[2] + 24105.0) / REGION_CELL_LY)).collect();
        points.sort_by_key(|&(predicted, ..)| !predicted);
        self.ggg_points = points;
        self.invalidate();
    }

    pub fn show_carriers(&mut self, pts: &[[f64; 3]]) {
        self.carriers = pts.iter().map(|p| ((p[0] + 49985.0) / REGION_CELL_LY, (p[2] + 24105.0) / REGION_CELL_LY)).collect();
        self.invalidate();
    }

    fn draw_carriers(&self, dc: HDC, r: RECT, zoom: &Zoom) {
        let h = text_size(dc, self.canvas.small, "Ag").cy.max(1);
        let cell = (h / 2).max(1);
        let span = column_span();
        let mut drawn = HashSet::new();
        for &(cx, cz) in &self.carriers {
            if !zoom.in_focus(((cx / span).floor() as i64, (cz / span).floor() as i64)) {
                continue;
            }
            let (px, py) = self.canvas.to_px(r, cx, cz);
            let (px, py) = (px.round() as i32, py.round() as i32);
            if drawn.insert((px.div_euclid(cell), py.div_euclid(cell))) {
                carrier_icon(dc, px, py, h, JUMP_CARRIER);
            }
        }
    }

    fn draw_search_icon(&self, pixels: &mut [u32], w: i32, h: i32) {
        let span = self.canvas.layout.search;
        let size = (span.bottom - span.top) as f64 * 0.7;
        if size <= 0.0 {
            return;
        }
        let centre = [span.left as f64 + size * 0.48, (span.top + span.bottom) as f64 / 2.0];
        for icon in vector::magnifier(centre, size, MAP_LABEL) {
            icon.paint_at(pixels, w, h, 255, 0);
        }
    }

    fn draw_ggg(&self, dc: HDC, r: RECT) {
        for &(predicted, cx, cz) in &self.ggg_points {
            let (px, py) = self.canvas.to_px(r, cx, cz);
            let (px, py) = (px as i32, py as i32);
            if px < r.left || px >= r.right || py < r.top || py >= r.bottom {
                continue;
            }
            ggg_dot(dc, px, py, predicted);
        }
    }

    fn draw_confirmed(&self, dc: HDC, r: RECT) {
        if self.ggg {
            self.draw_ggg(dc, r);
            return;
        }
        for &(kind, cx, cz) in &self.confirmed {
            if kind != self.kind {
                continue;
            }
            let (px, py) = self.canvas.to_px(r, cx, cz);
            let (px, py) = (px as i32, py as i32);
            if px < r.left || px >= r.right || py < r.top || py >= r.bottom {
                continue;
            }
            let rim = DOT + 1;
            fill(dc, RECT { left: px - rim, right: px + rim + 1, top: py - rim, bottom: py + rim + 1 }, MAP_SPACE);
            fill(dc, RECT { left: px - DOT, right: px + DOT + 1, top: py - DOT, bottom: py + DOT + 1 }, MAP_CONFIRMED);
        }
    }

    fn invalidate(&self) {
        self.canvas.invalidate();
    }

    fn column_of(zoom: &Zoom, u: f64, v: f64) -> Option<usize> {
        let span = column_span();
        zoom.index.get(&((u / span).floor() as i64, (v / span).floor() as i64)).copied()
    }

    fn column_at(&self, px: i32, py: i32) -> Option<usize> {
        let zoom = self.zoom.as_ref()?;
        let (u, v) = self.canvas.grid_at(self.canvas.map_rect(), px, py)?;
        Self::column_of(zoom, u, v)
    }

    fn column_rect(&self, r: RECT, (cx, cz): (i64, i64)) -> RECT {
        let span = column_span();
        let (left, top) = self.canvas.to_px(r, cx as f64 * span, (cz + 1) as f64 * span);
        let (right, bottom) = self.canvas.to_px(r, (cx + 1) as f64 * span, cz as f64 * span);
        RECT { left: left.round() as i32, top: top.round() as i32, right: right.round() as i32, bottom: bottom.round() as i32 }
    }

    fn column_cells(&self) -> Vec<i32> {
        let Some(zoom) = &self.zoom else { return Vec::new() };
        let r = self.canvas.map_rect();
        let (w, h) = self.canvas.size();
        (0..w * h)
            .map(|i| self.canvas.grid_at(r, i % w, i / w).and_then(|(u, v)| Self::column_of(zoom, u, v)).map_or(-1, |c| c as i32))
            .collect()
    }

    fn values(&self) -> (Vec<f64>, f64) {
        if self.ggg {
            let n = self.zoom.as_ref().map_or(self.regions.len(), |z| z.columns.len());
            return (vec![0.0; n], 0.0);
        }
        let v: Vec<f64> = match &self.zoom {
            Some(zoom) => (0..zoom.columns.len()).map(|c| zoom.value(c, self.kind)).collect(),
            None => self.regions.iter().map(|r| r.as_ref().map_or(0.0, |r| r.p[self.kind])).collect(),
        };
        let local = v.iter().copied().fold(0.0, f64::max);
        let max = self.zoom.as_ref().map_or(local, |z| z.galaxy[self.kind].max(local));
        (v, max)
    }

    fn palette(&self, values: &[f64], max: f64) -> Vec<(Rgb, f64)> {
        let is = |at: Option<u8>, i: usize| at.map(usize::from) == Some(i);
        values
            .iter()
            .enumerate()
            .map(|(i, &v)| {
                let (base, opacity) = tone(v, max, MAP_ZERO);
                (tint(base, is(self.hover, i), is(self.selected, i)), opacity)
            })
            .collect()
    }

    fn shade(&self, cache: &Cache, pixels: &mut [u32]) {
        let (values, max) = self.values();
        let Some(zoom) = &self.zoom else {
            let colours = self.palette(&values, max);
            Canvas::shade(cache, pixels, self.selected, |i, space| {
                let id = cache.ids[i];
                let (colour, opacity) = colours.get(id as usize).copied().filter(|_| id != 0)?;
                Some(Canvas::region_colour(space, cache.density[i], colour, opacity))
            });
            return;
        };
        let picked = zoom.lit_column();
        Canvas::shade(cache, pixels, self.selected, |i, space| {
            let col = usize::try_from(*self.columns.get(i)?).ok().filter(|&col| zoom.focus.is_none() || zoom.in_focus(zoom.columns[col]))?;
            let (base, opacity) = tone(values[col], max, MAP_SECTOR_ZERO);
            Some(lerp(space, tint(base, zoom.hover == Some(col), picked == Some(col)), opacity * MAP_SECTOR_ALPHA))
        });
    }

    fn column_names(zoom: &Zoom, col: usize) -> Vec<&str> {
        zoom.by_column[col].iter().map(|&i| zoom.sectors[i].region.as_str()).collect()
    }

    fn paint(&mut self) {
        if self.canvas.refresh_cache() {
            self.columns = self.column_cells();
        }
        self.fit_labels();
        self.canvas.paint(
            |cache, pixels| self.shade(cache, pixels),
            |dc, client| self.overlay_text(dc, client),
            |pixels, w, h| self.draw_search_icon(pixels, w, h),
        );
    }

    fn overlay_text(&self, dc: HDC, client: RECT) {
        let r = self.canvas.map_rect();
        self.draw_confirmed(dc, r);
        match &self.zoom {
            Some(zoom) => self.draw_sectors(dc, r, zoom),
            None => self.draw_region_labels(dc),
        }
        if let Some(region) = self.caption_region() {
            self.canvas.draw_caption(dc, self.caption_line, &[&region.name, &format!("{} sectors", thousands_i(region.sectors))]);
        }
        self.draw_legend(dc, self.canvas.panel(client));
    }

    fn draw_region_labels(&self, dc: HDC) {
        let mut order: Vec<(usize, &Region)> =
            self.regions.iter().enumerate().filter_map(|(id, r)| r.as_ref().filter(|r| !r.name.is_empty()).map(|r| (id, r))).collect();
        order.sort_by(|(_, a), (_, b)| b.p[self.kind].total_cmp(&a.p[self.kind]));
        self.canvas.draw_region_labels(dc, order.iter().map(|(id, r)| (*id, r.name.as_str())));
    }

    fn fit_labels(&mut self) {
        let Some(zoom) = &self.zoom else { return };
        let Some(centre) = zoom.focus else { return };
        let r = self.canvas.map_rect();
        let cell = self.column_rect(r, centre);
        let cell_h = cell.bottom - cell.top;
        let most = zoom.focus_cells().iter().filter_map(|c| zoom.index.get(c)).map(|&i| zoom.by_column[i].len()).max().unwrap_or(1).max(1) as i32;
        let full = unsafe {
            let dc = GetDC(Some(self.canvas.hwnd));
            let full = text_size(dc, self.canvas.small, "Ag").cy.max(1);
            ReleaseDC(Some(self.canvas.hwnd), dc);
            full
        };
        let line = ((cell_h - LABEL_PAD) / most).clamp(full * LABEL_MIN_PERCENT / 100, full * LABEL_MAX_PERCENT / 100).max(1);
        if line != self.label.0 {
            if !self.label.1.is_invalid() {
                unsafe {
                    let _ = DeleteObject(HGDIOBJ(self.label.1.0));
                }
            }
            self.label = (line, label_font(line));
        }
    }

    fn lines(&self, cell: RECT, n: usize) -> Lines {
        let line = self.label.0.max(1);
        let fit = ((cell.bottom - cell.top - LABEL_PAD) / line).max(0) as usize;
        let shown = n.min(fit);
        Lines { first: cell.top + (cell.bottom - cell.top - shown as i32 * line) / 2, line, shown }
    }

    fn labels(zoom: &Zoom, col: usize, shown: usize) -> Vec<(String, bool)> {
        let names = Self::column_names(zoom, col);
        let lit = |n: &str| Some(n) == zoom.picked.as_deref();
        if shown >= names.len() {
            return names.iter().map(|n| (n.to_string(), lit(n))).collect();
        }
        if shown == 0 {
            return Vec::new();
        }
        let (head, tail) = names.split_at(shown - 1);
        let mut out: Vec<(String, bool)> = head.iter().map(|n| (n.to_string(), lit(n))).collect();
        out.push(match tail.iter().find(|n| lit(n)) {
            Some(n) => (n.to_string(), true),
            None => (format!("+{} more", tail.len()), false),
        });
        out
    }

    fn draw_sectors(&self, dc: HDC, r: RECT, zoom: &Zoom) {
        unsafe {
            let _ = IntersectClipRect(dc, r.left, r.top, r.right, r.bottom);
        }
        let grid = if zoom.focus.is_some() { zoom.focus_cells() } else { zoom.columns.clone() };
        for col in grid {
            outline(dc, self.column_rect(r, col), 1, MAP_SECTOR_GRID);
        }
        self.draw_carriers(dc, r, zoom);
        let picked = zoom.lit_column();
        for (c, &col) in zoom.columns.iter().enumerate().filter(|(_, col)| zoom.in_focus(**col)) {
            let cell = self.column_rect(r, col);
            let lines = self.lines(cell, zoom.by_column[c].len());
            for (k, (name, lit)) in Self::labels(zoom, c, lines.shown).iter().enumerate() {
                let top = lines.first + k as i32 * lines.line;
                let at = RECT { left: cell.left + 2, right: cell.right - 2, top, bottom: top + lines.line };
                draw_outlined(dc, self.label.1, at, name, if *lit { MAP_SELECTED } else { MAP_SECTOR_NAME });
            }
        }
        if let Some(c) = picked {
            outline(dc, self.column_rect(r, zoom.columns[c]), PICK_EDGE, MAP_SELECTED);
        }
        if let Some((name, (x0, z0, x1, z1))) = &zoom.outline {
            let (left, top) = self.canvas.to_px(r, *x0, *z1);
            let (right, bottom) = self.canvas.to_px(r, *x1, *z0);
            let frame = RECT { left: left as i32, top: top as i32, right: right as i32, bottom: bottom as i32 };
            outline(dc, frame, PICK_EDGE, MAP_SELECTED);
            let half = text_width(dc, self.canvas.font, name) / 2 + 4;
            let centre = (frame.left + frame.right) / 2;
            let label = RECT { left: centre - half, right: centre + half, top: frame.top - 22, bottom: frame.top - 4 };
            draw_text(dc, self.canvas.font, label, name, MAP_SELECTED, true);
        }
        unsafe {
            let _ = SelectClipRgn(dc, None);
        }
    }

    fn draw_ggg_legend(&self, dc: HDC, r: RECT) {
        let line = LEGEND_LINE + 2;
        let caption = RECT { left: r.left, right: r.right, top: r.bottom - 3 * line, bottom: r.bottom - 2 * line };
        draw_aligned(dc, self.canvas.font, caption, GGG_LEGEND, MAP_LABEL, DT_CENTER | DT_VCENTER);
        for (k, (label, predicted)) in [(GGG_LEGEND_CONFIRMED, false), (GGG_LEGEND_PREDICTED, true)].into_iter().enumerate() {
            let top = r.bottom - (2 - k as i32) * line;
            let row = RECT { left: r.left, right: r.right, top, bottom: top + line };
            ggg_dot(dc, row.left + GGG_DOT + 2, (row.top + row.bottom) / 2, predicted);
            let text = RECT { left: row.left + 2 * GGG_DOT + 8, ..row };
            draw_aligned(dc, self.canvas.font, text, label, MAP_LABEL, DT_LEFT | DT_VCENTER);
        }
    }

    fn draw_legend(&self, dc: HDC, r: RECT) {
        if self.ggg {
            self.draw_ggg_legend(dc, r);
            return;
        }
        let (_, max) = self.values();
        let decimals = if max < 10.0 { 1 } else { 0 };
        let per = if self.zoom.is_some() { "square" } else { "region" };
        let caption = format!("Expected {} per {per}", KINDS[self.kind].name);
        let marks = [0.0, 0.25, 1.0].map(|share| thousands(max * share, decimals));
        self.canvas.draw_legend(dc, r, &caption, marks, true);
    }

    fn mouse_move(&mut self, px: i32, py: i32) {
        self.canvas.track_mouse();
        let hover = self.canvas.region_at(px, py);
        let column = self.column_at(px, py);
        let column_changed = self.zoom.as_ref().is_some_and(|z| z.hover != column);
        if let Some(zoom) = self.zoom.as_mut() {
            zoom.hover = column;
        }
        if hover != self.hover || column_changed {
            self.hover = hover;
            self.invalidate();
        }
    }

    fn mouse_leave(&mut self) {
        self.canvas.mouse_left();
        let column = self.zoom.as_mut().and_then(|z| z.hover.take());
        if self.hover.take().is_some() || column.is_some() {
            self.invalidate();
        }
    }

    fn click(&mut self, px: i32, py: i32) -> Option<MapClick> {
        if self.zoom.is_none() {
            let id = self.canvas.region_at(px, py)?;
            self.selected = Some(id);
            self.invalidate();
            return Some(MapClick::Region(id as i64));
        }
        let col = self.column_at(px, py)?;
        if let Some(zoom) = self.zoom.as_mut().filter(|z| z.focus.is_none()) {
            if !zoom.loaded {
                return None;
            }
            let rows: Vec<RegionExpected> = zoom.by_column[col].iter().map(|&i| zoom.sectors[i].clone()).collect();
            if rows.is_empty() {
                return Some(MapClick::Unnamed);
            }
            zoom.marked = Some(col);
            self.invalidate();
            return Some(MapClick::Square(rows));
        }
        if !self.zoom.as_ref().is_some_and(|z| z.in_focus(z.columns[col])) {
            return None;
        }
        let cell = self.column_rect(self.canvas.map_rect(), self.zoom.as_ref()?.columns[col]);
        let names: Vec<String> = Self::column_names(self.zoom.as_ref()?, col).into_iter().map(String::from).collect();
        let lines = self.lines(cell, names.len());
        let zoom = self.zoom.as_mut()?;
        if !zoom.loaded {
            return None;
        }
        if names.is_empty() {
            return Some(MapClick::Unnamed);
        }
        let k = if lines.shown == 0 { 0 } else { ((py - lines.first).max(0) / lines.line).min(lines.shown as i32 - 1) as usize };
        let next = if lines.shown < names.len() && k + 1 >= lines.shown {
            let tail = &names[lines.shown.saturating_sub(1)..];
            match zoom.picked.as_ref().and_then(|p| tail.iter().position(|n| n == p)) {
                Some(at) => tail[(at + 1) % tail.len()].clone(),
                None => tail[0].clone(),
            }
        } else {
            names[k].clone()
        };
        zoom.picked = Some(next.clone());
        zoom.marked = None;
        zoom.outline = None;
        self.invalidate();
        Some(MapClick::Sector(next))
    }

    fn double_click(&mut self, px: i32, py: i32) -> Option<MapClick> {
        let id = self.canvas.region_at(px, py);
        match (&self.zoom, id) {
            (None, Some(id)) => Some(MapClick::Zoom(id as i64)),
            (Some(zoom), Some(id)) if id != zoom.region && self.column_at(px, py).is_none() => Some(MapClick::Zoom(id as i64)),
            (Some(zoom), _) => {
                let column = self.column_at(px, py).map(|c| zoom.columns[c])?;
                if zoom.focus != Some(column) {
                    self.focus_on(column);
                }
                None
            }
            (None, None) => None,
        }
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => {
            if main_window::with_map(hwnd, |m| m.paint()).is_none() {
                return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
            }
            LRESULT(0)
        }
        WM_ERASEBKGND => LRESULT(1),
        WM_MOUSEMOVE => {
            let (x, y) = point(lparam);
            main_window::with_map(hwnd, |m| m.mouse_move(x, y));
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            main_window::with_map(hwnd, |m| m.mouse_leave());
            LRESULT(0)
        }
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
            let (x, y) = point(lparam);
            let double = msg == WM_LBUTTONDBLCLK;
            let clicked = main_window::with_map(hwnd, |m| if double { m.double_click(x, y) } else { m.click(x, y) });
            if let Some(Some(click)) = clicked {
                main_window::map_clicked(click);
            }
            main_window::confirmed_scope_check();
            LRESULT(0)
        }
        WM_RBUTTONUP => {
            main_window::map_clicked(MapClick::ZoomOut);
            main_window::confirmed_scope_check();
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_region_cell_straddling_a_sector_boundary_touches_both_columns() {
        assert_eq!(column_range(1000), 38..=38);
        assert_eq!(column_range(1011), 38..=39);
        assert_eq!(column_range(1012), 39..=39);
        assert_eq!(column_range(1380), 53..=53);
    }

    #[test]
    fn region_columns_cover_every_cell_of_the_region() {
        let mut regions = vec![0u8; MAP_GRID * MAP_GRID];
        regions[1380 * MAP_GRID + 1000..1380 * MAP_GRID + 1005].fill(7);
        regions[1381 * MAP_GRID + 1010..1381 * MAP_GRID + 1013].fill(7);
        regions[1380 * MAP_GRID + 1040..1380 * MAP_GRID + 1045].fill(8);
        assert_eq!(region_columns(&regions, 7), vec![(38, 53), (39, 53)]);
        assert_eq!(region_columns(&regions, 8), vec![(40, 53)]);
        assert!(region_columns(&regions, 9).is_empty());
    }
}
