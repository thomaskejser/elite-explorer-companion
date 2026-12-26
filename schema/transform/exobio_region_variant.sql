CREATE SCHEMA IF NOT EXISTS transform;

DROP TABLE IF EXISTS transform.exobio_region_variant;

CREATE TABLE transform.exobio_region_variant (
    region_id BIGINT  NOT NULL,
    variant   VARCHAR NOT NULL,
    bodies    BIGINT  NOT NULL,
    expected  DOUBLE,
    PRIMARY KEY (region_id, variant),
    CHECK ((bodies = 0) = (expected IS NOT NULL))
);

INSERT INTO transform.exobio_region_variant
WITH sighting AS MATERIALIZED (
    SELECT DISTINCT r.region_id, v.species, v.variant, v.decided_by, c.id64, c.body
    FROM staging.canonn_codex_event c
    JOIN main.region r ON r.region_id = TRY_CAST(regexp_extract(c.region_name, '(\d+)', 1) AS BIGINT)
    JOIN main.exobio_variant v ON v.variant = regexp_replace(lower(c.name), '^\$|_name;$', '', 'g')
    WHERE c.hud_category = 'Biology' AND c.body IS NOT NULL
),
recorded AS (
    SELECT region_id, variant, count(*) AS bodies FROM sighting GROUP BY ALL
),
grown AS (
    SELECT region_id, species, count(DISTINCT (id64, body)) AS bodies
    FROM sighting
    WHERE decided_by <> 'none'
    GROUP BY ALL
),
native AS (
    SELECT region_id, species FROM grown WHERE bodies >= 3
),
placed AS MATERIALIZED (
    SELECT DISTINCT s.region_id, s.species, s.id64, s.body, b.atmosphere, b.body_type, b.temp_band
    FROM sighting s
    JOIN transform.exobio_body b ON b.system_id = s.id64 AND b.body = s.body
    WHERE s.decided_by <> 'none' AND b.temp_band IS NOT NULL
),
examined AS (
    SELECT region_id, atmosphere, body_type, temp_band, count(DISTINCT (id64, body)) AS bodies
    FROM placed
    GROUP BY ALL
),
held AS (
    SELECT p.species, p.atmosphere, p.body_type, p.temp_band, count(*) AS bodies
    FROM placed p
    SEMI JOIN native n ON n.region_id = p.region_id AND n.species = p.species
    GROUP BY ALL
),
chance AS (
    SELECT n.species, e.atmosphere, e.body_type, e.temp_band, sum(e.bodies) AS bodies
    FROM native n
    JOIN examined e USING (region_id)
    GROUP BY ALL
),
due AS (
    SELECT e.region_id, h.species, sum(e.bodies * h.bodies / c.bodies) AS due
    FROM examined e
    JOIN held h USING (atmosphere, body_type, temp_band)
    JOIN chance c USING (species, atmosphere, body_type, temp_band)
    GROUP BY ALL
),
grows AS (
    SELECT region_id, species, bodies::DOUBLE AS bodies, false AS unrecorded FROM grown WHERE bodies >= 3
    UNION ALL
    SELECT d.region_id, d.species, d.due, g.bodies IS NULL
    FROM due d
    LEFT JOIN grown g USING (region_id, species)
    WHERE d.due < 3 AND coalesce(g.bodies, 0) < 3
),
share AS (
    SELECT species, variant, bodies, bodies / sum(bodies) OVER (PARTITION BY species) AS share
    FROM main.exobio_variant
    WHERE decided_by <> 'none'
),
predicted AS (
    SELECT g.region_id, s.variant, round(g.bodies * s.share, 4) AS expected, g.unrecorded
    FROM grows g
    JOIN share s USING (species)
    WHERE s.bodies >= 3
      AND NOT EXISTS (SELECT 1 FROM recorded r WHERE r.region_id = g.region_id AND r.variant = s.variant)
)
SELECT region_id, variant, bodies, NULL FROM recorded
UNION ALL
SELECT region_id, variant, 0, expected FROM predicted WHERE expected >= 0.01 OR unrecorded;

COMMENT ON TABLE transform.exobio_region_variant IS
'TRANSFORM: main.exobio_region_variant as this load computes it. Rebuilt on every load, safe to drop. See main.exobio_region_variant for the method.';
COMMENT ON COLUMN transform.exobio_region_variant.region_id IS 'Region id from Canonn''s region_name token. Key part.';
COMMENT ON COLUMN transform.exobio_region_variant.variant IS 'main.exobio_variant.variant. Key part.';
COMMENT ON COLUMN transform.exobio_region_variant.bodies IS 'Sighted bodies in the region, 0 for a prediction.';
COMMENT ON COLUMN transform.exobio_region_variant.expected IS 'Sightings due by now for a prediction, 4 dp; NULL for a recorded row.';
