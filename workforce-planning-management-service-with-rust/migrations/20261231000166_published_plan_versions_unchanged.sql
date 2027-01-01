-- A published plan version is never edited (WPM-D212): a change is a new version.
CREATE OR REPLACE FUNCTION plan_versions_published_unchanged() RETURNS trigger AS $$
BEGIN
    RAISE EXCEPTION 'plan_versions: a published version is never changed'
        USING ERRCODE = 'integrity_constraint_violation';
END;
$$ LANGUAGE plpgsql;

DROP TRIGGER IF EXISTS plan_versions_published_no_change ON plan_versions;

CREATE TRIGGER plan_versions_published_no_change
    BEFORE UPDATE ON plan_versions
    FOR EACH ROW WHEN (OLD.state = 'published')
    EXECUTE FUNCTION plan_versions_published_unchanged();
