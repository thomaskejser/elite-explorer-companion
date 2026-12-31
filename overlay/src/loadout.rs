use std::collections::HashMap;
use std::io::Write;
use std::sync::OnceLock;

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE;
use flate2::Compression;
use flate2::write::GzEncoder;
use serde_json::Value;

use crate::ship;
use crate::table::{light_years, thousands_i};

const MODULES: &str = include_str!("../assets/modules.csv");
const SHIPS: &str = include_str!("../assets/ships.csv");
const BLUEPRINTS: &str = include_str!("../assets/blueprints.csv");
const EDSY: &str = "https://edsy.org/#/I=";
const CARGO_HATCH: &str = "modularcargobaydoor";
const UNRATED: &str = "I";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    PulseLaser,
    BurstLaser,
    BeamLaser,
    MultiCannon,
    Cannon,
    FragmentCannon,
    RailGun,
    Plasma,
    ShockCannon,
    Missile,
    Torpedo,
    Mine,
    Flak,
    MiningLaser,
    Abrasion,
    Seismic,
    SubSurface,
    HeatSink,
    Chaff,
    ShieldBooster,
    PointDefence,
    Countermeasure,
    WarrantScanner,
    CargoScanner,
    WakeScanner,
    PulseWave,
    XenoScanner,
    CausticSink,
    FieldNeutraliser,
    Jammer,
    Armour,
    PowerPlant,
    Thrusters,
    FrameShiftDrive,
    LifeSupport,
    Distributor,
    Sensors,
    FuelTank,
    FuelScoop,
    FsdBooster,
    ShieldGenerator,
    ShieldCells,
    ShieldReinforcement,
    HullReinforcement,
    ModuleReinforcement,
    FieldMaintenance,
    CargoRack,
    CargoHatch,
    Refinery,
    VehicleHangar,
    FighterHangar,
    Cabin,
    Collector,
    Prospector,
    RepairLimpet,
    FuelLimpet,
    HatchBreaker,
    Decontamination,
    ReconLimpet,
    ResearchLimpet,
    MultiLimpet,
    Interdictor,
    SurfaceScanner,
    DiscoveryScanner,
    DockingComputer,
    SupercruiseAssist,
    ApproachSuite,
    Stabiliser,
    Other,
}

pub const PARTS: [(Part, &str, &[&str]); 69] = [
    (Part::BurstLaser, "Burst laser", &["hpt_pulselaserburst"]),
    (Part::PulseLaser, "Pulse laser", &["hpt_pulselaser"]),
    (Part::BeamLaser, "Beam laser", &["hpt_beamlaser"]),
    (Part::MultiCannon, "Multi-cannon", &["hpt_multicannon", "hpt_atmulticannon"]),
    (Part::Cannon, "Cannon", &["hpt_cannon"]),
    (Part::FragmentCannon, "Fragment or shard cannon", &["hpt_slugshot", "hpt_guardian_shardcannon"]),
    (Part::RailGun, "Rail gun or gauss cannon", &["hpt_railgun", "hpt_guardian_gausscannon"]),
    (Part::Plasma, "Plasma accelerator or charger", &["hpt_plasmaaccelerator", "hpt_guardian_plasmalauncher"]),
    (Part::ShockCannon, "Shock cannon", &["hpt_plasmashockcannon", "hpt_mkiiplasmashock"]),
    (Part::Missile, "Missile rack", &["hpt_basicmissilerack", "hpt_dumbfiremissilerack", "hpt_drunkmissilerack", "hpt_atdumbfiremissile", "hpt_causticmissile"]),
    (Part::Torpedo, "Torpedo pylon", &["hpt_advancedtorppylon", "hpt_atventdisruptorpylon"]),
    (Part::Mine, "Mine launcher", &["hpt_minelauncher", "hpt_fsddestabiliserminelauncher"]),
    (Part::Flak, "Flak or flechette launcher", &["hpt_flakmortar", "hpt_flechettelauncher"]),
    (Part::MiningLaser, "Mining laser", &["hpt_mininglaser", "hpt_miningtoolv2"]),
    (Part::Abrasion, "Abrasion blaster", &["hpt_mining_abrblstr"]),
    (Part::Seismic, "Seismic charge launcher", &["hpt_mining_seismchrgwarhd"]),
    (Part::SubSurface, "Sub-surface missile", &["hpt_mining_subsurfdispmisle", "hpt_human_extraction"]),
    (Part::HeatSink, "Heat sink launcher", &["hpt_heatsinklauncher"]),
    (Part::Chaff, "Chaff launcher", &["hpt_chafflauncher"]),
    (Part::ShieldBooster, "Shield booster", &["hpt_shieldbooster"]),
    (Part::PointDefence, "Point defence", &["hpt_plasmapointdefence"]),
    (Part::Countermeasure, "Electronic countermeasure", &["hpt_electroniccountermeasure"]),
    (Part::WarrantScanner, "Kill warrant scanner", &["hpt_crimescanner"]),
    (Part::CargoScanner, "Cargo scanner", &["hpt_cargoscanner"]),
    (Part::WakeScanner, "Wake scanner", &["hpt_cloudscanner"]),
    (Part::PulseWave, "Pulse wave analyser", &["hpt_mrascanner"]),
    (Part::XenoScanner, "Xeno scanner", &["hpt_xenoscanner"]),
    (Part::CausticSink, "Caustic sink launcher", &["hpt_causticsinklauncher"]),
    (Part::FieldNeutraliser, "Field or pulse neutraliser", &["hpt_antiunknownshutdown"]),
    (Part::Jammer, "Scanner jammer", &["hpt_scanjammer", "hpt_manifestscanneutraliser"]),
    (Part::Armour, "Bulkheads", &["_armour_"]),
    (Part::PowerPlant, "Power plant", &["int_powerplant", "int_guardianpowerplant"]),
    (Part::Thrusters, "Thrusters", &["int_engine", "int_mkiiagileboost_engine"]),
    (Part::FrameShiftDrive, "Frame shift drive", &["int_hyperdrive"]),
    (Part::LifeSupport, "Life support", &["int_lifesupport"]),
    (Part::Distributor, "Power distributor", &["int_powerdistributor", "int_guardianpowerdistributor"]),
    (Part::Sensors, "Sensors", &["int_sensors"]),
    (Part::FuelTank, "Fuel tank", &["int_fueltank"]),
    (Part::FuelScoop, "Fuel scoop", &["int_fuelscoop"]),
    (Part::FsdBooster, "Guardian FSD booster", &["int_guardianfsdbooster"]),
    (Part::ShieldGenerator, "Shield generator", &["int_shieldgenerator"]),
    (Part::ShieldCells, "Shield cell bank", &["int_shieldcellbank"]),
    (Part::ShieldReinforcement, "Shield reinforcement", &["int_guardianshieldreinforcement"]),
    (Part::HullReinforcement, "Hull reinforcement", &["int_hullreinforcement", "int_guardianhullreinforcement", "int_metaalloyhullreinforcement"]),
    (Part::ModuleReinforcement, "Module reinforcement", &["int_modulereinforcement", "int_guardianmodulereinforcement"]),
    (Part::FieldMaintenance, "Auto field-maintenance unit", &["int_repairer"]),
    (Part::CargoRack, "Cargo rack", &["int_cargorack", "int_largecargorack", "int_corrosionproofcargorack"]),
    (Part::CargoHatch, "Cargo hatch", &[CARGO_HATCH]),
    (Part::Refinery, "Refinery", &["int_refinery"]),
    (Part::VehicleHangar, "Planetary vehicle hangar", &["int_buggybay", "int_largebuggybay", "int_mkiilargebuggybay"]),
    (Part::FighterHangar, "Vessel hangar", &["int_fighterbay"]),
    (Part::Cabin, "Passenger cabin", &["int_passengercabin", "int_mkii_passengercabin"]),
    (Part::Collector, "Collector limpets", &["int_dronecontrol_collection"]),
    (Part::Prospector, "Prospector limpets", &["int_dronecontrol_prospector"]),
    (Part::RepairLimpet, "Repair limpets", &["int_dronecontrol_repair"]),
    (Part::FuelLimpet, "Fuel transfer limpets", &["int_dronecontrol_fueltransfer"]),
    (Part::HatchBreaker, "Hatch breaker limpets", &["int_dronecontrol_resourcesiphon"]),
    (Part::Decontamination, "Decontamination limpets", &["int_dronecontrol_decontamination"]),
    (Part::ReconLimpet, "Recon limpets", &["int_dronecontrol_recon"]),
    (Part::ResearchLimpet, "Research limpets", &["int_dronecontrol_unkvesselresearch"]),
    (Part::MultiLimpet, "Multi limpet controller", &["int_multidronecontrol"]),
    (Part::Interdictor, "Frame shift drive interdictor", &["int_fsdinterdictor"]),
    (Part::SurfaceScanner, "Detailed surface scanner", &["int_detailedsurfacescanner"]),
    (Part::DiscoveryScanner, "Discovery scanner", &["int_stellarbodydiscoveryscanner"]),
    (Part::DockingComputer, "Docking computer", &["int_dockingcomputer"]),
    (Part::SupercruiseAssist, "Supercruise assist", &["int_supercruiseassist"]),
    (Part::ApproachSuite, "Planetary approach suite", &["int_planetapproachsuite"]),
    (Part::Stabiliser, "Weapon or emissions stabiliser", &["int_expmodulestabiliser", "int_silentrunning"]),
    (Part::Other, "Any other module", &[]),
];

const GRADED: [(&str, &str, &str); 45] = [
    ("hpt_multicannon", "_advanced", "Advanced multi-cannon"),
    ("hpt_dumbfiremissilerack", "_advanced", "Advanced missile rack"),
    ("int_shieldgenerator", "_fast", "Bi-weave shield generator"),
    ("int_shieldgenerator", "_strong", "Prismatic shield generator"),
    ("hpt_pulselaserburst", "", "Burst laser"),
    ("hpt_pulselaser", "", "Pulse laser"),
    ("hpt_beamlaser", "", "Beam laser"),
    ("hpt_multicannon", "", "Multi-cannon"),
    ("hpt_cannon", "", "Cannon"),
    ("hpt_slugshot", "", "Fragment cannon"),
    ("hpt_railgun", "", "Rail gun"),
    ("hpt_plasmaaccelerator", "", "Plasma accelerator"),
    ("hpt_basicmissilerack", "", "Missile rack"),
    ("hpt_dumbfiremissilerack", "", "Missile rack"),
    ("hpt_drunkmissilerack", "", "Missile rack"),
    ("hpt_advancedtorppylon", "", "Torpedo pylon"),
    ("hpt_minelauncher", "", "Mine launcher"),
    ("hpt_heatsinklauncher", "", "Heat sink launcher"),
    ("hpt_causticsinklauncher", "", "Caustic sink launcher"),
    ("hpt_chafflauncher", "", "Chaff launcher"),
    ("hpt_shieldbooster", "", "Shield booster"),
    ("hpt_plasmapointdefence", "", "Point defence"),
    ("hpt_electroniccountermeasure", "", "Electronic countermeasure"),
    ("hpt_crimescanner", "", "Kill warrant scanner"),
    ("hpt_cargoscanner", "", "Manifest scanner"),
    ("hpt_cloudscanner", "", "Frame shift wake scanner"),
    ("_armour_", "", "Bulkheads"),
    ("int_powerplant", "", "Power plant"),
    ("int_engine", "", "Thrusters"),
    ("int_mkiiagileboost_engine", "", "Thrusters"),
    ("int_hyperdrive", "", "Frame shift drive"),
    ("int_lifesupport", "", "Life support"),
    ("int_powerdistributor", "", "Power distributor"),
    ("int_sensors", "", "Sensors"),
    ("int_fuelscoop", "", "Fuel scoop"),
    ("int_shieldgenerator", "", "Shield generator"),
    ("int_hullreinforcement", "", "Hull reinforcement package"),
    ("int_repairer", "", "Auto field-maintenance unit"),
    ("int_refinery", "", "Refinery"),
    ("int_fsdinterdictor", "", "FSD interdictor"),
    ("int_detailedsurfacescanner", "", "Detailed surface scanner"),
    ("int_dronecontrol_collection", "", "Collector limpet controller"),
    ("int_dronecontrol_prospector", "", "Prospector limpet controller"),
    ("int_dronecontrol_fueltransfer", "", "Fuel transfer limpet controller"),
    ("int_dronecontrol_resourcesiphon", "", "Hatch breaker limpet controller"),
];

fn graded(item: &str) -> Option<&'static str> {
    GRADED.iter().find(|(stem, end, _)| item.contains(stem) && item.ends_with(end)).map(|(.., name)| *name)
}

pub fn part(item: &str) -> Part {
    PARTS.iter().find(|(_, _, stems)| stems.iter().any(|s| item.contains(s))).map_or(Part::Other, |(p, ..)| *p)
}

struct Module {
    name: &'static str,
    mount: &'static str,
    size: String,
}

fn lines(csv: &'static str) -> impl Iterator<Item = Vec<&'static str>> {
    csv.lines().skip(1).map(|l| l.trim_end().split(',').collect())
}

fn modules() -> &'static HashMap<&'static str, Module> {
    static ALL: OnceLock<HashMap<&str, Module>> = OnceLock::new();
    ALL.get_or_init(|| {
        lines(MODULES)
            .map(|f| {
                let size = if f[4] == UNRATED { String::new() } else { format!("{}{}", f[3], f[4]) };
                (f[0], Module { name: f[1], mount: f[2], size })
            })
            .collect()
    })
}

fn named(csv: &'static str, key: &str) -> Option<&'static str> {
    let key = key.to_lowercase();
    lines(csv).find(|f| f[0] == key).map(|f| f[1])
}

fn spaced(symbol: &str) -> String {
    let mut out = String::new();
    for (i, c) in symbol.replace('_', " ").chars().enumerate() {
        if i > 0 && c.is_uppercase() && !out.ends_with(|p: char| p == ' ' || p.is_uppercase()) {
            out.push(' ');
        }
        out.push(c);
    }
    let mut chars = out.trim().chars();
    chars.next().map_or(String::new(), |c| c.to_uppercase().chain(chars).collect())
}

fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key).and_then(Value::as_str).unwrap_or("")
}

#[derive(Clone, Debug, PartialEq)]
pub struct Fitted {
    pub slot: String,
    pub graded: Option<&'static str>,
    pub part: Part,
    pub size: String,
    pub name: String,
    pub engineering: String,
    pub on: bool,
}

fn engineering(module: &Value) -> String {
    let Some(e) = module.get("Engineering") else { return String::new() };
    let blueprint = text(e, "BlueprintName");
    let name = named(BLUEPRINTS, blueprint).map_or_else(|| spaced(blueprint.split_once('_').map_or(blueprint, |(_, b)| b)), str::to_string);
    let grade = e.get("Level").and_then(Value::as_i64).map_or(String::new(), |g| format!(" G{g}"));
    let effect = match text(e, "ExperimentalEffect_Localised") {
        "" => spaced(text(e, "ExperimentalEffect").trim_start_matches("special_")),
        shown => shown.to_string(),
    };
    if effect.is_empty() { format!("{name}{grade}") } else { format!("{name}{grade}  \u{00B7}  {effect}") }
}

fn fitted(module: &Value) -> Fitted {
    let item = ship::item(module);
    let known = modules().get(item.as_str());
    let name = match known {
        Some(m) if m.mount.is_empty() => m.name.to_string(),
        Some(m) => format!("{}, {}", m.name, m.mount.to_lowercase()),
        None if item.starts_with(CARGO_HATCH) => "Cargo Hatch".to_string(),
        None => spaced(item.trim_start_matches("int_").trim_start_matches("hpt_")),
    };
    Fitted {
        slot: text(module, "Slot").to_string(),
        graded: graded(&item),
        part: part(&item),
        size: known.map_or(String::new(), |m| m.size.clone()),
        name,
        engineering: engineering(module),
        on: module.get("On").and_then(Value::as_bool).unwrap_or(true),
    }
}

fn is_component(module: &Value) -> bool {
    let item = ship::item(module);
    item.starts_with("int_") || item.starts_with("hpt_") || item.contains("_armour_") || item.starts_with(CARGO_HATCH)
}

const GROUPS: [&str; 4] = ["Hardpoints", "Utility mounts", "Core internals", "Optional internals"];
const CORE: [&str; 8] = ["Armour", "PowerPlant", "MainEngines", "FrameShiftDrive", "LifeSupport", "PowerDistributor", "Radar", "FuelTank"];

fn group(slot: &str) -> usize {
    if slot.starts_with("TinyHardpoint") {
        1
    } else if slot.contains("Hardpoint") {
        0
    } else if CORE.contains(&slot) {
        2
    } else {
        3
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Loadout {
    pub ship: String,
    pub name: String,
    pub facts: Vec<(&'static str, String)>,
    pub groups: Vec<(&'static str, Vec<Fitted>)>,
    pub link: String,
}

impl Loadout {
    pub fn of(event: &Value) -> Loadout {
        let mut groups: Vec<(&str, Vec<Fitted>)> = GROUPS.map(|g| (g, Vec::new())).to_vec();
        for m in ship::modules(event).filter(|m| is_component(m)) {
            groups[group(text(m, "Slot"))].1.push(fitted(m));
        }
        groups.retain(|(_, rows)| !rows.is_empty());
        let symbol = text(event, "Ship");
        let name = [text(event, "ShipName").trim(), text(event, "ShipIdent").trim()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("  \u{00B7}  ");
        Loadout { ship: named(SHIPS, symbol).map_or_else(|| spaced(symbol), str::to_string), name, facts: facts(event), groups, link: edsy(event) }
    }
}

fn facts(event: &Value) -> Vec<(&'static str, String)> {
    let number = |key: &str| event.get(key).and_then(Value::as_f64);
    let whole = |v: f64| thousands_i(v.round() as i64);
    let fuel = event.get("FuelCapacity").and_then(|f| f.get("Main")).and_then(Value::as_f64);
    let value = number("HullValue").unwrap_or(0.0) + number("ModulesValue").unwrap_or(0.0);
    [
        ("Jump, full tank", ship::jump_range(event).map(|r| format!("{} Ly", light_years(r)))),
        ("Longest jump", number("MaxJumpRange").map(|r| format!("{} Ly", light_years(r)))),
        ("Unladen mass", number("UnladenMass").map(|m| format!("{} t", whole(m)))),
        ("Fuel", fuel.map(|f| format!("{} t", whole(f)))),
        ("Cargo", number("CargoCapacity").map(|c| format!("{} t", whole(c)))),
        ("Value", (value > 0.0).then(|| format!("{} Cr", whole(value)))),
        ("Rebuy", number("Rebuy").map(|r| format!("{} Cr", whole(r)))),
    ]
    .into_iter()
    .filter_map(|(label, v)| Some((label, v?)))
    .collect()
}

fn edsy(event: &Value) -> String {
    let mut event = event.clone();
    if let Some(all) = event.get_mut("Modules").and_then(Value::as_array_mut) {
        all.retain(is_component);
    }
    let mut gz = GzEncoder::new(Vec::new(), Compression::best());
    let packed = gz.write_all(event.to_string().as_bytes()).and_then(|()| gz.finish()).expect("writing to memory cannot fail");
    format!("{EDSY}{}", URL_SAFE.encode(packed).replace('=', "%3D"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn event() -> Value {
        json!({
            "event": "Loadout", "Ship": "explorer_nx", "ShipName": "Testbed", "ShipIdent": "TE-01", "CargoCapacity": 4, "Rebuy": 1234567,
            "Modules": [
                { "Slot": "Armour", "Item": "explorer_nx_armour_grade1", "On": true },
                { "Slot": "PaintJob", "Item": "paintjob_explorer_nx_test", "On": true },
                { "Slot": "MainEngines", "Item": "Int_Engine_Size7_Class5_GravityOptimised_MkII", "On": true,
                  "Engineering": { "BlueprintName": "Engine_Dirty", "Level": 5, "ExperimentalEffect": "special_engine_overloaded", "ExperimentalEffect_Localised": "Drag Drives" } },
                { "Slot": "Slot08_Size4", "Item": "int_repairer_size4_class5", "On": false },
                { "Slot": "Slot01_Size7", "Item": "int_fuelscoop_size7_class5", "On": true, "Engineering": { "BlueprintName": "FuelScoop_Efficiency", "Level": 3 } },
                { "Slot": "MediumHardpoint1", "Item": "hpt_beamlaser_gimbal_medium", "On": true },
                { "Slot": "TinyHardpoint1", "Item": "hpt_heatsinklauncher_turret_tiny", "On": true },
                { "Slot": "Slot09_Size1", "Item": "int_newThing_size1", "On": true },
                { "Slot": "CargoHatch", "Item": "modularcargobaydoorfdl", "On": true }
            ]
        })
    }

    #[test]
    fn every_module_the_game_sells_has_an_icon_and_every_part_a_place_in_the_list() {
        for symbol in modules().keys() {
            assert_ne!(part(symbol), Part::Other, "{symbol}");
        }
        for (i, (p, label, _)) in PARTS.iter().enumerate() {
            assert!(!PARTS[..i].iter().any(|(q, ..)| q == p), "{label} is listed twice");
        }
        for (p, label, stems) in PARTS {
            assert!(stems.iter().all(|s| part(s) == p), "{label} is hidden by an earlier entry");
        }
    }

    #[test]
    fn the_modules_an_engineer_takes_to_grade_5_name_that_engineers_work() {
        let known = crate::engineers::graded_modules();
        let named: std::collections::BTreeSet<&str> = modules().keys().filter_map(|m| graded(m)).collect();
        assert_eq!(named, known);
        assert_eq!(graded("int_shieldgenerator_size5_class3_fast"), Some("Bi-weave shield generator"));
        assert_eq!(graded("int_shieldgenerator_size5_class2"), Some("Shield generator"));
        assert_eq!(graded("hpt_atmulticannon_fixed_large"), None);
        assert_eq!(graded("int_guardianpowerplant_size5_class5"), None);
        assert_eq!(graded("int_cargorack_size2_class1"), None);
    }

    #[test]
    fn a_loadout_lists_components_by_slot_group_and_leaves_out_decoration() {
        let l = Loadout::of(&event());
        assert_eq!((l.ship.as_str(), l.name.as_str()), ("Caspian Explorer", "Testbed  \u{00B7}  TE-01"));
        let shown: Vec<(&str, Vec<String>)> = l.groups.iter().map(|(g, rows)| (*g, rows.iter().map(|r| format!("{} {}", r.size, r.name).trim().to_string()).collect())).collect();
        assert_eq!(shown[0], ("Hardpoints", vec!["2D Beam Laser, gimballed".to_string()]));
        assert_eq!(shown[1], ("Utility mounts", vec!["Heat Sink Launcher".to_string()]));
        assert_eq!(shown[2], ("Core internals", vec!["1C Mk II Ablative Lightweight Alloys".to_string(), "7A Mk II Gravity Optimised Thrusters".to_string()]));
        assert_eq!(shown[3].1, ["4A Auto Field-Maintenance Unit", "7A Fuel Scoop", "Newthing size1", "Cargo Hatch"]);
        assert_eq!(l.groups[2].1[1].engineering, "Dirty G5  \u{00B7}  Drag Drives");
        assert_eq!(l.groups[3].1[1].engineering, "Efficiency G3");
        assert!(!l.groups[3].1[0].on);
        assert!(l.facts.contains(&("Rebuy", "1,234,567 Cr".to_string())));
    }

    #[test]
    fn the_edsy_link_unpacks_to_the_loadout_without_decoration() {
        let link = Loadout::of(&event()).link;
        let packed = URL_SAFE.decode(link.strip_prefix(EDSY).unwrap().replace("%3D", "=")).unwrap();
        let mut text = String::new();
        std::io::Read::read_to_string(&mut flate2::read::GzDecoder::new(packed.as_slice()), &mut text).unwrap();
        let back: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(back["Ship"], "explorer_nx");
        assert_eq!(back["Modules"].as_array().unwrap().len(), 8);
        assert_eq!(back["Modules"][1], event()["Modules"][2]);
    }
}
