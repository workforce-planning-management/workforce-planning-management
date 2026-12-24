-- Migration: **when each scheduled job last succeeded** (WPM-T790), so the scheduler can make up a run that was missed while it was
-- stopped, and `/metrics.prom` can say how long ago each job last worked. A job's name and a time: no person, and nothing to erase.

CREATE TABLE IF NOT EXISTS scheduled_jobs (
                 job VARCHAR PRIMARY KEY CHECK (length(job) BETWEEN 1 AND 80),
                 succeeded_at TIMESTAMPTZ NOT NULL
             );
