CREATE SCHEMA IF NOT EXISTS transform;

DROP TABLE IF EXISTS transform.exobio_variant_odds;

CREATE TABLE transform.exobio_variant_odds (
    atmosphere     VARCHAR NOT NULL,
    body_type      VARCHAR NOT NULL,
    temp_band      INTEGER NOT NULL,
    star           VARCHAR NOT NULL,
    variant        VARCHAR NOT NULL,
    genus          VARCHAR NOT NULL,
    bodies         BIGINT  NOT NULL,
    share          DOUBLE  NOT NULL CHECK (share BETWEEN 0 AND 1),
    PRIMARY KEY (atmosphere, body_type, temp_band, star, variant)
);

INSERT INTO transform.exobio_variant_odds
WITH sighting AS (
    SELECT DISTINCT b.atmosphere, b.body_type, b.temp_band, b.star, b.system_id, b.body,
           s.genus, regexp_replace(lower(c.name), '^\$|_name;$', '', 'g') AS variant
    FROM transform.exobio_body b
    JOIN staging.canonn_codex_event c
      ON c.id64 = b.system_id AND c.body = b.body AND c.hud_category = 'Biology'
    JOIN main.exobio_species s ON s.species = split_part(c.english_name, ' - ', 1)
    WHERE b.temp_band IS NOT NULL AND c.name IS NOT NULL
),
cell AS (
    SELECT atmosphere, body_type, temp_band, coalesce(star, '*') AS star,
           count(DISTINCT (system_id, body)) AS codexed_bodies
    FROM sighting
    GROUP BY GROUPING SETS ((atmosphere, body_type, temp_band, star),
                            (atmosphere, body_type, temp_band))
),
per_variant AS (
    SELECT atmosphere, body_type, temp_band, coalesce(star, '*') AS star, variant,
           min(genus) AS genus,
           count(DISTINCT (system_id, body)) AS bodies
    FROM sighting
    GROUP BY GROUPING SETS ((atmosphere, body_type, temp_band, star, variant),
                            (atmosphere, body_type, temp_band, variant))
)
SELECT v.atmosphere, v.body_type, v.temp_band, v.star, v.variant, v.genus, v.bodies,
       round(v.bodies / c.codexed_bodies, 4)
FROM per_variant v
JOIN cell c USING (atmosphere, body_type, temp_band, star);

COMMENT ON TABLE transform.exobio_variant_odds IS
'TRANSFORM: main.exobio_variant_odds as this load computes it from transform.exobio_body, staging.canonn_codex_event and main.exobio_species. Rebuilt on every load, safe to drop. See main.exobio_variant_odds for what each column means.';
COMMENT ON COLUMN transform.exobio_variant_odds.atmosphere IS 'Spansh atmosphere_type. Key part.';
COMMENT ON COLUMN transform.exobio_variant_odds.body_type IS 'Spansh sub_type. Key part.';
COMMENT ON COLUMN transform.exobio_variant_odds.temp_band IS 'Temperature cell, kelvin. Key part.';
COMMENT ON COLUMN transform.exobio_variant_odds.star IS 'Arrival-star code, or ''*'' for the cell over every star. Key part.';
COMMENT ON COLUMN transform.exobio_variant_odds.variant IS 'The variant''s codex token, lower case, without $ and _name;. Key part.';
COMMENT ON COLUMN transform.exobio_variant_odds.genus IS 'main.exobio_species.genus of the variant''s species.';
COMMENT ON COLUMN transform.exobio_variant_odds.bodies IS 'Codexed bodies in the cell with a sighting of this variant.';
COMMENT ON COLUMN transform.exobio_variant_odds.share IS 'bodies over the cell''s codexed bodies, 4 dp.';
