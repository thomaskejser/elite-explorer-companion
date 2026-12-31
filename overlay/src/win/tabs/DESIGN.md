# Tabs of the background app

**One file per tab.**
The background app is the ordinary window beside the HUD, and each of its tabs has its own file, named after the tab: `stars.rs` is Stars, `settings.rs` is Settings with all its pages.

| place         | what it holds                                                                             |
| ------------- | ----------------------------------------------------------------------------------------- |
| `<name>.rs`   | one tab: its controls, layout, drawing and what a click does                              |
| `mod.rs`      | the tabs' names and order                                                                 |
| `shared/`     | what several tabs use: the galaxy canvas, the codex page, the lists, the buttons          |

- `../main_window.rs` holds the window and the tab strip, and passes messages and answers on to the tabs; no tab's controls are made there.
- A tab never uses another tab's file: what two of them need moves to `shared/`.
- `poi.rs`, `geology.rs` and `bodies.rs` are short because the three tabs are the same page over different codex entries, `shared/codex_page.rs`.
- A tab asks for data with `main_window::push_ask()` and never queries the database.

## Add a tab

1. Write `<name>.rs`.
2. Add its module, its `*_TAB` position and its name in `TAB_NAMES` to `mod.rs`; a tab's position is also the index of its controls in `MainWindow::pages`.
3. Create it in `MainWindow::create()`, and give it its fonts, its layout and its messages in `../main_window.rs`.
4. Describe it in `overlay/DESIGN.md`, which says why each tab behaves as it does.
