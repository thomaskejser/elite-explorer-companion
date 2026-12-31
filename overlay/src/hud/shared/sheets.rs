use crate::hud::*;

pub(in crate::hud) struct SheetBox {
    pub(in crate::hud) y: i32,
    pub(in crate::hud) cols: Vec<i32>,
    pub(in crate::hud) title_h: i32,
    pub(in crate::hud) head_h: i32,
    pub(in crate::hud) row_h: i32,
}

impl Overlay {
    pub(in crate::hud) fn layout_sheets(&self, list: &[Sheet]) -> Layout {
        let (sheets, width, end) = self.sheet_boxes(list, 0);
        Layout {
            sheets,
            ..Layout::sized(width, (end - self.px(SHEET_GAP)).max(1))
        }
    }

    pub(in crate::hud) fn sheet_boxes(&self, list: &[Sheet], top: i32) -> (Vec<SheetBox>, i32, i32) {
        let f = &self.fonts;
        let pad = self.px(PAD_X / 2);
        let (title_h, head_h, row_h) = (Self::label_h(f.title), Self::label_h(f.head), Self::label_h(f.row));
        let mut y = top;
        let mut width = 1;
        let mut sheets = Vec::with_capacity(list.len());
        for sheet in list {
            let cols: Vec<i32> = sheet
                .heads
                .iter()
                .enumerate()
                .map(|(c, head)| {
                    let data = sheet.rows.iter().map(|(cells, _)| self.text_w(f.row, &cells[c])).max().unwrap_or(0);
                    data.max(self.text_w(f.head, head)) + 2 * pad + 2 * BD
                })
                .collect();
            width = width.max(cols.iter().sum::<i32>()).max(self.label_w(f.title, &sheet.title, 1));
            sheets.push(SheetBox { y, cols, title_h, head_h, row_h });
            y += title_h + head_h + row_h * sheet.rows.len() as i32 + self.px(SHEET_GAP);
        }
        (sheets, width, y)
    }

    pub(in crate::hud) fn draw_sheets(&self, dc: HDC, l: &Layout, list: &[Sheet]) {
        for (b, sheet) in l.sheets.iter().zip(list) {
            self.draw_sheet(dc, b, sheet);
        }
    }

    fn draw_sheet(&self, dc: HDC, b: &SheetBox, sheet: &Sheet) {
        let f = &self.fonts;
        let pad = self.px(PAD_X / 2);
        text(dc, f.title, 1 + BD, b.y + 1 + BD, &sheet.title, Role::Head.rgb());
        let xs: Vec<i32> = std::iter::once(0)
            .chain(b.cols.iter().scan(0, |acc, w| {
                *acc += w;
                Some(*acc)
            }))
            .collect();
        let head_y = b.y + b.title_h;
        let band = RECT { left: 0, top: head_y, right: xs[b.cols.len()], bottom: head_y + b.head_h };
        fill(dc, band, HEADER_BG);
        fill(dc, RECT { top: band.bottom - 1, ..band }, HEADER_LINE);
        let anchor = |c: usize| if sheet.right[c] { Anchor::E } else { Anchor::W };
        for (c, head) in sheet.heads.iter().enumerate() {
            place(dc, f.head, xs[c], xs[c + 1], head_y, head, anchor(c), pad, HEADER_TEXT);
        }
        for (r, (cells, _)) in sheet.rows.iter().enumerate() {
            let y = head_y + b.head_h + r as i32 * b.row_h;
            for (c, cell) in cells.iter().enumerate() {
                let fits = self.clipped(f.row, cell, xs[c + 1] - xs[c] - 2 * pad - 2 * BD);
                place(dc, f.row, xs[c], xs[c + 1], y, &fits, anchor(c), pad, sheet.rgb(r, c));
            }
        }
    }
}
