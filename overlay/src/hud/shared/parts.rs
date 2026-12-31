use crate::hud::*;

pub(in crate::hud) enum HerePart {
    Text(String),
    Tinted(String, Rgb),
    System(Option<Rgb>),
    Dna,
    Genus(String),
    RareGenus(String),
    Volcano,
    Way(f64),
    Carrier(bool),
    Family(Family, Look),
    Air(Option<Air>),
    GreenGiant,
    Poi,
    Station,
    Star(jump::StarShape, Rgb, bool),
}

pub fn system_icon(dc: HDC, centre: POINT, size: i32, c: Rgb) {
    let outer = size / 2 - 1;
    let inner = outer * 11 / 20;
    let pen = (size / 14).max(1);
    ring(dc, centre, outer, pen, c);
    ring(dc, centre, inner, pen, c);
    dot(dc, centre, (outer / 4).max(1), c);
    let planet = (outer / 6).max(1);
    for (r, deg) in [(inner, 80.0_f64), (inner, 260.0), (outer, 40.0), (outer, 220.0)] {
        let a = deg.to_radians();
        dot(dc, POINT { x: centre.x + (r as f64 * a.cos()).round() as i32, y: centre.y - (r as f64 * a.sin()).round() as i32 }, planet, c);
    }
}

pub(in crate::hud) fn system_rgb(l: &HereLine) -> Option<Rgb> {
    let first = l.bodies_first || l.star_discovered == Some(false);
    if l.bodies_done && !first {
        Some(Role::Dim.rgb())
    } else if first {
        Some(Role::Fg.rgb())
    } else {
        None
    }
}

pub(in crate::hud) fn hop_colour(leg: &jump::Leg) -> Rgb {
    match (leg.flown, leg.boosted) {
        (true, true) => JUMP_TEAL_DIM,
        (false, true) => JUMP_TEAL,
        (true, false) => JUMP_DIM,
        (false, false) => JUMP_ORANGE,
    }
}

impl Overlay {
    pub(in crate::hud) fn info_lines(counts: &HereLine, survey: bool, bio: Option<&(String, Role)>, discoverer: Option<&(String, String)>) -> Vec<Vec<HerePart>> {
        let mut lines: Vec<Vec<HerePart>> = Some(Self::here_parts(counts, survey)).filter(|p| !p.is_empty()).into_iter().collect();
        if let Some((t, role)) = bio {
            let part = HerePart::Tinted(t.clone(), role.rgb());
            match lines.first_mut() {
                Some(icons) => icons.push(part),
                None => lines.push(vec![part]),
            }
        }
        lines.extend(discoverer.map(|(cmdr, date)| vec![HerePart::Tinted(jump::discovered_text(cmdr, date), Role::Carrier.rgb())]));
        lines
    }

    pub(in crate::hud) fn here_parts(l: &HereLine, survey: bool) -> Vec<HerePart> {
        let mut parts = Vec::new();
        let total = !(survey && l.surveyed);
        if total && (!l.bodies.is_empty() || l.star_discovered.is_some()) {
            parts.push(HerePart::System(system_rgb(l)));
        }
        if total && !l.bodies.is_empty() {
            let count = l.bodies_left.filter(|_| survey).map_or_else(|| l.bodies.clone(), |left| left.to_string());
            parts.push(HerePart::Tinted(count, exobio::geo_rgb(l.bodies_new)));
        }
        for (what, count, new) in l.survey.iter().filter(|_| survey) {
            parts.push(match what {
                Surveyed::Planets(f, look) => HerePart::Family(*f, *look),
                Surveyed::Star(class, ringed) => HerePart::Star(jump::star_shape(Some(class), ""), jump::target_rgb(Some(class), ""), *ringed),
            });
            parts.push(HerePart::Tinted(count.to_string(), exobio::geo_rgb(*new)));
        }
        if let Some(bio) = &l.bio {
            parts.push(HerePart::Dna);
            parts.push(HerePart::Tinted(bio.clone(), exobio::geo_rgb(l.bio_new)));
        }
        for (genus, count, new) in &l.genera {
            parts.push(HerePart::Genus(genus.clone()));
            parts.push(HerePart::Tinted(count.clone(), exobio::geo_rgb(*new)));
        }
        if let Some(geo) = &l.geo {
            parts.push(HerePart::Volcano);
            parts.push(HerePart::Tinted(geo.clone(), exobio::geo_rgb(l.geo_new)));
        }
        for (family, look, count, unmapped) in &l.worlds {
            parts.push(HerePart::Family(*family, *look));
            if !count.is_empty() {
                parts.push(HerePart::Tinted(count.clone(), exobio::geo_rgb(*unmapped)));
            }
        }
        if let Some(green) = &l.green {
            parts.push(HerePart::GreenGiant);
            parts.push(HerePart::Text(green.clone()));
        }
        if let Some(pois) = &l.pois {
            parts.push(HerePart::Poi);
            if !pois.is_empty() {
                parts.push(HerePart::Text(pois.clone()));
            }
        }
        if let Some(stations) = &l.stations {
            parts.push(HerePart::Station);
            parts.push(HerePart::Text(stations.clone()));
        }
        if let Some(carriers) = &l.carriers {
            parts.push(HerePart::Carrier(l.carriers_shut));
            parts.push(HerePart::Text(carriers.clone()));
        }
        parts
    }

    pub(in crate::hud) fn here_part_w(&self, part: &HerePart) -> i32 {
        let f = &self.fonts;
        match part {
            HerePart::Text(t) | HerePart::Tinted(t, _) => self.text_w(f.row, t),
            HerePart::Dna | HerePart::Genus(_) | HerePart::RareGenus(_) | HerePart::System(_) | HerePart::Volcano | HerePart::Way(_) | HerePart::Carrier(_) | HerePart::Poi | HerePart::Station | HerePart::Air(_) | HerePart::Star(..) => {
                Self::label_h(f.row) * HERE_ICON_PCT / 100
            }
            HerePart::Family(..) | HerePart::GreenGiant => 2 * (Self::label_h(f.row) * NOTABLE_HALO_PCT / 100),
        }
    }

    pub(in crate::hud) fn parts_w(&self, parts: &[HerePart]) -> i32 {
        let gap = NOTABLE_GAP * self.fonts.row.char_w;
        let after = |p: &HerePart| match p {
            HerePart::Text(_) | HerePart::Tinted(..) => gap,
            _ => self.here_part_w(p) * HERE_ICON_GAP_PCT / 100,
        };
        parts.iter().map(|p| self.here_part_w(p) + after(p)).sum::<i32>() - parts.last().map_or(0, after)
    }

    pub(in crate::hud) fn layout_lines(&self, lines: &[Vec<HerePart>]) -> Layout {
        let w = lines.iter().map(|l| self.parts_w(l)).max().unwrap_or(0);
        Layout::sized(w + 2 * self.px(PAD_X), lines.len().max(1) as i32 * Self::label_h(self.fonts.row))
    }

    pub(in crate::hud) fn draw_lines(&self, dc: HDC, lines: &[Vec<HerePart>]) {
        let full = lines.iter().map(|l| self.parts_w(l)).max().unwrap_or(0);
        for (i, parts) in lines.iter().enumerate() {
            let w = self.parts_w(parts);
            self.draw_parts(dc, self.px(PAD_X) + (full - w) / 2, i as i32 * Self::label_h(self.fonts.row), w, parts);
        }
    }

    pub(in crate::hud) fn draw_parts(&self, dc: HDC, x: i32, y: i32, max_w: i32, parts: &[HerePart]) {
        let f = &self.fonts;
        let gap = NOTABLE_GAP * f.row.char_w;
        let mid = y + Self::label_h(f.row) / 2;
        let mut at = x;
        for part in parts {
            let w = self.here_part_w(part);
            let is_text = matches!(part, HerePart::Text(_) | HerePart::Tinted(..));
            if at + w > x + max_w && (!is_text || at >= x + max_w) {
                break;
            }
            let centre = [(at + w / 2) as f64 + 0.5, mid as f64 + 0.5];
            match part {
                HerePart::Text(t) => text(dc, f.row, at, y + 1 + BD, &self.clipped(f.row, t, x + max_w - at), CLOCK_TEXT),
                HerePart::Tinted(t, rgb) => text(dc, f.row, at, y + 1 + BD, &self.clipped(f.row, t, x + max_w - at), *rgb),
                HerePart::Dna => self.icons.borrow_mut().push(vector::dna(centre, w as f64, EXO_DNA)),
                HerePart::Genus(g) => self.icons.borrow_mut().push(vector::genus(g, centre, w as f64, genus_rgb(g))),
                HerePart::RareGenus(g) => {
                    let mut icons = self.icons.borrow_mut();
                    icons.push(vector::genus(g, centre, w as f64, genus_rgb(g)));
                    icons.extend(vector::rare(centre, w as f64));
                }
                HerePart::System(star) => system_icon(dc, POINT { x: at + w / 2, y: mid }, w, star.unwrap_or(CLOCK_TEXT)),
                HerePart::Volcano => self.icons.borrow_mut().extend(vector::volcano(centre, w as f64, GEO_CONE, GEO_VOLCANO)),
                HerePart::Way(angle) => self.icons.borrow_mut().push(vector::way(centre, w as f64, *angle, Role::Warn.rgb())),
                HerePart::Carrier(shut) => carrier_icon(dc, at + w / 2, mid, w, if *shut { JUMP_CARRIER_SHUT } else { JUMP_CARRIER }),
                HerePart::Family(family, look) => self.icons.borrow_mut().extend(vector::planet(centre, w as f64 / 2.0, *family, *look)),
                HerePart::Air(air) => self.icons.borrow_mut().extend(vector::air(centre, w as f64, *air)),
                HerePart::GreenGiant => self.icons.borrow_mut().extend(vector::green_giant(centre, w as f64 / 2.0)),
                HerePart::Poi => self.icons.borrow_mut().extend(vector::poi(centre, w as f64, POI_PIN, TEXT_EDGE)),
                HerePart::Station => self.icons.borrow_mut().extend(vector::station(centre, w as f64, STATION)),
                HerePart::Star(shape, rgb, ringed) => {
                    let star = if *ringed { vector::ringed_star } else { vector::star };
                    self.icons.borrow_mut().extend(star(*shape, centre, w as f64, *rgb));
                }
            }
            at += w + if matches!(part, HerePart::Text(_) | HerePart::Tinted(..)) { gap } else { w * HERE_ICON_GAP_PCT / 100 };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_body_count_is_what_is_left_on_the_status_pane_and_the_total_on_the_travel_line() {
        let shown = |l: &HereLine, survey| {
            Overlay::here_parts(l, survey).into_iter().find_map(|p| match p {
                HerePart::Tinted(t, _) => Some(t),
                _ => None,
            })
        };
        let line = HereLine { bodies: "20".into(), bodies_left: Some(7), ..HereLine::default() };
        assert_eq!(shown(&line, true).as_deref(), Some("7"));
        assert_eq!(shown(&line, false).as_deref(), Some("20"));
        let unknown = HereLine { bodies_left: None, ..line.clone() };
        assert_eq!(shown(&unknown, true).as_deref(), Some("20"));
        assert_eq!(shown(&HereLine { bodies_left: Some(0), surveyed: true, ..line }, true), None);
    }

    #[test]
    fn the_system_icon_greys_once_every_body_is_found_unless_one_was_a_first() {
        let line = |star_discovered, bodies_done, bodies_first| HereLine { star_discovered, bodies_done, bodies_first, ..HereLine::default() };
        assert_eq!(system_rgb(&line(Some(false), false, false)), Some(Role::Fg.rgb()));
        assert_eq!(system_rgb(&line(Some(true), false, false)), None);
        assert_eq!(system_rgb(&line(None, false, false)), None);
        assert_eq!(system_rgb(&line(Some(true), false, true)), Some(Role::Fg.rgb()));
        assert_eq!(system_rgb(&line(Some(false), true, false)), Some(Role::Fg.rgb()));
        assert_eq!(system_rgb(&line(Some(true), true, true)), Some(Role::Fg.rgb()));
        assert_eq!(system_rgb(&line(Some(true), true, false)), Some(Role::Dim.rgb()));
    }
}
