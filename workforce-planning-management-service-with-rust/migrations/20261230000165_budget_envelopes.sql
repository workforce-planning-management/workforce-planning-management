-- Migration: budget envelopes from financial planning (`WPM-R264`, `WPM-T571`).
-- Aggregate, dated, sourced monthly budget amounts per organization × cost centre × currency.
-- No person columns; no ledger posting.

CREATE TABLE IF NOT EXISTS budget_envelopes (
    created_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    id SERIAL PRIMARY KEY,
    pid UUID NOT NULL UNIQUE,
    organization_ref VARCHAR NOT NULL,
    cost_centre VARCHAR NOT NULL CHECK (length(btrim(cost_centre)) BETWEEN 1 AND 20),
    month DATE NOT NULL CHECK (EXTRACT(DAY FROM month) = 1),
    amount_minor BIGINT NOT NULL CHECK (amount_minor >= 0),
    currency VARCHAR(3) NOT NULL CHECK (currency ~ '^[A-Z]{3}$'),
    source VARCHAR NOT NULL CHECK (length(btrim(source)) BETWEEN 1 AND 120),
    effective_on DATE NOT NULL,
    recorded_by VARCHAR,
    UNIQUE (organization_ref, cost_centre, month, currency)
);

CREATE INDEX IF NOT EXISTS idx_budget_envelopes_org_month
    ON budget_envelopes (organization_ref, month);
