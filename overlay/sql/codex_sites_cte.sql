page AS (
  SELECT CAST(? AS VARCHAR) AS category
),
reported AS (
  SELECT codex, entry, region_id, systems, system, x, y, z
  FROM {{MODEL}}.codex_sighting
  WHERE category = (SELECT category FROM page)
),
named AS (
  SELECT codex, min(entry) AS entry,
         replace(replace(replace(replace(lower(min(entry)), 'albidium ', 'albidum '), 'niveus ', 'niveum '),
                         'aurarius ', 'aurarium '), 'viridis ', 'viride ') AS name
  FROM reported
  GROUP BY codex
),
listed AS (
  SELECT p.poi, p.poi_class, m.region_id, sp.system, sp.x, sp.y, sp.z
  FROM {{MODEL}}.system_poi sp
  JOIN {{MODEL}}.poi p ON p.poi_id = sp.poi_id
  JOIN {{MODEL}}.region_map m
    ON m.z_row = floor((sp.z + 24105) * 83 / 4096)
   AND floor((sp.x + 49985) * 83 / 4096) BETWEEN m.x_start AND m.x_start + m.length - 1
  WHERE (SELECT category FROM page) = 'Phenomena'
    AND p.poi_class IN ('nsp', 'anomaly', 'gec')
    AND sp.x IS NOT NULL
),
places AS (
  SELECT codex, entry, entry AS label, 0 AS source, region_id, systems, system, x, y, z
  FROM reported
  UNION ALL
  SELECT coalesce(n.codex, lower(l.poi)), coalesce(n.entry, l.poi), coalesce(n.entry, l.poi), 1, l.region_id, 1, l.system, l.x, l.y, l.z
  FROM listed l
  LEFT JOIN named n ON n.name = lower(l.poi)
  WHERE l.poi_class <> 'gec'
  UNION ALL
  SELECT '{{CATALOG_SIGHTS}}', '{{CATALOG_SIGHTS}}', string_agg(DISTINCT l.poi, ', ' ORDER BY l.poi), 1, l.region_id, 1, l.system, max(l.x), max(l.y), max(l.z)
  FROM listed l
  WHERE l.poi_class = 'gec'
    AND l.system NOT IN (SELECT system FROM system_visited)
    AND l.system NOT IN (SELECT system FROM poi_visited)
  GROUP BY l.region_id, l.system
),
sites AS (
  SELECT codex, min(entry) AS entry, min(label) AS label,
         arg_min(region_id, (source, region_id)) AS region_id,
         CASE WHEN (SELECT category FROM page) = 'Phenomena' THEN 1 ELSE max(systems) END AS systems,
         system, max(x) AS x, max(y) AS y, max(z) AS z
  FROM places
  GROUP BY codex, system
)
