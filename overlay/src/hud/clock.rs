use super::*;

pub(super) static HUD: Hud = Hud {
    place: "clock",
    at: At::Screen(Across::Right, Down::Top),
    font_drop: -BAR_FONT_RISE,
    ground: Ground::Panel,
    layout: Overlay::layout_clock,
    draw: |o, dc, _, scene| o.draw_clock(dc, scene),
};

impl Overlay {
    pub(super) fn clock_parts<'s>(&self, scene: &'s Scene) -> Vec<(i32, Option<&'s str>)> {
        let f = self.fonts.row;
        let gap = CLOCK_GAP_CHARS * f.char_w;
        let mut x = f.line_h + self.px(JUMP_PAD);
        let mut parts = Vec::new();
        for (i, s) in [scene.pace.0.as_str(), scene.pace.1.as_str(), scene.clock].into_iter().enumerate() {
            parts.push((x, Some(s)));
            x += self.text_w(f, s) + if i < 2 { gap } else { 0 };
        }
        parts.push((x, None));
        parts
    }

    pub(super) fn layout_clock(&self, scene: &Scene) -> Layout {
        Layout::sized(self.clock_parts(scene).last().map_or(0, |(x, _)| *x) + 2 * self.px(PAD_X), Self::label_h(self.fonts.row))
    }

    pub(super) fn draw_clock(&self, dc: HDC, scene: &Scene) {
        let f = &self.fonts;
        let icon = f.row.line_h;
        let parts = self.clock_parts(scene);
        system_icon(dc, POINT { x: self.px(PAD_X) + icon / 2, y: Self::label_h(f.row) / 2 }, icon, CLOCK_TEXT);
        for (x, s) in parts.iter().filter_map(|(x, s)| Some((x, (*s)?))) {
            text(dc, f.row, self.px(PAD_X) + x, 1 + BD, s, CLOCK_TEXT);
        }
    }
}
