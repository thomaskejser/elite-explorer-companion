use windows::Win32::Foundation::{HINSTANCE, HWND};

use crate::codex_map::Catalogue;
use crate::win::tabs::shared::codex_page::CodexPage;

pub fn create(parent: HWND, instance: HINSTANCE) -> Result<CodexPage, String> {
    CodexPage::create(parent, instance, Catalogue::Geology, &[])
}
