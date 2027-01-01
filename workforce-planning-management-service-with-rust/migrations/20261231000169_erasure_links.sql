-- What an erasure could not reach (WPM-D295, WPM-D296): messages that name a person but did not say who, and applicant
-- records that were never given the person reference of the worker hired from them. Both are linked here from the records
-- they came from, and those of people already erased go.

-- A 360 view request names its subject.
UPDATE notifications n SET data = n.data || jsonb_build_object('worker_pid', a.worker_pid)
  FROM appraisals a
 WHERE n.kind = 'appraisal_request' AND a.pid::text = n.data->>'appraisal_pid' AND NOT n.data ? 'worker_pid';

-- A handover message names the leaver, and for some kinds a second person who cannot be told from the message: their name
-- is taken out of the text.
UPDATE notifications
   SET body = split_part(body, ' has handed over to you: ', 1) || ' has handed over to you: see the handover record.'
 WHERE kind = 'handover_received' AND NOT data ? 'also_worker_pid'
   AND data->>'kind' IN ('direct_report', 'dotted_line', 'backup', 'mentorship')
   AND strpos(body, ' has handed over to you: ') > 0;
UPDATE notifications n SET data = n.data || jsonb_build_object('worker_pid', m.worker_pid)
  FROM movements m
 WHERE n.kind = 'handover_received' AND m.pid::text = n.data->>'movement_pid' AND NOT n.data ? 'worker_pid';

-- An on-call swap message names the other party to the request.
UPDATE notifications n SET data = n.data || jsonb_build_object('worker_pid',
           CASE WHEN n.worker_pid = r.requester_pid THEN r.taker_pid ELSE r.requester_pid END)
  FROM rota_swap_requests r
 WHERE n.kind IN ('swap_requested', 'swap_decided') AND r.pid::text = n.data->>'swap_request_pid'
   AND NOT n.data ? 'worker_pid';

-- Where the record that says who is meant has gone (an erasure removes it), the message goes too.
DELETE FROM notifications
 WHERE kind IN ('appraisal_request', 'handover_received', 'swap_requested', 'swap_decided') AND NOT data ? 'worker_pid';

DELETE FROM notifications n USING erasure_ledger l
 WHERE n.data->>'worker_pid' = l.worker_pid::text OR n.data->>'also_worker_pid' = l.worker_pid::text;

-- A hire's audit entry says which application it was, and so whose applicant record it is.
UPDATE candidates c SET person_ref = w.person_ref
  FROM audit_logs h
  JOIN workers w ON w.pid = h.entity_pid AND w.deleted_at IS NULL
  JOIN applications a ON a.pid::text = h.snapshot->>'application_pid'
 WHERE h.action = 'worker_hired' AND c.pid = a.candidate_pid AND c.person_ref IS DISTINCT FROM w.person_ref
   AND c.display_name <> '[erased]';

-- The applicant record of somebody already erased, unless another live record of the same person still needs it. What was
-- written about them goes with it at the next retention sweep.
UPDATE candidates c SET display_name = '[erased]', email = '[erased]', person_ref = NULL,
       deleted_at = COALESCE(c.deleted_at, now())
  FROM audit_logs h
  JOIN erasure_ledger l ON l.worker_pid = h.entity_pid
  JOIN applications a ON a.pid::text = h.snapshot->>'application_pid'
 WHERE h.action = 'worker_hired' AND c.pid = a.candidate_pid
   AND NOT EXISTS (SELECT 1 FROM workers o WHERE o.person_ref = c.person_ref AND o.deleted_at IS NULL);
