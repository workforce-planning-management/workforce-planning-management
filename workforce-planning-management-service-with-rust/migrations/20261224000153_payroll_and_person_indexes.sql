-- Migration: two indexes for reads that scanned a whole table (WPM-T789). A payroll run reads each person's live benefit enrolments,
-- and the only index led with the plan. Every request by `/api/me` finds the caller's records by `person_ref`, which had none.

CREATE INDEX IF NOT EXISTS benefit_enrollments_worker ON benefit_enrollments (worker_pid) WHERE deleted_at IS NULL;

CREATE INDEX IF NOT EXISTS workers_person_ref ON workers (person_ref) WHERE deleted_at IS NULL;
