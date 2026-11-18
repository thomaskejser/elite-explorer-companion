WITH {{CONFIRMED_CTE}}
SELECT kind, x, coalesce(y, 0) AS y, z
FROM confirmed
WHERE x IS NOT NULL AND z IS NOT NULL
