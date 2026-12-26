SELECT
  (SELECT count(*) FROM transform.exobio_variant s
   WHERE NOT EXISTS (SELECT 1 FROM main.exobio_variant t WHERE t.variant = s.variant)),
  (SELECT count(*) FROM main.exobio_variant t
   JOIN transform.exobio_variant s USING (variant)
   WHERE t.species IS DISTINCT FROM s.species
      OR t.genus IS DISTINCT FROM s.genus
      OR t.entry IS DISTINCT FROM s.entry
      OR t.decided_by IS DISTINCT FROM s.decided_by
      OR t.material IS DISTINCT FROM s.material
      OR t.stars IS DISTINCT FROM s.stars
      OR t.planets IS DISTINCT FROM s.planets
      OR t.temp_low IS DISTINCT FROM s.temp_low
      OR t.temp_high IS DISTINCT FROM s.temp_high
      OR t.bodies IS DISTINCT FROM s.bodies);
