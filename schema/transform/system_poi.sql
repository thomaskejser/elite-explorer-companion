CREATE SCHEMA IF NOT EXISTS transform;

DROP TABLE IF EXISTS transform.system_poi;

CREATE TABLE transform.system_poi (
    system_id BIGINT  NOT NULL,
    poi_id    INTEGER NOT NULL,
    system    VARCHAR NOT NULL CHECK (trim(system) <> ''),
    sector    VARCHAR NOT NULL,
    x         DOUBLE,
    y         DOUBLE,
    z         DOUBLE,
    PRIMARY KEY (system_id, poi_id)
);

INSERT INTO transform.system_poi (system_id, poi_id, system, sector, x, y, z)
SELECT DISTINCT k.system_id, e.poi_id,
       CASE WHEN k.sector_id = 0 THEN k.system_in_sector
            ELSE sc.sector || ' ' || k.system_in_sector END,
       sc.sector, k.x, k.y, k.z
FROM staging.poi_event e
JOIN main.system_known k ON k.system_id = e.system_id
JOIN main.sector sc      ON sc.sector_id = k.sector_id;


COMMENT ON TABLE transform.system_poi IS
'TRANSFORM: every (system, POI kind) pair a catalogue observation resolves to, shaped exactly as main.system_poi merges it. Rebuilt on every load -- derived, never edited, safe to drop.

*** IT READS staging.poi_event, NOT THE poi_id COLUMNS. *** system_known.poi_id and system_body.poi_id each hold ONE kind, the rarest (common/poi_link.py), so a system with a K10 anomaly and a green gas giant shows only the anomaly there. Built from those columns this table held 68,470 of the 181,702 pairs the observations resolve to, and the overlay never offered the giant. etl/system_poi/load.py rebuilds staging.poi_event itself, so the pairs are as fresh as the staged catalogues.

DISTINCT on purpose: many reports of one kind in one system, system-level or on several bodies, yield one row. The primary key holds that to account.';

COMMENT ON COLUMN transform.system_poi.system_id IS
'Copied from main.system_known.system_id, never reallocated. Not the game''s id64.';

COMMENT ON COLUMN transform.system_poi.poi_id IS
'The POI kind, from staging.poi_event. Part of the key: one system can hold several kinds, each its own row.';

COMMENT ON COLUMN transform.system_poi.system IS
'The FULL, PASTEABLE system name, composed HERE and nowhere else. *** THIS IS THE ONE PLACE ETL.md''S BAN ON CONCATENATING SECTOR IS LIFTED *** -- the overlay needs a name a commander can paste into the galaxy map. sector_id = 0 is handled explicitly, because blind concatenation yields "crafted Charick Drift", which the map rejects, and 581 POI systems were hit by exactly that.';

COMMENT ON COLUMN transform.system_poi.sector IS
'The sector NAME, copied from main.sector. ''crafted'' for hand-named systems -- that is a sentinel collecting hand-named systems galaxy-wide, not a place. NOT NULL here: sector_id is NOT NULL and the join is an inner one, so a missing sector row means the model is broken and must fail rather than write a nameless POI.';

COMMENT ON COLUMN transform.system_poi.x IS
'The SYSTEM''S galactic x in ly, copied from main.system_known -- never the body''s, which the model does not hold. NULL where system_known has no position, in which case the row cannot be ranked by distance.';

COMMENT ON COLUMN transform.system_poi.y IS 'System galactic y in ly. See x.';
COMMENT ON COLUMN transform.system_poi.z IS 'System galactic z in ly. See x.';
