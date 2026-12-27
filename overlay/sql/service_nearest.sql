WITH service AS (
  SELECT CASE WHEN is_carrier THEN 2 ELSE 1 END AS rank,
         CASE WHEN is_carrier THEN 'UC CARR' ELSE 'UC' END AS type_label,
         CASE WHEN is_carrier THEN 'UC on a carrier' ELSE 'Universal Cartographics' END AS detail,
         system, station, x, y, z
  FROM {{MODEL}}.station
  WHERE is_listed AND has_universal_cartographics
    AND (NOT is_carrier OR last_reported >= now() - INTERVAL {{CARRIER_FRESH_DAYS}} DAY)
  UNION ALL
  SELECT CASE WHEN is_carrier THEN 4 ELSE 3 END,
         CASE WHEN is_carrier THEN 'VISTA CARR' ELSE 'VISTA' END,
         CASE WHEN is_carrier THEN 'Vista on a carrier' ELSE 'Vista Genomics' END,
         system, station, x, y, z
  FROM {{MODEL}}.station
  WHERE is_listed AND has_vista_genomics
    AND (NOT is_carrier OR last_reported >= now() - INTERVAL {{CARRIER_FRESH_DAYS}} DAY)
  UNION ALL
  SELECT 5, 'REPAIR', 'Large pad, repair, rearm', system, station, x, y, z
  FROM {{MODEL}}.station
  WHERE is_listed AND has_repair AND has_restock AND large_pads > 0 AND NOT is_carrier
  UNION ALL
  SELECT CASE technology_broker WHEN 'Human' THEN 6 ELSE 7 END,
         technology_broker,
         technology_broker || ' tech broker', system, station, x, y, z
  FROM {{MODEL}}.station_service
  WHERE is_listed AND technology_broker IS NOT NULL AND x IS NOT NULL
  UNION ALL
  SELECT CASE material_trader WHEN 'Raw' THEN 9 WHEN 'Manufactured' THEN 10 ELSE 11 END,
         material_trader,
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
