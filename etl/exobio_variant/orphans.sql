SELECT t.variant
FROM main.exobio_variant t
WHERE NOT EXISTS (SELECT 1 FROM transform.exobio_variant s WHERE t.variant = s.variant)
ORDER BY ALL;
