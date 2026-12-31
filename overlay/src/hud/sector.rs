use super::*;

pub(super) static HUD: Hud = Hud {
    place: "left",
    at: At::Screen(Across::Left, Down::Bottom),
    font_drop: SECTOR_FONT_DROP,
    ground: Ground::Panel,
    layout: Overlay::layout_sector,
    draw: |o, dc, l, scene| {
        if let Some(b) = &l.sector {
            o.draw_table(dc, b, scene.sector, true);
        }
    },
};

impl Overlay {
    pub(super) fn layout_sector(&self, scene: &Scene) -> Layout {
        let sector = self.table_box(scene.sector);
        let (width, height) = (sector.width, sector.height + self.px(FOOTER_GAP));
        Layout {
            sector: Some(sector),
            ..Layout::sized(width, height)
        }
    }
}
