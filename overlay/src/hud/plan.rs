use super::*;

pub(super) static HUD: Hud = Hud {
    place: "targets",
    at: At::Screen(Across::Right, Down::UnderClock),
    font_drop: TOP_FONT_DROP,
    ground: Ground::Panel,
    layout: Overlay::layout_plan,
    draw: |o, dc, l, scene| {
        if let Some(b) = &l.tour {
            o.draw_table(dc, b, scene.tour, false);
        }
        if let Some(b) = &l.plan_nearest {
            o.draw_table(dc, b, scene.plan_nearest, false);
        }
        o.draw_sheets(dc, l, scene.plan_sheets);
    },
};

impl Overlay {
    pub(super) fn layout_plan(&self, scene: &Scene) -> Layout {
        let gap = TOP_TABLE_GAP * self.fonts.row.char_w;
        let plan_nearest = scene.plan_nearest.visible.then(|| self.table_box(scene.plan_nearest));
        let below = plan_nearest.as_ref().map_or(0, |b| b.height + gap);
        let tour = scene.tour.visible.then(|| TableBox { y: below, ..self.table_box(scene.tour) });
        let tables_h = tour.iter().chain(&plan_nearest).map(|b| b.y + b.height).max().unwrap_or(0);
        let sheets_y = if tables_h > 0 && !scene.plan_sheets.is_empty() { tables_h + gap } else { tables_h };
        let (mut sheets, sheets_w, sheets_end) = self.sheet_boxes(scene.plan_sheets, sheets_y);
        let tables_w = tour.iter().chain(&plan_nearest).map(|b| b.width).max();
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
            sheets,
            ..Layout::sized(width, height.max(1))
        }
    }
}
