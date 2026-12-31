use std::sync::OnceLock;

use crate::route::dist;

const FILE: &str = "assets/engineers.csv";
const CSV: &str = include_str!("../assets/engineers.csv");
const FIELDS: usize = 8;

struct Engineer {
    module: &'static str,
    engineer: &'static str,
    system: &'static str,
    station: &'static str,
    pos: [f64; 3],
}

fn parse() -> Vec<Engineer> {
    CSV.lines()
        .skip(1)
        .filter(|l| !l.trim().is_empty())
        .map(|line| {
            let f: Vec<&str> = line.trim_end().split(',').collect();
            assert_eq!(f.len(), FIELDS, "{FILE}: {line}");
            let num = |s: &str| s.parse::<f64>().unwrap_or_else(|_| panic!("{FILE}: {line}"));
            Engineer { module: f[0], engineer: f[1], system: f[2], station: f[3], pos: [num(f[5]), num(f[6]), num(f[7])] }
        })
        .collect()
}

fn engineers() -> &'static [Engineer] {
    static ALL: OnceLock<Vec<Engineer>> = OnceLock::new();
    ALL.get_or_init(parse)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Workshop {
    pub engineer: &'static str,
    pub system: &'static str,
    pub station: &'static str,
    pub dist_ly: Option<f64>,
}

pub fn workshops(module: &str, pos: Option<[f64; 3]>) -> Vec<Workshop> {
    let mut all: Vec<Workshop> = engineers()
        .iter()
        .filter(|e| e.module == module)
        .map(|e| Workshop { engineer: e.engineer, system: e.system, station: e.station, dist_ly: pos.map(|p| dist(&e.pos, &p)) })
        .collect();
    all.sort_by(|a, b| a.dist_ly.partial_cmp(&b.dist_ly).unwrap_or(std::cmp::Ordering::Equal));
    all
}

#[cfg(test)]
pub fn graded_modules() -> std::collections::BTreeSet<&'static str> {
    engineers().iter().map(|e| e.module).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_module_lists_all_its_engineers_nearest_first() {
        let sol = workshops("Frame shift drive", Some([0.0, 0.0, 0.0]));
        assert_eq!(sol.len(), 3);
        assert_eq!((sol[0].engineer, sol[0].system), ("Felicity Farseer", "Deciat"));
        assert!(sol.windows(2).all(|w| w[0].dist_ly <= w[1].dist_ly));
        assert_eq!(workshops("Frame shift drive", Some([-9530.5, -910.28125, 19808.125]))[0].system, "Luchtaine");
        assert!(workshops("Frame shift drive", None).iter().all(|w| w.dist_ly.is_none()));
        assert!(workshops("Cargo rack", None).is_empty());
    }
}
