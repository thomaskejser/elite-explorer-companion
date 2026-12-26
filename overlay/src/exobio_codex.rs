#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Decides {
    Star,
    Material,
    Pair,
    Nothing,
}

#[derive(Clone, Debug)]
pub struct Variant {
    pub entry: String,
    pub species: String,
    pub decides: Decides,
    pub material: Option<String>,
    pub stars: Vec<String>,
    pub planets: Option<String>,
    pub temps: Option<(i64, i64)>,
    pub bodies: i64,
    pub expected: Option<f64>,
    pub logged: bool,
    pub species_logged: bool,
}

#[derive(Clone, Debug)]
pub struct Region {
    pub id: i64,
    pub name: String,
    pub variants: Vec<Variant>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Species {
    pub species: String,
    pub variants: usize,
    pub bodies: i64,
}

pub fn decides(text: &str) -> Decides {
    match text {
        "star" => Decides::Star,
        "material" => Decides::Material,
        "pair" => Decides::Pair,
        _ => Decides::Nothing,
    }
}

impl Region {
    fn recorded(&self) -> impl Iterator<Item = &Variant> {
        self.variants.iter().filter(|v| v.bodies > 0)
    }

    pub fn missing_variants(&self) -> Vec<&Variant> {
        self.recorded().filter(|v| !v.logged).collect()
    }

    pub fn recorded_variants(&self) -> usize {
        self.recorded().count()
    }

    fn species<'a>(variants: impl Iterator<Item = &'a Variant>) -> Vec<Species> {
        let mut found: Vec<Species> = Vec::new();
        for v in variants {
            match found.iter_mut().find(|s| s.species == v.species) {
                Some(s) => {
                    s.variants += 1;
                    s.bodies += v.bodies;
                }
                None => found.push(Species { species: v.species.clone(), variants: 1, bodies: v.bodies }),
            }
        }
        found.sort_by(|a, b| (b.variants, b.bodies).cmp(&(a.variants, a.bodies)).then_with(|| a.species.cmp(&b.species)));
        found
    }

    pub fn missing_species(&self) -> Vec<Species> {
        Self::species(self.recorded().filter(|v| !v.species_logged))
    }

    pub fn recorded_species(&self) -> usize {
        Self::species(self.recorded()).len()
    }

    pub fn predicted_variants(&self) -> Vec<&Variant> {
        self.variants.iter().filter(|v| v.bodies == 0 && !v.logged).collect()
    }
}

fn star(class: &str) -> String {
    match class {
        "tts" => "T Tauri star".into(),
        "ae" => "Herbig Ae/Be star".into(),
        "d" => "white dwarf".into(),
        "n" => "neutron star".into(),
        "w" => "Wolf-Rayet star".into(),
        "h" => "black hole".into(),
        "l" | "t" | "y" => format!("{} dwarf", class.to_uppercase()),
        _ => format!("{} star", class.to_uppercase()),
    }
}

fn article(class: &str) -> &'static str {
    if ["a", "f", "l", "m", "o"].contains(&class) { "an" } else { "a" }
}

fn any_of(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [one] => one.clone(),
        [first @ .., last] => format!("{} or {last}", first.join(", ")),
    }
}

pub fn advice(v: &Variant) -> Vec<String> {
    let named = |f: &dyn Fn(&str) -> String| any_of(&v.stars.iter().map(|c| f(c)).collect::<Vec<_>>());
    let material = v.material.as_deref().unwrap_or_default();
    let mut lines = vec![match v.decides {
        Decides::Star => format!("Look for planets orbiting {}", named(&|c| format!("{} {}", article(c), star(c)))),
        Decides::Material => format!("Any star: look for planets with {material}"),
        Decides::Pair => format!("Any star: look for planets with {material}, about half of them grow this colour"),
        Decides::Nothing => "Grows in one colour only".to_string(),
    }];
    if v.decides != Decides::Star && !v.stars.is_empty() {
        lines.push(format!("Arrival star in most reports: {}", named(&star)));
    }
    lines.extend(v.planets.iter().flat_map(|p| p.split("; ")).map(|p| format!("On {p}")));
    if let Some((low, high)) = v.temps {
        lines.push(format!("At {low} to {high} K"));
    }
    lines
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn variant(entry: &str, decides: Decides, stars: &str, bodies: i64) -> Variant {
        Variant {
            entry: entry.into(),
            species: entry.split(" - ").next().unwrap().into(),
            decides,
            material: None,
            stars: stars.split(',').map(String::from).collect(),
            planets: None,
            temps: None,
            bodies,
            expected: (bodies == 0).then_some(0.5),
            logged: false,
            species_logged: false,
        }
    }

    #[test]
    fn a_species_with_one_logged_colour_is_not_missing_but_its_other_colours_are() {
        let mut green = variant("Stratum Tectonicas - Green", Decides::Star, "m", 40);
        green.logged = true;
        green.species_logged = true;
        let mut lime = variant("Stratum Tectonicas - Lime", Decides::Star, "k", 30);
        lime.species_logged = true;
        let acies = variant("Bacterium Acies - Gold", Decides::Material, "k", 5);
        let more = variant("Bacterium Acies - Lime", Decides::Material, "k", 6);
        let grey = variant("Stratum Tectonicas - Grey", Decides::Star, "t", 0);
        let region = Region { id: 9, name: "Arm".into(), variants: vec![green, lime, acies, more, grey] };
        assert_eq!(region.missing_species(), vec![Species { species: "Bacterium Acies".into(), variants: 2, bodies: 11 }]);
        assert_eq!((region.recorded_species(), region.recorded_variants()), (2, 4));
        assert_eq!(region.missing_variants().iter().map(|v| v.entry.as_str()).collect::<Vec<_>>(), ["Stratum Tectonicas - Lime", "Bacterium Acies - Gold", "Bacterium Acies - Lime"]);
        assert_eq!(region.predicted_variants().iter().map(|v| v.entry.as_str()).collect::<Vec<_>>(), ["Stratum Tectonicas - Grey"]);
    }

    #[test]
    fn a_colour_logged_before_canonn_has_it_is_not_predicted() {
        let mut grey = variant("Stratum Tectonicas - Grey", Decides::Star, "t", 0);
        grey.logged = true;
        assert!(Region { id: 9, name: "Arm".into(), variants: vec![grey] }.predicted_variants().is_empty());
    }

    #[test]
    fn advice_names_the_stars_or_the_material() {
        let mut v = variant("Stratum Araneamus - Emerald", Decides::Star, "f,a,n,b", 9);
        v.planets = Some("Thin Sulphur dioxide, Rocky body; Thin Ammonia, Rocky body".into());
        v.temps = Some((175, 347));
        assert_eq!(
            advice(&v),
            [
                "Look for planets orbiting an F star, an A star, a neutron star or a B star",
                "On Thin Sulphur dioxide, Rocky body",
                "On Thin Ammonia, Rocky body",
                "At 175 to 347 K",
            ]
        );
        let mut v = variant("Bacterium Tela - Cobalt", Decides::Pair, "m,k", 9);
        v.material = Some("tin".into());
        assert_eq!(advice(&v), ["Any star: look for planets with tin, about half of them grow this colour", "Arrival star in most reports: M star or K star"]);
    }
}
