# Requirements

Numbered requirements with user stories and acceptance criteria.
IDs are stable; design decisions ([design.md](design.md)) and tasks
([tasks.md](tasks.md)) trace to them. The five-pillar map:
WPM-R1–R3 talent acquisition & onboarding, WPM-R4–R6 workforce
management, WPM-R7–R9 HR service delivery, WPM-R10–R12 talent
management & development, WPM-R13–R14 payroll & compensation,
WPM-R15–R17 cross-cutting.

WPM-R18 and WPM-R19 were never assigned (WPM-T512). The [topic index](index.md)
lists the files that hold further requirements and decisions. The
[requirement index](#requirement-index) lists their individual ids.

## WPM-R1 — Requisitions (ATS pipeline root)

*As a hiring manager I can open a funded requisition so a vacancy is
tracked from approval to fill.*

- CRUD (soft-delete) with organization/department, job title,
  headcount, salary band (minor units), pipeline per
  [talent-acquisition.md](talent-acquisition.md).
- Lifecycle `draft → open → interviewing → offer → filled | cancelled`
  enforced by the pure core; illegal transitions `422` naming the
  current state; `filled` requires hired applications = headcount.

## WPM-R2 — Candidates & applications

*As a recruiter I can track candidates through screening, interviews,
and offer so nothing falls through.*

- Candidate records with consent expiry (`consent_until`); expired
  candidates excluded from pool search and listed for purge.
- Applications per requisition with stage machine
  `received → screened → interviewing → offer → hired | rejected |
  withdrawn`; Interview rows (schedule, interviewer `worker:` URNs,
  outcome); stage changes audited + evented.
- Hiring an application creates the Employee in `onboarding` status
  (one transaction).

## WPM-R3 — Onboarding checklists

*As an HR administrator I can digitize onboarding so nothing statutory
is missed before day one.*

- Template-instantiated OnboardingItem checklists per new hire
  (contract, right-to-work, references, equipment, training, …).
- Employee activation (`onboarding → active`) requires all mandatory
  items complete or explicitly waived with a recorded reason.

## WPM-R4 — Time & attendance

*As an employee I can record my worked time; as a manager I can see
and approve my team's.*

- TimeEntry create/list per employee/day with kind (regular,
  overtime, on-call); >24h/day refused `422`, as is a day after today in the entry's time zone, UTC when it names none (WPM-T704, WPM-R315: an organization may be in
  multiple time zones); overtime derived
  against contracted hours (FTE-scaled) in the pure core.
- Manager approval flips entries to `approved`; only approved time
  feeds payroll (WPM-R13).

## WPM-R5 — Absence & leave

*As an employee I can request leave against my balance; as a manager
I can approve or reject it.*

- LeaveEntitlement per employee/kind/year; LeaveRequest lifecycle
  `requested → approved | rejected | cancelled`.
- Annual leave over remaining balance refused `422`; sick leave may
  go negative but is flagged (as the balance stands at approval, WPM-T703); leave approved before its
  entitlement is granted counts when it is granted (WPM-T702); approval decrements the balance in the
  same transaction; the two-approver race is serialized (one wins).
- **Absence categories** (2026-10-28). Each kind of leave is a category with a **pay** (`paid`, `unpaid` or `policy`: the employer's
  scheme decides, which WPM does not), a balance rule (`enforced`, `may_go_negative`, `none`) and whether a reason may be given.
  Vacation is `annual`; a government holiday is `public_holiday` (paid, no balance); illness or unwellness is `sick` (pay by policy,
  never a reason, WPM-D73); `unpaid` is unpaid; `parental` and `other` keep their balances. `GET /api/absence-categories?pay=` lists
  them. **There is no category for a condition and none for workplace stress**: stress is assessed in the work, not recorded in the
  person (WPM-D121), and a test fails if a category names one.
- **Public holidays are generated, not typed** (2026-10-28). A region's holidays are rules (a fixed date, the nth or last weekday of a month,
  a day counted from Easter, or a fixed day of the tabular Islamic calendar) with a weekend policy (stay, the next free working day, or the
  nearest working day). A year's calendar also holds a day of the next year's rules that is taken within it (a New Year's Day on a
  Saturday, observed on 31 December under `nearest`). The weekend is the organization's `holidays.weekend_days` for the region (WPM-D144, WPM-T379), else the pack's own. `POST /api/holidays/generate` fills
  an organization's calendar for a region and year and is safe to repeat; a day the rules cannot know (a local or one-off holiday) is added by
  hand and never overwritten. **The shipped packs (England and Wales, the United States federal days, Germany nationwide, and Saudi Arabia as a
  shape with a Friday and Saturday weekend and tabular Islamic days) are unverified examples** and say so in every listing; an employer confirms a region against its government's published list. Scottish, Northern Irish,
  state and local days are not in any pack.

## WPM-R6 — Shift scheduling

*As a rota planner I can build shift plans and assign employees
without conflicts.*

- Shift + ShiftAssignment CRUD; double-booking (overlapping
  assignment) refused `422`; assignment overlapping approved leave
  refused `422`; a day's rota view per department.
- A seat whose person has approved leave on a day the shift touches is **not covered**: the assignment stays, each
  assignment says whether its person is `available`, and each shift carries its `cover` (assigned, available, and the
  `gap` of seats no available person holds). Being unavailable is said; why is not (WPM-D29). Approving sickness for
  someone on the rota is never refused. A duty that ends at midnight and leave from the next day are back to back
  (WPM-T711, 2026-12-10). The rota is asked for by a window of days and paged (WPM-T710).
- When assignment and leave approval run together, sickness approval still succeeds. If the assignment
  check sees approved leave it refuses the assignment. Otherwise the assignment may stand. Once both
  requests finish, the rota counts the seat as a gap in either case. Cancelling the leave restores
  availability only for an assignment that was made (WPM-T711, WPM-D29).

## WPM-R7 — Employee records (core HR database)

*As an HR administrator I maintain the single source of employment
truth.*

- Employee CRUD with `person:`/`worker:`/`organization:` URNs
  (shape-validated; display names resolved best-effort), employee
  number (unique per organization), status lifecycle
  `onboarding → active ⇄ on_leave → offboarding → terminated | retired`,
  and `offboarding → active` when notice is withdrawn,
  employment type, FTE percent, department, job title, manager,
  salary (minor units + ISO-4217, sensitive).
- Org chart derived from `manager_pid`; a cycle is refused `422`.

## WPM-R8 — Self-service

*As an employee I can see my own record, payslips, leave, and reviews
without asking HR.*

- Ownership rules (`resource.person = $sub`) let an authenticated
  employee read their own record (salary visible to self), payslips,
  balances, and shared reviews, and submit leave/time — with the
  blanket guard on.

## WPM-R9 — Benefits administration

*As an HR administrator I manage benefit plans; as an employee I
enrol.*

- BenefitPlan CRUD (kind, provider, employee/employer cost in minor
  units); BenefitEnrollment per employee with eligibility window;
  double-enrolment in the same plan refused `422`.

## WPM-R10 — Performance reviews

*As a manager I run review cycles with goals and feedback so
performance is tracked fairly.*

- ReviewCycle → Review per employee with lifecycle
  `draft → submitted → calibrated → shared`; Goals with status +
  weighting; FeedbackEntry rows.
- Review content is high-sensitivity: shared reviews readable by the
  subject; drafts only by the author + HR; reads audited. Until a
  review is shared, its subject and any manager who is not its reviewer
  are told that it exists and its status; the rating, the text, the
  goals and the feedback are marked withheld. HR does not read its own
  unshared review.
- Once a review is shared, its goals and feedback no longer change: a
  new or changed one is refused `422` (WPM-T771).

## WPM-R11 — Learning (LMS over course-service)

*As an employee I enrol in training; as HR I see compliance-training
gaps.*

- TrainingEnrollment against `course:`/`courseinstance:` URNs with
  status (enrolled, in_progress, completed, failed) and certificate
  expiry; an expiring-certificates report (`?within_days=`).

## WPM-R12 — Succession planning

*As an HR director I keep succession plans for critical roles.*

- SuccessionPlan per role (criticality 1–5) with ranked
  SuccessionCandidates (readiness `ready_now | ready_1y | ready_2y`);
  the gap report lists criticality ≥ 4 roles with no `ready_now`
  candidate; plans are high-sensitivity (reads audited).

## WPM-R13 — Payroll runs & payslips

*As a payroll administrator I calculate and approve a pay period so
every active employee gets a correct payslip.*

- PayrollRun per organization/period, lifecycle
  `draft → calculated → approved → paid`; calculation generates one
  Payslip per in-scope employee from salary (FTE-pro-rated), approved
  overtime, and benefit deductions — pure-core arithmetic, stub tax
  tables, minor units, overflow refused. The stub's allowance, rate,
  working minutes in a month and the contracted day are parameters; the
  stub is written for one currency and a run that would pay anyone in
  another is refused (WPM-T383, [worldwide.md](worldwide.md)).
- Payslip invariant `net = gross − Σ deductions` enforced before
  persist; approved runs immutable; re-calculation only in `draft`.

## WPM-R14 — Salary benchmarking

*As a compensation analyst I compare salaries to recorded market
data.*

- Benchmark rows per job title (min/median/max, currency, source,
  as-of); the comparison view flags employees `below_min` /
  `above_max`; benchmark-vs-salary output is payroll/HR-persona data.

## WPM-R15 — AuthN/Z & masking

*As a deployment operator I can activate authentication and express
persona policies without code changes.*

- Family stack: offline PASETO verify, blanket `WORKFORCE_PLANNING_MANAGEMENT_REQUIRE_AUTH`
  guard (default on, WPM-D52), shared ABAC engine; record-level attrs
  (`resource.person`, `resource.department`, `resource.status`);
  `mask` obligation redacts salary/payslip amounts/review content (a
  withheld amount is `null` and the payslip says `withheld`, never `0`: WPM-D260);
  the four personas of [auth.md](auth.md) expressible as policy.

## WPM-R16 — Audit & events

*As a compliance officer I can reconstruct who did and saw what.*

- Every mutation audited + evented (family envelope,
  `WORKFORCE_PLANNING_MANAGEMENT_EVENT_TRANSPORT` memory/outbox); sensitive reads (salary,
  payslips, review content, succession) audited; approvals/waivers
  carry reasons.

## WPM-R20 — Assessments (aptitude / personality / psychometric / selection)

*As a recruiter or an HR lead I can record the tests a candidate or
employee has sat, and read them back as a profile, without the
results turning into an automated verdict.*

- An instrument catalog: name, category, the scales it reports, its
  duration and validity. A scale outside the category is refused —
  except `psychometric`, which spans aptitude **and** personality by
  definition.
- Sittings against a candidate or an employee, optionally tied to an
  application (a mismatched application/candidate pair is refused).
  Lifecycle `scheduled → in_progress → completed → expired` (+
  `cancelled`); completing requires ≥ 1 result and derives the expiry
  from the instrument's validity.
- Per-scale results: whole-number raw / max / percentile (0–100) and
  a band derived from the percentile.
- Derived per-subject profile: the current reading per scale (most
  recent completed, unexpired sitting), the scales **not** assessed,
  and the selection-suitability mean — real scores only, `null` when
  nothing was measured.
- **Sensitive**: a sitting is read by the person it is about and by HR,
  payroll and administrators, like the profile it is part of; `mask`
  obligation honoured on **every** read path (bands survive, scores do not); unmasked reads of scored results
  audited; aggregate analytics report distributions only.
- WPM reports; it does not rank, recommend, or gate a stage on a
  score.
- **Cognitive (IQ-style) testing** is a fifth category with standard
  index scales (verbal comprehension, working memory, processing
  speed, spatial reasoning, fluid reasoning) — per-scale readings,
  **never a composite "IQ number"**, and never permitted on a
  `selection` instrument (an IQ scale cannot ride into hiring
  unreviewed); `psychometric` batteries span it. Equality-law review
  before any selection use is a deployment duty
  ([regulatory.md](regulatory.md)) — the report-never-gate posture
  above applies with full force here.

## WPM-R21 — Upskilling & reskilling plans

*As a manager I can plan a person's development and see whether it
actually happened.*

- `upskill` (deepen the current role, no target role) vs `reskill`
  (build toward a named different role) — the distinction enforced,
  not conventional.
- Items pair a catalog skill with a `current_level → target_level`
  step (1–5, strictly increasing), a method, and a due date.
- **Two** progress figures — declared (items marked achieved) and
  verified (declared proficiency actually reaching the target) — so a
  claim cannot silently stand in for the outcome.
- Lifecycle `draft → active → completed`; a plan cannot complete
  while an item is open.

## WPM-R22 — Talent pipelines

*As an HR lead I can maintain pools of people being grown toward
succession, hiring, early careers, or internal mobility.*

- Members are candidates or employees; stages
  `identified → assessing → developing → ready → placed` with `exited`
  from any open stage.
- Readiness may **regress** (`ready → developing`): a pipeline that
  only moves forward would overstate the bench.
- Health reports the live pool (excluding placed/exited) and the
  ready count.

## WPM-R23 — Apprenticeships & internships

*As an early-careers lead I can run apprenticeships, internships, and
graduate schemes with their obligations recorded rather than assumed.*

- Programmes declare kind, level, duration, provider, and the
  off-the-job training hours a placement must accrue — **required**
  for an apprenticeship.
- Placements: `offered → active → completed` (or `withdrawn`); only an
  active placement accrues hours; **an apprenticeship cannot be
  completed below its minimum**, and the refusal names both numbers.
- Conversion rate divides converted outcomes by **completed**
  placements only; `null` before anything completes.

## WPM-R24 — Workforce intelligence

*As an HR director I can see the shape and capability of the
workforce, and where it is exposed.*

- `overview` (headcount, FTE, tenure, spans of control), `capability`
  (declared skill coverage + gaps, plans in flight, assessment
  coverage), `succession` (bench strength + single points of failure),
  `pipelines` (funnel + early-career conversion).
- Every rate carries `{numerator, denominator, value}` and is `null`
  when the denominator is zero; nothing is imputed; every payload
  names its derivation; no individual's sensitive data appears.

## WPM-R25 — Health entitlement prompts (wellbeing)

*As an HR benefits administrator I can configure public-health
entitlements (e.g. NHS vaccination cohorts) so eligible employees
are prompted through self-service and don't miss free preventative
care.*

- Entitlement rules are configuration, not code (cohorts change year
  to year): each rule declares a name, a plain-language description,
  an information URL, an active window, and eligibility predicates
  over **non-clinical** facts only — age band (date of birth resolved
  via the upstream person client seam), role, department. Rules keyed
  on health status (e.g. an immunosuppressed cohort) are refused by
  design ([design.md](design.md) WPM-D17).
- An eligible employee sees an informational prompt in self-service
  and records one acknowledgement:
  `booked | done | declined | dismissed`. No re-prompt after an
  acknowledgement, except one optional reminder for multi-dose
  courses.
- Privacy: acknowledgements are readable by the employee (`$sub`
  ownership) and by HR as **aggregate uptake counts only** (WPM-D16
  terms); never visible to managers; declining has no recorded
  consequence and nothing feeds reviews or payroll. A rule that
  somebody, but fewer than five people, answered is withheld: no
  counts, rate or conversion (WPM-D313). An HR or payroll role held by
  membership counts the organizations where it is held (WPM-D312).
- WPM prompts and records the acknowledgement; it does not book
  appointments and stores no vaccination status or clinical record.

## WPM-R26 — Benefits awareness

*As an HR benefits administrator I can signpost any entitlement or
benefit — not just health cohorts — so employees discover what they
already have.*

- The WPM-R25 entitlement rules generalise with a closed **`kind`**
  (`health | benefit`). The predicate vocabulary is unchanged — still
  non-clinical facts only (WPM-D17) — and the acknowledgement
  vocabulary is unchanged.
- A `benefit`-kind rule MAY reference an existing benefit plan
  (`benefit_plan_pid`, validated live); the prompt then carries the
  plan reference so self-service can link to enrolment. A `health`
  rule may not reference a plan (kept crisp).
- A plan-linked rule goes **quiet automatically** for an employee with
  a live enrolment in that plan — derived per request from
  `benefit_enrollments`, never stored ([design.md](design.md)
  WPM-D18). WPM signposts; enrolment remains the WPM-R9 act.
- The rule list filters by `?kind=`; the uptake view carries the kind.
- For a plan-linked rule the uptake view also reports **enrolment
  conversion** — of the distinct employees who acknowledged the
  prompt, how many now hold a live enrolment in the linked plan —
  aggregate counts only with WPM-D16 terms (`null`, never `0`, when
  nobody has acknowledged), derived per request, never stored.

## WPM-R27 — Working-time guardrails

*As a rota planner I can see advisory working-time signals so rotas
and recorded time don't quietly drift into unsafe or unlawful
patterns.*

- Derived **entirely from data WPM already holds** — time entries and
  the shift rota, against each worker's limits from their
  organization's jurisdiction profile for where the work is done
  (WPM-D144, WPM-T380; the demo seed's example profile has the shape of
  the UK Working Time Regulations: 17 weeks, 48 hours, 11 hours).
  Signals (advisory):
  - **Average weekly hours** — average weekly recorded minutes over the
    profile's reference window, with WPM-D16 terms; flagged when the
    average exceeds the profile's ceiling. All recorded (non-deleted)
    time counts, not just approved — a safety signal must not wait for
    approval.
  - **Daily rest** — consecutive shift assignments (recent and planned)
    closer together than the profile's rest floor.
  - **No limit configured** — a worker whose profile gives no value (or
    who has no `work_jurisdiction`) is counted as not configured, never
    flagged and never passed.
- **Advisory, never blocking** ([design.md](design.md) WPM-D19): the
  view flags; it refuses nothing, and assignment/time endpoints are
  unchanged.
- Visibility equals the underlying workforce data (the rota and time
  entries): the flagged list names employees exactly as the rota does;
  no salary-grade masking applies and no new persona is introduced.

## WPM-R28 — Wellbeing pulse (anonymous)

*As an HR lead I can run a periodic anonymous pulse so the
organisation hears how people are doing without anyone's answer being
attributable.*

- A pulse survey has a name, one question, and an active window; an
  eligible employee submits one score on a closed 1–5 scale.
- **Anonymous by construction** ([design.md](design.md) WPM-D20): the
  stored response carries the survey, the employee's *department*, the
  score, and the date — **no author column exists**, and the
  submission's audit row records no actor. Because no author link is
  stored, duplicate submissions are technically possible; the results
  view therefore counts *responses*, never *respondents*, and says so.
- Results are aggregate-only with a **k-anonymity floor of 5**: a
  department cell with fewer than 5 responses is suppressed (marked,
  its statistics withheld), and the overall block is suppressed below
  the same floor. Means carry WPM-D16 terms (`null`, never `0`).
- Submitting requires the caller to be the employee (`$sub` ownership
  when enforcement is on); a survey outside its window refuses `422`.

## WPM-R29 — 360° appraisals

*As an HR lead I can run a multi-rater (360°) appraisal so an
employee's development picture comes from a full circle — manager,
peers, direct reports, and themself — not one boss.*

- An appraisal belongs to a subject employee and declares its
  **competencies** (a capped list of short labels) at creation; a
  **self** nomination for the subject is created automatically.
- **Nominations** name the raters (employees) and their **group** —
  `self | manager | peer | report` (external raters are deferred: WPM
  has no identity for them). One nomination per rater; at most 12
  raters; only the subject may be `self`.
- Lifecycle `draft → collecting → shared` (pure core): moving to
  `collecting` requires at least **3 non-self nominations**;
  nominations are frozen once collecting.
- A **response** is one rater's per-competency scores (1–5, every
  declared competency required) plus an optional comment — accepted
  only while `collecting`, only from a nominated rater, once per
  rater (`$sub` ownership when enforcement is on). Who has responded
  is visible (chasing non-responders is the point); **what** they said
  never is, per rater.
- The **report** (readable once `shared`, by the person, their line
  managers and HR; reads audited like review content) aggregates per group × competency (count + mean) and pools
  comments per group, with a **group floor of 3** for `peer` and
  `report` — below it the group's cell and comments are withheld,
  count included. `manager` and `self` disclose at n = 1 **by
  convention** (a manager's feedback is accountable; the self view is
  the subject's own) — see [design.md](design.md) WPM-D21.
- Development-facing, not pay-facing: the report is not an input to
  payroll or benchmarking, and nothing in it feeds WPM-R13/R14.
- **Rater self-service**: an employee can list their own pending
  requests (`collecting` appraisals where they are nominated and have
  not yet responded — subject, group, competencies; `$sub`-owned) and
  respond from there. The view discloses only what the rater already
  knows: that they were invited.

## WPM-R30 — Subject rights & retention

*As a data-protection officer I can answer a subject-access request,
honour an erasure request, and run the retention schedule — without
pretending WPM can do things it cannot.*

- **Subject access** — `GET /api/workers/{pid}/subject-access`
  returns everything WPM holds keyed to that employee, in one JSON
  document (`$sub`-owned / HR per policy; the export itself is
  audited). Named exclusions, stated in the payload: pulse responses
  (structurally impossible — no author link exists, WPM-D20) and
  other raters' 360° content about the subject (third-party data; the
  shared report aggregate stands in), succession planning (WPM-D129),
  and what the person recorded about others in their job. What hangs off
  a person's record is exported with it: a review's goals and feedback,
  a plan's steps, an assessment's results, a mentorship's sessions
  (WPM-T784). A person's own copy also withholds
  the rating, text, goals and feedback of a review not shared yet (WPM-R10) and says so;
  HR's copy has them, so HR can answer a formal request in full.
- **Erasure** — `POST /api/workers/{pid}/erase` (destructive-
  classified) **anonymises rather than deletes**
  ([design.md](design.md) WPM-D22): identity fields are scrubbed and
  the record soft-deleted, the employee number is scrubbed with the
  name, free text they authored is scrubbed, their appraisals-as-subject
  are closed, and what is about them only (reviews with their goals and
  feedback, development plans, skills, enrolments, placements,
  assessments, and the outbox events that name them) is deleted, while payroll/financial rows
  remain (statutory retention) keyed to a pid that no longer
  identifies anyone. Refused (`422`) while the employee is not
  `terminated`/`retired` — an active employment relationship is the
  lawful basis for the data. A record already soft-deleted can be erased,
  and read by subject access, whatever status it was deleted in (WPM-D294).
  Messages that name the person go, whoever they were sent to (WPM-D295),
  and so does their own applicant record with what was written on it,
  unless another live record of the same person needs it (WPM-D296).
- **Retention** — `GET /api/retention` reports, per table, the
  soft-deleted rows older than the horizon and the expired-consent
  candidates; `POST /api/retention/sweep` (destructive-classified)
  hard-deletes those rows, erasing a worker before their record is
  removed (WPM-D294), and scrubs expired candidates, and those with no
  consent date and no change for the recruitment horizon, clearing the
  notes and assessments about them (WPM-D297). The horizon
  is `WORKFORCE_PLANNING_MANAGEMENT_RETENTION_DAYS` (default 365, floor 30 — a sweep that could
  run at 0 calendar days would turn soft-delete into hard-delete); the sweep
  is audited with its counts.
- Out of code scope, still gate WPM-G2: lawful-basis mapping,
  jurisdiction-correct payroll tables, equality-law review of scoring
  ([regulatory.md](regulatory.md)).

## WPM-R31 — 360° notifications

*As a rater I find out that my feedback is wanted; as a subject I find
out my report is ready — without leaving the app.*

- **In-app notifications**, written by WPM's own lifecycle
  transitions ([design.md](design.md) WPM-D23): moving an appraisal to
  `collecting` notifies **every rater** (self included — the
  self-assessment is a task too); moving to `shared` notifies the
  subject.
- A notification carries a kind (`appraisal_request` |
  `appraisal_shared` | `adjustment_update`), a neutral body, and
  reference data (the appraisal, the subject's name for a request) —
  **never** scores, comments, or the words of an adjustment request
  (the WPM-D21 posture extends to notifications).
- `GET /api/workers/{pid}/notifications` (`$sub`-owned; unread
  first) and `POST /api/notifications/{pid}/read` (owner-only).
- Erasure deletes the employee's notifications; the subject-access
  export includes them.
- Out of scope, stated: outbound delivery (email/push). Identities are URNs,
  and the contact details and emergency contacts a person records are for
  people to use, not an address the service sends to, so external channels are
  a deployment integration over the upstream person service, not a WPM
  feature.

## WPM-R32 — Ergonomic (DSE) workstation assessments

*As an HR/safety administrator I can run display-screen-equipment
assessments (UK DSE Regulations shape) so workstation problems are
recorded and fixed — without WPM becoming a health record.*

- An assessment belongs to an employee, names the **workstation**
  (e.g. "Desk 4.12", "home office"), and instantiates a checklist —
  the default DSE item set (screen, chair, keyboard/mouse, desk,
  lighting, posture/leg room, breaks, software legibility) or a
  custom list.
- Items are answered `ok` / `issue` (with an optional **equipment**
  note); completing the assessment requires every item answered
  (the WPM-D15 record-and-enforce posture) and stamps the date.
- **About the workstation, never the body**
  ([design.md](design.md) WPM-D24): no symptom, condition, or
  health field exists; notes describe equipment and environment.
- `GET /api/ergonomics/issues` reports open issues (`issue`-flagged
  items) by department with employee, workstation, item, and note —
  rota-tier visibility (WPM-R27 precedent); counts per department.
- Erasure soft-deletes the employee's assessments and scrubs item
  notes; the subject-access export includes them; both tables join
  the retention sweep.

## WPM-R33 — Reasonable adjustments (neurodiversity-inclusive)

*As an employee I can ask for changes that help me do my job — a
quieter place, written instructions, agendas in advance, flexible
breaks, clear priorities — without arriving with a diagnosis letter;
as a manager/HR I can agree them and put them in place.*

- A request records **the useful bit and nothing else**: the
  **barrier** faced, the **impact** on the work, and the **change**
  that would reduce it — all three required, in the requester's own
  words, in writing. A closed suggestion `category`
  (`written_instructions | agendas_in_advance | quieter_workspace |
  flexible_breaks | clear_priorities | equipment | schedule | other`)
  aids reporting-free navigation.
- **No diagnosis field exists** ([design.md](design.md) WPM-D25 —
  the WPM-D17/D24 unrepresentability move): no condition, no
  neurodiversity label, no medical-evidence flag. A diagnosis is
  never required to ask, and WPM has nowhere to put one.
- Lifecycle `requested → agreed | declined | withdrawn`;
  `agreed → in_place | withdrawn` (pure core; decisions carry an
  optional practical note and are audited; the employee is notified
  in-app on every decision).
- Content is high-tier: a masked read keeps category + status and
  **withholds the words** (barrier/impact/adjustment/note); reads are
  audited. `$sub`-owned for the employee's own requests.
- "Save a copy": the subject-access export includes every request
  verbatim; erasure scrubs the words and soft-deletes the rows; the
  table joins the retention sweep. No aggregate reporting surface
  exists in v1 — a per-department "adjustments count" would invite
  exactly the inference this design refuses.

## WPM-R17 — Family fixtures

- OpenAPI + Swagger, `Accepts-version` negotiation, `/metrics.prom`,
  OTLP tracing, health routes, Podman build, `#![forbid(unsafe_code)]`,
  clippy-pedantic, input caps → `422`, unknown-pid → `404`.

## WPM-R34–R38 — Strategic workforce planning

Role profiles and required skills (R34), headcount snapshots (R35),
workforce plans and demand lines (R36), forecast and gap analysis (R37),
and strategic alignment (R38) are specified in
[strategic-workforce-planning.md](strategic-workforce-planning.md).

## WPM-R39–R50 — People, skills, joiners/leavers, communication, localization

Specified in their topic files; each requirement there carries its
acceptance criteria and traces to the tasks that delivered it:

- **WPM-R39–R42** employee directory, emergency contacts, backups (cover),
  the on-call rota (rotation, swaps, swap requests, reminders) —
  [people-directory-and-cover.md](people-directory-and-cover.md)
  (WPM-T74–T81).
- **WPM-R55** employee expense claims — [expense-claims.md](expense-claims.md) (WPM-T97).
- **WPM-R52–R53** Google's technical job levels L3–L11 as reference data, a
  worker's level, and a role's level and pay band —
  [job-levels.md](job-levels.md) (WPM-T93–T94).
- **WPM-R134** match worker records, and say what the answer rests on —
  [worker-matching.md](worker-matching.md) (WPM-T226).
- **WPM-R143** the API is versioned by the `Accepts-version` header at `/api`, never by a URL segment such as `/api/v1` —
  [production-readiness.md](production-readiness.md) (WPM-D98, WPM-T245).
- **WPM-R142** one deployment holds 200,000 workers in one organization: every view answers without a failed request and
  without a size refusal, within a stated time at the load test's concurrency — [production-readiness.md](production-readiness.md)
  (WPM-D95, WPM-D96, WPM-T239, WPM-T240).
- **WPM-R141** a breached tolerance can be escalated by a person, up three levels, and decided by an administrator, with
  the measure recorded at each step — [tolerances.md](tolerances.md) (WPM-T235).
- **WPM-R140** a workforce plan has tolerances in time, cost, resources and risk, and shows red, amber or green for
  each and overall — [tolerances.md](tolerances.md) (WPM-T234).
- **WPM-R139** a CPD requirement can be corrected or withdrawn, and a worker's progress says whether the pace is
  enough and on what basis — [skills-and-training.md](skills-and-training.md) (WPM-T233).
- **WPM-R138** a course, a CPD entry from the learning system and a training enrolment link to the course in the
  learning management system, from a template the deployer sets —
  [skills-and-training.md](skills-and-training.md) (WPM-T232).
- **WPM-R137** the service fails cleanly when its database misbehaves, and heals —
  [production-readiness.md](production-readiness.md) (WPM-T229).
- **WPM-R136** ask which existing workers a new hire might already be, read-only, a name alone is review —
  [worker-matching.md](worker-matching.md) (WPM-T228).
- **WPM-R135** a data table's labels fall back to the Lily label pack, behind WPM's own catalogue —
  [operations-and-governance.md](operations-and-governance.md) (WPM-T227).
- **WPM-R89–R94** backup and restore, operations documents, retention per record
  kind, the information governance pack, Entra ID sign-in, and every page in every
  locale — [operations-and-governance.md](operations-and-governance.md)
  (WPM-T146–T155).
- **WPM-R72–R74, R77, R78, R87, R88** sign-in on by default, security headers and
  CORS, rate limiting, a standalone build with CI, license texts, releases and
  generated status — [production-readiness.md](production-readiness.md)
  (WPM-T123–T128, T144, T145).
- **WPM-R161–R178** the electronic staff record: assignments, categories, cost centres, financial and subjective coding,
  annual service, the person-centric record, date of birth, statutory and mandatory learning, qualifications, the PADR, step
  readiness, payroll information, deductions, pensions, student loans and my payslips —
  [staff-records-and-pay.md](staff-records-and-pay.md) (proposed; WPM-T309–T325).
- **WPM-R179–R189** sickness absence, return-to-work, review points, long-term absence, occupational health, work-related
  stress, absence measures and help for line managers — [absence-and-line-managers.md](absence-and-line-managers.md)
  (proposed; WPM-T326–T333).
- **WPM-R190–R196** the adjustments passport, "working with me", adjustment reviews, absence rules that adjust, candidate
  adjustments, support schemes and disability equality measures — [disability-and-adjustments.md](disability-and-adjustments.md)
  (proposed; WPM-T334–T337).
- **WPM-R197–R205** succession on positions with evidence beside readiness, deputies, and acting up —
  [succession-deputies-and-acting-up.md](succession-deputies-and-acting-up.md) (proposed; WPM-T338–T344). Extends WPM-R12.
- **WPM-R51, R54** a national public-sector pay scale, a
  salary-placement lookup, and a worker's band and step with eligibility reminders —
  [pay-scales.md](pay-scales.md) (WPM-T92, T96).
- **WPM-R43–R44** skills gap analysis, training time recommendations —
  [skills-and-training.md](skills-and-training.md) (WPM-T87–T88).
- **WPM-R45–R46** joiner and leaver records with dated checklists, the
  last-day handover — [joiners-and-leavers.md](joiners-and-leavers.md)
  (WPM-T89).
- **WPM-R47–R49** announcement feed, the CEO dashboard, workforce insights —
  [communication-and-leadership.md](communication-and-leadership.md)
  (WPM-T69, T82–T86).
- **WPM-R50** localization and content-as-data (locale routes — one full-code address per locale —
  Sveltia CMS) — [locales-for-global-sharing-with-svelte](locales-for-global-sharing-with-svelte/index.md)
  § "How WPM applies this" (WPM-T70–T72).
- **WPM-R206–R211** cross-app bridges: the agency and supplier link, the hire handoff, an overlap check (to contact-relationship-management), the capacity what-if answer, programme demand in and people-impact out (to project-portfolio-management); references and aggregates only. See [cross-app-bridges.md](cross-app-bridges.md).
- **WPM-R212** the regulatory register names the MHRA and what it covers; no workforce duty is claimed until its guidance is read — [mhra.md](mhra.md) (WPM-T362).
- **WPM-R213** the capacity model works alone and works with PPM's: an explicit pool mapping, one owner per fact for a linked pool (supply WPM, demand PPM), sources and ages shown, never summed — [cross-app-bridges.md](cross-app-bridges.md) (WPM-T363–T366).
- **WPM-R214** the target is worldwide: every standard, protocol, convention and locale must have equitable capability for countries, regions and federations worldwide; jurisdiction is data, not code — [worldwide.md](worldwide.md) (WPM-D143; WPM-T367–T371).
- **WPM-R215** the peer withdraws a demand figure by sending zero (the claim is closed and marked withdrawn by the peer; a start decision is kept), idempotent on the event id within the same pool, programme and month, and an event older than the last applied one (`sent_at`) is ignored — [cross-app-bridges.md](cross-app-bridges.md) (WPM-D146, WPM-D148; WPM-T387, WPM-T397).
- **WPM-R217** a static documentation site of WPM's documents and role briefs, in each brief's locale with a switcher, exported to the organization's `github.io` repository with `git subtree` — [github-pages-site.md](github-pages-site.md) (WPM-D150; WPM-T392, WPM-T399).
- **WPM-R216** the worker list returns only the fields a caller names (`?fields=`, an allowlist; unknown is 422) under the same policy and scope, and audits a salary read for each worker whose salary it carries unmasked — [cross-app-bridges.md](cross-app-bridges.md) (WPM-D147; WPM-T388).
- **WPM-R243** getting help is obvious everywhere: a Help link in every header, a public help page, and every error saying what to try and linking to help — [help-and-learning.md](help-and-learning.md).
- **WPM-R244** walkthroughs for an employee, a manager and HR under the tour, each task saying where to click and what you see — [help-and-learning.md](help-and-learning.md).
- **WPM-R247** the light and the dark theme pass axe's WCAG A and AA rules on every page of the UI and the website; a reader who has not chosen gets the one the browser's light/dark setting asks for; every other Lily theme stays on offer and is not held to it, because the reader chose it — [themes-and-contrast.md](themes-and-contrast.md).
- **WPM-R248–R252** configuration checked whole at start, given-up webhook deliveries shown and replayed in a batch an
  administrator chooses, every built requirement cited by a test, and a frozen catalogue of metric and log-event names —
  [lessons/integration-hub-rewrite-it-in-rust/index.md](lessons/integration-hub-rewrite-it-in-rust/index.md) (proposed; WPM-T508–T521).
- **WPM-R253** the website keeps a reader's theme (in `localStorage` and a first-party cookie) and text size only when they choose them, and a privacy notice at `/<locale>/privacy/` in every locale, linked from every page of the website and the application, names everything either keeps in a browser, why, and how to remove it — [github-pages-site.md](github-pages-site.md) (WPM-D201; WPM-T522).
- **WPM-R245** an employee finds their mandatory training and the certifications their role requires in one place from `/me`, most urgent first, with expiry days and a link to act — [help-and-learning.md](help-and-learning.md).
- **WPM-R254–R266** (proposed 2026-11-20, from customer feedback; part built) pay scales as configuration published by two people, a post's band and pay point, analysis over up to three combined dimensions with complementary suppression, organizational units and service delivery models, products and services as demand with critical-service floors, slack, conflict and reallocation signals with an internal-first check, planned versus actual at pool level, scenarios with levers, lineage and immutable versions, impact per version, as-is versus to-be, cost to and from finance, forecast accuracy, and a planning overview — [workforce-planning-and-scenarios.md](workforce-planning-and-scenarios.md) (WPM-T553–T573).
- **WPM-R275** (decided by the owner 2026-11-20) per-person allocation across programmes, products and services by month, with over-allocation, availability, leave clashes and reconciliation with pool demand; named reads limited and audited; no utilization score — [workforce-planning-and-scenarios.md](workforce-planning-and-scenarios.md) (WPM-D211; WPM-T596–T600).
- **WPM-R276** (decided by the owner 2026-11-20) the resource manager role: a membership role an `org_admin` grants or the identity-provider role `wpm-resource-manager`; reads and writes allocations, not their own, and nothing else of HR's — [workforce-planning-and-scenarios.md](workforce-planning-and-scenarios.md) (WPM-T601).
- **WPM-R267–R274** (proposed 2026-11-20; part built) supplier assurance for a health buyer: support access approved by the buyer, scoped, expiring and audited; a deployment pinned to its organizations; a required MFA context in the token; application-level encryption of free text and special-category columns; the audit chain's head anchored outside the database; declared and checked data residency with a processing-destinations list; a whole-organization export at exit; and a destruction record — [supplier-assurance.md](supplier-assurance.md) (WPM-T574–T595).
- **WPM-R277** (proposed 2026-11-20; built) one deployment, one database: `WORKFORCE_PLANNING_MANAGEMENT_DEPLOYMENT_ID` is bound into the database on the first start and checked at every start, before migrations, so a service never starts against another buyer's database; follows CRM-R105 in the sibling CRM — [supplier-assurance.md](supplier-assurance.md) (WPM-D220; WPM-T603).
- **WPM-R280–R286** (proposed 2026-11-23, at the owner's request) native iPhone and Android apps over the one API, with no new endpoint: connect and sign in through the system browser with PKCE and the token in the Keychain or the Android Keystore, my time off with an unknown allowance never shown as zero, request and cancel leave by the service's own rules, accessible, localizable, themed screens built from Lily, and phones and tablets, managed and personal devices alike (the deployment address from managed app configuration, nothing required of a personal device), and record text never copied onto the device — [mobile-apps.md](mobile-apps.md) (WPM-D224–D229; WPM-T638–T644).
- **WPM-R299–R301** (proposed 2026-11-29; R301 added 2026-11-30: a tab knows whose session it holds) browser session and signing-key hardening: the interface's API proxy serves a state-changing request only with proof it came from its own pages (`Sec-Fetch-Site: same-origin`, or an `Origin` equal to its configured origin), and a token with an unknown `kid` causes at most one shared, rate-limited key refetch, keeping the old keys on failure. See [browser-session-and-key-hardening.md](browser-session-and-key-hardening.md).
- **WPM-R288–R298** (proposed 2026-11-24) leadership continuity, cover and reorganization: the state history of a position and the age of a vacancy; a freeze with a reason, a decider and a review date; the holder history of critical posts; temporary cover (acting, secondment, interim) with its whole length; requisition approval steps as a setting that is off; a reorganization with a clock and an end that releases what it holds; answers to pulse themes; sustained, not only done; authority stated beside accountability; a minimum offer for every manager; a directory of routes and counts for raising a concern. See [leadership-continuity-and-reorganization.md](leadership-continuity-and-reorganization.md).
- **WPM-R302–R305** (2026-12-01) organization scope on writes (a write into an organization needs it in the caller's scope; a persona by attribute and the person themselves are outside the rule), subject access for the subject, HR and administrators, concurrent changes to one record serialise, and a webhook endpoint is https and not local in production. See [organization-scope-and-concurrent-writes.md](organization-scope-and-concurrent-writes.md).
- **WPM-R306** (2026-12-02) a list for people to work through is paged and is one call: the approver's leave list returns the name with each request, and the workers page offers more. See [lists-that-do-not-truncate.md](lists-that-do-not-truncate.md).
- **WPM-R307–R309** (proposed 2026-12-02) every wait on the database has a deadline and an expired one answers `503`; a release is approved in a protected environment, since a pushed tag does not prove a person chose it; a public repository holds no private identifier of a real deployment. See [bounded-waits-and-release-approval.md](bounded-waits-and-release-approval.md).
- **WPM-R310** (2026-12-03) the sitemaps are an index, one file per locale with hreflang alternates, built by the site and copied into `locales/<locale>/sitemap.xml`. See [github-pages-site.md](github-pages-site.md).
- **WPM-R311** (2026-12-03) every folder in a non-English locale is named in that locale's language and script (the site's addresses keep the English word, and the site finds each folder by peer id). See [github-pages-site.md](github-pages-site.md).
- **WPM-R312–R314** (2026-12-04) the service's own outbound TLS offers the hybrid group `X25519MLKEM768` first; a cryptography inventory is kept and a check fails when it goes stale; no unaudited post-quantum package and no quantum-safety claim. See [post-quantum-cryptography-in-wpm.md](post-quantum-cryptography-in-wpm.md).
- **WPM-R315** (2026-12-05) an organization may be in multiple time zones (global companies, worldwide nonprofits, multinational
  agencies, nomad workers), so a time entry carries its own IANA time zone and "today" is judged in it. See [worldwide.md](worldwide.md).
- **WPM-R316** (2026-12-10, the owner's decision) payroll is auditable by government entities through a **payroll compliance
  inspector**, an external role (token attribute `payroll_compliance_inspector`) that sees anonymous compliance aggregates of finalised
  payroll runs across the deployment (minimum-wage and statutory-overtime outcomes, with every small group withheld) and never sees
  person-identifying information, pay, any other route, or a write. See [payroll-compensation.md](payroll-compensation.md).
- **WPM-R317** (2026-12-10) a professional registration's status is an **expiry status** worked out from its two recorded dates, and
  says so: one whose start is after today is `not_started`, never `valid`, and is not counted as expiring; nothing claims the
  regulator's register was checked. See [skills-and-training.md](skills-and-training.md).
- **WPM-R319** (2026-12-20) every canonical page of the documentation site carries a Schema.org JSON-LD `@graph` (including `WebSite` `SearchAction`, honest demo `SoftwareApplication` / `SoftwareSourceCode`, SPDX licenses, and author ORCID), `/404.html` carries none, and [`docs/faq/index.md`](../docs/faq/index.md) is published at `/faq/` with `FAQPage` Q&A structured data extracted from its Markdown. See [github-pages-site.md](github-pages-site.md).
- **WPM-R329** (built 2026-12-25) approve only the calculation reviewed, with its omissions and undeducted benefits
  available again after a retry. See [payroll and compensation](payroll-compensation.md).

- **WPM-R328** (built 2026-12-24) a page downloads one language and what it shows, under a size budget the build enforces, and after an action reads again only the
  sections it changed — [production-readiness.md](production-readiness.md) (WPM-D273, WPM-T782).
- **WPM-R330–R334** (built 2026-12-25) rootless Podman containerization, independent supply-chain inventory, `FROM scratch` static MUSL API image with `cargo-auditable` and minimal shared Debian base recipe, hardened non-root runtime privileges and fail-closed `<SETTING>_FILE` secret mounts, `HIGH`/`CRITICAL` + CISA KEV vulnerability gating with coverage checks, independent Ed25519 signing and offline verification of portable OCI archives, replaceable `zot` OCI registry, and independence testing — [containerization-in-wpm.md](containerization-in-wpm.md) (WPM-D278–D281, WPM-T834).
- **WPM-R320–R327** (2026-12-22, from the [audit](../docs/audits/2026-12-22.md); R320–R325 built and R326 in part, R327 proposed) in short: **R320** overtime pays the same hourly rate
  at every FTE; **R321** a payroll run pays a person working their notice and names everyone it leaves out; **R322** an organization has one live
  run for a month — [payroll-compensation.md](payroll-compensation.md). **R323** ending employment has an effective date and settles shifts,
  enrolments and posts — [hr-core.md](hr-core.md). **R324** a hire obeys its requisition and the worker rules —
  [talent-acquisition.md](talent-acquisition.md). **R325** no day of leave is charged twice, and a handed-over shift passes the checks of an assigned
  one — [workforce-management.md](workforce-management.md). **R326** the interface never saves what it has not read, sends nothing on Cancel, keeps
  typed text, and never shows a failed read as none — [self-service-and-worker-requests.md](self-service-and-worker-requests.md). **R327** line
  coverage is held at 99%, by floors that only rise — [testing.md](testing.md). (WPM-D266–D268; WPM-T765–T807, in [tasks.md](tasks.md))
- **WPM-R335** (2026-12-27) Operators can restore, run drills, measure load and run parallel tests with inherited
  database settings. Every child uses the database selected for its step, including erasure replay on the restored copy.
  Each run removes only resources it successfully created. A refusal or failed creation preserves existing databases,
  roles, containers and the previous load log. See WPM-D282 and WPM-T839, WPM-T844 and WPM-T845.
- **WPM-R336** (2026-12-27) A release serves `linux/amd64` and `linux/arm64`. Each architecture is built, started under the
  hardened runtime settings and scanned on a machine of its own, with no emulation. The jobs that build hold no signing
  key and cannot publish. Both architectures are signed and verified before the first push, a bundle named for one
  architecture whose image is built for another is refused, and the version tag is published only when it serves both.
  Packaging one architecture preserves the other bundle. The two signed manifests must agree on version and
  revision before the first push. See WPM-D283 and WPM-T856.
- **WPM-R337** (2026-12-31) A planning answer says what it does not know and what did not act: supply that cannot be projected
  leaves unmet demand unknown, a lever that could not be evaluated is listed as not applied, and a published scenario version is
  never changed — [workforce-planning-and-scenarios.md](workforce-planning-and-scenarios.md).

## Requirement index

<!-- begin topic index -->

| File | IDs |
| --- | --- |
| [absence-and-line-managers.md](absence-and-line-managers.md) | WPM-R179, WPM-R180, WPM-R181, WPM-R182, WPM-R183, WPM-R184, WPM-R185, WPM-R186, WPM-R187, WPM-R188, WPM-R189 |
| [bounded-waits-and-release-approval.md](bounded-waits-and-release-approval.md) | WPM-R307, WPM-R308, WPM-R309 |
| [browser-session-and-key-hardening.md](browser-session-and-key-hardening.md) | WPM-R299, WPM-R300, WPM-R301 |
| [communication-and-leadership.md](communication-and-leadership.md) | WPM-R47, WPM-R48, WPM-R49 |
| [containerization-in-wpm.md](containerization-in-wpm.md) | WPM-R330, WPM-R331, WPM-R332, WPM-R333, WPM-R334 |
| [cross-app-bridges.md](cross-app-bridges.md) | WPM-R206, WPM-R207, WPM-R208, WPM-R209, WPM-R210, WPM-R211, WPM-R215, WPM-R216 |
| [disability-and-adjustments.md](disability-and-adjustments.md) | WPM-R190, WPM-R191, WPM-R192, WPM-R193, WPM-R194, WPM-R195, WPM-R196 |
| [expense-claims.md](expense-claims.md) | WPM-R55 |
| [github-pages-site.md](github-pages-site.md) | WPM-R217, WPM-R231, WPM-R246, WPM-R253, WPM-R310, WPM-R311, WPM-R319 |
| [help-and-learning.md](help-and-learning.md) | WPM-R243, WPM-R244, WPM-R245 |
| [hr-core.md](hr-core.md) | WPM-R323 |
| [human-capital-reporting.md](human-capital-reporting.md) | WPM-R147 |
| [individual-goals.md](individual-goals.md) | WPM-R224, WPM-R225, WPM-R226, WPM-R232, WPM-R233, WPM-R234, WPM-R235, WPM-R236 |
| [integrations.md](integrations.md) | WPM-R149, WPM-R150, WPM-R151 |
| [job-levels.md](job-levels.md) | WPM-R52, WPM-R53 |
| [joiners-and-leavers.md](joiners-and-leavers.md) | WPM-R45, WPM-R46 |
| [leadership-continuity-and-reorganization.md](leadership-continuity-and-reorganization.md) | WPM-R288, WPM-R289, WPM-R290, WPM-R291, WPM-R292, WPM-R293, WPM-R294, WPM-R295, WPM-R296, WPM-R297, WPM-R298 |
| [learning-economics.md](learning-economics.md) | WPM-R227, WPM-R228, WPM-R229, WPM-R230 |
| [lessons/integration-hub-rewrite-it-in-rust/index.md](lessons/integration-hub-rewrite-it-in-rust/index.md) | WPM-R248, WPM-R249, WPM-R250, WPM-R251, WPM-R252 |
| [lists-that-do-not-truncate.md](lists-that-do-not-truncate.md) | WPM-R306 |
| [locales-x-for-roles/index.md](locales-x-for-roles/index.md) | WPM-R131 |
| [mhra.md](mhra.md) | WPM-R212 |
| [mobile-apps.md](mobile-apps.md) | WPM-R280, WPM-R281, WPM-R282, WPM-R283, WPM-R284, WPM-R285, WPM-R286 |
| [operations-and-governance.md](operations-and-governance.md) | WPM-R89, WPM-R90, WPM-R91, WPM-R92, WPM-R93, WPM-R94, WPM-R133, WPM-R135 |
| [organization-scope-and-concurrent-writes.md](organization-scope-and-concurrent-writes.md) | WPM-R302, WPM-R303, WPM-R304, WPM-R305 |
| [pay-scales.md](pay-scales.md) | WPM-R51, WPM-R54 |
| [pay-transparency.md](pay-transparency.md) | WPM-R144, WPM-R145, WPM-R146 |
| [payroll-compensation.md](payroll-compensation.md) | WPM-R320, WPM-R321, WPM-R322, WPM-R329 |
| [people-directory-and-cover.md](people-directory-and-cover.md) | WPM-R39, WPM-R40, WPM-R41, WPM-R42 |
| [plan.md](plan.md) | WPM-R56, WPM-R57, WPM-R58, WPM-R59, WPM-R60, WPM-R61, WPM-R62, WPM-R63, WPM-R64, WPM-R65, WPM-R66, WPM-R67, WPM-R68, WPM-R69, WPM-R70, WPM-R75, WPM-R76, WPM-R79, WPM-R80, WPM-R81, WPM-R82, WPM-R83, WPM-R84, WPM-R85, WPM-R86, WPM-R98, WPM-R99, WPM-R100, WPM-R101, WPM-R114, WPM-R115, WPM-R117, WPM-R118, WPM-R119, WPM-R120, WPM-R121, WPM-R123, WPM-R142, WPM-R143, WPM-R148, WPM-R154, WPM-R155, WPM-R156, WPM-R159, WPM-R160 |
| [positions.md](positions.md) | WPM-R152, WPM-R153 |
| [post-quantum-cryptography-in-wpm.md](post-quantum-cryptography-in-wpm.md) | WPM-R312, WPM-R313, WPM-R314 |
| [ppm-issues-and-changes.md](ppm-issues-and-changes.md) | WPM-R95, WPM-R96, WPM-R97 |
| [production-readiness.md](production-readiness.md) | WPM-R72, WPM-R73, WPM-R74, WPM-R77, WPM-R78, WPM-R87, WPM-R88, WPM-R116, WPM-R122, WPM-R132, WPM-R137, WPM-R237, WPM-R238, WPM-R239, WPM-R240, WPM-R241, WPM-R242, WPM-R278, WPM-R328 |
| [self-service-and-worker-requests.md](self-service-and-worker-requests.md) | WPM-R124, WPM-R125, WPM-R126, WPM-R127, WPM-R128, WPM-R129, WPM-R130, WPM-R318, WPM-R326 |
| [sfia.md](sfia.md) | WPM-R109, WPM-R110, WPM-R111, WPM-R112, WPM-R113 |
| [skills-and-training.md](skills-and-training.md) | WPM-R43, WPM-R44, WPM-R138, WPM-R139, WPM-R157, WPM-R158, WPM-R317 |
| [staff-records-and-pay.md](staff-records-and-pay.md) | WPM-R161, WPM-R162, WPM-R163, WPM-R164, WPM-R165, WPM-R166, WPM-R167, WPM-R168, WPM-R169, WPM-R170, WPM-R171, WPM-R172, WPM-R173, WPM-R174, WPM-R175, WPM-R176, WPM-R177, WPM-R178 |
| [statutory-pay-protections.md](statutory-pay-protections.md) | WPM-R218, WPM-R219, WPM-R220, WPM-R221, WPM-R222, WPM-R223 |
| [strategic-workforce-planning.md](strategic-workforce-planning.md) | WPM-R34, WPM-R35, WPM-R36, WPM-R37, WPM-R38 |
| [succession-deputies-and-acting-up.md](succession-deputies-and-acting-up.md) | WPM-R197, WPM-R198, WPM-R199, WPM-R200, WPM-R201, WPM-R202, WPM-R203, WPM-R204, WPM-R205 |
| [supplier-assurance.md](supplier-assurance.md) | WPM-R267, WPM-R268, WPM-R269, WPM-R270, WPM-R271, WPM-R272, WPM-R273, WPM-R274, WPM-R277 |
| [talent-acquisition.md](talent-acquisition.md) | WPM-R324 |
| [testing.md](testing.md) | WPM-R327 |
| [themes-and-contrast.md](themes-and-contrast.md) | WPM-R247 |
| [tolerances.md](tolerances.md) | WPM-R140, WPM-R141 |
| [worker-matching.md](worker-matching.md) | WPM-R134, WPM-R136 |
| [worker-unions.md](worker-unions.md) | WPM-R102, WPM-R103, WPM-R104, WPM-R105, WPM-R106, WPM-R107, WPM-R108 |
| [workforce-management.md](workforce-management.md) | WPM-R325 |
| [workforce-planning-and-scenarios.md](workforce-planning-and-scenarios.md) | WPM-R254, WPM-R255, WPM-R256, WPM-R257, WPM-R258, WPM-R259, WPM-R260, WPM-R261, WPM-R262, WPM-R263, WPM-R264, WPM-R265, WPM-R266, WPM-R275, WPM-R276, WPM-R337 |
| [worldwide.md](worldwide.md) | WPM-R214, WPM-R315 |

<!-- end topic index -->
