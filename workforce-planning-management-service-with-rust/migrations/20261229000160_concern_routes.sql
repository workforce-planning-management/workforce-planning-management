-- Migration: directory of routes for raising a concern and owner-entered quarterly counts
-- (WPM-R298, WPM-D232, WPM-T658).
--
-- WPM holds NO concerns, NO worker links, NO case records, and NO psychological safety scores.
-- Only the directory of routes and quarterly summary counts entered by each route's owner.

CREATE TABLE IF NOT EXISTS concern_routes (
    created_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    id SERIAL PRIMARY KEY,
    pid UUID NOT NULL UNIQUE,
    organization_ref VARCHAR NOT NULL,
    name VARCHAR NOT NULL CHECK (char_length(btrim(name)) BETWEEN 1 AND 120),
    purpose VARCHAR NOT NULL CHECK (char_length(btrim(purpose)) BETWEEN 1 AND 500),
    confidentiality VARCHAR NOT NULL CHECK (confidentiality IN ('confidential', 'anonymous', 'named')),
    received_by VARCHAR NOT NULL CHECK (char_length(btrim(received_by)) BETWEEN 1 AND 120),
    expected_reply_business_days INTEGER NOT NULL CHECK (expected_reply_business_days BETWEEN 1 AND 365),
    contact_channel VARCHAR NOT NULL CHECK (char_length(btrim(contact_channel)) BETWEEN 1 AND 300),
    active BOOLEAN NOT NULL DEFAULT TRUE,
    recorded_by VARCHAR NULL
);

CREATE INDEX IF NOT EXISTS concern_routes_org
    ON concern_routes (organization_ref, active, name);

CREATE TABLE IF NOT EXISTS concern_route_quarterly_counts (
    created_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    id SERIAL PRIMARY KEY,
    route_pid UUID NOT NULL REFERENCES concern_routes (pid) ON DELETE CASCADE,
    quarter VARCHAR NOT NULL CHECK (quarter ~ '^[0-9]{4}-Q[1-4]$'),
    received INTEGER NOT NULL CHECK (received >= 0),
    answered_in_time INTEGER NOT NULL CHECK (answered_in_time >= 0 AND answered_in_time <= received),
    led_to_change INTEGER NOT NULL CHECK (led_to_change >= 0 AND led_to_change <= received),
    recorded_by VARCHAR NULL,
    UNIQUE (route_pid, quarter)
);
