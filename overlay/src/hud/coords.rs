use super::*;

pub(super) static HUD: Hud = Hud {
    place: "coords",
    at: At::Screen(Across::Centre, Down::Bottom),
    font_drop: TOP_FONT_DROP,
    ground: Ground::Panel,
    layout: Overlay::layout_coords,
    draw: |o, dc, l, scene| o.draw_sheets(dc, l, scene.coord_sheets),
};

impl Overlay {
    pub(super) fn layout_coords(&self, scene: &Scene) -> Layout {
        self.layout_sheets(scene.coord_sheets)
    }
}
