logs AS (
  SELECT unnest(from_json(?, '[{"region_id": "BIGINT", "codex": "VARCHAR", "entry": "VARCHAR"}]')) AS l
),
mine AS (
  SELECT DISTINCT l.region_id, l.codex FROM logs
  UNION
  SELECT DISTINCT l.region_id, lower(l.entry) FROM logs
)
