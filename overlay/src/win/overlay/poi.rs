use super::*;

impl Overlay {
    pub(super) fn layout_poi(&self, scene: &Scene) -> Layout {
        let table = self.table_box(scene.poi);
        let (width, height) = (table.width, table.height);
        Layout { poi: scene.poi.visible.then_some(table), ..Layout::sized(width, height) }
    }
}
