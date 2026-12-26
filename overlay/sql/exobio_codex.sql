WITH mine AS (
    SELECT DISTINCT l.region_id, l.codex
    FROM (SELECT unnest(from_json(?, '[{"region_id": "BIGINT", "codex": "VARCHAR"}]')) AS l)
),
mine_species AS (
    SELECT DISTINCT m.region_id, v.species
    FROM mine m
    JOIN {{MODEL}}.exobio_variant v ON v.variant = m.codex
)
SELECT x.region_id, r.region, v.entry, v.species, v.decided_by, v.material, v.stars, v.planets, v.temp_low, v.temp_high,
       x.bodies, x.expected, m.codex IS NOT NULL AS logged, s.species IS NOT NULL AS species_logged
FROM {{MODEL}}.exobio_region_variant x
JOIN {{MODEL}}.exobio_variant v USING (variant)
JOIN {{MODEL}}.region r USING (region_id)
LEFT JOIN mine m ON m.region_id = x.region_id AND m.codex = x.variant
LEFT JOIN mine_species s ON s.region_id = x.region_id AND s.species = v.species
ORDER BY x.region_id, x.bodies DESC, x.expected DESC, v.entry
