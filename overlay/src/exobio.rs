use std::collections::{BTreeMap, BTreeSet, HashMap};

use serde_json::{Value, json};

use crate::bands::{Family, Look};
use crate::ggg;
use crate::database::{ExoSystemRow, GenusOdds, SystemBodyRow, SystemMap};
use crate::game_api::journal::{self, SignalKind};
use crate::jump::{WORLDS, World};
use crate::lookup::KnownBody;
use crate::table::light_years;
use crate::theme::{CLOCK_TEXT, Rgb, Role};

pub const BIO: &str = "$SAA_SignalType_Biological;";
const GEO: &str = "$SAA_SignalType_Geological;";
pub const NEARBY_ROWS: i64 = 8;
pub const SAMPLES: u8 = 3;
const BROWN_DWARF_T: &str = "T";
const BROWN_DWARF_Y: &str = "Y";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Body {
    pub name: String,
    pub cls: Option<String>,
    pub atmo: Option<String>,
    pub air: Option<String>,
    pub look: Look,
    pub temp: Option<f64>,
    pub ls: Option<f64>,
    pub landable: Option<bool>,
    pub volcanism: Option<String>,
    pub known: bool,
    pub bio: i64,
    pub geo: i64,
    pub genera: BTreeSet<String>,
    pub logged: BTreeSet<String>,
    pub logged_genera: BTreeSet<String>,
    pub species: BTreeMap<String, String>,
    pub codex: BTreeSet<String>,
    pub footfalled: Option<bool>,
    pub green_predicted: bool,
    pub parents: Vec<i64>,
    pub variants: BTreeSet<String>,
    pub materials: BTreeSet<String>,
    pub mass: Option<f64>,
    pub terraformable: bool,
    pub discovered: Option<bool>,
    pub mapped_before: Option<bool>,
}

impl Body {
    pub fn dss(&self) -> Option<f64> {
        let first = |was: Option<bool>| was == Some(false);
        Some(crate::dss::mapped_value(self.cls.as_deref()?, self.terraformable, self.mass?, first(self.discovered), first(self.mapped_before)))
    }

    fn named(&self) -> BTreeSet<&String> {
        self.genera.iter().chain(self.species.keys()).chain(&self.logged_genera).collect()
    }

    fn all_named(&self) -> bool {
        self.bio > 0 && (!self.genera.is_empty() || self.named().len() as i64 >= self.bio)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Sampling {
    pub body: i64,
    pub genus: Option<String>,
    pub species: Option<String>,
    pub count: u8,
    pub sites: Vec<[f64; 2]>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Surface {
    pub lat: f64,
    pub lon: f64,
    pub radius: f64,
    pub heading: Option<f64>,
}

impl Surface {
    pub fn metres_to(&self, site: [f64; 2]) -> f64 {
        let (p1, p2) = (self.lat.to_radians(), site[0].to_radians());
        let (dp, dl) = (p2 - p1, (site[1] - self.lon).to_radians());
        let h = (dp / 2.0).sin().powi(2) + p1.cos() * p2.cos() * (dl / 2.0).sin().powi(2);
        2.0 * self.radius * h.sqrt().min(1.0).asin()
    }

    fn offset_to(&self, site: [f64; 2]) -> [f64; 2] {
        let (p1, p2) = (self.lat.to_radians(), site[0].to_radians());
        let dl = (site[1] - self.lon).to_radians();
        let bearing = (dl.sin() * p2.cos()).atan2(p1.cos() * p2.sin() - p1.sin() * p2.cos() * dl.cos());
        let d = self.metres_to(site);
        [d * bearing.sin(), d * bearing.cos()]
    }

    pub fn way_clear(&self, sites: &[[f64; 2]], need: f64) -> Option<f64> {
        let heading = self.heading?.to_radians();
        let sites: Vec<[f64; 2]> = sites.iter().map(|&s| self.offset_to(s)).collect();
        if sites.iter().all(|s| s[0].hypot(s[1]) >= need) {
            return None;
        }
        let mut exits = Vec::new();
        for (i, s) in sites.iter().enumerate() {
            let d = s[0].hypot(s[1]);
            let away = if d < STANDING_ON_M { [heading.sin(), heading.cos()] } else { [-s[0] / d, -s[1] / d] };
            exits.push([s[0] + away[0] * need, s[1] + away[1] * need]);
            for t in &sites[i + 1..] {
                let (x, y) = ((t[0] - s[0]) / 2.0, (t[1] - s[1]) / 2.0);
                let half = x.hypot(y);
                if half > 0.0 && half < need {
                    let k = (need * need - half * half).sqrt() / half;
                    exits.extend([1.0, -1.0].map(|side| [s[0] + x - side * k * y, s[1] + y + side * k * x]));
                }
            }
        }
        let clear = |e: &[f64; 2]| sites.iter().all(|s| (e[0] - s[0]).hypot(e[1] - s[1]) >= need * 0.999);
        let exit = exits.into_iter().filter(clear).min_by(|a, b| a[0].hypot(a[1]).total_cmp(&b[0].hypot(b[1])))?;
        Some((exit[0].atan2(exit[1]) - heading).rem_euclid(std::f64::consts::TAU))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Surveyed {
    Star(String, bool),
    Planets(Family, Look),
}

const BELT_CLUSTER: &str = "Belt Cluster";
const RING: &str = "Ring";
const STANDING_ON_M: f64 = 0.5;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Here {
    pub address: Option<i64>,
    pub system: Option<String>,
    pub star: Option<String>,
    pending: Option<(i64, String)>,
    pub bodies: BTreeMap<i64, Body>,
    pub body_count: Option<i64>,
    pub non_body: Option<i64>,
    pub signals: BTreeSet<String>,
    pub stations: BTreeSet<String>,
    pub carriers: BTreeSet<String>,
    early_signals: Option<(i64, Vec<Value>)>,
    pub phenomena: bool,
    pub belt_clusters: BTreeSet<i64>,
    pub complete: bool,
    pub all_found: bool,
    pub star_discovered: Option<bool>,
    pub first: bool,
    pub scanned: BTreeSet<i64>,
    pub mapped: BTreeSet<i64>,
    pub green: BTreeSet<i64>,
    pub stars: BTreeMap<i64, String>,
    ringed_stars: BTreeSet<i64>,
    pub sampling: Option<Sampling>,
    green_codex: Option<String>,
    last_giant: Option<(String, i64)>,
}

fn is_giant(class: &str) -> bool {
    let c = class.to_lowercase();
    c.contains("gas giant") || c == "water giant"
}

fn id(e: &Value, key: &str) -> Option<i64> {
    e.get(key).and_then(Value::as_i64)
}

fn text<'a>(e: &'a Value, key: &str) -> Option<&'a str> {
    e.get(key).and_then(Value::as_str)
}

fn ringed(e: &Value) -> bool {
    e.get("Rings").and_then(Value::as_array).is_some_and(|r| r.iter().any(|r| text(r, "Name").is_some_and(|n| n.ends_with(RING))))
}

impl Here {
    pub fn at(address: i64, system: &str) -> Here {
        Here { address: Some(address), system: Some(system.to_string()), ..Here::default() }
    }

    fn body(&mut self, e: &Value, key: &str) -> Option<&mut Body> {
        if id(e, "SystemAddress").is_none() || id(e, "SystemAddress") != self.address {
            return None;
        }
        let body = self.bodies.entry(id(e, key)?).or_default();
        if let Some(name) = text(e, "BodyName") {
            body.name = name.to_string();
        }
        Some(body)
    }

    fn signal(&mut self, e: &Value) -> bool {
        self.phenomena |= journal::is_phenomena(e);
        let named = match journal::signal_kind(e) {
            SignalKind::Carrier => &mut self.carriers,
            SignalKind::Station => &mut self.stations,
            SignalKind::Other => &mut self.signals,
        };
        text(e, "SignalName").is_some_and(|name| named.insert(name.to_string()))
    }

    pub fn non_body_unported(&self) -> Option<i64> {
        self.non_body.map(|n| n - (self.stations.len() + self.carriers.len()) as i64)
    }

    pub fn fold(&mut self, e: &Value) -> bool {
        match text(e, "event").unwrap_or("") {
            "StartJump" if text(e, "JumpType") == Some("Hyperspace") => {
                if let (Some(a), Some(c)) = (id(e, "SystemAddress"), text(e, "StarClass")) {
                    self.pending = Some((a, c.to_string()));
                }
                false
            }
            "FSDJump" | "CarrierJump" | "Location" => {
                let address = id(e, "SystemAddress");
                if address.is_none() || address == self.address {
                    return false;
                }
                let star = self.pending.take().filter(|(a, _)| Some(*a) == address).map(|(_, c)| c);
                let early = self.early_signals.take().filter(|(a, _)| Some(*a) == address).map(|(_, signals)| signals);
                *self = Here { address, system: text(e, "StarSystem").map(String::from), star, ..Here::default() };
                for signal in early.iter().flatten() {
                    self.signal(signal);
                }
                true
            }
            "Scan" if text(e, "StarType").is_some() => {
                if id(e, "SystemAddress") != self.address || self.address.is_none() {
                    return false;
                }
                let mut changed = id(e, "BodyID").is_some_and(|b| self.scanned.insert(b)) | self.note_first(e);
                if let (Some(b), Some(t)) = (id(e, "BodyID"), text(e, "StarType")) {
                    changed |= self.stars.insert(b, t.to_string()).as_deref() != Some(t);
                    changed |= ringed(e) && self.ringed_stars.insert(b);
                }
                let arrival = e.get("DistanceFromArrivalLS").and_then(Value::as_f64).is_some_and(|d| d < 1e-3);
                if !arrival {
                    return changed;
                }
                let star = text(e, "StarType").map(String::from);
                let discovered = e.get("WasDiscovered").and_then(Value::as_bool);
                changed |= star != self.star || discovered != self.star_discovered;
                self.star = star;
                self.star_discovered = discovered;
                changed
            }
            "Scan" if text(e, "BodyName").is_some_and(|n| n.contains(BELT_CLUSTER)) => {
                id(e, "SystemAddress") == self.address && self.address.is_some() && id(e, "BodyID").is_some_and(|b| self.belt_clusters.insert(b))
            }
            "Scan" if text(e, "PlanetClass").is_some() => {
                let fresh = id(e, "SystemAddress") == self.address && id(e, "BodyID").is_some_and(|b| self.scanned.insert(b));
                let fresh = self.note_first(e) | fresh;
                let Some(body) = self.body(e, "BodyID") else { return false };
                let before = body.clone();
                body.cls = text(e, "PlanetClass").map(String::from);
                body.atmo = text(e, "Atmosphere").filter(|a| !a.is_empty()).map(String::from);
                body.air = text(e, "Atmosphere").map(|a| air_words(a, text(e, "AtmosphereType")));
                body.look = Look::of(family_of_class(body.cls.as_deref()), text(e, "AtmosphereType"), ringed(e));
                body.temp = e.get("SurfaceTemperature").and_then(Value::as_f64);
                body.ls = e.get("DistanceFromArrivalLS").and_then(Value::as_f64);
                body.landable = e.get("Landable").and_then(Value::as_bool);
                body.volcanism = text(e, "Volcanism").filter(|v| !v.is_empty()).map(String::from);
                body.known = true;
                body.footfalled = e.get("WasFootfalled").and_then(Value::as_bool);
                body.mass = e.get("MassEM").and_then(Value::as_f64);
                body.terraformable = matches!(text(e, "TerraformState"), Some("Terraformable" | "Terraforming"));
                body.discovered = e.get("WasDiscovered").and_then(Value::as_bool);
                body.mapped_before = e.get("WasMapped").and_then(Value::as_bool);
                body.parents = e
                    .get("Parents")
                    .and_then(Value::as_array)
                    .map(|p| p.iter().filter_map(|p| id(p, "Star")).collect())
                    .unwrap_or_default();
                body.materials = e
                    .get("Materials")
                    .and_then(Value::as_array)
                    .map(|m| m.iter().filter_map(|m| text(m, "Name")).map(str::to_lowercase).collect())
                    .unwrap_or_default();
                let num = |k: &str| e.get(k).and_then(Value::as_f64);
                let giant = body.cls.as_deref().is_some_and(is_giant);
                body.green_predicted = match (giant, body.cls.as_deref(), body.temp, num("MassEM"), num("Radius")) {
                    (true, Some(c), Some(t), Some(m), Some(r)) => ggg::predict(c, t, m, r).is_green(),
                    _ => false,
                };
                let changed = *body != before || fresh;
                let (Some(at), Some(b)) = (text(e, "timestamp").map(String::from), id(e, "BodyID")) else { return changed };
                if !giant {
                    return changed;
                }
                if self.green_codex.as_deref() == Some(at.as_str()) {
                    self.green_codex = None;
                    return self.green.insert(b) || changed;
                }
                self.last_giant = Some((at, b));
                changed
            }
            "FSSBodySignals" | "SAASignalsFound" => {
                let count = |kind: &str| {
                    e.get("Signals")
                        .and_then(Value::as_array)
                        .and_then(|s| s.iter().find(|s| text(s, "Type") == Some(kind)).and_then(|s| id(s, "Count")))
                        .unwrap_or(0)
                };
                let (bio, geo) = (count(BIO), count(GEO));
                let genera: BTreeSet<String> = e
                    .get("Genuses")
                    .and_then(Value::as_array)
                    .map(|g| g.iter().filter_map(|g| text(g, "Genus_Localised").or_else(|| text(g, "Genus"))).map(String::from).collect())
                    .unwrap_or_default();
                let Some(body) = self.body(e, "BodyID") else { return false };
                let before = body.clone();
                (body.bio, body.geo, body.known) = (bio, geo, true);
                if !genera.is_empty() {
                    body.genera = genera;
                }
                *body != before
            }
            "SAAScanComplete" if id(e, "SystemAddress") == self.address && self.address.is_some() => {
                id(e, "BodyID").is_some_and(|b| self.mapped.insert(b))
            }
            "FSSAllBodiesFound" if id(e, "SystemAddress") == self.address && self.address.is_some() => {
                let count = id(e, "Count").or(self.body_count);
                let changed = !self.complete || count != self.body_count;
                self.complete = true;
                self.body_count = count;
                changed
            }
            "FSSDiscoveryScan" if id(e, "SystemAddress") == self.address && self.address.is_some() => {
                let (count, non_body) = (id(e, "BodyCount"), id(e, "NonBodyCount"));
                let all_found = e.get("Progress").and_then(Value::as_f64).is_some_and(|p| p >= 1.0);
                let changed = count != self.body_count || non_body != self.non_body || all_found != self.all_found;
                self.all_found = all_found;
                self.body_count = count;
                self.non_body = non_body;
                changed
            }
            "FSSSignalDiscovered" => {
                let Some(address) = id(e, "SystemAddress") else { return false };
                if Some(address) == self.address {
                    return self.signal(e);
                }
                match &mut self.early_signals {
                    Some((a, signals)) if *a == address => signals.push(e.clone()),
                    early => *early = Some((address, vec![e.clone()])),
                }
                false
            }
            "CodexEntry" => {
                if id(e, "SystemAddress").is_none() || id(e, "SystemAddress") != self.address {
                    return false;
                }
                self.phenomena |= journal::is_phenomena(e);
                if let (Some(name), Some(body)) = (text(e, "Name").map(codex_key), self.body(e, "BodyID")) {
                    body.codex.insert(name);
                }
                if !text(e, "Name").is_some_and(ggg::is_green_codex) {
                    return true;
                }
                let at = text(e, "timestamp").map(String::from);
                match self.last_giant.take() {
                    Some((when, b)) if Some(&when) == at.as_ref() => {
                        self.green.insert(b);
                    }
                    _ => self.green_codex = at,
                }
                true
            }
            "ScanOrganic" => {
                let scan = text(e, "ScanType").unwrap_or("");
                let key = text(e, "Species").map(String::from);
                let species = text(e, "Species_Localised").or_else(|| text(e, "Species")).map(String::from);
                let genus = text(e, "Genus_Localised").or_else(|| text(e, "Genus")).map(String::from);
                let Some(at) = id(e, "Body") else { return false };
                let Some(body) = self.body(e, "Body") else { return false };
                let before = body.clone();
                if let (Some(g), Some(s)) = (&genus, species) {
                    body.species.insert(g.clone(), s);
                }
                body.variants.extend(text(e, "Variant").map(codex_key));
                if scan == "Analyse" {
                    body.logged_genera.extend(genus.clone());
                    body.logged.extend(key.clone());
                }
                let changed = *body != before;
                let sampling = match (scan, self.sampling.take()) {
                    ("Log", _) => Some(Sampling { body: at, genus, species: key, count: 1, sites: Vec::new() }),
                    ("Sample", Some(s)) if s.body == at && s.genus == genus => Some(Sampling { count: (s.count + 1).min(SAMPLES), ..s }),
                    ("Sample", _) => Some(Sampling { body: at, genus, species: key, count: 2, sites: Vec::new() }),
                    ("Analyse", _) => None,
                    (_, kept) => kept,
                };
                let moved = sampling != self.sampling;
                self.sampling = sampling;
                changed || moved
            }
            _ => false,
        }
    }

    pub fn sampled_at(&mut self, at: Surface) {
        if let Some(s) = self.sampling.as_mut() {
            s.sites.push([at.lat, at.lon]);
        }
    }

    fn note_first(&mut self, e: &Value) -> bool {
        let first = self.address.is_some() && id(e, "SystemAddress") == self.address && e.get("WasDiscovered").and_then(Value::as_bool) == Some(false);
        let changed = first && !self.first;
        self.first |= first;
        changed
    }

    pub fn bodies_unscanned(&self, known: &BTreeSet<i64>) -> bool {
        !self.complete && !self.all_found && self.body_count.is_some_and(|n| (self.scanned.union(known).count() as i64) < n)
    }

    pub fn bodies_left(&self) -> Option<usize> {
        let count = self.body_count.filter(|_| !self.complete && !self.all_found)?;
        Some((count.max(0) as usize).saturating_sub(self.scanned.len()))
    }

    pub fn survey(&self, map: &SystemMap) -> Vec<(Surveyed, usize, bool)> {
        let mut stars: Vec<(Surveyed, usize, bool)> = Vec::new();
        for (id, class) in &self.stars {
            let star = Surveyed::Star(class.clone(), self.ringed_stars.contains(id));
            match stars.iter_mut().find(|(s, ..)| *s == star) {
                Some((_, n, _)) => *n += 1,
                None => stars.push((star, 1, false)),
            }
        }
        let planets = |f: Family| {
            let mut looks: BTreeMap<Look, (usize, bool)> = BTreeMap::new();
            for (id, b) in self.scanned_planets().filter(|(_, b)| family_of_class(b.cls.as_deref()) == f) {
                let tally = looks.entry(b.look).or_default();
                tally.0 += 1;
                tally.1 |= !self.mapped.contains(&id) && odds_on(map, self.short(&b.name)).iter().any(|g| g.new);
            }
            looks.into_iter().map(move |(look, (n, new))| (Surveyed::Planets(f, look), n, new))
        };
        stars.into_iter().chain([Family::Gas, Family::MetalRich, Family::HighMetal, Family::Rock, Family::RockyIce, Family::Ice].into_iter().flat_map(planets)).collect()
    }

    fn scanned_planets(&self) -> impl Iterator<Item = (i64, &Body)> {
        self.bodies.iter().filter(|(id, b)| self.scanned.contains(id) && b.cls.is_some()).map(|(id, b)| (*id, b))
    }

    pub fn all_scanned(&self) -> bool {
        self.complete || self.body_count.is_some_and(|n| n > 0 && self.scanned.len() as i64 >= n)
    }

    pub fn worlds(&self) -> Vec<World> {
        self.scanned_planets()
            .map(|(id, b)| World { id, family: family_of_class(b.cls.as_deref()), look: b.look, mapped: self.mapped.contains(&id) })
            .filter(|w| WORLDS.contains(&w.family))
            .collect()
    }

    pub fn look_of(&self, short: &str) -> Look {
        self.bodies.values().find(|b| self.short(&b.name).eq_ignore_ascii_case(short)).map(|b| b.look).unwrap_or_default()
    }

    pub fn green_giants(&self) -> (usize, usize) {
        let predicted = self.bodies.iter().filter(|(id, b)| b.green_predicted && !self.green.contains(id)).count();
        (self.green.len(), predicted)
    }

    pub fn signals(&self) -> (usize, i64, i64) {
        let bio_bodies = self.bodies.values().filter(|b| b.bio > 0).count();
        (bio_bodies, self.bodies.values().map(|b| b.bio).sum(), self.bodies.values().map(|b| b.geo).sum())
    }

    pub fn bio_named(&self) -> usize {
        self.bodies.values().filter(|b| b.all_named()).count()
    }

    pub fn body_name(&self, (address, body): (i64, i64)) -> Option<&str> {
        self.bodies.get(&body).filter(|_| self.address == Some(address)).map(|b| b.name.as_str())
    }

    fn short<'a>(&self, name: &'a str) -> &'a str {
        self.system.as_deref().and_then(|s| name.strip_prefix(s)?.strip_prefix(' ')).unwrap_or(name)
    }

    pub fn recalled(&self, earlier: &[Value], visit: &[Value]) -> Here {
        let mut here = Here { address: self.address, system: self.system.clone(), star: self.star.clone(), ..Here::default() };
        for e in earlier.iter().chain(visit) {
            here.fold(e);
        }
        Here { signals: self.signals.clone(), stations: self.stations.clone(), carriers: self.carriers.clone(), early_signals: self.early_signals.clone(), phenomena: self.phenomena || here.phenomena, sampling: self.sampling.clone(), pending: self.pending.clone(), ..here }
    }

    pub fn seed(&mut self, known: &[KnownBody]) -> bool {
        let mut changed = false;
        for k in known {
            let body = self.bodies.entry(k.id).or_default();
            let before = body.clone();
            if body.name.is_empty() {
                body.name = k.name.clone();
            }
            if body.cls.is_none() {
                body.cls = k.cls.clone();
                body.atmo = k.atmo.clone();
                body.air = k.air.clone();
                body.look = k.look;
                body.temp = k.temp;
                body.landable = k.landable;
                body.volcanism = k.volcanism.clone();
            }
            body.ls = body.ls.or(k.ls);
            body.known |= k.known;
            if body.bio == 0 {
                body.bio = k.bio;
            }
            if body.geo == 0 {
                body.geo = k.geo;
            }
            changed |= *body != before;
        }
        changed
    }

    pub fn colour_star(&self, body: &Body) -> Option<&str> {
        for star in &body.parents {
            match self.stars.get(star).map(String::as_str) {
                Some(BROWN_DWARF_T | BROWN_DWARF_Y) => continue,
                found => return found,
            }
        }
        None
    }

    pub fn json(&self) -> String {
        let bodies: Vec<Value> = self
            .bodies
            .iter()
            .map(|(id, b)| {
                json!({
                    "body": self.short(&b.name),
                    "cls": b.cls,
                    "atmo": b.atmo,
                    "temp": b.temp,
                    "ls": b.ls,
                    "landable": b.landable,
                    "volcanism": b.volcanism,
                    "known": b.known,
                    "bio": b.bio,
                    "geo": b.geo,
                    "genera": b.genera,
                    "logged": b.logged.len(),
                    "logged_genera": b.logged_genera,
                    "footfalled": b.footfalled,
                    "parent_star": self.colour_star(b),
                    "variants": b.variants,
                    "materials": b.materials,
                    "dss": b.dss(),
                    "mapped": self.mapped.contains(id),
                })
            })
            .collect();
        Value::Array(bodies).to_string()
    }
}

pub fn credits(cr: Option<f64>) -> String {
    match cr {
        Some(v) if v >= 1e9 => format!("{:.1}G", v / 1e9),
        Some(v) if v >= 1e6 => format!("{:.1}M", v / 1e6),
        Some(v) if v > 0.0 => format!("{:.0}k", v / 1e3),
        _ => "-".to_string(),
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Sheet {
    pub title: String,
    pub heads: Vec<&'static str>,
    pub right: Vec<bool>,
    pub rows: Vec<(Vec<String>, Role)>,
    pub tints: Vec<(usize, usize, Rgb)>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum RowIcon {
    Genus(String),
    Dna,
    Volcano,
}

impl Sheet {
    pub fn rgb(&self, row: usize, col: usize) -> Rgb {
        self.tints.iter().find(|(r, c, _)| (*r, *c) == (row, col)).map_or(self.rows[row].1.rgb(), |(.., rgb)| *rgb)
    }
}

fn odds_on<'a>(map: &'a SystemMap, short: &str) -> &'a [GenusOdds] {
    map.bodies.iter().find(|r| r.body.eq_ignore_ascii_case(short)).map(|r| r.genera.as_slice()).unwrap_or_default()
}

pub fn revealed_genera(here: &Here, map: &SystemMap) -> Vec<(String, String, bool)> {
    let mut by_genus: BTreeMap<&str, (usize, bool)> = BTreeMap::new();
    for body in here.bodies.values() {
        let odds = odds_on(map, here.short(&body.name));
        for g in body.named().into_iter().filter(|g| !body.logged_genera.contains(*g)) {
            let entry = by_genus.entry(g.as_str()).or_default();
            entry.0 += 1;
            entry.1 |= odds.iter().any(|o| &o.genus == g && o.new);
        }
    }
    by_genus.into_iter().map(|(g, (n, new))| (g.to_string(), n.to_string(), new)).collect()
}

pub fn unnamed_bio_new(here: &Here, map: &SystemMap) -> bool {
    let named: BTreeSet<&str> = here.bodies.values().filter(|b| b.all_named()).map(|b| here.short(&b.name)).collect();
    map.bodies.iter().filter(|r| !named.contains(r.body.as_str())).any(|r| r.genera.iter().any(|g| g.new))
}

pub fn geo_rgb(new: bool) -> Rgb {
    if new { Role::Confirmed.rgb() } else { CLOCK_TEXT }
}

fn bio_text(r: &SystemBodyRow) -> Option<String> {
    (r.genera.is_empty() && r.bio > r.logged).then(|| if r.logged == 0 { r.bio.to_string() } else { format!("{}/{}", r.logged, r.bio) })
}

fn genus_text(g: &GenusOdds) -> String {
    match g.chance {
        Some(p) => format!("{:.0}%", p * 100.0),
        None => credits(g.cr),
    }
}

pub fn family_of_class(class: Option<&str>) -> Family {
    let c = class.unwrap_or("").to_lowercase();
    match c.as_str() {
        "earthlike body" | "earth-like world" => Family::EarthLike,
        "water world" => Family::Water,
        "ammonia world" => Family::Ammonia,
        c if c.contains("giant") => Family::Gas,
        c if c.contains("high metal") => Family::HighMetal,
        c if c.contains("metal") => Family::MetalRich,
        c if c.contains("rocky ice") => Family::RockyIce,
        c if c.contains("icy") => Family::Ice,
        _ => Family::Rock,
    }
}

fn family_of(kind: &str) -> Family {
    match kind {
        "Earth-like" => Family::EarthLike,
        "Water world" => Family::Water,
        "Ammonia world" => Family::Ammonia,
        "Icy" => Family::Ice,
        "Rocky ice" => Family::RockyIce,
        "HMC" => Family::HighMetal,
        "Metal-rich" => Family::MetalRich,
        k if k.contains("giant") => Family::Gas,
        _ => Family::Rock,
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct GenusCell {
    pub genus: String,
    pub text: String,
    pub new: bool,
    pub rare: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BodyLine {
    pub family: Family,
    pub look: Look,
    pub name: String,
    pub flag: bool,
    pub genera: Vec<GenusCell>,
    pub bio: Option<String>,
    pub geo: Option<(String, Rgb)>,
    pub pois: Option<String>,
    pub dss: Option<String>,
    pub value: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BodyList {
    pub total: String,
    pub lines: Vec<BodyLine>,
}

fn designation_order(body: &str) -> Vec<(bool, u64, String)> {
    body.split_whitespace().map(|t| t.parse::<u64>().map_or_else(|_| (true, 0, t.to_lowercase()), |n| (false, n, String::new()))).collect()
}

pub fn body_list(here: &Here, map: &SystemMap) -> Option<BodyList> {
    if map.bodies.is_empty() {
        return None;
    }
    let mut ordered: Vec<&SystemBodyRow> = map.bodies.iter().collect();
    ordered.sort_by_cached_key(|r| designation_order(&r.body));
    let lines = ordered
        .into_iter()
        .map(|r| BodyLine {
            family: family_of(&r.kind),
            look: here.look_of(&r.body),
            name: r.body.to_uppercase(),
            flag: r.first_footfall,
            genera: r.genera.iter().map(|g| GenusCell { genus: g.genus.clone(), text: genus_text(g), new: g.new, rare: g.rare }).collect(),
            bio: bio_text(r),
            geo: (r.geo > 0).then(|| (r.geo.to_string(), geo_rgb(r.geo_new == Some(true)))),
            pois: (r.pois > 0).then(|| r.pois.to_string()),
            dss: r.dss.filter(|v| *v > 0.0).map(|v| credits(Some(v))),
            value: r.cr.filter(|v| *v > 0.0).map_or_else(String::new, |v| credits(Some(v))),
        })
        .collect();
    let total: f64 = map.bodies.iter().filter_map(|r| r.cr).sum();
    Some(BodyList { total: credits(Some(total)), lines })
}

pub fn system_sheets(map: &SystemMap) -> Vec<Sheet> {
    if map.pois.is_empty() {
        return Vec::new();
    }
    vec![Sheet {
        title: "Points of interest".to_string(),
        heads: vec!["POI", "CLASS", "BODY"],
        right: vec![false, false, false],
        rows: map.pois.iter().map(|(poi, class, bodies)| (vec![poi.clone(), class.clone(), bodies.clone()], Role::Poi)).collect(),
        tints: Vec::new(),
    }]
}

fn distance_cell(s: &Sampling, at: Option<Surface>, colony: &HashMap<String, f64>) -> Option<(String, Rgb)> {
    let nearest = s.sites.iter().map(|&site| at.map(|a| a.metres_to(site))).min_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal))??;
    if s.count >= SAMPLES {
        return None;
    }
    let need = s.species.as_ref().and_then(|k| colony.get(k)).copied();
    Some(match need {
        Some(m) => (format!("{nearest:.0}/{m:.0} m"), if nearest >= m { Role::Confirmed.rgb() } else { Role::Warn.rgb() }),
        None => (format!("{nearest:.0} m"), CLOCK_TEXT),
    })
}

fn way_out(s: &Sampling, at: Option<Surface>, colony: &HashMap<String, f64>) -> Option<f64> {
    let need = colony.get(s.species.as_ref()?).copied()?;
    at.filter(|_| s.count < SAMPLES)?.way_clear(&s.sites, need)
}

pub fn codex_key(name: &str) -> String {
    let lower = name.to_lowercase();
    let bare = lower.strip_prefix('$').unwrap_or(&lower);
    bare.strip_suffix("_name;").unwrap_or(bare).to_string()
}

fn surface_body<'a>(here: &'a Here, body_name: &'a str) -> Option<(i64, &'a Body, &'a str)> {
    let (&id, body) = here.bodies.iter().find(|(_, b)| b.name.eq_ignore_ascii_case(body_name))?;
    Some((id, body, here.short(body_name)))
}

fn types_scanned(body: &Body, geology: &[(String, String)]) -> i64 {
    body.codex.iter().filter(|c| geology.iter().any(|(g, _)| g == *c)).count() as i64
}

#[derive(Clone, Debug, PartialEq)]
pub struct SurfaceItem {
    pub icon: RowIcon,
    pub rare: bool,
    pub way: Option<f64>,
    pub cells: Vec<(String, Rgb)>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SurfaceLine {
    pub system: Option<String>,
    pub body: String,
    pub items: Vec<SurfaceItem>,
    pub hints: Vec<(String, String)>,
}

const NO_TERRAIN: &str = "unknown";

pub fn terrain_hints(here: &Here, body_name: &str, terrain: &HashMap<String, String>) -> Vec<(String, String)> {
    let Some((_, body, _)) = surface_body(here, body_name).filter(|_| !terrain.is_empty()) else { return Vec::new() };
    body.named()
        .into_iter()
        .filter(|g| !body.logged_genera.contains(*g))
        .map(|g| {
            let hint = body.species.get(g).and_then(|s| terrain.get(s)).or_else(|| terrain.get(g));
            (g.clone(), hint.map_or(NO_TERRAIN, String::as_str).to_string())
        })
        .collect()
}

const AIR_GRADES: [&str; 3] = ["hot", "thin", "thick"];

pub fn air_words(atmosphere: &str, kind: Option<&str>) -> String {
    let plain = atmosphere.to_lowercase().replace("-rich", " rich").replace("sulfur", "sulphur");
    let mut words: Vec<String> = plain.split_whitespace().filter(|w| *w != "atmosphere" && *w != "no").map(String::from).collect();
    if words.iter().all(|w| AIR_GRADES.contains(&w.as_str())) {
        match kind {
            None | Some("None") => {}
            Some("EarthLike") => words.push("earth-like".into()),
            Some(kind) => {
                for c in kind.chars() {
                    if c.is_uppercase() {
                        words.push(String::new());
                    }
                    if let Some(word) = words.last_mut() {
                        word.push(c.to_ascii_lowercase());
                    }
                }
            }
        }
    }
    words.join(" ")
}

#[derive(Clone, Debug, PartialEq)]
pub struct PlanetLine {
    pub family: Family,
    pub look: Look,
    pub class: String,
    pub air: Option<String>,
}

fn class_text(class: &str) -> String {
    match class {
        "Earthlike body" => "Earth-like world".into(),
        "Metal rich body" => "Metal-rich body".into(),
        _ => class.replace("Sudarsky class", "Class"),
    }
}

fn air_text(air: &str) -> String {
    let mut letters = air.chars();
    letters.next().map_or("No atmosphere".into(), |first| format!("{}{} atmosphere", first.to_uppercase(), letters.as_str()))
}

pub fn planet_line(here: &Here, body_name: &str) -> Option<PlanetLine> {
    let (_, body, _) = surface_body(here, body_name)?;
    let class = body.cls.as_deref()?;
    let family = family_of_class(Some(class));
    let air = body.air.as_deref().filter(|_| family != Family::Gas).map(air_text);
    Some(PlanetLine { family, look: body.look, class: class_text(class), air })
}

pub fn surface_line(
    here: &Here,
    body_name: &str,
    map: &SystemMap,
    geology: &[(String, String)],
    at: Option<Surface>,
    colony: &HashMap<String, f64>,
    terrain: &HashMap<String, String>,
) -> Option<SurfaceLine> {
    let (_, _, short) = surface_body(here, body_name)?;
    let items: Vec<SurfaceItem> = biology_items(here, body_name, map, at, colony).into_iter().chain(geology_item(here, body_name, geology)).collect();
    let system = here.system.clone().filter(|_| short != body_name);
    Some(SurfaceLine { system, body: short.to_string(), items, hints: terrain_hints(here, body_name, terrain) })
}

pub fn geology_item(here: &Here, body_name: &str, geology: &[(String, String)]) -> Option<SurfaceItem> {
    let (_, body, _) = surface_body(here, body_name)?;
    let signals = body.geo.max(0);
    let scanned = types_scanned(body, geology).min(signals);
    if scanned == signals {
        return None;
    }
    let rgb = if scanned > 0 { Role::Ok.rgb() } else { CLOCK_TEXT };
    Some(SurfaceItem { icon: RowIcon::Volcano, rare: false, way: None, cells: vec![(format!("{scanned}/{signals}"), rgb)] })
}

pub fn biology_items(here: &Here, body_name: &str, map: &SystemMap, at: Option<Surface>, colony: &HashMap<String, f64>) -> Vec<SurfaceItem> {
    let Some((id, body, short)) = surface_body(here, body_name) else { return Vec::new() };
    let odds = odds_on(map, short);
    let known = body.named();
    let named = known.len() as i64;
    let mut items: Vec<SurfaceItem> = known
        .into_iter()
        .filter(|g| !body.logged_genera.contains(*g))
        .map(|g| {
            let sampling = here.sampling.as_ref().filter(|s| s.body == id && s.genus.as_ref() == Some(g));
            let count = sampling.map_or(0, |s| s.count);
            let odd = odds.iter().find(|o| &o.genus == g);
            let rgb = if count > 0 { Role::Ok.rgb() } else { geo_rgb(odd.is_some_and(|o| o.new)) };
            let mut cells = Vec::new();
            if count > 0 {
                cells.push((format!("{count}/{SAMPLES}"), rgb));
            }
            cells.extend(sampling.and_then(|s| distance_cell(s, at, colony)));
            if let Some(cr) = odd.and_then(|o| o.cr) {
                cells.push((format!("{}M", (cr / 1e6).ceil()), rgb));
            }
            SurfaceItem { icon: RowIcon::Genus(g.clone()), rare: odd.is_some_and(|o| o.rare), way: sampling.and_then(|s| way_out(s, at, colony)), cells }
        })
        .collect();
    let hidden = body.bio - named;
    if hidden > 0 {
        items.push(SurfaceItem { icon: RowIcon::Dna, rare: false, way: None, cells: vec![(hidden.to_string(), Role::Dim.rgb())] });
    }
    items
}

fn bodies_text(r: &ExoSystemRow) -> String {
    if r.unmapped > 0 { format!("{}/{}", r.unmapped, r.candidates) } else { r.candidates.to_string() }
}

fn system_role(r: &ExoSystemRow) -> Role {
    if r.worked > 0 { Role::Dim } else { Role::Fg }
}

pub fn target_value(r: &ExoSystemRow) -> (String, Role) {
    (credits(Some(r.cr as f64)), system_role(r))
}

pub fn nearby_sheet(rows: &[ExoSystemRow], range_ly: f64) -> Option<Sheet> {
    if rows.is_empty() {
        return None;
    }
    Some(Sheet {
        title: format!("Unlogged biology within {} Ly", light_years(range_ly)),
        heads: vec!["SEEN", "BODIES", "VALUE", "SYSTEM", "Ly"],
        right: vec![true, true, true, false, true],
        rows: rows
            .iter()
            .map(|r| {
                (
                    vec![
                        r.reported.map_or(String::new(), |y| y.to_string()),
                        bodies_text(r),
                        credits(Some(r.cr as f64)),
                        r.system.clone(),
                        r.ly.map_or(String::new(), light_years),
                    ],
                    system_role(r),
                )
            })
            .collect(),
        tints: Vec::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bands::Air;

    fn ev(s: &str) -> Value {
        serde_json::from_str(s).unwrap()
    }

    #[test]
    fn a_return_visit_keeps_what_the_earlier_ones_scanned() {
        let earlier = [
            ev(r#"{"event":"Scan","SystemAddress":7,"BodyID":0,"BodyName":"X","StarType":"N","DistanceFromArrivalLS":0.0,"WasDiscovered":false}"#),
            ev(r#"{"event":"FSSDiscoveryScan","SystemAddress":7,"BodyCount":2,"Progress":0.6}"#),
            ev(r#"{"event":"Scan","SystemAddress":7,"BodyID":1,"BodyName":"X 1","PlanetClass":"High metal content body","WasDiscovered":false}"#),
            ev(r#"{"event":"FSSAllBodiesFound","SystemAddress":7,"Count":2}"#),
            ev(r#"{"event":"SAAScanComplete","SystemAddress":7,"BodyID":1}"#),
        ];
        let honk = ev(r#"{"event":"FSSDiscoveryScan","SystemAddress":7,"BodyCount":2,"NonBodyCount":0,"Progress":1.0}"#);
        let mut h = Here::at(7, "X");
        h.fold(&honk);
        assert!(!h.all_scanned() && !h.bodies_unscanned(&BTreeSet::new()));
        assert_eq!(h.bodies_left(), None);
        let h = h.recalled(&earlier, &[honk]);
        assert!(h.all_scanned() && h.first && h.mapped.contains(&1));
        assert_eq!((h.survey(&SystemMap::default()).len(), h.star_discovered), (2, Some(false)));
    }

    #[test]
    fn the_colour_star_is_the_nearest_parent_star_that_is_not_a_brown_dwarf() {
        let mut h = Here::at(7, "X");
        let star = |id: i64, t: &str| ev(&format!(r#"{{"event":"Scan","BodyName":"X {id}","BodyID":{id},"SystemAddress":7,"StarType":"{t}","DistanceFromArrivalLS":{}}}"#, if id == 0 { "0.0" } else { "900.0" }));
        let planet = |id: i64, parents: &str| ev(&format!(r#"{{"event":"Scan","BodyName":"X {id} a","BodyID":{id},"SystemAddress":7,"PlanetClass":"Rocky body","Parents":{parents}}}"#));
        for (id, t) in [(0, "G"), (2, "Y"), (3, "M")] {
            h.fold(&star(id, t));
        }
        h.fold(&planet(10, r#"[{"Star":2},{"Star":0}]"#));
        h.fold(&planet(11, r#"[{"Planet":12},{"Star":3},{"Null":1}]"#));
        h.fold(&planet(12, r#"[{"Star":5},{"Star":0}]"#));
        h.fold(&planet(13, r#"[{"Null":1}]"#));
        let colour = |b: i64| h.colour_star(&h.bodies[&b]).map(String::from);
        assert_eq!(colour(10).as_deref(), Some("G"));
        assert_eq!(colour(11).as_deref(), Some("M"));
        assert_eq!(colour(12), None);
        assert_eq!(colour(13), None);
        assert!(h.json().contains(r#""parent_star":"M""#));
    }

    #[test]
    fn a_scanned_organism_keeps_its_variant() {
        let mut h = Here::at(7, "X");
        h.fold(&ev(r#"{"event":"ScanOrganic","ScanType":"Log","Genus":"$Codex_Ent_Stratum_Genus_Name;","Genus_Localised":"Stratum","Species":"$Codex_Ent_Stratum_07_Name;","Variant":"$Codex_Ent_Stratum_07_M_Name;","SystemAddress":7,"Body":3}"#));
        assert!(h.bodies[&3].variants.contains("codex_ent_stratum_07_m"));
        assert!(h.json().contains(r#""variants":["codex_ent_stratum_07_m"]"#));
    }

    #[test]
    fn every_body_found_on_arrival_gives_the_count_without_a_honk() {
        let mut h = Here::at(7, "X");
        assert!(h.fold(&ev(r#"{"event":"FSSAllBodiesFound","SystemName":"X","SystemAddress":7,"Count":1}"#)));
        assert_eq!((h.body_count, h.complete), (Some(1), true));
        assert!(!h.bodies_unscanned(&BTreeSet::new()));
    }

    #[test]
    fn a_body_scanned_before_anyone_sold_it_marks_the_system_a_first() {
        let mut h = Here::at(7, "X");
        assert!(h.fold(&ev(r#"{"event":"Scan","BodyName":"X","BodyID":0,"SystemAddress":7,"StarType":"K","DistanceFromArrivalLS":0.0,"WasDiscovered":true}"#)));
        assert!(h.fold(&ev(r#"{"event":"Scan","BodyName":"X 1","BodyID":1,"SystemAddress":7,"PlanetClass":"Icy body","WasDiscovered":true}"#)));
        assert!(!h.first);
        assert!(!h.fold(&ev(r#"{"event":"Scan","BodyName":"Y 1","BodyID":2,"SystemAddress":8,"PlanetClass":"Icy body","WasDiscovered":false}"#)));
        assert!(!h.first);
        assert!(h.fold(&ev(r#"{"event":"Scan","BodyName":"X 2","BodyID":2,"SystemAddress":7,"PlanetClass":"Icy body","WasDiscovered":false}"#)));
        assert!(h.first);
    }

    #[test]
    fn the_arrival_star_says_if_it_was_discovered_and_any_unseen_body_keeps_the_count_new() {
        let mut h = Here::at(7, "X");
        assert_eq!(h.star_discovered, None);
        assert!(h.fold(&ev(r#"{"event":"Scan","BodyName":"X","BodyID":0,"SystemAddress":7,"StarType":"K","DistanceFromArrivalLS":0.0,"WasDiscovered":true}"#)));
        assert_eq!(h.star_discovered, Some(true));
        let spansh: BTreeSet<i64> = [0, 1].into();
        assert!(!h.bodies_unscanned(&spansh));
        assert!(h.fold(&ev(r#"{"event":"FSSDiscoveryScan","SystemAddress":7,"BodyCount":3}"#)));
        assert!(h.bodies_unscanned(&spansh));
        assert!(h.fold(&ev(r#"{"event":"Scan","BodyName":"X B","BodyID":2,"SystemAddress":7,"StarType":"M","DistanceFromArrivalLS":900.0,"WasDiscovered":false}"#)));
        assert_eq!(h.star_discovered, Some(true));
        assert!(h.first);
        assert!(!h.bodies_unscanned(&spansh));
        assert!(h.bodies_unscanned(&BTreeSet::new()));
        assert!(h.fold(&ev(r#"{"event":"FSSAllBodiesFound","SystemAddress":7}"#)));
        assert!(!h.bodies_unscanned(&BTreeSet::new()));
        assert!(!h.fold(&ev(r#"{"event":"Scan","BodyName":"Y","BodyID":5,"SystemAddress":8,"StarType":"K","DistanceFromArrivalLS":0.0,"WasDiscovered":false}"#)));
        assert_eq!(h.star_discovered, Some(true));
    }

    #[test]
    fn a_life_bearing_gas_giant_spelt_with_a_capital_is_a_giant_the_model_reads() {
        let mut h = Here::at(7, "X");
        h.fold(&ev(r#"{"event":"Scan","timestamp":"T1","BodyName":"X 4","BodyID":14,"SystemAddress":7,"PlanetClass":"Gas giant with water based life","SurfaceTemperature":158.0,"MassEM":389.048157,"Radius":74427544.0}"#));
        assert_eq!(h.green_giants(), (0, 1));
    }

    #[test]
    fn a_green_codex_entry_marks_the_gas_giant_scanned_in_the_same_second_whichever_comes_first() {
        let mut h = Here::at(7, "X");
        let giant = |b: i64, at: &str| ev(&format!(r#"{{"event":"Scan","timestamp":"{at}","BodyName":"X {b}","BodyID":{b},"SystemAddress":7,"PlanetClass":"Sudarsky class II gas giant","SurfaceTemperature":166.7,"MassEM":95.0,"Radius":52542176.0}}"#));
        let codex = |at: &str| ev(&format!(r#"{{"event":"CodexEntry","timestamp":"{at}","Name":"$Codex_Ent_Green_Sudarsky_Class_II_Name;","BodyID":1,"SystemAddress":7}}"#));
        h.fold(&giant(27, "T1"));
        h.fold(&codex("T2"));
        h.fold(&giant(40, "T2"));
        h.fold(&giant(41, "T3"));
        h.fold(&codex("T3"));
        assert_eq!(h.green, BTreeSet::from([40, 41]));
        assert_eq!(h.green_giants(), (2, 0));
        h.fold(&ev(r#"{"event":"CodexEntry","timestamp":"T4","Name":"$Codex_Ent_Sudarsky_Class_II_Name;","SystemAddress":7}"#));
        h.fold(&giant(42, "T4"));
        assert_eq!(h.green.len(), 2);
    }

    #[test]
    fn the_surface_line_counts_samples_and_drops_an_analysed_species() {
        let mut h = Here::at(7, "X");
        h.fold(&ev(r#"{"event":"SAASignalsFound","BodyName":"X 1 a","BodyID":3,"SystemAddress":7,"Signals":[{"Type":"$SAA_SignalType_Biological;","Count":3}],"Genuses":[{"Genus":"$Codex_Ent_Bacterial_Genus_Name;","Genus_Localised":"Bacterium"},{"Genus":"$Codex_Ent_Tussocks_Genus_Name;","Genus_Localised":"Tussock"}]}"#));
        let organic = |scan: &str, genus: &str, species: &str| {
            ev(&format!(r#"{{"event":"ScanOrganic","ScanType":"{scan}","Genus_Localised":"{genus}","Species":"${species}_Name;","Species_Localised":"{species}","SystemAddress":7,"Body":3}}"#))
        };
        let none = HashMap::new();
        let items = |h: &Here| {
            biology_items(h, "X 1 a", &SystemMap::default(), None, &none)
                .into_iter()
                .map(|i| format!("{:?} {}", i.icon, i.cells.iter().map(|c| c.0.as_str()).collect::<Vec<_>>().join(" ")))
                .collect::<Vec<_>>()
        };
        assert_eq!(items(&h), [r#"Genus("Bacterium") "#, r#"Genus("Tussock") "#, "Dna 1"]);
        assert!(h.fold(&organic("Log", "Tussock", "Tussock Triticum")));
        assert!(h.fold(&organic("Sample", "Tussock", "Tussock Triticum")));
        assert_eq!(items(&h)[1], r#"Genus("Tussock") 2/3"#);
        assert!(h.fold(&organic("Sample", "Tussock", "Tussock Triticum")));
        assert!(h.fold(&organic("Analyse", "Tussock", "Tussock Triticum")));
        assert_eq!(items(&h), [r#"Genus("Bacterium") "#, "Dna 1"]);
        assert!(h.fold(&organic("Log", "Bacterium", "Bacterium Vesicula")));
        assert!(h.fold(&organic("Log", "Fungoida", "Fungoida Setisis")));
        assert_eq!(items(&h), [r#"Genus("Bacterium") "#, r#"Genus("Fungoida") 1/3"#]);
        assert!(biology_items(&h, "X 2", &SystemMap::default(), None, &none).is_empty());
    }

    #[test]
    fn the_planet_being_mapped_is_named_with_its_type_and_its_atmosphere() {
        let line = |class: &str, atmosphere: &str, kind: &str| {
            let mut h = Here::at(7, "X");
            h.fold(&json!({"event": "Scan", "BodyName": "X 1", "BodyID": 3, "SystemAddress": 7, "PlanetClass": class, "Atmosphere": atmosphere, "AtmosphereType": kind}));
            assert_eq!((h.body_name((7, 3)), h.body_name((8, 3)), h.body_name((7, 4))), (Some("X 1"), None, None));
            let p = planet_line(&h, "X 1").unwrap();
            (p.family, p.look.air, p.class, p.air.unwrap_or_default())
        };
        let row = |family, air, class: &str, text: &str| (family, air, class.to_string(), text.to_string());
        assert_eq!(line("Rocky body", "thin sulfur dioxide atmosphere", "SulphurDioxide"), row(Family::Rock, Some(Air::SulphurDioxide), "Rocky body", "Thin sulphur dioxide atmosphere"));
        assert_eq!(line("High metal content body", "", "None"), row(Family::HighMetal, None, "High metal content body", "No atmosphere"));
        assert_eq!(line("Water world", "thick  atmosphere", "AmmoniaOxygen"), row(Family::Water, Some(Air::Ammonia), "Water world", "Thick ammonia oxygen atmosphere"));
        assert_eq!(line("Earthlike body", "", "EarthLike"), row(Family::EarthLike, Some(Air::EarthLike), "Earth-like world", "Earth-like atmosphere"));
        assert_eq!(line("Sudarsky class III gas giant", "", ""), row(Family::Gas, None, "Class III gas giant", ""));
        assert_eq!((air_words("Thick Argon-rich", None), air_words("No atmosphere", None)), ("thick argon rich".to_string(), String::new()));
    }

    #[test]
    fn the_surface_line_is_green_for_a_genus_new_to_the_codex_and_white_for_one_logged() {
        let mut h = Here::at(7, "X");
        h.fold(&ev(r#"{"event":"SAASignalsFound","BodyName":"X 1 a","BodyID":3,"SystemAddress":7,"Signals":[{"Type":"$SAA_SignalType_Biological;","Count":3}],"Genuses":[{"Genus":"$Codex_Ent_Bacterial_Genus_Name;","Genus_Localised":"Bacterium"},{"Genus":"$Codex_Ent_Stratum_Genus_Name;","Genus_Localised":"Stratum"},{"Genus":"$Codex_Ent_Tussocks_Genus_Name;","Genus_Localised":"Tussock"}]}"#));
        let odds = |genus: &str, new: bool| GenusOdds { genus: genus.into(), chance: None, cr: Some(1_000_000.0), new, sure: new, rare: genus == "Stratum" };
        let map = SystemMap {
            bodies: vec![SystemBodyRow { body: "1 a".into(), genera: vec![odds("Bacterium", false), odds("Stratum", true), odds("Tussock", true)], ..SystemBodyRow::default() }],
            pois: Vec::new(),
        };
        h.fold(&ev(r#"{"event":"ScanOrganic","ScanType":"Log","Genus_Localised":"Tussock","Species":"$Tussock Triticum_Name;","Species_Localised":"Tussock Triticum","SystemAddress":7,"Body":3}"#));
        let items = biology_items(&h, "X 1 a", &map, None, &HashMap::new());
        assert_eq!(items.iter().map(|i| i.rare).collect::<Vec<_>>(), [false, true, false]);
        let cells: Vec<Vec<(String, Rgb)>> = items.into_iter().map(|i| i.cells).collect();
        assert_eq!(cells[0], vec![("1M".to_string(), CLOCK_TEXT)]);
        assert_eq!(cells[1], vec![("1M".to_string(), Role::Confirmed.rgb())]);
        assert_eq!(cells[2][0], ("1/3".to_string(), Role::Ok.rgb()));
    }

    fn geology() -> Vec<(String, String)> {
        [
            ("codex_ent_icefumarole_watergeysers", "Water Ice Fumarole"),
            ("codex_ent_icegeysers_watergeysers", "Water Ice Geyser"),
            ("codex_ent_geysers_watergeysers", "Water Geyser"),
            ("codex_ent_lava_spouts_silicatemagma", "Silicate Magma Lava Spout"),
        ]
        .into_iter()
        .map(|(c, e)| (c.to_string(), e.to_string()))
        .collect()
    }

    fn geo_scan(name: &str, body: i64, lat: f64) -> Value {
        ev(&format!(r#"{{"event":"CodexEntry","Name":"$Codex_Ent_{name}_Name;","SystemAddress":7,"BodyID":{body},"Latitude":{lat},"Longitude":20.0}}"#))
    }

    #[test]
    fn geology_counts_the_types_scanned_against_the_signals() {
        let mut h = Here::at(7, "X");
        h.fold(&ev(r#"{"event":"Scan","BodyName":"X 2","BodyID":5,"SystemAddress":7,"PlanetClass":"Icy body","Volcanism":"major water geysers volcanism"}"#));
        h.fold(&ev(r#"{"event":"SAASignalsFound","BodyName":"X 2","BodyID":5,"SystemAddress":7,"Signals":[{"Type":"$SAA_SignalType_Geological;","Count":2}],"Genuses":[]}"#));
        let geology = geology();
        let cell = |h: &Here| geology_item(h, "X 2", &geology).map(|i| (i.cells[0].0.clone(), i.icon));
        assert_eq!(cell(&h).unwrap(), ("0/2".to_string(), RowIcon::Volcano));
        assert!(h.fold(&geo_scan("IceGeysers_WaterGeysers", 5, 10.0)));
        assert_eq!(cell(&h).unwrap().0, "1/2");
        h.fold(&geo_scan("IceGeysers_WaterGeysers", 5, 40.0));
        assert_eq!(cell(&h).unwrap().0, "1/2");
        h.fold(&geo_scan("IceFumarole_WaterGeysers", 6, 12.0));
        assert_eq!(cell(&h).unwrap().0, "1/2");
        h.fold(&geo_scan("IceFumarole_WaterGeysers", 5, 10.001));
        assert!(cell(&h).is_none());
    }

    #[test]
    fn the_distance_is_from_the_nearest_sample_against_the_species_colony() {
        let mut h = Here::at(7, "X");
        h.fold(&ev(r#"{"event":"SAASignalsFound","BodyName":"X 1","BodyID":1,"SystemAddress":7,"Signals":[],"Genuses":[{"Genus_Localised":"Tussock"}]}"#));
        let organic = |scan: &str| ev(&format!(r#"{{"event":"ScanOrganic","ScanType":"{scan}","Genus_Localised":"Tussock","Species":"$T_Name;","SystemAddress":7,"Body":1}}"#));
        let radius = 1_000_000.0;
        let at = |lat: f64| Surface { lat, lon: 0.0, radius, heading: None };
        let metre = 1.0f64.to_degrees() / radius;
        let colony = HashMap::from([("$T_Name;".to_string(), 200.0)]);
        let cell = |h: &Here, lat: f64| {
            let items = biology_items(h, "X 1", &SystemMap::default(), Some(at(lat)), &colony);
            items[0].cells.iter().find(|c| c.0.ends_with(" m")).cloned()
        };
        h.fold(&organic("Log"));
        h.sampled_at(at(0.0));
        assert_eq!(cell(&h, 150.0 * metre), Some(("150/200 m".to_string(), Role::Warn.rgb())));
        h.fold(&organic("Sample"));
        h.sampled_at(at(250.0 * metre));
        assert_eq!(cell(&h, 120.0 * metre), Some(("120/200 m".to_string(), Role::Warn.rgb())));
        assert_eq!(cell(&h, -210.0 * metre), Some(("210/200 m".to_string(), Role::Confirmed.rgb())));
        h.fold(&organic("Sample"));
        h.sampled_at(at(500.0 * metre));
        assert_eq!(cell(&h, 0.0), None);
    }

    #[test]
    fn the_way_leads_out_of_every_samples_range_by_the_shortest_path() {
        let radius = 1_000_000.0;
        let metre = 1.0f64.to_degrees() / radius;
        for lat in [0.0, 60.0, -73.0] {
            let site = |east: f64, north: f64| [lat + north * metre, east * metre / f64::to_radians(lat).cos()];
            let me = |heading: f64| Surface { lat, lon: 0.0, radius, heading: Some(heading) };
            let way = |heading: f64, sites: &[[f64; 2]]| me(heading).way_clear(sites, 100.0).map(|a| a.to_degrees().round() as i64 % 360);
            assert_eq!(way(0.0, &[site(-50.0, 0.0)]), Some(90));
            assert_eq!(way(90.0, &[site(-50.0, 0.0)]), Some(0));
            assert_eq!(way(-90.0, &[site(-50.0, 0.0)]), Some(180));
            assert_eq!(way(0.0, &[site(0.0, 150.0)]), None);
            assert_eq!(way(270.0, &[site(0.0, 0.0)]), Some(0));
            assert_eq!(way(0.0, &[site(-60.0, 10.0), site(60.0, 10.0)]), Some(180));
            assert_eq!(way(0.0, &[site(-50.0, 0.0), site(500.0, 0.0)]), Some(90));
            assert_eq!(way(0.0, &[site(0.0, 80.0), site(0.0, -150.0)]), Some(180));
            assert!(matches!(way(0.0, &[site(0.0, 50.0), site(0.0, -110.0)]), Some(116..=117 | 243..=244)));
        }
        assert_eq!(Surface { lat: 0.0, lon: 0.0, radius, heading: None }.way_clear(&[[0.0, 0.0]], 100.0), None);
    }

    #[test]
    fn terrain_hints_name_every_genus_left_and_a_sampled_one_by_its_species() {
        let mut h = Here::at(7, "X");
        h.fold(&ev(r#"{"event":"SAASignalsFound","BodyName":"X 1","BodyID":1,"SystemAddress":7,"Signals":[],"Genuses":[{"Genus_Localised":"Tussock"},{"Genus_Localised":"Fungoida"},{"Genus_Localised":"Recepta"}]}"#));
        let organic = |scan: &str| ev(&format!(r#"{{"event":"ScanOrganic","ScanType":"{scan}","Genus_Localised":"Tussock","Species":"$T_Name;","Species_Localised":"Tussock Ignis","SystemAddress":7,"Body":1}}"#));
        let terrain: HashMap<String, String> = [("Tussock", "plains"), ("Tussock Ignis", "crater floors"), ("Fungoida", "mountains")].map(|(k, v)| (k.to_string(), v.to_string())).into();
        let hints = |h: &Here| terrain_hints(h, "X 1", &terrain).into_iter().map(|(g, t)| format!("{g}: {t}")).collect::<Vec<_>>();
        assert_eq!(hints(&h), ["Fungoida: mountains", "Recepta: unknown", "Tussock: plains"]);
        h.fold(&organic("Log"));
        assert_eq!(hints(&h), ["Fungoida: mountains", "Recepta: unknown", "Tussock: crater floors"]);
        h.fold(&organic("Analyse"));
        assert_eq!(hints(&h), ["Fungoida: mountains", "Recepta: unknown"]);
        assert!(terrain_hints(&h, "X 1", &HashMap::new()).is_empty());
    }

    #[test]
    fn the_way_shows_on_the_genus_being_sampled_until_clear_of_it() {
        let mut h = Here::at(7, "X");
        h.fold(&ev(r#"{"event":"SAASignalsFound","BodyName":"X 1","BodyID":1,"SystemAddress":7,"Signals":[],"Genuses":[{"Genus_Localised":"Tussock"},{"Genus_Localised":"Fungoida"}]}"#));
        h.fold(&ev(r#"{"event":"ScanOrganic","ScanType":"Log","Genus_Localised":"Tussock","Species":"$T_Name;","SystemAddress":7,"Body":1}"#));
        let radius = 1_000_000.0;
        let at = |metres: f64| Surface { lat: (metres / radius).to_degrees(), lon: 0.0, radius, heading: Some(0.0) };
        h.sampled_at(at(0.0));
        let colony = HashMap::from([("$T_Name;".to_string(), 200.0)]);
        let ways = |metres: f64| biology_items(&h, "X 1", &SystemMap::default(), Some(at(metres)), &colony).into_iter().filter_map(|i| i.way.map(|w| (i.icon, w.to_degrees().round() as i64 % 360))).collect::<Vec<_>>();
        assert_eq!(ways(150.0), [(RowIcon::Genus("Tussock".to_string()), 0)]);
        assert!(ways(210.0).is_empty());
    }

    #[test]
    fn a_world_counts_as_mapped_only_after_its_own_surface_scan_here() {
        let mut h = Here::at(7, "X");
        assert!(h.fold(&ev(r#"{"event":"Scan","BodyName":"X 1","BodyID":1,"SystemAddress":7,"PlanetClass":"Water world"}"#)));
        assert!(h.fold(&ev(r#"{"event":"Scan","BodyName":"X 2","BodyID":2,"SystemAddress":7,"PlanetClass":"Water world"}"#)));
        let mapped = |h: &Here| h.worlds().iter().map(|w| (w.id, w.family, w.mapped)).collect::<Vec<_>>();
        assert_eq!(mapped(&h), [(1, Family::Water, false), (2, Family::Water, false)]);
        assert!(h.fold(&ev(r#"{"event":"SAAScanComplete","BodyName":"X 1","BodyID":1,"SystemAddress":7}"#)));
        assert_eq!(mapped(&h), [(1, Family::Water, true), (2, Family::Water, false)]);
        assert!(!h.fold(&ev(r#"{"event":"SAAScanComplete","BodyName":"Y 2","BodyID":2,"SystemAddress":8}"#)));
        assert_eq!(mapped(&h), [(1, Family::Water, true), (2, Family::Water, false)]);
    }

    #[test]
    fn seeds_unscanned_bodies_and_lets_the_journal_win() {
        let mut h = Here::default();
        assert!(h.fold(&ev(r#"{"event":"FSDJump","StarSystem":"X","SystemAddress":7}"#)));
        assert!(h.fold(&ev(r#"{"event":"Scan","BodyName":"X 1 a","BodyID":3,"SystemAddress":7,"PlanetClass":"Rocky body","Atmosphere":"thin ammonia atmosphere","SurfaceTemperature":165.0,"WasFootfalled":false}"#)));
        let known = |id: i64, name: &str| KnownBody {
            id,
            name: name.into(),
            cls: Some("Icy body".into()),
            atmo: Some("thin neon atmosphere".into()),
            temp: Some(60.0),
            ls: Some(410.0),
            known: true,
            bio: 2,
            geo: 1,
            ..KnownBody::default()
        };
        assert!(h.seed(&[known(3, "X 1 a"), known(5, "X 2")]));
        assert_eq!(h.bodies[&3].cls.as_deref(), Some("Rocky body"));
        assert_eq!(h.bodies[&3].bio, 2);
        assert_eq!(h.bodies[&5].name, "X 2");
        assert_eq!((h.bodies[&5].geo, h.bodies[&5].ls, h.bodies[&5].known), (1, Some(410.0), true));
        assert!(!h.seed(&[known(3, "X 1 a"), known(5, "X 2")]));
        assert!(h.json().contains(r#""body":"2""#));
    }

    #[test]
    fn the_survey_counts_scanned_stars_and_planets_by_family_until_every_body_is_scanned() {
        let mut h = Here::default();
        h.fold(&ev(r#"{"event":"FSDJump","StarSystem":"X","SystemAddress":7}"#));
        assert_eq!(h.bodies_left(), None);
        h.fold(&ev(r#"{"event":"FSSDiscoveryScan","SystemAddress":7,"BodyCount":6}"#));
        assert_eq!(h.bodies_left(), Some(6));
        h.seed(&[KnownBody { id: 9, name: "X 9".into(), cls: Some("Icy body".into()), ..KnownBody::default() }]);
        h.fold(&ev(r#"{"event":"Scan","BodyName":"X","BodyID":0,"SystemAddress":7,"StarType":"K","DistanceFromArrivalLS":0.0}"#));
        h.fold(&ev(r#"{"event":"Scan","BodyName":"X 1","BodyID":1,"SystemAddress":7,"PlanetClass":"Sudarsky class I gas giant","Rings":[{"Name":"X 1 A Ring"}]}"#));
        h.fold(&ev(r#"{"event":"Scan","BodyName":"X 2","BodyID":2,"SystemAddress":7,"PlanetClass":"High metal content body"}"#));
        h.fold(&ev(r#"{"event":"Scan","BodyName":"X B","BodyID":4,"SystemAddress":7,"StarType":"M","DistanceFromArrivalLS":900.0,"Rings":[{"Name":"X B A Belt"}]}"#));
        h.fold(&ev(r#"{"event":"Scan","BodyName":"X C","BodyID":5,"SystemAddress":7,"StarType":"K","DistanceFromArrivalLS":1900.0}"#));
        h.fold(&ev(r#"{"event":"Scan","BodyName":"X D","BodyID":6,"SystemAddress":8,"StarType":"Y","DistanceFromArrivalLS":1900.0}"#));
        let plain = Look::default();
        assert_eq!(
            h.survey(&SystemMap::default()),
            vec![(Surveyed::Star("K".into(), false), 2, false), (Surveyed::Star("M".into(), false), 1, false), (Surveyed::Planets(Family::Gas, Look { ringed: true, ..plain }), 1, false), (Surveyed::Planets(Family::HighMetal, plain), 1, false)]
        );
        assert!(!h.all_scanned());
        assert_eq!(h.bodies_left(), Some(1));
        h.fold(&ev(r#"{"event":"Scan","BodyName":"X 3","BodyID":3,"SystemAddress":7,"PlanetClass":"Rocky ice body","AtmosphereType":"NeonRich"}"#));
        assert_eq!(h.survey(&SystemMap::default()).last(), Some(&(Surveyed::Planets(Family::RockyIce, Look { air: Some(Air::Neon), ringed: false }), 1, false)));
        assert!(h.all_scanned());
    }

    #[test]
    fn a_planet_tally_is_new_until_every_body_with_a_genus_missing_from_the_codex_is_mapped() {
        let mut h = Here::at(7, "X");
        for (id, class) in [(1, "Rocky body"), (2, "Rocky body"), (3, "Rocky body"), (4, "Icy body")] {
            h.fold(&ev(&format!(r#"{{"event":"Scan","BodyName":"X {id}","BodyID":{id},"SystemAddress":7,"PlanetClass":"{class}"}}"#)));
        }
        let row = |body: &str, new| SystemBodyRow {
            body: body.into(),
            genera: vec![GenusOdds { genus: "Tussock".into(), chance: Some(0.4), new, ..GenusOdds::default() }],
            ..SystemBodyRow::default()
        };
        let map = SystemMap { bodies: vec![row("1", true), row("2", true), row("4", false)], ..SystemMap::default() };
        let tallies = |h: &Here| h.survey(&map).iter().map(|(_, n, new)| (*n, *new)).collect::<Vec<_>>();
        assert_eq!(tallies(&h), [(3, true), (1, false)]);
        h.fold(&ev(r#"{"event":"SAAScanComplete","BodyName":"X 1","BodyID":1,"SystemAddress":7}"#));
        assert_eq!(tallies(&h), [(3, true), (1, false)]);
        h.fold(&ev(r#"{"event":"SAAScanComplete","BodyName":"X 2","BodyID":2,"SystemAddress":7}"#));
        assert_eq!(tallies(&h), [(3, false), (1, false)]);
    }

    #[test]
    fn stellar_phenomena_are_known_from_a_signal_before_or_after_arrival_a_codex_entry_or_an_earlier_visit() {
        let arrive = |address: i64| ev(&format!(r#"{{"event":"FSDJump","StarSystem":"S{address}","SystemAddress":{address}}}"#));
        let signal = |address: i64, name: &str| ev(&format!(r#"{{"event":"FSSSignalDiscovered","SystemAddress":{address},"SignalName":"{name}"}}"#));
        let codex = ev(r#"{"event":"CodexEntry","SystemAddress":7,"Name":"$Codex_Ent_Cry_Name;","NearestDestination":"$Fixed_Event_Life_Ring;"}"#);
        let here = |events: &[Value]| {
            let mut h = Here::default();
            events.iter().for_each(|e| {
                h.fold(e);
            });
            h
        };
        let cloud = signal(7, "$Fixed_Event_Life_Cloud;");
        assert!(here(&[arrive(7), cloud.clone()]).phenomena);
        assert!(here(&[arrive(7), codex]).phenomena);
        assert!(!here(&[arrive(7), signal(7, "$ListeningPost:#index=1;")]).phenomena);
        assert!(!here(&[cloud.clone(), arrive(8)]).phenomena);
        let early = here(&[arrive(8), cloud.clone(), signal(7, "Beacon"), arrive(7)]);
        assert_eq!((early.phenomena, early.signals.len()), (true, 2));
        assert!(early.recalled(&[], &[]).phenomena);
        assert!(!here(&[arrive(8), cloud.clone(), arrive(7), arrive(8)]).phenomena);
        assert!(journal::is_survey(&cloud) && !journal::is_survey(&signal(7, "Beacon")));
        assert!(here(&[arrive(7)]).recalled(&[cloud], &[]).phenomena);
    }

    #[test]
    fn carriers_and_stations_are_not_counted_as_signal_sources() {
        let signal = |name: &str, kind: &str| ev(&format!(r#"{{"event":"FSSSignalDiscovered","SystemAddress":7,"SignalName":"{name}","SignalType":"{kind}"}}"#));
        let mut h = Here::default();
        h.fold(&signal("Early AAA-AAA", "FleetCarrier"));
        h.fold(&ev(r#"{"event":"FSDJump","StarSystem":"X","SystemAddress":7}"#));
        h.fold(&ev(r#"{"event":"FSSDiscoveryScan","SystemAddress":7,"BodyCount":12,"NonBodyCount":6}"#));
        assert!(h.fold(&signal("Squad", "SquadronCarrier")));
        assert!(!h.fold(&signal("Squad", "SquadronCarrier")));
        assert!(h.fold(&signal("Port", "StationCoriolis")));
        assert!(h.fold(&signal("Post", "Outpost")));
        assert!(h.fold(&signal("Beacon", "NavBeacon")));
        assert_eq!((h.carriers.len(), h.stations.len(), h.signals.len(), h.non_body_unported()), (2, 2, 1, Some(2)));
        let back = h.recalled(&[], &[]);
        assert_eq!((back.carriers.len(), back.stations.len(), back.signals.len()), (2, 2, 1));
    }

    #[test]
    fn the_honk_counts_bodies_in_this_system_only() {
        let mut h = Here::default();
        h.fold(&ev(r#"{"event":"FSDJump","StarSystem":"X","SystemAddress":7}"#));
        assert!(h.fold(&ev(r#"{"event":"FSSDiscoveryScan","SystemAddress":7,"BodyCount":12,"NonBodyCount":5}"#)));
        assert_eq!((h.body_count, h.non_body), (Some(12), Some(5)));
        assert!(h.fold(&ev(r#"{"event":"FSSSignalDiscovered","SystemAddress":7,"SignalName":"$MULTIPLAYER_SCENARIO42_TITLE;"}"#)));
        assert!(!h.fold(&ev(r#"{"event":"FSSSignalDiscovered","SystemAddress":7,"SignalName":"$MULTIPLAYER_SCENARIO42_TITLE;"}"#)));
        assert!(!h.fold(&ev(r#"{"event":"FSSSignalDiscovered","SystemAddress":8,"SignalName":"Elsewhere"}"#)));
        assert_eq!(h.signals.len(), 1);
        assert!(h.fold(&ev(r#"{"event":"Scan","SystemAddress":7,"BodyID":20,"BodyName":"X A Belt Cluster 1"}"#)));
        assert!(!h.fold(&ev(r#"{"event":"Scan","SystemAddress":7,"BodyID":20,"BodyName":"X A Belt Cluster 1"}"#)));
        assert_eq!(h.belt_clusters.len(), 1);
        h.fold(&ev(r#"{"event":"FSSBodySignals","BodyID":3,"SystemAddress":7,"Signals":[{"Type":"$SAA_SignalType_Biological;","Count":2},{"Type":"$SAA_SignalType_Geological;","Count":3}]}"#));
        h.fold(&ev(r#"{"event":"FSSBodySignals","BodyID":4,"SystemAddress":7,"Signals":[{"Type":"$SAA_SignalType_Geological;","Count":1}]}"#));
        assert_eq!(h.signals(), (1, 2, 4));
        h.fold(&ev(r#"{"event":"Scan","BodyName":"X 2","BodyID":5,"SystemAddress":7,"PlanetClass":"Water world"}"#));
        assert_eq!(h.worlds(), [World { id: 5, family: Family::Water, look: Look::default(), mapped: false }]);
        assert!(h.fold(&ev(r#"{"event":"FSSAllBodiesFound","SystemAddress":7,"Count":12}"#)));
        assert!(h.complete);
        assert!(!h.fold(&ev(r#"{"event":"FSSDiscoveryScan","SystemAddress":8,"BodyCount":3}"#)));
        h.fold(&ev(r#"{"event":"FSDJump","StarSystem":"Y","SystemAddress":8}"#));
        assert_eq!(h.body_count, None);
    }

    #[test]
    fn folds_a_system_from_jump_to_logged_species() {
        let mut h = Here::default();
        assert!(!h.fold(&ev(r#"{"event":"StartJump","JumpType":"Hyperspace","StarSystem":"X","SystemAddress":7,"StarClass":"K"}"#)));
        assert!(h.fold(&ev(r#"{"event":"FSDJump","StarSystem":"X","SystemAddress":7}"#)));
        assert_eq!(h.star.as_deref(), Some("K"));
        assert!(h.fold(&ev(r#"{"event":"FSSBodySignals","BodyName":"X 1 a","BodyID":3,"SystemAddress":7,"Signals":[{"Type":"$SAA_SignalType_Biological;","Count":2}]}"#)));
        assert!(h.fold(&ev(r#"{"event":"Scan","BodyName":"X 1 a","BodyID":3,"SystemAddress":7,"PlanetClass":"Rocky body","Atmosphere":"thin carbon dioxide atmosphere","SurfaceTemperature":171.5,"WasFootfalled":false}"#)));
        assert!(h.fold(&ev(r#"{"event":"ScanOrganic","ScanType":"Analyse","Species":"$Codex_Ent_Stratum_07_Name;","SystemAddress":7,"Body":3}"#)));
        assert!(!h.fold(&ev(r#"{"event":"ScanOrganic","ScanType":"Analyse","Species":"$Codex_Ent_Stratum_07_Name;","SystemAddress":7,"Body":3}"#)));
        let b = &h.bodies[&3];
        assert_eq!((b.bio, b.logged.len(), b.footfalled), (2, 1, Some(false)));
        let j: Value = serde_json::from_str(&h.json()).unwrap();
        assert_eq!(j[0]["body"], "1 a");
        assert_eq!(j[0]["atmo"], "thin carbon dioxide atmosphere");
    }

    #[test]
    fn ignores_other_systems_and_keeps_bodies_on_a_relog() {
        let mut h = Here::default();
        h.fold(&ev(r#"{"event":"Location","StarSystem":"X","SystemAddress":7}"#));
        h.fold(&ev(r#"{"event":"FSSBodySignals","BodyID":3,"BodyName":"X 3","SystemAddress":7,"Signals":[{"Type":"$SAA_SignalType_Biological;","Count":1}]}"#));
        assert!(!h.fold(&ev(r#"{"event":"FSSBodySignals","BodyID":4,"BodyName":"Y 4","SystemAddress":8,"Signals":[{"Type":"$SAA_SignalType_Biological;","Count":5}]}"#)));
        assert!(!h.fold(&ev(r#"{"event":"Location","StarSystem":"X","SystemAddress":7}"#)));
        assert_eq!(h.bodies.len(), 1);
        assert!(h.fold(&ev(r#"{"event":"FSDJump","StarSystem":"Z","SystemAddress":9}"#)));
        assert!(h.bodies.is_empty());
        assert_eq!(h.star, None);
        assert_eq!(h.json(), "[]");
    }

    #[test]
    fn keeps_volcanism_and_wakes_on_a_codex_entry_here() {
        let mut h = Here::at(7, "X");
        h.fold(&ev(r#"{"event":"Scan","BodyName":"X 1","BodyID":3,"SystemAddress":7,"PlanetClass":"Icy body","Volcanism":"major water geysers volcanism"}"#));
        h.fold(&ev(r#"{"event":"Scan","BodyName":"X 2","BodyID":4,"SystemAddress":7,"PlanetClass":"Icy body","Volcanism":""}"#));
        assert_eq!(h.bodies[&3].volcanism.as_deref(), Some("major water geysers volcanism"));
        assert_eq!(h.bodies[&4].volcanism, None);
        assert!(h.fold(&ev(r#"{"event":"CodexEntry","Name":"$Codex_Ent_IceGeysers_WaterGeysers_Name;","SystemAddress":7}"#)));
        assert!(!h.fold(&ev(r#"{"event":"CodexEntry","Name":"$Codex_Ent_IceGeysers_WaterGeysers_Name;","SystemAddress":8}"#)));
    }

    #[test]
    fn keeps_the_genera_a_surface_scan_names() {
        let mut h = Here::at(7, "X");
        assert!(h.fold(&ev(r#"{"event":"SAASignalsFound","BodyName":"X 1","BodyID":3,"SystemAddress":7,"Signals":[{"Type":"$SAA_SignalType_Biological;","Count":2}],"Genuses":[{"Genus":"$Codex_Ent_Bacterial_Genus_Name;","Genus_Localised":"Bacterium"},{"Genus":"$Codex_Ent_Stratum_Genus_Name;","Genus_Localised":"Stratum"}]}"#)));
        let b = &h.bodies[&3];
        assert_eq!((b.bio, b.known), (2, true));
        assert_eq!(b.genera.iter().cloned().collect::<Vec<_>>(), vec!["Bacterium", "Stratum"]);
        assert!(!h.fold(&ev(r#"{"event":"FSSBodySignals","BodyName":"X 1","BodyID":3,"SystemAddress":7,"Signals":[{"Type":"$SAA_SignalType_Biological;","Count":2}]}"#)));
        assert_eq!(h.bodies[&3].genera.len(), 2);
        let j: Value = serde_json::from_str(&h.json()).unwrap();
        assert_eq!(j[0]["genera"], json!(["Bacterium", "Stratum"]));
    }

    #[test]
    fn a_body_leaves_the_biology_count_once_its_genera_are_named() {
        let mut h = Here::at(7, "X");
        let signals = |id: i64, bio: i64| ev(&format!(r#"{{"event":"FSSBodySignals","BodyName":"X {id}","BodyID":{id},"SystemAddress":7,"Signals":[{{"Type":"$SAA_SignalType_Biological;","Count":{bio}}}]}}"#));
        let organic = |scan: &str, body: i64, genus: &str| ev(&format!(r#"{{"event":"ScanOrganic","ScanType":"{scan}","Genus_Localised":"{genus}","Species":"{genus} a","SystemAddress":7,"Body":{body}}}"#));
        for (id, bio) in [(1, 2), (2, 1), (3, 2)] {
            h.fold(&signals(id, bio));
        }
        let odds = |genus: &str, chance: Option<f64>| GenusOdds { genus: genus.into(), chance, cr: None, new: true, sure: true, rare: false };
        let map = SystemMap { bodies: vec![SystemBodyRow { genera: vec![odds("Stratum", None)], ..target("1") }], pois: Vec::new() };
        let shown = |h: &Here| revealed_genera(h, &map).into_iter().map(|(g, n, new)| format!("{g} {n} {new}")).collect::<Vec<_>>();
        assert_eq!((h.signals().0, h.bio_named(), shown(&h).len()), (3, 0, 0));
        assert!(unnamed_bio_new(&h, &map));

        h.fold(&ev(r#"{"event":"SAASignalsFound","BodyName":"X 1","BodyID":1,"SystemAddress":7,"Signals":[{"Type":"$SAA_SignalType_Biological;","Count":2}],"Genuses":[{"Genus_Localised":"Bacterium"},{"Genus_Localised":"Stratum"}]}"#));
        assert_eq!((h.bio_named(), shown(&h)), (1, vec!["Bacterium 1 false".to_string(), "Stratum 1 true".to_string()]));
        assert!(!unnamed_bio_new(&h, &map));

        h.fold(&organic("Log", 2, "Bacterium"));
        h.fold(&organic("Log", 3, "Tussock"));
        assert_eq!((h.bio_named(), shown(&h)), (2, vec!["Bacterium 2 false".to_string(), "Stratum 1 true".to_string(), "Tussock 1 false".to_string()]));

        h.fold(&organic("Analyse", 2, "Bacterium"));
        assert_eq!((h.bio_named(), shown(&h)[0].as_str()), (2, "Bacterium 1 false"));
    }

    #[test]
    fn every_planet_type_has_its_family_by_either_feeds_name() {
        let same = |names: &[&str], family| assert!(names.iter().all(|n| family_of_class(Some(n)) == family), "{names:?}");
        same(&["High metal content body", "High metal content world"], Family::HighMetal);
        same(&["Metal rich body", "Metal-rich body"], Family::MetalRich);
        same(&["Rocky ice body", "Rocky Ice world"], Family::RockyIce);
        same(&["Rocky body"], Family::Rock);
        same(&["Icy body"], Family::Ice);
        same(&["Earthlike body", "Earth-like world"], Family::EarthLike);
        same(&["Water giant", "Class I gas giant", "Gas giant with water-based life"], Family::Gas);
    }

    fn target(body: &str) -> SystemBodyRow {
        SystemBodyRow { body: body.into(), kind: "Rocky".into(), ls: Some(1234.4), ..SystemBodyRow::default() }
    }

    #[test]
    fn lists_the_bodies_by_designation_with_numbers_compared_as_numbers() {
        let map = SystemMap { bodies: ["10 a", "2", "A 1", "1 b", "1", "1 a", "B 3"].map(target).to_vec(), pois: Vec::new() };
        let names: Vec<String> = body_list(&Here::default(), &map).unwrap().lines.into_iter().map(|l| l.name).collect();
        assert_eq!(names, ["1", "1 A", "1 B", "2", "10 A", "A 1", "B 3"]);
    }

    #[test]
    fn lists_each_body_with_its_genera_flag_geology_and_value() {
        let g = |genus: &str, chance: Option<f64>, cr: Option<f64>| GenusOdds { genus: genus.into(), chance, cr, new: false, sure: false, rare: false };
        let new = |genus: &str, cr: f64| GenusOdds { new: true, ..g(genus, None, Some(cr)) };
        let map = SystemMap {
            bodies: vec![
                SystemBodyRow {
                    bio: 3,
                    logged: 1,
                    first_footfall: true,
                    cr: Some(14_500_000.0),
                    genera: vec![new("Stratum", 12_400_000.0), g("Bacterium", None, Some(2_100_000.0))],
                    ..target("1 a")
                },
                SystemBodyRow { chance: Some(0.6), kind: "Icy".into(), genera: vec![g("Bacterium", Some(0.53), Some(1_000_000.0))], ..target("2") },
                SystemBodyRow { geo: 4, geo_new: Some(true), kind: "HMC".into(), pois: 2, ..target("4") },
                SystemBodyRow { bio: 2, kind: "Water world".into(), cr: Some(3_000_000.0), ..target("6") },
                SystemBodyRow { kind: "Earth-like".into(), dss: Some(4_433_370.0), ..target("7") },
            ],
            pois: vec![("Guardian Codex".into(), "guardian, on a surface".into(), "4".into())],
        };
        let mut here = Here::at(7, "X");
        here.fold(&ev(r#"{"event":"Scan","BodyName":"X 6","BodyID":6,"SystemAddress":7,"PlanetClass":"Water world","AtmosphereType":"ArgonRich","Rings":[{"Name":"X 6 A Ring"}]}"#));
        let list = body_list(&here, &map).unwrap();
        assert_eq!(list.total, "17.5M");
        let l = &list.lines;
        assert_eq!((l[0].family, l[0].name.as_str(), l[0].flag), (Family::Rock, "1 A", true));
        let cell = |genus: &str, text: &str, new: bool| GenusCell { genus: genus.into(), text: text.into(), new, rare: false };
        assert_eq!(l[0].genera, vec![cell("Stratum", "12.4M", true), cell("Bacterium", "2.1M", false)]);
        assert_eq!((l[0].bio.clone(), l[0].value.as_str()), (None, "14.5M"));
        assert_eq!((l[1].family, l[1].genera.clone(), l[1].value.as_str()), (Family::Ice, vec![cell("Bacterium", "53%", false)], ""));
        assert_eq!((l[2].family, l[2].geo.clone(), l[2].pois.as_deref()), (Family::HighMetal, Some(("4".into(), Role::Confirmed.rgb())), Some("2")));
        assert_eq!(l[0].pois, None);
        assert_eq!((l[3].look, l[4].look), (Look { air: Some(Air::Argon), ringed: true }, Look::default()));
        assert_eq!((l[3].family, l[3].bio.as_deref(), l[3].dss.as_deref()), (Family::Water, Some("2"), None));
        assert_eq!((l[4].family, l[4].dss.as_deref(), l[4].value.as_str()), (Family::EarthLike, Some("4.4M"), ""));
        assert_eq!(system_sheets(&map)[0].rows[0], (vec!["Guardian Codex".to_string(), "guardian, on a surface".to_string(), "4".to_string()], Role::Poi));
        assert_eq!(body_list(&here, &SystemMap::default()), None);
        assert!(system_sheets(&SystemMap::default()).is_empty());
    }

    fn system(worked: i64, unmapped: i64) -> ExoSystemRow {
        ExoSystemRow {
            system: "S".into(),
            ly: Some(12.4),
            cr: 45_000_000,
            candidates: 5,
            unmapped,
            worked,
            reported: Some(2019),
        }
    }

    #[test]
    fn dims_a_worked_system_and_shows_known_signals() {
        let s = nearby_sheet(&[system(0, 2), system(1, 0)], 250.0).unwrap();
        assert_eq!(s.rows[0].0, vec!["2019", "2/5", "45.0M", "S", "12"]);
        assert_eq!(s.rows[0].1, Role::Fg);
        assert_eq!(s.rows[1].0[1], "5");
        assert_eq!(s.rows[1].1, Role::Dim);
        assert!(nearby_sheet(&[], 250.0).is_none());
        let (line, role) = target_value(&system(0, 2));
        assert_eq!(role, Role::Fg);
        assert_eq!(line, "45.0M");
        assert_eq!(target_value(&system(1, 0)).1, Role::Dim);
    }
}
