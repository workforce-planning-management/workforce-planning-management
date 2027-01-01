-- Migration: **scenario versions and levers** (WPM-R261, WPM-D212, WPM-T566).
--
-- Stores scenario lineage (parent plan and version), editable draft levers, and
-- immutable numbered published versions with their preserved forecast snapshot (used for
-- side-by-side comparison and forecast accuracy under WPM-R265).
-- Aggregate and hypothetical only: NO person or worker columns (WPM-D26).

CREATE TABLE IF NOT EXISTS plan_versions (
    created_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    id SERIAL PRIMARY KEY,
    pid UUID NOT NULL UNIQUE,
    plan_pid UUID NOT NULL REFERENCES workforce_plans(pid) ON DELETE CASCADE,
    organization_ref VARCHAR NOT NULL,
    parent_plan_pid UUID NULL REFERENCES workforce_plans(pid) ON DELETE SET NULL,
    parent_version_number INTEGER NULL CHECK (parent_version_number IS NULL OR parent_version_number >= 1),
    version_number INTEGER NOT NULL CHECK (version_number >= 1),
    state VARCHAR NOT NULL CHECK (state IN ('draft', 'published')),
    levers JSONB NOT NULL DEFAULT '{}'::jsonb,
    forecast_snapshot JSONB NULL,
    published_by VARCHAR NULL,
    published_on DATE NULL,
    published_at TIMESTAMPTZ NULL,
    UNIQUE (plan_pid, version_number)
);

CREATE INDEX IF NOT EXISTS plan_versions_org_plan
    ON plan_versions (organization_ref, plan_pid, version_number);
