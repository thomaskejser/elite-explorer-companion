use std::collections::HashSet;

use serde_json::Value;

use crate::database::SystemMap;
use crate::exobio::BIO;
use crate::journal::{self, flag};
use crate::kinds;

type Clip = &'static [u8];

const BLACK_HOLE: Clip = include_bytes!("../assets/voice/black_hole.wav");
const NEUTRON_STAR: Clip = include_bytes!("../assets/voice/neutron_star.wav");
const WHITE_DWARF: Clip = include_bytes!("../assets/voice/white_dwarf.wav");
const EXOBIOLOGY: Clip = include_bytes!("../assets/voice/exobiology.wav");
const UNKNOWN_EXOBIOLOGY: Clip = include_bytes!("../assets/voice/unknown_exobiology.wav");

fn warning(star_class: &str) -> Option<Clip> {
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

#[derive(Default)]
pub struct Voice {
    due: Option<Clip>,
    now: Option<Clip>,
    confirmed: HashSet<(i64, i64)>,
    mapped: HashSet<(i64, i64)>,
    named: Vec<String>,
}

impl Voice {
    pub fn fold(&mut self, event: &Value, fss_open: bool) -> bool {
        let name = journal::event_name(event);
        if name == "StartJump" {
            let hyperspace = event.get("JumpType").and_then(Value::as_str) == Some("Hyperspace");
            self.due = event.get("StarClass").and_then(Value::as_str).filter(|_| hyperspace).and_then(warning);
        } else if journal::POS_EVENTS.contains(&name) {
            *self = Voice::default();
        } else if name == "FSSBodySignals" && fss_open && has_biology(event) {
            if body_id(event).is_some_and(|b| self.confirmed.insert(b)) {
                self.now = Some(EXOBIOLOGY);
            }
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

    pub fn surveyed(&mut self, map: &SystemMap, system: Option<&str>) {
        let named = std::mem::take(&mut self.named);
        let short = |body: &str| system.and_then(|s| body.strip_prefix(s)).map(str::trim_start).unwrap_or(body).to_string();
        let named: Vec<String> = named.iter().map(|b| short(b)).collect();
        if map.bodies.iter().any(|b| named.contains(&b.body) && b.genera.iter().any(|g| g.chance.is_none() && g.new)) {
            self.now = Some(UNKNOWN_EXOBIOLOGY);
        }
    }

    pub fn take(&mut self, status: Option<&Value>) -> Option<Clip> {
        self.now.take().or_else(|| self.due.take_if(|_| flag(status, "FsdJump") == Some(true)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::{GenusOdds, SystemBodyRow};
    use serde_json::json;

    fn jump(class: &str) -> Value {
        json!({"event": "StartJump", "JumpType": "Hyperspace", "StarSystem": "X", "StarClass": class})
    }

    fn status(jumping: bool) -> Value {
        json!({"Flags": if jumping { 1u64 << 30 } else { 1u64 << 17 }})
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

    #[test]
    fn clips_are_16_bit_mono_pcm() {
        for clip in [BLACK_HOLE, NEUTRON_STAR, WHITE_DWARF, EXOBIOLOGY, UNKNOWN_EXOBIOLOGY] {
            assert_eq!((&clip[..4], &clip[8..16]), (&b"RIFF"[..], &b"WAVEfmt "[..]));
            assert_eq!((&clip[20..24], &clip[34..36]), (&[1, 0, 1, 0][..], &[16, 0][..]));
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
        let genera = vec![GenusOdds { genus: "Stratum".into(), chance, cr: None, new }];
        SystemMap { bodies: vec![SystemBodyRow { body: body.into(), genera, ..SystemBodyRow::default() }], pois: vec![] }
    }

    fn after_surface_scan(map: &SystemMap) -> Option<Clip> {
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
