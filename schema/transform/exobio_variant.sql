CREATE SCHEMA IF NOT EXISTS transform;

DROP TABLE IF EXISTS transform.exobio_variant;

CREATE TABLE transform.exobio_variant (
    variant    VARCHAR NOT NULL PRIMARY KEY,
    species    VARCHAR NOT NULL,
    genus      VARCHAR NOT NULL,
    entry      VARCHAR NOT NULL,
    decided_by VARCHAR NOT NULL CHECK (decided_by IN ('star', 'material', 'pair', 'none')),
    material   VARCHAR,
    stars      VARCHAR,
    planets    VARCHAR,
    temp_low   INTEGER,
    temp_high  INTEGER,
    bodies     BIGINT  NOT NULL CHECK (bodies > 0)
);

INSERT INTO transform.exobio_variant
WITH token AS (
    SELECT id64, body, english_name, regexp_replace(lower(name), '^\$|_name;$', '', 'g') AS variant
    FROM staging.canonn_codex_event
    WHERE hud_category = 'Biology' AND body IS NOT NULL AND name IS NOT NULL
),
species AS (
    SELECT species, genus, regexp_replace(lower(species_key), '^\$|_name;$', '', 'g') AS token
    FROM main.exobio_species
),
sighting AS MATERIALIZED (
    SELECT t.id64, t.body, t.variant, t.english_name, s.species, s.genus,
           CASE WHEN t.variant = s.token THEN NULL ELSE substr(t.variant, length(s.token) + 2) END AS suffix
    FROM token t
    JOIN species s ON s.token IN (t.variant, regexp_replace(t.variant, '_[a-z]+$', ''))
),
variant AS (
    SELECT variant, min(species) AS species, min(genus) AS genus, min(suffix) AS suffix,
           mode(english_name ORDER BY english_name) AS entry, count(DISTINCT (id64, body)) AS bodies
    FROM sighting
    GROUP BY variant
),
place AS MATERIALIZED (
    SELECT DISTINCT species, id64, body FROM sighting
),
class AS (
    SELECT body_id,
           CASE WHEN code = 'TTS' THEN 'tts'
                WHEN code = 'AeBe' THEN 'ae'
                WHEN code = 'N' THEN 'n'
                WHEN code IN ('H', 'SupermassiveBlackHole') THEN 'h'
                WHEN code LIKE 'D%' THEN 'd'
                WHEN code LIKE 'W%' THEN 'w'
                WHEN regexp_matches(code, '^[OBAFGKMLTY](_|$)') THEN lower(left(code, 1)) END AS letter
    FROM main.body
    WHERE type = 'star'
),
lone AS (
    SELECT b.system_id, any_value(c.letter) AS letter
    FROM main.system_body b
    JOIN class c ON c.body_id = b.body_id
    WHERE b.system_id IN (SELECT id64 FROM sighting)
    GROUP BY b.system_id
    HAVING count(*) = 1 AND any_value(c.letter) IS NOT NULL
),
seen AS (
    SELECT s.species, s.variant, l.letter, count(DISTINCT (s.id64, s.body)) AS n
    FROM sighting s
    JOIN lone l ON l.system_id = s.id64
    WHERE s.suffix IS NOT NULL
    GROUP BY ALL
),
gives AS (
    SELECT variant, letter, n
    FROM (SELECT *, n / sum(n) OVER (PARTITION BY species, letter) AS share,
                 sum(n) OVER (PARTITION BY species, letter) AS total
          FROM seen)
    WHERE share >= 0.8 AND total >= 5
),
parent AS (
    SELECT variant, string_agg(letter, ',' ORDER BY own DESC, n DESC, letter) AS stars
    FROM (SELECT v.variant, v.suffix AS letter, 1 AS own, 0 AS n FROM variant v WHERE v.suffix IS NOT NULL
          UNION ALL
          SELECT g.variant, g.letter, 0, g.n
          FROM gives g JOIN variant v USING (variant)
          WHERE g.letter <> v.suffix)
    GROUP BY variant
),
arrival AS (
    SELECT species, string_agg(letter, ',' ORDER BY n DESC, letter) AS stars
    FROM (SELECT p.species, c.letter, count(*) AS n, count(*) / sum(count(*)) OVER (PARTITION BY p.species) AS share
          FROM place p
          JOIN main.system_known k ON k.system_id = p.id64
          JOIN class c ON c.body_id = k.primary_star_body_id
          GROUP BY p.species, c.letter)
    WHERE share >= 0.1 AND letter IS NOT NULL
    GROUP BY species
),
home AS MATERIALIZED (
    SELECT p.species, b.atmosphere || ', ' || b.body_type AS planet, b.temp_k
    FROM place p
    JOIN transform.exobio_body b ON b.system_id = p.id64 AND b.body = p.body
),
planet AS (
    SELECT species, string_agg(planet, '; ' ORDER BY n DESC, planet) AS planets
    FROM (SELECT species, planet, count(*) AS n, count(*) / sum(count(*)) OVER (PARTITION BY species) AS share,
                 row_number() OVER (PARTITION BY species ORDER BY count(*) DESC, planet) AS place
          FROM home
          GROUP BY species, planet)
    WHERE share >= 0.1 AND place <= 2
    GROUP BY species
),
warmth AS (
    SELECT species, quantile_disc(temp_k, 0.05)::INTEGER AS low, quantile_disc(temp_k, 0.95)::INTEGER AS high
    FROM home
    GROUP BY species
),
decided AS (
    SELECT *,
           CASE WHEN suffix IS NULL THEN 'none'
                WHEN suffix IN ('antimony', 'polonium', 'ruthenium', 'technetium', 'tellurium', 'yttrium') THEN 'material'
                WHEN suffix IN ('cadmium', 'mercury', 'molybdenum', 'niobium', 'tin', 'tungsten') THEN 'pair'
                ELSE 'star' END AS decided_by
    FROM variant
)
SELECT d.variant, d.species, d.genus, d.entry, d.decided_by,
       CASE WHEN d.decided_by IN ('material', 'pair') THEN d.suffix END,
       CASE WHEN d.decided_by = 'star' THEN p.stars ELSE a.stars END,
       h.planets, w.low, w.high, d.bodies
FROM decided d
LEFT JOIN parent p USING (variant)
LEFT JOIN arrival a USING (species)
LEFT JOIN planet h ON h.species = d.species AND d.decided_by <> 'none'
LEFT JOIN warmth w ON w.species = d.species AND d.decided_by <> 'none';

COMMENT ON TABLE transform.exobio_variant IS
'TRANSFORM: main.exobio_variant as this load computes it. Rebuilt on every load, safe to drop. See main.exobio_variant for what each column means.';
COMMENT ON COLUMN transform.exobio_variant.variant IS 'The codex token, lower case, without $ and _name;. The key.';
COMMENT ON COLUMN transform.exobio_variant.species IS 'main.exobio_species.species of the token without its colour.';
COMMENT ON COLUMN transform.exobio_variant.genus IS 'main.exobio_species.genus.';
COMMENT ON COLUMN transform.exobio_variant.entry IS 'Commonest Canonn english_name of the token.';
COMMENT ON COLUMN transform.exobio_variant.decided_by IS 'star, material, pair or none.';
COMMENT ON COLUMN transform.exobio_variant.material IS 'The deciding element, NULL unless material or pair.';
COMMENT ON COLUMN transform.exobio_variant.stars IS 'Star class letters, comma separated: parent classes giving the colour, or common arrival classes where no star decides it.';
COMMENT ON COLUMN transform.exobio_variant.planets IS 'Up to two commonest atmosphere and body-type pairs of the species.';
COMMENT ON COLUMN transform.exobio_variant.temp_low IS '5th percentile surface temperature of the species, kelvin.';
COMMENT ON COLUMN transform.exobio_variant.temp_high IS '95th percentile surface temperature of the species, kelvin.';
COMMENT ON COLUMN transform.exobio_variant.bodies IS 'Distinct sighted bodies of the variant.';
