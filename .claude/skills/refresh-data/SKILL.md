---
name: refresh-data
description: Refresh the Elite Dangerous model from the providers and score the predictions against reality. Runs every table's etl/<table>/refresh.py in dependency order (sector, system_known, body, system_body, system_predicted, POIs, carriers, phenomena, catalogues), rebuilds the overlay's app-state mirror, and reports what the window revealed - which predictions resolved and whether the model ranked them correctly. Use when asked to refresh, update, re-ingest or pull new data, or to test/validate the prediction model.
---

# Refresh the model and score it

Every `etl/<table>/refresh.py` downloads its own source, stages it and merges it, and every merge resumes: re-running the identical command after a failure continues rather than repeating.
Run the steps in order; later tables resolve against earlier ones.

- Log each step to a file in the scratchpad.
- **Start the next step only after the previous one's process has exited.**
  A loader keeps the file open while it prints its closing report, and a second process started then dies on `being used by another process`.

## 0. Before anything

1. **No handle on the model.**
   DuckDB allows one writer, and a read-only attach from another process blocks it too:

   ```powershell
   Get-CimInstance Win32_Process -Filter "Name='python.exe' OR Name='duckdb.exe'" |
     Select-Object ProcessId, CommandLine
   ```

   The overlay (`explorers-companion.exe`) holds only `elite_mapping_current.duckdb`, so it may keep running until step 5.
2. **Other sessions.**
   `ListAgents`; ask any live session in this repo to keep off both database files until you say the refresh is done.
3. **Memory.**
   Every loader caps DuckDB at 2 GB (`common/db.py:MEMORY_LIMIT`), and a loader's working set grows to its cap whatever it needs: DuckDB keeps every block it scanned cached up to `memory_limit` and returns nothing to Windows until the process exits.
   The process peaks at 2.0 to 3.5 GB private, since the cap covers only the buffer pool.
   A query that fails at the cap is split into buckets, never given a larger cap.
   Check `$env:CLAUDE_CODE_DISABLE_BG_SHELL_PRESSURE_REAP` before step 1: if it is empty, the reaper is on, so say so and offer to wait while the commander restarts Claude Code with it set.
   If a background job is killed with "the system is running low on memory", report it and ask before restarting anything.
   The game plus Firefox is what pushes the machine over.
   - **A "killed" notice does not mean the work stopped.**
     The reaper stops only the capture of the background task's output: the runner shell and its `python.exe` children usually keep going, through the rest of the queued steps, and the overlay keeps running too.
     Before resuming, find out what actually ran rather than trusting the task output:
     - the process query above shows the loader still running; wait for it to exit, or the next one dies on the lock;
     - `python scripts/etl_report.py` lists each script's latest run and outcome; a run still `running` with no process alive was killed, and its `finished_utc` is when it was last seen;
     - resume after the last step that ended `ok`, by re-running the killed step's identical command: `system_known` and `system_body` read the run log and skip the shaping, batches and buckets the killed run finished, and `etl_report.py <script> --history 5` shows how many parts each run had done.
     Re-running a step that already ran is harmless (its merge reports 0 inserted, 0 updated), but it wastes the time and can trip the reaper again.
4. **A leftover `elite_mapping.duckdb.wal`** after a crash can make the file refuse to open at all.
   Replay it without losing anything:

   ```python
   con = duckdb.connect()
   con.execute("ATTACH 'elite_mapping.duckdb' AS m")
   con.execute("CHECKPOINT m")
   ```

## 1. Snapshot, or the model cannot be tested

`system_predicted` deletes the predictions a refresh resolves — exactly the rows worth scoring — so take both before-pictures first, dated, each with a comment:

```sql
CREATE OR REPLACE TABLE staging.pred_snapshot_<YYYYMMDD>  AS SELECT * FROM system_predicted;
CREATE OR REPLACE TABLE staging.scanned_before_<YYYYMMDD> AS SELECT DISTINCT system_id FROM system_body;
COMMENT ON TABLE staging.pred_snapshot_<YYYYMMDD> IS 'WORK TABLE: main.system_predicted as it stood on <date>, BEFORE that day''s refresh. Input to scripts/score_predictions.py.';
COMMENT ON TABLE staging.scanned_before_<YYYYMMDD> IS 'WORK TABLE: every system_id holding a system_body row on <date>, BEFORE that day''s refresh. Defines newly scanned for scripts/score_predictions.py.';
```

## 2. The model, in this order

```bash
python etl/region/refresh.py
python etl/region_map/refresh.py
python etl/system_known/stage.py
python etl/sector/refresh.py
python etl/body/refresh.py
python etl/poi/refresh.py
python etl/system_known/load.py
python etl/system_body/refresh.py --limit 1
python etl/system_body/refresh.py
python etl/prediction_outcome/refresh.py
python etl/system_predicted/refresh.py --refresh-value
python etl/exobio_species/refresh.py
python etl/exobio_odds/refresh.py
python etl/exobio_genus_odds/refresh.py
python etl/exobio_variant_odds/refresh.py
python etl/exobio_variant/refresh.py
python etl/exobio_region_variant/refresh.py
python etl/system_exobio/refresh.py
python etl/system_green_giant/refresh.py
python etl/system_known/poi.py
python etl/system_body/poi.py
python etl/poi/load.py
python etl/system_poi/refresh.py
python etl/body_poi/refresh.py
python etl/carrier/refresh.py
python etl/carrier_position/refresh.py
python etl/station_service/refresh.py
python etl/station/refresh.py
python etl/system_phenomenon/refresh.py
python etl/codex_sighting/refresh.py
python etl/system_catalog_alias/refresh.py
python scripts/export_commander_aliases.py   # needs the overlay stopped; skip with a note if it is flying
python etl/system_catalog/refresh.py
python etl/system_unfound/refresh.py
```

What each must print, and what to do when it does not:

- **The order is the references'**: every loader checks its table's references (`common/db.py:REFERENCES`), so each parent is built before its children.
  `system_known` is staged before `body`, whose observed/bodies statistics count the full Spansh catalogue that stage writes, and loaded after `body` and `poi`, which its `primary_star_body_id` and `poi_id` point at.
  `poi` counts its links from `system_known` and `system_body`, NULL before they exist, and `poi/load.py` recounts them after the linkers.
- **`sector` between the `system_known` stage and its load**: `system_known` resolves a procedural name's sector by name, and a system whose sector is missing is excluded, not corrupted.
  It adds the sectors the staged system names carry that EDAstro's list lacks, and fills each sector with no region from the region grid at its centre, so `region_map` runs before it.
  Its report lists new sectors whose published id is already held (resolve by hand) and sectors where EDAstro's cell differs from the stored id — Juenae and Aucopp are known and correct as stored.
- **`system_known`** picks its window from the gap since the last insert: Spansh `1day`/`7days`/`1month`/`full`, EDSM `7days`/`full`, EDAstro `7days`.
  It must end with every reference at 0 dangling.
  An `*** N procedural system(s) EXCLUDED` block names the missing sectors; if they exist in `sector` under another spelling, the stored name is not `clean_sector_name()`-clean — fix the name, re-run both.
  Any other name there is new and needs looking at.
- **A gap over 7 days takes EDSM's full catalogue**, the narrowest EDSM window that spans it.
  When the full file was never downloaded through the loader, it prints `*** ADOPTING staging.edsm_systemswithcoordinates AS THE CATALOGUE ***` and re-merges that old staged copy, about 97 million rows, without checking it against the server.
  That adds no EDSM system newer than the copy, and Spansh's `1month` covers the gap, so let it run and say so in the report.
  `--force` fetches the real full EDSM file instead; do that only when the commander asks.
  A refresh within 7 days of the last one keeps EDSM on its `7days` delta and avoids this.
- **`system_body --limit 1`** merges one bucket and skips the primary cascade, so its `systems with >1 is_primary row ... BROKEN` line is expected.
  The full run reuses the Spansh window `system_known` merged, and must end with that line at `0 (ok)`.
- **`system_predicted --refresh-value`** after every `system_body` load: the per-system scan values are cached in `staging.sys_value` and are stale otherwise.
  It prints `DELETED n prediction(s)` — the resolved ones — and must end `rows missing a rate or value: 0`.
  Updating nearly every row is normal: new bodies move every fitted rate.
- **The recalibration runs inside `system_predicted`**: it rescores every fully surveyed resolved row of `prediction_outcome` with today's rates and prints found/expected and the factor per (mass code, band) and target, capped at 1.0 because commanders fly to the primaries the galaxy map shows.
  So `prediction_outcome` must have run first in the same refresh, or the newest resolutions are not in the factors.
  Quote those factors in the report: a factor far from 1.0 on hundreds of expected hits is the model being corrected, one near 1.0 on a handful is the shrinkage holding it.
- **`exobio_odds`, `exobio_genus_odds`, `exobio_variant_odds`, `exobio_variant`, `exobio_region_variant` and `system_exobio`** come after `region`, whose stage refreshes the Canonn codex they read.
  `system_exobio` prints `DELETED n system(s)`: the systems whose biology was mapped or logged since the last load.
- **`system_catalog`** clears every alias-resolved `system_id` and re-derives it on each run, so its `reset to NULL for recomputation` count is never 0.
  What must hold still between two runs is the `by identity: N resolved` count and the `ALL` total line.
- **`station_service`** re-queries a live API, so its counts move between runs and its idempotency check is `etl/station_service/load.py` run twice, not `refresh.py`.
  A station that drops out of the pull is kept with `is_listed = FALSE`, never deleted.
- **`system_unfound`** reads `staging.catalog_parallax`, which no script creates.
  If it is ever missing, stop and say so — do not invent a source for it.

Every merge prints `merged <table>: I inserted, U updated, before -> after rows`.
A line `counts.sql predicted N insert(s) but the table grew by M` means the count and the merge disagree — stop and find out why before trusting either.

## 3. Idempotency, whenever a loader changed

Run any loader whose code changed a second time.
The second run must report `0 inserted, 0 updated`; anything else is a float, `<>` or ordering bug in its merge.
`system_body` and `system_known` have no key constraint at all — the merge is the only thing keeping them unique — so also check:

```sql
SELECT count(*) - count(DISTINCT system_id) FROM system_known;                       -- 0
SELECT count(*) - count(DISTINCT (system_body, system_id, body_no)) FROM system_body; -- 0
```

## 4. Score

```bash
python scripts/score_predictions.py            # the newest snapshot
```

- It scores only systems that gained a **surveyed** body.
  Systems that gained only a catalogue hit (the EDAstro black-hole/Wolf-Rayet or neutron list, or a Canonn POI body) are counted and excluded, because they contain their target by construction.
- What matters is **monotonicity** — a higher predicted probability giving a higher observed hit rate, since ranking is all the overlay asks of the model.

Three caveats belong in any summary:

- **The resolved set is not random.**
  Commanders scan what already looks interesting.
- **Every "found" is a lower bound.**
  A system counts as scanned on its first reported body, and no source says which bodies were surveyed.
- **Boxel-predicted rows barely resolve.**
  `is_catalog = FALSE` rows are in no dump; near-zero resolutions there mean "not yet testable", never "wrong".

## 5. The overlay's mirror

The overlay reads a copy of ten model tables in the app-state file, and it goes stale silently.
Back the app-state file up first — its `main` tables are this commander's history and cannot be rebuilt — then stop the overlay, refresh the mirror, build the release seed, and restart it:

```bash
cp elite_mapping_current.duckdb <scratchpad>/elite_mapping_current.backup.duckdb
python etl/refresh_current.py                  # ~1 min; prints every count beside "was N"
python etl/build_seed.py                       # ~1 min; the installer seed, from the model
```

Then start it again with the start-overlay skill, and check:

- the app-state `main` table counts are unchanged from the backup;
- `system_known_probe` did not shrink (a collapse there means a key changed under it);
- the overlay's startup lines resolve the current system.

## 6. Report

Say plainly: systems and bodies added, predictions deleted and added, how many resolved and how the calibration came out (with the caveats), anything excluded or dangling, and anything that needed a fix.
Quote every number from this run's output, never from memory.
