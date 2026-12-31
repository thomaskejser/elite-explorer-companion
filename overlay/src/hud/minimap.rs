use std::collections::HashSet;

use windows::Win32::Graphics::Gdi::{IntersectClipRect, SelectClipRgn};

use super::*;

pub(super) static HUD: Hud = Hud {
    place: "map",
    at: At::Frame,
    font_drop: TOP_FONT_DROP,
    ground: Ground::Clear,
    layout: Overlay::layout_map,
    draw: |o, dc, l, scene| {
        if let Some(b) = l.minimap {
            o.draw_minimap(dc, b, scene);
        }
    },
};

#[derive(Clone, Copy, PartialEq)]
pub(super) struct MiniBox {
    pub(super) side: i32,
    pub(super) gx: i32,
    pub(super) gy: i32,
    pub(super) w: i32,
    pub(super) h: i32,
    pub(super) edge: i32,
}

pub(super) fn leg_colour(leg: &jump::Leg) -> Rgb {
    if leg.next { JUMP_CYAN } else { hop_colour(leg) }
}

pub(super) fn minimap_holds(b: MiniBox, p: POINT) -> bool {
    (0..b.w).contains(&p.x) && (0..b.h).contains(&p.y)
}

pub fn pulse_radius(ms: u64) -> i32 {
    let (lo, hi) = MINIMAP_SHIP_R;
    let phase = (ms % MINIMAP_SHIP_PULSE_MS) as f64 / MINIMAP_SHIP_PULSE_MS as f64;
    let swell = (1.0 - (phase * std::f64::consts::TAU).cos()) / 2.0;
    (lo as f64 + (hi - lo) as f64 * swell).round() as i32
}

impl Overlay {
    pub(super) fn layout_map(&self, scene: &Scene) -> Layout {
        let f = &self.fonts;
        let pad = self.px(PAD_X / 2);
        let cubes = || scene.sectors.iter().filter(|r| r.cube.is_some());
        let minimap = cubes().next().is_some().then(|| {
            let name_w = cubes().map(|r| self.text_w(f.row, r.system.as_deref().unwrap_or_default())).max().unwrap_or(0);
            let side = (name_w + 2 * pad + 2 * BD).max(3 * f.row.line_h + 2 * pad);
            let edge = side / MINIMAP_MARGIN_DIV;
            let fit = 3 * side + 1 + 2 * edge;
            let (w, h) = self.frame.map_or((fit, fit), |(.., w, h)| (w, h));
            MiniBox { side, gx: (w - 3 * side) / 2, gy: (h - 3 * side) / 2, w, h, edge }
        });
        let (width, height) = minimap.map_or((1, 1), |b| (b.w, b.h));
        Layout {
            minimap,
            ..Layout::sized(width, height)
        }
    }

    pub(super) fn draw_minimap(&self, dc: HDC, b: MiniBox, scene: &Scene) {
        let f = &self.fonts;
        let (side, line_h) = (b.side, f.row.line_h);
        for r in scene.sectors {
            let Some([dx, 0, dz]) = r.cube else { continue };
            let left = b.gx + (dx as i32 + 1) * side;
            let top = b.gy + (1 - dz as i32) * side;
            let corners = [
                POINT { x: left, y: top },
                POINT { x: left + side, y: top },
                POINT { x: left + side, y: top + side },
                POINT { x: left, y: top + side },
            ];
            for k in 0..4 {
                segment(dc, corners[k], corners[(k + 1) % 4], CUBE_LAYER);
            }
        }
        if let Some(d) = scene.density {
            self.draw_minimap_confirmed(dc, b, d.origin, scene.dots);
            unsafe {
                let _ = IntersectClipRect(dc, 0, 0, b.w, b.h);
            }
            self.draw_minimap_carriers(dc, b, d.origin, scene.carriers, JUMP_CARRIER);
            self.draw_minimap_stations(dc, b, d.origin, scene.stations);
            self.draw_minimap_carriers(dc, b, d.origin, scene.nearest_carriers, NEAREST_CARRIER);
            self.draw_minimap_carrier(dc, b, d.origin, scene.carrier_path);
            self.draw_minimap_route(dc, b, d.origin, &scene.route);
            unsafe {
                let _ = SelectClipRgn(dc, None);
            }
        }
        for r in scene.sectors {
            let Some([dx, dy, dz]) = r.cube else { continue };
            let left = b.gx + (dx as i32 + 1) * side;
            let top = b.gy + (1 - dz as i32) * side;
            let name = r.system.as_deref().unwrap_or_default();
            let colour = if scene.lit == Some([dx, dy, dz]) {
                MINIMAP_NAME_LIT
            } else if dy != 0 || r.grp() == ROW_SECTOR_UNNAMED {
                MINIMAP_NAME_OFF
            } else if dx == 0 && dz == 0 {
                MINIMAP_NAME_HERE
            } else {
                MINIMAP_NAME
            };
            let x = left + (side - self.text_w(f.row, name)) / 2;
            let y = top + (side - 3 * line_h) / 2 + (1 - dy as i32) * line_h;
            text(dc, f.row, x, y, name, colour);
        }
        if let Some(d) = scene.density {
            let at = |p: [f64; 3]| Some(Self::minimap_point(b, d.origin, [p[0], p[2]])).filter(|&q| minimap_holds(b, q));
            unsafe {
                let _ = IntersectClipRect(dc, 0, 0, b.w, b.h);
            }
            if let Some(p) = scene.carrier_at.and_then(at) {
                carrier_icon(dc, p.x, p.y, line_h, scene.carrier_role.rgb());
            }
            if let Some(p) = scene.ship.and_then(at) {
                dot(dc, p, self.px(scene.ship_r), MINIMAP_SHIP);
            }
            unsafe {
                let _ = SelectClipRgn(dc, None);
            }
        }
    }

    pub(super) fn minimap_point(b: MiniBox, origin: [f64; 2], p: [f64; 2]) -> POINT {
        let grid = 3 * b.side;
        POINT {
            x: b.gx + ((p[0] - origin[0]) / MINIMAP_BLOCK_LY * grid as f64).round() as i32,
            y: b.gy + grid - ((p[1] - origin[1]) / MINIMAP_BLOCK_LY * grid as f64).round() as i32,
        }
    }

    pub(super) fn draw_minimap_confirmed(&self, dc: HDC, b: MiniBox, origin: [f64; 2], dots: &[(String, [f64; 3])]) {
        let prefs = prefs::get();
        for (kind, p) in dots.iter().filter(|(kind, _)| prefs.draws_on_map(kind)) {
            let POINT { x, y } = Self::minimap_point(b, origin, [p[0], p[2]]);
            if x < 0 || y < 0 || x + self.px(MINIMAP_DOT) > b.w || y + self.px(MINIMAP_DOT) > b.h {
                continue;
            }
            let c = kind_colour(kind).unwrap_or(Role::Head.rgb());
            fill(dc, RECT { left: x, top: y, right: x + self.px(MINIMAP_DOT), bottom: y + self.px(MINIMAP_DOT) }, c);
        }
    }

    pub(super) fn draw_minimap_stations(&self, dc: HDC, b: MiniBox, origin: [f64; 2], stations: &[([f64; 3], bool)]) {
        let size = station_size(self.fonts.row.line_h);
        let points = stations.iter().map(|&(p, large)| (Self::minimap_point(b, origin, [p[0], p[2]]), large));
        draw_stations(dc, &spread(points.filter(|&(p, _)| minimap_holds(b, p)), size), size);
    }

    pub(super) fn draw_minimap_carriers(&self, dc: HDC, b: MiniBox, origin: [f64; 2], carriers: &[[f64; 3]], colour: Rgb) {
        let h = self.fonts.row.line_h;
        let cell = (h / 2).max(1);
        let mut drawn = HashSet::new();
        for p in carriers {
            let at = Self::minimap_point(b, origin, [p[0], p[2]]);
            if minimap_holds(b, at) && drawn.insert((at.x.div_euclid(cell), at.y.div_euclid(cell))) {
                carrier_icon(dc, at.x, at.y, h, colour);
            }
        }
    }

    pub(super) fn draw_minimap_carrier(&self, dc: HDC, b: MiniBox, origin: [f64; 2], path: &[[f64; 3]]) {
        let at = |p: &[f64; 3]| Self::minimap_point(b, origin, [p[0], p[2]]);
        for ends in path.windows(2) {
            line(dc, at(&ends[0]), at(&ends[1]), self.px(MINIMAP_CARRIER_W), MINIMAP_CARRIER_ROUTE);
        }
        for stop in path {
            dot(dc, at(stop), self.px(MINIMAP_CARRIER_STOP_R), MINIMAP_CARRIER_ROUTE);
        }
    }

    pub(super) fn draw_minimap_route(&self, dc: HDC, b: MiniBox, origin: [f64; 2], route: &MapRoute) {
        let at = |p: &[f64; 2]| Self::minimap_point(b, origin, *p);
        for (leg, ends) in route.legs.iter().zip(route.stops.windows(2)) {
            line(dc, at(&ends[0]), at(&ends[1]), self.px(MINIMAP_ROUTE_W), leg_colour(leg));
        }
        for (i, stop) in route.stops.iter().enumerate() {
            let behind = route.legs.get(i).is_some_and(|l| l.flown);
            dot(dc, at(stop), self.px(MINIMAP_STOP_R), if behind { JUMP_DIM } else { JUMP_ORANGE });
        }
    }

    pub(super) fn backdrop(&self, b: MiniBox, density: Option<&MiniDensity>) -> Rc<Backdrop> {
        let at = density.map_or([0; 2], |d| [d.origin[0].to_bits(), d.origin[1].to_bits()]);
        let mut cache = self.backdrop.borrow_mut();
        if let Some((key, origin, made)) = cache.as_ref()
            && *key == b
            && *origin == at
        {
            return made.clone();
        }
        let made = Rc::new(Self::minimap_background(b, density));
        *cache = Some((b, at, made.clone()));
        made
    }

    pub(super) fn minimap_background(b: MiniBox, density: Option<&MiniDensity>) -> Backdrop {
        let (w, h, side) = (b.w, b.h, b.side);
        let grid = 3 * side;
        let ly = MINIMAP_BLOCK_LY / grid as f64;
        let place = |i: i32| {
            let (x, y) = (i % w - b.gx, i / w - b.gy);
            (x, y, (x as f64 + 0.5) * ly, (grid - y) as f64 * ly - 0.5 * ly)
        };
        let glow: Vec<f64> = (0..w * h)
            .map(|i| {
                let (.., u, v) = place(i);
                (1.0 + density.map_or(0.0, |d| d.at(u, v))).ln()
            })
            .collect();
        let region: Vec<u8> = (0..w * h)
            .map(|i| {
                let (.., u, v) = place(i);
                density.map_or(0, |d| d.regions.at(d.origin[0] + u, d.origin[1] + v))
            })
            .collect();
        let mut sample: Vec<f64> = glow.iter().copied().step_by(MINIMAP_SAMPLE_STEP).collect();
        sample.sort_by(f64::total_cmp);
        let rank = |q: f64| sample.get(((sample.len() as f64 - 1.0) * q) as usize).copied().unwrap_or(0.0);
        let (lo, hi) = (rank(MINIMAP_STRETCH[0]), rank(MINIMAP_STRETCH[1]));
        let range = (hi - lo).max(f64::EPSILON);
        let edge = b.edge.max(1) as f64;
        let pixels = (0..w * h)
            .map(|i| {
                let (x, y, ..) = place(i);
                let (px, py) = (i % w, i / w);
                let id = region[i as usize];
                let border = (px + 1 < w && region[(i + 1) as usize] != id) || (py + 1 < h && region[(i + w) as usize] != id);
                let out_x = (b.edge - px).max(b.edge - (w - 1 - px)).max(0) as f64;
                let out_y = (b.edge - py).max(b.edge - (h - 1 - py)).max(0) as f64;
                let fade = (1.0 - out_x.hypot(out_y) / edge).clamp(0.0, 1.0);
                let fade = fade * fade * (3.0 - 2.0 * fade);
                if border {
                    return (dib_rgb(MINIMAP_REGION_BORDER), MINIMAP_REGION_ALPHA, fade);
                }
                let mut c = mix(MAP_SPACE, MAP_STARS, ((glow[i as usize] - lo) / range).clamp(0.0, 1.0).powf(1.4));
                let (.., u, v) = place(i);
                let crossed = density.is_some_and(|d| crate::names::in_void_cross(d.origin[0] + u, d.origin[1] + v));
                if crossed {
                    c = mix(c, MAP_SPACE, MINIMAP_CROSS_DIM);
                }
                if (side..2 * side).contains(&x) && (side..2 * side).contains(&y) {
                    c = mix(c, CUBE_FOOTPRINT, MINIMAP_HERE_TINT);
                }
                (dib_rgb(c), if crossed { MINIMAP_CROSS_ALPHA } else { MINIMAP_ALPHA }, fade)
            })
            .collect();
        Backdrop { pixels }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BOX: MiniBox = MiniBox { side: 100, gx: 50, gy: 50, w: 400, h: 400, edge: 33 };

    #[test]
    fn the_ship_pulses_between_its_radii_once_a_period() {
        let (lo, hi) = MINIMAP_SHIP_R;
        assert_eq!(pulse_radius(0), lo);
        assert_eq!(pulse_radius(MINIMAP_SHIP_PULSE_MS / 2), hi);
        assert_eq!(pulse_radius(MINIMAP_SHIP_PULSE_MS), lo);
        assert_eq!(pulse_radius(7 * MINIMAP_SHIP_PULSE_MS + 300), pulse_radius(300));
        assert!((0..MINIMAP_SHIP_PULSE_MS).map(pulse_radius).all(|r| (lo..=hi).contains(&r)));
    }

    #[test]
    fn a_position_projects_north_up_from_the_block_corner() {
        let origin = [1000.0, -2000.0];
        let corner = Overlay::minimap_point(BOX, origin, origin);
        assert_eq!((corner.x, corner.y), (50, 350));
        let far = Overlay::minimap_point(BOX, origin, [origin[0] + MINIMAP_BLOCK_LY, origin[1] + MINIMAP_BLOCK_LY]);
        assert_eq!((far.x, far.y), (350, 50));
    }

    #[test]
    fn a_station_too_near_an_earlier_one_is_skipped() {
        let at = |x, y| POINT { x, y };
        let kept = spread([(at(0, 0), true), (at(5, 9), false), (at(10, 0), false), (at(12, 3), true)].into_iter(), 10);
        assert_eq!(kept.iter().map(|(p, large)| (p.x, p.y, *large)).collect::<Vec<_>>(), [(0, 0, true), (10, 0, false)]);
    }

    #[test]
    fn a_position_off_the_pane_is_not_drawn() {
        assert!(minimap_holds(BOX, POINT { x: 0, y: 0 }));
        assert!(minimap_holds(BOX, POINT { x: 399, y: 399 }));
        assert!(!minimap_holds(BOX, POINT { x: 400, y: 10 }));
        assert!(!minimap_holds(BOX, POINT { x: 10, y: -1 }));
        let beyond = Overlay::minimap_point(BOX, [0.0, 0.0], [-MINIMAP_BLOCK_LY, 0.0]);
        assert!(!minimap_holds(BOX, beyond));
    }
}
