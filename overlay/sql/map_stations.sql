SELECT CASE WHEN large_pads > 0 THEN 'large' ELSE 'small' END AS pads, x, y, z
FROM {{MODEL}}.station
WHERE is_listed AND is_deep_space
ORDER BY large_pads DESC NULLS LAST, market_id
