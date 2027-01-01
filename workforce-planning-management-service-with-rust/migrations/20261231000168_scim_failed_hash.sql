-- The fingerprint of the body whose push last failed (WPM-T873, WPM-D288): a refusal holds back that body and nothing else, so a
-- later change to the person, above all that they have left, is still sent. A row refused before this migration has none, and is
-- tried once more.
ALTER TABLE scim_pushes
    ADD COLUMN IF NOT EXISTS failed_hash VARCHAR CHECK (failed_hash IS NULL OR length(failed_hash) = 64);
