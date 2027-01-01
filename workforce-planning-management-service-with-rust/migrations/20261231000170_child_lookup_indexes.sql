-- The child rows of a shift and of a review are read by their parent on every list (WPM-T910).
CREATE INDEX IF NOT EXISTS shift_assignments_shift ON shift_assignments (shift_pid) WHERE deleted_at IS NULL;
CREATE INDEX IF NOT EXISTS goals_review ON goals (review_pid) WHERE deleted_at IS NULL;
CREATE INDEX IF NOT EXISTS feedback_entries_review ON feedback_entries (review_pid) WHERE deleted_at IS NULL;
-- The retention report and sweep read two more tables since (WPM-R142): the deleted rows only, as everywhere.
CREATE INDEX IF NOT EXISTS service_delivery_deleted_at_idx ON service_delivery (deleted_at) WHERE deleted_at IS NOT NULL;
CREATE INDEX IF NOT EXISTS service_floors_deleted_at_idx ON service_floors (deleted_at) WHERE deleted_at IS NOT NULL;
