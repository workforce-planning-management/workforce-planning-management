-- Migration: a deleted skill or wellbeing entitlement gives its name back (WPM-T823). The name was unique over every row, deleted ones
-- included, so a name taken away could never be used again. It is now unique among the live rows only.

ALTER TABLE skills DROP CONSTRAINT IF EXISTS skills_name_key;

CREATE UNIQUE INDEX IF NOT EXISTS skills_live_name ON skills (name) WHERE deleted_at IS NULL;

ALTER TABLE wellbeing_entitlements DROP CONSTRAINT IF EXISTS wellbeing_entitlements_name_key;

CREATE UNIQUE INDEX IF NOT EXISTS wellbeing_entitlements_live_name ON wellbeing_entitlements (name) WHERE deleted_at IS NULL;
