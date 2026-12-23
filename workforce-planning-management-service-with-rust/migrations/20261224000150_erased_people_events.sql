-- An erasure now also removes the worker's events from the outbox and scrubs the employee number that other events are labelled
-- with (WPM-D22). This does the same for the people erased already, who are the workers whose person reference is the tombstone.
-- Their numbers are gone, so a label that no worker holds any more is scrubbed as well.
DELETE FROM event_outbox WHERE entity = 'worker' AND entity_pid IN (SELECT pid FROM workers WHERE person_ref = 'person:00000000-0000-0000-0000-000000000000');
UPDATE event_outbox e SET payload = jsonb_set(e.payload, '{name}', '""')
 WHERE e.entity IN ('development_plan', 'time_entry', 'leave_request', 'shift_assignment')
   AND e.payload->>'name' <> ''
   AND (NOT EXISTS (SELECT 1 FROM workers w WHERE w.worker_number = e.payload->>'name')
        OR e.entity_pid IN (SELECT pid FROM time_entries WHERE worker_pid IN (SELECT pid FROM workers WHERE person_ref = 'person:00000000-0000-0000-0000-000000000000')
                  UNION ALL SELECT pid FROM leave_requests WHERE worker_pid IN (SELECT pid FROM workers WHERE person_ref = 'person:00000000-0000-0000-0000-000000000000')
                  UNION ALL SELECT pid FROM shift_assignments WHERE worker_pid IN (SELECT pid FROM workers WHERE person_ref = 'person:00000000-0000-0000-0000-000000000000')));
