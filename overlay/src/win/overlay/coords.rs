use super::*;

impl Overlay {
    pub(super) fn layout_coords(&self, scene: &Scene) -> Layout {
        self.layout_sheets(scene.coord_sheets)
    }
}
