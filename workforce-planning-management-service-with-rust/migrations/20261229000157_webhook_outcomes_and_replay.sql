-- Migration: three-outcome delivery states and audited batch replay (WPM-R249, WPM-R250, WPM-D197, WPM-D198).
--
-- Webhooks and SCIM classify each attempt as accepted, rejected (never retried), or deferred (retried up to the limit,
-- then marked given_up). Given-up webhook deliveries keep their original event_id and gain a replay_id when an
-- administrator selects them for replay. No payload body is stored.

ALTER TABLE webhook_deliveries
    DROP CONSTRAINT IF EXISTS webhook_deliveries_status_check;

UPDATE webhook_deliveries
   SET status = CASE WHEN attempts >= 10 THEN 'given_up' ELSE 'rejected' END
 WHERE status = 'failed';

ALTER TABLE webhook_deliveries
    ADD CONSTRAINT webhook_deliveries_status_check
    CHECK (status IN ('pending', 'delivered', 'rejected', 'given_up'));

ALTER TABLE webhook_deliveries
    ADD COLUMN IF NOT EXISTS replay_id UUID NULL;

CREATE INDEX IF NOT EXISTS webhook_deliveries_given_up
    ON webhook_deliveries (subscription_pid, id DESC)
    WHERE status = 'given_up';

ALTER TABLE scim_pushes
    ADD COLUMN IF NOT EXISTS status VARCHAR NOT NULL DEFAULT 'pending'
    CHECK (status IN ('pending', 'delivered', 'rejected', 'given_up'));

UPDATE scim_pushes
   SET status = CASE
                    WHEN pushed_at IS NOT NULL AND last_error IS NULL THEN 'delivered'
                    ELSE 'pending'
                END;
