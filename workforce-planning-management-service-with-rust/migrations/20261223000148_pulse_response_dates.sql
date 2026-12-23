-- A pulse response keeps the day it was given, not the moment (WPM-D20). The exact time equals the time other rows of the same
-- transaction carry, so it is not kept: both timestamps are the start of the day in UTC, for rows held already and by default.
-- The replay copies of earlier submissions go too; they live for one calendar day in any case.
DELETE FROM idempotency_keys k
 WHERE k.response_body = convert_to('{"submitted":true}', 'UTF8')
    OR EXISTS (SELECT 1 FROM pulse_responses r WHERE r.created_at = k.committed_at);

UPDATE pulse_responses
   SET created_at = submitted_on::timestamp AT TIME ZONE 'UTC',
       updated_at = submitted_on::timestamp AT TIME ZONE 'UTC';

ALTER TABLE pulse_responses
    ALTER COLUMN created_at SET DEFAULT date_trunc('day', now() AT TIME ZONE 'UTC') AT TIME ZONE 'UTC',
    ALTER COLUMN updated_at SET DEFAULT date_trunc('day', now() AT TIME ZONE 'UTC') AT TIME ZONE 'UTC';
