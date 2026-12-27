# Glossary

The words this project uses for what a system, a star or a body is to the commander and to the model.
Each term means exactly this in code, in SQL, on screen and in every `.md` file; where a stored name predates a term, the entry says so.

## What happened to a system

| term | means | where it is decided |
|---|---|---|
| **known** | Somebody has reported the system: it has a row in the model's `system_known`. A route plot alone makes a system known, with its arrival-star class and no bodies, so known says nothing about discovery. | `system_known` |
| **scanned** | Somebody has scanned the system: it has body data in the model's `system_body`, so its arrival star is discovered and carries somebody's name. The `is_known` columns of `system_seen` and `system_confirmed` hold this, despite their name: TRUE scanned, FALSE not, NULL not yet checked (shown as not scanned). | `sql/record_seen.sql`, `model.system_known_probe` |
| **seen** | Elite told this commander the system's arrival-star class without a visit: a route plot (`NavRoute.json`, class and position) or a jump target (`FSDTarget`, `StartJump`, class only). | `system_seen` |
| **visited** | This commander arrived in the system. | `system_visited`, and `system_confirmed.visited` |
| **find** | A system whose seen arrival class is one of the kinds, recorded for good on the day Elite revealed it, whether or not it was later visited or is scanned. The app-state table holding the finds is named `system_confirmed`, and the Stats tab charts finds. | `system_confirmed`, `sql/promote_confirmed.sql` |
| **confirmed** | A find this commander has seen and not visited, and that nobody has scanned: a rare star known to exist and still undiscovered. Every confirmed list, count and dot reads this one pool: the HUD's Nearest, the Stars tab's confirmed list, `Conf` and dots, the mini map's dots and the tour. | `{{CONFIRMED_CTE}}` (`overlay/sql/confirmed_cte.sql`) |
| **discovered** | The game's `WasDiscovered`: somebody sold the body's scan to Universal Cartographics. It is per body and is the game's record, not this project's; a body somebody scanned but has not sold is not discovered. | journal `Scan` |
| **first** | A system where this commander scanned a body nobody had discovered (`WasDiscovered` false). | `exobio::Here::first` |
| **DSS value** | What mapping a body with the Detailed Surface Scanner pays, from its class, terraform state, mass and whether it was discovered and mapped before; the best case, with the efficiency bonus. | journal `Scan`, `overlay/src/dss.rs` |
| **first footfall** | A landable body nobody has set foot on: the journal's `WasFootfalled` false. | journal `Scan` |
| **wrong** | A system this commander established does not exist: the route would not plot, or the arrival found nothing (`SHIFT+BACKSPACE`). | `system_wrong` |

## What the model says

| term | means | where it is decided |
|---|---|---|
| **kind** | One predictable rare object: black hole, Wolf-Rayet, Herbig Ae/Be, O-type, supergiant, neutron star, white dwarf; carbon and S-type stars are sighted kinds, found and confirmed but never predicted. | `overlay/src/kinds.rs` |
| **predicted** | A system the model gives a probability of holding each kind, with no body data. | `system_predicted` |
| **chance** | One system's probability of one kind, including the probability that the system exists. | `system_predicted.p_*` |
| **expected** | A sum of chances over a sector, a square, a region or the galaxy: the number of the kind the model expects there. | `sql/sector_expected.sql`, `sql/region_expected.sql` |
| **catalogued** | A predicted system that is known: it is in the dumps with exact coordinates and only lacks a scan. The overlay shows it like any other prediction. | `system_predicted.is_catalog` TRUE |
| **boxel-predicted** | A predicted system that is in no dump: inferred from a gap in the Stellar Forge's boxel index sequence. | `system_predicted.is_catalog` FALSE |
| **outcome** | What a visit to a predicted system turned up, kept beside the chances as they stood before the visit. | `system_outcome` |
| **unfound** | A real catalogued star with a trustworthy position that no system in the game can be matched to, by name or by any cross-identification held; a hunting list, never a prediction. | `system_unfound` |

## Places

| term | means |
|---|---|
| **region** | One of the game's named galactic regions (Odin's Hold, Izanami, ...), from the region map. |
| **sector** | A grid cell of the galaxy whose systems share a name (`Eol Prou`): procedural, or hand-named (crafted) where a sector name stands alone. |
| **square** | One cell of the Stars tab's region-level grid, picked by a click: the column of sectors stacked above and below the galactic plane at that point of the top-down map. |
| **void cross** | The plus sign of sector strips through Sol, seen top-down, where the Stellar Forge suppresses mass-h systems and the rare objects they hold: sector columns 38–40 (x = −1,345 to +2,495 Ly) and rows 18–19 (z = −1,065 to +1,495 Ly), at every height. No Wolf-Rayet occurs in it, mass-h systems are about 10× sparser, and near the x = 0 and z = 0 planes black holes, neutron stars and supergiants are suppressed too, by distance from the plane. It is the macro `void_cross` in SQL and `names::in_void_cross` in the overlay, and the mini map draws it darker; MODEL.md, *The void cross*. |
| **boxel** | A cube inside a sector at one mass code, named by the letters and number in a procedural system name (`AA-A h0`). |
| **mass code** | The letter `a` to `h` in a procedural name: the boxel size, which bounds the mass of the primary star. |
| **arrival star** | The star a jump drops the ship at; its class is what a route plot reveals. |
| **lookahead systems** | The systems ahead on the plotted route that the travel line shows with full data: the next two and the final destination, or every system ahead when three or fewer are left. Each has a column of the same width as the current system's, with its star icon on the line, then its distance, name, one line of icons and its discoverer; the hops between the last two are markers with only a star icon and a distance. `jump::lookahead`, `overlay/DESIGN.md` *Next jump*. |
| **colour star** | The star that decides an exobiology variant's colour: the planet's nearest parent star that is not a brown dwarf, else the arrival star. |

## Exobiology

| term | means |
|---|---|
| **genus** | A family of organisms (`Stratum`, `Bacterium`); a surface scan (DSS) names the genera on a body. |
| **species** | One organism of a genus (`Stratum Tectonicas`); a ground scan names it. |
| **variant** | A species in one colour (`Stratum Tectonicas - Green`, `codex_ent_stratum_07_m`): the unit the codex records. |
| **cell** | The bucket the odds are kept by: atmosphere, body type, a 20 K temperature band and a star. |
| **logged** | Recorded in the commander's codex: a `CodexEntry` in the region, which the codex keeps once per region. |
| **new** | Probably not logged in this region: shown green. |

## Data

There are two kinds of database: the reference database, the galaxy as everybody reports it, and the app-state database, what this commander did.
The first can always be rebuilt from the providers; the second cannot, so it is the one to back up.

| term | means |
|---|---|
| **reference database** | The **model**, `elite_mapping.duckdb`: the galaxy as Spansh, EDSM, EDAstro and Canonn report it, and the predictions derived from it, written only by `etl/` and refreshed with `./build-data.sh`. The same for every commander, rebuildable, and never opened by the overlay. |
| **model** | The reference database: the short name the code and the other docs use. |
| **app-state database** | `elite_mapping_current.duckdb` in the repo, or `%LOCALAPPDATA%\explorers-companion\state.duckdb` for an installed overlay: the **app state** in `main` and the **mirror** in `model`. The only file the overlay opens. |
| **app state** | The `main` schema of the app-state database: what this commander has seen, visited and found, and the overlay's settings. It cannot be rebuilt. |
| **mirror** | The `model` schema of the app-state file: a copy of the model tables the overlay reads, rebuilt by `etl/refresh_current.py`. |
| **seed** | `seed/elite_mapping_seed.duckdb`: an empty app state plus the mirror, shipped with the installer. |
| **raw source** | A staging table holding a provider download, costly to fetch again. |

## Units

| term | means | where it is decided |
|---|---|---|
| **Ly** | Light-year, written `Ly`, capital L and lower-case y, the way the game itself writes it on every distance it shows. Every distance and column heading on the HUD and the main window, and every `.md` file, uses it, never `LY` or `ly`; matching the game wins over the IAU's `ly`, so a figure on the HUD reads like the one beside it in the game. The model's `COMMENT ON` text and the ETL scripts' console output still write `ly`. | `overlay/src/table.rs:light_years`, `overlay/src/theme.rs` |
