MERGE INTO main.exobio_variant AS t
USING transform.exobio_variant AS s
   ON t.variant = s.variant
WHEN MATCHED AND (t.species IS DISTINCT FROM s.species
               OR t.genus IS DISTINCT FROM s.genus
               OR t.entry IS DISTINCT FROM s.entry
               OR t.decided_by IS DISTINCT FROM s.decided_by
               OR t.material IS DISTINCT FROM s.material
               OR t.stars IS DISTINCT FROM s.stars
               OR t.planets IS DISTINCT FROM s.planets
               OR t.temp_low IS DISTINCT FROM s.temp_low
               OR t.temp_high IS DISTINCT FROM s.temp_high
               OR t.bodies IS DISTINCT FROM s.bodies)
THEN UPDATE SET species = s.species,
                genus = s.genus,
                entry = s.entry,
                decided_by = s.decided_by,
                material = s.material,
                stars = s.stars,
                planets = s.planets,
                temp_low = s.temp_low,
                temp_high = s.temp_high,
                bodies = s.bodies
WHEN NOT MATCHED THEN INSERT
    (variant, species, genus, entry, decided_by, material, stars, planets, temp_low, temp_high, bodies)
VALUES
    (s.variant, s.species, s.genus, s.entry, s.decided_by, s.material, s.stars, s.planets, s.temp_low, s.temp_high, s.bodies);
