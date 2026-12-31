use std::rc::Rc;

use windows::Win32::Foundation::{POINT, RECT};
use windows::Win32::Graphics::Gdi::HDC;

use crate::bands::{self, Air, Family, Look};
use crate::database::{MINIMAP_BLOCK_LY, MiniDensity};
use crate::exobio::{self, BodyLine, BodyList, PlanetLine, RowIcon, Sheet, SurfaceLine, Surveyed};
use crate::jump::{self, HereLine, MapRoute, Panel, RoutePopup};
use crate::names;
use crate::prefs::{self, Prefs};
use crate::refuel::Refuel;
use crate::row::{ROW_SECTOR_UNNAMED, Row};
use crate::table::{TargetTable, light_years};
use crate::theme::*;
use crate::unsold::{Kind, Unsold};
use crate::win::screen;
use crate::win::vector::{self, Beam, Icon};

mod carrier;
mod clock;
mod coords;
mod fss;
mod minimap;
mod nearest;
mod notice;
mod plan;
mod planet;
mod popup;
mod range;
mod sector;
mod shared;
mod status;
mod surface;
mod system;
mod terrain;
mod travel;
mod unsold;

use fss::*;
use minimap::*;
use popup::*;
use system::*;
use travel::*;

pub use minimap::pulse_radius;
pub use shared::*;
pub use travel::standby_glow;

pub const TICK_TIMER: usize = 1;
pub const FLASH_TIMER: usize = 2;
pub const PULSE_TIMER: usize = 3;
pub const HYPER_TIMER: usize = 4;
pub const PLAN_TIMER: usize = 5;
pub const NOTICE_TIMER: usize = 6;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Across {
    Left,
    Centre,
    Right,
    BesideTables,
}

impl Across {
    fn offset(self, width: i32) -> i32 {
        match self {
            Across::Left => 0,
            Across::Centre => width / 2,
            Across::Right | Across::BesideTables => width,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Down {
    Top,
    UnderClock,
    Middle,
    Bottom,
}

impl Down {
    fn offset(self, height: i32) -> i32 {
        match self {
            Down::Top | Down::UnderClock => 0,
            Down::Middle => height / 2,
            Down::Bottom => height,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum At {
    Screen(Across, Down),
    Spectrum,
    Frame,
    LowerHalf,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Ground {
    Clear,
    Strip,
    Panel,
    Black,
}

impl Ground {
    fn is_panel(self) -> bool {
        matches!(self, Ground::Panel | Ground::Black)
    }

    fn fill(self) -> (Rgb, f64) {
        if self == Ground::Black { (SYSTEM_BG, 1.0) } else { (PANEL_BG, PANEL_ALPHA) }
    }
}

struct Hud {
    place: &'static str,
    at: At,
    font_drop: i32,
    ground: Ground,
    layout: fn(&Overlay, &Scene) -> Layout,
    draw: fn(&Overlay, HDC, &Layout, &Scene),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pane {
    Carrier,
    Clock,
    Coords,
    Fss,
    Minimap,
    Nearest,
    Notice,
    Plan,
    Planet,
    Popup,
    Range,
    Sector,
    Status,
    Surface,
    System,
    Terrain,
    Travel,
    Unsold,
}

pub const MOVABLE: [(Pane, &str); 12] = [
    (Pane::Range, "Jump range and carrier state"),
    (Pane::Status, "Current system"),
    (Pane::Clock, "Clock"),
    (Pane::Nearest, "Nearest tables"),
    (Pane::Travel, "Travel line"),
    (Pane::Surface, "Samples left on the planet"),
    (Pane::Terrain, "Where to look for plants"),
    (Pane::Unsold, "Unsold scans and samples"),
    (Pane::System, "System map: bodies worth a visit"),
    (Pane::Sector, "Galaxy map: sectors and mini map"),
    (Pane::Carrier, "Galaxy map: carrier route"),
    (Pane::Coords, "Galaxy map: coordinates"),
];

impl Pane {
    pub fn place(self) -> &'static str {
        self.hud().place
    }

    fn hud(self) -> &'static Hud {
        match self {
            Pane::Carrier => &carrier::HUD,
            Pane::Clock => &clock::HUD,
            Pane::Coords => &coords::HUD,
            Pane::Fss => &fss::HUD,
            Pane::Minimap => &minimap::HUD,
            Pane::Nearest => &nearest::HUD,
            Pane::Notice => &notice::HUD,
            Pane::Plan => &plan::HUD,
            Pane::Planet => &planet::HUD,
            Pane::Popup => &popup::HUD,
            Pane::Range => &range::HUD,
            Pane::Sector => &sector::HUD,
            Pane::Status => &status::HUD,
            Pane::Surface => &surface::HUD,
            Pane::System => &system::HUD,
            Pane::Terrain => &terrain::HUD,
            Pane::Travel => &travel::HUD,
            Pane::Unsold => &unsold::HUD,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Style {
    pub font_pt: i32,
    pub scale: f64,
    pub opacity: f64,
}

impl Style {
    pub fn of(pane: Pane, prefs: &Prefs, game_h: i32) -> Style {
        let hud = pane.hud();
        let font_pt = FONT_PT - hud.font_drop;
        Style {
            font_pt,
            scale: if hud.at == At::Spectrum { fss::scale(game_h, prefs.fss_width, font_pt) } else { hud_scale(game_h, prefs.size) },
            opacity: if matches!(hud.ground, Ground::Strip | Ground::Black) { 1.0 } else { prefs.opacity as f64 / 100.0 },
        }
    }
}

pub fn hud_scale(game_h: i32, size_pct: u32) -> f64 {
    (game_h as f64 / REFERENCE_HEIGHT as f64).max(MIN_AUTO_SCALE) * size_pct as f64 / 100.0
}

pub struct Scene<'a> {
    pub nearest: &'a TargetTable,
    pub sector: &'a TargetTable,
    pub carrier_table: &'a TargetTable,
    pub plan_nearest: &'a TargetTable,
    pub tour: &'a TargetTable,
    pub tour_line: Option<&'a str>,
    pub refuel: Option<&'a Refuel>,
    pub clock: &'a str,
    pub range: Option<&'a (String, String)>,
    pub pace: &'a (String, String),
    pub carrier: &'a str,
    pub carrier_role: Role,
    pub neutron_plot: Option<&'a str>,
    pub here_line: HereLine,
    pub jump: Option<&'a Panel>,
    pub plan_sheets: &'a [Sheet],
    pub system_sheets: &'a [Sheet],
    pub coord_sheets: &'a [Sheet],
    pub surface: Option<&'a SurfaceLine>,
    pub planet: Option<&'a PlanetLine>,
    pub unsold: Option<&'a Unsold>,
    pub system_list: Option<&'a BodyList>,
    pub popup: Option<&'a RoutePopup>,
    pub notice: Option<(&'a str, f64)>,
    pub sectors: &'a [Row],
    pub density: Option<&'a MiniDensity>,
    pub route: MapRoute,
    pub lit: Option<[i64; 3]>,
    pub dots: &'a [(String, [f64; 3])],
    pub stations: &'a [([f64; 3], bool)],
    pub carriers: &'a [[f64; 3]],
    pub nearest_carriers: &'a [[f64; 3]],
    pub carrier_path: &'a [[f64; 3]],
    pub carrier_at: Option<[f64; 3]>,
    pub ship: Option<[f64; 3]>,
    pub ship_r: i32,
    pub hyper_glow: Option<f64>,
    pub hyper_to: Option<(&'a str, Option<&'a str>)>,
}
