use std::collections::BTreeMap;

use crate::bands::{Family, Look};
use crate::database::SystemLocal;
use crate::exobio::{self, Sheet};
use crate::game_api::navroute::Hop;
use crate::kinds;
use crate::lookup::SystemInfo;
use crate::route::dist;
use crate::table::thousands;
use crate::theme::{LOOKAHEAD_SYSTEMS, Rgb, Role, kind_colour, star_colour};

const SCOOPABLE: &str = "KGBFOAM";

#[derive(Clone, Debug, PartialEq)]
pub struct Leg {
    pub system: String,
    pub class: Option<String>,
    pub ly: f64,
    pub scoopable: bool,
    pub boosted: bool,
    pub flown: bool,
    pub next: bool,
    pub from_ship: Option<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Lookahead {
    pub system: String,
    pub id64: Option<i64>,
    pub class: Option<String>,
    pub counts: HereLine,
    pub discoverer: Option<(String, String)>,
    pub bio: Option<(String, Role)>,
    pub at: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Panel {
    pub target: String,
    pub legs: Vec<Leg>,
    pub lookahead: Vec<Lookahead>,
    pub here: Option<String>,
    pub here_class: Option<String>,
    pub here_discoverer: Option<(String, String)>,
    pub here_bio: Option<(String, Role)>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct MapRoute {
    pub stops: Vec<[f64; 2]>,
    pub legs: Vec<Leg>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RoutePopup {
    pub title: String,
    pub rows: Vec<(String, String, Rgb)>,
    pub neutron: Option<bool>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Coord {
    pub system: String,
    pub pos: [f64; 3],
}

const COMPASS: [(usize, char, char); 3] = [(0, '→', '←'), (2, '↑', '↓'), (1, '▲', '▼')];

fn compass(pos: [f64; 3]) -> impl Iterator<Item = String> {
    COMPASS.into_iter().map(move |(axis, plus, minus)| {
        let v = pos[axis];
        format!("{} {}", thousands(v.abs(), 2), if v < 0.0 { minus } else { plus })
    })
}

pub fn coords_sheet(current: Option<&Coord>, destination: Option<&Coord>) -> Option<Sheet> {
    let row = |label: &str, system: &str, pos: [f64; 3]| (std::iter::once(label.to_string()).chain([system.to_string()]).chain(compass(pos)).collect(), Role::Fg);
    let difference = current.zip(destination).map(|(c, d)| row("DIFFERENCE", "", std::array::from_fn(|i| d.pos[i] - c.pos[i])));
    let rows: Vec<(Vec<String>, Role)> = [("CURRENT", current), ("DESTINATION", destination)]
        .into_iter()
        .filter_map(|(label, c)| c.map(|c| row(label, &c.system, c.pos)))
        .chain(difference)
        .collect();
    if rows.is_empty() {
        return None;
    }
    Some(Sheet {
        title: "Coordinates".to_string(),
        heads: vec!["", "SYSTEM", "EAST/WEST", "NORTH/SOUTH", "UP/DOWN"],
        right: vec![false, false, true, true, true],
        rows,
        tints: Vec::new(),
    })
}

pub fn route_popup(route: &[Hop]) -> Option<RoutePopup> {
    let rows: Vec<(String, String, Rgb)> = route
        .iter()
        .skip(1)
        .filter_map(|h| {
            let class = kinds::arrival_class(h.star_class.as_deref()?, &h.system);
            kinds::is_rare_class(class).then(|| (h.system.clone(), star_name(class), target_rgb(Some(class), &h.system)))
        })
        .collect();
    if rows.is_empty() {
        return None;
    }
    let title = match rows.len() {
        1 => "1 target on this route".to_string(),
        n => format!("{n} targets on this route"),
    };
    Some(RoutePopup { title, rows, neutron: None })
}

pub fn scoopable(class: Option<&str>) -> bool {
    class.and_then(|c| c.chars().next()).is_some_and(|c| SCOOPABLE.contains(c))
}

pub fn target_rgb(class: Option<&str>, system: &str) -> Rgb {
    class
        .map(|c| kinds::arrival_class(c, system))
        .and_then(kinds::key_of_class)
        .and_then(kind_colour)
        .unwrap_or_else(|| class_rgb(class))
}

pub fn class_rgb(class: Option<&str>) -> Rgb {
    match class {
        Some(c) if let Some(rgb) = star_colour(c) => rgb,
        _ => Role::Warn.rgb(),
    }
}

pub fn star_name(class: &str) -> String {
    let named = match class {
        "O" => "O (Blue-White) Star",
        "B" => "B (Blue-White) Star",
        "A" => "A (Blue-White) Star",
        "F" => "F (White) Star",
        "G" => "G (White-Yellow) Star",
        "K" => "K (Yellow-Orange) Star",
        "M" => "M (Red dwarf) Star",
        "L" => "L (Brown dwarf) Star",
        "T" => "T (Brown dwarf) Star",
        "Y" => "Y (Brown dwarf) Star",
        "TTS" => "T Tauri Star",
        "AeBe" => "Herbig Ae/Be Star",
        "W" => "Wolf-Rayet Star",
        "WN" => "Wolf-Rayet N Star",
        "WNC" => "Wolf-Rayet NC Star",
        "WC" => "Wolf-Rayet C Star",
        "WO" => "Wolf-Rayet O Star",
        "C" => "C Star",
        "CN" => "CN Star",
        "CJ" => "CJ Star",
        "CH" => "CH Star",
        "CHd" => "CHd Star",
        "CS" => "CS Star",
        "MS" => "MS-type Star",
        "S" => "S-type Star",
        "N" => "Neutron Star",
        "H" => "Black Hole",
        "SupermassiveBlackHole" => "Supermassive Black Hole",
        "X" => "Exotic",
        "O_BlueWhiteSuperGiant" => "O (Blue-White super giant) Star",
        "B_BlueWhiteSuperGiant" => "B (Blue-White super giant) Star",
        "A_BlueWhiteSuperGiant" => "A (Blue-White super giant) Star",
        "F_WhiteSuperGiant" => "F (White super giant) Star",
        "G_WhiteSuperGiant" => "G (White-Yellow super giant) Star",
        "K_OrangeGiant" => "K (Yellow-Orange giant) Star",
        "M_RedGiant" => "M (Red giant) Star",
        "M_RedSuperGiant" => "M (Red super giant) Star",
        c if c.starts_with('D') => return format!("White Dwarf ({c}) Star"),
        c => return c.to_string(),
    };
    named.to_string()
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum StarShape {
    Dwarf(f64),
    Giant,
    Brown,
    Young(f64),
    WolfRayet,
    Carbon,
    White,
    Neutron,
    BlackHole,
    Unknown,
}

pub fn star_shape(class: Option<&str>, system: &str) -> StarShape {
    let Some(class) = class else { return StarShape::Unknown };
    match kinds::arrival_class(class, system) {
        "N" => StarShape::Neutron,
        "H" | "SupermassiveBlackHole" => StarShape::BlackHole,
        "TTS" => StarShape::Young(0.22),
        "AeBe" => StarShape::Young(0.34),
        "W" | "WN" | "WNC" | "WC" | "WO" => StarShape::WolfRayet,
        "C" | "CN" | "CJ" | "CH" | "CHd" | "CS" | "MS" | "S" => StarShape::Carbon,
        "L" | "T" | "Y" => StarShape::Brown,
        "O" => StarShape::Dwarf(0.40),
        "B" => StarShape::Dwarf(0.38),
        "A" => StarShape::Dwarf(0.35),
        "F" => StarShape::Dwarf(0.33),
        "G" => StarShape::Dwarf(0.32),
        "K" => StarShape::Dwarf(0.30),
        "M" => StarShape::Dwarf(0.27),
        c if c.contains("Giant") => StarShape::Giant,
        c if c.starts_with('D') => StarShape::White,
        _ => StarShape::Unknown,
    }
}

pub fn stay() -> Panel {
    Panel {
        target: String::new(),
        legs: Vec::new(),
        lookahead: Vec::new(),
        here: None,
        here_class: None,
        here_discoverer: None,
        here_bio: None,
    }
}

pub fn lookahead(ahead: usize) -> Vec<usize> {
    if ahead <= LOOKAHEAD_SYSTEMS {
        return (0..ahead).collect();
    }
    (0..LOOKAHEAD_SYSTEMS - 1).chain([ahead - 1]).collect()
}

pub fn build(route: &[Hop], target: &str, target_class: Option<&str>, max_jump: Option<f64>, from: Option<[f64; 3]>) -> Panel {
    let at = route.iter().skip(1).position(|h| h.system == target).map(|i| i + 1);
    let mut panel = stay();
    panel.target = target.to_string();
    panel.legs = match at {
        None => vec![Leg {
            system: target.to_string(),
            class: target_class.map(String::from),
            ly: 0.0,
            scoopable: scoopable(target_class),
            boosted: false,
            flown: false,
            next: true,
            from_ship: None,
        }],
        Some(at) => route
            .windows(2)
            .enumerate()
            .filter_map(|(i, w)| {
                let ly = dist(&w[0].xyz()?, &w[1].xyz()?);
                Some(Leg {
                    system: w[1].system.clone(),
                    class: w[1].star_class.clone(),
                    ly,
                    scoopable: scoopable(w[1].star_class.as_deref()),
                    boosted: max_jump.is_some_and(|m| ly > m + 0.01),
                    flown: i + 1 < at,
                    next: i + 1 == at,
                    from_ship: from.zip(w[1].xyz()).map(|(a, b)| dist(&a, &b)),
                })
            })
            .collect(),
    };
    let ahead = ahead(&panel);
    panel.lookahead = lookahead(ahead.len())
        .into_iter()
        .map(|i| {
            let leg = &ahead[i];
            let hop = route.iter().skip(1).find(|h| h.system == leg.system);
            let class = if i == 0 { target_class.map(String::from).or_else(|| leg.class.clone()) } else { leg.class.clone() };
            Lookahead {
                system: leg.system.clone(),
                id64: hop.and_then(|h| h.id64),
                class,
                counts: HereLine::default(),
                discoverer: None,
                bio: None,
                at: i,
            }
        })
        .collect();
    panel
}

pub fn dress(stop: &mut Lookahead, info: Option<&SystemInfo>, local: Option<&SystemLocal>) {
    stop.counts = lookahead_counts(info, local);
    stop.discoverer = discoverer(info);
    stop.bio = bio(local);
}

pub fn bio(local: Option<&SystemLocal>) -> Option<(String, Role)> {
    local.and_then(|l| l.exo.as_ref()).map(exobio::target_value)
}

pub fn poi_count(listed: usize, phenomena: bool) -> Option<String> {
    match listed {
        0 => phenomena.then(String::new),
        n => Some(n.to_string()),
    }
}

pub fn lookahead_counts(info: Option<&SystemInfo>, local: Option<&SystemLocal>) -> HereLine {
    let mut line = counts_line(info);
    if let Some(l) = local {
        line.green = green_giants((0, l.green));
        line.pois = poi_count(l.pois, false);
    }
    line
}

pub fn map_route(route: &[Hop], here: Option<&str>, max_jump: Option<f64>) -> MapRoute {
    let placed: Vec<(&Hop, [f64; 3])> = route.iter().filter_map(|h| Some((h, h.xyz()?))).collect();
    let at = here.and_then(|s| placed.iter().position(|(h, _)| h.system == s)).map_or(1, |i| i + 1);
    let legs = placed
        .windows(2)
        .enumerate()
        .map(|(i, w)| {
            let ly = dist(&w[0].1, &w[1].1);
            Leg {
                system: w[1].0.system.clone(),
                class: w[1].0.star_class.clone(),
                ly,
                scoopable: scoopable(w[1].0.star_class.as_deref()),
                boosted: max_jump.is_some_and(|m| ly > m + 0.01),
                flown: i + 1 < at,
                next: i + 1 == at,
                from_ship: None,
            }
        })
        .collect();
    MapRoute { stops: placed.iter().map(|(_, p)| [p[0], p[2]]).collect(), legs }
}

pub fn discovered_text(cmdr: &str, date: &str) -> String {
    match date.get(2..4) {
        Some(yy) => format!("{cmdr} '{yy}"),
        None => cmdr.to_string(),
    }
}

pub fn discoverer(info: Option<&SystemInfo>) -> Option<(String, String)> {
    info.filter(|i| i.bodies > 0)?.discovered_by.clone()
}


pub fn counts_line(info: Option<&SystemInfo>) -> HereLine {
    let Some(info) = info else { return HereLine::default() };
    let counts = HereCounts { bodies: info.bodies, bio_bodies: info.bio_bodies, geo: info.geo, stations: info.stations, carriers: info.carriers, ..HereCounts::default() };
    let listed: Vec<World> = info.worlds.iter().map(|w| World { mapped: true, ..*w }).collect();
    HereLine { star_discovered: Some(info.bodies > 0), carriers_shut: carriers_shut(info, 0), ..here_line(counts, worlds(&listed, &[], false, None, 0, 0)) }
}

pub fn carriers_shut(info: &SystemInfo, seen: usize) -> bool {
    info.carriers > 0 && info.open_carriers == 0 && seen <= info.carriers
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct HereLine {
    pub bodies: String,
    pub bodies_left: Option<usize>,
    pub bio: Option<String>,
    pub bio_new: bool,
    pub geo: Option<String>,
    pub geo_new: bool,
    pub genera: Vec<(String, String, bool)>,
    pub star_discovered: Option<bool>,
    pub bodies_new: bool,
    pub bodies_done: bool,
    pub bodies_first: bool,
    pub worlds: Vec<(Family, Look, String, bool)>,
    pub green: Option<String>,
    pub pois: Option<String>,
    pub stations: Option<String>,
    pub carriers: Option<String>,
    pub carriers_shut: bool,
    pub survey: Vec<(crate::exobio::Surveyed, usize, bool)>,
    pub surveyed: bool,
}

impl HereLine {
    pub fn is_empty(&self) -> bool {
        self.star_discovered.is_none() && self.bodies.is_empty() && self.bio.is_none() && self.genera.is_empty() && self.geo.is_none() && self.worlds.is_empty() && self.green.is_none() && self.pois.is_none() && self.stations.is_none() && self.carriers.is_none()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HereCounts {
    pub bodies: usize,
    pub bio_bodies: usize,
    pub bio_named: usize,
    pub geo: usize,
    pub stations: usize,
    pub carriers: usize,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct World {
    pub id: i64,
    pub family: Family,
    pub look: Look,
    pub mapped: bool,
}

pub const WORLDS: [Family; 3] = [Family::EarthLike, Family::Water, Family::Ammonia];

pub fn worlds(listed: &[World], scanned: &[World], complete: bool, non_body: Option<i64>, signals: usize, clusters: usize) -> Vec<(Family, Look, String, bool)> {
    let known: BTreeMap<i64, &World> = listed.iter().filter(|_| !complete).chain(scanned).map(|w| (w.id, w)).collect();
    let mut kinds: BTreeMap<(Option<usize>, Look), (usize, bool)> = BTreeMap::new();
    for w in known.values() {
        let kind = kinds.entry((WORLDS.iter().position(|f| *f == w.family), w.look)).or_default();
        kind.0 += 1;
        kind.1 |= !w.mapped;
    }
    let mut out: Vec<(Family, Look, String, bool)> =
        kinds.into_iter().filter_map(|((family, look), (n, unmapped))| Some((WORLDS[family?], look, n.to_string(), unmapped))).collect();
    if signals > 0 {
        out.push((Family::Signal, Look::default(), signals.to_string(), false));
    }
    let clusters = non_body.map_or(0, |n| n - signals as i64).max(clusters as i64);
    if clusters > 0 {
        out.push((Family::Asteroid, Look::default(), clusters.to_string(), false));
    }
    out
}

pub fn green_giants((confirmed, predicted): (usize, usize)) -> Option<String> {
    match (confirmed, predicted) {
        (0, 0) => None,
        (0, p) => Some(format!("~{p}")),
        (c, 0) => Some(c.to_string()),
        (c, p) => Some(format!("{c}+~{p}")),
    }
}

pub fn here_line(c: HereCounts, worlds: Vec<(Family, Look, String, bool)>) -> HereLine {
    HereLine {
        bodies: if c.bodies > 0 { c.bodies.to_string() } else { String::new() },
        bio: Some(c.bio_bodies.saturating_sub(c.bio_named)).filter(|left| *left > 0).map(|left| left.to_string()),
        geo: (c.geo > 0).then(|| c.geo.to_string()),
        worlds,
        stations: (c.stations > 0).then(|| c.stations.to_string()),
        carriers: (c.carriers > 0).then(|| c.carriers.to_string()),
        ..HereLine::default()
    }
}

pub fn ahead(p: &Panel) -> &[Leg] {
    let at = p.legs.iter().position(|l| l.next).unwrap_or(0);
    &p.legs[at.min(p.legs.len())..]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hop(name: &str, class: &str, x: f64) -> Hop {
        Hop { system: name.into(), star_class: Some(class.into()), x: Some(x), y: Some(0.0), z: Some(0.0), id64: None }
    }

    #[test]
    fn coords_sheet_names_each_axis_and_the_difference() {
        let here = Coord { system: "Hueme ER-N e6-77".into(), pos: [-7300.9375, -2559.90625, 27000.96875] };
        let there = Coord { system: "Oofaink AA-A h2".into(), pos: [-6750.75, -3793.0, 27590.25] };
        let s = coords_sheet(Some(&here), Some(&there)).expect("three rows");
        assert_eq!(s.heads, ["", "SYSTEM", "EAST/WEST", "NORTH/SOUTH", "UP/DOWN"]);
        assert_eq!(s.rows[1].0, ["DESTINATION", "Oofaink AA-A h2", "6,750.75 ←", "27,590.25 ↑", "3,793.00 ▼"]);
        assert_eq!(s.rows[2].0, ["DIFFERENCE", "", "550.19 →", "589.28 ↑", "1,233.09 ▼"]);
    }

    #[test]
    fn coords_sheet_has_no_difference_without_a_destination() {
        let here = Coord { system: "Sol".into(), pos: [0.0, 0.0, 0.0] };
        let s = coords_sheet(Some(&here), None).expect("one row");
        assert_eq!(s.rows.iter().map(|r| r.0[0].as_str()).collect::<Vec<_>>(), ["CURRENT"]);
        assert_eq!(s.rows[0].0[2..], ["0.00 →", "0.00 ↑", "0.00 ▲"]);
        assert_eq!(coords_sheet(None, None), None);
    }

    #[test]
    fn map_route_marks_flown_next_and_boosted_legs() {
        let route = vec![hop("A", "K", 0.0), hop("B", "N", 40.0), hop("C", "K", 140.0), hop("D", "M", 180.0)];
        let m = map_route(&route, Some("B"), Some(50.0));
        assert_eq!(m.stops, [[0.0, 0.0], [40.0, 0.0], [140.0, 0.0], [180.0, 0.0]]);
        let flags: Vec<(bool, bool, bool)> = m.legs.iter().map(|l| (l.flown, l.next, l.boosted)).collect();
        assert_eq!(flags, [(true, false, false), (false, true, true), (false, false, false)]);
        assert!(map_route(&route, None, None).legs[0].next);
    }

    #[test]
    fn route_popup_lists_rare_hops_after_the_origin() {
        let route = vec![hop("Origin", "N", 0.0), hop("B", "K", 50.0), hop("C", "N", 100.0), hop("D", "H", 150.0)];
        let p = route_popup(&route).expect("two rare hops");
        assert_eq!(p.title, "2 targets on this route");
        let named: Vec<(&str, &str)> = p.rows.iter().map(|(n, s, _)| (n.as_str(), s.as_str())).collect();
        assert_eq!(named, [("C", "Neutron Star"), ("D", "Black Hole")]);
    }

    #[test]
    fn route_popup_reads_a_supergiant_from_the_mass_code() {
        let route = vec![hop("Origin", "K", 0.0), hop("Eord Blao AA-A h0", "B", 50.0), hop("Eord Blao AA-A e0", "B", 90.0)];
        let p = route_popup(&route).expect("one supergiant");
        assert_eq!(p.rows.len(), 1);
        assert_eq!(p.rows[0].1, "B (Blue-White super giant) Star");
    }

    #[test]
    fn route_popup_is_none_without_a_rare_hop() {
        assert_eq!(route_popup(&[hop("Origin", "N", 0.0), hop("B", "K", 50.0)]), None);
    }

    #[test]
    fn places_the_target_and_marks_legs() {
        let route = vec![hop("A", "K", 0.0), hop("B", "N", 60.0), hop("C", "M", 300.0), hop("D", "L", 340.0)];
        let p = build(&route, "C", None, Some(50.0), None);
        assert_eq!(p.lookahead[0].class.as_deref(), Some("M"));
        assert_eq!(p.legs.iter().map(|l| (l.flown, l.next, l.boosted, l.scoopable)).collect::<Vec<_>>(), vec![
            (true, false, true, false),
            (false, true, true, true),
            (false, false, false, false),
        ]);
    }

    #[test]
    fn ahead_starts_at_the_next_stop_and_measures_beyond_it() {
        let route: Vec<Hop> = (0..6).map(|i| hop(&format!("S{i}"), "K", i as f64 * 10.0)).collect();
        let p = build(&route, "S2", None, None, None);
        let names: Vec<&str> = ahead(&p).iter().map(|l| l.system.as_str()).collect();
        assert_eq!(names, ["S2", "S3", "S4", "S5"]);
        let p = build(&route, "S5", None, None, None);
        assert_eq!(ahead(&p).len(), 1);
    }

    #[test]
    fn every_hop_is_measured_straight_from_here() {
        let mut route: Vec<Hop> = (0..4).map(|i| hop(&format!("S{i}"), "K", i as f64 * 10.0)).collect();
        route[2].y = Some(10.0);
        let here = [4.0, 3.0, 0.0];
        let p = build(&route, "S2", None, None, Some(here));
        let ly: Vec<Option<f64>> = ahead(&p).iter().map(|l| l.from_ship).collect();
        assert_eq!(ly, [Some(dist(&here, &[20.0, 10.0, 0.0])), Some(dist(&here, &[30.0, 0.0, 0.0]))]);
        assert!(ly[1].unwrap() < ahead(&p).iter().map(|l| l.ly).sum::<f64>());
        assert_eq!(ahead(&build(&route, "S2", None, None, None))[1].from_ship, None);
    }

    #[test]
    fn every_star_class_has_an_icon() {
        let shape = |c: &str| star_shape(Some(c), "Sol");
        assert_eq!([shape("N"), shape("H"), shape("SupermassiveBlackHole")], [StarShape::Neutron, StarShape::BlackHole, StarShape::BlackHole]);
        assert_eq!([shape("TTS"), shape("AeBe"), shape("WC"), shape("CN"), shape("MS")], [StarShape::Young(0.22), StarShape::Young(0.34), StarShape::WolfRayet, StarShape::Carbon, StarShape::Carbon]);
        assert_eq!([shape("T"), shape("DAV"), shape("M_RedGiant"), shape("K")], [StarShape::Brown, StarShape::White, StarShape::Giant, StarShape::Dwarf(0.30)]);
        assert_eq!(star_shape(Some("B"), "Screakou AA-A h182"), StarShape::Giant);
        assert_eq!([star_shape(None, "Sol"), shape("X")], [StarShape::Unknown, StarShape::Unknown]);
        for c in ["O", "B", "A", "F", "G", "K", "M", "L", "Y", "W", "WN", "WNC", "WO", "C", "CJ", "CH", "CHd", "CS", "S", "DA", "B_BlueWhiteSuperGiant", "F_WhiteSuperGiant"] {
            assert_ne!(shape(c), StarShape::Unknown, "{c}");
        }
    }

    #[test]
    fn the_lookahead_systems_are_the_next_two_and_the_destination() {
        assert_eq!(lookahead(0), Vec::<usize>::new());
        assert_eq!(lookahead(2), [0, 1]);
        assert_eq!(lookahead(3), [0, 1, 2]);
        assert_eq!(lookahead(9), [0, 1, 8]);
        let route: Vec<Hop> = (0..8).map(|i| hop(&format!("S{i}"), "K", i as f64 * 10.0)).collect();
        let p = build(&route, "S2", None, None, None);
        let names: Vec<(&str, usize)> = p.lookahead.iter().map(|s| (s.system.as_str(), s.at)).collect();
        assert_eq!(names, [("S2", 0), ("S3", 1), ("S7", 5)]);
    }

    #[test]
    fn a_lookahead_system_reads_the_web_counts_and_the_local_model() {
        let route = vec![hop("A", "K", 0.0), hop("B", "M", 40.0)];
        let mut stop = build(&route, "B", None, None, None).lookahead.remove(0);
        let info = SystemInfo { bodies: 12, carriers: 1, discovered_by: Some(("x".into(), "2020-01-02".into())), ..SystemInfo::default() };
        let exo = crate::database::ExoSystemRow {
            system: "B".into(),
            ly: None,
            cr: 4_000_000,
            candidates: 2,
            unmapped: 2,
            worked: 0,
            reported: None,
        };
        let local = SystemLocal { exo: Some(exo), green: 1, pois: 3 };
        dress(&mut stop, Some(&info), Some(&local));
        assert_eq!((stop.counts.bodies.as_str(), stop.counts.green.as_deref(), stop.counts.pois.as_deref()), ("12", Some("~1"), Some("3")));
        assert_eq!((stop.counts.carriers.as_deref(), stop.counts.carriers_shut), (Some("1"), true));
        assert_eq!(stop.discoverer, Some(("x".into(), "2020-01-02".into())));
        assert!(stop.bio.is_some());
        dress(&mut stop, None, None);
        assert!(stop.counts.is_empty() && stop.bio.is_none());
    }

    #[test]
    fn marks_a_carrier_by_its_access() {
        let shut = |carriers, open_carriers, seen| carriers_shut(&SystemInfo { carriers, open_carriers, ..SystemInfo::default() }, seen);
        assert!(!shut(0, 0, 0));
        assert!(shut(2, 0, 0));
        assert!(shut(2, 0, 2));
        assert!(!shut(2, 1, 0));
        assert!(!shut(2, 0, 3));
        assert!(!shut(0, 0, 1));
    }

    #[test]
    fn spells_out_the_star() {
        assert_eq!(star_name("DA"), "White Dwarf (DA) Star");
        assert_eq!(star_name("AeBe"), "Herbig Ae/Be Star");
    }

    #[test]
    fn the_next_system_counts_read_like_the_system_line() {
        let info = SystemInfo { bodies: 24, bio_bodies: 3, bio: 7, geo: 2, worlds: vec![world(1, Family::EarthLike, false)], carriers: 4, ..SystemInfo::default() };
        let l = counts_line(Some(&info));
        assert_eq!((l.bodies.as_str(), l.bio.as_deref(), l.geo.as_deref(), l.carriers.as_deref()), ("24", Some("3"), Some("2"), Some("4")));
        assert_eq!(l.worlds, [(Family::EarthLike, Look::default(), "1".to_string(), false)]);
        assert!(counts_line(None).is_empty());
    }

    #[test]
    fn the_system_line_counts_bodies_and_the_biology_left_to_name() {
        let c = HereCounts { bodies: 21, geo: 4, carriers: 1, ..HereCounts::default() };
        let l = here_line(c, Vec::new());
        assert_eq!((l.bodies.as_str(), l.bio.as_deref(), l.geo.as_deref(), l.stations.as_deref(), l.carriers.as_deref()), ("21", None, Some("4"), None, Some("1")));
        assert_eq!(here_line(HereCounts { bio_bodies: 2, ..c }, Vec::new()).bio.as_deref(), Some("2"));
        assert_eq!(here_line(HereCounts { bio_bodies: 2, bio_named: 1, ..c }, Vec::new()).bio.as_deref(), Some("1"));
        assert_eq!(here_line(HereCounts { bio_bodies: 2, bio_named: 2, ..c }, Vec::new()).bio, None);
        assert!(here_line(HereCounts::default(), Vec::new()).is_empty());
    }

    fn world(id: i64, family: Family, mapped: bool) -> World {
        World { id, family, look: Look::default(), mapped }
    }

    #[test]
    fn a_world_is_green_until_every_one_of_its_kind_is_mapped() {
        let w = |listed: &[World], scanned: &[World], complete| worlds(listed, scanned, complete, None, 0, 0);
        let plain = Look::default();
        let ringed = Look { ringed: true, ..plain };
        let (earth, water) = (world(1, Family::EarthLike, true), world(2, Family::Water, true));
        let listed = [world(2, Family::Water, false), world(3, Family::Water, false), world(4, Family::Ammonia, false)];
        assert!(w(&[], &[], false).is_empty());
        assert_eq!(w(&listed[..2], &[water, earth], false), [(Family::EarthLike, plain, "1".into(), false), (Family::Water, plain, "2".into(), true)]);
        assert_eq!(w(&listed, &[World { mapped: false, ..earth }, water], true), [(Family::EarthLike, plain, "1".into(), true), (Family::Water, plain, "1".into(), false)]);
        assert_eq!(w(&listed[..2], &[World { look: ringed, ..water }], false), [(Family::Water, plain, "1".into(), true), (Family::Water, ringed, "1".into(), false)]);
    }

    #[test]
    fn the_honk_splits_its_non_body_count_into_signals_and_asteroid_clusters() {
        let count = |honk, signals| worlds(&[], &[], true, honk, signals, 0).into_iter().map(|(f, _, n, green)| (f, n, green)).collect::<Vec<_>>();
        assert_eq!(count(Some(3), 0), [(Family::Asteroid, "3".into(), false)]);
        assert_eq!(count(Some(5), 2), [(Family::Signal, "2".into(), false), (Family::Asteroid, "3".into(), false)]);
        assert_eq!(count(Some(2), 2), [(Family::Signal, "2".into(), false)]);
        assert!(count(Some(0), 0).is_empty());
        assert!(count(None, 0).is_empty());
        assert_eq!(count(None, 1), [(Family::Signal, "1".into(), false)]);
        let resolved: Vec<_> = worlds(&[], &[], true, Some(3), 2, 2).into_iter().map(|(f, _, n, green)| (f, n, green)).collect();
        assert_eq!(resolved, [(Family::Signal, "2".into(), false), (Family::Asteroid, "2".into(), false)]);
    }

    #[test]
    fn a_target_off_the_route_is_one_leg() {
        let p = build(&[hop("A", "K", 0.0)], "Z", Some("H"), None, None);
        assert_eq!(p.legs.len(), 1);
        assert_eq!(p.lookahead[0].class.as_deref(), Some("H"));
        assert_eq!(target_rgb(Some("H"), "Z"), crate::theme::STAR_BLACK_HOLE);
        assert_eq!(class_rgb(Some("Q")), Role::Warn.rgb());
        assert_eq!(target_rgb(Some("WC"), "Z"), crate::theme::STAR_WOLF_RAYET);
        assert_eq!(target_rgb(Some("K"), "Z"), class_rgb(Some("K")));
        assert_eq!(class_rgb(None), Role::Warn.rgb());
    }

    #[test]
    fn the_next_system_icon_says_whether_it_was_discovered_and_the_discoverer_goes_under_it() {
        let unseen = counts_line(Some(&SystemInfo::default()));
        assert_eq!((unseen.star_discovered, unseen.is_empty()), (Some(false), false));
        let seen = SystemInfo { bodies: 5, discovered_by: Some(("x".into(), "2021-04-22".into())), ..SystemInfo::default() };
        assert_eq!(counts_line(Some(&seen)).star_discovered, Some(true));
        assert_eq!(discoverer(Some(&seen)), Some(("x".into(), "2021-04-22".into())));
        assert_eq!(discovered_text("x", "2021-04-22"), "x '21");
        assert_eq!(discovered_text("x", ""), "x");
        assert_eq!(discoverer(Some(&SystemInfo { bodies: 5, ..SystemInfo::default() })), None);
        assert_eq!(discoverer(None), None);
    }

    #[test]
    fn the_destination_carries_its_class() {
        let route = vec![hop("A", "K", 0.0), hop("B", "M", 40.0), hop("C", "K", 80.0), hop("Screakou AA-A h182", "N", 120.0)];
        let p = build(&route, "B", None, None, None);
        let dest = p.lookahead.last().expect("a destination");
        assert_eq!((dest.system.as_str(), dest.class.as_deref()), ("Screakou AA-A h182", Some("N")));
        let last = build(&route, "Screakou AA-A h182", None, None, None);
        assert_eq!(last.lookahead.len(), 1);
    }

}
