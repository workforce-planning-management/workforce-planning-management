-- Migration: **an idempotency claim has an owner** (WPM-T668, WPM-R132). Each claim carries a random token. Storing the response,
-- and releasing the claim, are conditional on the token, so a request whose claim was taken over after it stalled can neither
-- overwrite nor delete its successor's claim. A handler that opts in also stores the replay response in its own transaction, under
-- the same condition, so a committed action always has its receipt. Rows from before this column have no token and are finished
-- or purged as before.

ALTER TABLE idempotency_keys ADD COLUMN IF NOT EXISTS claim_token UUID NULL;
