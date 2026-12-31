# Explorers Companion — the HUD and its window

The in-game overlay and its application window, built as `explorers-companion.exe`, which Windows shows as Explorers Companion.
`DESIGN.md` is the design document: what it shows, why, and how each part behaves.
This file covers building it, what ships with it and where its state lives.

## Build

```
cargo build --release                  # in overlay/; the first build compiles DuckDB (~4 min)
python etl/build_seed.py               # in the repo root: the seed database a release ships beside the exe
dotnet build -c Release installer      # in overlay/: the MSI, target/dist/installer/ExplorersCompanion-<version>.msi
```

- The exe carries no galaxy data: the model mirror lives in the app-state database, which starts as a copy of the seed.
- `.cargo/config.toml` sets `jobs = 8`, half of this 16-core machine, so a build leaves room for the game while it compiles.
- DuckDB is pinned to the version the ETL uses (1.5.4), so both read and write the same file format.
- `build.rs` writes the resource script (the icon, and a version resource naming the product Explorers Companion at the `Cargo.toml` version) and compiles it with the Windows SDK's `rc.exe`, so the SDK must be installed.
- The icon is `assets/explorers-companion.ico`, drawn by `python overlay/assets/icon.py`; re-run it after changing the drawing.
- The spoken lines are `assets/voice/*.wav`, recorded by `assets/voice.py`; [the voice-clips skill](../.claude/skills/voice-clips/SKILL.md) says how to add or change one.
  The voice is Emma (`bf_emma`) from [Kokoro](https://huggingface.co/hexgrad/Kokoro-82M), Apache-2.0; neither the model nor the recording packages ship with the app.
- Licensed under Apache 2.0 (`LICENSE` and `NOTICE` in the repo root).

## What ships and where state lives

| | where it lives | written by |
|---|---|---|
| the program | `explorers-companion.exe` | `cargo build` |
| the seed: the app-state tables empty, the model mirror, `model.seed_info` | `elite_mapping_seed.duckdb` beside the exe | `etl/build_seed.py` |
| the commander's state, the model mirror and the settings (key bindings, HUD choices) | the file `--state` names, else the nearest `elite_mapping_current.duckdb` in the exe's folder or one above it, else `%LOCALAPPDATA%\explorers-companion\state.duckdb` | the overlay; the mirror by the seed install |
| the run log | the file `--log` names, else `log\explorers-companion.log` beside that `elite_mapping_current.duckdb`, else `%LOCALAPPDATA%\explorers-companion\log\explorers-companion.log` | the overlay |

- **Installing and updating.**
  At start, with no `--state` and no `elite_mapping_current.duckdb` above the exe, the overlay reads the seed beside the exe (else `elite_mapping_seed.duckdb` in the data directory):
  - no state file yet: the seed is copied in as `state.duckdb`;
  - the state file holds the same seed (`model.seed_info.id`): nothing happens;
  - a different seed: the state file is renamed `state-<UTC stamp>.duckdb` and kept, the seed is copied in, and every `main` table is migrated across by column name (`id64` becomes `system_id`), then `is_known` is re-derived against the new mirror.
    A failed migration puts the old file back.
  An installer therefore only places the exe and the seed; the next start does the rest.
- **A file named with `--state`, or found as `elite_mapping_current.duckdb` above the exe, is never replaced.**
  In a checkout the exe in `overlay\target\release` finds the repo's `elite_mapping_current.duckdb` with no flags, so a pinned shortcut, `explorers-companion.cmd` and `explorers-companion.sh` all open the one irreplaceable file the ETL shares, whose mirror `etl/refresh_current.py` refreshes, and log to the repo's `log\`.
- On first start the data directory of an earlier build, `%LOCALAPPDATA%\ed-overlay`, is renamed `explorers-companion`, its unpacked-model caches are deleted, and the key bindings in its `keybindings.json` are imported into the `setting` table once.
- The journal is found through Windows' Saved Games known folder, so a moved or redirected Saved Games still works.
- Only one overlay may hold a state file at a time: DuckDB allows one writer per file.

## The installer

- `installer/ExplorersCompanion.wixproj` is a WiX 5 project: `dotnet build` fetches `WixToolset.Sdk` 5.0.2 from NuGet, so a clone needs only the .NET SDK (6 or later) besides Rust and the Windows SDK.
- It builds the exe into `target/dist`, leaving the development exe in `target/release` alone, and packs it with `seed/elite_mapping_seed.duckdb` and DuckDB's `icu` and `json` extensions into an MSI of about 530 MB.
  The version is the one in `Cargo.toml`.
  `-p:Seed=<path>` takes the seed from elsewhere, such as a downloaded release asset, for a clone without the model.
- Every build packs from scratch, because WiX does not notice a changed seed and would hand back the previous MSI.
- **The installed app downloads no code.**
  The overlay's SQL needs `icu` (`SET TimeZone`) and `json` (`from_json`), which the exe does not contain and DuckDB would otherwise download on first use.
  `installer/fetch-extensions.ps1` downloads both once, at build time, for the DuckDB version `Cargo.toml` pins, and the MSI places them in `extensions\` beside the exe.
  When that folder exists the overlay reads extensions from it alone and never installs one; without it, as in a checkout, DuckDB uses `~/.duckdb`.
  A query that needs another extension must add its name to the script and its file to `installer/Package.wxs`.
- It installs per user, with no administrator prompt, showing a progress window and then an offer to start the app:
  - the exe, the seed, the extensions, `LICENSE.txt` and `NOTICE.txt` into `%LOCALAPPDATA%\Programs\Explorers Companion`;
  - a Start menu shortcut;
  - the folders the overlay writes to, `%LOCALAPPDATA%\explorers-companion` and its `log`.
- An equal or higher `Cargo.toml` version replaces the installed one and a lower one is refused; bump it for every release, so players can tell them apart; the `UpgradeCode` in `installer/Package.wxs` must never change.
- The MSI never touches `state.duckdb`: the next start finds the new seed and migrates the commander's tables as above.
- Uninstalling removes everything it installed, the shortcut and any folder left empty; the commander's state and the log stay.
- The MSI is not signed, so SmartScreen warns on first run.
  Windows 11's Smart App Control blocks unsigned programs when it is on. While it is only evaluating, as in Windows Sandbox, Windows can hold the MSI for about two minutes, twice, before a ten-second install.
- The `install-deploy` skill (`.claude/skills/install-deploy/SKILL.md`) checks an MSI and publishes it.

## Run

```
explorers-companion.exe                                     # follow the journal
explorers-companion.exe --state C:\path\to\elite_mapping_current.duckdb
explorers-companion.exe --sector "Eol Prou" --trace
```

- `explorers-companion.exe --help` lists every flag; they are for development: where the files are, a forced sector, tracing and timing.
- Everything a player chooses is on the Settings tab, saved in the `setting` table: sounds, throttle lights, navigation keys, showing the HUD when Elite is not in front, where each HUD stands, HUD size and opacity, the DSS value from which the system map lists a body, and the FSS bar width.
  A new choice belongs there, not in a new flag.
- The HUD sizes itself to the game window's height, 100% at 1440 px; see `DESIGN.md`, *Size follows the game*.
- Launched from a terminal it prints to it as well as to the log; double-clicked it opens no console.

## Inspecting reads

```
explorers-companion.exe --dump --state <copy of elite_mapping_current.duckdb> --pos X Y Z [--sector S] [--chain-to X Y Z --range R]
```

- Runs every read a repaint makes at that position, plus an optional neutron chain, and prints the rows as JSON.
- Point it at a copy: it attaches the state file read-write.

## Layout

| module | owns |
|---|---|
| `kinds.rs` | the vocabulary: one row per predictable object, every name it goes by and its arrival classes |
| `database.rs`, `sql/*.sql` | all SQL; kinds-derived fragments are filled into `{{NAME}}` slots once at start-up |
| `dbworker.rs` | the database thread; `Ask` and `Answer` are the requests and replies |
| `app.rs` | the event loop: journal, status, keys, repaints |
| `theme.rs`, `table.rs`, `row.rs` | colours, widths and column order; placing text |
| `game_api/` | the files the game writes, one module each: the journal, `Status.json`, `NavRoute.json` and the key bindings |
| `ship.rs`, `route.rs`, `names.rs` | jump range, stored routes, procedural names |
| `refuel.rs`, `unusual.rs`, `unsold.rs` | where to refuel on the plotted route, which scanned bodies are unusual, what the unsold data is worth |
| `neutron_route.rs`, `kdtree.rs` | fewest-jump neutron chains |
| `notice.rs` | how the red notice of a spoken line blinks and fades |
| `voice.rs`, `assets/voice.py`, `assets/voice_check.py` | the spoken lines, for a black hole, neutron star or white dwarf ahead for biology, a green gas giant or an unusual body found by a scan, and for the star to refuel at, and the scripts that record and check the clips |
| `lights.rs`, `timing.rs`, `trace.rs`, `log.rs` | what the throttle LEDs mean, slow-read timing, tracing, the run log |
| `hud/` | the HUD, drawn with GDI: one file per pane, `mod.rs` their list, `shared/` the window and what panes share |
| `win/main_window.rs` | the application window and its tab strip |
| `win/tabs/` | one file per tab, `mod.rs` their order, `shared/` what tabs share |
| `win/tabs/log.rs` | the Log tab: streams the run log |
| `win/tabs/shared/expected_table.rs` | the sortable expected-objects table: the Stars tab's list of a region's top sectors |
| `win/tabs/shared/sector_systems.rs` | the Stars tab's list of the systems tracked in one sector, click to copy |
| `win/tabs/settings.rs` | the Settings tab: its controls, the key buttons, which rebind the navigation keys, and its summary of predictions against the outcomes of visited systems; settings are saved in the `setting` table |
| `win/tabs/stats.rs` | the Stats tab: finds visited and finds per day, one line per kind |
| `loadout.rs`, `modules.py`, `win/tabs/ship.rs`, `win/module_icon.rs` | the Ship tab: the ship's modules with an icon each, and its EDSY link; the pull that wrote the compiled-in `assets/modules.csv`, `assets/ships.csv` and `assets/blueprints.csv` |
| `win/tabs/legend.rs` | the Legend tab: every icon and what it means, drawn by the HUD's own code |
| `win/tabs/carrier.rs`, `market.rs` | the Carrier tab's card, with the cheapest Tritium from Spansh |
| `publish.rs` | the Publish settings: discovered systems to EDSM on each sale, neutron stars to EDDN as they are scanned |
| `carriers.rs` | the HUD's Nearest carriers: the nearest carrier anyone may dock at for each service, searched live on Spansh |
| `sirius.rs`, `sirius_brokers.py` | the nearest Sirius tech broker, from the compiled-in `assets/sirius_brokers.csv`, and the one-time pull that wrote it |
| `engineers.rs`, `engineers.py` | the grade 5 engineers of each module type and their distance, from the compiled-in `assets/engineers.csv`, and the one-time pull that wrote it |
| `win/tabs/aliens.rs`, `alien.rs`, `alien_sites.py` | the Aliens tab: every Guardian and Thargoid site on the galaxy map by type, from the compiled-in `assets/alien_sites.csv`, and the extract from the model's Canonn codex that wrote it |
| `win/tabs/shared/canvas.rs` | the galaxy canvas every map tab shares |
| `win/tabs/{poi,geology,bodies}.rs`, `win/tabs/shared/codex_page.rs`, `codex_map.rs`, `win/tabs/shared/marks.rs` | the POI, Geology and Bodies tabs and the Stars tab's `Missing from my codex`: regions shaded by codex types not logged, and marks where each was reported |
| `win/tabs/exobiology.rs`, `exobio_codex.rs` | the Exobiology tab: regions shaded by species not logged or variants never reported, and what to look for |
| `win/tabs/stars.rs`, `win/tabs/shared/map.rs` | the Stars tab: regions shaded by expected objects, click for the region's top sectors, double-click to open the region's sector grid, click a sector for its systems, Zoom out back to the galaxy |
| `win/hotkeys.rs`, `win/clipboard.rs`, `win/focus.rs`, `win/notify.rs`, `win/vkb.rs` | a low-level keyboard hook, the clipboard, the focus gate, sounds, the VKB throttle |
| `paths.rs` | where things live: the data directory, the journal, the seed, the log folder |
| `dump.rs` | `--dump` |
