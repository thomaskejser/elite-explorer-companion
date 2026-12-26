WITH {{GGG_CTE}}
SELECT type_label, x, coalesce(y, 0) AS y, z
FROM ggg
WHERE z IS NOT NULL
