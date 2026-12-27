SELECT species AS name, terrain
FROM {{MODEL}}.exobio_species
WHERE terrain IS NOT NULL
UNION ALL
SELECT genus AS name, arg_max(terrain, (reported, terrain))
FROM (SELECT genus, terrain, sum(bodies_codexed) AS reported
      FROM {{MODEL}}.exobio_species
      WHERE terrain IS NOT NULL
      GROUP BY genus, terrain)
GROUP BY genus
