use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::Instant;

use duckdb::types::Value;
use duckdb::{Connection, params_from_iter};

use crate::codex_map::{self, CATALOG_SIGHTS, Catalogue, GreenGiant};
use crate::exobio_codex;
use crate::game_api::journal::{CodexLogged, Waypoint};
use crate::game_api::navroute::Hop;
use crate::kinds::{self, GGG_PREDICTED, KINDS};
use crate::neutron_route::{self, ChainHop, Corridor};
use crate::route::dist;
use crate::row::*;
use crate::timing::Phases;

pub type DbResult<T> = Result<T, String>;

const MODEL: &str = "cur.model";
const MIN_RARE: &str = "0.01";
pub const CARRIER_RANGE_LY: f64 = 500.0;
const CARRIER_PATH_HOPS: usize = 100;
pub const CARRIER_ARRIVED_LY: f64 = 1.0;
pub const EXOBIO_RANGE_LY: f64 = 250.0;
const EXOBIO_MIN_CODEXED: &str = "20";
const EXOBIO_MIN_BODIES: &str = "200";
const GENUS_MIN_CHANCE: &str = "0.05";
const GENUS_ROWS: &str = "4";
const VARIANT_NEW_SHARE: &str = "0.5";
const VARIANT_SURE_SHARE: &str = "0.9";
const VARIANT_RARE_SHARE: &str = "0.9";
const FIRST_FOOTFALL_BONUS: &str = "5";
pub const SYSTEM_BODY_ROWS: usize = 12;
const CARRIER_SAME_LY: &str = "0.5";
const MAX_POI_ROWS: &str = "3";
pub const SECTOR_CANDIDATES: usize = 10;
const MAX_OVER: u32 = 4;
const UNNAMED_SECTOR: &str = "unnamed sector";
const LIST_SEP: char = '\u{1f}';

macro_rules! sql_files {
    ($($name:literal),* $(,)?) => {
        &[$(($name, include_str!(concat!("../sql/", $name, ".sql")))),*]
    };
}

const SQL: &[(&str, &str)] = sql_files!(
    "boxel_id64",
    "confirmed_cte",
    "ggg_cte",
    "confirmed_targets",
    "confirmed_kind",
    "top_targets",
    "unfound_targets",
    "adjacent_sectors",
    "region_totals",
    "region_expected",
    "sector_expected",
    "region_sectors",
    "sector_best",
    "carrier_next",
    "sector_id",
    "system_pos",
    "carrier_destination",
    "carrier_destination_set",
    "setting_set",
    "service_nearest",
    "system_local",
    "exobio_nearby",
    "system_bodies",
    "system_pois",
    "outcome_visit",
    "outcome_scan",
    "outcome_complete",
    "outcomes",
    "map_regions",
    "map_density",
    "minimap_density",
    "minimap_regions",
    "map_confirmed",
    "green_giants",
    "map_carriers",
    "map_stations",
    "colony_distances",
    "terrain_hints",
    "species_values",
    "geology_entries",
    "stats_visited",
    "stats_confirmed",
    "sector_names",
    "sector_cells",
    "sector_find",
    "sector_systems",
    "region_of",
    "my_codex_cte",
    "codex_sites_cte",
    "codex_kinds",
    "codex_sites",
    "exobio_codex",
    "sector_summary",
    "poi_in_system",
    "neutron_targets",
    "poi_nearest",
    "tour_targets",
    "ggg_nearest",
    "promote_confirmed",
    "neutron_corridor",
    "chain_corridor",
    "settled_by",
    "predicted_boxel",
    "record_arrival",
    "record_seen",
    "record_alias",
    "mark_wrong",
    "route_hops",
    "connect",
    "migrate_tables",
    "migrate_columns",
    "rederive_known",
    "setting_set",
    "settings",
);

pub const WRITES: [&str; 10] = [
    "record_arrival",
    "record_seen",
    "record_poi_visit",
    "mark_wrong",
    "promote_confirmed",
    "record_alias",
    "outcome_visit",
    "outcome_scan",
    "outcome_complete",
    "carrier_destination_set",
];

const OUTCOME_DDL: &str = include_str!("../../schema/system_outcome.sql");
const CARRIER_DESTINATION_DDL: &str = include_str!("../../schema/carrier_destination.sql");

pub fn found_column(column: &str) -> String {
    format!("found_{}", column.trim_start_matches("p_"))
}

fn quoted(items: impl IntoIterator<Item = String>) -> String {
    items.into_iter().map(|s| format!("'{}'", s.replace('\'', "''"))).collect::<Vec<_>>().join(", ")
}

fn fragments() -> HashMap<&'static str, String> {
    let ranking: Vec<&str> = KINDS.iter().filter(|k| k.ranks).map(|k| k.column).collect();
    let rare: Vec<&str> = KINDS.iter().filter(|k| k.rare).map(|k| k.column).collect();
    let cols: Vec<&str> = KINDS.iter().map(|k| k.column).collect();
    let prefixed = |p: &str, list: &[&str]| list.iter().map(|c| format!("{p}{c}")).collect::<Vec<_>>().join(", ");
    let mut taken = HashSet::new();
    let arrival_kind = kinds::listed()
        .flat_map(|(key, _, classes)| classes.iter().map(move |c| (*c, key)))
        .filter(|(class, _)| taken.insert(*class))
        .map(|(class, key)| format!("({}, '{key}')", quoted([class.to_string()])))
        .collect::<Vec<_>>()
        .join(", ");
    let abbr_case =
        kinds::listed().map(|(key, abbr, _)| format!("WHEN kind = '{key}' THEN '{abbr}'")).collect::<Vec<_>>().join(" ");
    let rank_case = kinds::listed()
        .enumerate()
        .map(|(i, (key, _, _))| format!("WHEN kind = '{key}' THEN {i}"))
        .collect::<Vec<_>>()
        .join(" ");
    let mut f = HashMap::new();
    f.insert("MODEL", MODEL.to_string());
    f.insert("ARRIVAL_KIND", format!("(VALUES {arrival_kind}) AS ak(arrival, kind)"));
    f.insert("ARRIVAL_S", kinds::arrival_sql("s.star_class", "s.system"));
    f.insert("ARRIVAL_T", kinds::arrival_sql("t.star_class", "t.system"));
    f.insert("ABBR_CASE", abbr_case);
    f.insert("RANK_CASE", rank_case);
    f.insert("BY_LETTER", quoted(KINDS.iter().filter(|k| !k.by_mass.is_empty()).map(|k| k.key.to_string())));
    f.insert("RANK_BY", format!("greatest({})", prefixed("p.", &ranking)));
    f.insert("RANK_BY_BARE", format!("greatest({})", ranking.join(", ")));
    f.insert("RARE_MAX", prefixed("p.", &rare));
    f.insert("P_COLUMNS", cols.join(", "));
    f.insert("P_COLUMNS_P", prefixed("p.", &cols));
    f.insert("P_COLUMNS_N", prefixed("n.", &cols));
    f.insert("P_COLUMNS_A", prefixed("a.", &cols));
    f.insert("UNNAMED_SECTOR", UNNAMED_SECTOR.to_string());
    f.insert("P_NULLS", cols.iter().map(|c| format!("NULL::DOUBLE AS {c}")).collect::<Vec<_>>().join(", "));
    f.insert("P_SUMS", cols.iter().map(|c| format!("sum(p.{c}) AS {c}")).collect::<Vec<_>>().join(", "));
    f.insert(
        "P_PICK",
        format!(
            "CASE ? {} END",
            cols.iter().map(|c| format!("WHEN '{c}' THEN p.{c}")).collect::<Vec<_>>().join(" ")
        ),
    );
    f.insert(
        "P_ORDER",
        format!(
            "CASE ? {} END",
            cols.iter().map(|c| format!("WHEN '{c}' THEN sum(p.{c})")).collect::<Vec<_>>().join(" ")
        ),
    );
    let found: Vec<String> = cols.iter().map(|c| found_column(c)).collect();
    f.insert("FOUND_COLUMNS", found.join(", "));
    f.insert("FOUND_FALSE", vec!["false"; found.len()].join(", "));
    f.insert(
        "FOUND_UPDATE",
        KINDS
            .iter()
            .zip(&found)
            .map(|(k, f)| format!("{f} = o.{f} OR s.cls IN ({})", quoted(k.classes.iter().map(|c| c.to_string()))))
            .collect::<Vec<_>>()
            .join(",\n    "),
    );
    f.insert("P_SUMS_BARE", cols.iter().map(|c| format!("sum({c}) AS {c}")).collect::<Vec<_>>().join(", "));
    f.insert("CONF_COUNTS", KINDS.iter().enumerate().map(|(i, k)| format!("count(*) FILTER (WHERE c.kind = '{}') AS conf_{i}", k.key)).collect::<Vec<_>>().join(", "));
    f.insert("CONF_COLUMNS", (0..KINDS.len()).map(|i| format!("coalesce(f.conf_{i}, 0) AS conf_{i}")).collect::<Vec<_>>().join(", "));
    f.insert("CONF_ANY", (0..KINDS.len()).map(|i| format!("coalesce(any_value(f.conf_{i}), 0) AS conf_{i}")).collect::<Vec<_>>().join(", "));
    f.insert("P_MAX_BARE", cols.iter().map(|c| format!("max({c}) AS {c}")).collect::<Vec<_>>().join(", "));
    f.insert("PROCEDURAL", format!("'{}'", crate::names::PROCEDURAL));
    f.insert("SEEN_CLASS","coalesce(s.star_class, si.star_class, sa.star_class)".to_string());
    f.insert(
        "SEEN_JOIN",
        "LEFT JOIN system_visited v ON v.system = p.system \
         LEFT JOIN system_seen s ON s.system = p.system \
         LEFT JOIN system_seen si ON si.system_id = {{BOXEL_ID64}} \
         LEFT JOIN system_alias al ON al.system = p.system \
         LEFT JOIN system_seen sa ON sa.system = al.canonical"
            .to_string(),
    );
    f.insert(
        "UNGATED",
        "(p.gated_by IS NULL OR p.gated_by IN (SELECT system FROM system_seen) \
         OR p.gated_by IN (SELECT system FROM system_visited))"
            .to_string(),
    );
    f.insert(
        "OFFERABLE",
        format!(
            "v.system IS NULL AND {} IS NULL AND p.system NOT IN (SELECT system FROM system_wrong) AND {}",
            f["SEEN_CLASS"], f["UNGATED"]
        ),
    );
    f.insert("MIN_RARE", MIN_RARE.to_string());
    f.insert("CATALOG_SIGHTS", CATALOG_SIGHTS.to_string());
    f.insert("CARRIER_SAME_LY", CARRIER_SAME_LY.to_string());
    f.insert("EXOBIO_RANGE_LY", format!("{EXOBIO_RANGE_LY:.1}"));
    f.insert("EXOBIO_MIN_CODEXED", EXOBIO_MIN_CODEXED.to_string());
    f.insert("EXOBIO_MIN_BODIES", EXOBIO_MIN_BODIES.to_string());
    f.insert("GENUS_MIN_CHANCE", GENUS_MIN_CHANCE.to_string());
    f.insert("GENUS_ROWS", GENUS_ROWS.to_string());
    f.insert("VARIANT_NEW_SHARE", VARIANT_NEW_SHARE.to_string());
    f.insert("VARIANT_SURE_SHARE", VARIANT_SURE_SHARE.to_string());
    f.insert("VARIANT_RARE_SHARE", VARIANT_RARE_SHARE.to_string());
    f.insert("FIRST_FOOTFALL_BONUS", FIRST_FOOTFALL_BONUS.to_string());
    f.insert("SYSTEM_BODY_ROWS", SYSTEM_BODY_ROWS.to_string());
    f.insert("MAX_POI_ROWS", MAX_POI_ROWS.to_string());
    f.insert("SECTOR_CANDIDATES", SECTOR_CANDIDATES.to_string());
    f.insert("MINIMAP_CELLS", MINIMAP_CELLS.to_string());
    f.insert("MINIMAP_PAD_CELLS", MINIMAP_PAD_CELLS.to_string());
    f.insert("NEUTRON_ABBR", kinds::by_key("NEUTRON").abbr.to_string());
    f.insert("TOUR_POI", crate::prefs::TOUR_POI.to_string());
    for (name, value) in [
        ("ROW_CONFIRMED", ROW_CONFIRMED),
        ("ROW_POI", ROW_POI),
        ("ROW_GGG", ROW_GGG),
        ("ROW_SERVICE", ROW_SERVICE),
        ("ROW_PREDICTED", ROW_PREDICTED),
        ("ROW_SECTOR", ROW_SECTOR),
        ("ROW_SECTOR_UNNAMED", ROW_SECTOR_UNNAMED),
        ("ROW_NEUTRON", ROW_NEUTRON),
        ("ROW_UNFOUND", ROW_UNFOUND),
    ] {
        f.insert(name, value.to_string());
    }
    f
}

fn render(text: &str, f: &HashMap<&'static str, String>) -> String {
    let mut out = String::with_capacity(text.len() * 2);
    let mut rest = text;
    while let Some(at) = rest.find("{{") {
        out.push_str(&rest[..at]);
        let end = rest[at..].find("}}").expect("unclosed {{ in a .sql file") + at;
        let key = &rest[at + 2..end];
        out.push_str(f.get(key).unwrap_or_else(|| panic!("no SQL fragment named {key}")));
        rest = &rest[end + 2..];
    }
    out.push_str(rest);
    out
}

pub fn rendered_sql() -> HashMap<&'static str, Vec<String>> {
    let mut f = fragments();
    let boxel = render(SQL.iter().find(|(n, _)| *n == "boxel_id64").unwrap().1.trim(), &f);
    let seen_join = render(&f["SEEN_JOIN"], &HashMap::from([("BOXEL_ID64", boxel)]));
    f.insert("SEEN_JOIN", seen_join);
    let cte = SQL.iter().find(|(n, _)| *n == "confirmed_cte").unwrap().1;
    let cte = render(cte, &f);
    f.insert("CONFIRMED_CTE", cte);
    let ggg = render(SQL.iter().find(|(n, _)| *n == "ggg_cte").unwrap().1, &f);
    f.insert("GGG_CTE", ggg);
    let my_codex = SQL.iter().find(|(n, _)| *n == "my_codex_cte").unwrap().1.trim().to_string();
    f.insert("MY_CODEX_CTE", my_codex);
    let codex_sites = render(SQL.iter().find(|(n, _)| *n == "codex_sites_cte").unwrap().1.trim(), &f);
    f.insert("CODEX_SITES_CTE", codex_sites);
    SQL.iter()
        .map(|(name, text)| {
            let stmts = render(text, &f)
                .replace("\r\n", "\n")
                .split(";\n")
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(|s| s.trim_end_matches(';').to_string())
                .collect();
            (*name, stmts)
        })
        .collect()
}

fn cell(v: Value) -> Cell {
    match v {
        Value::Null => Cell::Null,
        Value::Boolean(b) => Cell::Bool(b),
        Value::TinyInt(i) => Cell::Int(i as i64),
        Value::SmallInt(i) => Cell::Int(i as i64),
        Value::Int(i) => Cell::Int(i as i64),
        Value::BigInt(i) => Cell::Int(i),
        Value::HugeInt(i) => Cell::Int(i as i64),
        Value::UTinyInt(i) => Cell::Int(i as i64),
        Value::USmallInt(i) => Cell::Int(i as i64),
        Value::UInt(i) => Cell::Int(i as i64),
        Value::UBigInt(i) => Cell::Int(i as i64),
        Value::Float(f) => Cell::Float(f as f64),
        Value::Double(f) => Cell::Float(f),
        Value::Text(s) => Cell::Text(s),
        Value::List(items) => Cell::List(items.into_iter().map(cell).collect()),
        other => Cell::Text(format!("{other:?}")),
    }
}

fn logged_json(logged: &[CodexLogged]) -> String {
    let entries: Vec<serde_json::Value> =
        logged.iter().filter(|l| l.region_id.is_some()).map(|l| serde_json::json!({"region_id": l.region_id, "codex": l.codex, "entry": l.entry})).collect();
    serde_json::Value::Array(entries).to_string()
}

fn opt_f(v: Option<f64>) -> Value {
    v.map_or(Value::Null, Value::Double)
}

fn opt_s(v: Option<&str>) -> Value {
    v.map_or(Value::Null, |s| Value::Text(s.to_string()))
}

fn s(v: &str) -> Value {
    Value::Text(v.to_string())
}

fn pos_params(pos: Option<[f64; 3]>) -> Vec<Value> {
    match pos {
        Some(p) => p.iter().map(|v| Value::Double(*v)).collect(),
        None => vec![Value::Null, Value::Null, Value::Null],
    }
}

fn joined(names: &[String]) -> Value {
    Value::Text(names.join(&LIST_SEP.to_string()))
}

#[derive(Clone, Debug)]
pub struct Settled {
    pub system: String,
    pub sector: Option<String>,
    pub is_catalog: bool,
    pub was_classed: Option<String>,
}

#[derive(Clone, Debug)]
pub struct RegionExpected {
    pub region: String,
    pub id: Option<i64>,
    pub systems: i64,
    pub known: i64,
    pub p: [f64; KINDS.len()],
    pub conf: [i64; KINDS.len()],
    pub sectors: i64,
}

#[derive(Clone, Debug)]
pub struct CarrierView {
    pub pos: Option<[f64; 3]>,
    pub within_ly: Option<f64>,
    pub hop: Option<CarrierHop>,
    pub path: Vec<CarrierStop>,
    pub target_within_ly: Option<f64>,
    pub burned_ly: Vec<f64>,
}

#[derive(Clone, Debug)]
pub struct CarrierStop {
    pub system: String,
    pub pos: [f64; 3],
    pub jump_ly: f64,
}

#[derive(Clone, Debug)]
pub struct CarrierHop {
    pub target_pos: [f64; 3],
    pub next: Option<(CarrierStop, f64)>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct GenusOdds {
    pub genus: String,
    pub chance: Option<f64>,
    pub cr: Option<f64>,
    pub new: bool,
    pub sure: bool,
    pub rare: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SystemBodyRow {
    pub body: String,
    pub kind: String,
    pub ls: Option<f64>,
    pub bio: i64,
    pub logged: i64,
    pub geo: i64,
    pub first_footfall: bool,
    pub chance: Option<f64>,
    pub cr: Option<f64>,
    pub genera: Vec<GenusOdds>,
    pub geo_new: Option<bool>,
    pub pois: i64,
    pub dss: Option<f64>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SystemMap {
    pub bodies: Vec<SystemBodyRow>,
    pub pois: Vec<(String, String, String)>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SystemLocal {
    pub exo: Option<ExoSystemRow>,
    pub green: usize,
    pub pois: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ExoSystemRow {
    pub system: String,
    pub ly: Option<f64>,
    pub cr: i64,
    pub candidates: i64,
    pub unmapped: i64,
    pub worked: i64,
    pub reported: Option<i64>,
}

#[derive(Clone, Debug)]
pub struct OutcomeRow {
    pub p: [Option<f64>; KINDS.len()],
    pub found: [bool; KINDS.len()],
    pub complete: bool,
}

pub const MAP_GRID: usize = 2048;
pub const DENSITY_GRID: usize = 1024;
pub const MINIMAP_PAD_CELLS: usize = 64;
pub const MINIMAP_CELLS: usize = 41 + 2 * MINIMAP_PAD_CELLS;
pub const MINIMAP_BLOCK_LY: f64 = 3840.0;

#[derive(Clone, Debug, Default)]
pub struct MiniDensity {
    pub systems: Vec<u32>,
    pub off: [f64; 2],
    pub cell_ly: f64,
    pub origin: [f64; 2],
    pub regions: RegionPatch,
}

#[derive(Clone, Debug, Default)]
pub struct RegionPatch {
    pub x0: i64,
    pub z0: i64,
    pub cols: i64,
    pub rows: i64,
    pub ids: Vec<u8>,
}

pub const REGION_CELL_LY: f64 = 4096.0 / 83.0;

impl RegionPatch {
    pub fn at(&self, gx: f64, gz: f64) -> u8 {
        let x = ((gx + 49985.0) / REGION_CELL_LY).floor() as i64 - self.x0;
        let z = ((gz + 24105.0) / REGION_CELL_LY).floor() as i64 - self.z0;
        if x < 0 || z < 0 || x >= self.cols || z >= self.rows {
            return 0;
        }
        self.ids[(z * self.cols + x) as usize]
    }
}

impl MiniDensity {
    pub fn at(&self, u: f64, v: f64) -> f64 {
        let n = MINIMAP_CELLS;
        let fx = ((u - self.off[0]) / self.cell_ly - 0.5).clamp(0.0, (n - 1) as f64);
        let fz = ((v - self.off[1]) / self.cell_ly - 0.5).clamp(0.0, (n - 1) as f64);
        let (x0, z0) = (fx.floor() as usize, fz.floor() as usize);
        let (x1, z1) = ((x0 + 1).min(n - 1), (z0 + 1).min(n - 1));
        let (tx, tz) = (fx - x0 as f64, fz - z0 as f64);
        let s = |x: usize, z: usize| self.systems[z * n + x] as f64;
        let south = s(x0, z0) + (s(x1, z0) - s(x0, z0)) * tx;
        let north = s(x0, z1) + (s(x1, z1) - s(x0, z1)) * tx;
        south + (north - south) * tz
    }
}

#[derive(Clone)]
pub struct MapGrid {
    pub regions: Vec<u8>,
    pub density: Vec<u32>,
}

impl std::fmt::Debug for MapGrid {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "MapGrid({}x{} regions, {}x{} density)", MAP_GRID, MAP_GRID, DENSITY_GRID, DENSITY_GRID)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SectorSystem {
    pub system: String,
    pub mass_code: Option<String>,
    pub p: Option<f64>,
}

#[derive(Clone, Debug)]
pub struct SectorView {
    pub sector: String,
    pub sector_id: i64,
    pub region_id: Option<i64>,
    pub cells: (f64, f64, f64, f64),
    pub systems: Vec<SectorSystem>,
    pub expected: f64,
    pub listed: i64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DayCounts {
    pub day: String,
    pub n: [i64; KINDS.len()],
}

#[derive(Clone, Debug, Default)]
pub struct Stats {
    pub visited: Vec<DayCounts>,
    pub confirmed: Vec<DayCounts>,
}

#[derive(Clone, Debug)]
pub struct RouteEnd {
    pub system: String,
    pub xyz: Option<[f64; 3]>,
}

#[derive(Clone, Debug)]
pub enum AliasOutcome {
    Recorded,
    Unchanged,
    HeldBy(String),
}

pub struct Database {
    state: PathBuf,
    sql: HashMap<&'static str, Vec<String>>,
    con: Option<Connection>,
    last_used: Instant,
    pub timing: Phases,
}

impl Database {
    pub fn new(state: &Path, timing: Phases) -> Database {
        Database {
            state: state.to_path_buf(),
            sql: rendered_sql(),
            con: None,
            last_used: Instant::now(),
            timing,
        }
    }

    fn stmt(&self, name: &str, i: usize) -> &str {
        &self.sql.get(name).unwrap_or_else(|| panic!("no SQL named {name}"))[i]
    }

    fn connection(&mut self) -> DbResult<&Connection> {
        if self.con.is_none() {
            let _p = self.timing.phase("db_connect");
            self.con = Some(open(&self.state, &self.sql)?);
        }
        self.last_used = Instant::now();
        Ok(self.con.as_ref().unwrap())
    }

    pub fn release_if_idle(&mut self, seconds: f64) -> bool {
        if self.con.is_none() || self.last_used.elapsed().as_secs_f64() < seconds {
            return false;
        }
        self.close();
        true
    }

    pub fn close(&mut self) {
        self.con = None;
    }

    fn rows(&mut self, name: &str, i: usize, params: Vec<Value>) -> DbResult<Vec<Row>> {
        let sql = self.stmt(name, i).to_string();
        let (names, cells) = query(self.connection()?, &sql, params)?;
        cells.into_iter().map(|c| Row::from_cells(&names, c)).collect()
    }

    fn table(&mut self, name: &str, i: usize, params: Vec<Value>) -> DbResult<Vec<Vec<Cell>>> {
        let sql = self.stmt(name, i).to_string();
        Ok(query(self.connection()?, &sql, params)?.1)
    }

    fn one(&mut self, name: &str, i: usize, params: Vec<Value>) -> DbResult<Option<Vec<Cell>>> {
        Ok(self.table(name, i, params)?.into_iter().next())
    }

    fn count(&mut self, name: &str, i: usize, params: Vec<Value>) -> DbResult<i64> {
        Ok(self.one(name, i, params)?.and_then(|r| r[0].int()).unwrap_or(0))
    }

    fn exec(&mut self, name: &str, i: usize, params: Vec<Value>) -> DbResult<usize> {
        let sql = self.stmt(name, i).to_string();
        let con = self.connection()?;
        let mut stmt = con.prepare(&sql).map_err(|e| e.to_string())?;
        stmt.execute(params_from_iter(params)).map_err(|e| e.to_string())
    }

    pub fn confirmed_targets(&mut self, pos: Option<[f64; 3]>) -> DbResult<Vec<Row>> {
        self.rows("confirmed_targets", 0, pos_params(pos))
    }

    pub fn confirmed_kind(&mut self, pos: Option<[f64; 3]>, kind: &str, region: Option<i64>, sector: Option<&str>, limit: i64) -> DbResult<Vec<Row>> {
        let mut p = pos_params(pos);
        p.push(s(kind));
        let sector = sector.map_or(Value::Null, s);
        p.extend([sector.clone(), sector]);
        let region = region.map_or(Value::Null, Value::BigInt);
        p.extend([region.clone(), region]);
        p.push(Value::BigInt(limit));
        self.rows("confirmed_kind", 0, p)
    }

    pub fn top_targets(&mut self, sector: &str, limit: i64, pos: Option<[f64; 3]>) -> DbResult<Vec<Row>> {
        let mut p = vec![s(sector), s(sector)];
        p.extend(pos_params(pos));
        p.extend(pos_params(pos));
        p.push(Value::BigInt(limit));
        self.rows("top_targets", 0, p)
    }

    pub fn unfound_targets(&mut self, sector: &str, limit: i64, pos: Option<[f64; 3]>) -> DbResult<Vec<Row>> {
        if sector.is_empty() {
            return Ok(Vec::new());
        }
        let mut p = pos_params(pos);
        p.push(s(sector));
        p.push(Value::BigInt(limit));
        self.rows("unfound_targets", 0, p)
    }

    pub fn mark_wrong(&mut self, system: &str, source: &str, sector: Option<&str>) -> DbResult<bool> {
        let stamp = crate::log::utc_stamp().replace(' ', "T");
        if self.count("mark_wrong", 0, vec![s(system)])? > 0 {
            return Ok(false);
        }
        self.exec(
            "mark_wrong",
            1,
            vec![s(system), s(source), opt_s(sector), s(system), Value::Text(stamp), Value::Null],
        )?;
        Ok(true)
    }

    fn totals(&mut self, label: &str, name: &str, key: Value, grp: i64) -> DbResult<Vec<Row>> {
        let got = self.one(name, 0, vec![key])?.unwrap_or_default();
        let n = got.first().and_then(Cell::int).unwrap_or(0);
        let mut sums = [None; KINDS.len()];
        for (i, slot) in sums.iter_mut().enumerate() {
            *slot = got.get(1 + i).and_then(Cell::float);
        }
        Ok(vec![Row {
            n: Some(n),
            system: Some(label.to_string()),
            type_label: Some(format!("\u{3a3} {}", crate::table::thousands_i(n))),
            row_grp: Some(grp),
            p: sums,
            ..Row::default()
        }])
    }

    pub fn region_totals(&mut self, sector: &str, pos: Option<[f64; 3]>) -> DbResult<Option<Vec<Row>>> {
        let (x, z) = (opt_f(pos.map(|p| p[0])), opt_f(pos.map(|p| p[2])));
        let Some(found) = self.one("region_of", 0, vec![s(sector), z, x])? else {
            return Ok(None);
        };
        let (Some(region_id), Some(region)) = (found[0].int(), found[1].text()) else {
            return Ok(None);
        };
        let rows = self.totals(&region, "region_totals", Value::BigInt(region_id), ROW_REGION)?;
        Ok(Some(rows))
    }

    fn expected_rows(table: Vec<Vec<Cell>>) -> Vec<RegionExpected> {
        table
            .into_iter()
            .map(|r| {
                let mut p = [0.0; KINDS.len()];
                for (i, slot) in p.iter_mut().enumerate() {
                    *slot = r[3 + i].float().unwrap_or(0.0);
                }
                let mut conf = [0; KINDS.len()];
                for (i, slot) in conf.iter_mut().enumerate() {
                    *slot = r.get(4 + KINDS.len() + i).and_then(Cell::int).unwrap_or(0);
                }
                RegionExpected {
                    region: r[0].text().unwrap_or_default(),
                    id: r.get(3 + KINDS.len()).and_then(Cell::int),
                    systems: r[1].int().unwrap_or(0),
                    known: r[2].int().unwrap_or(0),
                    p,
                    conf,
                    sectors: r.get(4 + 2 * KINDS.len()).and_then(Cell::int).unwrap_or(0),
                }
            })
            .collect()
    }

    pub fn region_expected(&mut self) -> DbResult<Vec<RegionExpected>> {
        let _p = self.timing.phase("region_expected");
        Ok(Self::expected_rows(self.table("region_expected", 0, Vec::new())?))
    }

    pub fn sector_expected(
        &mut self,
        region_id: i64,
        column: &str,
        limit: i64,
    ) -> DbResult<Vec<RegionExpected>> {
        let _p = self.timing.phase("sector_expected");
        let params = vec![Value::BigInt(region_id), s(column), Value::BigInt(limit)];
        Ok(Self::expected_rows(self.table("sector_expected", 0, params)?))
    }

    pub fn region_sectors(&mut self, region_id: i64) -> DbResult<(Vec<RegionExpected>, [f64; KINDS.len()])> {
        let _p = self.timing.phase("region_sectors");
        let rows = Self::expected_rows(self.table("region_sectors", 0, vec![Value::BigInt(region_id)])?);
        let galaxy = Self::expected_rows(self.table("region_sectors", 1, Vec::new())?);
        Ok((rows, galaxy.first().map_or([0.0; KINDS.len()], |g| g.p)))
    }

    pub fn sector_best(&mut self, sector: &str, column: &str) -> DbResult<Option<(String, Option<f64>)>> {
        let params = vec![s(column), s(sector)];
        Ok(self.one("sector_best", 0, params)?.and_then(|r| r[0].text().map(|system| (system, r[1].float()))))
    }

    pub fn system_pos(&mut self, system: &str, system_id: Option<i64>) -> DbResult<Option<[f64; 3]>> {
        let id = system_id.map_or(Value::Null, Value::BigInt);
        let params = vec![s(system), id.clone(), id, s(system), s(system)];
        Ok(self.one("system_pos", 0, params)?.and_then(|r| Some([r[0].float()?, r[1].float()?, r[2].float()?])))
    }

    pub fn carrier_view(
        &mut self,
        system: &str,
        system_id: Option<i64>,
        pos: Option<[f64; 3]>,
        target: Option<&str>,
        target_pos: Option<[f64; 3]>,
        burned: &[(Waypoint, Waypoint)],
    ) -> DbResult<CarrierView> {
        let mut burned_ly = Vec::new();
        for (from, to) in burned {
            if let (Some(a), Some(b)) = (self.waypoint_pos(from)?, self.waypoint_pos(to)?) {
                burned_ly.push(dist(&a, &b));
            }
        }
        let known = match pos {
            Some(p) => Some(p),
            None => self.system_pos(system, system_id)?,
        };
        let (pos, within_ly) = match (known, system_id) {
            (Some(p), _) => (Some(p), None),
            (None, Some(id64)) => {
                let (centre, within) = crate::names::boxel_centre(id64);
                (Some(centre), Some(within))
            }
            (None, None) => (None, None),
        };
        let reach = CARRIER_RANGE_LY - within_ly.unwrap_or(0.0);
        let mut target_within_ly = None;
        let hop = match (pos, target) {
            (Some(p), Some(t)) => match self.carrier_next(t, target_pos, p, reach)? {
                Some(h) => Some(h),
                None => match self.name_centre(t)? {
                    Some((centre, within)) => {
                        target_within_ly = Some(within);
                        self.carrier_next(t, Some(centre), p, reach)?
                    }
                    None => None,
                },
            },
            _ => None,
        };
        let path = match (pos, target, &hop) {
            (Some(_), Some(t), Some(h)) => self.carrier_path(t, h)?,
            _ => Vec::new(),
        };
        Ok(CarrierView { pos, within_ly, hop, path, target_within_ly, burned_ly })
    }

    fn waypoint_pos(&mut self, w: &Waypoint) -> DbResult<Option<[f64; 3]>> {
        if w.pos.is_some() {
            return Ok(w.pos);
        }
        Ok(self.system_pos(&w.system, w.address)?.or_else(|| w.address.map(|id64| crate::names::boxel_centre(id64).0)))
    }

    fn name_centre(&mut self, system: &str) -> DbResult<Option<([f64; 3], f64)>> {
        let Some(sector) = crate::names::sector_of(system) else { return Ok(None) };
        let id = self.one("sector_id", 0, vec![s(&sector)])?.and_then(|r| r[0].int());
        Ok(id.and_then(|id| crate::names::name_centre(system, id)))
    }

    fn carrier_path(&mut self, target: &str, first: &CarrierHop) -> DbResult<Vec<CarrierStop>> {
        let mut path = Vec::new();
        let mut hop = first.clone();
        while let Some((stop, left)) = hop.next.take() {
            let at = stop.pos;
            path.push(stop);
            if left < CARRIER_ARRIVED_LY || path.len() >= CARRIER_PATH_HOPS {
                break;
            }
            match self.carrier_next(target, Some(first.target_pos), at, CARRIER_RANGE_LY)? {
                Some(h) => hop = h,
                None => break,
            }
        }
        Ok(path)
    }

    pub fn carrier_destination(&mut self) -> DbResult<Option<String>> {
        Ok(self.one("carrier_destination", 0, Vec::new())?.and_then(|r| r[0].text()))
    }

    pub fn set_carrier_destination(&mut self, callsign: &str, destination: &str) -> DbResult<usize> {
        self.exec("carrier_destination_set", 0, vec![s(callsign), s(destination)])
    }

    pub fn set_settings(&mut self, pairs: &[(String, String)]) -> DbResult<usize> {
        let mut n = 0;
        for (name, value) in pairs {
            n += self.exec("setting_set", 0, vec![s(name), s(value)])?;
        }
        Ok(n)
    }

    pub fn carrier_next(
        &mut self,
        target: &str,
        target_pos: Option<[f64; 3]>,
        carrier: [f64; 3],
        range_ly: f64,
    ) -> DbResult<Option<CarrierHop>> {
        let at = |i: usize| target_pos.map_or(Value::Null, |p| Value::Double(p[i]));
        let params = vec![
            at(0),
            at(1),
            at(2),
            s(target),
            s(target),
            s(target),
            Value::Double(carrier[0]),
            Value::Double(carrier[1]),
            Value::Double(carrier[2]),
            s(target),
            Value::Double(range_ly),
        ];
        let Some(r) = self.one("carrier_next", 0, params)? else { return Ok(None) };
        let (Some(x), Some(y), Some(z)) = (r[0].float(), r[1].float(), r[2].float()) else { return Ok(None) };
        let next = match (r[3].text(), r[4].float(), r[5].float(), r[6].float(), r[7].float(), r[8].float()) {
            (Some(system), Some(jump_ly), Some(left), Some(nx), Some(ny), Some(nz)) => {
                Some((CarrierStop { system, pos: [nx, ny, nz], jump_ly }, left))
            }
            _ => None,
        };
        Ok(Some(CarrierHop { target_pos: [x, y, z], next }))
    }

    #[allow(clippy::too_many_arguments)]
    pub fn system_map(
        &mut self,
        bodies: &str,
        star: Option<&str>,
        id64: Option<i64>,
        system: Option<&str>,
        sector: Option<&str>,
        pos: Option<[f64; 3]>,
        codex: &[CodexLogged],
        dss_min: i64,
    ) -> DbResult<SystemMap> {
        let region = match (sector, pos) {
            (None, None) => None,
            _ => {
                let (x, z) = (opt_f(pos.map(|p| p[0])), opt_f(pos.map(|p| p[2])));
                self.one("region_of", 0, vec![opt_s(sector), z, x])?.and_then(|r| r[0].int())
            }
        };
        let logged: Vec<&str> = codex.iter().filter(|c| region.is_some() && c.region_id == region).map(|c| c.codex.as_str()).collect();
        let logged = serde_json::to_string(&logged).map_err(|e| e.to_string())?;
        let bodies = self
            .table("system_bodies", 0, vec![s(bodies), s(&logged), opt_s(star), region.map_or(Value::Null, Value::BigInt), id64.map_or(Value::Null, Value::BigInt), Value::BigInt(dss_min)])?
            .into_iter()
            .map(|r| SystemBodyRow {
                body: r[0].text().unwrap_or_default(),
                kind: r[1].text().unwrap_or_default(),
                ls: r[2].float(),
                bio: r[3].int().unwrap_or(0),
                logged: r[4].int().unwrap_or(0),
                geo: r[5].int().unwrap_or(0),
                first_footfall: matches!(r[6], Cell::Bool(true)),
                chance: r[7].float(),
                cr: r[8].float(),
                genera: r[9]
                    .text()
                    .map_or_else(Vec::new, |t| t.split(';').filter_map(genus_odds).map(|g| GenusOdds { new: g.new && region.is_some(), sure: g.sure && region.is_some(), rare: g.rare && region.is_some(), ..g }).collect()),
                geo_new: match r[10] {
                    Cell::Bool(b) if region.is_some() => Some(b),
                    _ => None,
                },
                pois: r[11].int().unwrap_or(0),
                dss: r[12].float(),
            })
            .collect();
        let pois = match (id64, system) {
            (None, None) => Vec::new(),
            _ => self
                .table("system_pois", 0, vec![id64.map_or(Value::Null, Value::BigInt), opt_s(system)])?
                .into_iter()
                .map(|r| (r[0].text().unwrap_or_default(), r[1].text().unwrap_or_default(), r[2].text().unwrap_or_default()))
                .collect(),
        };
        Ok(SystemMap { bodies, pois })
    }

    fn exo_system(r: &[Cell], ly: Option<f64>, at: usize) -> ExoSystemRow {
        ExoSystemRow {
            system: r[0].text().unwrap_or_default(),
            ly,
            cr: r[at].int().unwrap_or(0),
            candidates: r[at + 1].int().unwrap_or(0),
            unmapped: r[at + 2].int().unwrap_or(0),
            worked: r[at + 3].int().unwrap_or(0),
            reported: r.last().and_then(Cell::int),
        }
    }

    pub fn system_local(&mut self, system: &str, id64: Option<i64>) -> DbResult<SystemLocal> {
        let id = id64.map_or(Value::Null, Value::BigInt);
        let exo = self.one("system_local", 0, vec![id.clone(), id.clone(), s(system)])?.map(|r| Self::exo_system(&r, None, 1));
        let counts = self.one("system_local", 1, vec![id.clone(), id.clone(), s(system), id.clone(), id, s(system)])?;
        let count = |i: usize| counts.as_ref().and_then(|r| r[i].int()).unwrap_or(0).max(0) as usize;
        Ok(SystemLocal { exo, green: count(0), pois: count(1) })
    }

    pub fn exobio_nearby(&mut self, pos: [f64; 3], limit: i64) -> DbResult<Vec<ExoSystemRow>> {
        let mut p: Vec<Value> = Vec::new();
        p.extend(pos_params(Some(pos)));
        for v in pos {
            p.push(Value::Double(v));
            p.push(Value::Double(v));
        }
        p.extend(pos_params(Some(pos)));
        p.push(Value::BigInt(limit));
        Ok(self.table("exobio_nearby", 0, p)?.into_iter().map(|r| Self::exo_system(&r, r[1].float(), 2)).collect())
    }

    pub fn outcome_visit(&mut self, system: &str, ts: Option<&str>) -> DbResult<usize> {
        self.exec("outcome_visit", 0, vec![opt_s(ts), s(system)])
    }

    pub fn outcome_scan(&mut self, system: &str, body: &str, star_type: &str) -> DbResult<usize> {
        self.exec("outcome_scan", 0, vec![s(system), s(body), s(star_type)])
    }

    pub fn outcome_complete(&mut self, system: &str) -> DbResult<usize> {
        self.exec("outcome_complete", 0, vec![s(system)])
    }

    pub fn outcomes(&mut self) -> DbResult<Vec<OutcomeRow>> {
        let n = KINDS.len();
        Ok(self
            .table("outcomes", 0, Vec::new())?
            .into_iter()
            .map(|r| {
                let mut p = [None; KINDS.len()];
                let mut found = [false; KINDS.len()];
                for i in 0..n {
                    p[i] = r[i].float();
                    found[i] = r[n + i].bool();
                }
                OutcomeRow { p, found, complete: r[2 * n].bool() }
            })
            .collect())
    }

    pub fn sector_names(&mut self) -> DbResult<Vec<String>> {
        Ok(self.table("sector_names", 0, Vec::new())?.into_iter().filter_map(|r| r[0].text()).collect())
    }

    pub fn sector_cells(&mut self) -> DbResult<Vec<(i64, String)>> {
        Ok(self.table("sector_cells", 0, Vec::new())?.into_iter().filter_map(|r| r[0].int().zip(r[1].text())).collect())
    }

    pub fn sector_view(&mut self, sector: &str, column: &str, limit: i64) -> DbResult<Option<SectorView>> {
        let _p = self.timing.phase("sector_view");
        let Some(found) = self.one("sector_find", 0, vec![s(sector)])? else { return Ok(None) };
        let (Some(x0), Some(z0), Some(x1), Some(z1)) = (found[2].float(), found[3].float(), found[4].float(), found[5].float()) else {
            return Ok(None);
        };
        let params = vec![s(column), s(column), s(sector), s(column), Value::BigInt(limit)];
        let rows = self.table("sector_systems", 0, params)?;
        let expected = rows.first().and_then(|r| r[3].float()).unwrap_or(0.0);
        let listed = rows.first().and_then(|r| r[4].int()).unwrap_or(0);
        let systems = rows
            .into_iter()
            .filter_map(|r| {
                Some(SectorSystem { system: r[0].text()?, mass_code: r[1].text(), p: r[2].float() })
            })
            .collect();
        Ok(Some(SectorView {
            sector: sector.to_string(),
            sector_id: found[0].int().unwrap_or(0),
            region_id: found[6].int(),
            cells: (x0, z0, x1, z1),
            systems,
            expected,
            listed,
        }))
    }

    pub fn map_grid(&mut self) -> DbResult<MapGrid> {
        let _p = self.timing.phase("map_grid");
        let mut regions = vec![0u8; MAP_GRID * MAP_GRID];
        for r in self.table("map_regions", 0, Vec::new())? {
            let (Some(z), Some(x), Some(len), Some(id)) = (r[0].int(), r[1].int(), r[2].int(), r[3].int()) else {
                continue;
            };
            let start = z as usize * MAP_GRID + x as usize;
            let end = (start + len as usize).min((z as usize + 1) * MAP_GRID);
            regions[start..end].fill(id as u8);
        }
        let mut density = vec![0u32; DENSITY_GRID * DENSITY_GRID];
        for r in self.table("map_density", 0, Vec::new())? {
            let (Some(x), Some(z), Some(n)) = (r[0].int(), r[1].int(), r[2].int()) else { continue };
            if (0..DENSITY_GRID as i64).contains(&x) && (0..DENSITY_GRID as i64).contains(&z) {
                density[z as usize * DENSITY_GRID + x as usize] = n.min(u32::MAX as i64) as u32;
            }
        }
        Ok(MapGrid { regions, density })
    }

    pub fn codex_kinds(&mut self, catalogue: Catalogue, pos: Option<[f64; 3]>, logged: &[CodexLogged]) -> DbResult<Vec<codex_map::Region>> {
        let mut params = vec![s(catalogue.category())];
        params.extend(pos_params(pos));
        params.push(s(&logged_json(logged)));
        let mut regions: Vec<codex_map::Region> = Vec::new();
        for r in self.table("codex_kinds", 0, params)? {
            let Some(id) = r[0].int().and_then(|id| u8::try_from(id).ok()) else { continue };
            if regions.last().is_none_or(|region| region.id != id) {
                regions.push(codex_map::Region { id, name: r[1].text().unwrap_or_default(), kinds: Vec::new() });
            }
            let (Some(region), Some(codex)) = (regions.last_mut(), r[2].text()) else { continue };
            region.kinds.push(codex_map::Kind {
                codex,
                entry: r[3].text().unwrap_or_default(),
                systems: r[4].int().unwrap_or(0),
                nearest: r[5].text().unwrap_or_default(),
                ly: r[6].float(),
                logged: matches!(r[7], Cell::Bool(true)),
                logged_anywhere: matches!(r[8], Cell::Bool(true)),
            });
        }
        Ok(regions)
    }

    pub fn codex_sites(&mut self, catalogue: Catalogue, region: u8, logged: &[CodexLogged]) -> DbResult<Vec<codex_map::Site>> {
        let params = vec![s(catalogue.category()), s(&logged_json(logged)), Value::BigInt(i64::from(region))];
        Ok(self
            .table("codex_sites", 0, params)?
            .into_iter()
            .filter_map(|r| {
                Some(codex_map::Site {
                    codex: r[0].text()?,
                    label: r[1].text()?,
                    system: r[2].text()?,
                    pos: [r[3].float()?, r[4].float()?, r[5].float()?],
                })
            })
            .collect())
    }

    pub fn green_giants(&mut self) -> DbResult<Vec<GreenGiant>> {
        Ok(self
            .table("green_giants", 0, Vec::new())?
            .into_iter()
            .filter_map(|r| {
                Some(GreenGiant {
                    system: r[0].text()?,
                    predicted: r[1].text()? == GGG_PREDICTED,
                    detail: r[2].text().unwrap_or_default(),
                    pos: [r[3].float()?, r[4].float()?, r[5].float()?],
                })
            })
            .collect())
    }

    pub fn exobio_codex(&mut self, logged: &[CodexLogged]) -> DbResult<Vec<exobio_codex::Region>> {
        let mut regions: Vec<exobio_codex::Region> = Vec::new();
        for r in self.table("exobio_codex", 0, vec![s(&logged_json(logged))])? {
            let id = r[0].int().unwrap_or(0);
            if regions.last().is_none_or(|region| region.id != id) {
                regions.push(exobio_codex::Region { id, name: r[1].text().unwrap_or_default(), variants: Vec::new() });
            }
            let Some(region) = regions.last_mut() else { continue };
            region.variants.push(exobio_codex::Variant {
                entry: r[2].text().unwrap_or_default(),
                species: r[3].text().unwrap_or_default(),
                decides: exobio_codex::decides(&r[4].text().unwrap_or_default()),
                material: r[5].text(),
                stars: r[6].text().map_or_else(Vec::new, |t| t.split(',').map(String::from).collect()),
                planets: r[7].text(),
                temps: r[8].int().zip(r[9].int()),
                bodies: r[10].int().unwrap_or(0),
                expected: r[11].float(),
                logged: matches!(r[12], Cell::Bool(true)),
                species_logged: matches!(r[13], Cell::Bool(true)),
            });
        }
        Ok(regions)
    }

    pub fn stats(&mut self) -> DbResult<Stats> {
        Ok(Stats { visited: self.day_counts("stats_visited")?, confirmed: self.day_counts("stats_confirmed")? })
    }

    fn day_counts(&mut self, name: &str) -> DbResult<Vec<DayCounts>> {
        let mut days: Vec<DayCounts> = Vec::new();
        for r in self.table(name, 0, Vec::new())? {
            let (Some(day), Some(kind), Some(n)) = (r[0].text(), r[1].text(), r[2].int()) else { continue };
            let Some(k) = KINDS.iter().position(|k| k.key == kind) else { continue };
            if days.last().is_none_or(|d| d.day != day) {
                days.push(DayCounts { day, n: [0; KINDS.len()] });
            }
            days.last_mut().expect("a day was just pushed").n[k] += n;
        }
        Ok(days)
    }

    pub fn map_confirmed(&mut self) -> DbResult<(Vec<String>, Vec<[f64; 3]>)> {
        self.named_points("map_confirmed", Vec::new())
    }

    pub fn geology_entries(&mut self) -> DbResult<Vec<(String, String)>> {
        Ok(self.table("geology_entries", 0, Vec::new())?.into_iter().filter_map(|r| Some((r[0].text()?, r[1].text()?))).collect())
    }

    pub fn colony_distances(&mut self) -> DbResult<HashMap<String, f64>> {
        Ok(self.table("colony_distances", 0, Vec::new())?.into_iter().filter_map(|r| Some((r[0].text()?, r[1].float().or_else(|| r[1].int().map(|v| v as f64))?))).collect())
    }

    pub fn terrain_hints(&mut self) -> DbResult<HashMap<String, String>> {
        Ok(self.table("terrain_hints", 0, Vec::new())?.into_iter().filter_map(|r| Some((r[0].text()?, r[1].text()?))).collect())
    }

    pub fn species_values(&mut self) -> DbResult<HashMap<String, i64>> {
        Ok(self.table("species_values", 0, Vec::new())?.into_iter().filter_map(|r| Some((r[0].text()?, r[1].int()?))).collect())
    }

    pub fn map_carriers(&mut self) -> DbResult<(Vec<String>, Vec<[f64; 3]>)> {
        self.named_points("map_carriers", Vec::new())
    }

    pub fn map_stations(&mut self) -> DbResult<(Vec<String>, Vec<[f64; 3]>)> {
        self.named_points("map_stations", Vec::new())
    }

    pub fn minimap_density(&mut self, pos: Option<[f64; 3]>) -> DbResult<Option<MiniDensity>> {
        if pos.is_none() {
            return Ok(None);
        }
        let n = MINIMAP_CELLS as i64;
        let mut out: Option<MiniDensity> = None;
        for r in self.table("minimap_density", 0, pos_params(pos))? {
            let (Some(xo), Some(zo), Some(ly), Some(bx), Some(bz)) =
                (r[3].float(), r[4].float(), r[5].float(), r[6].float(), r[7].float())
            else {
                continue;
            };
            let d = out.get_or_insert_with(|| MiniDensity {
                systems: vec![0; MINIMAP_CELLS * MINIMAP_CELLS],
                off: [xo, zo],
                cell_ly: ly,
                origin: [bx, bz],
                regions: RegionPatch::default(),
            });
            let (Some(x), Some(z), Some(k)) = (r[0].int(), r[1].int(), r[2].int()) else { continue };
            if (0..n).contains(&x) && (0..n).contains(&z) {
                d.systems[(z * n + x) as usize] = k.min(u32::MAX as i64) as u32;
            }
        }
        if let Some(d) = out.as_mut() {
            d.regions = self.region_patch(pos)?;
        }
        Ok(out)
    }

    fn region_patch(&mut self, pos: Option<[f64; 3]>) -> DbResult<RegionPatch> {
        let mut patch = RegionPatch::default();
        for r in self.table("minimap_regions", 0, pos_params(pos))? {
            let (Some(z), Some(x), Some(len), Some(id), Some(x0), Some(z0), Some(cols), Some(rows)) =
                (r[0].int(), r[1].int(), r[2].int(), r[3].int(), r[4].int(), r[5].int(), r[6].int(), r[7].int())
            else {
                continue;
            };
            if patch.ids.is_empty() {
                patch = RegionPatch { x0, z0, cols, rows, ids: vec![0; (cols * rows) as usize] };
            }
            let row = z - z0;
            let (from, to) = ((x - x0).max(0), (x + len - x0).min(cols));
            if (0..rows).contains(&row) && from < to {
                let at = (row * cols) as usize;
                patch.ids[at + from as usize..at + to as usize].fill(id as u8);
            }
        }
        Ok(patch)
    }

    pub fn adjacent_sectors(&mut self, pos: Option<[f64; 3]>) -> DbResult<Vec<Row>> {
        if pos.is_none() {
            return Ok(Vec::new());
        }
        self.rows("adjacent_sectors", 0, pos_params(pos))
    }

    pub fn sector_summary(&mut self, sector: &str) -> DbResult<[i64; 3]> {
        let r = self.one("sector_summary", 0, vec![s(sector)])?.unwrap_or_default();
        let at = |i: usize| r.get(i).and_then(Cell::int).unwrap_or(0);
        Ok([at(0), at(1), at(2)])
    }

    pub fn poi_in_system(&mut self, system: &str) -> DbResult<Option<(i64, String, String)>> {
        Ok(self.one("poi_in_system", 0, vec![s(system)])?.and_then(|r| {
            Some((r[0].int()?, r[1].text().unwrap_or_default(), r[2].text().unwrap_or_default()))
        }))
    }

    pub fn record_arrival(&mut self, system: &str, ts: Option<&str>) -> DbResult<Option<String>> {
        let new = self.count("record_arrival", 0, vec![s(system)])? == 0;
        if new {
            self.exec("record_arrival", 1, vec![s(system), s(system), opt_s(ts), opt_s(ts)])?;
        } else if ts.is_some() {
            self.exec("record_arrival", 2, vec![opt_s(ts), s(system)])?;
        }
        let mut poi = None;
        if self.count("record_arrival", 3, vec![s(system)])? == 0
            && let Some((poi_id, name, class)) = self.poi_in_system(system)? {
                self.exec(
                    "record_arrival",
                    4,
                    vec![s(system), s(system), Value::BigInt(poi_id), s(&name), s(&class), opt_s(ts)],
                )?;
                poi = Some(name);
            }
        Ok(poi)
    }

    pub fn record_seen(&mut self, rows: &[Hop], ts: Option<&str>) -> DbResult<Vec<String>> {
        let rows: Vec<&Hop> = rows.iter().filter(|r| !r.system.is_empty()).collect();
        if rows.is_empty() {
            return Ok(Vec::new());
        }
        self.exec("record_seen", 0, vec![])?;
        for r in &rows {
            self.exec(
                "record_seen",
                1,
                vec![
                    s(&r.system),
                    opt_s(r.star_class.as_deref()),
                    opt_f(r.x),
                    opt_f(r.y),
                    opt_f(r.z),
                    r.id64.map_or(Value::Null, Value::BigInt),
                ],
            )?;
        }
        self.exec("record_seen", 2, vec![])?;
        self.exec("record_seen", 3, vec![])?;
        let new: Vec<String> =
            self.table("record_seen", 4, vec![])?.into_iter().filter_map(|r| r[0].text()).collect();
        if !new.is_empty() {
            self.exec("record_seen", 5, vec![opt_s(ts)])?;
            let _p = self.timing.phase("resolve_known");
            self.exec("record_seen", 6, vec![])?;
            if self.count("record_seen", 7, vec![])? > 0 {
                self.exec("record_seen", 8, vec![])?;
            }
        }
        Ok(new)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn record_alias(
        &mut self,
        system: &str,
        canonical: &str,
        id64: Option<i64>,
        xyz: [Option<f64>; 3],
        star_class: Option<&str>,
        ts: &str,
    ) -> DbResult<AliasOutcome> {
        if system.is_empty() || canonical.is_empty() || system == canonical {
            return Ok(AliasOutcome::Unchanged);
        }
        self.exec("record_alias", 0, vec![])?;
        if let Some(held) = self.one("record_alias", 1, vec![s(canonical), s(system)])?.and_then(|r| r[0].text()) {
            return Ok(AliasOutcome::HeldBy(held));
        }
        self.exec("record_alias", 2, vec![s(system)])?;
        self.exec(
            "record_alias",
            3,
            vec![
                s(system),
                s(canonical),
                id64.map_or(Value::Null, Value::BigInt),
                opt_f(xyz[0]),
                opt_f(xyz[1]),
                opt_f(xyz[2]),
                opt_s(star_class),
                s(ts),
            ],
        )?;
        Ok(AliasOutcome::Recorded)
    }

    pub fn settled_by(&mut self, names: &[String]) -> DbResult<Vec<Settled>> {
        if names.is_empty() {
            return Ok(Vec::new());
        }
        Ok(self
            .table("settled_by", 0, vec![joined(names)])?
            .into_iter()
            .map(|r| Settled {
                system: r[0].text().unwrap_or_default(),
                sector: r[1].text(),
                is_catalog: r[2].bool(),
                was_classed: r[4].text(),
            })
            .collect())
    }

    pub fn predicted_boxel(&mut self, names: &[String]) -> DbResult<HashSet<String>> {
        if names.is_empty() {
            return Ok(HashSet::new());
        }
        Ok(self.table("predicted_boxel", 0, vec![joined(names)])?.into_iter().filter_map(|r| r[0].text()).collect())
    }

    pub fn solve_route(
        &mut self,
        origin: [f64; 3],
        dest: [f64; 3],
        jump_ly: f64,
        names: (&str, &str),
    ) -> DbResult<Option<Vec<ChainHop>>> {
        if jump_ly <= 0.0 {
            return Ok(None);
        }
        if dist(&origin, &dest) <= jump_ly {
            let c = Corridor::new(Vec::new(), Vec::new(), (origin, names.0), (dest, names.1), jump_ly, 0);
            return Ok(Some(c.hops(&[])));
        }
        for over in neutron_route::DEFAULT_OVER..=MAX_OVER {
            let direct = dist(&origin, &dest);
            let radius = neutron_route::corridor_radius(direct, jump_ly, over);
            let d = [dest[0] - origin[0], dest[1] - origin[1], dest[2] - origin[2]];
            let len2 = d.iter().map(|v| v * v).sum::<f64>();
            let mut p: Vec<Value> = origin.iter().chain(d.iter()).map(|v| Value::Double(*v)).collect();
            p.push(Value::Double(len2));
            p.push(Value::Double(radius * radius));
            let (sys, pts) = {
                let _p = self.timing.phase("chain_corridor");
                self.named_points("chain_corridor", p)?
            };
            if sys.is_empty() {
                return Ok(None);
            }
            let corridor = Corridor::new(sys, pts, (origin, names.0), (dest, names.1), jump_ly, over);
            let _p = self.timing.phase("chain_solve");
            if let Some(hops) = corridor.solve() {
                return Ok(Some(hops));
            }
        }
        Ok(None)
    }

    fn named_points(&mut self, name: &str, p: Vec<Value>) -> DbResult<(Vec<String>, Vec<[f64; 3]>)> {
        use duckdb::arrow::array::{Array, AsArray};
        use duckdb::arrow::datatypes::Float64Type;
        let sql = self.stmt(name, 0).to_string();
        let con = self.connection()?;
        let mut stmt = con.prepare(&sql).map_err(|e| e.to_string())?;
        let mut names = Vec::new();
        let mut pts = Vec::new();
        for batch in stmt.query_arrow(params_from_iter(p)).map_err(|e| e.to_string())? {
            let sys = batch.column(0).as_string::<i32>();
            let (x, y, z) = (
                batch.column(1).as_primitive::<Float64Type>(),
                batch.column(2).as_primitive::<Float64Type>(),
                batch.column(3).as_primitive::<Float64Type>(),
            );
            for i in 0..batch.num_rows() {
                if x.is_null(i) || y.is_null(i) || z.is_null(i) {
                    continue;
                }
                names.push(sys.value(i).to_string());
                pts.push([x.value(i), y.value(i), z.value(i)]);
            }
        }
        Ok((names, pts))
    }

    pub fn route_hops(&mut self) -> DbResult<BTreeMap<String, Vec<RouteEnd>>> {
        let mut out: BTreeMap<String, Vec<RouteEnd>> = BTreeMap::new();
        if self.count("route_hops", 0, vec![])? == 0 {
            return Ok(out);
        }
        for r in self.table("route_hops", 1, vec![])? {
            let xyz = match (r[3].float(), r[4].float(), r[5].float()) {
                (Some(x), Some(y), Some(z)) => Some([x, y, z]),
                _ => None,
            };
            out.entry(r[0].text().unwrap_or_default())
                .or_default()
                .push(RouteEnd { system: r[2].text().unwrap_or_default(), xyz });
        }
        Ok(out)
    }

    pub fn neutron_targets(&mut self, pos: Option<[f64; 3]>, limit: i64) -> DbResult<Vec<Row>> {
        if pos.is_none() {
            return Ok(Vec::new());
        }
        let mut p = pos_params(pos);
        p.push(Value::BigInt(limit));
        p.push(Value::BigInt(limit));
        self.rows("neutron_targets", 0, p)
    }

    pub fn ggg_nearest(&mut self, pos: Option<[f64; 3]>) -> DbResult<Vec<Row>> {
        if pos.is_none() {
            return Ok(Vec::new());
        }
        let p = [pos_params(pos), pos_params(pos)].concat();
        self.rows("ggg_nearest", 0, p)
    }

    pub fn service_nearest(&mut self, pos: Option<[f64; 3]>) -> DbResult<Vec<Row>> {
        let Some(at) = pos else { return Ok(Vec::new()) };
        let mut rows = self.rows("service_nearest", 0, pos_params(pos))?;
        rows.extend(crate::sirius::nearest(at));
        rows.sort_by_key(|r| r.rank);
        Ok(rows)
    }

    pub fn poi_nearest(&mut self, pos: Option<[f64; 3]>) -> DbResult<Vec<Row>> {
        if pos.is_none() {
            return Ok(Vec::new());
        }
        self.rows("poi_nearest", 0, pos_params(pos))
    }

    pub fn tour_targets(&mut self, keys: &[String], pos: [f64; 3], radius: f64, limit: i64) -> DbResult<Vec<Row>> {
        let mut p = vec![joined(keys), joined(keys)];
        p.extend(pos_params(Some(pos)));
        p.push(Value::Double(radius));
        p.push(Value::BigInt(limit));
        self.rows("tour_targets", 0, p)
    }

    pub fn promote_confirmed(&mut self, only: Option<&[String]>) -> DbResult<i64> {
        let p = match only {
            None => vec![Value::Boolean(true), Value::Text(String::new())],
            Some([]) => return Ok(0),
            Some(names) => vec![Value::Boolean(false), joined(names)],
        };
        Ok(self.exec("promote_confirmed", 0, p)? as i64)
    }

    pub fn neutron_corridor(
        &mut self,
        start: [f64; 3],
        dest: [f64; 3],
        pad: f64,
    ) -> DbResult<(Vec<String>, Vec<[f64; 3]>)> {
        let budget = dist(&start, &dest) + pad;
        let mut p: Vec<Value> = start.iter().chain(dest.iter()).map(|v| Value::Double(*v)).collect();
        p.push(Value::Double(budget));
        self.named_points("neutron_corridor", p)
    }
}

fn query(con: &Connection, sql: &str, params: Vec<Value>) -> DbResult<(Vec<String>, Vec<Vec<Cell>>)> {
    let mut stmt = con.prepare(sql).map_err(|e| e.to_string())?;
    let mut rows = stmt.query(params_from_iter(params)).map_err(|e| e.to_string())?;
    let names: Vec<String> = rows.as_ref().map(|s| s.column_names()).unwrap_or_default();
    let mut out = Vec::new();
    while let Some(row) = rows.next().map_err(|e| e.to_string())? {
        let mut cells = Vec::with_capacity(names.len());
        for i in 0..names.len() {
            cells.push(cell(row.get::<_, Value>(i).map_err(|e| e.to_string())?));
        }
        out.push(cells);
    }
    Ok((names, out))
}

fn sql_path(p: &Path) -> String {
    p.to_string_lossy().replace('\\', "/").replace('\'', "''")
}

fn connect(file: Option<&Path>) -> DbResult<Connection> {
    let con = match file {
        Some(p) => Connection::open(p).map_err(|e| format!("cannot open {}: {e}", p.display()))?,
        None => Connection::open_in_memory().map_err(|e| e.to_string())?,
    };
    if let Some(dir) = crate::paths::extensions_dir() {
        con.execute_batch(&format!("SET extension_directory = '{}'; SET autoinstall_known_extensions = false", sql_path(&dir))).map_err(|e| e.to_string())?;
    }
    Ok(con)
}

fn open(state: &Path, sql: &HashMap<&'static str, Vec<String>>) -> DbResult<Connection> {
    let con = connect(None)?;
    for stmt in &sql["connect"] {
        con.execute_batch(stmt).map_err(|e| e.to_string())?;
    }
    con.execute_batch(&format!("ATTACH '{}' AS cur", sql_path(state)))
        .map_err(|e| format!("cannot open the app-state database {}: {e}", state.display()))?;
    con.execute_batch("USE cur").map_err(|e| e.to_string())?;
    con.execute_batch(&sql["record_alias"][0]).map_err(|e| e.to_string())?;
    con.execute_batch(OUTCOME_DDL).map_err(|e| format!("creating system_outcome: {e}"))?;
    con.execute_batch(CARRIER_DESTINATION_DDL).map_err(|e| format!("creating carrier_destination: {e}"))?;
    con.execute_batch(SETTING_DDL).map_err(|e| format!("creating setting: {e}"))?;
    Ok(con)
}

const SETTING_DDL: &str = include_str!("../../schema/setting.sql");

fn genus_odds(entry: &str) -> Option<GenusOdds> {
    let mut parts = entry.split('|');
    let genus = parts.next().filter(|g| !g.is_empty())?.to_string();
    let chance = parts.next().and_then(|p| p.parse().ok());
    let cr = parts.next().and_then(|p| p.parse().ok());
    let new = parts.next() == Some("new");
    let sure = parts.next() == Some("sure");
    let rare = parts.next() == Some("rare");
    Some(GenusOdds { genus, chance, cr, new, sure, rare })
}

pub fn load_settings(state: &Path, import: &[(String, String)]) -> DbResult<HashMap<String, String>> {
    let sql = rendered_sql();
    let con = connect(Some(state))?;
    con.execute_batch(SETTING_DDL).map_err(|e| format!("creating setting: {e}"))?;
    for (name, value) in import {
        con.execute(&sql["setting_set"][0], [name, value]).map_err(|e| format!("saving {name}: {e}"))?;
    }
    let (_, rows) = query(&con, &sql["settings"][0], vec![])?;
    Ok(rows.iter().filter_map(|r| Some((r[0].text()?, r[1].text()?))).collect())
}

#[cfg(test)]
const STATE_DDL: &[(&str, &str)] = &[
    ("system_seen", include_str!("../../schema/system_seen.sql")),
    ("system_visited", include_str!("../../schema/system_visited.sql")),
    ("system_confirmed", include_str!("../../schema/system_confirmed.sql")),
    ("poi_visited", include_str!("../../schema/poi_visited.sql")),
    ("system_wrong", include_str!("../../schema/system_wrong.sql")),
    ("route", include_str!("../../schema/route.sql")),
    ("system_outcome", OUTCOME_DDL),
    ("carrier_destination", CARRIER_DESTINATION_DDL),
];

pub fn seed_id(path: &Path) -> DbResult<Option<String>> {
    let con = connect(None)?;
    con.execute_batch(&format!("ATTACH '{}' AS db (READ_ONLY)", sql_path(path)))
        .map_err(|e| format!("cannot open {}: {e}", path.display()))?;
    Ok(con.query_row("SELECT max(id) FROM db.model.seed_info", [], |r| r.get::<_, Option<String>>(0)).ok().flatten())
}

#[derive(Debug, PartialEq)]
pub enum Installed {
    Current,
    Fresh,
    Migrated { backup: PathBuf, rows: usize, dropped: Vec<String> },
}

pub fn install(seed: &Path, state: &Path) -> DbResult<Installed> {
    let fresh = seed_id(seed)?.ok_or_else(|| format!("{} is not a seed database: it has no model.seed_info", seed.display()))?;
    if let Some(dir) = state.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    if !state.exists() {
        copy_seed(seed, state)?;
        return Ok(Installed::Fresh);
    }
    if seed_id(state)?.as_deref() == Some(fresh.as_str()) {
        return Ok(Installed::Current);
    }
    let stem = state.file_stem().map_or("state".into(), |s| s.to_string_lossy().into_owned());
    let backup = state.with_file_name(format!("{stem}-{}.duckdb", crate::log::utc_file_stamp()));
    std::fs::rename(state, &backup).map_err(|e| format!("cannot rename {} to {}: {e}", state.display(), backup.display()))?;
    match copy_seed(seed, state).and_then(|_| migrate(&backup, state)) {
        Ok(m) => Ok(Installed::Migrated { backup, rows: m.rows, dropped: m.dropped }),
        Err(e) => {
            let _ = std::fs::remove_file(state);
            let _ = std::fs::rename(&backup, state);
            Err(format!("{e}; {} is unchanged", state.display()))
        }
    }
}

fn copy_seed(seed: &Path, state: &Path) -> DbResult<()> {
    let tmp = state.with_extension("installing.duckdb");
    std::fs::copy(seed, &tmp).map_err(|e| format!("cannot copy {}: {e}", seed.display()))?;
    std::fs::rename(&tmp, state).map_err(|e| e.to_string())
}

const RENAMED_COLUMNS: [(&str, &str); 1] = [("id64", "system_id")];

pub struct Migrated {
    pub rows: usize,
    pub dropped: Vec<String>,
}

fn columns(con: &Connection, sql: &str, database: &str, table: &str) -> DbResult<Vec<String>> {
    let (_, rows) = query(con, sql, vec![Value::Text(database.into()), Value::Text(table.into())])?;
    Ok(rows.iter().filter_map(|r| r[0].text()).collect())
}

fn migrate(old: &Path, state: &Path) -> DbResult<Migrated> {
    let sql = rendered_sql();
    let con = connect(Some(state))?;
    con.execute_batch(&format!("ATTACH '{}' AS old (READ_ONLY)", sql_path(old))).map_err(|e| e.to_string())?;
    let here: String = con.query_row("SELECT current_database()", [], |r| r.get(0)).map_err(|e| e.to_string())?;
    con.execute_batch("BEGIN TRANSACTION").map_err(|e| e.to_string())?;
    let (_, tables) = query(&con, &sql["migrate_tables"][0], vec![])?;
    let mut done = Migrated { rows: 0, dropped: Vec::new() };
    for row in &tables {
        let Some(t) = row[0].text() else { continue };
        let stmt = if matches!(row[1], Cell::Bool(true)) {
            let from = columns(&con, &sql["migrate_columns"][0], "old", &t)?;
            let to = columns(&con, &sql["migrate_columns"][0], &here, &t)?;
            let pairs: Vec<(String, String)> = to
                .iter()
                .filter_map(|c| {
                    let source = if from.contains(c) {
                        Some(c.as_str())
                    } else {
                        RENAMED_COLUMNS.iter().find(|(old, new)| new == c && from.iter().any(|f| f == old)).map(|(old, _)| *old)
                    };
                    source.map(|s| (c.clone(), s.to_string()))
                })
                .collect();
            done.dropped.extend(from.iter().filter(|f| !pairs.iter().any(|(_, s)| s == *f)).map(|f| format!("{t}.{f}")));
            let targets = pairs.iter().map(|(c, _)| c.as_str()).collect::<Vec<_>>().join(", ");
            let sources = pairs.iter().map(|(_, s)| s.as_str()).collect::<Vec<_>>().join(", ");
            format!("INSERT INTO main.{t} ({targets}) SELECT {sources} FROM old.main.{t}")
        } else {
            format!("CREATE TABLE main.{t} AS SELECT * FROM old.main.{t}")
        };
        con.execute_batch(&stmt).map_err(|e| format!("migrating {t}: {e}"))?;
        done.rows += con.query_row(&format!("SELECT count(*) FROM main.{t}"), [], |r| r.get::<_, i64>(0)).map_err(|e| e.to_string())? as usize;
    }
    for stmt in &sql["rederive_known"] {
        con.execute_batch(stmt).map_err(|e| format!("re-deriving is_known: {e}"))?;
    }
    con.execute_batch("COMMIT").map_err(|e| e.to_string())?;
    con.execute_batch("DETACH old; CHECKPOINT").map_err(|e| e.to_string())?;
    Ok(done)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn region_patch_reads_the_cell_under_a_point() {
        let mut ids = vec![0; 4];
        ids[3] = 7;
        let p = RegionPatch { x0: 10, z0: 20, cols: 2, rows: 2, ids };
        let x = -49985.0 + 11.5 * REGION_CELL_LY;
        let z = -24105.0 + 21.5 * REGION_CELL_LY;
        assert_eq!(p.at(x, z), 7);
        assert_eq!(p.at(x - REGION_CELL_LY, z), 0);
        assert_eq!(p.at(x + REGION_CELL_LY, z), 0);
    }

    #[test]
    fn minimap_density_interpolates_between_cell_centres() {
        let n = MINIMAP_CELLS;
        let mut systems = vec![0; n * n];
        systems[1] = 100;
        let d = MiniDensity { systems, off: [0.0, 0.0], cell_ly: 100.0, origin: [0.0, 0.0], regions: RegionPatch::default() };
        assert_eq!(d.at(50.0, 50.0), 0.0);
        assert_eq!(d.at(150.0, 50.0), 100.0);
        assert_eq!(d.at(100.0, 50.0), 50.0);
        assert_eq!(d.at(-500.0, -500.0), 0.0);
    }

    #[test]
    fn outcome_records_once_and_accumulates_scans() {
        let sql = rendered_sql();
        let con = Connection::open_in_memory().unwrap();
        con.execute_batch(&format!(
            "ATTACH ':memory:' AS cur; CREATE SCHEMA cur.model;
             CREATE TABLE {MODEL}.system_predicted (system VARCHAR, system_id BIGINT, sector VARCHAR, is_catalog BOOLEAN,
                 mass_code VARCHAR, {});
             INSERT INTO {MODEL}.system_predicted VALUES ('Eol Prou AB-C d1', NULL, 'Eol Prou', false, 'd', {});
             {OUTCOME_DDL}",
            KINDS.iter().map(|k| format!("{} DOUBLE", k.column)).collect::<Vec<_>>().join(", "),
            vec!["0.25"; KINDS.len()].join(", "),
        ))
        .unwrap();
        let run = |name: &str, params: &[&dyn duckdb::ToSql]| con.execute(&sql[name][0], params).unwrap();
        assert_eq!(run("outcome_visit", &[&"2026-10-21T10:00:00Z", &"Eol Prou AB-C d1"]), 1);
        assert_eq!(run("outcome_visit", &[&"2026-10-22T10:00:00Z", &"Eol Prou AB-C d1"]), 0);
        assert_eq!(run("outcome_visit", &[&"2026-10-22T10:00:00Z", &"Sol"]), 0);
        run("outcome_scan", &[&"Eol Prou AB-C d1", &"Eol Prou AB-C d1 A", &"H"]);
        run("outcome_scan", &[&"Eol Prou AB-C d1", &"Eol Prou AB-C d1 A", &"H"]);
        run("outcome_scan", &[&"Eol Prou AB-C d1", &"Eol Prou AB-C d1 B", &"K"]);
        assert_eq!(run("outcome_complete", &[&"Eol Prou AB-C d1"]), 1);
        assert_eq!(run("outcome_complete", &[&"Eol Prou AB-C d1"]), 0);
        let (bh, wr, stars, complete): (bool, bool, i64, bool) = con
            .query_row(
                "SELECT found_bh, found_wr, len(scanned_stars), all_bodies_found FROM system_outcome",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .unwrap();
        assert_eq!((bh, wr, stars, complete), (true, false, 2, true));
        let rows = con.prepare(&sql["outcomes"][0]).unwrap().query_map([], |r| r.get::<_, String>(0)).unwrap().count();
        assert_eq!(rows, 1);
    }

    #[test]
    fn carrier_next_takes_the_reachable_system_closest_to_the_target() {
        let sql = rendered_sql();
        let con = Connection::open_in_memory().unwrap();
        let ddl: String = STATE_DDL.iter().map(|(_, d)| *d).collect::<Vec<_>>().join("
");
        let cols = KINDS.iter().map(|k| format!("{} DOUBLE", k.column)).collect::<Vec<_>>().join(", ");
        con.execute_batch(&format!(
            "ATTACH ':memory:' AS cur; CREATE SCHEMA cur.model;
             CREATE TABLE {MODEL}.system_predicted (system VARCHAR, system_id BIGINT, sector VARCHAR, is_catalog BOOLEAN,
                 x DOUBLE, y DOUBLE, z DOUBLE, {cols});
             CREATE TABLE {MODEL}.station (system VARCHAR, is_listed BOOLEAN, is_carrier BOOLEAN, x DOUBLE, y DOUBLE, z DOUBLE);
             {ddl}"
        ))
        .unwrap();
        let rest = vec!["0.0"; KINDS.len()].join(", ");
        for (system, catalog, x) in [("Target", false, 1200.0), ("Near", true, 300.0), ("Far", true, 490.0), ("TooFar", true, 520.0)] {
            con.execute_batch(&format!("INSERT INTO {MODEL}.system_predicted VALUES ('{system}', NULL, 'S', {catalog}, {x}, 0, 0, {rest})"))
                .unwrap();
        }
        con.execute_batch(&format!("INSERT INTO {MODEL}.station VALUES ('Port', true, false, 495, 0, 0), ('Fc', true, true, 499, 0, 0)")).unwrap();
        let next_within = |target: &str, carrier: f64, range: f64| -> Option<(f64, Option<String>, Option<f64>)> {
            con.query_row(
                &sql["carrier_next"][0],
                duckdb::params![None::<f64>, None::<f64>, None::<f64>, target, target, target, carrier, 0.0, 0.0, target, range],
                |r| Ok((r.get(0)?, r.get(3)?, r.get(4)?)),
            )
            .ok()
        };
        let next = |target: &str, carrier: f64| next_within(target, carrier, CARRIER_RANGE_LY);
        let (tx, system, jump) = next("Target", 0.0).unwrap();
        assert_eq!(tx, 1200.0);
        assert_eq!(system.as_deref(), Some("Port"));
        assert!((jump.unwrap() - 495.0).abs() < 1e-9);
        let (_, system, _) = next("Target", 900.0).unwrap();
        assert_eq!(system.as_deref(), Some("Target"));
        assert!(next("Unknown", 0.0).is_none());
        let (_, system, _) = next_within("Target", 0.0, 480.0).unwrap();
        assert_eq!(system.as_deref(), Some("Near"));
        let given = con
            .query_row(
                &sql["carrier_next"][0],
                duckdb::params![1200.0, 0.0, 0.0, "Elsewhere", "Elsewhere", "Elsewhere", 0.0, 0.0, 0.0, "Elsewhere", CARRIER_RANGE_LY],
                |r| Ok((r.get::<_, f64>(0)?, r.get::<_, Option<String>>(3)?)),
            )
            .unwrap();
        assert_eq!(given, (1200.0, Some("Port".to_string())));
    }

    #[test]
    fn an_aliased_unfound_star_leaves_the_sector_table() {
        let sql = rendered_sql();
        let con = Connection::open_in_memory().unwrap();
        let ddl: String = STATE_DDL.iter().map(|(_, d)| *d).collect::<Vec<_>>().join("
");
        con.execute_batch(&format!(
            "ATTACH ':memory:' AS cur; CREATE SCHEMA cur.model;
             CREATE TABLE {MODEL}.system_unfound (system VARCHAR, x DOUBLE, y DOUBLE, z DOUBLE, dist_ly DOUBLE,
                 sp_type VARCHAR, band VARCHAR, sector VARCHAR, nearest VARCHAR, nearest_ly DOUBLE);
             INSERT INTO {MODEL}.system_unfound VALUES ('HIP 105046', 1, 2, 3, 100, 'K0', 'mid', 'Swoiwns', NULL, NULL),
                                                      ('HIP 1', 1, 2, 3, 100, 'K0', 'mid', 'Swoiwns', NULL, NULL);
             {ddl}
             {}",
            sql["record_alias"][0],
        ))
        .unwrap();
        let shown = || -> Vec<String> {
            let mut st = con.prepare(&sql["unfound_targets"][0]).unwrap();
            st.query_map(duckdb::params![0.0, 0.0, 0.0, "Swoiwns", 10], |r| r.get::<_, String>(1)).unwrap().map(|r| r.unwrap()).collect()
        };
        assert_eq!(shown(), vec!["HIP 1".to_string(), "HIP 105046".to_string()]);
        con.execute_batch("INSERT INTO system_alias (system, canonical) VALUES ('HIP 105046', 'Swoiwns XY-Z c1-2')").unwrap();
        assert_eq!(shown(), vec!["HIP 1".to_string()]);
    }

    #[test]
    fn exobio_codex_marks_what_this_commander_logged_in_that_region_only() {
        let sql = rendered_sql();
        let con = Connection::open_in_memory().unwrap();
        con.execute_batch(&format!(
            "ATTACH ':memory:' AS cur; CREATE SCHEMA cur.model;
             CREATE TABLE {MODEL}.region (region_id BIGINT, region VARCHAR);
             CREATE TABLE {MODEL}.exobio_variant (variant VARCHAR, species VARCHAR, entry VARCHAR, decided_by VARCHAR, material VARCHAR, stars VARCHAR, planets VARCHAR, temp_low INTEGER, temp_high INTEGER);
             CREATE TABLE {MODEL}.exobio_region_variant (region_id BIGINT, variant VARCHAR, bodies BIGINT, expected DOUBLE);
             INSERT INTO {MODEL}.region VALUES (4, 'Odin''s Hold'), (9, 'Arm');
             INSERT INTO {MODEL}.exobio_variant VALUES ('strat_07_m', 'Tectonicas', 'Tectonicas - Green', 'star', NULL, 'm', NULL, NULL, NULL),
                 ('strat_07_k', 'Tectonicas', 'Tectonicas - Lime', 'star', NULL, 'k', NULL, NULL, NULL);
             INSERT INTO {MODEL}.exobio_region_variant VALUES (4, 'strat_07_m', 5, NULL), (4, 'strat_07_k', 0, 0.5), (9, 'strat_07_m', 7, NULL);"
        ))
        .unwrap();
        let logged: Vec<CodexLogged> = [("strat_07_m", Some(4)), ("dab", Some(4)), ("dab", None)]
            .map(|(codex, region_id)| CodexLogged { codex: codex.into(), region_id, entry: String::new(), category: String::new(), system: String::new(), at: String::new() })
            .to_vec();
        let mut st = con.prepare(&sql["exobio_codex"][0]).unwrap();
        let rows: Vec<(i64, String, bool, bool)> = st
            .query_map([logged_json(&logged)], |r| Ok((r.get(0)?, r.get("entry")?, r.get("logged")?, r.get("species_logged")?)))
            .unwrap()
            .map(Result::unwrap)
            .collect();
        assert_eq!(rows, [(4, "Tectonicas - Green".into(), true, true), (4, "Tectonicas - Lime".into(), false, true), (9, "Tectonicas - Green".into(), false, false)]);
    }

    #[test]
    fn a_genus_takes_the_terrain_most_of_its_reported_bodies_have() {
        let con = Connection::open_in_memory().unwrap();
        con.execute_batch(&format!(
            "ATTACH ':memory:' AS cur; CREATE SCHEMA cur.model;
             CREATE TABLE {MODEL}.exobio_species (species VARCHAR, genus VARCHAR, bodies_codexed BIGINT, terrain VARCHAR);
             INSERT INTO {MODEL}.exobio_species VALUES ('T One', 'T', 50, 'hills'), ('T Two', 'T', 30, 'plains'), ('T Three', 'T', 30, 'plains'), ('T Four', 'T', 900, NULL), ('R One', 'R', 5, NULL);"
        ))
        .unwrap();
        let mut stmt = con.prepare(&rendered_sql()["terrain_hints"][0]).unwrap();
        let mut rows: Vec<(String, String)> = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?))).unwrap().map(Result::unwrap).collect();
        rows.sort();
        let expected = [("T", "plains"), ("T One", "hills"), ("T Three", "plains"), ("T Two", "plains")];
        assert_eq!(rows, expected.map(|(n, t)| (n.to_string(), t.to_string())));
    }

    #[test]
    fn a_named_genus_is_rare_when_its_likely_variant_has_no_report_in_the_region() {
        let sql = rendered_sql();
        let con = Connection::open_in_memory().unwrap();
        con.execute_batch(&format!(
            "ATTACH ':memory:' AS cur; CREATE SCHEMA cur.model;
             CREATE TABLE {MODEL}.exobio_odds (star VARCHAR, atmosphere VARCHAR, body_type VARCHAR, temp_band INTEGER, bodies BIGINT, p_bio DOUBLE, signals_bio DOUBLE, codexed_bodies BIGINT, cr_species DOUBLE);
             CREATE TABLE {MODEL}.exobio_genus_odds (star VARCHAR, atmosphere VARCHAR, body_type VARCHAR, temp_band INTEGER, genus VARCHAR, share DOUBLE, cr_genus DOUBLE);
             CREATE TABLE {MODEL}.exobio_species (species VARCHAR, species_key VARCHAR, genus VARCHAR, genus_key VARCHAR, cr_value BIGINT);
             CREATE TABLE {MODEL}.exobio_variant_odds (star VARCHAR, atmosphere VARCHAR, body_type VARCHAR, temp_band INTEGER, variant VARCHAR, genus VARCHAR, share DOUBLE);
             CREATE TABLE {MODEL}.exobio_variant (variant VARCHAR, species VARCHAR, decided_by VARCHAR, material VARCHAR, stars VARCHAR, bodies BIGINT);
             CREATE TABLE {MODEL}.exobio_region_variant (region_id BIGINT, variant VARCHAR, bodies BIGINT);
             CREATE TABLE {MODEL}.codex_sighting (codex VARCHAR, category VARCHAR);
             CREATE TABLE {MODEL}.body_poi (system_id BIGINT, body VARCHAR, poi_id INTEGER);
             INSERT INTO {MODEL}.exobio_odds VALUES ('*', 'Thin Ammonia', 'Rocky body', 160, 1000, 0.5, 2, 1000, 1e6);
             INSERT INTO {MODEL}.exobio_species VALUES ('Tussock A', '$Codex_Ent_Tussocks_01_Name;', 'Tussock', '$Codex_Ent_Tussocks_Genus_Name;', 1),
                 ('Tussock B', '$Codex_Ent_Tussocks_02_Name;', 'Tussock', '$Codex_Ent_Tussocks_Genus_Name;', 1),
                 ('Bacterium A', '$Codex_Ent_Bacterial_01_Name;', 'Bacterium', '$Codex_Ent_Bacterial_Genus_Name;', 1);
             INSERT INTO {MODEL}.exobio_variant VALUES ('codex_ent_tussocks_01_k', 'Tussock A', 'star', NULL, 'k', 9), ('codex_ent_tussocks_01_n', 'Tussock A', 'star', NULL, 'n', 9),
                 ('codex_ent_tussocks_02_k', 'Tussock B', 'star', NULL, 'k', 9), ('codex_ent_tussocks_02_n', 'Tussock B', 'star', NULL, 'n', 9),
                 ('codex_ent_bacterial_01_yttrium', 'Bacterium A', 'material', 'yttrium', 'k', 9), ('codex_ent_bacterial_01_polonium', 'Bacterium A', 'material', 'polonium', 'k', 9);
             INSERT INTO {MODEL}.exobio_variant_odds VALUES ('*', 'Thin Ammonia', 'Rocky body', 160, 'codex_ent_tussocks_01_k', 'Tussock', 0.6), ('*', 'Thin Ammonia', 'Rocky body', 160, 'codex_ent_tussocks_02_k', 'Tussock', 0.3),
                 ('*', 'Thin Ammonia', 'Rocky body', 160, 'codex_ent_bacterial_01_yttrium', 'Bacterium', 0.5);
             INSERT INTO {MODEL}.exobio_region_variant VALUES (4, 'codex_ent_tussocks_01_k', 5), (4, 'codex_ent_tussocks_01_n', 0), (4, 'codex_ent_bacterial_01_yttrium', 5), (4, 'codex_ent_bacterial_01_polonium', 0),
                 (5, 'codex_ent_tussocks_01_k', 5), (5, 'codex_ent_tussocks_02_k', 5), (5, 'codex_ent_tussocks_02_n', 1);"
        ))
        .unwrap();
        let rare = |star: Option<&str>, material: &str, genera: &[&str], variants: &[&str], logged: &[&str], region: Option<i64>| -> String {
            let bodies = serde_json::json!([{"body": "1", "cls": "Rocky body", "atmo": "thin ammonia atmosphere", "temp": 170.0, "landable": true, "known": true, "bio": 2, "geo": 0,
                "genera": genera, "logged": 0, "logged_genera": [], "parent_star": star, "variants": variants, "materials": ["iron", material]}]);
            let genera: Option<String> = con
                .prepare(&sql["system_bodies"][0])
                .unwrap()
                .query_row(duckdb::params![bodies.to_string(), serde_json::json!(logged).to_string(), "K", region, 7_i64, 1_000_000_i64], |r| r.get("genera"))
                .unwrap();
            let mut found: Vec<&str> = genera.iter().flat_map(|g| g.split(';')).filter(|g| g.ends_with("|rare")).filter_map(|g| g.split('|').next()).collect();
            found.sort_unstable();
            found.join(",")
        };
        let both = ["Bacterium", "Tussock"];
        assert_eq!(rare(Some("K"), "yttrium", &both, &[], &[], Some(4)), "");
        assert_eq!(rare(Some("N"), "yttrium", &both, &[], &[], Some(4)), "Tussock");
        assert_eq!(rare(Some("N"), "polonium", &both, &[], &[], Some(4)), "Bacterium,Tussock");
        assert_eq!(rare(Some("N"), "polonium", &both, &[], &["codex_ent_tussocks_01_n"], Some(4)), "Bacterium");
        assert_eq!(rare(Some("N"), "yttrium", &both, &["codex_ent_tussocks_01_k"], &[], Some(4)), "");
        assert_eq!(rare(Some("N"), "yttrium", &both, &[], &[], Some(5)), "");
        assert_eq!(rare(Some("W"), "yttrium", &both, &[], &[], Some(4)), "");
        assert_eq!(rare(Some("N"), "polonium", &[], &[], &[], Some(4)), "");
        assert_eq!(rare(Some("N"), "polonium", &both, &[], &[], None), "");

        let flagged = |material: &str, logged: &[&str], flag: &str| -> bool {
            let bodies = serde_json::json!([{"body": "1", "cls": "Rocky body", "atmo": "thin ammonia atmosphere", "temp": 170.0, "landable": true, "known": true, "bio": 1, "geo": 0,
                "genera": ["Bacterium"], "logged": 0, "logged_genera": [], "parent_star": "K", "variants": [], "materials": ["iron", "yttrium", material]}]);
            let genera: String = con
                .prepare(&sql["system_bodies"][0])
                .unwrap()
                .query_row(duckdb::params![bodies.to_string(), serde_json::json!(logged).to_string(), "K", 4_i64, 7_i64, 1_000_000_i64], |r| r.get("genera"))
                .unwrap();
            genera.split('|').any(|f| f == flag)
        };
        let yttrium = ["codex_ent_bacterial_01_yttrium"];
        let polonium = ["codex_ent_bacterial_01_polonium"];
        assert_eq!(["new", "sure"].map(|f| flagged("nickel", &polonium, f)), [true, true]);
        assert_eq!(["new", "sure"].map(|f| flagged("nickel", &yttrium, f)), [false, false]);
        assert_eq!(["new", "sure"].map(|f| flagged("polonium", &yttrium, f)), [true, false]);
    }

    #[test]
    fn a_sampled_genus_settles_whether_it_is_new_on_similar_planets() {
        let sql = rendered_sql();
        let con = Connection::open_in_memory().unwrap();
        con.execute_batch(&format!(
            "ATTACH ':memory:' AS cur; CREATE SCHEMA cur.model;
             CREATE TABLE {MODEL}.exobio_odds (star VARCHAR, atmosphere VARCHAR, body_type VARCHAR, temp_band INTEGER, bodies BIGINT, p_bio DOUBLE, signals_bio DOUBLE, codexed_bodies BIGINT, cr_species DOUBLE);
             CREATE TABLE {MODEL}.exobio_genus_odds (star VARCHAR, atmosphere VARCHAR, body_type VARCHAR, temp_band INTEGER, genus VARCHAR, share DOUBLE, cr_genus DOUBLE);
             CREATE TABLE {MODEL}.exobio_species (species VARCHAR, species_key VARCHAR, genus VARCHAR, genus_key VARCHAR, cr_value BIGINT);
             CREATE TABLE {MODEL}.exobio_variant_odds (star VARCHAR, atmosphere VARCHAR, body_type VARCHAR, temp_band INTEGER, variant VARCHAR, genus VARCHAR, share DOUBLE);
             CREATE TABLE {MODEL}.exobio_variant (variant VARCHAR, species VARCHAR, decided_by VARCHAR, material VARCHAR, stars VARCHAR, bodies BIGINT);
             CREATE TABLE {MODEL}.exobio_region_variant (region_id BIGINT, variant VARCHAR, bodies BIGINT);
             CREATE TABLE {MODEL}.codex_sighting (codex VARCHAR, category VARCHAR);
             CREATE TABLE {MODEL}.body_poi (system_id BIGINT, body VARCHAR, poi_id INTEGER);
             INSERT INTO {MODEL}.exobio_odds SELECT '*', 'Thin Carbon dioxide', 'Rocky body', unnest([140, 160]), 1000, 0.5, 2, 1000, 1e6;
             INSERT INTO {MODEL}.exobio_species VALUES ('Tussock Ventusa', '$Codex_Ent_Tussocks_02_Name;', 'Tussock', '$Codex_Ent_Tussocks_Genus_Name;', 1000000),
                 ('Tussock Propagito', '$Codex_Ent_Tussocks_09_Name;', 'Tussock', '$Codex_Ent_Tussocks_Genus_Name;', 1000000),
                 ('Bacterium Vesicula', '$Codex_Ent_Bacterial_05_Name;', 'Bacterium', '$Codex_Ent_Bacterial_Genus_Name;', 1000000);
             INSERT INTO {MODEL}.exobio_variant VALUES ('codex_ent_tussocks_09_f', 'Tussock Propagito', 'star', NULL, 'f,n', 9), ('codex_ent_tussocks_09_k', 'Tussock Propagito', 'star', NULL, 'k', 9),
                 ('codex_ent_bacterial_05_tellurium', 'Bacterium Vesicula', 'material', 'tellurium', 'f', 9);
             INSERT INTO {MODEL}.exobio_variant_odds SELECT '*', 'Thin Carbon dioxide', 'Rocky body', unnest([140, 160]), 'codex_ent_tussocks_02_f', 'Tussock', 0.5;
             INSERT INTO {MODEL}.exobio_variant_odds VALUES ('*', 'Thin Carbon dioxide', 'Rocky body', 140, 'codex_ent_bacterial_05_yttrium', 'Bacterium', 0.5);"
        ))
        .unwrap();
        let body = |name: &str, temp: f64, star: &str, variants: &[&str]| {
            serde_json::json!({"body": name, "cls": "Rocky body", "atmo": "thin carbon dioxide atmosphere", "temp": temp, "landable": true, "known": true, "bio": 2,
                               "geo": 0, "genera": ["Bacterium", "Tussock"], "logged": 0, "logged_genera": [], "parent_star": star, "variants": variants})
        };
        let new_on = |sampled: &[&str], logged: &[&str]| -> Vec<(String, String)> {
            let bodies = serde_json::json!([body("1 a", 152.0, "N", sampled), body("1 b", 153.0, "N", &[]), body("1 c", 154.0, "F", &[]), body("1 d", 155.0, "K_OrangeGiant", &[]), body("1 e", 165.0, "N", &[])]);
            let mut rows: Vec<(String, String)> = con
                .prepare(&sql["system_bodies"][0])
                .unwrap()
                .query_map(duckdb::params![bodies.to_string(), serde_json::json!(logged).to_string(), "N", 4_i64, 7_i64, 1_000_000_i64], |r| Ok((r.get("body")?, r.get("genera")?)))
                .unwrap()
                .map(Result::unwrap)
                .collect();
            rows.sort();
            rows.into_iter()
                .map(|(b, genera): (String, String)| {
                    let mut new: Vec<&str> = genera.split(';').filter(|g| g.contains("|new|")).filter_map(|g| g.split('|').next()).collect();
                    new.sort_unstable();
                    (b, new.join(","))
                })
                .collect()
        };
        let expect = |rows: [(&str, &str); 5]| rows.map(|(b, g)| (b.to_string(), g.to_string())).to_vec();
        let both = "Bacterium,Tussock";
        let known = ["codex_ent_tussocks_09_f", "codex_ent_bacterial_05_tellurium"];
        assert_eq!(new_on(&[], &known), expect([("1 a", both), ("1 b", both), ("1 c", both), ("1 d", both), ("1 e", "Tussock")]));
        assert_eq!(new_on(&known, &known), expect([("1 a", ""), ("1 b", "Bacterium"), ("1 c", "Bacterium"), ("1 d", both), ("1 e", "Tussock")]));
        assert_eq!(new_on(&known[..1], &["codex_ent_tussocks_09_k"]), expect([("1 a", both), ("1 b", both), ("1 c", both), ("1 d", "Bacterium"), ("1 e", both)]));
    }

    #[test]
    fn the_codex_map_joins_reports_and_pois_and_drops_visited_sights() {
        let sql = rendered_sql();
        let con = Connection::open_in_memory().unwrap();
        con.execute_batch(&format!(
            "ATTACH ':memory:' AS cur; CREATE SCHEMA cur.model;
             CREATE TABLE system_visited (system VARCHAR);
             CREATE TABLE poi_visited (system VARCHAR);
             CREATE TABLE {MODEL}.region (region_id BIGINT, region VARCHAR);
             CREATE TABLE {MODEL}.region_map (region_id BIGINT, z_row INTEGER, x_start INTEGER, length INTEGER);
             CREATE TABLE {MODEL}.codex_sighting (codex VARCHAR, entry VARCHAR, category VARCHAR, region_id BIGINT, systems INTEGER, system VARCHAR, x DOUBLE, y DOUBLE, z DOUBLE);
             CREATE TABLE {MODEL}.poi (poi_id INTEGER, poi VARCHAR, poi_class VARCHAR);
             CREATE TABLE {MODEL}.system_poi (poi_id INTEGER, system VARCHAR, x DOUBLE, y DOUBLE, z DOUBLE);
             INSERT INTO {MODEL}.region VALUES (4, 'Arm'), (9, 'Rim');
             INSERT INTO {MODEL}.region_map VALUES (4, 488, 0, 2048);
             INSERT INTO {MODEL}.codex_sighting VALUES
                 ('cry_wte', 'Albidium Ice Crystals', 'Phenomena', 4, 7, 'Shared', 10, 0, 0),
                 ('dab', 'DAB Type Star', 'Stars', 4, 5, 'Dwarf A', 30, 0, 0), ('dab', 'DAB Type Star', 'Stars', 4, 6, 'Dwarf B', 20, 0, 0),
                 ('dab', 'DAB Type Star', 'Stars', 9, 1, 'Dwarf C', 90, 0, 0);
             INSERT INTO {MODEL}.poi VALUES (1, 'Albidum Ice Crystals', 'nsp'), (2, 'Q03-Type Anomaly', 'anomaly'), (3, 'Nebulae', 'gec'), (4, 'Guardian Beacon', 'guardian');
             INSERT INTO {MODEL}.system_poi VALUES (1, 'Shared', 10, 0, 0), (1, 'Extra', 5, 0, 0), (2, 'Odd', 7, 0, 0), (3, 'Sight', 8, 0, 0), (3, 'Been', 1, 0, 0), (4, 'Ruin', 2, 0, 0);
             INSERT INTO system_visited VALUES ('Been');"
        ))
        .unwrap();
        let logged = |codex: &str, region: i64, entry: &str| CodexLogged {
            codex: codex.into(),
            region_id: Some(region),
            entry: entry.into(),
            category: String::new(),
            system: String::new(),
            at: String::new(),
        };
        let mine = logged_json(&[logged("dab", 9, "DAB Type Star"), logged("q_type", 4, "Q03-Type Anomaly")]);
        let kinds = |category: &str| -> Vec<(i64, Option<String>, Option<i64>, Option<String>, bool, bool)> {
            con.prepare(&sql["codex_kinds"][0])
                .unwrap()
                .query_map(duckdb::params![category, 0.0, 0.0, 0.0, mine], |r| Ok((r.get(0)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(7)?, r.get(8)?)))
                .unwrap()
                .map(Result::unwrap)
                .collect()
        };
        let row = |region, entry: &str, systems, nearest: &str, here, anywhere| (region, Some(entry.to_string()), Some(systems), Some(nearest.to_string()), here, anywhere);
        let none = (9, None, None, None, false, false);
        assert_eq!(
            kinds("Phenomena"),
            [row(4, "Albidium Ice Crystals", 2, "Extra", false, false), row(4, "Q03-Type Anomaly", 1, "Odd", true, true), row(4, CATALOG_SIGHTS, 1, "Sight", false, false), none]
        );
        assert_eq!(kinds("Stars"), [row(4, "DAB Type Star", 11, "Dwarf B", false, true), row(9, "DAB Type Star", 1, "Dwarf C", true, true)]);
        let sites = |category: &str, region: i64| -> Vec<(String, String)> {
            con.prepare(&sql["codex_sites"][0])
                .unwrap()
                .query_map(duckdb::params![category, mine, region], |r| Ok((r.get(1)?, r.get(2)?)))
                .unwrap()
                .map(Result::unwrap)
                .collect()
        };
        let site = |label: &str, system: &str| (label.to_string(), system.to_string());
        assert_eq!(sites("Phenomena", 4), [site("Albidium Ice Crystals", "Extra"), site("Albidium Ice Crystals", "Shared"), site("Nebulae", "Sight")]);
        assert!(sites("Stars", 9).is_empty());
    }

    #[test]
    fn region_of_takes_the_region_under_the_ship_over_the_sectors() {
        let sql = rendered_sql();
        let con = Connection::open_in_memory().unwrap();
        con.execute_batch(&format!(
            "ATTACH ':memory:' AS cur; CREATE SCHEMA cur.model;
             CREATE TABLE {MODEL}.sector (sector VARCHAR, region_id BIGINT);
             CREATE TABLE {MODEL}.region (region_id BIGINT, region VARCHAR);
             CREATE TABLE {MODEL}.region_map (region_id BIGINT, z_row INTEGER, x_start INTEGER, length INTEGER);
             INSERT INTO {MODEL}.sector VALUES ('Straddle', 9);
             INSERT INTO {MODEL}.region VALUES (4, 'Odin''s Hold'), (9, 'Inner Scutum-Centaurus Arm');
             INSERT INTO {MODEL}.region_map VALUES (4, 909, 0, 2000);"
        ))
        .unwrap();
        let region = |sector: &str, z: Option<f64>, x: Option<f64>| -> Option<i64> {
            con.prepare(&sql["region_of"][0]).unwrap().query_row(duckdb::params![sector, z, x], |r| r.get(0)).ok()
        };
        assert_eq!(region("Straddle", Some(20786.6), Some(-9378.3)), Some(4));
        assert_eq!(region("Straddle", None, None), Some(9));
    }

    #[test]
    fn service_nearest_offers_the_closest_listed_station_of_each_service() {
        let sql = rendered_sql();
        let con = Connection::open_in_memory().unwrap();
        con.execute_batch(&format!(
            "SET TimeZone = 'UTC'; ATTACH ':memory:' AS cur; CREATE SCHEMA {MODEL};
             CREATE TABLE {MODEL}.station (system VARCHAR, station VARCHAR, is_listed BOOLEAN, is_carrier BOOLEAN, has_universal_cartographics BOOLEAN,
                 has_vista_genomics BOOLEAN, has_repair BOOLEAN, has_restock BOOLEAN, large_pads INTEGER, last_reported TIMESTAMPTZ, x DOUBLE, y DOUBLE, z DOUBLE);
             CREATE TABLE {MODEL}.station_service (system VARCHAR, station VARCHAR, is_listed BOOLEAN, technology_broker VARCHAR, material_trader VARCHAR, x DOUBLE, y DOUBLE, z DOUBLE);
             INSERT INTO {MODEL}.station VALUES ('Near', 'A', true, false, true, true, true, true, 0, now(), 1, 0, 0),
                                                ('Far', 'B', true, false, true, true, true, true, 2, now(), 5, 0, 0),
                                                ('Nearer', 'C-2', true, true, true, true, true, true, 1, now(), 0.5, 0, 0);
             INSERT INTO {MODEL}.station_service VALUES ('Gone', 'D', false, 'Human', 'Raw', 1, 0, 0),
                                                        ('Trader', 'E', true, NULL, 'Manufactured', 3, 0, 0),
                                                        ('Broker', 'F', true, 'Guardian', NULL, 4, 0, 0);"
        ))
        .unwrap();
        let (names, cells) = query(&con, &sql["service_nearest"][0], pos_params(Some([0.0; 3]))).unwrap();
        let rows: Vec<Row> = cells.into_iter().map(|c| Row::from_cells(&names, c).unwrap()).collect();
        let shown: Vec<String> = rows.iter().map(|r| format!("{} {} {}", r.type_label.as_deref().unwrap(), r.system.as_deref().unwrap(), r.wide_text.as_deref().unwrap())).collect();
        assert_eq!(shown, ["UC Near A", "VISTA Near A", "REPAIR Far B", "Guardian Broker F", "Manufactured Trader E"]);
        let headed: Vec<String> = crate::nearest::grouped(rows.clone()).into_iter().filter_map(|r| r.type_label).collect();
        assert_eq!(headed, ["UC", "VISTA", "REPAIR", "Material Trader", "Manufactured", "Tech Brokers", "Guardian"]);
        assert!(rows.iter().all(|r| r.grp() == ROW_SERVICE && r.type_label.as_ref().unwrap().len() <= crate::theme::NEAREST_TYPE_W));
    }

    #[test]
    fn poi_nearest_offers_the_closest_unvisited_place_of_each_type() {
        let sql = rendered_sql();
        let con = Connection::open_in_memory().unwrap();
        con.execute_batch(&format!(
            "ATTACH ':memory:' AS cur; CREATE SCHEMA cur.model;
             CREATE TABLE system_visited (system VARCHAR);
             CREATE TABLE poi_visited (system VARCHAR);
             CREATE TABLE {MODEL}.poi (poi_id INTEGER, poi VARCHAR, poi_class VARCHAR, poi_family VARCHAR);
             CREATE TABLE {MODEL}.system_poi (poi_id INTEGER, system VARCHAR, x DOUBLE, y DOUBLE, z DOUBLE);
             INSERT INTO {MODEL}.poi VALUES (1, 'K08-Type Anomaly', 'anomaly', 'anomaly'), (2, 'Q01-Type Anomaly', 'anomaly', 'anomaly'),
                                            (3, 'Nebulae', 'gec', NULL), (4, 'Coral Tree', 'thargoid', 'plant'), (5, 'Stolon Tree', 'nsp', 'plant'),
                                            (6, 'Green Gas Giants', 'ggg', NULL), (7, 'Guardian Beacon', 'guardian', NULL),
                                            (8, 'Stolon Pod', 'nsp', 'seed_pod'), (9, 'Albens Bell Mollusc', 'nsp', 'mollusc'),
                                            (10, 'Viride Lagrange Cloud', 'nsp', 'lagrange_cloud'), (11, 'Rubeum Ice Crystals', 'nsp', 'mineral_formation');
             INSERT INTO {MODEL}.system_poi VALUES (1, 'Far', 9, 0, 0), (2, 'Near', 2, 0, 0), (5, 'Near', 2, 0, 0), (1, 'Been', 1, 0, 0), (3, 'Seen', 1, 0, 0), (3, 'Sight', 3, 0, 0),
                                                   (4, 'Reef', 4, 0, 0), (6, 'Green', 1, 0, 0), (7, 'Ruin', 5, 0, 0), (8, 'Pods', 6, 0, 0), (9, 'Shell', 7, 0, 0), (10, 'Mist', 8, 0, 0), (11, 'Ice', 10, 0, 0);
             INSERT INTO system_visited VALUES ('Been');
             INSERT INTO poi_visited VALUES ('Seen');"
        ))
        .unwrap();
        let (names, cells) = query(&con, &sql["poi_nearest"][0], pos_params(Some([0.0; 3]))).unwrap();
        let rows: Vec<Row> = cells.into_iter().map(|c| Row::from_cells(&names, c).unwrap()).collect();
        let shown: Vec<String> = rows.iter().map(|r| format!("{}: {} at {}", r.type_label.as_deref().unwrap(), r.detail.as_deref().unwrap(), r.system.as_deref().unwrap())).collect();
        assert_eq!(
            shown,
            [
                "Anomaly: Q01-Type Anomaly at Near", "Space tree: Stolon Tree at Near", "Sight: Nebulae at Sight", "Thargoid: Coral Tree at Reef", "Guardian: Guardian Beacon at Ruin",
                "Seed pod: Stolon Pod at Pods", "Mollusc: Albens Bell Mollusc at Shell", "Cloud: Viride Lagrange Cloud at Mist", "Crystals: Rubeum Ice Crystals at Ice"
            ]
        );
        assert!(rows.iter().all(|r| r.grp() == ROW_POI && r.type_label.as_ref().unwrap().len() <= crate::theme::NEAREST_TYPE_W));
    }

    #[test]
    fn ggg_nearest_and_the_map_list_offer_reported_and_predicted_green_giants_until_visited() {
        let sql = rendered_sql();
        let con = Connection::open_in_memory().unwrap();
        let ddl: String = STATE_DDL.iter().map(|(_, d)| *d).collect::<Vec<_>>().join("
");
        con.execute_batch(&format!(
            "ATTACH ':memory:' AS cur; CREATE SCHEMA cur.model;
             CREATE TABLE {MODEL}.codex_sighting (codex VARCHAR, category VARCHAR, entry VARCHAR, system VARCHAR, x DOUBLE, y DOUBLE, z DOUBLE);
             CREATE TABLE {MODEL}.system_green_giant (system VARCHAR, body VARCHAR, x DOUBLE, y DOUBLE, z DOUBLE);
             CREATE TABLE {MODEL}.poi (poi_id INTEGER, poi VARCHAR, poi_class VARCHAR);
             CREATE TABLE {MODEL}.system_poi (poi_id INTEGER, system VARCHAR, x DOUBLE, y DOUBLE, z DOUBLE);
             {ddl}
             INSERT INTO {MODEL}.poi VALUES (1, 'Green Gas Giants', 'ggg'), (2, 'Black Hole', 'stellar');
             INSERT INTO {MODEL}.system_poi VALUES (1, 'Listed GGG', 5, 0, 0), (2, 'Hole', 1, 0, 0);
             INSERT INTO {MODEL}.codex_sighting VALUES
                 ('codex_ent_green_sudarsky_class_i', 'Planets', 'Green class I gas giant', 'Near GGG', 10, 0, 0),
                 ('codex_ent_green_sudarsky_class_i', 'Planets', 'Green class I gas giant', 'Far GGG', 90, 0, 0),
                 ('codex_ent_tussocks_green', 'Biology', 'Tussock - Green', 'Moss', 1, 0, 0);
             INSERT INTO {MODEL}.system_green_giant VALUES
                 ('Near GGG', 'Near GGG 1', 10, 0, 0), ('Listed GGG', 'Listed GGG 2', 5, 0, 0), ('Guess', 'Guess 3', 20, 0, 0), ('Far guess', 'Far guess 2', 50, 0, 0);"
        ))
        .unwrap();
        let rows = || -> Vec<(String, String, String)> {
            let mut st = con.prepare(&sql["ggg_nearest"][0]).unwrap();
            st.query_map(duckdb::params![0.0, 0.0, 0.0, 0.0, 0.0, 0.0], |r| Ok((r.get(2)?, r.get(1)?, r.get("detail")?)))
                .unwrap()
                .map(Result::unwrap)
                .collect()
        };
        assert_eq!(
            rows(),
            [("GGG".to_string(), "Listed GGG".to_string(), "Green Gas Giants".to_string()), ("~GGG".to_string(), "Guess".to_string(), "Guess 3".to_string())]
        );
        con.execute_batch("INSERT INTO system_visited (system, first_visited_utc) VALUES ('Near GGG', now()), ('Listed GGG', now()), ('Guess', now())").unwrap();
        assert_eq!(rows().iter().map(|(t, s, _)| (t.as_str(), s.as_str())).collect::<Vec<_>>(), [("~GGG", "Far guess"), ("GGG", "Far GGG")]);
        let listed: Vec<(String, String, String)> = con
            .prepare(&sql["green_giants"][0])
            .unwrap()
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .unwrap()
            .map(Result::unwrap)
            .collect();
        let row = |system: &str, label: &str, detail: &str| (system.to_string(), label.to_string(), detail.to_string());
        assert_eq!(listed, [row("Far GGG", "GGG", "Green class I gas giant"), row("Far guess", "~GGG", "Far guess 2")]);
    }

    #[test]
    fn sector_best_picks_the_likeliest_unsettled_system() {
        let sql = rendered_sql();
        let con = Connection::open_in_memory().unwrap();
        let ddl: String = STATE_DDL.iter().map(|(_, d)| *d).collect::<Vec<_>>().join("
");
        con.execute_batch(&format!(
            "ATTACH ':memory:' AS cur; CREATE SCHEMA cur.model;
             CREATE TABLE {MODEL}.system_predicted (system VARCHAR, system_id BIGINT, sector VARCHAR, is_catalog BOOLEAN, {},
                 mass_code VARCHAR, x DOUBLE, y DOUBLE, z DOUBLE, gated_by VARCHAR);
             {ddl}
             {}",
            KINDS.iter().map(|k| format!("{} DOUBLE", k.column)).collect::<Vec<_>>().join(", "),
            sql["record_alias"][0],
        ))
        .unwrap();
        let rest = vec!["0.0"; KINDS.len() - 1].join(", ");
        for (system, sector, catalog, p, gate) in [
            ("Eol Prou AA-A h1", "Eol Prou", false, "0.40", "NULL"),
            ("Eol Prou AA-A h2", "Eol Prou", false, "0.90", "NULL"),
            ("Eol Prou AA-A h3", "Eol Prou", false, "0.95", "NULL"),
            ("Eol Prou AA-A h4", "Eol Prou", true, "0.96", "NULL"),
            ("Eol Prou AA-A h5", "Eol Prou", false, "0.97", "NULL"),
            ("Eol Prou AA-A g0", "Eol Prou", false, "0.98", "'Eol Prou AA-A h0'"),
        ] {
            con.execute_batch(&format!(
                "INSERT INTO {MODEL}.system_predicted VALUES ('{system}', NULL, '{sector}', {catalog}, {p}, {rest}, NULL, NULL, NULL, NULL, {gate})"
            ))
            .unwrap();
        }
        con.execute_batch(
            "INSERT INTO system_visited (system, first_visited_utc) VALUES ('Eol Prou AA-A h3', now());
             INSERT INTO system_wrong (system, marked_utc) VALUES ('Eol Prou AA-A h5', now());",
        )
        .unwrap();
        let column = KINDS[0].column;
        let pick = |sector: &str| -> Option<String> {
            con.query_row(&sql["sector_best"][0], duckdb::params![column, sector], |r| r.get(0)).ok()
        };
        assert_eq!(pick("Eol Prou").as_deref(), Some("Eol Prou AA-A h4"));
        assert_eq!(pick("Nowhere"), None);
        let listed = |column: &str, limit: i64| -> Vec<String> {
            let mut st = con.prepare(&sql["sector_systems"][0]).unwrap();
            st.query_map(duckdb::params![column, column, "Eol Prou", column, limit], |r| r.get(0)).unwrap().map(|r| r.unwrap()).collect()
        };
        assert_eq!(listed(column, 20), vec!["Eol Prou AA-A h4", "Eol Prou AA-A h2", "Eol Prou AA-A h1"]);
        assert_eq!(listed(column, 1), vec!["Eol Prou AA-A h4"]);
        assert!(listed(KINDS[1].column, 20).is_empty());
        con.execute_batch("INSERT INTO system_seen (system, star_class, first_seen_utc) VALUES ('Eol Prou AA-A h0', 'K', now())").unwrap();
        assert_eq!(pick("Eol Prou").as_deref(), Some("Eol Prou AA-A g0"));
    }

    #[test]
    fn a_sector_is_found_by_name_with_its_cells_and_region() {
        let sql = rendered_sql();
        let con = Connection::open_in_memory().unwrap();
        con.execute_batch(&format!(
            "ATTACH ':memory:' AS cur; CREATE SCHEMA cur.model;
             CREATE TABLE {MODEL}.sector (sector_id BIGINT, sector VARCHAR, x DOUBLE, z DOUBLE, radius DOUBLE, region_id BIGINT);
             CREATE TABLE {MODEL}.sector_known (sector_id BIGINT, systems BIGINT);
             CREATE TABLE {MODEL}.system_predicted (system VARCHAR, sector VARCHAR);
             CREATE TABLE {MODEL}.system_neutron (sector_id BIGINT, system_in_sector VARCHAR);
             CREATE TABLE {MODEL}.system_poi (system VARCHAR, sector VARCHAR);
             INSERT INTO {MODEL}.sector VALUES (0, 'crafted', NULL, NULL, NULL, NULL), (872614, 'Aaefong', -921, 44374, 1030, 7),
                                              (-5, 'Col 359 Sector', -600, 600, 100, NULL);
             INSERT INTO {MODEL}.sector_known VALUES (872614, 2739);
             INSERT INTO {MODEL}.system_predicted VALUES ('Aaefong AA-A h1', 'Aaefong'), ('Aaefong AB-C d1-2', 'Aaefong');
             INSERT INTO {MODEL}.system_neutron VALUES (872614, 'AA-A h1'), (872614, 'XY-Z b3-4'), (0, 'Sol');
             INSERT INTO {MODEL}.system_poi VALUES ('HIP 1', 'Aaefong'), ('Sol', 'crafted');"
        ))
        .unwrap();
        let names: Vec<String> =
            con.prepare(&sql["sector_names"][0]).unwrap().query_map([], |r| r.get(0)).unwrap().map(|r| r.unwrap()).collect();
        assert_eq!(names, vec!["Aaefong", "Col 359 Sector"]);
        let cells = |sector: &str| -> Option<(Option<i64>, [f64; 4])> {
            con.query_row(&sql["sector_find"][0], [sector], |r| Ok((r.get(1)?, [r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?]))).ok()
        };
        let region = |sector: &str| -> Option<i64> { con.query_row(&sql["sector_find"][0], [sector], |r| r.get(6)).unwrap() };
        assert_eq!(region("Aaefong"), Some(7));
        assert_eq!(region("Col 359 Sector"), None);
        let (known, [x0, z0, x1, z1]) = cells("Aaefong").unwrap();
        assert_eq!(known, Some(2739));
        let ly_per_cell = 4096.0 / 83.0;
        assert!((x0 - (38.0 * 1280.0) / ly_per_cell).abs() < 1e-6 && (z0 - (53.0 * 1280.0) / ly_per_cell).abs() < 1e-6);
        assert!((x1 - x0 - 1280.0 / ly_per_cell).abs() < 1e-6 && (z1 - z0 - 1280.0 / ly_per_cell).abs() < 1e-6);
        let centre = |lo: f64, hi: f64, origin: f64| (lo + hi) / 2.0 * ly_per_cell - origin;
        assert!((-1345.0..-65.0).contains(&centre(x0, x1, 49985.0)) && (43735.0..45015.0).contains(&centre(z0, z1, 24105.0)));
        let (_, [cx0, _, cx1, _]) = cells("Col 359 Sector").unwrap();
        assert!((cx1 - cx0 - 200.0 / ly_per_cell).abs() < 1e-6);
        assert!(cells("crafted").is_none());
    }

    #[test]
    fn a_region_lists_every_sector_in_the_columns_it_touches() {
        let sql = rendered_sql();
        let con = Connection::open_in_memory().unwrap();
        let ddl: String = STATE_DDL.iter().map(|(_, d)| *d).collect::<Vec<_>>().join("
");
        con.execute_batch(&format!(
            "ATTACH ':memory:' AS cur; CREATE SCHEMA cur.model;
             CREATE TABLE {MODEL}.system_predicted (system VARCHAR, system_id BIGINT, sector VARCHAR, is_catalog BOOLEAN, {},
                 mass_code VARCHAR, x DOUBLE, y DOUBLE, z DOUBLE, gated_by VARCHAR);
             CREATE TABLE {MODEL}.sector (sector_id BIGINT, sector VARCHAR);
             CREATE TABLE {MODEL}.sector_known (sector_id BIGINT, systems BIGINT);
             CREATE TABLE {MODEL}.region_map (z_row BIGINT, x_start BIGINT, length BIGINT, region_id BIGINT);
             INSERT INTO {MODEL}.region_map VALUES (1380, 1000, 5, 7), (1381, 1010, 3, 7), (1380, 1040, 5, 8);
             INSERT INTO {MODEL}.sector VALUES (872486, 'Below'), (872614, 'Aaefong'), (872615, 'Next Door'),
                                              (872616, 'Far'), (0, 'crafted');
             INSERT INTO {MODEL}.sector_known VALUES (872614, 2739);
             {ddl}
             {}",
            KINDS.iter().map(|k| format!("{} DOUBLE", k.column)).collect::<Vec<_>>().join(", "),
            sql["record_alias"][0],
        ))
        .unwrap();
        let rest = vec!["0.0"; KINDS.len() - 1].join(", ");
        for (system, sector, catalog, p) in [
            ("Aaefong AA-A h1", "Aaefong", false, "0.5"),
            ("Aaefong AA-A h2", "Aaefong", false, "0.25"),
            ("Next Door AA-A h1", "Next Door", true, "0.75"),
            ("Far AA-A h1", "Far", false, "0.9"),
        ] {
            con.execute_batch(&format!(
                "INSERT INTO {MODEL}.system_predicted VALUES ('{system}', NULL, '{sector}', {catalog}, {p}, {rest}, NULL, NULL, NULL, NULL, NULL)"
            ))
            .unwrap();
        }
        let listed = || -> Vec<(String, i64, i64, f64, i64)> {
            let mut st = con.prepare(&sql["region_sectors"][0]).unwrap();
            st.query_map(duckdb::params![7], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get::<_, Option<f64>>(3)?.unwrap_or(0.0), r.get(3 + KINDS.len())?))
            })
            .unwrap()
            .map(|r| r.unwrap())
            .collect()
        };
        let row = |s: &str, n: i64, k: i64, p: f64, id: i64| (s.to_string(), n, k, p, id);
        assert_eq!(
            listed(),
            vec![row("Below", 0, 0, 0.0, 872486), row("Aaefong", 2, 2739, 0.75, 872614), row("Next Door", 1, 0, 0.75, 872615)]
        );
    }

    fn boxel_id64_of(con: &Connection, system: &str, mass_code: &str, xyz: [f64; 3]) -> Option<i64> {
        let boxel = &rendered_sql()["boxel_id64"][0];
        con.query_row(
            &format!(
                "SELECT {boxel} FROM (SELECT ?::VARCHAR AS system, NULL::BIGINT AS system_id, ?::VARCHAR AS mass_code,
                 ?::DOUBLE AS x, ?::DOUBLE AS y, ?::DOUBLE AS z) p"
            ),
            duckdb::params![system, mass_code, xyz[0], xyz[1], xyz[2]],
            |r| r.get(0),
        )
        .unwrap()
    }

    #[test]
    fn boxel_prediction_derives_the_id64_the_game_reports() {
        let con = Connection::open_in_memory().unwrap();
        for (system, xyz, id64) in [
            ("Col 359 Sector IH-V e2-13", [-617.2642, 50.39773, 613.79261], 57128518868),
            ("Dumbbell Sector BA-A e5", [-943.20313, -41.17188, 483.80469], 22760383692),
            ("B133 Sector CL-Y e10", [-558.53125, -146.6875, 878.41667], 44243608804),
        ] {
            assert_eq!(boxel_id64_of(&con, system, "e", xyz), Some(id64), "{system}");
        }
        assert_eq!(boxel_id64_of(&con, "Sol", "e", [0.0; 3]), None);
    }

    #[test]
    fn route_to_a_renamed_prediction_settles_it() {
        let sql = rendered_sql();
        let con = Connection::open_in_memory().unwrap();
        let ddl: String = STATE_DDL.iter().map(|(_, d)| *d).collect::<Vec<_>>().join("\n");
        let zeros = vec!["0.0"; KINDS.len() - 1].join(", ");
        con.execute_batch(&format!(
            "ATTACH ':memory:' AS cur; CREATE SCHEMA cur.model;
             CREATE TABLE {MODEL}.system_predicted (system VARCHAR, system_id BIGINT, sector VARCHAR, is_catalog BOOLEAN, {},
                 mass_code VARCHAR, x DOUBLE, y DOUBLE, z DOUBLE, gated_by VARCHAR);
             INSERT INTO {MODEL}.system_predicted VALUES
                 ('Col 359 Sector IH-V e2-13', NULL, 'Col 359 Sector', false, 0.5, {zeros}, 'e', -617.2642, 50.39773, 613.79261, NULL),
                 ('Col 359 Sector IH-V e2-14', NULL, 'Col 359 Sector', false, 0.4, {zeros}, 'e', -617.2642, 50.39773, 613.79261, NULL);
             {ddl}
             {}",
            KINDS.iter().map(|k| format!("{} DOUBLE", k.column)).collect::<Vec<_>>().join(", "),
            sql["record_alias"][0],
        ))
        .unwrap();
        let summary = || -> [i64; 3] {
            con.query_row(&sql["sector_summary"][0], ["Col 359 Sector"], |r| {
                Ok([r.get(0)?, r.get(1)?, r.get(2)?])
            })
            .unwrap()
        };
        let best = || -> Option<String> {
            con.query_row(&sql["sector_best"][0], duckdb::params![KINDS[0].column, "Col 359 Sector"], |r| r.get(0))
                .ok()
        };
        assert_eq!(summary(), [2, 0, 0]);
        assert_eq!(best().as_deref(), Some("Col 359 Sector IH-V e2-13"));
        let seen = &sql["record_seen"];
        con.execute_batch(&seen[0]).unwrap();
        con.execute(
            &seen[1],
            duckdb::params!["Stock 1 Sector HW-W e1-13", "A", -702.8125, 19.15625, 561.03125, 57128518868i64],
        )
        .unwrap();
        for stmt in &seen[2..4] {
            con.execute_batch(stmt).unwrap();
        }
        con.execute(&seen[5], ["2026-10-24T11:13:20+00:00"]).unwrap();
        assert_eq!(summary(), [2, 0, 1]);
        assert_eq!(best().as_deref(), Some("Col 359 Sector IH-V e2-14"));
    }

    #[test]
    fn a_new_seed_replaces_the_model_and_keeps_the_commander() {
        let dir = std::env::temp_dir().join(format!("ec-seed-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let seed = |name: &str, id: &str, systems: i64| {
            let path = dir.join(name);
            let con = Connection::open(&path).unwrap();
            let ddl: String = STATE_DDL.iter().map(|(_, d)| *d).collect::<Vec<_>>().join("\n");
            con.execute_batch(&format!(
                "{ddl}
                 CREATE SCHEMA model;
                 CREATE TABLE model.system_predicted (system VARCHAR);
                 CREATE TABLE model.system_known_probe (system VARCHAR);
                 CREATE TABLE model.region_known (region_id BIGINT, systems BIGINT);
                 INSERT INTO model.region_known VALUES (1, {systems});
                 INSERT INTO model.system_known_probe VALUES ('Known');
                 CREATE TABLE model.seed_info (id VARCHAR, built_utc TIMESTAMPTZ);
                 INSERT INTO model.seed_info VALUES ('{id}', now());"
            ))
            .unwrap();
            path
        };
        let (first, second) = (seed("first.duckdb", "a", 10), seed("second.duckdb", "b", 20));
        let state = dir.join("state.duckdb");
        assert_eq!(install(&first, &state).unwrap(), Installed::Fresh);
        assert_eq!(install(&first, &state).unwrap(), Installed::Current);
        {
            let con = Connection::open(&state).unwrap();
            con.execute_batch(
                "INSERT INTO main.system_seen (system) VALUES ('Known');
                 CREATE TABLE main.system_alias (system VARCHAR, alias VARCHAR);
                 INSERT INTO main.system_alias VALUES ('Known', 'K');",
            )
            .unwrap();
        }
        let Installed::Migrated { backup, rows, dropped } = install(&second, &state).unwrap() else { panic!("not migrated") };
        assert!(dropped.is_empty());
        assert!(backup.exists());
        assert_eq!(rows, 2);
        let con = Connection::open(&state).unwrap();
        let one = |q: &str| con.query_row(q, [], |r| r.get::<_, String>(0)).unwrap();
        assert_eq!(one("SELECT id FROM model.seed_info"), "b");
        assert_eq!(one("SELECT systems::VARCHAR FROM model.region_known"), "20");
        assert_eq!(one("SELECT alias FROM main.system_alias"), "K");
        assert_eq!(one("SELECT is_known::VARCHAR FROM main.system_seen"), "true");
        drop(con);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
