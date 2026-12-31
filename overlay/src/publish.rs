use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::{Map, Value, json};

use crate::game_api::journal::{event_name, journals, latest_journal};
use crate::game_api::{parse, read_lossy};

const EDSM_URL: &str = "https://www.edsm.net/api-journal-v1";
const EDSM_DISCARD_URL: &str = "https://www.edsm.net/api-journal-v1/discard";
const EDDN_URL: &str = "https://eddn.edcd.io:4430/upload/";
const EDDN_SCHEMA: &str = "https://eddn.edcd.io/schemas/journal/1";
const SOFTWARE: &str = "Explorers Companion";
const VERSION: &str = env!("CARGO_PKG_VERSION");
const AGENT: &str = concat!("explorers-companion/", env!("CARGO_PKG_VERSION"));
const TIMEOUT: Duration = Duration::from_secs(30);
const EDSM_BATCH: usize = 100;
const EDSM_MAX_WAIT_S: u64 = 120;
const HISTORY_FILES: usize = 400;
const LIVE_PREFIX: &str = "4.";
pub const EDSM_COMMANDER: &str = "publish.edsm_commander";
pub const EDSM_API_KEY: &str = "publish.edsm_api_key";
const CONTEXT_EVENTS: [&str; 6] = ["Fileheader", "LoadGame", "Loadout", "ShipyardSwap", "Docked", "Undocked"];
const ARRIVALS: [&str; 3] = ["FSDJump", "Location", "CarrierJump"];
const EDSM_EVENTS: [&str; 7] = ["FSDJump", "Location", "CarrierJump", "FSSDiscoveryScan", "FSSAllBodiesFound", "Scan", "SAAScanComplete"];
const EDDN_DROP: [&str; 13] = [
    "ActiveFine",
    "CockpitBreach",
    "BoostUsed",
    "FuelLevel",
    "FuelUsed",
    "JumpDist",
    "Latitude",
    "Longitude",
    "Wanted",
    "IsNewEntry",
    "NewTraitsDiscovered",
    "Traits",
    "VoucherAmount",
];
const NEUTRON: &str = "N";

static EDSM_ACCOUNT: Mutex<(String, String)> = Mutex::new((String::new(), String::new()));

pub fn load_settings(saved: &HashMap<String, String>) {
    let get = |k: &str| saved.get(k).cloned().unwrap_or_default();
    *EDSM_ACCOUNT.lock().unwrap() = (get(EDSM_COMMANDER), get(EDSM_API_KEY));
}

pub fn edsm_account() -> (String, String) {
    EDSM_ACCOUNT.lock().unwrap().clone()
}

pub fn set_edsm_account(commander: &str, key: &str) -> Vec<(String, String)> {
    let (commander, key) = (commander.trim().to_string(), key.trim().to_string());
    *EDSM_ACCOUNT.lock().unwrap() = (commander.clone(), key.clone());
    vec![(EDSM_COMMANDER.to_string(), commander), (EDSM_API_KEY.to_string(), key)]
}

pub fn sold_systems(e: &Value) -> Vec<String> {
    let names: Option<Vec<&str>> = match event_name(e) {
        "MultiSellExplorationData" => e["Discovered"].as_array().map(|a| a.iter().filter_map(|d| d["SystemName"].as_str()).collect()),
        "SellExplorationData" => e["Systems"].as_array().map(|a| a.iter().filter_map(Value::as_str).collect()),
        _ => None,
    };
    names.unwrap_or_default().into_iter().map(String::from).collect()
}

pub fn is_neutron_scan(e: &Value) -> bool {
    event_name(e) == "Scan" && e["StarType"].as_str() == Some(NEUTRON)
}

enum Job {
    Sold(Vec<String>),
    Neutron(Value),
}

pub struct Publisher {
    tx: Sender<Job>,
    rx: Receiver<String>,
}

impl Publisher {
    pub fn start(dir: PathBuf) -> Publisher {
        let (tx, jobs) = mpsc::channel::<Job>();
        let (tx_out, rx) = mpsc::channel();
        let _ = std::thread::Builder::new().name("publish".into()).spawn(move || {
            let mut discard: Option<HashSet<String>> = None;
            let mut sent: HashSet<(i64, i64)> = HashSet::new();
            while let Ok(job) = jobs.recv() {
                let line = match job {
                    Job::Sold(systems) => publish_sold(&dir, &systems, &mut discard),
                    Job::Neutron(scan) => publish_neutron(&dir, &scan, &mut sent),
                };
                if tx_out.send(line).is_err() {
                    break;
                }
            }
        });
        Publisher { tx, rx }
    }

    pub fn sold(&self, systems: Vec<String>) {
        let _ = self.tx.send(Job::Sold(systems));
    }

    pub fn neutron(&self, scan: Value) {
        let _ = self.tx.send(Job::Neutron(scan));
    }

    pub fn drain(&self) -> Vec<String> {
        self.rx.try_iter().collect()
    }
}

#[derive(Clone, Debug, Default)]
struct Context {
    version: String,
    build: String,
    commander: Option<String>,
    horizons: Option<bool>,
    odyssey: Option<bool>,
    ship_id: Option<i64>,
    system: Option<String>,
    address: Option<i64>,
    pos: Option<[f64; 3]>,
    station: Option<String>,
}

impl Context {
    fn fold(&mut self, e: &Value) {
        let text = |k: &str| e[k].as_str().map(String::from);
        match event_name(e) {
            "Fileheader" => {
                *self = Context::default();
                self.version = text("gameversion").unwrap_or_default();
                self.build = text("build").unwrap_or_default();
            }
            "LoadGame" => {
                self.version = text("gameversion").unwrap_or_else(|| self.version.clone());
                self.build = text("build").unwrap_or_else(|| self.build.clone());
                self.commander = text("Commander");
                self.horizons = e["Horizons"].as_bool();
                self.odyssey = e["Odyssey"].as_bool();
                self.ship_id = e["ShipID"].as_i64();
            }
            "Loadout" | "ShipyardSwap" => self.ship_id = e["ShipID"].as_i64().or(self.ship_id),
            "Docked" => self.station = text("StationName"),
            "Undocked" => self.station = None,
            "FSDJump" | "Location" | "CarrierJump" => {
                self.system = text("StarSystem");
                self.address = e["SystemAddress"].as_i64();
                self.pos = e["StarPos"].as_array().and_then(|p| Some([p.first()?.as_f64()?, p.get(1)?.as_f64()?, p.get(2)?.as_f64()?]));
                self.station = if e["Docked"].as_bool() == Some(true) { text("StationName") } else { None };
            }
            _ => {}
        }
    }

    fn live(&self) -> bool {
        self.version.starts_with(LIVE_PREFIX) && !self.version.to_ascii_lowercase().contains("beta")
    }

    fn edsm_fields(&self, e: &mut Value) {
        let Some(m) = e.as_object_mut() else { return };
        let mut add = |k: &str, v: Value| {
            if !v.is_null() {
                m.insert(k.to_string(), v);
            }
        };
        add("_systemName", json!(self.system));
        add("_systemAddress", json!(self.address));
        add("_systemCoordinates", json!(self.pos));
        add("_stationName", json!(self.station));
        add("_shipId", json!(self.ship_id));
    }
}

fn event_of(line: &str, names: &[&str]) -> bool {
    names.iter().any(|n| line.contains(&format!("\"event\":\"{n}\"")))
}

#[derive(Debug, Default)]
struct Visit {
    discovered: bool,
    events: Vec<(String, String, Value)>,
}

fn history(dir: &Path, names: &HashSet<String>) -> (HashMap<String, Visit>, usize) {
    let mut files = journals(dir);
    files.sort_by_key(|f| std::cmp::Reverse(f.1));
    let mut found: HashMap<String, Visit> = HashMap::new();
    let mut per_file: Vec<Vec<(String, String, String, Value, bool)>> = Vec::new();
    let mut legacy = 0;
    let wanted: Vec<&str> = CONTEXT_EVENTS.iter().chain(&EDSM_EVENTS).copied().collect();
    let mut arrived: HashSet<String> = HashSet::new();
    for (path, _) in files.into_iter().take(HISTORY_FILES) {
        let Some(text) = read_lossy(&path) else { continue };
        let mut ctx = Context::default();
        let mut picked = Vec::new();
        for e in text.lines().filter(|l| event_of(l, &wanted)).filter_map(parse) {
            ctx.fold(&e);
            let name = event_name(&e);
            if !EDSM_EVENTS.contains(&name) {
                continue;
            }
            let Some(system) = ctx.system.clone().filter(|s| names.contains(s)) else { continue };
            if e["SystemAddress"].as_i64().is_some_and(|a| Some(a) != ctx.address) {
                continue;
            }
            if !ctx.live() {
                legacy += 1;
                continue;
            }
            if ARRIVALS.contains(&name) {
                arrived.insert(system.clone());
            }
            let arrival_star = name == "Scan" && e["StarType"].is_string() && e["DistanceFromArrivalLS"].as_f64() == Some(0.0);
            let first = arrival_star && e["WasDiscovered"].as_bool() == Some(false);
            let mut sent = e;
            ctx.edsm_fields(&mut sent);
            picked.push((system, ctx.version.clone(), ctx.build.clone(), sent, first));
        }
        per_file.push(picked);
        if names.iter().all(|n| arrived.contains(n)) {
            break;
        }
    }
    for (system, version, build, e, first) in per_file.into_iter().rev().flatten() {
        let visit = found.entry(system).or_default();
        visit.discovered |= first;
        visit.events.push((version, build, e));
    }
    (found, legacy)
}

fn get_discard() -> Result<HashSet<String>, String> {
    let r = ureq::get(EDSM_DISCARD_URL).timeout(TIMEOUT).set("User-Agent", AGENT).call().map_err(|e| e.to_string())?;
    let list: Vec<String> = serde_json::from_str(&r.into_string().map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    let mut set: HashSet<String> = list.into_iter().collect();
    set.remove("Docked");
    Ok(set)
}

fn publish_sold(dir: &Path, systems: &[String], discard: &mut Option<HashSet<String>>) -> String {
    let (commander, key) = edsm_account();
    if commander.is_empty() || key.is_empty() {
        return format!("EDSM: {} system(s) sold, nothing sent: give the EDSM commander name and API key on the Publish page", systems.len());
    }
    if discard.is_none() {
        match get_discard() {
            Ok(set) => *discard = Some(set),
            Err(e) => return format!("EDSM: {} system(s) sold, nothing sent: the discard list did not load: {e}", systems.len()),
        }
    }
    let discard = discard.as_ref().unwrap();
    let names: HashSet<String> = systems.iter().cloned().collect();
    let (found, legacy) = history(dir, &names);
    let mine: Vec<&String> = systems.iter().filter(|s| found.get(*s).is_some_and(|v| v.discovered)).collect();
    let mut events: Vec<(String, String, Value)> = Vec::new();
    for s in &mine {
        events.extend(found[*s].events.iter().filter(|(_, _, e)| !discard.contains(event_name(e))).cloned());
    }
    events.sort_by(|a, b| a.2["timestamp"].as_str().cmp(&b.2["timestamp"].as_str()));
    let missing = systems.iter().filter(|s| !found.contains_key(*s)).count();
    let mut head = format!("EDSM: {} of {} sold system(s) discovered by you", mine.len(), systems.len());
    if missing > 0 {
        head.push_str(&format!(", {missing} not found in the journals"));
    }
    if legacy > 0 {
        head.push_str(&format!(", {legacy} event(s) from a Legacy or beta game skipped"));
    }
    if events.is_empty() {
        return format!("{head}: nothing to send");
    }
    let mut tally = Tally::default();
    let mut batch: Vec<Value> = Vec::new();
    let mut game: Option<(String, String)> = None;
    for (version, build, e) in events {
        if game.as_ref().is_some_and(|g| *g != (version.clone(), build.clone())) || batch.len() >= EDSM_BATCH {
            if let Err(err) = send_edsm(&commander, &key, game.as_ref().unwrap(), &std::mem::take(&mut batch), &mut tally) {
                return format!("{head}: {} sent, then EDSM refused: {err}", tally.summary());
            }
        }
        game = Some((version, build));
        batch.push(e);
    }
    if let Err(err) = send_edsm(&commander, &key, game.as_ref().unwrap(), &batch, &mut tally) {
        return format!("{head}: {} sent, then EDSM refused: {err}", tally.summary());
    }
    format!("{head}: {}", tally.summary())
}

#[derive(Default)]
struct Tally {
    stored: usize,
    known: usize,
    refused: usize,
}

impl Tally {
    fn summary(&self) -> String {
        format!("{} event(s) stored, {} already on EDSM, {} refused", self.stored, self.known, self.refused)
    }
}

fn send_edsm(commander: &str, key: &str, game: &(String, String), batch: &[Value], tally: &mut Tally) -> Result<(), String> {
    if batch.is_empty() {
        return Ok(());
    }
    let message = Value::Array(batch.to_vec()).to_string();
    let response = ureq::post(EDSM_URL).timeout(TIMEOUT).set("User-Agent", AGENT).send_form(&[
        ("commanderName", commander),
        ("apiKey", key),
        ("fromSoftware", SOFTWARE),
        ("fromSoftwareVersion", VERSION),
        ("fromGameVersion", &game.0),
        ("fromGameBuild", &game.1),
        ("message", &message),
    ]);
    let response = match response {
        Ok(r) => r,
        Err(ureq::Error::Status(code, r)) => return Err(format!("HTTP {code}: {}", r.into_string().unwrap_or_default())),
        Err(e) => return Err(e.to_string()),
    };
    let remaining = response.header("X-Rate-Limit-Remaining").and_then(|v| v.parse::<i64>().ok());
    let reset = response.header("X-Rate-Limit-Reset").and_then(|v| v.parse::<u64>().ok());
    let reply: Value = serde_json::from_str(&response.into_string().map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    let msgnum = reply["msgnum"].as_i64().unwrap_or(0);
    if msgnum / 100 == 2 {
        return Err(format!("{msgnum} {}", reply["msg"].as_str().unwrap_or("")));
    }
    for r in reply["events"].as_array().into_iter().flatten() {
        match r["msgnum"].as_i64().unwrap_or(0) {
            100 => tally.stored += 1,
            n if n / 100 == 1 => tally.known += 1,
            _ => tally.refused += 1,
        }
    }
    if remaining == Some(0)
        && let Some(reset) = reset
    {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        std::thread::sleep(Duration::from_secs(reset.saturating_sub(now).min(EDSM_MAX_WAIT_S)));
    }
    Ok(())
}

fn strip_localised(v: &mut Value) {
    match v {
        Value::Object(m) => {
            m.retain(|k, _| !k.ends_with("_Localised"));
            m.values_mut().for_each(strip_localised);
        }
        Value::Array(a) => a.iter_mut().for_each(strip_localised),
        _ => {}
    }
}

fn uploader_id(commander: &str) -> String {
    let hash = commander.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3));
    format!("{hash:016x}")
}

fn eddn_message(scan: &Value, ctx: &Context) -> Result<Value, String> {
    let address = scan["SystemAddress"].as_i64().ok_or("the scan has no SystemAddress")?;
    if ctx.address != Some(address) {
        return Err("the scan's system is not the system the journal places the ship in".into());
    }
    let pos = ctx.pos.ok_or("no coordinates for the current system")?;
    let system = ctx.system.clone().ok_or("no current system")?;
    let mut message = scan.clone();
    strip_localised(&mut message);
    let m: &mut Map<String, Value> = message.as_object_mut().ok_or("the scan is not an object")?;
    for k in EDDN_DROP {
        m.remove(k);
    }
    m.entry("StarSystem").or_insert(json!(system));
    m.insert("StarPos".into(), json!(pos));
    m.insert("SystemAddress".into(), json!(address));
    if let Some(h) = ctx.horizons {
        m.insert("horizons".into(), json!(h));
    }
    if let Some(o) = ctx.odyssey {
        m.insert("odyssey".into(), json!(o));
    }
    Ok(json!({
        "$schemaRef": EDDN_SCHEMA,
        "header": {
            "uploaderID": uploader_id(ctx.commander.as_deref().unwrap_or("")),
            "softwareName": SOFTWARE,
            "softwareVersion": VERSION,
            "gameversion": ctx.version,
            "gamebuild": ctx.build,
        },
        "message": message,
    }))
}

fn current_context(dir: &Path, until: &str) -> Context {
    let mut ctx = Context::default();
    let Some(path) = latest_journal(dir) else { return ctx };
    let Some(text) = read_lossy(&path) else { return ctx };
    let wanted: Vec<&str> = CONTEXT_EVENTS.iter().chain(&ARRIVALS).copied().collect();
    for e in text.lines().filter(|l| event_of(l, &wanted)).filter_map(parse) {
        if e["timestamp"].as_str().is_some_and(|t| t > until) {
            break;
        }
        ctx.fold(&e);
    }
    ctx
}

fn publish_neutron(dir: &Path, scan: &Value, sent: &mut HashSet<(i64, i64)>) -> String {
    let body = scan["BodyName"].as_str().unwrap_or("?").to_string();
    let key = (scan["SystemAddress"].as_i64().unwrap_or(0), scan["BodyID"].as_i64().unwrap_or(0));
    if !sent.insert(key) {
        return format!("EDDN: neutron star {body} already sent this session");
    }
    let ctx = current_context(dir, scan["timestamp"].as_str().unwrap_or("~"));
    if !ctx.live() {
        return format!("EDDN: neutron star {body} not sent: game version {:?} is not the live galaxy", ctx.version);
    }
    let envelope = match eddn_message(scan, &ctx) {
        Ok(v) => v,
        Err(e) => {
            sent.remove(&key);
            return format!("EDDN: neutron star {body} not sent: {e}");
        }
    };
    match ureq::post(EDDN_URL).timeout(TIMEOUT).set("User-Agent", AGENT).set("Content-Type", "application/json").send_string(&envelope.to_string()) {
        Ok(_) => format!("EDDN: neutron star {body} sent, for Spansh and the other sites reading EDDN"),
        Err(ureq::Error::Status(code, r)) => format!("EDDN: neutron star {body} refused, HTTP {code}: {}", r.into_string().unwrap_or_default().trim()),
        Err(e) => {
            sent.remove(&key);
            format!("EDDN: neutron star {body} not sent: {e}")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write_journal(dir: &Path, name: &str, lines: &[&str]) {
        std::fs::create_dir_all(dir).unwrap();
        std::fs::write(dir.join(name), lines.join("\n")).unwrap();
    }

    const HEADER: &str = r#"{ "timestamp":"2026-12-20T10:00:00Z", "event":"Fileheader", "part":1, "gameversion":"4.3.0.1", "build":"r1 " }"#;
    const LOAD: &str = r#"{ "timestamp":"2026-12-20T10:00:01Z", "event":"LoadGame", "Commander":"Test Pilot", "Horizons":true, "Odyssey":true, "ShipID":7, "gameversion":"4.3.0.1", "build":"r1 " }"#;

    #[test]
    fn a_sale_keeps_only_the_systems_whose_arrival_star_was_undiscovered() {
        let dir = std::env::temp_dir().join(format!("ed-publish-sold-{}", std::process::id()));
        write_journal(
            &dir,
            "Journal.2026-12-20T100000.01.log",
            &[
                HEADER,
                LOAD,
                r#"{ "timestamp":"2026-12-20T10:01:00Z", "event":"FSDJump", "StarSystem":"Mine", "SystemAddress":11, "StarPos":[1.0,2.0,3.0], "FuelUsed":3.2 }"#,
                r#"{ "timestamp":"2026-12-20T10:01:10Z", "event":"Scan", "BodyName":"Mine", "BodyID":0, "StarSystem":"Mine", "SystemAddress":11, "StarType":"K", "DistanceFromArrivalLS":0.0, "WasDiscovered":false }"#,
                r#"{ "timestamp":"2026-12-20T10:01:20Z", "event":"FSSSignalDiscovered", "SystemAddress":11 }"#,
                r#"{ "timestamp":"2026-12-20T10:02:00Z", "event":"FSDJump", "StarSystem":"Theirs", "SystemAddress":22, "StarPos":[4.0,5.0,6.0] }"#,
                r#"{ "timestamp":"2026-12-20T10:02:10Z", "event":"Scan", "BodyName":"Theirs", "BodyID":0, "StarSystem":"Theirs", "SystemAddress":22, "StarType":"M", "DistanceFromArrivalLS":0.0, "WasDiscovered":true }"#,
                r#"{ "timestamp":"2026-12-20T10:02:20Z", "event":"Scan", "BodyName":"Theirs 1", "BodyID":1, "StarSystem":"Theirs", "SystemAddress":22, "PlanetClass":"Icy body", "DistanceFromArrivalLS":900.0, "WasDiscovered":false }"#,
                r#"{ "timestamp":"2026-12-20T10:03:00Z", "event":"FSDJump", "StarSystem":"Unsold", "SystemAddress":33, "StarPos":[7.0,8.0,9.0] }"#,
            ],
        );
        let names: HashSet<String> = ["Mine", "Theirs"].iter().map(|s| s.to_string()).collect();
        let (found, legacy) = history(&dir, &names);
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(legacy, 0);
        assert!(found["Mine"].discovered);
        assert!(!found["Theirs"].discovered);
        assert!(!found.contains_key("Unsold"));
        let mine: Vec<&str> = found["Mine"].events.iter().map(|(_, _, e)| event_name(e)).collect();
        assert_eq!(mine, ["FSDJump", "Scan"]);
        let scan = &found["Mine"].events[1].2;
        assert_eq!(scan["_systemName"], "Mine");
        assert_eq!(scan["_systemAddress"], 11);
        assert_eq!(scan["_systemCoordinates"], json!([1.0, 2.0, 3.0]));
        assert_eq!(scan["_shipId"], 7);
        assert_eq!(found["Mine"].events[0].0, "4.3.0.1");
    }

    #[test]
    fn a_legacy_game_is_never_sent() {
        let dir = std::env::temp_dir().join(format!("ed-publish-legacy-{}", std::process::id()));
        write_journal(
            &dir,
            "Journal.2026-12-20T100000.01.log",
            &[
                r#"{ "timestamp":"2026-12-20T10:00:00Z", "event":"Fileheader", "part":1, "gameversion":"3.8.0.407", "build":"r1 " }"#,
                r#"{ "timestamp":"2026-12-20T10:01:00Z", "event":"FSDJump", "StarSystem":"Old", "SystemAddress":44, "StarPos":[0.0,0.0,0.0] }"#,
            ],
        );
        let names: HashSet<String> = ["Old".to_string()].into_iter().collect();
        let (found, legacy) = history(&dir, &names);
        let _ = std::fs::remove_dir_all(&dir);
        assert!(found.is_empty());
        assert_eq!(legacy, 1);
    }

    #[test]
    fn a_neutron_scan_becomes_an_eddn_journal_message() {
        let dir = std::env::temp_dir().join(format!("ed-publish-eddn-{}", std::process::id()));
        let jump = r#"{ "timestamp":"2026-12-20T10:01:00Z", "event":"FSDJump", "StarSystem":"Pulsar", "SystemAddress":55, "StarPos":[10.0,20.0,30.0], "FuelLevel":20.0, "JumpDist":50.0 }"#;
        let scan_line = r#"{ "timestamp":"2026-12-20T10:01:10Z", "event":"Scan", "ScanType":"AutoScan", "BodyName":"Pulsar A", "BodyID":1, "StarSystem":"Pulsar", "SystemAddress":55, "StarType":"N", "Luminosity":"VII", "Materials":[{"Name":"iron","Name_Localised":"Iron","Percent":1.0}], "DistanceFromArrivalLS":0.0, "WasDiscovered":false }"#;
        write_journal(&dir, "Journal.2026-12-20T100000.01.log", &[HEADER, LOAD, jump, scan_line]);
        let scan: Value = serde_json::from_str(scan_line).unwrap();
        assert!(is_neutron_scan(&scan));
        let ctx = current_context(&dir, "2026-12-20T10:01:10Z");
        let _ = std::fs::remove_dir_all(&dir);
        assert!(ctx.live());
        let env = eddn_message(&scan, &ctx).unwrap();
        assert_eq!(env["$schemaRef"], EDDN_SCHEMA);
        assert_eq!(env["header"]["gameversion"], "4.3.0.1");
        assert_ne!(env["header"]["uploaderID"], "Test Pilot");
        let m = &env["message"];
        assert_eq!(m["StarPos"], json!([10.0, 20.0, 30.0]));
        assert_eq!(m["SystemAddress"], 55);
        assert_eq!(m["horizons"], true);
        assert_eq!(m["odyssey"], true);
        assert!(m["Materials"][0].get("Name_Localised").is_none());
        let wrong = Context { address: Some(99), ..ctx };
        assert!(eddn_message(&scan, &wrong).is_err());
    }

    #[test]
    fn sold_systems_come_from_either_sale_event() {
        let multi: Value = serde_json::from_str(r#"{ "event":"MultiSellExplorationData", "Discovered":[{"SystemName":"A","NumBodies":3},{"SystemName":"B","NumBodies":1}] }"#).unwrap();
        let single: Value = serde_json::from_str(r#"{ "event":"SellExplorationData", "Systems":["C"], "Discovered":["C 1"] }"#).unwrap();
        assert_eq!(sold_systems(&multi), ["A", "B"]);
        assert_eq!(sold_systems(&single), ["C"]);
    }
}
