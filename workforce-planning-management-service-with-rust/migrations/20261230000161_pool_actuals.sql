-- Migration: **pool-level actuals** (WPM-R260, WPM-D211, WPM-T564).
--
-- Aggregate actual FTE used per skill pool, demand source (EntityRef URN), and calendar month,
-- entered by the pool owner or received from project-portfolio-management through the bridge.
-- Holds NO person or worker column (per-person timesheets remain out of scope under WPM-D211).

CREATE TABLE IF NOT EXISTS pool_actuals (
    created_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    id SERIAL PRIMARY KEY,
    pid UUID NOT NULL UNIQUE,
    organization_ref VARCHAR NOT NULL,
    pool_pid UUID NOT NULL REFERENCES skill_pools(pid) ON DELETE CASCADE,
    source_ref VARCHAR NOT NULL CHECK (char_length(source_ref) BETWEEN 3 AND 200),
    month DATE NOT NULL CHECK (EXTRACT(DAY FROM month) = 1),
    actual_fte_centi INTEGER NOT NULL CHECK (actual_fte_centi >= 0),
    source VARCHAR NOT NULL CHECK (source IN ('pool_owner', 'ppm')),
    recorded_by VARCHAR NULL,
    recorded_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    UNIQUE (pool_pid, source_ref, month)
);

CREATE INDEX IF NOT EXISTS pool_actuals_org_pool_month
    ON pool_actuals (organization_ref, pool_pid, month);
