-- Migration: **one live payroll run for an organization and month** (WPM-R322, WPM-T767).
--
-- A database may already hold several runs for one month. None is deleted or changed in status, because a paid run is a record of
-- what was paid. The run that got furthest (paid, then approved, calculated, draft; the oldest among equals) keeps the month, and
-- each other one is marked `repeats_month`: it can be read, and the service does not calculate, approve or pay it.

ALTER TABLE payroll_runs ADD COLUMN IF NOT EXISTS repeats_month BOOLEAN NOT NULL DEFAULT FALSE;

UPDATE payroll_runs
   SET repeats_month = TRUE
  FROM (SELECT id, row_number() OVER (
                       PARTITION BY organization_ref, period_start, period_end
                       ORDER BY array_position(ARRAY['paid', 'approved', 'calculated', 'draft'], status::text), id) AS place
          FROM payroll_runs
         WHERE deleted_at IS NULL) ranked
 WHERE ranked.id = payroll_runs.id AND ranked.place > 1;

CREATE UNIQUE INDEX IF NOT EXISTS payroll_runs_one_a_month_idx
    ON payroll_runs (organization_ref, period_start, period_end)
    WHERE deleted_at IS NULL AND NOT repeats_month;
