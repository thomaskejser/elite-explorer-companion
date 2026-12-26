use crate::jump::StarShape;
use crate::theme::{FSS_ICON_ATMOSPHERE, FSS_ICON_DISC, FSS_ICON_HALO_R, FSS_ICON_RING_ALPHA, FSS_ICON_RING_R, FSS_ICON_RING_W, NEUTRON_ICON_CORE, Rgb, SIGNAL_PEN_DIV, STAR_SPIKE_INNER, STAR_SPIKES};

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
    fn new(shapes: Vec<Shape>, rgb: Rgb) -> Icon {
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
        let Rgb(r, g, b) = self.rgb;
        for y in (y0 + off).max(0)..(y1 + off).min(height) {
            for x in (x0 + off).max(0)..(x1 + off).min(width) {
                let cov = self.coverage(x - off, y - off);
                if cov <= 0.0 {
                    continue;
                }
                let s = opacity as f64 / 255.0 * self.alpha * cov;
                let p = &mut pixels[(y * width + x) as usize];
                let blend = |src: u8, shift: u32| ((src as f64 * s) + ((*p >> shift) & 0xff) as f64 * (1.0 - s)).round() as u32;
                *p = blend(255, 24) << 24 | blend(r, 16) << 16 | blend(g, 8) << 8 | blend(b, 0);
            }
        }
    }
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

pub fn volcano(centre: [f64; 2], size: f64, cone: Rgb, fire: Rgb) -> Vec<Icon> {
    let p = |x: f64, y: f64| [centre[0] + x * size, centre[1] + y * size];
    let mountain = Shape::Polygon(vec![p(-0.48, 0.44), p(-0.14, 0.02), p(-0.05, 0.09), p(0.05, 0.09), p(0.14, 0.02), p(0.48, 0.44)]);
    let balls = [(-0.02, -0.14, 0.05), (0.1, -0.27, 0.07), (0.0, -0.41, 0.08)];
    vec![
        Icon::new(vec![mountain], cone),
        Icon::new(balls.iter().map(|&(x, y, r)| Shape::Disc(p(x, y), (r * size).max(0.7))).collect(), fire),
    ]
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Core {
    Disc,
    Signal,
    Asteroids,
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

pub fn body(centre: [f64; 2], ring_r: f64, rgb: Rgb, core: Core, atmosphere: bool) -> Vec<Icon> {
    let scale = |r: f64| ring_r * r / FSS_ICON_RING_R;
    if core == Core::Asteroids {
        return vec![Icon::new(rocks(centre, scale(FSS_ICON_HALO_R)), rgb)];
    }
    let halo_rgb = if atmosphere { FSS_ICON_ATMOSPHERE } else { rgb };
    let halo = Icon { alpha: FSS_ICON_RING_ALPHA, ..Icon::new(vec![Shape::Ring(centre, scale(FSS_ICON_HALO_R), scale(FSS_ICON_RING_W).max(1.0))], halo_rgb) };
    let disc = scale(FSS_ICON_DISC);
    let inner = match core {
        Core::Signal => {
            let pen = (ring_r / SIGNAL_PEN_DIV as f64).max(1.0);
            let bars = [(-disc * 2.0 / 3.0, disc * 0.45), (0.0, disc * 0.8), (disc * 2.0 / 3.0, disc * 0.45)];
            bars.iter().map(|&(dx, h)| Shape::Line([centre[0] + dx, centre[1] - h], [centre[0] + dx, centre[1] + h], pen)).collect()
        }
        _ => vec![Shape::Disc(centre, disc)],
    };
    vec![halo, Icon::new(inner, rgb)]
}

fn arc(c: [f64; 2], r: f64, from: f64, to: f64, pen: f64) -> Vec<Shape> {
    const STEPS: usize = 16;
    let at = |t: f64| {
        let a = (from + (to - from) * t).to_radians();
        [c[0] + r * a.cos(), c[1] - r * a.sin()]
    };
    (0..STEPS).map(|k| Shape::Line(at(k as f64 / STEPS as f64), at((k + 1) as f64 / STEPS as f64), pen)).collect()
}

pub fn neutron(centre: [f64; 2], size: f64, core: Rgb, jet: Rgb) -> Vec<Icon> {
    const TILT: f64 = 0.35;
    let (s, c) = TILT.sin_cos();
    let p = |along: f64, across: f64| {
        let (x, y) = (across * size, -along * size);
        [centre[0] + x * c - y * s, centre[1] + x * s + y * c]
    };
    let cone = |dir: f64| Shape::Polygon(vec![p(0.0, -0.05), p(dir * 0.5, -0.13), p(dir * 0.54, 0.0), p(dir * 0.5, 0.13), p(0.0, 0.05)]);
    let halo = Icon { alpha: 0.45, ..Icon::new(vec![Shape::Ring(centre, size * 0.26, (size / 14.0).max(1.0))], jet) };
    let glow = Icon { alpha: 0.6, ..Icon::new(vec![Shape::Disc(centre, size * 0.19)], jet) };
    vec![halo, Icon::new(vec![cone(1.0), cone(-1.0)], jet), glow, Icon::new(vec![Shape::Disc(centre, (size * 0.12).max(1.0))], core)]
}

fn spiky(centre: [f64; 2], outer: f64, inner: f64, points: usize) -> Shape {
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
    let disc = |f: f64| Icon::new(vec![spiky(centre, r(f), r(f) * STAR_SPIKE_INNER, STAR_SPIKES)], rgb);
    match shape {
        StarShape::Dwarf(k) => vec![faint(vec![Shape::Disc(centre, r(k + 0.1))], rgb, 0.15), disc(k)],
        StarShape::Giant => vec![faint(vec![Shape::Disc(centre, r(0.5))], rgb, 0.12), faint(vec![Shape::Disc(centre, r(0.44))], rgb, 0.18), disc(0.38)],
        StarShape::Brown => vec![disc(0.26), Icon::new(vec![Shape::Line(p(-0.24, -0.08), p(0.24, -0.08), pen), Shape::Line(p(-0.22, 0.1), p(0.22, 0.1), pen)], shade(0.55))],
        StarShape::Young => vec![
            faint(vec![Shape::Disc(centre, r(0.34))], rgb, 0.3),
            disc(0.22),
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
        StarShape::White => vec![faint(vec![Shape::Disc(centre, r(0.2))], rgb, 0.35), Icon::new(vec![spiky(centre, r(0.29), r(0.07), 4)], rgb)],
        StarShape::Neutron => neutron(centre, size, NEUTRON_ICON_CORE, rgb),
        StarShape::BlackHole => vec![
            faint(vec![Shape::Line(p(-0.5, 0.0), p(0.5, 0.0), r(0.08))], rgb, 0.6),
            Icon::new(vec![Shape::Ring(centre, r(0.27), r(0.09))], rgb),
            Icon::new(vec![Shape::Disc(centre, r(0.21))], Rgb(0, 0, 0)),
        ],
        StarShape::Unknown => vec![Icon::new(vec![Shape::Ring(centre, r(0.28), pen)], rgb)],
    }
}

pub fn star_reach(shape: StarShape) -> f64 {
    match shape {
        StarShape::Dwarf(k) => k + 0.1,
        StarShape::Giant | StarShape::Young | StarShape::WolfRayet | StarShape::BlackHole => 0.5,
        StarShape::Carbon => 0.45,
        StarShape::Neutron => 0.32,
        StarShape::White | StarShape::Unknown => 0.29,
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
        "Frutexa" => vec![
            line(p(0.0, 0.42), p(0.0, -0.1)),
            line(p(0.0, 0.15), p(-0.25, -0.1)),
            line(p(0.0, 0.05), p(0.25, -0.15)),
            dot(0.0, -0.22, 0.12),
            dot(-0.28, -0.18, 0.1),
            dot(0.28, -0.24, 0.1),
        ],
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
    use crate::theme::*;

    #[test]
    fn a_round_stroke_covers_its_inside_fully_and_its_edge_partly() {
        let icon = Icon::new(vec![Shape::Disc([5.0, 5.0], 3.0)], Rgb(255, 255, 255));
        assert_eq!(icon.coverage(4, 4), 1.0);
        assert_eq!(icon.coverage(0, 0), 0.0);
        let edge = icon.coverage(7, 4);
        assert!(edge > 0.0 && edge < 1.0, "{edge}");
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

    const GENERA: [&str; 22] = [
        "Aleoida", "Amphora Plant", "Anemone", "Bacterium", "Bark Mound", "Brain Tree", "Cactoida", "Clypeus",
        "Concha", "Crystalline Shards", "Electricae", "Fonticulua", "Frutexa", "Fumerola", "Fungoida", "Osseus",
        "Radicoida", "Recepta", "Sinuous Tubers", "Stratum", "Tubus", "Tussock",
    ];

    #[test]
    #[ignore]
    fn preview_icons() {
        let out = std::env::var("ICON_PREVIEW").expect("ICON_PREVIEW=<png path>");
        let zoom: i32 = std::env::var("ICON_ZOOM").ok().and_then(|z| z.parse().ok()).unwrap_or(8);
        let sizes = [19.0, 48.0];
        let cell = 60;
        let mut draw: Vec<Box<dyn Fn([f64; 2], f64) -> Vec<Icon>>> = vec![
            Box::new(|c, s| flag(c, s, CLOCK_TEXT, FIRST_FOOTFALL)),
            Box::new(|c, s| vec![dna(c, s, EXO_DNA)]),
            Box::new(|c, s| volcano(c, s, GEO_CONE, GEO_VOLCANO)),
            Box::new(|c, s| body(c, s * 0.45, FSS_ICON_ROCK, Core::Disc, false)),
            Box::new(|c, s| body(c, s * 0.45, FSS_ICON_ICE, Core::Disc, false)),
            Box::new(|c, s| body(c, s * 0.45, FSS_ICON_ICE, Core::Disc, true)),
            Box::new(|c, s| body(c, s * 0.45, FSS_ICON_GAS, Core::Disc, false)),
            Box::new(|c, s| body(c, s * 0.45, FSS_ICON_EARTH, Core::Disc, false)),
            Box::new(|c, s| body(c, s * 0.45, FSS_ICON_ICE, Core::Signal, false)),
            Box::new(|c, s| body(c, s * 0.45, FSS_ICON_ASTEROID, Core::Asteroids, false)),
        ];
        let stars = [
            StarShape::Dwarf(0.40),
            StarShape::Dwarf(0.32),
            StarShape::Dwarf(0.27),
            StarShape::Giant,
            StarShape::Brown,
            StarShape::Young,
            StarShape::WolfRayet,
            StarShape::Carbon,
            StarShape::White,
            StarShape::Neutron,
            StarShape::BlackHole,
            StarShape::Unknown,
        ];
        draw.extend(stars.into_iter().map(|k| Box::new(move |c, s| star(k, c, s, FSS_ICON_EARTH)) as Box<dyn Fn([f64; 2], f64) -> Vec<Icon>>));
        draw.extend(GENERA.iter().map(|g| Box::new(move |c, s| vec![genus(g, c, s, genus_rgb(g))]) as Box<dyn Fn([f64; 2], f64) -> Vec<Icon>>));
        let (w, h) = (cell * draw.len() as i32, cell * sizes.len() as i32);
        let mut pixels = vec![0xff05_060au32; (w * h) as usize];
        for (row, s) in sizes.iter().enumerate() {
            for (col, f) in draw.iter().enumerate() {
                let c = [(col as i32 * cell + cell / 2) as f64, (row as i32 * cell + cell / 2) as f64];
                for icon in f(c, *s) {
                    icon.paint_at(&mut pixels, w, h, 217, 0);
                }
            }
        }
        let (zw, zh) = (w * zoom, h * zoom);
        let mut rgb = Vec::with_capacity((zw * zh * 3) as usize);
        for y in 0..zh {
            for x in 0..zw {
                let p = pixels[((y / zoom) * w + x / zoom) as usize];
                rgb.extend([(p >> 16) as u8, (p >> 8) as u8, p as u8]);
            }
        }
        let file = std::fs::File::create(out).unwrap();
        let mut enc = png::Encoder::new(std::io::BufWriter::new(file), zw as u32, zh as u32);
        enc.set_color(png::ColorType::Rgb);
        enc.set_depth(png::BitDepth::Eight);
        enc.write_header().unwrap().write_image_data(&rgb).unwrap();
    }
}
