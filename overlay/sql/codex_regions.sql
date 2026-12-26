WITH mine AS (
    SELECT DISTINCT l.region_id, l.codex
    FROM (SELECT unnest(from_json(?, '[{"region_id": "BIGINT", "codex": "VARCHAR"}]')) AS l)
)
SELECT r.region_id, r.region, count(DISTINCT c.codex) AS entries, count(DISTINCT m.codex) AS logged
FROM {{MODEL}}.region r
LEFT JOIN {{MODEL}}.codex_sighting c ON c.region_id = r.region_id AND c.category <> 'Biology'
LEFT JOIN mine m ON m.region_id = c.region_id AND m.codex = c.codex
GROUP BY r.region_id, r.region
ORDER BY r.region
