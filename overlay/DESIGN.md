# Explorers Companion — sector-ranked rare-object HUD

`explorers-companion.exe`: a HUD of eighteen panes laid around the game's screen, each shown on the game screens it serves, plus a standard application window with tabs.
`README.md` covers the build, where the state lives and the flags; this file is why it behaves as it does.

```
explorers-companion.cmd                        # follow the journal, state in elite_mapping_current.duckdb
explorers-companion.exe                        # follow the journal, state in %LOCALAPPDATA%\explorers-companion
explorers-companion.exe --sector "Eol Prou"    # force a sector, ignore the journal
```

Everything a player chooses is on the Settings tab and saved in the `setting` table (see *The Settings tab*); the flags are for development.

## The overlay never reads the game's screen

**No feature may capture, sample or analyse what the game draws, at any rate or for any purpose.**
Copying the game's picture and interpreting it while the commander plays may break the game's terms of service, so a design that needs it is rejected, however useful, and no setting may turn it on.

- **What the running program may use**:
  - the files the game writes: the journal, `Status.json`, `NavRoute.json` and the key bindings;
  - the model, the app state, and what Spansh and EDSM answer;
  - from Windows, the game window's title, place, size and whether it is in front (`screen::game_area()`, `focus::is_foreground()`), and the key presses of *Keys and visibility*.
- **What it may not use**: the pixels of the game's window or of the desktop by any route (GDI, `PrintWindow`, desktop duplication, Windows Graphics Capture, a screenshot file), the game's memory, or input sent to the game.
- `GetDC(None)` in `Overlay::render()` is not a capture: `UpdateLayeredWindow` takes it to present the HUD, and nothing is copied from it.
  Every `BitBlt` copies the overlay's own drawing into the overlay's own window.
- **When the game writes no file for something**, the overlay shows what the files and the model do support, or a fixed guide the commander reads against the game, as the FSS range bars are.
- **A person may still look at the screen while designing.**
  In a design session, a screenshot or recording may be taken to check the HUD's look or to learn how the game behaves, and a constant may be measured from it (a colour, a place, a proportion).
  The result enters the code as a fixed number; the capture tool and its images stay out of the program, the installer and the repository.

## What it shows

The sector the commander is in and the 26 around it, one row each, as a bare table (see *Sector table*); selecting a row copies the best system in that sector.

- The sector table has no title bar, status line or footer: the overlay's messages (`App::note()`) go to the run log, which the main window's Log tab streams.

| Column | Meaning |
| --- | --- |
| `SYSTEM` | Predicted system name. Dimmed once the galaxy map has revealed its arrival class, because it is no longer a gamble. |
| `Ly` | Light-years from the commander, on every table. A leading `~` marks a boxel centroid rather than a position, good to about ±640 Ly at mass code `h`. POIs and plot-only predictions have exact coordinates and get a plain number. A dash means unlocated, which is not the same as near. |
| `TYPE` | What kind of target the row is; for a boxel-gap prediction its mass code, rendered `Mass H` and highlighted at `h`. Not called `MC`, because POIs, neutrons and carriers share the column and are not mass codes. |
| `BLK HOLE` `WOLF-RAY` | Black hole, Wolf-Rayet: the two that decide the ordering. |
| `HERBIG` | Herbig Ae/Be, the only prediction whose rate rises with galactocentric radius, so the best rim-ward target. |
| `O-TYPE` | O-type star (~30,000–50,000 K, blue). Concentrated in mass code `g`; the richest sectors sit ~55 kly from Sol on the far side of the core, so check distance before routing. |
| `SUPERGNT` | Supergiant. Mostly mass code `e` by count, densest at `h`. A route plot confirms one only as probable; see below. |
| `NEUTRON` `WHT DWRF` | Neutron star, white dwarf; near their base rate almost everywhere. |

**Every column must be confirmable by a route plot**, because the only thing the overlay learns about an unvisited system is its arrival star.
A helium-rich gas giant fails it, being a planet, so it is not predicted (`DEAD_ENDS.md`).

### Supergiants are confirmed from the letter and the mass code

- The journal's `StarClass` (`FSDTarget`, `StartJump`, `NavRoute.json`) is short codes only: a B supergiant plots as plain `B`.
  The long `B_BlueWhiteSuperGiant` spellings belong to `Scan`, which needs the ship in the system.
- The mass code in the system's name supplies the rest, because a supergiant is far heavier than a main-sequence star of its letter.
  `kinds::arrival_class()` reads a letter in these mass codes as the supergiant, measured over known first stars in the model:

  | Letter | Mass codes | Supergiant share | Elsewhere |
  | --- | --- | --- | --- |
  | `A` | `f` `g` `h` | 100% | 7.8% in `e`, 0 of 2.3 M in `d` |
  | `B` | `h` | 56% | 2.3% in `f`, 0.01% in `e` |
  | `F` | `e` | 67% | 0 of 4.8 M in `d` |
  | `G` | `e` | 55% | 0 of 3.5 M in `c` and `d` |
  | `M` | `e` | 63% | none in `a`–`c` |

- So a `SUPERGNT` confirmation is **probable, not certain**, unlike every other kind; `system_confirmed.star_class` keeps the plain letter, which says so.
- Kinds declare these pairs in `by_mass`; the Rust (`arrival_class`), the SQL (`arrival_sql`, the `ARRIVAL_S`/`ARRIVAL_T` fragments and `CLASS_CASE`) and the known-system probe in `etl/refresh_current.py` all read them from there.
- A `Scan` names the luminosity class, so `system_outcome.found_supergiant` is exact.
- Giants (`K_OrangeGiant`, `M_RedGiant`) are not a kind: they are common (a red giant in about 106,000 `b` and 74,000 `d` systems) and sit in the `d` pool the model does not predict.

### Probability cells

- Each probability is a two-decimal fraction (`0.38`), right-aligned, shown separately.
- Colour is a 10-step red→orange→yellow→green ramp, linear over `0.05`–`0.60`, fixed rather than stretched per sector so a number is always the same colour.
  The range is measured: the 3,669,169 displayed values at or above `0.05` have median `0.163`, p99 `0.576`, max `0.576`, so most cells land red or orange and green stays rare enough to mean something.
- A `-` (below `0.01`, `theme::MIN_SHOWN_PROBABILITY`) is uniformly dim.
  That bound is deliberately not the gradient's `0.05`: one answers "is this worth a line at all", the other "what does a colour mean"; values between clamp to the bottom step.
- A sector row's probability cells sum each probability over every predicted, unvisited system in the sector: the expected number of undiscovered objects of each type.
  The table keeps room for the 27 sectors and the `REGION` line.
  These sums use the **count** ramp: the same ten colours, log-scaled over 0.1 to 100 expected objects, fixed, because 0.6 expected black holes must not paint the same green as a 60% chance of one.

### Probabilities are never combined

- There is no headline `RARE%`: the `p_wr` column comment says it competes with `p_bh` for the same primary star, so the two must never be added or multiplied.
- The ranking uses `max(BH, WR)`, which needs no independence assumption.
- Only BH and WR sort the list; the other five are shown but not ranked on, because neutrons and white dwarfs would rank by how ordinary a system is.
- A sector's candidates are ranked heaviest mass code first, then by probability, then by expected body count and alphabetically; never by distance, because everything in a sector is already close.
  Mass code leads so that every `h` system in the sector is offered before any lighter one, whatever its odds; `Σ H` says how many there are.

### Read the ranking with this caveat

Every `p` is fitted per (mass code, plane_r band), and a sector sits inside one band, so a sector offers about four distinct rows, one per mass code present.
**Within a mass code the ordering is not meaningful**; that is the first thing to fix before trusting a rank inside one.

### What is in the pool

**Every prediction, whichever way it is known.** Both halves of `system_predicted` are one pool, shown, summed and ranked alike; `is_catalog` decides only whether a coordinate is exact:

| | what it is | coordinates |
| --- | --- | --- |
| `is_catalog = TRUE` | Plot only: in the dumps with no body row, the shape a plotted route leaves (`SOURCES.md`). | exact |
| `is_catalog = FALSE` | Boxel-predicted: in no dump, inferred from a gap in the Stellar Forge's index, or a sector's guessed first `h` or `g` system. | the boxel centroid, up to 1280 Ly across, so the `Ly` column marks it `~` |

- The two differ in what the model already knows, not in how the HUD treats them: in a mass-`h` sector a plot-only name takes `alpha` (10) times a never-reported one's share of the sector's remaining black holes and Wolf-Rayets (`MODEL.md`), because the galaxy map shows those stars and commanders plot routes through them.
- Mass code `e` dominates both halves, and an `e` row's best rare can be an order of magnitude below an `h` row's.
- The gap layer is thin and core-biased: a lower bound, not a census; the first-system guesses read high (`p_exist`).

**At least 1% on one rare** (`MIN_RARE` in `src/database.rs`): `≥ 0.01` on at least one of `BH`, `WR`, `HERBIG`, `O-TYPE`, `SUPERGNT`, per column, never summed.

- `NEUTRON` and `WHT DWRF` are excluded from the test because, at base rate everywhere, they would pass everything.
- It removes 9,002 of 306,770 rows (7,522 `e`, 160 `f`, 657 `g`, 663 `h`), leaving 297,768 across 11,809 sectors; the weakest survivor offers 0.0102 on its best rare.
  It is in practice a filter on `e`, and raising it would cut into `e` first and hardly touch `f`/`g`/`h`.
- A sector's candidates exempt `h` from it, so all of a sector's `h` systems are offered whatever their odds; the logged counts (`sql/sector_summary.sql`) still apply it.

**Not marked wrong.** A system `SHIFT+BACKSPACE` put in `system_wrong` leaves the rows and every sum built from this pool: the sector rows, the `REGION` total and the Stars tab, so retiring a sector's only Wolf-Rayet candidate takes that sector's `WOLF-RAY` sum to zero at once.

**Not gated.** The first system of a sector's g boxel (`<sector> <letters> g0`) is predicted only behind the sector's `AA-A h0`: where the model does not know that h0, the row's `gated_by` names it, and the `{{UNGATED}}` fragment (part of `{{OFFERABLE}}`, the one filter every pool applies) keeps the row out of the rows and every sum until the h0 is in `system_seen` (plotted) or `system_visited`.
So plotting a sector's h0 adds its g probes at once, with no refresh.
Lookups that recognise a system (`record_seen`, `system_pos`, `outcome_visit`) read past the gate, so a gated system plotted directly is still known as a prediction.

**Probabilities include existence.** A first-system guess may not exist, so its `p_*` columns arrive already multiplied by `p_exist` from the model; the HUD shows and sums them as they are.

**Not visited, and arrival class not yet revealed.** A route plot rewrites `NavRoute.json` with every hop's class and `FSDTarget` gives one; a boxel prediction asks only "what is the arrival star", so a revealed class settles it (rare: it moves to Confirmed; ordinary: nothing is left to gamble on).

- Every pool applies this test: the sector rows' sums and candidates and the `REGION` total.
  Applying it to the rows alone makes a route plot through a neighbour invisible: Graea Hypa had 160 unvisited predictions of which 106 were already classed, summing to 45.5 expected black holes against a true 3.5, and 172 sectors carried some version of that error.
- A revealed class reaches a prediction three ways (`{{SEEN_JOIN}}` in `database::fragments()`): by name, by the hop's `SystemAddress`, and through `system_alias`.
- The address arm also covers boxel predictions, which have no id64 in the model: `sql/boxel_id64.sql` derives the address from the mass code, the grid cell holding the boxel centroid and the index at the end of the name.
  Crafted sector spheres overlap, so the galaxy map routes a predicted name such as `Col 359 Sector IH-V e2-13` to a system it calls `Stock 1 Sector HW-W e1-13`.
  Both names point at the same boxel and index, so the hop's address equals the derived one and the plot settles the row with no keypress.
  The derived address agrees with the hop's address for all 20 `SHIFT+A` aliases whose two names share an index; the 3 that disagree pair different indices.

## Sector table

The sector pane's one table: the 27 grid cubes of the 3×3×3 block centred on the ship's, the ship's own among them, each with the expected objects left in it, so "is this sector worth staying in" is decided against its neighbours.
The ship's sector is not listed system by system: selecting its row copies its best system, exactly as a neighbour's row does.

| Column | Meaning |
| --- | --- |
| `SYSTEM` | the sector's name; the ship's own sector in green |
| `Σ H` `Σ G` `Σ F` `Σ E` | how many systems of mass code `h`, `g`, `f`, `e` the sector's pool holds; `Σ H` highlighted when above zero |
| `Ly` | light years from the ship to the system the row copies, with `~` when that system is a boxel centroid; a dash when the row copies nothing but the sector name |
| probabilities | expected objects of each type, summed over the pool, on the count ramp |

- Procedural sectors are 1280 Ly cubes on one grid, origin (−49985, −40985, −24105), and `sector.sector_id` is the cell, `x + 128·y + 16384·z`.
  The ship's cell is computed from its position, so it works inside a hand-named sphere too.
- There are always 27 rows, in three groups ordered as they stand in space: the 9 cubes above the ship's layer, then the 9 in it, then the 9 below it.
  Each group starts with the cube straight above, at, or below the ship's, then goes clockwise from north as seen from above: N, NE, E, SE, S, SW, W, NW, with north +z and east +x.
  The grid has six populated layers, and the galactic plane sits on the boundary between the middle two (y ≈ −25 Ly), so near the plane one vertical group is tens of light-years away.
- The table has no picture of where a cube lies: the selected row lights its sector's name on the mini map pane (see *The sector mini map*).
- A faint dotted 1 px line, one dot in every `TABLE_RULE_STEP` (3) pixels in `TABLE_RULE`, divides the sector table's rows; Nearest has none.
- An empty cube keeps its row with `-` in every column.
  A named one is still selectable and copies the sector's own name, so its emptiness can be checked against the galaxy map or EDSM; an unnamed one is skipped, because nothing in it can be copied.
- A cube no system we know of lies in has no `sector` row and so no name; it shows `unnamed sector` in grey and is reached by hand on the galaxy map.
  Most of these sit beyond the outermost populated layers.
- Systems named under a hand-authored sector are not counted in the cube they lie in: their `sector` is the sphere's name, which has no grid cell.
- The pool is the same for every row (predicted, not visited, not classed, not marked wrong), or the comparison would be between two different things.
- Its last line is the current region's `REGION` total over the same pool, so a sector reads against the whole region; it shows the region's bare name, and the cursor skips it.
  The region is the `region_map` cell under the ship (`sql/region_of.sql`), the region the game's codex records, because a sector can straddle a region border (Dryooe Prou's `sector.region_id` is Inner Scutum-Centaurus Arm, while Dryooe Prou FF-Z d696 lies in Odin's Hold); only without a position is it the sector's.
  In hand-named space there is no region, so there is no line.

### The sector mini map

The mini map pane is the sector table's 3×3×3 block seen from above, a 3×3 grid with north (+z) up and east (+x) right, set in the galaxy around it.

- The pane fills the space above the sector pane: as wide as it, and as tall as is left up to the top of the screen the sector pane is on (`MonitorFromWindow`), with `EDGE_MARGIN` between the two and at the top, as at the sector pane's edges.
  `Overlay::fit_above()` re-measures this on every redraw, so it follows the sector pane's size and position and has no place of its own.
- The grid keeps its own size, centred in the pane: every cell is square, because sectors are 1,280 Ly cubes, and as wide as the longest of the 27 names.
  The rest of the pane shows the galaxy around the block at the grid's scale, so a larger pane shows more of it, not a larger grid.
- Each cell is one column of the block and lists its three sectors top to bottom: the one above the ship's layer, the one in it, the one below.
  The names are deliberately quiet greys, so the route and the stars read first: the ship's own `MINIMAP_NAME_HERE`, the rest of its layer `MINIMAP_NAME`, above, below and any `unnamed sector` the faintest, `MINIMAP_NAME_OFF`.
- The names come from the rows the sector table already holds (`App::rows[SECT]`), so the map agrees with the table by construction.
- The sector table's selected row lights its name on the map in `MINIMAP_NAME_LIT`, in whichever of the three lines it stands, so moving the cursor through the table shows where each sector lies; with the cursor in another table nothing is lit.
- The background is `galaxy_density`, the Stars tab's star glow, and the region borders from `region_map`, the Stars tab's 49.35 Ly region grid, drawn where two neighbouring pixels fall in different regions, in `MINIMAP_REGION_BORDER`.
  `sql/minimap_density.sql` and `sql/minimap_regions.sql` return both for the block plus `MINIMAP_PAD_CELLS` (64) density cells, about 6,300 Ly, on every side, enough for the pane at any HUD font; they are asked when the ship moves, and by every refresh until one asked from the ship's position has been painted (`App::painted_pos`), as a newer refresh supersedes an unstarted one.
  `MiniDensity::at()` interpolates the glow between cell centres so the 98.7 Ly cells do not show as blocks.
- The glow is stretched on a log scale between the 2nd and 99th percentile of what is drawn (`MINIMAP_STRETCH`), so neither a uniformly dense block nor one bright cell flattens it.
- It fades to nothing over the last third of a cell's width at the pane's edges (`MINIMAP_MARGIN_DIV`), round at the corners.
  The glow is drawn at `MINIMAP_ALPHA` (0.55) of the pane's opacity and the region borders at `MINIMAP_REGION_ALPHA` (0.7), so the game shows through; text, grid lines and the route stay fully opaque except where they cross the fading edge.
  The ship's cell is tinted toward `CUBE_FOOTPRINT`.
  - The void cross (GLOSSARY.md, `names::in_void_cross`) is drawn darker: its glow mixed `MINIMAP_CROSS_DIM` (0.35) toward `MAP_SPACE` and laid at `MINIMAP_CROSS_ALPHA` (0.7) in place of `MINIMAP_ALPHA`, so the game behind shows through less and the strips read as the empty space they are for rare finds.
- The background is computed once per block and pane size and cached (`Overlay::backdrop()`), because it costs a log and an interpolation per pixel of a pane that can be a million pixels.
- This commander's confirmed finds (`sql/map_confirmed.sql`, the Stars tab's dots) are `MINIMAP_DOT` (2) pixel squares in their kind's heading colour from the sector table (`theme::kind_colour()`, the header colour for a kind with none), under the route.
  They are drawn in `theme::dot_rank()` order, so where dots overlap a Wolf-Rayet covers the rest and a black hole covers everything.
  A kind unticked on the Settings tab's Mini Map page is not drawn (`Prefs::draws_on_map()`); the Stars tab's dots are unaffected.
  They are re-read with every table refresh, so a plot that confirms new ones shows them at once.
- The deep-space stations are drawn over the dots and the parked carriers and under the pink ones, in `STATION` (`#9fc4e8`), a quarter taller than a text line (`STATION_MARK_PERCENT`), on a dark `MAP_SPACE` rim (`vector::map_station()`).
  - The cockpit's station icon (`vector::station()`) has large pads; an outpost, solar panels beside a hull with a mast and a keel (`vector::outpost()`), has none, so a large ship cannot land there.
  - They are vector icons painted into the pane's own bitmap while GDI draws it (`draw_stations()`), so the names and the ship stay on top; each of the two is worked out once a repaint and stamped at every station (`vector::Stamp`), because the smoothing costs far more than the copy.
  - They are `sql/map_stations.sql`: every listed `station` with `is_deep_space`, about 100, read once at startup.
    The tag means the developers placed it more than 2,000 ly from Sol; within 100 ly of Colonia only Colonia itself has it.
  - An icon closer than its own height to one already drawn is skipped (`spread()`); the query puts the stations with the most large pads first, so a starport hides the megaship and the outpost beside it.
- The reliably parked fleet carriers are drawn over the dots and under both routes, each as the carrier line's icon (`carrier_icon()`), as tall as a text line, in `JUMP_CARRIER` (`#ffb347`), the colour every other carrier on the HUD takes.
  They are `sql/map_carriers.sql`: every `carrier` row with `is_reliable` (moved over a year ago, docked at within the last 90 days) at its `carrier_position`, about 3,200 of them, read once at startup since the mirror changes only between runs.
  An icon whose centre falls in the same half-icon square as one already drawn is skipped, so the bubble's 2,700 draw as a few hundred and a repaint stays cheap.
  A parked carrier is where it was last reported, not a promise: it can jump at any moment and the mirror would not know until the next `carrier` load.
- The carriers of Nearest's `Carriers` group (`nearest::carriers()`: `UC CARR`, `VISTA CARR`, `REDEEM CARR`) are drawn over them with the same icon in pink (`NEAREST_CARRIER`, `#ff5fd2`), once where one carrier fills several rows.
- The commander's carrier route is drawn under the ship's route, one pixel of quiet violet (`MINIMAP_CARRIER_ROUTE`) with a small dot at each stop.
  It is `Database::carrier_path()`: from the carrier's position, the pick of `sql/carrier_next.sql` repeated from each stop at the full 500 Ly until the Carrier tab's destination, at most `CARRIER_PATH_HOPS` (100), so its first leg is the carrier's next jump.
  Each pick takes ~40 ms, so the chain is worked out only when the carrier view is re-read (a carrier event or a new destination), not on every redraw.
  It does not follow a jump scheduled in game to anywhere else; with no destination set there is no line.
- The plotted route (`NavRoute.json`, the hops *Next jump* reads) is drawn over it by `jump::map_route()`: a dot at every stop with known coordinates, joined by lines.
  The next leg is `JUMP_CYAN`, a leg longer than the ship's unboosted ceiling (`ship::unboosted_ceiling`) is `JUMP_TEAL`, any other leg `JUMP_ORANGE`; legs already flown, and the stops they leave, take the dim `JUMP_DIM` / `JUMP_TEAL_DIM`.
  The ship's place on the route is its current system; when that is not on the route, the first leg is the next.
  It is projected on the galactic plane, ignoring y, from the block's corner `sql/minimap_density.sql` returns (one row even where nothing is known), and clipped to the pane.
- Two icons are drawn last, over the dots, both routes and the sector names, with the same projection and clipped to the pane; a position that is unknown or falls outside the pane draws nothing.
  - The carrier: the carrier line's icon (`carrier_icon()`), as tall as a text line and in the same state colour, at the carrier's position (`journal::Carrier::pos`, as the carrier view resolved it: the journal's `StarPos`, else the model's position for the system, else the centre of its id64 boxel).
    That is the carrier route's first point when a destination is set, and it is drawn without one too.
  - The ship, over the carrier: a dot in `MINIMAP_SHIP` (`#00ffff`, the galaxy map's own colour for the current system) at the current system (`App::pos`), its radius swelling from `MINIMAP_SHIP_R` 2 to 5 pixels and back every `MINIMAP_SHIP_PULSE_MS` (1.2 s) on a cosine (`pulse_radius()`).
  - The pulse runs on `PULSE_TIMER`, every `MINIMAP_SHIP_STEP_MS` (80 ms) on the mini map pane's own window, started by `App::check_focus()` only while the mini map pane is shown and the position known, and killed otherwise.
    A step repaints the mini map pane alone, and only when the whole-pixel radius has changed, about 6 repaints a period; the backdrop is cached, so a repaint costs the copy and the alpha pass over the pane's pixels, not the glow.
- The glow measures where commanders have reported systems, not real star density, as the Stars tab's does.
- With no position there are no sector rows, and the pane is empty.

### What a sector row copies

- The best system in that sector: heaviest mass code first, then the `{{RANK_BY}}` fragment `database::fragments()` builds (`greatest(p_bh, p_wr)`), the one ranking expression in the app.
- With no candidate it hands back the sector name (`Row::target()` falls back to the shown name).
  That name is not a guess, so marking it wrong and aliasing it refuse (`Row::names_a_system()`).
- Summed per-type probabilities are not used to pick the system: across 2,874 sectors the two picks differed in 444, differed about the mass code in all 444, and the summed pick was worse on `greatest(p_bh, p_wr)` in 444 of 444 (mean 0.46 → 0.40), because numerous neutrons and white dwarfs outweigh the column that matters.
- The sector columns stay sums: they answer "is this sector worth the trip", a question about everything in it.

### The row caches ten systems, not one

- The query returns `database::SECTOR_CANDIDATES` (10) candidates in ranking order, carried on the row as `candidates`; `candidates[1]` is the pick.
- Plotting to the pick answers it, so what belongs on the clipboard is the next candidate.
  `App::advance_clipboard()` answers from memory before anything touches the database, instead of waiting ~2.0 s of SQL for `App::place_cursor()` at the end of the repaint.
- Through `App::successor()` the second candidate is what the query would return once the first is answered; for every other table the successor is the first surviving row below the cursor in the rows last painted.
  Both skip every answered name, since one plot often settles several.
- Verified against the database: settle the pick and re-query, and the new pick is the cached next one; settle two, and it is the cached third.
  The extra nine cost ~3 ms, because the window function already ranked the whole partition.

## Eighteen HUD panes

The HUD is eighteen layered windows of the one `Overlay` type, told apart by `win::overlay::Pane`, all repainted from the one `Scene` on every redraw.

### Size follows the game

The HUD is drawn in the game's pixels, not Windows' DPI: its size is `win::overlay::hud_scale()`, the game window's client height over `REFERENCE_HEIGHT` (1440) times the Settings tab's HUD size.

- 1440 is the height every pixel constant in `theme.rs` was tuned at, so a 1440-high game at 100% draws exactly those pixels.
  A 1080 game draws at 0.75, so the travel pane still fits between the canopy's comms and ship panels; a 2160 one at 1.5.
- The game decides how big the canopy is, so Windows' display scaling, which the game ignores, must not change the HUD either.
- The automatic part never goes under `MIN_AUTO_SCALE` (0.5), below which the text stops being legible; the HUD size (70–175%) multiplies on top.
- The scale is applied in one place: `Style` carries it, fonts are made at `FONT_PT` (11) minus the pane's drop times the scale, and every pixel constant passes through `Overlay::px()`.
  Most geometry is in characters and lines and follows the fonts on its own.
- Without the game window the primary screen's height stands in; the journal poll re-reads the game's height, and a change re-styles every pane (`App::follow_game_height()`), which also re-anchors them, each to its saved place if it has one.
- The FSS range bars are sized from the spectrum they sit on, never from the HUD size.

- **Sector** (`Pane::Sector`, at the screen's left edge, its bottom `EDGE_MARGIN` above the screen's bottom): the sector table, with no heading.
  - Its font is `theme::SECTOR_FONT_DROP` (1) point under `FONT_PT`, its rows `SECTOR_ROW_TRIM` (1) pixel shorter than the other tables'.
  - It sits on a dark panel, `PANEL_BG` at `PANEL_ALPHA` (0.6) of the pane's opacity, because at the bottom of the screen it lies over the lit cockpit interior.
  - Every pane on the dark panel feathers it outward, as the mini map fades: its window is the content box grown by `PANEL_FEATHER` (18) px on every side (`Overlay::halo()`), the panel fills the content box solid and fades to nothing across that margin, round at the corners (`feather()` in `apply_alpha`), so a pane has no hard rectangle around it and nothing inside it is faded.
    The margin is outside what the pane anchors and saves: a centred pane keeps its centre, the right and bottom anchors and a saved place name the content box's edge.
  - It keeps its bottom edge when it resizes, so it grows upward.
- **Travel** (`Pane::Travel`, centred on the primary screen, its bottom `EDGE_MARGIN` above the screen's bottom edge): the travel line, the route being flown (see *Next jump*), shown while there is one, and hidden near a planet's surface outside supercruise (`HasLatLong` without `Supercruise`, as the Surface pane shows), whether flying low, landed, in the SRV or on foot.
  - With a route its width never changes: the Settings tab's travel line width, 50% of the screen unless changed, so the line does not shift on every jump; each system's text fits its column, ending anything too long with `…` (`Overlay::clipped()`).
  - It sits on the same dark panel as the sector pane, so it reads over a dense star field.
  - Its font is `theme::TOP_FONT_DROP` (2) points under `FONT_PT`; it keeps its centre and bottom edge when it resizes, growing upwards.
- **Nearest** (`Pane::Nearest`, at the primary screen's right edge, `EDGE_MARGIN` from it, under the Clock bar: its top a bar's height (`Overlay::bar_h`) and two panel feathers below `EDGE_MARGIN`): the Nearest table (see *Nearest*), in the travel pane's font, on the dark panel.
  - Its height is the table's full row count, reserved before the first rows arrive, so it is drawn at its size from the start.
  - It hides near a planet's surface outside supercruise, as the travel line does: it is for choosing where to fly next.
  - It keeps its top-right corner when it resizes.
  - The Plan pane, whose first table is the galaxy map's Nearest, stands in the same corner: the two share one saved place (`hud.place.targets`, `Hud::place`), so Nearest is in the same spot in the cockpit and on the galaxy map, and its sliders move both.
- **Status** (`Pane::Status`, centred across the primary screen, `EDGE_MARGIN` from the top): two centred lines holding only the system the ship is in: its name and star type, and under them what it holds (see *The system line*), shown whenever that system is known, except near a planet's surface, where the surface pane takes its place.
  - It is in the top bars' font (below), on the dark panel, and keeps its centre and top edge when it resizes.
- The travel line and Nearest show on every screen but the station menus, the maps, the FSS and the DSS (`GUI_HIDES_TOP`).
- Status shows on those screens and in the FSS, where its counts change as bodies resolve; the game draws nothing at the top centre there.
- **System** (`Pane::System`, centred across the primary screen, its top `EDGE_MARGIN` below the screen's top edge): the system's name, then every body in the system the commander is in worth flying to and the system's points of interest (see *The system map pane*), in the travel pane's font.
  - The name is centred on the first line in the status pane's font and colour (`JUMP_CYAN`).
  - Its background is solid black (`SYSTEM_BG`) whatever the HUD opacity, because it covers the game's own system name, which stands at the same place.
    It is never smaller than that name with its allegiance (`Overlay::over_game_name()`: `GAME_NAME_CHAR_W` a character, down to `GAME_NAME_BOTTOM`, at a 1440 px game height and scaled with it).
  - It shows only when there is something to list; otherwise the game's own name stands.
  - It keeps its centre when it resizes.
- **Terrain** (`Pane::Terrain`, at the primary screen's left edge, `EDGE_MARGIN` from it, its middle halfway down the screen): the ground to look on for each plant left on the body (see *The terrain pane*), on the dark panel, in the top bars' font.
  It keeps its left edge and its middle when it resizes, so it grows evenly up and down.
- **Unsold** (`Pane::Unsold`, at the primary screen's left edge, `EDGE_MARGIN` from it, its middle halfway down the screen): what the commander has scanned and not sold (see *The unsold pane*), on the dark panel, in the travel pane's font.
  - It shows in the cockpit and hides on the maps, in the FSS and the DSS, and near a planet's surface outside supercruise, as Nearest does; there the terrain pane takes its place.
  - It keeps its left edge and its middle when it resizes.
- **Coords** (`Pane::Coords`, centred across the primary screen, its bottom `EDGE_MARGIN` above the screen's bottom edge): the coordinates of the current system and the plotted route's destination (see *Coordinates on the galaxy map*), in the travel pane's font, on the dark panel.
  It keeps its centre when it resizes.
- **Popup** (`Pane::Popup`, centred across the primary screen, its middle three quarters of the way down so it clears the galaxy map's centre): the route popup (see *Route popup*), in `FONT_PT`; its place is fixed.
- **Planet** (`Pane::Planet`, centred under the Surface pane wherever that stands (`Overlay::place_under()`), so it has no place of its own to set): the type and atmosphere of the planet being mapped, shown only while the DSS is open (see *The planet pane*), in the top bars' font, on the dark panel.
- **Notice** (`Pane::Notice`, centred across the primary screen, `NOTICE_DROP` (100) px under the lowest pane at the top centre, or under the screen's top edge when there is none): the words of the spoken line (see *Sounds*), in red on the dark panel between two red lines with a dark red glow of `NOTICE_REACH` (3) px from their middle, narrower than the travel line's, `NOTICE_FONT_RISE` (7) points above `FONT_PT`.
  - It follows the panes above it as they grow (`Overlay::place_under()`), wherever the player has put them, so it has no place of its own to set.
  - It blinks twice as the line starts, stands until a second after the line ends, and fades (`src/notice.rs`).
    The blinks are 0.4 s apart, because more than three flashes a second can harm people with photosensitive epilepsy.
  - It shows on every game screen, and hides in the camera suite and when Elite loses focus.
- **Minimap** (`Pane::Minimap`, above the sector pane up to the screen's top): the sector mini map (see *The sector mini map*), in the travel pane's font.
- **Plan** (`Pane::Plan`, against the primary screen's right edge, under the Clock bar): the galaxy-map Nearest table, then the `TOUR` table while a `SHIFT+T` tour is planned, and under that the unlogged biology nearby (see *Exobiology*), in the travel pane's font, on the dark panel because the galaxy map behind it is busy.
  It keeps its top-right corner when it resizes, and shares its place with Nearest.
  - `TOUR` (`theme::tour_columns()`): the next `TOUR_ROWS` (10) stops of the tour in the order flown, as `TOUR` (the kind, or for a POI what is there), `SYSTEM` and `Ly`, the leg to that stop from the one before it, the first from the ship (see *`SHIFT+T`: a tour of everything within 1,000 Ly*).
  - The galaxy-map Nearest table (`theme::plan_nearest_columns()`): the stars and the carriers of the Nearest pane, as `NEAREST`, `SYSTEM` and `Ly` (see *Nearest on the galaxy map*).
  - The tables' first columns are both `POI_TYPE_W` (24) wide, so they align, and every table and sheet in the pane ends `SYSTEM`, `Ly`.
  - The nearby-biology sheet under them is stretched to their width: its `SYSTEM` column takes the difference (`MIN_FLEX_CHARS`, 8, at least), and a name too long for it ends with `…`.
- **Carrier** (`Pane::Carrier`, left of the Plan pane, its top level with it): the carrier's navigation, the first `CARRIER_STOPS` (5) stops of the carrier route drawn on the map (`Database::carrier_path()`, `App::set_carrier_jump()`), as `CARRIER` (`Next`, then `Jump 2`…`Jump 5`), `SYSTEM`, and `Ly`, the length of that jump, in the travel pane's font, on the dark panel.
  - Its first row is the carrier's next jump, which nothing else on the HUD shows.
  - A route longer than that adds its last stop as a sixth row, `Jump N` where N is the number of jumps to get there; it is the destination unless the route stops short of it.
  - It shows only while a carrier destination is set and a known system within range gets closer to it, and moves with every carrier event.
  - It keeps its top-right corner when it resizes, and has a place of its own.
- **Clock** (`Pane::Clock`, in the primary screen's top-right corner, `EDGE_MARGIN` from the right and the top): the session's pace and the clock (see *The clock*), on the dark panel, in the top bars' font (below), larger than any table's so it reads at a glance.
  It is shown on every game screen, and hides only with the rest of the HUD when Elite loses focus.
  It keeps its top-right corner when it resizes.
- **Range** (`Pane::Range`, in the primary screen's top-left corner, `EDGE_MARGIN` from the left and the top): one line, left to right, of the ship's jump range now and its neutron-supercharged range beside a neutron icon (see *The ship's jump range*), the carrier's state (see *The carrier line*), the neutron plot SHIFT+N is following, the tour's next stop, and where to refuel (*Refuelling on the route*), each after its icon, `STATUS_GAP_CHARS` (3) characters apart, in the clock's font and panel (`RangeItem`).
  The range shows only in the cockpit (`GuiFocus` 0, `InMainShip`) while one can be computed; the other items show wherever Status does, the FSS included; an item with nothing to say is left out, and the pane hides when none has.
- **The top bars share one font.**
  The one-line panes along the screen's top edge, Status, Clock and Range, are all drawn in `FONT_PT` plus `theme::BAR_FONT_RISE` (3) points (`Style::of`), so the top of the screen reads as one line of text.
  Their icons are vector drawings sized from that font's line height, so they grow with it; a new one-line pane at the top joins the rule rather than taking a table's font.
  The panes that sit under a bar, Nearest and Plan under Clock and Surface under Status, start a bar's height in this font below the top margin (`Overlay::bar_h`).
- **FSS** (`Pane::Fss`, just above the game's spectrum, shown while the FSS is open): a bar over the range of each type of object (see *The FSS range bars*); the Settings tab's FSS bar width slider places it.
- The FSS pane is drawn fully opaque, whatever the HUD opacity, so its colours match the game's icons.
- Each pane is shown or hidden by the game screen, read from `Status.json`'s `GuiFocus` (`GUI_SHOWS_PLANNING` / `GUI_HIDES_TOP` in `src/app.rs`, the screens' numbers in `src/game_api/status.rs`), and all hide when Elite loses focus.
  The sector, mini map, plan and carrier panes are for choosing where to go, so they appear only on the galaxy map, whether opened from the ship or from carrier management.
  The system pane shows on the system map, for choosing which body to fly to, and the coords pane on the galaxy map, for where the destination is; each only while it has a row:

  The clock pane shows on every screen, so the table leaves it out.

  | screen (`GuiFocus`) | left | top | system | coords | map | plan |
  | --- | --- | --- | --- | --- | --- | --- |
  | galaxy map (6) | shown: where a target is copied from for the map's search | hidden: it covers the map's search and info panels | hidden | shown: the destination's coordinates | shown: the plotted route is drawn on it | shown |
  | system map (7) | hidden | hidden | shown: the body to fly to is chosen there | hidden | hidden | hidden |
  | station services (5), FSS (9), DSS (10), where only the surface and planet panes show | hidden | hidden | hidden | hidden | hidden | hidden |
  | every other screen, flight included | hidden | shown | hidden | hidden | hidden | hidden |

  `GuiFocus` can stay at 11 (Codex) after the Codex is closed, even on the galaxy map; while it does, the planning panes stay hidden, and opening and closing the Codex resets it.
  "Show the HUD when Elite is not in front" overrides only the focus test, not this one.
- **Every pane but the clock hides in the camera suite**, so a screenshot or video shows the game and the time alone; the clock shows in every mode while the game has focus.
  The game reports the camera nowhere (no `Status.json` flag, `GuiFocus` value or journal event), so the keyboard hook tracks it from the game's own bindings: at start `bindings::read()` reads the newest `*.start` preset under `%LOCALAPPDATA%\Frontier Developments\Elite Dangerous\Options\Bindings` and its newest `<preset>.*.binds`, and `hotkeys::load_game_bindings()` takes the keyboard chords of `PhotoCameraToggle`, `PhotoCameraToggle_Buggy` and `PhotoCameraToggle_Humanoid` (each flips the camera state) and `QuitCamera` (clears it).
  A chord counts only while Elite has the foreground, so typing it elsewhere changes nothing.
  Any `GuiFocus` other than 0 also clears it, since no game screen opens inside the camera suite; that is how a missed key heals itself.
  A camera bound only to a joystick or HOTAS button is invisible to the hook, so the HUD then stays up, and the log's `camera:` line says so; the hook runs only while the Settings tab's hotkeys are on.
  The bindings are read once at start, so a rebind in the game takes effect at the next overlay start.

## Next jump

The travel line, the `Top` pane at bottom centre, modelled on SrvSurvey's `PlotJumpInfo`; its logic is `src/jump.rs`, which draws nothing and is unit-tested.

- **The route is shown** while the next jump target (`FSDTarget`) is a hop still ahead on the plotted route (`NavRoute.json`), or while the FSD is charging (`Status.json` flag `1 << 17`).
- **Without a route** only the system the ship is in is drawn, as one column (`jump::stay`).
- **The lookahead systems** are the three systems ahead shown with full data (`jump::lookahead`, `LOOKAHEAD_SYSTEMS`): the next two and the final destination, or every system ahead when three or fewer are left.
- **The line runs left to right** and, with a route, is a fixed share of the screen's width whatever the route's length: the Settings tab's *Travel line width*, 30% to 100% in steps of 10, 50% by default (`Prefs::route_width`).
  - The system the ship is in is at the left end and the destination at the right end.
  - Every system shown with full data, the ship's and the lookahead systems, has a column `ROUTE_COLUMN_CHARS` (26) characters wide centred on its marker, the same width whatever the distance between them.
  - When hops lie between the last two lookahead systems, the ship's system and the next two take the first three columns side by side, and the hops between the second lookahead system and the destination are placed in the space between their columns by the distance flown along the route, so a neutron jump reads as long as it is; the columns themselves are not to scale.
  - When nothing lies beyond the lookahead systems, the columns are spread evenly from end to end.
  - Hops already flown are not drawn, so the line rescales with every jump.
- **Sectors**, a row above the line: each run of consecutive systems in one procedural sector (`names::sector_of`) is a thin dark grey bracket (`ROUTE_SECTOR_RULE`), `ROUTE_SECTOR_LINE` (2) px with `ROUTE_SECTOR_CAP` (6) px ends turned down towards the line, broken in the middle by the sector's name in mid grey (`ROUTE_SECTOR`), so the name and the bracket share one row; both are dimmer than the systems' text so the brackets read as background, and the name is clipped to the bracket (`Overlay::draw_sectors`).
  - A bracket reaches halfway to the neighbouring marker on each side, less a small gap, so the brackets tile the line and a one-system sector still has room for its name; the first starts at the ship's marker and the last ends at the destination's, so no bracket reaches past the travel line's ends.
  - A hand-named system (Sol, HIP 12345) belongs to no sector and leaves its stretch of the row empty.
- **Every marker**, top to bottom:
  - **On the line**: an icon of its star (see *Star icons*), `ROUTE_STAR_PCT` (140%) of the row font's line height, as the marker itself; the line stops `ROUTE_STAR_PAD` (4) px short of each icon's outline (`vector::star_reach`), so every star stands clear of the legs.
    A hop between the lookahead systems draws its icon only where it clears the previous one, and is otherwise a tick in its star's colour, 2 px wide (`ROUTE_TICK_H`), reaching 9 px (`ROUTE_TICK`) each side of the line for a scoopable star (`KGBFOAM`) and 6 px (`ROUTE_TICK_SHORT`) for any other.
  - **Under the line**: the distance from the ship, the straight line from the ship's position (`route::dist`, `Leg::from_ship`), the figure Nearest shows for the same system, not the sum of the legs between; `0` for the ship's own system.
    A hop's distance is drawn only where it clears every label already drawn, and the ship's and the lookahead systems' are drawn first.
- **Each column** under the distance, one line each, centred on the marker and clipped to the column with `…`:
  - the name without its sector (`names::local_name`: `BK-A e151` for `Screakai BK-A e151`), since the bracket above says the sector, or the whole name for a hand-named system;
  - one line of icons, centred under the name: the system icon and body count, DNA and the bodies whose biology is not yet named, each genus named in the ship's own system, the volcano and geological signals, the Earth-like, water and ammonia worlds, the green gas giants, the points of interest, the stations and the carriers, then the biology figure when the model has one, clipped to the column (`Overlay::info_lines`);
  - the discoverer and the year of discovery, `<cmdr> 'YY` (`jump::discovered_text`, from EDSM's real-world date, never the in-game year), in the carrier colour.
  The pane is as tall as the column with the most lines.
- **Colours**:
  - A name's colour says only where the system is on the route: cyan for the system the ship is in, light grey (`ROUTE_NEXT`) for the next system and the one after it, orange (`JUMP_ORANGE`) for the final destination; these are the galaxy map's own colours for the current system, the route and the destination, and green stays reserved for finds.
  - The direction of travel is a filled arrowhead on the line, `ROUTE_ARROW_H` (8) px long and `2 × ROUTE_ARROW_HALF` (10) px tall, in light grey (`ROUTE_NEXT`), its point at the padding before the next system's star; it is left out when the two stars are too close for it.
    The leg under it is orange or teal by its length, as every other leg is.
  - A leg looks like the glowing lines of the game's own cockpit panels (`vector::Beam`), measured on them at 5120×1440: a bright core `ROUTE_BEAM_CORE` (2) px wide, softened by half a pixel each side, in a glow of the leg's colour that starts at `ROUTE_BEAM_GLOW` (60%) and fades evenly to nothing `ROUTE_BEAM_REACH` (4) px from the middle, tighter than the game's 8.
    The core is the leg's colour turned up: `JUMP_ORANGE_CORE` (`#ffdc00`, as in the game) for an orange leg, `JUMP_TEAL_CORE` for a teal one.
    Both ends fade over the same reach, or a third of a leg too short for that.
    The legs are painted first, and the arrowhead, ticks and stars over them, all anti-aliased.
  - Every leg ends short of the stars at both of its ends, so nothing is drawn behind an icon and the panel shows through around it.
  - Every hop, the one to the next system included, is orange, or teal where it is longer than the ship's unboosted ceiling (`ship::unboosted_ceiling`, `Loadout.MaxJumpRange`): a neutron or injection boost.
    The ceiling is the on-fumes range, not the full-tank one: the game plots with the fuel aboard, so a part-empty tank plots plain jumps longer than the full-tank range, and those must not read as boosted.
- **In hyperspace** the line holds as it was when the jump began, from `StartJump` (`JumpType` `Hyperspace`) to the arrival's `FSDJump`, `CarrierJump` or `Location`.
  - The game writes the following hop's `FSDTarget`, or `NavRouteClear`, about 6 s into the tunnel, before the ship has arrived; redrawn from that, the line would move on while the ship is still between the two systems.
  - The leg to the system being jumped to and its arrowhead glow up and down like a standby light, each in its own colour (the leg orange or teal, the arrowhead light grey): a cosine once per `HYPER_PULSE_MS` (2.4 s), between full colour and `HYPER_REST` (0.6) of the way to the panel (`overlay::standby_glow`, `App::step_hyper`, every `HYPER_STEP_MS`, 40 ms).
  - Look-ups for the new target keep running underneath, so the line redrawn on arrival already has what they found.
  - A jump with no arrival after `HYPER_MAX_S` (90 s), a crash or a lost journal line, lets the line go.
- **Star icons** (`jump::star_shape`, drawn by `vector::star`): one shape per kind of star, from the route's class code, after `kinds::arrival_class()` reads a supergiant from the mass code, in the star's colour: a predicted kind takes its kind's colour, the one its sector-table heading and map dots wear (`theme::kind_colour`); any other class takes the galaxy map's star-class legend (`theme::star_colour`), orange where the legend has no entry.
  - The body of a star is a spiked star, `STAR_SPIKES` (8) points whose notches reach in to `STAR_SPIKE_INNER` (60%) of the tips' radius (`vector::spiky`), not a disc, so a star never reads as a planet, whose icon is a disc; the tips sit where the disc's edge was, so `vector::star_reach` is unchanged.
  - O to M main sequence: a spiked star in a faint glow, larger for a hotter class.
  - Giants and supergiants: a larger star in a wide, faint halo, its edge nearly smooth: `GIANT_SPIKES` (16) points whose notches reach in only to `GIANT_SPIKE_INNER` (88%) of the tips' radius.
  - Brown dwarfs (L, T, Y): a small spiked star crossed by two darker bands.
  - T Tauri and Herbig Ae/Be: a spiked star with a dark dust disc across it, the Herbig Ae/Be larger.
  - Wolf-Rayet: a small spiked star inside a ragged shell of rays.
  - Carbon, S and MS stars: a spiked star in a dark sooty ring.
  - White dwarfs: the neutron icon in near-white with shorter jets (`WHITE_DWARF_JET` against `NEUTRON_JET`), as the two look in the game.
  - Neutron stars: the neutron icon, with its jets.
  - Black holes: a black centre in a bright ring, with an accretion disc drawn as a planet's rings are (`vector::ring_around`), behind the hole and in front of it, in the orange of the app's own icon (`ACCRETION_DISC`).
  - No class or an exotic one: an empty ring.
- **What a column shows comes from two places**, each fetched once per system and kept for the session, on background threads so a slow request never stalls the HUD (`jump::dress`):
  - **The local model**, the app-state file's mirror, in one database request for every system shown not yet read (`Ask::SystemLocal`, `sql/system_local.sql`, matched on the id64 from the route or `FSDTarget`, else the name): the system's `system_exobio` row, its green gas giants (`system_green_giant`) and its kinds of point of interest (`system_poi`).
  - **The web** (`src/lookup.rs`), since the mirror holds no body catalogue (`system_body` is never mirrored): EDSM `api-system-v1/bodies?systemName=` gives the discoverer, the date and the body count; the Spansh dump `api/dump/<id64>/` gives the bodies, their biological and geological signals, and the stations and carriers.
  - Three lookahead systems make up to three look-ups at each new plot, queued on one thread; a system that stays on screen is not fetched again as the route advances.
- **Counts** use the current system's line's icons: the system icon and body count, DNA and the bodies with biology, the volcano and geological signals, the Earth-like, water and ammonia worlds, the green gas giants the model predicts (`~<n>`), the points of interest, stations and carriers, non-zero ones only, in plain white since none is this commander's find yet (`jump::lookahead_counts`).
  - The system icon is green (`Role::Fg`) when neither feed has a body for it, a first discovery and the case this project exists for, and white once somebody has scanned it (`HereLine::star_discovered`); it never turns grey, since without a honk nothing says every body is known.
  - The carrier icon, with the number of carriers, shows when Spansh lists a carrier there: amber if any there lets everyone dock (`carrierDockingAccess` `All`), grey if all are restricted (`jump::carriers_shut`); the current system's line colours its carrier icon the same way, and amber too when the journal names more carriers than Spansh lists, since the access of the rest is unknown.
- **Biology**: when a system shown has a `system_exobio` row, `exobio::target_value`: its expected value in credits, `45.0M`, at the end of the icon line, after the DNA icon's count of bodies with biology; green when nobody has mapped or codexed a body there yet, dim grey when somebody has.

## Route popup

A plot that rewrites `NavRoute.json` puts a box in the lower half of the screen listing every target on the new route, so the plot's finds are seen on the galaxy map where the route was plotted.

- **Rows**: each hop after the origin whose arrival class is a Confirmed kind (`kinds::is_rare_class` after `kinds::arrival_class`, so a supergiant read from the letter and mass code counts), in route order, the system name in white and the star spelled out (`jump::star_name`) in its kind's colour (`jump::target_rgb`).
- **Title**: `N targets on this route`, in the header band's orange over the header band's background, which fills the whole box so it reads over the map.
- It shows for `ROUTE_POPUP` (2 s, `src/app.rs`) from the plot, on every screen including the galaxy map, and hides at once when Elite loses focus.
- A route with no target shows nothing, and neither does the route already in `NavRoute.json` when the overlay starts.
- It lists what the plot revealed, so a system somebody has already scanned is listed too; Nearest's find rows leave those out.
- The logic is `jump::route_popup`, unit-tested; the pane only draws it.
- **Neutron planning**: while the `SHIFT+N` planner runs, the same box says `Plotting a neutron route to <destination>` with the neutron icon before it, blinking every `NEUTRON_PLAN_BLINK_MS` (400 ms) on the popup's `PLAN_TIMER`, so a planner that takes seconds does not look like a key that did nothing.
  - When it finishes, the box shows the result for `ROUTE_POPUP` with the icon lit: `N jumps to <destination>`, `No neutron route to <destination>`, or `Neutron route failed` on a database error.
  - A planner that never answers stops blinking after `ROUTE_PLAN_MAX` (60 s), when the box expires.

## Exobiology

Where biology nobody has logged is likely to be, from the model's `exobio_odds` and `system_exobio` (`ETL.md` has how they are built) and from the journal.
The current system's biology is on the system map, in the system pane (see *The system map pane*), and the systems nearby are in the plan pane on the galaxy map, where a system to fly to is chosen.
The logic is `src/exobio.rs`, unit-tested, and the selection is `sql/exobio_*.sql`.
Each route stop's biology is a line in its block on the travel line (see *Next jump*).

- **Nearby** (`sql/exobio_nearby.sql`): the 8 most valuable `system_exobio` systems within `EXOBIO_RANGE_LY` (250 Ly), excluding systems visited; re-read on every arrival.
  Its columns are `SEEN` (the year somebody last reported biology there), `BODIES`, `VALUE`, `SYSTEM`, `Ly`.
  A system where somebody has already mapped or codexed a body is dim.
- Values are base Vista Genomics prices in `M`/`G`, before the first-log bonus, and the model's are low (`schema/exobio_odds.sql` says by how much); rank by them rather than bank them.

## Coordinates on the galaxy map

The galaxy map shows no system's coordinates, so the coords pane shows them there as one `Coordinates` sheet (`jump::coords_sheet()`, `App::update_coords()`).

- `CURRENT`: the system the commander is in, at the position the journal's last jump or location event gave.
- `DESTINATION`: the last system of the plotted route, at its `StarPos` in `NavRoute.json`.
- `DIFFERENCE`: the destination less the current system, on each axis, while both are known.
- The columns are the galaxy's axes as compass directions: `EAST/WEST` is x, `NORTH/SOUTH` is z, toward the galactic core being north, and `UP/DOWN` is y, the height above the galactic plane.
  Each value is a distance followed by an arrow for its direction, so no sign has to be read: `→` east and `←` west, `↑` north and `↓` south as the map is drawn, `▲` up and `▼` down (`6,750.75 ←`).
- Distances are shown to 0.01 Ly; the journal gives positions in 1/32 Ly steps.

## The system map pane

Every body in the current system worth flying to, ranked for landing, in the system pane on the system map; its logic is `exobio::Here` and `exobio::body_list()`, unit-tested, and the selection is `sql/system_bodies.sql` and `sql/system_pois.sql`.

- `exobio::Here` folds the journal: a jump or `Location` to a new `SystemAddress` starts it afresh.
  - `Scan` gives the planet class, atmosphere, temperature, `Volcanism`, distance from arrival, `Landable` and `WasFootfalled`.
  - `FSSBodySignals` and `SAASignalsFound` give the biological and geological signal counts, and a surface scan's `Genuses` the genera present.
  - `ScanOrganic` names each species sampled, its `Log`, `Sample` and `Analyse` count the samples (`Here::sampling`), and `Analyse` marks the species logged; the arrival star comes from `StartJump`'s `StarClass` or the scan of the star at 0 ls.
  - A `CodexEntry` in this system re-reads the pane, so a geology just logged turns white.
  - A body the journal has scanned, or given signals for, has known signals: no biology signal means none.
- On start the latest journal is folded whole, so a restart keeps what was scanned.
- The bodies the Spansh dump reports (`lookup::SystemInfo.targets`, the same fetch as the next-jump counts, made on arrival when the system was not a jump target) are listed before they are scanned: those with a biological or geological signal, Earth-like, water and ammonia worlds, and landable bodies with a thin atmosphere.
  Their atmosphere is put into the journal's spelling, and the journal's own scan and signal counts replace theirs.
  Spansh's signals count as known only where the dump carries a `signals` object.
- **The chances come from the model's `exobio_odds`**, mirrored into the app-state file, by the body's cell: atmosphere, body type, 20 K temperature band and arrival star.
  - The cell is the arrival star's own where it has `EXOBIO_MIN_BODIES` (200) fitted bodies for `p_bio` and `signals_bio`, and `EXOBIO_MIN_CODEXED` (20) codexed bodies for `cr_species` and `likely_species`; the every-star cell otherwise.
  - The journal and Spansh spell classes differently (`High metal content body` / `world`, `Earthlike body` / `Earth-like world`, `sulfur` / `Sulphur`, `neon rich` / `Neon-rich`); the query maps them.
- **One line per body worth landing on or mapping, not a table**, drawn like the system line in the travel pane (`Overlay::draw_system_list()`), `SYSTEM_ROW_PCT` (150%) of a text line apart, below the system's name and above a closing `Targets` line with the system's total value at the right:
  - the body's icon with its atmosphere and rings (`vector::planet()`, see *The game's body icons*; `Here::look_of`), its family read from the type (`exobio::family_of()`: rocky, high metal content, metal-rich, icy, rocky ice, then Earth-like, water, ammonia and gas giants);
  - the body's name without the system's, in capitals as the game writes it (`2 A`);
  - a flag (`vector::flag()`, `FIRST_FOOTFALL` on a white pole) in its own column when nobody has set foot on the landable body;
  - each genus the body may hold or holds, as its own icon (`vector::genus()`, each genus always in its own colour from `GENUS_RGB`, whatever the odds) followed by its chance (`53%`) or, once a surface scan has named it, its value (`12.4M`);
  - when the body has biology signals but no genus can be named or predicted, the DNA icon and the signal count instead;
  - the volcano icon and the geological signal count;
  - the POI pin and the number of points of interest placed on the body;
  - a probe icon (`vector::probe()`, an orange dart into a blue-grey ring) and the body's DSS value, what mapping it pays;
  - the body's biology value, right-aligned in the last column.
  - Names, flags, DSS values and biology values each line up in a column, and every genus has its own column, in `GENUS_RGB` order with the bare DNA count last, so a genus sits at the same place on every line; text is the clock's outlined white, so it reads over the bright system map.
  - A genus's chance or value is green (`exobio::geo_rgb()`) when the variant the body holds is probably missing from the commander's codex for this region (`GenusOdds::new`), and white otherwise; the system line's biology and genus counts use the same rule.
- **A variant new to the codex**: the codex records each species in each colour, a variant, keyed `codex_ent_<genus>_<nn>_<suffix>` (`codex_ent_stratum_07_m`).
  - "In the codex" means a `CodexEntry` whose `Name` is that variant and whose `Region` is the system's region, found as for geology below.
  - **A star decides the colour of most species**: their suffix is a star letter.
    It follows the planet's nearest parent star that is not a brown dwarf (T or Y), from the planet's `Scan` `Parents` and each star's `Scan` `StarType` (`exobio::Here::colour_star()`); in the commander's journals that star gives the right letter on 152 of 162 logged variants, the arrival star on 175 of 205.
    Barycentres in the chain are passed over; a planet whose chain reaches an unscanned star first, or holds no star, takes the arrival star.
  - The rest (most Bacterium, Fungoida, Electricae, Fumerola, Concha Renibus, Osseus Discus and Pumice and others) take their colour from the planet's materials, suffixed with an element.
    The planet's `Scan` lists its `Materials`, and those that give the species a colour are the candidates; where two do, each counts for half.
  - **The odds come from `exobio_variant_odds`** (mirrored): each variant's share of the codexed bodies in the body's cell, read for the colour star's cell where its `exobio_odds` cell has `EXOBIO_MIN_CODEXED` codexed bodies, the arrival star's where that has them, and the every-star cell otherwise.
    They give each species's share (`species_share` in `sql/system_bodies.sql`); its colour comes from the colour star or the planet's materials, and where neither settles it, from how often the cell saw each colour.
    A genus is new when the variants the commander lacks hold at least `VARIANT_NEW_SHARE` (half) of its share, and surely new (`GenusOdds::sure`) at `VARIANT_SURE_SHARE` (0.9).
    Replayed over the commander's journals, 14 of the 251 sampled genera marked new were already in the codex; counting colours by the cell alone it was 26 of 263, with the same finds missed.
  - It applies to every genus the line shows: before a surface scan to the predicted genera, after one only to the genera it named.
  - **A `ScanOrganic` settles it**: its `Variant` (`Body::variants`) makes the genus new exactly when that variant is missing from the codex; logging one writes its `CodexEntry` when it is new, and the re-read turns it white.
  - **A sample on one planet decides for its neighbours** (`alike_new` in `sql/system_bodies.sql`): a genus a surface scan named on another planet of the system is taken to be the species already sampled, when the two planets share body type, atmosphere and 20 K temperature band.
    The colour is the sampled one where both planets orbit the same class of star, and otherwise the variant of that species whose `exobio_variant.stars` lists the class the planet orbits; that variant missing from the codex makes the genus new.
    With several sampled planets to go by, the closest in temperature counts.
    In the commander's journals a similar planet held a species already sampled 33 times of 39, against 42 of 60 for any planet of the system, so planets that differ keep the odds.
    A species whose colour the planet's materials decide also keeps the odds, because planets round one star differ in materials.
    The planet's own sample overrides it.
  - With no variant odds for the genus in the cell, the genus is new when no species of it is in the codex for this region.
- **A variant nobody has reported in the region**: a genus a surface scan named has a small gold star on its icon (`vector::rare()`), here and on the surface pane, when the variant the body holds probably has no report there (`GenusOdds::rare`).
  - "Reported" means a Canonn sighting in the region (`exobio_region_variant.bodies` above 0) or an entry in the commander's own codex there.
    Canonn holds what players' tools send it, so the game's codex can already have the variant; nothing the game writes says who reported what.
  - **The rule** (`variant_rare` in `sql/system_bodies.sql`): the cell's species of that genus, from `exobio_variant_odds` in the colour star's cell as above, less those with no report in the region, which mostly do not grow there.
    Each species's colour is worked out rather than looked up in the cell, because a rare colour belongs to a rare star, which the cell has hardly seen: from `exobio_variant.stars` and the colour star, or from the `Materials` of the planet's `Scan`.
    Two of a planet's materials can each give the colour of some species, and each counts for half.
    A colour that cannot be worked out counts as reported.
  - The genus is rare when its unreported variants hold at least `VARIANT_RARE_SHARE` (0.9) of those species' share.
    Tested on Canonn's sightings from 2024-07-01 in systems with one star, each against only the reports before it: at 0.9 the rule marks 385 of 586,592 plants and 355 of them (92%) were the region's first report, 71% of the 503 firsts whose colour a star decides.
    At 0.8 it is right 44% of the time and at 0.5 5%, because a region's rarer species weigh too much in a cell drawn from the whole galaxy.
    The test leaves out the species coloured by materials, since the sightings do not hold a planet's materials, and the odds include the tested sightings.
  - A sample settles it, and one on a similar planet of the system decides for its neighbours, as for a variant new to the codex.
- **The genera come from `exobio_genus_odds`** (mirrored), by the body's cell, the arrival star's own rows where its `exobio_odds` cell has `EXOBIO_MIN_CODEXED` (20) codexed bodies and the every-star rows otherwise:
  - before a surface scan, the genera whose chance is at least `GENUS_MIN_CHANCE` (5%), at most `GENUS_ROWS` (4), likeliest first; the chance is the genus's share of codexed bodies when the body has biology signals, and `p_bio` times that share when its signals are unknown;
  - after one, exactly the genera it named (`SAASignalsFound`'s `Genuses`, or Spansh's), each valued at the cell's `cr_genus`, or the mean of the genus's species in `exobio_species` where the cell never saw it;
  - a genus logged with the scanner (`ScanOrganic` `Analyse`, kept as `Body::logged_genera`) leaves the line.
- **Every biology value on a body nobody has set foot on is multiplied by `FIRST_FOOTFALL_BONUS` (5)**, the game's first-logged payout: the journal's `WasFootfalled` false on a body that may be landable, the same test that draws the flag.
- **A body is listed only while something on it is left to do**: a genus not yet logged, biology signals not all logged, a chance of biology with a value, geology new to the codex, a point of interest placed on it, or a DSS value of at least the Settings tab's threshold (1M by default) on a body the commander has not mapped (`SAAScanComplete`).
  A body whose genera are all logged leaves the list, so the pane only ever shows places worth flying to.
- **Value**: the named, unlogged genera's values added up after a surface scan; before it, the unlogged signals times the cell's `cr_species`, or `p_bio × signals_bio × cr_species` when the signals are unknown; each times the first-footfall bonus where it applies.
  Base prices, before the first-log bonus.
- **DSS value** (`dss::mapped_value()`): the game's payout for mapping the body with the surface scanner, from the community's formula (EDDiscovery's), read from the journal `Scan`'s `PlanetClass`, `TerraformState`, `MassEM`, `WasDiscovered` and `WasMapped`.
  - A base `k` per class (Earth-like 181,126, water 64,831, ammonia 96,932, metal-rich 21,790, high metal content and class II giants 9,654, class I giants 1,656, the rest 300), plus a terraforming bonus, times `1 + 0.56591828 × mass^0.2`.
  - Times the mapping multiplier: 3.6996 when the commander would be first to discover and first to map, 8.0956 first to map only, 3.3333 otherwise; plus Odyssey's 30% (at least 555); times 1.25 for mapping within the efficiency target; at least 500; times 2.6 when first to discover.
  - It assumes the efficiency bonus and Odyssey, so it is the best case the commander can earn, and it is the mapping payout alone, without the FSS scan's own value.
  - Only a body the journal has scanned has one: Spansh's bodies carry no mass here, so a body known only from the dumps shows no DSS value.
- **Which bodies**, in the query: bodies with biology left first, then bodies whose biology is possible, then geology, points of interest and mapping; within each, the higher biology value, then the higher DSS value, then the more geology, then the nearer; the first `SYSTEM_BODY_ROWS` (12) are listed.
- **Order** on the pane: by designation, lowest planet number first (`exobio::body_list()`); each space-separated part compares as a number where it is one, and numbers come before letters, so `1`, `1 a`, `2`, `10 a`, then `A 1`.
- **Geology new to the codex**: the geology count is green when the body's geology is probably missing from the commander's codex, and white (`CLOCK_TEXT`) otherwise (`exobio::geo_rgb()`).
  - "In the codex" means a `CodexEntry` in any journal whose `Name` is that geology entry and whose `Region` is the region the system is in, because the codex records geology once per galactic region.
    The region is the region map's at the ship's position, or the current sector's without one (`sql/region_of.sql`), the same rule as the Geology tab.
  - The geology entries are the 23 `codex_sighting` rows of category `Geology`, keyed `codex_ent_<form>_<material>`: forms `fumarole`, `gas_vents`, `geysers`, `lava_spouts`, `icefumarole`, `icegeysers`; materials such as `watergeysers`, `silicatevapourgeysers`, `ironmagma`.
  - **The FSS settles the material; only the form stays open.** The FSS's `Scan` of a body gives its `Volcanism` (Spansh's `volcanismType` gives it before arrival), which names the material: `metallic magma` reads as `ironmagma`, `rocky magma` as `silicatemagma`, the rest by name.
    No DSS is needed, and a DSS adds nothing: `SAASignalsFound` lists genera for biology but only a count for geology.
    What no scan names is the form (fumarole, gas vent, geyser, lava spout); the candidates are that material's entries in the icy forms on an icy or rocky ice body and the others elsewhere, and only landing tells which form is there.
    The body is green when any candidate is not logged; where a material has one form the answer is exact, otherwise the form present may be one the commander already has.
  - A volcanism with no geology entry of its material (water, ammonia, nitrogen or methane magma), no `Volcanism` yet, or no known region leaves the count white: nothing says it is new.
- **Points of interest**: a small table under the list with the system's POIs from `system_poi` and `poi`, matched on the `SystemAddress` or the name, surface ones first, with the bodies `body_poi` places each on (`sql/system_pois.sql`), blank where no source names one.
  - `body_poi` holds a body only where a source names it: a Canonn report's body, or a GEC write-up that spells out the system's name and a designation `system_body` holds; most GEC POIs are described in prose alone and stay unplaced.
- Biology has no pane in supercruise: the system line's biology count and the jump target's biology line are on the travel pane, and the nearby systems on the galaxy map's plan pane.

## The surface pane

What is left to sample and to scan on the body the commander is at, at the top centre in place of the status pane, in the top bars' font; its logic is `exobio::surface_line()`, `biology_items()` and `geology_item()`, unit-tested.

- **It shows near a surface and in the DSS.**
  Near a surface, `Status.json` has `HasLatLong` and not `Supercruise`, so it appears once the glide ends and stays in the ship, the SRV and on foot; `BodyName` picks the body.
  There the status pane, the travel line and Nearest hide, so the top centre holds the body alone.
  It hides where the travel line hides (station, maps, FSS) and when nothing on the body is left to sample or scan.
  In the DSS it shows for every planet, with its name alone when nothing is left, so the planet pane under it always has a name above it.
- **Which planet the DSS is on** (`App::mapped_body()`): the game does not say outright, so it is `Status.json`'s `BodyName` when that is set, and otherwise the targeted body, `Destination`'s `System` and `Body`, which is the journal's `BodyID`.
  A target in another system, a star, a ring or a station is no planet the journal or Spansh has described, so nothing shows.
- **Centred lines, drawn like the status pane's**: the system's name in `JUMP_CYAN` and the body's name within it (`1 a`) in `CLOCK_TEXT`, or the body's full name alone where it does not start with the system's; under them one item per thing left, each an icon followed by its numbers, no names.
- **One item per genus the body holds and the commander has not logged**, led by the genus's icon (`vector::genus()` in its `GENUS_RGB` colour, as on the system map pane): the genera `SAASignalsFound` named, plus any genus a `ScanOrganic` met there.
  - The scans, `x/3`, on the species being sampled only: `Log` is the first sample, each `Sample` one more, and logging another species clears it, since the game drops the progress on the first.
  - The distance, on the species being sampled only: how far the commander stands from the nearest of its samples against the species's minimum (`87/150 m`), orange (`Role::Warn`) while too close and green (`Role::Confirmed`) once far enough; left out after the third sample.
    - The game logs no position with a sample, so `Here::sampled_at()` stores `Status.json`'s `Latitude` and `Longitude` when a `Log` or `Sample` is folded; samples folded from the journal on start have no position, and the distance stays out until the next one.
    - The distance is the great circle over `PlanetRadius` (`exobio::Surface::metres_to()`), ignoring altitude; the nearest sample, not the last, because the game wants each new sample clear of every earlier one.
    - The minimum is `exobio_species.colony_m` by the journal's `Species` key, read once at start (`sql/colony_distances.sql`); a species without one shows the metres alone.
  - The way, an orange arrow beside the genus's icon while the commander is too close: the shortest path to a point clear of every sample (`exobio::Surface::way_clear()`), so between two samples it leads out sideways and never from one sample into the range of the other.
    - Up is straight ahead: the bearing less `Status.json`'s `Heading`, so it turns with the ship, the SRV or the commander on foot.
    - It is worked out on a flat plane round the commander, since a species's minimum is a few hundred metres, and it knows no terrain.
    - It hides once the commander is clear, after the third sample, and where the species's minimum or a sample's position is unknown.
  - The value: the genus's value on that body from the system map's `exobio_genus_odds` row, in whole millions of credits rounded up (`4M`), left out where it has none.
  - An item being sampled is gold (`Role::Ok`).
    The rest follow the system map pane's rule: green (`exobio::geo_rgb()`) when the genus is probably missing from the commander's codex for this region (`GenusOdds::new` on the body's system map row), and white (`CLOCK_TEXT`) otherwise, including a genus the system map row does not list.
  - `Analyse` logs the species, and its genus leaves the line.
- **Signals no scan has named** are one dim item: the DNA icon and the body's biology count less every genus named on it, logged ones included; a DSS names them.
- **Geology** is the volcano icon and `x/N`: N the body's geological signal count from `FSSBodySignals` or `SAASignalsFound`, x the geology types scanned on it, white at 0 and gold after; it leaves the line when x reaches N.
  - One signal is one type, so a second fumarole of a type already scanned adds nothing, and a geyser beside it does.
    x is the number of distinct `CodexEntry` names on this body that are geology entries (`codex_sighting` with category `Geology`, read once at start by `sql/geology_entries.sql`); a feature scanned on another body does not count.
- The counts come from every journal on disk that names the system, so a restart of the game or the overlay keeps them; the sample in progress is the one thing read from the latest journal alone.
- It is centred on its saved centre at the top margin.

## The planet pane

What kind of planet the DSS is on, one line under the surface pane; its logic is `exobio::planet_line()`, unit-tested.

- The planet's icon, with its halo and rings as everywhere else, and its class in words.
- The atmosphere's icon (`vector::air()`), a bubble in the halo's colour (`theme::air_rgb()`), and the atmosphere in words, with the game's thin, thick, hot and rich; without one, a dim crossed ring and "No atmosphere".
- The game leaves the words out of `Atmosphere` for some atmospheres (`thick  atmosphere`, or nothing for sulphur dioxide and Earth-like ones), so `exobio::air_words()` takes them from `AtmosphereType` there.
- A gas giant has no atmosphere entry: it is one, and the game names none.

## The terrain pane

Where to look for each plant left on the body the commander is at, at the left edge, halfway down the screen; its logic is `exobio::terrain_hints()`, unit-tested.

- It shows where the surface pane shows, while any plant found there is left to log.
- One line per genus, flush left: the genus's icon and the ground to look on (`plains and low ground`).
- It lists every genus found on the body and not yet logged, also while one of them is being sampled; a genus with a sample is listed by its species, whose ground is the more exact.
- The words are `exobio_species.terrain`, read once at start (`sql/terrain_hints.sql`): a genus takes the phrase of the species that make up most of its reported bodies, and one no guide describes (`Recepta`) says `unknown`.
- They are players' notes, not data from the game, which writes no terrain or biome anywhere; so they are dim and say where to look, never where a plant is.

## The unsold pane

What selling every scan would pay, by type; `unsold::read` works it out (see *Unsold data*) and `hud/unsold.rs` draws it.

- The first line is the total.
  Under it each type has a line: its icon, how many are unsold and what they pay together, as `exobio::credits()` writes it.
- The types are each genus sampled three times, geology, each family of planet, and stars, one line for all the classes that share an icon.
  They stand in that order, the most valuable first within each.
- A planet's icon is its family's alone, without atmosphere or rings, so a family is one line.
- With nothing unsold the pane is hidden.
- It is read at start and again after every scan, sample, codex entry, sale and death.

## The FSS range bars

While the FSS is open, a strip above the game's spectrum shows where each type of object lies on it, so a wave can be read by the bar above it.

- The bars are a fixed guide placed from the game window's place and size alone; they do not know what the spectrum shows (see *The overlay never reads the game's screen*).
- `bands::RANGES` holds the types from LOW (0) to HIGH (1) as shares of the bar: Deep Space Network's published ranges (`SOURCES.md`), with asteroid clusters starting at 0.314, where their waves were measured to start.
- Each type is a bar `FSS_RANGE_H` tall in the colour of its icon in the game (`family_rgb`), a pixel short at both ends so neighbours stay apart, with its label centred above it:
  - `Signal` and `Concentrated signal` sources, asteroid `Belt`;
  - `MR` metal rich, `HMC` high metal content, `Rock`, `Icy`, `R-I` rocky ice;
  - `ELW` Earth-like, `AW` ammonia, `WW` water world, `WG` water giant;
  - `WL` and `AL` gas giants with water and ammonia based life, `I` to `V` the Sudarsky classes, `He` helium and helium-rich.
- The strip's two ends are lines in the spectrum's own blue (`FSS_SPECTRUM`, `#1b89c2`), `FSS_RANGE_END` (0.0143) lengths outside LOW and HIGH, where the game draws its end brackets: when the lines continue the brackets, the width fits.
- **Place** (`bands::bar()`): the game scales its whole FSS panel about the centre of its window, so the spectrum's length alone fixes where it lies: centred, its line 0.3973 lengths below the middle.
  Measured at 5120×1440, the line is within 1 px of that at the median.
- **Width**: the Settings tab's slider sets the spectrum's length as a share of the game's height (`hud.fss_width_permille`).
  The default, 68.6%, is the game's usual length there; no other resolution has been measured.
  The game changes the length as it zooms, from about 50% to 74%, and the bars do not follow.
  The slider moves the bars as it is dragged and saves when it is let go (`App::set_fss_width`); the bars alone show while it moves and for `SLIDER_LINGER` (1 s) after, on any game screen and without the game, so they can be fitted with the FSS open while the rest of the HUD stays hidden.
- The strip's bottom is `FSS_RANGE_ABOVE` (0.028) lengths above the line, clear of the waves, which reach 0.026.
  Its font is `FSS_RANGE_LABEL` (0.0125) lengths high whatever the HUD size, so the labels fit their bars at any width.

### The game's body icons

A planet's icon says what the planet is, what air it has and whether it has rings (`vector::planet()`, `bands::Family`, `bands::Look`):

- **The disc** has the size of the game's FSS icon's, radius `FSS_ICON_DISC` within the icon's footprint `FSS_ICON_RING_R`, in the planet's colour (`theme::disc_rgb`): the game's for giants `0xffe600`, water worlds `0x1604ff`, Earth-like `0x00ff00` and ammonia `0x849e9e`, ice `0x00ffff`, and this HUD's own for rock and metal, which the game draws in one grey.
  The FSS bars keep the game's colours (`theme::family_rgb`), because a bar must match the spectrum.
  The surface tells the rest apart (`vector::surface`, `vector::giant`):
  - Gas giants have two wavy belts, orange (`GAS_BELT`) on yellow and dark green on a green giant, parallel to the rings when it has them.
  - Rocky and high metal content bodies are both stone grey (`ROCK_WORLD`), the rocky with dark pebbles and the high metal content with a gleam.
  - Metal-rich bodies are copper (`METAL_WORLD`) with the same gleam.
  - Icy bodies are plain cyan, and rocky ice bodies cyan with the pebbles.
- **The halo** is the atmosphere: a ring of radius `AIR_HALO_R`, `AIR_HALO_W` wide and at least 1.2 px, close round the disc, in the colour of the atmosphere's type (`theme::air_rgb`, 13 colours).
  - A planet without an atmosphere has no halo, unlike in the game, whose FSS draws one round every body.
  - The type is the journal's `AtmosphereType` or Spansh's `atmosphereType`; a "rich" atmosphere takes the colour of the gas it is rich in, and an ammonia world's `AmmoniaOxygen` that of ammonia.
  - Gas giants never have a halo: neither source gives them an atmosphere.
  - An Earth-like world always has one, because Spansh leaves its type out.
  - A body no scan has described has no halo, because its atmosphere is unknown.
- **Rings** are a thin ellipse in the disc's colour, tilted as in the game's FSS icon (`vector::ring_around`, `RINGS_TILT`, `RINGS_FLAT`).
  The far half passes behind the halo and the disc, and the near half in front of both with a dark edge, so the surface and the atmosphere stay readable.
  A body is ringed when a name in the `Scan`'s `Rings` ends in `Ring`, or Spansh lists `rings`; an asteroid belt (`Belt`) is not a ring.
- **A ringed star** wears its star icon with the same ring round it (`vector::ringed_star`).
  Only the tally of scanned bodies knows a star's rings: a route gives a star's class alone.
- The green gas giants' count is drawn without rings, since it may hold ringed and ringless giants.
- A signal source is three bars in a ring of its own cyan, since a cyan disc means ice.
- An asteroid cluster is a clump of five irregular rocks, as the system map draws it.

## The system line

What the system the ship is in holds, in the tables' font, shown twice: under the system's name at the start of the route (see *Next jump*), and as the status pane's here item (`Overlay::here_status`).

- On the status pane it is two centred rows: the full system name in `JUMP_CYAN` and the arrival star's type as the game names it (`jump::star_name`) in the star's colour, left out when the class is unknown; then the icons and numbers below and the biology value; the discoverer is on the travel line alone.
  - In hyperspace, from `StartJump` to the arrival (see *In hyperspace* under the travel line), the pane shows only the system being jumped to: its name and its star type from `StartJump`'s `StarSystem` and `StarClass`, in the same colours, glowing up and down with the travel line's arrowhead (`App::hyper_to`, `Scene::hyper_to`).
    On arrival it shows the new system's name, star and icons as usual.
  - Only there, the line also tallies what this commander has scanned (`Here::survey`), each icon followed by its count in `CLOCK_TEXT`, after the body count: stars, one icon per star type, ringed and ringless apart, in the order the scans came (any `Scan` with a `StarType`, drawn as that type's own star icon in its colour, as on the travel line), then gas giants, metal-rich, high metal content, rocky, rocky ice and icy bodies, one icon for each atmosphere and for ringed and ringless (`vector::planet()`); Earth-like, water and ammonia worlds keep their own entries below.
    A family not scanned yet is left out.
    A planet count is green (`exobio::geo_rgb()`) while any planet it counts may hold a plant missing from the commander's codex for this region and lacks this commander's `SAAScanComplete`, and white otherwise, so green means a surface scan is worth making.
    "May hold" means a genus the system pane shows on the planet is green there (`GenusOdds::new`, by the rule in *The system map pane*); once mapped, the revealed genera's own icons carry the green.
    After a honk the body count here is the bodies still to scan (`Here::bodies_left`: the honk's `BodyCount` less every star and planet this commander has scanned), so it counts down as the FSS resolves them while the tallies count up; the travel line keeps the total.
    Before a honk, and when a honk says every body is found but no journal holds the scans, it is the total.
    Once every body is scanned (`Here::all_scanned`: `FSSAllBodiesFound`, or as many scans as the honk's `BodyCount`), the system icon and its body count leave the line and only the tallies stay.
- **It remembers earlier visits.**
  On a return to a system the game writes only the honk, with `Progress` 1.0, and repeats no `Scan` or `FSSAllBodiesFound`.
  So on each arrival the `visits` thread reads every scan, mapping, biology and codex event the journals hold for the system (`journal::read_survey()`), and `Here::recalled()` replays those from before the arrival, then this visit's.
  Signal sources are left out, because they come and go.
  The first read indexes every journal by system address, about 0.4 s for 325 MB; after that a read takes about 20 ms.
- It is icons and numbers (`jump::here_line`, drawn by `Overlay::draw_parts`), each icon `HERE_ICON_PCT` (95%) of the row's height and followed by its number after `HERE_ICON_GAP_PCT` (30%) of its width:
  - **Bodies**: the game's star-system icon from the galaxy map's tab column, a star inside two orbits with two planets on each (`system_icon()`), in the line's text colour (`CLOCK_TEXT`), then the body count; the same in the travel line's columns as on the status pane.
    After a honk the count is the honk's (`FSSDiscoveryScan` `BodyCount`), or `FSSAllBodiesFound`'s `Count` when every body was scanned on arrival without one; before either, Spansh's; with none it is left out.
    The icon is green (`Role::Fg`) when this commander is first on any body here: the arrival star's `Scan` says it was not discovered before (`WasDiscovered`, `Here::star_discovered`), or any star's or planet's `Scan` in the system does (`Here::first`).
    Otherwise it is grey once every body in the system is found, by this commander's FSS or in EDSM and Spansh (`HereLine::bodies_done`: after a honk, the count white, below), so there is nothing left to scan and nothing of it is this commander's; and the line's text colour until then.
    So a system scanned to the end shows green when it held a first, and grey when every body was discovered before, whether or not EDSM or Spansh ever listed it.
    A honk with `Progress` 1.0 counts as every body found (`Here::all_found`), even when no journal holds the scans.
    Until a honk or `FSSAllBodiesFound` the body count is not known, so the icon cannot turn grey.
    `WasDiscovered` is the game's own record of discovery data sold to Universal Cartographics, so a system missing from EDSM and Spansh can still be discovered, and a body someone scanned but has not sold is not; the journal never says who.
    After a honk the count is green while some of its bodies are neither scanned by this commander's FSS (`Here::scanned`, every star's and planet's `Scan`) nor listed by EDSM or Spansh (`SystemInfo::body_ids`), and white once every body is one or the other, or `FSSAllBodiesFound` arrives (`Here::bodies_unscanned()`).
  - **Biology**: the game's exobiology icon, a diagonal double helix whose strands cross twice, a half loop at each end and a full loop between, with five rungs, thinner than the strands, so it reads as DNA even at 19 px (`vector::dna()`), in its colour `EXO_DNA` (`#9cffff`), then the bodies with a biological signal: the larger of Spansh's count and those the journal's `FSSBodySignals` and `SAASignalsFound` have shown (`exobio::Here::signals`).
    A body leaves the count once its genera are named, and the genus icons after it take over: a surface scan names them all, and without one a body leaves when the `ScanOrganic`s on it have met as many genera as it has signals (`exobio::Here::bio_named`).
    The icon goes when no body is left to name.
    The count is green when any genus the system pane shows on a body not yet named is probably a variant missing from the commander's codex for this region (`exobio::unnamed_bio_new()`, by the rule in *The system map pane*), and white otherwise.
  - **Revealed genera**: once a surface scan (`SAASignalsFound` `Genuses`) or a `ScanOrganic` on the ground has named a genus on a body, each genus not yet logged gets its own icon (`vector::genus()`, in its `GENUS_RGB` colour), then the number of bodies in the system holding it (`exobio::revealed_genera()`, from the journal).
    The number is green when some body's variant of that genus is probably missing from the commander's codex for this region, and white otherwise (`GenusOdds::new`, by the rule in *The system map pane*).
    The genus leaves the line once logged with the scanner, and a `CodexEntry` re-reads the pane, so a number turns white as its genus is logged.
  - **Geology**: a small volcano, a grey-brown cone (`GEO_CONE`, `#8a7866`) with a notched crater and three fireballs rising from it in `GEO_VOLCANO` (`#ff7a33`) (`vector::volcano()`), then the geological signals: the larger of Spansh's and the journal's.
    The count is green when any body in the system has geology probably missing from the commander's codex for this region (`HereLine::geo_new`, by the system pane's rule in *The system map pane*), and white otherwise.
  - **Worlds**: Earth-like, water world and ammonia world, in that order, one icon for each atmosphere and for ringed and ringless (`vector::planet()`), followed by its count (`jump::worlds`).
    - Before the FSS has found every body, the count is of the worlds in Spansh (`subType`) or in the journal's `Scan`s (`exobio::Here::worlds`), matched by body id; where both have one, the `Scan` says how it looks.
    - After `FSSAllBodiesFound` it is the journal's alone, which is then exact.
    - A kind with no count is left out.
    - The count is green (`exobio::geo_rgb()`) while any world it counts lacks this commander's `SAAScanComplete`, from this visit or an earlier one (`jump::World::mapped`), and white once every one is mapped.
  - **Green gas giants**: the gas giant icon in `GREEN_GAS_GIANT` (`#3fd94a`) (`vector::green_giant()`), then the count, left out at none (`jump::green_giants`).
    - Nothing in a `Scan` says a gas giant is green; the game writes a `CodexEntry` named `$Codex_Ent_Green_…` when one is scanned, so that entry confirms it.
    - The entry's `BodyID` names the star, not the giant, so the giant confirmed is the one whose `Scan` carries the same `timestamp`, in either order (`exobio::Here::green`).
    - A gas giant the model predicts green and no entry has confirmed counts `~N`, after any confirmed count: `2`, `~1`, `2+~1`.
    - The prediction (`ggg::predict`) is the community "seven-rung ladder" model of CMDR Arcanic and CMDR Regza, as edGGG's Density Demo page states it (ed-ggg.github.io/edggg/densitydemo.html, 5 Oct 2026) and Canonn's predictor proposal outlines it (github.com/canonn-science/EDMC-Canonn/issues/222), written afresh here, not copied: its source is GPL-3.0 and this project is Apache-2.0.
      - Seven cloud-layer temperatures step evenly up from `SurfaceTemperature` to a top: the reach `5/9 × 1300 × (T/1300)^1.2 × density^0.2` (density from `MassEM` and `Radius`), or the ceiling the surface temperature sets, whichever is lower.
      - Ceilings: 100 K below 75 K, 340 K below 330 K, 700 K below 680 K, 1,200 K below 900 K, 1,500 K below 1,400 K, 5,000 K above. Class III steps are never smaller than 30 K.
      - The colour bands' borders ("cracks") are 115, 250, 270, 370, 700, 900 and 1,400 K for class I and ammonia-life giants, and 114, 210, 270, 370, 700, 900 and 1,400 K for every other gas or water giant.
      - A giant is green when a rung lands exactly on a crack: the rung is computed in doubles from the 32-bit temperature and rounded to 32 bits, the one operation order that reproduces every green temperature range edGGG publishes.
      - On a ladder that tops out at its reach, density uses an Earth mass of 5.97219e24 kg, edGGG's constant: with it every catalogued giant of that kind outside the nudge lands exactly on its crack, and with any other value from 5.97210e24 to 5.97228e24 none does. Its reach constant is `5/9 × 1300`; edGGG prints it rounded, as 722.2.
      - There, a rung one 32-bit step from a crack is `GREEN_LOW_CONFIDENCE`: the three catalogued giants that land so are all nudge-range giants.
      - The game moves the bottom rung of some giants to a random temperature (the "nudge"): any giant at 80–122 K, class II below 280 K, class III below 415 K, class IV below 700 K, class V below 1,500 K. There a giant on a crack is only `GREEN_LOW_CONFIDENCE` and one off it is `UNPREDICTABLE`, never `NOT_GREEN`.
      - A hit on class II, class V or a helium giant is `GREEN_LOW_CONFIDENCE` too: no catalogued green giant of those kinds escapes the nudge.
      - Of the 69 catalogued green gas giants (edGGG, `assets/green_gas_giants.csv`), it reads 37 green, 6 green at low confidence (edGGG's five that escape the nudge, and Blaa Hype TF-V d3-144 3 at 370 K) and 26 unpredictable, and none not green; the test `ggg::tests` holds those counts.
      - The journal's temperature is the only one precise enough: adjacent 32-bit temperatures, 0.00002 K apart, can differ in colour. Spansh truncated temperatures to whole kelvins until 31 January 2024, and every crack is a whole number, so `system_green_giant` leaves out a giant whose Spansh temperature is whole only when it was last updated before 2024-02-01.
    - The game writes the codex entry only the first time a class of green giant is found in a region (edGGG), so a later green giant of the same class in the same region is not confirmed and shows only if predicted.
  - **Signal sources and asteroid clusters**: the honk's `NonBodyCount` counts both, and stations and carriers too, so it is split (`jump::worlds`).
    In 1,764 of the 1,798 fully scanned systems in this commander's journals, `NonBodyCount` is exactly the signals `FSSSignalDiscovered` names plus the `Belt Cluster` bodies `Scan` resolves; in the black it is nearly always belt clusters.
    - The signal icon, three cyan bars inside the ring like the game's transient-signal icon (a cyan disc is the icy bodies' icon), counts the distinct `SignalName`s of this system's `FSSSignalDiscovered` events (`Here::signals`), in white.
      Stations and carriers are signals to the game too; `journal::signal_kind` tells them by `SignalType` (`FleetCarrier`, `SquadronCarrier`, `Station…`, `Outpost`), and they count under their own icons instead.
    - The asteroid icon, a clump of white rocks, counts the rest of `NonBodyCount` once signals, stations and carriers are taken off, or the belt clusters resolved so far (`Here::belt_clusters`) when that is more, in white.
    - Both update as the FSS resolves signals and clusters, so a signal the FSS names moves from the asteroid count to the signal, station or carrier count.
    The travel line's systems ahead have no honk, so they never show either.
  - **Points of interest**: the POI pin (`vector::poi()`, a map pin in `POI_PIN`, `#c78fff`, the POI rows' violet), then the number of POIs the model holds for the system, the rows of the system pane's POI table, left out at none.
    - The pin stands without a number where the model holds none but the game reports notable stellar phenomena (`Here::phenomena`): a `$Fixed_Event_Life_…` signal in `FSSSignalDiscovered`, or a codex entry logged at one, on this visit or an earlier one.
    - The signal says only whether they are in open space (`Cloud`) or in a ring (`Ring`), never which, and it is sometimes missing where there are phenomena, so no pin does not mean none.
    - The game writes about two in five of these signals just before the arrival event, so `Here` keeps signals for a system not yet reached until the ship arrives there.
  - **Stations**: the station icon (`vector::station()`, the game's Coriolis icon: a square with bowed sides, a diamond touching their middles and a bar across the centre, in outline, in `STATION`, `#9fc4e8`), then the number of stations that are not fleet carriers, left out at none: the larger of Spansh's station list and the stations the journal has named here (`Here::stations`).
  - **Carriers**: the fleet-carrier icon of the carrier line (`carrier_icon()`) in `JUMP_CARRIER` (`#ffb347`), then the number of carriers in the system, left out at none: the larger of Spansh's count and the carriers the journal has named here (`Here::carriers`).
- Its text, beside every icon, is the clock's near-white (`CLOCK_TEXT`), on the route as on the status pane, with the dark edge every HUD text has.

## The carrier line

The Range pane's item after the jump range, in the tables' font: the carrier icon and the carrier's state.
Where the carrier is and where it is going are on the carrier pane and the Carrier tab.

- The state is `journal::carrier_state`, the Carrier tab's, counting down every second: `Ready`, `Jumping in m:ss`, `Jumping now` or `Cooling down m:ss`.
- Icon and state share one colour: green when ready (`CARRIER_READY`, `journal::carrier_ready`), red while a jump is scheduled (`CARRIER_JUMPING`), blue while it cools down (`CARRIER_COOLING`).
  With no `CarrierLocation` in the journals neither is drawn.
- The icon is Elite's own, from the carrier management tile: an upward arrowhead with a flat top and two feet, holding a ring with a bar across it, drawn in outline as tall as a text line (`carrier_icon()`, its outline `theme::CARRIER_ICON_HULL`).

## Unfound catalogue stars

Up to three rows under the predictions from `system_unfound`: real catalogued stars (HIP, GJ, HR) positioned in this sector that no game system matches by name or through the alias bridge.
235 galaxy-wide across 45 sectors, so the rows are blank almost everywhere.

- They ask whether a system is there at all, not what is in it, so they are their own row kind in their own colour (rose) and never ranked with predictions.
- The answer is a visit, and is one of: the game has it under an invented name (~15,800 systems carry names Frontier invented); nobody has visited it, so no dump carries it (the interesting case); Frontier did not ship it.
- They carry no probabilities.
  The prediction area holds the band, the spectral type and the nearest hand-named system with the length of that last hop, because the galaxy map takes a name, not a coordinate.
- The sector is assigned by nearest centroid, since these stars have no procedural name.
  A `NEAR` row's position is good to a few light years; a `MID` row's only to 100–333 Ly, so its distance gets the `~` and its sector is a hint.
- Paste the name itself first: if the galaxy map resolves it, the row was stale.
  If it does not, `SHIFT+BACKSPACE`.

## Nearest

Places that are not a gamble, in one table at the top right of the screen: the nearest confirmed find of each kind (see *Confirmed*), the nearest open carrier with cartographics, with Vista Genomics and with a redemption office, one neutron, the nearest point of interest of each type, the nearest green gas giants, the nearest of each station service and the live route chains.
The rows stand in groups (`nearest::grouped()`), and within a group they are ordered by `Ly`, the closest at the top, so a row moves as the ship flies; a route chain sorts by the distance to its far end.

- First, right under the column headings and with no subheader, the rows of no group: `UC`, `VISTA`, `REPAIR`, `GGG`, `~GGG` and the route chains.
- Then `Carriers` (`UC CARR`, `VISTA CARR`, `REDEEM CARR`), `Material Trader` (`Raw`, `Manufactured`, `Encoded`), `Points of Interest` (one row per type, see *Points of interest*), `Stars` (the confirmed finds and `NEUTRON`) and `Tech Brokers` (`Human`, `Guardian`, `Sirius`), each under a subheader in the headings' colour with a line below it.
- A subheader (`ROW_HEADER`) is not selectable, so the arrow keys skip it, and a group with no rows has none.

`theme::nearest_columns()` = `NEAREST 12 | SYSTEM 26 | Ly 6`; the first column is headed with the table's name:

| column | |
| --- | --- |
| `NEAREST` | The row's type: a confirmed kind (`BLK HOLE`, `WOLF-RAY`, …), `NEUTRON`, a carrier (`UC CARR`, `VISTA CARR`, `REDEEM CARR`), a type of point of interest (`Anomaly`, `Mollusc`, …), `GGG`, `~GGG`, a service (`UC`, `Raw`, …) or a route's far end (`COLONIA`, `FOUNDER`). |
| `SYSTEM` | The system the row names, and the cell the cursor copies; the next hop on the row a `SHIFT+N` route was plotted to. |
| `Ly` | Light years from the ship to the row's `SYSTEM`; for a route chain, to the route's far end, which is further than its `SYSTEM`. |

- A find, the carrier and the neutron name themselves, at their full distance, unless a `SHIFT+N` route is plotted to them (see *Neutron jump mode*).
- Rows take their kind's colour: finds the find green, the rest as below.
- It is the only table the cursor reaches in flight.
- **Green gas giants**, two rows in the green of the system line's green gas giant icon (`GREEN_GAS_GIANT`, row group `ROW_GGG`), from `sql/ggg_nearest.sql`:
  - `GGG`, the nearest system known to hold a green gas giant: a reported codex entry (`codex_sighting`, a `codex_ent_green_` token under Planets) or a POI of class `ggg` (`system_poi`), naming the entry or the POI.
  - `~GGG`, the nearest system holding a gas giant the model calls green (`system_green_giant`, see the *Green gas giants* bullet of the system line), naming the body; a system already on the `GGG` side is left out of it.
  - A system this commander has visited drops out of both, so each row moves on to the next once flown to.

### Nearest on the galaxy map

The plan pane's first table is the Nearest pane's table cut down to what a destination is chosen for on the galaxy map.

- It holds the confirmed finds, the carriers, the nearest neutron, the two green gas giant rows, the points of interest and the services, from the same rows as the Nearest pane; the route chains are left out, being for flight.
- Its rows stand in the same groups under the same subheaders.
- Each row names the find itself, not a chain's next hop: on the galaxy map the find is what gets plotted.
- Supergiants get one row per spectral letter (`~SUPERGNT B`, `~SUPERGNT F`, …), the nearest of each, where the Nearest pane keeps only the nearest supergiant.
  `sql/confirmed_targets.sql` ranks a kind with `by_mass` pairs per letter (`{{BY_LETTER}}`), and `App::nearest_per_kind()` keeps the first row of each kind for the Nearest pane.
- The `~` marks a supergiant read from its letter and mass code, which is probable, not reported (`kinds::letter_label()`); a scanned spelling shows without it.

### Carriers

- One row for each service an explorer sells to, galaxy-wide: `UC CARR` (UC on a carrier), `VISTA CARR` (Vista on a carrier) and `REDEEM CARR` (Redemption on a carrier, for codex, bounty and trade vouchers), each the nearest Drake-class carrier with that service that lets everyone dock (`carrier_docking_access` `All`).
  A carrier restricted to friends or a squadron, or whose access Spansh does not know, is never offered: it may not be landed on.
- A Deep Space Support Array carrier whose access Spansh does not know counts as open, because the DSSA parks them for every explorer; one Spansh reports as restricted does not.
  They are the callsigns marked operational in EDAstro's `DSSAdeployments.csv`, read once a run, and never told by the carrier's name, which any commander can choose.
- It must have a report from the last 7 days (`FRESH_DAYS`), or be one the maps draw as reliably parked (`carrier.is_reliable`) or a DSSA carrier, with a report from the last 90 (`PARKED_DAYS`).
- They are live Spansh station searches (`src/carriers.rs`), on their own thread like the Tritium search, asked at start and again each time the ship moves; a burst of jumps collapses to one request for the latest position.
  The first search takes the nearest `CANDIDATES` (20) of the last 90 days, and only when none of those qualifies does a second ask for the nearest of the last 7; another search takes the nearest DSSA carrier, and the nearer of the two is shown.
  The model's `station` and `carrier` tables are not used for the search, because they record no docking access.
- The DSSA list settles only whether a carrier may be docked at: every carrier, DSSA or not, must have the row's service in Spansh's own list of its services.
  The search filters on it as `"services": [{"name": [...]}]`; Spansh silently ignores the `{"value": [...]}` form for services, so `row()` checks each result as well.
- A redemption office is a carrier's service: a station has no such entry, because its contacts take vouchers.
- A failed search keeps the last answer and says so in the log; with no answer yet there is no carrier row.
- A recent report is not a promise: Spansh says when a carrier was last seen, not when it last jumped, so a carrier reported yesterday may have moved since.
- Once you are in the carrier's system, `SYSTEM` shows the carrier's callsign, the thing you need there; Spansh's search does not return the carrier's own name.

### Services

The nearest station for each service worth a detour, one row each, from `sql/service_nearest.sql`; the galaxy map's wider table spells the type out.

| row | on the galaxy map | from |
| --- | --- | --- |
| `UC` | Universal Cartographics | `station`, carriers left out |
| `VISTA` | Vista Genomics | `station`, carriers left out |
| `REPAIR` | Large pad, repair, rearm | `station`, carriers left out |
| `Human`, `Guardian` | the same, under `Tech Brokers` | `station_service` |
| `Sirius` | the same, under `Tech Brokers` | `assets/sirius_brokers.csv` |
| `Raw`, `Manufactured`, `Encoded` | the same, under `Material Trader` | `station_service` |

- They share the carrier's amber (`Role::Carrier`): each is somewhere to dock.
- Once you are in the system, `SYSTEM` shows the station's name in the Nearest pane, as it shows a carrier's callsign.
- They are read again on every move, like the neutron row, and cached between.
- `assets/sirius_brokers.csv` is pulled once by `overlay/sirius_brokers.py`, from the Elite Dangerous Utilities "sirius brokers" table, because Spansh and the station feeds know only Human and Guardian brokers.
  The brokers are on megaships, which Frontier moves, so a row can go stale; the coordinates are the system's, from any station Spansh lists there.

### Neutron stars

- The nearest system whose primary star is a neutron, since primary is arrival.
- Not filtered against `system_visited` or `is_known`: a neutron is for getting somewhere, and the boost works as well the second time.
- Reads the mirror's `system_neutron` (3.5M rows, derived by `etl/refresh_current.py` from `system_known` and `body`) instead of scanning 200.8M.
- Ranked on coordinates alone and named afterwards: joining all 3.5M rows to `sector` for the name before the `ORDER BY` builds 3.5M names to keep three.
  The scan is 30 ms and the join was the other 250; the read is 32 ms.
- A plotted `SHIFT+N` route whose destination is not on a Nearest row shows its next hop in place of this row (see *Neutron jump mode*); the carrier rows are unaffected, and each is cached separately so plotting costs neither query.

### Points of interest

- The nearest system of each type of POI in the mirror's `system_poi` (`sql/poi_nearest.sql`), from `poi.poi_class` and, for the notable stellar phenomena, `poi.poi_family`:
  `Anomaly`, `Crystals` (every mineral formation: crystals, calcite plates, mineral spheres), `Cloud` (Lagrange clouds), `Mollusc`, `Space tree`, `Seed pod`, `Guardian`, `Thargoid` and `Sight` (a Galactic Exploration Catalog entry).
- A system holding several types stands for each of them; green gas giants are left to the `GGG` rows.
- Systems already visited, or whose POI is in `poi_visited`, are left out, unlike the neutron: a POI is somewhere to see, once.
- Drawn in the POI colour (`Role::Poi`), as POI rows are in the sector table; the galaxy map's wider table names what is there (`K08-Type Anomaly`) in place of the type.
- Asked at start and on every move, like the neutron row, and cached between.

### Route chains

Chains are solved live, from where the ship is, at the range it flies.

- `Corridor::solve()` in `src/neutron_route.rs` (the same solver as `common/neutron_route.py`) plots one in a second or two over half a million neutron stars, on the worker as `Ask::SolveRoute`.
  A chain solved from Colonia is worthless 3,000 Ly along it, and one solved for a 500 Ly boost is unflyable in a ship that makes 472.
- The app-state `route` table supplies only the endpoints, a name and position for each end (`Ask::RouteHops`, read at startup); storing a route is how a destination is registered.
- Route rows are `keycap` grey, the colour for something you press rather than read.

**Re-solving.** There is no timer; a chain is re-solved only when:

- there is no chain;
- its range is more than 1 Ly off the ship's boosted range, since hops spaced for more range than the ship has fail one paste at a time in the galaxy map;
- the ship has left it, meaning no hop is within one boosted jump.

Flying the chain never triggers a re-solve, because the next hop is in range by construction, which keeps a 1.5–4 s solve off the worker on every jump.
An empty solve is remembered and not retried until the destination or the ship changes, because each widening step searches a larger corridor and an unreachable place would cost ten seconds of worker time per jump.
A solve that finds nothing says so in the log.

**The hop shown** is the nearest one that is both:

- **Progressing:** strictly closer to this row's destination than the ship is.
  This makes the two directions differ on the chain (from hop 20 the Founders row offers 21, the Colonia row 19) and makes standing on a hop offer the next one rather than the one underfoot.
- **In reach:** inside the ship's boosted range (`App::boosted_range()`); an unreachable hop is a paste that will not plot.

Nearest among those is the next link; reaching past it would skip a supercharge the chain assumes.
Nothing is pinned, so the row is right after a deviation, a restart or a jump somebody else plotted.
With nothing in reach (off the route), the nearest progressing hop is offered anyway as the place to rejoin.
At either end of the chain the spent direction's row is absent.

**Following.** Landing the cursor on a route chain's row starts following it, because landing on a row copies it and the clipboard is the statement of intent; copying any other row stops it, and the log says which.

- Arriving anywhere on that chain copies the next hop, matched against any hop so a skipped jump still advances; an arrival off the route leaves the clipboard alone.
- Arriving at the last hop ends following.

## Confirmed

### Confirming from the galaxy map

**This is the tool's edge.** A route plot rewrites `NavRoute.json` with the arrival `StarClass` and exact `StarPos` of every hop, so one plot confirms dozens of systems thousands of Ly before anyone flies there.

- `FSDTarget`/`StartJump` add the same fact one system at a time.
- Everything lands in `system_seen`, and Nearest's find rows are built from it.
- The whole route is harvested; the file is mtime-gated, so it is re-parsed only when a plot happens.

`KINDS` in `src/kinds.rs` maps classes to kinds; `key` is stored in `system_confirmed.kind`, `abbr` is the column heading:

| stored `kind` | shown | classes matched |
| --- | --- | --- |
| `BH` | `BLK HOLE` | `H`, `SupermassiveBlackHole`, `SuperMassiveBlackHole` |
| `WR` | `WOLF-RAY` | `W` `WN` `WNC` `WC` `WO` |
| `HERBIG` | `HERBIG` | `AeBe` |
| `O-TYPE` | `O-TYPE` | `O` |
| `SUPERGNT` | `SUPERGNT` | the five `*SuperGiant` spellings, and a bare letter in its `by_mass` codes (see the supergiant section) |
| `NEUTRON` | `NEUTRON` | `N` |
| `WHT DWRF` | `WHT DWRF` | the fifteen `D*` codes |
| `CARBON` | `CARBON` | `C` `CN` `CJ` `CH` `CHd` `CS` |
| `S-TYPE` | `S-TYPE` | `MS` `S` |

`CARBON` and `S-TYPE` are in `SIGHTED`, not `KINDS`: the model predicts neither, so they have no `p_*` column, no expected count and no map or Stats line, and are Nearest rows and mini-map dots only.
Both are almost always the arrival star, and the galaxy map already shows them, so a route plot recognises them and a prediction would add little.
The probe matches their classes at every mass code, so a scanned one is known exactly.
Orange and red giants are not sighted kinds: a route plot gives only their letter, which cannot tell a giant from a dwarf.

Both supermassive spellings are matched: the journal writes `SupermassiveBlackHole`, the model's `body` table `SuperMassiveBlackHole`, and matching one would drop Sagittarius A*.

### A system somebody has reported is not a find

**Confirmed excludes any system somebody has already scanned**: one with body data in the model's `system_body`, whose rare arrival star is therefore already discovered.
Being in `system_known` is not enough: a route plot alone puts a system there with its arrival-star class and no bodies (`SOURCES.md`), and its rare star is still undiscovered.

- A `BLK HOLE` row here is a black hole nobody has scanned, often one a route plot already put into the dumps.
- **The filter is `known`, never `not predicted`.** Most survivors are in no dump and no prediction, and they are the best rows; they are missing from `system_predicted` only because the boxel-gap enumeration is a core-biased lower bound.
- Stored, not computed: `system_seen.is_known` and `system_confirmed.is_known` are resolved by `sql/record_seen.sql`, FALSE where `system_predicted` holds the system (it holds only systems with no body data), then TRUE where `model.system_known_probe` does: the scanned systems that could hold a rare arrival star, built by `etl/refresh_current.py`.
  `etl/refresh_current.py` re-derives every stored value from the rebuilt mirror, so a value reflects the last refresh rather than the rules it was first written under.
  Probing the full 200.8M-row name bridge costs 1.8 s per call; the probe costs ~300 ms cold and 3 ms warm and needs no model database.
- **The probe is one-sided: a hit is proof, a miss is not.** It drops systems the dumps rule out and systems below mass code `e`, so it writes `TRUE` on a hit and leaves `NULL` on a miss, never `FALSE`.
  Of 1,655 confirmed systems that are in the dumps it finds 1,250; all 405 misses are neutrons or white dwarfs, which the Forge builds one mass code below the floor, so the other kinds are exact.
- `NULL` (not yet checked) is shown, because hiding a genuine find is the expensive direction to be wrong in.

### One line per kind, galaxy-wide

The finds stand under the Nearest table's `Stars` subheader (`sql/confirmed_targets.sql`), each typed with its kind in the same eight characters as the prediction headings.

- Galaxy-wide, unlike everything else: finds are few certainties worth diverting for, while predictions are plentiful and only nearby ones matter.
- One row per kind, the nearest confirmed find of that kind, so the numerous kinds cannot push the rare ones off.
  Of 1,363 finds, 816 are neutrons and 398 O-types against 8 black holes; ranked by distance the rows would be neutrons.
- Rows sit in rarity order (the order of `KINDS`), so the black hole is always the top line, and a kind with nothing confirmed has none.
  The logged *nearest confirmed* takes the minimum across rows and names the kind.
- Systems without coordinates sort last within their kind: `system_seen` holds `x/y/z` only from a route plot (`FSDTarget` gives the class alone), and unlocated is not near.
- The HUD shows no count per kind; the Stats tab has the counts, and `--dump` prints the query's `kind_count` through `theme::confirmed_columns()`.

## Flashes and sounds

### Flashes

One animation, three highlights; none is a row-kind or gradient colour, so a flash cannot be misread as a value.

| highlight | says |
|---|---|
| white (`FLASH_CONFIRM`) | the game has just revealed a rare here |
| pale blue (`FLASH_APPEAR`) | this row was not in the table a moment ago |
| amber (`FLASH_COPIED`) | this row is what is on the clipboard |

- The fade is 12 steps at 60 ms (0.72 s), on its own `FLASH_TIMER` (`theme::FLASH_STEP_MS`), started by `App::redraw()` while any table has a flash and killed when none has; the 120 ms tick would make it a stutter.
- It fades rather than blinks: a fade says "this just happened" and gets out of the way.
- It ends on the colour the cell would have had anyway: `table::cell_colour()` decides the endpoint and `theme::blend()` mixes the highlight in.
- Only the `SYSTEM` cell flashes; tinting the row would wash out the probabilities when they are worth reading.
- Flash state lives on the `TargetTable`, so it survives the repaint the event itself triggers.

**Confirm** fires for every rare class a find row can show, `kinds::is_rare_class()`, so adding a class to `KINDS` adds it here.
White is the only colour on the HUD that means nothing else.

**Appear** is for find rows only (`flash_new` on `TargetTable::new()`, keyed in `TargetTable::note_arrivals()`).

- Finds are galaxy-wide and one per kind, so a name changes only for a nearer find or a new kind, which is rare enough to flash.
- A chained find is left out, since its `SYSTEM` is a hop that changes with every jump, and so is every other row: they turn over whenever the ship moves, and flashing that flashes the fact that you are flying.
- Membership decides it, never values: every distance changes on every jump.
- The first fill flashes nothing.

**Copied** is for handovers you did not press a key for, typically alt-tabbed in the galaxy map when a plot answers a row and its successor is copied.

- `copy_selected`, `advance_clipboard`, `copy_next_hop` and `advance_follow` all go through `App::took_clipboard()`, the one place `copied` is set.
- It is queued, not painted at the request: `advance_clipboard()` runs before the repaint, so flashing there would light the row's old position.
  `took_clipboard()` records the name and `place_cursor()` fires `flash_copied()` as its last step, the one point where clipboard and screen are both settled.
- The name is offered to every table and only the row holding it flashes, matched on the displayed system or on `copy_text` (a sector row copies a name its `SYSTEM` cell does not show).
  A name no table holds flashes nothing.

### Sounds

The chime and the tick are synthesised in memory by `src/win/notify.rs` on first use; the spoken warnings are recordings compiled into the exe.
All are played with `PlaySoundW` and `SND_MEMORY | SND_ASYNC | SND_NODEFAULT`.

- The tones are synthesised, not a shipped `.wav`: a few lines of arithmetic are diffable, and no file can go on playing an old tone.
- Asynchronous, because a synchronous tone would freeze the thread drawing the thing it announces.
- Any failure degrades to silence; `SND_NODEFAULT` stops Windows substituting its beep.
- The Settings tab's "Play sounds" silences all of them and keeps the flashes and the red notice.

| sound | notes | length | level |
| --- | --- | ---: | ---: |
| chime (a find) | perfect fifth, A5 over E6, soft attack, exponential decay | 0.26 s | 22% |
| tick (a copy) | the chime's root note alone | 0.09 s | 10% |

- The chime plays over the game, and an alert that talks over the ship gets turned off.
- The tick is the most frequent sound (every cursor move copies), so it is the same voice at a third the length and about half the amplitude, and cannot be mistaken for a find.
- The tick plays from `took_clipboard()` immediately, not queued like the flash: it only says the clipboard changed, and waiting would put it ~2 s of SQL after the key.

**The chime is narrower than the flash**, because a sound interrupts and has to earn it; all three tiers meet in `App::chime_worthy()`.

- **Kinds:** only kinds with the `chime` flag, `BH, WR, HERBIG, O-TYPE, SUPERGNT` (`kinds::is_chime_class()`).
  NEUTRON and WHT DWRF are 1,229 of 1,778 chime-triggering classes on record, neutrons alone 66%, and a neutron is a routing choice.
- **Reveals only:** `Database::record_seen()` returns the names of systems it had never seen, and only those count; re-plotting a route past a known black hole is not news.
- **Neutrons we predicted:** `chime_predicted` (`kinds::is_chime_if_predicted()`) sounds for a neutron only in a boxel prediction of ours (`system_predicted.is_catalog = FALSE`, "in NO dump"): the model being right about a place nobody had looked.
  No `is_known` probe is needed, since the plot-only half is by construction the half in `system_known`; the flag costs 3 ms.
  The lookup is an `Ask::PredictedBoxel` riding the reveal request, added only when a find's class is a `chime_predicted` one.

**A spoken warning names a dangerous arrival star** while the ship is in hyperspace (`src/voice.rs`): "Black hole in next system", "Neutron star in next system" or "White dwarf in next system".

- `StartJump` names the arrival star's class, but the game writes it while the ship is still counting down, so the warning waits for the `FsdJump` flag in `Status.json`.
- It plays once per jump, and an arrival or a supercruise jump drops one that has not played.
- Every such jump is announced, visited systems included: it warns of the arrival, not of a find.

**A spoken line announces biology and green gas giants**, each once per body.

- **In the FSS**, "Exobiological signature" when a body's `FSSBodySignals` reports biology.
  It says nothing of the codex, because the FSS reports only that there is biology, not which.
- **After a surface scan**, "Unknown exobiology signature" when a genus `SAASignalsFound` names is almost surely missing from the commander's codex for this region (`GenusOdds::sure`, by the rule in *The system map pane*), and nothing otherwise.
  The scan names no species, so the line is a prediction: replayed over the commander's journals, 128 of the 129 planets it announces with a known outcome held a new entry, and it is silent on 3 that did.
  The scan names genera, while the codex records species and colours, so a genus already in the codex can still be called unknown, or a new colour of it missed.
- **After a surface scan**, "Rare exobiology signature on planet surface" in place of that line when a named genus is probably a variant nobody has reported in the region (`GenusOdds::rare`, *The system map pane*).
- **In the FSS**, "Potential green giant signature" when a gas giant's `Scan` is one `ggg::predict` calls green, at low confidence too, or the game writes a green giant's `CodexEntry` (*Green gas giants* in the system line's icons), once a body and once for a scan that brings both.
  A giant the rule cannot decide is not announced: they are about two in five giants, and nearly all of them ordinary.
- The surface scan's lines play with the system map answer asked for after it.

**"Notable stellar phenomena detected"** plays once a visit, when the game reports the signal (`journal::is_phenomena`), whether or not the model or the commander's codex knows the place.

- An arrival keeps the line when the signal came just before it, and drops it for any other system.

**An unusual body is named aloud** as its `Scan` arrives, each body once a visit (`unusual::oddities`).

- A navigation beacon's scans are left out, because they arrive for a whole system at once.
- A body that is unusual in two ways gets both lines, danger first; they queue, and each waits for the line before it to end.

| line | when |
| --- | --- |
| "High gravity world" | landable, above 3 g |
| "Landable world with rings" | landable, with a ring |
| "Unusually large landable world" | landable, radius above 15,000 km: 1 in 1,170 landable bodies |
| "Unusually small world" | radius below 200 km: 1 in 6,900 planets |
| "Unusually large gas giant" | radius above 77,600 km: 1 in 250 giants, whose radius tops out near 77,850 km |
| "Unusually fast orbit" | a period under 5 hours |
| "Earth-like world with rings", "Earth-like world orbiting a planet" | the ringed ones are 1 in 70 |
| "Water world with rings", "Ammonia world with rings" | |
| "Helium gas giant", "Helium rich gas giant", "Water giant detected" | 18 helium giants are on record |
| "Rare atmosphere" | landable, with a silicate vapour, water-rich, ammonia-rich or hot carbon dioxide atmosphere |
| "Unusual number of rings" | three or more rings: 1 in 3,300 planets |
| "Rare volcanism" | landable, with major carbon dioxide geysers or minor water geysers |

- The shares are of the bodies in `staging.spansh_galaxy_body`, which holds what has been reported, not every body in the galaxy.

**"Refuel at this star"** plays when the ship is at the star *Refuelling on the route* picks.

**Every spoken line is also shown** as a red notice with the same words (`Pane::Notice`), for a player who misses the voice or has sounds off.

- A line that cuts off or follows another replaces its notice.
- `voice::Line` holds a recording and its words together, and a test compares the words with `assets/voice.py`.

**Every spoken line is a recording.**

- The clips are `assets/voice/*.wav`, recorded in advance by `assets/voice.py` from the Kokoro voice `bf_emma`, with a cockpit effect added.
  Speech is not generated in the app because the usual pronunciation library, espeak-ng, is GPL-3.0 and the app is Apache-2.0.

## Where colour is used

Every text on the HUD is drawn with a one-pixel dark edge on all eight sides (`TEXT_EDGE`, `edged()` under `text()` and `place()` in `hud/shared/draw.rs`), so it reads over the bright system map, a star field or the lit cockpit alike; the edge is not `KEY` black, which would cut holes in the text.

Two things carry colour and nothing else does, so neither tint loses its meaning by being everywhere:

| | means |
| --- | --- |
| `SYSTEM` | the row kind: a confirmed row in its star colour (and its TYPE with it), violet = POI, rose = unfound catalogue star, dimmed = class already revealed, green = the ship's own sector |
| the numbers | the probability ramp, or the count ramp on sums |

Nearest's `SYSTEM` colour follows the same row-kind language (carrier amber, neutron blue, route keycap grey).

A star is the colour of its class in the galaxy map's star-class view, sampled from the in-game legend, so a confirmed find or a jump destination reads the same on the HUD as on the map (`theme::star_colour`); a giant or supergiant takes its spectral letter's colour.
The sector table's probability headings take the same colours (`theme::heading_colour`), except `SUPERGNT`, which spans five letters and keeps the header colour:

| kind | colour | legend entry |
| --- | --- | --- |
| black hole | `#c7c7c8` grey | Non sequence stars |
| Wolf-Rayet | `#ffffff` white | Wolf-Rayet stars |
| Herbig Ae/Be | `#f50100` red | Proto stars |
| O-type | `#8c84ff` | O-type stars, `#1700ff`, lifted because that blue is unreadable on the HUD |
| neutron | `#2f9bff` blue | Non sequence stars share the black hole's grey, so neutrons take a blue of their own |
| white dwarf | `#b9ceff` pale blue | White dwarf stars |
| B | `#a091ff` | B-type stars, `#4022ff`, lifted like O |
| A | `#c4a4ff` | A-type stars, `#8848ff`, lifted like O |
| F | `#c8c8ff` | F-type stars |
| G | `#ffff92` | G-type stars |
| K | `#ff7c44` | K-type stars |
| M | `#f43715` | M-type stars |
| L | `#f32d00` | L-type stars |
| T | `#ed3b89` pink | T-type stars are `#870000`, which vanishes on the HUD, so T takes the median colour of a T4 dwarf in the system map |
| Y | `#f50100` | Y-type stars |
| T Tauri | `#f50100` | Proto stars, with Herbig |
| carbon, S, MS | `#ffff92` | Carbon stars |
| exotic | `#c7c7c8` | Non sequence stars |

### Headers take Elite's own palette

Table titles and column headings use the colours of Elite's panel tab bar, sampled from the game at full resolution, in both the HUD and the app window:

| | sampled from | value (`theme.rs`) |
| --- | --- | --- |
| heading text | the body of the tab letters, below the bloom | `HEADER_TEXT` `#ff8707` |
| heading band | median inside three tab cells | `HEADER_BG` `#612f18` |
| rule under the band | the line beneath the tabs | `HEADER_LINE` `#dc6707` |
| app table rows | the panel body | `TABLE_ROW` `#0e0000` |

- In the HUD the band is semi-transparent: `HEADER_ALPHA` (0.55) of the HUD opacity, while text stays at the HUD opacity.
- That takes per-pixel alpha, so the HUD draws into a 32-bit DIB and presents it with `UpdateLayeredWindow`.
  After drawing, one pass sets each pixel's alpha: the `KEY` background 0, the exact `HEADER_BG` colour the band alpha, everything else the HUD opacity.
- The app window's header is drawn whole in custom draw, because the dark theme paints its own header background under any text colour.

## Data access

### The overlay never opens the model

It reads a mirror in the `model` schema of its own app-state file, so `etl/` can re-merge the model while the HUD is flying; DuckDB allows one writer per file and read-only readers still block writes.

- `etl/refresh_current.py` copies the needed model tables into the `model` schema of `elite_mapping_current.duckdb`.
- `etl/build_seed.py` derives the same mirror from the model into `seed/elite_mapping_seed.duckdb`, beside empty app-state tables and a `model.seed_info` row naming the build; a player's state file starts as a copy of it (see *Storage*).
- The overlay touches `system_known` (200.8M rows) and `system_body` (577.6M) nowhere in `sql/`, so the mirror is 16.8M rows against the model's 570M, a 1.2 GB seed against 91 GiB.

| in the mirror | rows |
|---|---:|
| `system_neutron` | 3,484,617 |
| `system_exobio` | 3,288,906 |
| `system_predicted` | 2,607,665 |
| `system_known_probe` | 7,004,030 |
| `carrier` / `carrier_position` | 90,364 / 90,297 |
| `system_poi` / `poi` | 181,702 / 260 |
| `station_service` | 4,279 |
| `sector` / `region` | 12,110 / 42 |
| `system_unfound` | 236 |

- **The `model` schema is a cache; `main` is not.** Each mirrored table is dropped and rebuilt on every refresh, so anything written there vanishes; a new app-state table belongs in `main`.
  The mirrored list is `MODEL_TABLES`, `DERIVED_TABLES` and `PROBE_TABLE` in `common/current.py`.
- **It goes stale silently.** After any `etl/` load touching a mirrored table, re-run `python etl/refresh_current.py` with the overlay closed, and `python etl/build_seed.py` for a release.

### Three model tables exist for the overlay

Each resolves a tiny row set (88,175 carrier positions, 260 POIs, 3 neutron rows) that would otherwise be found by scanning a table of hundreds of millions with nothing to probe on:

| read | through the big table, warm | cold | materialised |
|---|---:|---:|---:|
| `top_targets` | 272 ms | 2,141 ms | 12 ms |
| `neutron_targets` | 343 ms | 376 ms | 32 ms |
| jump repaint | 2,695 ms | 8,289 ms | 143 ms |

- `carrier_position` (88,175 rows) replaces resolving `carrier.system_id` through `system_known`'s 200,816,169.
- `system_poi` (66,544 rows) replaces a POI union whose body half scanned `system_body`'s 577,639,044 rows to reach 10,023.
- `system_neutron` needs only ranking before naming (see *Neutron stars*).
- All three add no facts and are snapshots, stale until their builder runs; `ETL.md` carries that warning.
- `Database::poi_in_system()` reads `system_poi` keyed on the pasteable name: 2.2 ms per arrival.
- The overlay reads no staging table, which is what lets it run on a mirror.

### Storage

- Writes go only to the app-state file: `%LOCALAPPDATA%\explorers-companion\state.duckdb`, or the file `--state` names (`explorers-companion.cmd` passes `elite_mapping_current.duckdb`).
- All state lives in that file, settings included (`setting`); only the run log (`%LOCALAPPDATA%\explorers-companion\log`) is a file.
- Without `--state`, each start installs the seed beside the exe (`database::install()`):
  - no state file: the seed is copied in;
  - the same `model.seed_info.id`: nothing changes;
  - a different seed: the state file is renamed `state-<UTC stamp>.duckdb` and kept, the seed copied in, and every `main` table migrated by column name in one transaction, `id64` mapping to `system_id`; a table the seed lacks is copied whole, a column with no place is logged, and `is_known` is re-derived (`sql/rederive_known.sql`).
    Any failure deletes the new file and renames the old one back.
- A file named with `--state` is never replaced: the commander's own `elite_mapping_current.duckdb` is refreshed by `etl/refresh_current.py` alone.
- On arrival the app writes `system_visited`, and `poi_visited` if the system holds a POI; both are idempotent, so a replayed journal event cannot double-count.
  The system the journal places the ship in at startup counts as an arrival (`App::on_position` with `record`), so a jump made while the overlay was closed is recorded once it starts; only that last system is, not the ones flown through while it was closed.
- The app never resolves `system_id` by name: `system_visited`, `poi_visited` and `system_wrong` get `NULL`, and `system_seen` keeps only the `SystemAddress` a hop or `FSDTarget` gives.
  Probing the name bridge takes seconds; the app-state loaders backfill through `common.current.resolve_id64()`.

### One connection, released when idle

- `Database::connection()` builds one in-memory DuckDB connection with the app-state file attached read-write as `cur`; the model mirror is its `cur.model` schema.
- DuckDB lets one process hold a file, so an overlay holding the app-state file forever would lock out every loader and every read of your own flight log.
- `Database::release_if_idle()` closes the connection after `--model-idle` seconds without a query and it is rebuilt in ~17 ms on the next request; the worker checks once a second while its queue is empty.
  The flag governs the app-state file, not the model; the name is stale, the behaviour is not.
- A read-write connection cannot make a read raise on write, so `database::WRITES` names the writing methods and `DbWorker` refuses one in a request not declared a write, naming the method.

### All selection is SQL

- Which rows exist, their order and every word on them (`Mass H`, a POI's class, a sector's mass-code counts and best system) come from the query.
- `Database::top_targets()` returns typed `Row`s; `table::cell_text()` formats (two decimals, `-` below the floor, thousands separators, the `~`) and `table::cell_colour()` colours from raw columns carried alongside (`mass_code`, `star_class`, `row_grp`).
- The app displays and tracks; it does not rank, filter or sum.
- Every distance in light years, on the HUD, in the app window and in log lines, goes through `table::light_years()`: no decimals, digits grouped by the Windows user locale (`LOCALE_STHOUSAND` and `LOCALE_SGROUPING`, read once at startup by `win/locale.rs`).
  Other counts keep `table::thousands()` and its comma, because a locale that groups with `.` would make `0.38` and `1.234` read alike.
- Route rows are the one exception (`App::route_row()`): they come from a computation, and sending the solved path back through SQL would be a round trip to dress up data already in hand.

## Threads and the tick

### One bad tick costs one frame

- The tick is a Windows timer (`TICK_TIMER`, every `KEY_POLL_MS` = 120 ms) set once in `main()`; `SetTimer` keeps firing, so a failing tick cannot cancel the next.
- `wndproc` runs `App::tick()` inside `catch_unwind`; a panic goes to `App::note()` as `tick error: …`, and the panic hook writes the full message to the log.
- The failure guarded against is a permanently frozen HUD that looks like a hang: window up, message loop answering, table stuck on the old sector, and 0.0 s CPU, which is the tell.
- A failure must cost one frame and be said; `src/dbworker.rs` holds the same rule.

### The database runs on its own thread

The message loop runs the tick, the flash timer, the keys and every repaint on one thread, so a query there means no key read and no redraw for its duration (~100–145 ms of SQL against ~10 ms of drawing).
`src/dbworker.rs` moves SQL to a thread named `db`; the UI thread only submits requests and drains answers, both non-blocking.

- `DbWorker` is a transport: one `Ask` variant per public `Database` method, named after it (`Ask::TopTargets { sector, limit: 10, pos }`).
- Which datasets a view needs is a UI decision in `App::read_asks()`; neutrons are re-read only when the ship has moved or nothing is cached.
- `--dump` (`src/dump.rs`) drives `Database` with no window; if that stops working, the boundary has leaked.

Rules, each because the alternative fails:

- **One worker, one FIFO**, so `record_seen` lands before the reads that observe it.
- **Last wins, for unstarted requests under a `key` only.** `DbWorker::submit()` records the newest id per key, the worker skips superseded requests and `App::ask()` drops their continuations, so a quick double jump does not paint the sector you left.
  Writes never carry a key, because a dropped write is a lost find.
- **`Only::FromRecordSeen`** hands an earlier ask's answer to a later one in the same request, so `record_seen` and the `promote_confirmed` depending on it share one request.
- **One thread owns the connection.** `Database` is built on the worker and its `Rc`-based `Phases` makes it unsendable.
  DuckDB accepts a `DETACH` of a database another cursor is reading without complaint (verified), so the guard must be the type system.
  Startup work is asks too: `App::run_startup()` queues the journal catch-up as one write request.
- **Failures travel as values.** `serve()` returns a `Result`, a panic in a request returns as its text, and `App::drain_db()` logs it.
- **A `Phases` per thread**, or a worker phase lands inside the UI's open span; worker lines are tagged `[db]`.

`route::plan()` runs on the UI thread in `App::routed()` because it is CPU, not SQL; its corridor fetch is an ask (`Ask::NeutronCorridor`), and the widening retry is a second request so the common case fetches once.

### The paint does no IO

- `App::paint()` (phases `p_confirmed`, `p_sector`, `p_nearest`, `p_cursor`) only hands rows to each `TargetTable`.
- `Overlay::refresh()` lays out, resizes if the layout changed and invalidates; drawing happens on `WM_PAINT` into an off-screen bitmap blitted in one go, so a refill does not flicker and there are no per-cell objects.
- Queries and `db_connect` are the worker's; the journal and `NavRoute.json` are read in the tick (`journal`, `navroute`).
- The only phase leaving the process is `p_clipboard` inside `p_cursor`: `OpenClipboard` can block on another process, so `clipboard::copy()` retries five times 10 ms apart, then says so in the log.

## The main window

A standard application window beside the HUD, for what does not belong over the game.

- It is an ordinary top-level window, so it has a taskbar button and takes part in Alt+Tab; the HUD stays a topmost tool window that never takes focus.
- It opens without activating, so starting the overlay does not pull Elite out of the foreground.
- It opens against the right edge of its monitor's work area, top-aligned, leaving the left of the screen to the HUD.
- Closing it quits the app, HUD included; minimising it leaves the HUD running.
- Both windows run on the UI thread and share one message loop.
- The tabs are a Win32 tab control; `build.rs` embeds the manifest that selects common controls 6, without which they draw in the Windows 95 style.
- The tabs run Stars, Exobiology, Geology, Aliens, POI, Bodies, Ship, Carrier, Stats, Legend, Settings, Log, and the window opens on Stars, the first.
  Each `*_TAB` constant in `win/tabs/mod.rs` is both the tab's position and the index of its page in `pages`, which is filled by those constants, so reordering the tabs is a change to the constants and `TAB_NAMES` alone.
- Every tab keeps one margin, `GAP` (8 px, scaled for DPI), between its content and the page's edges, and between the band of controls at the top and what lies below it: the Stars tab's dropdown, search box, lists and legend, the text of the Log tab, the Aliens tab's table and legend, the Carrier tab's name field and cards (`carrier::PAD`), the Stats tab's charts (`stats::PAD`) and the Settings pages.
  The tab control's page is light, so a dark backdrop (`MainWindow::backdrop`, painted `TABLE_ROW` through `WM_CTLCOLORSTATIC`) lies under the tabs whose lists do not fill the page, and the margin reads as part of the dark panel.
- A table never paints in the middle of an update, because the row colours come from `MainWindow`, which the update holds borrowed, and the paint would show default colours for a frame.
  Controls are moved with `main_window::place()`, never `MoveWindow` with its repaint flag, which paints at once; the Stars tab's lists are resized between `expected_table::hold()` and `redraw()`; and headings are drawn off-screen and copied in.
- A button that copies is one icon everywhere, two sheets of paper that turn into a green tick for 1.5 seconds (`win/tabs/shared/copy_icon.rs`), and it never carries the word *Copy*.
  A list whose rows name one system has no icon: a click on the row copies it.
- The icon is resource 1 in the executable, so Explorer shows it for the file and the window class loads it for the title bar, taskbar and Alt+Tab.
  It is drawn per size by `assets/icon.py`, simplified below 32 px, because a downscaled 256 px drawing turns to mush at 16.
- No image is fetched from EDSM: its pages and `/img/` assets are behind a Cloudflare browser challenge, and its API returns no image fields.

### The Log tab

- Streams the run log (`--log`) into a read-only edit control, polling the file every 250 ms.
- It opens on the last 512 KB, starting at a line boundary, and appends only complete lines, so a line being written is never shown half-way.
- A shorter file than last read means it was rotated, and the tab follows it from the start.
- It follows the end while the view is scrolled to the bottom; scrolled up, the view and any selection stay put while lines arrive.
- Past 2 M characters it drops the oldest lines down to 1 M, so a long session cannot grow the control without bound.

### The Stars tab

The galaxy's regions drawn as a map, each shaded by how many of one kind of object it is still expected to hold; double-clicking a region opens it as the grid of its sectors, double-clicking a square of that grid opens the 3×3 squares around it with every sector named, and clicking a name lists that sector's likeliest systems.

- The map has three levels:
  - **Galaxy**: every region, shaded by its expected count of the chosen kind, with the selected region's best sectors in the panel at the right.
  - **Region**: one region, zoomed so its sector grid fills the map, each sector column a single colour by its own expected count, with no names.
  - **Sectors**: the 3×3 columns around one column, the HUD mini map's block, large enough to name every sector in them; clicking a name lists that sector's systems in the panel at the right.
    The block is zoomed with one column of margin all round, and only its nine cells are coloured, so the squares around it show the galaxy.
- Double-clicking a region at the galaxy level opens it; at the region level, double-clicking a square opens the sectors level around it, and double-clicking another region outside the open region's grid opens that one.
- At the sectors level, double-clicking a square other than the centre moves the 3×3 block onto it.
- Double-clicking a sector in the galaxy level's list opens its region at the sectors level with the sector picked, as the search box does.
- **Zoom out**, in the map's top left corner, goes up one level: from the sectors to the region, and from the region to the galaxy, where the region stays selected; it is shown only below the galaxy level.
  A right-click anywhere on the map does the same.
  It is owner-drawn in the header palette (`HEADER_BG` fill, `HEADER_TEXT` label, `HEADER_LINE` border).
- The map is a top-down projection on x and z, north (+z) up and east (+x) right; y places nothing.

#### Above the map

- The dropdown picks the kind; the map, its legend, both lists and the confirmed list follow it.
  Its last entry, **Missing from my codex**, is not a kind: see *The POI, Geology and Bodies tabs*.
- The map, its legend and both lists count every prediction, the pool the HUD's sector rows and `REGION` line count, so the two agree.
- The band and the list panel keep the same `GAP` margin from the window's right edge as the dropdown keeps from its left; the panel's legend keeps it too.
- The search box, above the list panel and with the magnifying glass exactly as wide as it, right edges aligned, its text field painted in the dark `TABLE_ROW` like the carrier name field (`MainWindow::colour_edit`), marked by a magnifying glass in `MAP_LABEL` drawn on the map's top band to its left (`vector::magnifier`, `MapView::draw_search_icon`), finds a sector by name, completing as it is typed: the sectors whose name starts with the text, then those that contain it, case-insensitive, at most 200.
  Picking one from the list, or pressing Enter on a typed name, opens the sector's region at the region level and picks the sector there; Enter on a partial name takes the first match.
  The region is the sector's `region_id`, or the `region_map` cell under the centre of its box where it has none.
- The 12,109 names (`sql/sector_names.sql`, every sector but the `crafted` sentinel) are read once, the first time the tab is opened, and matched in memory on the UI thread.
- Nothing is written for what the mouse is over below the galaxy level: a square under the mouse is only tinted, because clicking it lists its sectors in the table.

#### The galaxy level

- Region shapes come from `region_map`, klightspeed's published region grid (MIT): 2,048 x 2,048 cells of about 49 Ly over the galactic plane, the lookup EDDiscovery and EDMC use.
  Frontier publishes no region boundaries, and EDAstro's region maps are pictures without stated coordinates, so neither lines up with a click.
- The texture under the colour is `galaxy_density`: known systems per cell of the same grid at half resolution, log-scaled.
  It shows where commanders have reported systems, which is the galaxy's explored shape, not its real star density.
- A region's shade is the gradient at `sqrt(value / max)`: the core regions run to tens of thousands of expected black holes and the rim to single digits, and a linear scale would leave the rim one colour.
  The legend is marked at its left, middle and right in whole numbers of the kind: 0, a quarter of the maximum (the middle of a square-root scale) and the maximum.
  The gradient runs in ten steps from dark red (fewest) through orange, amber and yellow-green to green (most) (`MAP_GRADIENT` in `theme.rs`).
- A region expecting none of the kind (under `MAP_ZERO`, 0.5, which reads as 0) is left uncoloured, showing the galaxy beneath, and colour fades in over the bottom `MAP_FADE` (15%) of the scale, so the gradient starts from transparent; the legend fades the same way.
- The region totals are `sql/region_expected.sql`, one pass over `system_predicted` joined to its region through the sector name, read at startup and again each time the tab is opened, so they reflect every arrival since.
- Labels are placed highest-value first, and one that would overlap a placed label is skipped, so the crowded core keeps the names that matter.
- The grid is read once at startup; the per-pixel region, density, border and sector-column lookups are cached per window size and level, so hovering and changing the kind only re-shade.
- The map fills its whole area with the galaxy texture at the current zoom; what is zoomed to is fitted to the area below **Zoom out**, left-aligned at the galaxy level and centred below it.
  The list sits in a panel on its right, with no caption: the dropdown already names the kind and the summary row the region.
- Until a region is picked, the list holds the whole galaxy: one row per region, headed `Region`, from the region totals the map is shaded by, ending in a `Galaxy total` summary row (`StarsTab::show_galaxy()`).
  A click on a region row only marks it; a double-click zooms to that region.
- Clicking a region asks `sql/sector_expected.sql` for its top sectors by expected count of the chosen kind.
- The list holds at most the top 20 sectors and ends in a summary row, as the HUD sector table ends in its `REGION` row: the region's bare name and its total for the kind.
  The list is exactly as tall as its rows, never scrolls, and is as wide as the panel; and the colour legend at the panel's bottom, captioned `Expected <kind> per region` or `per square`, centred over its bar, in the dialog font.
- The region's name and its count of sectors (`sector.region_id`, read by `sql/region_expected.sql`) sit centred at the top of the map, outlined in the map's region-label colour: the hovered or selected region at the galaxy level and the zoomed region at the region, sector and square levels (`MapView::caption_region`).
- Under the list sits the confirmed list, always shown on the Stars tab: the panel keeps room for its six rows, so the sector lists shrink before it is pushed off the page.
  It holds the five nearest confirmed finds of the chosen kind, headed `Confirmed <kind>`, each with its distance from the ship in `Ly` (`sql/confirmed_kind.sql`, over `{{CONFIRMED_CTE}}`, the same finds as the HUD's Nearest), and a `Total` row counting every such find of the kind in the list's scope, not only the five shown.
  - The scope follows the zoom: the whole galaxy at the galaxy level, the zoomed region at the region level, and the picked sector at the sectors level.
  - A region holds the finds whose `sector` is filed under it (`sector.region_id`), as `Conf` counts them, so a find in a boundary column filed under a neighbour is that neighbour's.
  - It is asked when the tab opens, when the kind or the scope changes (`StarsTab::check_confirmed()`, after every map click and level change) and on every jump.
  - Clicking a system's row copies its name to the clipboard; the `Total` row copies nothing.
- Both lists fill the panel's width: the first column takes the width the others leave, and the last runs to the border (`expected_table::stretch_first_column`).
  The region level's systems list is the same height, with the legend in the same place.
- The list shows the sector, its expected count of the chosen kind, to one decimal, and `Conf`, its confirmed finds of the kind; both headings follow the dropdown (`win/tabs/shared/expected_table.rs`).
  `Conf` counts `{{CONFIRMED_CTE}}` by `sector` (`CONF_COUNTS` in `database.rs`), the finds the map's dots show and the confirmed list totals, so a region's `Conf` is always its confirmed list's `Total`; the summary row's `Conf` is the region's, or the square's.
- The summary row's figure is the region's total for the kind, the same figure the map is shaded by, not the sum of the sectors shown.
- A sector whose value rounds to 0.0 is left out; if none remains the list is a single `<none>` row with no total.
- Clicking a sector in the list copies its most likely target to the clipboard: the unvisited, unrevealed, not-marked-wrong system with the highest probability of the chosen kind (`sql/sector_best.sql`).
  The log names the system and its chance; a sector with nothing left says so.
  The clicked row flashes white text on bright orange (`FLASH_TEXT` on `TABLE_FLASH`) for 350 ms on a one-shot timer, then settles into the selected colour; the total and `<none>` rows do nothing.

#### The region level

- The grid is the game's sector grid: procedural sectors are 1,280 Ly cubes from the origin x = −49985, z = −24105 (`sql/minimap_density.sql` places the HUD's mini map on the same grid).
  It is drawn the way the HUD's sector mini map draws its 3×3 block, 1 px cell outlines in `MAP_SECTOR_GRID` (the mini map's `CUBE_LAYER`), but over every column the region touches.
- The columns are every 1,280 Ly column holding at least one `region_map` cell of the region (`map::region_columns`), so a column on the boundary is drawn whole although part of it lies in a neighbour.
  The region's own outline is its `region_map` border, in `MAP_SELECTED`; the map is zoomed to the grid plus half a column on every side, and centred.
- `sql/region_sectors.sql` works out the same columns from `region_map` and returns every named procedural sector in them, whatever region the sector itself is filed under, with its predictions, its known systems from `sector_known` and its expected count of every kind, over the pool the galaxy level counts.
  On a copy of the app-state file region 29, the largest, has 648 such sectors in 224 columns.
- A column is a stack of sectors, one per 1,280 Ly layer of y: of the 3,231 columns with a named sector, 1,041 hold 2, 1,626 hold 4 and 471 hold 6.
- The region level names nothing on the map.
  A single click on a square lists its sectors in the panel, each with its expected count of the kind, sorted as the galaxy level's list is, and a `Square total` row; the square is outlined in `MAP_SELECTED`.
  Clicking a sector there copies its best target and double-clicking it opens the sectors level on it, as in the galaxy level's list.
- At the sectors level a cell lists every sector in its column, one name per line, top layer first, as a mini map cell does.
  - All nine cells share one line height: the cell's height over the most sectors any of them holds, between three quarters of the small font and 160% of it.
  - A name too wide for the cell is cut with an ellipsis; where the lines still do not fit, the last line reads `+k more`, or the picked sector when it is one of them, and clicking it steps through the rest.
  - Only the nine cells are outlined, and drawing is clipped to the map, so the rest of the region's grid does not run under the panel.
- Names are drawn in `MAP_SECTOR_NAME` with a 1 px black edge on four sides (`MAP_SECTOR_EDGE`, the HUD's `TEXT_EDGE`), so they read on every shade.
- Clicking a name picks that sector: its name turns `MAP_SELECTED`, with nothing behind it, and its column is outlined 2 px in `MAP_SELECTED`, which the region level shows too.
- A sector picked from the search box or the galaxy level's list opens the sectors level on its column once the region's sectors have loaded.
- The grid is shaded on the galaxy's scale, not the region's: `max` is the largest column total anywhere in the galaxy for the kind and pool (the second statement of `sql/region_sectors.sql`), so most columns are dark and the busiest columns of the core are green.
  - A column's value is the sum of its sectors' expected counts of the kind, coloured at `sqrt(value / max)` as at the galaxy level.
  - Each square is one colour at `MAP_SECTOR_ALPHA` (60%) over the galaxy texture, so the galaxy shows through it.
  - Colour starts at `MAP_SECTOR_ZERO` (0.05) rather than `MAP_ZERO`, because a column holds a small share of a region's total; the legend says `per square`.
- Clicking a sector copies its most likely target, as a click in the galaxy level's list does, and lists its systems at the right.
- The list is the sector's 20 likeliest predictions of the chosen kind, `sql/sector_systems.sql`, from the same pool and with the same exclusions as `sql/sector_best.sql`: unvisited, unrevealed and not marked wrong.
  - It shows the system, its mass code, parsed from the name (`PROCEDURAL`) and shown in capitals as everywhere else, and its chance of the kind.
  - Its last row is the sector's summary: its name with how many predictions it holds, and their summed chance, the sector's expected number of the kind.
  - A system with no chance of the kind is left out, so a sector with none reads `<none predicted>`.
  - Changing the kind lists the picked sector again.
- Clicking a system copies it to the clipboard.
- A hand-authored sector has no grid cell; picked with the search box, its box is its centre plus and minus its recorded radius, which overstates most of them, outlined and named in `MAP_SELECTED` (`sql/sector_find.sql` turns both kinds of box into map cells).
  Systems named under a hand-authored sector are not in the columns they lie in, as in the HUD's sector table.

#### At both levels

- Every confirmed find of the chosen kind (`GLOSSARY.md`) is a 3 px light grey dot (`MAP_CONFIRMED`) with a 1 px `MAP_SPACE` rim, so it reads on every shade of the gradient; `sql/map_confirmed.sql` reads `{{CONFIRMED_CTE}}`, the same pool as the confirmed list, `Conf` and the HUD's Nearest, and leaves out the finds with no position (about a tenth).
  The finds are read at startup and again each time the tab is opened, so a find made in flight appears on the next visit.
  The dots sit under the region labels and the sector grid.
- Below the galaxy level the deep-space stations are drawn as on the HUD mini map (see *The sector mini map*), on every tab with a map, over the parked carriers and under the names (`Canvas::draw_landmarks`).
- Below the galaxy level the reliably parked fleet carriers are drawn as on the HUD mini map (see *The sector mini map*), as tall as the small font's line, over the grid and under the names (`Canvas::draw_landmarks`).
  The region level draws every one on the visible map, neighbouring regions included, and the sectors level those in its nine cells.
  The galaxy level draws none of them.
  Each has a 1 px `MAP_SPACE` rim, because the icon's amber is lost on the gradient's oranges; every rim is drawn before any icon, so a cluster's rims do not cut into its icons.
- Nearest's carriers are drawn over them in `NEAREST_CARRIER`, as on the HUD mini map, on every tab with a map and at every level, the galaxy included: they are at most three.
- The ship is on every map at every level, on all the tabs that draw one: the HUD mini map's pulsing cyan dot (`MINIMAP_SHIP`, `pulse_radius()`), over everything else, and absent while the current system is off the part of the map shown.
  - `Canvas::paint` keeps the few pixels under the dot, and `SHIP_TIMER` (`MINIMAP_SHIP_STEP_MS`, 80 ms) redraws that patch alone (`Canvas::step_pulse`), because shading the whole map again for each step would cost far more.
  - Only the visible tab's map pulses, and none does while the window is minimised.
- Every page window sits above the tab control in z-order, and the controls above the map: a sibling below a `WS_CLIPSIBLINGS` window it overlaps is painted over, and the map was invisible until the tab control was moved to the bottom.

#### The lists

- Both lists are ListViews styled as Elite's HUD: orange text on near-black rows striped with dark amber, the header in Elite's tab-bar palette, and a total row brighter.
  The colours are `TABLE_*` and `HEADER_*` in `theme.rs`, drawn through ListView and header custom draw.
- Clicking a heading of the sector list sorts by that column, numbers descending and the name ascending; the total row stays at the bottom whatever the sort.
- A fill turns redraw off: refilling a visible list with redraw on repaints after every cell and costs about 300 ms of the UI thread.
- A click highlights a row in solid orange; the list's own selection is refused, because the dark theme paints selection in its blue over any custom colour.
- The row under the mouse is drawn white on a lighter brown (`TABLE_HOVER_TEXT` on `TABLE_HOVER`) by every table's custom draw (`colour_row`), which clears the item's hot state so the dark theme's own near-black hover is never painted.

### The Exobiology tab

What is left to find of the galaxy's biology, region by region: the Stars tab's galaxy, coloured by what the commander's codex lacks.

- The page (`win/tabs/exobiology.rs`) draws on the same `win/tabs/shared/canvas.rs` as the Stars tab and has two levels, the galaxy and one region; there is no sector level.
  Clicking a region selects it, double-clicking it or its row in the list opens it, and Zoom out or a right-click goes back.
- An open region shows the reliably parked fleet carriers, as the Stars tab's region level does.
- **Without the checkbox** a region's colour counts the species Canonn has a report of there and the commander has not logged there.
  A species with one colour logged counts as logged.
- **With `Show variants never reported`** the colour counts the variants that should grow in the region and that nobody has reported there, at both levels.
  It counts variants because nearly every species that can grow in a region is already on record there.
- The scale runs from the lowest count above zero to the highest, not from zero: every region lacks dozens of species, so a scale from zero would draw them all alike.
  A region with nothing left has no colour.
- **The line at the top right** says what the commander's unsold data is worth (*Unsold data*).
- The list on the right follows the level:

  | showing | list | second column |
  | ------- | ---- | ------------- |
  | no region selected | every region, most left first | its count |
  | a region selected | the species not logged | distinct variants reported in the region |
  | a region open | the variants not logged, most reported first | none |
  | the checkbox set, a region selected or open | the variants never reported | bodies expected to hold it |

- The title over the map names the region and its count; with a region open it counts both species and variants not logged, since the colour counts the one and the list the other.
- Clicking a variant opens a note at the map's bottom left saying what to look for (`exobio_codex::advice`): the star the planet orbits or the material it must have, whichever decides that species' colour, then the planets and temperatures most reports come from.
- **The rows** come from `exobio_region_variant` and `exobio_variant` (mirrored), and what is logged from the journals, as on the Geology tab; `sql/exobio_codex.sql` joins the two.
  They are read again each time the tab is opened.

#### Unsold data

`unsold::read` folds every journal into what is still unsold, and prices it.
The app reads it at start, and again after a scan, a sample, a codex entry, a sale or a death, for the Exobiology tab's line and the unsold pane.
It keeps one `Lot` for each type: how many there are and what they pay.

- **Exploration** is each scanned star and planet, and each mapped one, priced by the community's formula: a base by type and mass, times 2.6 for a first discovery, with the first-mapped, efficiency and Odyssey mapping bonuses.
  A sale takes every body of the systems it names; mapping one of them later owes only the difference.
- **The sum says "at least"**, because the game also pays about a third of the scan price for a body the discovery scanner found and nobody scanned, and no journal event prices those.
  Over 210 sales on record it came to 89% of what the game paid.
- **Biology** is each finished sample at the price in `exobio_species`, times 5 on a body nobody had set foot on.
  Of 293 sold samples whose body was known, 289 got the bonus this rule gives.
- **Geology** pays only through a codex voucher, so it counts the geology `CodexEntry` events that hold a `VoucherAmount`, at that amount; one without it pays nothing.
  A `RedeemVoucher` of type `codex` pays them all, and a fleet carrier keeps 25% of it.
  Biology vouchers are left out: the game pays for some whose amount the journal never states.
- **Losses**: a voucher outlives a death; any `Died` loses the samples, and a `Resurrect` whose option is not `recover`, `rejoin` or `handin` means the ship was lost, which loses the scans.

### The Aliens tab

Every Guardian and Thargoid site the Canonn codex records, on the galaxy map, coloured by type of site.

- The page (`win/tabs/aliens.rs`) draws on the same `win/tabs/shared/canvas.rs` as the Stars tab and has three levels.
  Every level plots every site on the visible map; the table and the legend's counts follow what is zoomed to:

  | level | table | second column |
  |---|---|---|
  | galaxy | every region with a site, most first, and a total | its sites |
  | region | every sector of the region with a site, most first, and a total | its sites |
  | sector | the sites, nearest the ship first, each with its type's mark | its distance in `Ly` |

- Double-clicking a region or its row opens it; at the region level double-clicking a square or a sector's row opens the sector.
  Zoom out or a right-click goes up one level.
- Only the 1,280 Ly squares of the sector grid that hold a site are outlined, because only those can be opened.
  The square under the mouse, or of the sector row clicked, is outlined in `MAP_SELECTED`.
  A square opened on the map lists the sites of every sector stacked in it; a sector opened from the table lists its own.
- **A site** is one type of place on one body: the codex reports parts, 27 kinds of them, and a spire site alone reports 11 kinds.
  `alien::types_of` names the type from the parts on the body, 1,226 sites from 3,589 kinds and bodies:

  | type | a body with |
  |---|---|
  | Guardian structure (blueprints) | a Data Terminal, where blueprints unlock, or a Pylon |
  | Guardian ruins (materials) | a Relic Tower, a source of Guardian materials, a Codex or a Sentinel, and neither of those |
  | Guardian beacon | a Beacon |
  | Thargoid structure | a Device, Uplink Device, Pod or Scavengers |
  | Thargoid spire site | a Spire, Coral, Barnacle Matrix, Mega Barnacles, Banshees or Toughened Spear Roots |
  | Thargoid barnacles | a Common or Large Barnacle, or Barnacle Barbs with no other Thargoid part |
  | Thargoid shipwreck | an Interceptor or Scout Shipwreck |
  | Thargoid caustic generator | a Caustic Generator |

  A kind the rules do not know stops the program, and a test, rather than going unplotted.
- **Marks** (`theme::SITE_MARKS`, `win/tabs/shared/marks.rs`): shape and colour both tell the type, squares for Guardian sites, diamonds for Thargoid ones and circles for wrecks and generators, with a `MAP_SPACE` rim.
  Eight colours alone cannot all be told apart by a colour-blind reader; within one shape every pair can.
  The commonest type is drawn first, so the rare ones lie on top, and the types of one system stand side by side.
- The legend at the panel's bottom names every type with its count at the level shown.
- Clicking a site's row, or its mark, copies its system, rings the mark and opens a note at the map's bottom left: the type, the body, the number of codex reports and the date of the last, because Thargoid sites come and go and an old last report is a site that may be gone, then the parts reported.
  Clicking a mark again steps through the sites under it.
- A body whose name does not start with its system's is listed by the system, the name that can be plotted.
- The reliably parked fleet carriers are drawn under the sites below the galaxy level, as on the Stars tab.
- `assets/alien_sites.csv` is written once by `overlay/alien_sites.py` from the Canonn codex the model stages (`staging.canonn_codex_event`), one row per kind and body, and refuses to overwrite itself; delete it and rerun after an ETL refresh to take newer reports.
  A site's coordinates are the median of its reports.
- A site's region is its `region_map` cell and its sector the grid cell its position falls in (`names::sector_at`), named by `sql/sector_cells.sql`, read once when the tab is first opened.
  A site in a hand-authored sector is therefore counted in the procedural one around it, as on the Stars tab.
- The codex is used rather than the model's `system_poi`, which keeps one point of interest per system: it holds 207 systems with a Relic Tower where the codex has 352.

### The POI, Geology and Bodies tabs

What the commander's codex lacks, region by region, and where to find it.

- One page (`win/tabs/shared/codex_page.rs`) serves four catalogues (`codex_map::Catalogue`): the three tabs, and the Stars tab's dropdown entry **Missing from my codex**, which replaces that tab's map, lists and search box while it is picked.

  | Where | Codex category | Levels |
  | --- | --- | --- |
  | POI | Phenomena, and the Galactic Exploration Catalog's sights | galaxy, region, sector |
  | Geology | Geology | galaxy, region |
  | Bodies | Planets | galaxy, region |
  | Stars, `Missing from my codex` | Stars | galaxy, region |

- **Missing** means not logged in that region, because the codex records an entry once per galactic region.
  `Only types never logged anywhere` narrows every level to the types with no entry in any region.
- **Logged** comes from the game journals: every `CodexEntry` event in every `Journal.*.log`, keyed on its `Name` token (`$Codex_Ent_DAB_Type_Name;` becomes `codex_ent_dab_type`) and the region id in its `Region` token.
  `journal::read_codex` runs on the `db` thread and caches each file's events by modification time, so only the live journal is read again; it reads only what is still on disk, so an entry logged in a deleted journal shows as not logged.
- **The types** come from `codex_sighting`, EDSM's codex reports reduced per entry, region and sector (`etl/codex_sighting/`), the only source covering stars and planets.
  It is a floor: the game publishes no list of what each region holds, so a type nobody has reported to EDSM in a region is missing here.
  The Thargoid ships in the Phenomena category are on no tab, because a ship has no site to fly to.
- **The marks** are one system per type and sector from `codex_sighting`; the POI tab adds every system `system_poi` places a phenomenon in (`sql/codex_sites_cte.sql`).
  So a star, planet or geology mark is an example, and a nearer one in the same sector can go unmarked.
- **At the galaxy level** each region is coloured by how many types it lacks, from the lowest count above zero to the highest, and the list gives the counts.
  Clicking a region lists its missing types; double-clicking it or its row opens it.
- **At the region level** the map marks every reported spot of every missing type, by group, and the list has one row per type with the distance to its nearest report.
  - The groups are `Catalogue::groups()`, and shape and colour both tell them apart (`theme::SITE_MARKS`, `win/tabs/shared/marks.rs`); the legend counts the types missing in each.
  - Marks of one group that would land on the same few pixels are drawn once, and the group with the most marks is drawn first, so a rare one is never hidden.
  - Clicking a type copies its nearest system, leaves only its marks on the map and opens a note; clicking it again brings the others back.
  - Clicking a mark copies its system and opens a note naming what is reported there.
  - With nothing left the list reads `<all N logged>`, and with no reports `<none reported in this region>`.
- **At the sector level**, on the POI tab alone, double-clicking an outlined square lists its systems, nearest first.
- **Catalog sights** are the Galactic Exploration Catalog's places, a group of their own.
  They are no codex type, so the counts of missing types leave them out, and one goes once its system is visited.
- The reliably parked fleet carriers are drawn below the galaxy level, under the marks.
- The page is re-read when its tab is opened and when the ship moves to another system while it is shown.

#### Green gas giants

- The Bodies tab's dropdown swaps the missing planet types for the green gas giants this commander has not visited, the same pool as the HUD's Nearest table: `{{GGG_CTE}}` (`sql/ggg_cte.sql`), read by `sql/ggg_nearest.sql` and `sql/green_giants.sql`.
  - **Reported**: a system with a green gas giant in the Canonn codex sightings or the `ggg` points of interest.
  - **Predicted**: a system with a `system_green_giant` row, the model's call from a scanned temperature, that no report names.
- Every system is marked at both levels, a `GREEN_GAS_GIANT` square with a `MAP_SPACE` rim, filled when reported and hollow when predicted, the hollow ones drawn first (`codex_page::green_dot`).
  Nothing is shaded, and the legend is a key instead of a gradient.
- The list holds every system in the selected region, or in the galaxy with none selected, nearest first, predicted ones with a leading `~`, and a `Total`.

### The Ship tab

The ship being flown: its name, jump range, mass, fuel, cargo, value and rebuy, and under them every module by hardpoints, utility mounts, core and optional internals, each with an icon, its size and rating, its name, and its engineering (`loadout.rs`, `win/tabs/ship.rs`).

- It shows the journal's latest `Loadout` event, which the game writes on boarding, on a swap and after a refit.
  A module switched on or off since then still shows its old state.
  Health is not shown, because damage and repairs write no new `Loadout`.
- Only what works is listed: an item starting `int_` or `hpt_`, the bulkheads and the cargo hatch.
  Paint, decals, ship kits, bobbleheads and voices are left out, of the list and of the link.
- The journal names modules by symbol, so their names, sizes and ratings come from `assets/modules.csv` and `assets/ships.csv` (EDCD's FDevIDs), and engineering names from `assets/blueprints.csv` (coriolis-data), all compiled in and pulled by `overlay/modules.py`.
  Run it again when the game gains a module or a ship; until then a new one shows its symbol, spaced into words, and the plain module icon.
- `loadout::PARTS` gives each kind of module its icon by the start of its symbol, in order, because one symbol can start another (`hpt_pulselaserburst`, `hpt_pulselaser`).
  A test fails when a module of `modules.csv` has no icon.
- The icons (`win/module_icon.rs`) are our own drawings, simplified from the look of the game's outfitting pictures: steel for the part, one colour for what it does.
  A limpet controller is the drone with its task beside it, and a scanner the emitter with its target, so the families read alike.
- The groups keep their order and fill one to three columns, as even in height as that order allows.
- The game's engineer icon, a hex nut with a ring in it, at the right of a module opens the list of engineers who take it to grade 5, nearest first: each one's name, system, workshop and distance, and an icon that copies the system's name.
  - The list opens under its module and pushes down only what is below it in that column: the groups are dealt to the columns by their closed heights, so nothing jumps to another column.
  - Several lists can be open at once; they close when the ship changes.
  - The distances follow the commander's position.
  - The engineers are `assets/engineers.csv` (`engineers::workshops()`), compiled in and changed only when Frontier moves an engineer, so `overlay/engineers.py` pulls it once and refuses to overwrite it.
    The engineers and their market ids come from EDCD's `FDevIDs/engineers.csv`, the grade-5 engineers per module from EDCD's `coriolis-data` blueprints, and each workshop's system, coordinates and name from Spansh by market id.
  - Its modules carry the engineers' names, and `loadout::GRADED` says by symbol which of its modules a fitted one is.
    A test fails when the two lists name different modules.
  - A module without the icon has no engineer at grade 5: Guardian modules, tanks, racks and hangars, and the shield cell bank, whose engineering stops at grade 4.
- **Open in EDSY** and the copy icon beside it hand the build to the ship planner: the event without its decoration, compressed with gzip, as URL-safe base64 behind `https://edsy.org/#/I=`.
  The build stands after the `#`, which a browser never sends to the site; the link carries the ship's name and ident, but no commander name.
- A link runs to 3,000 characters and more, past what Windows passes to a browser, so *Open* writes a one-line page to the temporary folder that forwards to it, and opens that.
- EDSY reports what it does not know, such as a blueprint newer than its data, and loads the rest.

### The Carrier tab

Where the fleet carrier is, where it is going, the next system to send it to, and the Tritium to fill it with.
It is no table but a card (`win/tabs/carrier.rs`), painted on the window's dark background: one section per subject under an orange heading, each a column of labelled fields, and the copy icon at the right edge of every system's line, which puts it on the clipboard.
The two Tritium stations' System lines also have a **Plot** button left of the copy icon, which makes that system the carrier's destination as **Plot carrier route** does, and flashes.
Every section's system line carries two more columns, headed DISTANCE and TRITIUM on the section's heading line, so they line up down the whole card: each column is right-aligned and as wide as its widest value or heading, and starts past the widest system name on the card.
TRITIUM is a bare tonnage (`30 t`), red (`Role::Hot`) when the tank cannot cover it, and `unknown` until carrier management has logged a `CarrierStats`.
Each Tritium station line has back and forward arrows left of **Plot** that step through the three stations Spansh returned (`STATIONS`), wrapping at either end; the heading says which one is shown (`2 of 3`), and a new search starts both lists again at the first.
Above the card, a text box and **Plot carrier route**: paste any system name and press it to make that system the carrier's destination.
Beside them, **To Shinrarta** and **To Colonia** make Shinrarta Dezhra or Colonia the destination.
These buttons are drawn like **Zoom out** and flash white text on bright orange (`FLASH_TEXT` on `TABLE_FLASH`) while pressed and for 350 ms after a click, on a one-shot timer, so a click can be seen.

| section | system line: DISTANCE, TRITIUM | other fields |
|---|---|---|
| Carrier | Location (Copy): from the ship, the Tritium in the tank (the latest reading less the jumps since) | name and callsign, the position's error when estimated, the jump Status, and the Tank reading those jumps are taken from |
| Destination | the System set by a carrier button or **Plot carrier route** (Copy): from the carrier, the Tritium for the whole planned route | its Position when only estimated, the Jumps of the planned route with their total length |
| Next jump | the known System no more than 500 Ly from the carrier that ends closest to the destination (`sql/carrier_next.sql`, Copy): the jump's length, its Tritium | the distance left Then |
| Tritium, cheapest | the three cheapest stations selling it within 250 Ly of the carrier, asked of Spansh, one at a time: System (Plot, Copy): from the carrier, the Tritium the carrier burns to get there | Station and its type, Price with the stock and the price's age |
| Tritium, 1,000 t or more | the three nearest stations holding at least 1,000 t (`BULK_SUPPLY`), at any distance | the same fields |

- `journal::read_carrier` reads the newest journals backwards, at most 60 files, for the carrier's `CarrierLocation`s, `CarrierStats`, `CarrierDepositFuel`, `CarrierJumpRequest` and `CarrierJumpCancelled`.
- **The Tritium in the tank** is the latest reading, `FuelLevel` from `CarrierStats` or `Total` from `CarrierDepositFuel`, less the estimated Tritium of every jump that locked down after it (`journal::burned_since`).
  - The game burns a jump's Tritium at lockdown, before departure: in the commander's journals a `CarrierStats` 3 s after the request still holds the old level and one 2 min 17 s before departure already holds the new one.
    A jump counts from 3 minutes before its `DepartureTime` (`CARRIER_LOCKDOWN_S`), so a reading taken after that already includes it, and a cancelled jump never counts.
  - Each jump runs from the latest `CarrierLocation` before its request to the requested system, placed like the carrier's own position below, the boxel centre included, and is charged with `journal::route_tritium`.
  - The Carrier row then says what was read, when, and how much the jumps since took; opening carrier management logs a new `CarrierStats` and replaces the estimate.
- The jump state, `journal::carrier_phase`, the same text on this tab and on the HUD's carrier line:
  - **jumping to X in m:ss** while the latest request has no later arrival and no later cancel, counting down to its `DepartureTime`; a `CarrierLocation` at the old system written by a login during the countdown is not an arrival;
  - **cooling down, ready in about m:ss** for 5 minutes after the arrival (`CARRIER_COOLDOWN_S`), an estimate, because the game logs no cooldown;
  - **ready to jump** otherwise.
  - A departure more than a minute past with no arrival logged, the commander offline, is taken as an arrival a minute after departure.
- The journal gives the carrier's system but not its coordinates.
  They come from the commander's own `FSDJump`, `CarrierJump` or `Location` there, newest first, and otherwise from the overlay's data (`sql/system_pos.sql`): `system_seen`, a plot-only system of `system_predicted` by id64 or name, or a station's system.
  A carrier sent to a system the Carrier tab suggested is always found, since the suggestions come from the same tables.
- A system nobody has reported, one the commander has not visited either, has no coordinates anywhere: Spansh and EDSM both answer "not found".
  Its position is then the centre of the boxel its id64 encodes (`names::boxel_centre`), at most half the boxel's diagonal out: 69 Ly for a `d` system, 139 Ly for an `e`.
  The Next jump is then searched within 500 Ly less that error, so a suggested hop cannot exceed the carrier's range from wherever in the boxel the carrier really is, and the Carrier row says the position is estimated and by how much.
- The landing candidates are the systems the overlay holds exact coordinates for: the plot-only systems of `system_predicted`, every listed non-carrier station's system, and `system_seen`, plus the destination itself, which ends the route once it is within range.
  A boxel-predicted destination has only its boxel's centre, so the last jump to it is approximate.
- Tritium per jump is `5 + distance / 8 x (1 + (used space + Tritium in the tank) / 25,000)`, rounded (`journal::carrier_tritium`), where used space is `TotalCapacity - FreeSpace` from `CarrierStats`.
  - A Tritium station's trip is the straight line from the carrier split into the fewest equal jumps of at most 500 Ly (`carrier::trip_tritium`), the tank shrinking jump by jump; real jumps land on systems, so it is a slight underestimate.
  It reproduces the three carrier jumps in the commander's journals to the ton: 30, 28 and 99 t.
- **The planned route** is the next-jump pick repeated from each stop at the full 500 Ly until the destination is reached (`Database::carrier_path`, at most `CARRIER_PATH_HOPS`, 100); the Jumps are its stops counted, "at least" when the cap or a stop with no closer system cuts it short.
  The route's Tritium (`journal::route_tritium`) charges each jump with the tank as the jumps before it left it, turns red when the tank cannot cover it, and is unknown until carrier management has logged a `CarrierStats`, whose used space it needs.
- **The destination's coordinates**, in order:
  - EDSM's (`api-v1/system?showCoordinates=1`, `lookup::Locate`, on its own thread, asked whenever the destination changes; the view is re-read when it answers);
  - the overlay's own data, as for any target (`sql/carrier_next.sql`): `system_predicted`, `system_seen`, a station's system, so a confirmed find seen on a route plot is placed exactly although EDSM has never heard of it;
  - otherwise the centre of the boxel its procedural name encodes (`names::name_centre`): the sector's grid cell from `sector.sector_id`, and the boxel from the letters and leading number read as one base-128 position, `AB-C d1-23` giving `A + 26B + 676C + 17,576 x 1`.
    Checked against 35,245 plot-only systems with exact coordinates, every one lies inside its boxel; the Destination says the position is estimated and by how much, up to 1,108 Ly for an `h` system.
  - A hand-named system nobody has reported has none of these, and the Destination says it has no coordinates.
- The destination is kept in app-state `carrier_destination`, one row per callsign, and read back at startup, newest first.
- Re-read when the tab is opened, when a carrier button is pressed and when the journal writes a carrier event; the countdown is re-rendered every second it changes.
- Tritium comes from Spansh's station search (`src/market.rs`), on its own thread so a slow answer never touches the HUD or the database; it searches around the carrier, asked again only when the carrier's position changes, and a burst of moves collapses to one request for the latest position, which asks both searches in turn.
  Distance is measured from the carrier, which is where the Tritium is loaded.
  - The bulk row is for filling a carrier or a long trip: the cheapest row is often a settlement holding 10 t, and a price is no use without the stock behind it.
  - Only markets updated in the last 30 days count: unfiltered, the cheapest Tritium near Sol is a 2020 price.
  - Stations only, by station type: fleet carriers are left out.
    Carriers sell Tritium at a few thousand credits and stations at tens of thousands, often from a settlement holding 10 t, so the price shown is a station price.
  - Ties on price go to the nearest seller, and ties on distance in the bulk search to the cheaper.
  - Inara is not used: its `robots.txt` disallows the `formbrief=` query its commodity search runs on, and it offers no market API.
- `src/market.rs`, `src/carriers.rs` and `src/lookup.rs` (the jump target's bodies, and a carrier destination's coordinates) are the only parts of the overlay that touch the network.

### The Stats tab

Two line charts, one above the other, painted with GDI (`win/tabs/stats.rs`): finds visited per day, and finds per day (`GLOSSARY.md`: a find counts whoever scanned it and whether or not it was visited).

- One line per kind in `kinds.rs` order, each in its own colour (`STATS_KIND` in `theme.rs`, the first seven categorical slots of the validated dark palette, checked against the map's `MAP_SPACE` background); a kind keeps its colour in both charts and on every day.
- A legend above each chart names every kind with its total over the days shown; it is always there because colour alone never identifies a line.
- Visited (`sql/stats_visited.sql`) is a `system_visited` row joined to `system_confirmed` by name and counted on the UTC day of `first_visited_utc`, so a revisit counts once, on the first day.
  Rows migrated from `visited.json` have no time and are left out.
- Finds (`sql/stats_confirmed.sql`) counts `system_confirmed` on its `found_date`, the day Elite revealed the arrival class; rows with no `found_date` are left out.
- Only days holding at least one counted row are on the x axis, evenly spaced, so a week away from the game is not a flat stretch; the axis labels are thinned to fit and read `MM-DD`.
- The y axis is logarithmic, plotting `log10(n + 1)` with gridlines at 0, 1, 10, 100 and 1,000 up to the decade above the largest count: neutron stars run to hundreds a day while black holes and Wolf-Rayets stay in single figures, and on a linear axis every rare kind would lie flat on zero.
- A kind with no count on a day sits on the zero line there; a marker is drawn only on a day it has a count, and a kind with no count on any day draws no line.
- Hovering a chart puts a crosshair on the nearest day and a tooltip naming the date, each kind's count that day and the total.
- Both charts are re-read whenever the tab is opened.

### The Legend tab

One scrolling sheet of every icon the HUD and the maps draw, each with what it means under it, in sections: bodies, atmospheres, stars, the system line, exobiology, travel, and each map's marks (`win/tabs/legend.rs`).

- It is compiled in and drawn by the same functions and colours as the HUD, never kept as a picture, so it cannot show an icon the HUD no longer draws and is sharp at any DPI.
- `sections()` is the catalogue: **a new icon goes in there in the same change**.
  Its tests fail when an entry draws nothing, when two entries of a section look alike, or when a star shape is missing; the genera and the map marks are read from their own lists.
- An atmosphere has its own section instead of an entry per planet type, because its halo means the same round any disc.
- The sheet is drawn once per width and DPI and then only copied while scrolling (`win/tabs/shared/sheet.rs`, which the Ship tab uses too).

### The Settings tab

Everything a player chooses about the HUD, each saved as a `setting` row the moment it changes and applied at once, without a restart (`prefs.rs`, `App::apply_prefs()`).

The tab holds a second row of tabs, one page each:

- **General**: the switches, HUD size and opacity, the DSS value from which a body is listed on the system map, the FSS bar width, and the prediction summary of visited systems.
- **Keybinds**: one line per action, its description beside a standard push button naming its key.
- **Placement**: two sliders and a **Default** button per HUD (see *Placing the HUDs*).
- **Mini Map**: one box per kind drawn on the galaxy map's mini map.
- **Tour**: one box per destination the `SHIFT+T` tour takes, and under them a paragraph saying what the tour is and how it is followed (`TOUR_HELP`).
- **Publish**: the two publishing switches, the EDSM commander name and API key, a paragraph saying what each sends (`PUBLISH_HELP`), and the result of the latest upload.

| control | `setting` row | default |
| --- | --- | --- |
| Play sounds | `hud.sound` | on |
| Drive the VKB throttle lights | `hud.lights` | on |
| Global navigation keys (the keyboard hook) | `hud.hotkeys` | on |
| Show the HUD when Elite is not in front | `hud.always_visible` | off |
| HUD size, 70–175% of the game-fitted size | `hud.size_pct` | 100 |
| HUD opacity, 50–100% | `hud.opacity_pct` | 85 |
| List bodies worth mapping from, 250k–10M credits of DSS value | `hud.dss_min_kcr`, in thousands of credits | 1000 (1M) |
| Travel line width, 30–100% of the screen's width in steps of 10 | `hud.route_width_pct` | 50 |
| FSS bar width, a slider from 40.0% to 100.0% of the game's height | `hud.fss_width_permille` | 686 |
| Placement, two sliders per HUD | `hud.place.<place>` = `x,y`, or `default` | each pane's own corner or edge |
| Dots on the galaxy map's mini map, one box per kind in `kinds::KINDS` | `hud.map_kind.<key>`, the kind's `system_confirmed.kind` key (`hud.map_kind.WR`) | on |
| Destinations in the tour, one box per kind in `kinds::KINDS` and `kinds::SIGHTED` and one for points of interest (`prefs::tour_key()`) | `hud.tour_kind.<key>` (`hud.tour_kind.BH`, `hud.tour_kind.POI`) | on, but neutrons and white dwarfs |
| Publish the systems I discovered to EDSM when I sell their data | `publish.edsm` | off |
| Publish every neutron star I scan to Spansh | `publish.eddn_neutrons` | off |
| EDSM commander name, EDSM API key, saved when the box loses focus | `publish.edsm_commander`, `publish.edsm_api_key` | empty |

- A row that does not parse, or a size, opacity or DSS threshold not among the choices, keeps its default and is logged.
- They are not flags: one place to change them, and the state file carries them to the next start.

### Placing the HUDs

**The HUD never takes the mouse.**
Every pane is `WS_EX_TRANSPARENT`, so a click on it lands in the game, and a pane moves only from the Settings tab's Placement page.

- The page has a row for each pane that has a place of its own (`hud::MOVABLE`): *Left to right*, *Top to bottom* and **Default**.
  Nearest and the Plan pane share a row, the mini map follows the sector pane, and the FSS bars and the route popup have none.
- A slider runs from one edge of the screen to the other in `SHARE_MAX` (1000) steps, measured over the room the pane leaves (`Overlay::point_at()`), so its ends put the pane flush with the edges and its middle centres it.
- The pane moves with the slider and shows while it moves and for `SLIDER_LINGER` (1 s) after, on any game screen and without the game, as the FSS bars do.
  One with nothing to show at that moment shows its title instead (`Overlay::show_sample()`), so a planet's pane can be placed from anywhere.
- What is saved, when the slider is let go, is the point the pane keeps when it resizes (`prefs::set_place()`): its centre's x and its top for a centred pane, its right and top for Nearest, the carrier pane and the clock, its left and bottom for the sector table, its left and middle for the terrain and unsold panes.
- **Default** saves the word `default` (`prefs::clear_place()`), so the pane follows its own default again when the screen or HUD size changes.
- `Overlay::fit()` keeps every pane wholly on the primary screen, whatever its point and size.
- A saved place off the primary screen is ignored, so a change of screen cannot strand a pane out of sight.
- The sliders are set from where the panes are each time the page opens (`UiAsk::HudPlaces`), because a pane's size decides its range.

### Publishing

Nothing leaves the machine until a Publish box is ticked, and then only what that box names (`publish.rs`, on its own thread like the Tritium search, so a slow server never touches the HUD).

- **EDSM, on each sale.**
  A `MultiSellExplorationData` or `SellExplorationData` names the systems sold; the overlay reads the journals newest first, at most 400 files, until it has every one of them arriving, and keeps only the systems whose arrival star, the `Scan` with `DistanceFromArrivalLS` 0, had `WasDiscovered` false.
  - It sends those systems' `FSDJump`, `Location`, `CarrierJump`, `FSSDiscoveryScan`, `FSSAllBodiesFound`, `Scan` and `SAAScanComplete`, oldest first, so EDSM's flight log holds those systems and nothing of the route between them.
  - Each event carries the fields EDSM cannot read from the event itself, as EDMarketConnector and EDDiscovery send them: `_systemName`, `_systemAddress`, `_systemCoordinates`, `_stationName`, `_shipId`.
  - The upload is a form POST to `api-journal-v1` with the commander name and API key, at most 100 events per POST and one game version per POST; EDSM's discard list (`api-journal-v1/discard`, without `Docked`) is fetched once and its events are never sent.
  - A reply whose `msgnum` is 2xx stops the upload and is shown; per event, 100 counts as stored and another 1xx as already on EDSM.
  - When `X-Rate-Limit-Remaining` reaches 0 the thread waits until `X-Rate-Limit-Reset`, at most 2 minutes.
  - EDSM's API pages refused automated reads, so this contract is EDMarketConnector's (`plugins/edsm.py`), not EDSM's own documentation.
- **Neutron stars, live.**
  Spansh takes no uploads; it reads EDDN, the public relay that EDSM, Inara and the data dumps also read, so a neutron star is published by sending its `Scan` to EDDN's journal schema (`https://eddn.edcd.io/schemas/journal/1`) the moment it is scanned.
  - The message follows EDDN's rules: every `_Localised` key removed, the personal fields EDDN forbids removed, `StarSystem`, `StarPos` and `SystemAddress` added from the journal's last `FSDJump`, `Location` or `CarrierJump`, and dropped when that system is not the one the scan names; `horizons` and `odyssey` come from `LoadGame`.
  - `uploaderID` is a hash of the commander name, never the name itself; EDDN only needs a stable string.
  - Each star is sent once per run of the overlay, and a failed send is not retried.
- **Only the live galaxy.**
  An event from a game version not beginning `4.`, or a beta, is never sent to either: both sites take live data only.

On the Keybinds page, click an action's button and press the new key; the button reads "press a key" until then, and focus leaves it so the key pressed does not click it again.

- The capture runs in the same low-level keyboard hook as the bindings, so it sees the chord exactly as the HUD will: modifiers held with one other key.
  Escape alone cancels; leaving the page cancels too, so an armed capture cannot take a later keypress meant for the game.
- While capturing, no action fires, so the key being assigned does not also act.
- A chord another action already has swaps with it, and the log says so: two actions never share a key.
- Changes are saved as `key.<action>` rows of the `setting` table and loaded at startup, before the database thread opens the file; an entry that does not parse keeps its default and is logged, never dropped silently.
- A `keybindings.json` left in the data directory by an earlier build is imported once, while the table holds no binding.

The General page ends with the prediction against the outcome of the predicted systems the commander visited, summed per kind, from `system_outcome` in the app-state database.

- The first arrival in a system `system_predicted` holds copies its prediction into `system_outcome` (`sql/outcome_visit.sql`); a later visit never changes it, so the row is the prediction as it stood before the commander saw the system.
- Each star `Scan` there turns on the `found_` flag of the kind its `StarType` belongs to (`sql/outcome_scan.sql`), and `FSSAllBodiesFound` marks the system complete.
- The summary gives, per kind, the visits, the mean prediction and the share found, over all visits and over the complete ones only.
  A kind not found in an incomplete system may simply not have been scanned, so only the complete columns measure absence.
- A system with no prediction gets no row: there is nothing to test.
- The galaxy-wide counterpart is `prediction_outcome` in the model, which records every prediction a refresh resolves.

## Module layout

Each concern has exactly one home.

| Module (`src/`) | Owns | Knows nothing about |
| --- | --- | --- |
| `kinds.rs` | what a predictable object is: stored key, column, on-screen abbreviation, arrival classes, and four flags saying what it is for | the window, colour, widths |
| `theme.rs` | every colour, font, column width and column order | data, drawing |
| `names.rs` | parsing `Blaa Hypai BA-A g5` → sector, mass code, boxel index, and the `PROCEDURAL` regex every SQL file parses a name with | IO, database |
| `game_api/` | reading the files the game writes, one module per file; `mod.rs` holds the game's folder (`dir()`), the JSON parsing and the read-only-when-changed rule (`read_changed()`) they share | the window, the database |
| `game_api/journal.rs` | finding, tailing and rolling over `Journal.*.log`; reading the `Loadout`, the carrier's events and state, every `CodexEntry` and every event of one system | what the HUD does with an event |
| `game_api/status.rs` | `Status.json`: the `Status` struct, its `Flag` bits and the `GUI_*` screens | what a pane shows on a screen |
| `game_api/navroute.rs` | `NavRoute.json`: the plotted route's `Hop`s | what a hop is worth |
| `game_api/bindings.rs` | the game's key bindings: finding the active preset and turning an action's keyboard slots into Windows key codes | what an action does to the HUD |
| `database.rs` + `sql/*.sql` | all SQL, both attached databases | the window, the journal |
| `dbworker.rs` | the `db` thread and the `Ask`/`Answer` vocabulary | what a view needs |
| `table.rs` | a table's rows, cursor and flashes, and each cell's text and colour | SQL, ranking, layout |
| `hud/mod.rs` | the list of HUDs (`Pane`), what each one states about itself (`Hud`), the scale (`Style`) and what they draw from (`Scene`) | what is inside a HUD |
| `hud/<name>.rs` | one file per HUD, its place, layout and drawing (`src/hud/DESIGN.md`) | the window, or another HUD |
| `hud/shared/` | what HUDs share: `window` (per-pixel-alpha layered/topmost/no-activate/click-through, placement), `layout`, `draw` (the GDI helpers), `tables` (the target tables), `sheets` (the titled sheets), `parts` (the icon runs of the system line and the surface and terrain panes, and centred lines) | what one HUD shows |
| `win/vector.rs` | anti-aliased icons: strokes, per-pixel coverage, blending into the frame, and each icon's geometry | where an icon goes |
| `win/module_icon.rs` | the icon of each kind of ship module | which module has which icon |
| `loadout.rs` | the ship's modules from a `Loadout` event: their names, groups and kinds, and the EDSY link | the window, the journal |
| `win/tabs/ship.rs` | the Ship tab: the ship's figures and modules in columns, and the EDSY buttons | a module's name or icon |
| `win/tabs/legend.rs` | the Legend tab: the catalogue of every icon and what it means | an icon's geometry or colour |
| `win/tabs/shared/copy_icon.rs` | the copy icon, its tick, and the hand cursor over what can be clicked | what is copied |
| `win/tabs/shared/sheet.rs` | a page drawn once off-screen and scrolled | what is on it |
| `win/main_window.rs` | the application window, its tab strip, passing messages to the tabs and answers to the page they belong to | what is on a tab, the HUD, the database |
| `win/tabs/<name>.rs` | one file per tab of the application window (`src/win/tabs/DESIGN.md`) | another tab |
| `win/tabs/stars.rs` | the Stars tab: its dropdown, search box, lists and the confirmed finds beside the map | the map itself |
| `win/tabs/log.rs` | the Log tab: the tail of the run log | what is logged |
| `win/tabs/poi.rs`, `geology.rs`, `bodies.rs` | the POI, Geology and Bodies tabs: which catalogue the shared codex page shows, and its dropdown | the page |
| `win/tabs/shared/expected_table.rs` | the sortable expected-objects table, used by the Stars tab's list of a region's top sectors | where its rows come from |
| `win/tabs/shared/canvas.rs` | the galaxy canvas every map tab draws on: the region grid, zoom, hit testing, borders, region labels, caption, legend and the pulsing ship | what the colours mean |
| `win/tabs/exobiology.rs` | the Exobiology tab: its map, checkbox, list and note | where its rows come from |
| `exobio_codex.rs` | which species and variants are not logged or never reported, and what to look for | the database, the drawing |
| `win/tabs/shared/map.rs` | the Stars tab's map at both levels: region shading, the sector grid of an open region, hover, click, double-click and zoom | the database, the dropdown, the search box |
| `win/tabs/shared/sector_systems.rs` | the Stars tab's list of one sector's systems and click-to-copy | where its rows come from |
| `win/tabs/aliens.rs` | the Aliens tab: the map of sites, its levels, table, legend and note | what type a site is (`alien.rs`) |
| `codex_map.rs` | the four codex catalogues, their groups, and which types a region lacks | the database, the drawing |
| `win/tabs/shared/codex_page.rs` | the POI, Geology and Bodies tabs and the Stars tab's missing types: the map, its levels, table, legend and note | where its rows come from |
| `win/tabs/shared/marks.rs` | the marks of the Aliens and codex maps, on the map, in a legend and in a table row | what a mark means |
| `win/tabs/shared/page.rs`, `read_only_table.rs` | the measures of a tab page and the child controls, buttons and checkboxes on it; a plain list | which tab they are on |
| `win/screen.rs` | the place and size of the game's window, and the primary screen's size | what is drawn there |
| `prefs.rs` | the player's HUD choices: their `setting` names, defaults, allowed values and parsing | the controls, applying them |
| `bands.rs` | the FSS range of each type of object, its label and icon family, a planet's atmosphere type and rings, and where the spectrum lies on screen | drawing |
| `win/tabs/carrier.rs` | the Carrier tab: the name field and plot buttons, and its card: sections of labelled fields, plot and copy buttons, the Tritium sections from `market.rs` | where the carrier's fields come from (`app.rs`) |
| `win/tabs/settings.rs` | the Settings tab: its pages, controls, key buttons and click-to-rebind, and the prediction summary of visited systems | how a key is matched, where outcomes are recorded |
| `market.rs` | the Tritium price thread | the window |
| `carriers.rs` | the nearest open carrier for each service, searched live on Spansh on its own thread | the window, SQL |
| `ship.rs`, `route.rs`, `neutron_route.rs` + `kdtree.rs`, `tour.rs` | jump range; the SHIFT+N router; the live chain solver; the SHIFT+T tour order | the window, SQL |
| `refuel.rs` | where on the plotted route to refuel | where it is shown |
| `unusual.rs` | what makes a scanned body unusual | the clip that says so |
| `notice.rs` | how long a spoken line's red notice stands, blinks and fades | how it is drawn |
| `unsold.rs` | what the unsold scans and samples in the journals are worth, by type | the tab and the pane that show it |
| `lights.rs` / `win/vkb.rs` | what the throttle LEDs mean / the HID wire | each other's job |
| `win/hotkeys.rs`, `win/clipboard.rs`, `win/focus.rs`, `win/notify.rs` | the keyboard hook, the clipboard, the foreground test, the two sounds | the tables |
| `app.rs` | wiring; `main.rs` parses `args.rs` and runs the message loop | any of their internals |

- `Database::top_targets()` returns finished rows, so `table.rs` renders values rather than choosing them.
- `theme::columns()` is one list driving both header and cells, so they cannot drift.
- Every name for an object comes from `kinds.rs`, so the screen cannot call one thing two things.

### One vocabulary

Separate spellings of one object drift (a TYPE cell truncated one character short of its heading; a prediction reaching the renderer under a second name), so `KINDS` holds one row per object with three names that answer different questions:

| field | what it is | may it change? |
| --- | --- | --- |
| `key` | the classification stored in `system_confirmed.kind` | **No.** It is in the one database that cannot be rebuilt; renaming splits a kind's history in two |
| `column` | the `system_predicted` column and the name a cell asks a `Row` for (`Row::number()`) | with the model |
| `abbr` | the one on-screen abbreviation: column heading and TYPE cell (`TYPE` is 8 wide to hold it) | freely |

- The `ranks`, `rare`, `chime` and `chime_predicted` flags are not derived from one another: what ranks, what is worth a line and what is worth a sound are different questions, even where they name the same kinds.
- `database::fragments()` generates every SQL list and `CASE` ladder from `KINDS` (`{{CLASS_CASE}}`, `{{ARRIVAL_S}}`, `{{ARRIVAL_T}}`, `{{ABBR_CASE}}`, `{{RANK_CASE}}`, `{{RANK_BY}}`, `{{RARE_MAX}}`, `{{ALL_CLASSES}}`, the `p_*` lists) and fills the `.sql` files once at startup.
- `kinds::assert_vocabulary()` checks at startup that no arrival class names two kinds and that at least two kinds rank.
- `theme::assert_columns_cover_kinds()` checks that `theme.rs`'s column list and `KINDS` name the same set, since a kind missing from one would be computed, ranked, chimed for and never shown.

## The ship's jump range

`src/ship.rs` computes it, the overlay's only flight physics besides the routers.

- The full-tank range is written to the log (`ship: jump 75.3 Ly   neutron 452 Ly (x6, explorer_nx)`) at startup and whenever the loadout changes; it is the planning range below.
- **The range now** is the same formula with what is aboard this moment (`ship::current_range()`): `Fuel.FuelMain` and `Fuel.FuelReservoir` from `Status.json` for `fuel` and `reserve`, and its `Cargo` tons added to the mass.
  It is what the game would let the next jump reach, longer as the tank drains until the tank holds less than `maxfuel`, then shorter; the Range pane shows it to a tenth of a light year and redraws only when that figure changes.
- `SHIFT+N`, the chains and `lights::fuel_fraction()` (from `FuelCapacity`) use the parsed `Loadout`.
- A missing `Loadout` or an unrecognised drive yields nothing rather than a guess: in flight a plausible number nobody can check is worse than a blank.
- With `--sector` the journal is not read, and there is no range.

```
range = optmass/(unladen + fuel + reserve)
        * (min(maxfuel, fuel)/fuelmul) ** (1/fuelpower)
        + jumpboost
```

- `optmass`, `unladen`, `fuel` and `reserve` come from the `Loadout` event, the only source that knows the engineering.
- `fuelmul`, `fuelpower`, `maxfuel` and `jumpboost` appear in no journal event and are transcribed from EDCD/coriolis-data into a static table, so the overlay never reaches the network.
- Checked with zero free parameters against 1,192 unboosted jumps on one loadout: 24 breaches of the predicted ceiling, worst +0.063 Ly (0.08%); the largest fuel burn on record was 6.80 t against the table's `maxfuel` of 6.8.
  Selecting those jumps needs a hash of the full module list (slot, item, blueprint, experimental, every modifier); `ShipID` plus `UnladenMass` is not enough, as ShipIDs are reused.
- `Loadout.UnladenMass` is used, not a reconstruction from module masses: coriolis-data lacks modules such as `int_fighterbaymk2_size5_class1_free`, an unknown module counts zero, and the result comes out 10 t light, always optimistic.
- `Loadout.MaxJumpRange` is not the planning range: it is the on-fumes ceiling (unladen plus one jump of fuel), reproduced by the formula at `unladen + maxfuel` as 82.615, against a real full-tank 75.3, a 10% overstatement; it is only the ceiling past which a route leg must be boosted.
- A full tank is the range used: the heaviest fuelled state, so every leg stays flyable as the tank drains.

### Refuelling on the route

`refuel::plan` flies the plotted route on paper from the ship's position, with the fuel and cargo aboard, and says where to scoop when the tank cannot finish it.

- `Drive::burn` is the range formula solved for fuel.
  Against the commander's journals its median error is 0.2% on the Caspian and at most 1% on the other hulls with ten jumps or more.
- **The stop is the last star the ship can scoop** before a jump would leave less than one full jump (`max_fuel`) in the tank.
  The latest stop makes for the fewest stops; the spare jump covers the fuel supercruise burns.
- A leg longer than the plain range is flown supercharged when it starts at a neutron star or white dwarf.
- The Range pane says `Refuel at <system>, <n> jumps` or `Refuel here`, and the travel line puts a yellow drop beside that stop's distance; both show only in the cockpit.
- `Fuel for <n> jumps, no fuel star before then`, in red, means the route has no star to scoop before the tank is empty.
- Nothing shows while the fuel aboard is enough, or when the ship is off the route.

### The neutron multiplier belongs to the hull

Nothing in the journal reports a supercharged range, so the multiplier is measured from `BoostUsed: 4` jumps:

| ship | boosted jumps on record | max flown | ÷ laden range |
| --- | ---: | ---: | ---: |
| `explorer_nx` (Caspian) | 563 | 469.06 Ly | **5.97×** |
| `mandalay` | 10 | 360.14 Ly | **3.87×** |

- Neither maximum exceeds its multiplier, the shape of a game-side cap; both fall just under because the longest jump was not flown at the heaviest fuel state.
- `ship::neutron_boost()` is the one place that decides: `SHIP_NEUTRON_BOOST` gives `explorer_nx` 6.0, and every other hull gets `DEFAULT_NEUTRON_BOOST` 4.0, the standard rule.

### Loadout is watched, not read once

- The game writes a `Loadout` on login, every outfitting change and every ship swap; `App::take_loadout()` takes each one from the journal poll, so a swap re-ranges the overlay within a poll and every chain, which records its solve range, goes stale and re-plots.
  A Caspian and a Mandalay differ by half the boosted range: a 49-jump chain against one that cannot be flown.
- `INTEREST_KEYS`, the substring reject `journal::interesting()` runs on every journal line, must name `"Loadout"`, since a `Loadout` carries neither `StarPos` nor `StarClass`.
  Without it the range is frozen at startup and the fuel light divides a live `FuelMain` by the previous ship's tank (a 64 t Type-9 swapped for a full 16 t Cobra shows exactly 0.25, solid red, on a full tank).
- `journal::read_loadout()` and `latest_journal()` pick the newest journal by mtime, not name: old `Journal.<yymmddhhmmss>` files sort above `Journal.<iso8601>` ones.
- `App::run_startup()` takes the newest `Loadout` on disk once; after that every `Loadout` arrives through the ordinary poll, so no journal is re-read on the paint path.

## Neutron jump mode

`SHIFT+N` on a selected row plots a minimum-jump route to it through neutron stars; `SHIFT+N` again tears it down.

- The Nearest row the route was plotted to shows the next hop as its `SYSTEM`, with `Ly` to that hop, on `theme::PLOTTED_BG` with a neutron-blue edge, so the system there reads as the next jump rather than the destination (`App::plot_on_row()`).
  The hop is drawn in `keycap` grey, never in the find's star colour, because it is usually a neutron in a mass code the find's kind cannot occur in; its `NEAREST` keeps the find's colour, since it names where the route leads.
- A route plotted to a row not in Nearest, or to a find that is no longer the nearest of its kind, shows its next hop in place of the neutron row, on the same background.
- While the route is plotted, the travel pane's bottom line shows a neutron-star icon (`vector::neutron()`) and `<n> jumps to <destination>`, after the carrier's state; tearing the route down removes both and the row shows the find at its full distance again.
- The log reads `<n> jump(s) left to <destination>` each time the next hop is copied.
- `route::plan()` in `src/route.rs` is the pathfinder; `Database::neutron_corridor()` (`sql/neutron_corridor.sql`) is its one query.
- Arrival matches anywhere in the remaining route, because a hand-flown cone route gets overshot; hops behind are dropped and the count updates, and the next hop is copied.
- Arriving off the route is not an error and does not tear it down, so a detour to scoop leaves it intact.
- The route is in memory only: the app-state database records what was seen, visited and found, and a plan is one keypress to rebuild; a restart drops it.

Pathfinding:

- **Breadth-first is exact.** Every edge costs one jump, so a levelled BFS (each node asking `src/kdtree.rs` for every cone in boosted range, no cone revisited) is provably minimum-hop; A* has nothing to improve.
- **The first leg may be several plain jumps.** From one real deep-space position the nearest neutron was 115.9 Ly against a 75.3 Ly range, so the first cone may be up to three unboosted jumps away (`START_LEGS`), and a destination that close needs no cone.
  The galaxy map's own plotter finds the ordinary systems in between (they outnumber neutrons about 58 to 1), so nothing checks they exist.
- **The corridor allowance is absolute.** Nodes come from a prolate spheroid with the endpoints as foci, `dist(start) + dist(dest) <= direct + pad`.
  A proportional 15% on a 22,820 Ly run permits a 3,423 Ly detour, selecting 654,108 neutrons in 789 ms, because the spheroid fattens with the square of the allowance.
  The pad is 600 Ly, widened once to 2,500 before reporting failure, since "no route in this box" is not "no route".
- **Capped at 10,000 Ly** (`route::MAX_ROUTE_LY`): past that the honest advice is a fleet carrier or the neutron highway; a 48,578 Ly plot to Sol selected 2.95M neutrons and spent 4.5 s fetching them before the search started.
- **Fuel is not modelled.** A supercharged jump burns the drive's maximum fuel and you cannot scoop at a neutron star, so the router answers "shortest chain of cones", not "can I get there".

## Keys and visibility

- **One cursor, not a key per row**: rows reorder and drop out as they are answered, so a per-row key would mean something else by the time it is pressed.
- **Whatever the cursor lands on is copied**, with no confirm key; the selected row's solid background band (`theme::SEL_BG`) is the only indicator.
- Every key copies a system name, what the galaxy map's search accepts; a sector row copies the best system inside its sector and the log names it.
- **The cursor reaches only the tables on screen.** On the galaxy map (`GuiFocus` 6, `App::set_planning()`) the keys cycle the sector table, the galaxy-map Nearest, the tour and the carrier table; everywhere else Nearest is the only table.
  - `TABLE_NAMES` in `src/app.rs` names every table the cursor can reach and is sized by `CYCLE`, as the tables and their rows are, so a table added to the cycle without a name does not compile.
  - Opening the map puts the cursor on the sector last picked there, or the ship's own sector the first time; closing it returns the cursor to Nearest.
    Neither copies: the clipboard changes only when a key moves the cursor.
  - A repaint that changes the selected row's system re-copies it only while the last copy came from the table the cursor is in (`App::copied_in`), so switching screens never overwrites what was copied on the other one.
- Table paging skips empty tables and remembers each table's position by row target, not index, since rows reorder; an answered target is gone and paging back lands on the top.
  The sector table remembers the sector's name instead, because the system a sector row copies changes as its candidates are answered.
- Row movement wraps.
- The `REGION` row and Nearest's subheaders are not selectable, so the keys step over them.
- The cursor is clamped, not reset, on refresh.
- `BINDINGS` in `src/win/hotkeys.rs` holds the default bindings; the Settings tab rebinds them and the `setting` table keeps the changes.

### The focus gate

- Keys are captured by a global low-level hook (`WH_KEYBOARD_LL`), because the overlay never holds focus; it always passes the key on so the game still sees it.
- `App::tick()` drains a press only when `focus::is_foreground()` holds: a window titled `Elite - Dangerous`, or no foreground window.
  The overlay's own window does not count: the HUD is hidden behind it, and a key would move a cursor nobody sees and overwrite the clipboard.
  Ungated, every arrow press anywhere on the machine would move the cursor and overwrite the clipboard.
- A binding fires only when the keys held are exactly its chord, so `SHIFT+Down` in a text field is not a cursor move.
- The hook only records presses into slots behind one mutex; `hotkeys::take()` and its siblings read and clear in one step.
  Navigation shares a last-press-wins slot; `SHIFT+BACKSPACE`, `SHIFT+N`, `SHIFT+A` and `SHIFT+T` each have their own, or an arrow in the same 120 ms tick would swallow the press that records or toggles something.
  A lost toggle leaves the key meaning the opposite on the next press, and a key-repeat burst collapses to one toggle.
- The clipboard is written through Win32 (`src/win/clipboard.rs`) as `CF_UNICODETEXT` handed to the system, so a copy outlives the overlay.
- The Settings tab's "Global navigation keys" removes and restores the hook.
- The HUD hides unless Elite has the foreground, a pane excepted while its slider moves; it never takes focus (`WS_EX_NOACTIVATE`) or the mouse (`WS_EX_TRANSPARENT`).
  "Show the HUD when Elite is not in front" disables hiding.

### `SHIFT+BACKSPACE`: no such system

The only key that records a finding: the name would not plot, or you arrived and nothing was there.

- **It filters, it does not delete**: a row goes into `system_wrong` in the app-state database, and every read offering a destination filters against it.
  The app may never write the model, whose builders would undo a deletion on the next rebuild, and this is the only negative evidence the project collects.
- Pipeline re-runs cannot reproduce these rows, so they belong with the flight log: back them up.
- Only guesses can be marked: predictions, a sector row's best system and unfound catalogue stars.
  A confirmed find, POI, carrier or neutron is a place the game says exists, so failing to plot is a spelling or stale-dump problem; the log says so.
- The focus gate matters most here: `SHIFT+BACKSPACE` is an ordinary chord in a text field.

### `SHIFT+T`: a tour of everything within 1,000 Ly

`SHIFT+T` plans the shortest path from the ship through every confirmed find and point of interest of a ticked kind within `tour::RADIUS_LY` (1,000 Ly); `SHIFT+T` again clears it, with its table and icon.

- **The stops** are `sql/tour_targets.sql`: Confirmed's systems (`{{CONFIRMED_CTE}}`, unvisited and unscanned) of the kinds ticked on the Settings tab's Tour page (`Prefs::tour_keys()`), and, while points of interest are ticked, the systems of `system_poi` not visited and not in `poi_visited`, as the POI table takes them, one stop per system, a find winning over a POI in the same system.
  Only located systems count, and the nearest `tour::MAX_STOPS` (400) are kept, so a tour planned in a POI-dense region stays solvable; the log says when the cap cut it.
- The system the ship is in is never a stop, even when no visit is recorded for it yet.
- **The order** is `tour::solve()`: an open path from the ship, built nearest-neighbour and then improved by 2-opt and or-opt moves until neither shortens it, in straight-line light years.
  An exact shortest path is out of reach at hundreds of stops, so the tour is short, not proven shortest.
  Neutrons and white dwarfs start unticked: route plots confirm them by the hundred, and from one deep-space position they were 580 of 653 unvisited confirmed systems within 1,000 Ly, turning a tour into tens of thousands of light years.
  A change to the ticks applies to the next tour planned, not to one being flown.
- **On the galaxy map** the `TOUR` table stands under Nearest in the plan pane (see *Eighteen HUD panes*); the cursor reaches it, so any stop can be copied.
- **On the travel pane** the bottom line shows a tour icon (`vector::tour()`, a path through three stops to a ring) centred on the travel line, and `<n> destinations` where the route's system names start, in `TOUR_RGB`, the find green.
  It counts what is left, not the light years: the tour is followed one stop at a time, and the table's `Ly` gives each leg.
- **Planning it copies the first stop**; arriving at a stop drops it and copies the next.
  The copy belongs to the `TOUR` table (`App::took_clipboard_in()`), so a repaint of Nearest, where the cursor sits in flight, does not take the clipboard back to its own selected row.
  An arrival at a stop out of order drops that stop and re-solves the rest from where the ship is, since the old order assumed a path no longer flown.
  While a `SHIFT+N` route is plotted the tour does not copy, so the two never fight over the clipboard: the neutron route owns it until it completes, and arriving at a tour stop by it copies the tour's next.
- Arriving at the last stop ends the tour; arriving anywhere else leaves it alone.
- The tour is in memory only, like the neutron route: a restart drops it, and one keypress plans it again.

### `SHIFT+A`: same system, renamed

The galaxy map sometimes resolves a predicted name to a system the game spells differently.
A rename that keeps the boxel and index settles itself through the derived address (see *Not visited, and arrival class not yet revealed*); `SHIFT+A` is for the rest.

- With a route plotted, `SHIFT+A` (or whatever key Settings binds) on a prediction, a sector row or unfound catalogue star records in app-state `system_alias` that the row's system is the route's destination (`NavRoute.json`'s last hop, with id64, position and class).
- An aliased unfound star leaves the Current sector table at once (`sql/unfound_targets.sql` skips a `system_alias` name), as one marked wrong does.
- An unfound star's alias reaches the model through `scripts/export_commander_aliases.py`, which copies the aliases of real catalogue stars into `input/commander_alias.parquet`; `etl/system_catalog` then sets that star's `system_id` from the alias's id64, and the next `etl/system_unfound` refresh drops it.
- A refusal names the key actually bound, read from the binding, never a hard-coded `SHIFT+A`.
- Every read settling a prediction by revealed class (`{{SEEN_JOIN}}` in `database::fragments()`) follows the alias.
- It writes only to the app-state database, only for a guess.
- A destination already claimed by a different system is refused, naming it; a differing boxel index is recorded with a warning.
- `system_alias` is created when the database is opened, so an older state file still reads.

### No key hints on the HUD

- The HUD shows no list of its keys: the Settings tab's Keybinds page lists every binding and rebinds it, so a hint bar would only take height over the canopy.
- Key labels in Settings are title case, abbreviated only where unambiguous (`[Pg Up]`, `[Shift+Backspace]`); upper case reads as shouting.

### Icons are drawn anti-aliased

GDI draws no anti-aliased lines, and at the HUD's 19 px a curve built from them snaps to the pixel grid and reads as boxes.

- `win/vector.rs` describes an icon as round-ended strokes, samples each pixel's coverage 4 × 4, and blends the colour into the frame by that coverage.
- It paints after the alpha pass, straight into the premultiplied pixels, so an edge pixel fades into whatever is beneath it, the dark panel or the game, instead of being given one of `apply_alpha`'s fixed alphas.
- Every icon but the system, carrier and map-mark ones, which GDI draws, is drawn this way.
- `cargo test legend_sheet -- --include-ignored` with `LEGEND_SHEET=<png>` writes the Legend tab's sheet for a look; `LEGEND_DPI=54` draws its icons at the HUD's 20 px.
- `cargo test ship_sheet -- --include-ignored` with `SHIP_SHEET=<png>` and `SHIP_LOADOUT=<file holding one Loadout event>` does the same for the Ship tab; `SHIP_WIDTH` sets its width.

### Width

- The sector pane is sized from its table alone.
  A clipped hint is recoverable from this file; a window covering the canopy is not.

### The clock

- The clock pane's one line, in the screen's top-right corner on every game screen, reads left to right: the system icon and the systems visited this session, the systems visited per minute (`0.5/min`), and the clock (`hh:mm` local), `CLOCK_GAP_CHARS` (2) characters apart.
  It is near-white (`CLOCK_TEXT`), with the dark edge every HUD text has.
- A session is the run of journal entries, of any event, ending now with no gap longer than `session::GAP_S` (1 h) between two entries or between the last entry and now, so walking away for an hour starts the count again at 0.
  - At start `journal::read_session` walks the journals back from the newest, across files, to the first such gap; from then on every line the reader reads extends it (`session::Session`).
  - Systems visited are the distinct `StarSystem`s of the session's `FSDJump`s: a carrier jump is not flown, and a system jumped to twice counts once.
  - The rate is that count over the minutes since the session's first entry, the first minute counting as a full one, so it does not start at an absurd figure.
- `App::update_clock()` redraws only when the minute, the count or the rate's shown figure changes.

## The throttle LEDs

The VKB STECS has three RGB LEDs.
`src/win/vkb.rs` (`Throttle`) is the wire, HID feature report `0x59`, and a no-op on every call with no VKB plugged in; `src/lights.rs` is the policy and the only module picking an LED colour.
The Settings tab's "Drive the VKB throttle lights" turns them off, darkening them first.

| LED | shows | dark when |
| --- | --- | --- |
| left: fuel, fraction of the main tank | green above 80%, gradient through yellow to red between 80% and 25%, fast red flash below 25% | no reading: game not running, or no `Loadout` has given the tank size |
| middle: arrival star of the next jump | blue for neutron, flashing blue for white dwarf, flashing red for black hole | any other class, or no jump targeted |
| right: ship state | white while the cargo scoop is out, flashing blue while shields are down; shields win | otherwise, and whenever not `InMainShip` |

- A stale fuel level after the game closes is a lie the commander cannot see, so no reading is dark.
- The middle light stays dark for ordinary stars, or it would mean "a jump is targeted" instead of "look at this one"; which classes count comes from `kinds::key_of_class()`.
- Shields win over the scoop: a warning a note can hide is not a warning.
- Right-light state comes from `Status.json` `Flags` bits `CargoScoopDeployed`, `ShieldsUp` and `InMainShip`, named in `status::Flag` and read through `Status::has()`.
- `ShieldsUp` is clear on a ship with no shield generator, so `ship::has_shields()` must find a generator in the `Loadout` before the light may warn.
- `Flags` is 0 at the main menu, so `lights::ship_color()` requires `InMainShip` before either state lights; that `Status.json` has no `Fuel` either, so fuel is already dark.

### The middle light needs two sources to agree

- `FSDTarget` gives the next system and its class, about six seconds after each jump, but nothing retracts it.
- `Status.json`'s `Destination` is retracted when the route ends or the target changes, but never gives the class.
- The light requires the same system name from both and that it is not the current system, since the game leaves the destination naming the system you arrived at.
- `NavRoute.json` is not used: its first entry is the origin and it does not shrink as you fly.
- `App::run_startup()` seeds `next_jump` from the last row of `JournalReader::harvest_classes()` (file order, so the most recent target), or the light stays dark after a restart; the `Destination` check keeps an old seed safe.

### Writing to the device

- Every report replaces the device's whole table and an omitted LED goes dark, so `Lights` holds all three as one state and `Throttle::show()` resends them together.
- VKB gives 3 bits per channel, so the gradient is 15 steps; `#ff8000` comes back as `#ff9200`.
- `Lights` sends nothing when the colour has not moved; the tick runs eight times a second, the light changes a few times an hour, and HID is enumerated once, so the write stays on the UI thread.
- Fuel comes from `Status.json`, the only live source (module health is only in `Loadout`, a login snapshot).
  `status::read()` is mtime-gated, but the game rewrites the file in place, so a parse failure leaves the remembered mtime untouched and the next tick retries.
- An override holds until the throttle is power-cycled and the protocol has no release (`Throttle::off()` darkens, it does not hand back), so `App::shutdown()` calls `Lights::clear()` before unhooking the keys and stopping the worker.
