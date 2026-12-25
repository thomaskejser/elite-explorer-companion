SELECT count(*) FILTER (WHERE eligible),
       count(*) FILTER (WHERE eligible AND visited),
       count(*) FILTER (WHERE eligible AND NOT visited AND settled)
FROM (
  SELECT greatest({{RARE_MAX}}) >= {{MIN_RARE}} AS eligible,
         v.system IS NOT NULL AS visited,
         {{SEEN_CLASS}} IS NOT NULL AS settled
  FROM {{MODEL}}.system_predicted p
  {{SEEN_JOIN}}
  WHERE p.sector = ? AND {{UNGATED}}
) p
