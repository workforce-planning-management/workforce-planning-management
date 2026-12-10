-- At most one live payslip per payroll run and worker (WPM-R13, WPM-T720).
CREATE UNIQUE INDEX IF NOT EXISTS payslips_live_run_worker_idx
    ON payslips (run_pid, worker_pid)
    WHERE deleted_at IS NULL;
