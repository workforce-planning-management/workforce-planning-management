-- Migration: **a worker's figures follow the worker rules in the database too** (WPM-R324, WPM-T769): FTE from 1 to 100, a salary that is
-- not negative, and a currency beside a salary.
--
-- A hire could store figures outside these rules, and a salary could once be stored with no currency. Such a row is not corrected here,
-- because the right figure is not known, and it must stay writable: it can still be corrected, ended or erased. Each is marked
-- `figures_before_rules` and the constraint leaves it alone. To find them:
--   SELECT pid, organization_ref, fte_percent FROM workers WHERE figures_before_rules AND deleted_at IS NULL;

ALTER TABLE workers ADD COLUMN IF NOT EXISTS figures_before_rules BOOLEAN NOT NULL DEFAULT FALSE;

UPDATE workers
   SET figures_before_rules = TRUE
 WHERE fte_percent NOT BETWEEN 1 AND 100
    OR salary_minor < 0
    OR (salary_minor IS NOT NULL AND salary_currency IS NULL);

ALTER TABLE workers ADD CONSTRAINT workers_figures_check CHECK (
    figures_before_rules
    OR (fte_percent BETWEEN 1 AND 100
        AND (salary_minor IS NULL OR (salary_minor >= 0 AND salary_currency IS NOT NULL))));
