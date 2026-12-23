-- Migration: a webhook secret's name has **one prefix on every database** (WPM-D221). The release after v0.1.4 changed the CHECK
-- inside migration 000085, so a database that had already run it kept the old rule and refused every new subscription, while a new
-- database had the new one. This gives both the same rule and moves stored names to the current prefix; the service still reads the
-- old variable names, with a warning.

ALTER TABLE webhook_subscriptions DROP CONSTRAINT IF EXISTS webhook_subscriptions_secret_ref_check;

UPDATE webhook_subscriptions
   SET secret_ref = regexp_replace(secret_ref, '^WPM_', 'WORKFORCE_PLANNING_MANAGEMENT_')
 WHERE secret_ref LIKE 'WPM\_%';

ALTER TABLE webhook_subscriptions ADD CONSTRAINT webhook_subscriptions_secret_ref_check
    CHECK (secret_ref ~ '^WORKFORCE_PLANNING_MANAGEMENT_WEBHOOK_SECRET_[A-Z0-9_]{1,60}$');
