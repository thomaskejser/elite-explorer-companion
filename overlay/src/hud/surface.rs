use super::*;

pub(super) static HUD: Hud = Hud {
    place: "surface",
    at: At::Screen(Across::Centre, Down::Top),
    font_drop: -BAR_FONT_RISE,
    ground: Ground::Panel,
    layout: Overlay::layout_surface,
    draw: |o, dc, _, scene| o.draw_surface(dc, scene),
};

impl Overlay {
    pub(super) fn surface_lines(scene: &Scene) -> Vec<Vec<HerePart>> {
        let Some(line) = scene.surface else { return Vec::new() };
        let title: Vec<HerePart> = line.system.iter().map(|s| HerePart::Tinted(s.clone(), JUMP_CYAN)).chain([HerePart::Tinted(line.body.clone(), CLOCK_TEXT)]).collect();
        let mut items = Vec::new();
        for item in &line.items {
            items.push(match &item.icon {
                RowIcon::Genus(g) if item.rare => HerePart::RareGenus(g.clone()),
                RowIcon::Genus(g) => HerePart::Genus(g.clone()),
                RowIcon::Dna => HerePart::Dna,
                RowIcon::Volcano => HerePart::Volcano,
            });
            items.extend(item.way.map(HerePart::Way));
            items.extend(item.cells.iter().map(|(t, rgb)| HerePart::Tinted(t.clone(), *rgb)));
        }
        [title, items].into_iter().filter(|l| !l.is_empty()).collect()
    }

    pub(super) fn layout_surface(&self, scene: &Scene) -> Layout {
        self.layout_lines(&Self::surface_lines(scene))
    }

    pub(super) fn draw_surface(&self, dc: HDC, scene: &Scene) {
        self.draw_lines(dc, &Self::surface_lines(scene));
    }
}
