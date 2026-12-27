pub const CATALOG_SIGHTS: &str = "Catalog sights";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Catalogue {
    Poi,
    Geology,
    Bodies,
    Stars,
}

pub const CATALOGUES: [Catalogue; 4] = [Catalogue::Poi, Catalogue::Geology, Catalogue::Bodies, Catalogue::Stars];

#[derive(Clone, Debug)]
pub struct Kind {
    pub codex: String,
    pub entry: String,
    pub systems: i64,
    pub nearest: String,
    pub ly: Option<f64>,
    pub logged: bool,
    pub logged_anywhere: bool,
}

#[derive(Clone, Debug)]
pub struct Region {
    pub id: u8,
    pub name: String,
    pub kinds: Vec<Kind>,
}

#[derive(Clone, Debug)]
pub struct Site {
    pub codex: String,
    pub label: String,
    pub system: String,
    pub pos: [f64; 3],
}

#[derive(Clone, Debug)]
pub struct GreenGiant {
    pub system: String,
    pub predicted: bool,
    pub detail: String,
    pub pos: [f64; 3],
}

impl Kind {
    pub fn is_sight(&self) -> bool {
        self.codex == CATALOG_SIGHTS
    }

    pub fn wanted(&self, never_only: bool) -> bool {
        if never_only { !self.is_sight() && !self.logged_anywhere } else { !self.logged }
    }
}

impl Region {
    pub fn wanted(&self, never_only: bool) -> impl Iterator<Item = &Kind> {
        self.kinds.iter().filter(move |k| k.wanted(never_only))
    }

    pub fn missing(&self, never_only: bool) -> usize {
        self.wanted(never_only).filter(|k| !k.is_sight()).count()
    }

    pub fn reported(&self) -> usize {
        self.kinds.iter().filter(|k| !k.is_sight()).count()
    }
}

impl Catalogue {
    pub fn category(self) -> &'static str {
        match self {
            Catalogue::Poi => "Phenomena",
            Catalogue::Geology => "Geology",
            Catalogue::Bodies => "Planets",
            Catalogue::Stars => "Stars",
        }
    }

    pub fn noun(self) -> &'static str {
        match self {
            Catalogue::Poi => "POI types",
            Catalogue::Geology => "geology types",
            Catalogue::Bodies => "planet types",
            Catalogue::Stars => "star types",
        }
    }

    pub fn has_sectors(self) -> bool {
        self == Catalogue::Poi
    }

    pub fn groups(self) -> &'static [(&'static str, usize)] {
        match self {
            Catalogue::Poi => &[
                ("Crystals and minerals", 0),
                ("Lagrange clouds", 1),
                ("Anomalies", 2),
                ("Space plants", 3),
                ("Seed pods", 4),
                ("Molluscs", 5),
                (CATALOG_SIGHTS, 6),
            ],
            Catalogue::Geology => &[("Geysers", 0), ("Fumaroles", 1), ("Gas vents", 3), ("Lava spouts", 7)],
            Catalogue::Bodies => &[
                ("Earth-like, water and ammonia", 0),
                ("Icy worlds", 1),
                ("Rocky worlds", 2),
                ("Metal worlds", 4),
                ("Green gas giants", 5),
                ("Other gas giants", 7),
            ],
            Catalogue::Stars => &[
                ("Main sequence", 6),
                ("Giants and supergiants", 7),
                ("Brown dwarfs", 4),
                ("Protostars", 5),
                ("White dwarfs", 1),
                ("Carbon stars", 3),
                ("Wolf-Rayet stars", 0),
                ("Neutron stars, black holes", 2),
            ],
        }
    }

    pub fn group_of(self, entry: &str) -> usize {
        let has = |word: &str| entry.to_ascii_lowercase().contains(word);
        match self {
            Catalogue::Poi => match () {
                _ if entry == CATALOG_SIGHTS => 6,
                _ if has("anomaly") => 2,
                _ if has("lagrange") => 1,
                _ if has("mollusc") => 5,
                _ if has(" pod") => 4,
                _ if has(" tree") || has("void heart") => 3,
                _ => 0,
            },
            Catalogue::Geology => match () {
                _ if has("geyser") => 0,
                _ if has("fumarole") => 1,
                _ if has("gas vent") => 2,
                _ => 3,
            },
            Catalogue::Bodies => match () {
                _ if has("green ") => 4,
                _ if has("giant") => 5,
                _ if has("earth-like") || has("water world") || has("ammonia world") => 0,
                _ if has("icy") || has("rocky ice") => 1,
                _ if has("metal") => 3,
                _ => 2,
            },
            Catalogue::Stars => {
                let class = entry.split(' ').next().unwrap_or("");
                match class {
                    "Neutron" | "Black" | "Supermassive" => 7,
                    "AEBE" | "T" if class == "AEBE" || has("tauri") => 3,
                    "L" | "T" | "Y" => 2,
                    "C" | "CJ" | "CN" | "CH" | "CHD" | "MS" | "S" => 5,
                    _ if class.starts_with('W') => 6,
                    _ if class.starts_with('D') => 4,
                    _ if has("giant") => 1,
                    _ => 0,
                }
            }
        }
    }

    pub fn mark_of(self, entry: &str) -> usize {
        self.groups()[self.group_of(entry)].1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn group(catalogue: Catalogue, entry: &str) -> &'static str {
        catalogue.groups()[catalogue.group_of(entry)].0
    }

    #[test]
    fn every_entry_lands_in_its_own_group() {
        for (catalogue, entry, wanted) in [
            (Catalogue::Poi, "Albidium Ice Crystals", "Crystals and minerals"),
            (Catalogue::Poi, "Rutulum Calcite Plates", "Crystals and minerals"),
            (Catalogue::Poi, "Proto-Lagrange Cloud", "Lagrange clouds"),
            (Catalogue::Poi, "K01-Type Anomaly", "Anomalies"),
            (Catalogue::Poi, "Chryseum Void Heart", "Space plants"),
            (Catalogue::Poi, "Candidum peduncle Pod", "Seed pods"),
            (Catalogue::Poi, "Viride Torus Mollusc", "Molluscs"),
            (Catalogue::Poi, CATALOG_SIGHTS, CATALOG_SIGHTS),
            (Catalogue::Geology, "Water Ice Geyser", "Geysers"),
            (Catalogue::Geology, "Silicate Vapour Ice Fumarole", "Fumaroles"),
            (Catalogue::Geology, "Water Gas Vent", "Gas vents"),
            (Catalogue::Geology, "Iron Magma Lava Spout", "Lava spouts"),
            (Catalogue::Bodies, "Green water giant", "Green gas giants"),
            (Catalogue::Bodies, "Gas giant with ammonia-based life", "Other gas giants"),
            (Catalogue::Bodies, "Water giant", "Other gas giants"),
            (Catalogue::Bodies, "Terraformable water world", "Earth-like, water and ammonia"),
            (Catalogue::Bodies, "Rocky ice world with atmosphere", "Icy worlds"),
            (Catalogue::Bodies, "Terraformable rocky body", "Rocky worlds"),
            (Catalogue::Bodies, "High metal content world", "Metal worlds"),
            (Catalogue::Stars, "M Type", "Main sequence"),
            (Catalogue::Stars, "M Type Giant", "Giants and supergiants"),
            (Catalogue::Stars, "MS Type Giant", "Carbon stars"),
            (Catalogue::Stars, "C Type Hypergiant", "Carbon stars"),
            (Catalogue::Stars, "T Type", "Brown dwarfs"),
            (Catalogue::Stars, "T Tauri Type", "Protostars"),
            (Catalogue::Stars, "AEBE Type", "Protostars"),
            (Catalogue::Stars, "DAB Type Star", "White dwarfs"),
            (Catalogue::Stars, "WNC Type", "Wolf-Rayet stars"),
            (Catalogue::Stars, "Supermassive Black Hole", "Neutron stars, black holes"),
        ] {
            assert_eq!(group(catalogue, entry), wanted, "{entry}");
        }
    }

    #[test]
    fn sights_are_listed_but_never_counted_as_missing() {
        let kind = |codex: &str, logged, logged_anywhere| Kind {
            codex: codex.into(),
            entry: codex.into(),
            systems: 1,
            nearest: String::new(),
            ly: None,
            logged,
            logged_anywhere,
        };
        let region = Region { id: 4, name: "Arm".into(), kinds: vec![kind("here", true, true), kind("elsewhere", false, true), kind("never", false, false), kind(CATALOG_SIGHTS, false, false)] };
        assert_eq!((region.missing(false), region.missing(true), region.reported()), (2, 1, 3));
        assert_eq!(region.wanted(false).count(), 3);
        assert_eq!(region.wanted(true).map(|k| k.codex.as_str()).collect::<Vec<_>>(), ["never"]);
    }
}
