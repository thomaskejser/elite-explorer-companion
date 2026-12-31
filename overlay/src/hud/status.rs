use super::*;

pub(super) static HUD: Hud = Hud {
    place: "status",
    at: At::Screen(Across::Centre, Down::Top),
    font_drop: -BAR_FONT_RISE,
    ground: Ground::Panel,
    layout: Overlay::layout_status,
    draw: |o, dc, _, scene| o.draw_status(dc, scene),
};

impl Overlay {
    pub(super) fn here_status(scene: &Scene) -> Vec<Vec<HerePart>> {
        if let (Some((name, class)), Some(g)) = (scene.hyper_to, scene.hyper_glow) {
            let glow = |rgb: Rgb| mix(rgb, PANEL_BG, HYPER_REST * (1.0 - g));
            return vec![Self::status_title(name, class, glow)];
        }
        let Some((p, name)) = scene.jump.and_then(|p| Some((p, p.here.as_ref()?))) else { return Vec::new() };
        let title = Self::status_title(name, p.here_class.as_deref(), |rgb| rgb);
        let icons: Vec<HerePart> = Self::info_lines(&scene.here_line, true, p.here_bio.as_ref(), None).into_iter().flatten().collect();
        [title, icons].into_iter().filter(|l| !l.is_empty()).collect()
    }

    fn status_title(name: &str, class: Option<&str>, tint: impl Fn(Rgb) -> Rgb) -> Vec<HerePart> {
        let mut title = vec![HerePart::Tinted(name.to_string(), tint(JUMP_CYAN))];
        title.extend(class.map(|c| HerePart::Tinted(jump::star_name(crate::kinds::arrival_class(c, name)), tint(jump::target_rgb(Some(c), name)))));
        title
    }

    pub(super) fn layout_status(&self, scene: &Scene) -> Layout {
        self.layout_lines(&Self::here_status(scene))
    }

    pub(super) fn draw_status(&self, dc: HDC, scene: &Scene) {
        self.draw_lines(dc, &Self::here_status(scene));
    }
}
