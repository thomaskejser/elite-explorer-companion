use super::*;

pub(super) static HUD: Hud = Hud {
    place: "planet",
    at: At::Screen(Across::Centre, Down::Top),
    font_drop: -BAR_FONT_RISE,
    ground: Ground::Panel,
    layout: |o, scene| o.layout_lines(&planet_lines(scene)),
    draw: |o, dc, _, scene| o.draw_lines(dc, &planet_lines(scene)),
};

fn planet_lines(scene: &Scene) -> Vec<Vec<HerePart>> {
    let Some(p) = scene.planet else { return Vec::new() };
    let mut parts = vec![HerePart::Family(p.family, p.look), HerePart::Text(p.class.clone())];
    if let Some(air) = &p.air {
        parts.extend([HerePart::Air(p.look.air), HerePart::Text(air.clone())]);
    }
    vec![parts]
}
