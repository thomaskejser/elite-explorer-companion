use std::collections::{HashSet, VecDeque};
use std::time::{Duration, Instant};

use serde_json::Value;

use crate::database::{GenusOdds, SystemMap};
use crate::exobio::BIO;
use crate::game_api::journal;
use crate::game_api::status::{Flag, Status};
use crate::ggg;
use crate::kinds;
use crate::unusual::{Oddity, oddities};

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Line {
    pub words: &'static str,
    pub wav: &'static [u8],
}

const BLACK_HOLE: Line = Line { words: "Black hole in next system", wav: include_bytes!("../assets/voice/black_hole.wav") };
const NEUTRON_STAR: Line = Line { words: "Neutron star in next system", wav: include_bytes!("../assets/voice/neutron_star.wav") };
const WHITE_DWARF: Line = Line { words: "White dwarf in next system", wav: include_bytes!("../assets/voice/white_dwarf.wav") };
const EXOBIOLOGY: Line = Line { words: "Exobiological signature", wav: include_bytes!("../assets/voice/exobiology.wav") };
const UNKNOWN_EXOBIOLOGY: Line = Line { words: "Unknown exobiology signature", wav: include_bytes!("../assets/voice/unknown_exobiology.wav") };
const RARE_EXOBIOLOGY: Line = Line { words: "Rare exobiology signature on planet surface", wav: include_bytes!("../assets/voice/rare_exobiology.wav") };
const GREEN_GIANT: Line = Line { words: "Potential green giant signature", wav: include_bytes!("../assets/voice/green_giant.wav") };
const STELLAR_PHENOMENA: Line = Line { words: "Notable stellar phenomena detected", wav: include_bytes!("../assets/voice/stellar_phenomena.wav") };
const HIGH_GRAVITY: Line = Line { words: "High gravity world", wav: include_bytes!("../assets/voice/high_gravity.wav") };
const RINGED_LANDABLE: Line = Line { words: "Landable world with rings", wav: include_bytes!("../assets/voice/ringed_landable.wav") };
const LARGE_LANDABLE: Line = Line { words: "Unusually large landable world", wav: include_bytes!("../assets/voice/large_landable.wav") };
const SMALL_WORLD: Line = Line { words: "Unusually small world", wav: include_bytes!("../assets/voice/small_world.wav") };
const LARGE_GIANT: Line = Line { words: "Unusually large gas giant", wav: include_bytes!("../assets/voice/large_giant.wav") };
const FAST_ORBIT: Line = Line { words: "Unusually fast orbit", wav: include_bytes!("../assets/voice/fast_orbit.wav") };
const RINGED_EARTHLIKE: Line = Line { words: "Earth-like world with rings", wav: include_bytes!("../assets/voice/ringed_earthlike.wav") };
const EARTHLIKE_MOON: Line = Line { words: "Earth-like world orbiting a planet", wav: include_bytes!("../assets/voice/earthlike_moon.wav") };
const RINGED_WATER: Line = Line { words: "Water world with rings", wav: include_bytes!("../assets/voice/ringed_water.wav") };
const RINGED_AMMONIA: Line = Line { words: "Ammonia world with rings", wav: include_bytes!("../assets/voice/ringed_ammonia.wav") };
const HELIUM_GIANT: Line = Line { words: "Helium gas giant", wav: include_bytes!("../assets/voice/helium_giant.wav") };
const HELIUM_RICH_GIANT: Line = Line { words: "Helium rich gas giant", wav: include_bytes!("../assets/voice/helium_rich_giant.wav") };
const WATER_GIANT: Line = Line { words: "Water giant detected", wav: include_bytes!("../assets/voice/water_giant.wav") };
const RARE_ATMOSPHERE: Line = Line { words: "Rare atmosphere", wav: include_bytes!("../assets/voice/rare_atmosphere.wav") };
const MANY_RINGS: Line = Line { words: "Unusual number of rings", wav: include_bytes!("../assets/voice/many_rings.wav") };
const RARE_VOLCANISM: Line = Line { words: "Rare volcanism", wav: include_bytes!("../assets/voice/rare_volcanism.wav") };
const REFUEL: Line = Line { words: "Refuel at this star", wav: include_bytes!("../assets/voice/refuel.wav") };
const BYTES_PER_S: f64 = 48_000.0;

impl Line {
    pub fn length(&self) -> Duration {
        Duration::from_secs_f64(self.wav.len() as f64 / BYTES_PER_S)
    }
}

fn line(oddity: Oddity) -> Line {
    match oddity {
        Oddity::HighGravity => HIGH_GRAVITY,
        Oddity::RingedLandable => RINGED_LANDABLE,
        Oddity::LargeLandable => LARGE_LANDABLE,
        Oddity::SmallWorld => SMALL_WORLD,
        Oddity::LargeGiant => LARGE_GIANT,
        Oddity::FastOrbit => FAST_ORBIT,
        Oddity::RingedEarthlike => RINGED_EARTHLIKE,
        Oddity::EarthlikeMoon => EARTHLIKE_MOON,
        Oddity::RingedWater => RINGED_WATER,
        Oddity::RingedAmmonia => RINGED_AMMONIA,
        Oddity::HeliumGiant => HELIUM_GIANT,
        Oddity::HeliumRichGiant => HELIUM_RICH_GIANT,
        Oddity::WaterGiant => WATER_GIANT,
        Oddity::RareAtmosphere => RARE_ATMOSPHERE,
        Oddity::ManyRings => MANY_RINGS,
        Oddity::RareVolcanism => RARE_VOLCANISM,
    }
}

fn warning(star_class: &str) -> Option<Line> {
    match kinds::key_of_class(star_class)? {
        "BH" => Some(BLACK_HOLE),
        "NEUTRON" => Some(NEUTRON_STAR),
        "WHT DWRF" => Some(WHITE_DWARF),
        _ => None,
    }
}

fn body_id(event: &Value) -> Option<(i64, i64)> {
    let id = |key: &str| event.get(key).and_then(Value::as_i64);
    Some((id("SystemAddress")?, id("BodyID")?))
}

fn has_biology(event: &Value) -> bool {
    event.get("Signals").and_then(Value::as_array).is_some_and(|s| s.iter().any(|s| s.get("Type").and_then(Value::as_str) == Some(BIO)))
}

fn predicted_green(event: &Value) -> bool {
    let num = |key: &str| event.get(key).and_then(Value::as_f64);
    match (event.get("PlanetClass").and_then(Value::as_str), num("SurfaceTemperature"), num("MassEM"), num("Radius")) {
        (Some(class), Some(temp), Some(mass), Some(radius)) => ggg::predict(class, temp, mass, radius).is_green(),
        _ => false,
    }
}

#[derive(Default)]
pub struct Voice {
    due: Option<Line>,
    now: Option<Line>,
    confirmed: HashSet<(i64, i64)>,
    mapped: HashSet<(i64, i64)>,
    greens: HashSet<(i64, i64)>,
    green_at: Option<String>,
    named: Vec<String>,
    phenomena: Option<i64>,
    odd: HashSet<(i64, i64)>,
    queue: VecDeque<Line>,
    quiet: Option<Instant>,
}

impl Voice {
    pub fn fold(&mut self, event: &Value, fss_open: bool) -> bool {
        let name = journal::event_name(event);
        if name == "Scan" && event.get("ScanType").and_then(Value::as_str) != Some("NavBeaconDetail") {
            let odd = oddities(event);
            if !odd.is_empty() && body_id(event).is_some_and(|b| self.odd.insert(b)) {
                self.queue.extend(odd.into_iter().map(line));
            }
        }
        if name == "StartJump" {
            let hyperspace = event.get("JumpType").and_then(Value::as_str) == Some("Hyperspace");
            self.due = event.get("StarClass").and_then(Value::as_str).filter(|_| hyperspace).and_then(warning);
        } else if journal::POS_EVENTS.contains(&name) {
            let phenomena = self.phenomena.filter(|a| event.get("SystemAddress").and_then(Value::as_i64) == Some(*a));
            let now = self.now.filter(|c| phenomena.is_some() && *c == STELLAR_PHENOMENA);
            *self = Voice { phenomena, now, quiet: self.quiet, ..Voice::default() };
        } else if name == "FSSSignalDiscovered" && journal::is_phenomena(event) {
            let address = event.get("SystemAddress").and_then(Value::as_i64);
            if address.is_some() && address != self.phenomena {
                self.phenomena = address;
                self.now = Some(STELLAR_PHENOMENA);
            }
        } else if name == "FSSBodySignals" && fss_open && has_biology(event) {
            if body_id(event).is_some_and(|b| self.confirmed.insert(b)) {
                self.now = Some(EXOBIOLOGY);
            }
        } else if name == "Scan" && fss_open && predicted_green(event) {
            if body_id(event).is_some_and(|b| self.greens.insert(b)) {
                self.green_giant(event);
            }
        } else if name == "CodexEntry" && fss_open && event.get("Name").and_then(Value::as_str).is_some_and(ggg::is_green_codex) {
            self.green_giant(event);
        } else if name == "SAASignalsFound"
            && event.get("Genuses").and_then(Value::as_array).is_some_and(|g| !g.is_empty())
            && body_id(event).is_some_and(|b| self.mapped.insert(b))
            && let Some(body) = event.get("BodyName").and_then(Value::as_str)
        {
            self.named.push(body.to_string());
            return true;
        }
        false
    }

    fn green_giant(&mut self, event: &Value) {
        let at = event.get("timestamp").and_then(Value::as_str).map(String::from);
        if at.is_none() || at != self.green_at {
            self.now = Some(GREEN_GIANT);
        }
        self.green_at = at;
    }

    pub fn surveyed(&mut self, map: &SystemMap, system: Option<&str>) {
        let named = std::mem::take(&mut self.named);
        let short = |body: &str| system.and_then(|s| body.strip_prefix(s)).map(str::trim_start).unwrap_or(body).to_string();
        let named: Vec<String> = named.iter().map(|b| short(b)).collect();
        let found = |wanted: fn(&GenusOdds) -> bool| map.bodies.iter().any(|b| named.contains(&b.body) && b.genera.iter().any(|g| g.chance.is_none() && wanted(g)));
        if found(|g| g.rare) {
            self.now = Some(RARE_EXOBIOLOGY);
        } else if found(|g| g.sure) {
            self.now = Some(UNKNOWN_EXOBIOLOGY);
        }
    }

    pub fn refuel(&mut self) {
        self.queue.push_back(REFUEL);
    }

    pub fn take(&mut self, status: Option<&Status>) -> Option<Line> {
        let urgent = self.now.take().or_else(|| self.due.take_if(|_| status.is_some_and(|s| s.has(Flag::FsdJump))));
        let quiet = self.quiet.is_none_or(|until| Instant::now() >= until);
        let line = urgent.or_else(|| if quiet { self.queue.pop_front() } else { None })?;
        self.quiet = Some(Instant::now() + line.length());
        Some(line)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::SystemBodyRow;
    use serde_json::json;

    const ODDITIES: [Oddity; 16] = [
        Oddity::HighGravity,
        Oddity::RingedLandable,
        Oddity::LargeLandable,
        Oddity::SmallWorld,
        Oddity::LargeGiant,
        Oddity::FastOrbit,
        Oddity::RingedEarthlike,
        Oddity::EarthlikeMoon,
        Oddity::RingedWater,
        Oddity::RingedAmmonia,
        Oddity::HeliumGiant,
        Oddity::HeliumRichGiant,
        Oddity::WaterGiant,
        Oddity::RareAtmosphere,
        Oddity::ManyRings,
        Oddity::RareVolcanism,
    ];

    fn jump(class: &str) -> Value {
        json!({"event": "StartJump", "JumpType": "Hyperspace", "StarSystem": "X", "StarClass": class})
    }

    fn status(jumping: bool) -> Status {
        Status::of(&json!({"Flags": if jumping { 1u64 << 30 } else { 1u64 << 17 }}))
    }

    #[test]
    fn each_remnant_has_its_own_warning_and_other_stars_have_none() {
        for (classes, clip) in [
            (&["H", "SupermassiveBlackHole"][..], BLACK_HOLE),
            (&["N"][..], NEUTRON_STAR),
            (&["D", "DA", "DC", "DQ"][..], WHITE_DWARF),
        ] {
            for class in classes {
                let mut v = Voice::default();
                v.fold(&jump(class), false);
                assert_eq!(v.take(Some(&status(true))), Some(clip), "{class}");
            }
        }
        for class in ["K", "M", "O", "W", "AeBe"] {
            let mut v = Voice::default();
            v.fold(&jump(class), false);
            assert_eq!(v.take(Some(&status(true))), None, "{class}");
        }
    }

    #[test]
    fn a_warning_waits_for_the_tunnel_and_plays_once() {
        let mut v = Voice::default();
        v.fold(&jump("N"), false);
        assert_eq!(v.take(None), None);
        assert_eq!(v.take(Some(&status(false))), None);
        assert_eq!(v.take(Some(&status(true))), Some(NEUTRON_STAR));
        assert_eq!(v.take(Some(&status(true))), None);
    }

    #[test]
    fn an_arrival_or_a_supercruise_jump_drops_the_warning() {
        for event in [json!({"event": "FSDJump", "StarSystem": "X"}), json!({"event": "StartJump", "JumpType": "Supercruise"})] {
            let mut v = Voice::default();
            v.fold(&jump("N"), false);
            v.fold(&event, false);
            assert_eq!(v.take(Some(&status(true))), None, "{event}");
        }
    }

    fn every_line() -> impl Iterator<Item = Line> {
        [BLACK_HOLE, NEUTRON_STAR, WHITE_DWARF, EXOBIOLOGY, UNKNOWN_EXOBIOLOGY, RARE_EXOBIOLOGY, GREEN_GIANT, STELLAR_PHENOMENA, REFUEL].into_iter().chain(ODDITIES.map(line))
    }

    #[test]
    fn clips_are_16_bit_mono_pcm() {
        for Line { wav, .. } in every_line() {
            assert_eq!((&wav[..4], &wav[8..16]), (&b"RIFF"[..], &b"WAVEfmt "[..]));
            assert_eq!((&wav[20..24], &wav[34..36]), (&[1, 0, 1, 0][..], &[16, 0][..]));
        }
    }

    #[test]
    fn the_words_shown_are_the_words_recorded() {
        let recorded = include_str!("../assets/voice.py");
        for Line { words, .. } in every_line() {
            assert!(recorded.contains(&format!(": \"{words}.\"")), "{words}");
        }
    }

    fn signals(kind: &str) -> Value {
        json!({"event": "FSSBodySignals", "BodyName": "X 1", "BodyID": 3, "SystemAddress": 7, "Signals": [{"Type": kind, "Count": 2}]})
    }

    fn surface_scan() -> Value {
        json!({"event": "SAASignalsFound", "BodyName": "X 1", "BodyID": 3, "SystemAddress": 7,
            "Signals": [{"Type": BIO, "Count": 1}], "Genuses": [{"Genus": "$Codex_Ent_Stratum_Genus_Name;", "Genus_Localised": "Stratum"}]})
    }

    fn map(body: &str, chance: Option<f64>, new: bool) -> SystemMap {
        let genera = vec![GenusOdds { genus: "Stratum".into(), chance, cr: None, new, sure: new, rare: false }];
        SystemMap { bodies: vec![SystemBodyRow { body: body.into(), genera, ..SystemBodyRow::default() }], pois: vec![] }
    }

    fn after_surface_scan(map: &SystemMap) -> Option<Line> {
        let mut v = Voice::default();
        assert!(v.fold(&surface_scan(), false));
        assert_eq!(v.take(None), None);
        v.surveyed(map, Some("X"));
        v.take(None)
    }

    #[test]
    fn the_fss_announces_biology_once_a_body() {
        let mut v = Voice::default();
        v.fold(&signals(BIO), true);
        assert_eq!(v.take(None), Some(EXOBIOLOGY));
        assert_eq!(v.take(None), None);
        v.fold(&signals(BIO), true);
        assert_eq!(v.take(None), None);
    }

    #[test]
    fn the_fss_line_is_silent_outside_the_fss_and_without_biology() {
        for (event, fss_open) in [(signals(BIO), false), (signals("$SAA_SignalType_Geological;"), true)] {
            let mut v = Voice::default();
            v.fold(&event, fss_open);
            assert_eq!(v.take(None), None);
        }
    }

    #[test]
    fn a_surface_scan_announces_only_a_named_genus_new_to_the_codex_on_that_body() {
        assert_eq!(after_surface_scan(&map("1", None, true)), Some(UNKNOWN_EXOBIOLOGY));
        assert_eq!(after_surface_scan(&map("1", None, false)), None);
        assert_eq!(after_surface_scan(&map("1", Some(0.9), true)), None);
        assert_eq!(after_surface_scan(&map("2", None, true)), None);
        let mut unsure = map("1", None, true);
        unsure.bodies[0].genera[0].sure = false;
        assert_eq!(after_surface_scan(&unsure), None);
    }

    #[test]
    fn a_rare_genus_is_announced_in_place_of_an_unknown_one() {
        let rare = |body: &str, chance: Option<f64>| {
            let mut m = map(body, chance, true);
            m.bodies[0].genera[0].rare = true;
            m
        };
        assert_eq!(after_surface_scan(&rare("1", None)), Some(RARE_EXOBIOLOGY));
        assert_eq!(after_surface_scan(&rare("1", Some(0.9))), None);
        assert_eq!(after_surface_scan(&rare("2", None)), None);
    }

    #[test]
    fn the_fss_announces_a_green_giant_once_by_its_temperature_or_its_codex_entry() {
        let giant = |body: i64, temp: f64, at: &str| {
            json!({"event": "Scan", "timestamp": at, "BodyName": "X 2", "BodyID": body, "SystemAddress": 7, "PlanetClass": "Sudarsky class I gas giant",
                "SurfaceTemperature": temp, "MassEM": 100.0, "Radius": 6.0e7})
        };
        let codex = |at: &str| json!({"event": "CodexEntry", "timestamp": at, "Name": "$Codex_Ent_Green_Sudarsky_Class_I_Name;", "SystemAddress": 7, "BodyID": 0});
        let heard = |events: &[Value], fss_open: bool| {
            let mut v = Voice::default();
            events.iter().filter(|e| { v.fold(e, fss_open); v.take(None) == Some(GREEN_GIANT) }).count()
        };
        let (green, plain) = (giant(4, 270.0, "a"), giant(5, 133.0, "b"));
        assert_eq!(heard(&[green.clone()], true), 1);
        assert_eq!(heard(&[green.clone()], false), 0);
        assert_eq!(heard(&[plain.clone()], true), 0);
        assert_eq!(heard(&[plain, codex("b")], true), 1);
        assert_eq!(heard(&[green.clone(), codex("a")], true), 1);
        assert_eq!(heard(&[codex("a"), green.clone()], true), 1);
        assert_eq!(heard(&[green, giant(4, 270.0, "c")], true), 1);
    }

    #[test]
    fn stellar_phenomena_are_announced_once_a_visit_even_when_the_signal_precedes_the_arrival() {
        let signal = |address: i64, name: &str| json!({"event": "FSSSignalDiscovered", "SystemAddress": address, "SignalName": name});
        let arrive = |address: i64| json!({"event": "FSDJump", "StarSystem": "X", "SystemAddress": address});
        let (cloud, ring) = (signal(7, "$Fixed_Event_Life_Cloud;"), signal(7, "$Fixed_Event_Life_Ring;"));
        let heard = |ticks: &[&[Value]]| {
            let mut v = Voice::default();
            ticks
                .iter()
                .filter(|tick| {
                    tick.iter().for_each(|e| {
                        v.fold(e, false);
                    });
                    v.take(None) == Some(STELLAR_PHENOMENA)
                })
                .count()
        };
        assert_eq!(heard(&[&[arrive(7)], &[cloud.clone()], &[ring.clone()], &[cloud.clone()]]), 1);
        assert_eq!(heard(&[&[cloud.clone(), arrive(7)], &[ring]]), 1);
        assert_eq!(heard(&[&[cloud.clone()], &[arrive(7), cloud.clone()]]), 1);
        assert_eq!(heard(&[&[cloud.clone(), arrive(8)]]), 0);
        assert_eq!(heard(&[&[cloud.clone(), arrive(7)], &[arrive(8)], &[cloud, arrive(7)]]), 2);
        assert_eq!(heard(&[&[arrive(7), signal(7, "$ListeningPost:#index=1;")]]), 0);
    }

    #[test]
    fn every_oddity_of_a_body_is_named_once_a_visit_and_waits_for_the_line_before_it() {
        let scan = |body: i64, kind: &str| {
            json!({"event": "Scan", "ScanType": kind, "BodyID": body, "SystemAddress": 7, "PlanetClass": "Rocky body", "Landable": true,
                "SurfaceGravity": 40.0, "Radius": 6.0e6, "Rings": [{"Name": "X 1 A Ring"}]})
        };
        let mut v = Voice::default();
        v.fold(&signals(BIO), true);
        v.fold(&scan(3, "Detailed"), true);
        assert_eq!(v.take(None), Some(EXOBIOLOGY));
        assert_eq!(v.take(None), None);
        v.quiet = None;
        assert_eq!(v.take(None), Some(HIGH_GRAVITY));
        assert_eq!(v.take(None), None);
        v.quiet = None;
        assert_eq!(v.take(None), Some(RINGED_LANDABLE));
        v.fold(&scan(3, "Detailed"), false);
        v.fold(&scan(4, "NavBeaconDetail"), false);
        v.quiet = None;
        assert_eq!(v.take(None), None);
        v.fold(&scan(5, "AutoScan"), false);
        v.fold(&json!({"event": "FSDJump", "StarSystem": "Y"}), false);
        assert_eq!(v.take(None), None);
    }

    #[test]
    fn a_surface_scan_is_announced_once_and_dropped_on_leaving() {
        let mut v = Voice::default();
        v.fold(&surface_scan(), false);
        v.surveyed(&map("1", None, true), Some("X"));
        assert_eq!(v.take(None), Some(UNKNOWN_EXOBIOLOGY));
        assert!(!v.fold(&surface_scan(), false));
        let mut v = Voice::default();
        v.fold(&surface_scan(), false);
        v.fold(&json!({"event": "FSDJump", "StarSystem": "Y"}), false);
        v.surveyed(&map("1", None, true), Some("X"));
        assert_eq!(v.take(None), None);
    }
}
