use windows::Win32::Foundation::{HINSTANCE, HWND};

use crate::codex_map::Catalogue;
use crate::kinds::GGG_TITLE;
use crate::win::tabs::shared::codex_page::CodexPage;

const MISSING_PLANETS: &str = "Missing planet types";

pub fn create(parent: HWND, instance: HINSTANCE) -> Result<CodexPage, String> {
    CodexPage::create(parent, instance, Catalogue::Bodies, &[MISSING_PLANETS, GGG_TITLE])
}
