SELECT
  (SELECT count(*) FROM transform.exobio_region_variant s
   WHERE NOT EXISTS (SELECT 1 FROM main.exobio_region_variant t WHERE t.region_id = s.region_id AND t.variant = s.variant)),
  (SELECT count(*) FROM main.exobio_region_variant t
   JOIN transform.exobio_region_variant s USING (region_id, variant)
   WHERE t.bodies IS DISTINCT FROM s.bodies
      OR t.expected IS DISTINCT FROM s.expected);
