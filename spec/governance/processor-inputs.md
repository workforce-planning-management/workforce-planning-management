# Processor's inputs to a buyer's DPIA and DPA (WPM-T585)

Written 2026-12-11 for [supplier assurance](../supplier-assurance.md). An organization that hosts and supports WPM for a buyer is
the buyer's **processor**. The buyer, as controller, writes the data protection impact assessment (DPIA) and the data processing
agreement (DPA), and asks the processor for inputs. This file holds the inputs the software can give, and says which inputs only the
supplier can give.

> ⚠️ Demo software, synthetic data only ([regulatory.md](../regulatory.md)). **Nothing here is legal advice.** The Article 28(3)
> items below are paraphrased from memory of UK GDPR; the legislation's text was **not re-read** for this file. The supplier's data
> protection officer checks each item against the text and the contract. AI-written and not reviewed by a person.

**What was checked, and how.** The tables, columns and constraints named here were read from the catalogue of a migrated test
database (PostgreSQL 19.0, 144 migrations applied, 2026-12-11). Every SQL statement in section 3 was run against that database. Files, tests
and scripts named as evidence were found by name and read. **The tests were not run for this file.** A control described as
"specified" or "not built" has a requirement and no code.

## 1. Article 28(3), item by item

Each row gives the control in WPM and where to see it. "Supplier's task, not software" means code cannot meet the item: the
supplier meets it with a contract, a policy, a person or a record, kept in the supplier's own pack (WPM-D214).

| Item | What the processor must do (paraphrase) | Control in WPM | Evidence | What is left to the supplier |
| --- | --- | --- | --- | --- |
| (a) | Process only on the controller's documented instructions, including for transfers abroad | The software starts no processing of its own choosing: no analytics, no advertising, no transfer abroad. Data leaves only to destinations the deployer configures (identity provider, backups, webhooks, SCIM, upstream lookups). Equality monitoring and workplace health requirements stay **off** until the deployer records a lawful basis | [data-flow.md](data-flow.md) "Where data leaves the deployer's control"; `tests/enforcement_equality.rs` (`monitoring_is_off_until_a_basis_is_recorded_and_then_only_the_worker_reads_their_answers`); `tests/enforcement_health.rs` | **Supplier's task, not software**: the written instructions, and a process for changing them. A single list of configured destinations with regions is **not built** (WPM-R272, WPM-T584) |
| (b) | Ensure the people authorized to process the data are bound to confidentiality | No shared or local account: sign-in is only through the identity provider, and production refuses to start without sign-in (WPM-R72, WPM-D52). **No support role exists**, so a supplier's engineer who signs in holds no rights over records | [auth.md](../auth.md); [`tests/enforcement/field_separation.rs`](../../workforce-planning-management-service-with-rust/tests/enforcement/field_separation.rs) (`sickness_and_pay_are_separated_by_who_asks`: a token that calls itself support is refused) | **Supplier's task, not software**: staff contracts, vetting, training. Time-limited support access approved by the buyer is **not built** (WPM-R267). A supplier's engineer with database or host access is outside every control in the application |
| (c) | Take the security measures Article 32 requires | Need-to-know on every read; masking of pay; an append-only, hash-chained audit trail; least-privilege database roles; encrypted backups; plaintext database connections refused in production; a pinned and scanned supply chain | [`access.rs`](../../workforce-planning-management-service-with-rust/crates/workforce-planning-management-domain/src/access.rs) (`every_get_route_is_classified_and_every_entry_is_real`); `tests/enforcement/need_to_know.rs` (`reads_are_need_to_know`); `tests/enforcement/persona_matrix.rs`; `tests/requests/audit_chain.rs`; [`scripts/verify-db-roles.sh`](../../scripts/verify-db-roles.sh); [`scripts/backup.sh`](../../scripts/backup.sh); [threat-model.md](threat-model.md); [SECURITY.md](../../SECURITY.md) §9 | Encryption at rest, the network, the host, key custody, monitoring and patching are the supplier's. Application-level column encryption is **not built** (WPM-R270). No independent penetration test has been done (WPM-T201; [scope](penetration-test-scope.md)) |
| (d) | Engage another processor only with the controller's authorization, and bind it to the same terms | The software names its possible outbound flows in one table | [data-flow.md](data-flow.md) (the flow table) | **Supplier's task, not software**: the sub-processor register, the buyer's authorization, and the contracts. The software's half of the register (`GET /api/admin/processing-destinations`) is **not built** (WPM-R272) |
| (e) | Help the controller answer data subjects' requests | A subject-access export per worker and per applicant; erasure as anonymization, refused while employment is open; an erasure ledger replayed after a restore; a generated inventory of every person-keyed table and how export and erasure treat it | `GET /api/workers/{pid}/subject-access`, `POST /api/workers/{pid}/erase` ([runbook](../operations/runbook.md) "A person asks for their data, or to be erased"); `tests/requests/privacy.rs` (`subject_rights_round_trip`); `tests/enforcement/subject_access.rs`; `tests/requests/erasure_replay.rs` (`a_restore_does_not_undo_an_erasure`); `tests/checks/personal_data_inventory.rs`; [personal-data-inventory.md](personal-data-inventory.md) | Identity checks on the requester, the reply, the time limit, and copies held upstream. Erasing an applicant on request before consent expires is **not built** (the inventory says so). Rectification, restriction and objection are by the deployer's process |
| (f) | Help the controller with security, breach notification, the DPIA and prior consultation (Articles 32 to 36) | A completed DPIA template, a record of processing, a data flow, a threat model, and this file. For a breach: the audit trail, its chain check, and the scoping queries in section 3 | [dpia.md](dpia.md); [record-of-processing.md](record-of-processing.md); [data-flow.md](data-flow.md); [threat-model.md](threat-model.md); [runbook](../operations/runbook.md) "A suspected breach"; `GET /api/audits/verify`; `tests/requests/audit_chain.rs` (`the_audit_trail_cannot_be_changed_and_a_tamper_is_found`) | **Supplier's task, not software**: the incident plan, the rota, and telling the buyer within the hours the contract sets (WPM-T590). The software sends no breach notice. The chain's head is not yet anchored outside the database (WPM-R271, not built), so the supplier records the head hash elsewhere on a schedule ([audit.md](../audit.md)) |
| (g) | Delete or return all the personal data at the end of the service, and delete copies | Per-person export and per-person erasure only. Backups are deleted after 35 calendar days by default (WPM-D53) | As item (e); [backup-and-restore](../operations/backup-and-restore.md); [retention-schedule.md](retention-schedule.md) | A whole-organization export (WPM-R273) and a destruction record (WPM-R274) are **not built**. Today a supplier returns data with a database dump and destroys it by dropping the database and letting backups expire, and writes its own record of doing so. **Supplier's task** until those are built |
| (h) | Give the controller the information needed to show compliance, and allow audits and inspections | The audit trail as JSON Lines for the buyer's monitoring system; the chain check; the whole specification, the tests and the CI gates in the open; an SBOM and a signed image at release; an assessment checklist with honest "not met" answers | `GET /api/audits/export` ([deployment](../operations/deployment.md) "Logs and the audit feed"); `tests/requests/audit_export.rs` (`the_trail_is_exported_in_order_and_resumes_where_it_stopped`); [assessment-checklist.md](assessment-checklist.md); [SECURITY.md](../../SECURITY.md) | **Supplier's task, not software**: the right of audit in the contract, access to the supplier's premises and people, and the supplier's own certifications (WPM-T591 to WPM-T593). The pack's template is [supplier-assurance-pack.md](supplier-assurance-pack.md) (WPM-T589); filling it in is the supplier's too |

## 2. Article 9 special-category data: what WPM can hold, and what it refuses to hold

WPM holds **health-related data** in a small number of tables, each cut down to the least that does the job. It holds **equality
data** only when the deployer turns that on. It holds **no trade-union membership**. Whether a given column is special-category
data in a buyer's setting is the buyer's judgement; the table errs toward listing.

### 2.1 Table by table

Columns are as read from the database catalogue on 2026-12-11. Housekeeping columns (`id`, `pid`, `created_at`, `updated_at`,
`deleted_at`, `recorded_by`) are left out.

| Table | Columns that matter | Why it may be special category | What the table cannot hold, and how that is kept |
| --- | --- | --- | --- |
| `leave_requests` | `worker_pid`, `kind`, `start_on`, `end_on`, `days`, `status`, `reason` | `kind = 'sick'` says a person was unwell, and when | **A sickness request cannot carry a reason** (WPM-D73). The rule is [`leave::validate_reason`](../../workforce-planning-management-service-with-rust/crates/workforce-planning-management-domain/src/leave.rs), driven by `reason_allowed: false` on the `sick` category in [`absence_category.rs`](../../workforce-planning-management-service-with-rust/crates/workforce-planning-management-domain/src/absence_category.rs). Tests: `a_sick_leave_request_carries_no_reason` (unit), `sick_leave_takes_no_reason_and_other_kinds_keep_theirs` (`tests/requests/health_detail.rs`), and `sickness_and_pay_are_separated_by_who_asks`. The refusal is in the service, not a database constraint. **The other kinds (`annual`, `public_holiday`, `parental`, `unpaid`, `other`) may carry a reason of up to 500 characters**, in the worker's own words |
| `adjustment_requests` | `worker_pid`, `category`, `barrier`, `impact`, `adjustment`, `status`, `decision_note`, `decided_on` | A request for a reasonable adjustment implies a disability or a health need | No diagnosis or condition column. The category list is practical, never clinical ([`adjustments.rs`](../../workforce-planning-management-service-with-rust/crates/workforce-planning-management-domain/src/adjustments.rs), `categories_are_practical_not_clinical`). No aggregate is taken over these rows (WPM-D25). **The barrier, impact, adjustment and decision note are free text.** No check on those words was found, so a person can type a diagnosis there |
| `ergonomic_assessments`, `ergonomic_items` | `worker_pid`, `workstation`, `status`, `assessed_on`; per item `name`, `ok`, `note` | A workstation problem can point to a health need | The default checklist names equipment and environment only, never a symptom ([`ergonomics.rs`](../../workforce-planning-management-service-with-rust/crates/workforce-planning-management-domain/src/ergonomics.rs), WPM-D24). `note` is free text |
| `worker_health_records` | `worker_pid`, `requirement_pid`, `status`, `recorded_on`, `next_due` | Health: whether a person meets a workplace health requirement | No reason, product, batch or exemption-reason column exists. `status` is held to `up_to_date`, `exempt_recorded` or `declined` by a database CHECK (`worker_health_records_status_check`). The feature is off until a lawful basis is recorded (WPM-D75); `tests/enforcement_health.rs` (`a_manager_sees_cleared_or_not_and_never_the_status`) |
| `injury_records`, `injury_reports` | `organization_ref`, `jurisdiction`, `kind`, `worker_pid` (optional), `occurred_at`, `learned_at`, `class`, `absence_days`, `people_affected`, `statutory_record_ref`, `keep_until`; per report `recipient`, `due_at`, `sent_at`, `method`, `reference` | Health: the class and the days of absence say something about a person's health | **No description, injury, body part or disease column.** `kind`, `class`, `recipient` and `method` are closed lists held by database CHECKs. A reference field accepts only a reference's characters ([`injury_record.rs`](../../workforce-planning-management-service-with-rust/crates/workforce-planning-management-domain/src/injury_record.rs), `a_reference_cannot_hold_a_sentence`); `tests/enforcement/injury_record.rs` (`an_injury_record_proves_a_report_and_holds_no_description`). WPM-D158, WPM-D179 |
| `equality_declarations` | `worker_pid`, `category`, `value` | **Yes**, as the deployer defines the categories (for example ethnic origin, religion or belief, sexual orientation, disability) | WPM ships no categories. The feature is off until a lawful basis is recorded. Only the worker reads their own answers; others see aggregates with small groups withheld; no audit entry carries a value (WPM-D74, `tests/enforcement_equality.rs`) |
| `entitlement_acknowledgements` | `worker_pid`, `entitlement_pid`, `response`, `responded_on`, `reminded_on` | A wellbeing entitlement can be a health offer (the entitlement has an age band and a number of doses), so "booked", "done" or "declined" can say something about health | `response` is one of `booked`, `done`, `declined`, `dismissed` ([`wellbeing.rs`](../../workforce-planning-management-service-with-rust/crates/workforce-planning-management-domain/src/wellbeing.rs)); uptake is reported as aggregates only (`tests/requests/wellbeing.rs`). **Who reads one person's acknowledgement was not checked for this file** (the record of processing, row 36, says the same) |
| `pulse_responses` | `survey_pid`, `department`, `score`, `submitted_on` | None by itself: a wellbeing score with no person | **No author column** (WPM-D20). The catalogue shows no `worker_pid` or other person reference, and the audit row for a submission carries no actor ([audit.md](../audit.md)) |

### 2.2 Reason and detail fields that WPM refuses to hold

| Refused | How it is refused | Evidence |
| --- | --- | --- |
| Why a person is on sickness leave | The service refuses the request with `422` when `kind` is `sick` and a reason is given, whoever writes it | `leave::validate_reason`; the three tests named in 2.1 |
| A diagnosis, condition, symptom, illness, medical or disciplinary field or table | None exists. The field-separation test reads the catalogue for such a name and fails if it finds one | `sickness_and_pay_are_separated_by_who_asks`. The same catalogue query was run by hand for this file on 2026-12-11: **0 rows** |
| Trade-union membership or representative status | No table, column, field, export, audit entry, label, time kind or deduction (WPM-D68) | `tests/checks/no_union_membership.rs` |
| Why a health requirement is exempt or declined | No column | Catalogue (2.1); WPM-D75 |
| A narrative of an injury | No text column; references cannot hold a sentence | `a_reference_cannot_hold_a_sentence` |
| A free-text reason for resigning | The reason is optional and from a closed list (for example `family_or_caring`, `prefer_not_to_say`); never free text | [`resignation.rs`](../../workforce-planning-management-service-with-rust/crates/workforce-planning-management-domain/src/resignation.rs) `REASONS` |
| A free-text reason for leaving on the leaver record | `movements.reason` is from a closed list (`resignation`, `redundancy`, `retirement`, `end_of_contract`, `dismissal`, `other`). `movements.notes` **is** free text | [`movements.rs`](../../workforce-planning-management-service-with-rust/crates/workforce-planning-management-domain/src/movements.rs) `LEAVER_REASONS` |
| A reason on a course request | No column | Catalogue: `course_requests` holds `course_ref`, `status`, `decided_by`, `decided_on` |
| A date of birth | No column whose name contains `birth` exists. The minimum-wage check reads it from the person service and stores nothing (WPM-D156) | Catalogue query, 0 rows |
| Sensitive values in the audit trail | An audit snapshot holds no pay figure, reason, contact detail or words; the monitoring export leaves the snapshot out altogether | [audit.md](../audit.md); [`audit_export.rs`](../../workforce-planning-management-service-with-rust/src/audit_export.rs) (`the_snapshot_never_leaves`) |

A second catalogue query looked for a column or table whose name suggests another special category or criminal-offence data
(`criminal`, `convict`, `background`, `biometric`, `genetic`, `religio`, `ethnic`, `union`, `politic`, `sexual`, `disab`,
`pregnan`, `gender`, `nationality`, `race`, `birth`): **0 rows**. A name search finds names, not meanings; it is a floor, not proof.

### 2.3 Free text is the limit of these refusals

A refusal by column does not stop a person typing special-category data into a free-text field. The catalogue has free-text
columns on person-linked tables, among them: `leave_requests.reason` (kinds other than `sick`), the four text columns of
`adjustment_requests`, `ergonomic_items.note`, the notes of `flexible_working_requests`, `movements.notes`, `reviews.content`,
`padr_versions.values_summary` and `reviewee_comment`, `payslip_queries.comment`, `time_entries.notes`, `goal_check_ins.note`,
`emergency_contacts.note`, `allocations.note`, `applications.notes`, `interviews.notes`, `feedback_entries.content`,
`appraisal_responses.comment`, `assessment_results.narrative` and `mentorship_sessions.notes`. This list came from one catalogue
query by column name and is **not exhaustive**. The buyer's DPIA should say what staff are told to keep out of these fields.
Application-level encryption of free text is specified and **not built** (WPM-R270).

### 2.4 Specified but not in the database

[auth.md](../auth.md) and [audit.md](../audit.md) describe records that would hold health-related data once built: occupational
health referrals, stress risk assessments, fit-note certificates, return-to-work conversations, the adjustments passport, and
candidate adjustments. A catalogue query for tables with such names returned **0 rows** on 2026-12-11. They are not inputs to a
DPIA of today's software. Each must be added here when it is built.

## 3. Breach scoping: queries over the audit trail

### 3.1 The table

There is one audit table, `audit_logs` (migrations `20220101000006_audit_logs.sql` and `20261011000055_audit_chain.sql`):

| Column | Meaning |
| --- | --- |
| `chain_seq` | The entry's place in the hash chain; the order of insertion |
| `created_at` | When, with time zone |
| `entity`, `entity_pid` | The kind of record and its id. **Not always a worker**: see 3.2 |
| `action` | What was done, for example `salary_read` |
| `actor` | The `sub` of the caller's token, or null. A person's token subject links to their worker rows as `workers.person_ref = 'person:' \|\| actor`. A service account's subject is whatever the identity provider issued |
| `snapshot` | JSON detail, never a sensitive value. Often null |
| `prev_hash`, `entry_hash` | The chain (WPM-R115) |

The trail holds **no IP address, no request id, and no session id** (WPM-D218 for the address). The service's request log holds a
request id and a route and **no caller** ([deployment](../operations/deployment.md) "Logs and the audit feed"). So for anything the
trail does not hold, the only other source is the supplier's proxy log, which this repository does not configure.

### 3.2 Before relying on an answer

1. **Check the chain first.** Run `GET /api/audits/verify` or the `verify_audit_chain` task, and compare the head hash with the
   last one recorded outside the database. A cut-off tail is not detected by the chain alone ([audit.md](../audit.md)).
2. **The trail answers only for the read actions that exist.** They are listed below, from every `db::audit` call in the service
   source on 2026-12-18. A read with no action in this list writes no row, so an empty answer means "no audited read", never "no
   read". Check the question against the list.
3. **An actor is a token subject.** A shared account defeats attribution (threat model, T8). A person who reads through direct
   database access leaves nothing here.
4. **A row whose record has since been erased or swept no longer resolves to a person.** The row stays, with its `entity_pid`.
5. **These queries scan the whole table.** The only indexes are on `id`, `chain_seq` and `entity_pid`. Run them on a replica or
   a restored copy if the trail is large. Their speed on a large trail was not measured.

Read actions that name one person, and how the row points to that person:

| `entity` | `entity_pid` is | Actions |
| --- | --- | --- |
| `worker` | the worker's pid | `salary_read`, `rate_read`, `payslips_read` (one worker), `my_payslips_read`, `review_content_read` (a worker's reviews), `contact_details_read`, `contact_details_found`, `health_record_read`, `conversion_plans_read`, `collective_agreements_read`, `leave_read` (another person's leave requests or balances; the snapshot says which view and how many rows, never the kind; since 2026-12-11), `emergency_contacts_read`, `expense_claims_read`, `job_level_read` and `pay_position_read` (another person's; since 2026-12-18), `subject_access_exported`, `subject_access_exported_masked` |
| `adjustment_request` | **the worker's pid**, not a request's | `adjustments_read` |
| `allocation` | the worker's pid, for one person's allocations | `allocations_read` |
| `review`, `padr` | `reviews.pid` | `review_content_read`, `padr_read` |
| `appraisal` | `appraisals.pid` | `report_read` |
| `movement`, `separation_record` | `movements.pid` | `movement_why_read`, `separation_read` |
| `goal` | `worker_goals.pid` | `goals_read` |
| `pay_information_request` | `pay_information_requests.pid` | `pay_information_answer_read` |
| `assessment` | `assessments.pid` (the subject is a worker or a candidate) | `results_read` |
| `payroll_run` | `payroll_runs.pid`: **everyone with a payslip on the run** | `payslips_read` (a whole run) |
| `payroll_run` | `payroll_runs.pid`: **everyone with an exception on the run** (which page was read is not recorded) | `payroll_exceptions_read` |
| `position` | `positions.pid`: **everyone who has held the post** | `position_holders_read` (since 2026-12-18) |
| `candidate` | `candidates.pid` | `subject_access_exported` |

Read actions that cover many people and **name none of them** in the row (the pid is nil or random; the snapshot may hold an
organization and a count): `succession_read`, `conversion_plans_listed`, `contingent_list_read`, `contingent_workforce_read`,
`key_person_read`, `injury_records_read`, `separation_exported`, `policy_acknowledgements_read`, `payslip_queries_read`,
`programme_rollup_read`, `leave_list_read` (the approver's list of leave requests, since 2026-12-11), `expense_claim_list_read`
(the queue of claims to decide, since 2026-12-18), `position_grade_differences_read` (the posts whose holder's grade differs),
and `allocations_read` for an organization's list. For these the trail says who read and when, not
whose records. Treat everyone in the scope the caller could read as possibly included.

Read actions over aggregates that name no one: `pay_gap_report_read`, `pay_gap_report_exported`, `pay_range_report_read`,
`human_capital_report_read`, `joint_assessment_read`, `equality_monitoring_summary_read`, `comparison_read`,
`minimum_wage_checked`, `overtime_checked`, `compliance_summarized`, `information_pack_disclosed`, `mcp_tool_called`,
`people_impact_asked`, `capacity_what_if_asked`, `bridge_overlap_checked`, `workforce_analysis_read` (combined counts and costs, small
groups withheld), `exported` (entity `financial_cost_export`: monthly cost by cost centre for financial planning, small groups
withheld).

The queries pick read actions by the ending of the action's name. On 2026-12-18 that pattern matched exactly the actions listed
above and no write. A new read action with another ending needs the pattern changed.

### 3.3 The queries

Written for `psql`, with variables. For example:

```sh
psql "$DATABASE_URL" -v actor='the-token-subject' -v from='2026-12-01T00:00:00Z' -v to='2026-12-08T00:00:00Z' -f query.sql
```

Run them with a read-only role. Times are half-open: from `from` up to, not including, `to`.

**Whose records did this actor read between two times?** One row per audited read and per person it resolves to. A row with an
empty `subject_pid` is a read that names no one (see 3.2). A whole-run payslip read gives one row per payslip on the run as the
run stands now, which can include a payslip added since the read.

```sql
SELECT a.chain_seq, a.created_at, a.action, a.entity, a.entity_pid,
       subject.subject_kind, subject.subject_pid, w.worker_number, a.snapshot
  FROM audit_logs a
  LEFT JOIN LATERAL (
        SELECT 'worker' AS subject_kind, a.entity_pid AS subject_pid
         WHERE a.entity IN ('worker', 'adjustment_request', 'allocation')
           AND EXISTS (SELECT 1 FROM workers x WHERE x.pid = a.entity_pid)
        UNION ALL
        SELECT 'worker', r.worker_pid FROM reviews r
         WHERE a.entity IN ('review', 'padr') AND r.pid = a.entity_pid
        UNION ALL
        SELECT 'worker', p.worker_pid FROM appraisals p
         WHERE a.entity = 'appraisal' AND p.pid = a.entity_pid
        UNION ALL
        SELECT 'worker', m.worker_pid FROM movements m
         WHERE a.entity IN ('movement', 'separation_record') AND m.pid = a.entity_pid
        UNION ALL
        SELECT 'worker', g.worker_pid FROM worker_goals g
         WHERE a.entity = 'goal' AND g.pid = a.entity_pid
        UNION ALL
        SELECT 'worker', q.worker_pid FROM pay_information_requests q
         WHERE a.entity = 'pay_information_request' AND q.pid = a.entity_pid
        UNION ALL
        SELECT 'worker', t.subject_pid FROM assessments t
         WHERE a.entity = 'assessment' AND t.pid = a.entity_pid AND t.subject_kind = 'worker'
        UNION ALL
        SELECT 'worker', s.worker_pid FROM payslips s
         WHERE a.entity = 'payroll_run' AND a.action = 'payslips_read' AND s.run_pid = a.entity_pid
        UNION ALL
        SELECT DISTINCT 'worker', x.worker_pid FROM payroll_exceptions x
         WHERE a.entity = 'payroll_run' AND a.action = 'payroll_exceptions_read' AND x.run_pid = a.entity_pid
        UNION ALL
        SELECT DISTINCT 'worker', h.worker_pid FROM position_holders h
         WHERE a.entity = 'position' AND a.action = 'position_holders_read' AND h.position_pid = a.entity_pid
        UNION ALL
        SELECT 'candidate', c.pid FROM candidates c
         WHERE a.entity = 'candidate' AND c.pid = a.entity_pid
       ) subject ON true
  LEFT JOIN workers w ON subject.subject_kind = 'worker' AND w.pid = subject.subject_pid
 WHERE a.actor = :'actor'
   AND a.created_at >= :'from'::timestamptz
   AND a.created_at <  :'to'::timestamptz
   AND a.action ~ '(^exported|_read|_exported|_exported_masked|_found|_listed|_checked|_summarized|_disclosed|_called|_asked)$'
 ORDER BY a.chain_seq, subject.subject_pid;
```

**Who read this person's record?** Give the worker's pid as `worker`. `actor_worker_numbers` is filled when the actor is a person
with a worker row; it is empty for a service account and for a person with none.

```sql
SELECT a.chain_seq, a.created_at, a.actor, a.action, a.entity, a.entity_pid,
       (SELECT string_agg(x.worker_number, ', ' ORDER BY x.worker_number)
          FROM workers x WHERE x.person_ref = 'person:' || a.actor) AS actor_worker_numbers
  FROM audit_logs a
  LEFT JOIN LATERAL (
        SELECT 'worker' AS subject_kind, a.entity_pid AS subject_pid
         WHERE a.entity IN ('worker', 'adjustment_request', 'allocation')
           AND EXISTS (SELECT 1 FROM workers x WHERE x.pid = a.entity_pid)
        UNION ALL
        SELECT 'worker', r.worker_pid FROM reviews r
         WHERE a.entity IN ('review', 'padr') AND r.pid = a.entity_pid
        UNION ALL
        SELECT 'worker', p.worker_pid FROM appraisals p
         WHERE a.entity = 'appraisal' AND p.pid = a.entity_pid
        UNION ALL
        SELECT 'worker', m.worker_pid FROM movements m
         WHERE a.entity IN ('movement', 'separation_record') AND m.pid = a.entity_pid
        UNION ALL
        SELECT 'worker', g.worker_pid FROM worker_goals g
         WHERE a.entity = 'goal' AND g.pid = a.entity_pid
        UNION ALL
        SELECT 'worker', q.worker_pid FROM pay_information_requests q
         WHERE a.entity = 'pay_information_request' AND q.pid = a.entity_pid
        UNION ALL
        SELECT 'worker', t.subject_pid FROM assessments t
         WHERE a.entity = 'assessment' AND t.pid = a.entity_pid AND t.subject_kind = 'worker'
        UNION ALL
        SELECT 'worker', s.worker_pid FROM payslips s
         WHERE a.entity = 'payroll_run' AND a.action = 'payslips_read' AND s.run_pid = a.entity_pid
        UNION ALL
        SELECT DISTINCT 'worker', x.worker_pid FROM payroll_exceptions x
         WHERE a.entity = 'payroll_run' AND a.action = 'payroll_exceptions_read' AND x.run_pid = a.entity_pid
        UNION ALL
        SELECT DISTINCT 'worker', h.worker_pid FROM position_holders h
         WHERE a.entity = 'position' AND a.action = 'position_holders_read' AND h.position_pid = a.entity_pid
        UNION ALL
        SELECT 'candidate', c.pid FROM candidates c
         WHERE a.entity = 'candidate' AND c.pid = a.entity_pid
       ) subject ON true
 WHERE subject.subject_kind = 'worker'
   AND subject.subject_pid = :'worker'::uuid
   AND a.created_at >= :'from'::timestamptz
   AND a.created_at <  :'to'::timestamptz
   AND a.action ~ '(^exported|_read|_exported|_exported_masked|_found|_listed|_checked|_summarized|_disclosed|_called|_asked)$'
 ORDER BY a.chain_seq;
```

Then list the reads in the same window that name no one and may have included this person:

```sql
SELECT a.chain_seq, a.created_at, a.actor, a.action, a.entity, a.snapshot
  FROM audit_logs a
 WHERE a.created_at >= :'from'::timestamptz
   AND a.created_at <  :'to'::timestamptz
   AND (a.action IN ('succession_read', 'conversion_plans_listed', 'contingent_list_read',
                     'contingent_workforce_read', 'key_person_read', 'injury_records_read',
                     'separation_exported', 'policy_acknowledgements_read',
                     'payslip_queries_read', 'programme_rollup_read', 'leave_list_read',
                     'expense_claim_list_read', 'position_grade_differences_read')
        OR (a.action = 'allocations_read'
            AND NOT EXISTS (SELECT 1 FROM workers x WHERE x.pid = a.entity_pid)))
 ORDER BY a.chain_seq;
```

**Which exports were made?** The six actions that record data leaving as a file or a disclosure: a worker's or an applicant's
subject-access export (full or masked), the separation records CSV, the pay gap report CSV, a bargaining information pack, and the
cost export for financial planning (`exported`).

```sql
SELECT a.chain_seq, a.created_at, a.actor, a.action, a.entity, a.entity_pid,
       w.worker_number, c.pid IS NOT NULL AS is_candidate, a.snapshot
  FROM audit_logs a
  LEFT JOIN workers w ON a.entity = 'worker' AND w.pid = a.entity_pid
  LEFT JOIN candidates c ON a.entity = 'candidate' AND c.pid = a.entity_pid
 WHERE a.created_at >= :'from'::timestamptz
   AND a.created_at <  :'to'::timestamptz
   AND a.action IN ('subject_access_exported', 'subject_access_exported_masked',
                    'separation_exported', 'pay_gap_report_exported',
                    'information_pack_disclosed', 'exported')
 ORDER BY a.chain_seq;
```

### 3.4 What was verified, and what was not

- **Verified 2026-12-11:** each of the four statements ran without error against a migrated test database on PostgreSQL 19.0.
  At that moment the trail held seven rows from an enforcement test, six of them subject-access exports of one worker. The first
  query returned the one export by the actor asked for; the second returned all six readers and resolved the worker's own token to
  their worker number; the fourth returned all six exports.
- **Run again 2026-12-31**, after the cost export and the payroll exceptions were added: each of the four statements ran without
  error against a migrated database with no matching rows, so what they return for those two was not checked.
- **Verified with synthetic rows:** the same four statements were run with the tables replaced, inside the statement, by thirteen
  made-up audit rows and matching workers, reviews, payslips, goals and candidates. The answers were as expected: a review read
  resolved to the review's worker, a whole-run payslip read to both workers on the run, an adjustments read to the worker, a
  write and an out-of-window read were left out, and the reads that name no one came back with an empty subject and in the third
  query. Nothing was written to the database.
- **Not verified:** the queries against a trail produced by real use; their speed; the appraisal, movement, pay-information
  and assessment joins with data (they were parsed and planned against the real tables, with no matching rows); and that every
  read handler writes the row the specification says it should (the action list was read from the source, and the tests that
  assert each row were not run).
- **Not possible from the trail:** naming the people in a list read; tying a read to a network address or a session; seeing a
  read that has no audit action; seeing direct database access. The buyer's DPA should say which of these the supplier's proxy
  and database logs cover.
