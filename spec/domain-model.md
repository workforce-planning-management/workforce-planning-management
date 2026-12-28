# Domain model

All identities are **EntityRef URNs**; WPM's own records use public
UUID `pid`s; every table carries `created_at` / `updated_at` and (where
meaningful) soft-delete `deleted_at`. Money is integer **minor units**
+ ISO-4217 currency (family posture; no floats).

```
Requisition 1──* Application *──1 Candidate
Application (hired) ──▶ Employee 1──* OnboardingItem
Employee *──1 person-ref (+ worker-ref?, organization-ref)
Employee 1──* TimeEntry · LeaveRequest · ShiftAssignment
Employee 1──* BenefitEnrollment *──1 BenefitPlan
Employee 1──* Review · Goal · FeedbackEntry · TrainingEnrollment
Employee 1──* EmployeeSkill *──1 Skill · PathEnrollment *──1 LearningPath 1──* Step
Mentorship (mentor × mentee) 1──* MentorshipSession
Assessment (subject: candidate|employee) 1──* AssessmentResult; *──1 Instrument
DevelopmentPlan 1──* Item · TalentPipeline 1──* Member · Program 1──* Placement
SuccessionPlan 1──* SuccessionCandidate (employee pids)
WellbeingEntitlement 1──* EntitlementAcknowledgement (employee × rule)
PulseSurvey 1──* PulseResponse (NO author column — WPM-D20)
Appraisal 1──* AppraisalNomination 1──0..1 AppraisalResponse (WPM-D21)
Employee 1──* Notification · ErgonomicAssessment 1──* Item · AdjustmentRequest
PayrollRun 1──* Payslip (one per employee per run)
Benchmark (job_title × currency)
```

## Employee (the employment record)

| Field | Type | Notes |
|---|---|---|
| `pid` | UUID | |
| `person_ref` | EntityRef | `person:<pid>` — the human; never raw demographics |
| `worker_ref` | EntityRef? | `worker:<pid>` professional identity, when registered |
| `organization_ref` | EntityRef | the employer |
| `worker_number` | text | employer-scoped, unique |
| `display_name` | text | denormalised cache; refreshable; maskable |
| `status` | enum | `onboarding` \| `active` \| `on_leave` \| `offboarding` \| `terminated` \| `retired` |
| `employment_type` | enum | `permanent` \| `fixed_term` \| `contractor` \| `intern` (the engagement basis; the working pattern is `fte_percent`: WPM-D56) |
| `fte_percent` | int | 1–100 |
| `department` | text | ABAC scoping attribute (`resource.department`) |
| `job_title` | text | benchmarking key |
| `location?` | text (≤ 100) | free-text work location; blank/absent = unknown, never a default place |
| `work_jurisdiction?` | code | where the work is done (a jurisdiction code, WPM-D144), set by HR; never nationality, citizenship or residence; absent = unknown, never the organization's country |
| `manager_pid` | UUID? | another Employee — the org-chart edge |
| `hire_date` | date | |
| `termination_date` / `termination_reason` | date? / enum? | `resignation` \| `dismissal` \| `redundancy` \| `retirement` \| `end_of_contract` |
| `salary_minor` / `currency` | i64 / text | **sensitive**: masked unless HR/payroll/self |

## Talent acquisition

- **Requisition** — `title`, `department`, `location?`, `headcount`,
  `hiring_manager_pid?`, salary band (`band_min_minor`/`band_max_minor`
  + currency), `status`: `draft → open → interviewing → offer →
  filled | cancelled`.
- **Candidate** — pool entry: `name`, `email?`, `person_ref?` (when
  matched to a person record), `summary?`, `tags[]`, `source`
  (`applied` \| `referral` \| `sourced`), `consent_until` (date —
  pool retention is consent-bounded).
- **Application** — `requisition_pid`, `candidate_pid`, `stage`:
  `received → screened → interviewing → offer → hired | rejected |
  withdrawn`; `Interview` rows (`scheduled_at`, `kind`
  (phone/technical/panel), `interviewer_ref?`, `outcome?`).
  **Hiring** an offer-stage application mints the Employee
  (`status = onboarding`) and fills requisition headcount.
- **OnboardingItem** — per new employee: `kind` (`contract` \|
  `background_check` \| `right_to_work` \| `tax_form` \| `equipment`
  \| `training` \| `other`), `status` (`pending → completed |
  waived`), `due_date?`. All items closed ⇒ employee may activate.

## Workforce management

- **TimeEntry** — `worker_pid`, `date`, `minutes` (or clock
  in/out pair), `kind` (`regular` \| `overtime` \| `remote` \|
  `on_call`), `note?`. Overtime = minutes beyond the contracted
  day, derived in the pure core.
- **LeaveEntitlement** — `worker_pid`, `kind`, `year`,
  `minutes_total`; balance = total − approved-taken.
- **LeaveRequest** — `worker_pid`, `kind` (`annual` \| `sick` \|
  `parental` \| `unpaid` \| `compassionate`), `from`/`to`,
  `status`: `requested → approved | rejected → cancelled`;
  approving decrements the balance (sick may go negative —
  documented rule).
- **Shift** — `date`, `start`/`end`, `department`, `location?`,
  `required_headcount`; **ShiftAssignment** — shift × employee;
  the pure core refuses double-booking and leave conflicts.

## HR core

- **BenefitPlan** — `name`, `kind` (`health` \| `pension` \| `perk`),
  `provider?`, `worker_cost_minor`/`employer_cost_minor` + currency.
- **BenefitEnrollment** — employee × plan, `effective_from`,
  `effective_to?`, `status` (`enrolled` \| `ended`).
- **Org chart** — derived: the `manager_pid` tree (cycle-refused at
  write, patient-flow dependency style).

## Talent development

- **ReviewCycle** — `name`, `period_start`/`period_end`, `status`
  (`open` \| `calibrating` \| `closed`).
- **Review** — cycle × employee, `status`
  (`draft → submitted → calibrated → shared`), `rating` (1–5),
  `summary`; **Goal** rows (`title`, `due?`, `status`);
  **FeedbackEntry** rows (`author_ref?`, `text`, continuous —
  attachable outside cycles too).
- **TrainingEnrollment** — employee × `course_ref`
  (`course:`/`courseinstance:` URN), `status`
  (`enrolled → completed | failed | withdrawn`), `completed_on?`,
  `certificate_expires_on?` (expiring certifications drive the
  compliance dashboard).
- **SuccessionPlan** — `position_title`, `department`,
  `incumbent_pid?`, criticality (1–5), `risk_of_loss?` (`low` \|
  `medium` \| `high`), `vacancy_expected_on?`;
  **SuccessionCandidate** — plan × employee, `readiness`
  (`ready_now` \| `ready_1y` \| `ready_2y`), `development_note?`.
  Both the plan's judgements and a candidate's readiness are
  updatable in place; readiness may move **down**.

## Assessments

- **AssessmentInstrument** — the catalog entry for a named test:
  `name`, `category` (`aptitude` \| `personality` \| `psychometric`
  \| `selection` \| `cognitive`), `provider?`, `scales[]` (each must
  suit the category — `cognitive` carries the IQ-style index scales
  verbal_comprehension / working_memory / processing_speed /
  spatial_reasoning / fluid_reasoning; **no composite score exists**,
  and `selection` instruments refuse cognitive scales — WPM-R20),
  `duration_minutes?`, `validity_months?` (drives a completed
  sitting's expiry).
- **Assessment** — one administration: instrument × subject
  (`candidate` \| `employee` + pid) × optional `application_pid`,
  `status` (`scheduled → in_progress → completed → expired`, or
  `cancelled`), `scheduled_on?` / `completed_on?` / `expires_on?`,
  `administered_by?`, `notes?`.
- **AssessmentResult** — assessment × `scale` (one row per scale):
  `raw_score?` / `max_score?` (whole points), `percentile?` (0–100),
  `band?` (`low` \| `below_average` \| `average` \| `above_average`
  \| `high`, derived from the percentile unless given),
  `narrative?`. Sensitive: masked under the ABAC `mask` obligation,
  unmasked reads audited.

## Talent strategy

- **DevelopmentPlan** — employee × `kind` (`upskill` \| `reskill`),
  `target_job_title?` / `target_department?` (**required** for a
  reskill, **refused** for an upskill), `rationale?`, `status`
  (`draft → active → completed`, or `cancelled`), `started_on?`,
  `target_on?`; **DevelopmentPlanItem** — plan × skill,
  `current_level` → `target_level` (1–5, target strictly higher),
  `method` (`course` \| `mentorship` \| `on_the_job` \|
  `apprenticeship` \| `internship` \| `self_study`), `course_ref?`,
  `due_on?`, `status` (`planned` \| `in_progress` \| `achieved` \|
  `abandoned`).
- **TalentPipeline** — `name`, `purpose` (`succession` \| `hiring`
  \| `early_careers` \| `internal_mobility`), target role/department;
  **PipelineMember** — pipeline × subject (`candidate` \|
  `employee`), `stage` (`identified → assessing → developing → ready
  → placed`, `exited` from any open stage, and `ready → developing`
  as a legitimate regression), `readiness?`, `added_on`.
- **EarlyCareerProgram** — `name`, `kind` (`apprenticeship` \|
  `internship` \| `graduate`), `level?`, `duration_months`,
  `min_off_the_job_hours?` (**required** for an apprenticeship),
  `provider_ref?` (an `organization:` URN); **ProgramPlacement** —
  programme × employee, `supervisor_pid?`, `started_on`, `ends_on?`,
  `status` (`offered → active → completed`, or `withdrawn`),
  `off_the_job_hours` (accrued; only an active placement accrues),
  `outcome` (`pending` \| `converted` \| `not_converted` \|
  `withdrawn`).

## Learning & mentorship

- **Skill** — catalog entry (`name`, `category`); **EmployeeSkill** —
  declared proficiency 1–5 + optional target, one row per
  employee × skill (upserted).
- **LearningPath** — ordered `course_ref` steps; **PathEnrollment** —
  employee × path; progress counts only **completed**
  `TrainingEnrollment` rows per step (honest derivation).
- **Mentorship** — mentor × mentee (`proposed → active → completed`,
  `ended` from open states); **MentorshipSession** — dated notes on
  an active pairing.

## Wellbeing (WPM-R25/R26 — WPM-D17/D18)

- **WellbeingEntitlement** — one configurable prompt rule: `kind`
  (`health` \| `benefit`), name/description/info URL, **non-clinical
  predicates only** (age band via the upstream person birth date —
  unknown age fails a banded rule — departments, job titles), `doses`,
  active window, optional `benefit_plan_pid` (benefit-kind only; a
  plan-linked prompt goes quiet once the employee is live-enrolled —
  derived, never stored).
- **EntitlementAcknowledgement** — employee × rule, `response`
  (`booked` \| `done` \| `declined` \| `dismissed`), one optional
  reminder for multi-dose courses (`reminded_on`). A workflow fact,
  never a vaccination status.
- **PulseSurvey** / **PulseResponse** — anonymous by construction
  (WPM-D20): the response row is survey + department + score (1–5) +
  date, **no author column**; results are k-floored (k = 5, counts
  withheld below it).

## 360° appraisals (WPM-R29 — WPM-D21)

- **Appraisal** — subject employee × declared `competencies[]`,
  lifecycle `draft → collecting → shared` (one-way; nominations
  freeze at collecting, responses close at shared).
- **AppraisalNomination** — rater × group (`self` \| `manager` \|
  `peer` \| `report`); self automatic; ≤ 12 raters, ≥ 3 non-self to
  collect.
- **AppraisalResponse** — links to its nomination (procedural
  anonymity: once-per-rater needs the link; **no endpoint serves
  rater-level content**); per-competency scores 1–5 + optional
  comment. The shared-only report aggregates group × competency with
  a floor of 3 on `peer`/`report` cells.

## Notifications, ergonomics, adjustments

- **Notification** (WPM-R31/D23) — employee × kind
  (including `appraisal_request`, `appraisal_shared` and `adjustment_update`),
  neutral body + reference data (never scores/comments/words),
  `read_at`. The two reminder kinds have partial unique indexes on the worker
  and event references in `data`. An `on_call_reminder` uses `rota_pid` and
  `starts_on`. A `policy_due` reminder uses `version_pid`. The internal
  `repeats_reminder` flag excludes historical duplicates only (WPM-T851).
  In-app only. The same erasure and subject-access rules cover every copy.
- **ErgonomicAssessment** / **ErgonomicItem** (WPM-R32/D24) — a DSE
  workstation checklist (default 8 items, each stored with a stable `item_key` the UI translates and its English `name`;
  a custom item has no key, WPM-T386; **no symptom field**);
  items answered `ok`/`issue` + equipment note; completion requires
  every answer; issue-flagged items feed the rota-tier department
  report.
- **AdjustmentRequest** (WPM-R33/D25) — `category` (practical closed
  set), **barrier / impact / adjustment** (all required, the
  requester's words), lifecycle `requested → agreed \| declined \|
  withdrawn`, `agreed → in_place \| withdrawn`; decision note + date.
  **No diagnosis / condition / medical-evidence column exists**;
  masked reads withhold the words; no aggregate reporting surface.

## Payroll & compensation

- **PayrollRun** — `organization_ref`, `period_start`/`period_end`,
  `status`: `draft → calculated → approved → paid` (each step
  audited; recalculation only from `draft`/`calculated`).
  A calculation sets `calculation_revision` (UUID), cleared on reopening (WPM-D277).
- **PayrollException** (`payroll_exceptions`) — `id`, `run_pid`, `worker_pid` and either `reason` or `plan` with
  `currency`, only while awaiting approval. The read looks up the worker number.
- **Payslip** — run × employee: `gross_minor`, deduction lines
  (`kind` (`tax` \| `social` \| `pension` \| `other`),
  `amount_minor`), `net_minor`, `currency`. Net = gross − Σ
  deductions, enforced in the pure core (overflow-refusing).
- **Benchmark** — `job_title`, `location?`, `currency`,
  `market_min_minor` / `market_median_minor` / `market_max_minor`,
  `as_of`; comparison flags employees paid below min / above max.

## Audit & events

Every mutation writes an audit row; **sensitive reads** (employee
record with salary, payslips, review content, 360 reports, adjustment
words, unmasked assessment scores, succession) are audited too — with
one designed exception: a **pulse submission's audit row carries no
actor** (WPM-D20). Events follow the family envelope with kinds such
as `worker_hired`, `leave_approved`, `payroll_run_calculated`,
`review_shared` — see [audit.md](audit.md).

## Subject rights & retention (WPM-R30 — WPM-D22)

Not record types but the lifecycle over all of them: the
**subject-access export** gathers every table keyed to one employee,
and every table that hangs off those rows (exclusions named in the payload); **erasure anonymises** (identity
fields scrubbed to a tombstone `person:` URN, authored free text
scrubbed, row soft-deleted; payroll rows remain under statutory
retention); the **retention sweep** hard-deletes soft-deleted rows
past the floored horizon (`WORKFORCE_PLANNING_MANAGEMENT_RETENTION_DAYS`, default 365, floor
30) across the pinned 41-table list and scrubs expired-consent
candidates.

## Links between tables

**WPM-D274 A record names another by `pid`, and the database enforces the link only inside one record (2026-12-24, WPM-T791).** Six of the 190
tables declare a foreign key, and each is a part of one record that means nothing without it: a goal's measures and check-ins, a yearly
review's versions, a plan's organization nodes, an injury's reports, a webhook's deliveries. Every other link is a `pid` with no constraint, on
purpose:

- **Records go at different times.** Each kind has its own retention horizon, set by the deployer ([retention schedule](governance/retention-schedule.md)). A
  worker's row may go years before or after their payslips. A key from a payslip to a worker would stop one sweep, or delete pay records with
  the other.
- **Erasure keeps what the law keeps.** After it a payslip holds a `pid` that identifies no one (WPM-D22). That is a link to a row that will be gone, by design.
- **Some records belong to other services** (a course, an organization, a person). No key can reach them.

The cost is that the database does not refuse a `pid` that names nothing. The service checks instead: a write that names a record reads that record
first, and refuses when it is not there. That is a rule for a reviewer to hold; no test holds it for every write, and a row written by hand has no check. A new table that is a part of one record, and is deleted with it, declares the key.
*Rejected:* keys on every link, payroll first, for the reasons above; keys marked `NOT VALID`, which the sweep would still meet.

## Entities added since WPM-T36

Every table below is plural, carries a public UUID `pid` (join tables use a
composite natural key) and references identities by `EntityRef` URN or worker
pid. Task ids are in [tasks.md](tasks.md); behaviour in the topic files named.

**Organizations and reporting lines**

- **OrganizationMembership** (`organization_memberships`, migration 2026-09-28) — a
  person's role (`member | hr_admin | payroll_admin | org_admin | viewer | partner`; a caller who holds only `partner` reads the frozen oversight packs and nothing else, WPM-D83) in an
  organization, dated; the basis of "organizations the caller can read".
  **OrganizationConfederation** — a parent/child edge: a membership in a parent
  reads as membership in every descendant.
- **Worker.location**, **Worker.manager_pid** (solid line), **DottedLineReport**
  (`dotted_line_reports`) — a secondary, dated reporting line (WPM-T65/T66).
- **Group**, **GroupMember** — communities of practice / interest, per
  organization or confederation-wide, with `member | lead` and dated
  membership (WPM-T66–T68). A transfer ends memberships that no longer fit.

**Skills, roles and development**

- **RoleProfile** + **RoleSkillRequirement** — a role and the skills it needs
  (`min_proficiency` 1–5, `critical | important | useful`); **CapabilityFramework**
  imports (UK GDAD PCF, ESCO: **EscoOccupation**, **EscoSkill**,
  **EscoOccupationSkill**); **SkillExternalRef**; **WorkerFrameworkRole** — a
  worker's current and past roles per framework (WPM-T57–T64).
- **WorkerSkillHistory**, **WorkerAspiration** (visibility `private | manager |
  everyone`) — skills and aspirations over time (WPM-T64/T65).
- **CpdRequirement**, **CpdEntry**, **ProfessionalRegistration**,
  **MobilityInterest**, **ChangeInitiative** (+ role impacts, skill shifts) —
  WPM-T52–T55.
- **WorkerGoal** (`worker_goals`, WPM-R224) with **GoalMeasure** (`goal_measures`) and **GoalCheckIn** (`goal_check_ins`) — one person's goal for a period, never a score. **ReviewGoalOutcome** (`review_goal_outcomes`, WPM-R225) — a goal in a review: the reviewer's and the reviewee's outcomes and the snapshot frozen on sharing. Not the older `goals`, which are lines inside one review (WPM-R10).
- **InjuryRecord** (`injury_records`, WPM-R221) — an incident: jurisdiction, kind, class, times, counts, an optional worker and a pointer to the statutory record. No description. **InjuryReport** (`injury_reports`) — one report of it to one recipient, owed until it says when and how it went.
- **CourseRequest** (`course_requests`, WPM-R236) — a person's request to take a course whose recorded fee is not zero, and a manager's decision. No fee and no reason are kept on it.
- **SeparationRecord** (`separation_records`, WPM-R222) — one per leaver record: the final pay date and a pay summary reference. The last day and the reason stay on the movement.
- **DevelopmentPlanBenefit** (`development_plan_benefits`, WPM-R230) — a stated yearly benefit of a development plan: year, amount, currency, a named source, who stated it. An estimate, never derived. One a year per plan; soft-deleted; in the subject-access export and erased.
- **LearningBudget** (`learning_budgets`, WPM-R227) — one department's budget for a year and currency. Names nobody.
- **SkillCourse** (`skill_courses`; `fee_minor` and `fee_currency`, both or neither, WPM-R227: no fee is unknown, never free) and `skills.hours_per_level` — the training
  catalogue behind WPM-R44.

**Planning and metrics**

- **WorkforcePlan**, **PlanDemandLine**, **PlanObjective**,
  **DemandLineObjective** — draft worlds, demand and strategy (WPM-T47–T49,
  [strategic-workforce-planning.md](strategic-workforce-planning.md));
  **HeadcountSnapshot** — append-only aggregate headcount (WPM-T45);
  `requisitions.filled_on` for time-to-fill (WPM-T44).

**People and cover** ([people-directory-and-cover.md](people-directory-and-cover.md))

- **EmergencyContact** (`emergency_contacts`) — ranked, ≤ 5 per person, soft-deleted.
- **ExpenseClaim** (`expense_claims`, soft-deleted) and **ExpenseItem** (`expense_items`) — a
  claim of dated, categorised items in one currency, decided by someone other than the claimant
  (WPM-R55; draft/submitted cancelled and free text scrubbed on erasure, amounts kept).
- **HealthRequirement** (`health_requirements`, soft-deleted) and **WorkerHealthRecord** (`worker_health_records`) — a
  requirement an area sets and, per worker, a status and two dates, never a reason; off unless a lawful basis is recorded;
  health data (WPM-R128, WPM-D75). **EqualityDeclaration** (`equality_declarations`) — a worker's voluntary answer to a category the
  deployer defines; off unless a lawful basis is recorded; special-category data (WPM-R125, WPM-D74).
- **WorkerContactDetails** (`worker_contact_details`) — a worker's own home address (structured fields, and
  `address_text`, one free-text block in the person's own order, WPM-D152), telephone numbers (each as typed, and
  derived beside it as ASCII digits and as E.164 where derivable: `phone_mobile_digits`, `phone_mobile_e164`,
  `phone_home_digits`, `phone_home_e164`; emergency contacts likewise, `phone_digits` … `alt_phone_e164`) and personal
  e-mail; replaced as a whole, no history, audited without values, exported and erased with the worker
  (WPM-R124; [self-service-and-worker-requests.md](self-service-and-worker-requests.md)).
- **Engagement** — `workers.engagement_ends_on` (the last day), **EngagementExtension**
  (`engagement_extensions`), **WorkerContractorDetails** (`worker_contractor_details`: supplier, route and
  a rate that is masked like salary) and **EngagementStatusAssessment**
  (`engagement_status_assessments`); exported with the worker and erased with them
  (WPM-R79, WPM-R80; [engagements.md](engagements.md)).
- **ConversionPlan** (`conversion_plans`) — a recorded intent for a contingent engagement (convert, extend, end, undecided),
  proposed and approved by different people; no pay figure; HR-only; exported with the worker and erased with them
  (WPM-R98; [engagements.md](engagements.md)).
- **PostFunding** (`post_fundings`) — where a worker's post is funded from (kind, programme, end date; never an amount); HR-only;
  exported with the worker and erased with them (WPM-R62, WPM-R98).
- **SkillPool** (`skill_pools`, soft-deleted), **SkillPoolMember** (`skill_pool_members`),
  **ProgrammeDemand** (`programme_demands`), **PartnerCommitment** (`partner_commitments`),
  **CapacitySettings** (`capacity_settings`) and **StartDecision** (`start_decisions`) — delivery
  capacity by pool; aggregate FTE in hundredths, programme and partner by URN, no personal data
  (WPM-R56–R60; [delivery-capacity.md](delivery-capacity.md)). A claim received from the peer (`source = ppm`) keeps the peer's
  last event id, when it arrived, when the peer says it sent it (`peer_sent_at`) and, once the peer withdraws it, `peer_withdrawn_at`
  (WPM-R213, WPM-R215).
- **WorkerPayPosition** (`worker_pay_positions`) — one band and step per worker on a
  reference pay scale, and the date they reached the step (WPM-R54; erased with the person).
- **WorkerJobLevel** (`worker_job_levels`) — one current level per worker on a
  reference ladder (not soft-deleted; erased with the person), and the
  `job_level_*` / `pay_*` columns on **RoleProfile** (WPM-R53).
- **WorkerBackup** (`worker_backups`) — ranked cover, ≤ 3, optional dated window.
- **Rota**, **RotaMember**, **RotaOverride**, **RotaSwapRequest** — the on-call
  rotation, its order, swaps, and requests to swap.

**Communication** ([communication-and-leadership.md](communication-and-leadership.md))

- **Announcement** (`announcements`: title, plain-text body, pinned, publish and
  expiry day, optional `department`, ≤ 3 https `links`) and **AnnouncementRead**.

**Joiners and leavers** ([joiners-and-leavers.md](joiners-and-leavers.md))

- **Movement** (`movements`: kind, effective day, reason, status) →
  **MovementItem** (dated checklist item: assignee, done/skipped) and
  **HandoverAction** (the audit trail of a leaver's handover).

**Proposed in Phase 23** (spec round WPM-T268; none is built, and each table's personal-data class is in [plan.md](plan.md)
section 4)

- **PayCategory** (`pay_categories`: name, the job titles in it, the **stated basis** on which they count as equal value, who set it and
  when) — configuration, not inferred ([pay-transparency.md](pay-transparency.md), WPM-R144).
- **PayInformationRequest** (`pay_information_requests`: worker, asked on, **due on** computed from the configured period, answered on) —
  no figure is stored (WPM-R145).
- **AiRegisterEntry** (`ai_register_entries`: feature, Annex III category, overseer role, informed on, log retention, applies from) —
  extends the scoring register ([regulatory.md](regulatory.md), WPM-R148, WPM-D103).
- **WebhookSubscription**, **ScimTarget** (`webhook_subscriptions`, `scim_targets`: endpoint, a reference to the secret, event kinds) —
  no secret value ([integrations.md](integrations.md), WPM-R150–R151). A **webhook delivery** (`webhook_deliveries`: event id, kind,
  subject URN, attempts) holds no body; for a hire or an ending only, `data` keeps the handoff references and date (WPM-D145).
- **PositionStateMove** (`position_state_moves`: position, organization, from, to, date, whether the date is known, for a freeze its reason, deciding role and review date, and whether the row records a holder leaving; append-only, no person; WPM-R288, WPM-R289, WPM-T648) — the dated history of a position's states, which the age of a vacancy is worked out from.
- **PositionHolder** (`position_holders`: position, organization, worker, start, whether the start is known, end; append-only but for closing a tenure once and an erasure cutting its worker, WPM-R290, WPM-D236, WPM-T649) — one tenure of a post's holder, from which the post's continuity is counted.
- **Position** (`positions`: cost centre, budgeted FTE, funding kind, state, a link to the holder, `critical` and a grade of scale, band and pay point, WPM-T660) — a seat, not a person
  ([positions.md](positions.md), WPM-R152, WPM-D104).
- **Jurisdiction**, **JurisdictionParameter** (`jurisdictions`: organization, code, layer, parent, name; `jurisdiction_parameters`:
  organization, code, registry key, JSON value, effective from and to, source, checked on, status `example`/`unverified`/`read`,
  **append-only**, a database trigger refusing an update or a delete) — a deployer's dated, sourced statements, no personal data
  ([worldwide.md](worldwide.md), WPM-D144, WPM-T380).
- An organization may be in multiple time zones (WPM-R315), so a **TimeEntry** has `time_zone?`, the IANA name its `worked_on` is a date
  in (absent = unknown); the organization has none.
- **OrganizationSettings** (`organization_settings`: organization reference, `home_jurisdiction?`, a jurisdiction code) — the legal
  entity's registered jurisdiction, whose chain the organization-level readers resolve; set by HR, absent = unknown (WPM-D153, WPM-T384).
- **Asset**, **AssetIssue** (`assets`, `asset_issues`: kind and tag; worker, issued on, returned on) — no location
  ([joiners-and-leavers.md](joiners-and-leavers.md), WPM-R155).
- **Policy**, **PolicyAcknowledgement** (`policies`, `policy_acknowledgements`: version and audience; worker, version, date) — text held
  by reference ([communication-and-leadership.md](communication-and-leadership.md), WPM-R156, WPM-D105).
- **CredentialIssuance** (`credential_issuances`: worker, credential kind, issued on, revoked on), **SkillMapping** (`skill_mappings`: from
  skill, to skill, basis, confidence) ([skills-and-training.md](skills-and-training.md), WPM-R157–R158).

**Proposed in Phase 24** (spec round WPM-T309; none is built; each table's personal-data class is in [plan.md](plan.md) section 4)

- **Assignment** (`assignments`: worker, optional position, job title, site, area of work, job role, staff group, occupation code,
  cost centre, FTE percent, start, end, primary). A worker has one or more; exactly one current primary, written through to the
  worker row's department, title, location and FTE (WPM-R161, WPM-D112). **CategoryVocabulary** entries (code, label, the standard and
  its code) (WPM-R162). `positions.holder` becomes the holding assignment, and positions gain a `number`.
- **Allocation** (WPM-R275, built WPM-T598; `allocations`: worker, assignment, organization, demand source URN, optional pool,
  from month, to month (both first days, inclusive), `fte_centi` from 1 to 100 and at most the assignment's FTE, status
  `tentative | confirmed | ended`, an optional note of at most 500 characters, who recorded it; soft-deleted). A person's planned
  share of an assignment for a programme, product or service, never effort or performance (WPM-D211). Changes are in the audit
  trail; no history table is kept. `capacity_settings` gains `allocation_tracked` (bool, default false): tracking is per
  organization until organizational units exist (WPM-R257). Pure rules: `allocation` in the domain crate (WPM-T597).
- **Deployment** (proposed, WPM-R277; `deployment`: one row, the deployment's name and when it was bound). It holds no personal
  data. It is checked at every start, before migrations (WPM-D220).
- **CostCentre** (`cost_centres`: code, name, parent, valid from and to), **CodingStructure** (ordered segments), **SubjectiveRule**
  (match fields and the code) (WPM-R163–R165, WPM-D116). **PriorServicePeriod** (person, dates, basis) (WPM-R166).
- `workers.date_of_birth` (WPM-R169, WPM-D114). **LearningRequirement** (subject, basis `statutory | mandatory`, source, refresher
  months, courses, audience) and **LearningCompletion** (worker, requirement, date, source organization) (WPM-R170). **Qualification**
  (worker, kind, title, awarding body, framework level, awarded, expires, `declared | verified`, verifier, evidence reference; no
  certificate) (WPM-R171). Reviews gain a `kind` (`performance | padr`), and a PADR has no cycle (WPM-D176). **PadrVersion** (`padr_versions`, WPM-R172) holds each version's content, two sign-offs and, once signed, the objectives as they stood.
  **FormalProcessFlag** (worker, live, date; no detail) (WPM-R173, WPM-D120).
- **PayrollDetails** (`payroll_details`: payroll number, frequency, tax code, NI category, starter declaration, provider reference; **no
  bank details, no national insurance number**, WPM-D115), **DeductionInstruction**, **PensionScheme** + **PensionTier** +
  **PensionMembership**, **StudentLoanPlan** + **StudentLoanThreshold** (plan, tax year, threshold, rate, source), **PayslipQuery**
  (WPM-R174–R178, WPM-D118, WPM-D119). Payslip deduction kinds gain `student_loan` and `voluntary`, and a held deduction is a line
  marked held with amount zero.
- **SicknessCertificate** (episode dates covered; may be fit with adjustments yes/no; no content), **ReturnToWorkConversation**,
  **AbsenceReview** (review point reached, outcome), **KeepingInTouchPlan** + contact dates, **PhasedReturnPlan** + weeks,
  **OhReferral** (status, consent, dates; no advice), **StressRiskAssessment** (six areas, concern, actions) and an episode's
  `related_to_work` (`yes | no | not_said`) (WPM-R179–R184, WPM-D121–D123). Episodes are derived from sick-leave requests, not stored.
- **AdjustmentPassport** + entries + **PassportShare** (keyed by `person_ref`), **WorkingWithMeProfile** (visibility `private | manager |
  team`), **CandidateAdjustment** (the three WPM-R33 fields; never read by scoring), **SupportSchemeApplication** (status, dates,
  reference; no amount), adjustment `review_on` and the kind `absence_review_points` (WPM-R190–R195, WPM-D125–D127). **No column for a
  condition, diagnosis, label or disability flag exists in any of them.**
- **SuccessionPlan** gains `position_pid` or `role_profile_pid` and `review_on`; **SuccessionCandidate** gains `emergency_cover`.
  **Deputyship** (position or assignment, deputy, rank, standing or window, accepted on, and `may_decide_flexible_working`: set by the holder, or by HR on their behalf while they are unavailable with `granted_by` and a lapse on their return, `null` by default and read as no, WPM-D133) with **DeputyScope** (the closed list) and
  **Unavailability** (a holder's dated hand-over). An **Assignment** of kind `acting` (into a position or role, `full | partial`, pay
  treatment, planned end) holds the substantive assignment `on_hold`; **ActingExtension**, **ActingOpportunity** and
  **ActingInterest** (WPM-R197–R205, WPM-D128–D133).
