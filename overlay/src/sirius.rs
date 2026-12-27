use std::sync::OnceLock;

use crate::route::dist;
use crate::row::{ROW_SERVICE, Row};

const CSV: &str = include_str!("../assets/sirius_brokers.csv");
const FIELDS: usize = 6;
const LABEL: &str = "SIR TECH";
const KIND: &str = "Sirius tech broker";
const RANK: i64 = 7;

struct Broker {
    system: String,
    station: String,
    pos: [f64; 3],
}

fn parse() -> Vec<Broker> {
    CSV.lines()
        .skip(1)
        .filter(|l| !l.trim().is_empty())
        .map(|line| {
            let f: Vec<&str> = line.trim_end().split(',').collect();
            assert_eq!(f.len(), FIELDS, "assets/sirius_brokers.csv: {line}");
            let num = |s: &str| s.parse::<f64>().unwrap_or_else(|_| panic!("assets/sirius_brokers.csv: {line}"));
            Broker {
                system: f[0].to_string(),
                station: f[1].to_string(),
                pos: [num(f[3]), num(f[4]), num(f[5])],
            }
        })
        .collect()
}

fn brokers() -> &'static [Broker] {
    static ALL: OnceLock<Vec<Broker>> = OnceLock::new();
    ALL.get_or_init(parse)
}

pub fn nearest(pos: [f64; 3]) -> Option<Row> {
    let from = |b: &Broker| dist(&b.pos, &pos);
    brokers().iter().min_by(|a, b| from(a).total_cmp(&from(b))).map(|b| Row {
        rank: Some(RANK),
        system: Some(b.system.clone()),
        type_label: Some(LABEL.into()),
        detail: Some(KIND.into()),
        wide_text: Some(b.station.clone()),
        dist_ly: Some(from(b)),
        row_grp: Some(ROW_SERVICE),
        x: Some(b.pos[0]),
        y: Some(b.pos[1]),
        z: Some(b.pos[2]),
        ..Row::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nearest_to_sol_is_luytens_star() {
        assert_eq!(brokers().len(), 7);
        assert_eq!(nearest([0.0, 0.0, 0.0]).unwrap().system.unwrap(), "Luyten's Star");
        assert_eq!(nearest([360.0, -380.0, -710.0]).unwrap().system.unwrap(), "Siniang");
    }
}
