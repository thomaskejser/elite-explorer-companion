use super::*;

pub(super) static HUD: Hud = Hud {
    place: "unsold",
    at: At::Screen(Across::Left, Down::Middle),
    font_drop: TOP_FONT_DROP,
    ground: Ground::Panel,
    layout: Overlay::layout_unsold,
    draw: |o, dc, _, scene| o.draw_unsold(dc, scene),
};

const TITLE: &str = "Unsold";

struct Line {
    icon: HerePart,
    count: String,
    value: String,
}

fn icon(kind: &Kind) -> HerePart {
    match kind {
        Kind::Genus(genus) => HerePart::Genus(genus.clone()),
        Kind::Geology => HerePart::Volcano,
        Kind::Planet(family) => HerePart::Family(*family, Look::default()),
        Kind::Star(class) => HerePart::Star(jump::star_shape(Some(class), ""), jump::target_rgb(Some(class), ""), false),
    }
}

fn lines(scene: &Scene) -> Vec<Line> {
    let lots = scene.unsold.map_or(&[][..], |u| &u.lots);
    lots.iter().map(|l| Line { icon: icon(&l.kind), count: l.count.to_string(), value: exobio::credits(Some(l.value)) }).collect()
}

impl Overlay {
    fn unsold_columns(&self, lines: &[Line], total: &str) -> [i32; 3] {
        let f = self.fonts.row;
        let gap = CLOCK_GAP_CHARS * f.char_w;
        let widest = |w: &dyn Fn(&Line) -> i32| lines.iter().map(w).max().unwrap_or(0);
        let icons = widest(&|l| self.here_part_w(&l.icon));
        let count = icons + gap + widest(&|l| self.text_w(f, &l.count));
        let value = count + gap + widest(&|l| self.text_w(f, &l.value));
        [icons, count, value.max(self.text_w(f, TITLE) + gap + self.text_w(f, total))]
    }

    fn unsold_total(scene: &Scene) -> String {
        exobio::credits(scene.unsold.map(|u| u.total() as f64))
    }

    pub(super) fn layout_unsold(&self, scene: &Scene) -> Layout {
        let lines = lines(scene);
        let [_, _, width] = self.unsold_columns(&lines, &Self::unsold_total(scene));
        Layout::sized(width + 2 * self.px(PAD_X), (lines.len() as i32 + 1) * Self::label_h(self.fonts.row))
    }

    pub(super) fn draw_unsold(&self, dc: HDC, scene: &Scene) {
        let f = self.fonts.row;
        let (lines, total) = (lines(scene), Self::unsold_total(scene));
        let [icons, count, value] = self.unsold_columns(&lines, &total);
        let (left, row_h) = (self.px(PAD_X), Self::label_h(f));
        let right = |t: &str, edge: i32, y: i32, rgb: Rgb| text(dc, f, left + edge - self.text_w(f, t), y + 1 + BD, t, rgb);
        text(dc, f, left, 1 + BD, TITLE, JUMP_CYAN);
        right(&total, value, 0, JUMP_CYAN);
        for (i, line) in lines.iter().enumerate() {
            let y = (i as i32 + 1) * row_h;
            let w = self.here_part_w(&line.icon);
            self.draw_parts(dc, left + (icons - w) / 2, y, w, std::slice::from_ref(&line.icon));
            right(&line.count, count, y, CLOCK_TEXT);
            right(&line.value, value, y, CLOCK_TEXT);
        }
    }
}
