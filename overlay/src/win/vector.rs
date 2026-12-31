use crate::bands::{Air, Family, Look};
use crate::jump::StarShape;
use crate::theme::{ACCRETION_DISC, AIR_HALO_R, AIR_HALO_W, AIR_ICON_ALPHA, AIR_ICON_R, AIR_ICON_W, BAND_TILT, FSS_ICON_DISC, FSS_ICON_HALO_R, FSS_ICON_RING_ALPHA, FSS_ICON_RING_R, FSS_ICON_RING_W, GAS_BELT, GIANT_SPIKE_INNER, GIANT_SPIKES, GREEN_BELT, GREEN_GAS_GIANT, MAP_SPACE, METAL_GLEAM, NEUTRON_ICON_CORE, NEUTRON_JET, RINGS_FLAT, RINGS_TILT, ROCK_CRATER, ROUTE_BEAM_GLOW, Rgb, Role, SIGNAL_PEN_DIV, STAR_SPIKE_INNER, STAR_SPIKES, STATION, TEXT_EDGE, WHITE_DWARF_JET, air_rgb, disc_rgb, family_rgb};

const SUB: i32 = 4;

#[derive(Clone, Debug)]
pub enum Shape {
    Line([f64; 2], [f64; 2], f64),
    Disc([f64; 2], f64),
    Ring([f64; 2], f64, f64),
    Polygon(Vec<[f64; 2]>),
}

#[derive(Clone, Debug)]
pub struct Icon {
    pub shapes: Vec<Shape>,
    pub rgb: Rgb,
    pub alpha: f64,
}

fn blend(p: &mut u32, Rgb(r, g, b): Rgb, s: f64) {
    let under = *p;
    let over = |src: u8, shift: u32| ((src as f64 * s) + ((under >> shift) & 0xff) as f64 * (1.0 - s)).round() as u32;
    *p = over(255, 24) << 24 | over(r, 16) << 16 | over(g, 8) << 8 | over(b, 0);
}

#[derive(Clone, Debug)]
pub struct Beam {
    pub left: i32,
    pub right: i32,
    pub y: i32,
    pub core: i32,
    pub reach: i32,
    pub rgb: Rgb,
    pub core_rgb: Rgb,
}

impl Beam {
    fn across(&self, off: i32) -> (f64, f64) {
        let (d, half) = (off.abs() as f64, self.core as f64 / 2.0);
        let core = (half + 0.5 - d).clamp(0.0, 1.0);
        let fade = (1.0 - (d - half).max(0.0) / (self.reach as f64 - half).max(1.0)).max(0.0);
        (core, core.max(ROUTE_BEAM_GLOW * fade))
    }

    fn along(&self, x: i32) -> f64 {
        let ramp = (self.reach as f64).min((self.right - self.left) as f64 / 3.0).max(1.0);
        ((x - self.left).min(self.right - 1 - x) as f64 + 0.5).clamp(0.0, ramp) / ramp
    }

    pub fn paint_at(&self, pixels: &mut [u32], width: i32, height: i32, opacity: u8, off: i32) {
        let mix = |a: u8, b: u8, t: f64| (a as f64 + (b as f64 - a as f64) * t).round() as u8;
        for dy in -self.reach..=self.reach {
            let y = self.y + dy + off;
            let (core, alpha) = self.across(dy);
            if alpha <= 0.0 || !(0..height).contains(&y) {
                continue;
            }
            let rgb = Rgb(mix(self.rgb.0, self.core_rgb.0, core), mix(self.rgb.1, self.core_rgb.1, core), mix(self.rgb.2, self.core_rgb.2, core));
            for x in (self.left + off).max(0)..(self.right + off).min(width) {
                blend(&mut pixels[(y * width + x) as usize], rgb, opacity as f64 / 255.0 * alpha * self.along(x - off));
            }
        }
    }
}

impl Shape {
    fn holds(&self, p: [f64; 2]) -> bool {
        let dist2 = |c: [f64; 2]| (p[0] - c[0]).powi(2) + (p[1] - c[1]).powi(2);
        match self {
            Shape::Line(a, b, w) => {
                let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
                let len2 = dx * dx + dy * dy;
                let t = if len2 > 0.0 { (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / len2).clamp(0.0, 1.0) } else { 0.0 };
                dist2([a[0] + t * dx, a[1] + t * dy]) <= w * w / 4.0
            }
            Shape::Disc(c, r) => dist2(*c) <= r * r,
            Shape::Ring(c, r, w) => (dist2(*c).sqrt() - r).abs() <= w / 2.0,
            Shape::Polygon(corners) => {
                let mut inside = false;
                for (i, a) in corners.iter().enumerate() {
                    let b = corners[(i + 1) % corners.len()];
                    if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < a[0] + (p[1] - a[1]) * (b[0] - a[0]) / (b[1] - a[1]) {
                        inside = !inside;
                    }
                }
                inside
            }
        }
    }

    fn bounds(&self) -> [f64; 4] {
        match self {
            Shape::Line(a, b, w) => [a[0].min(b[0]) - w, a[1].min(b[1]) - w, a[0].max(b[0]) + w, a[1].max(b[1]) + w],
            Shape::Disc(c, r) => [c[0] - r, c[1] - r, c[0] + r, c[1] + r],
            Shape::Ring(c, r, w) => [c[0] - r - w, c[1] - r - w, c[0] + r + w, c[1] + r + w],
            Shape::Polygon(corners) => corners.iter().fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |b, q| {
                [b[0].min(q[0]), b[1].min(q[1]), b[2].max(q[0]), b[3].max(q[1])]
            }),
        }
    }
}

impl Icon {
    pub fn new(shapes: Vec<Shape>, rgb: Rgb) -> Icon {
        Icon { shapes, rgb, alpha: 1.0 }
    }

    pub fn coverage(&self, x: i32, y: i32) -> f64 {
        let mut hit = 0;
        for sy in 0..SUB {
            for sx in 0..SUB {
                let p = [x as f64 + (sx as f64 + 0.5) / SUB as f64, y as f64 + (sy as f64 + 0.5) / SUB as f64];
                if self.shapes.iter().any(|s| s.holds(p)) {
                    hit += 1;
                }
            }
        }
        hit as f64 / (SUB * SUB) as f64
    }

    pub fn bounds(&self) -> Option<[i32; 4]> {
        let b = self.shapes.iter().map(Shape::bounds).reduce(|a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])])?;
        Some([b[0].floor() as i32, b[1].floor() as i32, b[2].ceil() as i32 + 1, b[3].ceil() as i32 + 1])
    }

    pub fn paint_at(&self, pixels: &mut [u32], width: i32, height: i32, opacity: u8, off: i32) {
        let Some([x0, y0, x1, y1]) = self.bounds() else { return };
        for y in (y0 + off).max(0)..(y1 + off).min(height) {
            for x in (x0 + off).max(0)..(x1 + off).min(width) {
                let cov = self.coverage(x - off, y - off);
                if cov <= 0.0 {
                    continue;
                }
                blend(&mut pixels[(y * width + x) as usize], self.rgb, opacity as f64 / 255.0 * self.alpha * cov);
            }
        }
    }
}

pub fn arrow_right(tip: [f64; 2], length: f64, half: f64, rgb: Rgb) -> Icon {
    Icon::new(vec![Shape::Polygon(vec![tip, [tip[0] - length, tip[1] - half], [tip[0] - length, tip[1] + half]])], rgb)
}

pub fn tick(centre: [f64; 2], half: f64, width: f64, rgb: Rgb) -> Icon {
    Icon::new(vec![Shape::Line([centre[0], centre[1] - half], [centre[0], centre[1] + half], width)], rgb)
}

pub fn dna(centre: [f64; 2], size: f64, rgb: Rgb) -> Icon {
    const STEPS: usize = 48;
    const AMPLITUDE: f64 = 0.24;
    const RUNGS: [f64; 5] = [0.08, 0.37, 0.5, 0.63, 0.92];
    let len = size * 0.92;
    let amp = size * AMPLITUDE;
    let pen = (size / 17.0).max(1.0);
    let axis = [std::f64::consts::FRAC_1_SQRT_2, -std::f64::consts::FRAC_1_SQRT_2];
    let across = [std::f64::consts::FRAC_1_SQRT_2, std::f64::consts::FRAC_1_SQRT_2];
    let at = |t: f64, side: f64| {
        let along = (t - 0.5) * len;
        let off = side * amp * (2.0 * std::f64::consts::PI * t).cos();
        [centre[0] + along * axis[0] + off * across[0], centre[1] + along * axis[1] + off * across[1]]
    };
    let mut shapes = Vec::new();
    for side in [1.0, -1.0] {
        for k in 0..STEPS {
            shapes.push(Shape::Line(at(k as f64 / STEPS as f64, side), at((k + 1) as f64 / STEPS as f64, side), pen));
        }
    }
    for t in RUNGS {
        shapes.push(Shape::Line(at(t, 0.8), at(t, -0.8), pen * 0.8));
    }
    Icon::new(shapes, rgb)
}

pub fn station(centre: [f64; 2], size: f64, rgb: Rgb) -> Vec<Icon> {
    let p = |x: f64, y: f64| [centre[0] + x * size, centre[1] + y * size];
    let pen = (0.065 * size).max(1.0);
    let corner = [p(-0.44, -0.44), p(0.44, -0.44), p(0.44, 0.44), p(-0.44, 0.44)];
    let bulge = [p(0.0, -0.5), p(0.5, 0.0), p(0.0, 0.5), p(-0.5, 0.0)];
    let mut shapes = Vec::new();
    for k in 0..4 {
        shapes.push(Shape::Line(corner[k], bulge[k], pen));
        shapes.push(Shape::Line(bulge[k], corner[(k + 1) % 4], pen));
        shapes.push(Shape::Line(bulge[k], bulge[(k + 1) % 4], pen));
    }
    shapes.push(Shape::Line(p(-0.14, 0.0), p(0.14, 0.0), 1.8 * pen));
    vec![Icon::new(shapes, rgb)]
}

pub fn outpost(centre: [f64; 2], size: f64, rgb: Rgb) -> Vec<Icon> {
    let p = |x: f64, y: f64| [centre[0] + x * size, centre[1] + y * size];
    let pen = (0.08 * size).max(1.0);
    let panel = |x: f64| Shape::Polygon(vec![p(x, -0.2), p(x + 0.13, -0.2), p(x + 0.13, 0.2), p(x, 0.2)]);
    let hull = Shape::Polygon(vec![p(0.08, -0.22), p(0.44, -0.22), p(0.44, 0.24), p(0.24, 0.24), p(0.08, 0.1)]);
    let shapes = vec![
        panel(-0.48),
        panel(-0.27),
        Shape::Line(p(-0.44, 0.0), p(0.1, 0.0), pen),
        hull,
        Shape::Line(p(0.2, -0.46), p(0.2, -0.2), pen),
        Shape::Line(p(0.4, 0.2), p(0.4, 0.46), pen),
    ];
    vec![Icon::new(shapes, rgb)]
}

pub fn map_station(size: f64, large: bool) -> Vec<Icon> {
    let draw = |centre: [f64; 2], rgb: Rgb| if large { station(centre, size, rgb) } else { outpost(centre, size, rgb) };
    let mut rim: Vec<Shape> = [[-0.5, 0.5], [0.5, -0.5], [1.5, 0.5], [0.5, 1.5]].into_iter().flat_map(|c| draw(c, MAP_SPACE)).flat_map(|i| i.shapes).collect();
    if large {
        let (a, b) = (0.44 * size, 0.5 * size);
        let edge = [[-a, -a], [0.0, -b], [a, -a], [b, 0.0], [a, a], [0.0, b], [-a, a], [-b, 0.0]];
        rim.push(Shape::Polygon(edge.map(|[x, y]| [x + 0.5, y + 0.5]).to_vec()));
    }
    let mut icons = vec![Icon::new(rim, MAP_SPACE)];
    icons.extend(draw([0.5, 0.5], STATION));
    icons
}

pub struct Stamp(Vec<(i32, i32, Rgb, f64)>);

impl Stamp {
    pub fn new(icons: &[Icon]) -> Stamp {
        let mut dots = Vec::new();
        for icon in icons {
            let Some([x0, y0, x1, y1]) = icon.bounds() else { continue };
            for (x, y) in (y0..y1).flat_map(|y| (x0..x1).map(move |x| (x, y))) {
                let cov = icon.coverage(x, y);
                if cov > 0.0 {
                    dots.push((x, y, icon.rgb, icon.alpha * cov));
                }
            }
        }
        Stamp(dots)
    }

    pub fn paint(&self, pixels: &mut [u32], width: i32, height: i32, at: [i32; 2]) {
        for &(dx, dy, rgb, alpha) in &self.0 {
            let (x, y) = (at[0] + dx, at[1] + dy);
            if (0..width).contains(&x) && (0..height).contains(&y) {
                blend(&mut pixels[(y * width + x) as usize], rgb, alpha);
            }
        }
    }
}

pub fn way(centre: [f64; 2], size: f64, angle: f64, rgb: Rgb) -> Icon {
    let (s, c) = angle.sin_cos();
    let p = |x: f64, y: f64| [centre[0] + (x * c - y * s) * size, centre[1] + (x * s + y * c) * size];
    Icon::new(vec![Shape::Polygon(vec![p(0.0, -0.48), p(0.36, 0.4), p(0.0, 0.2), p(-0.36, 0.4)])], rgb)
}

pub fn rare(centre: [f64; 2], size: f64) -> Vec<Icon> {
    let at = [centre[0] + 0.36 * size, centre[1] - 0.34 * size];
    vec![Icon::new(vec![spiky(at, 0.34 * size, 0.17 * size, 5)], TEXT_EDGE), Icon::new(vec![spiky(at, 0.26 * size, 0.11 * size, 5)], Role::Ok.rgb())]
}

pub fn volcano(centre: [f64; 2], size: f64, cone: Rgb, fire: Rgb) -> Vec<Icon> {
    let p = |x: f64, y: f64| [centre[0] + x * size, centre[1] + y * size];
    let mountain = Shape::Polygon(vec![p(-0.48, 0.44), p(-0.14, 0.02), p(-0.05, 0.09), p(0.05, 0.09), p(0.14, 0.02), p(0.48, 0.44)]);
    let balls = [(-0.02, -0.14, 0.05), (0.1, -0.27, 0.07), (0.0, -0.41, 0.08)];
    vec![
        Icon::new(vec![mountain], cone),
        Icon::new(balls.iter().map(|&(x, y, r)| Shape::Disc(p(x, y), (r * size).max(0.7))).collect(), fire),
    ]
}

const ROCKS: [([f64; 2], f64, [f64; 6]); 5] = [
    ([-0.38, -0.3], 0.5, [0.9, 1.1, 0.85, 1.0, 0.8, 1.05]),
    ([0.52, -0.55], 0.32, [1.1, 0.85, 1.0, 0.8, 1.05, 0.9]),
    ([0.42, 0.3], 0.44, [1.0, 0.8, 1.1, 0.85, 1.0, 0.8]),
    ([-0.42, 0.6], 0.3, [0.85, 1.05, 0.9, 1.1, 0.8, 1.0]),
    ([0.98, -0.02], 0.17, [1.0, 0.9, 1.1, 0.85, 1.0, 0.9]),
];

fn rocks(centre: [f64; 2], reach: f64) -> Vec<Shape> {
    ROCKS
        .iter()
        .map(|&([dx, dy], r, jag)| {
            let c = [centre[0] + dx * reach, centre[1] + dy * reach];
            Shape::Polygon(
                jag.iter()
                    .enumerate()
                    .map(|(i, k)| {
                        let a = i as f64 * std::f64::consts::TAU / jag.len() as f64 + 0.3;
                        [c[0] + r * reach * k * a.cos(), c[1] + r * reach * k * a.sin()]
                    })
                    .collect(),
            )
        })
        .collect()
}

pub fn planet(centre: [f64; 2], half: f64, family: Family, look: Look) -> Vec<Icon> {
    match family {
        Family::Asteroid => vec![Icon::new(rocks(centre, half * FSS_ICON_HALO_R / FSS_ICON_RING_R), family_rgb(family))],
        Family::Signal => signal(centre, half, family_rgb(family)),
        Family::Gas => giant(centre, half, disc_rgb(family), GAS_BELT, look),
        _ => globe(centre, half, disc_rgb(family), surface(centre, disc_r(half), family), look),
    }
}

pub fn green_giant(centre: [f64; 2], half: f64) -> Vec<Icon> {
    giant(centre, half, GREEN_GAS_GIANT, GREEN_BELT, Look::default())
}

fn disc_r(half: f64) -> f64 {
    half * FSS_ICON_DISC / FSS_ICON_RING_R
}

fn surface(centre: [f64; 2], r: f64, family: Family) -> Vec<Icon> {
    let p = |x: f64, y: f64| [centre[0] + x * r, centre[1] + y * r];
    match family {
        Family::Rock | Family::RockyIce => {
            let pebbles = [(-0.38, -0.32, 0.26), (0.24, -0.5, 0.18), (-0.5, 0.32, 0.17), (0.12, 0.06, 0.2), (0.3, 0.62, 0.16)];
            vec![Icon::new(pebbles.iter().map(|&(x, y, k)| Shape::Disc(p(x, y), k * r)).collect(), ROCK_CRATER)]
        }
        Family::HighMetal | Family::MetalRich => vec![Icon::new(arc(centre, r * 0.58, 95.0, 185.0, (r * 0.24).max(1.0)), METAL_GLEAM)],
        _ => Vec::new(),
    }
}

fn giant(centre: [f64; 2], half: f64, rgb: Rgb, belt_rgb: Rgb, look: Look) -> Vec<Icon> {
    let r = disc_r(half);
    let (tilt, spans) = if look.ringed { (RINGS_TILT, [[-0.68, -0.34], [0.7, 0.95]]) } else { (BAND_TILT, [[-0.62, -0.28], [0.18, 0.52]]) };
    let belts = spans.iter().map(|&span| belt(centre, r, tilt, span)).collect();
    globe(centre, half, rgb, vec![Icon::new(belts, belt_rgb)], look)
}

fn belt(centre: [f64; 2], r: f64, tilt: f64, [top, bottom]: [f64; 2]) -> Shape {
    const STEPS: usize = 16;
    const SWIRL: f64 = 0.09;
    let (s, c) = tilt.to_radians().sin_cos();
    let at = |k: usize, level: f64| {
        let x = k as f64 * 2.0 / STEPS as f64 - 1.0;
        let y = level + SWIRL * (x * 5.0 + level * 4.0).sin();
        let fit = r / x.hypot(y).max(1.0);
        let (x, y) = (x * fit, y * fit);
        [centre[0] + x * c + y * s, centre[1] - x * s + y * c]
    };
    Shape::Polygon((0..=STEPS).map(|k| at(k, top)).chain((0..=STEPS).rev().map(|k| at(k, bottom))).collect())
}

fn signal(centre: [f64; 2], half: f64, rgb: Rgb) -> Vec<Icon> {
    let scale = |r: f64| half * r / FSS_ICON_RING_R;
    let halo = Icon { alpha: FSS_ICON_RING_ALPHA, ..Icon::new(vec![Shape::Ring(centre, scale(FSS_ICON_HALO_R), scale(FSS_ICON_RING_W).max(1.0))], rgb) };
    let disc = scale(FSS_ICON_DISC);
    let pen = (half / SIGNAL_PEN_DIV as f64).max(1.0);
    let bars = [(-disc * 2.0 / 3.0, disc * 0.45), (0.0, disc * 0.8), (disc * 2.0 / 3.0, disc * 0.45)];
    vec![halo, Icon::new(bars.iter().map(|&(dx, h)| Shape::Line([centre[0] + dx, centre[1] - h], [centre[0] + dx, centre[1] + h], pen)).collect(), rgb)]
}

pub fn air(centre: [f64; 2], size: f64, air: Option<Air>) -> Vec<Icon> {
    let (r, pen) = (size * AIR_ICON_R, (size * AIR_ICON_W).max(1.5));
    let rgb = air.map_or(Role::Dim.rgb(), air_rgb);
    let ring = Icon::new(vec![Shape::Ring(centre, r, pen)], rgb);
    if air.is_some() {
        return vec![Icon { alpha: AIR_ICON_ALPHA, ..Icon::new(vec![Shape::Disc(centre, r)], rgb) }, ring];
    }
    let d = r * std::f64::consts::FRAC_1_SQRT_2;
    vec![ring, Icon::new(vec![Shape::Line([centre[0] - d, centre[1] + d], [centre[0] + d, centre[1] - d], pen)], rgb)]
}

fn globe(centre: [f64; 2], half: f64, rgb: Rgb, surface: Vec<Icon>, look: Look) -> Vec<Icon> {
    let scale = |r: f64| half * r / FSS_ICON_RING_R;
    let mut icons = Vec::new();
    if let Some(air) = look.air {
        icons.push(Icon::new(vec![Shape::Ring(centre, scale(AIR_HALO_R), scale(AIR_HALO_W).max(1.2))], air_rgb(air)));
    }
    icons.push(Icon::new(vec![Shape::Disc(centre, disc_r(half))], rgb));
    icons.extend(surface);
    if look.ringed { ring_around(centre, half, rgb, icons) } else { icons }
}

const ELLIPSE_STEPS: usize = 32;

fn ring_around(centre: [f64; 2], reach: f64, rgb: Rgb, inner: Vec<Icon>) -> Vec<Icon> {
    let pen = ring_pen(reach);
    let ring = ellipse(centre, reach, reach * RINGS_FLAT);
    let front = &ring[..=ELLIPSE_STEPS / 2];
    let mut icons = vec![Icon::new(stroke(&ring, pen), rgb)];
    icons.extend(inner);
    icons.push(Icon::new(stroke(&front[1..front.len() - 1], pen * 2.6), Rgb(0, 0, 0)));
    icons.push(Icon::new(stroke(front, pen), rgb));
    icons
}

fn ring_pen(reach: f64) -> f64 {
    (reach / 7.0).max(1.0)
}

fn ellipse(centre: [f64; 2], long: f64, flat: f64) -> Vec<[f64; 2]> {
    let (s, c) = RINGS_TILT.to_radians().sin_cos();
    (0..=ELLIPSE_STEPS)
        .map(|k| {
            let a = k as f64 * std::f64::consts::TAU / ELLIPSE_STEPS as f64;
            let (x, y) = (long * a.cos(), flat * a.sin());
            [centre[0] + x * c + y * s, centre[1] - x * s + y * c]
        })
        .collect()
}

fn stroke(path: &[[f64; 2]], pen: f64) -> Vec<Shape> {
    path.windows(2).map(|p| Shape::Line(p[0], p[1], pen)).collect()
}

pub fn ringed_star(shape: StarShape, centre: [f64; 2], size: f64, rgb: Rgb) -> Vec<Icon> {
    ring_around(centre, size / 2.0, rgb, star(shape, centre, size, rgb))
}

pub fn arc(c: [f64; 2], r: f64, from: f64, to: f64, pen: f64) -> Vec<Shape> {
    const STEPS: usize = 16;
    let at = |t: f64| {
        let a = (from + (to - from) * t).to_radians();
        [c[0] + r * a.cos(), c[1] - r * a.sin()]
    };
    (0..STEPS).map(|k| Shape::Line(at(k as f64 / STEPS as f64), at((k + 1) as f64 / STEPS as f64), pen)).collect()
}

pub fn neutron(centre: [f64; 2], size: f64, core: Rgb, jet: Rgb) -> Vec<Icon> {
    jets(centre, size, NEUTRON_JET, core, jet)
}

fn jets(centre: [f64; 2], size: f64, reach: f64, core: Rgb, jet: Rgb) -> Vec<Icon> {
    const TILT: f64 = 0.35;
    let (s, c) = TILT.sin_cos();
    let p = |along: f64, across: f64| {
        let (x, y) = (across * size, -along * size);
        [centre[0] + x * c - y * s, centre[1] + x * s + y * c]
    };
    let cone = |dir: f64| Shape::Polygon(vec![p(0.0, -0.05), p(dir * (reach - 0.04), -0.13), p(dir * reach, 0.0), p(dir * (reach - 0.04), 0.13), p(0.0, 0.05)]);
    let halo = Icon { alpha: 0.45, ..Icon::new(vec![Shape::Ring(centre, size * 0.26, (size / 14.0).max(1.0))], jet) };
    let glow = Icon { alpha: 0.6, ..Icon::new(vec![Shape::Disc(centre, size * 0.19)], jet) };
    vec![halo, Icon::new(vec![cone(1.0), cone(-1.0)], jet), glow, Icon::new(vec![Shape::Disc(centre, (size * 0.12).max(1.0))], core)]
}

pub fn spiky(centre: [f64; 2], outer: f64, inner: f64, points: usize) -> Shape {
    let step = std::f64::consts::PI / points as f64;
    Shape::Polygon(
        (0..2 * points)
            .map(|i| {
                let r = if i % 2 == 0 { outer } else { inner };
                let a = i as f64 * step - std::f64::consts::FRAC_PI_2;
                [centre[0] + r * a.cos(), centre[1] + r * a.sin()]
            })
            .collect(),
    )
}

pub fn star(shape: StarShape, centre: [f64; 2], size: f64, rgb: Rgb) -> Vec<Icon> {
    let p = |x: f64, y: f64| [centre[0] + x * size, centre[1] + y * size];
    let r = |f: f64| (f * size).max(1.0);
    let pen = (size / 14.0).max(1.0);
    let shade = |t: f64| Rgb((rgb.0 as f64 * t) as u8, (rgb.1 as f64 * t) as u8, (rgb.2 as f64 * t) as u8);
    let faint = |shapes: Vec<Shape>, rgb: Rgb, alpha: f64| Icon { alpha, ..Icon::new(shapes, rgb) };
    let toothed = |f: f64, inner: f64, points: usize| Icon::new(vec![spiky(centre, r(f), r(f) * inner, points)], rgb);
    let disc = |f: f64| toothed(f, STAR_SPIKE_INNER, STAR_SPIKES);
    let pale = |v: u8| v / 2 + 128;
    match shape {
        StarShape::Dwarf(k) => vec![faint(vec![Shape::Disc(centre, r(k + 0.1))], rgb, 0.15), disc(k)],
        StarShape::Giant => vec![faint(vec![Shape::Disc(centre, r(0.5))], rgb, 0.12), faint(vec![Shape::Disc(centre, r(0.44))], rgb, 0.18), toothed(0.38, GIANT_SPIKE_INNER, GIANT_SPIKES)],
        StarShape::Brown => vec![disc(0.26), Icon::new(vec![Shape::Line(p(-0.24, -0.08), p(0.24, -0.08), pen), Shape::Line(p(-0.22, 0.1), p(0.22, 0.1), pen)], shade(0.55))],
        StarShape::Young(k) => vec![
            faint(vec![Shape::Disc(centre, r(k + 0.12))], rgb, 0.3),
            disc(k),
            faint(vec![Shape::Line(p(-0.5, 0.16), p(0.5, -0.16), r(0.08))], shade(0.7), 0.85),
        ],
        StarShape::WolfRayet => {
            let rays = (0..8)
                .map(|i| {
                    let a = (i as f64 * 45.0 + 22.5).to_radians();
                    let reach = if i % 2 == 0 { 0.5 } else { 0.42 };
                    Shape::Line(p(0.28 * a.cos(), 0.28 * a.sin()), p(reach * a.cos(), reach * a.sin()), pen)
                })
                .collect();
            vec![Icon::new(rays, rgb), disc(0.22)]
        }
        StarShape::Carbon => vec![faint(vec![Shape::Ring(centre, r(0.4), r(0.1))], shade(0.5), 0.6), disc(0.3)],
        StarShape::White => jets(centre, size, WHITE_DWARF_JET, Rgb(255, 255, 255), Rgb(pale(rgb.0), pale(rgb.1), pale(rgb.2))),
        StarShape::Neutron => neutron(centre, size, NEUTRON_ICON_CORE, rgb),
        StarShape::BlackHole => {
            let hole = vec![Icon::new(vec![Shape::Disc(centre, r(0.31))], rgb), Icon::new(vec![Shape::Disc(centre, r(0.23))], Rgb(0, 0, 0))];
            ring_around(centre, size / 2.0, ACCRETION_DISC, hole)
        }
        StarShape::Unknown => vec![Icon::new(vec![Shape::Ring(centre, r(0.28), pen)], rgb)],
    }
}

pub fn star_reach(shape: StarShape) -> f64 {
    match shape {
        StarShape::Dwarf(k) => k + 0.1,
        StarShape::Giant | StarShape::Young(_) | StarShape::WolfRayet | StarShape::BlackHole => 0.5,
        StarShape::Carbon => 0.45,
        StarShape::Neutron | StarShape::White => 0.32,
        StarShape::Unknown => 0.29,
        StarShape::Brown => 0.26,
    }
}

pub fn magnifier(centre: [f64; 2], size: f64, rgb: Rgb) -> Vec<Icon> {
    let r = size * 0.3;
    let lens = [centre[0] - size * 0.12, centre[1] - size * 0.12];
    let pen = (size * 0.11).max(1.5);
    let rim = [lens[0] + r * 0.7071, lens[1] + r * 0.7071];
    let tip = [centre[0] + size * 0.45, centre[1] + size * 0.45];
    vec![Icon::new(vec![Shape::Ring(lens, r, pen), Shape::Line(rim, tip, pen * 1.6)], rgb)]
}

pub fn tour(centre: [f64; 2], size: f64, rgb: Rgb) -> Vec<Icon> {
    let p = |x: f64, y: f64| [centre[0] + x * size, centre[1] + y * size];
    let pen = (size / 12.0).max(1.0);
    let stops = [p(-0.38, 0.3), p(-0.1, -0.3), p(0.14, 0.22), p(0.38, -0.28)];
    let mut legs: Vec<Shape> = stops.windows(2).map(|w| Shape::Line(w[0], w[1], pen)).collect();
    legs.extend(stops[..3].iter().map(|&s| Shape::Disc(s, (size * 0.1).max(1.0))));
    vec![Icon::new(legs, rgb), Icon::new(vec![Shape::Ring(stops[3], size * 0.12, pen)], rgb)]
}

pub fn fuel(centre: [f64; 2], size: f64, rgb: Rgb) -> Vec<Icon> {
    let p = |x: f64, y: f64| [centre[0] + x * size, centre[1] + y * size];
    vec![Icon::new(vec![Shape::Disc(p(0.0, 0.16), 0.27 * size), Shape::Polygon(vec![p(0.0, -0.46), p(0.245, 0.05), p(-0.245, 0.05)])], rgb)]
}

pub fn poi(centre: [f64; 2], size: f64, pin: Rgb, hole: Rgb) -> Vec<Icon> {
    let p = |x: f64, y: f64| [centre[0] + x * size, centre[1] + y * size];
    vec![
        Icon::new(vec![Shape::Disc(p(0.0, -0.14), 0.32 * size), Shape::Polygon(vec![p(-0.28, -0.02), p(0.28, -0.02), p(0.0, 0.48)])], pin),
        Icon::new(vec![Shape::Disc(p(0.0, -0.14), (0.12 * size).max(1.0))], hole),
    ]
}

pub fn probe(centre: [f64; 2], size: f64, world: Rgb, dart: Rgb) -> Vec<Icon> {
    let p = |x: f64, y: f64| [centre[0] + x * size, centre[1] + y * size];
    let pen = (size / 10.0).max(1.0);
    vec![
        Icon::new(vec![Shape::Ring(p(-0.12, 0.12), 0.3 * size, pen)], world),
        Icon::new(vec![Shape::Line(p(0.42, -0.42), p(0.12, -0.12), pen), Shape::Disc(p(0.1, -0.1), (0.09 * size).max(1.0))], dart),
    ]
}

pub fn flag(centre: [f64; 2], size: f64, pole: Rgb, cloth: Rgb) -> Vec<Icon> {
    let p = |x: f64, y: f64| [centre[0] + x * size, centre[1] + y * size];
    let pen = (size / 10.0).max(1.0);
    vec![
        Icon::new(vec![Shape::Line(p(-0.22, 0.45), p(-0.22, -0.45), pen), Shape::Line(p(-0.4, 0.45), p(0.0, 0.45), pen)], pole),
        Icon::new(vec![Shape::Polygon(vec![p(-0.2, -0.45), p(0.42, -0.27), p(-0.2, -0.08)])], cloth),
    ]
}

pub fn genus(name: &str, centre: [f64; 2], size: f64, rgb: Rgb) -> Icon {
    let p = |x: f64, y: f64| [centre[0] + x * size, centre[1] + y * size];
    let pen = (size / 11.0).max(1.0);
    let line = |a: [f64; 2], b: [f64; 2]| Shape::Line(a, b, pen);
    let dot = |x: f64, y: f64, r: f64| Shape::Disc(p(x, y), r * size);
    let shapes: Vec<Shape> = match name {
        "Bacterium" => {
            const STEPS: usize = 40;
            let thin = (size / 20.0).max(0.8);
            let ring = |rx: f64, ry: f64, ripple: f64, phase: f64| {
                let at = move |k: usize| {
                    let a = std::f64::consts::TAU * k as f64 / STEPS as f64;
                    let r = 1.0 + ripple * (7.0 * a + phase).sin();
                    p(rx * r * a.cos(), 0.06 + ry * r * a.sin())
                };
                (0..STEPS).map(move |k| Shape::Line(at(k), at(k + 1), thin))
            };
            let mut v: Vec<Shape> = ring(0.46, 0.25, 0.06, 0.0).chain(ring(0.29, 0.155, 0.08, 1.3)).collect();
            v.push(dot(0.0, 0.06, 0.07));
            v
        }
        "Fungoida" => {
            let cap = |x: f64, y: f64, rx: f64, ry: f64| {
                Shape::Polygon((0..16).map(|k| {
                    let a = std::f64::consts::TAU * k as f64 / 16.0;
                    let squash = if a.sin() > 0.0 { 0.7 } else { 1.0 };
                    p(x + rx * a.cos(), y + ry * a.sin() * squash)
                }).collect())
            };
            let blade = |x: f64, tip: [f64; 2], w: f64| Shape::Polygon(vec![p(x - w, 0.42), p(tip[0], tip[1]), p(x + w, 0.42)]);
            vec![
                blade(-0.3, [-0.42, 0.02], 0.07),
                blade(0.34, [0.46, 0.08], 0.07),
                blade(-0.1, [-0.04, 0.12], 0.06),
                line(p(-0.06, 0.42), p(-0.22, -0.16)),
                line(p(0.04, 0.42), p(0.1, -0.3)),
                line(p(0.14, 0.42), p(0.3, 0.0)),
                cap(-0.22, -0.2, 0.17, 0.12),
                cap(0.1, -0.34, 0.14, 0.1),
                cap(0.3, -0.04, 0.12, 0.09),
            ]
        }
        "Stratum" => {
            let lump = |cx: f64, rx: f64, ry: f64| {
                Shape::Polygon((0..=12).map(|k| {
                    let a = std::f64::consts::PI * k as f64 / 12.0;
                    p(cx - rx * a.cos(), 0.32 - ry * a.sin())
                }).collect())
            };
            vec![lump(-0.27, 0.22, 0.26), lump(0.04, 0.27, 0.36), lump(0.33, 0.17, 0.2)]
        }
        "Tussock" => [-0.4, -0.2, 0.0, 0.2, 0.4].iter().map(|&x| line(p(0.0, 0.42), p(x, -0.42 + x.abs() * 0.5))).collect(),
        "Osseus" => {
            const STEPS: usize = 24;
            let (cy, rx, ry, from, to) = (-0.06f64, 0.45f64, 0.34f64, -55.0f64, 235.0f64);
            let rim = |k: usize| {
                let a = (from + (to - from) * k as f64 / STEPS as f64).to_radians();
                p(rx * a.cos(), cy - ry * a.sin())
            };
            let mut outline = vec![p(-0.1, 0.42), p(-0.07, 0.3), rim(STEPS)];
            outline.extend((0..STEPS).rev().map(rim));
            outline.extend([p(0.07, 0.3), p(0.1, 0.42), p(-0.1, 0.42)]);
            let thin = (size / 20.0).max(0.8);
            let mut v: Vec<Shape> = outline.windows(2).map(|w| line(w[0], w[1])).collect();
            v.extend(
                [(-0.13, -0.22), (0.13, -0.22), (-0.26, -0.04), (0.0, -0.04), (0.26, -0.04), (-0.13, 0.14), (0.13, 0.14)]
                    .iter()
                    .map(|&(x, y)| Shape::Ring(p(x, y), 0.065 * size, thin)),
            );
            v
        }
        "Concha" => {
            let (cx, cy, r) = (0.0, 0.1, 0.32);
            let mut v = vec![Shape::Ring(p(cx, cy), r * size, pen)];
            v.extend([(-0.14, 0.02, 0.05), (0.06, -0.02, 0.045), (-0.04, 0.18, 0.055), (0.16, 0.14, 0.045), (-0.18, 0.2, 0.04), (0.06, 0.3, 0.04)].iter().map(|&(x, y, d)| dot(x, y, d)));
            v.extend([(55.0f64, 0.07), (75.0, 0.13), (95.0, 0.17), (115.0, 0.13), (135.0, 0.07)].iter().map(|&(a, len)| {
                let (c, s2) = (a.to_radians().cos(), a.to_radians().sin());
                line(p(cx + r * c, cy - r * s2), p(cx + (r + len) * c, cy - (r + len) * s2))
            }));
            v
        }
        "Cactoida" => vec![
            line(p(0.0, 0.42), p(0.0, -0.42)),
            line(p(0.0, 0.08), p(-0.28, 0.08)),
            line(p(-0.28, 0.08), p(-0.28, -0.22)),
            line(p(0.0, -0.08), p(0.26, -0.08)),
            line(p(0.26, -0.08), p(0.26, -0.32)),
        ],
        "Frutexa" => {
            let thin = (size / 24.0).max(0.8);
            let leaf = |&(x, y, lean): &(f64, f64, f64)| {
                let (s, c) = lean.to_radians().sin_cos();
                Shape::Polygon((0..16).map(|k| {
                    let (b, a) = (std::f64::consts::TAU * k as f64 / 16.0).sin_cos();
                    let (along, across) = (0.105 * a, 0.065 * b);
                    p(x + along * s + across * c, y - along * c + across * s)
                }).collect())
            };
            let mut v: Vec<Shape> = [(-0.1, -0.24), (0.13, -0.18), (-0.33, 0.0), (0.35, 0.02)].iter().map(|&(x, y)| Shape::Line(p(0.0, 0.47), p(x, y), thin)).collect();
            v.extend([
                (-0.12, -0.36, -10.0),
                (0.17, -0.3, 15.0),
                (-0.4, -0.09, -45.0),
                (0.42, -0.07, 45.0),
                (-0.25, -0.16, -55.0),
                (0.31, -0.14, 50.0),
                (0.03, -0.1, 30.0),
                (-0.37, 0.13, -85.0),
                (0.37, 0.16, 80.0),
                (-0.1, 0.06, -35.0),
                (0.14, 0.1, 40.0),
            ].iter().map(leaf));
            v
        }
        "Aleoida" => {
            let leaf = |base: [f64; 2], tip: [f64; 2], width: f64| {
                let (dx, dy) = (tip[0] - base[0], tip[1] - base[1]);
                let len = (dx * dx + dy * dy).sqrt();
                let (nx, ny) = (-dy / len * width / 2.0, dx / len * width / 2.0);
                let side = |sign: f64| {
                    (0..=8).map(move |k| {
                        let t = k as f64 / 8.0;
                        let bulge = (std::f64::consts::PI * (0.25 + 0.75 * t)).sin() * sign;
                        p(base[0] + dx * t + nx * bulge, base[1] + dy * t + ny * bulge)
                    })
                };
                Shape::Polygon(side(1.0).chain(side(-1.0).collect::<Vec<_>>().into_iter().rev()).collect())
            };
            vec![
                leaf([-0.1, 0.34], [-0.5, 0.36], 0.12),
                leaf([0.1, 0.34], [0.5, 0.36], 0.12),
                leaf([-0.1, 0.3], [-0.48, 0.12], 0.14),
                leaf([0.1, 0.3], [0.48, 0.12], 0.14),
                leaf([-0.06, 0.34], [-0.27, -0.16], 0.3),
                leaf([0.06, 0.34], [0.27, -0.16], 0.3),
                leaf([0.0, 0.36], [0.0, -0.34], 0.36),
            ]
        }
        "Clypeus" => {
            let mut v = arc(p(0.0, 0.25), 0.4 * size, 0.0, 180.0, pen);
            v.push(line(p(-0.45, 0.25), p(0.45, 0.25)));
            v.push(dot(0.0, 0.05, 0.1));
            v
        }
        "Fonticulua" => {
            let mut v = vec![line(p(0.0, 0.42), p(0.0, -0.3))];
            v.extend(arc(p(-0.2, -0.05), 0.22 * size, 20.0, 160.0, pen));
            v.extend(arc(p(0.2, -0.05), 0.22 * size, 20.0, 160.0, pen));
            v
        }
        "Recepta" => vec![
            Shape::Polygon(vec![p(-0.38, -0.25), p(0.38, -0.25), p(0.18, 0.2), p(-0.18, 0.2)]),
            line(p(0.0, 0.2), p(0.0, 0.42)),
            line(p(-0.22, 0.42), p(0.22, 0.42)),
        ],
        "Tubus" => vec![
            line(p(-0.27, 0.42), p(-0.27, -0.1)),
            line(p(0.0, 0.42), p(0.0, -0.4)),
            line(p(0.27, 0.42), p(0.27, -0.22)),
            dot(-0.27, -0.12, 0.08),
            dot(0.0, -0.42, 0.08),
            dot(0.27, -0.24, 0.08),
        ],
        "Electricae" => vec![
            line(p(0.12, -0.45), p(-0.15, 0.0)),
            line(p(-0.15, 0.0), p(0.12, 0.0)),
            line(p(0.12, 0.0), p(-0.12, 0.45)),
        ],
        "Fumerola" => vec![
            Shape::Polygon(vec![p(-0.42, 0.42), p(-0.1, 0.05), p(0.1, 0.05), p(0.42, 0.42)]),
            dot(0.0, -0.12, 0.09),
            dot(0.08, -0.3, 0.07),
            dot(-0.06, -0.43, 0.06),
        ],
        "Brain Tree" => vec![line(p(0.0, 0.42), p(0.0, 0.0)), dot(0.0, -0.15, 0.27)],
        "Crystalline Shards" => vec![
            Shape::Polygon(vec![p(-0.2, 0.42), p(-0.32, 0.0), p(-0.2, -0.42), p(-0.08, 0.0)]),
            Shape::Polygon(vec![p(0.15, 0.42), p(0.03, 0.08), p(0.15, -0.25), p(0.27, 0.08)]),
        ],
        "Sinuous Tubers" => {
            let mut v = arc(p(0.0, -0.2), 0.2 * size, -90.0, 90.0, pen);
            v.extend(arc(p(0.0, 0.2), 0.2 * size, 90.0, 270.0, pen));
            v
        }
        "Bark Mound" => vec![Shape::Polygon(
            (0..=12)
                .map(|k| {
                    let a = std::f64::consts::PI * k as f64 / 12.0;
                    p(-0.45 * a.cos(), 0.3 - 0.4 * a.sin())
                })
                .collect(),
        )],
        "Anemone" => {
            let mut v = vec![dot(0.0, 0.15, 0.2)];
            v.extend([30.0f64, 70.0, 110.0, 150.0].iter().map(|a| {
                let (c, s2) = (a.to_radians().cos(), a.to_radians().sin());
                line(p(0.2 * c, 0.15 - 0.2 * s2), p(0.45 * c, 0.15 - 0.55 * s2))
            }));
            v
        }
        "Radicoida" => vec![
            line(p(0.0, -0.42), p(0.0, 0.1)),
            line(p(0.0, 0.1), p(-0.3, 0.42)),
            line(p(0.0, 0.1), p(0.3, 0.42)),
            line(p(0.0, 0.1), p(0.0, 0.42)),
        ],
        "Amphora Plant" => vec![Shape::Polygon(vec![
            p(-0.12, -0.42),
            p(0.12, -0.42),
            p(0.08, -0.25),
            p(0.32, 0.05),
            p(0.2, 0.42),
            p(-0.2, 0.42),
            p(-0.32, 0.05),
            p(-0.08, -0.25),
        ])],
        _ => return dna(centre, size, rgb),
    };
    Icon::new(shapes, rgb)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bands::Air;

    #[test]
    fn a_round_stroke_covers_its_inside_fully_and_its_edge_partly() {
        let icon = Icon::new(vec![Shape::Disc([5.0, 5.0], 3.0)], Rgb(255, 255, 255));
        assert_eq!(icon.coverage(4, 4), 1.0);
        assert_eq!(icon.coverage(0, 0), 0.0);
        let edge = icon.coverage(7, 4);
        assert!(edge > 0.0 && edge < 1.0, "{edge}");
    }

    #[test]
    fn a_beam_is_brightest_in_its_core_and_fades_to_nothing_at_its_rim_and_ends() {
        let beam = Beam { left: 0, right: 60, y: 10, core: 2, reach: 8, rgb: Rgb(255, 111, 0), core_rgb: Rgb(255, 220, 0) };
        let mut pixels = vec![0xff00_0000u32; 60 * 21];
        beam.paint_at(&mut pixels, 60, 21, 255, 0);
        let red = |x: usize, y: usize| pixels[y * 60 + x] >> 16 & 0xff;
        assert_eq!(pixels[10 * 60 + 30], 0xffff_dc00);
        assert!((10..18).all(|y| red(30, y) > red(30, y + 1) || red(30, y + 1) == 0), "{:?}", (10..19).map(|y| red(30, y)).collect::<Vec<_>>());
        assert!((3..=10).all(|y| red(30, y) == red(30, 20 - y)));
        assert_eq!((red(30, 2), red(30, 18)), (0, 0));
        assert!((0..8).all(|x| red(x, 10) < red(x + 1, 10) || red(x + 1, 10) == 255));
        assert!(red(0, 10) < 20);
    }

    #[test]
    fn a_polygon_holds_its_inside_only() {
        let icon = Icon::new(vec![Shape::Polygon(vec![[0.0, 0.0], [4.0, 0.0], [4.0, 4.0], [0.0, 4.0]])], Rgb(1, 1, 1));
        assert_eq!(icon.coverage(1, 1), 1.0);
        assert_eq!(icon.coverage(5, 1), 0.0);
    }

    #[test]
    fn painting_blends_into_premultiplied_pixels() {
        let icon = Icon::new(vec![Shape::Disc([1.0, 1.0], 5.0)], Rgb(255, 0, 0));
        let mut pixels = vec![0u32; 4];
        icon.paint_at(&mut pixels, 2, 2, 255, 0);
        assert!(pixels.iter().all(|p| *p == 0xffff_0000));
        let faint = Icon { alpha: 0.5, ..icon };
        let mut pixels = vec![0u32; 4];
        faint.paint_at(&mut pixels, 2, 2, 255, 0);
        assert!(pixels.iter().all(|p| *p == 0x8080_0000));
    }

    fn painted(icons: &[Icon], at: [usize; 2]) -> u32 {
        let mut pixels = vec![0u32; 40 * 40];
        icons.iter().for_each(|i| i.paint_at(&mut pixels, 40, 40, 255, 0));
        pixels[at[1] * 40 + at[0]]
    }

    #[test]
    fn a_planet_has_a_halo_only_with_an_atmosphere_and_in_its_colour() {
        let draw = |look| planet([20.0, 20.0], 18.0, Family::Rock, look);
        let halo = [20 + (18.0 * AIR_HALO_R / FSS_ICON_RING_R) as usize, 20];
        assert_eq!(painted(&draw(Look::default()), halo), 0);
        for air in [Air::Neon, Air::Water] {
            let Rgb(r, g, b) = air_rgb(air);
            assert_eq!(painted(&draw(Look { air: Some(air), ringed: false }), halo), u32::from_be_bytes([255, r, g, b]));
        }
    }

    #[test]
    fn the_way_points_ahead_at_zero_and_right_at_a_quarter_turn() {
        let rgb = Rgb(200, 100, 0);
        let hit = |angle: f64, at: [usize; 2]| painted(&[way([20.0, 20.0], 36.0, angle, rgb)], at) == u32::from_be_bytes([255, 200, 100, 0]);
        assert!(hit(0.0, [20, 8]) && !hit(0.0, [20, 32]));
        assert!(hit(std::f64::consts::FRAC_PI_2, [32, 20]) && !hit(std::f64::consts::FRAC_PI_2, [8, 20]));
    }

    #[test]
    fn a_ring_passes_behind_the_disc_and_the_halo_and_in_front_of_both() {
        let icons = planet([20.0, 20.0], 18.0, Family::Water, Look { air: Some(Air::Neon), ringed: true });
        let hex = |Rgb(r, g, b): Rgb| u32::from_be_bytes([255, r, g, b]);
        let halo = 18.0 * AIR_HALO_R / FSS_ICON_RING_R * std::f64::consts::FRAC_1_SQRT_2;
        let at = |d: f64| [(20.0 + d) as usize, (20.0 + d) as usize];
        assert_eq!(painted(&icons, [15, 15]), hex(disc_rgb(Family::Water)));
        assert!(painted(&icons, [24, 24]) & 0xff < 0x60);
        assert_eq!((painted(&icons, at(-halo)), painted(&icons, at(halo))), (hex(air_rgb(Air::Neon)), hex(air_rgb(Air::Neon))));
    }

    #[test]
    fn rings_reach_past_the_disc_along_their_tilt_only() {
        let draw = |ringed| planet([20.0, 20.0], 18.0, Family::Gas, Look { air: None, ringed });
        let (along, across) = ([31, 8], [31, 31]);
        assert_eq!((painted(&draw(false), along), painted(&draw(true), across)), (0, 0));
        assert_ne!(painted(&draw(true), along), 0);
    }
}
