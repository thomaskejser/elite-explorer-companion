use std::collections::{BTreeMap, HashMap, HashSet};
use std::time::{Duration, Instant, SystemTime};

use serde_json::Value;

use crate::codex_map::Catalogue;
use crate::args::Args;
use crate::database::{self, AliasOutcome, CarrierHop, CarrierStop, CarrierView, ExoSystemRow, MiniDensity, SystemLocal, SystemMap};
use crate::dbworker::{Answer, Ask, DbWorker, Only, Results};
use crate::exobio::{self, BodyList, Here, Sheet, Surface, PlanetLine, SurfaceLine};
use crate::game_api::bindings;
use crate::game_api::journal::{self, JournalReader};
use crate::game_api::navroute::{self, Hop};
use crate::game_api::status::{self, Flag, GUI_COCKPIT, GUI_DSS, GUI_FSS, GUI_GALAXY_MAP, GUI_STATION, GUI_SYSTEM_MAP, Status};
use crate::kinds::{self, KINDS};
use crate::loadout::Loadout;
use crate::lights::{self, Lights};
use crate::carriers::{CARRIER_ROWS, Carriers};
use crate::market::{Market, Quotes, Tritium};
use crate::names;
use crate::nearest;
use crate::neutron_route::ChainHop;
use crate::refuel::{self, Refuel};
use crate::route::{self, dist};
use crate::tour;
use crate::row::*;
use crate::say;
use crate::ship::{self, Drive};
use crate::table::{TargetTable, light_years, thousands_i};
use crate::theme::{self, FLASH_CONFIRM, FLASH_COPIED, Role};
use crate::timing::Phases;
use crate::trace;
use crate::unsold::{self, Unsold};
use crate::notice::Notice;
use crate::voice::{Line, Voice};
use crate::win::tabs::shared::canvas::CarrierMark;
use crate::win::hotkeys::{self, Action};
use crate::jump::{self, HereLine, Panel, RoutePopup};
use crate::lookup::{Locate, Lookup, SystemInfo, Visits};
use crate::hud::{FLASH_TIMER, HYPER_TIMER, MOVABLE, Overlay, NOTICE_TIMER, PLAN_TIMER, PULSE_TIMER, Pane, Scene, Style, pulse_radius, standby_glow};
use crate::prefs::{self, Prefs};
use crate::win::screen;
use crate::win::tabs::carrier::{Field, Section, ly_cell, tons_cell};
use crate::win::main_window::{self, UiAsk};
use crate::win::{clipboard, focus, notify};

pub const TITLE: &str = "Explorers Companion";
const SECTOR_TITLE: &str = "Sectors";
const NEAREST_TITLE: &str = "Nearest";
const CARRIER_TITLE: &str = "Carrier";
const TOUR_TITLE: &str = "Tour";
const TOUR_ROWS: usize = 10;
pub const ROWS: usize = 10;
const CARRIER_STOPS: usize = 5;
const NEUTRON_ROWS: usize = 1;
const POI_ROWS: usize = 9;
const GGG_ROWS: usize = 2;
const SERVICE_ROWS: usize = 9;
const CONFIRMED_KIND_ROWS: i64 = 5;
const ROUTE_ROWS: usize = 2;
const ROUTE_ALIAS: [(&str, &str); 1] = [("Shinrarta Dezhra", "FOUNDER")];
const BOOSTED_LY: f64 = 500.0;
const CHAIN_SLACK: f64 = 1.0;
pub const UNFOUND_ROWS: i64 = 3;
const SECTOR_ROWS: usize = 27;
const SLIDER_LINGER: Duration = Duration::from_secs(1);
const ROUTE_POPUP: Duration = Duration::from_millis(2000);
const ROUTE_PLAN_MAX: Duration = Duration::from_secs(60);
const GUI_HIDES_TOP: [u64; 5] = [GUI_STATION, GUI_GALAXY_MAP, GUI_SYSTEM_MAP, GUI_FSS, GUI_DSS];
const GUI_SHOWS_PLANNING: [u64; 1] = [GUI_GALAXY_MAP];
const REGION_ROWS: usize = 1;
pub const KEY_POLL_MS: u32 = 120;

const NEAR: usize = 0;
const SECT: usize = 1;
const CARR: usize = 2;
const PLAN_NEAR: usize = 3;
const TOUR: usize = 4;
const CYCLE: [usize; 5] = [NEAR, SECT, PLAN_NEAR, TOUR, CARR];
const TABLE_NAMES: [&str; CYCLE.len()] = [NEAREST_TITLE, SECTOR_TITLE, CARRIER_TITLE, NEAREST_TITLE, TOUR_TITLE];

const SETTLED_BY_CLASS: [i64; 2] = [ROW_PREDICTED, ROW_SECTOR];
const RETIRED_BY_WRONG: [i64; 3] = [ROW_PREDICTED, ROW_SECTOR, ROW_UNFOUND];
const CARRIER_READY: Role = Role::Confirmed;
const CARRIER_JUMPING: Role = Role::Hot;
const CARRIER_COOLING: Role = Role::Neutron;
const ALIAS_SOURCE: [i64; 3] = [ROW_PREDICTED, ROW_SECTOR, ROW_UNFOUND];

fn wrong_source(grp: i64) -> Option<&'static str> {
    match grp {
        ROW_PREDICTED | ROW_SECTOR => Some("predicted"),
        ROW_UNFOUND => Some("unfound"),
        _ => None,
    }
}

struct Chain {
    hops: Vec<ChainHop>,
    range: f64,
    dest: String,
}

struct Follow {
    label: String,
}

struct PlottedDest {
    name: String,
    id64: Option<i64>,
    xyz: [Option<f64>; 3],
    star_class: Option<String>,
}

pub enum Then {
    Arrived,
    Solved { label: String, dest: String, rng: f64 },
    Paint { sector: Option<String>, pos: Option<[f64; 3]>, moved: bool },
    Marked { system: String, sector: Option<String> },
    Aliased { system: String, canonical: String, sector: Option<String> },
    Revealed { finds: Vec<(String, String)>, note: Option<String>, sector: Option<String> },
    Routed { dest: String, dest_xyz: [f64; 3], rest: Vec<f64> },
    Toured { from: [f64; 3] },
    Saved,
    CaughtUp { harvested: usize },
    MapRegions,
    Sectors,
    RegionSectors { region_id: i64 },
    Picked { sector: String, kind: &'static str },
    CarrierView { carrier: journal::Carrier },
    CarrierDestination,
    MapGrid,
    MapConfirmed,
    GreenGiants,
    MapCarriers,
    MapStations,
    ConfirmedKind,
    Colony,
    Terrain,
    Geology,
    Stats,
    CodexKinds(Catalogue),
    CodexSites(Catalogue, u8),
    ExobioCodex,
    Unsold,
    SectorNames,
    SectorCells,
    SectorView { sector: String, locate: bool },
    Outcomes,
    Exobio,
}

fn take_rows(r: &mut Results, name: &str) -> Option<Vec<Row>> {
    match r.remove(name) {
        Some(Answer::Rows(rows)) => Some(rows),
        Some(Answer::MaybeRows(rows)) => rows,
        _ => None,
    }
}

fn hop_xyz(h: &ChainHop) -> [f64; 3] {
    [h.x, h.y, h.z]
}

macro_rules! scene {
    ($s:ident) => {
        Scene {
            nearest: &$s.tables[NEAR],
            sector: &$s.tables[SECT],
            carrier_table: &$s.tables[CARR],
            plan_nearest: &$s.tables[PLAN_NEAR],
            tour: &$s.tables[TOUR],
            tour_line: $s.tour_line.as_deref(),
            refuel: $s.refuel.as_ref().filter(|_| $s.range_shown()),
            clock: &$s.clock_text,
            range: $s.range_text.as_ref().filter(|_| $s.range_shown()),
            pace: &$s.pace,
            carrier: &$s.carrier_state,
            carrier_role: $s.carrier_role,
            neutron_plot: $s.neutron_plot.as_deref(),
            here_line: $s.here_line(),
            jump: $s.jump.as_ref(),
            plan_sheets: &$s.exo_plan,
            system_sheets: &$s.system_sheets,
            coord_sheets: &$s.coord_sheets,
            surface: $s.surface_line.as_ref(),
            planet: $s.planet_line.as_ref(),
            unsold: $s.unsold.as_ref(),
            system_list: $s.system_list.as_ref(),
            popup: $s.route_popup.as_ref().map(|(p, _)| p),
            notice: $s.notice.as_ref().and_then(|n| Some((n.words, n.glow()?))),
            sectors: &$s.rows[SECT],
            density: $s.mini_density.as_ref(),
            route: jump::map_route(&$s.route_hops, $s.system.as_deref(), $s.loadout.as_ref().and_then(ship::unboosted_ceiling)),
            lit: $s.tables[SECT].selected.and_then(|i| $s.rows[SECT].get(i)).and_then(|r| r.cube),
            dots: &$s.mini_confirmed,
            stations: &$s.mini_stations,
            carriers: &$s.mini_carriers,
            nearest_carriers: &$s.nearest_carriers,
            carrier_path: &$s.carrier_path,
            carrier_at: $s.carrier.as_ref().and_then(|c| c.pos),
            ship: $s.pos,
            ship_r: $s.ship_r,
            hyper_glow: $s.hyper_glow,
            hyper_to: $s.hyper_to.as_ref().filter(|_| $s.hyper_glow.is_some()).map(|(n, c)| (n.as_str(), c.as_deref())),
        }
    };
}

#[derive(Clone, Copy)]
struct Sliding {
    pane: Pane,
    let_go: Option<Instant>,
}

pub struct App {
    args: Args,
    timing: Phases,
    worker: DbWorker,
    market: Market,
    publisher: crate::publish::Publisher,
    market_asked: Option<[f64; 3]>,
    carriers: Carriers,
    fss_open: bool,
    carrier_asked: Option<[f64; 3]>,
    req: u64,
    pending: HashMap<u64, Then>,
    keyed: HashMap<String, u64>,
    reader: JournalReader,
    pub ui: Overlay,
    pub top: Overlay,
    pub map: Overlay,
    pub plan: Overlay,
    pub carrier_pane: Overlay,
    pub popup: Overlay,
    pub marks_pane: Overlay,
    pub system_pane: Overlay,
    pub coords_pane: Overlay,
    pub surface_pane: Overlay,
    pub terrain_pane: Overlay,
    pub clock_pane: Overlay,
    pub range_pane: Overlay,
    pub nearest_pane: Overlay,
    pub status_pane: Overlay,
    pub notice_pane: Overlay,
    pub planet_pane: Overlay,
    pub unsold_pane: Overlay,
    route_popup: Option<(RoutePopup, Instant)>,
    sliding: Option<Sliding>,
    route_planning: bool,
    here: Here,
    system_local: HashMap<String, SystemLocal>,
    local_asked: Vec<(String, Option<i64>)>,
    exo_near: Vec<ExoSystemRow>,
    exo_plan: Vec<Sheet>,
    system_map: SystemMap,
    system_sheets: Vec<Sheet>,
    system_list: Option<BodyList>,
    coord_sheets: Vec<Sheet>,
    surface_line: Option<SurfaceLine>,
    unsold: Option<Unsold>,
    planet_line: Option<PlanetLine>,
    colony: HashMap<String, f64>,
    terrain: HashMap<String, String>,
    geology: Vec<(String, String)>,
    game_h: i32,
    lookup: Lookup,
    visits: Visits,
    recalled: Option<i64>,
    arrived_at: String,
    visit: Vec<Value>,
    locate: Locate,
    infos: HashMap<String, Option<SystemInfo>>,
    route_hops: Vec<Hop>,
    jump: Option<Panel>,
    next_jump_id64: Option<i64>,
    tables: [TargetTable; CYCLE.len()],
    clock_text: String,
    range_text: Option<(String, String)>,
    pace: (String, String),
    system: Option<String>,
    sector: Option<String>,
    crafted: bool,
    pos: Option<[f64; 3]>,
    painted_pos: Option<[f64; 3]>,
    rows: [Vec<Row>; CYCLE.len()],
    confirmed_rows: Vec<Row>,
    mini_density: Option<MiniDensity>,
    mini_confirmed: Vec<(String, [f64; 3])>,
    mini_stations: Vec<([f64; 3], bool)>,
    mini_carriers: Vec<[f64; 3]>,
    nearest_carriers: Vec<[f64; 3]>,
    active: usize,
    cursor: usize,
    marks: HashMap<usize, String>,
    planning: bool,
    flight_active: usize,
    pending_flash: Option<String>,
    copied: Option<String>,
    copied_in: Option<usize>,
    dests: BTreeMap<String, (String, [f64; 3])>,
    chains: BTreeMap<String, Chain>,
    solving: HashSet<String>,
    unsolvable: HashMap<String, (String, i64)>,
    follow: Option<Follow>,
    carrier_rows: Option<Vec<Row>>,
    service_rows: Option<Vec<Row>>,
    carrier_target: Option<String>,
    carrier_target_pos: Option<[f64; 3]>,
    carrier: Option<journal::Carrier>,
    carrier_hop: Option<CarrierHop>,
    carrier_within_ly: Option<f64>,
    carrier_target_within_ly: Option<f64>,
    carrier_path: Vec<[f64; 3]>,
    carrier_stops: Vec<CarrierStop>,
    carrier_state: String,
    carrier_role: Role,
    neutron_rows: Option<Vec<Row>>,
    poi_rows: Option<Vec<Row>>,
    confirmed_kind: &'static str,
    confirmed_scope: (Option<i64>, Option<String>),
    ggg_rows: Option<Vec<Row>>,
    route: Option<Vec<Row>>,
    route_dest: Option<String>,
    neutron_plot: Option<String>,
    tour: Option<Vec<Row>>,
    tour_line: Option<String>,
    refuel: Option<Refuel>,
    jump_range: Option<f64>,
    lights: Lights,
    loadout: Option<Value>,
    next_jump: Option<(String, Option<String>)>,
    plotted: Option<PlottedDest>,
    last_poll: Option<Instant>,
    navroute_mtime: Option<SystemTime>,
    status_mtime: Option<SystemTime>,
    status: Option<Status>,
    flash_running: bool,
    pulse_running: bool,
    pulse_epoch: Instant,
    ship_r: i32,
    hyperspace: Option<Instant>,
    hyper_to: Option<(String, Option<String>)>,
    hyper_glow: Option<f64>,
    voice: Voice,
    notice: Option<Notice>,
}

impl App {
    pub fn new(args: Args, worker: DbWorker, game_h: i32, panes: [Overlay; 18]) -> App {
        let [ui, top, map, plan, carrier_pane, popup, marks_pane, system_pane, coords_pane, surface_pane, terrain_pane, clock_pane, range_pane, nearest_pane, status_pane, notice_pane, planet_pane, unsold_pane] = panes;
        let tables = [
            TargetTable::new(
                theme::nearest_columns(),
                KINDS.len() + kinds::SIGHTED.len() + CARRIER_ROWS + NEUTRON_ROWS + POI_ROWS + GGG_ROWS + SERVICE_ROWS + ROUTE_ROWS + nearest::GROUPS.len(),
                NEAREST_TITLE,
                true,
                true,
            )
            .untitled(),
            TargetTable::new(
                theme::sector_columns(),
                SECTOR_ROWS + REGION_ROWS,
                SECTOR_TITLE,
                false,
                false,
            )
            .with_min_rows(SECTOR_ROWS + REGION_ROWS)
            .untitled(),
            TargetTable::new(theme::carrier_jump_columns(), CARRIER_STOPS + 1, CARRIER_TITLE, true, false).with_min_rows(0).untitled(),
            TargetTable::new(
                theme::plan_nearest_columns(),
                KINDS.iter().map(|k| k.by_mass.len().max(1)).sum::<usize>() + kinds::SIGHTED.len() + CARRIER_ROWS + NEUTRON_ROWS + POI_ROWS + GGG_ROWS + SERVICE_ROWS + nearest::GROUPS.len(),
                NEAREST_TITLE,
                true,
                true,
            )
            .with_min_rows(0)
            .untitled(),
            TargetTable::new(theme::tour_columns(), TOUR_ROWS, TOUR_TITLE, true, false).untitled(),
        ];
        let app = App {
            timing: Phases::new(args.slow_ms, ""),
            reader: JournalReader::new(args.journal_dir.clone()),
            publisher: crate::publish::Publisher::start(args.journal_dir.clone()),
            lights: Lights::new(prefs::get().lights),
            args,
            worker,
            market: Market::start(),
            market_asked: None,
            carriers: Carriers::start(),
            fss_open: false,
            carrier_asked: None,
            req: 0,
            pending: HashMap::new(),
            keyed: HashMap::new(),
            ui,
            top,
            map,
            plan,
            carrier_pane,
            popup,
            marks_pane,
            system_pane,
            coords_pane,
            surface_pane,
            terrain_pane,
            clock_pane,
            range_pane,
            nearest_pane,
            status_pane,
            notice_pane,
            planet_pane,
            unsold_pane,
            route_popup: None,
            sliding: None,
            route_planning: false,
            here: Here::default(),
            system_local: HashMap::new(),
            local_asked: Vec::new(),
            exo_near: Vec::new(),
            exo_plan: Vec::new(),
            system_map: SystemMap::default(),
            system_sheets: Vec::new(),
            system_list: None,
            coord_sheets: Vec::new(),
            surface_line: None,
            unsold: None,
            planet_line: None,
            colony: HashMap::new(),
            terrain: HashMap::new(),
            geology: Vec::new(),
            game_h,
            lookup: Lookup::start(),
            visits: Visits::start(),
            recalled: None,
            arrived_at: String::new(),
            visit: Vec::new(),
            locate: Locate::start(),
            infos: HashMap::new(),
            route_hops: Vec::new(),
            jump: None,
            next_jump_id64: None,
            tables,
            clock_text: String::new(),
            range_text: None,
            pace: (String::new(), String::new()),
            system: None,
            sector: None,
            crafted: false,
            pos: None,
            rows: Default::default(),
            confirmed_rows: Vec::new(),
            mini_density: None,
            mini_confirmed: Vec::new(),
            mini_stations: Vec::new(),
            mini_carriers: Vec::new(),
            nearest_carriers: Vec::new(),
            active: 0,
            cursor: 0,
            marks: HashMap::new(),
            planning: false,
            flight_active: NEAR,
            pending_flash: None,
            copied: None,
            copied_in: None,
            dests: BTreeMap::new(),
            chains: BTreeMap::new(),
            solving: HashSet::new(),
            unsolvable: HashMap::new(),
            follow: None,
            carrier_rows: None,
            service_rows: None,
            carrier_target: None,
            carrier_target_pos: None,
            painted_pos: None,
            carrier: None,
            carrier_hop: None,
            carrier_within_ly: None,
            carrier_target_within_ly: None,
            carrier_path: Vec::new(),
            carrier_stops: Vec::new(),
            carrier_state: String::new(),
            carrier_role: Role::Carrier,
            neutron_rows: None,
            poi_rows: None,
            confirmed_kind: KINDS[0].key,
            confirmed_scope: (None, None),
            ggg_rows: None,
            route: None,
            route_dest: None,
            neutron_plot: None,
            tour: None,
            tour_line: None,
            refuel: None,
            jump_range: None,
            loadout: None,
            next_jump: None,
            plotted: None,
            last_poll: None,
            navroute_mtime: None,
            status_mtime: None,
            status: None,
            flash_running: false,
            pulse_running: false,
            pulse_epoch: Instant::now(),
            ship_r: theme::MINIMAP_SHIP_R.0,
            hyperspace: None,
            hyper_to: None,
            hyper_glow: None,
            voice: Voice::default(),
            notice: None,
        };
        app
    }

    fn table_name(i: usize) -> &'static str {
        TABLE_NAMES[i]
    }

    pub fn scene(&self) -> Scene<'_> {
        scene!(self)
    }

    fn panes(&self) -> [&Overlay; 18] {
        [&self.ui, &self.top, &self.map, &self.plan, &self.carrier_pane, &self.popup, &self.marks_pane, &self.system_pane, &self.coords_pane, &self.surface_pane, &self.terrain_pane, &self.clock_pane, &self.range_pane, &self.nearest_pane, &self.status_pane, &self.notice_pane, &self.planet_pane, &self.unsold_pane]
    }

    fn panes_mut(&mut self) -> [&mut Overlay; 18] {
        [
            &mut self.ui,
            &mut self.top,
            &mut self.map,
            &mut self.plan,
            &mut self.carrier_pane,
            &mut self.popup,
            &mut self.marks_pane,
            &mut self.system_pane,
            &mut self.coords_pane,
            &mut self.surface_pane,
            &mut self.terrain_pane,
            &mut self.clock_pane,
            &mut self.range_pane,
            &mut self.nearest_pane,
            &mut self.status_pane,
            &mut self.notice_pane,
            &mut self.planet_pane,
            &mut self.unsold_pane,
        ]
    }

    pub fn pane(&self, hwnd: windows::Win32::Foundation::HWND) -> &Overlay {
        self.panes().into_iter().find(|p| p.hwnd == hwnd).unwrap_or(&self.ui)
    }

    fn redraw(&mut self) {
        let scene = scene!(self);
        self.ui.refresh(&scene);
        self.top.refresh(&scene);
        self.map.fit_above(&self.ui);
        self.map.refresh(&scene);
        self.plan.refresh(&scene);
        self.carrier_pane.refresh(&scene);
        self.system_pane.refresh(&scene);
        self.coords_pane.refresh(&scene);
        self.surface_pane.refresh(&scene);
        self.planet_pane.place_under(&self.surface_pane);
        self.planet_pane.refresh(&scene);
        self.terrain_pane.refresh(&scene);
        self.unsold_pane.refresh(&scene);
        self.clock_pane.refresh(&scene);
        self.range_pane.refresh(&scene);
        self.nearest_pane.refresh(&scene);
        self.status_pane.refresh(&scene);
        if scene.popup.is_some() {
            self.popup.refresh(&scene);
        }
        if self.fss_open || self.is_sliding(Pane::Fss) {
            self.marks_pane.refresh(&scene);
        }
        let flashing = self.tables.iter().any(TargetTable::flashing);
        if flashing && !self.flash_running {
            self.ui.start_timer(FLASH_TIMER, theme::FLASH_STEP_MS);
            self.flash_running = true;
        }
    }

    fn restyle(&mut self) {
        let prefs = prefs::get();
        let game_h = self.game_h;
        for pane in self.panes_mut() {
            let style = Style::of(pane.pane, &prefs, game_h);
            pane.restyle(style);
        }
        self.redraw();
    }

    fn follow_game_height(&mut self) {
        let Some(h) = screen::game_height() else { return };
        if h == self.game_h {
            return;
        }
        self.game_h = h;
        say!("hud: the game is {h} px high, scale {:.2}", crate::hud::hud_scale(h, prefs::get().size));
        self.restyle();
    }

    fn apply_prefs(&mut self, chosen: Prefs) {
        let was = prefs::get();
        if chosen == was {
            return;
        }
        prefs::set(chosen);
        say!("settings: {chosen:?}");
        self.lights.set_enabled(chosen.lights);
        if chosen.hotkeys != was.hotkeys {
            if chosen.hotkeys {
                self.register_hotkeys();
            } else {
                hotkeys::unregister();
                say!("hotkeys: off");
            }
        }
        self.restyle();
        self.ask(vec![Ask::SetSettings { pairs: chosen.settings() }], Then::Saved, true, None);
        if chosen.dss_min != was.dss_min {
            self.ask_system_map();
        }
    }

    fn is_sliding(&self, pane: Pane) -> bool {
        self.sliding.is_some_and(|s| s.pane == pane)
    }

    fn slide(&mut self, pane: Pane, save: bool) {
        self.sliding = Some(Sliding { pane, let_go: save.then(Instant::now) });
        self.sync_sample();
    }

    fn sync_sample(&mut self) {
        let sliding = self.sliding.map(|s| s.pane);
        let empty = sliding.filter(|p| !self.has_content(*p));
        let title = empty.and_then(|p| MOVABLE.iter().find(|(m, _)| *m == p)).map(|(_, t)| *t);
        for pane in self.panes_mut() {
            pane.show_sample(title.filter(|_| Some(pane.pane) == empty));
        }
    }

    fn has_content(&self, pane: Pane) -> bool {
        match pane {
            Pane::Travel => self.jump.is_some(),
            Pane::Nearest => self.tables[NEAR].visible,
            Pane::Status => self.jump.as_ref().is_some_and(|p| p.here.is_some()),
            Pane::Carrier => self.tables[CARR].visible,
            Pane::System => self.system_list.is_some() || !self.system_sheets.is_empty(),
            Pane::Coords => !self.coord_sheets.is_empty(),
            Pane::Surface => self.surface_line.is_some(),
            Pane::Planet => self.planet_line.is_some(),
            Pane::Terrain => self.surface_line.as_ref().is_some_and(|l| !l.hints.is_empty()),
            Pane::Unsold => self.unsold.as_ref().is_some_and(|u| !u.lots.is_empty()),
            Pane::Clock => !self.clock_text.is_empty(),
            Pane::Range => self.range_shown() || self.has_errands(),
            Pane::Popup => self.route_popup.is_some(),
            Pane::Notice => self.notice.is_some(),
            Pane::Sector | Pane::Minimap | Pane::Plan | Pane::Fss => true,
        }
    }

    fn has_errands(&self) -> bool {
        !self.carrier_state.is_empty() || self.neutron_plot.is_some() || self.tour_line.is_some()
    }

    fn overlay(&self, pane: Pane) -> &Overlay {
        self.panes().into_iter().find(|p| p.pane == pane).expect("panes() lists every pane")
    }

    fn set_hud_place(&mut self, pane: Pane, share: (u32, u32), save: bool) {
        self.slide(pane, save);
        self.redraw();
        let point = self.overlay(pane).point_at(share);
        let row = prefs::set_place(pane.place(), point);
        self.anchor(pane);
        if save {
            say!("settings: {pane:?} placed at {},{}", point.0, point.1);
            self.ask(vec![Ask::SetSettings { pairs: vec![row] }], Then::Saved, true, None);
        }
    }

    fn reset_hud_place(&mut self, pane: Pane) {
        self.slide(pane, true);
        let row = prefs::clear_place(pane.place());
        self.anchor(pane);
        self.show_hud_places();
        say!("settings: {pane:?} back at its default place");
        self.ask(vec![Ask::SetSettings { pairs: vec![row] }], Then::Saved, true, None);
    }

    fn anchor(&mut self, moved: Pane) {
        for pane in self.panes_mut().into_iter().filter(|p| p.pane.place() == moved.place()) {
            pane.anchor();
        }
        self.redraw();
    }

    fn show_hud_places(&self) {
        main_window::show_hud_places(&MOVABLE.map(|(pane, _)| self.overlay(pane).share()));
    }

    fn set_fss_width(&mut self, permille: u32, save: bool) {
        self.slide(Pane::Fss, save);
        let chosen = Prefs { fss_width: permille, ..prefs::get() };
        if chosen != prefs::get() {
            prefs::set(chosen);
            self.restyle();
        } else {
            self.redraw();
        }
        if save {
            say!("settings: FSS bar {}", prefs::share_of_height(permille));
            self.ask(vec![Ask::SetSettings { pairs: chosen.settings() }], Then::Saved, true, None);
        }
    }

    pub fn step_flash(&mut self) {
        for t in &mut self.tables {
            t.step_flash();
        }
        if !self.tables.iter().any(TargetTable::flashing) {
            self.ui.stop_timer(FLASH_TIMER);
            self.flash_running = false;
        }
        self.redraw();
    }

    fn sync_pulse(&mut self) {
        let wanted = self.map.is_shown() && self.pos.is_some();
        if wanted == self.pulse_running {
            return;
        }
        if wanted {
            self.map.start_timer(PULSE_TIMER, theme::MINIMAP_SHIP_STEP_MS);
        } else {
            self.map.stop_timer(PULSE_TIMER);
        }
        self.pulse_running = wanted;
    }

    pub fn step_pulse(&mut self) {
        let r = pulse_radius(self.pulse_epoch.elapsed().as_millis() as u64);
        if r == self.ship_r {
            return;
        }
        self.ship_r = r;
        let scene = scene!(self);
        self.map.refresh(&scene);
    }

    fn in_hyperspace(&self) -> bool {
        self.hyperspace.is_some_and(|since| since.elapsed().as_secs() < theme::HYPER_MAX_S)
    }

    fn sync_hyper(&mut self) {
        let wanted = self.in_hyperspace();
        if wanted == self.hyper_glow.is_some() {
            return;
        }
        if wanted {
            self.hyper_glow = Some(0.0);
            self.top.start_timer(HYPER_TIMER, theme::HYPER_STEP_MS);
        } else {
            self.hyperspace = None;
            self.hyper_glow = None;
            self.top.stop_timer(HYPER_TIMER);
        }
    }

    pub fn step_hyper(&mut self) {
        let Some(since) = self.hyperspace else { return };
        let glow = (standby_glow(since.elapsed().as_millis() as u64) * theme::HYPER_STEPS).round() / theme::HYPER_STEPS;
        if self.hyper_glow == Some(glow) {
            return;
        }
        self.hyper_glow = Some(glow);
        let scene = scene!(self);
        self.top.refresh(&scene);
        self.status_pane.refresh(&scene);
    }

    fn notify(&mut self, line: Line) {
        self.notice = Some(Notice::of(line));
        self.notice_pane.start_timer(NOTICE_TIMER, theme::NOTICE_STEP_MS);
        self.step_notice();
    }

    pub fn step_notice(&mut self) {
        if self.notice.as_ref().is_none_or(|n| n.glow().is_none()) {
            self.notice = None;
            self.notice_pane.stop_timer(NOTICE_TIMER);
            self.notice_pane.set_visible(false);
            return;
        }
        self.notice_pane.place_below_all(&[&self.top, &self.planet_pane, &self.system_pane, &self.surface_pane, &self.status_pane, &self.range_pane, &self.clock_pane, &self.nearest_pane, &self.carrier_pane, &self.coords_pane, &self.terrain_pane, &self.unsold_pane]);
        let scene = scene!(self);
        self.notice_pane.refresh(&scene);
    }

    fn ask(&mut self, asks: Vec<Ask>, then: Then, write: bool, key: Option<&str>) {
        self.req += 1;
        if let Some(k) = key
            && let Some(old) = self.keyed.insert(k.to_string(), self.req) {
                self.pending.remove(&old);
            }
        self.pending.insert(self.req, then);
        self.worker.submit(self.req, asks, write, key.map(String::from));
    }

    fn drain_db(&mut self) {
        for (req_id, payload) in self.worker.drain() {
            let Some(then) = self.pending.remove(&req_id) else { continue };
            match payload {
                Err(e) => {
                    if matches!(then, Then::Routed { .. }) {
                        self.end_planning(Some("Neutron route failed".into()));
                    }
                    self.note(&format!("database error: {e}"));
                }
                Ok(r) => {
                    let _p = self.timing.phase("db_result");
                    self.dispatch(then, r);
                }
            }
        }
    }

    fn dispatch(&mut self, then: Then, mut r: Results) {
        match then {
            Then::Arrived => self.arrived(r),
            Then::Solved { label, dest, rng } => self.solved(r, label, dest, rng),
            Then::Paint { sector, pos, moved } => {
                if moved && sector == self.sector {
                    self.painted_pos = pos;
                }
                self.paint_from(r, sector)
            }
            Then::Marked { system, sector } => {
                let fresh = matches!(r.remove("mark_wrong"), Some(Answer::Bool(true)));
                self.note(&format!("{system}: marked as not existing{}", if fresh { "" } else { " (already marked)" }));
                self.paint_from(r, sector);
            }
            Then::Aliased { system, canonical, sector } => {
                let text = match r.remove("record_alias") {
                    Some(Answer::Alias(AliasOutcome::Recorded)) => format!("aliased: {system} = {canonical}"),
                    Some(Answer::Alias(AliasOutcome::HeldBy(held))) => {
                        format!("not aliased: {canonical} is already the rename of {held}")
                    }
                    _ => format!("aliased: {system} = {canonical} (unchanged)"),
                };
                self.note(&text);
                self.paint_from(r, sector);
            }
            Then::Revealed { finds, note, sector } => self.revealed(r, finds, note, sector),
            Then::Routed { dest, dest_xyz, rest } => self.routed(r, dest, dest_xyz, rest),
            Then::Toured { from } => self.toured(r, from),
            Then::Saved => {}
            Then::CaughtUp { harvested } => self.caught_up(r, harvested),
            Then::MapRegions => {
                if let Some(Answer::Regions(rows)) = r.remove("region_expected") {
                    main_window::show_map_regions(rows);
                }
            }
            Then::Picked { sector, kind } => {
                match r.remove("sector_best") {
                    Some(Answer::Pick(Some((system, p)))) => {
                        let chance = p.map_or(String::new(), |p| format!(" ({:.1}%)", 100.0 * p));
                        if crate::win::clipboard::copy(&system) {
                            say!("{sector}: {system} has the best chance of {kind}{chance} -- copied to the clipboard");
                        }
                    }
                    _ => say!("{sector}: no unvisited prediction left to copy"),
                }
            }
            Then::CarrierView { mut carrier } => {
                let view = match r.remove("carrier_view") {
                    Some(Answer::Carrier(view)) => *view,
                    _ => CarrierView {
                        pos: carrier.pos,
                        within_ly: None,
                        hop: None,
                        path: Vec::new(),
                        target_within_ly: None,
                        burned_ly: carrier.burned.iter().filter_map(|(a, b)| Some(dist(&a.pos?, &b.pos?))).collect(),
                    },
                };
                if let Some(read) = carrier.fuel_read {
                    carrier.burned_t = journal::route_tritium(view.burned_ly.iter().copied(), carrier.used_t.unwrap_or(0), read);
                    carrier.fuel = Some(read - carrier.burned_t);
                }
                carrier.pos = view.pos;
                self.carrier_within_ly = view.within_ly;
                self.carrier_target_within_ly = view.target_within_ly;
                self.carrier = Some(carrier);
                self.carrier_hop = view.hop;
                self.carrier_path = view.pos.into_iter().chain(view.path.iter().map(|s| s.pos)).collect();
                self.carrier_stops = view.path;
                self.ask_market(view.pos);
                self.show_carrier();
                self.set_carrier_jump();
            }
            Then::CarrierDestination => {
                if let Some(Answer::Text(Some(destination))) = r.remove("carrier_destination") {
                    self.set_carrier_target(destination);
                }
                self.refresh_carrier();
            }
            Then::Sectors => {
                if let Some(Answer::Regions(rows)) = r.remove("sector_expected") {
                    main_window::show_sectors(rows);
                }
            }
            Then::RegionSectors { region_id } => {
                if let Some(Answer::RegionSectors(rows, galaxy)) = r.remove("region_sectors") {
                    main_window::show_region_sectors(region_id, rows, galaxy);
                }
            }
            Then::Outcomes => self.took_outcomes(r),
            Then::Exobio => self.took_exobio(r),
            Then::SectorNames => {
                if let Some(Answer::Names(names)) = r.remove("sector_names") {
                    main_window::show_sector_names(names);
                }
            }
            Then::SectorCells => {
                if let Some(Answer::Cells(cells)) = r.remove("sector_cells") {
                    main_window::show_sector_cells(cells);
                }
            }
            Then::SectorView { sector, locate } => match r.remove("sector_view") {
                Some(Answer::Sector(Some(view))) => main_window::show_sector_view(*view, locate),
                _ => say!("{sector}: no such sector in the model"),
            },
            Then::MapGrid => {
                if let Some(Answer::Map(grid)) = r.remove("map_grid") {
                    let _p = self.timing.phase("map_grid");
                    main_window::show_map_grid(*grid);
                }
            }
            Then::MapConfirmed => {
                if let Some(Answer::Points(kinds, pts)) = r.remove("map_confirmed") {
                    main_window::show_map_confirmed(kinds, pts);
                }
            }
            Then::ConfirmedKind => {
                if let Some(rows) = take_rows(&mut r, "confirmed_kind") {
                    main_window::show_confirmed_kind(rows);
                }
            }
            Then::Colony => {
                if let Some(Answer::Colony(colony)) = r.remove("colony_distances") {
                    self.colony = colony;
                }
            }
            Then::Terrain => {
                if let Some(Answer::Terrain(terrain)) = r.remove("terrain_hints") {
                    self.terrain = terrain;
                    self.update_surface();
                }
            }
            Then::Geology => {
                if let Some(Answer::Geology(geology)) = r.remove("geology_entries") {
                    self.geology = geology;
                    self.update_surface();
                }
            }
            Then::GreenGiants => {
                if let Some(Answer::GreenGiants(giants)) = r.remove("green_giants") {
                    main_window::show_green_giants(giants);
                }
            }
            Then::MapCarriers => {
                if let Some(Answer::Points(callsigns, pts)) = r.remove("map_carriers") {
                    self.carriers.know_parked(callsigns);
                    if let Some(pos) = self.pos {
                        self.carriers.request(pos);
                    }
                    main_window::show_map_carriers(CarrierMark::Parked, &pts);
                    self.mini_carriers = pts;
                    self.redraw();
                }
            }
            Then::MapStations => {
                if let Some(Answer::Points(pads, pts)) = r.remove("map_stations") {
                    self.mini_stations = pts.into_iter().zip(pads.iter().map(|p| p == "large")).collect();
                    main_window::show_map_stations(&self.mini_stations);
                    self.redraw();
                }
            }
            Then::Stats => {
                if let Some(Answer::Stats(stats)) = r.remove("stats") {
                    main_window::show_stats(*stats);
                }
            }
            Then::Unsold => {
                if let Some(Answer::Unsold(unsold)) = r.remove("unsold") {
                    if self.unsold.as_ref() != Some(&unsold) {
                        main_window::show_unsold(&unsold);
                        self.unsold = Some(unsold);
                        self.redraw();
                    }
                }
            }
            Then::ExobioCodex => {
                if let Some(Answer::ExobioCodex(regions)) = r.remove("exobio_codex") {
                    main_window::show_exobio_codex(regions);
                }
            }
            Then::CodexKinds(catalogue) => {
                if let Some(Answer::CodexKinds(regions)) = r.remove("codex_kinds") {
                    main_window::show_codex_kinds(catalogue, regions);
                }
            }
            Then::CodexSites(catalogue, region) => {
                if let Some(Answer::CodexSites(sites)) = r.remove("codex_sites") {
                    main_window::show_codex_sites(catalogue, region, sites);
                }
            }
        }
    }

    fn on_position(&mut self, event: &Value, record: bool) {
        let p = journal::position_of(event);
        let Some(system) = p.system else { return };
        self.system = Some(system.clone());
        let moved = p.xyz.is_some() && p.xyz != self.pos;
        if moved {
            self.pos = p.xyz;
            self.show_ship();
        }
        if record {
            self.advance_route(&system);
            self.advance_follow(&system);
            self.advance_tour(&system);
        }
        if moved && self.tour.is_some() {
            self.show_tour();
        }
        self.solve_chains();
        if record {
            let asks = vec![
                Ask::RecordArrival { system: system.clone(), ts: p.timestamp.clone() },
                Ask::OutcomeVisit { system: system.clone(), ts: p.timestamp },
                Ask::Outcomes,
            ];
            self.ask(asks, Then::Arrived, true, None);
        }
        self.ask_exobio_nearby();
        let parsed = names::sector_of(&system);
        self.crafted = parsed.is_none();
        let sector = parsed.unwrap_or_else(|| names::CRAFTED_SECTOR.to_string());
        if Some(&sector) != self.sector.as_ref() || moved {
            self.sector = Some(sector);
            self.refresh(true);
            self.ask_system_map();
        }
    }

    fn nearest_per_kind(rows: &[Row]) -> Vec<Row> {
        let mut seen = HashSet::new();
        rows.iter().filter(|r| seen.insert(r.type_label.clone())).cloned().collect()
    }

    fn letter_labelled(mut row: Row) -> Row {
        if let (Some(abbr), Some(class)) = (row.type_label.as_deref(), row.star_class.as_deref())
            && let Some(label) = kinds::letter_label(abbr, class)
        {
            row.type_label = Some(label);
        }
        row
    }

    fn dress_nearest(&self, mut rows: Vec<Row>) -> Vec<Row> {
        for row in &mut rows {
            if matches!(row.grp(), ROW_CARRIER | ROW_SERVICE) && self.system.is_some() && row.system == self.system {
                row.arrived_text = row.wide_text.clone();
            }
        }
        rows
    }

    fn boosted_range(&self) -> f64 {
        match self.jump_range {
            Some(r) if r != 0.0 => r * ship::neutron_boost(self.loadout.as_ref()),
            _ => BOOSTED_LY,
        }
    }

    fn chain_stale(&self, label: &str, dest: &str) -> bool {
        let Some(chain) = self.chains.get(label) else { return true };
        if chain.dest != dest {
            return true;
        }
        if (chain.range - self.boosted_range()).abs() > 1.0 {
            return true;
        }
        let Some(pos) = self.pos else { return false };
        let reach = self.boosted_range() * CHAIN_SLACK;
        !chain.hops.iter().any(|h| dist(&pos, &hop_xyz(h)) <= reach)
    }

    fn solve_chains(&mut self) {
        let Some(pos) = self.pos else { return };
        for (label, (dest, xyz)) in self.dests.clone() {
            if self.solving.contains(&label) || !self.chain_stale(&label, &dest) {
                continue;
            }
            if Some(&dest) == self.system.as_ref() {
                self.chains.remove(&label);
                continue;
            }
            let rng = self.boosted_range();
            if self.unsolvable.get(&label) == Some(&(dest.clone(), rng.round() as i64)) {
                continue;
            }
            self.solving.insert(label.clone());
            let here = self.system.clone().unwrap_or_else(|| "here".into());
            let key = format!("solve:{label}");
            self.ask(
                vec![Ask::SolveRoute { origin: pos, dest: xyz, jump_ly: rng, names: (here, dest.clone()) }],
                Then::Solved { label, dest, rng },
                false,
                Some(&key),
            );
        }
    }

    fn solved(&mut self, mut r: Results, label: String, dest: String, rng: f64) {
        self.solving.remove(&label);
        let hops = match r.remove("solve_route") {
            Some(Answer::Chain(Some(h))) if !h.is_empty() => h,
            _ => {
                self.note(
                    &format!(
                        "no neutron chain to {dest} at {} Ly boosted -- not retried until the ship or the \
                         destination changes",
                        light_years(rng)
                    ),
                );
                self.chains.remove(&label);
                self.unsolvable.insert(label, (dest, rng.round() as i64));
                return;
            }
        };
        self.unsolvable.remove(&label);
        let jumps = hops.len() - 1;
        self.chains.insert(label.clone(), Chain { hops, range: rng, dest: dest.clone() });
        self.note(&format!("{label}: {jumps} jump(s) to {dest} at {} Ly boosted", light_years(rng)));
        self.refresh(false);
    }

    fn route_rows(&self) -> Vec<Row> {
        let mut rows = Vec::new();
        for (label, chain) in &self.chains {
            if !self.dests.contains_key(label) {
                continue;
            }
            let Some(target) = self.chain_target(&chain.hops) else { continue };
            let Some(end) = chain.hops.last() else { continue };
            let following = self.follow.as_ref().is_some_and(|f| &f.label == label);
            rows.push(Row {
                system: Some(target.system.clone()),
                type_label: Some(label.clone()),
                dist_ly: self.pos.map(|p| dist(&p, &hop_xyz(end))),
                row_grp: Some(ROW_ROUTE),
                detail: Some(format!("{}{}", if following { "following " } else { "" }, chain.dest)),
                x: Some(target.x),
                y: Some(target.y),
                z: Some(target.z),
                route: Some(label.clone()),
                ..Row::default()
            });
        }
        rows
    }

    fn hops_left(hops: &[ChainHop], hop: i64) -> i64 {
        ((hops.len() as i64 - 1) - hop).abs() + 1
    }

    fn chain_target<'a>(&self, hops: &'a [ChainHop]) -> Option<&'a ChainHop> {
        let Some(pos) = self.pos else { return hops.first() };
        let goal = hop_xyz(hops.last()?);
        let here = dist(&pos, &goal);
        let ahead: Vec<&ChainHop> = hops.iter().filter(|h| dist(&hop_xyz(h), &goal) < here).collect();
        if ahead.is_empty() {
            return None;
        }
        let reach = self.boosted_range();
        let away = |h: &&ChainHop| dist(&pos, &hop_xyz(h));
        let near: Vec<&ChainHop> = ahead.iter().copied().filter(|h| away(h) <= reach).collect();
        let pool = if near.is_empty() { ahead } else { near };
        pool.into_iter().fold(None, |best: Option<&ChainHop>, h| match best {
            Some(b) if away(&b) <= away(&h) => Some(b),
            _ => Some(h),
        })
    }

    fn follow_route(&mut self, row: &Row) {
        let Some(label) = row.route.clone() else { return };
        let next = row.system.clone().unwrap_or_default();
        let dest = self.chain_dest(&label);
        self.follow = Some(Follow { label });
        self.note(&format!("following the chain to {dest} -- next {next}. Copy any other row to stop."));
    }

    fn chain_dest(&self, label: &str) -> String {
        self.chains.get(label).map_or_else(|| label.to_string(), |c| c.dest.clone())
    }

    fn advance_follow(&mut self, system: &str) -> bool {
        let Some(follow) = &self.follow else { return false };
        let Some(chain) = self.chains.get(&follow.label) else { return false };
        let Some(at) = chain.hops.iter().find(|h| h.system == system) else { return false };
        let at_hop = at.hop;
        let Some(nxt) = chain.hops.iter().find(|h| h.hop == at_hop + 1).cloned() else {
            let dest = chain.dest.clone();
            self.note(&format!("arrived at {dest} -- chain complete"));
            self.follow = None;
            return false;
        };
        let left = Self::hops_left(&chain.hops, nxt.hop);
        if !clipboard::copy(&nxt.system) {
            self.note(&format!("could not reach the clipboard ({})", nxt.system));
            return false;
        }
        self.took_clipboard(&nxt.system);
        self.note(&format!("hop {at_hop} flown -- copied {}, {left} to go", nxt.system));
        true
    }

    fn arrived(&mut self, mut r: Results) {
        if let Some(Answer::Arrival(Some(poi))) = r.remove("record_arrival") {
            self.note(&format!("POI logged here: {poi}"));
        }
        if let Some(Answer::Count(1)) = r.remove("outcome_visit") {
            say!("prediction recorded for this visit; its outcome follows your scans (Settings tab)");
        }
        self.took_outcomes(r);
    }

    fn nearest_confirmed(confirmed: &[Row]) -> String {
        let located: Vec<&Row> = confirmed.iter().filter(|r| r.dist_ly.is_some()).collect();
        let Some(row) = located.into_iter().fold(None, |best: Option<&Row>, r| match best {
            Some(b) if b.dist_ly <= r.dist_ly => Some(b),
            _ => Some(r),
        }) else {
            return if confirmed.is_empty() { "none".into() } else { "distance unknown".into() };
        };
        format!(
            "{} Ly ({})",
            light_years(row.dist_ly.unwrap_or(0.0)),
            row.type_label.clone().unwrap_or_default()
        )
    }

    pub fn note(&mut self, text: &str) {
        say!("{text}");
    }

    fn update_range(&mut self, status: &Status) {
        let range = self.loadout.as_ref().and_then(|l| ship::current_range(l, status).map(|r| (r, r * ship::neutron_boost(Some(l)))));
        let text = range.map(|(jump, boosted)| (format!("{jump:.1} Ly"), format!("{} Ly", light_years(boosted))));
        if text != self.range_text {
            self.range_text = text;
            self.redraw();
        }
    }

    fn update_refuel(&mut self, status: &Status) {
        if self.in_hyperspace() || !status.has(Flag::InMainShip) {
            return;
        }
        let drive = self.loadout.as_ref().and_then(Drive::of);
        let plan = drive.zip(status.fuel.as_ref()).zip(self.system.as_ref()).and_then(|((drive, fuel), here)| {
            refuel::plan(&drive, ship::neutron_boost(self.loadout.as_ref()), fuel.main, status.cargo, &self.route_hops, here)
        });
        if plan == self.refuel {
            return;
        }
        if matches!(plan, Some(Refuel::Here { .. })) {
            self.voice.refuel();
        }
        self.refuel = plan;
        self.redraw();
    }

    fn update_clock(&mut self) {
        let text = local_hh_mm();
        let (visited, rate) = self.reader.session.view(now_secs());
        let pace = (visited.to_string(), format!("{rate:.1}/min"));
        if text != self.clock_text || pace != self.pace {
            self.clock_text = text;
            self.pace = pace;
            self.redraw();
        }
        let now = now_secs();
        let line = self
            .carrier
            .as_ref()
            .filter(|c| c.system.is_some())
            .map_or(String::new(), |c| journal::carrier_state(c, now));
        let role = match &self.carrier {
            None => Role::Carrier,
            Some(c) if c.pending.is_some() => CARRIER_JUMPING,
            Some(c) if journal::carrier_ready(c, now) => CARRIER_READY,
            Some(_) => CARRIER_COOLING,
        };
        if line != self.carrier_state || role != self.carrier_role {
            self.carrier_state = line;
            self.carrier_role = role;
            self.show_carrier();
            self.redraw();
        }
    }

    fn read_asks(&self, moved: bool) -> Vec<Ask> {
        let pos = self.pos;
        let mut asks = vec![Ask::ConfirmedTargets { pos }];
        if moved || self.neutron_rows.is_none() {
            asks.push(Ask::NeutronTargets { pos, limit: NEUTRON_ROWS as i64 });
        }
        if moved || self.poi_rows.is_none() {
            asks.push(Ask::PoiNearest { pos });
        }
        if moved || self.ggg_rows.is_none() {
            asks.push(Ask::GggNearest { pos });
        }
        if moved || self.service_rows.is_none() {
            asks.push(Ask::ServiceNearest { pos });
        }
        asks.push(Ask::AdjacentSectors { pos });
        if moved || self.mini_density.is_none() {
            asks.push(Ask::MinimapDensity { pos });
        }
        asks.push(Ask::MapConfirmed);
        if let Some(sector) = self.sector.clone() {
            asks.push(Ask::TopTargets { sector: sector.clone(), limit: ROWS as i64, pos });
            asks.push(Ask::UnfoundTargets { sector: sector.clone(), limit: UNFOUND_ROWS, pos });
            asks.push(Ask::RegionTotals { sector: sector.clone(), pos });
            asks.push(Ask::SectorSummary { sector });
        }
        asks
    }

    fn rebound(&mut self, rebound: hotkeys::Rebound) {
        match rebound {
            hotkeys::Rebound::Cancelled(action) => {
                say!("hotkeys: kept {} for {}", hotkeys::binding(action), hotkeys::description(action));
            }
            hotkeys::Rebound::Set { action, chord, swapped } => {
                say!("hotkeys: {chord} -> {}", hotkeys::description(action));
                if let Some(other) = swapped {
                    say!("hotkeys: {} -> {} (it was {chord})", hotkeys::binding(other), hotkeys::description(other));
                }
                self.ask(vec![Ask::SetSettings { pairs: hotkeys::binding_settings() }], Then::Saved, true, None);
                self.redraw();
            }
        }
        main_window::refresh_settings();
    }

    fn took_outcomes(&mut self, mut r: Results) {
        if let Some(Answer::Outcomes(rows)) = r.remove("outcomes") {
            main_window::show_outcomes(rows);
        }
    }

    fn set_carrier_target(&mut self, target: String) {
        if self.carrier_target.as_ref() != Some(&target) {
            self.carrier_target_pos = None;
            self.locate.ask(&target);
        }
        self.carrier_target = Some(target);
    }

    fn took_located(&mut self) {
        for (name, got) in self.locate.take() {
            if self.carrier_target.as_ref() != Some(&name) {
                continue;
            }
            match got {
                Ok(Some(pos)) => {
                    self.carrier_target_pos = Some(pos);
                    self.refresh_carrier();
                }
                Ok(None) => say!("carrier destination {name}: EDSM does not know it, so only a system in the local data can be routed to"),
                Err(e) => say!("carrier destination {name}: EDSM lookup failed: {e}"),
            }
        }
    }

    fn publish(&self, events: &[Value]) {
        let chosen = prefs::get();
        for e in events {
            if chosen.publish_edsm && journal::SALE_EVENTS.contains(&journal::event_name(e)) {
                let systems = crate::publish::sold_systems(e);
                if !systems.is_empty() {
                    say!("EDSM: {} system(s) sold at Universal Cartographics, checking which you discovered", systems.len());
                    self.publisher.sold(systems);
                }
            }
            if chosen.publish_neutrons && crate::publish::is_neutron_scan(e) {
                self.publisher.neutron(e.clone());
            }
        }
    }

    fn refresh_carrier(&mut self) {
        let carrier = journal::read_carrier(&self.args.journal_dir, now_secs());
        let Some(system) = carrier.system.clone() else {
            self.carrier = Some(carrier);
            self.carrier_hop = None;
            self.show_carrier();
            return;
        };
        self.ask(
            vec![Ask::CarrierView {
                system,
                system_id: carrier.address,
                pos: carrier.pos,
                target: self.carrier_target.clone(),
                target_pos: self.carrier_target_pos,
                burned: carrier.burned.clone(),
            }],
            Then::CarrierView { carrier },
            false,
            Some("carrier_view"),
        );
    }

    fn set_carrier_jump(&mut self) {
        let stops = if self.carrier_target.is_some() { &self.carrier_stops[..] } else { &[] };
        let shown = (0..stops.len().min(CARRIER_STOPS)).chain((stops.len() > CARRIER_STOPS).then(|| stops.len() - 1));
        let rows: Vec<Row> = shown
            .map(|i| Row {
                system: Some(stops[i].system.clone()),
                type_label: Some(if i == 0 { "Next".to_string() } else { format!("Jump {}", i + 1) }),
                dist_ly: Some(stops[i].jump_ly),
                row_grp: Some(ROW_CARRIER),
                ..Row::default()
            })
            .collect();
        self.tables[CARR].show(rows.clone());
        self.rows[CARR] = rows;
        self.place_cursor(false);
        self.redraw();
    }

    fn ask_market(&mut self, pos: Option<[f64; 3]>) {
        let Some(pos) = pos else { return };
        if self.market_asked == Some(pos) {
            return;
        }
        self.market_asked = Some(pos);
        self.market.request(pos);
        main_window::show_tritium(Quotes::all(Tritium::Searching));
    }

    fn show_carrier(&self) {
        let sections = match &self.carrier {
            Some(c) => self.carrier_sections(c, self.carrier_target.as_deref(), self.carrier_hop.clone()),
            None => Vec::new(),
        };
        main_window::show_carrier(sections, self.carrier.as_ref().and_then(|c| c.used_t.zip(c.fuel)));
    }

    fn carrier_sections(&self, c: &journal::Carrier, target: Option<&str>, hop: Option<CarrierHop>) -> Vec<Section> {
        let section = |heading: &str, fields: Vec<Field>| Section { heading: heading.to_string(), fields };
        let Some(system) = c.system.clone() else {
            return vec![section("Carrier", vec![Field::text("Status", "no CarrierLocation in the recent journals")])];
        };
        let name = match (&c.name, &c.callsign) {
            (Some(n), Some(cs)) => format!("{n}  \u{00B7}  {cs}"),
            (n, cs) => n.clone().or(cs.clone()).unwrap_or_else(|| "unnamed".into()),
        };
        let from_ship = c.pos.zip(self.pos).map(|(a, b)| crate::route::dist(&a, &b));
        let tank = c.fuel.map_or(("unknown".to_string(), crate::theme::TABLE_TEXT), |f| tons_cell(Some((f, f))));
        let mut fields = vec![Field::text("Name", name), Field::system("Location", system).with(ly_cell(from_ship), tank)];
        match (c.pos, self.carrier_within_ly) {
            (None, _) => fields.push(Field::text("Position", "unknown: no coordinates for this system")),
            (Some(_), Some(within)) => fields.push(Field::text(
                "Position",
                format!("estimated from its address, within {} Ly: nobody has reported this system", light_years(within)),
            )),
            _ => {}
        }
        fields.push(Field::text("Status", journal::carrier_phase(c, now_secs())));
        fields.push(Field::text(
            "Tank",
            match (c.fuel_read, &c.fuel_read_at) {
                (Some(read), Some(at)) if c.burned_t > 0 => format!(
                    "{read} t read {}, less about {} t for {} jump{} since",
                    at.replace('T', " ").trim_end_matches('Z'),
                    c.burned_t,
                    c.burned.len(),
                    if c.burned.len() == 1 { "" } else { "s" },
                ),
                (_, Some(at)) => format!("read {}", at.replace('T', " ").trim_end_matches('Z')),
                _ => "open carrier management to log it".to_string(),
            },
        ));
        let mut sections = vec![section("Carrier", fields)];
        let Some(target) = target else {
            sections.push(section("Destination", vec![Field::text("Status", "paste a system above and press Plot carrier route, or pick a Tritium station below")]));
            return sections;
        };
        let Some(hop) = hop else {
            let status = if c.pos.is_some() { "no coordinates for this system" } else { "waiting for the carrier's position" };
            sections.push(section("Destination", vec![Field::system("System", target), Field::text("Status", status)]));
            return sections;
        };
        let to_target = c.pos.map(|p| crate::route::dist(&p, &hop.target_pos));
        let route_fuel = c.used_t.zip(c.fuel).map(|(u, f)| (journal::route_tritium(self.carrier_stops.iter().map(|s| s.jump_ly), u, f), f));
        let route_cell = if hop.next.is_some() { tons_cell(route_fuel) } else { (String::new(), crate::theme::TABLE_TEXT) };
        let mut destination = vec![Field::system("System", target).with(ly_cell(to_target), route_cell)];
        if let Some(within) = self.carrier_target_within_ly {
            destination.push(Field::text(
                "Position",
                format!("estimated from its name, within {} Ly: neither the local data nor EDSM has it", light_years(within)),
            ));
        }
        let Some((CarrierStop { system: next, jump_ly: jump, .. }, left)) = hop.next else {
            sections.push(section("Destination", destination));
            sections.push(section(
                "Next jump",
                vec![Field::text("Status", format!("no known system within {} Ly gets closer", light_years(database::CARRIER_RANGE_LY)))],
            ));
            return sections;
        };
        let stops = &self.carrier_stops;
        let arrives = stops.last().is_some_and(|s| s.system == target);
        let route_ly: f64 = stops.iter().map(|s| s.jump_ly).sum();
        destination.push(Field::text(
            "Jumps",
            format!(
                "{}{}  \u{00B7}  {} Ly",
                if arrives { "" } else { "at least " },
                stops.len(),
                light_years(route_ly)
            ),
        ));
        sections.push(section("Destination", destination));
        let fuel = c.used_t.zip(c.fuel).map(|(u, f)| (journal::carrier_tritium(jump, u, f), f));
        let then = if left < database::CARRIER_ARRIVED_LY { "arrives at the destination".to_string() } else { format!("{} Ly left to the destination", light_years(left)) };
        sections.push(section(
            "Next jump",
            vec![
                Field::system("System", next).with(ly_cell(Some(jump)), tons_cell(fuel)),
                Field::text("Then", then),
            ],
        ));
        sections
    }

    fn ask_confirmed_kind(&mut self) {
        let (region, sector) = self.confirmed_scope.clone();
        let ask = Ask::ConfirmedKind { pos: self.pos, kind: self.confirmed_kind, region, sector, limit: CONFIRMED_KIND_ROWS };
        self.ask(vec![ask], Then::ConfirmedKind, false, Some("confirmed_kind"));
    }

    fn show_ship(&self) {
        if let Some(pos) = self.pos {
            main_window::show_ship(pos);
        }
    }

    pub fn refresh(&mut self, moved: bool) {
        if moved {
            self.ask_confirmed_kind();
        }
        if let Some(pos) = self.pos
            && (moved || self.carrier_asked.is_none()) {
                self.carrier_asked = Some(pos);
                self.carriers.request(pos);
            }
        let moved = moved || self.painted_pos != self.pos;
        let sector = self.sector.clone();
        let asks = self.read_asks(moved);
        self.ask(asks, Then::Paint { sector, pos: self.pos, moved }, false, Some("refresh"));
    }

    fn paint_from(&mut self, mut r: Results, sector: Option<String>) {
        if sector != self.sector {
            return;
        }
        if let Some(rows) = take_rows(&mut r, "neutron_targets") {
            self.neutron_rows = Some(rows);
        }
        if let Some(rows) = take_rows(&mut r, "poi_nearest") {
            self.poi_rows = Some(rows);
        }
        if let Some(rows) = take_rows(&mut r, "ggg_nearest") {
            self.ggg_rows = Some(rows);
        }
        if let Some(rows) = take_rows(&mut r, "service_nearest") {
            self.service_rows = Some(rows);
        }
        let services = self.service_rows.clone().unwrap_or_default();
        let ggg = self.ggg_rows.clone().unwrap_or_default();
        let pois = self.poi_rows.clone().unwrap_or_default();
        let by_letter = take_rows(&mut r, "confirmed_targets").unwrap_or_default();
        let confirmed = Self::nearest_per_kind(&by_letter);
        self.confirmed_rows = confirmed.clone();
        let mut plan_nearest: Vec<Row> = by_letter.into_iter().map(Self::letter_labelled).collect();
        plan_nearest.extend(self.carrier_rows.iter().flatten().cloned().map(nearest::spelled_out));
        plan_nearest.extend(self.neutron_rows.clone().unwrap_or_default());
        plan_nearest.extend(ggg.iter().cloned());
        plan_nearest.extend(services.iter().chain(&pois).cloned().map(nearest::spelled_out));
        let plan_nearest = nearest::grouped(plan_nearest);
        self.tables[PLAN_NEAR].show(plan_nearest.clone());
        self.rows[PLAN_NEAR] = plan_nearest;
        let mut nearest = confirmed.clone();
        nearest.extend(self.carrier_rows.clone().unwrap_or_default());
        let plotted = self.plot_on_row(&mut nearest);
        match (&self.route, plotted) {
            (Some(route), false) => nearest.extend(route.iter().take(NEUTRON_ROWS).map(|r| self.next_hop_row(r.clone()))),
            _ => nearest.extend(self.neutron_rows.clone().unwrap_or_default()),
        }
        nearest.extend(pois);
        nearest.extend(ggg);
        nearest.extend(services);
        nearest.extend(self.route_rows());
        let mut nearest = self.dress_nearest(nearest);
        nearest.sort_by(|a, b| a.dist_ly.unwrap_or(f64::INFINITY).total_cmp(&b.dist_ly.unwrap_or(f64::INFINITY)));
        let carriers = nearest::carriers(&nearest);
        if carriers != self.nearest_carriers {
            main_window::show_map_carriers(CarrierMark::Nearest, &carriers);
            self.nearest_carriers = carriers;
        }
        let nearest = nearest::grouped(nearest);
        let adjacent = take_rows(&mut r, "adjacent_sectors").unwrap_or_default();
        if let Some(Answer::Density(d)) = r.remove("minimap_density") {
            self.mini_density = d.map(|b| *b);
        }
        if let Some(Answer::Points(kinds, pts)) = r.remove("map_confirmed") {
            let mut dots: Vec<(String, [f64; 3])> = kinds.into_iter().zip(pts).collect();
            dots.sort_by_key(|(kind, _)| theme::dot_rank(kind));
            self.mini_confirmed = dots;
        }
        let targets = take_rows(&mut r, "top_targets").unwrap_or_default();
        let unfound = take_rows(&mut r, "unfound_targets").unwrap_or_default();
        let region = take_rows(&mut r, "region_totals").unwrap_or_default();
        let summary = match r.remove("sector_summary") {
            Some(Answer::Summary(s)) => s,
            _ => [0; 3],
        };
        let _p = self.timing.phase("paint");
        self.paint(confirmed, nearest, adjacent, targets, unfound, region, summary);
    }

    #[allow(clippy::too_many_arguments)]
    fn paint(
        &mut self,
        confirmed: Vec<Row>,
        nearest: Vec<Row>,
        adjacent: Vec<Row>,
        targets: Vec<Row>,
        unfound: Vec<Row>,
        region: Vec<Row>,
        summary: [i64; 3],
    ) {
        {
            let _p = self.timing.phase("p_nearest");
            self.tables[NEAR].show(nearest.clone());
        }
        if trace::enabled() {
            crate::trace!("adjacent", n = adjacent.len());
            for (i, a) in adjacent.iter().enumerate() {
                crate::trace!(
                    format!("adjacent[{i}]"),
                    system = a.system.clone(),
                    type_label = a.type_label.clone(),
                    copy_text = a.copy_text.clone(),
                    p_bh = a.p[0]
                );
            }
        }
        self.rows[NEAR] = nearest;

        if self.sector.is_none() {
            self.rows[SECT] = Vec::new();
            {
                let _p = self.timing.phase("p_cursor");
                self.place_cursor(false);
            }
            self.tables[SECT].blank();
            self.note("waiting for a position from the journal");
            self.redraw();
            return;
        }
        {
            let _p = self.timing.phase("p_sector");
            let rows = adjacent;
            let mut shown = rows.clone();
            shown.extend(region.into_iter().filter(|r| r.grp() == ROW_REGION));
            self.tables[SECT].show(shown);
            self.rows[SECT] = rows;
        }
        {
            let _p = self.timing.phase("p_cursor");
            self.place_cursor(false);
        }
        let [total, visited, settled] = summary;
        let sector = self.sector.clone().unwrap_or_default();
        if self.crafted {
            let system = self.system.clone().unwrap_or_default();
            self.note(
                &format!(
                    "{system} is hand-named -- no procedural sector. Showing the 'crafted' sentinel, which \
                     collects EVERY hand-named system in the galaxy, so these totals and distances are \
                     galaxy-wide."
                ),
            );
        } else if targets.is_empty() {
            let mut why = if total == 0 {
                format!("no predicted systems in {sector}")
            } else {
                let parts: Vec<String> = [
                    (visited != 0).then(|| format!("{} visited", thousands_i(visited))),
                    (settled != 0).then(|| format!("{} already classed", thousands_i(settled))),
                ]
                .into_iter()
                .flatten()
                .collect();
                if parts.is_empty() {
                    format!(
                        "the {} predicted system(s) in {sector} are all confirmed or marked wrong",
                        thousands_i(total)
                    )
                } else {
                    format!("all {} predicted system(s) in {sector} settled -- {}", thousands_i(total), parts.join(" and "))
                }
            };
            if !unfound.is_empty() {
                why += &format!(
                    " -- but {} catalogued star(s) should be here and cannot be found by name",
                    unfound.len()
                );
            }
            self.note(&why);
        } else {
            let spread: HashSet<(Option<u64>, Option<u64>)> =
                targets.iter().map(|t| (t.p[0].map(f64::to_bits), t.p[1].map(f64::to_bits))).collect();
            self.note(
                &format!(
                    "{sector}: {} predicted, {} visited, {} already classed  |  {} distinct \
                     BH/WR rate(s) in the top {}  |  nearest confirmed: {}",
                    thousands_i(total),
                    thousands_i(visited),
                    thousands_i(settled),
                    spread.len(),
                    targets.len(),
                    Self::nearest_confirmed(&confirmed)
                ),
            );
        }
        self.redraw();
    }


    fn targeted_class(&self, status: &Status) -> Option<String> {
        let (name, star_class) = self.next_jump.as_ref()?;
        if status.destination.as_deref() != Some(name.as_str()) || Some(name) == self.system.as_ref() {
            return None;
        }
        star_class.clone()
    }

    fn filled(&self) -> Vec<usize> {
        CYCLE
            .into_iter()
            .filter(|&i| (i != NEAR) == self.planning)
            .filter(|&i| self.rows[i].iter().any(Row::selectable))
            .collect()
    }

    fn mark_of(index: usize, row: &Row) -> Option<String> {
        if index == SECT { row.system.clone() } else { row.target().map(String::from) }
    }

    fn set_planning(&mut self, planning: bool) {
        if planning == self.planning {
            return;
        }
        self.remember();
        self.planning = planning;
        if planning {
            self.flight_active = self.active;
            self.active = SECT;
            self.cursor = self.recall(SECT);
        } else {
            self.active = self.flight_active;
            self.cursor = self.recall(self.active);
        }
        self.place_cursor(false);
        self.redraw();
    }

    fn place_cursor(&mut self, copy: bool) {
        let live = self.filled();
        if live.is_empty() {
            for t in &mut self.tables {
                t.set_selected(None);
            }
            return;
        }
        if !live.contains(&self.active) {
            self.active = live[0];
        }
        let rows = &self.rows[self.active];
        if !copy
            && self.copied_in == Some(self.active)
            && let Some(copied) = &self.copied
                && let Some(at) = rows.iter().position(|r| r.target() == Some(copied.as_str())) {
                    self.cursor = at;
                }
        self.cursor = self.cursor.min(rows.len().saturating_sub(1));
        if let Some(at) = Self::selectable_from(rows, self.cursor, 1) {
            self.cursor = at;
        }
        for (i, t) in self.tables.iter_mut().enumerate() {
            t.set_selected((i == self.active).then_some(self.cursor));
        }
        let now = self.rows[self.active].get(self.cursor).and_then(|r| r.target()).map(String::from);
        if copy || (self.copied_in == Some(self.active) && now != self.copied) {
            self.copy_selected();
        }
        self.flash_copied();
    }

    fn remember(&mut self) {
        if let Some(t) = self.rows[self.active].get(self.cursor).and_then(|r| Self::mark_of(self.active, r)) {
            self.marks.insert(self.active, t);
        }
    }

    fn recall(&self, index: usize) -> usize {
        let rows = &self.rows[index];
        let marked = self.marks.get(&index).and_then(|m| rows.iter().position(|r| Self::mark_of(index, r).as_ref() == Some(m)));
        let here = (index == SECT).then(|| rows.iter().position(|r| r.cube == Some([0; 3]))).flatten();
        marked.or(here).unwrap_or(0)
    }

    fn move_cursor(&mut self, action: Action) {
        let live = self.filled();
        if live.is_empty() {
            self.note("nothing to select yet");
            return;
        }
        match action {
            Action::NextTable | Action::PrevTable => {
                let step: isize = if action == Action::NextTable { 1 } else { -1 };
                let nxt = match live.iter().position(|&i| i == self.active) {
                    Some(at) => live[(at as isize + step).rem_euclid(live.len() as isize) as usize],
                    None => live[0],
                };
                self.remember();
                self.active = nxt;
                self.cursor = self.recall(nxt);
            }
            _ => {
                let rows = &self.rows[self.active];
                let n = rows.len().max(1) as isize;
                let step: isize = if action == Action::NextRow { 1 } else { -1 };
                let from = (self.cursor as isize + step).rem_euclid(n) as usize;
                self.cursor = Self::selectable_from(rows, from, step).unwrap_or(from);
            }
        }
        self.place_cursor(true);
        self.redraw();
    }

    fn selectable_from(rows: &[Row], from: usize, step: isize) -> Option<usize> {
        let n = rows.len() as isize;
        (0..n).map(|k| (from as isize + k * step).rem_euclid(n) as usize).find(|&i| rows[i].selectable())
    }

    fn mark_wrong(&mut self) {
        let name = Self::table_name(self.active);
        let Some(row) = self.rows[self.active].get(self.cursor).cloned() else {
            self.note("nothing selected to mark");
            return;
        };
        let Some(source) = wrong_source(row.grp()).filter(|_| row.names_a_system()) else {
            self.note(&format!("{name} {} is not a prediction -- SHIFT+BACKSPACE only retires a guess", self.cursor + 1));
            return;
        };
        let system = row.target().unwrap_or_default().to_string();
        let offered_under = if row.grp() == ROW_SECTOR { row.system.clone() } else { self.sector.clone() };
        self.advance_clipboard(&HashSet::from([system.clone()]), &RETIRED_BY_WRONG);
        let sector = self.sector.clone();
        let mut asks = vec![Ask::MarkWrong { system: system.clone(), source: source.into(), sector: offered_under }];
        asks.extend(self.read_asks(false));
        self.ask(asks, Then::Marked { system, sector }, true, None);
    }

    fn copy_selected(&mut self) {
        let name = Self::table_name(self.active);
        let Some(row) = self.rows[self.active].get(self.cursor).cloned() else { return };
        let text = row.target().unwrap_or_default().to_string();
        let shown = row.system.clone().unwrap_or_default();
        let what = if text == shown { text.clone() } else { format!("{text}  (best in {shown})") };
        let ok = {
            let _p = self.timing.phase("p_clipboard");
            clipboard::copy(&text)
        };
        crate::trace!("copy", table = name, at = self.cursor, shown = shown.clone(), copied = text.clone(), ok = ok);
        if !ok {
            self.note(&format!("could not reach the clipboard ({what})"));
            return;
        }
        self.took_clipboard(&text);
        if row.route.is_some() {
            self.follow_route(&row);
        } else {
            if let Some(f) = self.follow.take() {
                let dest = self.chain_dest(&f.label);
                self.note(&format!("stopped following {dest}"));
            }
            self.note(&format!("{name} {}: copied {what}", self.cursor + 1));
        }
    }

    fn advance_clipboard(&mut self, gone: &HashSet<String>, removable: &[i64]) -> bool {
        if self.copied.is_none() || gone.is_empty() {
            return false;
        }
        if !self.filled().contains(&self.active) {
            return false;
        }
        let name = Self::table_name(self.active);
        let rows = &self.rows[self.active];
        let Some(row) = rows.get(self.cursor) else { return false };
        let offers = row.target().unwrap_or_default().to_string();
        let answered = gone.contains(&offers);
        crate::trace!(
            "advance",
            offers = offers.clone(),
            answered = answered,
            grp = row.row_grp,
            removable = removable.contains(&row.grp()),
            cached = row.candidates.len()
        );
        if !answered || !removable.contains(&row.grp()) {
            return false;
        }
        let nxt = self.successor(gone, removable);
        crate::trace!("advance-to", next = nxt.clone(), clipboard = self.copied.clone());
        let Some(nxt) = nxt.filter(|n| Some(n) != self.copied.as_ref()) else { return false };
        if !clipboard::copy(&nxt) {
            return false;
        }
        self.took_clipboard(&nxt);
        self.note(&format!("{name} {}: answered -- copied {nxt}", self.cursor + 1));
        true
    }

    fn start_planning(&mut self, dest: &str) {
        let title = format!("Plotting a neutron route to {dest}");
        self.route_popup = Some((RoutePopup { title, rows: Vec::new(), neutron: Some(true) }, Instant::now() + ROUTE_PLAN_MAX));
        if !self.route_planning {
            self.popup.start_timer(PLAN_TIMER, theme::NEUTRON_PLAN_BLINK_MS);
            self.route_planning = true;
        }
        self.redraw();
    }

    fn end_planning(&mut self, result: Option<String>) {
        if !self.route_planning {
            return;
        }
        self.popup.stop_timer(PLAN_TIMER);
        self.route_planning = false;
        self.route_popup = result.map(|title| (RoutePopup { title, rows: Vec::new(), neutron: Some(true) }, Instant::now() + ROUTE_POPUP));
        self.redraw();
    }

    pub fn step_plan(&mut self) {
        let blinking = self.route_planning && self.route_popup.as_mut().is_some_and(|(p, _)| {
            p.neutron = p.neutron.map(|lit| !lit);
            p.neutron.is_some()
        });
        if !blinking {
            self.popup.stop_timer(PLAN_TIMER);
            self.route_planning = false;
            return;
        }
        let scene = scene!(self);
        self.popup.refresh(&scene);
    }

    fn assert_alias(&mut self) {
        let key = hotkeys::key_label(&hotkeys::binding(Action::AliasRouted));
        let Some(dest) = &self.plotted else {
            self.note(&format!("no route plotted -- {key} states that the selected row IS the destination of the route now up"));
            return;
        };
        let name = Self::table_name(self.active);
        let Some(row) = self.rows[self.active].get(self.cursor).cloned() else {
            self.note("nothing selected to alias");
            return;
        };
        if !ALIAS_SOURCE.contains(&row.grp()) || !row.names_a_system() {
            self.note(&format!("{name} {} is not a guess -- {key} only renames a prediction or an unfound star", self.cursor + 1));
            return;
        }
        let system = row.target().unwrap_or_default().to_string();
        let canonical = dest.name.clone();
        let (id64, xyz, star_class) = (dest.id64, dest.xyz, dest.star_class.clone());
        if system == canonical {
            self.note(&format!("{system} is already the route's destination -- nothing to alias"));
            return;
        }
        if row.grp() != ROW_UNFOUND && names::boxel_index(&system) != names::boxel_index(&canonical) {
            self.note(&format!("index differs ({system} vs {canonical}) -- recording anyway"));
        }
        crate::trace!("alias", system = system.clone(), canonical = canonical.clone(), id64 = id64);
        let sector = self.sector.clone();
        let mut asks = vec![Ask::RecordAlias {
            system: system.clone(),
            canonical: canonical.clone(),
            id64,
            xyz,
            star_class,
            ts: crate::log::utc_iso_seconds(),
        }];
        asks.extend(self.read_asks(false));
        self.ask(asks, Then::Aliased { system, canonical, sector }, true, None);
    }

    fn trace_cursor(&self, tag: &str, revealed: usize) {
        if !trace::enabled() {
            return;
        }
        let row = self.rows[self.active].get(self.cursor);
        crate::trace!(
            tag,
            table = Self::table_name(self.active),
            at = self.cursor,
            of = self.rows[self.active].len(),
            shown = row.and_then(|r| r.system.clone()),
            offers = row.and_then(|r| r.target().map(String::from)),
            grp = row.and_then(|r| r.row_grp),
            clipboard = self.copied.clone(),
            revealed = revealed
        );
    }

    fn took_clipboard(&mut self, text: &str) {
        self.took_clipboard_in(text, self.active);
    }

    fn took_clipboard_in(&mut self, text: &str, table: usize) {
        self.copied = Some(text.to_string());
        self.copied_in = Some(table);
        self.pending_flash = Some(text.to_string());
        notify::copied(prefs::get().sound);
    }

    fn flash_copied(&mut self) {
        let Some(text) = self.pending_flash.take() else { return };
        for t in &mut self.tables {
            t.flash(std::slice::from_ref(&text), FLASH_COPIED);
        }
    }

    fn successor(&self, gone: &HashSet<String>, removable: &[i64]) -> Option<String> {
        let rows = &self.rows[self.active];
        let cached = &rows[self.cursor].candidates;
        if !cached.is_empty() {
            return cached.iter().find(|c| !gone.contains(*c)).cloned();
        }
        for r in rows[self.cursor + 1..].iter().filter(|r| r.selectable()) {
            let t = r.target().unwrap_or_default();
            if gone.contains(t) && removable.contains(&r.grp()) {
                continue;
            }
            return Some(t.to_string());
        }
        None
    }

    fn dest_of(hops: &[Hop]) -> Option<PlottedDest> {
        let last = hops.last()?;
        Some(PlottedDest {
            name: last.system.clone(),
            id64: last.id64,
            xyz: [last.x, last.y, last.z],
            star_class: last.star_class.clone(),
        })
    }

    fn poll_navroute(&mut self) {
        if let Some(hops) = navroute::read(&self.args.journal_dir, &mut self.navroute_mtime) {
            self.plotted = Self::dest_of(&hops);
            self.route_hops = hops.clone();
            if !hops.is_empty() {
                let note = format!("route plotted: {} hop(s)", hops.len());
                self.record_revealed(hops, Some(note));
            }
        }
    }

    fn chime_worthy(finds: &[(String, String)], fresh: &HashSet<String>, boxel: &HashSet<String>) -> bool {
        let candidates: Vec<&(String, String)> = finds.iter().filter(|(n, _)| fresh.contains(n)).collect();
        if candidates.iter().any(|(_, c)| kinds::is_chime_class(c)) {
            return true;
        }
        candidates.iter().any(|(n, c)| kinds::is_chime_if_predicted(c) && boxel.contains(n))
    }

    fn record_revealed(&mut self, rows: Vec<Hop>, note: Option<String>) {
        if rows.is_empty() {
            return;
        }
        self.trace_cursor("reveal-in", rows.len());
        let answered: HashSet<String> =
            rows.iter().filter(|h| h.star_class.is_some()).map(|h| h.system.clone()).collect();
        self.advance_clipboard(&answered, &SETTLED_BY_CLASS);
        let stamp = crate::log::utc_iso_seconds();
        let finds: Vec<(String, String)> = rows
            .iter()
            .filter_map(|h| {
                let c = kinds::arrival_class(h.star_class.as_deref()?, &h.system);
                kinds::is_rare_class(c).then(|| (h.system.clone(), c.to_string()))
            })
            .collect();
        let maybe: Vec<String> =
            finds.iter().filter(|(_, c)| kinds::is_chime_if_predicted(c)).map(|(n, _)| n.clone()).collect();
        let names: Vec<String> = rows.iter().map(|h| h.system.clone()).filter(|n| !n.is_empty()).collect();
        let mut asks = vec![
            Ask::RecordSeen { rows, ts: Some(stamp) },
            Ask::PromoteConfirmed { only: Only::FromRecordSeen },
        ];
        if !maybe.is_empty() {
            asks.push(Ask::PredictedBoxel { names: maybe });
        }
        if trace::enabled() {
            asks.push(Ask::SettledBy { names });
        }
        asks.extend(self.read_asks(false));
        let sector = self.sector.clone();
        self.ask(asks, Then::Revealed { finds, note, sector }, true, None);
    }

    fn revealed(&mut self, mut r: Results, finds: Vec<(String, String)>, note: Option<String>, sector: Option<String>) {
        let new: HashSet<String> = match r.remove("record_seen") {
            Some(Answer::Names(n)) => n.into_iter().collect(),
            _ => HashSet::new(),
        };
        let promoted = match r.remove("promote_confirmed") {
            Some(Answer::Count(n)) => n,
            _ => 0,
        };
        let settled = match r.remove("settled_by") {
            Some(Answer::Settled(s)) => s,
            _ => Vec::new(),
        };
        crate::trace!(
            "reveal-out",
            new = new.len(),
            promoted = promoted,
            rare = finds.len(),
            settled = settled.len(),
            boxel = settled.iter().filter(|s| !s.is_catalog).count(),
            catalogued = settled.iter().filter(|s| s.is_catalog).count()
        );
        if trace::enabled() {
            crate::trace!("settled", n = settled.len());
            for (i, s) in settled.iter().enumerate() {
                crate::trace!(
                    format!("settled[{i}]"),
                    system = s.system.clone(),
                    sector = s.sector.clone(),
                    is_catalog = s.is_catalog,
                    was_classed = s.was_classed.clone()
                );
            }
        }
        let boxel = match r.remove("predicted_boxel") {
            Some(Answer::NameSet(s)) => s,
            _ => HashSet::new(),
        };
        let worth_hearing = Self::chime_worthy(&finds, &new, &boxel);
        self.paint_from(r, sector);
        if !finds.is_empty() {
            let what: Vec<String> = finds.iter().take(3).map(|(n, c)| format!("{n} [{c}]")).collect();
            let more = if finds.len() > 3 { format!(" (+{})", finds.len() - 3) } else { String::new() };
            self.note(&format!("CONFIRMED {} rare -- {}{more}", finds.len(), what.join(", ")));
            let names: Vec<String> = finds.iter().map(|(n, _)| n.clone()).collect();
            self.tables[NEAR].flash(&names, FLASH_CONFIRM);
            self.redraw();
            if worth_hearing {
                notify::chime(prefs::get().sound);
            }
        } else if let Some(note) = note {
            self.note(&format!("{note}, {} new", new.len()));
        }
    }

    fn toggle_neutron_route(&mut self) {
        if self.route.is_some() {
            self.clear_neutron_route("neutron jump mode OFF");
            return;
        }
        let Some(row) = self.rows[self.active].get(self.cursor).cloned() else {
            self.note("nothing selected to route to");
            return;
        };
        let dest = row.target().unwrap_or_default().to_string();
        let Some(xyz) = row.xyz() else {
            self.note(
                &format!(
                    "no coordinates for {dest} -- SHIFT+N routes from the sector, confirmed, unfound and neutron \
                     tables"
                ),
            );
            return;
        };
        if self.pos.is_none() {
            self.note("no position yet -- cannot plot a route from nowhere");
            return;
        }
        self.plot_neutron_route(dest, xyz);
    }

    fn plot_neutron_route(&mut self, dest: String, dest_xyz: [f64; 3]) {
        if self.jump_range.is_none() {
            self.note("no jump range -- cannot plot without knowing how far you jump");
            return;
        }
        let direct = dist(&self.pos.unwrap(), &dest_xyz);
        if direct > route::MAX_ROUTE_LY {
            self.note(
                &format!(
                    "{dest} is {} Ly away -- neutron routing is capped at {} Ly",
                    light_years(direct),
                    light_years(route::MAX_ROUTE_LY)
                ),
            );
            return;
        }
        self.start_planning(&dest);
        self.route_attempt(dest, dest_xyz, vec![600.0, 2500.0]);
    }

    fn route_attempt(&mut self, dest: String, dest_xyz: [f64; 3], pads: Vec<f64>) {
        let Some(pos) = self.pos else { return };
        let pad = pads[0];
        let rest = pads[1..].to_vec();
        self.ask(
            vec![Ask::NeutronCorridor { start: pos, dest: dest_xyz, pad }],
            Then::Routed { dest, dest_xyz, rest },
            false,
            Some("route"),
        );
    }

    fn routed(&mut self, mut r: Results, dest: String, dest_xyz: [f64; 3], rest: Vec<f64>) {
        let (Some(pos), Some(jump)) = (self.pos, self.jump_range) else {
            self.end_planning(None);
            return;
        };
        let boosted = jump * ship::neutron_boost(self.loadout.as_ref());
        let direct = dist(&pos, &dest_xyz);
        let Some(Answer::Points(names, xyz)) = r.remove("neutron_corridor") else {
            self.end_planning(None);
            return;
        };
        let hops = {
            let _p = self.timing.phase("route_search");
            route::plan(&xyz, &pos, &dest_xyz, jump, boosted)
        };
        let Some(hops) = hops else {
            if !rest.is_empty() {
                self.route_attempt(dest, dest_xyz, rest);
                return;
            }
            self.end_planning(Some(format!("No neutron route to {dest}")));
            self.note(
                &format!(
                    "no neutron route to {dest} ({} Ly) at {} Ly ({} Ly boosted) -- nothing \
                     reachable in the corridor",
                    light_years(direct),
                    light_years(jump),
                    light_years(boosted)
                ),
            );
            return;
        };
        let mut route: Vec<Row> = hops.iter().map(|&i| self.route_row(&names[i], xyz[i], false)).collect();
        route.push(self.route_row(&dest, dest_xyz, true));
        let n = route.len();
        self.route = Some(route);
        self.route_dest = Some(dest.clone());
        self.set_neutron_plot();
        self.end_planning(self.neutron_plot.clone());
        self.copy_next_hop(&format!("neutron route to {dest}: {n} jump(s)"));
        self.refresh(false);
    }

    fn plot_on_row(&self, rows: &mut [Row]) -> bool {
        let (Some(route), Some(dest)) = (&self.route, &self.route_dest) else { return false };
        let Some(next) = route.first() else { return false };
        let Some(row) = rows.iter_mut().find(|r| r.target() == Some(dest.as_str())) else { return false };
        row.system = next.system.clone();
        row.copy_text = None;
        row.x = next.x;
        row.y = next.y;
        row.z = next.z;
        row.dist_ly = self.pos.zip(next.xyz()).map(|(p, h)| dist(&p, &h));
        row.plotted = true;
        true
    }

    fn next_hop_row(&self, mut row: Row) -> Row {
        row.dist_ly = self.pos.zip(row.xyz()).map(|(p, h)| dist(&p, &h));
        row.plotted = true;
        row
    }

    fn set_neutron_plot(&mut self) {
        self.neutron_plot = self.route.as_ref().zip(self.route_dest.as_ref()).map(|(r, dest)| match r.len() {
            1 => format!("1 jump to {dest}"),
            n => format!("{n} jumps to {dest}"),
        });
    }

    fn clear_neutron_route(&mut self, why: &str) {
        self.route = None;
        self.route_dest = None;
        self.set_neutron_plot();
        self.note(why);
        self.refresh(false);
    }

    fn route_row(&self, name: &str, xyz: [f64; 3], last: bool) -> Row {
        Row {
            rank: Some(0),
            system: Some(name.to_string()),
            type_label: Some(if last { "ARRIVE" } else { "BOOST" }.into()),
            dist_ly: self.pos.map(|p| dist(&p, &xyz)),
            row_grp: Some(ROW_NEUTRON),
            wide_text: Some(if last { "DESTINATION" } else { "-" }.into()),
            x: Some(xyz[0]),
            y: Some(xyz[1]),
            z: Some(xyz[2]),
            ..Row::default()
        }
    }

    fn copy_next_hop(&mut self, prefix: &str) {
        let Some(nxt) = self.route.as_ref().and_then(|r| r.first()).and_then(|r| r.system.clone()) else { return };
        if clipboard::copy(&nxt) {
            self.took_clipboard(&nxt);
            self.note(&format!("{prefix} -- copied {nxt}"));
        } else {
            self.note(&format!("{prefix} -- could not reach the clipboard ({nxt})"));
        }
    }

    fn advance_route(&mut self, system: &str) -> bool {
        let Some(route) = &self.route else { return false };
        let Some(at) = route.iter().position(|r| r.system.as_deref() == Some(system)) else { return false };
        let last = at == route.len() - 1;
        let remaining: Vec<Row> = route[at + 1..].to_vec();
        let dest = self.route_dest.clone().unwrap_or_default();
        if last || remaining.is_empty() {
            self.clear_neutron_route(&format!("neutron route complete: arrived at {dest}"));
            return true;
        }
        let n = remaining.len();
        self.route = Some(remaining);
        self.set_neutron_plot();
        let skipped = if at > 0 { format!(", {at} skipped") } else { String::new() };
        self.copy_next_hop(&format!("{n} jump(s) left to {dest}{skipped}"));
        true
    }

    fn toggle_tour(&mut self) {
        if self.tour.is_some() {
            self.tour = None;
            self.show_tour();
            self.note("tour OFF");
            return;
        }
        let Some(pos) = self.pos else {
            self.note("no position yet -- cannot plan a tour from nowhere");
            return;
        };
        let keys = prefs::get().tour_keys();
        if keys.is_empty() {
            self.note("no destination is ticked for the tour (Settings tab, Tour)");
            return;
        }
        self.ask(
            vec![Ask::TourTargets { keys, pos, radius: tour::RADIUS_LY, limit: tour::MAX_STOPS as i64 }],
            Then::Toured { from: pos },
            false,
            Some("tour"),
        );
    }

    fn toured(&mut self, mut r: Results, from: [f64; 3]) {
        let Some(rows) = take_rows(&mut r, "tour_targets") else { return };
        let radius = light_years(tour::RADIUS_LY);
        if rows.is_empty() {
            self.note(&format!("no ticked destination within {radius} Ly -- no tour"));
            return;
        }
        let capped = if rows.len() >= tour::MAX_STOPS { format!(" (the nearest {})", tour::MAX_STOPS) } else { String::new() };
        let here = self.system.clone();
        let stops: Vec<Row> = rows.into_iter().filter(|r| r.system != here).map(Self::letter_labelled).collect();
        if stops.is_empty() {
            self.note(&format!("no ticked destination within {radius} Ly but this system -- no tour"));
            return;
        }
        let from = self.pos.unwrap_or(from);
        let stops = {
            let _p = self.timing.phase("tour_solve");
            Self::tour_order(stops, from)
        };
        let total = Self::tour_legs(&stops, Some(from)).iter().sum::<f64>();
        let n = stops.len();
        self.tour = Some(stops);
        self.show_tour();
        self.copy_tour_stop(&format!("tour of {n} stop(s) within {radius} Ly{capped}, {} Ly", light_years(total)));
    }

    fn tour_order(stops: Vec<Row>, from: [f64; 3]) -> Vec<Row> {
        let pts: Vec<[f64; 3]> = stops.iter().map(|r| r.xyz().unwrap_or(from)).collect();
        tour::solve(&from, &pts).into_iter().map(|i| stops[i].clone()).collect()
    }

    fn tour_legs(stops: &[Row], from: Option<[f64; 3]>) -> Vec<f64> {
        let mut at = from;
        stops
            .iter()
            .map(|r| {
                let p = r.xyz();
                let leg = at.zip(p).map_or(0.0, |(a, b)| dist(&a, &b));
                at = p.or(at);
                leg
            })
            .collect()
    }

    fn show_tour(&mut self) {
        let stops = self.tour.clone().unwrap_or_default();
        let legs = Self::tour_legs(&stops, self.pos);
        let rows: Vec<Row> =
            stops.iter().zip(&legs).take(TOUR_ROWS).map(|(r, leg)| Row { dist_ly: Some(*leg), ..r.clone() }).collect();
        self.tour_line = match stops.len() {
            0 => None,
            1 => Some("1 destination".to_string()),
            n => Some(format!("{n} destinations")),
        };
        self.tables[TOUR].show(rows.clone());
        self.rows[TOUR] = rows;
        self.place_cursor(false);
        self.redraw();
    }

    fn copy_tour_stop(&mut self, prefix: &str) {
        let Some(nxt) = self.tour.as_ref().and_then(|t| t.first()).and_then(|r| r.system.clone()) else { return };
        if clipboard::copy(&nxt) {
            self.took_clipboard_in(&nxt, TOUR);
            self.note(&format!("{prefix} -- copied {nxt}"));
        } else {
            self.note(&format!("{prefix} -- could not reach the clipboard ({nxt})"));
        }
    }

    fn advance_tour(&mut self, system: &str) {
        let Some(stops) = &self.tour else { return };
        let Some(at) = stops.iter().position(|r| r.system.as_deref() == Some(system)) else { return };
        let mut rest = stops.clone();
        rest.remove(at);
        if rest.is_empty() {
            self.tour = None;
            self.show_tour();
            self.note(&format!("tour complete: arrived at {system}"));
            return;
        }
        if at > 0
            && let Some(pos) = self.pos
        {
            rest = Self::tour_order(rest, pos);
        }
        let n = rest.len();
        self.tour = Some(rest);
        self.show_tour();
        let prefix = format!("tour stop {system} reached, {n} left");
        if self.route.is_some() {
            self.note(&format!("{prefix} -- the neutron route keeps the clipboard"));
            return;
        }
        self.copy_tour_stop(&prefix);
    }

    fn gui(&self) -> u64 {
        self.status.as_ref().map_or(GUI_COCKPIT, |s| s.gui_focus)
    }

    fn update_coords(&mut self) {
        let current = self.system.clone().zip(self.pos).map(|(system, pos)| jump::Coord { system, pos });
        let destination = self.route_hops.last().and_then(|h| Some(jump::Coord { system: h.system.clone(), pos: h.xyz()? }));
        let sheets: Vec<Sheet> = jump::coords_sheet(current.as_ref(), destination.as_ref()).into_iter().collect();
        if sheets != self.coord_sheets {
            self.coord_sheets = sheets;
            self.redraw();
        }
    }

    fn surface_body(&self) -> Option<&str> {
        let near = |s: &&Status| s.has(Flag::HasLatLong) && !s.has(Flag::Supercruise);
        self.status.as_ref().filter(near)?.body.as_deref()
    }

    fn mapping(&self) -> bool {
        self.gui() == GUI_DSS
    }

    fn mapped_body(&self) -> Option<&str> {
        let status = self.status.as_ref().filter(|_| self.mapping())?;
        status.body.as_deref().or_else(|| self.here.body_name(status.destination_body?))
    }

    fn surface_at(&self) -> Option<Surface> {
        self.surface_body()?;
        let status = self.status.as_ref()?;
        Some(Surface { lat: status.latitude?, lon: status.longitude?, radius: status.planet_radius?, heading: status.heading })
    }

    fn update_surface(&mut self) {
        let at = self.surface_at();
        let mapped = self.mapped_body();
        let planet = mapped.and_then(|b| exobio::planet_line(&self.here, b));
        let line = mapped
            .or_else(|| self.surface_body())
            .and_then(|b| exobio::surface_line(&self.here, b, &self.system_map, &self.geology, at, &self.colony, &self.terrain))
            .filter(|l| mapped.is_some() || !l.items.is_empty());
        if line != self.surface_line || planet != self.planet_line {
            self.surface_line = line;
            self.planet_line = planet;
            self.redraw();
        }
    }

    fn check_focus(&mut self) {
        self.update_surface();
        if self.sliding.and_then(|s| s.let_go).is_some_and(|at| at.elapsed() >= SLIDER_LINGER) {
            self.sliding = None;
            self.sync_sample();
            self.redraw();
        }
        let gui = self.gui();
        if gui != GUI_COCKPIT {
            hotkeys::leave_camera();
        }
        let focused = prefs::get().always_visible || focus::is_foreground();
        let shown = focused && !hotkeys::in_camera();
        self.set_planning(GUI_SHOWS_PLANNING.contains(&gui));
        let planning = shown && GUI_SHOWS_PLANNING.contains(&gui);
        self.ui.set_visible(planning || self.is_sliding(Pane::Sector));
        let cockpit = shown && !GUI_HIDES_TOP.contains(&gui);
        let bars = cockpit || (shown && gui == GUI_FSS);
        let planetside = self.surface_body().is_some();
        self.top.set_visible((cockpit && !planetside && self.has_content(Pane::Travel)) || self.is_sliding(Pane::Travel));
        self.nearest_pane.set_visible((cockpit && !planetside && self.has_content(Pane::Nearest)) || self.is_sliding(Pane::Nearest));
        self.status_pane.set_visible((bars && !planetside && self.has_content(Pane::Status)) || self.is_sliding(Pane::Status));
        self.map.set_visible(planning || self.is_sliding(Pane::Sector));
        self.plan.set_visible(planning && !self.is_sliding(Pane::Nearest));
        self.carrier_pane.set_visible((planning && self.has_content(Pane::Carrier)) || self.is_sliding(Pane::Carrier));
        self.system_pane.set_visible((shown && gui == GUI_SYSTEM_MAP && self.has_content(Pane::System)) || self.is_sliding(Pane::System));
        self.coords_pane.set_visible((shown && gui == GUI_GALAXY_MAP && self.has_content(Pane::Coords)) || self.is_sliding(Pane::Coords));
        let mapping = shown && self.mapping();
        self.planet_pane.set_visible(mapping && self.has_content(Pane::Planet));
        self.surface_pane.set_visible(((cockpit || mapping) && self.has_content(Pane::Surface)) || self.is_sliding(Pane::Surface));
        self.terrain_pane.set_visible((cockpit && self.has_content(Pane::Terrain)) || self.is_sliding(Pane::Terrain));
        self.unsold_pane.set_visible((cockpit && !planetside && self.has_content(Pane::Unsold)) || self.is_sliding(Pane::Unsold));
        self.clock_pane.set_visible((focused && self.has_content(Pane::Clock)) || self.is_sliding(Pane::Clock));
        let range = self.range_shown();
        self.range_pane.set_visible((shown && (range || (bars && self.has_errands()))) || self.is_sliding(Pane::Range));
        if self.route_popup.as_ref().is_some_and(|(_, until)| Instant::now() >= *until) {
            self.route_popup = None;
        }
        self.popup.set_visible(shown && self.route_popup.is_some());
        self.notice_pane.set_visible(shown && self.has_content(Pane::Notice));
        self.marks_pane.set_visible((shown && gui == GUI_FSS) || self.is_sliding(Pane::Fss));
        self.sync_pulse();
    }

    pub fn tick(&mut self) {
        let timing = self.timing.clone();
        let _span = timing.span("tick");
        self.tick_inner();
    }

    fn tick_inner(&mut self) {
        self.drain_db();
        if let Some(quotes) = self.market.drain() {
            main_window::show_tritium(quotes);
        }
        for line in self.publisher.drain() {
            say!("{line}");
            main_window::show_publish_status(&line);
        }
        match self.carriers.drain() {
            Some(Ok(rows)) => {
                if rows.is_empty() {
                    self.note("no carrier open to all with cartographics, Vista Genomics or a redemption office in Spansh's recent reports");
                }
                self.carrier_rows = Some(rows);
                self.solve_chains();
                self.refresh(false);
            }
            Some(Err(e)) => self.note(&format!("nearest carrier: Spansh search failed, keeping the last answer: {e}")),
            None => {}
        }
        if let Some(rebound) = hotkeys::take_rebound() {
            self.rebound(rebound);
        }
        for ask in main_window::take_asks() {
            match ask {
                UiAsk::MapRegions => self.ask(
                    vec![Ask::RegionExpected],
                    Then::MapRegions,
                    false,
                    Some("map_regions"),
                ),
                UiAsk::ConfirmedKind { kind, region, sector } => {
                    self.confirmed_kind = kind;
                    self.confirmed_scope = (region, sector);
                    self.ask_confirmed_kind();
                }
                UiAsk::MapGrid => self.ask(vec![Ask::MapGrid], Then::MapGrid, false, Some("map_grid")),
                UiAsk::MapConfirmed => {
                    self.ask(vec![Ask::MapConfirmed], Then::MapConfirmed, false, Some("map_confirmed"))
                }
                UiAsk::GreenGiants => self.ask(vec![Ask::GreenGiants], Then::GreenGiants, false, Some("green_giants")),
                UiAsk::MapCarriers => self.ask(vec![Ask::MapCarriers], Then::MapCarriers, false, Some("map_carriers")),
                UiAsk::MapStations => self.ask(vec![Ask::MapStations], Then::MapStations, false, Some("map_stations")),
                UiAsk::Stats => self.ask(vec![Ask::Stats], Then::Stats, false, Some("stats")),
                UiAsk::ExobioCodex => {
                    let ask = Ask::ExobioCodex { journal_dir: self.args.journal_dir.clone() };
                    self.ask(vec![ask], Then::ExobioCodex, false, Some("exobio_codex"))
                }
                UiAsk::CodexKinds { catalogue } => {
                    let ask = Ask::CodexKinds { catalogue, pos: self.pos, journal_dir: self.args.journal_dir.clone() };
                    self.ask(vec![ask], Then::CodexKinds(catalogue), false, Some(&format!("codex_kinds {}", catalogue.category())))
                }
                UiAsk::CodexSites { catalogue, region } => {
                    let ask = Ask::CodexSites { catalogue, region, journal_dir: self.args.journal_dir.clone() };
                    self.ask(vec![ask], Then::CodexSites(catalogue, region), false, Some(&format!("codex_sites {}", catalogue.category())))
                }
                UiAsk::SectorNames => self.ask(vec![Ask::SectorNames], Then::SectorNames, false, Some("sector_names")),
                UiAsk::SectorCells => self.ask(vec![Ask::SectorCells], Then::SectorCells, false, Some("sector_cells")),
                UiAsk::SectorView { sector, column, limit, locate } => self.ask(
                    vec![Ask::SectorView { sector: sector.clone(), column, limit }],
                    Then::SectorView { sector, locate },
                    false,
                    Some("sector_view"),
                ),
                UiAsk::Carrier => self.refresh_carrier(),
                UiAsk::CarrierRoute { destination: target } => {
                    say!("carrier destination set to {target}: the Carrier tab has the next jump");
                    let callsign = self.carrier.as_ref().and_then(|c| c.callsign.clone()).unwrap_or_default();
                    self.ask(vec![Ask::SetCarrierDestination { callsign, destination: target.clone() }], Then::Saved, true, None);
                    self.set_carrier_target(target);
                    self.refresh_carrier();
                }
                UiAsk::Outcomes => self.ask(vec![Ask::Outcomes], Then::Outcomes, false, Some("outcomes")),
                UiAsk::Prefs(chosen) => self.apply_prefs(chosen),
                UiAsk::EdsmAccount { commander, key } => {
                    if crate::publish::edsm_account() != (commander.trim().to_string(), key.trim().to_string()) {
                        say!("EDSM: account set to commander {:?}{}", commander.trim(), if key.trim().is_empty() { ", no API key" } else { "" });
                        let pairs = crate::publish::set_edsm_account(&commander, &key);
                        self.ask(vec![Ask::SetSettings { pairs }], Then::Saved, true, None);
                    }
                }
                UiAsk::FssWidth { permille, save } => self.set_fss_width(permille, save),
                UiAsk::HudPlace { pane, share, save } => self.set_hud_place(pane, share, save),
                UiAsk::HudDefault(pane) => self.reset_hud_place(pane),
                UiAsk::HudPlaces => self.show_hud_places(),
                UiAsk::SectorBest { sector, column, kind } => self.ask(
                    vec![Ask::SectorBest { sector: sector.clone(), column }],
                    Then::Picked { sector, kind },
                    false,
                    Some("sector_best"),
                ),
                UiAsk::RegionSectors { region_id } => self.ask(
                    vec![Ask::RegionSectors { region_id }],
                    Then::RegionSectors { region_id },
                    false,
                    Some("region_sectors"),
                ),
                UiAsk::Sectors { region_id, column, limit } => self.ask(
                    vec![Ask::SectorExpected { region_id, column, limit }],
                    Then::Sectors,
                    false,
                    Some("sectors"),
                ),
            }
        }
        {
            let _p = self.timing.phase("focus");
            self.check_focus();
        }
        {
            let _p = self.timing.phase("clock");
            self.update_clock();
        }
        if hotkeys::take_wrong() && focus::is_foreground() {
            let _p = self.timing.phase("key_wrong");
            self.mark_wrong();
        }
        if hotkeys::take_route() && focus::is_foreground() {
            let _p = self.timing.phase("key_route");
            self.toggle_neutron_route();
        }
        if hotkeys::take_tour() && focus::is_foreground() {
            let _p = self.timing.phase("key_tour");
            self.toggle_tour();
        }
        if hotkeys::take_alias() && focus::is_foreground() {
            let _p = self.timing.phase("key_alias");
            self.assert_alias();
        }
        if let Some(pressed) = hotkeys::take()
            && focus::is_foreground() {
                let _p = self.timing.phase("key");
                self.move_cursor(pressed);
            }
        if self.args.sector.is_some() {
            return;
        }
        let mut rows = Vec::new();
        let mut note = None;
        {
            let _p = self.timing.phase("navroute");
            if let Some(hops) = navroute::read(&self.args.journal_dir, &mut self.navroute_mtime) {
                self.plotted = Self::dest_of(&hops);
                self.route_hops = hops.clone();
                crate::trace!(
                    "navroute",
                    hops = hops.len(),
                    first = hops.first().map(|h| h.system.clone()),
                    dest = hops.last().map(|h| h.system.clone()),
                    dest_class = hops.last().and_then(|h| h.star_class.clone()),
                    no_class = hops.iter().filter(|h| h.star_class.is_none()).count()
                );
                if !hops.is_empty() {
                    note = Some(format!("route plotted: {} hop(s)", hops.len()));
                }
                self.route_popup = jump::route_popup(&hops).map(|p| (p, Instant::now() + ROUTE_POPUP));
                if self.route_popup.is_some() {
                    self.redraw();
                }
                rows = hops;
            }
        }
        let mut events = Vec::new();
        let due = self.last_poll.is_none_or(|t| t.elapsed().as_secs_f64() >= self.args.poll);
        if due {
            self.last_poll = Some(Instant::now());
            self.follow_game_height();
            {
                let _p = self.timing.phase("journal");
                events = self.reader.poll();
            }
            let targets: Vec<journal::ClassRow> = events
                .iter()
                .filter(|e| journal::CLASS_EVENTS.contains(&journal::event_name(e)))
                .map(journal::class_of)
                .collect();
            for t in &targets {
                if let (Some(n), Some(c)) = (&t.system, &t.star_class) {
                    rows.push(Hop { system: n.clone(), star_class: Some(c.clone()), x: None, y: None, z: None, id64: t.id64 });
                }
            }
            if let Some(last) = targets.last()
                && let Some(n) = &last.system {
                    self.next_jump = Some((n.clone(), last.star_class.clone()));
                    self.next_jump_id64 = last.id64;
                }
        }
        self.record_revealed(rows, note);
        self.publish(&events);
        let at = self.surface_at();
        let folded = events.iter().fold(false, |changed, e| {
            let moved = self.fold_here(e);
            let sampled = journal::event_name(e) == "ScanOrganic" && matches!(e.get("ScanType").and_then(Value::as_str), Some("Log" | "Sample"));
            if let (true, Some(at)) = (moved && sampled, at) {
                self.here.sampled_at(at);
            }
            moved | changed
        });
        let fss_open = self.fss_open;
        let voice = &mut self.voice;
        let named = events.iter().fold(false, |any, e| voice.fold(e, fss_open) | any);
        if folded || named {
            self.seed_here();
            self.ask_system_map();
        }
        let mut outcome_asks = Vec::new();
        for e in &events {
            let name = journal::event_name(e);
            if journal::SHIP_EVENTS.contains(&name) {
                self.take_loadout(Some(e.clone()));
            }
            if name == "StartJump" && e.get("JumpType").and_then(Value::as_str) == Some("Hyperspace") {
                self.hyperspace = Some(Instant::now());
                self.hyper_to = e.get("StarSystem").and_then(Value::as_str).map(|s| (s.to_string(), e.get("StarClass").and_then(Value::as_str).map(str::to_string)));
            }
            if journal::POS_EVENTS.contains(&name) {
                self.hyperspace = None;
                self.on_position(e, true);
            }
            if name == "Scan"
                && let Some(scan) = journal::star_scan(e) {
                    outcome_asks.push(Ask::OutcomeScan { system: scan.system, body: scan.body, star_type: scan.star_type });
                }
            if name == "FSSAllBodiesFound"
                && let Some(system) = journal::all_bodies_found(e) {
                    outcome_asks.push(Ask::OutcomeComplete { system });
                }
        }
        if !outcome_asks.is_empty() {
            outcome_asks.push(Ask::Outcomes);
            self.ask(outcome_asks, Then::Outcomes, true, None);
        }
        if events.iter().any(|e| unsold::changes(e)) {
            self.ask_unsold();
        }
        if events.iter().any(|e| journal::CARRIER_EVENTS.contains(&journal::event_name(e))) {
            self.refresh_carrier();
        }
        {
            let _p = self.timing.phase("lights");
            if let Some(status) = status::read(&self.args.journal_dir, &mut self.status_mtime) {
                let open = status.gui_focus == GUI_FSS;
                let opened = open && !self.fss_open;
                self.fss_open = open;
                self.status = Some(status);
                if opened {
                    self.redraw();
                }
            }
            if let Some(line) = self.voice.take(self.status.as_ref()) {
                notify::speak(line.wav, prefs::get().sound);
                self.notify(line);
            }
            if let Some(status) = self.status.clone() {
                self.lights.fuel(lights::fuel_fraction(Some(&status), self.loadout.as_ref()));
                let class = self.targeted_class(&status);
                self.lights.target(class.as_deref());
                self.lights.ship(Some(&status), self.loadout.as_ref());
                self.update_range(&status);
                self.update_refuel(&status);
            }
        }
        self.update_jump();
    }

    fn charging(&self) -> bool {
        self.status.as_ref().is_some_and(|s| s.has(Flag::FsdCharging))
    }

    fn update_jump(&mut self) {
        self.sync_hyper();
        self.took_located();
        self.update_coords();
        for (name, got) in self.lookup.take() {
            match got {
                Ok(info) => {
                    self.infos.insert(name, Some(info));
                }
                Err(e) => say!("lookup {name}: {e}"),
            }
        }
        if self.recall_visits() | self.seed_here() {
            self.ask_system_map();
        }
        let panel = self.next_jump.clone().and_then(|(target, class)| {
            let ahead = self.route_hops.iter().skip(1).any(|h| h.system == target);
            if self.system.as_deref() == Some(target.as_str()) || !(ahead || self.charging()) {
                return None;
            }
            let mut p = jump::build(&self.route_hops, &target, class.as_deref(), self.loadout.as_ref().and_then(ship::unboosted_ceiling), self.pos);
            if let Some(first) = p.lookahead.first_mut() {
                first.id64 = first.id64.or(self.next_jump_id64);
            }
            for stop in &mut p.lookahead {
                if !self.infos.contains_key(&stop.system) {
                    self.infos.insert(stop.system.clone(), None);
                    self.lookup.ask(&stop.system, stop.id64);
                }
                jump::dress(stop, self.infos.get(&stop.system).and_then(Option::as_ref), self.system_local.get(&stop.system));
            }
            Some(p)
        });
        let panel = panel.or_else(|| self.system.as_ref().map(|_| jump::stay())).map(|mut p| {
            p.here = self.system.clone();
            if let Some(here) = &p.here {
                let class = self.here.star.as_deref().filter(|_| self.here.system.as_ref() == Some(here));
                p.here_class = class.map(String::from);
                p.here_discoverer = jump::discoverer(self.infos.get(here).and_then(Option::as_ref));
                p.here_bio = jump::bio(self.system_local.get(here));
            }
            p
        });
        let here_id64 = self.here.address.filter(|_| self.here.system == self.system);
        let wanted: Vec<(String, Option<i64>)> = panel
            .iter()
            .flat_map(|p| p.here.iter().map(|h| (h.clone(), here_id64)).chain(p.lookahead.iter().map(|s| (s.system.clone(), s.id64))))
            .filter(|(s, _)| !self.system_local.contains_key(s))
            .collect();
        if !wanted.is_empty() && wanted != self.local_asked {
            self.local_asked = wanted.clone();
            self.ask(vec![Ask::SystemLocal { stops: wanted }], Then::Exobio, false, Some("system_local"));
        }
        if self.in_hyperspace() && self.jump.is_some() {
            return;
        }
        if panel != self.jump {
            self.jump = panel;
            self.redraw();
        }
    }

    fn range_shown(&self) -> bool {
        self.gui() == GUI_COCKPIT && self.status.as_ref().is_some_and(|s| s.has(Flag::InMainShip)) && self.range_text.is_some()
    }

    fn here_line(&self) -> HereLine {
        let known = self.system.as_ref().and_then(|s| self.infos.get(s)).and_then(Option::as_ref).cloned().unwrap_or_default();
        let (bio_bodies, _, geo) = self.here.signals();
        let counts = jump::HereCounts {
            bodies: self.here.body_count.map_or(known.bodies, |n| n.max(0) as usize),
            bio_bodies: bio_bodies.max(known.bio_bodies),
            bio_named: self.here.bio_named(),
            geo: (geo.max(0) as usize).max(known.geo),
            stations: known.stations.max(self.here.stations.len()),
            carriers: known.carriers.max(self.here.carriers.len()),
        };
        let geo_new = self.system_map.bodies.iter().any(|b| b.geo_new == Some(true));
        let bio_new = exobio::unnamed_bio_new(&self.here, &self.system_map);
        let genera = exobio::revealed_genera(&self.here, &self.system_map);
        let star_discovered = self.here.star_discovered;
        let bodies_new = self.here.bodies_unscanned(&known.body_ids);
        let bodies_done = self.here.complete || (self.here.body_count.is_some() && !bodies_new);
        let green = jump::green_giants(self.here.green_giants());
        let pois = jump::poi_count(self.system_map.pois.len(), self.here.phenomena);
        let carriers_shut = jump::carriers_shut(&known, self.here.carriers.len());
        HereLine { bodies_left: self.here.bodies_left(), bio_new, geo_new, genera, star_discovered, bodies_new, bodies_done, bodies_first: self.here.first, green, pois, carriers_shut, survey: self.here.survey(&self.system_map), surveyed: self.here.all_scanned(), ..jump::here_line(counts, jump::worlds(&known.worlds, &self.here.worlds(), self.here.complete, self.here.non_body_unported(), self.here.signals.len(), self.here.belt_clusters.len())) }
    }

    fn fold_here(&mut self, e: &Value) -> bool {
        let changed = self.here.fold(e);
        if changed && journal::POS_EVENTS.contains(&journal::event_name(e)) {
            self.arrived_at = e.get("timestamp").and_then(Value::as_str).unwrap_or_default().to_string();
            self.visit.clear();
        } else if journal::is_survey(e) {
            self.visit.push(e.clone());
        }
        changed
    }

    fn recall_visits(&mut self) -> bool {
        if self.here.address != self.recalled {
            self.recalled = self.here.address;
            if let Some(address) = self.recalled {
                self.visits.ask(&self.args.journal_dir, address);
            }
        }
        let mut changed = false;
        for (address, mut earlier) in self.visits.take() {
            earlier.retain(|e| e.get("timestamp").and_then(Value::as_str).is_some_and(|at| at < self.arrived_at.as_str()));
            if Some(address) != self.here.address || earlier.is_empty() {
                continue;
            }
            self.here = self.here.recalled(&earlier, &self.visit);
            say!("recalled {} journal event(s) from earlier visits to {}", earlier.len(), self.here.system.as_deref().unwrap_or("here"));
            changed = true;
        }
        changed
    }

    fn seed_here(&mut self) -> bool {
        let Some(system) = self.here.system.clone() else { return false };
        match self.infos.get(&system) {
            Some(Some(info)) => {
                let exo = info.targets.clone();
                self.here.seed(&exo)
            }
            Some(None) => false,
            None => {
                self.infos.insert(system.clone(), None);
                self.lookup.ask(&system, self.here.address);
                false
            }
        }
    }

    fn ask_system_map(&mut self) {
        let ask = Ask::SystemMap {
            bodies: self.here.json(),
            star: self.here.star.clone(),
            id64: self.here.address,
            system: self.here.system.clone(),
            sector: self.sector.clone(),
            pos: self.pos,
            journal_dir: self.args.journal_dir.clone(),
            dss_min: prefs::get().dss_min_cr(),
        };
        self.ask(vec![ask], Then::Exobio, false, Some("system_map"));
    }

    fn ask_unsold(&mut self) {
        self.ask(vec![Ask::Unsold { journal_dir: self.args.journal_dir.clone() }], Then::Unsold, false, Some("unsold"));
    }

    fn ask_exobio_nearby(&mut self) {
        if let Some(pos) = self.pos {
            self.ask(vec![Ask::ExobioNearby { pos, limit: exobio::NEARBY_ROWS }], Then::Exobio, false, Some("exobio_nearby"));
        }
    }

    fn took_exobio(&mut self, mut r: Results) {
        if let Some(Answer::Local(stops)) = r.remove("system_local") {
            self.local_asked.clear();
            self.system_local.extend(stops);
            self.update_jump();
        }
        if let Some(Answer::ExoSystems(rows)) = r.remove("exobio_nearby") {
            self.exo_near = rows;
        }
        if let Some(Answer::SystemMap(map)) = r.remove("system_map") {
            self.system_map = *map;
            self.voice.surveyed(&self.system_map, self.here.system.as_deref());
        }
        self.rebuild_exobio();
        self.redraw();
    }

    fn rebuild_exobio(&mut self) {
        self.exo_plan = exobio::nearby_sheet(&self.exo_near, database::EXOBIO_RANGE_LY).into_iter().collect();
        self.system_list = exobio::body_list(&self.here, &self.system_map);
        self.system_sheets = exobio::system_sheets(&self.system_map);
    }

    pub fn run_startup(&mut self) {
        self.ask(vec![Ask::CarrierDestination], Then::CarrierDestination, false, Some("carrier_destination"));
        self.ask(vec![Ask::ColonyDistances], Then::Colony, false, Some("colony_distances"));
        self.ask(vec![Ask::TerrainHints], Then::Terrain, false, Some("terrain_hints"));
        self.ask(vec![Ask::GeologyEntries], Then::Geology, false, Some("geology_entries"));
        self.ask_unsold();
        if let Some(sector) = self.args.sector.clone() {
            self.sector = Some(sector.clone());
            self.system = Some(format!("(forced: {sector})"));
            self.refresh(true);
        } else {
            for e in self.reader.harvest() {
                self.fold_here(&e);
            }
            self.seed_here();
            self.ask_system_map();
            let harvested = self.reader.harvest_classes();
            if let Some(last) = harvested.last()
                && let Some(n) = &last.system {
                    self.next_jump = Some((n.clone(), last.star_class.clone()));
                    self.next_jump_id64 = last.id64;
                }
            let n = harvested.len();
            let mut asks = Vec::new();
            if n > 0 {
                let rows = harvested
                    .into_iter()
                    .filter_map(|h| {
                        Some(Hop { system: h.system?, star_class: h.star_class, x: None, y: None, z: None, id64: h.id64 })
                    })
                    .collect();
                asks.push(Ask::RecordSeen { rows, ts: None });
            }
            asks.push(Ask::PromoteConfirmed { only: Only::All });
            asks.push(Ask::RouteHops);
            self.ask(asks, Then::CaughtUp { harvested: n }, true, None);
            self.poll_navroute();
            match self.reader.prime() {
                Some(primed) => self.on_position(&primed, true),
                None => {
                    self.tables[SECT].blank();
                    let dir = self.args.journal_dir.display().to_string();
                    self.note(&format!("no Journal.*.log in {dir} -- is Elite installed and has it run?"));
                }
            }
        }
        self.register_hotkeys();
        if self.args.sector.is_none() {
            self.show_jump_range();
        }
        self.check_focus();
        self.redraw();
    }

    pub fn shutdown(&mut self) {
        self.lights.clear();
        hotkeys::unregister();
        self.worker.stop();
    }

    fn took_routes(&mut self, routes: BTreeMap<String, Vec<crate::database::RouteEnd>>) {
        for hops in routes.values() {
            let (Some(first), Some(last)) = (hops.first(), hops.last()) else { continue };
            for end in [first, last] {
                let label: String = ROUTE_ALIAS
                    .iter()
                    .find(|(s, _)| *s == end.system)
                    .map(|(_, l)| l.to_string())
                    .unwrap_or_else(|| end.system.split_whitespace().next().unwrap_or("").to_uppercase())
                    .chars()
                    .take(7)
                    .collect();
                if let Some(xyz) = end.xyz {
                    self.dests.insert(label, (end.system.clone(), xyz));
                }
            }
        }
        if self.dests.is_empty() {
            self.note("no destinations -- main.route is empty or not loaded yet");
        } else {
            let list: Vec<String> = self.dests.iter().map(|(k, v)| format!("{k} = {}", v.0)).collect();
            say!("destinations: {}", list.join(", "));
        }
    }

    fn caught_up(&mut self, mut r: Results, harvested: usize) {
        if let Some(Answer::Routes(routes)) = r.remove("route_hops") {
            self.took_routes(routes);
        }
        if harvested > 0 {
            let new = match r.get("record_seen") {
                Some(Answer::Names(n)) => n.len(),
                _ => 0,
            };
            say!("harvested {harvested} revealed class(es) from the journal, {new} new");
        }
        if let Some(Answer::Count(n)) = r.get("promote_confirmed")
            && *n > 0 {
                say!("promoted {n} rare sighting(s) into the find log");
            }
        self.solve_chains();
    }

    fn show_jump_range(&mut self) {
        let loadout = journal::read_loadout(&self.args.journal_dir);
        self.take_loadout(loadout);
    }

    fn take_loadout(&mut self, loadout: Option<Value>) {
        let Some(loadout) = loadout else { return };
        main_window::show_loadout(Loadout::of(&loadout));
        let was = self.jump_range;
        self.jump_range = ship::jump_range(&loadout);
        let text = ship::summary(&loadout);
        self.loadout = Some(loadout);
        if self.jump_range.is_none() || was == self.jump_range {
            return;
        }
        if let Some(t) = &text {
            say!("ship: {t}");
        }
        if was.is_some() {
            self.note(&format!("ship changed: {} -- re-plotting", text.unwrap_or_default()));
        }
        self.unsolvable.clear();
        self.solve_chains();
    }

    fn register_hotkeys(&mut self) {
        main_window::refresh_settings();
        if !prefs::get().hotkeys {
            say!("hotkeys: off in the Settings tab");
            return;
        }
        match hotkeys::register() {
            Ok(()) => {
                for (_, action) in hotkeys::BINDINGS {
                    say!("hotkeys: {} -> {}", hotkeys::binding(action), hotkeys::description(action));
                }
                let binds = bindings::read();
                let camera = binds.as_ref().map(hotkeys::load_game_bindings).unwrap_or_default();
                match &binds {
                    Some(b) if !camera.is_empty() => say!("camera: {} from {}", camera.join(", "), b.path.display()),
                    Some(b) => say!("camera: no keyboard key for the camera suite in {}, so the HUD stays up in camera mode", b.path.display()),
                    None => say!("camera: the game's bindings file was not found, so the HUD stays up in camera mode"),
                }
            }
            Err(e) => {
                say!("hotkey FAILED keyboard hook: {e}");
                self.note("no hotkeys -- the table still works");
            }
        }
    }
}

fn now_secs() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

fn local_hh_mm() -> String {
    use windows::Win32::System::SystemInformation::GetLocalTime;
    let t = unsafe { GetLocalTime() };
    format!("{:02}:{:02}", t.wHour, t.wMinute)
}
