ggg_known AS (
  SELECT system, min(detail) AS detail, max(x) AS x, max(y) AS y, max(z) AS z
  FROM (
    SELECT cs.system, cs.entry AS detail, cs.x, cs.y, cs.z
    FROM {{MODEL}}.codex_sighting cs
    WHERE cs.category = 'Planets' AND cs.codex LIKE 'codex_ent_green_%'
    UNION ALL
    SELECT sp.system, p.poi AS detail, sp.x, sp.y, sp.z
    FROM {{MODEL}}.system_poi sp
    JOIN {{MODEL}}.poi p USING (poi_id)
    WHERE p.poi_class = 'ggg'
  )
  WHERE x IS NOT NULL
    AND system NOT IN (SELECT system FROM system_visited)
  GROUP BY system
),
ggg_predicted AS (
  SELECT g.system, min(g.body) AS detail, max(g.x) AS x, max(g.y) AS y, max(g.z) AS z
  FROM {{MODEL}}.system_green_giant g
  WHERE g.x IS NOT NULL
    AND g.system NOT IN (SELECT system FROM system_visited)
    AND g.system NOT IN (SELECT system FROM ggg_known)
  GROUP BY g.system
),
ggg AS (
  SELECT 'GGG' AS type_label, * FROM ggg_known
  UNION ALL
  SELECT '~GGG' AS type_label, * FROM ggg_predicted
)
