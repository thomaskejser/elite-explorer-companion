WITH {{GGG_CTE}},
scored AS (
  SELECT *,
         regexp_extract(system, {{PROCEDURAL}}, 1) AS sector,
         sqrt(pow(x - ?, 2) + pow(y - ?, 2) + pow(z - ?, 2)) AS dist_ly
  FROM ggg
)
SELECT system,
       type_label AS detail,
       dist_ly, FALSE AS dist_approx,
       count(*) OVER () AS kind_count,
       {{ROW_GGG}} AS row_grp,
       x, y, z, NULL::VARCHAR AS star_class
FROM scored
WHERE (CAST(? AS VARCHAR) IS NULL OR sector = ?)
  AND (CAST(? AS BIGINT) IS NULL OR sector IN (SELECT sector FROM {{MODEL}}.sector WHERE region_id = ?))
ORDER BY dist_ly IS NULL, dist_ly, system
LIMIT ?
