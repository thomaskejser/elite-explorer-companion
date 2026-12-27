use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

const CSV: &str = include_str!("../assets/alien_sites.csv");
const FIELDS: usize = 9;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum SiteType {
    GuardianStructure,
    GuardianRuins,
    GuardianBeacon,
    ThargoidStructure,
    ThargoidSpire,
    ThargoidBarnacle,
    ThargoidWreck,
    CausticGenerator,
}

pub const SITE_TYPES: [SiteType; 8] = [
    SiteType::GuardianStructure,
    SiteType::GuardianRuins,
    SiteType::GuardianBeacon,
    SiteType::ThargoidStructure,
    SiteType::ThargoidSpire,
    SiteType::ThargoidBarnacle,
    SiteType::ThargoidWreck,
    SiteType::CausticGenerator,
];

impl SiteType {
    pub fn title(self) -> &'static str {
        match self {
            SiteType::GuardianStructure => "Guardian structure (blueprints)",
            SiteType::GuardianRuins => "Guardian ruins (materials)",
            SiteType::GuardianBeacon => "Guardian beacon",
            SiteType::ThargoidStructure => "Thargoid structure",
            SiteType::ThargoidSpire => "Thargoid spire site",
            SiteType::ThargoidBarnacle => "Thargoid barnacles",
            SiteType::ThargoidWreck => "Thargoid shipwreck",
            SiteType::CausticGenerator => "Thargoid caustic generator",
        }
    }

    fn holds(self, kind: &str) -> bool {
        match sign_of(kind) {
            Some(SiteType::GuardianRuins) => matches!(self, SiteType::GuardianRuins | SiteType::GuardianStructure),
            Some(sign) => sign == self,
            None => matches!(self, SiteType::ThargoidStructure | SiteType::ThargoidSpire | SiteType::ThargoidBarnacle),
        }
    }
}

pub struct Site {
    pub site: SiteType,
    pub system: String,
    pub body: String,
    pub kinds: Vec<String>,
    pub reports: i64,
    pub last_reported: String,
    pub pos: [f64; 3],
}

impl Site {
    pub fn name(&self) -> &str {
        if self.body.starts_with(&self.system) { &self.body } else { &self.system }
    }
}

struct Report {
    kind: String,
    reports: i64,
    last_reported: String,
    pos: [f64; 3],
}

fn sign_of(kind: &str) -> Option<SiteType> {
    Some(match kind {
        "Guardian Data Terminal (blueprints)" | "Guardian Pylon" => SiteType::GuardianStructure,
        "Guardian Codex" | "Guardian Relic Tower (materials)" | "Guardian Sentinel" => SiteType::GuardianRuins,
        "Guardian Beacon" => SiteType::GuardianBeacon,
        "Thargoid Device" | "Thargoid Uplink Device" | "Thargoid Pod" | "Thargoid Scavengers" => SiteType::ThargoidStructure,
        "Primary Thargoid Spire" | "Major Thargoid Spire" | "Minor Thargoid Spire" | "Thargoid Spire" | "Thargoid Spires" | "Coral Root"
        | "Coral Tree" | "Thargoid Banshees" | "Thargoid Barnacle Matrix" | "Thargoid Mega Barnacles" | "Toughened Spear Roots" => {
            SiteType::ThargoidSpire
        }
        "Common Thargoid Barnacle" | "Large Thargoid Barnacle" => SiteType::ThargoidBarnacle,
        "Thargoid Interceptor Shipwreck" | "Thargoid Scout Shipwreck" => SiteType::ThargoidWreck,
        "Thargoid Caustic Generator" => SiteType::CausticGenerator,
        "Thargoid Barnacle Barbs" => return None,
        _ => panic!("assets/alien_sites.csv: no site type for {kind}"),
    })
}

fn types_of<'a>(kinds: impl Iterator<Item = &'a str>) -> BTreeSet<SiteType> {
    let mut types: BTreeSet<SiteType> = kinds.filter_map(sign_of).collect();
    if types.contains(&SiteType::GuardianStructure) {
        types.remove(&SiteType::GuardianRuins);
    }
    if types.is_empty() {
        types.insert(SiteType::ThargoidBarnacle);
    }
    types
}

fn parse() -> Vec<Site> {
    let mut bodies: BTreeMap<(String, String), Vec<Report>> = BTreeMap::new();
    for line in CSV.lines().skip(1).filter(|l| !l.trim().is_empty()) {
        let f: Vec<&str> = line.trim_end().split(',').collect();
        assert_eq!(f.len(), FIELDS, "assets/alien_sites.csv: {line}");
        let num = |s: &str| s.parse::<f64>().unwrap_or_else(|_| panic!("assets/alien_sites.csv: {line}"));
        bodies.entry((f[2].to_string(), f[3].to_string())).or_default().push(Report {
            kind: f[1].to_string(),
            reports: num(f[4]) as i64,
            last_reported: f[5].to_string(),
            pos: [num(f[6]), num(f[7]), num(f[8])],
        });
    }
    let mut sites = Vec::new();
    for ((system, body), reports) in &bodies {
        for site in types_of(reports.iter().map(|r| r.kind.as_str())) {
            let of_type: Vec<&Report> = reports.iter().filter(|r| site.holds(&r.kind)).collect();
            sites.push(Site {
                site,
                system: system.clone(),
                body: body.clone(),
                kinds: of_type.iter().map(|r| r.kind.clone()).collect(),
                reports: of_type.iter().map(|r| r.reports).sum(),
                last_reported: of_type.iter().map(|r| r.last_reported.clone()).max().unwrap_or_default(),
                pos: reports[0].pos,
            });
        }
    }
    sites
}

pub fn sites() -> &'static [Site] {
    static ALL: OnceLock<Vec<Site>> = OnceLock::new();
    ALL.get_or_init(parse)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_type_has_sites_and_every_site_has_its_reports() {
        for t in SITE_TYPES {
            assert!(sites().iter().any(|s| s.site == t), "{t:?}");
        }
        assert!(sites().iter().all(|s| !s.kinds.is_empty() && s.reports > 0 && !s.last_reported.is_empty()));
    }

    #[test]
    fn a_body_is_typed_by_what_stands_on_it() {
        let types = |kinds: &[&str]| types_of(kinds.iter().copied()).into_iter().collect::<Vec<_>>();
        assert_eq!(types(&["Guardian Codex", "Guardian Relic Tower (materials)"]), [SiteType::GuardianRuins]);
        assert_eq!(types(&["Guardian Codex", "Guardian Data Terminal (blueprints)"]), [SiteType::GuardianStructure]);
        assert_eq!(types(&["Thargoid Barnacle Barbs"]), [SiteType::ThargoidBarnacle]);
        assert_eq!(types(&["Thargoid Barnacle Barbs", "Thargoid Pod"]), [SiteType::ThargoidStructure]);
        assert_eq!(types(&["Guardian Codex", "Thargoid Interceptor Shipwreck"]), [SiteType::GuardianRuins, SiteType::ThargoidWreck]);
    }
}
