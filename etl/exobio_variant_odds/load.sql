MERGE INTO main.exobio_variant_odds AS t
USING transform.exobio_variant_odds AS s
   ON t.atmosphere = s.atmosphere AND t.body_type = s.body_type
  AND t.temp_band = s.temp_band AND t.star = s.star AND t.variant = s.variant
WHEN MATCHED AND (t.genus  IS DISTINCT FROM s.genus
               OR t.bodies IS DISTINCT FROM s.bodies
               OR t.share  IS DISTINCT FROM s.share)
THEN UPDATE SET genus  = s.genus,
                bodies = s.bodies,
                share  = s.share
WHEN NOT MATCHED THEN INSERT
    (atmosphere, body_type, temp_band, star, variant, genus, bodies, share)
VALUES
    (s.atmosphere, s.body_type, s.temp_band, s.star, s.variant, s.genus, s.bodies, s.share);
