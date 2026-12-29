-- Migration: temporary cover arrangements on positions (WPM-R291, WPM-D131, WPM-T651).
--
-- Three distinct categories (`acting_up`, `secondment`, `interim`) share one post-level record
-- and are never merged in reports. Temporary cover never sets `positions.holder_worker_pid`
-- (WPM-D131: acting/temporary cover does not fill a vacancy in the establishment). No person
-- identifier or name is stored here, so no person can be ranked for having been kept in cover.

CREATE TABLE IF NOT EXISTS position_temporary_covers (
    created_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    id SERIAL PRIMARY KEY,
    pid UUID NOT NULL UNIQUE,
    position_pid UUID NOT NULL REFERENCES positions (pid) ON DELETE CASCADE,
    organization_ref VARCHAR NOT NULL,
    category VARCHAR NOT NULL CHECK (category IN ('acting_up', 'secondment', 'interim')),
    substantive_position_pid UUID NULL REFERENCES positions (pid) ON DELETE SET NULL,
    starts_on DATE NOT NULL,
    ends_on DATE NULL,
    actual_ended_on DATE NULL,
    end_plan VARCHAR NOT NULL CHECK (end_plan IN ('return', 'recruit', 'abolish', 'not_decided')),
    recorded_by VARCHAR NULL,
    CHECK (ends_on IS NULL OR ends_on >= starts_on),
    CHECK (actual_ended_on IS NULL OR actual_ended_on >= starts_on)
);

CREATE INDEX IF NOT EXISTS position_temporary_covers_position
    ON position_temporary_covers (position_pid, starts_on, id);

CREATE INDEX IF NOT EXISTS position_temporary_covers_org
    ON position_temporary_covers (organization_ref, position_pid, starts_on, id);
