# HUDs

**One file per HUD.**
A HUD is one pane laid over the game, and everything that decides how it looks is in its own file, named after it: `clock.rs` is the clock, `nearest.rs` the Nearest table.

| place         | what it holds                                                                      |
| ------------- | ---------------------------------------------------------------------------------- |
| `<name>.rs`   | one HUD: its `HUD` description, its layout and its drawing                         |
| `mod.rs`      | the list of HUDs (`Pane`) and the types they describe themselves with              |
| `shared/`     | the window every HUD is drawn in, and the tables, sheets and text helpers they use |

- Each file starts with `pub(super) static HUD: Hud`, which states where the HUD stands, its font, its background, and its layout and draw functions.
- A HUD never uses another HUD's tables or widgets: what two of them need moves to `shared/`.
- A HUD only draws.
  What it shows is worked out and tested in the modules above `src/hud/`, such as `jump.rs`, `nearest.rs` and `exobio.rs`, and reaches it in the `Scene`.
- `Hud::place` names the saved place in the `setting` table, so changing one loses the position a player gave that HUD.

## Add a HUD

1. Write `<name>.rs` with its `HUD`.
2. Add it to `Pane` and `Pane::hud()` in `mod.rs`.
3. Create its window in `src/main.rs`, and decide in `src/app.rs` on which game screens it shows.
4. If a player should be able to move it, add it to `MOVABLE` in `mod.rs`: that gives it its sliders on the Settings tab.
5. Describe it in `overlay/DESIGN.md`, which says why each HUD behaves as it does.
