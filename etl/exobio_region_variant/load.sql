MERGE INTO main.exobio_region_variant AS t
USING transform.exobio_region_variant AS s
   ON t.region_id = s.region_id AND t.variant = s.variant
WHEN MATCHED AND (t.bodies IS DISTINCT FROM s.bodies
               OR t.expected IS DISTINCT FROM s.expected)
THEN UPDATE SET bodies = s.bodies,
                expected = s.expected
WHEN NOT MATCHED THEN INSERT
    (region_id, variant, bodies, expected)
VALUES
    (s.region_id, s.variant, s.bodies, s.expected);
