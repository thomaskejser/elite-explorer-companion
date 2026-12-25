const Q: f64 = 0.56591828;
const MASS_EXPONENT: f64 = 0.2;
const MAPPED_FIRST: f64 = 3.699622554;
const MAPPED_FIRST_ONLY: f64 = 8.0956;
const MAPPED: f64 = 3.3333333333;
const ODYSSEY_SHARE: f64 = 0.3;
const ODYSSEY_FLOOR: f64 = 555.0;
const EFFICIENCY: f64 = 1.25;
const FLOOR: f64 = 500.0;
const FIRST_DISCOVERY: f64 = 2.6;

fn k(class: &str, terraformable: bool) -> f64 {
    let (base, terraform) = match class {
        "Earthlike body" => (64831.0 + 116295.0, 0.0),
        "Water world" => (64831.0, 116295.0),
        "Ammonia world" => (96932.0, 0.0),
        "Metal rich body" => (21790.0, 0.0),
        "High metal content body" | "Sudarsky class II gas giant" => (9654.0, 100677.0),
        "Sudarsky class I gas giant" => (1656.0, 0.0),
        _ => (300.0, 93328.0),
    };
    base + if terraformable { terraform } else { 0.0 }
}

pub fn mapped_value(class: &str, terraformable: bool, mass_em: f64, first_discovery: bool, first_mapping: bool) -> f64 {
    let k = k(class, terraformable);
    let mapping = match (first_discovery, first_mapping) {
        (true, true) => MAPPED_FIRST,
        (false, true) => MAPPED_FIRST_ONLY,
        _ => MAPPED,
    };
    let mapped = (k + k * Q * mass_em.powf(MASS_EXPONENT)) * mapping;
    let value = ((mapped + (mapped * ODYSSEY_SHARE).max(ODYSSEY_FLOOR)) * EFFICIENCY).max(FLOOR);
    (if first_discovery { value * FIRST_DISCOVERY } else { value }).round()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_earth_like_world_is_worth_millions_and_first_discovery_multiplies_it() {
        let elw = |first: bool| mapped_value("Earthlike body", false, 1.0, first, first);
        assert_eq!(elw(false), 1_536_321.0);
        assert_eq!(elw(true), 4_433_370.0);
    }

    #[test]
    fn terraformable_worlds_clear_a_million_and_plain_rock_does_not() {
        assert!(mapped_value("High metal content body", true, 0.5, true, true) > 1_000_000.0);
        assert!(mapped_value("High metal content body", false, 0.5, true, true) < 1_000_000.0);
        assert!(mapped_value("Rocky body", false, 0.1, true, true) < 100_000.0);
    }
}
