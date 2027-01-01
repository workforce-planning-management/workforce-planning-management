-- Migration: **the slack threshold is the organization's** (WPM-R259, WPM-D210, WPM-D286).
--
-- The share of supply under which a pool-month reports slack is set per organization, and each internal-first decision
-- records the share it was judged by. A decision made when the check could not tell has no matched figure (unknown, not
-- zero). Holds no person or worker columns.

ALTER TABLE capacity_settings
    ADD COLUMN IF NOT EXISTS slack_threshold_bp INTEGER NOT NULL DEFAULT 8000
        CHECK (slack_threshold_bp BETWEEN 1 AND 10000);

ALTER TABLE internal_first_decisions
    ADD COLUMN IF NOT EXISTS slack_threshold_bp INTEGER NULL
        CHECK (slack_threshold_bp BETWEEN 1 AND 10000);

ALTER TABLE internal_first_decisions
    ALTER COLUMN matched_slack_centi DROP NOT NULL;
