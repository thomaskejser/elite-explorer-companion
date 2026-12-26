CREATE TABLE IF NOT EXISTS exobio_variant (
    variant    VARCHAR NOT NULL PRIMARY KEY,
    species    VARCHAR NOT NULL,
    genus      VARCHAR NOT NULL,
    entry      VARCHAR NOT NULL,
    decided_by VARCHAR NOT NULL,
    material   VARCHAR,
    stars      VARCHAR,
    planets    VARCHAR,
    temp_low   INTEGER,
    temp_high  INTEGER,
    bodies     BIGINT  NOT NULL
);

COMMENT ON TABLE exobio_variant IS
'REFERENCE DIMENSION: one row per exobiology VARIANT Canonn holds a sighting of -- a species in one colour, the unit the codex records -- with what decides its colour and where its species lives. Built by etl/exobio_variant/refresh.py from staging.canonn_codex_event, main.exobio_species, main.system_body and transform.exobio_body. Read by the overlay''s Exobiology tab to say which stars or planets to look for.

WHAT DECIDES A COLOUR. The last part of the token is a star letter or an element, never both within one species.
  star: the class of the star the planet orbits. In systems with one star the letter follows the class, by species, on 99.9% of 850,000 sightings.
  material: one of antimony, polonium, ruthenium, technetium, tellurium, yttrium. A landable planet carries exactly one of the six, and it is the colour on every one of 7,406 sightings with known materials.
  pair: one of cadmium, mercury, molybdenum, niobium, tin, tungsten. A landable planet carries exactly two of the six and the colour is one of them, evenly split and not by abundance, on 2,211 sightings.
  none: the organism has no colour variants (brain trees, anemones, bark mounds and the like).

*** A SIGHTING LIST, NOT THE GAME''S LIST. *** A variant nobody has reported to Canonn has no row, and one with a single sighting can be a bad report: read bodies before trusting it.

Merged on variant and never deleted.';

COMMENT ON COLUMN exobio_variant.variant IS 'THE KEY: the codex token, lower case without the leading $ and the trailing _name;, e.g. ''codex_ent_stratum_07_m''. The form the overlay keys a journal CodexEntry Name by, and main.exobio_variant_odds.variant.';
COMMENT ON COLUMN exobio_variant.species IS 'main.exobio_species.species, matched on the token without its colour.';
COMMENT ON COLUMN exobio_variant.genus IS 'main.exobio_species.genus.';
COMMENT ON COLUMN exobio_variant.entry IS 'English codex name with its colour, ''Stratum Tectonicas - Green'': the commonest Canonn english_name of the token. For display.';
COMMENT ON COLUMN exobio_variant.decided_by IS 'What decides the colour: star, material, pair or none. See the table comment.';
COMMENT ON COLUMN exobio_variant.material IS 'The element that decides the colour, lower case, for material and pair. NULL otherwise.';
COMMENT ON COLUMN exobio_variant.stars IS 'Star classes as the game''s lower-case codex letters, comma separated, commonest first: o b a f g k m l t y, tts T Tauri, ae Herbig Ae/Be, d white dwarf, n neutron, w Wolf-Rayet, h black hole. For star, the classes of parent star that give this colour: the token''s own letter, and any class whose planets carry this colour on at least 80% of at least 5 sightings of the species in one-star systems (Stratum Araneamus grows its F colour round A, B and neutron stars). Otherwise the ARRIVAL-star classes holding at least 10% of the species'' sightings, which describe where it is reported and decide nothing.';
COMMENT ON COLUMN exobio_variant.planets IS 'The one or two commonest atmosphere and body-type pairs the species is sighted on, each at least 10% of its sightings, e.g. ''Thin Carbon dioxide, High metal content world''; semicolon separated. NULL for decided_by none: those organisms live mostly on airless bodies, which transform.exobio_body leaves out. Display text.';
COMMENT ON COLUMN exobio_variant.temp_low IS '5th percentile of the surface temperature of the species'' sighted bodies, kelvin. NULL as planets is.';
COMMENT ON COLUMN exobio_variant.temp_high IS '95th percentile of the surface temperature of the species'' sighted bodies, kelvin. NULL as planets is.';
COMMENT ON COLUMN exobio_variant.bodies IS 'Distinct (system, body) pairs with a Canonn sighting of this variant, galaxy-wide. Measures where players went; not a census.';
