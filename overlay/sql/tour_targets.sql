WITH {{CONFIRMED_CTE}},
stops AS (
  SELECT system, CASE {{ABBR_CASE}} END AS type_label, {{ROW_CONFIRMED}} AS row_grp,
         NULL::VARCHAR AS wide_text, star_class, x, y, z, 0 AS pick
  FROM confirmed
  WHERE x IS NOT NULL
    AND kind IN (SELECT unnest(string_split(?, chr(31))))
  UNION ALL
  SELECT sp.system, min(po.poi), {{ROW_POI}}, min(po.poi), NULL::VARCHAR,
         max(sp.x), max(sp.y), max(sp.z), 1
  FROM {{MODEL}}.system_poi sp
  JOIN {{MODEL}}.poi po ON po.poi_id = sp.poi_id
  WHERE sp.x IS NOT NULL
    AND '{{TOUR_POI}}' IN (SELECT unnest(string_split(?, chr(31))))
    AND sp.system NOT IN (SELECT system FROM poi_visited)
    AND sp.system NOT IN (SELECT system FROM system_visited)
  GROUP BY sp.system
),
near AS (
  SELECT *, sqrt(pow(x - ?, 2) + pow(y - ?, 2) + pow(z - ?, 2)) AS dist_ly
  FROM stops
)
SELECT system, type_label, dist_ly, FALSE AS dist_approx, row_grp, wide_text,
       wide_text AS detail, x, y, z, star_class
FROM near
WHERE dist_ly <= ?
QUALIFY row_number() OVER (PARTITION BY system ORDER BY pick) = 1
ORDER BY dist_ly, system
LIMIT ?
