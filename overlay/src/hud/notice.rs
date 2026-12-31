use super::*;

pub(super) static HUD: Hud = Hud {
    place: "notice",
    at: At::Screen(Across::Centre, Down::Top),
    font_drop: -NOTICE_FONT_RISE,
    ground: Ground::Panel,
    layout: Overlay::layout_notice,
    draw: Overlay::draw_notice,
};

impl Overlay {
    pub fn place_below_all(&mut self, panes: &[&Overlay]) {
        let lowest = panes.iter().filter_map(|p| p.bottom_at_top_centre()).max().unwrap_or(0);
        self.move_to((screen::screen_size().0 / 2, lowest + self.px(NOTICE_DROP)));
    }

    fn layout_notice(&self, scene: &Scene) -> Layout {
        let Some((words, glow)) = scene.notice else { return Layout::sized(1, 1) };
        let width = self.text_w(self.fonts.row, words) + 2 * self.px(NOTICE_PAD_X);
        let height = Self::label_h(self.fonts.row) + 2 * (self.px(NOTICE_PAD_Y) + self.px(NOTICE_REACH));
        Layout { alpha: glow, ..Layout::sized(width, height) }
    }

    fn draw_notice(&self, dc: HDC, l: &Layout, scene: &Scene) {
        let Some((words, _)) = scene.notice else { return };
        let reach = self.px(NOTICE_REACH);
        text(dc, self.fonts.row, self.px(NOTICE_PAD_X), reach + self.px(NOTICE_PAD_Y) + 1 + BD, words, NOTICE_RGB);
        for y in [reach, l.height - 1 - reach] {
            self.beams.borrow_mut().push(Beam { left: 0, right: l.width, y, core: self.px(ROUTE_BEAM_CORE), reach, rgb: NOTICE_GLOW, core_rgb: NOTICE_RGB });
        }
    }
}
