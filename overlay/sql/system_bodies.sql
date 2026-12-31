WITH b AS (
  SELECT unnest(from_json(?, '[{"body":"VARCHAR","cls":"VARCHAR","atmo":"VARCHAR","temp":"DOUBLE","ls":"DOUBLE","landable":"BOOLEAN","volcanism":"VARCHAR","known":"BOOLEAN","bio":"INTEGER","geo":"INTEGER","genera":["VARCHAR"],"logged":"INTEGER","logged_genera":["VARCHAR"],"footfalled":"BOOLEAN","parent_star":"VARCHAR","variants":["VARCHAR"],"materials":["VARCHAR"],"dss":"DOUBLE","mapped":"BOOLEAN"}]'), recursive := true)
),
logged AS (
  SELECT unnest(from_json(?, '["VARCHAR"]')) AS codex
),
arrival AS (
  SELECT CAST(? AS VARCHAR) AS star
),
here AS (
  SELECT x.variant, v.species, x.bodies > 0 AS reported
  FROM {{MODEL}}.exobio_region_variant x
  JOIN {{MODEL}}.exobio_variant v USING (variant)
  WHERE x.region_id = CAST(? AS BIGINT)
),
reported AS (
  SELECT variant FROM here WHERE reported
  UNION
  SELECT codex FROM logged
),
classed AS (
  SELECT b.*,
         CASE cls WHEN 'High metal content body' THEN 'High metal content world'
                  WHEN 'Rocky ice body' THEN 'Rocky Ice world'
                  WHEN 'Metal rich body' THEN 'Metal-rich body'
                  WHEN 'Earthlike body' THEN 'Earth-like world'
                  ELSE cls END AS body_type,
         CAST(least(greatest(floor(temp / 20) * 20, 100), 440) AS INTEGER) AS temp_band,
         bio = 0 AND NOT coalesce(known, false) AND landable IS NOT FALSE AS unknown_bio,
         CASE WHEN footfalled = false AND landable IS NOT FALSE THEN {{FIRST_FOOTFALL_BONUS}} ELSE 1 END AS bonus,
         coalesce(parent_star, (SELECT star FROM arrival)) AS colour_star
  FROM b
),
keyed AS (
  SELECT *,
         CASE WHEN colour_star = 'AeBe' THEN 'ae'
              WHEN colour_star = 'TTS' THEN 'tts'
              WHEN colour_star[1] IN ('D', 'W') THEN lower(colour_star[1])
              ELSE lower(split_part(colour_star, '_', 1)) END AS colour_letter
  FROM classed
),
odds AS (
  SELECT k.body, o.star, o.bodies, o.p_bio, o.signals_bio, o.codexed_bodies, o.cr_species
  FROM keyed k
  JOIN {{MODEL}}.exobio_odds o
    ON lower(replace(replace(o.atmosphere, '-', ' '), 'Sulphur', 'Sulfur')) || ' atmosphere' = lower(k.atmo)
   AND o.body_type = k.body_type AND o.temp_band = k.temp_band
   AND o.star IN ((SELECT star FROM arrival), '*')
),
cell AS (
  SELECT body,
         coalesce(max(p_bio) FILTER (WHERE star <> '*' AND bodies >= {{EXOBIO_MIN_BODIES}}),
                  max(p_bio) FILTER (WHERE star = '*')) AS p_bio,
         coalesce(max(signals_bio) FILTER (WHERE star <> '*' AND bodies >= {{EXOBIO_MIN_BODIES}}),
                  max(signals_bio) FILTER (WHERE star = '*')) AS signals_bio,
         coalesce(max(cr_species) FILTER (WHERE star <> '*' AND codexed_bodies >= {{EXOBIO_MIN_CODEXED}}),
                  max(cr_species) FILTER (WHERE star = '*')) AS cr_species
  FROM odds
  GROUP BY body
),
gshare AS (
  SELECT k.body, g.genus, g.share, g.cr_genus
  FROM keyed k
  JOIN odds o ON o.body = k.body
  JOIN {{MODEL}}.exobio_genus_odds g
    ON lower(replace(replace(g.atmosphere, '-', ' '), 'Sulphur', 'Sulfur')) || ' atmosphere' = lower(k.atmo)
   AND g.body_type = k.body_type AND g.temp_band = k.temp_band AND g.star = o.star
  WHERE (o.star <> '*') = EXISTS (SELECT 1 FROM odds x
                                  WHERE x.body = k.body AND x.star <> '*'
                                    AND x.codexed_bodies >= {{EXOBIO_MIN_CODEXED}})
),
gname AS (
  SELECT genus, min(genus_key) AS genus_key, round(avg(cr_value)) AS cr
  FROM {{MODEL}}.exobio_species
  GROUP BY genus
),
named_genus AS (
  SELECT k.body, n.genus
  FROM (SELECT body, unnest(genera) AS name FROM keyed) k
  JOIN gname n ON k.name IN (n.genus, n.genus_key)
),
codexed_genus AS (
  SELECT DISTINCT s.genus
  FROM {{MODEL}}.exobio_species s
  JOIN logged l
    ON starts_with(l.codex || '_', regexp_replace(lower(s.species_key), '^\$|_name;$', '', 'g') || '_')
),
colour_cell AS (
  SELECT k.body, o.star
  FROM keyed k
  JOIN {{MODEL}}.exobio_odds o
    ON lower(replace(replace(o.atmosphere, '-', ' '), 'Sulphur', 'Sulfur')) || ' atmosphere' = lower(k.atmo)
   AND o.body_type = k.body_type AND o.temp_band = k.temp_band
   AND o.star IN (k.colour_star, (SELECT star FROM arrival), '*')
  QUALIFY row_number() OVER (PARTITION BY k.body
                             ORDER BY CASE WHEN o.star = k.colour_star AND o.codexed_bodies >= {{EXOBIO_MIN_CODEXED}} THEN 0
                                           WHEN o.star <> '*' AND o.codexed_bodies >= {{EXOBIO_MIN_CODEXED}} THEN 1
                                           WHEN o.star = '*' THEN 2
                                           ELSE 3 END) = 1
),
seen_variant AS (
  SELECT k.body, s.genus, bool_or(l.codex IS NULL) AS new, bool_or(k.variant NOT IN (SELECT variant FROM reported)) AS rare
  FROM (SELECT body, unnest(variants) AS variant FROM keyed) k
  JOIN {{MODEL}}.exobio_species s
    ON starts_with(k.variant || '_', regexp_replace(lower(s.species_key), '^\$|_name;$', '', 'g') || '_')
  LEFT JOIN logged l ON l.codex = k.variant
  GROUP BY k.body, s.genus
),
sampled AS (
  SELECT k.body, k.body_type, k.atmo, k.temp_band, k.temp, k.colour_letter, k.variant, s.genus, s.species, d.decided_by
  FROM (SELECT body, body_type, atmo, temp_band, temp, colour_letter, unnest(variants) AS variant FROM keyed) k
  JOIN {{MODEL}}.exobio_species s
    ON starts_with(k.variant || '_', regexp_replace(lower(s.species_key), '^\$|_name;$', '', 'g') || '_')
  JOIN (SELECT species, min(decided_by) AS decided_by FROM {{MODEL}}.exobio_variant GROUP BY species) d USING (species)
  WHERE d.decided_by IN ('star', 'none')
),
alike AS (
  SELECT k.body, s.genus, s.species, k.colour_letter,
         CASE WHEN s.decided_by = 'none' OR s.colour_letter = k.colour_letter THEN s.variant END AS variant
  FROM keyed k
  JOIN named_genus n USING (body)
  JOIN sampled s ON s.genus = n.genus AND s.body <> k.body
                AND s.body_type = k.body_type AND s.atmo = k.atmo AND s.temp_band = k.temp_band
  QUALIFY row_number() OVER (PARTITION BY k.body, s.genus ORDER BY abs(s.temp - k.temp), s.body) = 1
),
star_variant AS (
  SELECT species, letter, variant
  FROM (SELECT species, unnest(string_split(stars, ',')) AS letter, variant, bodies
        FROM {{MODEL}}.exobio_variant
        WHERE decided_by = 'star')
  QUALIFY row_number() OVER (PARTITION BY species, letter ORDER BY bodies DESC, variant) = 1
),
alike_new AS (
  SELECT a.body, a.genus, coalesce(a.variant, v.variant) NOT IN (SELECT codex FROM logged) AS new,
         coalesce(a.variant, v.variant) NOT IN (SELECT variant FROM reported) AS rare
  FROM alike a
  LEFT JOIN star_variant v ON v.species = a.species AND v.letter = a.colour_letter
),
species_share AS (
  SELECT c.body, v.genus, e.species, e.decided_by, sum(v.share) AS share,
         coalesce(sum(v.share) FILTER (WHERE v.variant NOT IN (SELECT codex FROM logged)), 0) / sum(v.share) AS cell_missing
  FROM colour_cell c
  JOIN keyed k USING (body)
  JOIN {{MODEL}}.exobio_variant_odds v
    ON lower(replace(replace(v.atmosphere, '-', ' '), 'Sulphur', 'Sulfur')) || ' atmosphere' = lower(k.atmo)
   AND v.body_type = k.body_type AND v.temp_band = k.temp_band AND v.star = c.star
  LEFT JOIN {{MODEL}}.exobio_variant e ON e.variant = v.variant
  GROUP BY ALL
),
colours AS (
  SELECT s.body, s.species, v.variant
  FROM species_share s
  JOIN keyed k USING (body)
  JOIN star_variant v ON v.species = s.species AND v.letter = k.colour_letter
  WHERE s.decided_by = 'star'
  UNION ALL
  SELECT s.body, s.species, v.variant
  FROM species_share s
  JOIN keyed k USING (body)
  JOIN {{MODEL}}.exobio_variant v ON v.species = s.species AND list_contains(k.materials, v.material)
  WHERE s.decided_by NOT IN ('star', 'none')
),
coloured AS (
  SELECT body, species,
         avg(CAST(variant NOT IN (SELECT codex FROM logged) AS INTEGER)) AS missing,
         avg(CAST(variant NOT IN (SELECT variant FROM reported) AS INTEGER)) AS unreported
  FROM colours
  GROUP BY body, species
),
variant_odds AS (
  SELECT s.body, s.genus,
         round(sum(s.share * coalesce(c.missing, s.cell_missing)) / sum(s.share), 6) AS p_new,
         sum(s.share * coalesce(c.unreported, 0)) FILTER (WHERE s.species IN (SELECT species FROM here WHERE reported))
           / sum(s.share) FILTER (WHERE s.species IN (SELECT species FROM here WHERE reported)) AS p_rare
  FROM species_share s
  LEFT JOIN coloured c USING (body, species)
  GROUP BY s.body, s.genus
),
done_genus AS (
  SELECT k.body, n.genus
  FROM (SELECT body, unnest(logged_genera) AS name FROM keyed) k
  JOIN gname n ON k.name IN (n.genus, n.genus_key)
),
picks AS (
  SELECT c.body, c.genus, NULL::DOUBLE AS chance, coalesce(s.cr_genus, n.cr) * k.bonus AS cr
  FROM named_genus c
  JOIN keyed k USING (body)
  JOIN gname n USING (genus)
  LEFT JOIN gshare s USING (body, genus)
  UNION ALL
  SELECT s.body, s.genus, CASE WHEN k.bio > 0 THEN s.share ELSE c.p_bio * s.share END, s.cr_genus * k.bonus
  FROM gshare s
  JOIN keyed k USING (body)
  LEFT JOIN cell c USING (body)
  WHERE NOT EXISTS (SELECT 1 FROM named_genus n WHERE n.body = s.body)
    AND (k.bio > k.logged OR k.unknown_bio)
),
remaining AS (
  SELECT *
  FROM picks p
  WHERE NOT EXISTS (SELECT 1 FROM done_genus d WHERE d.body = p.body AND d.genus = p.genus)
    AND (chance IS NULL OR chance >= {{GENUS_MIN_CHANCE}})
  QUALIFY chance IS NULL
       OR row_number() OVER (PARTITION BY body ORDER BY chance DESC, genus) <= {{GENUS_ROWS}}
),
genera AS (
  SELECT body,
         string_agg(genus || '|' || coalesce(CAST(round(chance, 3) AS VARCHAR), '') || '|' || coalesce(CAST(CAST(cr AS BIGINT) AS VARCHAR), '')
                    || '|' || CASE WHEN coalesce(sv.new, al.new, vo.p_new >= {{VARIANT_NEW_SHARE}}, genus NOT IN (SELECT genus FROM codexed_genus)) THEN 'new' ELSE '' END
                    || '|' || CASE WHEN coalesce(sv.new, al.new, vo.p_new >= {{VARIANT_SURE_SHARE}}, genus NOT IN (SELECT genus FROM codexed_genus)) THEN 'sure' ELSE '' END
                    || '|' || CASE WHEN chance IS NULL AND coalesce(sv.rare, al.rare, vo.p_rare >= {{VARIANT_RARE_SHARE}}) THEN 'rare' ELSE '' END,
                    ';' ORDER BY chance DESC NULLS FIRST, cr DESC, genus) AS genera,
         sum(cr) FILTER (WHERE chance IS NULL) AS confirmed_cr,
         count(*) AS shown
  FROM remaining
  LEFT JOIN seen_variant sv USING (body, genus)
  LEFT JOIN alike_new al USING (body, genus)
  LEFT JOIN variant_odds vo USING (body, genus)
  GROUP BY body
),
geology AS (
  SELECT DISTINCT codex FROM {{MODEL}}.codex_sighting WHERE category = 'Geology'
),
erupting AS (
  SELECT body, body_type,
         replace(replace(replace(regexp_replace(lower(volcanism), '^(major|minor) | volcanism$', '', 'g'),
                                 'metallic magma', 'iron magma'), 'rocky magma', 'silicate magma'), ' ', '') AS material
  FROM keyed
  WHERE geo > 0 AND volcanism IS NOT NULL
),
unlogged AS (
  SELECT e.body, bool_or(l.codex IS NULL) AS geo_new
  FROM erupting e
  JOIN geology g ON ends_with(g.codex, '_' || e.material)
                AND starts_with(g.codex, 'codex_ent_ice') = (e.body_type IN ('Icy body', 'Rocky Ice world'))
  LEFT JOIN logged l ON l.codex = g.codex
  GROUP BY e.body
),
poi_on AS (
  SELECT body, count(DISTINCT poi_id) AS pois
  FROM {{MODEL}}.body_poi
  WHERE system_id = ?
  GROUP BY body
),
valued AS (
  SELECT k.body, k.body_type, k.ls, k.bio, k.logged, k.geo, k.dss,
         coalesce(k.mapped, false) AS mapped,
         coalesce(po.pois, 0) AS pois,
         k.bonus > 1 AS first_footfall,
         CASE WHEN k.unknown_bio THEN c.p_bio END AS chance,
         CASE WHEN g.confirmed_cr IS NOT NULL THEN g.confirmed_cr
              WHEN k.bio > 0 THEN greatest(k.bio - k.logged, 0) * c.cr_species * k.bonus
              WHEN k.unknown_bio THEN c.p_bio * c.signals_bio * c.cr_species * k.bonus END AS cr,
         g.genera,
         u.geo_new,
         k.bio > k.logged AND NOT EXISTS (SELECT 1 FROM named_genus n WHERE n.body = k.body) AS bio_left,
         coalesce(g.shown, 0) > 0 AS genera_left
  FROM keyed k
  LEFT JOIN cell c USING (body)
  LEFT JOIN genera g USING (body)
  LEFT JOIN unlogged u USING (body)
  LEFT JOIN poi_on po USING (body)
),
worth AS (
  SELECT *
  FROM valued
  WHERE genera_left OR bio_left OR (chance > 0 AND cr > 0) OR (geo > 0 AND geo_new) OR pois > 0
     OR (dss >= ? AND NOT mapped)
)
SELECT body,
       CASE body_type WHEN 'Earth-like world' THEN 'Earth-like'
                      WHEN 'High metal content world' THEN 'HMC'
                      WHEN 'Rocky Ice world' THEN 'Rocky ice'
                      WHEN 'Rocky body' THEN 'Rocky'
                      WHEN 'Icy body' THEN 'Icy'
                      WHEN 'Metal-rich body' THEN 'Metal-rich'
                      ELSE coalesce(body_type, '') END AS kind,
       ls, bio, logged, geo, first_footfall, chance, round(cr) AS cr, genera, geo_new, pois, dss
FROM worth
ORDER BY CASE WHEN genera_left OR bio_left THEN 0 WHEN chance > 0 THEN 1 ELSE 2 END,
         cr DESC NULLS LAST, dss DESC NULLS LAST, geo DESC, ls NULLS LAST, body
LIMIT {{SYSTEM_BODY_ROWS}};
