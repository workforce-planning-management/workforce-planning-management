-- Migration: append-only requisition status history (WPM-R292, WPM-R1, WPM-D234, WPM-D235, WPM-T650).
--
-- Every status move of a requisition is appended and never changed or deleted. Existing requisitions
-- receive one backfilled row with `start_known = FALSE` so their stage start is reported as unknown,
-- never zero (WPM-D234). No person is named in the table (WPM-D231).

CREATE TABLE IF NOT EXISTS requisition_status_moves (
    created_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    id SERIAL PRIMARY KEY,
    requisition_pid UUID NOT NULL,
    organization_ref VARCHAR NOT NULL,
    from_state VARCHAR NULL,
    to_state VARCHAR NOT NULL
        CHECK (to_state IN ('draft', 'proposed', 'funded', 'open', 'interviewing', 'evaluating', 'offer', 'accepted', 'filled', 'cancelled')),
    moved_on DATE NOT NULL,
    start_known BOOLEAN NOT NULL DEFAULT TRUE,
    decided_by_role VARCHAR NULL CHECK (decided_by_role IS NULL OR char_length(decided_by_role) BETWEEN 1 AND 80),
    reason VARCHAR NULL
        CHECK (reason IS NULL OR reason IN ('offer_declined', 'budget_change', 'scope_change', 'candidate_withdrew', 'panel_reopen', 'role_not_needed', 'other')),
    decide_by DATE NULL,
    funding_confirmed_by VARCHAR NULL CHECK (funding_confirmed_by IS NULL OR char_length(funding_confirmed_by) BETWEEN 1 AND 80),
    recorded_by VARCHAR NULL
);

CREATE OR REPLACE FUNCTION requisition_status_moves_append_only() RETURNS trigger AS $$
BEGIN
    RAISE EXCEPTION 'requisition_status_moves is append-only: % is not allowed', TG_OP
        USING ERRCODE = 'integrity_constraint_violation';
END;
$$ LANGUAGE plpgsql;

DROP TRIGGER IF EXISTS requisition_status_moves_no_change ON requisition_status_moves;

CREATE TRIGGER requisition_status_moves_no_change
    BEFORE UPDATE OR DELETE ON requisition_status_moves
    FOR EACH ROW EXECUTE FUNCTION requisition_status_moves_append_only();

CREATE INDEX IF NOT EXISTS requisition_status_moves_req
    ON requisition_status_moves (requisition_pid, id);

CREATE INDEX IF NOT EXISTS requisition_status_moves_org
    ON requisition_status_moves (organization_ref, requisition_pid, id);

-- Backfill existing requisitions with start_known = FALSE (WPM-D234).
INSERT INTO requisition_status_moves (requisition_pid, organization_ref, from_state, to_state, moved_on, start_known, recorded_by)
SELECT r.pid, r.organization_ref, NULL, r.status, r.created_at::date, FALSE, 'backfill'
  FROM requisitions r
 WHERE r.deleted_at IS NULL
   AND NOT EXISTS (SELECT 1 FROM requisition_status_moves m WHERE m.requisition_pid = r.pid);
