use std::collections::{BTreeMap, HashMap};
use std::sync::Mutex;

use crate::kinds::{KINDS, SIGHTED};

const SOUND: &str = "hud.sound";
const LIGHTS: &str = "hud.lights";
const HOTKEYS: &str = "hud.hotkeys";
const ALWAYS_VISIBLE: &str = "hud.always_visible";
const OPACITY: &str = "hud.opacity_pct";
const SIZE: &str = "hud.size_pct";
const DSS_MIN: &str = "hud.dss_min_kcr";
const ROUTE_WIDTH: &str = "hud.route_width_pct";
const FSS_WIDTH: &str = "hud.fss_width_permille";
const PUBLISH_EDSM: &str = "publish.edsm";
const PUBLISH_NEUTRONS: &str = "publish.eddn_neutrons";
const PLACE_PREFIX: &str = "hud.place.";
const PLACE_DEFAULT: &str = "default";
const MAP_KIND_PREFIX: &str = "hud.map_kind.";
const TOUR_KIND_PREFIX: &str = "hud.tour_kind.";
pub const TOUR_POI: &str = "POI";
pub const TOUR_CHOICES: usize = KINDS.len() + SIGHTED.len() + 1;
const TOUR_OFF: [&str; 2] = ["NEUTRON", "WHT DWRF"];

pub const OPACITY_CHOICES: [u32; 7] = [50, 60, 70, 80, 85, 90, 100];
pub const SIZE_CHOICES: [u32; 9] = [70, 80, 90, 100, 110, 120, 135, 150, 175];
pub const DSS_CHOICES: [u32; 7] = [250, 500, 1000, 2000, 3000, 5000, 10000];
pub const ROUTE_WIDTH_CHOICES: [u32; 8] = [30, 40, 50, 60, 70, 80, 90, 100];
pub const FSS_WIDTH_RANGE: std::ops::RangeInclusive<u32> = 400..=1000;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Prefs {
    pub sound: bool,
    pub lights: bool,
    pub hotkeys: bool,
    pub always_visible: bool,
    pub opacity: u32,
    pub size: u32,
    pub dss_min: u32,
    pub route_width: u32,
    pub fss_width: u32,
    pub publish_edsm: bool,
    pub publish_neutrons: bool,
    pub map_kinds: [bool; KINDS.len()],
    pub tour_kinds: [bool; TOUR_CHOICES],
}

pub const DEFAULT: Prefs = Prefs {
    sound: true,
    lights: true,
    hotkeys: true,
    always_visible: false,
    opacity: 85,
    size: 100,
    dss_min: 1000,
    route_width: 50,
    fss_width: 686,
    publish_edsm: false,
    publish_neutrons: false,
    map_kinds: [true; KINDS.len()],
    tour_kinds: tour_defaults(),
};

pub const fn tour_key(i: usize) -> &'static str {
    if i < KINDS.len() {
        KINDS[i].key
    } else if i < KINDS.len() + SIGHTED.len() {
        SIGHTED[i - KINDS.len()].key
    } else {
        TOUR_POI
    }
}

const fn same(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    let mut i = 0;
    while i < a.len() {
        if a[i] != b[i] {
            return false;
        }
        i += 1;
    }
    true
}

const fn tour_defaults() -> [bool; TOUR_CHOICES] {
    let mut on = [true; TOUR_CHOICES];
    let mut i = 0;
    while i < TOUR_CHOICES {
        let mut j = 0;
        while j < TOUR_OFF.len() {
            if same(tour_key(i), TOUR_OFF[j]) {
                on[i] = false;
            }
            j += 1;
        }
        i += 1;
    }
    on
}

pub fn share_of_height(permille: u32) -> String {
    format!("{}.{}% of the game's height", permille / 10, permille % 10)
}

static CURRENT: Mutex<Prefs> = Mutex::new(DEFAULT);
static PLACES: Mutex<BTreeMap<String, (i32, i32)>> = Mutex::new(BTreeMap::new());

pub fn get() -> Prefs {
    *CURRENT.lock().unwrap()
}

pub fn set(p: Prefs) {
    *CURRENT.lock().unwrap() = p;
}

pub fn place(pane: &str) -> Option<(i32, i32)> {
    PLACES.lock().unwrap().get(pane).copied()
}

pub fn set_place(pane: &str, at: (i32, i32)) -> (String, String) {
    PLACES.lock().unwrap().insert(pane.to_string(), at);
    (format!("{PLACE_PREFIX}{pane}"), format!("{},{}", at.0, at.1))
}

pub fn clear_place(pane: &str) -> (String, String) {
    PLACES.lock().unwrap().remove(pane);
    (format!("{PLACE_PREFIX}{pane}"), PLACE_DEFAULT.to_string())
}

pub fn load_places(saved: &HashMap<String, String>) -> Vec<String> {
    let mut warnings = Vec::new();
    let mut places = PLACES.lock().unwrap();
    for (name, v) in saved {
        let Some(pane) = name.strip_prefix(PLACE_PREFIX) else { continue };
        if v == PLACE_DEFAULT {
            continue;
        }
        match v.split_once(',').and_then(|(x, y)| Some((x.parse().ok()?, y.parse().ok()?))) {
            Some(at) => {
                places.insert(pane.to_string(), at);
            }
            None => warnings.push(format!("{name} = {v:?} is not x,y; keeping the default place")),
        }
    }
    warnings
}

impl Prefs {
    fn flags(&mut self) -> Vec<(String, &mut bool)> {
        let mut out: Vec<(String, &mut bool)> = vec![
            (SOUND.to_string(), &mut self.sound),
            (LIGHTS.to_string(), &mut self.lights),
            (HOTKEYS.to_string(), &mut self.hotkeys),
            (ALWAYS_VISIBLE.to_string(), &mut self.always_visible),
            (PUBLISH_EDSM.to_string(), &mut self.publish_edsm),
            (PUBLISH_NEUTRONS.to_string(), &mut self.publish_neutrons),
        ];
        out.extend(KINDS.iter().zip(self.map_kinds.iter_mut()).map(|(k, on)| (format!("{MAP_KIND_PREFIX}{}", k.key), on)));
        out.extend(self.tour_kinds.iter_mut().enumerate().map(|(i, on)| (format!("{TOUR_KIND_PREFIX}{}", tour_key(i)), on)));
        out
    }

    pub fn tour_keys(&self) -> Vec<String> {
        (0..TOUR_CHOICES).filter(|&i| self.tour_kinds[i]).map(|i| tour_key(i).to_string()).collect()
    }

    pub fn draws_on_map(&self, kind: &str) -> bool {
        KINDS.iter().position(|k| k.key == kind).is_none_or(|i| self.map_kinds[i])
    }

    fn levels(&mut self) -> [(&'static str, &mut u32, &'static [u32]); 4] {
        [
            (OPACITY, &mut self.opacity, &OPACITY_CHOICES),
            (SIZE, &mut self.size, &SIZE_CHOICES),
            (DSS_MIN, &mut self.dss_min, &DSS_CHOICES),
            (ROUTE_WIDTH, &mut self.route_width, &ROUTE_WIDTH_CHOICES),
        ]
    }

    pub fn dss_min_cr(&self) -> i64 {
        i64::from(self.dss_min) * 1000
    }

    pub fn from_settings(saved: &HashMap<String, String>) -> (Prefs, Vec<String>) {
        let mut p = DEFAULT;
        let mut warnings = Vec::new();
        for (name, slot) in p.flags() {
            let Some(v) = saved.get(&name) else { continue };
            match v.parse::<bool>() {
                Ok(b) => *slot = b,
                Err(_) => warnings.push(format!("{name} = {v:?} is not true or false; keeping {slot}")),
            }
        }
        for (name, slot, choices) in p.levels() {
            let Some(v) = saved.get(name) else { continue };
            match v.parse::<u32>() {
                Ok(n) if choices.contains(&n) => *slot = n,
                _ => warnings.push(format!("{name} = {v:?} is not one of {choices:?}; keeping {slot}")),
            }
        }
        if let Some(v) = saved.get(FSS_WIDTH) {
            match v.parse::<u32>() {
                Ok(n) if FSS_WIDTH_RANGE.contains(&n) => p.fss_width = n,
                _ => warnings.push(format!("{FSS_WIDTH} = {v:?} is not within {FSS_WIDTH_RANGE:?}; keeping {}", p.fss_width)),
            }
        }
        (p, warnings)
    }

    pub fn settings(&self) -> Vec<(String, String)> {
        let mut p = *self;
        let mut out: Vec<(String, String)> = p.flags().into_iter().map(|(n, v)| (n, v.to_string())).collect();
        out.extend(p.levels().into_iter().map(|(n, v, _)| (n.to_string(), v.to_string())));
        out.push((FSS_WIDTH.to_string(), self.fss_width.to_string()));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_settings_round_trip_and_bad_values_keep_the_default() {
        let chosen = Prefs { sound: false, lights: false, publish_edsm: true, opacity: 60, size: 135, dss_min: 5000, route_width: 70, fss_width: 712, ..DEFAULT };
        let saved: HashMap<String, String> = chosen.settings().into_iter().collect();
        assert_eq!(Prefs::from_settings(&saved), (chosen, Vec::new()));

        let bad: HashMap<String, String> =
            [(SOUND, "loud"), (SIZE, "137"), (FSS_WIDTH, "5000")].into_iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        let (p, warnings) = Prefs::from_settings(&bad);
        assert_eq!(p, DEFAULT);
        assert_eq!(warnings.len(), 3);
    }

    #[test]
    fn the_tour_leaves_out_neutrons_and_white_dwarfs_until_ticked() {
        let keys = DEFAULT.tour_keys();
        assert!(!keys.iter().any(|k| k == "NEUTRON" || k == "WHT DWRF"));
        assert!(["BH", "WR", "CARBON", TOUR_POI].iter().all(|k| keys.iter().any(|t| t == k)));
        let mut tour_kinds = DEFAULT.tour_kinds;
        tour_kinds[0] = false;
        let chosen = Prefs { tour_kinds, ..DEFAULT };
        let saved: HashMap<String, String> = chosen.settings().into_iter().collect();
        assert_eq!(Prefs::from_settings(&saved), (chosen, Vec::new()));
    }

    #[test]
    fn every_kind_is_drawn_on_the_map_until_unticked_and_the_choice_round_trips() {
        assert!(KINDS.iter().all(|k| DEFAULT.draws_on_map(k.key)));
        let mut map_kinds = DEFAULT.map_kinds;
        map_kinds[KINDS.iter().position(|k| k.key == "NEUTRON").unwrap()] = false;
        let chosen = Prefs { map_kinds, ..DEFAULT };
        assert!(!chosen.draws_on_map("NEUTRON"));
        assert!(chosen.draws_on_map("WR"));
        let saved: HashMap<String, String> = chosen.settings().into_iter().collect();
        assert_eq!(saved.get("hud.map_kind.NEUTRON").map(String::as_str), Some("false"));
        assert_eq!(Prefs::from_settings(&saved), (chosen, Vec::new()));
    }

    #[test]
    fn a_place_round_trips_until_reset_and_a_bad_one_is_ignored() {
        let saved: HashMap<String, String> = [set_place("test_round", (1280, -40))].into_iter().collect();
        PLACES.lock().unwrap().clear();
        assert_eq!(load_places(&saved), Vec::<String>::new());
        assert_eq!(place("test_round"), Some((1280, -40)));

        let reset: HashMap<String, String> = [clear_place("test_round")].into_iter().collect();
        assert_eq!(load_places(&reset), Vec::<String>::new());
        assert_eq!(place("test_round"), None);

        let bad: HashMap<String, String> = [("hud.place.test_bad".to_string(), "12;5".to_string())].into_iter().collect();
        assert_eq!(load_places(&bad).len(), 1);
        assert_eq!(place("test_bad"), None);
    }
}
