use std::path::Path;
use std::time::SystemTime;

use serde_json::Value;

use super::{read_changed, str_field};

const FILE: &str = "Status.json";

pub const GUI_COCKPIT: u64 = 0;
pub const GUI_STATION: u64 = 5;
pub const GUI_GALAXY_MAP: u64 = 6;
pub const GUI_SYSTEM_MAP: u64 = 7;
pub const GUI_FSS: u64 = 9;
pub const GUI_DSS: u64 = 10;

#[derive(Clone, Copy, Debug)]
pub enum Flag {
    ShieldsUp = 3,
    Supercruise = 4,
    CargoScoopDeployed = 9,
    FsdCharging = 17,
    HasLatLong = 21,
    InMainShip = 24,
    FsdJump = 30,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Fuel {
    pub main: f64,
    pub reservoir: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Status {
    flags: u64,
    pub gui_focus: u64,
    pub fuel: Option<Fuel>,
    pub cargo: f64,
    pub destination: Option<String>,
    pub destination_body: Option<(i64, i64)>,
    pub body: Option<String>,
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
    pub heading: Option<f64>,
    pub planet_radius: Option<f64>,
}

impl Status {
    pub fn of(e: &Value) -> Status {
        let whole = |key: &str| e.get(key).and_then(Value::as_u64).unwrap_or(0);
        let num = |key: &str| e.get(key).and_then(Value::as_f64);
        let fuel = |key: &str| e.get("Fuel")?.get(key)?.as_f64();
        Status {
            flags: whole("Flags"),
            gui_focus: whole("GuiFocus"),
            fuel: fuel("FuelMain").map(|main| Fuel { main, reservoir: fuel("FuelReservoir").unwrap_or(0.0) }),
            cargo: num("Cargo").unwrap_or(0.0),
            destination: e.get("Destination").and_then(|d| str_field(d, "Name")).map(String::from),
            destination_body: e.get("Destination").and_then(|d| Some((d.get("System")?.as_i64()?, d.get("Body")?.as_i64()?))),
            body: str_field(e, "BodyName").map(String::from),
            latitude: num("Latitude"),
            longitude: num("Longitude"),
            heading: num("Heading"),
            planet_radius: num("PlanetRadius"),
        }
    }

    pub fn has(&self, flag: Flag) -> bool {
        self.flags >> flag as u32 & 1 == 1
    }
}

pub fn read(dir: &Path, last: &mut Option<SystemTime>) -> Option<Status> {
    read_changed(&dir.join(FILE), last).map(|e| Status::of(&e))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_landed_ship_gives_its_flags_place_and_fuel_and_the_main_menu_gives_nothing() {
        let s = Status::of(&json!({
            "event": "Status", "Flags": (1u64 << 24) | (1 << 21) | (1 << 3), "GuiFocus": 6,
            "Fuel": { "FuelMain": 16.0, "FuelReservoir": 0.5 }, "Cargo": 4.0, "Heading": 90, "Latitude": 1.5, "Longitude": -2.5,
            "BodyName": "X 1", "PlanetRadius": 1000.0, "Destination": { "System": 7, "Body": 0, "Name": "Y" }
        }));
        assert!(s.has(Flag::InMainShip) && s.has(Flag::HasLatLong) && s.has(Flag::ShieldsUp) && !s.has(Flag::Supercruise));
        assert_eq!((s.gui_focus, s.fuel, s.cargo), (GUI_GALAXY_MAP, Some(Fuel { main: 16.0, reservoir: 0.5 }), 4.0));
        assert_eq!((s.latitude, s.longitude, s.heading, s.planet_radius), (Some(1.5), Some(-2.5), Some(90.0), Some(1000.0)));
        assert_eq!(s.destination_body, Some((7, 0)));
        assert_eq!((s.body.as_deref(), s.destination.as_deref()), (Some("X 1"), Some("Y")));
        assert_eq!(Status::of(&json!({ "event": "Status", "Flags": 0 })), Status::default());
    }
}
