WITH typed AS (
  SELECT sp.system, po.poi, sp.x, sp.y, sp.z,
         CASE WHEN po.poi_class = 'anomaly' THEN 'Anomaly'
              WHEN po.poi_class = 'guardian' THEN 'Guardian'
              WHEN po.poi_class = 'thargoid' THEN 'Thargoid'
              WHEN po.poi_class = 'gec' THEN 'Sight'
              WHEN po.poi_family = 'mineral_formation' THEN 'Crystals'
              WHEN po.poi_family = 'lagrange_cloud' THEN 'Cloud'
              WHEN po.poi_family = 'mollusc' THEN 'Mollusc'
              WHEN po.poi_family = 'plant' THEN 'Space tree'
              WHEN po.poi_family = 'seed_pod' THEN 'Seed pod' END AS type_label,
         sqrt(pow(sp.x - ?, 2) + pow(sp.y - ?, 2) + pow(sp.z - ?, 2)) AS dist_ly
  FROM {{MODEL}}.system_poi sp
  JOIN {{MODEL}}.poi po ON po.poi_id = sp.poi_id
  WHERE sp.x IS NOT NULL
    AND sp.system NOT IN (SELECT system FROM poi_visited)
    AND sp.system NOT IN (SELECT system FROM system_visited)
),
nearest AS (
  SELECT *
  FROM typed
  WHERE type_label IS NOT NULL
  QUALIFY row_number() OVER (PARTITION BY type_label ORDER BY dist_ly, system, poi) = 1
)
SELECT row_number() OVER (ORDER BY dist_ly, type_label) AS rank,
       system,
       type_label,
       dist_ly, FALSE AS dist_approx,
       {{P_NULLS}},
       {{ROW_POI}} AS row_grp,
       poi AS wide_text,
       poi AS detail, NULL::VARCHAR AS mass_code,
       NULL::VARCHAR AS boxel,
       x, y, z,
       NULL::DOUBLE AS dist_sol, NULL::VARCHAR AS star_class
FROM nearest ORDER BY dist_ly, type_label
