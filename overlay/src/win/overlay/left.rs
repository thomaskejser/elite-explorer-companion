use super::*;

impl Overlay {
    pub(super) fn layout_left(&self, scene: &Scene) -> Layout {
        let sector = self.table_box(scene.sector);
        let (width, height) = (sector.width, sector.height + self.px(FOOTER_GAP));
        Layout {
            sector: Some(sector),
            ..Layout::sized(width, height)
        }
    }
}
