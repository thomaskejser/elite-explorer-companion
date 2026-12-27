WITH service AS (
  SELECT CASE WHEN is_carrier THEN 2 ELSE 1 END AS rank,
         CASE WHEN is_carrier THEN 'UC CARR' ELSE 'UC' END AS type_label,
         CASE WHEN is_carrier THEN 'UC on a carrier' ELSE 'Universal Cartographics' END AS detail,
         system, station, x, y, z
  FROM {{MODEL}}.station
  WHERE is_listed AND has_universal_cartographics
    AND (NOT is_carrier OR last_reported >= now() - INTERVAL {{CARRIER_FRESH_DAYS}} DAY)
  UNION ALL
  SELECT 3, 'VISTA', 'Vista Genomics', system, station, x, y, z
  FROM {{MODEL}}.station
  WHERE is_listed AND has_vista_genomics AND NOT is_carrier
  UNION ALL
  SELECT 4, 'REPAIR', 'Large pad, repair, rearm', system, station, x, y, z
  FROM {{MODEL}}.station
  WHERE is_listed AND has_repair AND has_restock AND large_pads > 0 AND NOT is_carrier
  UNION ALL
  SELECT CASE technology_broker WHEN 'Human' THEN 5 ELSE 6 END,
         CASE technology_broker WHEN 'Human' THEN 'HUM TECH' ELSE 'GRD TECH' END,
         technology_broker || ' tech broker', system, station, x, y, z
  FROM {{MODEL}}.station_service
  WHERE is_listed AND technology_broker IS NOT NULL AND x IS NOT NULL
  UNION ALL
  SELECT CASE material_trader WHEN 'Raw' THEN 8 WHEN 'Manufactured' THEN 9 ELSE 10 END,
         CASE material_trader WHEN 'Raw' THEN 'RAW MAT' WHEN 'Manufactured' THEN 'MANU MAT' ELSE 'ENC MAT' END,
         material_trader || ' mat. trader', system, station, x, y, z
  FROM {{MODEL}}.station_service
  WHERE is_listed AND material_trader IS NOT NULL AND x IS NOT NULL
),
measured AS (
  SELECT *, sqrt(pow(x - ?, 2) + pow(y - ?, 2) + pow(z - ?, 2)) AS dist_ly FROM service
)
SELECT rank, system, type_label, dist_ly, FALSE AS dist_approx,
       {{P_NULLS}},
       {{ROW_SERVICE}} AS row_grp,
       station AS wide_text,
       detail, NULL::VARCHAR AS mass_code,
       NULL::VARCHAR AS boxel,
       x, y, z,
       NULL::DOUBLE AS dist_sol, NULL::VARCHAR AS star_class
FROM measured
QUALIFY row_number() OVER (PARTITION BY type_label ORDER BY dist_ly, station) = 1
ORDER BY rank
