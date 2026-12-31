use crate::bands::{Air, Family};
use crate::kinds;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Rgb(pub u8, pub u8, pub u8);

impl Rgb {
    pub const fn hex(v: u32) -> Rgb {
        Rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
    }

    pub fn to_hex(self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.0, self.1, self.2)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Role {
    Fg,
    Head,
    Dim,
    Ok,
    Warn,
    Hot,
    Keycap,
    Confirmed,
    Poi,
    Carrier,
    Neutron,
    Unfound,
    Region,
    GreenGiant,
}

impl Role {
    pub fn rgb(self) -> Rgb {
        match self {
            Role::Fg => Rgb::hex(0x39ff14),
            Role::Head => HEADER_TEXT,
            Role::Dim => Rgb::hex(0xaaaaaa),
            Role::Ok => Rgb::hex(0xffd700),
            Role::Warn => Rgb::hex(0xff9955),
            Role::Hot => Rgb::hex(0xff4d4d),
            Role::Keycap => Rgb::hex(0xd6d6d6),
            Role::Confirmed => Rgb::hex(0x00ff5f),
            Role::Poi => POI_PIN,
            Role::GreenGiant => GREEN_GAS_GIANT,
            Role::Carrier => Rgb::hex(0xffb347),
            Role::Neutron => STAR_NEUTRON,
            Role::Unfound => Rgb::hex(0xff7ba8),
            Role::Region => Rgb::hex(0xffe9a8),
        }
    }
}

pub const KEY: Rgb = Rgb::hex(0x010101);

pub const STAR_BLACK_HOLE: Rgb = Rgb::hex(0xc7c7c8);
pub const STAR_WOLF_RAYET: Rgb = Rgb::hex(0xffffff);
pub const STAR_PROTO: Rgb = Rgb::hex(0xf50100);
pub const STAR_O_TYPE: Rgb = Rgb::hex(0x8c84ff);
pub const STAR_B_TYPE: Rgb = Rgb::hex(0xa091ff);
pub const STAR_A_TYPE: Rgb = Rgb::hex(0xc4a4ff);
pub const STAR_F_TYPE: Rgb = Rgb::hex(0xc8c8ff);
pub const STAR_G_TYPE: Rgb = Rgb::hex(0xffff92);
pub const STAR_K_TYPE: Rgb = Rgb::hex(0xff7c44);
pub const STAR_M_TYPE: Rgb = Rgb::hex(0xf43715);
pub const STAR_L_TYPE: Rgb = Rgb::hex(0xf32d00);
pub const STAR_T_TYPE: Rgb = Rgb::hex(0xed3b89);
pub const STAR_Y_TYPE: Rgb = Rgb::hex(0xf50100);
pub const STAR_CARBON: Rgb = Rgb::hex(0xffff92);
pub const STAR_NEUTRON: Rgb = Rgb::hex(0x2f9bff);
pub const STAR_WHITE_DWARF: Rgb = Rgb::hex(0xb9ceff);

pub fn star_colour(class: &str) -> Option<Rgb> {
    if let Some(rgb) = kinds::key_of_class(class).and_then(kind_colour) {
        return Some(rgb);
    }
    Some(match kinds::letter_of(class) {
        "O" => STAR_O_TYPE,
        "B" => STAR_B_TYPE,
        "A" => STAR_A_TYPE,
        "F" => STAR_F_TYPE,
        "G" => STAR_G_TYPE,
        "K" => STAR_K_TYPE,
        "M" => STAR_M_TYPE,
        "L" => STAR_L_TYPE,
        "T" => STAR_T_TYPE,
        "Y" => STAR_Y_TYPE,
        "TTS" => STAR_PROTO,
        "C" | "CN" | "CJ" | "CH" | "CHd" | "CS" | "MS" | "S" => STAR_CARBON,
        "X" => STAR_BLACK_HOLE,
        c if c.starts_with('D') => STAR_WHITE_DWARF,
        _ => return None,
    })
}

pub fn dot_rank(key: &str) -> u8 {
    match key {
        "BH" => 2,
        "WR" => 1,
        _ => 0,
    }
}

pub fn heading_colour(col: &Column) -> Rgb {
    if col.kind != CellKind::Prob {
        return Role::Head.rgb();
    }
    kinds::column_index(col.attr).and_then(|i| kind_colour(kinds::KINDS[i].key)).unwrap_or(Role::Head.rgb())
}

pub fn kind_colour(key: &str) -> Option<Rgb> {
    Some(match key {
        "BH" => STAR_BLACK_HOLE,
        "WR" => STAR_WOLF_RAYET,
        "HERBIG" => STAR_PROTO,
        "O-TYPE" => STAR_O_TYPE,
        "NEUTRON" => STAR_NEUTRON,
        "WHT DWRF" => STAR_WHITE_DWARF,
        "CARBON" | "S-TYPE" => STAR_CARBON,
        _ => return None,
    })
}

pub const HEADER_TEXT: Rgb = Rgb::hex(0xff8707);
pub const HEADER_BG: Rgb = Rgb::hex(0x612f18);
pub const HEADER_LINE: Rgb = Rgb::hex(0xdc6707);
pub const BUTTON_OFF_TEXT: Rgb = Rgb::hex(0x7a4a28);
pub const HEADER_ALPHA: f64 = 0.55;

pub const TABLE_TEXT: Rgb = Rgb::hex(0xff8c1a);
pub const TABLE_ROW: Rgb = Rgb::hex(0x0e0000);
pub const TABLE_ROW_ALT: Rgb = Rgb::hex(0x22140a);
pub const TABLE_TOTAL: Rgb = Rgb::hex(0xffc266);
pub const TABLE_TOTAL_BG: Rgb = Rgb::hex(0x3a2008);
pub const TABLE_SELECTED: Rgb = Rgb::hex(0xff7100);
pub const TABLE_SELECTED_TEXT: Rgb = Rgb::hex(0x000000);
pub const TABLE_FLASH: Rgb = Rgb::hex(0xff7100);
pub const FLASH_TEXT: Rgb = Rgb::hex(0xffffff);
pub const TABLE_HOVER: Rgb = Rgb::hex(0x4a2810);
pub const TABLE_HOVER_TEXT: Rgb = Rgb::hex(0xffffff);

pub const MAP_SPACE: Rgb = Rgb::hex(0x050302);
pub const MAP_STARS: Rgb = Rgb::hex(0x8a7d70);
pub const MAP_BORDER: Rgb = Rgb::hex(0x120804);
pub const MAP_SELECTED: Rgb = Rgb::hex(0xffe08a);
pub const MAP_LABEL: Rgb = Rgb::hex(0xf2d9b8);
pub const MAP_CONFIRMED: Rgb = Rgb::hex(0xe4e4e4);
pub const SITE_MARKS: [Rgb; 8] = [
    Rgb::hex(0x2f7bff),
    Rgb::hex(0x9ff0ff),
    Rgb::hex(0xb9a5ff),
    Rgb::hex(0xff2fd0),
    Rgb::hex(0xd32020),
    Rgb::hex(0x57e04c),
    Rgb::hex(0xfff04a),
    Rgb::hex(0xff8a3d),
];
pub const MAP_GRADIENT: [Rgb; 10] = [
    Rgb::hex(0x5a0f0f),
    Rgb::hex(0x8e1a14),
    Rgb::hex(0xc0281e),
    Rgb::hex(0xe0521a),
    Rgb::hex(0xf07f16),
    Rgb::hex(0xe8a317),
    Rgb::hex(0xd4c22b),
    Rgb::hex(0xa8cf35),
    Rgb::hex(0x6fcd3c),
    Rgb::hex(0x2ecc40),
];
pub const MAP_FADE: f64 = 0.15;
pub const MAP_ZERO: f64 = 0.5;
pub const MAP_SECTOR_GRID: Rgb = CUBE_LAYER;
pub const MAP_SECTOR_NAME: Rgb = Rgb::hex(0xf4ecdc);
pub const MAP_SECTOR_ZERO: f64 = 0.05;
pub const MAP_SECTOR_EDGE: Rgb = TEXT_EDGE;
pub const MAP_SECTOR_ALPHA: f64 = 0.6;
pub const STATS_KIND: [Rgb; kinds::KINDS.len()] = [
    Rgb::hex(0x3987e5),
    Rgb::hex(0xd95926),
    Rgb::hex(0x199e70),
    Rgb::hex(0xc98500),
    Rgb::hex(0xd55181),
    Rgb::hex(0x008300),
    Rgb::hex(0x9085e9),
];
pub const STATS_GRID: Rgb = Rgb::hex(0x2a1a0c);
pub const STATS_TIP_BG: Rgb = Rgb::hex(0x1c0e04);
pub const SEL_BG: Rgb = Rgb::hex(0x14324e);
pub const PLOTTED_BG: Rgb = Rgb::hex(0x2c1a4a);
pub const PLOTTED_EDGE: i32 = 3;
pub const NEUTRON_ICON_CORE: Rgb = Rgb::hex(0xf2f8ff);
pub const TOUR_RGB: Rgb = Rgb::hex(0x00ff5f);
pub const REFUEL_RGB: Rgb = Rgb::hex(0xffe600);
pub const DRY_RGB: Rgb = Rgb::hex(0xff4d4d);

pub const FONT_FAMILY: &str = "Consolas";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Anchor {
    W,
    E,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CellKind {
    Text,
    Prob,
    Dist,
    Tally,
}

#[derive(Clone, Copy, Debug)]
pub struct Column {
    pub attr: &'static str,
    pub heading: &'static str,
    pub width: usize,
    pub anchor: Anchor,
    pub role: Role,
    pub kind: CellKind,
}

const fn col(
    attr: &'static str,
    heading: &'static str,
    width: usize,
    anchor: Anchor,
    role: Role,
    kind: CellKind,
) -> Column {
    Column { attr, heading, width, anchor, role, kind }
}

fn prob(column: &'static str, role: Role) -> Column {
    col(column, kinds::heading(column), 8, Anchor::E, role, CellKind::Prob)
}

const SYSTEM: Column = col("system", "SYSTEM", 24, Anchor::W, Role::Fg, CellKind::Text);
const TYPE: Column = col("type_label", "TYPE", 8, Anchor::W, Role::Dim, CellKind::Text);
const LY: Column = col("dist_ly", "Ly", 8, Anchor::E, Role::Dim, CellKind::Dist);

pub fn columns() -> Vec<Column> {
    vec![
        SYSTEM,
        TYPE,
        LY,
        prob("p_bh", Role::Ok),
        prob("p_wr", Role::Ok),
        prob("p_herbig", Role::Dim),
        prob("p_otype", Role::Dim),
        prob("p_supergiant", Role::Dim),
        prob("p_neutron", Role::Dim),
        prob("p_wd", Role::Dim),
    ]
}

pub fn sector_columns() -> Vec<Column> {
    let mut cols = columns();
    cols[0].width = SECTOR_SYSTEM_W;
    let at = cols.iter().position(|c| c.attr == "type_label").expect("the sector table starts from the TYPE column");
    cols.splice(at..=at, MASS_COLUMNS);
    cols
}

const MASS_COLUMNS: [Column; 4] = [
    col("n_h", "Σ H", MASS_W, Anchor::E, Role::Dim, CellKind::Tally),
    col("n_g", "Σ G", MASS_W, Anchor::E, Role::Dim, CellKind::Tally),
    col("n_f", "Σ F", MASS_W, Anchor::E, Role::Dim, CellKind::Tally),
    col("n_e", "Σ E", MASS_W, Anchor::E, Role::Dim, CellKind::Tally),
];

pub const MASS_W: usize = 5;
pub const SECTOR_SYSTEM_W: usize = 22;
pub const CUBE_FOOTPRINT: Rgb = Rgb::hex(0x1c3f73);
pub const CUBE_LAYER: Rgb = Rgb::hex(0x3170cc);
pub const TABLE_RULE: Rgb = Rgb::hex(0x4d2605);
pub const TABLE_RULE_STEP: i32 = 3;

pub const TALLY: Column = col("kind_count", "Σ", 5, Anchor::E, Role::Dim, CellKind::Tally);

pub const NEAREST_TYPE_W: usize = 12;

pub fn nearest_columns() -> Vec<Column> {
    vec![
        col("type_label", "NEAREST", NEAREST_TYPE_W, Anchor::W, Role::Dim, CellKind::Text),
        col("system", "SYSTEM", 26, Anchor::W, Role::Fg, CellKind::Text),
        col("dist_ly", "Ly", 6, Anchor::E, Role::Dim, CellKind::Dist),
    ]
}

pub const POI_TYPE_W: usize = 24;
pub const MIN_FLEX_CHARS: i32 = 8;

pub fn plan_nearest_columns() -> Vec<Column> {
    vec![
        col("type_label", "NEAREST", POI_TYPE_W, Anchor::W, Role::Dim, CellKind::Text),
        col("system", "SYSTEM", 26, Anchor::W, Role::Fg, CellKind::Text),
        col("dist_ly", "Ly", 6, Anchor::E, Role::Dim, CellKind::Dist),
    ]
}

pub fn carrier_jump_columns() -> Vec<Column> {
    vec![
        col("type_label", "CARRIER", POI_TYPE_W, Anchor::W, Role::Dim, CellKind::Text),
        col("system", "SYSTEM", 26, Anchor::W, Role::Carrier, CellKind::Text),
        col("dist_ly", "Ly", 6, Anchor::E, Role::Dim, CellKind::Dist),
    ]
}

pub fn tour_columns() -> Vec<Column> {
    vec![
        col("type_label", "TOUR", POI_TYPE_W, Anchor::W, Role::Dim, CellKind::Text),
        col("system", "SYSTEM", 26, Anchor::W, Role::Fg, CellKind::Text),
        col("dist_ly", "Ly", 6, Anchor::E, Role::Dim, CellKind::Dist),
    ]
}

pub fn confirmed_columns() -> Vec<Column> {
    vec![TYPE, Column { heading: "CONFIRMED", ..SYSTEM }, LY, TALLY]
}

pub fn assert_columns_cover_kinds() {
    let mut shown: Vec<&str> =
        columns().iter().filter(|c| c.kind == CellKind::Prob).map(|c| c.attr).collect();
    let mut known: Vec<&str> = kinds::KINDS.iter().map(|k| k.column).collect();
    shown.sort_unstable();
    known.sort_unstable();
    assert_eq!(shown, known, "theme columns and kinds disagree about which predictions exist");
}

pub const JUMP_ORANGE: Rgb = Rgb::hex(0xff6f00);
pub const JUMP_ORANGE_CORE: Rgb = Rgb::hex(0xffdc00);
pub const JUMP_DIM: Rgb = Rgb::hex(0x5f3003);
pub const JUMP_CYAN: Rgb = Rgb::hex(0x00ffff);
pub const JUMP_TEAL: Rgb = Rgb::hex(0x008b8b);
pub const JUMP_TEAL_DIM: Rgb = Rgb::hex(0x005353);
pub const JUMP_TEAL_CORE: Rgb = Rgb::hex(0x7ff0f0);
pub const JUMP_CARRIER: Rgb = Rgb::hex(0xffb347);
pub const NEAREST_CARRIER: Rgb = Rgb::hex(0xff5fd2);
pub const JUMP_CARRIER_SHUT: Rgb = Rgb::hex(0x8a8a8a);
pub const CARRIER_ICON_SPAN: f64 = 160.0;
pub const CARRIER_ICON_HULL: [(f64, f64); 8] = [
    (-13.0, -80.0),
    (13.0, -80.0),
    (75.0, 38.0),
    (38.0, 76.0),
    (12.0, 60.0),
    (-12.0, 60.0),
    (-38.0, 76.0),
    (-75.0, 38.0),
];
pub const CARRIER_ICON_RING: (f64, f64, f64) = (0.0, 7.0, 37.0);
pub const CARRIER_ICON_BAR: f64 = 15.0;
pub const CARRIER_ICON_RING_STEPS: usize = 16;
pub const CARRIER_ICON_PEN_DIV: i32 = 12;
pub const LOOKAHEAD_SYSTEMS: usize = 3;
pub const ROUTE_TICK: i32 = 9;
pub const ROUTE_NEXT: Rgb = Rgb::hex(0xebebeb);
pub const CLOCK_TEXT: Rgb = Rgb::hex(0xf4f4f4);
pub const TEXT_EDGE: Rgb = Rgb::hex(0x0a0a0a);
pub const ROUTE_COLUMN_CHARS: i32 = 26;
pub const ROUTE_STAR_PCT: i32 = 140;
pub const ROUTE_STAR_PAD: i32 = 4;
pub const ROUTE_SECTOR_LINE: i32 = 2;
pub const ROUTE_SECTOR_CAP: i32 = 6;
pub const ROUTE_SECTOR: Rgb = Rgb::hex(0x8f8f8f);
pub const ROUTE_SECTOR_RULE: Rgb = Rgb::hex(0x5c5c5c);
pub const ROUTE_TICK_SHORT: i32 = 6;
pub const ROUTE_TICK_H: i32 = 2;
pub const ROUTE_ARROW_H: i32 = 8;
pub const ROUTE_ARROW_HALF: i32 = 5;
pub const JUMP_GAP: i32 = 4;
pub const JUMP_PAD: i32 = 8;
pub const ROUTE_BEAM_CORE: i32 = 2;
pub const ROUTE_BEAM_REACH: i32 = 4;
pub const ROUTE_BEAM_GLOW: f64 = 0.6;
pub const TOP_TABLE_GAP: i32 = 4;
pub const STATUS_GAP_CHARS: i32 = 3;
pub const SHEET_GAP: i32 = 8;
pub const MINIMAP_ALPHA: f64 = 0.55;
pub const MINIMAP_HERE_TINT: f64 = 0.45;
pub const MINIMAP_CROSS_DIM: f64 = 0.35;
pub const MINIMAP_CROSS_ALPHA: f64 = 0.7;
pub const MINIMAP_MARGIN_DIV: i32 = 3;
pub const MINIMAP_NAME_HERE: Rgb = Rgb::hex(0x8c8c8c);
pub const MINIMAP_NAME: Rgb = Rgb::hex(0x6a6a6a);
pub const MINIMAP_NAME_OFF: Rgb = Rgb::hex(0x4a4a4a);
pub const MINIMAP_NAME_LIT: Rgb = Rgb::hex(0xfff2c8);
pub const SECTOR_FONT_DROP: i32 = 1;
pub const SECTOR_ROW_TRIM: i32 = 1;
pub const PANEL_BG: Rgb = Rgb::hex(0x03040a);
pub const PANEL_ALPHA: f64 = 0.6;
pub const SYSTEM_BG: Rgb = Rgb::hex(0x000000);
pub const PANEL_FEATHER: i32 = 18;
pub const MINIMAP_ROUTE_W: i32 = 2;
pub const MINIMAP_STOP_R: i32 = 2;
pub const MINIMAP_CARRIER_ROUTE: Rgb = Rgb::hex(0x7d6fa8);
pub const MINIMAP_CARRIER_W: i32 = 1;
pub const MINIMAP_CARRIER_STOP_R: i32 = 1;
pub const MINIMAP_DOT: i32 = 2;
pub const MINIMAP_SHIP: Rgb = Rgb::hex(0x00ffff);
pub const MINIMAP_SHIP_R: (i32, i32) = (2, 5);
pub const MINIMAP_SHIP_PULSE_MS: u64 = 1200;
pub const MINIMAP_SHIP_STEP_MS: u32 = 80;
pub const HYPER_PULSE_MS: u64 = 2400;
pub const HYPER_REST: f64 = 0.6;
pub const HYPER_STEPS: f64 = 20.0;
pub const HYPER_STEP_MS: u32 = 40;
pub const HYPER_MAX_S: u64 = 90;
pub const NEUTRON_PLAN_BLINK_MS: u32 = 400;
pub const MINIMAP_REGION_BORDER: Rgb = Rgb::hex(0x9a7a50);
pub const MINIMAP_REGION_ALPHA: f64 = 0.7;
pub const MINIMAP_STRETCH: [f64; 2] = [0.02, 0.99];
pub const MINIMAP_SAMPLE_STEP: usize = 7;
pub const NOTICE_RGB: Rgb = Rgb::hex(0xff3030);
pub const NOTICE_GLOW: Rgb = Rgb::hex(0x8b0000);
pub const NOTICE_REACH: i32 = 3;
pub const NOTICE_FONT_RISE: i32 = 7;
pub const NOTICE_DROP: i32 = 100;
pub const NOTICE_PAD_X: i32 = 36;
pub const NOTICE_PAD_Y: i32 = 6;
pub const NOTICE_BLINKS: f64 = 2.0;
pub const NOTICE_BLINK_MS: f64 = 400.0;
pub const NOTICE_DIM: f64 = 0.25;
pub const NOTICE_LINGER_MS: f64 = 1000.0;
pub const NOTICE_FADE_MS: f64 = 500.0;
pub const NOTICE_STEP_MS: u32 = 40;
pub const POPUP_PAD: i32 = 12;
pub const POPUP_GAP: i32 = 3;
pub const FSS_ICON_ROCK: Rgb = Rgb::hex(0xe7e7e7);
pub const FSS_ICON_ASTEROID: Rgb = Rgb::hex(0xffffff);
pub const FSS_ICON_ICE: Rgb = Rgb::hex(0x00ffff);
pub const FSS_ICON_GAS: Rgb = Rgb::hex(0xffe600);
pub const GREEN_GAS_GIANT: Rgb = Rgb::hex(0x3fd94a);
pub const GAS_BELT: Rgb = Rgb::hex(0xd9821a);
pub const GREEN_BELT: Rgb = Rgb::hex(0x168a3a);
pub const ROCK_WORLD: Rgb = Rgb::hex(0xada498);
pub const ROCK_CRATER: Rgb = Rgb::hex(0x5c544b);
pub const METAL_WORLD: Rgb = Rgb::hex(0xc07f4a);
pub const METAL_GLEAM: Rgb = Rgb::hex(0xfff4e4);
pub const BAND_TILT: f64 = 18.0;
pub const POI_PIN: Rgb = Rgb::hex(0xc78fff);
pub const DSS_WORLD: Rgb = Rgb::hex(0x8fb8d8);
pub const DSS_DART: Rgb = Rgb::hex(0xffb347);
pub const STATION: Rgb = Rgb::hex(0x9fc4e8);
pub const STATION_MARK_PERCENT: i32 = 125;
pub const FSS_ICON_EARTH: Rgb = Rgb::hex(0x00ff00);
pub const FSS_ICON_AMMONIA: Rgb = Rgb::hex(0x849e9e);
pub const FSS_ICON_WATER: Rgb = Rgb::hex(0x1604ff);
pub const FSS_ICON_DISC: f64 = 0.005;
pub const FSS_ICON_RING_R: f64 = 0.0086;
pub const FSS_ICON_RING_W: f64 = 0.00095;
pub const AIR_HALO_R: f64 = 0.0063;
pub const AIR_HALO_W: f64 = 0.0012;
pub const RINGS_TILT: f64 = 45.0;
pub const RINGS_FLAT: f64 = 0.2;
pub const ACCRETION_DISC: Rgb = Rgb::hex(0xffa424);
pub const FSS_ICON_HALO_R: f64 = 0.0071;
pub const FSS_ICON_RING_ALPHA: f64 = 0.75;
pub const FSS_RANGE_ABOVE: f64 = 0.028;
pub const FSS_RANGE_LABEL: f64 = 0.0125;
pub const FSS_RANGE_H: i32 = 6;
pub const FSS_RANGE_PAD: i32 = 4;
pub const FSS_RANGE_END: f64 = 0.0143;
pub const FSS_RANGE_END_W: i32 = 3;
pub const FSS_SPECTRUM: Rgb = Rgb::hex(0x1b89c2);
pub const NOTABLE_HALO_PCT: i32 = 45;
pub const NOTABLE_GAP: i32 = 1;
pub const PART_STEEL: Rgb = Rgb::hex(0xc3ccd6);
pub const PART_DARK: Rgb = Rgb::hex(0x14100e);
pub const PART_POWER: Rgb = Rgb::hex(0xffd23f);
pub const PART_THRUST: Rgb = Rgb::hex(0x4aa8ff);
pub const PART_SHIELD: Rgb = Rgb::hex(0x4fe0ff);
pub const PART_GUARDIAN: Rgb = Rgb::hex(0x7f9dff);
pub const PART_LIFE: Rgb = Rgb::hex(0x5fe07f);
pub const PART_SCAN: Rgb = Rgb::hex(0x8fe388);
pub const PART_FUEL: Rgb = Rgb::hex(0xff9a2e);
pub const PART_CARGO: Rgb = Rgb::hex(0xb08a5e);
pub const PART_MINE: Rgb = Rgb::hex(0xffd879);
pub const PART_BEAM: Rgb = Rgb::hex(0xff5a4a);
pub const PART_HEAT: Rgb = Rgb::hex(0xff4d3a);
pub const PART_BLAST: Rgb = Rgb::hex(0xffa63d);
pub const PART_PLASMA: Rgb = Rgb::hex(0xc77dff);
pub const EXO_DNA: Rgb = Rgb::hex(0x9cffff);
pub const FIRST_FOOTFALL: Rgb = Rgb::hex(0x3cff6e);
pub const GEO_VOLCANO: Rgb = Rgb::hex(0xff7a33);
pub const GEO_CONE: Rgb = Rgb::hex(0x8a7866);
pub const HERE_ICON_PCT: i32 = 95;
pub const STAR_SPIKES: usize = 8;
pub const STAR_SPIKE_INNER: f64 = 0.6;
pub const GIANT_SPIKES: usize = 16;
pub const GIANT_SPIKE_INNER: f64 = 0.88;
pub const NEUTRON_JET: f64 = 0.54;
pub const WHITE_DWARF_JET: f64 = 0.41;
pub const HERE_ICON_GAP_PCT: i32 = 30;
pub const SYSTEM_ROW_PCT: i32 = 150;

pub fn family_rgb(family: Family) -> Rgb {
    match family {
        Family::Asteroid => FSS_ICON_ASTEROID,
        Family::Rock | Family::HighMetal | Family::MetalRich => FSS_ICON_ROCK,
        Family::Signal | Family::Ice | Family::RockyIce => FSS_ICON_ICE,
        Family::EarthLike => FSS_ICON_EARTH,
        Family::Ammonia => FSS_ICON_AMMONIA,
        Family::Water => FSS_ICON_WATER,
        Family::Gas => FSS_ICON_GAS,
    }
}

pub fn disc_rgb(family: Family) -> Rgb {
    match family {
        Family::Rock | Family::HighMetal => ROCK_WORLD,
        Family::MetalRich => METAL_WORLD,
        _ => family_rgb(family),
    }
}

pub const AIR_ICON_R: f64 = 0.4;
pub const AIR_ICON_W: f64 = 0.12;
pub const AIR_ICON_ALPHA: f64 = 0.35;

pub fn air_rgb(air: Air) -> Rgb {
    match air {
        Air::Ammonia => Rgb::hex(0xff5fd0),
        Air::Argon => Rgb::hex(0xa15cff),
        Air::CarbonDioxide => Rgb::hex(0xff8c1a),
        Air::EarthLike => Rgb::hex(0x8fd8ff),
        Air::Helium => Rgb::hex(0xffc4b8),
        Air::Metallic => Rgb::hex(0x8fa0b5),
        Air::Methane => Rgb::hex(0x22c58b),
        Air::Neon => Rgb::hex(0xff3b30),
        Air::Nitrogen => Rgb::hex(0x00b7ff),
        Air::Oxygen => Rgb::hex(0xffffff),
        Air::Silicate => Rgb::hex(0xb5622a),
        Air::SulphurDioxide => Rgb::hex(0xffe600),
        Air::Water => Rgb::hex(0x3d6bff),
    }
}

pub const GENUS_RGB: [(&str, Rgb); 22] = [
    ("Aleoida", Rgb::hex(0x5fd35f)),
    ("Amphora Plant", Rgb::hex(0x3fa7ff)),
    ("Anemone", Rgb::hex(0xff6fb5)),
    ("Bacterium", Rgb::hex(0xc8e05a)),
    ("Bark Mound", Rgb::hex(0xb0844e)),
    ("Brain Tree", Rgb::hex(0xff5a8c)),
    ("Cactoida", Rgb::hex(0x2fbf71)),
    ("Clypeus", Rgb::hex(0xd9a441)),
    ("Concha", Rgb::hex(0xf2c9a0)),
    ("Crystalline Shards", Rgb::hex(0x9be7ff)),
    ("Electricae", Rgb::hex(0xb48cff)),
    ("Fonticulua", Rgb::hex(0x5ad1e6)),
    ("Frutexa", Rgb::hex(0x8fd14f)),
    ("Fumerola", Rgb::hex(0xff8c42)),
    ("Fungoida", Rgb::hex(0xe86ad8)),
    ("Osseus", Rgb::hex(0xe8e2c8)),
    ("Radicoida", Rgb::hex(0xc77d4e)),
    ("Recepta", Rgb::hex(0xffd84a)),
    ("Sinuous Tubers", Rgb::hex(0xff4f4f)),
    ("Stratum", Rgb::hex(0x6fbf8f)),
    ("Tubus", Rgb::hex(0x7fa6ff)),
    ("Tussock", Rgb::hex(0xb7d96b)),
];

pub fn genus_rgb(genus: &str) -> Rgb {
    GENUS_RGB.iter().find(|(g, _)| *g == genus).map_or(EXO_DNA, |(_, rgb)| *rgb)
}
pub const SIGNAL_PEN_DIV: i32 = 4;
pub const TOP_FONT_DROP: i32 = 2;

pub const FONT_PT: i32 = 11;
pub const BAR_FONT_RISE: i32 = 3;
pub const CLOCK_GAP_CHARS: i32 = 2;
pub const RANGE_LABEL: &str = "Jump";
pub const REFERENCE_HEIGHT: i32 = 1440;
pub const MIN_AUTO_SCALE: f64 = 0.5;

pub const PAD_X: i32 = 6;
pub const FOOTER_GAP: i32 = 7;
pub const EDGE_MARGIN: i32 = 8;
pub const GAME_NAME_BOTTOM: i32 = 80;
pub const GAME_NAME_CHAR_W: i32 = 19;
pub const GAME_ALLEGIANCE_CHARS: i32 = 14;

pub const MIN_SHOWN_PROBABILITY: f64 = 0.01;

pub const GRADIENT: [Rgb; 10] = [
    Rgb::hex(0xff4d4d),
    Rgb::hex(0xff6a3d),
    Rgb::hex(0xff8730),
    Rgb::hex(0xffa424),
    Rgb::hex(0xffc01a),
    Rgb::hex(0xffd633),
    Rgb::hex(0xe8e04a),
    Rgb::hex(0xc2e04f),
    Rgb::hex(0x8ed957),
    Rgb::hex(0x39ff14),
];
pub const GRADIENT_MIN: f64 = 0.05;
pub const GRADIENT_MAX: f64 = 0.60;

pub const FLASH_CONFIRM: Rgb = Rgb::hex(0xffffff);
pub const FLASH_APPEAR: Rgb = Rgb::hex(0xbfe8ff);
pub const FLASH_COPIED: Rgb = Rgb::hex(0xffd27f);
pub const FLASH_STEPS: u32 = 12;
pub const FLASH_STEP_MS: u32 = 60;

pub const COUNT_GRADIENT_MIN: f64 = 0.1;
pub const COUNT_GRADIENT_MAX: f64 = 100.0;

pub fn blend(start: Rgb, end: Rgb, t: f64) -> Rgb {
    let mix = |a: u8, b: u8| round_half_even(a as f64 + (b as f64 - a as f64) * t) as u8;
    Rgb(mix(start.0, end.0), mix(start.1, end.1), mix(start.2, end.2))
}

pub fn round_half_even(v: f64) -> f64 {
    let r = v.round();
    if (v - v.trunc()).abs() == 0.5 && r % 2.0 != 0.0 { r - v.signum() } else { r }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_star_takes_its_kind_or_its_letter_colour() {
        assert_eq!(star_colour("H"), Some(STAR_BLACK_HOLE));
        assert_eq!(star_colour("N"), Some(STAR_NEUTRON));
        assert_eq!(star_colour("AeBe"), Some(STAR_PROTO));
        assert_eq!(star_colour("TTS"), Some(STAR_PROTO));
        assert_eq!(star_colour("K"), Some(STAR_K_TYPE));
        assert_eq!(star_colour("M_RedGiant"), Some(STAR_M_TYPE));
        assert_eq!(star_colour("B_BlueWhiteSuperGiant"), Some(STAR_B_TYPE));
        assert_eq!(star_colour("O_BlueWhiteSuperGiant"), Some(STAR_O_TYPE));
        assert_eq!(star_colour("DAV"), Some(STAR_WHITE_DWARF));
        assert_eq!(star_colour("Q"), None);
    }
}
