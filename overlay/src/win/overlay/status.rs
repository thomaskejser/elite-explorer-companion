use super::*;

impl Overlay {
    pub(super) fn here_status(scene: &Scene) -> Vec<Vec<HerePart>> {
        let Some((p, name)) = scene.jump.and_then(|p| Some((p, p.here.as_ref()?))) else { return Vec::new() };
        let class = p.here_class.as_deref();
        let rgb = jump::target_rgb(class, name);
        let mut title = vec![HerePart::Tinted(name.clone(), JUMP_CYAN)];
        title.extend(class.map(|c| HerePart::Tinted(jump::star_name(crate::kinds::arrival_class(c, name)), rgb)));
        let icons: Vec<HerePart> = Self::info_lines(&scene.here_line, true, p.here_bio.as_ref(), None).into_iter().flatten().collect();
        [title, icons].into_iter().filter(|l| !l.is_empty()).collect()
    }

    pub(super) fn layout_status(&self, scene: &Scene) -> Layout {
        self.layout_lines(&Self::here_status(scene))
    }

    pub(super) fn draw_status(&self, dc: HDC, scene: &Scene) {
        self.draw_lines(dc, &Self::here_status(scene));
    }
}
