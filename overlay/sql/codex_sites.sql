WITH {{CODEX_SITES_CTE}},
{{MY_CODEX_CTE}}
SELECT s.codex, s.label, s.system, s.x, s.y, s.z
FROM sites s
ANTI JOIN mine m ON m.region_id = s.region_id AND m.codex = s.codex
WHERE s.region_id = ?
ORDER BY s.system, s.codex
