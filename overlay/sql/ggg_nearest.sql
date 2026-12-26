WITH {{GGG_CTE}},
ranked AS (
  SELECT *,
         sqrt(pow(x - ?, 2) + pow(y - ?, 2) + pow(z - ?, 2)) AS dist_ly,
         row_number() OVER (PARTITION BY type_label ORDER BY sqrt(pow(x - ?, 2) + pow(y - ?, 2) + pow(z - ?, 2)), system) AS rn
  FROM ggg
)
SELECT row_number() OVER (ORDER BY dist_ly, system) AS rank,
       system,
       type_label,
       dist_ly, FALSE AS dist_approx,
       {{P_NULLS}},
       {{ROW_GGG}} AS row_grp,
       NULL::VARCHAR AS wide_text,
       detail, NULL::VARCHAR AS mass_code,
       NULL::VARCHAR AS boxel,
       x, y, z,
       NULL::DOUBLE AS dist_sol, NULL::VARCHAR AS star_class
FROM ranked
WHERE rn = 1
ORDER BY dist_ly, system
