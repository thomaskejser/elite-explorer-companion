use std::path::Path;
use std::time::SystemTime;

use serde_json::Value;

use super::{as_i64, read_changed, str_field};

const FILE: &str = "NavRoute.json";

#[derive(Clone, Debug)]
pub struct Hop {
    pub system: String,
    pub star_class: Option<String>,
    pub x: Option<f64>,
    pub y: Option<f64>,
    pub z: Option<f64>,
    pub id64: Option<i64>,
}

impl Hop {
    pub fn xyz(&self) -> Option<[f64; 3]> {
        Some([self.x?, self.y?, self.z?])
    }

    fn of(hop: &Value) -> Option<Hop> {
        let pos = hop.get("StarPos").and_then(Value::as_array);
        let at = |i: usize| pos.and_then(|p| p.get(i)).and_then(Value::as_f64);
        Some(Hop {
            system: str_field(hop, "StarSystem")?.to_string(),
            star_class: str_field(hop, "StarClass").map(String::from),
            x: at(0),
            y: at(1),
            z: at(2),
            id64: hop.get("SystemAddress").and_then(as_i64),
        })
    }
}

fn hops(data: &Value) -> Vec<Hop> {
    data.get("Route").and_then(Value::as_array).into_iter().flatten().filter_map(Hop::of).collect()
}

pub fn read(dir: &Path, last: &mut Option<SystemTime>) -> Option<Vec<Hop>> {
    read_changed(&dir.join(FILE), last).map(|data| hops(&data))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_plotted_route_gives_every_hop_and_a_cleared_one_none() {
        let route = hops(&json!({ "event": "NavRoute", "Route": [
            { "StarSystem": "X", "SystemAddress": 7, "StarPos": [1.0, 2.0, 3.0], "StarClass": "K" },
            { "StarSystem": "Y", "SystemAddress": 8, "StarPos": [4.0, 5.0, 6.0], "StarClass": "" },
        ] }));
        assert_eq!(route.iter().map(|h| (h.system.as_str(), h.id64, h.star_class.as_deref(), h.xyz())).collect::<Vec<_>>(), [
            ("X", Some(7), Some("K"), Some([1.0, 2.0, 3.0])),
            ("Y", Some(8), None, Some([4.0, 5.0, 6.0])),
        ]);
        assert!(hops(&json!({ "event": "NavRouteClear", "Route": [] })).is_empty());
    }
}
