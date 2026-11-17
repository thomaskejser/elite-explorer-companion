SELECT
  (SELECT count(*) FROM transform.exobio_variant_odds s
   WHERE NOT EXISTS (SELECT 1 FROM main.exobio_variant_odds t
                     WHERE t.atmosphere = s.atmosphere AND t.body_type = s.body_type
                       AND t.temp_band = s.temp_band AND t.star = s.star AND t.variant = s.variant)),
  (SELECT count(*) FROM main.exobio_variant_odds t
   JOIN transform.exobio_variant_odds s USING (atmosphere, body_type, temp_band, star, variant)
   WHERE t.genus  IS DISTINCT FROM s.genus
      OR t.bodies IS DISTINCT FROM s.bodies
      OR t.share  IS DISTINCT FROM s.share);
