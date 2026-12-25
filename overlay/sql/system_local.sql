SELECT system, cr_expected, candidate_bodies, unmapped_bodies, worked_bodies, year(last_reported) AS reported
FROM {{MODEL}}.system_exobio
WHERE system_id = ? OR (? IS NULL AND system = ?);
SELECT (SELECT count(*) FROM {{MODEL}}.system_green_giant WHERE system_id = ? OR (? IS NULL AND system = ?)) AS green,
       (SELECT count(DISTINCT poi_id) FROM {{MODEL}}.system_poi WHERE system_id = ? OR (? IS NULL AND system = ?)) AS pois;
