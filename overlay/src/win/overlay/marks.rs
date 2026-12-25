use super::*;

#[derive(Clone, Copy)]
pub(super) struct MarksBox {
    pub(super) x: i32,
    pub(super) y: i32,
    pub(super) length: f64,
    pub(super) pad: i32,
    pub(super) row: i32,
}

impl Overlay {
    pub(super) fn layout_marks(&self, scene: &Scene) -> Layout {
        let Some((bar, _, _)) = scene.marks else { return Layout::sized(1, 1) };
        let length = bar.length as f64;
        let at = |share: f64| (share * length).round() as i32;
        let (pad, half) = (at(FSS_MARK_SIDE), at(FSS_MARK_HALF));
        let row = bar.top - at(FSS_MARK_ABOVE);
        Layout {
            marks: Some(MarksBox { x: bar.left - pad, y: row - half, length, pad, row: half }),
            ..Layout::sized(bar.length + 2 * pad, 2 * half)
        }
    }

    pub(super) fn draw_tips(&self, dc: HDC, b: &MarksBox, tips: &[Tip]) {
        let at = |share: f64| (share * b.length).round() as i32;
        let (r, y) = (at(FSS_TIP_R).max(1), 2 * b.row - at(FSS_TIP_INSET));
        for t in tips {
            dot(dc, POINT { x: b.pad + (t.at * b.length).round() as i32, y }, r, if t.up { FSS_TIP_UP } else { FSS_TIP_DOWN });
        }
    }

    pub(super) fn draw_marks(&self, dc: HDC, b: &MarksBox, marks: &[Mark]) {
        let f = &self.fonts;
        let at = |share: f64| (share * b.length).round() as i32;
        let spread = 2 * at(FSS_ICON_RING_R);
        for (i, m) in marks.iter().enumerate() {
            let same: Vec<usize> = (0..marks.len()).filter(|&j| (marks[j].at - m.at).abs() < 1e-9).collect();
            let place = same.iter().position(|&j| j == i).unwrap_or(0) as i32;
            let x = b.pad + (m.at * b.length).round() as i32 + spread * (2 * place - (same.len() as i32 - 1)) / 2;
            match &m.class {
                Some(class) => {
                    let c = [x as f64 + 0.5, b.row as f64 + 0.5];
                    let family = bands::family(class);
                    let mut icons = self.icons.borrow_mut();
                    icons.extend(vector::body(c, b.length * FSS_ICON_RING_R, family_rgb(family), family == Family::Signal, m.atmosphere));
                }
                None => {
                    let warn = Role::Warn.rgb();
                    let side = at(FSS_WARN_SIDE);
                    let apex = POINT { x, y: b.row - side / 2 };
                    let (left, right) = (POINT { x: x - side / 2, y: b.row + side / 2 }, POINT { x: x + side / 2, y: b.row + side / 2 });
                    line(dc, apex, left, FSS_WARN_PEN, warn);
                    line(dc, left, right, FSS_WARN_PEN, warn);
                    line(dc, right, apex, FSS_WARN_PEN, warn);
                    text(dc, f.row, x - self.text_w(f.row, "!") / 2, b.row - f.row.line_h / 2 + side / 6, "!", warn);
                }
            }
        }
    }
}
