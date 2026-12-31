use serde_json::Value;

const G: f64 = 9.80665;
const DANGEROUS_G: f64 = 3.0;
const LARGE_LANDABLE_M: f64 = 15_000_000.0;
const SMALL_WORLD_M: f64 = 200_000.0;
const LARGE_GIANT_M: f64 = 77_600_000.0;
const FAST_ORBIT_S: f64 = 5.0 * 3_600.0;
const MANY_RINGS: usize = 3;
const RARE_ATMOSPHERES: [&str; 4] = ["silicate vapour", "water rich", "ammonia rich", "hot thin carbon dioxide"];
const RARE_VOLCANISM: [&str; 2] = ["major carbon dioxide geysers", "minor water geysers"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Oddity {
    HighGravity,
    RingedLandable,
    LargeLandable,
    SmallWorld,
    LargeGiant,
    FastOrbit,
    RingedEarthlike,
    EarthlikeMoon,
    RingedWater,
    RingedAmmonia,
    HeliumGiant,
    HeliumRichGiant,
    WaterGiant,
    RareAtmosphere,
    ManyRings,
    RareVolcanism,
}

fn rings(scan: &Value) -> usize {
    let named = |r: &&Value| r.get("Name").and_then(Value::as_str).is_some_and(|n| n.ends_with(" Ring"));
    scan.get("Rings").and_then(Value::as_array).map_or(0, |r| r.iter().filter(named).count())
}

fn is_moon(scan: &Value) -> bool {
    let parents = scan.get("Parents").and_then(Value::as_array);
    parents.into_iter().flatten().find(|p| p.get("Null").is_none()).is_some_and(|p| p.get("Planet").is_some())
}

pub fn oddities(scan: &Value) -> Vec<Oddity> {
    let text = |key: &str| scan.get(key).and_then(Value::as_str).unwrap_or("").to_lowercase();
    let num = |key: &str| scan.get(key).and_then(Value::as_f64).unwrap_or(0.0);
    let class = text("PlanetClass");
    if class.is_empty() {
        return Vec::new();
    }
    let landable = scan.get("Landable").and_then(Value::as_bool) == Some(true);
    let (radius, period, rings) = (num("Radius"), num("OrbitalPeriod"), rings(scan));
    let (atmosphere, volcanism) = (text("Atmosphere"), text("Volcanism"));
    let earthlike = class == "earthlike body";
    [
        (Oddity::HighGravity, landable && num("SurfaceGravity") > DANGEROUS_G * G),
        (Oddity::RingedLandable, landable && rings > 0),
        (Oddity::LargeLandable, landable && radius > LARGE_LANDABLE_M),
        (Oddity::SmallWorld, radius > 0.0 && radius < SMALL_WORLD_M),
        (Oddity::LargeGiant, class.contains("giant") && radius > LARGE_GIANT_M),
        (Oddity::RingedEarthlike, earthlike && rings > 0),
        (Oddity::EarthlikeMoon, earthlike && is_moon(scan)),
        (Oddity::RingedWater, class == "water world" && rings > 0),
        (Oddity::RingedAmmonia, class == "ammonia world" && rings > 0),
        (Oddity::HeliumGiant, class == "helium gas giant"),
        (Oddity::HeliumRichGiant, class == "helium rich gas giant"),
        (Oddity::WaterGiant, class.starts_with("water giant")),
        (Oddity::RareAtmosphere, landable && RARE_ATMOSPHERES.iter().any(|a| atmosphere.contains(a))),
        (Oddity::RareVolcanism, landable && RARE_VOLCANISM.iter().any(|v| volcanism.starts_with(v))),
        (Oddity::ManyRings, rings >= MANY_RINGS),
        (Oddity::FastOrbit, period > 0.0 && period < FAST_ORBIT_S),
    ]
    .into_iter()
    .filter_map(|(oddity, holds)| holds.then_some(oddity))
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn odd(changes: Value) -> Vec<Oddity> {
        let mut scan = json!({"event": "Scan", "PlanetClass": "Rocky body", "Landable": true, "SurfaceGravity": 3.0, "Radius": 2.0e6,
            "OrbitalPeriod": 9.0e5, "Atmosphere": "", "Volcanism": "", "Parents": [{"Star": 0}]});
        for (key, value) in changes.as_object().unwrap() {
            scan[key] = value.clone();
        }
        oddities(&scan)
    }

    fn rings(n: usize) -> Value {
        Value::Array((0..n).map(|i| json!({"Name": format!("X 1 {} Ring", char::from(b'A' + i as u8))})).collect())
    }

    #[test]
    fn an_ordinary_body_a_star_and_a_belt_are_not_unusual() {
        assert_eq!(odd(json!({})), []);
        assert_eq!(oddities(&json!({"event": "Scan", "StarType": "K", "Radius": 1.0e5, "OrbitalPeriod": 100.0})), []);
        assert_eq!(odd(json!({"Rings": [{"Name": "X A Belt"}]})), []);
    }

    #[test]
    fn landable_oddities_need_a_landable_body() {
        assert_eq!(odd(json!({"SurfaceGravity": 30.0})), [Oddity::HighGravity]);
        assert_eq!(odd(json!({"SurfaceGravity": 29.0})), []);
        assert_eq!(odd(json!({"SurfaceGravity": 30.0, "Landable": false})), []);
        assert_eq!(odd(json!({"Radius": 1.6e7})), [Oddity::LargeLandable]);
        assert_eq!(odd(json!({"Rings": rings(1)})), [Oddity::RingedLandable]);
        assert_eq!(odd(json!({"Rings": rings(1), "Landable": false})), []);
        for (atmosphere, rare) in [("hot thin silicate vapour atmosphere", true), ("thin water rich atmosphere", true), ("hot thin carbon dioxide atmosphere", true), ("thin carbon dioxide atmosphere", false), ("thin water atmosphere", false)] {
            assert_eq!(!odd(json!({"Atmosphere": atmosphere})).is_empty(), rare, "{atmosphere}");
        }
        for (volcanism, rare) in [("minor water geysers volcanism", true), ("major carbon dioxide geysers volcanism", true), ("water geysers volcanism", false), ("major water geysers volcanism", false)] {
            assert_eq!(!odd(json!({"Volcanism": volcanism})).is_empty(), rare, "{volcanism}");
        }
    }

    #[test]
    fn world_types_sizes_and_orbits_are_told_apart() {
        let world = |class: &str, rings_n: usize, parents: Value| odd(json!({"PlanetClass": class, "Landable": false, "Rings": rings(rings_n), "Parents": parents}));
        let star = json!([{"Star": 0}]);
        assert_eq!(world("Earthlike body", 0, star.clone()), []);
        assert_eq!(world("Earthlike body", 1, json!([{"Null": 4}, {"Planet": 3}, {"Star": 0}])), [Oddity::RingedEarthlike, Oddity::EarthlikeMoon]);
        assert_eq!(world("Earthlike body", 0, json!([{"Null": 4}, {"Star": 0}])), []);
        assert_eq!(world("Water world", 1, star.clone()), [Oddity::RingedWater]);
        assert_eq!(world("Ammonia world", 2, star.clone()), [Oddity::RingedAmmonia]);
        assert_eq!(world("Helium gas giant", 0, star.clone()), [Oddity::HeliumGiant]);
        assert_eq!(world("Helium rich gas giant", 0, star.clone()), [Oddity::HeliumRichGiant]);
        assert_eq!(world("Water giant with life", 0, star.clone()), [Oddity::WaterGiant]);
        assert_eq!(world("Icy body", 3, star), [Oddity::ManyRings]);
        assert_eq!(odd(json!({"PlanetClass": "Sudarsky class III gas giant", "Landable": false, "Radius": 7.77e7})), [Oddity::LargeGiant]);
        assert_eq!(odd(json!({"Radius": 1.9e5})), [Oddity::SmallWorld]);
        assert_eq!(odd(json!({"OrbitalPeriod": 17_000.0})), [Oddity::FastOrbit]);
    }
}
