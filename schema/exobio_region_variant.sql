CREATE TABLE IF NOT EXISTS exobio_region_variant (
    region_id BIGINT  NOT NULL,
    variant   VARCHAR NOT NULL,
    bodies    BIGINT  NOT NULL,
    expected  DOUBLE,
    PRIMARY KEY (region_id, variant)
);

COMMENT ON TABLE exobio_region_variant IS
'Which exobiology variants each galactic region holds: those Canonn has a sighting of there (bodies > 0), and those nobody has reported there but which SHOULD EXIST (bodies = 0). Built by etl/exobio_region_variant/refresh.py from staging.canonn_codex_event, main.exobio_variant and transform.exobio_body. Read by the overlay''s Exobiology tab, which sets it against the commander''s own CodexEntry journal events.

KEY. (region_id, variant).

HOW A VARIANT IS PREDICTED. The colour follows a star class or a material, which every region has, so a species that grows in a region should show every colour it shows elsewhere. A species counts as growing in a region when it has at least 3 sighted bodies there, or when so few suitable bodies have been examined there that fewer than 3 sightings are due, which leaves its absence unproven. Most absences are proven: about a third of the species grow in only some regions, and 639 of the 643 species-and-region pairs with no sighting were due at least 10. The variant itself needs 3 sighted bodies galaxy-wide.

HOW GOOD IT IS. Fitted on sightings before 2024-07-01 and read on those after: 78% of the 2,622 region-and-variant pairs first recorded later had been predicted. Of the predictions with expected at 1 or more, 83% were recorded within thirty months; between 0.1 and 1, 45%; between 0.01 and 0.1, 13%; below 0.01, 2%, and those are left out unless the whole species is unrecorded in the region.

Organisms with no colour variants are never predicted.

*** bodies IS A SIGHTING COUNT, NOT A CENSUS, *** and a pair resting on one or two bodies can be a bad report. A prediction that comes true is updated in place, since a sighting raises bodies above 0. A row the load no longer produces is left in place and reported.';

COMMENT ON COLUMN exobio_region_variant.region_id IS 'References region.region_id: the id in Canonn''s region_name token, the region the codex files the entry under. Key part.';
COMMENT ON COLUMN exobio_region_variant.variant IS 'References exobio_variant.variant. Key part.';
COMMENT ON COLUMN exobio_region_variant.bodies IS 'Distinct (system, body) pairs in the region with a Canonn sighting of the variant. 0 marks a PREDICTED row.';
COMMENT ON COLUMN exobio_region_variant.expected IS 'For a predicted row, the sightings due by now: the species'' sighted bodies in the region, or the number due where it has fewer than 3, times the variant''s share of the species'' sightings galaxy-wide; 4 dp. Rank by it. NULL for a recorded row.';
