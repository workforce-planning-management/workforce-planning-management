# Personal-data inventory

Every table that is keyed to a person, and what happens to it on a subject-access request and on erasure. **Generated** by
`workforce-planning-management-service-with-rust/tests/personal_data_inventory.rs` from the migrations and `src/controllers/privacy.rs`;
do not edit by hand. Rewrite it with `WORKFORCE_PLANNING_MANAGEMENT_WRITE_INVENTORY=1 cargo test --test main`; the test fails when it is out of date.

- **Export**: the table is in `GET /api/workers/{pid}/subject-access` (or, for applicants, `GET /api/candidates/{pid}/subject-access`).
- **Erasure**: a statement in `erasure_statements` deletes or scrubs it when a worker is erased (WPM-D22).
- **Retention**: the table is on the retention schedule ([retention-schedule.md](retention-schedule.md)); a soft-deleted row is removed for good after its horizon.
- A table with neither erasure nor retention, or no export, carries the reason in the last column.
- A table that hangs off a person's rows (the goals and feedback of a review, the results of an assessment) is not listed: the same test
  finds it by its link and requires it in every export that has those rows, and erased with them, or a reason in the test.

**What this does not cover.** A table is listed because it has a column that names a person (`worker_pid`, `person_ref` and the others in the test). Personal data in a
free-text column of a table that is not keyed to a person, a table linked by some other name, and whether an export or erasure statement is *right* are for a reviewer.
Applicants have their own export, `GET /api/candidates/{pid}/subject-access`; erasing an applicant before consent expires is not built.

| Table | Linked by | Export | Erasure | Retention | Reason, where something is missing |
| --- | --- | --- | --- | --- | --- |
| `adjustment_requests` | `worker_pid` | yes | yes | wellbeing |  |
| `allocations` | `worker_pid` | yes | yes | timeandleave |  |
| `announcement_reads` | `worker_pid` | yes | yes | none |  |
| `applications` | `candidate_pid` | yes | no | recruitment | Kept on erasure: An applicant's record, on the recruitment schedule with its candidate; erasing an applicant is a separate route. |
| `appraisal_nominations` | `rater_pid` | yes | no | performance | Kept on erasure: Who was asked for a 360 view: two pids that identify no one once the person is erased. The comment is scrubbed. |
| `appraisals` | `worker_pid` | yes | yes | performance |  |
| `assessments` | `subject_pid` | yes | yes | learning |  |
| `asset_issues` | `worker_pid` | yes | yes | none |  |
| `assignments` | `worker_pid` | yes | yes | none |  |
| `benefit_enrollments` | `worker_pid` | yes | no | pay | Kept on erasure: A financial record (WPM-D22): plan, dates and a pid that identifies no one once the person is erased. |
| `candidates` | `person_ref` | yes | yes | recruitment |  |
| `conversion_plans` | `worker_pid` | yes | yes | none |  |
| `course_requests` | `worker_pid` | yes | yes | learning |  |
| `cpd_entries` | `worker_pid` | yes | yes | learning |  |
| `credential_issuances` | `worker_pid` | yes | yes | none |  |
| `development_plan_benefits` | `worker_pid` | yes | yes | performance |  |
| `development_plans` | `worker_pid` | yes | yes | performance |  |
| `dotted_line_reports` | `report_pid`, `manager_pid` | yes | yes | none |  |
| `early_warnings` | `subject_pid` | no | no | none | Not exported: Its subject is a skill pool or an oversight measure, never a person (WPM-R68). Not erased or retained: Its subject is a skill pool or an oversight measure, never a person (WPM-R68). |
| `emergency_contacts` | `worker_pid` | yes | yes | employment |  |
| `engagement_decisions` | `worker_pid` | yes | yes | none |  |
| `engagement_extensions` | `worker_pid` | yes | yes | none |  |
| `engagement_reminders` | `worker_pid` | yes | yes | none |  |
| `engagement_status_assessments` | `worker_pid` | yes | yes | none |  |
| `entitlement_acknowledgements` | `worker_pid` | yes | yes | none |  |
| `equality_declarations` | `worker_pid` | yes | yes | none |  |
| `erasure_ledger` | `worker_pid` | no | no | none | Not exported: Records only that an erasure happened (a pid and a time, WPM-D63); it is not data about the person. Not erased or retained: Must stay: it is what makes a restore erase the person again (WPM-D63). It holds a pid and a time. |
| `ergonomic_assessments` | `worker_pid` | yes | yes | wellbeing |  |
| `event_outbox` | `entity_pid` | no | yes | none | Not exported: Copies of changes waiting to be sent to other systems; the records they are about are exported from their own tables. |
| `expense_claims` | `worker_pid` | yes | yes | pay |  |
| `expense_items` | `worker_pid` | yes | yes | none |  |
| `flexible_working_requests` | `worker_pid` | yes | yes | none |  |
| `goal_check_ins` | `worker_pid` | yes | yes | none |  |
| `goal_measures` | `worker_pid` | yes | yes | none |  |
| `group_members` | `worker_pid` | yes | yes | none |  |
| `handover_actions` | `from_worker`, `to_worker`, `subject_pid` | yes | yes | none |  |
| `injury_records` | `worker_pid` | yes | yes | none |  |
| `learning_completions` | `worker_pid` | yes | yes | none |  |
| `leave_entitlements` | `worker_pid` | yes | no | timeandleave | Kept on erasure: Days by kind and year against a pid that identifies no one once the person is erased; no free text. |
| `leave_requests` | `worker_pid` | yes | yes | timeandleave |  |
| `link_tokens` | `subject_pid` | no | no | none | Not exported: Only the hash of a single-use token and its expiry; nothing here says anything about its subject. Not erased or retained: The hash of a single-use token, purged after its expiry. |
| `mentorships` | `mentor_pid`, `mentee_pid` | yes | yes | learning |  |
| `mobility_interests` | `worker_pid` | yes | yes | performance |  |
| `movement_items` | `assignee_pid` | no | yes | none | Not exported: A task assigned to a worker about someone else's move; the worker's own joiner and leaver record is exported. Erasure unassigns it. |
| `movements` | `worker_pid` | yes | yes | none |  |
| `notifications` | `worker_pid` | yes | yes | none |  |
| `onboarding_items` | `worker_pid` | yes | yes | recruitment |  |
| `organization_memberships` | `worker_pid`, `person_ref` | yes | yes | none |  |
| `padr_versions` | `worker_pid` | yes | yes | performance |  |
| `path_enrollments` | `worker_pid` | yes | yes | learning |  |
| `pay_information_requests` | `worker_pid` | yes | yes | pay |  |
| `payroll_exceptions` | `worker_pid` | yes | yes | none |  |
| `payslip_queries` | `worker_pid` | yes | yes | pay |  |
| `payslips` | `worker_pid` | yes | no | pay | Kept on erasure: A financial record under statutory retention (WPM-D22), against a pid that identifies no one once the person is erased. |
| `pipeline_members` | `subject_pid` | yes | yes | performance |  |
| `policy_acknowledgements` | `worker_pid` | yes | yes | none |  |
| `position_holders` | `worker_pid` | yes | yes | none |  |
| `positions` | `holder_worker_pid` | yes | yes | none |  |
| `post_fundings` | `worker_pid` | yes | yes | none |  |
| `professional_registrations` | `worker_pid` | yes | yes | learning |  |
| `program_placements` | `worker_pid` | yes | yes | performance |  |
| `qualification_reminders` | `worker_pid` | yes | yes | none |  |
| `qualifications` | `worker_pid` | yes | yes | none |  |
| `resignations` | `worker_pid` | yes | yes | none |  |
| `review_goal_outcomes` | `worker_pid` | yes | yes | none |  |
| `reviews` | `worker_pid` | yes | yes | performance |  |
| `rota_members` | `worker_pid` | yes | yes | none |  |
| `rota_overrides` | `worker_pid` | yes | yes | none |  |
| `rota_swap_requests` | `requester_pid`, `taker_pid` | yes | yes | none |  |
| `scim_pushes` | `worker_pid` | yes | yes | none |  |
| `separation_records` | `worker_pid` | yes | yes | none |  |
| `shift_assignments` | `worker_pid` | yes | no | timeandleave | Kept on erasure: Which shift was covered, against a pid that identifies no one once the person is erased; no free text. |
| `succession_candidates` | `worker_pid` | no | yes | performance | Not exported: A redacted view of the person's own entry is not built yet (WPM-D129), and the export names the exclusion. Erased with the worker. |
| `succession_plans` | `incumbent_pid` | no | yes | performance | Not exported: A role's plan; the risk that its holder leaves is HR's judgement and is not disclosed (WPM-D129). The export names the exclusion. |
| `time_entries` | `worker_pid` | yes | yes | timeandleave |  |
| `time_entry_weeks` | `worker_pid` | yes | yes | none |  |
| `training_enrollments` | `worker_pid` | yes | yes | learning |  |
| `webhook_deliveries` | `subject` | no | yes | none | Not exported: Copies of changes sent to other systems; the records they are about are exported from their own tables. |
| `worker_aspirations` | `worker_pid` | yes | yes | employment |  |
| `worker_backups` | `worker_pid`, `backup_pid` | yes | yes | employment |  |
| `worker_contact_details` | `worker_pid` | yes | yes | none |  |
| `worker_contractor_details` | `worker_pid` | yes | yes | none |  |
| `worker_framework_roles` | `worker_pid` | yes | yes | none |  |
| `worker_goals` | `worker_pid` | yes | yes | performance |  |
| `worker_health_records` | `worker_pid` | yes | yes | none |  |
| `worker_job_levels` | `worker_pid` | yes | yes | none |  |
| `worker_pay_positions` | `worker_pid` | yes | yes | none |  |
| `worker_skill_history` | `worker_pid` | yes | yes | none |  |
| `worker_skills` | `worker_pid` | yes | yes | learning |  |
| `workers` | `person_ref`, `manager_pid` | yes | yes | employment |  |
