-- WPM-T851. Keep historical duplicates (including each read state), but let
-- only the first row hold the event key. No other notification kind is unique.
ALTER TABLE notifications ADD COLUMN IF NOT EXISTS repeats_reminder BOOLEAN NOT NULL DEFAULT FALSE;

WITH ranked AS (
    SELECT id, row_number() OVER (
        PARTITION BY worker_pid, data->>'rota_pid', data->>'starts_on' ORDER BY id
    ) AS occurrence
    FROM notifications WHERE kind = 'on_call_reminder'
    UNION ALL
    SELECT id, row_number() OVER (
        PARTITION BY worker_pid, data->>'version_pid' ORDER BY id
    ) AS occurrence
    FROM notifications WHERE kind = 'policy_due'
)
UPDATE notifications AS n SET repeats_reminder = TRUE
FROM ranked WHERE n.id = ranked.id AND ranked.occurrence > 1;

CREATE UNIQUE INDEX IF NOT EXISTS notifications_one_turn
    ON notifications (worker_pid, (data->>'rota_pid'), (data->>'starts_on'))
    WHERE kind = 'on_call_reminder' AND NOT repeats_reminder;

CREATE UNIQUE INDEX IF NOT EXISTS notifications_one_policy_version
    ON notifications (worker_pid, (data->>'version_pid'))
    WHERE kind = 'policy_due' AND NOT repeats_reminder;
