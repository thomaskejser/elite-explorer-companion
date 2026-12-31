SELECT species_key, cr_value
FROM {{MODEL}}.exobio_species
WHERE cr_value IS NOT NULL
