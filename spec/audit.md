# Audit & events

## Audit trail

Family conventions: every mutation writes an audit row (entity kind,
pid, action, actor, snapshot). Because HR data is regulated personal
data, **sensitive reads are audited too**: employee-record reads that
include salary (the single read, and the worker list for each worker whose
salary it carries unmasked, `salary_read` with `"via": "list"`; WPM-D147), payslip reads, each page of payroll exceptions (`payroll_exceptions_read`, run only), review-content reads, succession-plan
reads, 360 report reads (`report_read`), unmasked adjustment-request
reads (`adjustments_read`), unmasked assessment-score reads, and
subject-access exports (`subject_access_exported`) each record who
read what, when. Approval and override actions (leave approvals,
checklist waivers, calibration changes, payroll approvals, adjustment
decisions, erasures with per-step counts, retention sweeps with
counts) carry their detail in the snapshot.

**One designed exception**: a pulse submission's audit row carries
**no actor** (WPM-D20) — the trail records that a submission
happened, never who made it, because an actor-stamped row would
silently defeat the structural anonymity. It names the survey, not
the response.

## WPM-D107 — No audit, no write

**When a write's audit row cannot be written, the write is refused.** A change that cannot say who made it and when is not made.

- The audit row is written **in the same database transaction as the change** it records, so if the insert fails the transaction
  rolls back, nothing of the change is kept, and the caller gets a failure (a `5xx`, never a success). No handler catches an audit
  error and carries on, and none writes the audit row after the commit "best effort".
- **A read that must be audited is refused too.** The audit of a sensitive read (salary, a pay gap report, a subject-access export) is
  written before the answer is returned, and if it fails the answer is not given, so no one reads what the trail cannot show they
  read.
- **How it is held.** A source test (`every_audit_of_a_change_is_in_its_transaction`, WPM-T250) fails the build when an `Audit::record`
  outside a transaction is not on its list of read audits, and each new controller's request tests assert the audit row exists for
  each change. A deployment that cannot afford the refusal (the audit table full, its lock contended: see **Cost** below) has an
  availability problem to fix, not a rule to relax.
- **Not a reason to drop the row.** Audit rows are never skipped to keep a request fast, and a snapshot that would hold personal data
  is shortened or left out, never the row.

Rejected: writing the audit asynchronously after the change (a crash between the two leaves a change with no trail, which is the
gap WPM-T250 closed), and refusing only "important" writes (every mutation is audited, so every mutation is refused alike).

## Audited by the Phase 23 proposals (spec round WPM-T268)

Each of these, once built, writes an audit row on every change and on every read of what is named (WPM-T285 checks it): a
**pay gap report read** (`pay_gap_report_read`, with the period and category count, no figure), a **pay category change**, a
**pay information request** and its **answer** (`pay_information_answered`, who and when, no figure), a **joint pay assessment
outcome** recorded, an **AI register entry** change, an **MCP tool call** (the tool name and the caller, not the arguments' values),
a **SCIM push** and a **webhook delivery** (status and attempt, never the body), a **position state change**, an **equipment issue
or return**, a **policy acknowledgement** and the HR read of the named record, and a **credential issued or revoked**. As elsewhere,
an entry names no pay figure and no personal field in its snapshot.

## Audited by the Phase 24 proposals (spec round WPM-T309)

Built for goals (WPM-R224 to WPM-R226): `goals_read`, one entry per goal with no content; `proposed`, `edited`, `agreed`, `status_changed`, `checked_in` and `outcome_recorded` on a goal, with no title, note or value.

Built for learning economics (WPM-R227 to WPM-R230): `salary_read` from a plan's cost, its viability or train or hire, with the department and no figure; `stated` and `removed` on a benefit, with the year and no amount; `fee_set` on a course and `set` on a learning budget.

Built: `my_payslips_read` (a person reads their own payslips), `payslip_query_raised`, `payslip_query_closed` and `payslip_queries_read` (a count, with no worker). None holds a query's comment.

Once built, each writes an audit row without values: an **assignment** started, changed or ended; a **cost centre**, **coding
structure** or **subjective rule** change; **recognised prior service** recorded; a **date of birth** written or read by HR or
payroll; a **learning completion** recorded by HR; a **qualification verified**; the **injury record** (`injury_records_read`, with a count; `injury_recorded`, `injury_updated`, `injury_report_added`, `injury_report_sent`, with the pid and no content); **why someone left** read on a movement (`movement_why_read`, with the pid and no content); a **separation record** read, recorded or exported (`separation_read`, `separation_recorded`, `separation_exported`; the pid or a row count, never content); a **PADR** opened, read, edited, signed, commented on or versioned (`padr_opened`, `padr_read`, `padr_edited`, `padr_signed`, `padr_commented`, `padr_versioned`; the pid, and for a signature who and which version, never content); a **formal-process
flag** set; **payroll details**, a **deduction instruction**, a **pension membership** or a **student loan plan** changed; a **payslip
query** raised or closed; a **certificate** recorded; a **return-to-work conversation** or **absence review outcome** recorded; a
**keeping-in-touch** or **phased return** plan agreed; an **OH referral** consented, sent or closed; a **stress risk assessment** read
or changed; a **passport share** given or withdrawn (who and with whom, never the words); a **candidate adjustment** read. As
elsewhere, no entry holds a pay figure, a tax code, a reason, a condition or anyone's words. Section S adds: a succession plan linked, reviewed or a readiness changed (each also notifies the successor); a **deputyship** named, accepted or
ended; a **flexible-working grant** to a deputy given (by the holder, or by HR on their behalf), confirmed, lapsed or withdrawn; a **decision taken as deputy for** someone (the decision's own action, with the holder named); an **acting assignment**
started, extended or ended; an acting opportunity's choice recorded. **Per-person allocation (WPM-R275, built WPM-T598)** adds: an
allocation `allocation_created`, `allocation_changed`, `allocation_status_changed` (tentative, confirmed, ended) and
`allocation_deleted`, naming the allocation and the worker's pid, never the share or the source's words; and
`allocations_read` when someone reads another person's allocations (with a count, as `injury_records_read`). A person's
reads of their own allocations are not audited. **Leave (WPM-R114, WPM-T753, 2026-12-11)** adds `leave_read` on the worker when
someone else reads a person's leave requests or balances (the view and a count, never the kind or the dates), and
`leave_list_read` for the approver's list (the status asked for and a count, naming no one). A person's reads of their own
leave are not audited. **Other high-tier reads (WPM-T758, 2026-12-18)** adds, when someone else reads them,
`emergency_contacts_read` (a count), `expense_claims_read` (the view and a count) `job_level_read` and `pay_position_read` on the worker;
`expense_claim_list_read` for the queue of claims to decide (the status and a count, naming no one); and `position_holders_read`
on the post (how many tenures). None holds a name, a number, an amount, a level or a word of the record, and a person's read of
their own writes nothing. **One deployment, one database (WPM-R277, built 2026-12-11, WPM-T603)** adds `deployment_bound`
(first start) and `deployment_renamed` (the rename task), naming the deployment, never the connection string. A refused start
writes nothing to the database it refused; it is logged.

## Event kinds


`requisition_opened` / `requisition_filled`, `application_staged`,
`worker_hired` / `worker_activated` / `worker_terminated`,
`onboarding_item_completed`, `time_recorded`, `leave_requested` /
`leave_approved` / `leave_rejected`, `shift_assigned`,
`benefit_enrolled`, `review_submitted` / `review_shared`,
`training_completed`, `payroll_run_calculated` /
`payroll_run_approved` — the family envelope, deduped by consumers
on `event_id`; transactional outbox under the `outbox` transport.
Later rounds added audit actions such as `acknowledged` (wellbeing),
`submitted` (pulse — actor-less; 360 responses — actor-carried),
`status_changed` (appraisals, adjustments), `answered` / `completed`
(ergonomics), `erased`, `retention_swept`, and in-app notification
kinds (`appraisal_request` / `appraisal_shared` /
`adjustment_update` — reference-only, WPM-D23).

## Actions added since WPM-T36

Each is recorded against the worker (or rota, announcement, movement) with the
actor, and — where a detail would itself be sensitive — **without it**:

- `expense_claim_created|submitted|draft|cancelled|approved|rejected|reimbursed` (never an amount, title or description),
- `pay_position_set|cleared` on a worker (never the band, step or amount),
- `position_holder_set` on each post released on termination or erasure (WPM-T649).
  The snapshot records `linked: false` and the reason `employment_ended` or `erasure`
  without the holder's identity. The worker's `erased` event counts links cleared
  and tenures anonymised separately. Replaying an already cleared link adds no
  further post event.
- `job_level_set|cleared` on a worker (never the level), `grade_set|cleared` on a
  role profile (the level and band named — a role is not a person),
- `emergency_contact_added|updated|removed` (never the contact's details),
  `contact_details_set|cleared|read` and `contact_details_found` (a worker found by HR's search by telephone number,
  WPM-D152) on a worker (never a value or the number searched for),
  `backup_added|updated|removed`;
- `created|updated|retired` and `swap_added|swap_removed|swap_requested|
  swap_accepted|swap_declined|swap_cancelled` on a rota;
- `posted|edited|retired` on an announcement;
- `joiner_opened|leaver_opened|…_completed|…_cancelled`,
  `movement_item_added|done|skipped|reopened|assigned`, and per handover action
  `handover_reassigned|handover_closed|handover_revoked` (kind, thing and new
  holder in the snapshot) — duplicated in the `handover_actions` table, which
  **survives erasure** (notes scrubbed, rows kept).

Jurisdiction profiles (WPM-D144, WPM-T380): `jurisdiction_recorded` on `jurisdiction` (code, layer, parent) and
`jurisdiction_parameter_added` on `jurisdiction_parameter` (code, key, effective from, status; not the value). A profile holds no
personal data, and neither entry names a person. `home_jurisdiction_set` on `organization_settings` (the organization, the code before
and after; WPM-D153, WPM-T384) names no person either.

Cross-app bridge reads (WPM-D135) are audited with the caller as actor and no figure or personal reference: `people_impact_asked`
on `capacity` (the programme's `thing:` reference, the number of organizations counted, whether an end date was given; WPM-T361),
beside `capacity_what_if_asked` (WPM-T158) and `bridge_overlap_checked` on `bridge` (WPM-T357).

Skill-gap and training-plan reads are derived views and are not audited
individually; they expose no record the underlying reads do not.

## Integrity

State transitions + audit + outbox share one transaction; approval
races (two managers approving the same leave) are serialized with row
locks (`FOR UPDATE`, the patient-flow bed pattern); payslip
reconciliation (net = gross − deductions) is enforced before persist.

### Append-only and hash-chained (WPM-R115, WPM-D72)

The audit trail is protected by the database, not by convention. Two triggers on `audit_logs`:

- **Append-only.** An `UPDATE` or `DELETE` on any row is refused, whoever asks, with a SQL error naming the
  table. Only a database owner who first disables the trigger can change a row, and doing so leaves a trace
  below.
- **Hash-chained.** Each row has a `chain_seq` (its place, assigned under a transaction-scoped advisory lock so
  the order is the order of insertion), a `prev_hash` (the previous row's `entry_hash`, or 64 zeros) and an
  `entry_hash`: SHA-256 over the previous hash, the sequence, and the row's entity, record, action, actor,
  snapshot and time (UTC), each text field length-prefixed. One SQL function, `audit_entry_hash`, defines it;
  the trigger, the back-fill of rows that pre-date it, and the verifier all call it.

`GET /api/audits/verify` (privileged callers) and `cargo run -- task verify_audit_chain` re-compute the chain and
report `ok`, the number of `entries`, the `head_hash` and the `first_break`. A rewritten row breaks at that row;
a removed row breaks at the row after it; the task exits with an error when the chain is broken. The check walks the chain 20,000
entries at a time, each range starting from the last entry of the one before, so a long chain does not meet the server's time limit for
a statement (WPM-T789). A read that names many people writes its entries in one statement (`db::audit_many`), in the order shown.

**What it does not prove.** A chain proves rows were not changed or removed from the middle. Cutting rows off
the end leaves a valid shorter chain, so the operator must **record the head hash somewhere the database cannot
reach** (a log service, a ticket) on a schedule and compare. A database superuser can disable a trigger and
re-chain everything after a rewritten row; only the outside record shows it. `TRUNCATE` is not a row change and
is not blocked (a deployer revokes it from the application's role, WPM-T199). A restore from a dump keeps the
hashes (the data loads before the triggers exist); the restore drill checks the chain is intact and the head
hash identical.

The outside record can be a **signed anchor** (WPM-R271): `task verify_audit_chain sign:true key_id:<name>` checks the
chain and prints, last, the head signed with the anchor key; `task verify_audit_chain anchor:<file>` checks the chain against
a kept one and fails as `truncated` or `rewritten`. The operator schedules both and keeps the anchors where the database
administrator cannot write: the service sends none anywhere by itself.

**Cost.** Audit inserts serialise on the lock until their transaction ends, so write throughput is bounded by
the slowest transaction that writes an audit row, and two transactions that take row locks in opposite order
around an audit write can deadlock (the database aborts one; the request fails and can be retried). Measured
under load in WPM-T196, not yet.
