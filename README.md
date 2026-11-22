# Explorers Companion

An Elite Dangerous companion for explorers: an in-game HUD for Windows that tells you where the rare things are and routes you to them.
The HUD, `explorers-companion.exe`, is backed by a model of the galaxy built from the community's data (Spansh, EDSM, EDAstro, Canonn).
The model predicts which unvisited systems hold rare arrival stars (black holes, Wolf-Rayets, Herbig Ae/Be, O-types, supergiants, neutron stars, white dwarfs) and where exobiology and geology nobody has logged are likely to be.
The HUD follows your journal as you fly, shows only what matters on the screen you are on, and puts the next system to plot on the clipboard for the galaxy map's search.

- It reads the game's journal and `Status.json`, and captures the screen only to read the FSS spectrum bar; it never sends input to the game.
- Predictions are odds, not finds: nothing is certain until the game reveals the star or a scan confirms it.
- A route plot on the galaxy map reveals every hop's arrival star, so one plot can confirm rare stars thousands of light years away before anyone flies there.

## What you see in game

The HUD is a set of transparent panes drawn over the game, each shown only on the screen it is for, and all hidden when Elite is not in front.
`overlay/DESIGN.md` describes every pane in full.

### In flight

A pane at the top centre, between the canopy's comms and ship panels:

- **Nearest**: the nearest confirmed find of each rare kind (stars your route plots revealed that nobody has scanned), the nearest open fleet carrier, the nearest neutron star and the nearest unvisited point of interest.
  A target more than one boosted jump away gets a neutron chain solved live at your ship's range, and the row shows the next hop to plot.
- **Next jump**: the route still ahead, scaled by distance, with neutron-boosted legs in their own colour.
  The system being jumped to shows its star spelled out (with Spansh's or EDSM's subtype once looked up), its jump length, whether a carrier is there, and who discovered it and when, or `Undiscovered`.
  When the target has unlogged biology predicted, a line gives its expected value, its candidate bodies and the likely species.
- **The system line**: icons and counts for the system you are in: bodies, bodies with biological signals, geological signals (green when the geology is probably new to your codex for this region), Earth-like, water and ammonia worlds, signal sources, stations and carriers.
  Before any scan the biology count and the worlds can come from the FSS spectrum prediction, marked `~` or `>0` as probable.
- **The carrier line**: your fleet carrier's state (ready, jumping with a countdown, or cooling down) and the clock.

A plot that adds rare arrival stars shows a popup for two seconds listing them.

### On the galaxy map

- **Sector table** (bottom left): your sector and the 26 around it, each with the expected number of undiscovered objects of each kind and how many heavy (mass code `h`, `g`, `f`, `e`) predicted systems it holds, plus the region's total.
  Moving the cursor onto a row copies the best system in that sector.
- **Sector mini map** (above the sector table): the same block seen from above over the galaxy's star glow and region borders, with your plotted route, your carrier's route, your confirmed finds and your ship.
- **Plan pane** (right edge):
  - the ten nearest unvisited points of interest (anomalies, notable stellar phenomena, Guardian and Thargoid sites, generation ships and more);
  - your carrier's next five stops towards the destination set on the Carrier tab;
  - the most valuable systems within 250 ly with biology nobody has logged.

### On the system map

A list of every body in the current system still worth landing on, ranked for landing:

- the body's icon and name, and a flag when nobody has set foot on it;
- each genus it may hold, with its chance, or its value once a surface scan has named it;
- geological signals, green when probably new to your codex;
- the body's value at base Vista Genomics prices;
- the system's points of interest under it.

A body leaves the list once everything on it is logged.

### In the FSS

When the FSS opens, the overlay reads the spectrum bar and draws the predicted body icons above it, where the game will draw them once the bodies are resolved, so Earth-like, water and ammonia worlds and signal sources show before you tune to them.
`overlay/FSS_SPECTRUM.md` explains the spectrum and how the prediction is learned.

### Sounds and lights

- A short chime when a plot reveals a rare star, and a tick when the clipboard changes.
- On a VKB STECS throttle, its three LEDs show fuel, the arrival star of the next jump (neutron, white dwarf, black hole), and cargo scoop and shield state.

## The application window

A standard window beside the HUD, in the taskbar and Alt+Tab; closing it quits the overlay.

| tab | what it shows |
| --- | --- |
| Map | the galactic regions shaded by how many of one kind are still expected there; click a region for its best sectors, click a sector to copy its best target |
| Regions | one sortable row per region with its predicted systems, visited systems and expected objects of each kind |
| Sectors | one sector found by name: where it lies, and every system in it the overlay tracks |
| Codex | the codex entries of a region you have not logged yet, and the nearest system where each was reported |
| Trade | the nearest Universal Cartographics, Vista Genomics, large-pad repair, technology brokers and material traders |
| Engineers | the nearest engineer for each module type at grade 5, and for each Odyssey suit and weapon modification |
| Guardian | the nearest site of each Guardian kind |
| Thargoid | the nearest site of each Thargoid kind |
| Carrier | your fleet carrier: where it is, its jump state, a destination with the planned route and Tritium needed, and the cheapest and bulk Tritium nearby |
| Stats | finds and finds visited per day, one line per kind |
| Settings | everything you choose about the HUD, the key bindings, and how the predictions fared in the systems you visited |
| Log | the overlay's run log, live |

Clicking a row that names a system copies it to the clipboard.

## Getting started

- **There is no installer or published release yet.**
  Running the overlay today means building it from source and building the seed database from the model (see *For developers*).
- What a release will ship is two files side by side:
  - `explorers-companion.exe`, the program;
  - `elite_mapping_seed.duckdb`, the seed: the model's predictions and lookups, about 1.2 GB.
- On first start the seed is copied to `%LOCALAPPDATA%\explorers-companion\state.duckdb`, which then holds everything the overlay learns about your flying: systems seen, visited and confirmed, systems marked wrong, and your settings.
  It cannot be rebuilt from anything, so back it up.
  A newer seed placed beside the exe is installed on the next start, and your own tables are migrated across into it; the old file is kept beside it.
- The journal is found through Windows' Saved Games folder, so no path needs setting.
- Run the game **borderless**: the FSS reading captures the game's window and cannot see a fullscreen one.
- The HUD sizes itself to the game window's height (100% at 1440 px), whatever Windows' display scaling; the Settings tab scales it further.
- Only one overlay can use a state file at a time.
- Memory: the overlay caps its database at 4 GB (`overlay/sql/connect.sql`), and in play it holds about 100 MB, peaking near 500 MB, on top of what the game needs.

### Settings

Everything you choose is on the Settings tab, saved as you change it and applied at once, on four pages:

- General: play sounds, drive the VKB throttle lights, global navigation keys, show the HUD when Elite is not in front, drag panes with the mouse, HUD size (70–175%) and opacity (50–100%);
- Keybinds: click an action's button, then press the new key;
- Mini Map: which kinds get dots on the galaxy map's mini map;
- Debug: keep every FSS screenshot, for recalibrating the spectrum prediction.

### Keys

The keys work only while Elite or the overlay is in front, and always pass through to the game.

| default key | action |
| --- | --- |
| `Up` / `Down` | previous / next row; the row the cursor lands on is copied to the clipboard |
| `Page Up` / `Page Down` | previous / next table on screen |
| `Shift+N` | plot a fewest-jump neutron route to the selected row; again to clear it |
| `Shift+Backspace` | mark the selected prediction as not existing: it would not plot, or nothing was there |
| `Shift+A` | the selected prediction is the plotted route's destination under another name |
| `Shift+S` | capture the galaxy map, for finding giants on it (`GALAXY_MAP_GIANTS.md`) |
| `Shift+T` | plan the shortest tour of every confirmed find and POI within 1,000 ly, of the kinds ticked on the Settings tab; again to clear it |

Paste the copied name into the galaxy map's search and plot.

## For developers

The project has two halves sharing one data contract:

- **The model** (Python and DuckDB SQL, `etl/`, `schema/`, `common/`, `scripts/`): downloads Spansh, EDSM, EDAstro and Canonn data and merges it into `elite_mapping.duckdb`, then derives the predictions, the exobiology odds and everything else the overlay reads.
- **The overlay** (Rust, `overlay/`): the HUD and the application window, reading a mirror of the model in its own state file and never the model itself.

### Prerequisites

- **Windows 10 or 11.** The overlay is a Win32 program and reads the game's journal and window.
- **Git for Windows**, whose Git Bash runs the `.sh` scripts below.
- **For the app:**
  - Rust through [rustup](https://rustup.rs), the stable MSVC toolchain, 1.88 or later (`overlay/Cargo.toml` is edition 2024).
  - Visual Studio Build Tools with *Desktop development with C++* and a Windows SDK. Rust links with the MSVC linker, the bundled DuckDB compiles with its C++ compiler, and `build.rs` needs the SDK's `rc.exe` for the icon and version resource.
  - The .NET SDK 6 or later, only for the MSI installer. Its build fetches WiX from NuGet itself.
- **For the databases:**
  - Python 3.12 on the `PATH` as `python`.
  - Its packages: `pip install duckdb==1.5.4 numpy pandas orjson Pillow scipy`.
    DuckDB must be exactly 1.5.4, the version the overlay pins, so both write the same file format.
  - Disk: the model is about 91 GiB and never shrinks in place, and a first build downloads Spansh's full galaxy dump of about 114 GB, so leave 250 GB or more free on the repo's drive.
    DuckDB spills to `elite-explorer-companion` under the system temp directory; `ELITE_TEMP_DIR` moves it.
  - Memory: leave 4 GB free while building.
    - The steps run one at a time, and every one caps DuckDB at 2 GB (`common/db.py:MEMORY_LIMIT`, which `common/current.py` shares); no loader sets its own.
    - The cap covers DuckDB's buffer pool only, so a loader's process peaks above it: 2.0 to 3.8 GB private for the loads that touch the big tables (`system_known` 3.8, `station_service` 3.6, `system_body` 3.4, `codex_sighting` 3.3, `system_predicted` 3.0), and about 0.5 GB for the small ones.
    - A loader's memory grows to its cap whatever the query needs, because DuckDB keeps the blocks it scanned cached until the process exits, so plan for the cap, not the data.
    - Beyond the cap DuckDB spills to disk rather than failing, and a query that still fails is split into buckets rather than given a larger cap, as `system_known`, `system_body`, `system_exobio` and `prediction_outcome` are.
  - Time: a first build runs for most of a day: `system_known`'s load takes about an hour and `system_body`'s merge of 590M bodies about 4.5 hours, besides the downloads.
    A refresh a day after the last takes about 75 minutes, half an hour of it `station` re-reading Spansh's 4.6 GB station dump; one twelve days after the last spent about an hour on `system_known` and `system_body` alone.

### Build the app

```bash
./build-app.sh                 # overlay/target/release/explorers-companion.exe
./build-app.sh --installer     # also the MSI, overlay/target/dist/installer/ExplorersCompanion-<version>.msi
./explorers-companion.sh       # or explorers-companion.cmd: runs it against elite_mapping_current.duckdb
```

- The first build compiles DuckDB and takes about four minutes; `.cargo/config.toml` limits it to 8 parallel jobs.
- The exe carries no galaxy data: it needs the databases below, `elite_mapping_current.duckdb` to run from the repo, or `seed/elite_mapping_seed.duckdb` for the installer.
- `--installer` packs the seed into the MSI, so on a fresh clone run `./build-data.sh` first; `-p:Seed=<path>` on `dotnet build -c Release installer` takes a seed from elsewhere.
  The MSI build compresses the 1.2 GB seed and takes about eight minutes.
- `overlay/README.md` covers the build, the flags, what ships and where state lives.
- `explorers-companion.exe --help` lists the flags; they are for development, and everything a player chooses is on the Settings tab.

### Build the databases

```bash
./build-data.sh                    # the full catalogues on an empty folder, else a refresh
```

- It runs every step in dependency order and stops at the first failure:
  1. `scripts/create_current_db.py` creates the app-state file, `elite_mapping_current.duckdb`, if it is missing.
  2. Each model table's `etl/<table>/refresh.py` downloads its source, stages it and merges it into `elite_mapping.duckdb`, creating the table from `schema/<table>.sql` on its first run.
  3. `etl/refresh_current.py` copies the tables the overlay reads into the app-state file.
  4. `etl/build_seed.py` builds the installer seed, `seed/elite_mapping_seed.duckdb`.
- On an empty folder the provider windows widen to the full catalogues; after that, the same script refreshes, asking each provider only for the window since the last load.
- `--window 1day|7days|1month|full` overrides that choice for the system catalogue download, as after an interrupted `system_known` load.
  A first build needs the full catalogue: the prediction model fits its rates from well-scanned sectors, and a delta window on an empty folder has none, so `system_predicted` stops on a NULL rate.
- Every merge resumes, so after a failure fix the cause and run the script again.
- Close the overlay first: steps 1 and 3 and the commander-alias export write to or read the app-state file it holds.
- Two steps skip with a message rather than fail: the commander-alias export, which has nothing to read before the first `system_catalog`, and `system_unfound`, whose `staging.catalog_parallax` no script creates (`ETL.md`).
- `.claude/skills/refresh-data/SKILL.md` is the same refresh run step by step, with the before-picture the scorer needs and what each step must print; `CLAUDE.md` lists every command.
- **Read `ETL.md` before changing anything under `etl/`, `schema/` or `scripts/`**: merge-never-drop, natural keys and provenance rules are enforced by review, not by the database.
- There is no test suite; `CLAUDE.md` (*Verification, in place of tests*) says how a change is checked.

### Refresh the reference database

The reference database, `elite_mapping.duckdb` (the model, `GLOSSARY.md`), holds only what the providers had published when it was last loaded, and the overlay sees it only through the mirror in the app-state database.
A refresh brings both up to date.

**Before**

1. Back up `elite_mapping_current.duckdb`: the refresh rewrites its `model` schema, and its `main` schema is the commander's history, which nothing can rebuild.
2. Close the overlay, or the mirror refresh and the commander-alias export cannot open the app-state database.
   The reference database's own steps do not need it closed, since the overlay never opens that file.
3. Close every other handle on `elite_mapping.duckdb`: a `duckdb` CLI, a notebook, or a script still running.
   DuckDB allows one writer, and even a read-only handle in another process blocks it.
4. To score the predictions afterwards, snapshot them first, because the refresh deletes the predictions it resolves.
   With today's date in place of `<YYYYMMDD>`, in a `duckdb elite_mapping.duckdb` session:

   ```sql
   CREATE OR REPLACE TABLE staging.pred_snapshot_<YYYYMMDD>  AS SELECT * FROM system_predicted;
   CREATE OR REPLACE TABLE staging.scanned_before_<YYYYMMDD> AS SELECT DISTINCT system_id FROM system_body;
   ```

**Run**

```bash
./build-data.sh                                   # every step, then the mirror and the seed
python etl/<table>/refresh.py                     # or one table, e.g. etl/carrier/refresh.py
python etl/refresh_current.py                     # after a single-table refresh: the mirror, about a minute
```

- `./build-data.sh` picks each provider's download window from the time since the last load, so a refresh a day later downloads a day of changes and takes about 75 minutes.
- A single table can be refreshed alone, but in dependency order: a table that reads another needs that one refreshed first, which `build-data.sh` and `CLAUDE.md` list in order.
  `system_predicted` needs `prediction_outcome` before it and `--refresh-value` after any `system_body` load.
- After any single-table refresh of a table the overlay reads, run `etl/refresh_current.py` with the overlay closed, or the overlay keeps showing the old rows; `common/current.py:MODEL_TABLES` lists those tables.
- `python etl/build_seed.py` rebuilds the installer seed from the reference database, needed only for a release.

**If it stops**

- Every merge matches on its key and resumes, so fix the cause and run the same command again: finished batches are skipped.
- After an interrupted `system_known` load, pass the window it staged explicitly (`./build-data.sh --window 7days`), because the batches already merged make the automatic choice too narrow.
- If a crash leaves an `elite_mapping.duckdb.wal` that stops the file opening, replay it without loss: attach the file from an in-memory DuckDB (`ATTACH 'elite_mapping.duckdb' AS m`) and run `CHECKPOINT m`.

**After**

- Every merge prints `merged <table>: I inserted, U updated, before -> after rows`; `python scripts/etl_report.py` lists each script's last run, its duration and the rows it changed, and `--history 20` the steps of recent runs.
- A table refreshed twice in a row must report `0 inserted, 0 updated` the second time; anything else is a bug in its merge, not new data.
- `python scripts/score_predictions.py` scores the newest snapshot against what the refresh revealed.
- Start the overlay again and check that its log resolves the current system.

### The databases

| file | what it is | written by |
| --- | --- | --- |
| `elite_mapping.duckdb` | **the reference database** (the model), about 91 GiB: the galaxy per Spansh/EDSM/EDAstro/Canonn. `main` holds the model tables, `staging` the provider downloads, `transform` each load's reshaped input. | `etl/` |
| `elite_mapping_current.duckdb` | **the app-state database**: what this commander has seen, visited and found, and the overlay's settings (`main`), plus `model`, a mirror of the model tables the overlay reads. | the overlay (`main`); `etl/refresh_current.py` (`model`) |
| `seed/elite_mapping_seed.duckdb` | **the installer seed**: the app-state tables empty plus the model mirror; a player's state file starts as a copy of it. | `etl/build_seed.py` |
| `etl_log.duckdb` | **the run log**: how long each ETL script ran, its outcome, and the rows each stage and merge touched; read with `python scripts/etl_report.py`. | `common/runlog.py` |

- The overlay writes only to its app-state file, and never opens the model, so the model can be re-merged while you fly.
- The model is derived and rebuildable; the app state is not, so back `elite_mapping_current.duckdb` up: losing the model costs a re-ingest, losing the app state costs every hour spent flying.
- `elite_mapping_pre_fresh.duckdb`, when present, is the previous model file `scripts/build_fresh_db.py --swap` keeps as a fallback; delete it once the new model is trusted.
- DuckDB allows one writer per file, and any other open handle blocks it.

### Docs

| file | what |
| --- | --- |
| `CLAUDE.md` | repository overview, the databases, every command, verification |
| `ETL.md` | ETL conventions (authoritative for anything touching data) |
| `overlay/README.md` | overlay build, what ships, where its state lives |
| `overlay/DESIGN.md` | what every pane and tab shows, and why |
| `overlay/FSS_SPECTRUM.md` | how the FSS spectrum is drawn and how the slot table is recalibrated |
| `MODEL.md` | the prediction model and the measurements behind each step |
| `DEAD_ENDS.md` | targets ruled out, with the reason |
| `SOURCES.md` | every source, what it feeds, how they overlap and what each can prove |
| `CLEANUP.md` | what must never be deleted, and why |
| `RARE_DISCOVERABLES.md` | the taxonomy of rare discoverables the model was designed from |
| `lore/RAXXLA.md`, `lore/RAXXLA_LORE.md` | the Raxxla search log and lore (search-space narrowing, never a claimed find) |

## Scope

- The game publishes no catalogue of its systems and no API for undiscovered bodies, so the community datasets are a large, biased sample of the space players have reported.
- The model ranks candidates and states its uncertainty; it cannot establish that anything exists until the game reveals it.
- It models the Live galaxy, not Legacy.

## Data sources and credits

- [Spansh](https://spansh.co.uk): galaxy, body and station dumps; the live carrier and Tritium searches; jump-target lookups.
- [EDSM](https://www.edsm.net): systems, bodies, codex reports and jump-target discovery data.
- [EDAstro](https://edastro.com): sectors, systems and points of interest.
- [Canonn](https://canonn.science): the codex reports behind the exobiology odds, stellar phenomena, points of interest, and the Guardian and Thargoid sites.
- klightspeed's [EliteDangerousRegionMap](https://github.com/klightspeed/EliteDangerousRegionMap) (MIT): the galactic region grid.
- The exobiology species, values and colony distances in `input/exobio_species.parquet` come from Silarn's GPL-2.0 EDMC plugins EDMC-BioScan and EDMC-ExploData (`schema/exobio_species.sql`).
- EDCD's FDevIDs and coriolis-data, the Elite Dangerous Wiki and Elite Dangerous Utilities supply the engineer, ship and Sirius broker tables compiled into the overlay.
- The next-jump panel is modelled on SrvSurvey's.
- `SOURCES.md` lists every source, what it feeds and its caveats.

## Licence

- Apache License 2.0: see `LICENSE` and `NOTICE`.
- Elite Dangerous is a trademark of Frontier Developments plc.
  This project is not affiliated with or endorsed by Frontier Developments.
