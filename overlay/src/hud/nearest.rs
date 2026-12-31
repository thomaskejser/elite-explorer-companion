use super::*;

pub(super) static HUD: Hud = Hud {
    place: "targets",
    at: At::Screen(Across::Right, Down::UnderClock),
    font_drop: TOP_FONT_DROP,
    ground: Ground::Panel,
    layout: Overlay::layout_nearest,
    draw: |o, dc, l, scene| {
        if let Some(b) = &l.nearest {
            o.draw_table(dc, b, scene.nearest, false);
        }
    },
};

impl Overlay {
    pub(super) fn layout_nearest(&self, scene: &Scene) -> Layout {
        let table = self.table_box(scene.nearest);
        let (width, height) = (table.width, table.height);
        Layout { nearest: scene.nearest.visible.then_some(table), ..Layout::sized(width, height) }
    }
}
