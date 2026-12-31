use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};
use std::time::SystemTime;

use serde_json::Value;

use crate::bands::Family;
use crate::exobio::family_of_class;
use crate::game_api::journal::{LOSS_EVENTS, SALE_EVENTS, event_name, journals};
use crate::game_api::{parse, read_lossy};
use crate::jump::{star_shape, target_rgb};
use crate::publish::sold_systems;

const KEYS: [&str; 10] = [
    "\"Scan\"",
    "\"SAAScanComplete\"",
    "\"MultiSellExplorationData\"",
    "\"SellExplorationData\"",
    "\"ScanOrganic\"",
    "\"SellOrganicData\"",
    "\"Died\"",
    "\"Resurrect\"",
    "\"CodexEntry\"",
    "\"RedeemVoucher\"",
];
const GEOLOGY: [&str; 4] = ["fumarole", "gas_vents", "geysers", "lava_spouts"];
const SHIP_KEPT: [&str; 3] = ["recover", "rejoin", "handin"];
const FIRST_FOOTFALL: i64 = 5;
const MASS_FACTOR: f64 = 0.56591828;
const FIRST_DISCOVERED: f64 = 2.6;
const LEAST: f64 = 500.0;

type BodyId = (i64, i64);

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Genus(String),
    Geology,
    Planet(Family),
    Star(String),
}

impl Kind {
    fn alike(&self, other: &Kind) -> bool {
        let icon = |class: &str| (star_shape(Some(class), ""), target_rgb(Some(class), ""));
        match (self, other) {
            (Kind::Star(a), Kind::Star(b)) => icon(a) == icon(b),
            _ => self == other,
        }
    }

    fn group(&self) -> u8 {
        match self {
            Kind::Genus(_) => 0,
            Kind::Geology => 1,
            Kind::Planet(_) => 2,
            Kind::Star(_) => 3,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Lot {
    pub kind: Kind,
    pub count: usize,
    pub value: f64,
}

#[derive(Clone, Debug)]
struct Scan {
    system: String,
    plain: f64,
    kind: Kind,
    first_seen: bool,
    first_mapped: bool,
    first_footfall: Option<bool>,
}

#[derive(Clone, Debug)]
enum Event {
    Scanned(BodyId, Scan),
    Mapped(BodyId, bool),
    Sold(Vec<String>),
    Sampled { body: BodyId, species: String, genus: String, unlogged: bool },
    SamplesSold(Vec<String>),
    Voucher(f64),
    VouchersPaid,
    Died,
    ShipLost,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Unsold {
    pub lots: Vec<Lot>,
}

impl Unsold {
    fn add(&mut self, kind: Kind, value: f64) {
        match self.lots.iter_mut().find(|l| l.kind.alike(&kind)) {
            Some(lot) => {
                lot.count += 1;
                lot.value += value;
            }
            None => self.lots.push(Lot { kind, count: 1, value }),
        }
    }

    fn sum(&self, of: impl Fn(&Kind) -> bool) -> (usize, i64) {
        let (n, value) = self.lots.iter().filter(|l| of(&l.kind)).fold((0, 0.0), |(n, v), l| (n + l.count, v + l.value));
        (n, value.round() as i64)
    }

    pub fn biology(&self) -> (usize, i64) {
        self.sum(|k| matches!(k, Kind::Genus(_)))
    }

    pub fn exploration(&self) -> (usize, i64) {
        self.sum(|k| matches!(k, Kind::Planet(_) | Kind::Star(_)))
    }

    pub fn total(&self) -> i64 {
        self.sum(|_| true).1
    }
}

fn body_id(e: &Value, key: &str) -> Option<BodyId> {
    Some((e["SystemAddress"].as_i64()?, e[key].as_i64()?))
}

fn planet_price(class: &str, terraformable: bool, mass: f64) -> f64 {
    let (base, extra) = match class {
        "Metal rich body" => (21_790.0, 65_631.0),
        "Ammonia world" => (96_932.0, 0.0),
        "Sudarsky class I gas giant" => (1_656.0, 0.0),
        "Sudarsky class II gas giant" | "High metal content body" => (9_654.0, 100_677.0),
        "Water world" => (64_831.0, 116_295.0),
        "Earthlike body" => (181_126.0, 0.0),
        _ => (300.0, 93_328.0),
    };
    let k = base + if terraformable { extra } else { 0.0 };
    k + k * MASS_FACTOR * mass.powf(0.2)
}

fn star_price(class: &str, mass: f64) -> f64 {
    let k = match class {
        "N" | "H" => 22_628.0,
        "SupermassiveBlackHole" => 33.5678,
        c if c.starts_with('D') => 14_057.0,
        _ => 1_200.0,
    };
    k + mass * k / 66.25
}

impl Scan {
    fn of(e: &Value) -> Option<Scan> {
        let num = |key: &str| e[key].as_f64().unwrap_or(0.0);
        let (kind, plain) = match (e["PlanetClass"].as_str(), e["StarType"].as_str()) {
            (Some(class), _) => (Kind::Planet(family_of_class(Some(class))), planet_price(class, e["TerraformState"].as_str().is_some_and(|t| !t.is_empty()), num("MassEM"))),
            (None, Some(class)) => (Kind::Star(class.to_string()), star_price(class, num("StellarMass"))),
            _ => return None,
        };
        Some(Scan {
            system: e["StarSystem"].as_str()?.to_string(),
            plain,
            kind,
            first_seen: e["WasDiscovered"].as_bool() == Some(false),
            first_mapped: e["WasMapped"].as_bool() == Some(false),
            first_footfall: e["WasFootfalled"].as_bool().map(|w| !w),
        })
    }

    fn price(&self, mapped: Option<bool>) -> f64 {
        let mut v = self.plain;
        if let Some(efficient) = mapped.filter(|_| matches!(self.kind, Kind::Planet(_))) {
            v *= match (self.first_seen, self.first_mapped) {
                (true, true) => 3.699622554,
                (false, true) => 8.0956,
                _ => 10.0 / 3.0,
            };
            v += (v * 0.3).max(555.0);
            if efficient {
                v *= 1.25;
            }
        }
        v.max(LEAST) * if self.first_seen { FIRST_DISCOVERED } else { 1.0 }
    }
}

fn event_of(line: &str) -> Option<Event> {
    if !KEYS.iter().any(|k| line.contains(k)) {
        return None;
    }
    let e = parse(line)?;
    let species = |v: &Value| v["Species"].as_str().map(String::from);
    match event_name(&e) {
        "Scan" => Some(Event::Scanned(body_id(&e, "BodyID")?, Scan::of(&e)?)),
        "SAAScanComplete" => Some(Event::Mapped(body_id(&e, "BodyID")?, e["ProbesUsed"].as_i64()? <= e["EfficiencyTarget"].as_i64()?)),
        "MultiSellExplorationData" | "SellExplorationData" => Some(Event::Sold(sold_systems(&e))),
        "ScanOrganic" if e["ScanType"].as_str() == Some("Analyse") => {
            Some(Event::Sampled { body: body_id(&e, "Body")?, species: species(&e)?, genus: e["Genus_Localised"].as_str().or(e["Genus"].as_str())?.to_string(), unlogged: e["WasLogged"].as_bool() == Some(false) })
        }
        "SellOrganicData" => Some(Event::SamplesSold(e["BioData"].as_array()?.iter().filter_map(species).collect())),
        "CodexEntry" => {
            let name = e["Name"].as_str()?.to_lowercase();
            e["VoucherAmount"].as_f64().filter(|_| GEOLOGY.iter().any(|g| name.contains(g))).map(Event::Voucher)
        }
        "RedeemVoucher" if e["Type"].as_str() == Some("codex") => Some(Event::VouchersPaid),
        "Died" => Some(Event::Died),
        "Resurrect" if !e["Option"].as_str().is_some_and(|o| SHIP_KEPT.contains(&o)) => Some(Event::ShipLost),
        _ => None,
    }
}

pub fn changes(event: &Value) -> bool {
    ["Scan", "SAAScanComplete", "ScanOrganic", "CodexEntry"].iter().chain(&SALE_EVENTS).chain(&LOSS_EVENTS).any(|n| *n == event_name(event))
}

struct Body {
    scan: Scan,
    mapped: Option<bool>,
    sold: Option<Option<bool>>,
}

impl Body {
    fn owed(&self) -> f64 {
        self.scan.price(self.mapped) - self.sold.map_or(0.0, |mapped| self.scan.price(mapped))
    }
}

fn tally<'a>(events: impl Iterator<Item = &'a Event>, prices: &HashMap<String, i64>) -> Unsold {
    let mut bodies: HashMap<BodyId, Body> = HashMap::new();
    let mut footfall: HashMap<BodyId, bool> = HashMap::new();
    let mut samples: Vec<(&str, &str, bool)> = Vec::new();
    let mut vouchers: Vec<f64> = Vec::new();
    for event in events {
        match event {
            Event::Scanned(id, scan) => {
                if let Some(first) = scan.first_footfall {
                    footfall.entry(*id).or_insert(first);
                }
                bodies.entry(*id).or_insert_with(|| Body { scan: scan.clone(), mapped: None, sold: None });
            }
            Event::Mapped(id, efficient) => {
                if let Some(b) = bodies.get_mut(id) {
                    b.mapped.get_or_insert(*efficient);
                }
            }
            Event::Sold(systems) => bodies.values_mut().filter(|b| systems.contains(&b.scan.system)).for_each(|b| b.sold = Some(b.mapped)),
            Event::Sampled { body, species, genus, unlogged } => samples.push((species, genus, footfall.get(body).copied().unwrap_or(*unlogged))),
            Event::SamplesSold(sold) => {
                for species in sold {
                    if let Some(i) = samples.iter().rposition(|(s, ..)| s == species) {
                        samples.remove(i);
                    }
                }
            }
            Event::Voucher(amount) => vouchers.push(*amount),
            Event::VouchersPaid => vouchers.clear(),
            Event::Died => samples.clear(),
            Event::ShipLost => bodies.retain(|_, b| {
                b.mapped = b.sold.flatten();
                b.sold.is_some()
            }),
        }
    }
    let mut unsold = Unsold::default();
    for (species, genus, first) in samples {
        unsold.add(Kind::Genus(genus.to_string()), (prices.get(species).copied().unwrap_or(0) * if first { FIRST_FOOTFALL } else { 1 }) as f64);
    }
    for amount in vouchers {
        unsold.add(Kind::Geology, amount);
    }
    let mut owed: Vec<(&BodyId, &Body)> = bodies.iter().filter(|(_, b)| b.owed() > 0.0).collect();
    owed.sort_by_key(|(id, _)| **id);
    for (_, body) in owed {
        unsold.add(body.scan.kind.clone(), body.owed());
    }
    unsold.lots.sort_by(|a, b| a.kind.group().cmp(&b.kind.group()).then(b.value.total_cmp(&a.value)));
    unsold
}

type Files = HashMap<PathBuf, (SystemTime, Vec<Event>)>;

pub fn read(dir: &Path, prices: &HashMap<String, i64>) -> Unsold {
    static FILES: LazyLock<Mutex<Files>> = LazyLock::new(Mutex::default);
    let mut cache = FILES.lock().unwrap_or_else(|e| e.into_inner());
    let mut files = journals(dir);
    files.sort();
    for (path, t) in &files {
        if cache.get(path).is_none_or(|(at, _)| at != t) {
            let text = read_lossy(path).unwrap_or_default();
            cache.insert(path.clone(), (*t, text.lines().filter_map(event_of).collect()));
        }
    }
    tally(files.iter().flat_map(|(path, _)| &cache[path].1), prices)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unsold(lines: &[String]) -> Unsold {
        let events: Vec<Event> = lines.iter().filter_map(|l| event_of(l)).collect();
        tally(events.iter(), &HashMap::from([("$T_01_Name;".to_string(), 1_000_000)]))
    }

    fn scan(system: &str, body: i64, first: bool) -> String {
        format!(r#"{{ "event":"Scan", "StarSystem":"{system}", "SystemAddress":7, "BodyID":{body}, "PlanetClass":"Earthlike body", "TerraformState":"", "MassEM":1.0, "WasDiscovered":{}, "WasMapped":{}, "WasFootfalled":{} }}"#, !first, !first, !first)
    }

    fn map(body: i64) -> String {
        format!(r#"{{ "event":"SAAScanComplete", "SystemAddress":7, "BodyID":{body}, "ProbesUsed":4, "EfficiencyTarget":6 }}"#)
    }

    fn sell(system: &str) -> String {
        format!(r#"{{ "event":"MultiSellExplorationData", "Discovered":[ {{ "SystemName":"{system}", "NumBodies":1 }} ], "BaseValue":1 }}"#)
    }

    fn sample(body: i64) -> String {
        format!(r#"{{ "event":"ScanOrganic", "ScanType":"Analyse", "Genus_Localised":"Tussock", "Species":"$T_01_Name;", "WasLogged":false, "SystemAddress":7, "Body":{body} }}"#)
    }

    fn died(option: &str) -> [String; 2] {
        [r#"{ "event":"Died" }"#.to_string(), format!(r#"{{ "event":"Resurrect", "Option":"{option}", "Cost":0 }}"#)]
    }

    #[test]
    fn a_star_and_a_planet_are_priced_as_the_game_paid_for_them() {
        assert_eq!((star_price("K", 0.519531).round(), star_price("L", 0.179688).round()), (1_209.0, 1_203.0));
        let earth = 181_126.0 * (1.0 + MASS_FACTOR);
        assert_eq!(unsold(&[scan("X", 1, false)]).exploration().1, earth.round() as i64);
        assert_eq!(unsold(&[scan("X", 1, true), map(1)]).exploration().1, (earth * 3.699622554 * 1.3 * 1.25 * 2.6).round() as i64);
    }

    #[test]
    fn a_sale_takes_its_systems_and_a_later_map_owes_only_the_difference() {
        let left = unsold(&[scan("X", 1, false), scan("Y", 2, false), sell("X"), scan("X", 1, false)]);
        assert_eq!(left.exploration().0, 1);
        let mapped = unsold(&[scan("X", 1, false), sell("X"), map(1)]);
        let whole = unsold(&[scan("X", 1, false), map(1)]);
        assert!((whole.exploration().1 - mapped.exploration().1 - unsold(&[scan("X", 1, false)]).exploration().1).abs() <= 1);
        assert_eq!(unsold(&[scan("X", 1, false), map(1), sell("X")]), Unsold::default());
    }

    #[test]
    fn samples_pay_five_times_on_a_first_footfall_and_leave_when_sold() {
        let sold = r#"{ "event":"SellOrganicData", "BioData":[ { "Species":"$T_01_Name;", "Value":1000000, "Bonus":0 } ] }"#.to_string();
        let both = [scan("X", 1, true), scan("X", 2, false), sample(1), sample(2)];
        assert_eq!(unsold(&both).biology(), (2, 6_000_000));
        assert_eq!(unsold(&[both.to_vec(), vec![sold]].concat()).biology().1, 5_000_000);
        assert_eq!(unsold(&[sample(9)]).biology().1, 5_000_000);
    }

    #[test]
    fn any_death_loses_the_samples_and_only_a_lost_ship_loses_the_scans() {
        let flown = vec![scan("X", 1, false), sample(1)];
        let after = |option: &str| unsold(&[flown.clone(), died(option).to_vec()].concat());
        assert_eq!((after("recover").exploration().0, after("recover").biology().0), (1, 0));
        assert_eq!(after("rebuy"), Unsold::default());
        let again = [flown, died("rebuy").to_vec(), vec![scan("X", 1, false)]].concat();
        assert_eq!(unsold(&again).exploration().0, 1);
    }

    fn star(body: i64, class: &str) -> String {
        format!(r#"{{ "event":"Scan", "StarSystem":"X", "SystemAddress":7, "BodyID":{body}, "StarType":"{class}", "StellarMass":1.0, "WasDiscovered":true }}"#)
    }

    fn geology(voucher: &str) -> String {
        format!(r#"{{ "event":"CodexEntry", "Name":"$Codex_Ent_Gas_Vents_SilicateMagma_Name;"{voucher} }}"#)
    }

    #[test]
    fn each_kind_is_one_lot_biology_first_and_stars_with_one_icon_count_together() {
        let all = unsold(&[star(1, "DA"), star(2, "M"), star(3, "DC"), scan("X", 4, false), scan("X", 5, false), sample(4), geology(r#", "VoucherAmount":50000"#), geology("")]);
        let lots: Vec<(&Kind, usize)> = all.lots.iter().map(|l| (&l.kind, l.count)).collect();
        let kinds = [Kind::Genus("Tussock".into()), Kind::Geology, Kind::Planet(Family::EarthLike), Kind::Star("DA".into()), Kind::Star("M".into())];
        assert_eq!(lots, kinds.iter().zip([1, 1, 2, 2, 1]).collect::<Vec<_>>());
        assert_eq!(all.total(), all.biology().1 + all.exploration().1 + 50_000);
    }

    #[test]
    fn a_geology_voucher_outlives_a_death_and_leaves_when_redeemed() {
        let found = [vec![geology(r#", "VoucherAmount":50000"#)], died("rebuy").to_vec()].concat();
        assert_eq!(unsold(&found).total(), 50_000);
        let redeem = |kind: &str| unsold(&[found.clone(), vec![format!(r#"{{ "event":"RedeemVoucher", "Type":"{kind}", "Amount":37500 }}"#)]].concat()).total();
        assert_eq!((redeem("bounty"), redeem("codex")), (50_000, 0));
    }
}
