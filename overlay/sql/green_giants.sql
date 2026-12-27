WITH {{GGG_CTE}}
SELECT system, type_label, detail, x, coalesce(y, 0) AS y, z
FROM ggg
WHERE z IS NOT NULL
ORDER BY type_label, system
