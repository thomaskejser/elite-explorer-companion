use super::*;

pub(super) static HUD: Hud = Hud {
    place: "carrier",
    at: At::Screen(Across::BesideTables, Down::UnderClock),
    font_drop: TOP_FONT_DROP,
    ground: Ground::Panel,
    layout: Overlay::layout_carrier,
    draw: |o, dc, l, scene| {
        if let Some(b) = &l.carrier_table {
            o.draw_table(dc, b, scene.carrier_table, false);
        }
    },
};

impl Overlay {
    pub(super) fn layout_carrier(&self, scene: &Scene) -> Layout {
        let table = self.table_box(scene.carrier_table);
        let (width, height) = (table.width, table.height);
        Layout { carrier_table: scene.carrier_table.visible.then_some(table), ..Layout::sized(width, height) }
    }
}
