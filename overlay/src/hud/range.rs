use super::*;

pub(super) static HUD: Hud = Hud {
    place: "range",
    at: At::Screen(Across::Left, Down::Top),
    font_drop: -BAR_FONT_RISE,
    ground: Ground::Panel,
    layout: Overlay::layout_range,
    draw: |o, dc, _, scene| o.draw_range(dc, scene),
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum RangeItem {
    Range,
    Carrier,
    Neutron,
    Tour,
    Refuel,
}

impl Overlay {
    fn icon_w(&self) -> i32 {
        self.fonts.row.line_h + self.px(JUMP_PAD)
    }

    pub(super) fn range_items(&self, scene: &Scene) -> Vec<(RangeItem, i32)> {
        let f = self.fonts.row;
        let mut items = Vec::new();
        if let Some((jump, boosted)) = scene.range {
            let w = self.text_w(f, &format!("{RANGE_LABEL} {jump}")) + CLOCK_GAP_CHARS * f.char_w + self.icon_w() + self.text_w(f, boosted);
            items.push((RangeItem::Range, w));
        }
        if !scene.carrier.is_empty() {
            items.push((RangeItem::Carrier, self.icon_w() + self.text_w(f, scene.carrier)));
        }
        if let Some(plot) = scene.neutron_plot {
            items.push((RangeItem::Neutron, self.icon_w() + self.text_w(f, plot)));
        }
        if let Some(line) = scene.tour_line {
            items.push((RangeItem::Tour, self.icon_w() + self.text_w(f, line)));
        }
        if let Some(refuel) = scene.refuel {
            items.push((RangeItem::Refuel, self.icon_w() + self.text_w(f, &refuel.text())));
        }
        items
    }

    pub(super) fn layout_range(&self, scene: &Scene) -> Layout {
        let items = self.range_items(scene);
        let gap = STATUS_GAP_CHARS * self.fonts.row.char_w;
        let width = 2 * self.px(PAD_X) + items.iter().map(|(_, w)| w).sum::<i32>() + gap * (items.len() as i32 - 1).max(0);
        Layout::sized(width, Self::label_h(self.fonts.row))
    }

    pub(super) fn draw_range(&self, dc: HDC, scene: &Scene) {
        let f = &self.fonts;
        let icon = f.row.line_h;
        let mid = Self::label_h(f.row) / 2;
        let gap = STATUS_GAP_CHARS * f.row.char_w;
        let y = 1 + BD;
        let mut x = self.px(PAD_X);
        let after_icon = |x: i32| x + self.icon_w();
        let centre = |x: i32| [(x + icon / 2) as f64, mid as f64];
        for (item, w) in self.range_items(scene) {
            match item {
                RangeItem::Range => {
                    let Some((jump, boosted)) = scene.range else { continue };
                    let jump = format!("{RANGE_LABEL} {jump}");
                    text(dc, f.row, x, y, &jump, CLOCK_TEXT);
                    let at = x + self.text_w(f.row, &jump) + CLOCK_GAP_CHARS * f.row.char_w;
                    self.icons.borrow_mut().extend(vector::neutron(centre(at), icon as f64, NEUTRON_ICON_CORE, Role::Neutron.rgb()));
                    text(dc, f.row, after_icon(at), y, boosted, CLOCK_TEXT);
                }
                RangeItem::Carrier => {
                    let rgb = scene.carrier_role.rgb();
                    carrier_icon(dc, x + icon / 2, mid, icon, rgb);
                    text(dc, f.row, after_icon(x), y, scene.carrier, rgb);
                }
                RangeItem::Neutron => {
                    let rgb = Role::Neutron.rgb();
                    self.icons.borrow_mut().extend(vector::neutron(centre(x), icon as f64, NEUTRON_ICON_CORE, rgb));
                    text(dc, f.row, after_icon(x), y, scene.neutron_plot.unwrap_or(""), rgb);
                }
                RangeItem::Tour => {
                    self.icons.borrow_mut().extend(vector::tour(centre(x), icon as f64, TOUR_RGB));
                    text(dc, f.row, after_icon(x), y, scene.tour_line.unwrap_or(""), TOUR_RGB);
                }
                RangeItem::Refuel => {
                    let Some(refuel) = scene.refuel else { continue };
                    let rgb = if refuel.system().is_some() { REFUEL_RGB } else { DRY_RGB };
                    self.icons.borrow_mut().extend(vector::fuel(centre(x), icon as f64, rgb));
                    text(dc, f.row, after_icon(x), y, &refuel.text(), rgb);
                }
            }
            x += w + gap;
        }
    }
}
