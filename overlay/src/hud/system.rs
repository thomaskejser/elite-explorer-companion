use super::*;

pub(super) static HUD: Hud = Hud {
    place: "system",
    at: At::Screen(Across::Centre, Down::Top),
    font_drop: TOP_FONT_DROP,
    ground: Ground::Black,
    layout: Overlay::layout_system,
    draw: |o, dc, l, scene| {
        if let (Some(b), Some(list)) = (&l.system_list, scene.system_list) {
            o.draw_system_list(dc, b, list);
        }
        o.draw_sheets(dc, l, scene.system_sheets);
        o.draw_system_name(dc, l.width, scene);
    },
};

const LIST_TITLE: &str = "Targets";

pub(super) struct ListBox {
    pub(super) top: i32,
    pub(super) row_h: i32,
    pub(super) icon: i32,
    pub(super) icon_gap: i32,
    pub(super) name_x: i32,
    pub(super) flag_x: i32,
    pub(super) genus_cols: Vec<(Option<String>, i32)>,
    pub(super) geo_x: i32,
    pub(super) poi_x: i32,
    pub(super) dss_x: i32,
    pub(super) value_right: i32,
    pub(super) width: i32,
    pub(super) height: i32,
}

impl Overlay {
    pub(super) fn genus_parts<'a>(line: &'a BodyLine) -> Vec<(Option<&'a str>, &'a str, Rgb)> {
        let mut parts: Vec<(Option<&str>, &str, Rgb)> = line.genera.iter().map(|g| (Some(g.genus.as_str()), g.text.as_str(), exobio::geo_rgb(g.new))).collect();
        if let Some(bio) = &line.bio {
            parts.push((None, bio.as_str(), CLOCK_TEXT));
        }
        parts
    }

    fn system_name<'a>(scene: &Scene<'a>) -> &'a str {
        scene.jump.and_then(|p| p.here.as_deref()).unwrap_or_default()
    }

    fn over_game_name(&self, name: &str) -> (i32, i32) {
        let game_h = screen::game_height().unwrap_or_else(|| screen::screen_size().1);
        let px = |n: i32| n * game_h / REFERENCE_HEIGHT;
        (px((name.chars().count() as i32 + GAME_ALLEGIANCE_CHARS) * GAME_NAME_CHAR_W), px(GAME_NAME_BOTTOM) - self.px(EDGE_MARGIN))
    }

    pub(super) fn layout_system(&self, scene: &Scene) -> Layout {
        let f = &self.fonts;
        let name = Self::system_name(scene);
        let top = Self::label_h(f.bar);
        let (least_w, least_h) = self.over_game_name(name);
        let least_w = least_w.max(self.text_w(f.bar, name) + 2 * self.px(PAD_X));
        let gap = NOTABLE_GAP * f.row.char_w;
        let list = scene.system_list.map(|l| {
            let row_h = Self::label_h(f.row) * SYSTEM_ROW_PCT / 100;
            let icon = Self::label_h(f.row) * HERE_ICON_PCT / 100;
            let icon_gap = icon * HERE_ICON_GAP_PCT / 100;
            let pad = self.px(JUMP_PAD);
            let widest = |text: &mut dyn Iterator<Item = &String>| text.map(|t| self.text_w(f.row, t)).max();
            let name_x = pad + icon + icon_gap;
            let name_w = widest(&mut l.lines.iter().map(|b| &b.name)).unwrap_or(0);
            let flag_x = name_x + name_w + 2 * gap;
            let flag_w = if l.lines.iter().any(|b| b.flag) { icon + 2 * gap } else { 0 };
            let parts: Vec<_> = l.lines.iter().flat_map(Self::genus_parts).collect();
            let mut keys: Vec<Option<&str>> = parts.iter().map(|(g, ..)| *g).collect();
            keys.sort_by_key(|g| (g.map_or(GENUS_RGB.len() + 1, |g| GENUS_RGB.iter().position(|(n, _)| *n == g).unwrap_or(GENUS_RGB.len())), *g));
            keys.dedup();
            let mut x = flag_x + flag_w;
            let genus_cols = keys
                .into_iter()
                .map(|k| {
                    let at = x;
                    let w = parts.iter().filter(|(g, ..)| *g == k).map(|(_, t, _)| self.text_w(f.row, t)).max().unwrap_or(0);
                    x += icon + icon_gap + w + 2 * gap;
                    (k.map(str::to_string), at)
                })
                .collect();
            let geo_x = x;
            let geo_w = widest(&mut l.lines.iter().filter_map(|b| b.geo.as_ref().map(|g| &g.0)));
            let poi_x = geo_x + geo_w.map_or(0, |w| icon + icon_gap + w + 2 * gap);
            let poi_w = widest(&mut l.lines.iter().filter_map(|b| b.pois.as_ref()));
            let dss_x = poi_x + poi_w.map_or(0, |w| icon + icon_gap + w + 2 * gap);
            let dss_w = widest(&mut l.lines.iter().filter_map(|b| b.dss.as_ref()));
            let value_x = dss_x + dss_w.map_or(0, |w| icon + icon_gap + w + 2 * gap);
            let value_w = widest(&mut l.lines.iter().map(|b| &b.value).chain(std::iter::once(&l.total))).unwrap_or(0);
            let title_h = Self::label_h(f.title);
            let title_w = pad + self.text_w(f.title, LIST_TITLE) + 2 * gap + self.text_w(f.title, &l.total);
            let width = ((value_x + value_w).max(title_w) + pad).max(least_w);
            ListBox {
                top,
                row_h,
                icon,
                icon_gap,
                name_x,
                flag_x,
                genus_cols,
                geo_x,
                poi_x,
                dss_x,
                value_right: width - pad,
                width,
                height: top + title_h + row_h * l.lines.len() as i32,
            }
        });
        let below = list.as_ref().map_or(top, |b| b.height) + self.px(SHEET_GAP);
        let (sheets, sheets_w, sheets_end) = self.sheet_boxes(scene.system_sheets, below);
        let width = list.as_ref().map_or(least_w, |b| b.width).max(sheets_w);
        let height = if sheets.is_empty() { below - self.px(SHEET_GAP) } else { sheets_end - self.px(SHEET_GAP) };
        Layout {
            system_list: list,
            sheets,
            ..Layout::sized(width, height.max(least_h))
        }
    }

    pub(super) fn draw_system_name(&self, dc: HDC, width: i32, scene: &Scene) {
        let (f, name) = (&self.fonts, Self::system_name(scene));
        text(dc, f.bar, (width - self.text_w(f.bar, name)) / 2, 1 + BD, name, JUMP_CYAN);
    }

    pub(super) fn draw_system_list(&self, dc: HDC, b: &ListBox, list: &BodyList) {
        let f = &self.fonts;
        let pad = self.px(JUMP_PAD);
        let rows_h = b.top + b.row_h * list.lines.len() as i32;
        fill(dc, RECT { left: 0, top: rows_h, right: b.width, bottom: rows_h + 1 }, HEADER_LINE);
        text(dc, f.title, pad, rows_h + 1 + BD, LIST_TITLE, Role::Head.rgb());
        text(dc, f.title, b.value_right - self.text_w(f.title, &list.total), rows_h + 1 + BD, &list.total, Role::Head.rgb());
        let inset = (b.row_h - Self::label_h(f.row)) / 2;
        let mut icons = self.icons.borrow_mut();
        let size = b.icon as f64;
        let half = size / 2.0;
        for (i, line) in list.lines.iter().enumerate() {
            let y = b.top + i as i32 * b.row_h;
            let ty = y + inset + 1 + BD;
            let mid = (y + b.row_h / 2) as f64 + 0.5;
            let at = |x: i32| [x as f64 + half, mid];
            icons.extend(vector::planet(at(pad), half, line.family, line.look));
            text(dc, f.row, b.name_x, ty, &line.name, CLOCK_TEXT);
            if line.flag {
                icons.extend(vector::flag(at(b.flag_x), size, CLOCK_TEXT, FIRST_FOOTFALL));
            }
            for (genus, t, rgb) in Self::genus_parts(line) {
                let Some(&(_, x)) = b.genus_cols.iter().find(|(k, _)| k.as_deref() == genus) else { continue };
                icons.push(match genus {
                    Some(g) => vector::genus(g, at(x), size, genus_rgb(g)),
                    None => vector::dna(at(x), size, EXO_DNA),
                });
                if line.genera.iter().any(|g| g.rare && Some(g.genus.as_str()) == genus) {
                    icons.extend(vector::rare(at(x), size));
                }
                text(dc, f.row, x + b.icon + b.icon_gap, ty, t, rgb);
            }
            if let Some((geo, rgb)) = &line.geo {
                icons.extend(vector::volcano(at(b.geo_x), size, GEO_CONE, GEO_VOLCANO));
                text(dc, f.row, b.geo_x + b.icon + b.icon_gap, ty, geo, *rgb);
            }
            if let Some(pois) = &line.pois {
                icons.extend(vector::poi(at(b.poi_x), size, POI_PIN, TEXT_EDGE));
                text(dc, f.row, b.poi_x + b.icon + b.icon_gap, ty, pois, CLOCK_TEXT);
            }
            if let Some(dss) = &line.dss {
                icons.extend(vector::probe(at(b.dss_x), size, DSS_WORLD, DSS_DART));
                text(dc, f.row, b.dss_x + b.icon + b.icon_gap, ty, dss, CLOCK_TEXT);
            }
            if !line.value.is_empty() {
                text(dc, f.row, b.value_right - self.text_w(f.row, &line.value), ty, &line.value, CLOCK_TEXT);
            }
        }
    }
}
