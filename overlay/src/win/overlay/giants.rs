use super::*;

impl Overlay {
    pub(super) fn layout_giants(scene: &Scene) -> Layout {
        scene.giants.map_or(Layout::sized(1, 1), |g| Layout::sized(g.size.0, g.size.1))
    }

    pub(super) fn draw_giants(&self, dc: HDC, scene: &Scene) {
        let Some(g) = scene.giants else { return };
        for g in &g.rings {
            let r = (g.disc as f64 * GIANT_RING_SCALE).round() as i32 + self.px(GIANT_RING_PAD);
            let colour = if g.dim { GIANT_RING_DIM } else { GIANT_RING };
            ring(dc, POINT { x: g.x, y: g.y }, r, self.px(GIANT_RING_PEN), colour);
        }
        for &(x, y, radius) in &g.holes {
            let r = (radius * BLACK_HOLE_RING_SCALE).round() as i32 + self.px(GIANT_RING_PAD);
            ring(dc, POINT { x, y }, r, self.px(GIANT_RING_PEN), BLACK_HOLE_RING);
        }
    }
}
