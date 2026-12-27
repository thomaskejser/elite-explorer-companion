WITH {{CODEX_SITES_CTE}},
here AS (
  SELECT ?::DOUBLE AS hx, ?::DOUBLE AS hy, ?::DOUBLE AS hz
),
{{MY_CODEX_CTE}},
kinds AS (
  SELECT region_id, codex, min(entry) AS entry, sum(systems)::BIGINT AS systems,
         arg_min(system, (coalesce(ly, 0), system)) AS nearest, min(ly) AS ly
  FROM (
    SELECT s.*, sqrt(pow(s.x - h.hx, 2) + pow(s.y - h.hy, 2) + pow(s.z - h.hz, 2)) AS ly
    FROM sites s, here h
  )
  GROUP BY region_id, codex
)
SELECT r.region_id, r.region, k.codex, k.entry, k.systems, k.nearest, k.ly,
       EXISTS (SELECT 1 FROM mine m WHERE m.region_id = k.region_id AND m.codex = k.codex) AS logged,
       EXISTS (SELECT 1 FROM mine m WHERE m.codex = k.codex) AS logged_anywhere
FROM {{MODEL}}.region r
LEFT JOIN kinds k USING (region_id)
ORDER BY r.region, k.ly, k.entry
