use super::*;

impl Overlay {
    pub(super) fn layout_carrier(&self, scene: &Scene) -> Layout {
        let table = self.table_box(scene.carrier_table);
        let (width, height) = (table.width, table.height);
        Layout { carrier_table: scene.carrier_table.visible.then_some(table), ..Layout::sized(width, height) }
    }
}
