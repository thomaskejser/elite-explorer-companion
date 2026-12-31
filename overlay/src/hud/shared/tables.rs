use windows::Win32::Graphics::Gdi::SetPixelV;

use crate::hud::*;

pub(in crate::hud) struct TableBox {
    pub(in crate::hud) x: i32,
    pub(in crate::hud) y: i32,
    pub(in crate::hud) cols: Vec<i32>,
    pub(in crate::hud) title_h: i32,
    pub(in crate::hud) head_h: i32,
    pub(in crate::hud) row_h: i32,
    pub(in crate::hud) width: i32,
    pub(in crate::hud) height: i32,
}

impl Overlay {
    pub(in crate::hud) fn column_widths(&self, columns: &[Column]) -> Vec<i32> {
        let pad = self.px(PAD_X / 2);
        let f = &self.fonts;
        columns
            .iter()
            .map(|c| {
                let data = c.width as i32 * f.row.char_w + 2 * pad + 2 * BD;
                let head = (c.width as i32 * f.head.char_w + 2 * pad + 2 * BD)
                    .max(self.label_w(f.head, c.heading, pad));
                data.max(head)
            })
            .collect()
    }

    pub(in crate::hud) fn table_box(&self, t: &TargetTable) -> TableBox {
        let f = &self.fonts;
        let cols = self.column_widths(&t.columns);
        let grid_w: i32 = cols.iter().sum();
        let title_h = if t.title.is_some() { Self::label_h(f.title) } else { 0 };
        let title_w = t.title.as_deref().map_or(0, |s| self.label_w(f.title, s, 1));
        let head_h = Self::label_h(f.head);
        let row_h = Self::label_h(f.row) - if self.pane == Pane::Sector { SECTOR_ROW_TRIM } else { 0 };
        TableBox {
            x: 0,
            y: 0,
            cols,
            title_h,
            head_h,
            row_h,
            width: grid_w.max(title_w),
            height: title_h + head_h + row_h * t.shown_rows() as i32,
        }
    }

    pub(in crate::hud) fn draw_table(&self, dc: HDC, b: &TableBox, t: &TargetTable, rules: bool) {
        let f = &self.fonts;
        let pad = self.px(PAD_X / 2);
        if let Some(title) = &t.title {
            text(dc, f.title, b.x + 1 + BD, b.y + 1 + BD, title, Role::Head.rgb());
        }
        let xs: Vec<i32> = std::iter::once(b.x)
            .chain(b.cols.iter().scan(b.x, |acc, w| {
                *acc += w;
                Some(*acc)
            }))
            .collect();
        let head_y = b.y + b.title_h;
        let band = RECT { left: b.x, top: head_y, right: xs[t.columns.len()], bottom: head_y + b.head_h };
        fill(dc, band, HEADER_BG);
        fill(dc, RECT { top: band.bottom - 1, ..band }, HEADER_LINE);
        for (c, col) in t.columns.iter().enumerate() {
            place(dc, f.head, xs[c], xs[c + 1], head_y, col.heading, col.anchor, pad, heading_colour(col));
        }
        let span = t.span();
        for (r, row) in t.draw_rows().into_iter().enumerate() {
            let y = head_y + b.head_h + r as i32 * b.row_h;
            let band = RECT { left: b.x, top: y, right: xs[t.columns.len()], bottom: y + b.row_h };
            if let Some(header) = &row.header {
                text(dc, f.row, b.x + pad + BD, y + 1 + BD, header, Role::Head.rgb());
                fill(dc, RECT { top: band.bottom - 1, ..band }, HEADER_LINE);
                continue;
            }
            if row.selected {
                fill(dc, band, SEL_BG);
            } else if row.plotted {
                fill(dc, band, PLOTTED_BG);
            }
            if row.plotted {
                fill(dc, RECT { right: b.x + self.px(PLOTTED_EDGE), ..band }, Role::Neutron.rgb());
            }
            if rules && r > 0 {
                for x in (b.x..xs[t.columns.len()]).step_by(TABLE_RULE_STEP as usize) {
                    unsafe {
                        let _ = SetPixelV(dc, x, y, colorref(TABLE_RULE));
                    }
                }
            }
            for (c, cell) in row.cells.iter().enumerate() {
                if cell.shown && !cell.text.is_empty() {
                    place(dc, f.row, xs[c], xs[c + 1], y, &cell.text, cell.anchor, pad, cell.fg);
                }
                if let Some(lead) = &cell.lead {
                    place(dc, f.row, xs[c], xs[c + 1], y, lead, Anchor::W, pad, cell.fg);
                }
            }
            if let (Some(w), Some((from, _))) = (&row.wide, span) {
                text(dc, f.row, xs[from] + pad + BD, y + 1 + BD, w, Role::Carrier.rgb());
            }
        }
    }
}
