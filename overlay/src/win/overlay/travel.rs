use super::*;

pub(super) struct RouteBox {
    pub(super) w: i32,
    pub(super) row_h: i32,
    pub(super) col: i32,
    pub(super) icon: i32,
    pub(super) sector_y: i32,
    pub(super) line_y: i32,
    pub(super) text_y: i32,
    pub(super) info: bool,
    pub(super) height: i32,
}

pub(super) fn arrow_right(dc: HDC, tip: POINT, h: i32, half: i32, c: Rgb) {
    polygon(dc, &[tip, POINT { x: tip.x - h, y: tip.y - half }, POINT { x: tip.x - h, y: tip.y + half }], c);
}

pub(super) fn hop_colour(leg: &jump::Leg) -> Rgb {
    match (leg.flown, leg.boosted) {
        (true, true) => JUMP_TEAL_DIM,
        (false, true) => JUMP_TEAL,
        (true, false) => JUMP_DIM,
        (false, false) => JUMP_ORANGE,
    }
}

pub fn standby_glow(ms: u64) -> f64 {
    let phase = (ms % HYPER_PULSE_MS) as f64 / HYPER_PULSE_MS as f64;
    (1.0 - (phase * std::f64::consts::TAU).cos()) / 2.0
}

impl Overlay {
    pub(super) fn route_box(&self, p: &Panel, scene: &Scene, info: bool) -> RouteBox {
        let f = &self.fonts;
        let row_h = Self::label_h(f.row);
        let col = ROUTE_COLUMN_CHARS * f.row.char_w;
        let icon = f.row.line_h * ROUTE_STAR_PCT / 100;
        let sector_y = self.px(JUMP_GAP) + row_h / 2;
        let line_y = self.px(JUMP_GAP) + row_h + self.px(ROUTE_SECTOR_CAP) + icon / 2;
        let text_y = line_y + icon / 2;
        let w = if p.lookahead.is_empty() { col + 2 * self.px(JUMP_PAD) } else { (unsafe { GetSystemMetrics(SM_CXSCREEN) }) * prefs::get().route_width as i32 / 100 };
        let lines = Self::route_columns(p, scene, info).iter().map(|c| c.len()).max().unwrap_or(0) as i32;
        RouteBox { w, row_h, col, icon, sector_y, line_y, text_y, info, height: text_y + (2 + lines) * row_h }
    }

    pub(super) fn route_columns(p: &Panel, scene: &Scene, info: bool) -> Vec<Vec<Vec<HerePart>>> {
        let none = HereLine::default();
        let here = p.here.as_ref().map(|_| Self::info_lines(if info { &scene.here_line } else { &none }, false, p.here_bio.as_ref(), p.here_discoverer.as_ref()));
        let ahead = p.lookahead.iter().map(|s| Self::info_lines(&s.counts, false, s.bio.as_ref(), s.discoverer.as_ref()));
        here.into_iter().chain(ahead).collect()
    }

    pub(super) fn info_lines(counts: &HereLine, survey: bool, bio: Option<&(String, Role)>, discoverer: Option<&(String, String)>) -> Vec<Vec<HerePart>> {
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

    pub(super) fn route_xs(&self, p: &Panel, b: &RouteBox) -> (i32, Vec<i32>) {
        let ahead = jump::ahead(p);
        let n = p.lookahead.len();
        let first = self.px(JUMP_PAD) + b.col / 2;
        let last = b.w - self.px(JUMP_PAD) - b.col / 2;
        let spans = ahead.len() > n;
        let detailed: Vec<i32> = (0..=n as i32)
            .map(|i| match (spans, n as i32) {
                (_, 0) => first,
                (true, n) if i == n => last,
                (true, _) => first + i * b.col,
                (false, n) => first + i * (last - first) / n,
            })
            .collect();
        let mut xs = vec![first; ahead.len()];
        for (s, &x) in p.lookahead.iter().zip(&detailed[1..]) {
            xs[s.at] = x;
        }
        if spans && n >= 2 {
            let (a, z) = (p.lookahead[n - 2].at, p.lookahead[n - 1].at);
            let (from, to) = (xs[a] + b.col / 2, xs[z] - b.col / 2);
            let (from, to) = if to > from { (from, to) } else { (xs[a], xs[z]) };
            let total: f64 = ahead[a + 1..=z].iter().map(|l| l.ly).sum();
            let mut run = 0.0;
            for j in a + 1..z {
                run += ahead[j].ly;
                xs[j] = from + if total > 0.0 { ((to - from) as f64 * run / total).round() as i32 } else { 0 };
            }
        }
        (detailed[0], xs)
    }

    pub(super) fn layout_top(&self, scene: &Scene) -> Layout {
        let info = scene.jump.is_some_and(|p| p.here.is_some()) && !scene.here_line.is_empty();
        let route = scene.jump.map(|p| self.route_box(p, scene, info));
        let (w, h) = route.as_ref().map_or((1, Self::label_h(self.fonts.row)), |r| (r.w, r.height));
        Layout { jump: route, ..Layout::sized(w, h) }
    }

    pub(super) fn draw_route(&self, dc: HDC, b: &RouteBox, p: &Panel, scene: &Scene) {
        let f = &self.fonts;
        let (here_x, xs) = self.route_xs(p, b);
        let ahead = jump::ahead(p);
        let glow = |rgb: Rgb| scene.hyper_glow.map_or(rgb, |g| mix(rgb, PANEL_BG, HYPER_REST * (1.0 - g)));
        let bar = |from: i32, to: i32, rgb: Rgb| {
            if to > from {
                let top = b.line_y - self.px(JUMP_BAR) / 2;
                fill(dc, RECT { left: from, top, right: to, bottom: top + self.px(JUMP_BAR) }, rgb);
            }
        };
        let tick = |x: i32, scoopable: bool, rgb: Rgb| {
            let t = if scoopable { self.px(ROUTE_TICK) } else { self.px(ROUTE_TICK_SHORT) };
            let left = x - self.px(ROUTE_TICK_H) / 2;
            fill(dc, RECT { left, top: b.line_y - t, right: left + self.px(ROUTE_TICK_H), bottom: b.line_y + t + 1 }, rgb);
        };
        let reach = |class: Option<&str>, system: &str| (vector::star_reach(jump::star_shape(class, system)) * b.icon as f64).ceil() as i32 + self.px(ROUTE_STAR_PAD);
        let star = |x: i32, class: Option<&str>, system: &str| {
            let centre = [x as f64 + 0.5, b.line_y as f64 + 0.5];
            self.icons.borrow_mut().extend(vector::star(jump::star_shape(class, system), centre, b.icon as f64, jump::target_rgb(class, system)));
        };
        let detailed: Vec<bool> = (0..ahead.len()).map(|j| p.lookahead.iter().any(|s| s.at == j)).collect();
        let mut icon_right = i32::MIN;
        let starred: Vec<bool> = (0..ahead.len())
            .map(|j| {
                if detailed[j] {
                    return true;
                }
                let fits = xs[j] - b.icon / 2 >= icon_right;
                if fits {
                    icon_right = xs[j] + b.icon / 2;
                }
                fits
            })
            .collect();
        let clear: Vec<i32> = ahead.iter().zip(&starred).map(|(leg, &s)| if s { reach(leg.class.as_deref(), &leg.system) } else { 0 }).collect();
        let mut taken: Vec<(i32, i32)> = Vec::new();
        let mut label = |x: i32, s: &str, force: bool| {
            let w = self.text_w(f.row, s);
            let (l, r) = (x - w / 2, x - w / 2 + w);
            let gap = f.row.char_w;
            if force || !taken.iter().any(|&(a, z)| l < z + gap && r + gap > a) {
                text(dc, f.row, l, b.text_y + 1 + BD, s, Role::Dim.rgb());
                taken.push((l, r));
            }
        };
        if let (Some(here), Some(&first), Some(next)) = (&p.here, xs.first(), ahead.first()) {
            let tip = first - clear[0];
            bar(here_x + reach(p.here_class.as_deref(), here), tip, glow(hop_colour(next)));
            if tip - here_x > b.icon {
                arrow_right(dc, POINT { x: tip, y: b.line_y }, self.px(ROUTE_ARROW_H), self.px(ROUTE_ARROW_HALF), glow(ROUTE_NEXT));
            }
        }
        for j in 1..ahead.len() {
            bar(xs[j - 1] + clear[j - 1], xs[j] - clear[j], hop_colour(&ahead[j]));
        }
        let markers: Vec<(i32, &str)> = p.here.iter().map(|h| (here_x, h.as_str())).chain(ahead.iter().zip(&xs).map(|(l, &x)| (x, l.system.as_str()))).collect();
        self.draw_sectors(dc, b, &markers);
        let columns = Self::route_columns(p, scene, b.info);
        let mut columns = columns.iter();
        if let Some(name) = &p.here {
            star(here_x, p.here_class.as_deref(), name);
            label(here_x, &light_years(0.0), true);
            self.draw_column(dc, b, here_x, name, JUMP_CYAN, columns.next().map_or(&[][..], Vec::as_slice), Some(Role::Fg.rgb()));
        }
        let n = p.lookahead.len();
        for (k, s) in p.lookahead.iter().enumerate() {
            let x = xs[s.at];
            star(x, s.class.as_deref(), &s.system);
            if let Some(ly) = ahead[s.at].from_ship {
                label(x, &light_years(ly), true);
            }
            let name_rgb = if k > 0 && k + 1 == n { JUMP_ORANGE } else { ROUTE_NEXT };
            self.draw_column(dc, b, x, &s.system, name_rgb, columns.next().map_or(&[][..], Vec::as_slice), None);
        }
        for (j, leg) in ahead.iter().enumerate().filter(|&(j, _)| !detailed[j]) {
            let x = xs[j];
            if starred[j] {
                star(x, leg.class.as_deref(), &leg.system);
            } else {
                tick(x, leg.scoopable, jump::target_rgb(leg.class.as_deref(), &leg.system));
            }
            if let Some(ly) = leg.from_ship {
                label(x, &light_years(ly), false);
            }
        }
    }

    pub(super) fn draw_sectors(&self, dc: HDC, b: &RouteBox, markers: &[(i32, &str)]) {
        let f = &self.fonts;
        let pad = self.px(JUMP_PAD);
        let mut start = 0;
        while start < markers.len() {
            let sector = names::sector_of(markers[start].1);
            let end = (start..markers.len()).take_while(|&i| names::sector_of(markers[i].1) == sector).last().unwrap_or(start);
            let left = if start == 0 { markers[0].0 } else { (markers[start - 1].0 + markers[start].0) / 2 + pad / 2 };
            let right = match markers.get(end + 1) {
                Some(next) => (markers[end].0 + next.0) / 2 - pad / 2,
                None => markers[end].0,
            };
            if let Some(sector) = sector.filter(|_| right > left) {
                let rgb = ROUTE_SECTOR_RULE;
                let cap = self.px(ROUTE_SECTOR_CAP);
                let thick = self.px(ROUTE_SECTOR_LINE);
                let gap = f.row.char_w / 2;
                let name = self.clipped(f.row, &sector, (right - left - 2 * gap).max(0));
                let name_w = self.text_w(f.row, &name);
                let x = (left + right - name_w) / 2;
                let top = b.sector_y - thick / 2;
                for (from, to) in [(left, x - gap), (x + name_w + gap, right)] {
                    if to > from {
                        fill(dc, RECT { left: from, top, right: to, bottom: top + thick }, rgb);
                    }
                }
                for x in [left, right - thick] {
                    fill(dc, RECT { left: x, top, right: x + thick, bottom: top + cap }, rgb);
                }
                text(dc, f.row, x, b.sector_y - b.row_h / 2 + 1 + BD, &name, ROUTE_SECTOR);
            }
            start = end + 1;
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_column(&self, dc: HDC, b: &RouteBox, x: i32, name: &str, name_rgb: Rgb, lines: &[Vec<HerePart>], rgb: Option<Rgb>) {
        let f = &self.fonts;
        let name = self.clipped(f.row, names::local_name(name), b.col);
        let name_y = b.text_y + b.row_h;
        text(dc, f.row, x - self.text_w(f.row, &name) / 2, name_y + 1 + BD, &name, name_rgb);
        for (i, parts) in lines.iter().enumerate() {
            let w = self.parts_w(parts).min(b.col);
            self.draw_parts(dc, x - w / 2, name_y + (1 + i as i32) * b.row_h, w, parts, rgb);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hyperspace_arrow_glows_up_and_down_once_a_period() {
        assert_eq!(standby_glow(0), 0.0);
        assert!((standby_glow(HYPER_PULSE_MS / 2) - 1.0).abs() < 1e-9);
        assert!(standby_glow(HYPER_PULSE_MS / 4) < standby_glow(HYPER_PULSE_MS / 3));
        assert_eq!(standby_glow(HYPER_PULSE_MS * 3 + 250), standby_glow(250));
        assert!((0..HYPER_PULSE_MS).map(standby_glow).all(|g| (0.0..=1.0).contains(&g)));
    }
}
