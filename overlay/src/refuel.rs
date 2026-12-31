use crate::game_api::navroute::Hop;
use crate::jump::scoopable;
use crate::kinds;
use crate::route::dist;
use crate::ship::Drive;

const WHITE_DWARF_BOOST: f64 = 1.5;
const FULL: f64 = 0.98;

#[derive(Clone, Debug, PartialEq)]
pub enum Refuel {
    Here { system: String },
    Ahead { system: String, jumps: usize },
    Dry { jumps: usize },
}

impl Refuel {
    pub fn system(&self) -> Option<&str> {
        match self {
            Refuel::Here { system } | Refuel::Ahead { system, .. } => Some(system),
            Refuel::Dry { .. } => None,
        }
    }

    pub fn text(&self) -> String {
        let count = |n: &usize| if *n == 1 { "1 jump".to_string() } else { format!("{n} jumps") };
        match self {
            Refuel::Here { .. } => "Refuel here".to_string(),
            Refuel::Ahead { system, jumps } => format!("Refuel at {system}, {}", count(jumps)),
            Refuel::Dry { jumps } => format!("Fuel for {}, no fuel star before then", count(jumps)),
        }
    }
}

fn supercharge(class: Option<&str>, neutron: f64) -> f64 {
    match class.and_then(kinds::key_of_class) {
        Some("NEUTRON") => neutron,
        Some("WHT DWRF") => WHITE_DWARF_BOOST,
        _ => 1.0,
    }
}

fn runs_dry(drive: &Drive, neutron: f64, fuel: f64, cargo: f64, ahead: &[Hop], spare: f64) -> Option<usize> {
    let mut tank = fuel;
    for (i, leg) in ahead.windows(2).enumerate() {
        let ly = dist(&leg[0].xyz()?, &leg[1].xyz()?);
        let boost = if ly > drive.range(tank, cargo) { supercharge(leg[0].star_class.as_deref(), neutron) } else { 1.0 };
        tank -= drive.burn(ly, tank, cargo, boost);
        if tank < spare {
            return Some(i);
        }
    }
    None
}

pub fn plan(drive: &Drive, neutron: f64, fuel: f64, cargo: f64, route: &[Hop], here: &str) -> Option<Refuel> {
    let ahead = &route[route.iter().position(|h| h.system == here)?..];
    let stop = |dry: usize| (0..=dry).rev().find(|&i| scoopable(ahead[i].star_class.as_deref()));
    let dry = runs_dry(drive, neutron, fuel, cargo, ahead, drive.max_fuel)?;
    match stop(dry) {
        Some(jumps) if jumps > 0 => Some(Refuel::Ahead { system: ahead[jumps].system.clone(), jumps }),
        Some(_) if fuel < FULL * drive.tank => Some(Refuel::Here { system: here.to_string() }),
        _ => runs_dry(drive, neutron, fuel, cargo, ahead, 0.0).map(|jumps| Refuel::Dry { jumps }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DRIVE: Drive = Drive { mul: 0.013, power: 2.45, max_fuel: 5.2, optmass: 1600.0, unladen: 400.0, boost: 10.5, reserve: 0.5, tank: 32.0 };

    fn route(classes: &str, ly: f64) -> Vec<Hop> {
        let hop = |(i, c): (usize, char)| Hop { system: format!("S{i}"), star_class: Some(c.to_string()), x: Some(i as f64 * ly), y: Some(0.0), z: Some(0.0), id64: None };
        classes.chars().enumerate().map(hop).collect()
    }

    fn on(classes: &str, fuel: f64, here: &str) -> Option<Refuel> {
        plan(&DRIVE, 4.0, fuel, 0.0, &route(classes, 45.0), here)
    }

    #[test]
    fn the_burn_at_full_range_is_the_drives_maximum_and_a_boost_makes_it_cheaper() {
        let range = DRIVE.range(32.0, 0.0);
        assert!((DRIVE.burn(range, 32.0, 0.0, 1.0) - 5.2).abs() < 1e-9);
        assert!((DRIVE.burn(range * 4.0, 32.0, 0.0, 4.0) - 5.2).abs() < 1e-9);
        assert!(DRIVE.burn(range / 2.0, 32.0, 0.0, 1.0) < 5.2 / 4.0);
    }

    #[test]
    fn a_route_the_tank_can_finish_needs_no_stop() {
        assert_eq!(on("KTTT", 32.0, "S0"), None);
        assert_eq!(on("KKKK", 32.0, "S3"), None);
        assert_eq!(on("KKKK", 32.0, "elsewhere"), None);
    }

    #[test]
    fn the_stop_is_the_last_fuel_star_before_the_tank_runs_low() {
        let long = "KKTKTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTT";
        assert_eq!(on(long, 32.0, "S0"), Some(Refuel::Ahead { system: "S3".into(), jumps: 3 }));
        assert_eq!(on(long, 20.0, "S3"), Some(Refuel::Here { system: "S3".into() }));
        assert_eq!(on(long, 20.0, "S3").unwrap().text(), "Refuel here");
        assert_eq!(on(long, 32.0, "S2").unwrap().text(), "Refuel at S3, 1 jump");
    }

    #[test]
    fn a_stretch_without_a_fuel_star_says_how_far_the_fuel_lasts() {
        let Some(Refuel::Dry { jumps }) = on("TTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTT", 20.0, "S0") else { panic!("the tank lasts") };
        assert!((1..35).contains(&jumps));
        assert_eq!(on("KTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTT", 32.0, "S0").unwrap().system(), None);
    }

    #[test]
    fn a_long_leg_from_a_neutron_star_is_flown_supercharged() {
        let burnt = |class: &str| {
            let hops = [&route(class, 200.0)[0], &route("KT", 200.0)[1]].map(Clone::clone);
            runs_dry(&DRIVE, 4.0, 10.0, 0.0, &hops, 5.2)
        };
        assert_eq!(burnt("N"), None);
        assert_eq!(burnt("K"), Some(0));
    }
}
