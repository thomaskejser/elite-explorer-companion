use super::*;

impl Overlay {
    pub(super) fn layout_plan(&self, scene: &Scene) -> Layout {
        let gap = TOP_TABLE_GAP * self.fonts.row.char_w;
        let tour = scene.tour.visible.then(|| self.table_box(scene.tour));
        let below = tour.as_ref().map_or(0, |b| b.height + gap);
        let plan_nearest = scene.plan_nearest.visible.then(|| TableBox { y: below, ..self.table_box(scene.plan_nearest) });
        let below = plan_nearest.as_ref().map_or(below, |b| b.y + b.height + gap);
        let poi = scene.poi.visible.then(|| TableBox { y: below, ..self.table_box(scene.poi) });
        let below = poi.as_ref().map_or(below, |b| b.y + b.height + gap);
        let carrier_table = scene.carrier_table.visible.then(|| TableBox { y: below, ..self.table_box(scene.carrier_table) });
        let tables_h = tour.iter().chain(&plan_nearest).chain(&poi).chain(&carrier_table).map(|b| b.y + b.height).max().unwrap_or(0);
        let sheets_y = if tables_h > 0 && !scene.plan_sheets.is_empty() { tables_h + gap } else { tables_h };
        let (mut sheets, sheets_w, sheets_end) = self.sheet_boxes(scene.plan_sheets, sheets_y);
        let tables_w = tour.iter().chain(&plan_nearest).chain(&poi).chain(&carrier_table).map(|b| b.width).max();
        if let Some(w) = tables_w {
            for (b, sheet) in sheets.iter_mut().zip(scene.plan_sheets) {
                let flex = sheet.right.iter().position(|r| !r).unwrap_or(0);
                let others: i32 = b.cols.iter().enumerate().filter(|(i, _)| *i != flex).map(|(_, c)| c).sum();
                b.cols[flex] = (w - others).max(MIN_FLEX_CHARS * self.fonts.row.char_w);
            }
        }
        let grids = sheets.iter().map(|b| b.cols.iter().sum::<i32>()).max().unwrap_or(0);
        let width = tables_w.map_or(sheets_w, |w| w.max(grids));
        let height = if sheets.is_empty() { tables_h } else { sheets_end - self.px(SHEET_GAP) };
        Layout {
            tour,
            plan_nearest,
            poi,
            carrier_table,
            sheets,
            ..Layout::sized(width, height.max(1))
        }
    }
}
