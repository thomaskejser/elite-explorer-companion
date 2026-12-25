use super::*;

impl Overlay {
    pub(super) fn layout_nearest(&self, scene: &Scene) -> Layout {
        let table = self.table_box(scene.nearest);
        let (width, height) = (table.width, table.height);
        Layout { nearest: scene.nearest.visible.then_some(table), ..Layout::sized(width, height) }
    }
}
