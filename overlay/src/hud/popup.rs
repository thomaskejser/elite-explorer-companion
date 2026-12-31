use super::*;

pub(super) static HUD: Hud = Hud {
    place: "popup",
    at: At::LowerHalf,
    font_drop: 0,
    ground: Ground::Clear,
    layout: Overlay::layout_popup,
    draw: |o, dc, l, scene| {
        if let (Some(b), Some(p)) = (&l.popup, scene.popup) {
            o.draw_popup(dc, l.width, l.height, b, p);
        }
    },
};

pub(super) struct PopupBox {
    pub(super) name_w: i32,
    pub(super) title_h: i32,
    pub(super) row_h: i32,
}

impl Overlay {
    pub(super) fn layout_popup(&self, scene: &Scene) -> Layout {
        let f = &self.fonts;
        let (title_h, row_h) = (Self::label_h(f.title), Self::label_h(f.row));
        let (name_w, star_w) = scene.popup.map_or((0, 0), |p| {
            p.rows.iter().fold((0, 0), |(n, s), (name, star, _)| {
                (n.max(self.text_w(f.row, name)), s.max(self.text_w(f.row, star)))
            })
        });
        let title_w = scene.popup.map_or(0, |p| self.text_w(f.title, &p.title) + self.popup_icon_w(p));
        let rows = scene.popup.map_or(0, |p| p.rows.len() as i32);
        let width = (name_w + POPUP_GAP * f.row.char_w + star_w).max(title_w) + 2 * self.px(POPUP_PAD);
        let height = title_h + rows * row_h + self.px(POPUP_PAD);
        Layout {
            popup: Some(PopupBox { name_w, title_h, row_h }),
            ..Layout::sized(width, height)
        }
    }

    pub(super) fn popup_icon_w(&self, p: &RoutePopup) -> i32 {
        p.neutron.map_or(0, |_| self.fonts.title.line_h + self.px(JUMP_PAD))
    }

    pub(super) fn draw_popup(&self, dc: HDC, w: i32, h: i32, b: &PopupBox, p: &RoutePopup) {
        let f = &self.fonts;
        fill(dc, RECT { left: 0, top: 0, right: w, bottom: h }, HEADER_BG);
        fill(dc, RECT { left: 0, top: b.title_h - 1, right: w, bottom: b.title_h }, HEADER_LINE);
        let icon_w = self.popup_icon_w(p);
        let title_x = (w - self.text_w(f.title, &p.title) + icon_w) / 2;
        if p.neutron == Some(true) {
            let centre = [(title_x - icon_w / 2) as f64, (b.title_h / 2) as f64];
            self.icons.borrow_mut().extend(vector::neutron(centre, f.title.line_h as f64, NEUTRON_ICON_CORE, Role::Neutron.rgb()));
        }
        text(dc, f.title, title_x, 1 + BD, &p.title, HEADER_TEXT);
        let star_x = self.px(POPUP_PAD) + b.name_w + POPUP_GAP * f.row.char_w;
        for (r, (name, star, rgb)) in p.rows.iter().enumerate() {
            let y = b.title_h + r as i32 * b.row_h + 1 + BD;
            text(dc, f.row, self.px(POPUP_PAD), y, name, Role::Fg.rgb());
            text(dc, f.row, star_x, y, star, *rgb);
        }
    }
}
