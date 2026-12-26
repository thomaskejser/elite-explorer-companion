SELECT t.region_id, t.variant
FROM main.exobio_region_variant t
WHERE NOT EXISTS (SELECT 1 FROM transform.exobio_region_variant s WHERE t.region_id = s.region_id AND t.variant = s.variant)
ORDER BY ALL;
