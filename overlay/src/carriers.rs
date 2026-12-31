use std::collections::HashSet;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, SystemTime};

use serde_json::{Value, json};

use crate::log::utc_iso_at;
use crate::row::{ROW_CARRIER, Row};
use crate::say;

const URL: &str = "https://spansh.co.uk/api/stations/search";
const AGENT: &str = concat!("explorers-companion/", env!("CARGO_PKG_VERSION"));
const DSSA_URL: &str = "https://edastro.com/mapcharts/files/DSSAdeployments.csv";
const DSSA_ACTIVE: &str = ",Carrier Operational,";
const CARRIER_TYPE: &str = "Drake-Class Carrier";
const DOCKING: &str = "All";
const FRESH_DAYS: u64 = 7;
const PARKED_DAYS: u64 = 90;
const CANDIDATES: usize = 20;
const TIMEOUT: Duration = Duration::from_secs(30);

struct Service {
    name: &'static str,
    label: &'static str,
    detail: &'static str,
}

pub const CARRIER_ROWS: usize = SERVICES.len();
const SERVICES: [Service; 3] = [
    Service { name: "Universal Cartographics", label: "UC CARR", detail: "UC on a carrier" },
    Service { name: "Vista Genomics", label: "VISTA CARR", detail: "Vista on a carrier" },
    Service { name: "Redemption Office", label: "REDEEM CARR", detail: "Redemption on a carrier" },
];

type Parked = Arc<HashSet<String>>;

pub struct Carriers {
    tx: Sender<([f64; 3], Parked)>,
    rx: Receiver<Result<Vec<Row>, String>>,
    parked: Parked,
}

impl Carriers {
    pub fn start() -> Carriers {
        let (tx, rx_in) = mpsc::channel::<([f64; 3], Parked)>();
        let (tx_out, rx) = mpsc::channel();
        let _ = std::thread::Builder::new().name("carriers".into()).spawn(move || {
            let mut dssa = Vec::new();
            while let Ok(mut ask) = rx_in.recv() {
                while let Ok(newer) = rx_in.try_recv() {
                    ask = newer;
                }
                if dssa.is_empty() {
                    dssa = dssa_callsigns().unwrap_or_else(|e| {
                        say!("DSSA carriers: EDAstro's list failed, asking again on the next move: {e}");
                        Vec::new()
                    });
                }
                if tx_out.send(nearest(ask.0, &ask.1, &dssa)).is_err() {
                    break;
                }
            }
        });
        Carriers { tx, rx, parked: Parked::default() }
    }

    pub fn know_parked(&mut self, callsigns: Vec<String>) {
        self.parked = Arc::new(callsigns.into_iter().collect());
    }

    pub fn request(&self, pos: [f64; 3]) {
        let _ = self.tx.send((pos, self.parked.clone()));
    }

    pub fn drain(&self) -> Option<Result<Vec<Row>, String>> {
        self.rx.try_iter().last()
    }
}

fn days_before(now: SystemTime, days: u64) -> String {
    utc_iso_at(now - Duration::from_secs(days * 86_400))
}

fn body(pos: [f64; 3], service: &Service, among: (&str, Value), days: u64, limit: usize, now: SystemTime) -> Value {
    let (field, value) = among;
    json!({
        "filters": {
            "type": {"value": [CARRIER_TYPE]},
            field: {"value": value},
            "services": [{"name": [service.name]}],
            "updated_at": {"value": [days_before(now, days), utc_iso_at(now)], "comparison": "<=>"}
        },
        "sort": [{"distance": {"direction": "asc"}}],
        "size": limit,
        "page": 0,
        "reference_coords": {"x": pos[0], "y": pos[1], "z": pos[2]}
    })
}

fn search(body: &Value) -> Result<Vec<Value>, String> {
    let text = ureq::post(URL)
        .timeout(TIMEOUT)
        .set("User-Agent", AGENT)
        .set("Content-Type", "application/json")
        .send_string(&body.to_string())
        .map_err(|e| e.to_string())?
        .into_string()
        .map_err(|e| e.to_string())?;
    let mut v: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    match v["results"].take() {
        Value::Array(results) => Ok(results),
        _ => Err(format!("no results in the reply: {}", v["error"])),
    }
}

pub fn dssa_callsigns() -> Result<Vec<String>, String> {
    let text = ureq::get(DSSA_URL).timeout(TIMEOUT).set("User-Agent", AGENT).call().map_err(|e| e.to_string())?.into_string().map_err(|e| e.to_string())?;
    let callsigns = active_callsigns(&text);
    if callsigns.is_empty() { Err("no active carrier in the list".into()) } else { Ok(callsigns) }
}

fn active_callsigns(csv: &str) -> Vec<String> {
    csv.lines().filter(|l| l.contains(DSSA_ACTIVE)).filter_map(|l| l.split(',').nth(1)).filter(|c| !c.is_empty()).map(String::from).collect()
}

pub fn nearest(pos: [f64; 3], parked: &HashSet<String>, dssa: &[String]) -> Result<Vec<Row>, String> {
    let now = SystemTime::now();
    let since = days_before(now, FRESH_DAYS);
    let mut rows = Vec::new();
    for service in &SERVICES {
        let pick = |found: Vec<Value>| found.iter().find_map(|r| row(service, r, &since, parked, dssa));
        let open = || ("carrier_docking_access", json!([DOCKING]));
        let mut near = pick(search(&body(pos, service, open(), PARKED_DAYS, CANDIDATES, now))?);
        if near.is_none() {
            near = pick(search(&body(pos, service, open(), FRESH_DAYS, 1, now))?);
        }
        if !dssa.is_empty() {
            let deployed = pick(search(&body(pos, service, ("name", json!(dssa)), PARKED_DAYS, CANDIDATES, now))?);
            near = near.into_iter().chain(deployed).min_by(|a, b| a.dist_ly.unwrap_or(f64::INFINITY).total_cmp(&b.dist_ly.unwrap_or(f64::INFINITY)));
        }
        rows.extend(near);
    }
    Ok(rows)
}

fn row(service: &Service, r: &Value, since: &str, parked: &HashSet<String>, dssa: &[String]) -> Option<Row> {
    let callsign = r["name"].as_str()?;
    let deployed = dssa.iter().any(|c| c == callsign);
    let open = r["carrier_docking_access"] == DOCKING || (deployed && r["carrier_docking_access"].is_null());
    let offered = r["services"].as_array().is_some_and(|s| s.iter().any(|s| s["name"] == service.name));
    let fresh = r["updated_at"].as_str().is_some_and(|at| at >= since);
    if !open || !offered || !(fresh || deployed || parked.contains(callsign)) {
        return None;
    }
    Some(Row {
        system: Some(r["system_name"].as_str()?.to_string()),
        type_label: Some(service.label.into()),
        dist_ly: r["distance"].as_f64(),
        row_grp: Some(ROW_CARRIER),
        wide_text: Some(callsign.to_string()),
        detail: Some(service.detail.into()),
        x: r["system_x"].as_f64(),
        y: r["system_y"].as_f64(),
        z: r["system_z"].as_f64(),
        ..Row::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asks_for_the_nearest_carriers_with_the_service_anyone_may_dock_at() {
        for service in &SERVICES {
            let b = body([1.0, 2.0, 3.0], service, ("carrier_docking_access", json!([DOCKING])), FRESH_DAYS, 1, SystemTime::now());
            assert_eq!(b["filters"]["carrier_docking_access"]["value"][0], DOCKING);
            assert_eq!(b["filters"]["services"][0]["name"][0], service.name);
            assert_eq!(b["filters"]["type"]["value"][0], CARRIER_TYPE);
            assert!(b["sort"][0].get("distance").is_some());
            assert!(service.label.len() <= crate::theme::NEAREST_TYPE_W);
        }
    }

    #[test]
    fn keeps_only_open_carriers_with_the_service_seen_lately_or_parked() {
        let [uc, vista, redeem] = &SERVICES;
        let carrier = |name: &str, access: Value, at: &str| {
            json!({"name": name, "system_name": "Great Annihilator", "distance": 3289.0, "system_x": 1.0, "system_y": 2.0, "system_z": 3.0,
                   "carrier_docking_access": access, "updated_at": at, "services": [{"name": "Dock"}, {"name": uc.name}]})
        };
        let parked = HashSet::from(["P4R-KED".to_string()]);
        let kept = |service, name, access, at| row(service, &carrier(name, access, at), "2026-12-20T00:00:00Z", &parked, &["DSS-A00".to_string()]);
        let (new, old) = ("2026-12-24T04:20:12Z", "2026-11-01T00:00:00Z");
        let r = kept(uc, "V4V-2XZ", json!("All"), new).unwrap();
        assert_eq!((r.type_label.as_deref(), r.wide_text.as_deref(), r.xyz()), (Some("UC CARR"), Some("V4V-2XZ"), Some([1.0, 2.0, 3.0])));
        assert!(kept(vista, "V4V-2XZ", json!("All"), new).is_none());
        assert!(kept(uc, "V4V-2XZ", json!("Friends"), new).is_none());
        assert!(kept(uc, "P4R-KED", Value::Null, new).is_none());
        assert!(kept(uc, "V4V-2XZ", json!("All"), old).is_none());
        assert!(kept(uc, "P4R-KED", json!("All"), old).is_some());
        assert!(kept(uc, "DSS-A00", Value::Null, old).is_some());
        assert!(kept(uc, "DSS-A00", json!("Squadron Friends"), new).is_none());
        assert!(kept(redeem, "DSS-A00", json!("All"), new).is_none());
        assert!(kept(redeem, "DSS-A00", Value::Null, new).is_none());
    }

    #[test]
    fn reads_the_active_callsigns_of_the_dssa_list() {
        let csv = [
            "Num,Callsign,Name,Commander,Status,DeploymentLocation",
            r#"1,ABC-12D,"DSSA One, Two",Someone,Carrier Operational,Oorb Broae DF-A e6"#,
            "2,EFG-34H,DSSA Gone,Someone,Decommissioned,Sol",
        ];
        assert_eq!(active_callsigns(&csv.join("\n")), ["ABC-12D"]);
    }
}
