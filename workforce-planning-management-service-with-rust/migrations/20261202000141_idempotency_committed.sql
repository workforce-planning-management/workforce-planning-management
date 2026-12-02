-- Migration: **a claim knows its change committed** (WPM-T668, WPM-R132). The audit write of a keyed change also stamps its claim,
-- in the same transaction, so a change that committed always leaves that mark. A retry that finds a stamped claim with no stored
-- response is told the change already happened; it is never run a second time. Rows from before this column are unstamped.

ALTER TABLE idempotency_keys ADD COLUMN IF NOT EXISTS committed_at TIMESTAMPTZ NULL;
