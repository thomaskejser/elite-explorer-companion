# Dead ends / negative results

Investigations that did not yield a usable prediction, with the reason and what could revisit them, so the work is not repeated.
Facts were verified against the model database when written.

## Green Gas Giants (GGGs) — no predictor before a scan (2026-07-13)

**Status:** dead for unscanned systems; a scanned giant is predicted by `system_green_giant` (the seven-rung ladder model, `overlay/DESIGN.md`).

- **Target:** predict where undiscovered Green Gas Giants are, before anyone has scanned the system.
- **What they are:** gas giants that render bright green ("radioplankton" in lore).
  A cloud layer whose temperature lands exactly on a colour band's border finds no band and keeps the default colour, green.
  The layers follow from surface temperature, mass and radius, so a scan predicts it and nothing before a scan does.
- **Positive set:** GGGs are codex-labelled — EDSM `codex_ent_green_sudarsky_class_i/ii/iii`, `green_giant_with_water_life`, `green_water_giant`; Canonn "Green Class I/II/III/IV Gas Giant", "Green Gas Giant with Ammonia Life".
  That gives 67 distinct known systems (codex + the 60 EDAstro POIs, largely overlapping).
  `codex_ent_gas_clds_green` is green clouds, a different NSP with ~1,020 systems; do not confuse it with green giants.
- **Co-occurrences:** K10-Type Anomaly (8/60 systems), green NSP clouds, silicate/sulphur geology.

Why it is dead before a scan:

1. **No spatial pattern.** The 67 systems are scattered galaxy-wide: galactocentric radius 604 → 41,247 Ly, Sol-distance 300 → 56,707 Ly, with only a faint near-core hint (the Byoomao systems).
2. **No property pattern short of the scan.** Only mild subtype enrichment (Class IV ~1.5×, water-based-life ~1.4×), diluted because a green system holds several gas giants of which only one is green.
   The trigger is a surface temperature exact to the last bit of a 32-bit float, which no boxel or system-level property carries.
3. **Atmosphere composition is not the trigger**, so re-extracting it from the raw Spansh dump would not help.

- Method: ad-hoc queries (GGG codex + POI join, spatial map, composition feasibility check).

## Planet classes are not boxel-predictable (2026-08-10)

**Status:** closed.

- **Target:** point the boxel lever — the strongest predictor this project has — at valuable planet classes: Earth-likes, ammonia worlds, water worlds and exobiology.
- **Why it looked promising:** mass code gates star type (`MODEL.md`), and the BH/WR and neutron work found a boxel's own rate beats any global rate by a wide margin; rare stars show 3–13× binomial overdispersion per boxel.
- **Why it is dead:** mass code and boxel decide which stars a system gets; planets are rolled essentially per system.
  Conditioning on arrival star class collapses what little spread there is (ELW 1.4× → 1.1–1.4×), so the boxel adds no information independent of the star.
  There is no rich-boxel tail to route to: the top 1% of boxels reach only 7.7% for ELW, against 45.1% for helium-rich gas giants in the same test.
- **Check:** denominator = 22,004,981 fully-scanned systems (`spansh_system.scanned_body_count >= declared_body_count`, both > 0), since in a partly-scanned system "no ELW" only means nobody looked.
  Overdispersion = observed spread of per-boxel rates ÷ the binomial spread of independent rolls, over boxels with ≥25 fully-scanned systems.

| target | galactic rate | boxel ratio | within one arrival-star class |
| --- | --- | --- | --- |
| Water world | 7.659% | 1.9× | 1.2–1.6× |
| Gas giant w/ water-based life | 6.601% | 2.2× | — |
| Earth-like world | 0.743% | **1.4×** | 1.1–1.4× |
| Ammonia world | 1.211% | **1.3×** | 1.1–1.3× |
| Exobiology (a body with ≥3 bio signals) | 6.28% | 2.2× | — |

- **Honk-time ELW detection is also dead.** `FSSDiscoveryScan` carries only `BodyCount`, `NonBodyCount`, `Progress`, `SystemName`, `SystemAddress` — nothing per body, verified over 2,128 honks.
  Of 27 ELW finds in the journals, zero were revealed at the honk timestamp.
  Predicting from what the honk does give (arrival star class × body count) spans 0.003% → 3.65%: real triage, but the best cell is still 96% disappointment.
- Two fragments worth keeping:
  - `BodyCount ≤ 2` is a clean zero for ELW (134 hits in 5.8M systems).
  - ELW arrival distance is tightly bound by arrival star class (K: 285–504 Ls, only 5.4% of all planets), which orders FSS tuning though it cannot predict presence.
- **Helium-rich gas giants** (5.4× with a hard radial gate) are the one exception in the same sweep, and are out of the pipeline and the overlay for the same reason one step further along.
  The signal is real, but a gas giant is a planet, and nothing this project observes of an unvisited system reports anything but its arrival star, so `p_hr` could never be confirmed, scored or acted on.
  The fit, both gates and the constants are in the git history of `etl/system_predicted/build.py` if a body-level observation channel ever appears.
- Method: ad-hoc queries (per-class boxel overdispersion, honk timeline over 154 journals, ELW arrival-distance bands).

**What could revisit it:** nothing in this data.
A per-system planet model would need generator inputs we do not hold, and the boxel-level aggregates that exist (`edastro_boxel_stats`) describe stars and gas-giant composition, not terrestrials.

## Loading the billion-row all-sky surveys into `system_catalog` (2026-08-26)

**Status:** not done. `system_catalog` holds the 13 catalogues Frontier ingested wholesale (4,795,966 rows, 17.9 MB of parquet), where a coverage rate means something.

- **Target:** answer "which real-life catalogues exist in the game" for every catalogue with in-game presence, including the four all-sky surveys.
- **Why it looked worth doing:** DuckDB handles a billion rows without complaint, and 2MASS alone accounts for 8,205 in-game systems, more than HR, KOI or Tycho-2.
- **Blocker 1 — CDS does not distribute those four in bulk.** Their FTP directories (`II/246`, `I/297`, `I/252`, `I/305`) contain a ReadMe, a 1,000-row sample (`out.sam`) and a MOC coverage map, but no `catalog.dat.gz`; `I/259` (Tycho-2) ships 18 real data files.
  Loading them means separate bulk requests to IRSA, USNO/NOFS and MAST, and a bare `SELECT count(*)` over 2MASS through VizieR TAP times out at five minutes, so querying is no alternative.
- **Blocker 2 — the answer would be meaningless.** The four contribute 8,489 in-game systems (2MASS 8,205, USNO-A2.0 188, GSC 53, NOMAD1 43).
  A coverage rate of 0.000004% is a rounding error, saying only that Frontier never ingested NOMAD1 and those 43 names arrived incidentally via some cross-match; Hipparcos at 60.1% is a real finding about what Frontier shipped.
- **Size check** (10M synthetic rows per format, real designation shapes, on this machine):

| variant | B/row |
|---|---|
| full schema, 12-char designation | 11.75 |
| full schema, 17-char (2MASS form) | 17.67 |
| lean, name not stored | 5.51 |
| `UNIQUE(type, designation)` index | **+40.97** |
| Parquet zstd, sequential ids | 1.81 |
| Parquet zstd, position-coded ids | 15.21 |

- Extrapolated over NOMAD1 (1,117,612,732), GSC 2.3 (945,592,683), AllWISE (747,634,026), USNO-A2.0 (526,280,881), 2MASS (470,992,970) and the rest: 3,828,814,234 rows, ~50 GB of table, ~146 GB of index, ~23 GB of parquet, ~219 GB all in, against a 60 GB model database.
  The index alone is three times the data it indexes.

**What could revisit it:** a question that needs the survey rows themselves rather than a coverage rate; storage (50 GB of table) was never the problem.
Even then, resolve the ~8,500 in-game names against SIMBAD individually: a few thousand HTTP calls instead of 219 GB and a three-archive bulk-data negotiation, for the same answer.

**Also excluded — cluster-member designations.** In-game "NGC 2539 ZUG 25", "IC 4756 ALC 85", "Melotte 111 AV 186" are cluster plus member id, and NGC 2000.0 lists the 13,226 clusters, not their stars.
~6,000 in-game systems have this shape and need per-cluster membership catalogues or SIMBAD; this one is revisitable if the membership catalogues are findable.

## One mass-h Wolf-Rayet and black-hole rate per radius band (2026-11-05)

**Status:** rejected; `MODEL.md` (mass-h rates belong to the sector) holds the measurements.

- **The hypothesis:** every mass-h system in a radius band, outside the cross, has the same chance of a Wolf-Rayet and of a black hole.
- **Why it fails:** across 423 sectors within 10 kly of Sgr A*, per-sector counts scatter 31× (Wolf-Rayet) and 36× (black hole) the spread a shared rate allows, and within a single grid layer still 18–29×.
  Sectors come in a Wolf-Rayet type and a black-hole type, and the grid layer from y = −25 to +1,255 is almost entirely the Wolf-Rayet type.
- **A random plot test agrees:** a sample of 360 random mass-h names in 15 sectors found black holes in one sector only, and no Wolf-Rayet in any of 300 never-reported names, where the band rates expected 58 Wolf-Rayets and 153 black holes among those 300.
- **A height split at \|y\| = 1,280 measures nothing about Wolf-Rayets**, because it mixes the Wolf-Rayet-rich layer above y = −25 with an ordinary layer below it.

**What could revisit it:** nothing; a model that fits gives each sector its type from its scanned mass-h systems, with its layer's mix as the prior, and charges an unscanned name what the sector still owes.

## Rate estimators and boxel-gap counts the model does not use (2026-08-02)

**Status:** closed; `MODEL.md` describes what the loader does instead.

- **Filling a boxel's index range from 0.**
  It inflates the boxel-gap layer from 207,776 to 1,069,699,995 systems that need not exist; gaps are enumerated only between known indices.
- **Wolf-Rayet counts from mass-code-h gap systems.**
  They made Wolf-Rayets look richer than black holes on the fringe (~2,630 vs ~630) and gave 7–17 per sector near Sol, yet no unscanned h system lies within 5,000 Ly of Sol; every such count came from fabricated h gap systems.
- **A radius-only rate curve.**
  It fails a spatial hold-out, because density has arm and directional structure; the loader fits per mass code and radius band on explored boxels.
- **A k-nearest-boxel local rate.**
  On a 20% hold-out of fully sampled boxels it beats a global mean by 1.1× (Herbig, Wolf-Rayet) to 2.4× (supergiant), but boxel-level rates stay noisy (±10–20 pp), and `scripts/refine_rare_rates.py` measures it without the loader applying it.

**What could revisit it:** a name-to-coordinate generator for boxels nobody has visited, or a local estimator that beats the band rates on `scripts/score_predictions.py`.

## The Stellar Forge's position generator (2026-11-21)

**Status:** closed; no generator of a system's position from its id64 can be identified from the data.

- **Target:** find the pseudorandom function the Stellar Forge uses to place a system inside its boxel, so a boxel-predicted system could be given its exact coordinates.
- **Why it looked possible:** the id64 decodes exactly to sector, boxel, mass code and n2 (100% of 6,428,929 sampled systems match their names, 99.9999% sit inside the decoded boxel), and coordinates are stored to 1/32 Ly, so each system carries 25–40 bits of the generator's output.
  The right generator would reproduce millions of systems exactly, and a wrong one would match almost none.
- **Why it is dead:** every fingerprint of a weak generator is absent, over the 8,043,750 systems with n2 ≥ 8 in the eight densest sectors.
  - **Low bits:** the lowest bits of the 1/32-ly offset depend on neither n2, the boxel nor each other (24 contingency tests, one at p = 0.029, the rest 0.09–0.97).
  - **Linear over GF(2)** (xorshift, LFSR, XOR hashes of the id64): a Walsh–Hadamard search over every XOR of the 22 id64 bits that vary inside a sector predicts the lowest offset bit no better than chance (best correlation 0.008–0.011 against a chance level of 0.008–0.011).
    The top bit beats chance only through the boxel's own y bits, never n2: that is the galaxy's vertical density gradient, not the generator.
  - **Linear in the seed** (LCG, Weyl): consecutive n2 differ by a constant in the id64, so their positions would differ by a constant step; the commonest step is only 1.5–1.8× the mean.
  - **Seeded by boxel coordinates:** the same n2 in x-adjacent boxels shows no relation on x or z (correlation −0.002 to +0.005), and only the density gradient on y (+0.05 to +0.06).
- **What points away from any per-system function:** consecutive n2 sit close together, with a memory that fades within three steps.
  Position correlation is +0.21 to +0.28 at lag 1, +0.11 to +0.13 at lag 2, +0.05 to +0.08 at lag 3, and a flat +0.01 to +0.06 from lag 8, where a good hash of each id64 would give 0 and a weak one a constant step.
  That is a sequential process per boxel, n2 being the order stars come out of it, so placing star n means replaying stars 0 to n−1, most of which are missing from the known systems.
- **What the data does show, and stays usable:**
  - The first system of a boxel (n2 = 0) lies about half the time (0.47–0.50 by mass code) uniformly in the cube [0, 3L) minus the cube [0, L) at the boxel's lowest corner, with L = 1, 2, 2, 5 and 10 Ly for mass codes a to e, edges exact to the whole light year; the rest are uniform over the boxel.
    The weight falls to about 0.09, 0.03, 0.013 and 0.007 for n2 = 1 to 4, and the class mix inside the shell equals the one outside it.
  - A primary's mass is a whole number of 1/256 solar masses, near-uniform inside its mass code's band (b: 51–114, c: 115–229).
  - Arrival class carries 2.78 bits with nothing known, 1.26 given the mass code and 1.20 adding height above the plane and galactocentric radius; n2, the shell and the position inside the boxel add nothing.
- Method: ad-hoc queries; the id64 decode reads the layout `sector_id_from_id64()` (`schema/macro/sector_id.sql`) reads: mass code in bits 0–2, then z, y and x as combined sector-and-boxel coordinates of 14, 13 and 14 bits less the mass code, then n2.

**What could revisit it:** nothing in this data; the generator's code is not public, and disassembling the game client is against Frontier's EULA.
