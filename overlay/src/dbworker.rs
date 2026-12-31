use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use crate::codex_map::{self, Catalogue};
use crate::database::{
    self, AliasOutcome, CarrierView, Database, ExoSystemRow, MapGrid, MiniDensity, OutcomeRow, RegionExpected, RouteEnd, SectorView,
    Settled, Stats, SystemLocal, SystemMap,
};
use crate::game_api::journal::{self, Waypoint};
use crate::game_api::navroute::Hop;
use crate::neutron_route::ChainHop;
use crate::row::Row;
use crate::timing::Phases;
use crate::unsold::{self, Unsold};

#[derive(Clone, Debug)]
pub enum Only {
    All,
    FromRecordSeen,
}

#[derive(Clone, Debug)]
pub enum Ask {
    ConfirmedTargets { pos: Option<[f64; 3]> },
    ConfirmedKind { pos: Option<[f64; 3]>, kind: &'static str, region: Option<i64>, sector: Option<String>, limit: i64 },
    NeutronTargets { pos: Option<[f64; 3]>, limit: i64 },
    PoiNearest { pos: Option<[f64; 3]> },
    TourTargets { keys: Vec<String>, pos: [f64; 3], radius: f64, limit: i64 },
    GggNearest { pos: Option<[f64; 3]> },
    AdjacentSectors { pos: Option<[f64; 3]> },
    MinimapDensity { pos: Option<[f64; 3]> },
    TopTargets { sector: String, limit: i64, pos: Option<[f64; 3]> },
    UnfoundTargets { sector: String, limit: i64, pos: Option<[f64; 3]> },
    RegionTotals { sector: String, pos: Option<[f64; 3]> },
    RegionExpected,
    SectorExpected { region_id: i64, column: &'static str, limit: i64 },
    RegionSectors { region_id: i64 },
    SectorBest { sector: String, column: &'static str },
    CarrierView {
        system: String,
        system_id: Option<i64>,
        pos: Option<[f64; 3]>,
        target: Option<String>,
        target_pos: Option<[f64; 3]>,
        burned: Vec<(Waypoint, Waypoint)>,
    },
    CarrierDestination,
    SetCarrierDestination { callsign: String, destination: String },
    SetSettings { pairs: Vec<(String, String)> },
    MapGrid,
    MapConfirmed,
    GreenGiants,
    MapCarriers,
    MapStations,
    ColonyDistances,
    TerrainHints,
    GeologyEntries,
    Stats,
    ExobioCodex { journal_dir: PathBuf },
    Unsold { journal_dir: PathBuf },
    CodexKinds { catalogue: Catalogue, pos: Option<[f64; 3]>, journal_dir: PathBuf },
    CodexSites { catalogue: Catalogue, region: u8, journal_dir: PathBuf },
    SectorNames,
    SectorCells,
    SectorView { sector: String, column: &'static str, limit: i64 },
    ServiceNearest { pos: Option<[f64; 3]> },
    SystemLocal { stops: Vec<(String, Option<i64>)> },
    ExobioNearby { pos: [f64; 3], limit: i64 },
    SystemMap {
        bodies: String,
        star: Option<String>,
        id64: Option<i64>,
        system: Option<String>,
        sector: Option<String>,
        pos: Option<[f64; 3]>,
        journal_dir: PathBuf,
        dss_min: i64,
    },
    OutcomeVisit { system: String, ts: Option<String> },
    OutcomeScan { system: String, body: String, star_type: String },
    OutcomeComplete { system: String },
    Outcomes,
    SectorSummary { sector: String },
    RecordArrival { system: String, ts: Option<String> },
    RecordSeen { rows: Vec<Hop>, ts: Option<String> },
    PromoteConfirmed { only: Only },
    PredictedBoxel { names: Vec<String> },
    SettledBy { names: Vec<String> },
    MarkWrong { system: String, source: String, sector: Option<String> },
    RecordAlias {
        system: String,
        canonical: String,
        id64: Option<i64>,
        xyz: [Option<f64>; 3],
        star_class: Option<String>,
        ts: String,
    },
    SolveRoute { origin: [f64; 3], dest: [f64; 3], jump_ly: f64, names: (String, String) },
    RouteHops,
    NeutronCorridor { start: [f64; 3], dest: [f64; 3], pad: f64 },
}

impl Ask {
    pub fn name(&self) -> &'static str {
        match self {
            Ask::ConfirmedTargets { .. } => "confirmed_targets",
            Ask::ConfirmedKind { .. } => "confirmed_kind",
            Ask::NeutronTargets { .. } => "neutron_targets",
            Ask::PoiNearest { .. } => "poi_nearest",
            Ask::TourTargets { .. } => "tour_targets",
            Ask::GggNearest { .. } => "ggg_nearest",
            Ask::AdjacentSectors { .. } => "adjacent_sectors",
            Ask::MinimapDensity { .. } => "minimap_density",
            Ask::TopTargets { .. } => "top_targets",
            Ask::UnfoundTargets { .. } => "unfound_targets",
            Ask::RegionTotals { .. } => "region_totals",
            Ask::RegionExpected { .. } => "region_expected",
            Ask::SectorExpected { .. } => "sector_expected",
            Ask::RegionSectors { .. } => "region_sectors",
            Ask::SectorBest { .. } => "sector_best",
            Ask::CarrierView { .. } => "carrier_view",
            Ask::CarrierDestination => "carrier_destination",
            Ask::SetCarrierDestination { .. } => "carrier_destination_set",
            Ask::SetSettings { .. } => "setting_set",
            Ask::MapGrid => "map_grid",
            Ask::MapConfirmed => "map_confirmed",
            Ask::GreenGiants => "green_giants",
            Ask::MapCarriers => "map_carriers",
            Ask::MapStations => "map_stations",
            Ask::ColonyDistances => "colony_distances",
            Ask::TerrainHints => "terrain_hints",
            Ask::GeologyEntries => "geology_entries",
            Ask::Stats => "stats",
            Ask::ExobioCodex { .. } => "exobio_codex",
            Ask::Unsold { .. } => "unsold",
            Ask::CodexKinds { .. } => "codex_kinds",
            Ask::CodexSites { .. } => "codex_sites",
            Ask::SectorNames => "sector_names",
            Ask::SectorCells => "sector_cells",
            Ask::SectorView { .. } => "sector_view",
            Ask::ServiceNearest { .. } => "service_nearest",
            Ask::SystemLocal { .. } => "system_local",
            Ask::ExobioNearby { .. } => "exobio_nearby",
            Ask::SystemMap { .. } => "system_map",
            Ask::OutcomeVisit { .. } => "outcome_visit",
            Ask::OutcomeScan { .. } => "outcome_scan",
            Ask::OutcomeComplete { .. } => "outcome_complete",
            Ask::Outcomes => "outcomes",
            Ask::SectorSummary { .. } => "sector_summary",
            Ask::RecordArrival { .. } => "record_arrival",
            Ask::RecordSeen { .. } => "record_seen",
            Ask::PromoteConfirmed { .. } => "promote_confirmed",
            Ask::PredictedBoxel { .. } => "predicted_boxel",
            Ask::SettledBy { .. } => "settled_by",
            Ask::MarkWrong { .. } => "mark_wrong",
            Ask::RecordAlias { .. } => "record_alias",
            Ask::SolveRoute { .. } => "solve_route",
            Ask::RouteHops => "route_hops",
            Ask::NeutronCorridor { .. } => "neutron_corridor",
        }
    }
}

#[derive(Clone, Debug)]
pub enum Answer {
    Rows(Vec<Row>),
    MaybeRows(Option<Vec<Row>>),
    Summary([i64; 3]),
    Arrival(Option<String>),
    Names(Vec<String>),
    Cells(Vec<(i64, String)>),
    Count(i64),
    NameSet(HashSet<String>),
    Settled(Vec<Settled>),
    Bool(bool),
    Alias(AliasOutcome),
    Chain(Option<Vec<ChainHop>>),
    Routes(BTreeMap<String, Vec<RouteEnd>>),
    Points(Vec<String>, Vec<[f64; 3]>),
    Regions(Vec<RegionExpected>),
    RegionSectors(Vec<RegionExpected>, [f64; crate::kinds::KINDS.len()]),
    Pick(Option<(String, Option<f64>)>),
    Carrier(Box<CarrierView>),
    Text(Option<String>),
    Map(Box<MapGrid>),
    Density(Option<Box<MiniDensity>>),
    Sector(Option<Box<SectorView>>),
    Local(Vec<(String, SystemLocal)>),
    ExoSystems(Vec<ExoSystemRow>),
    SystemMap(Box<SystemMap>),
    Outcomes(Vec<OutcomeRow>),
    Stats(Box<Stats>),
    ExobioCodex(Vec<crate::exobio_codex::Region>),
    Unsold(Unsold),
    CodexKinds(Vec<codex_map::Region>),
    CodexSites(Vec<codex_map::Site>),
    GreenGiants(Vec<codex_map::GreenGiant>),
    Colony(HashMap<String, f64>),
    Terrain(HashMap<String, String>),
    Geology(Vec<(String, String)>),
}

pub type Results = HashMap<&'static str, Answer>;

struct Request {
    req_id: u64,
    asks: Vec<Ask>,
    write: bool,
    key: Option<String>,
}

pub struct DbWorker {
    tx: Option<Sender<Request>>,
    rx: Receiver<(u64, Result<Results, String>)>,
    newest: Arc<Mutex<HashMap<String, u64>>>,
    thread: Option<JoinHandle<()>>,
}

impl DbWorker {
    pub fn start(state: PathBuf, idle_seconds: f64, slow_ms: i64) -> DbWorker {
        let (tx, rx_in) = mpsc::channel::<Request>();
        let (tx_out, rx) = mpsc::channel();
        let newest: Arc<Mutex<HashMap<String, u64>>> = Arc::default();
        let seen = Arc::clone(&newest);
        let thread = std::thread::Builder::new()
            .name("db".into())
            .spawn(move || {
                let mut db = Database::new(&state, Phases::new(slow_ms, "[db] "));
                loop {
                    let req = match rx_in.recv_timeout(Duration::from_secs(1)) {
                        Ok(req) => req,
                        Err(RecvTimeoutError::Timeout) => {
                            db.release_if_idle(idle_seconds);
                            continue;
                        }
                        Err(RecvTimeoutError::Disconnected) => break,
                    };
                    if let Some(key) = &req.key
                        && seen.lock().unwrap().get(key).is_some_and(|&n| n != req.req_id) {
                            continue;
                        }
                    let timing = db.timing.clone();
                    let result = {
                        let _span = timing.span("db");
                        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| serve(&mut db, &req)))
                            .unwrap_or_else(|p| Err(panic_text(&p)))
                    };
                    if tx_out.send((req.req_id, result)).is_err() {
                        break;
                    }
                }
                db.close();
            })
            .expect("cannot start the database thread");
        DbWorker { tx: Some(tx), rx, newest, thread: Some(thread) }
    }

    pub fn submit(&self, req_id: u64, asks: Vec<Ask>, write: bool, key: Option<String>) {
        if let Some(k) = &key {
            self.newest.lock().unwrap().insert(k.clone(), req_id);
        }
        if let Some(tx) = &self.tx {
            let _ = tx.send(Request { req_id, asks, write, key });
        }
    }

    pub fn drain(&self) -> Vec<(u64, Result<Results, String>)> {
        self.rx.try_iter().collect()
    }

    pub fn stop(&mut self) {
        self.tx = None;
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

impl Drop for DbWorker {
    fn drop(&mut self) {
        self.stop();
    }
}

pub fn panic_text(p: &Box<dyn std::any::Any + Send>) -> String {
    p.downcast_ref::<String>()
        .cloned()
        .or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string()))
        .unwrap_or_else(|| "panic".into())
}

fn serve(db: &mut Database, req: &Request) -> Result<Results, String> {
    if !req.write {
        let wrote: Vec<&str> =
            req.asks.iter().map(Ask::name).filter(|n| database::WRITES.contains(n)).collect();
        if !wrote.is_empty() {
            return Err(format!("write method in a read request: {wrote:?}"));
        }
    }
    let mut results = Results::new();
    for ask in &req.asks {
        let timing = db.timing.clone();
        let _p = timing.phase(ask.name());
        let answer = run(db, ask, &results).map_err(|e| format!("{}: {e}", ask.name()))?;
        results.insert(ask.name(), answer);
    }
    Ok(results)
}

fn run(db: &mut Database, ask: &Ask, done: &Results) -> Result<Answer, String> {
    Ok(match ask {
        Ask::ConfirmedTargets { pos } => Answer::Rows(db.confirmed_targets(*pos)?),
        Ask::ConfirmedKind { pos, kind, region, sector, limit } => Answer::Rows(db.confirmed_kind(*pos, kind, *region, sector.as_deref(), *limit)?),
        Ask::NeutronTargets { pos, limit } => Answer::Rows(db.neutron_targets(*pos, *limit)?),
        Ask::PoiNearest { pos } => Answer::Rows(db.poi_nearest(*pos)?),
        Ask::TourTargets { keys, pos, radius, limit } => Answer::Rows(db.tour_targets(keys, *pos, *radius, *limit)?),
        Ask::GggNearest { pos } => Answer::Rows(db.ggg_nearest(*pos)?),
        Ask::AdjacentSectors { pos } => {
            Answer::Rows(db.adjacent_sectors(*pos)?)
        }
        Ask::MinimapDensity { pos } => Answer::Density(db.minimap_density(*pos)?.map(Box::new)),
        Ask::TopTargets { sector, limit, pos } => Answer::Rows(db.top_targets(sector, *limit, *pos)?),
        Ask::UnfoundTargets { sector, limit, pos } => Answer::Rows(db.unfound_targets(sector, *limit, *pos)?),
        Ask::RegionTotals { sector, pos } => Answer::MaybeRows(db.region_totals(sector, *pos)?),
        Ask::RegionExpected => Answer::Regions(db.region_expected()?),
        Ask::SectorExpected { region_id, column, limit } => {
            Answer::Regions(db.sector_expected(*region_id, column, *limit)?)
        }
        Ask::RegionSectors { region_id } => {
            let (rows, galaxy) = db.region_sectors(*region_id)?;
            Answer::RegionSectors(rows, galaxy)
        }
        Ask::SectorBest { sector, column } => Answer::Pick(db.sector_best(sector, column)?),
        Ask::CarrierView { system, system_id, pos, target, target_pos, burned } => {
            Answer::Carrier(Box::new(db.carrier_view(system, *system_id, *pos, target.as_deref(), *target_pos, burned)?))
        }
        Ask::CarrierDestination => Answer::Text(db.carrier_destination()?),
        Ask::SetCarrierDestination { callsign, destination } => {
            Answer::Count(db.set_carrier_destination(callsign, destination)? as i64)
        }
        Ask::SetSettings { pairs } => Answer::Count(db.set_settings(pairs)? as i64),
        Ask::MapGrid => Answer::Map(Box::new(db.map_grid()?)),
        Ask::MapConfirmed => {
            let (kinds, pts) = db.map_confirmed()?;
            Answer::Points(kinds, pts)
        }
        Ask::GreenGiants => Answer::GreenGiants(db.green_giants()?),
        Ask::MapCarriers => {
            let (callsigns, pts) = db.map_carriers()?;
            Answer::Points(callsigns, pts)
        }
        Ask::MapStations => {
            let (pads, pts) = db.map_stations()?;
            Answer::Points(pads, pts)
        }
        Ask::ColonyDistances => Answer::Colony(db.colony_distances()?),
        Ask::TerrainHints => Answer::Terrain(db.terrain_hints()?),
        Ask::GeologyEntries => Answer::Geology(db.geology_entries()?),
        Ask::Stats => Answer::Stats(Box::new(db.stats()?)),
        Ask::ExobioCodex { journal_dir } => Answer::ExobioCodex(db.exobio_codex(&journal::read_codex(journal_dir))?),
        Ask::Unsold { journal_dir } => Answer::Unsold(unsold::read(journal_dir, &db.species_values()?)),
        Ask::CodexKinds { catalogue, pos, journal_dir } => Answer::CodexKinds(db.codex_kinds(*catalogue, *pos, &journal::read_codex(journal_dir))?),
        Ask::CodexSites { catalogue, region, journal_dir } => Answer::CodexSites(db.codex_sites(*catalogue, *region, &journal::read_codex(journal_dir))?),
        Ask::SectorNames => Answer::Names(db.sector_names()?),
        Ask::SectorCells => Answer::Cells(db.sector_cells()?),
        Ask::SectorView { sector, column, limit } => {
            Answer::Sector(db.sector_view(sector, column, *limit)?.map(Box::new))
        }
        Ask::ServiceNearest { pos } => Answer::Rows(db.service_nearest(*pos)?),
        Ask::SystemLocal { stops } => Answer::Local(stops.iter().map(|(system, id64)| Ok((system.clone(), db.system_local(system, *id64)?))).collect::<database::DbResult<_>>()?),
        Ask::ExobioNearby { pos, limit } => Answer::ExoSystems(db.exobio_nearby(*pos, *limit)?),
        Ask::SystemMap { bodies, star, id64, system, sector, pos, journal_dir, dss_min } => {
            let codex = journal::read_codex(journal_dir);
            let map = db.system_map(bodies, star.as_deref(), *id64, system.as_deref(), sector.as_deref(), *pos, &codex, *dss_min)?;
            Answer::SystemMap(Box::new(map))
        }
        Ask::OutcomeVisit { system, ts } => Answer::Count(db.outcome_visit(system, ts.as_deref())? as i64),
        Ask::OutcomeScan { system, body, star_type } => Answer::Count(db.outcome_scan(system, body, star_type)? as i64),
        Ask::OutcomeComplete { system } => Answer::Count(db.outcome_complete(system)? as i64),
        Ask::Outcomes => Answer::Outcomes(db.outcomes()?),
        Ask::SectorSummary { sector } => Answer::Summary(db.sector_summary(sector)?),
        Ask::RecordArrival { system, ts } => {
            Answer::Arrival(db.record_arrival(system, ts.as_deref())?)
        }
        Ask::RecordSeen { rows, ts } => Answer::Names(db.record_seen(rows, ts.as_deref())?),
        Ask::PromoteConfirmed { only } => match only {
            Only::All => Answer::Count(db.promote_confirmed(None)?),
            Only::FromRecordSeen => {
                let Some(Answer::Names(names)) = done.get("record_seen") else {
                    return Err("promote_confirmed asked for record_seen's answer before it ran".into());
                };
                Answer::Count(db.promote_confirmed(Some(names))?)
            }
        },
        Ask::PredictedBoxel { names } => Answer::NameSet(db.predicted_boxel(names)?),
        Ask::SettledBy { names } => Answer::Settled(db.settled_by(names)?),
        Ask::MarkWrong { system, source, sector } => Answer::Bool(db.mark_wrong(system, source, sector.as_deref())?),
        Ask::RecordAlias { system, canonical, id64, xyz, star_class, ts } => {
            Answer::Alias(db.record_alias(system, canonical, *id64, *xyz, star_class.as_deref(), ts)?)
        }
        Ask::SolveRoute { origin, dest, jump_ly, names } => {
            Answer::Chain(db.solve_route(*origin, *dest, *jump_ly, (&names.0, &names.1))?)
        }
        Ask::RouteHops => Answer::Routes(db.route_hops()?),
        Ask::NeutronCorridor { start, dest, pad } => {
            let (names, pts) = db.neutron_corridor(*start, *dest, *pad)?;
            Answer::Points(names, pts)
        }
    })
}
