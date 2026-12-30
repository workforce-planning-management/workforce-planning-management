-- Migration: **internal-first decisions** (WPM-R259, WPM-D210, WPM-T563).
--
-- Records decisions made after checking internal slack for a partner commitment request
-- or contractor requisition. Proceeding despite internal slack requires a recorded reason
-- stored here; the audit log records only the decision and matched slack, never the reason text.
-- Holds NO person or worker columns.

CREATE TABLE IF NOT EXISTS internal_first_decisions (
    created_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    id SERIAL PRIMARY KEY,
    pid UUID NOT NULL UNIQUE,
    organization_ref VARCHAR NOT NULL,
    request_kind VARCHAR NOT NULL CHECK (request_kind IN ('partner_request', 'contractor_requisition')),
    request_ref VARCHAR NULL CHECK (request_ref IS NULL OR char_length(request_ref) BETWEEN 1 AND 200),
    pool_pid UUID NULL REFERENCES skill_pools(pid) ON DELETE SET NULL,
    role_profile_pid UUID NULL REFERENCES role_profiles(pid) ON DELETE SET NULL,
    month DATE NOT NULL CHECK (EXTRACT(DAY FROM month) = 1),
    requested_fte_centi BIGINT NOT NULL CHECK (requested_fte_centi >= 1),
    matched_slack_centi BIGINT NOT NULL CHECK (matched_slack_centi >= 0),
    decision VARCHAR NOT NULL CHECK (decision IN ('proceed', 'use_internal')),
    reason TEXT NULL CHECK (reason IS NULL OR char_length(reason) <= 500),
    decided_by VARCHAR NULL,
    decided_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE INDEX IF NOT EXISTS internal_first_decisions_org_decided
    ON internal_first_decisions (organization_ref, decided_at DESC, id DESC);
