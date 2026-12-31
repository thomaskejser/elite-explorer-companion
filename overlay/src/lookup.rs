use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::Duration;

use serde_json::Value;

use crate::bands::Look;
use crate::exobio::{air_words, family_of_class};
use crate::jump::{WORLDS, World};

const AGENT: &str = concat!("explorers-companion/", env!("CARGO_PKG_VERSION"));
const EDSM_BODIES: &str = "https://www.edsm.net/api-system-v1/bodies";
const EDSM_SYSTEM: &str = "https://www.edsm.net/api-v1/system";
const SPANSH_DUMP: &str = "https://spansh.co.uk/api/dump";
const TIMEOUT: Duration = Duration::from_secs(20);
const BIO: &str = "$SAA_SignalType_Biological;";
const GEO: &str = "$SAA_SignalType_Geological;";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SystemInfo {
    pub bodies: usize,
    pub discovered_by: Option<(String, String)>,
    pub bio: usize,
    pub bio_bodies: usize,
    pub geo: usize,
    pub worlds: Vec<World>,
    pub stations: usize,
    pub carriers: usize,
    pub open_carriers: usize,
    pub targets: Vec<KnownBody>,
    pub body_ids: BTreeSet<i64>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct KnownBody {
    pub id: i64,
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
}

fn look(b: &Value) -> Look {
    let ringed = b["rings"].as_array().is_some_and(|r| !r.is_empty());
    Look::of(family_of_class(b["subType"].as_str()), b["atmosphereType"].as_str(), ringed)
}

fn world(b: &Value) -> Option<World> {
    let family = family_of_class(b["subType"].as_str());
    WORLDS.contains(&family).then_some(World { id: b["bodyId"].as_i64()?, family, look: look(b), mapped: false })
}

fn journal_atmosphere(spansh: &str) -> Option<String> {
    let a = spansh.to_lowercase().replace('-', " ").replace("sulphur", "sulfur");
    (a.starts_with("thin ")).then(|| format!("{a} atmosphere"))
}

fn known_body(b: &Value) -> Option<KnownBody> {
    let count = |key: &str| b["signals"]["signals"][key].as_i64().unwrap_or(0);
    let atmo = b["atmosphereType"].as_str().and_then(journal_atmosphere);
    let cls = b["subType"].as_str();
    let landable = b["isLandable"].as_bool();
    let worth = count(BIO) > 0 || count(GEO) > 0 || WORLDS.contains(&family_of_class(cls)) || (atmo.is_some() && landable == Some(true));
    if !worth {
        return None;
    }
    Some(KnownBody {
        id: b["bodyId"].as_i64()?,
        name: b["name"].as_str()?.to_string(),
        cls: cls.map(String::from),
        atmo,
        air: b["atmosphereType"].as_str().map(|a| air_words(a, None)),
        look: look(b),
        temp: b["surfaceTemperature"].as_f64(),
        ls: b["distanceToArrival"].as_f64(),
        landable,
        volcanism: b["volcanismType"].as_str().map(str::to_lowercase).filter(|v| v != "no volcanism"),
        known: b["signals"].is_object(),
        bio: count(BIO),
        geo: count(GEO),
    })
}

struct Worker<Q, A> {
    tx: Sender<Q>,
    rx: Receiver<(String, A)>,
}

impl<Q: Send + 'static, A: Send + 'static> Worker<Q, A> {
    fn start(name: &str, work: fn(&Q) -> (String, A)) -> Worker<Q, A> {
        let (tx, rx_in) = mpsc::channel::<Q>();
        let (tx_out, rx) = mpsc::channel();
        let _ = std::thread::Builder::new().name(name.into()).spawn(move || {
            while let Ok(q) = rx_in.recv() {
                if tx_out.send(work(&q)).is_err() {
                    break;
                }
            }
        });
        Worker { tx, rx }
    }

    fn take(&self) -> Vec<(String, A)> {
        self.rx.try_iter().collect()
    }
}

pub struct Lookup(Worker<(String, Option<i64>), Result<SystemInfo, String>>);

impl Lookup {
    pub fn start() -> Lookup {
        Lookup(Worker::start("lookup", |(name, id64)| (name.clone(), fetch(name, *id64))))
    }

    pub fn ask(&self, name: &str, id64: Option<i64>) {
        let _ = self.0.tx.send((name.to_string(), id64));
    }

    pub fn take(&self) -> Vec<(String, Result<SystemInfo, String>)> {
        self.0.take()
    }
}

pub struct Visits(Worker<(PathBuf, i64), (i64, Vec<Value>)>);

impl Visits {
    pub fn start() -> Visits {
        Visits(Worker::start("visits", |(dir, address)| (String::new(), (*address, crate::game_api::journal::read_survey(dir, *address)))))
    }

    pub fn ask(&self, dir: &Path, address: i64) {
        let _ = self.0.tx.send((dir.to_path_buf(), address));
    }

    pub fn take(&self) -> Vec<(i64, Vec<Value>)> {
        self.0.take().into_iter().map(|(_, found)| found).collect()
    }
}

pub type Located = Result<Option<[f64; 3]>, String>;

pub struct Locate(Worker<String, Located>);

impl Locate {
    pub fn start() -> Locate {
        Locate(Worker::start("locate", |name| (name.clone(), locate(name))))
    }

    pub fn ask(&self, name: &str) {
        let _ = self.0.tx.send(name.to_string());
    }

    pub fn take(&self) -> Vec<(String, Located)> {
        self.0.take()
    }
}

fn locate(name: &str) -> Located {
    let got = get(&format!("{EDSM_SYSTEM}?systemName={}&showCoordinates=1", encode(name)))?;
    Ok(got.as_ref().and_then(coords))
}

fn coords(system: &Value) -> Option<[f64; 3]> {
    let c = system.get("coords")?;
    Some([c.get("x")?.as_f64()?, c.get("y")?.as_f64()?, c.get("z")?.as_f64()?])
}

fn get(url: &str) -> Result<Option<Value>, String> {
    match ureq::get(url).timeout(TIMEOUT).set("User-Agent", AGENT).call() {
        Ok(r) => r.into_string().map_err(|e| e.to_string()).and_then(|t| {
            serde_json::from_str(&t).map(Some).map_err(|e| e.to_string())
        }),
        Err(ureq::Error::Status(404, _)) => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}

fn fetch(name: &str, id64: Option<i64>) -> Result<SystemInfo, String> {
    let edsm = get(&format!("{EDSM_BODIES}?systemName={}", encode(name)))?;
    let spansh = match id64 {
        Some(id) => get(&format!("{SPANSH_DUMP}/{id}/"))?.map(|v| v["system"].clone()),
        None => None,
    };
    Ok(merge(edsm.as_ref(), spansh.as_ref()))
}

pub fn spansh_system(id64: i64) -> Result<Option<(String, SystemInfo)>, String> {
    let Some(dump) = get(&format!("{SPANSH_DUMP}/{id64}/"))? else { return Ok(None) };
    let system = &dump["system"];
    Ok(Some((system["name"].as_str().unwrap_or_default().to_string(), merge(None, Some(system)))))
}

fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

pub fn merge(edsm: Option<&Value>, spansh: Option<&Value>) -> SystemInfo {
    let empty = Vec::new();
    let e_bodies = edsm.and_then(|v| v["bodies"].as_array()).unwrap_or(&empty);
    let s_bodies = spansh.and_then(|v| v["bodies"].as_array()).unwrap_or(&empty);
    let e_count = edsm.and_then(|v| v["bodyCount"].as_u64()).unwrap_or(0) as usize;
    let discovered_by = e_bodies.iter().find_map(|b| {
        let d = &b["discovery"];
        Some((d["commander"].as_str()?.to_string(), d["date"].as_str()?.chars().take(10).collect()))
    });
    let signals = |key: &str| s_bodies.iter().map(|b| b["signals"]["signals"][key].as_u64().unwrap_or(0) as usize).sum();
    let stations = spansh.and_then(|v| v["stations"].as_array()).unwrap_or(&empty);
    let is_carrier = |s: &&Value| s["type"].as_str().is_some_and(|t| t.contains("Carrier"));
    let carriers = stations.iter().filter(is_carrier).count();
    let open_carriers = stations.iter().filter(is_carrier).filter(|s| s["carrierDockingAccess"].as_str() == Some("All")).count();
    SystemInfo {
        bodies: e_count.max(e_bodies.len()).max(s_bodies.len()),
        discovered_by,
        bio: signals(BIO),
        bio_bodies: s_bodies.iter().filter(|b| b["signals"]["signals"][BIO].as_u64().unwrap_or(0) > 0).count(),
        geo: signals(GEO),
        worlds: s_bodies.iter().filter_map(world).collect(),
        stations: stations.len() - carriers,
        carriers,
        open_carriers,
        targets: s_bodies.iter().filter_map(known_body).collect(),
        body_ids: e_bodies.iter().chain(s_bodies).filter_map(|b| b["bodyId"].as_i64()).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bands::Air;
    use serde_json::json;

    #[test]
    fn merges_both_feeds() {
        let edsm = json!({"bodyCount": 3, "bodies": [
            {"name": "A", "isMainStar": true, "subType": "A (Blue-White) Star", "spectralClass": "A9", "luminosity": "VI"},
            {"discovery": {"commander": "harryboa", "date": "2021-04-22 22:24:24"}}]});
        let spansh = json!({"bodies": [{"bodyId": 4, "name": "X 1 a", "subType": "High metal content world",
                                        "atmosphereType": "Thin Sulphur dioxide", "surfaceTemperature": 171.5,
                                        "signals": {"signals": {BIO: 2, GEO: 1}}}, {}],
                            "stations": [{"type": "Drake-Class Carrier", "carrierDockingAccess": "All"},
                                         {"type": "Drake-Class Carrier", "carrierDockingAccess": "Friends"},
                                         {"type": "Outpost", "carrierDockingAccess": "All"},
                                         {"type": "Orbis Starport", "carrierDockingAccess": "All"}]});
        let i = merge(Some(&edsm), Some(&spansh));
        assert_eq!(i.bodies, 3);
        assert_eq!(i.discovered_by, Some(("harryboa".into(), "2021-04-22".into())));
        assert_eq!((i.bio, i.bio_bodies, i.geo, i.stations, i.carriers, i.open_carriers), (2, 1, 1, 2, 2, 1));
        assert_eq!(i.targets.len(), 1);
        let t = &i.targets[0];
        assert_eq!((t.id, t.bio, t.geo, t.known), (4, 2, 1, true));
        assert_eq!(t.atmo.as_deref(), Some("thin sulfur dioxide atmosphere"));
        assert_eq!(journal_atmosphere("No atmosphere"), None);
        assert_eq!(journal_atmosphere("Thin Neon-rich").as_deref(), Some("thin neon rich atmosphere"));
    }

    #[test]
    fn keeps_the_bodies_worth_a_visit() {
        let spansh = json!({"bodies": [
            {"bodyId": 1, "name": "X 1", "subType": "Rocky body", "isLandable": true, "atmosphereType": "Thin Carbon dioxide",
             "surfaceTemperature": 165.0, "distanceToArrival": 812.5},
            {"bodyId": 2, "name": "X 2", "subType": "Rocky body", "isLandable": true},
            {"bodyId": 3, "name": "X 3", "subType": "Earth-like world", "rings": [{"name": "X 3 A Ring"}], "signals": {"signals": {}}},
            {"bodyId": 4, "name": "X 4", "subType": "Icy body", "isLandable": true, "volcanismType": "Major Water Geysers",
             "signals": {"signals": {GEO: 3}}}]});
        let t = merge(None, Some(&spansh)).targets;
        assert_eq!(t.iter().map(|b| b.id).collect::<Vec<_>>(), vec![1, 3, 4]);
        assert_eq!((t[0].look.air, t[1].look), (Some(Air::CarbonDioxide), Look { air: Some(Air::EarthLike), ringed: true }));
        assert_eq!((t[0].known, t[0].ls, t[0].landable), (false, Some(812.5), Some(true)));
        assert!(t[1].known);
        assert_eq!((t[2].geo, t[2].bio), (3, 0));
        assert_eq!(t[2].volcanism.as_deref(), Some("major water geysers"));
    }

    #[test]
    fn reads_edsm_coordinates() {
        let found: Value = serde_json::from_str(r#"{"name":"Colonia","coords":{"x":-9530.5,"y":-910.28125,"z":19808.125}}"#).unwrap();
        assert_eq!(coords(&found), Some([-9530.5, -910.28125, 19808.125]));
        assert_eq!(coords(&serde_json::from_str::<Value>("[]").unwrap()), None);
    }

    #[test]
    fn an_unknown_system_has_nothing() {
        assert_eq!(merge(Some(&json!({})), None), SystemInfo::default());
        assert_eq!(encode("Thailoi RK-V d3-13"), "Thailoi%20RK-V%20d3-13");
    }
}
