use super::*;

pub(super) static HUD: Hud = Hud {
    place: "marks",
    at: At::Spectrum,
    font_drop: TOP_FONT_DROP,
    ground: Ground::Strip,
    layout: Overlay::layout_fss,
    draw: |o, dc, l, _| {
        if let Some(b) = &l.marks {
            o.draw_ranges(dc, b);
        }
    },
};

#[derive(Clone, Copy)]
pub(super) struct MarksBox {
    pub(super) x: i32,
    pub(super) y: i32,
    pub(super) length: f64,
    pub(super) pad: i32,
}

pub(super) fn scale(game_h: i32, width_permille: u32, font_pt: i32) -> f64 {
    bands::length(game_h, width_permille) * FSS_RANGE_LABEL * 72.0 / 96.0 / font_pt as f64
}

impl Overlay {
    pub(super) fn layout_fss(&self, _: &Scene) -> Layout {
        let (at, size) = screen::game_area().unwrap_or(((0, 0), screen::screen_size()));
        self.layout_ranges(bands::bar(at, size, prefs::get().fss_width))
    }

    fn layout_ranges(&self, bar: bands::Bar) -> Layout {
        let pad = (FSS_RANGE_END * bar.length + self.px(FSS_RANGE_END_W) as f64 / 2.0).round() as i32;
        let height = self.fonts.row.line_h + self.range_h() + self.px(FSS_RANGE_PAD);
        let bottom = bar.line - FSS_RANGE_ABOVE * bar.length;
        Layout {
            marks: Some(MarksBox { x: bar.left.round() as i32 - pad, y: bottom.round() as i32 - height, length: bar.length, pad }),
            ..Layout::sized(bar.length.round() as i32 + 2 * pad, height)
        }
    }

    fn range_h(&self) -> i32 {
        self.px(FSS_RANGE_H)
    }

    pub(super) fn draw_ranges(&self, dc: HDC, b: &MarksBox) {
        let face = self.fonts.row;
        let (width, height) = (b.length.round() as i32 + 2 * b.pad, face.line_h + self.range_h() + self.px(FSS_RANGE_PAD));
        let end = self.px(FSS_RANGE_END_W);
        for left in [0, width - end] {
            fill(dc, RECT { left, top: 0, right: left + end, bottom: height }, FSS_SPECTRUM);
        }
        let at = |share: f64| b.pad + (share * b.length).round() as i32;
        for r in &bands::RANGES {
            let (left, right) = (at(r.lo), at(r.hi));
            text(dc, face, (left + right - self.text_w(face, r.label)) / 2, 0, r.label, CLOCK_TEXT);
            fill(dc, RECT { left: left + 1, top: face.line_h, right: right - 1, bottom: face.line_h + self.range_h() }, family_rgb(r.family));
        }
    }
}
