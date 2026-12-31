use super::*;

pub(super) static HUD: Hud = Hud {
    place: "terrain",
    at: At::Screen(Across::Left, Down::Middle),
    font_drop: -BAR_FONT_RISE,
    ground: Ground::Panel,
    layout: Overlay::layout_terrain,
    draw: |o, dc, _, scene| o.draw_terrain(dc, scene),
};

impl Overlay {
    fn terrain_lines(line: &SurfaceLine) -> Vec<Vec<HerePart>> {
        line.hints.iter().map(|(genus, terrain)| vec![HerePart::Genus(genus.clone()), HerePart::Tinted(terrain.clone(), Role::Dim.rgb())]).collect()
    }

    pub(super) fn layout_terrain(&self, scene: &Scene) -> Layout {
        self.layout_lines(&scene.surface.map(Self::terrain_lines).unwrap_or_default())
    }

    pub(super) fn draw_terrain(&self, dc: HDC, scene: &Scene) {
        for (i, parts) in scene.surface.map(Self::terrain_lines).unwrap_or_default().iter().enumerate() {
            self.draw_parts(dc, self.px(PAD_X), i as i32 * Self::label_h(self.fonts.row), self.parts_w(parts), parts);
        }
    }
}
