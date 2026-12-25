-- WPM-T830. An old calculation has no review snapshot. It must be reopened before approval.
ALTER TABLE payroll_runs ADD COLUMN IF NOT EXISTS calculation_revision UUID;

-- Only the exceptions awaiting review. No copy of a worker number, name, or amount.
CREATE TABLE IF NOT EXISTS payroll_exceptions (
    id BIGSERIAL PRIMARY KEY,
    run_pid UUID NOT NULL,
    worker_pid UUID NOT NULL,
    reason TEXT,
    plan TEXT,
    currency TEXT,
    CHECK ((reason IS NOT NULL AND plan IS NULL AND currency IS NULL)
        OR (reason IS NULL AND plan IS NOT NULL AND currency IS NOT NULL))
);
CREATE INDEX IF NOT EXISTS payroll_exceptions_run ON payroll_exceptions (run_pid, id);
CREATE INDEX IF NOT EXISTS payroll_exceptions_worker ON payroll_exceptions (worker_pid);
