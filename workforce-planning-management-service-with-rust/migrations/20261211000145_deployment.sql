-- Migration: **a database knows whose it is** (WPM-R277, WPM-D220, WPM-T603). One row at most: the name of the deployment this
-- database serves and when it was bound. A service whose configured name is not this one does not start, and does not migrate.
-- The row is written by the first start with a name and changed only by the `deployment_rename` task. It holds no personal data.

CREATE TABLE IF NOT EXISTS deployment (
    only_row BOOLEAN PRIMARY KEY DEFAULT TRUE CHECK (only_row),
    name TEXT NOT NULL CHECK (name ~ '^[a-z][a-z0-9-]{0,63}$'),
    bound_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
