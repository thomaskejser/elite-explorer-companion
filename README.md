# Explorers Companion

Explorers Companion is an in-game HUD for Elite Dangerous explorers on Windows.
It shows where the rare stars, unlogged biology and points of interest are, and copies the next system to plot to the clipboard.

- A model of the galaxy, built from Spansh, EDSM, EDAstro and Canonn data, gives 2.6 million unscanned systems a chance of holding each kind of rare arrival star.
  The kinds are black holes, Wolf-Rayets, Herbig Ae/Be stars, O-types, supergiants, neutron stars and white dwarfs.
- The model also lists 3.3 million systems likely to hold biology nobody has logged, and the gas giants whose temperature says they are green.
- Predictions are odds.
  A star is certain only once the game reveals its class or a scan confirms it.
- Plotting a route on the galaxy map reveals the arrival star of every hop.
  The HUD reads that route, so one plot can confirm rare stars thousands of light years away before anyone flies there.

The program, `explorers-companion.exe`, follows the game's journal and status files.
It never reads the game's screen or memory, and never sends input to the game.

## What you see in game

The HUD is a set of transparent panes over the game.
Each pane shows only on the screens it serves, and all of them hide when Elite is not in front; the FSS bars alone show while you move their width slider.
[The overlay's design document](overlay/DESIGN.md) describes every pane in full.

### In flight

- **Current system** (top centre): its name and star type, then icons with counts.
  - Counts cover the bodies, biological and geological signals, Earth-like, water and ammonia worlds, green gas giants, signal sources, asteroid clusters, points of interest, stations and carriers.
  - It also tallies the stars and planets you have scanned here, and after a honk the body count is what you have left to scan.
  - A planet count is green while one of those planets may hold a plant missing from your codex and you have not surface-scanned it.
  - A `~` marks a predicted count of green gas giants, from a scanned temperature.
- **Travel line** (bottom centre): the plotted route from left to right.
  - Your system, the next two and the destination each show their star, distance, bodies, biology, stations, carriers and discoverer.
  - Jumps that need a neutron or injection boost have their own colour.
- **Nearest** (top right, under the clock): the nearest confirmed find of each rare kind, green gas giants, neutron star, fleet carriers open to everyone with Universal Cartographics, with Vista Genomics and with a redemption office for vouchers, and unvisited point of interest of each type (anomalies, crystals, clouds, molluscs, space trees, seed pods, Guardian and Thargoid sites, catalogued sights).
  It also lists the nearest Universal Cartographics, Vista Genomics, large pad with repair, technology brokers and material traders.
  Carriers, material traders, points of interest, stars and technology brokers each have a subheader, and the other rows come first.
  A confirmed find is a rare star your route plots revealed that you have not visited and nobody has scanned.
- **Range line** (top left corner): your jump range with the fuel and cargo aboard, your supercharged range, your carrier's state, and the neutron route or tour you are following.
- **Unsold** (left edge): what you have scanned and not sold yet, with an icon, a count and the total value for each genus, for geology, and for each type of planet and star.
  Exploration values are a low estimate, because the game also pays for bodies you found and never scanned; geology counts only entries the game gave you a voucher for.
- **Clock** (top right corner): systems visited this session, systems per minute and the local time.

In hyperspace, the HUD shows the system you are jumping to.
A plot that reveals rare stars lists them in a popup for two seconds.

### Near a planet's surface

A line at the top centre replaces the current system and the travel line.
It shows what is left on the body:

- each genus not yet logged, with its value, the samples taken and your distance from the nearest sample against the minimum the species needs, with an arrow for the shortest way clear of every sample, and at the left edge the kind of ground players report each genus on;
- the geology types scanned, out of the body's total.

### On the galaxy map

- **Sector table** (bottom left): your sector and the 26 around it, with the number of undiscovered objects of each kind the model expects there, and the total for the region.
  Selecting a sector copies its best system.
- **Mini map** (above the sector table): the same sectors from above, with your route, your carrier's route, your confirmed finds, parked fleet carriers and deep-space stations; the carriers in the Nearest table are pink.
  A deep-space station has the square station icon when it has large pads and an outpost with solar panels when it has none.
- **Destinations** (right edge): the nearest finds and station services, in the same place as in flight, your tour, and the eight most valuable systems within 250 Ly with unlogged biology.
- **Carrier navigation** (left of the destinations): your carrier's next five stops, while it has a destination.
- **Coordinates** (bottom centre): your system, the plotted destination and the difference between them.

### On the system map

Under the system's name, a list of up to 12 bodies with something left to do:

- each genus the body may hold, with its chance, or its value once a surface scan has named it;
- its geological signals;
- its value for mapping, from a threshold you set (1 million credits by default);
- a flag when nobody has set foot on it.

Green marks biology or geology that is probably new to your codex in this region.
The system's points of interest are listed underneath.

### In the FSS

A row of labelled bars above the spectrum shows where each type of object lies, so you can tell what a wave is before you tune to it.
If the bars do not line up with the spectrum, move the **FSS bar width** slider on the Settings tab while the FSS is open.
The current system, your carrier's state and the clock stay on screen, so the counts change as you resolve bodies.

### In the surface scanner (DSS)

The planet's name and the biology and geology left on it stand at the top centre, as they do near the surface.
Under them is the planet's type and its atmosphere, each with its icon.

### Sounds and lights

- A chime plays when a plot reveals a rare star, and a tick when the clipboard changes.
- During a hyperspace jump, a voice warns when the next system's arrival star is a black hole, neutron star or white dwarf.
- A voice says when the FSS finds a gas giant that is probably green, or biology on a body, and when a surface scan names biology that is probably missing from your codex, or that probably nobody has reported to Canonn in that region; a gold star marks such a plant on the HUD.
- A voice says when a system holds notable stellar phenomena, such as space trees, molluscs or crystals, and a pin marks them beside the system's name even if nobody has reported them.
- A voice names an unusual body as you scan it, such as a high gravity world, a landable world with rings, an unusually large gas giant or a rare atmosphere.
- When your fuel cannot finish the plotted route, the HUD names the last star on it where you can refuel in time and marks it with a yellow drop, and a voice reminds you when you get there.
- Everything the voice says also flashes in red near the top of the screen, even with sounds off.
- On a VKB STECS throttle, the three LEDs show fuel, the arrival star of the next jump, and the cargo scoop and shields.

## The application window

A standard window opens beside the HUD.
Closing it quits the program, HUD included.

| Tab        | What it shows                                                                                                                                                                                                                        |
| ---------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| Stars      | The galaxy's regions shaded by how many of one kind the model expects there. Zoom into a region, its sectors and their likeliest systems, search for a sector by name, or show the star types missing from your codex.               |
| Exobiology | A galaxy map of the species you have not logged in each region, or the colour variants nobody has reported there, and what stars or materials to look for. The top line says what your unsold exploration and biology data is worth. |
| Geology    | A galaxy map of the geysers, fumaroles, gas vents and lava spouts you have not logged in each region.                                                                                                                                |
| Aliens     | A galaxy map of every Guardian and Thargoid site, coloured by type. Zoom into a region for its sectors, and into a sector for its sites and their distance.                                                                          |
| POI        | A galaxy map of the space plants, molluscs, crystals, clouds and anomalies you have not logged in each region, and the catalogued sights you have not visited.                                                                       |
| Bodies     | The same map for planet types, or for the green gas giants, reported and predicted.                                                                                                                                                  |
| Ship       | The ship you are flying: every module with its icon, rating and engineering. The hex nut by a module lists its grade 5 engineers and how far they are. It also opens the build in [EDSY](https://edsy.org) or copies a link to it.   |
| Carrier    | Your fleet carrier's position, jump state and Tritium, the planned route to a destination you set, and where to buy Tritium.                                                                                                         |
| Stats      | Your finds, and the finds you visited, per day and kind.                                                                                                                                                                             |
| Legend     | Every icon in the HUD and on the maps, with what it means: planets and their atmospheres and rings, stars, exobiology, ship modules and map marks.                                                                                   |
| Settings   | Every choice about the HUD, and how the predictions fared in the systems you visited.                                                                                                                                                |
| Log        | The program's run log, live.                                                                                                                                                                                                         |

Clicking a row that names a system copies the name.

## Getting started

**Download the `.msi` from the [latest release](https://github.com/thomaskejser/elite-explorer-companion/releases/latest) and open it.**

- The installer is one file of about 530 MB with the program, the galaxy data and everything else it needs.
  It installs for your Windows account without an administrator prompt.
- The installer is not signed, so Windows SmartScreen warns when you run it: choose *More info*, then *Run anyway*.
  Windows 11's Smart App Control blocks it when that is on.
- Run the game **borderless**.
  The HUD cannot be drawn over a fullscreen one.
- The program finds the journal through Windows' Saved Games folder, so there is no path to set.
- The first start copies the 1.2 GB galaxy database to `%LOCALAPPDATA%\explorers-companion\state.duckdb`.
  In flight the program holds about 100 MB of memory; it peaks near 700 MB while it starts.
- Back up `state.duckdb`.
  It holds your settings and every system you have seen, visited and found, and nothing can rebuild it.
- A newer version brings newer galaxy data.
  Its first start moves your history and settings across and keeps the old file beside the new one.
- Uninstalling leaves `state.duckdb` in place.

### Keys

The keys work only while Elite is in front, and the game still receives them.
Change them on the Settings tab.

| Default key             | Action                                                                                                     |
| ----------------------- | ---------------------------------------------------------------------------------------------------------- |
| `Up` / `Down`           | Select the previous or next row and copy its system                                                        |
| `Page Up` / `Page Down` | Go to the previous or next table on screen                                                                 |
| `Shift+N`               | Plot the neutron route with the fewest jumps to the selected row, up to 10,000 Ly; press again to clear it |
| `Shift+T`               | Plan a short tour of the confirmed finds and points of interest within 1,000 Ly; press again to clear it   |
| `Shift+Backspace`       | Mark the selected prediction as not existing                                                               |
| `Shift+A`               | Record that the selected prediction is the plotted destination under another name                          |

Paste the copied name into the galaxy map's search and plot.
On a neutron route or a tour, each arrival copies the next system.

### Settings

Changes apply at once and are saved as you make them.

| Page      | What you choose                                                                                                                                                              |
| --------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| General   | Sounds, throttle lights, navigation keys, HUD size and opacity, travel line width, the mapping value that lists a body, and whether the HUD stays when Elite is not in front |
| Keybinds  | The key for each action                                                                                                                                                      |
| Placement | Where each HUD stands on the screen, with two sliders each; the HUD shows while you move it                                                                                  |
| Mini Map  | The kinds drawn as dots on the mini map                                                                                                                                      |
| Tour      | The kinds a tour visits                                                                                                                                                      |
| Publish   | What the program uploads                                                                                                                                                     |

The HUD scales itself to the height of the game window, and the HUD size setting multiplies that.

### What goes over the network

- The program asks Spansh and EDSM about your current system and the systems on your route, and EDSM for the coordinates of your carrier's destination.
  It also asks Spansh for the nearest open carriers with Universal Cartographics, Vista Genomics or a redemption office, and for Tritium.
  It reads the list of Deep Space Support Array carriers from EDAstro when it starts.
  These requests name systems or positions, never your commander.
- It uploads nothing unless you tick a box on the Publish page:
  - EDSM: the systems you were first to discover, when you sell their data.
    This needs your EDSM commander name and API key.
  - Spansh: every neutron star you scan, sent through EDDN, the community's public data relay.
    A hash stands in for your commander name.

## For developers

The project has two halves:

- **The model** (Python and DuckDB SQL, in `etl/`, `schema/`, `common/` and `scripts/`) merges the community data into `elite_mapping.duckdb` and derives the predictions from it.
- **The overlay** (Rust, in `overlay/`) is the HUD and the application window.
  It reads a copy of the model's tables in its own state file and never opens the model.

### Prerequisites

- Windows 10 or 11, and Git for Windows, whose Git Bash runs the `.sh` scripts.
- For the app:
  - Rust 1.88 or later through [rustup](https://rustup.rs), with the stable MSVC toolchain.
  - Visual Studio Build Tools with *Desktop development with C++* and a Windows SDK.
  - The .NET SDK 6 or later, only for the installer.
    The build fetches WiX and DuckDB's extensions itself.
- For the databases:
  - Python 3.12 on the `PATH` as `python`, with `pip install duckdb==1.5.4 numpy pandas orjson Pillow scipy`.
    DuckDB must be exactly 1.5.4, the version the overlay pins, so both write the same file format.
  - 250 GB or more of free disk on the repo's drive.
    The model is about 106 GiB, and a first build also downloads Spansh's 114 GB galaxy dump.
    DuckDB spills to the system temp directory; `ELITE_TEMP_DIR` moves it.
  - 4 GB of free memory.
    Every step caps DuckDB at 2 GB, and the largest loads peak at 3.8 GB in all.
  - Most of a day for a first build.
    A refresh takes about 90 minutes.

### Build the app

```bash
./build-app.sh                 # overlay/target/release/explorers-companion.exe
./build-app.sh --installer     # overlay/target/dist/installer/ExplorersCompanion-<version>.msi
./explorers-companion.sh       # or explorers-companion.cmd: runs it against elite_mapping_current.duckdb
```

- The first build compiles DuckDB and takes about four minutes.
- The program carries no galaxy data.
  It needs `elite_mapping_current.duckdb` to run from the repo, and the installer packs `seed/elite_mapping_seed.duckdb`, so run `./build-data.sh` first on a fresh clone.
- The installer takes about seven minutes, most of it compressing the galaxy data.
- [The overlay's README](overlay/README.md) covers the build, the flags, the installer and where state lives.

### Build or refresh the databases

```bash
./build-data.sh                    # the full catalogues on an empty folder, else a refresh
python etl/<table>/refresh.py      # one table, e.g. etl/carrier/refresh.py
python etl/refresh_current.py      # after one table: copy the model into the app-state file, about a minute
python scripts/etl_report.py       # each script's last run, its duration and the rows it changed
```

`build-data.sh` runs every step in dependency order and stops at the first failure:

1. It creates the app-state file, `elite_mapping_current.duckdb`, if it is missing.
2. It downloads each table's source, stages it and merges it into `elite_mapping.duckdb`.
   After the first build it asks each provider only for the time since the last load; `--window 1day|7days|1month|full` overrides that.
3. It copies the tables the overlay reads into the app-state file.
4. It builds the installer's seed, `seed/elite_mapping_seed.duckdb`.

Before a refresh:

- Back up `elite_mapping_current.duckdb`.
- Close the overlay, and every other program that has one of the databases open.
  DuckDB allows one writer per file, and a read-only handle blocks it too.
- To score the predictions afterwards, take the snapshots that [the refresh-data skill](.claude/skills/refresh-data/SKILL.md) describes.
  The refresh deletes the predictions it resolves.

When a refresh stops, fix the cause and run the same command again: every merge resumes.
Two steps may skip with a message instead of failing: the commander-alias export and `system_unfound`.
If a crash leaves an `elite_mapping.duckdb.wal` that stops the file opening, run `ATTACH 'elite_mapping.duckdb' AS m` and `CHECKPOINT m` from an in-memory DuckDB.

Read [the ETL conventions](ETL.md) before changing anything under `etl/`, `schema/` or `scripts/`.
The data side has no test suite; [CLAUDE.md](CLAUDE.md#verification-in-place-of-tests) says how a change is checked.
The overlay's tests run with `cargo test --release` in `overlay/`.

### The databases

| File                             | What it is                                                                                                     | Written by                                             |
| -------------------------------- | -------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------ |
| `elite_mapping.duckdb`           | The model, about 106 GiB: the galaxy as the providers publish it, and the predictions                          | `etl/`                                                 |
| `elite_mapping_current.duckdb`   | The app state: what this commander has seen, visited and found, the settings, and a copy of the model's tables | the overlay, and `etl/refresh_current.py` for the copy |
| `seed/elite_mapping_seed.duckdb` | The installer's seed, about 1.2 GB: empty app-state tables and the copy of the model's tables                  | `etl/build_seed.py`                                    |
| `etl_log.duckdb`                 | The run log: each script's duration, outcome and rows changed                                                  | `common/runlog.py`                                     |

- The app state cannot be rebuilt, so back it up.
  The model can be rebuilt from the providers.
- `scripts/build_fresh_db.py --swap` keeps the previous model as `elite_mapping_pre_fresh.duckdb`.
  Delete it once you trust the new model.

### Documents

| File                                                                         | What it covers                                       |
| ---------------------------------------------------------------------------- | ---------------------------------------------------- |
| [CLAUDE.md](CLAUDE.md)                                                       | Repository overview, every command, and verification |
| [GLOSSARY.md](GLOSSARY.md)                                                   | What each term means                                 |
| [ETL.md](ETL.md)                                                             | The rules for anything that touches data             |
| [MODEL.md](MODEL.md)                                                         | The prediction model and the measurements behind it  |
| [SOURCES.md](SOURCES.md)                                                     | Every source, what it feeds and what it can prove    |
| [DEAD_ENDS.md](DEAD_ENDS.md)                                                 | Targets ruled out, with the reason                   |
| [CLEANUP.md](CLEANUP.md)                                                     | What must never be deleted, and why                  |
| [RARE_DISCOVERABLES.md](RARE_DISCOVERABLES.md)                               | The original taxonomy of rare discoverables          |
| [overlay/README.md](overlay/README.md)                                       | The overlay's build, installer and state files       |
| [overlay/DESIGN.md](overlay/DESIGN.md)                                       | What every pane and tab shows, and why               |
| [lore/RAXXLA.md](lore/RAXXLA.md), [lore/RAXXLA_LORE.md](lore/RAXXLA_LORE.md) | The Raxxla search log and lore                       |

## Limits

- The game publishes no list of its systems, so the data covers only the space players have reported.
- The model covers the Live galaxy, not Legacy.
- Carriers move and some sites disappear, so a position is where something was last reported.

## Data sources and credits

- [Spansh](https://spansh.co.uk): galaxy, body and station dumps, carrier and Tritium searches, and system look-ups.
- [EDSM](https://www.edsm.net): systems, bodies, codex reports and discoverers.
- [EDAstro](https://edastro.com): sectors, systems, fleet carriers and points of interest.
- [Canonn](https://canonn.science): codex reports, points of interest, and the Guardian and Thargoid sites.
- [EliteDangerousRegionMap](https://github.com/klightspeed/EliteDangerousRegionMap) by klightspeed (MIT): the region grid.
- [EDMC-BioScan](https://github.com/Silarn/EDMC-BioScan) and [EDMC-ExploData](https://github.com/Silarn/EDMC-ExploData) by Silarn (GPL-2.0): exobiology species, values and colony distances.
- CMDR Arcanic and CMDR Regza: the green gas giant model, as [edGGG](https://ed-ggg.github.io/edggg/densitydemo.html) publishes it.
- EDCD's FDevIDs and coriolis-data, the Elite Dangerous Wiki and Elite Dangerous Utilities: engineers, ship modules and drives, alien sites, and Sirius brokers.
- SrvSurvey: the travel line is modelled on its jump panel.

[SOURCES.md](SOURCES.md) lists every source and its caveats.

## Licence

- Apache License 2.0: see [LICENSE](LICENSE) and [NOTICE](NOTICE).
- Elite Dangerous is a trademark of Frontier Developments plc.
  This project is not affiliated with or endorsed by Frontier Developments.
