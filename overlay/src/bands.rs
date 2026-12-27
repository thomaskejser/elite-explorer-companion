#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Air {
    Ammonia,
    Argon,
    CarbonDioxide,
    EarthLike,
    Helium,
    Metallic,
    Methane,
    Neon,
    Nitrogen,
    Oxygen,
    Silicate,
    SulphurDioxide,
    Water,
}

const AIR_WORDS: [(&str, Air); 14] = [
    ("earth", Air::EarthLike),
    ("ammonia", Air::Ammonia),
    ("sulphur", Air::SulphurDioxide),
    ("sulfur", Air::SulphurDioxide),
    ("carbon", Air::CarbonDioxide),
    ("silicate", Air::Silicate),
    ("metallic", Air::Metallic),
    ("argon", Air::Argon),
    ("helium", Air::Helium),
    ("methane", Air::Methane),
    ("neon", Air::Neon),
    ("nitrogen", Air::Nitrogen),
    ("oxygen", Air::Oxygen),
    ("water", Air::Water),
];

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Look {
    pub air: Option<Air>,
    pub ringed: bool,
}

impl Look {
    pub fn of(family: Family, atmosphere: Option<&str>, ringed: bool) -> Look {
        let named = atmosphere.map(str::to_lowercase).and_then(|a| AIR_WORDS.iter().find(|(word, _)| a.contains(word)).map(|(_, air)| *air));
        let air = match family {
            Family::Gas => None,
            Family::EarthLike => Some(Air::EarthLike),
            _ => named,
        };
        Look { air, ringed }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Family {
    Signal,
    Asteroid,
    Rock,
    HighMetal,
    MetalRich,
    RockyIce,
    Ice,
    EarthLike,
    Ammonia,
    Water,
    Gas,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Range {
    pub label: &'static str,
    pub lo: f64,
    pub hi: f64,
    pub family: Family,
}

const fn range(label: &'static str, lo: f64, hi: f64, family: Family) -> Range {
    Range { label, lo, hi, family }
}

pub const RANGES: [Range; 20] = [
    range("Signal", 0.0, 0.080, Family::Signal),
    range("Concentrated signal", 0.098, 0.285, Family::Signal),
    range("Belt", 0.314, 0.358, Family::Asteroid),
    range("MR", 0.359, 0.382, Family::Rock),
    range("HMC", 0.385, 0.417, Family::Rock),
    range("Rock", 0.420, 0.452, Family::Rock),
    range("Icy", 0.453, 0.486, Family::Ice),
    range("R-I", 0.486, 0.521, Family::Ice),
    range("ELW", 0.522, 0.547, Family::EarthLike),
    range("AW", 0.548, 0.579, Family::Ammonia),
    range("WW", 0.582, 0.614, Family::Water),
    range("WG", 0.615, 0.626, Family::Gas),
    range("WL", 0.676, 0.707, Family::Gas),
    range("AL", 0.712, 0.734, Family::Gas),
    range("I", 0.738, 0.761, Family::Gas),
    range("II", 0.770, 0.793, Family::Gas),
    range("III", 0.797, 0.831, Family::Gas),
    range("IV", 0.836, 0.866, Family::Gas),
    range("V", 0.870, 0.898, Family::Gas),
    range("He", 0.908, 0.931, Family::Gas),
];

const BELOW_CENTRE: f64 = 0.3973;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bar {
    pub left: f64,
    pub line: f64,
    pub length: f64,
}

pub fn length(game_h: i32, width_permille: u32) -> f64 {
    game_h as f64 * f64::from(width_permille) / 1000.0
}

pub fn bar((x, y): (i32, i32), (w, h): (i32, i32), width_permille: u32) -> Bar {
    let length = length(h, width_permille);
    Bar {
        left: x as f64 + (w as f64 - length) / 2.0,
        line: y as f64 + h as f64 / 2.0 + BELOW_CENTRE * length,
        length,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ranges_run_from_low_to_high_without_overlapping() {
        assert!(RANGES.iter().all(|r| r.lo < r.hi && r.hi <= 1.0));
        assert!(RANGES.windows(2).all(|w| w[0].hi <= w[1].lo));
    }

    #[test]
    fn the_default_width_lies_on_the_bar_the_game_draws() {
        let b = bar((0, 0), (5120, 1440), crate::prefs::DEFAULT.fss_width);
        assert!((b.length - 988.0).abs() < 2.0 && (b.left - 2066.0).abs() < 2.0 && (b.line - 1112.0).abs() < 2.0, "{b:?}");
    }

    #[test]
    fn a_wider_bar_stays_centred_and_sits_lower() {
        let (narrow, wide) = (bar((100, 50), (2560, 1440), 500), bar((100, 50), (2560, 1440), 740));
        assert!((narrow.left + narrow.length / 2.0 - 1380.0).abs() < 1e-9);
        assert!((wide.left + wide.length / 2.0 - 1380.0).abs() < 1e-9);
        assert!(wide.line > narrow.line);
    }
}
