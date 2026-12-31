use crate::loadout::Part;
use crate::theme::{
    DSS_DART, DSS_WORLD, PART_BEAM, PART_BLAST, PART_CARGO, PART_DARK, PART_FUEL, PART_GUARDIAN, PART_HEAT, PART_LIFE, PART_MINE, PART_PLASMA,
    PART_POWER, PART_SCAN, PART_SHIELD, PART_STEEL, PART_THRUST, Rgb,
};
use crate::win::vector::{self, Icon, Shape, arc, spiky};

struct Pen {
    centre: [f64; 2],
    size: f64,
}

impl Pen {
    fn p(&self, x: f64, y: f64) -> [f64; 2] {
        [self.centre[0] + x * self.size, self.centre[1] + y * self.size]
    }

    fn w(&self, width: f64) -> f64 {
        (width * self.size).max(1.0)
    }

    fn line(&self, path: &[(f64, f64)], width: f64) -> Vec<Shape> {
        path.windows(2).map(|s| Shape::Line(self.p(s[0].0, s[0].1), self.p(s[1].0, s[1].1), self.w(width))).collect()
    }

    fn poly(&self, corners: &[(f64, f64)]) -> Shape {
        Shape::Polygon(corners.iter().map(|&(x, y)| self.p(x, y)).collect())
    }

    fn rect(&self, left: f64, top: f64, right: f64, bottom: f64) -> Shape {
        self.poly(&[(left, top), (right, top), (right, bottom), (left, bottom)])
    }

    fn disc(&self, x: f64, y: f64, r: f64) -> Shape {
        Shape::Disc(self.p(x, y), self.w(r))
    }

    fn ring(&self, x: f64, y: f64, r: f64, width: f64) -> Shape {
        Shape::Ring(self.p(x, y), r * self.size, self.w(width))
    }

    fn arc(&self, x: f64, y: f64, r: f64, (from, to): (f64, f64), width: f64) -> Vec<Shape> {
        arc(self.p(x, y), r * self.size, from, to, self.w(width))
    }

    fn star(&self, x: f64, y: f64, outer: f64, inner: f64, points: usize) -> Shape {
        spiky(self.p(x, y), outer * self.size, inner * self.size, points)
    }

    fn drop(&self, x: f64, y: f64, r: f64) -> Vec<Shape> {
        vec![self.disc(x, y, r), self.poly(&[(x, y - 2.1 * r), (x + 0.9 * r, y - 0.4 * r), (x - 0.9 * r, y - 0.4 * r)])]
    }

    fn bolt(&self, x: f64, y: f64, k: f64) -> Shape {
        self.poly(&[(0.06, -0.5), (-0.28, 0.08), (-0.03, 0.08), (-0.1, 0.5), (0.28, -0.12), (0.03, -0.12)].map(|(a, b)| (x + a * k, y + b * k)))
    }

    fn plus(&self, x: f64, y: f64, r: f64, width: f64) -> Vec<Shape> {
        [self.line(&[(x - r, y), (x + r, y)], width), self.line(&[(x, y - r), (x, y + r)], width)].concat()
    }

    fn wrench(&self, x: f64, y: f64, k: f64) -> Vec<Shape> {
        let mut v = self.line(&[(x - 0.36 * k, y + 0.36 * k), (x + 0.1 * k, y - 0.1 * k)], 0.17 * k);
        v.extend(self.arc(x + 0.22 * k, y - 0.22 * k, 0.17 * k, (90.0, 360.0), 0.13 * k));
        v
    }

    fn missile(&self, x: f64, y: f64, k: f64) -> Shape {
        let body = [(0.34, 0.0), (0.2, -0.09), (-0.14, -0.09), (-0.28, -0.2), (-0.28, 0.2), (-0.14, 0.09), (0.2, 0.09)];
        self.poly(&body.map(|(a, b)| (x + a * k, y + b * k)))
    }

    fn crate_box(&self, x: f64, y: f64, half: f64) -> Shape {
        self.rect(x - half, y - half, x + half, y + half)
    }

    fn plate(&self) -> Shape {
        self.poly(&[(-0.26, -0.44), (0.26, -0.44), (0.42, -0.24), (0.42, 0.24), (0.26, 0.44), (-0.26, 0.44), (-0.42, 0.24), (-0.42, -0.24)])
    }

    fn gun(&self, barrels: &[(f64, f64)], muzzle: f64) -> Vec<Shape> {
        let mut v = vec![self.rect(-0.48, -0.17, -0.18, 0.17), self.poly(&[(-0.42, 0.17), (-0.24, 0.17), (-0.18, 0.38), (-0.48, 0.38)])];
        v.extend(barrels.iter().map(|&(y, half)| self.rect(-0.2, y - half, muzzle, y + half)));
        v
    }

    fn scanner(&self) -> Vec<Shape> {
        let mut v = vec![self.poly(&[(-0.46, 0.44), (-0.32, 0.12), (-0.16, 0.12), (-0.02, 0.44)]), self.disc(-0.24, 0.04, 0.13)];
        v.extend(self.arc(-0.24, 0.04, 0.3, (10.0, 80.0), 0.07));
        v
    }

    fn drone(&self) -> Vec<Shape> {
        let mut v = vec![self.poly(&[(-0.34, -0.26), (0.0, -0.26), (0.1, -0.14), (0.0, -0.02), (-0.34, -0.02), (-0.44, -0.14)])];
        v.extend(self.line(&[(-0.3, -0.26), (-0.42, -0.44)], 0.07));
        v.extend(self.line(&[(-0.04, -0.26), (0.08, -0.44)], 0.07));
        v.extend(self.line(&[(-0.34, -0.02), (-0.42, 0.16)], 0.07));
        v
    }
}

fn on(rgb: Rgb, shapes: Vec<Shape>) -> Icon {
    Icon::new(shapes, rgb)
}

fn steel(shapes: Vec<Shape>) -> Icon {
    on(PART_STEEL, shapes)
}

fn dark(shapes: Vec<Shape>) -> Icon {
    on(PART_DARK, shapes)
}

fn limpet(d: &Pen, load: Vec<Icon>) -> Vec<Icon> {
    let mut v = vec![steel(d.drone()), on(PART_THRUST, vec![d.disc(-0.17, -0.14, 0.07)])];
    v.extend(load);
    v
}

fn scan(d: &Pen, target: Vec<Icon>) -> Vec<Icon> {
    let mut v = vec![steel(d.scanner())];
    v.extend(target);
    v
}

pub fn engineer(centre: [f64; 2], size: f64, rgb: Rgb) -> Vec<Icon> {
    let d = Pen { centre, size };
    let corner = |k: usize| {
        let (s, c) = (k as f64 * std::f64::consts::FRAC_PI_3).sin_cos();
        (0.46 * s, -0.46 * c)
    };
    let nut: Vec<(f64, f64)> = (0..=6).map(corner).collect();
    vec![on(rgb, [d.line(&nut, 0.09), vec![d.ring(0.0, 0.0, 0.16, 0.09)]].concat())]
}

pub fn copy(centre: [f64; 2], size: f64, rgb: Rgb) -> Vec<Icon> {
    let d = Pen { centre, size };
    let back = d.line(&[(-0.16, 0.2), (-0.4, 0.2), (-0.4, -0.44), (0.14, -0.44), (0.14, -0.26)], 0.1);
    let front = d.line(&[(-0.14, -0.2), (0.4, -0.2), (0.4, 0.44), (-0.14, 0.44), (-0.14, -0.2)], 0.1);
    vec![on(rgb, [back, front].concat())]
}

pub fn copied(centre: [f64; 2], size: f64) -> Vec<Icon> {
    let d = Pen { centre, size };
    vec![on(PART_LIFE, d.line(&[(-0.38, 0.04), (-0.1, 0.32), (0.4, -0.3)], 0.15))]
}

const DOME: (f64, f64) = (0.0, 180.0);

pub fn module(part: Part, centre: [f64; 2], size: f64) -> Vec<Icon> {
    let d = Pen { centre, size };
    match part {
        Part::PulseLaser => vec![steel(d.gun(&[(0.0, 0.07)], 0.04)), on(PART_BEAM, [(0.13, 0.16), (0.29, 0.32), (0.45, 0.46)].iter().flat_map(|&(a, b)| d.line(&[(a, 0.0), (b, 0.0)], 0.1)).collect())],
        Part::BurstLaser => vec![
            steel(d.gun(&[(0.0, 0.07)], 0.02)),
            on(PART_BEAM, [(0.1, 0.24, -0.16), (0.2, 0.34, 0.0), (0.3, 0.44, 0.16)].iter().flat_map(|&(a, b, y)| d.line(&[(a, y), (b, y)], 0.09)).collect()),
        ],
        Part::BeamLaser => vec![steel(d.gun(&[(0.0, 0.09)], 0.0)), on(PART_BEAM, vec![d.rect(0.0, -0.06, 0.5, 0.06)])],
        Part::MultiCannon => vec![steel(d.gun(&[(-0.13, 0.045), (0.0, 0.045), (0.13, 0.045)], 0.24)), on(PART_BLAST, [-0.13, 0.0, 0.13].iter().map(|&y| d.disc(0.38, y, 0.045)).collect())],
        Part::Cannon => vec![steel([d.gun(&[(0.0, 0.1)], 0.14), vec![d.rect(0.08, -0.16, 0.2, 0.16)]].concat()), on(PART_BLAST, vec![d.rect(0.28, -0.08, 0.38, 0.08), d.disc(0.39, 0.0, 0.08)])],
        Part::FragmentCannon => vec![
            steel([d.gun(&[(0.0, 0.09)], -0.04), vec![d.poly(&[(-0.06, -0.09), (0.08, -0.19), (0.08, 0.19), (-0.06, 0.09)])]].concat()),
            on(PART_BLAST, [(0.2, -0.1), (0.2, 0.1), (0.31, 0.0), (0.38, -0.2), (0.38, 0.2), (0.45, -0.07), (0.45, 0.08)].iter().map(|&(x, y)| d.disc(x, y, 0.045)).collect()),
        ],
        Part::RailGun => vec![steel(d.gun(&[(-0.12, 0.05), (0.12, 0.05)], 0.46)), on(PART_SHIELD, d.line(&[(-0.14, 0.0), (0.0, 0.04), (0.14, -0.04), (0.28, 0.04), (0.46, 0.0)], 0.06))],
        Part::Plasma => vec![steel(d.gun(&[(0.0, 0.12)], 0.02)), Icon { alpha: 0.4, ..on(PART_PLASMA, vec![d.disc(0.26, 0.0, 0.23)]) }, on(PART_PLASMA, vec![d.disc(0.26, 0.0, 0.14)])],
        Part::ShockCannon => vec![steel(d.gun(&[(0.0, 0.1)], 0.0)), on(PART_THRUST, [d.arc(0.0, 0.0, 0.16, (-50.0, 50.0), 0.07), d.arc(0.0, 0.0, 0.3, (-45.0, 45.0), 0.07), d.arc(0.0, 0.0, 0.44, (-40.0, 40.0), 0.07)].concat())],
        Part::Missile => vec![
            steel(vec![d.missile(0.1, -0.23, 0.9), d.missile(0.1, 0.23, 0.9)]),
            on(PART_BLAST, vec![d.poly(&[(-0.18, -0.3), (-0.46, -0.23), (-0.18, -0.16)]), d.poly(&[(-0.18, 0.16), (-0.46, 0.23), (-0.18, 0.3)])]),
        ],
        Part::Torpedo => vec![
            steel(vec![d.rect(-0.26, -0.15, 0.26, 0.15), d.disc(0.26, 0.0, 0.15), d.poly(&[(-0.2, -0.15), (-0.46, -0.3), (-0.46, 0.3), (-0.2, 0.15)])]),
            on(PART_BLAST, vec![d.rect(0.08, -0.15, 0.18, 0.15)]),
        ],
        Part::Mine => vec![steel(vec![d.star(0.0, 0.0, 0.48, 0.24, 8), d.disc(0.0, 0.0, 0.3)]), on(PART_BLAST, vec![d.disc(0.0, 0.0, 0.12)])],
        Part::Flak => vec![steel(d.gun(&[(0.0, 0.08)], -0.02)), on(PART_BLAST, vec![d.star(0.24, 0.0, 0.26, 0.1, 7)])],
        Part::MiningLaser => vec![steel(d.gun(&[(0.0, 0.07)], -0.06)), on(PART_MINE, vec![d.rect(-0.06, -0.045, 0.2, 0.045)]), on(PART_CARGO, vec![rock(&d, 0.32, 0.0, 0.18)])],
        Part::Abrasion => vec![
            steel(d.gun(&[(0.0, 0.07)], 0.0)),
            on(PART_CARGO, vec![d.poly(&[(0.5, -0.4), (0.28, -0.26), (0.2, 0.0), (0.28, 0.26), (0.5, 0.4)])]),
            on(PART_MINE, vec![d.disc(0.1, -0.16, 0.05), d.disc(0.12, 0.17, 0.05), d.disc(0.06, -0.32, 0.045), d.disc(0.07, 0.34, 0.045)]),
        ],
        Part::Seismic => vec![on(PART_CARGO, vec![rock(&d, 0.0, 0.0, 0.46)]), dark(d.line(&[(-0.08, -0.46), (0.08, -0.18), (-0.1, 0.06), (0.1, 0.44)], 0.08)), on(PART_MINE, vec![d.star(0.0, 0.0, 0.22, 0.09, 6)])],
        Part::SubSurface => vec![
            on(PART_CARGO, vec![d.rect(-0.48, 0.12, 0.48, 0.46)]),
            dark(vec![d.rect(-0.07, 0.12, 0.07, 0.26)]),
            steel(vec![d.poly(&[(0.0, 0.2), (-0.1, 0.04), (-0.1, -0.24), (-0.22, -0.42), (0.22, -0.42), (0.1, -0.24), (0.1, 0.04)])]),
            on(PART_MINE, vec![d.disc(0.0, 0.33, 0.07), d.disc(-0.28, 0.28, 0.05), d.disc(0.28, 0.32, 0.05)]),
        ],
        Part::HeatSink => vec![
            steel([vec![d.rect(-0.44, 0.22, 0.44, 0.4)], [-0.36, -0.12, 0.12, 0.36].iter().map(|&x| d.rect(x - 0.05, -0.06, x + 0.05, 0.24)).collect()].concat()),
            on(PART_HEAT, [-0.24, 0.0, 0.24].iter().flat_map(|&x| d.line(&[(x, -0.12), (x + 0.07, -0.22), (x - 0.05, -0.32), (x + 0.02, -0.44)], 0.07)).collect()),
        ],
        Part::Chaff => vec![
            steel(vec![d.poly(&[(-0.46, 0.46), (-0.46, 0.1), (-0.1, 0.46)])]),
            on(PART_BLAST, [(-0.2, 0.04, 0.05, -0.3), (0.0, 0.1, 0.24, -0.14), (0.04, 0.24, 0.36, 0.16), (0.2, -0.36, 0.26, -0.46), (0.36, -0.18, 0.46, -0.24), (-0.16, -0.24, -0.14, -0.4)].iter().flat_map(|&(a, b, x, y)| d.line(&[(a, b), (x, y)], 0.06)).collect()),
        ],
        Part::ShieldBooster => vec![on(PART_SHIELD, d.arc(0.0, 0.14, 0.44, DOME, 0.09)), steel([d.line(&[(-0.2, 0.12), (0.0, -0.08), (0.2, 0.12)], 0.1), d.line(&[(-0.2, 0.36), (0.0, 0.16), (0.2, 0.36)], 0.1)].concat())],
        Part::PointDefence => vec![
            steel([vec![d.rect(-0.46, 0.26, 0.06, 0.42), d.disc(-0.2, 0.18, 0.18)], d.line(&[(-0.2, 0.18), (0.08, -0.1)], 0.12)].concat()),
            on(PART_BLAST, vec![d.disc(0.18, -0.2, 0.05), d.disc(0.28, -0.3, 0.05), d.disc(0.38, -0.4, 0.05)]),
        ],
        Part::Countermeasure => vec![steel(vec![d.poly(&[(-0.2, 0.46), (0.0, -0.02), (0.2, 0.46)])]), on(PART_POWER, [vec![d.disc(0.0, -0.1, 0.09)], waves(&d, 0.0, -0.1, 0.24), waves(&d, 0.0, -0.1, 0.4)].concat())],
        Part::WarrantScanner => scan(&d, vec![on(PART_HEAT, [vec![d.ring(0.22, -0.2, 0.17, 0.06)], d.plus(0.22, -0.2, 0.26, 0.05)].concat())]),
        Part::CargoScanner => scan(&d, vec![on(PART_CARGO, vec![d.crate_box(0.24, -0.22, 0.2)]), dark([d.line(&[(0.04, -0.22), (0.44, -0.22)], 0.05), d.line(&[(0.24, -0.42), (0.24, -0.02)], 0.05)].concat())]),
        Part::WakeScanner => scan(&d, vec![on(PART_THRUST, [-0.36, -0.2, -0.04].iter().flat_map(|&y| d.line(&[(0.02, y), (0.13, y - 0.07), (0.25, y), (0.36, y + 0.07), (0.47, y)], 0.06)).collect())]),
        Part::PulseWave => scan(&d, vec![on(PART_MINE, vec![d.disc(0.22, -0.2, 0.06), d.ring(0.22, -0.2, 0.15, 0.05), d.ring(0.22, -0.2, 0.25, 0.05)])]),
        Part::XenoScanner => scan(&d, vec![on(PART_LIFE, (0..8).flat_map(|k| {
            let (s, c) = (k as f64 * std::f64::consts::FRAC_PI_4).sin_cos();
            d.line(&[(0.22 + 0.06 * c, -0.2 + 0.06 * s), (0.22 + 0.26 * c, -0.2 + 0.26 * s)], 0.07)
        }).collect())]),
        Part::CausticSink => vec![steel(vec![d.poly(&[(-0.4, 0.02), (0.4, 0.02), (0.28, 0.46), (-0.28, 0.46)])]), on(PART_LIFE, [d.drop(0.0, -0.18, 0.14), d.drop(-0.28, -0.12, 0.08), d.drop(0.28, -0.12, 0.08)].concat())],
        Part::FieldNeutraliser => vec![on(PART_SHIELD, vec![d.ring(0.0, 0.0, 0.41, 0.09)]), on(PART_POWER, vec![d.bolt(0.0, 0.0, 0.62)]), steel(d.line(&[(-0.29, 0.29), (0.29, -0.29)], 0.09))],
        Part::Jammer => vec![steel(d.scanner()), on(PART_HEAT, [d.line(&[(0.04, -0.4), (0.42, -0.02)], 0.1), d.line(&[(0.42, -0.4), (0.04, -0.02)], 0.1)].concat())],
        Part::Armour => vec![steel(vec![d.plate()]), dark([d.line(&[(-0.42, 0.0), (0.42, 0.0)], 0.05), d.line(&[(0.0, -0.44), (0.0, 0.44)], 0.05), [(-0.22, -0.24), (0.22, -0.24), (-0.22, 0.24), (0.22, 0.24)].iter().map(|&(x, y)| d.disc(x, y, 0.055)).collect()].concat())],
        Part::HullReinforcement => vec![steel(vec![d.plate()]), dark(d.plus(0.0, 0.0, 0.28, 0.22)), on(PART_LIFE, d.plus(0.0, 0.0, 0.25, 0.14))],
        Part::ModuleReinforcement => vec![
            steel([d.line(&[(-0.44, -0.22), (-0.44, -0.44), (-0.22, -0.44)], 0.09), d.line(&[(0.22, -0.44), (0.44, -0.44), (0.44, -0.22)], 0.09), d.line(&[(0.44, 0.22), (0.44, 0.44), (0.22, 0.44)], 0.09), d.line(&[(-0.22, 0.44), (-0.44, 0.44), (-0.44, 0.22)], 0.09), vec![d.crate_box(0.0, 0.0, 0.3)]].concat()),
            dark(d.plus(0.0, 0.0, 0.22, 0.18)),
            on(PART_LIFE, d.plus(0.0, 0.0, 0.2, 0.11)),
        ],
        Part::PowerPlant => vec![steel(vec![Shape::Polygon((0..6).map(|k| { let (s, c) = (k as f64 * std::f64::consts::FRAC_PI_3).sin_cos(); d.p(0.48 * c, 0.48 * s) }).collect())]), dark(vec![d.disc(0.0, 0.0, 0.33)]), on(PART_POWER, vec![d.bolt(0.0, 0.0, 0.6)])],
        Part::Thrusters => vec![
            steel(vec![d.rect(-0.48, -0.16, -0.3, 0.16), d.poly(&[(-0.32, -0.12), (0.0, -0.32), (0.0, 0.32), (-0.32, 0.12)])]),
            Icon { alpha: 0.55, ..on(PART_THRUST, vec![d.poly(&[(0.04, -0.28), (0.5, 0.0), (0.04, 0.28)])]) },
            on(PART_THRUST, vec![d.poly(&[(0.04, -0.14), (0.34, 0.0), (0.04, 0.14)])]),
        ],
        Part::FrameShiftDrive => vec![on(PART_THRUST, d.line(&[(-0.48, 0.0), (0.48, 0.0)], 0.13)), steel([(-0.26, 0.26), (0.0, 0.42), (0.26, 0.26)].iter().map(|&(x, h)| d.poly(&[(x - 0.07, -h), (x + 0.07, -h), (x + 0.07, h), (x - 0.07, h)])).collect()), on(PART_THRUST, vec![d.disc(0.0, 0.0, 0.13)])],
        Part::FsdBooster => vec![on(PART_GUARDIAN, [-0.36, -0.1, 0.16].iter().flat_map(|&x| d.line(&[(x, -0.3), (x + 0.26, 0.0), (x, 0.3)], 0.12)).collect())],
        Part::LifeSupport => vec![
            steel([-0.21, 0.21].iter().flat_map(|&x| vec![d.disc(x, -0.18, 0.16), d.rect(x - 0.16, -0.18, x + 0.16, 0.44), d.rect(x - 0.05, -0.46, x + 0.05, -0.3)]).chain(d.line(&[(-0.21, -0.43), (0.21, -0.43)], 0.07)).collect()),
            on(PART_LIFE, vec![d.rect(-0.37, 0.02, -0.05, 0.18), d.rect(0.05, 0.02, 0.37, 0.18)]),
        ],
        Part::Distributor => vec![
            steel(vec![d.rect(-0.46, 0.32, 0.46, 0.44), d.rect(-0.4, -0.44, -0.16, 0.28), d.rect(-0.12, -0.44, 0.12, 0.28), d.rect(0.16, -0.44, 0.4, 0.28)]),
            dark(vec![d.rect(-0.35, -0.39, -0.21, 0.23), d.rect(-0.07, -0.39, 0.07, 0.23), d.rect(0.21, -0.39, 0.35, 0.23)]),
            on(PART_POWER, vec![d.rect(-0.35, -0.08, -0.21, 0.23), d.rect(-0.07, -0.34, 0.07, 0.23), d.rect(0.21, 0.04, 0.35, 0.23)]),
        ],
        Part::Sensors => vec![steel(vec![d.ring(0.0, 0.0, 0.42, 0.09)]), on(PART_SCAN, [vec![d.poly(&[(0.0, 0.0), (0.0, -0.36), (0.24, -0.27), (0.35, -0.08)]), d.disc(-0.18, 0.1, 0.06), d.disc(0.12, 0.22, 0.05)], d.line(&[(0.0, 0.0), (0.0, -0.36)], 0.05)].concat())],
        Part::DiscoveryScanner => vec![steel(vec![d.disc(0.0, 0.0, 0.1), d.poly(&[(-0.1, 0.1), (0.1, 0.1), (0.2, 0.46), (-0.2, 0.46)])]), on(PART_SCAN, [waves(&d, 0.0, 0.0, 0.24), waves(&d, 0.0, 0.0, 0.42)].concat())],
        Part::FuelTank => vec![steel(vec![d.rect(-0.3, -0.27, 0.3, 0.27), d.disc(-0.24, 0.0, 0.25), d.disc(0.24, 0.0, 0.25), d.rect(-0.07, -0.4, 0.07, -0.25)]), dark(d.drop(0.0, 0.08, 0.17)), on(PART_FUEL, d.drop(0.0, 0.08, 0.13))],
        Part::FuelScoop => vec![
            on(PART_FUEL, [vec![d.disc(-0.32, 0.0, 0.17)], [-0.16, 0.0, 0.16].iter().flat_map(|&y| d.line(&[(-0.08, y * 1.5), (0.08, y * 0.9)], 0.06)).collect()].concat()),
            steel(vec![d.poly(&[(0.06, -0.42), (0.18, -0.42), (0.3, -0.1), (0.48, -0.1), (0.48, 0.1), (0.3, 0.1), (0.18, 0.42), (0.06, 0.42), (0.16, 0.0)])]),
        ],
        Part::ShieldGenerator => vec![on(PART_SHIELD, [d.arc(0.0, 0.2, 0.43, DOME, 0.09), d.arc(0.0, 0.2, 0.26, DOME, 0.07)].concat()), steel(vec![d.poly(&[(-0.46, 0.26), (0.46, 0.26), (0.34, 0.42), (-0.34, 0.42)]), d.disc(0.0, 0.18, 0.1)])],
        Part::ShieldCells => vec![steel(vec![d.rect(-0.46, -0.24, 0.38, 0.24), d.rect(0.38, -0.1, 0.48, 0.1)]), dark(vec![d.rect(-0.39, -0.17, 0.31, 0.17)]), on(PART_SHIELD, [-0.35, -0.12, 0.11].iter().map(|&x| d.rect(x, -0.12, x + 0.16, 0.12)).collect())],
        Part::ShieldReinforcement => vec![on(PART_SHIELD, d.arc(0.0, 0.2, 0.43, DOME, 0.09)), on(PART_GUARDIAN, d.plus(0.0, 0.1, 0.2, 0.12)), steel(vec![d.rect(-0.46, 0.34, 0.46, 0.44)])],
        Part::FieldMaintenance => vec![steel(d.wrench(0.0, 0.0, 1.15)), on(PART_LIFE, d.plus(0.26, 0.28, 0.15, 0.1))],
        Part::CargoRack => vec![
            on(PART_CARGO, vec![d.rect(-0.44, -0.02, -0.02, 0.42), d.rect(0.02, -0.02, 0.44, 0.42), d.rect(-0.21, -0.46, 0.21, -0.06)]),
            dark([d.line(&[(-0.36, 0.12), (-0.1, 0.12)], 0.06), d.line(&[(0.1, 0.12), (0.36, 0.12)], 0.06), d.line(&[(-0.13, -0.32), (0.13, -0.32)], 0.06)].concat()),
        ],
        Part::CargoHatch => vec![steel([d.line(&[(-0.44, -0.12), (-0.44, -0.4), (0.44, -0.4), (0.44, -0.12)], 0.1), d.line(&[(-0.4, -0.08), (-0.2, 0.18)], 0.09), d.line(&[(0.4, -0.08), (0.2, 0.18)], 0.09)].concat()), on(PART_CARGO, vec![d.crate_box(0.0, 0.28, 0.17)])],
        Part::Refinery => vec![steel(vec![d.poly(&[(-0.44, -0.44), (0.44, -0.44), (0.12, 0.02), (0.12, 0.14), (-0.12, 0.14), (-0.12, 0.02)])]), on(PART_MINE, vec![d.poly(&[(-0.2, 0.24), (0.2, 0.24), (0.32, 0.46), (-0.32, 0.46)])]), on(PART_CARGO, vec![d.disc(-0.14, -0.28, 0.08), d.disc(0.12, -0.3, 0.09)])],
        Part::VehicleHangar => vec![
            steel(vec![d.poly(&[(-0.46, 0.1), (-0.4, -0.06), (-0.14, -0.1), (0.0, -0.3), (0.26, -0.3), (0.34, -0.06), (0.46, 0.0), (0.46, 0.14), (-0.46, 0.14)])]),
            on(PART_SHIELD, vec![d.poly(&[(-0.03, -0.1), (0.06, -0.23), (0.2, -0.23), (0.25, -0.1)])]),
            on(PART_CARGO, vec![d.disc(-0.32, 0.24, 0.14), d.disc(0.0, 0.24, 0.14), d.disc(0.32, 0.24, 0.14)]),
        ],
        Part::FighterHangar => vec![
            steel([d.line(&[(-0.28, -0.44), (-0.46, -0.44), (-0.46, 0.44), (-0.28, 0.44)], 0.08), d.line(&[(0.28, -0.44), (0.46, -0.44), (0.46, 0.44), (0.28, 0.44)], 0.08)].concat()),
            on(PART_SHIELD, vec![d.poly(&[(0.0, -0.36), (0.09, 0.0), (0.32, 0.24), (0.32, 0.32), (0.0, 0.22), (-0.32, 0.32), (-0.32, 0.24), (-0.09, 0.0)])]),
        ],
        Part::Cabin => vec![on(PART_LIFE, vec![d.disc(-0.06, -0.3, 0.13), d.poly(&[(-0.2, -0.13), (0.06, -0.13), (0.1, 0.1), (0.3, 0.1), (0.3, 0.22), (-0.2, 0.22)])]), steel([d.line(&[(-0.32, -0.3), (-0.28, 0.31), (0.34, 0.31)], 0.1), d.line(&[(0.02, 0.31), (0.02, 0.46)], 0.1), d.line(&[(-0.2, 0.46), (0.24, 0.46)], 0.07)].concat())],
        Part::Collector => limpet(&d, vec![on(PART_CARGO, vec![d.crate_box(0.26, 0.26, 0.19)]), dark(d.line(&[(0.26, 0.08), (0.26, 0.45)], 0.05))]),
        Part::Prospector => limpet(&d, vec![on(PART_CARGO, vec![rock(&d, 0.22, 0.24, 0.24)]), on(PART_MINE, vec![d.star(0.22, 0.24, 0.13, 0.05, 4)])]),
        Part::RepairLimpet => limpet(&d, vec![on(PART_LIFE, d.wrench(0.22, 0.24, 0.62))]),
        Part::FuelLimpet => limpet(&d, vec![on(PART_FUEL, d.drop(0.24, 0.28, 0.18))]),
        Part::HatchBreaker => limpet(&d, vec![on(PART_HEAT, [d.line(&[(0.04, 0.12), (0.04, 0.44), (0.44, 0.44), (0.44, 0.12)], 0.07), vec![d.star(0.24, 0.16, 0.19, 0.08, 6)]].concat())]),
        Part::Decontamination => limpet(&d, vec![on(PART_LIFE, [d.drop(0.24, 0.28, 0.18), vec![]].concat()), dark(d.line(&[(0.1, 0.4), (0.38, 0.1)], 0.07))]),
        Part::ReconLimpet => limpet(&d, vec![on(PART_SCAN, vec![d.poly(&[(0.0, 0.26), (0.12, 0.12), (0.36, 0.12), (0.48, 0.26), (0.36, 0.4), (0.12, 0.4)])]), dark(vec![d.disc(0.24, 0.26, 0.09)])]),
        Part::ResearchLimpet => limpet(&d, vec![on(PART_LIFE, vec![d.poly(&[(0.18, 0.02), (0.3, 0.02), (0.3, 0.16), (0.46, 0.46), (0.02, 0.46), (0.18, 0.16)])]), dark(vec![d.rect(0.2, 0.06, 0.28, 0.2)])]),
        Part::MultiLimpet => limpet(&d, vec![on(PART_CARGO, vec![d.crate_box(0.08, 0.34, 0.1)]), on(PART_FUEL, vec![d.disc(0.34, 0.34, 0.11)]), on(PART_LIFE, d.plus(0.28, 0.08, 0.12, 0.09))]),
        Part::Interdictor => vec![
            on(PART_HEAT, [(0.0, -1.0), (1.0, 0.0), (0.0, 1.0), (-1.0, 0.0)].iter().map(|&(x, y)| d.poly(&[(x * 0.18, y * 0.18), (x * 0.48 - y * 0.15, y * 0.48 + x * 0.15), (x * 0.48 + y * 0.15, y * 0.48 - x * 0.15)])).collect()),
            steel(vec![d.ring(0.0, 0.0, 0.32, 0.07), d.disc(0.0, 0.0, 0.1)]),
        ],
        Part::SurfaceScanner => vector::probe(centre, size, DSS_WORLD, DSS_DART),
        Part::DockingComputer => vec![steel(vec![d.poly(&[(-0.24, 0.14), (0.24, 0.14), (0.48, 0.44), (-0.48, 0.44)])]), dark(vec![d.poly(&[(-0.17, 0.21), (0.17, 0.21), (0.3, 0.37), (-0.3, 0.37)])]), on(PART_SCAN, [vec![d.rect(-0.07, -0.46, 0.07, -0.18), d.poly(&[(-0.2, -0.2), (0.2, -0.2), (0.0, 0.06)])], d.line(&[(-0.1, 0.29), (0.1, 0.29)], 0.06)].concat())],
        Part::SupercruiseAssist => vec![steel([d.arc(0.12, -0.08, 0.32, (20.0, 160.0), 0.08), d.arc(0.12, -0.08, 0.32, (200.0, 340.0), 0.08)].concat()), on(PART_SCAN, [vec![d.disc(0.12, -0.08, 0.1)], d.line(&[(-0.48, 0.44), (-0.12, 0.13)], 0.09)].concat())],
        Part::ApproachSuite => vec![on(PART_CARGO, vec![d.poly(&[(-0.5, 0.46), (-0.5, 0.3), (-0.3, 0.18), (0.0, 0.13), (0.3, 0.18), (0.5, 0.3), (0.5, 0.46)])]), steel(vec![d.poly(&[(0.3, 0.04), (-0.22, -0.04), (-0.1, -0.14), (-0.06, -0.38)])]), on(PART_THRUST, d.line(&[(-0.44, -0.44), (-0.18, -0.2)], 0.08))],
        Part::Stabiliser => vec![steel(vec![d.ring(0.0, 0.0, 0.42, 0.08)]), on(PART_POWER, [d.line(&[(-0.42, 0.0), (-0.16, 0.0)], 0.09), d.line(&[(0.16, 0.0), (0.42, 0.0)], 0.09), vec![d.disc(0.0, 0.0, 0.13)]].concat()), steel([d.line(&[(0.0, -0.42), (0.0, -0.2)], 0.08), d.line(&[(0.0, 0.2), (0.0, 0.42)], 0.08)].concat())],
        Part::Other => vec![steel(vec![d.rect(-0.34, -0.34, 0.34, 0.34)]), dark(vec![d.rect(-0.22, -0.22, 0.22, 0.22)]), steel([-0.2, 0.0, 0.2].iter().flat_map(|&t| [d.line(&[(t, -0.46), (t, -0.34)], 0.07), d.line(&[(t, 0.34), (t, 0.46)], 0.07)].concat()).collect())],
    }
}

fn waves(d: &Pen, x: f64, y: f64, r: f64) -> Vec<Shape> {
    [d.arc(x, y, r, (-40.0, 40.0), 0.06), d.arc(x, y, r, (140.0, 220.0), 0.06)].concat()
}

fn rock(d: &Pen, x: f64, y: f64, r: f64) -> Shape {
    const JAG: [f64; 7] = [1.0, 0.86, 1.04, 0.9, 1.0, 0.82, 1.05];
    Shape::Polygon(
        JAG.iter()
            .enumerate()
            .map(|(k, j)| {
                let (s, c) = (k as f64 * std::f64::consts::TAU / JAG.len() as f64 + 0.3).sin_cos();
                d.p(x + r * j * c, y + r * j * s)
            })
            .collect(),
    )
}
