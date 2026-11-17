CREATE TABLE IF NOT EXISTS exobio_variant_odds (
    atmosphere     VARCHAR NOT NULL,
    body_type      VARCHAR NOT NULL,
    temp_band      INTEGER NOT NULL,
    star           VARCHAR NOT NULL,
    variant        VARCHAR NOT NULL,
    genus          VARCHAR NOT NULL,
    bodies         BIGINT  NOT NULL,
    share          DOUBLE  NOT NULL,
    PRIMARY KEY (atmosphere, body_type, temp_band, star, variant)
);

COMMENT ON TABLE exobio_variant_odds IS
'DERIVED PREDICTION: which exobiology VARIANTS -- a species in one colour, the unit the codex records -- a landable thin-atmosphere planet carries, by the same cell as main.exobio_odds and main.exobio_genus_odds: atmosphere, body type, a 20 K temperature band and a star. One row per variant ever sighted in the cell. Built by etl/exobio_variant_odds/refresh.py from transform.exobio_body (which etl/exobio_odds/refresh.py builds), staging.canonn_codex_event and main.exobio_species. Read by the overlay to say whether a genus a body holds is likely a variant missing from the commander''s codex.

KEY. (atmosphere, body_type, temp_band, star, variant). Each cell also exists with star = ''*'', over every star.

*** A STAR DECIDES THE COLOUR OF MOST SPECIES. *** A variant''s codex token ends in a star letter (codex_ent_stratum_07_m) for most species of Aleoida, Bacterium (Aurasus, Alcyoneum, Cerbrus), Cactoida, Clypeus, Concha, Frutexa, Fonticulua, Osseus, Recepta, Stratum, Tubus and Tussock, and in an element (codex_ent_bacterial_04_antimony) for the rest, whose colour the planet''s materials decide. The letter follows the planet''s nearest parent star that is not a brown dwarf, which is the arrival star only when the planet orbits it, so a reader asking which colour a planet''s species take reads the cell of the star the planet orbits.

*** share IS AMONG BODIES WITH BIOLOGY *** -- bodies over the cell''s codexed bodies (main.exobio_odds.codexed_bodies), as in main.exobio_genus_odds. A body carries several variants, so shares do not sum to 1; the shares of one genus''s variants over their sum split that genus among its variants.

*** IT IS A SIGHTING RATE, NOT A CENSUS. *** Canonn records what commanders reported. Rank by it; do not quote it as how common a variant is.';

COMMENT ON COLUMN exobio_variant_odds.atmosphere IS 'Spansh atmosphere_type, as in main.exobio_odds. Key part.';
COMMENT ON COLUMN exobio_variant_odds.body_type IS 'Spansh sub_type, as in main.exobio_odds. Key part.';
COMMENT ON COLUMN exobio_variant_odds.temp_band IS 'Temperature cell, kelvin, as in main.exobio_odds. Key part.';
COMMENT ON COLUMN exobio_variant_odds.star IS 'Arrival-star code of the sighting''s system, or ''*'' for the cell over every star. Key part.';
COMMENT ON COLUMN exobio_variant_odds.variant IS 'The variant''s codex token, lower case without the leading $ and the trailing _name;, e.g. ''codex_ent_stratum_07_m'': the form the overlay keys a journal CodexEntry Name and a ScanOrganic Variant by. Key part.';
COMMENT ON COLUMN exobio_variant_odds.genus IS 'main.exobio_species.genus of the variant''s species, the English genus name SAASignalsFound Genus_Localised gives.';
COMMENT ON COLUMN exobio_variant_odds.bodies IS 'Codexed bodies in the cell with a Canonn sighting of this variant.';
COMMENT ON COLUMN exobio_variant_odds.share IS 'bodies / main.exobio_odds.codexed_bodies for the cell, 4 dp: the share of bodies WITH BIOLOGY carrying this variant.';
