# Tasks — delivery checklist

Status legend: `[x]` done · `[~]` in progress · `[ ]` not started.
Every task traces to design (WPM-D*) and requirement (WPM-R*) ids.
Three-part rule applies: a behavioural change lands as spec edit +
code + tests in one PR.

**Status (2026-10-07):** WPM-T0–T97 are done, with **no open deferral** (the one
deliberate deferral, employee expense claims, was delivered as WPM-T97). Verification
now: 317 service unit tests, 62 database-backed request tests (all passing against
PostgreSQL 18), the auth enforcement matrix, the expense-claim enforcement test and the
Keycloak suite (passing, the latter against a real Keycloak 26), 74 front-end unit tests
and 37 Playwright specs; svelte-check 0 errors; `cargo fmt`, `cargo clippy -D warnings`
and `prettier` clean across the repo. Older entries' remarks such as "Rust unbuilt" or
"DB-gated … not run" **predate** the verification runs recorded in the Phase 10 note and
WPM-T73 and no longer apply. Requirements WPM-R39–R55 and design decisions WPM-D29–D42
live in the topic files listed in [index.md](index.md).

**Since then (2026-10-09):** WPM-T102 (generic pay scale), WPM-T119 (durations say
calendar days), WPM-T123, T125–T128 and T145 (production readiness) are done;
WPM-T124 (CI) and WPM-T144 (release) are written but have **never run on GitHub**
(see [production-readiness.md](production-readiness.md)). Counts are generated in
[implementation-status.md](implementation-status.md).

**Proposed (2026-10-09), not started:** Phase 12, delivery capacity and oversight
readiness (WPM-T103–T118); the backup plan, restore drill, data protection impact
assessment and gates in Phase 13 (WPM-T129–T132); and Phase 14, programme-linked
planning and contingent workforce (WPM-T133–T143). See [plan.md](plan.md).
Scheduling (critical chain, critical path and similar) lives in
project-portfolio-management (WPM-D55).

**Proposed (2026-10-21), not started:** Phase 22, code quality (WPM-T246–T267, four defects
first), and Phase 23, regulatory reporting, integration and planning depth (WPM-T268–T285,
WPM-R144–R158, WPM-D99–D106). See [plan.md](plan.md) sections N and O.

**In progress (2026-11-29):** WPM-T673–T680 (T673–T676 and T678 partly built; T677 open; T679–T680 proposed), from [the lessons of DHCW's roadmaps repository](lessons/20261129/index.md): a same-origin proof for the
interface's proxy, a bounded key refetch, the threat model's session rows, no fixed pauses in tests, Entra guidance, and ids a script counts. See
[browser-session-and-key-hardening.md](browser-session-and-key-hardening.md) and [plan.md](plan.md) section AA.

## Phase 0 — specification

- [x] WPM-T0 Cross-cutting spec round: topic files + SDD trio, both
      edition doc scaffolds, root AGENTS.md wiring. (all WPM-D*, WPM-R*)
      — landed 2026-07-18. No code.

## Phase 1 — service skeleton & employee core (WPM-R7, WPM-R17)

- [x] WPM-T1 Scaffold `workforce-planning-management-service-with-rust`:
      loco app, config, migration crate, family fixtures (forbid-unsafe,
      tracing/OTLP, `/metrics.prom`, OpenAPI + Swagger, `Accepts-version`
      middleware, health routes). (WPM-D12)
- [x] WPM-T2 Employee migrations + models + CRUD: URN validation,
      unique employee number per organization, status state machine in
      the pure core, org-chart derivation + cycle refusal, salary in
      minor units, audit + event seam (`WORKFORCE_PLANNING_MANAGEMENT_EVENT_TRANSPORT=memory`).
      (WPM-D1–D4, WPM-D9; WPM-R7, WPM-R16)
- [x] WPM-T3 Upstream client seam: one generic `EntityRef`-keyed
      resolver over person / worker / organization / course, `http` +
      `stub` via a single `Mode` enum, config-selected; display-name
      + birth-date caches; stub-mode boot test. (WPM-D11)
- [x] WPM-T4 Seed task: synthetic org (~40 employees across
      departments, managers, salaries) — synthetic data only. (WPM-R17)

## Phase 2 — talent acquisition & onboarding (WPM-R1–R3)

- [x] WPM-T5 Requisition + Candidate + Application + Interview
      migrations/models/controllers; pipeline state machines in the pure
      core; consent-expiry exclusion + purge list; hire-creates-employee
      in one transaction. (WPM-D3, WPM-D8, WPM-D9; WPM-R1, WPM-R2)
- [x] WPM-T6 Onboarding checklists: templates → OnboardingItem
      instantiation, mandatory-complete-or-waived activation gate with
      recorded reasons. (WPM-D3; WPM-R3)

## Phase 3 — workforce management (WPM-R4–R6)

- [x] WPM-T7 TimeEntry + approval flow; >24h refusal; FTE-scaled
      overtime derivation in the pure core. (WPM-D3; WPM-R4)
- [x] WPM-T8 LeaveEntitlement + LeaveRequest: balance arithmetic
      (annual refusal, sick negative-flag), approval decrements balance
      in-tx, `FOR UPDATE` race serialization. (WPM-D3, WPM-D9; WPM-R5)
- [x] WPM-T9 Shift + ShiftAssignment: double-booking + leave-conflict
      refusal in the pure core; department day-rota view. (WPM-D3;
      WPM-R6)

## Phase 4 — HR service delivery (WPM-R8, WPM-R9)

- [x] WPM-T10 BenefitPlan + BenefitEnrollment: minor-unit costs,
      eligibility window, double-enrolment refusal. (WPM-D4; WPM-R9)
- [x] WPM-T11 Self-service surface: ownership (`$sub`) policy pins —
      own record/payslips/balances/shared reviews readable, own
      leave/time writable, others' refused. (WPM-D6; WPM-R8, WPM-R15)

## Phase 5 — talent development (WPM-R10–R12)

- [x] WPM-T12 ReviewCycle / Review / Goal / FeedbackEntry: review
      state machine (draft → submitted → calibrated → shared),
      author/subject/HR visibility, content-read audit. (WPM-D3, WPM-D7;
      WPM-R10)
- [x] WPM-T13 TrainingEnrollment over course URNs + the
      expiring-certificates report. (WPM-D10; WPM-R11)
- [x] WPM-T14 SuccessionPlan + SuccessionCandidate + the gap report
      (criticality ≥ 4 without `ready_now`); read audit. (WPM-D7;
      WPM-R12)

## Phase 6 — payroll & compensation (WPM-R13, WPM-R14)

- [x] WPM-T15 PayrollRun + Payslip: run state machine, pure-core
      payslip derivation (salary × FTE pro-rating + approved overtime −
      benefit deductions, stub tax tables), `net = gross − Σ deductions`
      invariant, overflow refusal, approved-run immutability. (WPM-D3,
      WPM-D4, WPM-D5, WPM-D9; WPM-R13)
- [x] WPM-T16 Benchmark rows + comparison view with `below_min` /
      `above_max` flags, payroll/HR-persona gated. (WPM-D4, WPM-D6;
      WPM-R14)

## Phase 7 — auth activation surface (WPM-R15, WPM-R16)

- [x] WPM-T17 `auth.rs`: offline PASETO verify + blanket
      `WORKFORCE_PLANNING_MANAGEMENT_REQUIRE_AUTH` guard (guard-all / deny-unless-public) + ABAC +
      record-level `resource.person`/`department`/`status` attrs + `mask`
      obligation on salary/payslips/reviews; sensitive-read audit wiring;
      persona test matrix in its own enforcement binary. (WPM-D6, WPM-D7,
      WPM-D12)

> Phases 1–7 landed 2026-07-18 in one implementation round
> (`workforce-planning-management-service-with-rust`, copy-adapted from
> patient-flow): 7 migrations (23 domain tables + audit + outbox),
> pure `rules/` core (lifecycle tables, leave/time arithmetic,
> org-cycle, payslip arithmetic incl. the net invariant + overflow
> refusal, benchmark flags), 5 pillar controllers + audits/docs/
> metrics, `auth.rs` with `resource.person` `$sub` ownership +
> salary/payslip masking. 71 DB-free unit tests, 7 request tests
> (hire journey, 404/cycle/uniqueness pins, time caps + overtime,
> leave balance journey incl. decided-race pin + cancel-restores,
> shift conflicts, payroll derivation incl. approved-run
> immutability, benchmark flags), 1 enforcement persona-matrix
> binary — all green against Postgres 18; clippy-pedantic clean;
> live smoke verified (migrate → seed 40 employees → org chart →
> version negotiation → 406 → OpenAPI 57 paths → Prometheus).
> Notes: the seed grants entitlements for reports only; `/api/shifts`
> rota attaches assignments per shift; CI workflows deferred
> (nested workflows don't run in the monorepo).

## Phase 8 — front-end (all WPM-R*)

- [x] WPM-T18 Scaffold `workforce-planning-management-ui-with-svelte`:
      SvelteKit 2 + Svelte 5 runes SPA, BFF proxy + session flow,
      13-locale i18n from the start, typed API client + `money()`.
      (WPM-D12)
- [x] WPM-T19 Views: requisition/application boards, onboarding
      tracker, team calendar + rota, employee profile + org chart,
      review + enrollment panels, payroll run screen, benchmarking
      table, HR dashboard; vitest + `page.route`-stubbed Playwright.
      (WPM-D6, WPM-D12)

> WPM-T18/T19 landed 2026-07-18: SvelteKit 2 + Svelte 5 runes SPA
> (copy-adapted from the patient-flow front-end: BFF proxy + session
> flow + `Accepts-version` stamping) with a dependency-free 48-key ×
> 13-locale i18n module (parity-tested, RTL for ar/ur), typed WPM
> client + `money()` (masked/absent renders an em dash, never 0),
> and views: HR dashboard tiles, employee list (masked salary as
> first-class state) + profile (onboarding/balances/leave/payslips/
> reviews/training), recursive org chart, requisition status board +
> application pipeline with in-row hire, workforce (pending-leave
> approvals + rota), development (gaps/succession/expiring), payroll
> runs + run detail with lifecycle actions, benchmarks + comparison
> flags. svelte-check 0 errors; 5 vitest (money honesty, i18n
> parity, API path map) + 4 Playwright (page.route-stubbed,
> unstubbed = 404-loud) green.

## Production gates (before any non-demo exposure)

- [~] WPM-G1 Activate `WORKFORCE_PLANNING_MANAGEMENT_REQUIRE_AUTH` + mount a real ABAC policy;
      verify the persona matrix against the deployment's attributes.
      **Code side landed as WPM-T31 (2026-07-25)** — the shipped
      reference policy, the activation runbook (spec `auth.md`), and
      the enforcement matrix verifying the reference file itself.
      The remaining act — setting the flag and attributes on a real
      deployment — is operational by design.
- [~] WPM-G2 Retention schedules + subject-access/erasure flows;
      jurisdiction-correct payroll tables; equality-law review of any
      scoring ([regulatory.md](regulatory.md)). **Code side landed as
      WPM-T30 (2026-07-25)**; the remaining items — lawful-basis
      mapping, jurisdiction payroll tables, equality-law review, and
      coordination of subject rights with the upstream identity
      services — are operational/legal work, not code.

- [x] WPM-T20 (2026-07-20) **Learning & development.** Migration
      `m20260720_000008_learning` (skills catalog + declared
      `worker_skills`, `learning_paths` + steps + `path_enrollments`,
      `mentorships` + `mentorship_sessions`). `controllers/learning.rs`:
      the skills framework (catalog; declared proficiency 1–5 + optional
      target, upsert), learning paths (ordered course steps; idempotent
      enrolment; honest per-member **progress** — a step counts only
      against a *completed* `training_enrollments` row for its
      `course_ref`), and mentorships (proposed→active→completed lifecycle
      in `rules::learning`; sessions only on an active pairing).
      Derived views: skills matrix + gaps by department,
      training-analytics (completion ratio = completed / non-failed +
      cert-expiry by department), mentorship overview (active pairs,
      mentor load, unmatched active employees, stale actives). Front-end:
      `/learning` (matrix + gaps + analytics + path progress) and
      `/mentorship`. **Acceptance:** proficiency / lifecycle / progress
      pure pins; the seeded L&D round-trip green first run — full
      `--ignored` suite 8/8 vs Postgres 18; clippy pedantic clean;
      svelte-check 0; vitest 5; Playwright 7.

- [x] WPM-T21 (2026-07-23) **Assessments — aptitude / personality /
      psychometric / selection.** Migration `m20260723_000009_assessments`
      (`assessment_instruments` + `assessments` + `assessment_results`).
      `rules/assessment.rs` (pure): the category↔scale map with the
      psychometric overlap (`category_permits`), the lifecycle machine,
      integer score bounds, the band split, currency
      (completed + unexpired), the mean-with-its-terms, and the
      not-assessed gap list. `controllers/assessments.rs`: the instrument
      catalog, sittings against a candidate or employee (application-linked
      sittings must match the candidate), per-scale result upsert with the
      band derived, the lifecycle move (completion requires ≥ 1 result and
      derives `expires_on` from the instrument validity), the derived
      per-subject profile, the hiring view
      (`/api/applications/{pid}/assessments`), and aggregate analytics.
      Sensitivity: `mask` obligation on every read path, unmasked scored
      reads audited, no individual score in the analytics.
      **Acceptance:** 12 DB-free pure/controller pins (mapping,
      psychometric overlap, lifecycle, bands, bounds, currency, masking,
      declared-scale gating, expiry arithmetic that cannot panic) +
      the DB-gated `assessment_round_trip` request suite; `cargo test`
      green (104 unit); clippy pedantic clean.

- [x] WPM-T22 (2026-07-23) **Talent strategy — succession, upskilling,
      reskilling, pipelines, apprenticeships, internships, workforce
      intelligence.** Migration `m20260723_000010_talent`
      (`development_plans` + items, `talent_pipelines` + `pipeline_members`,
      `early_career_programs` + `program_placements`, and
      `succession_plans.risk_of_loss` / `.vacancy_expected_on`).
      `rules/talent.rs` (pure): upskill/reskill target coherence, the plan
      and placement and pipeline machines (including the deliberate
      `ready → developing` regression), the 1–5 step rule, declared vs
      **verified** progress, off-the-job-hours completion gate,
      conversion rate over completed placements only, bench coverage,
      single-point-of-failure (criticality × risk of loss), terms-carrying
      ratios, and tenure buckets. `controllers/talent.rs` (plans,
      pipelines, early careers) + `controllers/intelligence.rs` (the four
      read-only `/api/workforce-intelligence/*` views) + succession
      updates in `controllers/development.rs`
      (`PUT /api/succession-plans/{pid}`,
      `PUT /api/succession-candidates/{pid}` — readiness may go down).
      **Acceptance:** 14 pure rules pins + 3 controller projection pins +
      the DB-gated `development_plans_track_claimed_and_verified_progress`
      and `pipelines_apprenticeships_and_intelligence` request suites;
      `cargo test` green (104 unit, 11 DB-gated); clippy pedantic clean;
      OpenAPI covers every new path (`spec_shape` extended).

- [x] WPM-T23 (2026-07-24) **Wellbeing — health entitlement prompts.**
      Migration `m20260724_000011_wellbeing` (`wellbeing_entitlements`
      rule rows — no column can express a health-status cohort, per
      WPM-D17 — + `entitlement_acknowledgements`, unique per
      employee + entitlement). `rules/wellbeing.rs` (pure): panic-free
      age arithmetic (leap-day pins), eligibility over age band /
      department / job title / active window with **unknown age failing
      a banded rule**, and the prompt machine (one reminder max for
      multi-dose `booked`/`done`; declining is final).
      `controllers/wellbeing.rs`: rule CRUD, the `$sub`-owned
      self-service prompt view (serving the reminder stamps it), the
      audited acknowledgement upsert
      (`booked | done | declined | dismissed`), and the HR
      `/api/wellbeing/uptake` view — aggregate counts only with WPM-D16
      terms; no manager surface. `clients.rs` gains a best-effort
      cached `birth_date` person lookup (never stored). Front-end:
      profile **Health entitlements** card + `/wellbeing` HR admin
      (rules + create + soft-close + uptake), 11 i18n keys × 13
      locales. **Acceptance:** 12 pure pins; DB-gated
      `wellbeing_round_trip` green first run — full `--ignored` suite
      12/12 + enforcement vs Postgres 18 (116 unit); clippy pedantic
      clean; svelte-check 0; vitest 10; Playwright 8; OpenAPI covers
      the five new paths. (WPM-D6, WPM-D7, WPM-D11, WPM-D16, WPM-D17;
      WPM-R25)

- [x] WPM-T24 (2026-07-25) **Benefits-awareness engine.** Migration
      `m20260725_000012_benefits_awareness` generalises
      `wellbeing_entitlements` with a closed `kind`
      (`health | benefit`, defaulted `health` so WPM-T23 rows are
      untouched) and an optional `benefit_plan_pid` (validated live;
      refused on a `health` rule). The predicate and acknowledgement
      vocabularies are unchanged (WPM-D17). A plan-linked prompt
      carries the plan reference, and goes **quiet automatically** for
      an employee with a live enrolment in that plan — derived per
      request from `benefit_enrollments`, never stored (WPM-D18);
      enrolment stays the WPM-R9 endpoint. Rule list gains `?kind=`
      (validated); the uptake rows carry the kind. Front-end: kind
      select + chip on `/wellbeing`, kind chip on the profile card,
      2 i18n keys × 13 locales. **Acceptance:** kind-vocabulary pin;
      DB-gated `benefits_awareness_round_trip` (kind gate, dead-plan
      404, plan-carrying prompt, enrolment-quietens pin, `?kind=`
      filter + 422, kind in uptake with null-not-zero rate) — full
      `--ignored` suite 13/13 vs Postgres 18 (117 unit); clippy
      pedantic clean; svelte-check 0; vitest 10; Playwright 8.
      (WPM-D16, WPM-D17, WPM-D18; WPM-R26)

- [x] WPM-T25 (2026-07-25) **Enrolment conversion in the uptake view.**
      For a plan-linked rule, `GET /api/wellbeing/uptake` also reports
      `enrolment_conversion` — of the **distinct** employees who
      acknowledged the prompt, how many now hold a live enrolment in
      the linked plan — WPM-D16 terms (`null`, never `0`, with nobody
      acknowledged), derived per request from `benefit_enrollments`
      and never stored (WPM-D18); `null` for a rule with no linked
      plan; the derivation string names both formulas. Front-end: a
      conversion cell on the `/wellbeing` uptake table, 1 i18n key ×
      13 locales. **Acceptance:** DB-gated pins (1/2 conversion after
      one acknowledger enrols, health-rule `null`, empty-denominator
      `null`, still no employee pid in the payload) — full suite
      13/13 vs Postgres 18; clippy pedantic clean; svelte-check 0;
      vitest 10; Playwright 8. (WPM-D16, WPM-D18; WPM-R26)

- [x] WPM-T26 (2026-07-25) **Working-time guardrails.** No new stored
      state: `rules/working_time.rs` (pure — 17-week/48-hour average
      as an integer boundary comparison with WPM-D16 terms, 11-hour
      rest-gap detection over sorted shift intervals with overlap
      clamping and malformed-interval skipping; leap-safe, panic-free)
      + `GET /api/workforce/working-time?department=&as_of=` in the
      workforce controller: per-employee flags over **recorded** (not
      merely approved) minutes in the trailing 17 weeks and rest-gap
      breaches across recent **and planned** assignments (±28 calendar days).
      Advisory only — nothing is refused (new WPM-D19); visibility
      equals the rota's. Front-end: a Working-time panel on
      `/workforce` (flags + all-clear state), 4 i18n keys × 13
      locales. **Acceptance:** 3 pure pins (terms incl. null-not-zero,
      exact 48 h boundary, rest-gap matrix) + the DB-gated
      `working_time_guardrails` request test (over-average flag with
      its terms, 10 h turnaround = one 600-min breach, modest week
      unflagged, department scoping) — full `--ignored` suite 14/14
      vs Postgres 18 (120 unit); clippy pedantic clean; svelte-check
      0; vitest 10; Playwright 8. (WPM-D16, WPM-D19; WPM-R27)

- [x] WPM-T27 (2026-07-25) **Anonymous wellbeing pulse.** Migration
      `m20260725_000013_pulse` (`pulse_surveys` + `pulse_responses` —
      the response row has **no author column**, by design).
      `rules/pulse.rs` (pure): the 1–5 scale, the inclusive survey
      window, and the k-floored aggregation (`K_ANONYMITY = 5`, a
      constant not configuration; a suppressed cell withholds its
      count; clamped, panic-free). Endpoints: survey create/list,
      `POST /api/pulse-surveys/{pid}/responses` ($sub-owned submit;
      identity used to derive the department and enforce ownership,
      then dropped; **actor-less** audit row; no handle returned;
      window-gated `422`), and `GET …/results` (per-department +
      overall cells, suppressed or disclosed with count/distribution/
      mean; derivation states counts are responses, not respondents —
      new WPM-D20). Front-end: pulse submit card (1–5 + thanks state)
      on the profile, k-floored results blocks on `/wellbeing`;
      5 i18n keys × 13 locales. **Acceptance:** 4 pure pins (scale,
      window, k-floor incl. count-withholding, bad-row clamping) +
      the DB-gated `pulse_round_trip` (closed-survey 422, bad-score
      422, 4-response suppression, 5th response discloses, small
      finance cell stays suppressed with count withheld, no employee
      pid anywhere in results, actor-less audit rows) — full
      `--ignored` suite 15/15 vs Postgres 18 (124 unit); clippy
      pedantic clean; svelte-check 0; vitest 10; Playwright 8.
      (WPM-D16, WPM-D20; WPM-R28)

- [x] WPM-T28 (2026-07-25) **360° appraisals.** Migration
      `m20260725_000014_appraisals` (`appraisals` + nominations +
      responses; the response row links to its nomination **by
      design** — procedural anonymity, new WPM-D21). `rules/
      appraisal.rs` (pure): the one-way lifecycle
      (draft → collecting → shared), the group vocabulary
      (`self | manager | peer | report`; external deferred), rater
      bounds (≤ 12; ≥ 3 non-self to collect), score-completeness
      (every declared competency, 1–5, nothing undeclared), the
      WPM-D21 group floor (`peer`/`report` disclose at 3;
      `manager`/`self` at 1 by convention), and the count-carrying
      mean (empty ⇒ `None`, never 0).
      `controllers/appraisals.rs`: create (auto self nomination, in
      one tx), nominate (draft-only, frozen at collecting), status
      gates, `$sub`-owned once-per-rater responses (collecting only),
      the detail view (who responded, never what), and the shared-only
      **report** (group × competency count + mean, group-pooled
      comments sorted alphabetically so ordering reveals no
      submission sequence, withheld cells hide their count; reads
      audited per the WPM-R10 posture; development-facing, not a
      payroll input). Front-end: a 360° panel on the employee profile
      (create / nominate / lifecycle / respond / report), 8 i18n keys
      × 13 locales. **Acceptance:** 4 pure pins (lifecycle, floor
      matrix, score matrix, count-carrying mean) + the DB-gated
      `appraisal_round_trip` (auto-self, closed groups, subject-only-
      self, min-rater gate, frozen nominations, completeness 422s,
      once-per-rater, no rater content on the detail view,
      shared-only report, manager-discloses-at-1, peer-withheld-at-2
      with count hidden, responses closed once shared, audited report
      read) — full `--ignored` suite 16/16 vs Postgres 18 (128 unit);
      clippy pedantic clean; svelte-check 0; vitest 10; Playwright 8.
      (WPM-D3, WPM-D7, WPM-D21; WPM-R29)

- [x] WPM-T29 (2026-07-25) **Rater self-service for 360s.**
      `GET /api/employees/{pid}/appraisal-requests` — the rater's own
      pending requests: `collecting` appraisals where they are
      nominated and unanswered, with subject / group / competencies
      (`$sub`-owned; discloses only that they were invited). Front-end:
      a "My 360 requests" panel on the profile with inline scoring +
      comment (responding clears the request). **Acceptance:** the
      round-trip pins one pending request naming subject/group/
      competencies, an empty list for the non-nominated, and
      responded ⇒ no longer pending — suite 16/16 vs Postgres 18
      (128 unit); clippy pedantic clean; svelte-check 0; vitest 10;
      Playwright 8. (WPM-D21; WPM-R29)

- [x] WPM-T30 (2026-07-25) **Subject rights & retention (the code
      side of WPM-G2).** `rules/privacy.rs` (pure): `erasable`
      (terminated/retired only — the open relationship is the lawful
      basis), the floored retention horizon (`WORKFORCE_PLANNING_MANAGEMENT_RETENTION_DAYS`,
      default 365, **floor 30** — a zero horizon would turn soft-
      delete into hard-delete), and the 38-table sweep list (sorted,
      deduped, pinned). `controllers/privacy.rs`:
      `GET /api/employees/{pid}/subject-access` (one audited JSON
      document across every table keyed to the employee, including
      their authored 360 responses; **exclusions named in the
      payload** — pulse responses are structurally impossible, other
      raters' 360 content is third-party, upstream identity records
      are the deployment's coordination duty);
      `POST …/erase` (anonymise per WPM-D22: identity fields scrubbed
      + tombstone `person:` URN, salary nulled, row soft-deleted,
      authored notes/comments/session-notes scrubbed, appraisals-as-
      subject closed, acknowledgements deleted — payroll rows remain;
      refused `422` on an open employment; audited with counts);
      `GET /api/retention` + `POST /api/retention/sweep` (hard-delete
      past-horizon soft-deletes, scrub expired-consent candidates;
      audited with counts). `/erase` and `/sweep` join
      `DESTRUCTIVE_POST_SUFFIXES` (⇒ `access=admin` under
      enforcement). Front-end: a "Download my data" link on the
      profile (1 i18n key × 13 locales). **Acceptance:** 3 pure pins
      (erasable matrix, horizon default/floor, sweep-list soundness) +
      the DB-gated `subject_rights_round_trip` (export gathers the
      footprint + names exclusions + audited; erase refused while
      active, then anonymises via offboarding→terminated with counts
      in the audit snapshot; report floored; empty sweep audited) —
      full `--ignored` suite 17/17 vs Postgres 18 (131 unit); clippy
      pedantic clean; svelte-check 0; vitest 10; Playwright 8.
      (WPM-D7, WPM-D22; WPM-R30, WPM-G2)

- [x] WPM-T31 (2026-07-25) **Auth activation surface (the code side
      of WPM-G1).** Ships
      `config/abac-policy.reference.json` — the spec `auth.md`
      personas as policy: svc/admin everything; `payroll=true`
      unmasked read; `hr=true` write + **masked** read (salary stays
      payroll + self); `resource.person = $sub` self-read unmasked;
      masked-read fallback — plus the **activation runbook** in
      `auth.md` (mount → keys → flag → verify; known engine limits
      stated: self-service writes need a coarse write allow;
      manager scoping is per-department). Two masking gaps found and
      fixed during verification: `subject-access` now **refuses** a
      masked caller (`403` — a full export cannot be "masked"), and
      the 360 report withholds comments (review-content tier) from
      masked callers while keeping the numeric aggregates. The
      enforcement binary now mounts **the shipped reference file
      itself** (`WORKFORCE_PLANNING_MANAGEMENT_ABAC_POLICY_FILE`) and extends the matrix:
      payroll-unmasked vs hr-masked reads, subject-access self-200 /
      masked-403, `/erase`+`/sweep` destructive (hr 403; svc sweep
      200; svc erase of an **active** employment still 422 — the
      lawful basis holds regardless of privilege), and the
      masked-report comment withholding. **Acceptance:** enforcement
      matrix green first run; full `--ignored` suite 17/17 + 131 unit
      vs Postgres 18; clippy pedantic clean. (WPM-D6, WPM-D7,
      WPM-D21, WPM-D22; WPM-R15, WPM-G1)

- [x] WPM-T32 (2026-07-25) **Privacy front-end.** The Svelte app
      gains the ops surface for WPM-R30: a `/privacy` page (retention
      report — horizon, per-table past-horizon counts, expired-consent
      candidates, derivation — with the sweep button and its result
      counts) and an **Erase (anonymise)** action on the employee
      profile, shown only for `terminated`/`retired` employees,
      confirm-gated, navigating away after the record 404s. Three
      client functions with a path pin; nav link; 8 i18n keys × 13
      locales. **Acceptance:** svelte-check 0; vitest 10 (path map
      extended); Playwright 9 (new stubbed `/privacy` spec: report
      renders, sweep posts and shows counts). (WPM-R30)

- [x] WPM-T33 (2026-07-25) **360° notifications.** Migration
      `m20260725_000015_notifications` (`notifications`: employee,
      kind, neutral body, reference data, `read_at`). `rules/notify.rs`
      (pure): the closed kinds and the fan-out — `collecting` ⇒ every
      rater (self included; the self-assessment is a task),
      `shared` ⇒ the subject. The appraisal status handler pushes the
      rows (reference-only bodies — never scores or comments; the
      WPM-D21 guarantee survives the bell, new WPM-D23);
      `GET /api/employees/{pid}/notifications` (unread first,
      `$sub`-owned) + `POST /api/notifications/{pid}/read`
      (owner-only). Erasure deletes the employee's notifications
      (`notifications_deleted` in the audit snapshot); the
      subject-access export includes them. Outbound channels are
      stated out of scope — WPM holds no contact details. Front-end:
      a Notifications panel on the profile with mark-read; 2 i18n
      keys × 13 locales. **Acceptance:** fan-out pure pins; the 360
      round-trip pins rater + self request bells, the subject's
      shared bell, no rater content in any bell, and mark-read —
      suite 17/17 vs Postgres 18 (133 unit); clippy pedantic clean;
      svelte-check 0; vitest 10; Playwright 9. (WPM-D21, WPM-D23;
      WPM-R31)

- [x] WPM-T34 (2026-07-25) **Ergonomic (DSE) workstation
      assessments.** Migration `m20260725_000016_ergonomics`
      (`ergonomic_assessments` + `ergonomic_items`).
      `rules/ergonomics.rs` (pure): the default 8-item DSE checklist
      (a test pins that **no item names a symptom** — WPM-D24: the
      workstation, never the body), the every-item-answered completion
      gate (WPM-D15 posture), and the open-issue count.
      `controllers/ergonomics.rs`: create (default or custom
      checklist), answer (`ok`/`issue` + equipment note; open
      assessments only — completed ones freeze), complete (stamps the
      date; audited with the issue count), and
      `GET /api/ergonomics/issues` (rota-tier department report).
      Erasure scrubs item notes + soft-deletes the employee's
      assessments; subject access includes them; both tables join the
      sweep list (now 40, pinned). Front-end: an Ergonomics panel on
      the profile (create / answer / complete) and an issues table on
      `/workforce`; 7 i18n keys × 13 locales. **Acceptance:** 3 pure
      pins + the DB-gated `ergonomics_round_trip` (default checklist,
      completion gate, freeze-after-complete, department issue report
      with note, custom checklist) — suite 18/18 vs Postgres 18
      (136 unit); clippy pedantic clean; svelte-check 0; vitest 10;
      Playwright 9. (WPM-D15, WPM-D24; WPM-R32)

- [x] WPM-T35 (2026-07-25) **Cognitive (IQ-style) testing.** The
      assessment vocabulary (WPM-R20) gains a fifth category,
      `cognitive`, with standard index scales (verbal comprehension,
      working memory, processing speed, spatial reasoning, fluid
      reasoning) — per-scale readings through the existing engine
      (masked reads, audited unmasked reads, distribution-only
      analytics all apply unchanged), **no composite score exists**,
      and `category_permits` refuses cognitive scales on `selection`
      instruments — an IQ scale cannot ride into hiring unreviewed;
      `psychometric` batteries span it. **Acceptance:** the
      `cognitive_category_scales_and_overlap` pin (own scales permit,
      psychometric spans, selection refuses, aptitude refuses) + the
      existing exhaustiveness pins re-derive over the widened
      vocabulary — 137 unit green; clippy pedantic clean. (WPM-D13;
      WPM-R20)

- [x] WPM-T36 (2026-07-25) **Reasonable adjustments
      (neurodiversity-inclusive).** Migration
      `m20260725_000017_adjustments` (`adjustment_requests`: category,
      barrier, impact, adjustment, decision note — **no diagnosis,
      condition, or medical-evidence column exists**, new WPM-D25).
      `rules/adjustments.rs` (pure): the practical suggestion
      categories (a test pins no entry names a condition) and the
      lifecycle (`requested → agreed|declined|withdrawn`;
      `agreed → in_place|withdrawn`; declined is terminal — ask anew,
      each ask stays on the record). `controllers/adjustments.rs`:
      create (`$sub`-owned; all three texts required; the audit row
      records the category, never the words), list (content-tier:
      masked reads keep category + status and withhold the words;
      unmasked reads audited), decide (practical note, audited,
      in-app `adjustment_update` notification carrying category +
      state only). Erasure scrubs the words + soft-deletes; subject
      access includes requests verbatim ("save a copy"); the table
      joins the sweep (41, pinned). **No aggregate reporting surface
      exists** — stated in WPM-R33. Front-end: a Reasonable-
      adjustments panel on the profile with the barrier/impact/change
      prompts and decision actions; 10 i18n keys × 13 locales.
      **Acceptance:** 2 pure pins + the DB-gated
      `adjustments_round_trip` (barrier required, closed practical
      categories, audited unmasked read, agree-with-note → in-place,
      declined-terminal via the machine pin, two notification bells
      with no words, export carries the words verbatim) — suite 19/19
      vs Postgres 18 (139 unit; the assessment category pin updated
      to 5); clippy pedantic clean; svelte-check 0; vitest 10;
      Playwright 9. (WPM-D23, WPM-D25; WPM-R33)

- [x] WPM-T37 **`require_ref` EntityType coverage.** *(resolved
      2026-09-05.)* `validation.rs`'s
      shared `require_ref`/`ref_opt` helper is exercised by
      `controllers/hr_core.rs`, `acquisition.rs`, `development.rs`,
      `payroll.rs`, and `talent.rs` against `EntityType::Worker`,
      `::Organization`, `::Course`, and `::CourseInstance`, but its
      own unit test (`ref_rules`) only ever passes `EntityType::Person`
      (verified: `grep -n "EntityType::" src/validation.rs` shows every
      call in the test using `Person`, while `grep -rn
      "entity_ref::EntityType::" src/controllers/*.rs` shows `Worker`/
      `Organization`/`Course`/`CourseInstance` all in live use). The
      wrong-type/malformed/bad-uuid branches are therefore proven for
      exactly one of the five accepted types. **Acceptance:**
      `ref_rules` (or a new parametrised test) exercises the
      wrong-type-detected branch for at least `Worker`, `Organization`,
      and `Course` in addition to `Person`; `cargo test` green; clippy
      pedantic clean. (WPM-D9)
      - **Resolved.** New
        `ref_rules_wrong_type_worker_organization_and_course` test in
        `src/validation.rs` exercises both the wrong-type rejection (a
        `person:` ref where `Worker`/`Organization`/`Course` is
        expected) and the matching-type acceptance for each, alongside
        the pre-existing `Person`-only `ref_rules` test.
        `CourseInstance` is not additionally covered — the acceptance
        criterion's "at least" three types is met, and the fourth
        would be a mechanical repeat of the same pattern.

- [x] WPM-T38 **Front-end sign-in gate.** No `+layout.server.ts`
      exists anywhere under `src/routes`, and `hooks.server.ts` only
      reads the session cookie into `locals.sessionId` without ever
      redirecting; `api/proxy/[...path]/+server.ts` forwards
      unauthenticated when `WORKFORCE_PLANNING_MANAGEMENT_REQUIRE_AUTH` is off and otherwise
      just relays whatever the upstream 401 is (verified: `find
      src/routes -iname "+layout.server.ts"` returns nothing; no
      `redirect(` call exists in any `.server.ts` under `src/routes`).
      A visitor with no session therefore reaches every profile/
      payroll/wellbeing page and only discovers they are signed out
      when an API call silently fails, rather than being redirected to
      sign-in — the page-visit auth guard the repo root `tasks.md`
      WEB-1 finding found on only 5 of 16 family front-ends.
      **Acceptance:** a root `+layout.server.ts` (or per-protected-
      route guard) redirects a visitor with no `locals.sessionId` to
      `/signin` (excluding the public sign-in/verify routes); a
      Playwright spec pins the redirect; svelte-check 0; existing
      vitest/Playwright suites stay green. (WPM-D12)
      **Resolution (2026-09-05):** chose the root `+layout.server.ts`
      path rather than person-front-end's narrower per-mutation-page
      `requireSignedIn` guard — WPM's pages mix read content with
      embedded actions (the retention sweep button on `/privacy`,
      payroll lifecycle actions on `/payroll/[id]`, …) rather than
      separating reads and writes onto dedicated routes, so there is
      no small "mutation-only" subset to gate instead; a root gate
      naturally covers WPM's actual page shape. New
      `src/routes/+layout.server.ts` redirects to `/signin` (303) for
      any path other than `/signin`/`/verify` when `locals.sessionId`
      is `null`. **A real technical wrinkle, found and resolved rather
      than assumed:** this app runs `ssr = false` (root `+layout.ts`,
      SPA mode), so the redirect is invisible in the raw HTTP response
      to the *document* request (confirmed via `curl` — the initial
      `GET /employees` still returns `200` with an empty shell) and
      only surfaces through SvelteKit's client-side data-fetch
      (confirmed via `curl http://…/employees/__data.json` returning
      `{"type":"redirect","location":"/signin"}`), which a real browser
      picks up during hydration and turns into a client-side
      navigation — a plain `curl` check on the page URL alone would
      have looked like the gate does nothing. `tests/e2e/smoke.spec.ts`
      gained a `signIn()` helper that injects a fake
      `__Host-mxi_session` cookie via Playwright's `context.addCookies`
      (the server only checks the cookie's *presence*, never its
      validity, so a fabricated value passes the gate without a real
      authentication-service round trip) and a `"sign-in gate
      (WPM-T38)"` describe block proving the redirect for a
      signed-out visitor on both a named route and the dashboard, plus
      that `/signin` itself stays reachable with no session. Every
      **pre-existing** smoke test — all of which assume a signed-in
      visitor implicitly — moved under a new `"signed-in smoke
      coverage"` describe whose `beforeEach` calls `signIn()` before
      the existing route stubs, so none of them silently redirect to
      `/signin` instead of rendering the page under test; this was
      verified empirically (all 12 Playwright tests green), not
      assumed from reading the diff. Verified: `npm run check`
      (svelte-check: 409 files, 0 errors, 0 warnings), `npx playwright
      test` (12 passed), `npx vitest run` (10 passed, unchanged).

- [x] WPM-T39 **Front-end honesty-format module.** The null-ratio /
      no-data rendering rules (training completion %, conversion
      rate, benchmark below/above-min flags, pulse means, appraisal
      count-carrying means) are inlined per-route rather than
      centralised: `src/lib/` has no `format.ts` counterpart to the
      CMS front-end's `$lib/format` (verified: `find src/lib -maxdepth
      2 -type f` lists only `api/`, `components/`, `config.ts`,
      `i18n.svelte.ts`, and `server/`; the em-dash/no-data pattern
      recurs inline in `routes/learning`, `routes/mentorship`, and
      `routes/employees/[pid]`), and `tests/unit/` carries only
      `wpm.test.ts` (money/i18n/paths) and `rename-migration.test.ts`
      — none of the ratio/no-data rendering paths are unit-tested.
      **Acceptance:** a `$lib/format.ts` (or equivalent) centralises
      the null-not-zero ratio/percentage rendering with its own vitest
      suite (zero-denominator, present-value, negative-flag cases);
      the routes that currently inline the logic call it instead;
      svelte-check 0; Playwright green. (WPM-D16)
  - **Resolved (2026-09-06).** New `src/lib/format.ts` (mirroring the
    CMS front-end's), with a new shared `Ratio` type
    (`src/lib/api/types.ts`, replacing three duplicated anonymous
    `{numerator, denominator, value}` inline type literals in
    `src/lib/api/wpm.ts`): `percent`/`workings`/`percentWithWorkings`
    for a service-supplied `Ratio`, `percentOf` for a raw `done`/`total`
    pair the service doesn't wrap in a `Ratio` (learning-path step
    progress), and `mean` for a one-decimal sample mean. Wired into
    `routes/learning` (training-completion rate + path-progress
    percentage, replacing a locally-scoped `pct()` helper),
    `routes/wellbeing` (uptake rate, enrolment conversion, and the
    pulse-cell mean), and `routes/employees/[pid]` (appraisal
    competency means). **`routes/mentorship` needed no change** — on
    inspection it has no ratio/mean rendering, only `??` presence
    fallbacks; the task's own verification note listing it was
    imprecise about which three routes actually carry the pattern.
    **Benchmark below/above-min flags** (`routes/benchmarks`) were
    deliberately **not** extracted: that's a single, non-duplicated
    presence check (`{#if row.flag}…{:else}—{/if}`) with no rounding
    or ratio math to centralise — nothing to unify. **One behaviour
    fix in passing, not just a refactor**: the three duplicated
    ratio-rendering call sites had drifted into two *inconsistent*
    null conventions — `routes/learning`'s `completion_rate` always
    showed the raw `(numerator/denominator)` working even when the
    percentage was dashed (e.g. `"— (0/5)"`), while
    `routes/wellbeing`'s `uptake_rate`/`enrolment_conversion` collapsed
    to a bare `"—"` with no working at all. `percentWithWorkings`
    picks the latter, more common convention as canonical (2 of 3
    sites already did it that way, and a working next to a dashed
    percentage was arguably confusing rather than informative);
    `routes/wellbeing`'s pulse-mean label also silently rendered the
    literal string `"undefined"` when a cell's `mean` was absent
    (`value.mean?.toFixed(1)` with no fallback) — `mean()` now returns
    `null` for that case and the caller falls back to `"—"`. New
    `tests/unit/format.test.ts` (17 cases: present/zero/null value for
    each of `percent`/`workings`/`percentWithWorkings`/`percentOf`, and
    present/zero/absent for `mean`, each pinning the null-not-zero
    direction both ways — a real `0` must render as `0%`/`0.0`, never
    collapse into "no data"). `npx vitest run` 30/30 (was 13);
    `svelte-check` 0 errors/warnings; `npx playwright test` 12/12
    unchanged (the existing fixtures exercise only non-null ratios, so
    the null-convention unification above doesn't touch any pinned
    text); `npm run build` clean.

- [x] WPM-T40 **List pagination headers.** No controller emits
      `X-Total-Count`/`X-Limit`/`X-Offset`, and list handlers cap with
      a hardcoded `.limit(...)` (e.g. `hr_core.rs`'s `.limit(500)` and
      `.limit(200)`) rather than accepting `?limit=&offset=` (verified:
      `grep -rln "X-Total-Count" src/` is empty; `grep -n "\.limit("
      src/controllers/hr_core.rs` shows the two hardcoded caps) — the
      family-wide contract in `agents/share/restful.md` (headers
      report the true total, `limit` clamps rather than rejects,
      `offset` is bounded per SEC-G7). **Acceptance:** at least the
      employee list and one other high-traffic list endpoint accept
      `?limit=&offset=`, clamp `limit` to a documented `MAX_LIMIT`,
      bound `offset` (400 past it), and set the three response
      headers; a request test pins clamping and the offset bound;
      clippy pedantic clean. (WPM-D9, WPM-R7)
      **Resolution (2026-09-05):** ported the family's `Page`/
      `with_page_headers` pattern (already used by care-pathway-service,
      case-service, organization-service, …) into
      `src/controllers/mod.rs` — `MAX_LIMIT` (500), `MAX_OFFSET`
      (10 000), `Page { limit, offset }` (`resolve`/`check_offset`), and
      `with_page_headers`. `limit`/`offset` are declared as plain fields
      on each query struct rather than `#[serde(flatten)]`-ed onto
      `Page` — a flattened struct deserializes `axum::extract::Query`
      values from a string-keyed map, so `limit=2` would arrive as the
      string `"2"` and fail to parse as a `u64`, a spurious `400` on a
      valid request; the `Page` value is constructed explicitly inside
      each handler instead. `GET /api/employees` (default limit 500,
      unchanged) and `GET /api/benefit-plans` (default limit 200,
      unchanged) both now accept `?limit=&offset=`, clamp `limit` to
      `MAX_LIMIT`, reject an out-of-bound `offset` with `400`, and stamp
      all three headers; the employee list's total reflects its
      `?department=`/`?status=` filters (counted before paging, via
      `Select::count`). New DB-gated tests
      (`tests/requests/pagination.rs`): `worker_list_paginates_and_clamps`
      (page size, true total, limit clamp, offset bound) and
      `benefit_plan_list_paginates` (page size + offset bound). Verified:
      `cargo build --lib`, `cargo clippy --all-targets -- -D warnings`,
      `cargo test --lib` (140 passed), `cargo test -- --ignored` against
      a real Postgres (21 passed, including both new tests), `cargo fmt
      --check`.

- [x] WPM-T41 (2026-10-02) **Workforce capability analysis.**
      `rules/capability.rs` (pure): `depth_status` grades each skill
      `undeclared` / `no_proficient` / `thin` / `adequate` from declared
      proficiency, and `validate_thresholds` bounds the caller's
      `min_proficiency` (1–5) and `min_depth` (≥ 1). New read-only
      `GET /api/workforce-intelligence/capability-analysis` in
      `controllers/intelligence.rs`: per-skill declared / proficient
      counts, proficient departments, proficient share (terms-carrying
      ratio), category rollup, and the thresholds echoed back; no new
      stored state. Pure rules pinned (4 tests, run standalone); DB-gated
      `capability_analysis_reports_skill_depth` added. **Not yet
      verified (API):** `cargo build`/`clippy`/`test` — the sibling
      `authentication-verifier` crate is absent on this machine.
      Front-end: `capabilityAnalysis()` client + a "Capability analysis"
      section on `/learning` (proficiency-bar and depth selectors,
      per-skill depth table); path-map unit test extended; svelte-check
      0, vitest 35/35, build green.

- [x] WPM-T42 (2026-10-02) **Org-chart view modes.** `/org-chart` gains
      a view switch — by manager (the existing tree), by department, by
      level — over the same service-derived manager forest; no API
      change, so every view lists exactly the same people. Regrouping
      lives in `src/lib/orgViews.ts` (pure, 6 unit tests); strings added
      to all 16 locales. A fourth **by tenure** view reads the new
      `tenure` band on each org-chart node (`controllers/hr_core.rs`,
      from `rules::talent::months_of_service` + `tenure_bucket`; Rust
      change unbuilt — see WPM-T41). **By location** view: migration
      `m20261002_000020_worker_location` adds nullable `workers.location`;
      `rules::org::normalize_location` (pure; trimmed, blank ⇒ unknown,
      ≤ 100 chars; 1 test, run standalone) backs `location` on
      `POST`/`PUT /api/workers`; the org-chart node carries it; the UI
      groups by place with "not recorded" last and shows it on the
      worker page. Rust/migration unbuilt and un-run (see WPM-T41). svelte-check 0, vitest
      41/41, build green.

- [~] WPM-T43 (2026-10-02) **Testcontainers Keycloak integration test.**
      `tests/keycloak.rs` (feature `keycloak`, `#[ignore]`) starts a real
      Keycloak via `testcontainers` on Podman, imports
      `tests/keycloak/realm-wpm.json`, mints tokens with the password
      grant, and checks 401 / 403 / policy-authorised writes against the
      booted app (see `spec/testcontainers-keycloak/index.md`).
      **Verified (2026-10-02):** the container start, realm import and
      password-grant token flow ran against a real Keycloak 26.0 on
      Podman via a standalone `testcontainers` 0.28 program — `hr-user`'s
      access token carries `aud=wpm-api`, `realm_access.roles`
      (`wpm-hr`, `wpm-payroll`), `groups=["/org/engineering"]` and
      `organization_ref`; `plain-user`'s carries none of the role / group
      / org claims; the JWKS endpoint serves RS256 keys. **Not yet run:**
      `tests/keycloak.rs` itself (the Rust crate cannot build here —
      missing sibling crates). Note: the Podman VM had no outbound
      network, so the image was fetched on the host from the registry API
      and `podman load`ed.

- [x] WPM-T44 (2026-10-02) **Workforce metrics layer.**
      `rules/metrics.rs` (pure; 5 tests run standalone): one `DEFINITIONS`
      vocabulary plus `headcount_on` (hire and termination dates both
      respected), `starters`, `leavers`, `turnover_rate` (leavers ÷ mean
      of opening and closing headcount; `None`, never 0, without a base)
      and `span_of_control`. New read-only
      `GET /api/workforce-intelligence/metrics?from=&to=` returns the
      numbers beside their definitions. **Time-to-fill** is `filled_on - opened_on` in
      calendar days over requisitions filled in the period (mean, median, count);
      migration `m20261002_000021_requisition_filled_on` adds nullable
      `requisitions.filled_on`, set when a requisition moves to `filled`;
      requisitions with a missing or out-of-order date are left out, not
      guessed (rules pinned: `time_to_fill_days`, `fill_time_summary`).
      Requisitions filled before the column existed have no fill date.
      **Headcount reconciled:** `rules::metrics::is_employed_on` is now
      the single definition of "employed"; `/overview`, `/capability`,
      `/capability-analysis` and `/metrics` all count workers employed
      on the date (previously `/overview` counted every live record,
      terminated included). DB-gated tests pin `/overview` ==
      `/metrics` closing headcount. Rust unbuilt (see WPM-T41). **Front-end:** `/metrics` route
      (period picker, each metric beside the service's definition,
      `format.rate` null-not-zero), nav link, `workforceMetrics()` client +
      path-map test, strings in all 16 locales; svelte-check 0, vitest
      43/43, build green.

## Phase 10 — strategic workforce planning (WPM-R34–R38, WPM-D26–D28)

> **Verification (2026-10-02, WPM-T41–T46, T51–T55):** the Rust compiles
> and the full database-backed request suite passes — **41 of 41** against a
> real PostgreSQL 18 (every migration applied) — using a scratch copy with
> signature-only stubs of the two sibling crates (`entity-ref`,
> `authentication-verifier`; `EntityRef` parsing stubbed faithfully, the
> ABAC policy / PASETO verifier **not**). So auth behaviour
> (`tests/enforcement.rs`) and the Keycloak test (`tests/keycloak.rs`) were
> still unrun *at that time* — **both have since been run and pass (WPM-T73,
> 2026-10-04, against the real sibling crates and a real Keycloak 26)**; the
> "DB-gated … not run" remarks in individual task entries above predate these
> runs. `cargo clippy` is clean on every new file.

Design: [strategic-workforce-planning.md](strategic-workforce-planning.md).
Order matters — each task's inputs come from the one before; pure core
first in each, per the three-part rule.

- [x] WPM-T45 (2026-10-02) **Headcount snapshot job.** Migration
      `m20261002_000022_headcount_snapshots` (append-only, aggregate
      only, unique per organization × department × date); pure
      `rules::metrics::snapshot_rows` (employed headcount, FTE in
      hundredths, starters/leavers over the window since the previous
      snapshot — `None`, not 0, for the first; 2 tests); loco task
      `snapshot_headcount [as_of:YYYY-MM-DD]` (`tasks/snapshot.rs`,
      idempotent: an existing row is skipped); read endpoint
      `GET /api/workforce-intelligence/headcount-history`, scoped to the
      caller's organizations. **Schedule it** (daily or weekly) in
      deployment — it records nothing by itself. **Verified:** the Rust
      type-checks (`cargo check --all-targets --workspace`) against
      signature-only stubs of the two missing sibling crates, my files are
      clippy-clean, and the lib tests pass; the DB-gated
      `headcount_snapshots_are_recorded_idempotently` has **not** been run.
      Also fixed: `rules::privacy::SOFT_DELETED_TABLES` was no longer
      sorted after the `employee_skills` → `worker_skills` rename
      (`sweep_table_list_is_sound` was failing).
- [x] WPM-T46 (2026-10-02) **Role profiles + required skills.**
      Migration `m20261002_000023_role_profiles` (`role_profiles`, one
      live per job title; `role_skill_requirements`, one per profile ×
      skill); pure `rules::roles` (`normalize_job_title`,
      `validate_requirement`: proficiency 1–5, importance
      `critical`/`important`/`useful`; 2 tests); `controllers/roles.rs`:
      `POST`/`GET /api/role-profiles`, `GET /api/role-profiles/{pid}`
      (requirements critical first), `PUT`/`DELETE
      …/requirements` (upsert / remove), all audited; `role_profiles` joins
      the retention sweep list (now 42). Front-end `/roles`: profile
      select + create, requirements table, add/remove, nav link
      (`nav.roles` in all 16 locales; page headings in English like
      `/learning`). Not yet done: importing from ESCO / UK GDAD PCF (see
      `spec/esco/`, `spec/uk-gdad-pcf/`). **Verified:** Rust
      type-checks and lib tests pass against stubbed sibling crates,
      clippy-clean on the new files; DB-gated
      `role_profiles_hold_required_skills` not run. svelte-check 0,
      vitest 43/43, build green.
- [x] WPM-T47 (2026-10-03) **Workforce plans + demand lines.** Migration
      `m20261002_000027_workforce_plans` (`workforce_plans`, at most one
      `active` per organization via a partial unique index;
      `plan_demand_lines`, one per plan × department × role × date). Pure
      `rules::planning`: `draft → active → archived` machine through the
      shared `lifecycle::check`, `validate_plan` (ordered horizon, attrition
      0–10000 bp), `validate_line` (date inside the horizon). Audited
      endpoints: `POST`/`GET /api/workforce-plans`, `GET …/{pid}`, `POST
      …/status`, `PUT`/`DELETE …/demand-lines`; an archived plan is
      read-only; plans respect the caller's organization scope. A plan holds
      **aggregate hypothetical headcount only and never references a worker
      row** (WPM-D26). `workforce_plans` joins the retention sweep list
      (now 48).
- [x] WPM-T48 (2026-10-03) **Forecast + gap analysis.** Pure core in
      `rules::planning`: `project_supply` (opening less expected leavers at
      the stated attrition, rounded to a person, never negative, **no hires
      assumed**), `headcount_gap` (demand − supply), `suggested_levers`
      (suggestions, not decisions), `competency_shortfall`, and
      `observed_attrition_bp` — annualised leavers over mean headcount from
      snapshots, `None` (**insufficient history**) with fewer than 3
      snapshots, a window under 60 calendar days, or any missing leavers figure
      (WPM-D27). 7 tests. `GET /api/workforce-plans/{pid}/forecast` returns
      per department × date: opening, planned demand (lines add up),
      projected supply, gap, levers, and **competency gaps** per demand line
      with a role profile — employed workers in the department already
      proficient in each required skill vs the headcount needed, plus the
      reskill pool (declared below the bar). The attrition source
      (`plan_assumption` / `observed_snapshots` / `insufficient_history`) and
      `hires_assumed: 0` are echoed. Aggregate only.
- [x] WPM-T49 (2026-10-03) **Strategic alignment view.** Migration
      `m20261002_000028_plan_objectives` (`plan_objectives`,
      `demand_line_objectives`). `POST …/objectives`, `PUT
      …/demand-lines/{line}/objectives` (objectives must belong to the
      plan). `GET …/alignment`: share of planned headcount whose line serves
      an objective (terms-carrying, null-not-zero), objectives with no demand
      (**unresourced**), demand lines serving no objective (**unaligned**),
      and critical roles with no ready successor via the shared
      single-point-of-failure rule (in the plan's departments and overall).
- [x] WPM-T50 (2026-10-03) **Front-end `/planning`.** Plan table with
      status, horizon, lines and total planned headcount (comparison), create
      form (organization from the caller's scope, optional attrition %),
      lifecycle buttons, the forecast table with the assumption and
      "insufficient history" stated plainly, competency-gap sub-rows,
      alignment panel, demand-line editor with objective checkboxes, add
      demand and add objective forms; nav link `nav.planning` in all 16
      locales (page copy English, as `/learning`). svelte-check 0, vitest
      43/43, build green. **Verified:** Rust type-checks, 132 lib tests, and
      the database-backed suite **33/33** against PostgreSQL 18 including
      `workforce_plan_forecasts_gaps_and_alignment`; clippy-clean on the new
      files. Not done: an observed per-department attrition rate (the
      observed rate is organization-wide), and plan-to-plan diffing beyond
      the totals table.

- [x] WPM-T51 (2026-10-02) **Skills gap against a target role.** Pure
      `rules::gap` (`grade` met / below / undeclared, `shortfall` only when
      known, `readiness` critical + overall; 3 tests). `GET
      /api/workers/{pid}/role-gap?role_profile_pid=` (one worker's
      declarations vs a profile, terms-carrying readiness ratios) and `GET
      /api/role-profiles/{pid}/gap` (per requirement: employed workers
      meeting / below / undeclared and coverage; aggregate, no one named).
      Compares **declarations**; `undeclared` is unknown, never a numeric
      shortfall. Front-end: a "Can we staff this role today?" table on
      `/roles` and a "Compare to a role" panel (`RoleGap.svelte`) on the
      worker page. Rust type-checks and lib tests pass against stubbed
      sibling crates; DB-gated `role_gap_grades_declarations_against_a_role`
      not run. svelte-check 0, vitest 43/43, build green.

- [x] WPM-T52 (2026-10-02) **CPD ledger.** Migration
      `m20261002_000024_cpd` (`cpd_requirements`, `cpd_entries`,
      `professional_registrations`; amounts stored as hundredths of a
      unit). Pure `rules::cpd` (units hours/points, categories, entry and
      requirement validation, `progress` recorded vs verified,
      `registration_status` with a 90-calendar-day window; 6 tests). Controller
      `controllers/cpd.rs`: requirements (create/list, optionally scoped to
      a job title), worker entries (record with optional evidence note/link,
      list, verify, withdraw), registrations with expiry status, per-worker
      `cpd-progress`, and an aggregate `/api/cpd/overview` over employed
      workers (met on recorded and on verified entries as terms-carrying
      ratios; registrations expiring/expired). All audited. **Privacy:**
      entries and registrations join subject-access export and erasure
      (free text and links scrubbed, rows soft-deleted) and the retention
      sweep list (now 45). `source`/`external_ref` + a unique index make the
      table the landing place for LMS completions (WPM-T54).
      Front-end `/cpd` (overview, define requirement, per-worker progress,
      ledger with verify, record form) and nav link in all 16 locales.
      Rust type-checks and 114 lib tests pass against stubbed sibling
      crates, clippy-clean on the new files; DB-gated
      `cpd_ledger_tracks_progress_and_registrations` not run. svelte-check
      0, vitest 43/43, build green. Not done: a CPD requirement derived from
      a gap or objective (WPM-T48/T49).

- [x] WPM-T53 (2026-10-02) **Skills matching + internal mobility.**
      Employee-facing by design (WPM-D28): the tool never ranks people or
      selects anyone. Pure `rules::mobility` (`compare_fit` orders *roles*
      for one worker by that worker's own fit — critical requirements
      first, exact cross-multiplied fractions, no-requirement roles last;
      `interest_target`, `same_title`; 4 tests). Migration
      `m20261002_000025_mobility_interests` (exactly one of role profile /
      requisition, one live interest per worker × target). `GET
      /api/workers/{pid}/role-matches`, `…/opportunities` (open
      requisitions in the worker's organization with the worker's fit, or
      `null` fit when no profile exists), `POST`/`GET
      …/mobility-interests`, `DELETE /api/mobility-interests/{pid}`
      (withdraw), and `GET /api/mobility/interest-summary` — **aggregate
      counts only, never who**. Privacy: interests join subject-access
      export, erasure (note scrubbed, withdrawn) and the retention sweep
      list (now 46). Front-end: a self-service `Mobility` panel on the
      worker page and an "Employee interest" table on `/roles`. Rust
      type-checks and 118 lib tests pass against stubbed sibling crates,
      clippy-clean; DB-gated
      `internal_mobility_matches_own_skills_and_keeps_interest_private` not
      run. svelte-check 0, vitest 43/43, build green. Not done: a manager
      view of *who* is interested (deliberately — would invite ranking);
      notifying a hiring manager is a design question.

- [x] WPM-T54 (2026-10-02) **LMS completion sync.** The LMS owns courses
      and learners (WPM-D10) and pushes completions; WPM is not the LMS.
      Pure `rules::lms` (`validate_completion`, `cpd_credit` hours *or*
      points, `enrollment_action` Create / Complete / Unchanged; 3 tests).
      `POST /api/lms/completions` takes up to 500 events
      `{person_ref, organization_ref?, course_ref, completed_on,
      certificate_expires_on?, hours? | points?, external_ref}` and returns a
      per-event `result` — `applied`, `unchanged`, `unmatched` (no such
      worker), `ambiguous` (several organizations; send `organization_ref`),
      or `invalid` — so one bad event never poisons the batch. Each applied
      event creates or completes the worker's **training enrollment** (which
      already feeds certificate-expiry reporting and learning-path progress)
      and, when it carries credit, lands a **CPD entry** with `source =
      "lms"`. Idempotent per event: `external_ref` is the key (a unique
      index on worker + external_ref), so a redelivery changes nothing.
      Intended caller is the LMS's service account (`svc` ABAC attribute);
      transport (push vs. polling, xAPI translation) is the integration's
      job. The CPD ledger marks LMS entries. Rust type-checks and 121 lib
      tests pass against stubbed sibling crates, clippy-clean; DB-gated
      `lms_completions_update_enrollments_and_cpd_idempotently` not run.
      Not done: mapping a course to the skills it evidences.

- [x] WPM-T55 (2026-10-02) **AI-driven change tracker.** Operational
      support for an organization moving through automation or AI-driven
      role change; it tracks *roles and skills*, never people (WPM-D28).
      Migration `m20261002_000026_change_initiatives`
      (`change_initiatives`, `initiative_role_impacts`,
      `initiative_skill_shifts`). Pure `rules::change`: lifecycle
      `draft → active → completed | cancelled` through the shared
      `lifecycle::check`, role impacts `displaced` / `reshaped` /
      `created` with a timeframe, skill shifts `rising` / `declining`,
      `skill_readiness` tally (undeclared kept apart from below); 4 tests.
      Audited CRUD in `controllers/change.rs`; an initiative is read-only
      once closed. `GET /api/change-initiatives/{pid}/readiness` is
      **aggregate only**: per affected role, employed workers and how many
      have an active `reskill` development plan (WPM-T22), and per rising
      skill how many workers in displaced/reshaped roles meet, fall below,
      or have not declared it (bar defaults to 3) — no individual named or
      ranked. `change_initiatives` joins the retention sweep list (now 47).
      Front-end `/change` (initiative picker + create, lifecycle buttons,
      roles and skills readiness tables, record role impact / skill shift)
      and nav link in all 16 locales. Rust type-checks and 125 lib tests pass
      against stubbed sibling crates, clippy-clean; DB-gated
      `change_tracker_reports_aggregate_readiness` not run. svelte-check 0,
      vitest 43/43, build green. Not done: linking an initiative's rising
      skills to suggested CPD requirements or reskill plans (WPM-T48/T49).

- [x] WPM-T56 (2026-10-03) **Financial-planning-led workforce planning.**
      Answers "what can we afford to hire" over a plan's headcount gaps.
      Migration `m20261002_000029_plan_budget` (plan `budget_minor` +
      `budget_currency`, `on_cost_bp`; validated together / bounded). Pure
      `rules::cost`: `cohort_average_minor` (**published only for a cohort
      of at least 5 salaried workers** — an average of one or two people is
      their salary), `with_on_cost`, `hires_to_close`, `pick_unit_cost`
      (benchmark median beats department average beats nothing — never a
      guess), `weighted_unit_cost`, `annual_cost`, `against_budget`,
      `valid_currency`; 6 tests. `GET
      /api/workforce-plans/{pid}/cost?currency=`: hires needed per
      department × date (from the forecast gap), unit cost and its source,
      annual cost with the plan's on-cost, a total that **never mixes
      currencies**, uncosted groups with a reason (`insufficient_history` /
      `no_unit_cost` / `salary_not_visible`), and affordability against the
      budget. Each department is costed at its latest target date; annual
      run-rate of salary only (no recruitment or onboarding). **Salary is
      sensitive:** the money is withheld (`salary_visible: false`) from any
      caller whose policy decision carries the `mask` obligation — the same
      rule that masks a worker's salary. Front-end: budget, currency and
      on-cost on the plan form and a "Cost of closing the gaps by hiring"
      panel on `/planning`. **Verified:** Rust type-checks, 138 lib tests,
      database-backed suite **34/34** against PostgreSQL 18 (including
      `workforce_plan_costs_hiring_against_a_budget`), clippy-clean on the
      new files; svelte-check 0, vitest 43/43, build green. Not done:
      recruitment/onboarding cost, multi-year phasing, per-department
      budgets, and exercising the masked path against the real policy
      engine (stubbed here).

- [x] WPM-T57 (2026-10-03) **Job-capability frameworks: UK GDAD PCF import.**
      Frameworks become first-class: migration
      `m20261002_000030_capability_frameworks` (`capability_frameworks` with
      attribution, licence, scale; provenance columns on `role_profiles` —
      framework, external ref, profession, role, level, order, management
      track; `source_level` / `source_scale_max` on requirements). Pure
      `rules::framework` (role-summary and baseline parsers, slug parts,
      `LevelMapping::{Identity, Linear}`, `job_title`, `is_management_track`;
      6 tests) and `rules::roles::progression_diff` (1 test). Loco task
      `import_framework dir:<clone> [scale:] [overwrite_levels:true]`
      (`tasks/import_framework.rs`): idempotent, skips and counts skills with
      no stated level, never overwrites a planner's level or importance. API:
      `GET /api/capability-frameworks`, `GET /api/role-profiles?framework=`,
      `GET /api/role-profiles/{pid}/progression`. Front-end `/roles`:
      framework filter, profession › role › level grouping, attribution and
      licence on every imported profile, the framework's wording per skill,
      framework level beside WPM's, and a "Next level up" panel. **First real
      import:** 201 profiles / 161 skills / 1,654 requirements from the local
      clone; re-run created nothing. **Verified:** Rust type-checks, 145 lib
      tests, database-backed suite **35/35** against PostgreSQL 18 (including
      `capability_framework_import_and_progression` over a synthetic
      fixture), clippy-clean on the new files; svelte-check 0, vitest 43/43,
      build green. Details and the mapping decision: `spec/uk-gdad-pcf/`.
      Not done: ESCO (see `spec/esco/`); other frameworks (SFIA, …); skill
      categories (all `other`); editing a skill; per-level importance.

- [x] WPM-T58 (2026-10-03) **Lily Gantt chart and kanban board.** Added
      `@lilydesignsystem/svelte-gantt-chart` and
      `@lilydesignsystem/svelte-kanban-board` (0.1.0; there is no separate
      "helpers" package — the helper components live in
      `@lilydesignsystem/svelte-headless`, already a dependency). Both are
      headless: no CSS and label-gated controls, so `LilyKanban.svelte` and
      `LilyGantt.svelte` give them labels and minimal styling. The kanban
      moves cards by pointer **or** a keyboard-accessible "Move to…" menu
      (WCAG 2.5.7). Used on `/change` (initiative lifecycle board — a move is
      a status transition; the service refuses illegal ones with 422 and the
      reload puts the card back) and `/planning` (plan status board, and a
      read-only **plan timeline**: each plan's horizon as a bar, each demand
      line a milestone, no editing offered). The requisitions board keeps
      SVAR's kanban. English labels, like the other new pages. 2 render
      tests; svelte-check 0, vitest 45/45, build green.

- [x] WPM-T59 (2026-10-03) **Skills: edit, categorise, external references.**
      Migration `m20261003_000031_skill_external_refs` — how a catalogue
      skill is known in an external framework (the PCF name, an ESCO concept
      URI): one reference per skill per framework and one skill per
      reference. WPM keeps its own catalogue; this is a reference, never a
      second skills model. `PUT /api/skills/{pid}` renames (names are
      unique) and recategorises (closed set); `GET /api/skills` now carries
      each skill's `external_refs`; `POST`/`DELETE /api/skills/{pid}/refs…`.
      **Categorising:** pure `rules::learning::suggest_category` — ordered
      keyword rules (compliance, leadership, domain, technical) returning the
      category *and the keyword that triggered it*; `GET
      /api/skills/category-suggestions` lists suggestions for skills still
      `other` and `POST …/apply` applies the current suggestion to chosen
      skills — suggestions only, never automatic. **Measured on the real
      PCF skills: 73 of 161 get a suggestion (about 45%)**; the other 88
      stay `other` for a planner. The PCF import now matches skills by
      reference first and records the PCF name, so **a planner's rename
      survives a re-import with no duplicate** (pinned by test). Front-end
      `/skills`: counts by category, search and filter, inline rename,
      per-skill category select, suggestion table with Accept / Apply all,
      reference chips; `nav.skills` in all 16 locales. OpenAPI literal
      recursion limit raised (`lib.rs`). **Verified:** Rust type-checks, 147
      lib tests, database-backed suite **36/36** against PostgreSQL 18,
      clippy-clean on the new files; svelte-check 0, vitest 45/45, build
      green. Not done: deleting a skill; merging duplicates.

- [x] WPM-T60 (2026-10-03) **ESCO import and seeding.** Migration
      `m20261003_000032_esco` (`esco_skills`, `esco_occupations`,
      `esco_occupation_skills`) — a pinned local reference copy, replaced
      wholesale per import. Pure `rules::csv` (RFC 4180 parser, 4 tests) and
      `rules::esco` (header-resolved parsers for skills, occupations and
      relations; the draft category and importance mappings; exact label
      normalisation; 5 tests). Loco task `import_esco dir:<csv dir>
      [lang:en] [version:]` loads the files, writes the `esco` framework row
      (attribution, pinned version, "no proficiency scale" note), and links
      catalogue skills by **exact normalised label only** — ambiguous labels
      are counted and left. API in `controllers/esco.rs`: occupation and
      skill search, an occupation's skills, and `POST
      /api/role-profiles/from-esco` which **requires the planner's starting
      level** (ESCO states none), drafts essential skills as `important` and
      optional as `useful`, matches or creates and links catalogue skills, and
      allows one profile per occupation; manual links via the `/skills/{pid}/refs`
      endpoint are checked against the pinned copy. Front-end: "Start from an
      ESCO occupation" on `/roles` and "Link ESCO" on `/skills`. **Verified:**
      Rust type-checks, 156 lib tests, database-backed suite **37/37** against
      PostgreSQL 18 (including `esco_import_search_and_seeding` on a
      synthetic fixture), clippy-clean on the new files; svelte-check 0,
      vitest 45/45, build green. **Not verified against real ESCO files**
      (the download is emailed): the importer is built from the published
      structure and stops with a message naming any missing column. Not done:
      qualifications / EQF; ESCO alternative labels for matching; other
      languages beyond choosing `lang:`.

- [x] WPM-T61 (2026-10-03) **Skill delete and merge; build fix.** Closes the
      WPM-T59 gap. Pure `rules::skill_merge` (higher level and target kept;
      stronger importance kept; `Usage` and `deletable`; 3 tests). `GET
      /api/skills/{pid}/usage` (declarations, profile requirements, plan
      items, initiative shifts), `DELETE /api/skills/{pid}` — **only a skill
      nothing uses**, else `422` telling the planner to merge — and `POST
      /api/skills/{pid}/merge {into_pid}`: one transaction repoints every
      table that references the skill and, where both skills already appear
      (a worker who declared both, a profile requiring both, a plan listing
      both), **keeps the stronger statement** (higher proficiency and
      target, higher minimum, stronger importance, the target's reference per
      framework), then retires the source; audited with the counts. Front-end
      `/skills`: Merge… (choose a target, confirm) and Delete (confirm; the
      server refuses a skill in use). **Also fixed:** `models/memberships.rs`
      called `order_by_asc` without importing `QueryOrder`, so the crate did
      not compile; the import is added (confirmed: the scratch build now
      compiles with no patch). **Verified:** Rust type-checks, 159 lib tests,
      database-backed suite **38/38** against PostgreSQL 18 (including
      `skills_merge_keeps_the_stronger_statement_and_delete_refuses_use`),
      clippy-clean on the new files; svelte-check 0, vitest 45/45, build
      green. Not done: undoing a merge; merging more than two skills at once.

- [x] WPM-T62 (2026-10-03) **Real-data verification: ESCO v1.2.1 and the UK
      GDAD PCF.** Both frameworks loaded from real data and exercised through
      the running API. **PCF:** 201 profiles / 161 skills / 1,675
      requirements; fixed a real-file baseline format that the first import
      had skipped (21 lines → 0). **ESCO:** `scripts/esco-fetch.py` builds the
      CSVs from ESCO's public API (taxonomy crawl closing over nested
      occupations, skills-hierarchy crawl, bulk skill lookup, curl transport,
      resumable cache); loaded **3,039 occupations (= ESCO's published
      figure), 13,653 skills (portal states 13,939 / 13,890 — not
      reconciled), 126,051 relations**, none dangling, in seconds; seeding the
      real *software developer* occupation drafted 108 requirements in 0.37 s.
      Honest findings recorded in `spec/esco/` and `spec/uk-gdad-pcf/`: only 2
      of 161 PCF skills link by exact label; the draft category mapping labels
      all ESCO *knowledge* skills `domain` (crude — use ESCO's skills hierarchy
      next); the `test` environment recreates the database on boot. The CSVs
      are API-derived, not the official emailed package.

- [x] WPM-T63 (2026-10-03) **My role and skills in the UK GDAD PCF and ESCO.**
      Each person selects their **current role** in each framework — a PCF
      role level (a role profile) or an ESCO occupation — and then the
      **skills they have, at their own level**. Migration
      `m20261003_000033_worker_framework_roles` (one per worker per framework;
      worker-owned, so it joins subject-access export and erasure). Pure
      `rules::framework_roles` (selectable frameworks; a bounded batch with
      no blank or repeated refs and every level 1–5; 2 tests). API in
      `controllers/framework_roles.rs`: `GET /api/frameworks/selectable`,
      `GET`/`PUT`/`DELETE /api/workers/{pid}/framework-roles[/{framework}]`,
      `GET …/{framework}/skills` (the role's skills with the person's declared
      level — for the PCF each requirement with the framework's own level and
      wording as a *prompt*; for ESCO the essential then optional skills) and
      `PUT …/{framework}/skills` (all-or-nothing; `null` deselects). Selected
      skills are **ordinary `worker_skills` declarations**, so gap analysis,
      matching and capability pick them up; an ESCO skill is resolved to — or
      created and linked as — a catalogue skill (the resolution logic is now
      shared with role seeding). **The person chooses their own level**; the
      framework's wording informs, it does not decide, and nothing here is an
      assessment. Writes pass the worker-record authorization pass. Clearing a
      role leaves the declared skills. Front-end `/me` ("My profile"): a
      panel per framework (PCF role-level picker grouped profession › role;
      ESCO occupation search), a skills table with "I have it" and level, only
      the changes saved, add-another-ESCO-skill search; the person's worker
      record comes from their organization memberships; `nav.me` in all 16
      locales. **Verified:** Rust type-checks, 161 lib tests, database-backed
      suite **39/39** against PostgreSQL 18 (including
      `a_person_selects_their_pcf_and_esco_roles_and_skills`), clippy-clean on
      the new files; svelte-check 0, vitest 47/47 (including a panel test that
      pins "saves only what changed"), build green. Not done: choosing a role
      for *another* person (HR on behalf of); history of past roles; a "why am
      I not in this role yet" gap view from the selection (the existing
      role-gap panel does that for the PCF).

- [x] WPM-T64 (2026-10-03) **HR on behalf; past roles and skills over time;
      aspirations.** Builds on WPM-T63. Migration
      `m20261003_000034_career_history`: **time becomes first-class.**
      - **On behalf of.** HR (or anyone the policy lets write to a worker's
        record) can set a role and select skills for someone else; the same
        authorization pass applies. Every row records `recorded_by` and
        `on_behalf` (`auth::acting_for_other` — the caller's `sub` is not the
        person), the audit entry carries it, and the UI shows "on their
        behalf" on history rows and a notice while HR edits another person's
        role. `/workers/{pid}` now carries the role-and-skills panels.
      - **Past roles.** `worker_framework_roles` gains `started_at` /
        `ended_at`: changing a role *closes* the previous one and opens the
        next (choosing the same role again changes nothing); clearing closes
        it. Only one role per framework is current (a partial unique index).
        `GET /api/workers/{pid}/role-history`, and `POST …/framework-roles/
        {framework}/past` records a role held in the past with first and last
        day — it may not overlap another role in the framework, must end after
        it starts and not in the future.
      - **Past skills and levels.** `worker_skill_history`: every declaration
        change closes the old level's interval and opens a new one, through one
        recorder (`models::skill_history::record`) called from the skill
        declaration endpoint and the framework selection; declaring the same
        level again is not a change. Existing declarations were **backfilled**
        (start = the date last assessed) — verified by hand on synthetic rows,
        soft-deleted ones ignored, re-run idempotent. `GET …/skill-history`,
        `POST …/skill-history/past` (retrospective, no overlap per skill) and
        `GET …/skills-as-of?at=` ("what did they have on this date": roles and
        skills at the end of that day, from the history).
      - **Future: aspirations, learning goals, growth ideas.**
        `worker_aspirations`: a *skill* target (level 1–5) or a *role* (PCF
        level or ESCO occupation), a horizon (`within_1y` … `someday`), a status
        (`idea` → `achieved` / `dropped`) and a note in the person's own words.
        **Private by default**: the person sees all of theirs, anyone else only
        those they **share** (and is told how many are hidden). Each shows
        progress against today's declared skills (a skill: current level and
        gap; a PCF role: requirements met; an ESCO role: essential skills had).
      Pure `rules::career` (half-open intervals, past-entry validation,
      overlap, level-at, who-is-the-person, aspiration validation, who may
      view; 6 tests). Privacy: history and aspirations join subject-access
      export and erasure. Front-end: `CareerHistory`, `Aspirations`,
      `RolePicker` on `/me` and `/workers/{pid}`. **Verified:** Rust
      type-checks, 167 lib tests, database-backed suite **40/40** against
      PostgreSQL 18 (including `career_history_and_aspirations`), clippy-clean
      on the new files; svelte-check 0, vitest 52/52, build green.
      **Not verified end to end:** the *on behalf* path and the hiding of
      unshared aspirations from other viewers depend on the real access-control
      engine (stubbed here; enforcement is off in tests, so everyone reads as
      the person) — the deciding rules (`is_self`, `can_view`) are unit-tested,
      and the UI messaging is component-tested. **Limits:** "shared" means
      visible to anyone who can view the record (no manager-only tier);
      retrospective dates are whole calendar days in UTC; skills merged by `/skills`
      merge are not re-recorded in the history; no edit/delete of a past
      entry yet.

- [x] WPM-T65 (2026-10-03) **Reporting lines, manager visibility of
      aspirations, groups.** Builds on WPM-T64.
      - **Upline / downline.** `GET /api/workers/{pid}/upline` (the chain
        above, nearest first; `level` 1 is the direct manager),
        `GET …/downline` (everyone below, with `depth`, `report_kind` and a
        direct/indirect summary) and `GET …/reports?kind=direct|indirect`.
        **Direct report** = depth 1; **indirect report** = reports of reports,
        any depth. Pure `rules::org::{upline, downline, report_kind}`
        (cycle-safe); employed workers in the caller's organizations only.
      - **Managers see downline aspirations.** Aspiration `shared` (boolean)
        became `visibility`: `private` (only the person), `manager` (everyone
        above them in the chain — indirect managers included) or `everyone`
        (migration `…000035`; existing shared rows became `everyone`).
        `GET …/downline-aspirations` lists the manager's whole downline with
        only what is visible to them. **Private items, and how many there are,
        are never revealed** (the earlier "N private hidden" count was
        removed). `rules::career::{Viewer, can_view}`.
      - **Groups** (communities of practice / interest / other; migration
        `…000036`): `groups` and `group_members`, CRUD plus
        `POST/DELETE /api/groups/{pid}/members` and
        `GET /api/workers/{pid}/groups`. **A worker can be in many groups at
        once**; membership has `joined_at`/`left_at` (leaving closes it, past
        membership is kept), is a worker-record write (a person manages their
        own, HR on their behalf, recorded as such), and joins subject-access
        export and erasure. A group is a label: it changes no manager, access
        or pay. Names are unique ignoring case.
      - **Multiple frameworks at once** already held from WPM-T63/64: one
        *current* role per (worker, framework), so a PCF role and an ESCO role
        are held together; both panels sit on `/me` and `/workers/{pid}`.
      - UI: `GroupsPanel`, `TeamAspirations`, a visibility selector on
        `Aspirations`. **Verified:** Rust type-checks, 171 lib tests,
        database-backed suite **41/41** against PostgreSQL 18 (new
        `reporting_lines_downline_aspirations_and_groups`), svelte-check 0,
        vitest 54/54, build green. **Not verified:** the *manager* resolution
        for a real caller (`viewer_of`: caller `sub` against `person_ref`s in
        the upline) needs the real identity flow — with enforcement off every
        caller reads as the person/manager, so only the rule, not the
        enforcement path, is tested. **Limits:** no nav entry (panels live on
        `/me` and the worker page); no group-level skill roll-up; groups are
        global, not per organization; downline reports ignore workers outside
        the caller's organizations.

- [x] WPM-T66 (2026-10-03) **Groups page and skill roll-up; dotted-line
      reports.** Builds on WPM-T65.
      - **`/groups` page** with a nav entry (`nav.groups` in all 16 locales):
        list, start a group, and per group its members and what it knows.
      - **Group skill roll-up** `GET /api/groups/{pid}/skills`: per skill, how
        many current members declare it, coverage (null for an empty group,
        never zero) and the spread of levels 1–5. **Aggregate only and
        floored:** a skill declared by fewer than three members — or any skill
        in a group of fewer than three — is withheld (and counted), so a
        distribution cannot point at one person; no member is named. Declared,
        not inferred. Pure `rules::groups::rollup`.
      - **Dotted-line reports** (migration `…000037`): a secondary reporting
        line, **anyone** may be a dotted-line manager (not only the solid-line
        chain), a worker may have several, dated like other history (ending one
        keeps it). `GET /api/workers/{pid}/dotted-line` (managers and reports,
        `?include_past=`), `POST …/dotted-line-managers`,
        `DELETE …/dotted-line-managers/{manager_pid}`. A write to the report's
        record (self, or HR on their behalf, recorded). Not a person
        themselves; loops allowed (not a hierarchy). **A dotted line changes
        no org chart, adds no direct/indirect report, and grants no access to
        manager-visible aspirations.** Joins export and erasure.
      **Verified:** Rust type-checks, 173 lib tests, database suite **41/41**
      (roll-up floor and coverage, dotted lines incl. loop/self/ended-kept),
      clippy-clean on the new code, svelte-check 0, vitest 55/55, build green.
      **Limits:** the dotted-line manager must be a worker the caller can see;
      groups remain global; a roll-up shows only the floor and distribution —
      no trend over time.

- [x] WPM-T67 (2026-10-03) **Groups per organization.** Builds on WPM-T65/66.
      Migration `…000038`: `groups.organization_ref` (required). **Backfill**
      (verified by hand on synthetic rows): a group takes the organization
      most of its members work in; a group with no members has nothing to say
      where it belongs, so it is retired (soft-deleted, empty ref). Names are
      now unique **within an organization** (the same name may exist in two).
      - `POST /api/groups` requires `organization_ref`, which must be one the
        caller can read; it cannot be changed later.
      - Reads are scoped like the org chart: `GET /api/groups` lists only the
        caller's organizations (`?organization_ref=` narrows to one); a group
        in another organization is `404` for members, skills, join, leave,
        update and retire; `GET /api/workers/{pid}/groups` hides groups outside
        the caller's scope.
      - **A worker can only join groups in their own organization** (`422`).
      - UI: `/groups` has an organization selector (from the caller's scope);
        the groups panel on `/me` and the worker page lists and creates groups
        in that worker's organization.
      **Verified:** Rust type-checks, 173 lib tests, database suite **41/41**
      (required org, cross-organization join refused, same name in another
      org, `?organization_ref=` filter), svelte-check 0, vitest 55/55, build.
      **Not verified:** the `404` for a group outside the caller's scope
      depends on the real membership scope (off in tests, where scope is
      unrestricted). **Limits:** a group cannot move organization or span
      several; a worker who changes organization keeps old memberships until
      they leave.

- [x] WPM-T68 (2026-10-03) **Organization transfers; cross-organization
      (confederation) groups.** Builds on WPM-T67.
      - **Transfers.** A worker's organization was never editable (`PUT
        /api/workers/{pid}` does not take it), so there was nothing to trigger
        "end memberships when someone moves". `POST /api/workers/{pid}/transfer`
        is that act: a write to the worker's record, to an organization the
        caller can read. **Group memberships no longer open to the new
        organization end** (closed with a stop time, kept as history); ones
        that still fit stay. The response lists what ended and says whether the
        solid-line manager is now in another organization — **it does not
        change the manager** (a deliberate, separate decision). Audited.
      - **Confederation groups** (migration `…000039`, `groups.scope`):
        `organization` (default) or `confederation` — a community covering the
        organization in `organization_ref` and **every organization beneath it**
        in the confederation tree. Creating one needs an organization that has
        member organizations. Members may come from any covered organization;
        an outsider is refused. Readable by anyone who can read **any**
        covered organization (so a member of a child org sees the community
        its parent started). `GET /api/groups?organization_ref=` now means
        "groups open to that organization": its own plus communities covering
        it. Pure `rules::groups::{covered_orgs, is_open_to, visible_to,
        memberships_to_end}` (3 new tests).
      - UI: a "spans member organizations" option and chip on `/groups`; the
        panel on `/me` lists what is open to the worker's organization;
        `transferWorker` client (no transfer screen yet).
      **Verified:** Rust type-checks, 176 lib tests, database suite **42/42**
      (new `confederation_groups_and_transfers`: tree membership, outsider
      refused, organization group stays its own, filter, transfer ends only
      what no longer fits and keeps history, a covered move keeps the
      community, no-op and malformed refs refused), clippy-clean on the new
      code, svelte-check 0, vitest 55/55, build green. **Not verified:** the
      caller-scope checks (read/create/transfer targets) need the real
      membership scope — off in tests. **Limits:** no transfer UI; a
      confederation edge ending later does not retroactively end memberships
      (only a transfer does); a confederation group cannot be converted back
      to one organization.

## Phase 9 — strategic workforce-planning capabilities (research backlog, unscoped)

Not tasks yet — each item below needs a design pass (a `spec/*.md`
addition with new WPM-D/WPM-R ids) before it can become a scoped WPM-T
entry, per the Phase 0 precedent and the "Three-part rule" at the top
of this file. Researched 2026-09-28 against current workforce-planning
and HR-tech vendor practice (Orgvue, Anaplan, Workday, SAP
SuccessFactors, Visier, ChartHop, Gloat, Eightfold, Fuel50) to ground
each definition, not guessed. Grouped by theme; cross-references note
where WPM already has a partial foundation to build on.

### Priority triage — strategic workforce planning, CPD, upskilling (re-ranked 2026-10-02)

**Focus (set 2026-10-02):** forecast future talent and skill needs;
identify the gaps between current capabilities and future goals; align
headcount and competencies with strategy. This pulls the draft-plan /
future-state work forward from "design pass needed" to a scoped design —
[strategic-workforce-planning.md](strategic-workforce-planning.md) — and
Phase 10 above.

**Existing foundation:** declared skills + targets (WPM-T20),
upskill/reskill development plans (WPM-T22), succession and talent
pipelines (WPM-T14, WPM-T22), capability analysis (WPM-T41), shared
metrics and one headcount definition (WPM-T44). **Gaps found:** no role
requirements (a target is per worker), no headcount history, no plan or
demand, and no CPD model (hours/points, required-per-period target,
registrations).

| Rank | Work | Serves | Tasks |
|---|---|---|---|
| 1 | Headcount snapshot job | Forecasting (history is unrecoverable) | WPM-T45 — **done** |
| 2 | Role profiles + required skills | Gap vs future goals; unlocks matching, mobility, reskill targets | WPM-T46 — **done** (+ gap: WPM-T51) |
| 3 | Workforce plans + demand lines | Future-state / scenario modeling (the strategy side) | WPM-T47 |
| 4 | Forecast + gap analysis | The core analytical process | WPM-T48 |
| 5 | Strategic alignment view | Headcount and competencies vs strategy | WPM-T49 |
| 6 | Front-end `/planning` | Surfaces 3–5 | WPM-T50 |
| 7 | CPD ledger (hours/points vs requirement, registrations) | Upskilling; independent of 1–6 | **done — WPM-T52** |
| 8 | Skills matching + internal mobility | Consumes role profiles (T46) | **done — WPM-T53** |
| 9 | LMS completion sync | Feeds CPD ledger and skills evidence | **done — WPM-T54** |
| 10 | AI-driven change tracker | Reuses reskill plans + role profiles | **done — WPM-T55** |

Deferred: analytics narrative, financial-planning-led planning (both
build on 3–5).

### Strategic planning, scenario modeling & forecasting

- [x] **Workforce transformation.** *(the plan / demand / gap / alignment machinery is WPM-T47–T50; the current-vs-target org-shape diff is WPM-T280, 2026-10-24, by role without the cost and skills comparison.)* The umbrella discipline —
      redesigning structure, headcount, and skills around a strategic
      shift (a restructure, an M&A, an automation programme) rather
      than incremental headcount changes. Orgvue frames it as
      connecting strategy to structure so leaders can see how a
      workforce decision moves cost, skills, and performance together.
      For WPM this would sit above the existing `succession_plans` /
      `talent_pipelines` tables (WPM-T14, WPM-T22) as a
      higher-altitude "current structure vs. target structure" diff
      view, not a new data model of its own.
- [x] **Workforce scenario modeling.** *(plans as draft worlds with several coexisting scenarios: WPM-T47; compared in the `/planning` totals table.)* "What-if" comparison of
      multiple future headcount/cost/skills states before committing —
      e.g. Anaplan's strength is modelling flexibility tied to
      financial forecasts for restructuring, M&A workforce impact, or
      multi-geography headcount plans. WPM has no scenario/draft
      concept anywhere in the schema today — every table is the
      current live state. A scenario feature needs a first-class
      "draft plan" object that can hold hypothetical headcount/org
      changes without touching live `employees` rows, plus a diff view
      against the live org chart (WPM-T2's cycle-safe derivation could
      likely be reused for a draft tree too).
- [x] **Workforce forecasting.** *(snapshots WPM-T45 + transparent supply projection WPM-T48; organization-wide observed attrition only.)* Projecting future headcount/attrition/
      cost from historical trend + planned change, distinct from
      scenario modeling (forecasting projects one likely path;
      scenario modeling compares several deliberate ones). Needs a
      time-series of historical headcount snapshots WPM does not
      currently retain (the schema is present-state only outside of
      `audit`/`outbox` rows) — a forecasting feature would first need a
      periodic headcount-snapshot job before any projection math is
      possible.
- [x] **Future-state modeling.** *(the same draft-plan primitive: WPM-T47–T49.)* Closely related to transformation and
      scenario modeling above — SHRM/Orgvue describe workforce
      planning as three pillars (current state, desired future state,
      the path between them). WPM's "current state" pillar is already
      strong (employees, org chart, skills, succession); "future
      state" and "path" have no representation yet. Likely the same
      draft-plan primitive as scenario modeling above, rather than a
      separate concept — worth designing together.

### Skills, talent, and internal mobility

- [x] **Skills, intelligence, and talent matching.** *(employee-facing role matching landed as WPM-T53; inferred skills remain out of scope.)* The Gloat/
      Eightfold/Fuel50 category: a continuously-updated skills graph
      matching people to roles, gigs, or projects, not just open
      requisitions. WPM already has a real (if simpler) skills
      foundation — `worker_skills` with declared 1–5 proficiency +
      optional target (WPM-T20) — that a matching feature could
      extend, rather than reintroducing a duplicate model. The gap
      versus the vendor category: today's skills data is
      self-declared, not inferred, and nothing matches a skill profile
      against an open requisition or pipeline (WPM-T5, WPM-T22)
      automatically.
- [x] **Internal mobility.** *(landed as WPM-T53.)* Employees moving laterally or upward
      inside the org rather than leaving — the core use case of the
      Gloat/Fuel50 "talent marketplace" category, distinct from
      `talent_pipelines`/succession (WPM-T22), which are
      manager/HR-curated rather than employee-initiated. WPM has the
      skills and profile data an internal-mobility feature would read
      from, but no employee-facing "browse open roles that fit my
      skills" surface, and no data model for an employee expressing
      interest in a move. Adjacent to — and should reuse the audience/
      visibility conventions of — the existing self-service surface
      (WPM-T11) and "My 360 requests" pattern (WPM-T29).
- [x] **Skills gap identification.** *(against a target role: WPM-T51; against a *future* role waits on the plans in WPM-T47/T48.)* WPM already ships this at the
      department level — the skills-matrix gap report (WPM-T20,
      `below_target` counts) and the cognitive/psychometric assessment
      gap views (WPM-T21, WPM-T35). The vendor bar (Visier, ChartHop)
      goes further: gaps compared against a *future* role's
      requirements, not just today's declared target — which depends
      on the future-state modeling item above existing first.
- [x] **Workforce capability analysis.** *(landed as WPM-T41.)* Aggregate "do we have enough
      of the critical skills to compete" reporting across the whole
      org, as distinct from the per-employee/per-department gap
      reports above — a strategic rather than operational read of the
      same skills data. Likely a new read-only aggregate view over
      `worker_skills` + `learning_paths` (WPM-T20) rather than new
      stored state, in the same spirit as the existing
      workforce-intelligence read views (WPM-T22,
      `/api/workforce-intelligence/*`).

### Metrics, analytics, and visualization

- [x] **Workforce metrics.** *(landed as WPM-T44, including time-to-fill and the headcount reconciliation.)* The base layer every item on this list
      depends on — standard counts/rates (headcount, turnover, time-
      to-fill, span of control, tenure mix) as a shared, named
      vocabulary rather than one-off numbers computed per screen. WPM
      already computes several of these ad hoc (dashboard tiles,
      benchmark rows (WPM-T16), working-time flags (WPM-T26)); a
      metrics layer would centralise the *definitions* so "headcount"
      means the same thing everywhere it's shown — the honesty-format
      module (WPM-T39) is the right precedent for how to centralise
      this kind of shared, tested derivation rather than reinventing
      it per route.
- [x] **Workforce analytics and insights.** *(landed as WPM-T69.)* The narrative/diagnostic
      layer on top of workforce metrics — Visier's own framing is
      turning the metrics above into "why" and "what should we do
      about it" rather than raw numbers on a dashboard. This is the
      most open-ended item on this list and the one most dependent on
      workforce metrics existing first as a well-defined foundation.
- [x] **Organizational visualization.** *(manager / department / level / tenure / location views landed as WPM-T42.)* WPM already has a recursive
      org-chart derivation (WPM-T2) but only ever renders one view of
      it. ChartHop's category is a *highly visual*, multi-mode org
      chart — by department, manager, location, job level, tenure —
      synced live from the underlying data. For WPM this is a
      front-end-heavy extension of the existing `/org-chart` route
      (view-mode switches over the same derivation) rather than a new
      data model.

### Cross-cutting

- [x] **Financial planning-led workforce planning.** *(landed as WPM-T56.)* FP&A-driven
      headcount planning — workforce cost is typically ~70% of opex,
      so Finance (not just HR) needs to model compensation strategy
      and headcount affordability directly, per BARC/Visier's framing
      of HR-Finance alignment. WPM's payroll domain (WPM-T15, WPM-T16)
      already holds the compensation data this would need to read;
      the gap is a Finance-facing "what can we afford to hire" planning
      view over that data, most naturally landing alongside the
      scenario-modeling / draft-plan work above rather than as its own
      silo.
- [x] **Support for AI-driven change.** *(operational tracker: WPM-T55.)* Gartner and SHRM's 2026
      CHRO research frames this as two things: (1) HR tooling that
      itself uses AI (inference, matching, forecasting — several items
      above), and (2) HR *supporting* an organization through AI-driven
      role and workflow change (which roles are displaced/reshaped,
      what reskilling is needed). WPM's existing pure-core rules
      style (no ML dependency anywhere in the stack today) suggests
      (2) — an operational workflow for tracking role/skill impact
      from an automation initiative — is the better fit than adding a
      model-inference dependency for (1).
- [x] **Support for learning management system (LMS) users.** *(completion sync: WPM-T54.)* WPM's
      own `training_enrollments`/course-URN model (WPM-T13) already
      assumes an upstream course catalog; the vendor pattern (xAPI/
      SCORM/LTI, or a REST roster-sync integration) is a *real* LMS
      feeding completions and skill evidence back into WPM rather than
      WPM being the LMS itself. This is closer to WPM-T3's existing
      upstream-client seam (`EntityRef`-keyed resolver, `http`/`stub`
      mode) than to a new subsystem — likely a new upstream client
      plus a webhook or polling endpoint for completion events.

## Phase 11 — insights, localization, people and cover, skills, joiners and leavers (WPM-R39–R50, WPM-D29–D37)

Delivered 2026-10-04 → 2026-10-06, after the Phase 9 backlog above was
triaged. Specified in the topic files
[people-directory-and-cover.md](people-directory-and-cover.md),
[skills-and-training.md](skills-and-training.md),
[joiners-and-leavers.md](joiners-and-leavers.md),
[communication-and-leadership.md](communication-and-leadership.md) and the
[locales spec](locales-for-global-sharing-with-svelte/index.md). Several entries
came out of the 2026-10-05 benchmark scan (`.sota/last-scan.json`).

- [x] WPM-T69 (2026-10-04) **Workforce insights.** *(traces to WPM-R49)* Builds on WPM-T44.
      `rules/insights.rs` (pure; 7 tests pass standalone): `derive` turns
      the shared metrics into findings (`turnover_high`,
      `headcount_shrinking`/`growing`, `span_wide`/`narrow`,
      `time_to_fill_slow`), each with an observation and a next step,
      attention-level first; thresholds are published heuristics
      (`THRESHOLDS`), and an unknown metric yields no finding. New
      `GET /api/workforce-intelligence/insights?from=&to=`; the metrics
      computation was extracted into `period_metrics` so both views share
      it. **Verified (2026-10-04):** compiles against the real sibling
      crates (`~/git/sixarm/main-x-service`); lib tests 183 pass; DB suite
      **43/43** with the new `workforce_insights_flag_a_shrinking_headcount`
      (3 → 1 headcount flagged, inverted period 422); clippy clean on the
      new code. **Front-end:** insights list under the metrics table on
      `/metrics`, `workforceInsights()` client + path-map test, strings in
      all 16 locales (observation/suggestion text is server English);
      svelte-check 0, vitest 55/55, build green.

- [x] WPM-T70 (2026-10-04) **Locale content routes and Sveltia CMS.** *(traces to WPM-R50, WPM-D37)*
      UI strings moved out of `i18n.svelte.ts` into content:
      `workforce-planning-management-ui-with-svelte/content/locales/<locale>/ui.json`
      for `ar-001 bn-001 cy-001 de-001 de-de en-001 en-gb en-us es-001
      fr-001 hi-001 id-001 pt-001 ru-001 ur-001 zh-001` (nested on the key
      dots, flattened at build; missing keys fall back to the `-001` base,
      then `en-001`). Routes: `/en-001/workers`, `/cy-001/…` via a
      `reroute` hook (`src/hooks.ts`, route tree unchanged) and the pure
      `src/lib/locales.ts`; bare aliases `/en/…`, `/cy/…` 301 to their
      `-001` locale; an unprefixed visit 302s to the cookie /
      `Accept-Language` / `en-001` locale (`/api`, `/_app`, `/assets`,
      `/admin`, the SSO and signout endpoints are exempt). The URL prefix
      drives the UI locale; the picker navigates; internal links use
      `l(path)`; `<html lang dir>` is set server-side. Sveltia CMS at
      `/admin/` (`static/admin/`), `config.yml` generated by
      `pnpm cms-config` from `en-001` (i18n `multiple_folders`; a test
      pins it up to date). Also commits the `/metrics` insights section
      (WPM-T69 UI). svelte-check 0, vitest 60/60, Playwright 19/19, build
      green. **Not verified:** the CMS itself (needs GitHub auth; the
      generated config follows the Sveltia docs but has not been loaded
      in a browser); en-gb/en-us/de-de are full copies, not overrides.

- [x] WPM-T71 (2026-10-04) **Regional locale overrides; es-es; localized insights.** *(traces to WPM-R49, WPM-R50)*
      Regional locales now hold only overrides of their `-001` base
      (`en-gb`: the `-ise` spellings; `en-us`, `de-de`, `es-es`: empty);
      `es-es` added (`/es-es/…`). Insights carry `params` (the figures)
      beside their English text; `/metrics` renders each finding from its
      `code` + `params` through `insights.<code>.observation|suggestion`
      strings in the 13 `-001` locales (`tp()`), falling back to the
      server's English for a code the client does not know. Rust: 8
      insights tests pass, clippy clean; the DB suite was not re-run after
      adding `params` (a response-field addition). Vitest 62/62,
      Playwright 19/19.

- [x] WPM-T72 (2026-10-04) **Localized `/admin/`.** *(traces to WPM-R50)* The Sveltia CMS shell is
      now a per-locale route (`src/routes/admin/+server.ts`):
      `/en-001/admin/`, `/cy-001/admin/`, `/en/admin/` (alias redirect);
      an unprefixed `/admin/` redirects like any page. It sets `<html
      lang dir>` and the CMS's own interface language, which Sveltia reads
      from the `sveltia-cms.prefs` localStorage `locale` (it has no config
      option; found in its source) — mapped by `CMS_UI_LOCALE` onto the 29
      languages the CMS ships (bn, cy, hi, id, ur have none, so English /
      British English). `/admin/config.yml` stays static. Replaces
      `static/admin/index.html`. Vitest 63/63, Playwright 20/20 (CMS
      script stubbed); the CMS itself still unexercised.

- [x] WPM-T73 (2026-10-04) **Auth suites run; two Keycloak-backend bugs fixed.** *(traces to WPM-R15)*
      Against the real sibling crates (`~/git/sixarm/main-x-service`) and a
      real Postgres: `tests/enforcement.rs` passes (1/1), and
      `tests/keycloak.rs` (real Keycloak 26 via Testcontainers on Podman)
      passes (1/1) after two fixes in `src/auth/keycloak.rs`: (1) the
      `keycloak` feature did not compile (`attrs_from_keycloak_claims(&claims)`
      borrowed after partial moves); (2) every token was refused
      `InvalidAlgorithm` because `Validation` listed RS256 and ES256
      together — it now validates the header's algorithm if it is on the
      allow-list. Auth lib tests 26/26 under the feature. Clippy (pedantic) is now
      clean on `auth.rs` and `auth/keycloak.rs` in both backends (older
      warnings cleared in a follow-up).

- [x] WPM-T74 (2026-10-05) **Employee directory.** *(traces to WPM-R39, WPM-D29)* From the SOTA scan
      (orangehrm `orangehrmCorporateDirectoryPlugin`). Pure
      `rules/directory.rs` (5 tests): `search` — every whitespace term must
      match name, title, department, location or manager name,
      case-insensitively; optional exact department; stable order by name
      then pid. `GET /api/directory?q=&department=&limit=&offset=`
      (`controllers/directory.rs`): workers *employed today*
      (`is_employed_on`) in the caller's organization scope, paged with
      `x-total-count`; **nothing sensitive** (no salary, dates, person
      ref), and a manager is named only if in the same readable set. UI
      `/directory` (debounced search, department picker, table linking to
      the worker), nav link, `employeeDirectory()` client, 6 strings in 13
      locales (CMS config regenerated). DB suite 44/44 (the new test pins
      the exclusion of a terminated worker and the absence of sensitive
      fields); clippy clean on the new files; svelte-check 0, vitest 63/63,
      Playwright 21/21, build green. The announcement feed half of the
      comparator's capability is not done (`.sota` scores it partial).

- [x] WPM-T75 (2026-10-05) **Emergency contacts and backups.** *(traces to WPM-R40, WPM-R41, WPM-D30, WPM-D31)* Each person
      provides both about themselves (HR can on their behalf, recorded as
      such). Migration `m20261005_000040_emergency_contacts_and_backups`.
      - **Emergency contacts** (`rules/emergency.rs`, 4 tests): name,
        relationship, a dialable phone (5–15 digits), optional alternate
        phone, email and note; ranked (1 = first to call), up to 5. **Third-
        party personal data**: only the worker and whoever may write their
        record (HR) can read or change them — a manager cannot — and audit
        entries name no contact detail. `GET|POST /api/workers/{pid}/
        emergency-contacts`, `PUT|DELETE /api/emergency-contacts/{pid}`.
      - **Backups** (`rules/cover.rs`, 6 tests): the colleague(s) who cover
        when the person is out sick or on leave — ranked, up to 3, optionally
        for a dated window; must be someone else, currently employed, in an
        organization the caller can read, not named twice. Visible to anyone
        who can see the worker. `GET|POST /api/workers/{pid}/backups`,
        `PUT|DELETE /api/backups/{pid}`, and `GET /api/workers/{pid}/cover?on=`
        — the best-ranked backup in window who is employed and **not on
        approved leave**; `covered_by` is null when nobody can (said plainly,
        not guessed).
      - **Privacy:** both are in the subject-access export (and backups
        naming the person); erasure deletes them; both tables join the
        retention sweep list (52). Also removed a duplicated dotted-line
        statement/key in the erasure.
      - **UI:** `EmergencyContacts` and `Backups` panels on `/me` and
        `/workers/{pid}` (the contacts panel renders nothing for anyone who
        may not see it), client functions, 21 strings in 13 locales.
      DB suite 46/46 (two new tests), clippy clean on the new files, lib 260,
      svelte-check 0, vitest 63/63, Playwright 22/22, build green. The
      directory's "covered by" for someone on leave landed as WPM-T76.

- [x] WPM-T76 (2026-10-05) **Directory shows who covers for someone on leave.** *(traces to WPM-R39, WPM-R41, WPM-D31)*
      Builds on WPM-T74/T75. A worker on **approved leave today** is listed as
      `away_today` — never the kind of leave or any reason, which can be health
      data — with `covered_by`: their best-ranked backup who is employed and
      not away themselves (`rules::cover::resolve`), or null when nobody can
      (the UI says "Nobody covering"). Only backups inside the caller's
      readable set are considered, so a cover is always someone the caller
      could find in the directory. UI: an "Away today" chip and "Covered
      by …" under the name; 3 strings in 13 locales. DB suite 46/46 (the
      directory test now covers away, covered, and not-away), clippy clean,
      svelte-check 0, vitest 63/63, Playwright 22/22, build green.

- [x] WPM-T77 (2026-10-05) **On-call rota.** *(traces to WPM-R42, WPM-D31)* Migration
      `m20261005_000041_oncall_rotas` (`rotas`, `rota_members`,
      `rota_overrides`). Not the shift day-view (`GET /api/shifts`, WPM-R6): a
      *rotation* — a named rota in one organization where, every
      `period_days` (1–31), the duty passes to the next member in order,
      counting from `starts_on`. Pure `rules/rota.rs` (8 tests): `assign`,
      `schedule`, `runs`, `load`, `validate_rota`.
      - **Swaps** (overrides): a worker on call for a date window regardless
        of the rotation; a later swap wins on shared days.
      - **Leave-aware:** a scheduled member on approved leave (or no longer
        employed) is **skipped** to the next available member in order and the
        stretch says so (`source`: `rotation` / `skipped` / `override`); if
        nobody can take a day it is unassigned — said plainly, never guessed.
      - **API:** `POST|GET /api/rotas`; `GET|PUT|DELETE /api/rotas/{pid}`
        (schedule as runs over `?from=&to=`, default 28 calendar days, at most 92;
        members in order; swaps; days-on-call per member; who is on call
        today); `GET /api/rotas/{pid}/on-call?on=`; `POST /api/rotas/{pid}/
        overrides`, `DELETE /api/rota-overrides/{pid}`;
        `GET /api/workers/{pid}/on-call` (a person's own stretches). Members
        must be employed workers of the rota's organization; rotas outside the
        caller's organizations do not exist to them; who may change a rota is
        the route-level policy's write gate, as for shifts.
      - **Privacy:** membership and swaps are in the subject-access export and
        removed on erasure; `rotas` joins the retention sweep list (53).
      - **UI:** `/rota` (pick a rota, on call now, the next four weeks as
        stretches with why, days-on-call, members, swaps, create form, retire),
        a "My on-call" panel on `/me`, nav link, client functions, 23 strings
        in 13 locales.
      DB suite 47/47 (rotation, swap, leave-skip, re-order, list, retire, window
      cap), clippy clean on the new files, lib 268, svelte-check 0, vitest
      63/63, Playwright 23/23, build green. **Not done:** swapping *requests*
      between people (a swap is recorded by whoever may write the rota), on-call
      pay or time-off-in-lieu, notifying the person coming on call, and showing
      "on call" in the directory.

- [x] WPM-T78 (2026-10-05) **Directory shows who is on call.** *(traces to WPM-R39, WPM-R42)* Builds on
      WPM-T74/T77. Each directory entry carries `on_call`: the names of the
      on-call rotas the worker is on call for **today**
      (`rotas::on_call_today` — the rotas in the caller's organizations, one
      day each, leave-skipping applied), so a person on call because they
      were skipped in for someone away shows too. The rota name is also
      searchable (`q=platform on-call`). UI: an "On call: <rota>" chip beside
      the name; reuses the existing "On call" string (no new translations).
      DB suite 47/47 (the directory test now covers on-call and not),
      clippy clean, lib 269, svelte-check 0, vitest 63/63, Playwright 23/23,
      build green.

- [x] WPM-T79 (2026-10-05) **Rota notifications.** *(traces to WPM-R42, WPM-D23)* Builds on WPM-T77. Two new
      in-app notification kinds (reference-only, WPM-D23 — the rota's name and
      dates, nothing about anyone's availability or leave): `rota_added` to
      each person *newly named* in a rota's membership (on creation, and when
      an update adds someone — re-ordering or removing tells nobody; pure
      `notify::rota_added_recipients`), and `on_call_swap` to the person a swap
      puts on call ("You are on call for <rota> from <date> to <date>").
      Fixed on the way: reading the old members inside the update transaction
      waited on a second pooled connection and returned 500 — they are read
      before it opens. DB suite 47/47 (the rota test checks both kinds), lib
      270. The *reminder* landed as WPM-T80; the inbox shows these with the
      existing generic body.

- [x] WPM-T80 (2026-10-05) **On-call reminders.** *(traces to WPM-R42)* Builds on WPM-T77/T79. Loco
      task `rota_reminders [days_ahead:0–14, default 1] [as_of:YYYY-MM-DD]`
      (`tasks/rota_reminders.rs`): tells each person whose on-call turn
      **starts** that day — on call then, and *not* the day before (a new
      turn, a swap beginning, a skip-in, or the rota's first day; pure
      `rota::turn_starts`, 3 tests) — "Your on-call turn for <rota> starts on
      <date>" (`on_call_reminder`, reference-only). **Idempotent**: a person
      already reminded for that rota and day is skipped, so a re-run or two
      overlapping schedules send nothing twice; someone carrying on is not
      reminded again. **Schedule it daily** in deployment — it sends nothing
      by itself. DB suite 48/48 (new test: one reminder to the right person,
      none to the other, none on re-run, none mid-turn), lib 272, clippy clean
      on the new files.

- [x] WPM-T81 (2026-10-05) **Rota swap requests.** *(traces to WPM-R42)* Builds on WPM-T77/T79.
      Migration `m20261005_000042_rota_swap_requests`. A person on call asks a
      colleague to take their on-call days in a window; the colleague accepts
      or declines, the requester can cancel while it is open (decided once —
      `rota::swap_can_move`). **On acceptance only the requester's *own*
      on-call stretches inside the window become overrides** for the colleague
      (`rota::stretches_for`) — a swap never moves anyone else's days, so a
      window wider than the requester's turn is fine. The requester must
      actually be on call in the window; the colleague must be an employed
      worker of the rota's organization; a duplicate open request is refused.
      Each side acts for themself (or HR on their behalf): a request is a
      write to the requester's record, a decision a write to the colleague's.
      `POST|GET /api/rotas/{pid}/swap-requests`, `POST /api/rota-swap-requests/
      {pid}/accept|decline|cancel`, `GET /api/workers/{pid}/swap-requests`
      (incoming / outgoing). Notifications `swap_requested` (to the colleague)
      and `swap_decided` (to the other party). Requests are in the
      subject-access export and erased with either person. UI: a request form
      and list on `/rota`; incoming (accept / decline) and outgoing (cancel)
      on the "My on-call" panel; 10 strings in 13 locales. DB suite 49/49 (new
      test: wrong-window and self refused, duplicate refused, accept moves one
      stretch and leaves the taker's own turn alone, decide-once, decline and
      cancel move nothing), clippy clean, lib 275, svelte-check 0, vitest
      63/63, Playwright 23/23, build green.

- [x] WPM-T82 (2026-10-05) **Announcement feed.** *(traces to WPM-R47)* From the SOTA scan (orangehrm
      Buzz). Migration `m20261005_000043_announcements`; pure
      `rules/announcements.rs` (3 tests): validation (title ≤ 200, body ≤ 5000,
      expiry not before publish), `status` (scheduled / live / expired — live
      from the publish day through the expiry day inclusive), `feed_order`
      (pinned first, then newest published, then newest created). **Plain
      text only** — the API stores a body verbatim and the UI shows it with
      line breaks, escaped, so a post can never carry markup. Everyone who can
      read an organization reads its *live* posts; **posting, editing,
      retiring and seeing scheduled or expired posts belong to the
      organization's `hr_admin` / `org_admin`** when auth is on (open when it
      is off, as elsewhere). `POST|GET /api/announcements` (`?organization=`,
      `include=all` for editors, paged with `x-total-count`),
      `GET|PUT|DELETE /api/announcements/{pid}`; `announcements` joins the
      retention sweep list (54). UI: `/announcements` (feed, editors' post form
      and retire, show scheduled and expired), a "Latest announcements" panel
      (3 posts) on the signed-in home, nav link, 16 strings in 13 locales. DB
      suite 50/50 (validation, ordering, hidden scheduled/expired, paging,
      edit, retire), clippy clean, lib 278, svelte-check 0, vitest 63/63,
      Playwright 24/24, build green. The extras
      (read receipts, department audiences, link attachments) landed as WPM-T86.
      **Not done:** comments or reactions, rich text, file uploads.

- [x] WPM-T83 (2026-10-05) **CEO dashboard.** *(traces to WPM-R48, WPM-D36)* `/ceo`: the whole picture on
      **one screen with no scrolling**, sized for an **iPad (9th gen), 2160 ×
      1620 device pixels = 1080 × 810 CSS pixels at 2×** (the first brief said
      iPad Pro 13", 2752 × 2064; corrected to the 9th gen). Everything is in
      `em` off a size that follows the viewport's short side, with a three-row
      grid sharing the height, so the same layout fits 1080 × 810 @2× and a
      literal 2160 × 1620 @1×. Ten tiles from existing views: headcount (with
      change vs a year ago), turnover, open vacancies (+ median time-to-fill),
      succession gaps, a six-month headcount line, skills adequately covered,
      span of control, top insights (rendered in the UI language from code +
      figures), who is on call now per rota, and the latest announcement. A
      figure that cannot be loaded shows "—", never 0; no new endpoint. The
      trend is **month-end headcount computed from hire and termination
      dates** via `/metrics?from=&to=` (no snapshot job needed). Charts follow
      the dataviz method: a single-series 2px line with a direct end label and
      no legend box, hairline grid, a 9px marker with a surface ring,
      hover/touch crosshair + tooltip, a visually-hidden data table, the
      reference palette's light and dark tokens, and status shown as icon +
      label (▲ Attention, ✓ No gaps), never colour alone. Pure
      `lib/ceo.ts` (`trendDates`, `delta` — never a % of zero, `paddedRange`,
      4 tests). Playwright checks both viewports with worst-case long text:
      the page and body do not scroll, every tile is inside the screen, **and
      no tile clips its own content** (tiles are `overflow: hidden`, so the
      page check alone would miss that). 8 strings in 13 locales. svelte-check
      0, vitest 67/67, Playwright 26/26, build green. **Not done:** the
      palette validator was not re-run (the reference palette's own values
      are used unchanged); drill-down from a tile; a time-range control; the
      app's own top bar is not shrunk on this screen.

- [x] WPM-T84 (2026-10-05) **CEO dashboard: ten tiles → six.** *(traces to WPM-R48)* By request. Kept:
      headcount (with change vs a year ago), turnover, open vacancies (+ median
      time-to-fill), succession gaps, the six-month headcount line, and the top
      insights (now up to four). **Dropped** from the screen: skills coverage,
      span of control, who is on call, and the latest announcement — with
      their four fetches (capability analysis, rotas, announcements) and the
      unused `ceo.skills` string; those views are still on their own pages.
      Two rows now (four KPI tiles, then trend + insights), so the figures,
      chart and text are larger; the chart's drawing box is taller so it fills
      its tile instead of letterboxing. Fixed on the way: the hidden data table
      under the chart was styled as the clipping element, but **a table
      ignores `overflow`**, so its rows stretched the page's scroll height by
      243 px — it now sits in a clipping wrapper (the fit test caught it).
      Both fit checks (1080 × 810 @2×, 2160 × 1620 @1×: no page scroll, every
      tile inside the screen, no tile clipping) pass with 5 long insights as
      worst case. svelte-check 0, vitest 67/67, Playwright 26/26, build green.

- [x] WPM-T85 (2026-10-05) **CEO dashboard follow-ups.** *(traces to WPM-R48, WPM-D36)* Builds on WPM-T83/T84.
      - **Drill-down:** every tile is a link to the page behind it (headcount,
        turnover, the trend and the insights → `/metrics`; vacancies →
        `/requisitions`; succession gaps → `/development`), locale-prefixed,
        with a visible focus ring.
      - **Period control** (30 calendar days · 90 calendar days · 12 months · year to date;
        default 12 months, the service's own default window): applies to
        turnover, leavers, median time-to-fill, the change in headcount and
        the insights; the trend (six months) and the current counts
        (vacancies, gaps) do not depend on it. It is in the URL (`?range=90d`)
        so a view can be shared; a stale or edited value falls back to the
        default; a late response for a period the user has clicked past is
        dropped. Pure `lib/ceo.ts` `RANGES`, `parseRange`, `rangeDates`
        (inclusive dates; "12 months" goes back to the same date last year,
        clamped to the month's end, as the service does). 6 strings in 13
        locales (`ceo.vs12` replaced by `ceo.vsStart`).
      - **Palette validator run** (it had been skipped): the series colour
        passes all checks in light (`#2a78d6` on `#fcfcfb`) and dark
        (`#3987e5` on `#1a1a19`) — one series, so the CVD checks are n/a. The
        text colours were checked for WCAG contrast: all ≥ 4.5:1 except the
        light-mode muted grey (3.5:1) used for axis labels and "—", which now
        use the secondary ink (7.7:1).
      - KPI tiles are top-aligned so the four figures share a baseline.
      Fit still holds at 1080 × 810 @2× and 2160 × 1620 @1× with the control
      bar; Playwright also checks the links, that the 12-month control is
      pressed by default, and that choosing 90 calendar days puts `range=90d` in the
      URL and reloads metrics with `from` = 89 calendar days back. svelte-check 0,
      vitest 68/68, Playwright 26/26, build green.

- [x] WPM-T86 (2026-10-05) **Announcement extras.** *(traces to WPM-R47, WPM-D35)* Builds on WPM-T82. Migration
      `m20261005_000044_announcement_extras` (`announcements.department`,
      `announcements.links`, `announcement_reads`).
      - **Department audience:** a post can be aimed at one department; only
        that department (case-insensitive) and the organization's editors see
        it. Enforced when auth is on, from the caller's *own* worker records
        (their `sub` is the id in `person:<id>`); when it is off, or to
        preview, the explicit `?department=` filter shows organization-wide
        posts plus that department's. Edit can re-aim (`department`) or widen it
        (`clear_department`). Pure `rules::announcements::audience_includes`.
      - **Link attachments:** up to three `{label, url}`; **https only** (no
        `http:`, `javascript:`, `data:`, protocol-relative or spaced
        addresses), label ≤ 100, address ≤ 500
        (`rules::announcements::validate_links`). The UI re-checks `https://`
        before rendering and opens links with `rel="noopener noreferrer"`.
        There is no file storage in the service, so this is links, not uploads.
      - **Read receipts:** `POST /api/announcements/{pid}/read` (the person, or
        HR on their behalf; idempotent; only for posts they can see — another
        department's is a 404) and `GET /api/workers/{pid}/announcement-reads`
        (their own). **Editors see only a count** (`read_count` on the feed),
        never who. Reads are in the subject-access export and deleted on
        erasure.
      - **UI:** department chip, link list, an "Unread" chip and "Mark as
        read" button for the reader, the read count for editors, and the
        department and three link fields in the post form; 7 strings in 13
        locales. DB suite 51/51 (links refused, department filter, edit,
        idempotent read, wrong-department read 404, count without identities),
        clippy clean on the changed files, lib 280, svelte-check 0, vitest
        68/68, Playwright 26/26, build green. **Not done:** an audience list
        for the count ("N of M"), per-person reminders for unread posts,
        comments or reactions, rich text, file uploads.

- [x] WPM-T87 (2026-10-06) **Skills gap analysis.** *(traces to WPM-R43, WPM-D32)* Builds on WPM-T20/T41/T51.
      Pure `rules/skill_gap.rs` (5 tests). A *need* has a level, an importance
      (`critical` 3 · `important` 2 · `useful` 1) and a source: **role** (the
      worker's current UK GDAD PCF role profile's requirements), **target**
      (the person's own skill target) or **aspiration** (their private skill
      aspirations). Needs merge per skill at the highest level and strongest
      importance with all sources kept, and are graded `met` / `below` /
      `undeclared`. **Priority = importance weight × levels short.**
      `undeclared` is *unknown*: no shortfall, no priority, ranked after real
      gaps — a prompt to assess, never a gap of some size.
      - `GET /api/workers/{pid}/skill-gaps` — one person, ranked. Aspirations
        are included **only when the caller may write the person's record
        (themself, or HR)** (`includes_aspirations` says so).
      - `GET /api/workforce-intelligence/skill-gaps?department=&limit=` — per
        skill over employed workers in the caller's organizations: needed by,
        met, below, undeclared, levels short, critical-below, score,
        departments; ranked by score then critical-below. **Counts only —
        nobody is named, and aspirations are never included** (tested).
      - UI: a "My skill gaps" panel on `/me` and `/workers/{pid}` (sources
        shown; unknown shown as "Not declared"), `/skill-gaps` (department
        filter, ranked table), nav link, 23 strings in 13 locales. DB suite
        52/52 (merge across sources, ranking, unknown, roll-up, no names, no
        aspirations), clippy clean, lib 285, svelte-check 0, vitest 68/68,
        Playwright 27/27, build green. **Not done:** ESCO-role requirements (only
        the PCF role profile gives requirements); gaps against a *next* role
        (promotion readiness); trends over time. Training time recommendations
        followed as WPM-T88.

- [x] WPM-T88 (2026-10-06) **Training time recommendations.** *(traces to WPM-R44, WPM-D33)* Builds on WPM-T87.
      Migration `m20261006_000045_training_time` (`skills.hours_per_level`,
      `skill_courses`); pure `rules/training.rs` (7 tests).
      - **What it recommends:** for each skill a person is **below**, in
        priority order — catalogue courses they have *not* completed, cheapest
        hours-per-level first until the gap is covered; for any levels the
        courses leave, the skill's own `hours_per_level` (or the service
        default, 30). Each recommendation says what it **rests on**: `courses`,
        `mixed` or `estimate`. Planning estimates, not promises.
      - **A skill the person has not declared gets no hours** — it is listed
        under `assess_first`: unknown needs assessing, not training.
      - **When:** items run one after another at a weekly pace, whole weeks
        each, from a start day (default today); `weekly_hours` 1–40, default 4
        scaled by the person's FTE (half-time → 2, at least 1).
      - `GET /api/workers/{pid}/training-plan?weekly_hours=&start=` (hours,
        weeks, per-item dates, total, finish date, `assess_first`).
        `GET /api/workforce-intelligence/training-demand?department=` — total
        hours, people with gaps, average per person, hours by skill (and how
        many people are on the *estimate* basis) and by department; hours and
        counts only, nobody named, no aspirations.
      - **Catalogue:** `GET|POST /api/skills/{pid}/courses` (ref, title, hours
        1–1000, levels added 1–4; a duplicate is refused),
        `DELETE /api/skill-courses/{pid}`, `PUT /api/skills/{pid}/training-hours`
        (1–500, null = default); `skill_courses` joins the retention sweep
        list (55).
      - **UI:** a "Training plan" section under "My skill gaps" (pace input,
        hours, basis chip, courses, dates, totals, assess-first), on
        `/skill-gaps` the workforce training time and a catalogue editor; 30
        strings in 13 locales. DB suite 53/53 (cheapest-first, mixed/estimate,
        completed course dropped, schedule dates, assess-first, bad pace
        refused, demand without names), clippy clean, lib 292, svelte-check 0,
        vitest 68/68, Playwright 27/27, build green. **Not done:** diminishing
        returns per level, course prerequisites or availability, cost, linking
        to the upstream course catalogue, booking a place, and the
        joiner/leaver work that followed (WPM-T89).

- [x] WPM-T89 (2026-10-06) **People joining and leaving the organisation.** *(traces to WPM-R45, WPM-R46, WPM-D34)*
      Migration `m20261006_000046_movements` (`movements`, `movement_items`,
      `handover_actions`); pure `rules/movements.rs` (5 tests).
      - **Records:** `POST /api/workers/{pid}/movements` opens a *joiner* (start
        day, default the hire date) or *leaver* (last day required; a reason:
        resignation, redundancy, retirement, end of contract, dismissal, other;
        the person must still be employed). At most one open record of each
        kind per person. Written by whoever may write the worker's record
        (the person, or HR).
      - **Dated checklists:** built from a standard template with each item
        dated relative to the effective day — a joiner's (−7 contract and
        right-to-work, −5 equipment, −2 accounts, 0 welcome and buddy, +5
        first-week check-in, +30 review) and a leaver's (−28 notice, −14
        handover plan, −7 knowledge transfer, −3 exit interview, 0 equipment,
        access and reassignment, +5 final pay). Each item is `done`, `skipped`
        (with a reason), `overdue`, `due_today` or `upcoming`; the list shows
        progress and the overdue count. People items go to the manager; any item
        can be assigned, added, reopened. `GET /api/movements?kind=&status=`,
        `GET /api/movements/{pid}`, `…/items`, `movement-items/{pid}/done|skip|
        reopen|assign`, `…/complete|cancel`.
      - **Last-day handover** (leavers): `GET /api/movements/{pid}/handover`
        lists everything they still hold as of the last day — **ownerships**
        (direct reports, dotted-line reports, groups they lead, their on-call
        rota seat, mentorships they give), **bookings** (future shifts, on-call
        swaps, being named as someone's backup), **tasks** (checklist items
        assigned to them on others' records) and **access** (their organization
        roles). `POST …/handover` reassigns or closes one item (a direct report
        *needs* a new manager — the cycle check applies; access can only be
        **revoked**, ended on the last day; the new holder must be an employed
        worker of the same organization); `POST …/handover/all` hands
        everything handable to one successor and revokes access, reporting
        anything that could not move rather than skipping it silently.
      - **Audit trail:** each action is one transaction — the change, a
        `handover_actions` row (kind, thing, from, to, action, note, who, when),
        an audit entry and a `handover_received` notification to the new
        holder; `GET …/handover/actions` lists them oldest first.
      - **Completion:** a record cannot be completed while checklist items are
        open or a leaver still holds anything — the 422 names what is left; a
        completed record takes no more changes.
      - **Privacy:** records and handover actions are in the subject-access
        export; erasure scrubs notes and unassigns the person's tasks but keeps
        the audit rows.
      - **UI:** `/movements` (leavers and joiners with progress and an overdue
        chip, start form) and `/movements/{pid}` (checklist with icon + label
        states, skip with a reason, add items; the handover table with
        per-item reassign / close / revoke, hand-everything, the audit trail,
        complete and cancel); nav link; 57 strings in 13 locales. DB suite
        54/54 (a full leaver journey: dated checklist, validations, twelve held
        items, refusals, one-by-one and bulk handover, trail, completion
        gating), clippy clean, lib 297, svelte-check 0, vitest 68/68,
        Playwright 28/28, build green. **Not done / not tested:** the group-lead handover is
        implemented but **not covered by the DB test** (no group is set up in
        it); requisition and appraisal ownership are not in the inventory (only
        what the model holds today); handover *on the last day automatically* (it is
        done by a person; a scheduled reminder would be a follow-up); a leaver's
        pending leave approvals; returning to work.

- [x] WPM-T90 (2026-10-06) **Whole-repo lint pass.** `cargo fmt`,
      `cargo clippy --all-targets -- -D warnings` (default and `--features
      keycloak`) and `pnpm lint` are clean across the repository; before, only
      new files had been kept clean. Mechanical: formatting (53 files), twelve
      `assert!(….is_empty())` test assertions, a wildcard import in
      `auth/paseto.rs`, and one justified `#[allow(clippy::too_many_lines)]`
      (`controllers/directory.rs`). Full suites re-run afterwards: 297 unit, 54
      request, the enforcement test, 68 vitest, 28 Playwright, build green.

- [x] WPM-T91 (2026-10-06) **Sitemap generator.** *(traces to WPM-R50)* A
      generated `/sitemap.xml` and `/robots.txt` for the front-end. Pure
      `src/lib/sitemap.ts` (unit-tested) + two `+server.ts` routes (no locale
      redirect: files with an extension are exempt). Every **public** page —
      `/`, `/tour`, `/signin` — in every locale (17 × 3 = 51 URLs), each with
      `xhtml:link rel="alternate"` for its sibling locales and `x-default` →
      `en-001`; the `hreflang` of a `<language>-001` locale is its bare language
      (search engines do not accept the UN numeric region `001`), a regional one is
      `en-GB`/`de-DE`/`es-ES`. XML-escaped; the aliases (`/en/…`, redirects) and
      every signed-in page are absent by construction — the public page list is
      **shared with the sign-in gate** (`src/lib/publicPages.ts`) and a test
      pins every indexable page as public. `/robots.txt` names the sitemap and
      disallows `/api/`, `/admin`, `/*/admin`, `/signout`. Optional
      `WORKFORCE_PLANNING_MANAGEMENT_PUBLIC_URL` (server-side) overrides the origin behind a proxy.
      vitest 74 (6 new: URL count and uniqueness, the gate pin, hreflang mapping,
      alternates and `x-default`, XML validity and escaping, robots), Playwright
      29 (the new spec fetches both files), svelte-check 0, prettier clean, build
      green; the rendered file was also parsed with a real XML parser (51 URLs,
      18 alternates each). **Not done:** `<lastmod>` (the public pages are static
      content with no modification date); submitting the sitemap to a search
      console; a static `sitemap.xml` for a static host (it is generated per
      request by the server); `noindex` on signed-in pages (they redirect to
      sign-in).

- [x] WPM-T92 (2026-10-06) **Public-sector national pay scale.**
      *(traces to WPM-R51, WPM-D38; research and the full table are in
      [pay-scales.md](pay-scales.md))* Researched against the government's published
      pay letter (Annex 1, read from the circular itself): from
      1 April 2026, +3.3%, **three steps with years-to-progression for bands 5–9,
      two for bands 3–4, a single rate for band 2, band 1 closed**, plus the
      sleeping-in and on-call allowances. This differs from the structure the
      pay-calculator sites show, so the circular alone is the source. Pure
      `rules/pay_scale.rs` (the transcribed scale; `locate`, `progression`; 5 unit
      tests incl. well-formedness of every band, each position, the boundaries and
      the progression months), `controllers/pay_scales.rs` (`GET /api/pay-scales`,
      `/{id}`, `/{id}/position`), 3 OpenAPI entries, 1 request test (the served
      scale, each position, progression, 8 refusals, 404s). UI: client functions
      (path-map test), types, `/pay-scales` (table, allowances, lookup form), nav
      link, strings in all 12 `-001` locales (AI-written, unreviewed). **Stateless
      by design (WPM-D38):** no table, no worker field, so no masking, export or
      erasure wiring. Verified: 302 unit, 55 request, clippy `-D warnings` and
      `fmt` clean, vitest 74, Playwright 30 (twice), svelte-check 0, build,
      prettier. **Not done:** a worker's band and step with a progression date and
      reminder (would store a pay position per person — a separate decision);
      linking roles to bands; England/Scotland/N. Ireland scales; bank-worker and
      hourly rates; applying the on-call allowance to the rota; **the page was not
      looked at in a browser** (only the stubbed Playwright spec).

- [x] WPM-T93 (2026-10-06) **Google technical job levels (L3–L11).**
      *(traces to WPM-R52, WPM-D39; [job-levels.md](job-levels.md))* From the
      summary the maintainer pasted — a **secondary, unofficial** source, said so in
      the payload and the page. Pure `rules/job_levels.rs` (the ladder: code, title,
      summary, typical experience and management equivalent; `level` lookup by
      `L5`/`l5`/`5`, `next_above`; 2 unit tests incl. every level present once,
      codes matching numbers, and the fields the source omits left `None`),
      `controllers/job_levels.rs` (`GET /api/job-levels`, `/{id}`,
      `/{id}/levels/{code}`), 3 OpenAPI entries, 1 request test (the ladder,
      nulls for unstated fields, no pay on any level, top has no next level,
      4 × 404). UI: client functions (path-map test), types, `/job-levels`,
      nav link, strings in the 12 `-001` locales (AI-written, unreviewed).
      **No pay and no stored data (WPM-D39).** Verified: 304 unit, 56 request,
      clippy `-D warnings` and `fmt` clean, vitest 74, Playwright 31 (the first run
      after a build hit the known preview-server race with 3 failures; the re-run
      was 31/31), svelte-check 0, build, prettier. **Not done:** assigning a level to
      a worker or role; mapping role profiles or the UK capability framework to
      levels; other tracks and companies; an official source; the page was not
      looked at in a browser.

- [x] WPM-T94 (2026-10-06) **Assign a job level to a worker or a role; link a level
      to a pay band on a role.** *(traces to WPM-R53, WPM-D40;
      [job-levels.md](job-levels.md))* Builds on WPM-T92–T93. Migration 47
      (`worker_job_levels`; `job_level_framework`/`job_level`/`pay_scale_id`/`pay_band`
      on `role_profiles`, with a CHECK that each pair travels together). Pure
      `rules/grade.rs` (`resolve_level`, `resolve_band`, `validate_effective_on`; 3
      unit tests), `controllers/grades.rs` (`/api/workers/{pid}/job-level`,
      `/api/role-profiles/{pid}/grade`: GET/PUT/DELETE each), OpenAPI. **Worker level:
      person and HR only; the audit entry names no level; exported and erased with the
      person** (a statement appended at the end of the erasure list, `job_levels_deleted`
      added to the audit snapshot). **Role grade:** a level and/or a pay band, validated
      against the reference ladders; PUT replaces; the link is the editor's
      statement — **no level↔band equivalence is shipped or derived**, because no source
      gives one. UI: `JobLevel` panel on `/me` and the worker page (hidden when 403),
      `RoleGrade` panel on `/roles`, client functions (path-map test), strings in the 12
      `-001` locales (AI-written, unreviewed). Verified: 307 unit, 58 request (2 new: the
      worker's level end to end incl. validation, audit without the level, export and
      erasure by a direct row count; a role's level→band link, PUT-replaces, DELETE, 404),
      enforcement test, clippy `-D warnings` and fmt clean, svelte-check 0, vitest 74,
      Playwright 33 (twice; 2 new), build, prettier. **Not done:** level history and
      promotion dates (deliberate, D40); a headcount-by-level roll-up (a count of one
      would name someone); a level or band on a requisition; the page was not looked
      at in a browser; the manager-cannot-read rule is by default policy and was not
      exercised under enforcement.

- [x] WPM-T95 (2026-10-06) **Visual review of the new pages.** *(hygiene; traces to
      WPM-T92–T94)* The pay-scales, job-levels, roles-grade and `/me` job-level views
      had only been checked through stubbed specs. Screenshotted each in light and dark
      at 1080×810, 1080×810 (iPad 9th gen at 2×) and 390×844, against a stubbed API, and
      read them. **Defects found and fixed:** band `8a` rendered `8A` (a global
      upper-casing `th` style); whole-pound pay as `£26,300.00` where the circular prints
      `£26,300` (new `moneyWhole`); form labels run together; the job-levels table
      unreadable on a phone (words broken mid-word; now an `overflow-x` box); the level
      select overflowing the Grade panel on a phone. Measured: no page scrolls sideways in
      any of the 24 page/size/theme combinations. **Also found:** another project's preview
      server on port 4173 made the first screenshots show an unrelated site, because
      Playwright reuses whatever listens there — added `PW_PORT`, and the sitemap spec no
      longer hard-codes the origin. Re-verified: svelte-check 0, vitest 74, Playwright 33
      (on `PW_PORT=4181`), prettier. **Not done / seen but left:** the older `/roles`
      requirement tables break header words on a phone ("SKI LL"); the **dark** theme was
      checked, the other themes were not; the CMS `/admin/` flow still needs a
      GitHub login and was not opened.

- [x] WPM-T96 (2026-10-06) **A worker's pay band and step, eligibility date and reminder.**
      *(traces to WPM-R54, WPM-D41; [pay-scales.md](pay-scales.md))* Builds on WPM-T92.
      Migration 48 (`worker_pay_positions`). Pure `rules/pay_position.rs` (`validate`,
      `validate_step_since`, `eligible_on` = `step_since` + the step's whole years with a leap-day
      clamp, `standing` at_top/due/not_yet with `days_remaining`, `annual_minor`; 5 unit tests),
      `controllers/pay_positions.rs` (`/api/workers/{pid}/pay-position` GET/PUT/DELETE), OpenAPI,
      the loco task `pay_progression_reminders [days_ahead:0–90] [as_of]` (idempotent per
      eligibility date; employed-on-the-date only), notification kind `pay_step_due` (closed list
      updated). **The worker and HR only; audit and reminder name no band, step or amount;
      exported and erased with the person** (statement appended, `pay_positions_deleted` in the
      audit snapshot). UI: `PayPosition` panel on `/me` and the worker page (hidden when 403),
      client functions (path-map test), strings in the 12 `-001` locales (AI-written,
      unreviewed). Also added the missing **hidden-on-403 spec** for the job-level and
      pay-position panels. Verified: 312 unit, 60 request (2 new: validation, dates, top step,
      audit without the position, export, clear/404, erasure by row count; reminders window,
      idempotence, no pay in the message), enforcement test, clippy `-D warnings` and fmt clean,
      svelte-check 0, vitest 74, Playwright 35 (twice, `PW_PORT`), build, prettier; the panel was
      screenshotted on desktop (light) and phone (dark) and read. **Not done:** telling HR or a
      manager (deliberate, D41); a team "who is due" view (a count of one names someone);
      position history; comparing the position with the salary field (deliberate); the
      `pay_progression_reminders` task is **not scheduled** — the operator must run it daily;
      manager-cannot-read was not exercised under enforcement.

- [x] WPM-T101 (2026-10-07) **Locales information brought up to date across `spec/`.** *(docs only;
      traces to WPM-R50, WPM-D37, WPM-D43, WPM-D44)* Audited every `spec/` file that mentions locales
      against the code. **Stale and fixed:** `spec/index.md` said 16 locales (17), `design.md` said
      "13-locale i18n" (17). **Added** to the locales spec: a table of the 17 locales (picker label,
      kind, what each holds — 13 languages at `-001` with all **541** keys, 4 regional of which only
      `en-gb` has overrides, 5, and `de-de`, `en-us`, `es-es` are empty and fall back), a note that
      there is no `cy-gb`, the picker-label rule, and an "Adding a locale" checklist; **glossary** terms
      (content locale, `-001` locale, regional locale, locale address); `architecture.md` (one address,
      bare `/` by browser language); `testing.md` (the directory-name check). Counts were computed from
      `content/locales/`, not copied. **Not changed:** the generic "book side" guidance in the locales spec
      (peer ids, slugs, `locales/<code>/` for a book repo) describes a different repository and was
      left as written.

- [x] WPM-T100 (2026-10-07) **No more `/<language>/` forwarding.** *(traces to WPM-R50, WPM-D44;
      amends WPM-D37; [locales](locales-for-global-sharing-with-svelte/index.md))* The request read
      "remove route forwarding `/<language>-001/` to `/<language>/`", but the app only ever
      forwarded the **other way**: a bare `/en/…` 301-redirected to `/en-001/…` (the alias asked for on
      2026-10-04). **Interpreted as removing that alias forwarding**, in line with the rule that no
      bare language is a directory; a one-commit revert restores it if the opposite was meant.
      Now only a full content code (`/en-001/…`, `/en-gb/…`) is a locale prefix: `splitLocale` has no
      `alias` result, the 301 block is gone from `hooks.server.ts`, and `/cy/workers` is an ordinary
      unprefixed path — sent under the visitor's own locale (`/en-001/cy/workers`, an unknown page)
      like any other. A bare language still **matches a tag** (cookie, `Accept-Language`,
      `navigator.language`): `LOCALE_ALIASES` was renamed `LANGUAGE_LOCALE` so it no longer reads as a
      URL alias. Comments and the locales spec, README, requirements, testing, UI spec and agent guide
      updated. Verified: svelte-check 0, vitest 80 (the split tests now pin `/cy/workers/abc` →
      no locale), the e2e spec replaced by one proving `/cy/workers` is **not** forwarded to
      `/cy-001/` while `/cy-001/workers` still is, prettier, build. **Not done / seen:** old bookmarks
      to `/en/…` now land on a 404 page under the visitor's locale rather than redirecting; the
      machine was under heavy load from other projects while testing, so the Playwright result was
      taken with two workers (see below).

- [x] WPM-T99 (2026-10-07) **Locale directories are `<language>-<region>`.** *(traces to WPM-R50;
      [locales](locales-for-global-sharing-with-svelte/index.md))* Asked to delete two-letter locale
      directories such as `locales/en/`: **there were none** — all 17 directories under
      `content/locales/` were already `<language>-<region>` (`en-001`, `en-gb`, …), and no other
      locale directory exists in the repo (the only two-letter directory is the `/me` route), so
      nothing was deleted. Added the rule to the locales spec (a "Locale directory names" section:
      lower-case ISO 639 language + ISO 3166-1 alpha-2 country *or* UN `001`; a bare language is only a
      URL alias, a tag, or a row in `locales.tsv`) and to `AGENTS/localization.md`, and corrected the
      spec's "locale code priority order" from bare codes (with `sp`, a slip for Spanish) to
      `en-001`, `cy-001`, `zh-001`, `es-001`, `ar-001`. Enforced by 3 vitest tests (every directory
      matches the shape; the directories are exactly the served `LOCALES`; the shape rejects `en`,
      `en_GB`, `EN-GB`, `en-1`, `en-gbr`) — **mutation-checked**: a stray `content/locales/en/`
      fails them. vitest 80. **Not done:** `locales.tsv` still lists bare languages by design (it is a
      language table, not a directory list).

- [x] WPM-T98 (2026-10-07) **A bare `/` follows the browser's language.** *(traces to WPM-R50,
      WPM-D43; [locales](locales-for-global-sharing-with-svelte/index.md))* Reads
      `navigator.languages` (else `navigator.language`) and redirects to the matching locale
      route: pure `localeFromNavigator` in `src/lib/locales.ts` (underscore tags accepted; an
      exact regional locale beats the language's `-001`; the first served tag in preference
      order wins; **`null` when none is served**, so the caller picks the fallback). The
      example in the request, `cy_GB`, gives **`/cy-001/`** — there is no `cy-gb` locale — and
      `en_GB` gives `/en-gb/`, `de-DE` `/de-de/`. Wiring: `hooks.server.ts` no longer redirects
      a bare `/` that has **no remembered-locale cookie** (a remembered choice still wins and
      is redirected server-side, as before) and instead puts a `<noscript>` meta refresh to the
      `Accept-Language` pick in the page; `routes/+layout.server.ts` passes that pick as
      `fallbackLocale`; `routes/+layout.ts` redirects (307) before the page renders. **Every other
      unprefixed path keeps the server rule** (`/signin` → `Accept-Language`) — a deliberate
      boundary. Verified: vitest 77 (3 new: regional vs language match, preference order, `null`
      for unserved), Playwright 45 (8 new: four browser languages incl. `cy-GB`, the unserved
      fallback, remembered cookie beating the browser, `/signin` unchanged, the no-JS refresh, and
      **a spec that makes `navigator` and `Accept-Language` disagree** — mutation-checked: with the
      client redirect reduced to the server's pick it fails, landing on `/fr-001`), svelte-check 0,
      prettier, build. **Not done:** other unprefixed paths do not consult the browser (a deep link
      such as `/workers` still uses `Accept-Language`); `navigator.language` is not re-read after the
      first visit (the cookie then holds the choice, so a later change of browser language is
      ignored until the cookie expires or the picker is used); no `cy-gb` content locale exists.

- [x] WPM-T97 (2026-10-07) **Employee expense claims.** *(traces to WPM-R55, WPM-D42;
      [expense-claims.md](expense-claims.md))* Delivers the one table-stakes gap from the SOTA
      scan (`frappe/hrms` `expense_claim`, `orangehrm` `orangehrmClaimPlugin`, `odoo`
      `hr_expense`), deferred 2026-10-05. Migration 49 (`expense_claims`, `expense_items`).
      Pure `rules/expenses.rs` (the lifecycle, item validation, checked totals, duplicate flags,
      and `may_view`/`may_edit`/`may_decide`; 5 unit tests), `controllers/expenses.rs` (12 routes:
      claims, items, submit/withdraw/cancel, approve/reject/reimburse, and the decision queue),
      OpenAPI, notification kinds `expense_submitted` and `expense_decided` (reference-only).
      **The claimant never decides their own claim, even as HR; the queue omits their own;
      a stranger gets a 404.** Audit entries and notifications carry no amount, title or
      description. Privacy: `expense_claims` on the retention list (56 tables); in the
      subject-access export; **erasure cancels draft/submitted claims, keeps the amounts of
      approved/reimbursed ones, and scrubs every free-text field.** UI: `ExpenseClaimView`
      (actions from the service's `can` flags), `ExpenseClaims` panel on `/me` and the worker
      page (hidden on 403), `/expenses` decision queue, nav link, client functions (path-map
      test), strings in the 12 `-001` locales (AI-written, unreviewed). Verified: 317 unit; 62
      request (2 new: draft → submitted → approved → reimbursed with validation, duplicates
      flagged, notifications and audit free of amounts, a rejection path and a cancelled draft;
      export, and erasure checked by row); a **new enforcement binary**
      (`tests/enforcement_expenses.rs`) for who may see, write and decide — **mutation-checked:
      with the not-the-claimant rule removed it fails at "HR cannot approve their own claim"**;
      the original enforcement test; clippy `-D warnings` and fmt clean; svelte-check 0, vitest
      74, Playwright 37 (twice, `PW_PORT`), build, prettier. The screens were screenshotted (light
      and dark, desktop and phone) and read: moved Amount beside Date so the key figure shows on
      a phone, separated the new-claim form, stopped words wrapping mid-word. **Found by the
      specs:** the queue stayed "open" on a claim after the filter changed (now reset), and
      "Add item" cleared fields after the request returned, wiping what was typed for the next
      item (now cleared at submit, restored on failure). **Not done:** payroll integration
      (reimbursed is a date, not a payslip line); receipts as files; mileage and per-diem rates;
      category limits or budgets; multi-level approval or delegation; a team spend view;
      the manager path under the real `hr_admin`-less default policy was tested with an open
      blanket policy, so the **deployment's own policy** still decides who may reach these
      routes at all.

- [x] WPM-T102 (2026-10-09) **The pay scale is generic.** *(traces to WPM-R51, WPM-R54,
      WPM-D38; [pay-scales.md](pay-scales.md))* Builds on WPM-T92 and WPM-T96. The pay
      scale no longer names a specific health service, government or nation. The scale is
      `rules::pay_scale::national_2026_27`: id `national-2026-27`, name "Public-sector pay
      scale 2026/27", framework `banded-pay`, nation `national`, source "Government pay
      circular for 2026/27, Annex 1", and the on-call allowances lose the place name.
      **Figures, bands, steps, allowances and behaviour are unchanged.** Migration 50
      (`m20261009_000050_generic_pay_scale_id`) moves every stored scale id in
      `worker_pay_positions` and `role_profiles` to the new id. That is safe because the
      service knew only one scale and validated every stored id against it. Its `down` is a
      no-op. The spec, glossary, index, requirements, testing notes, `llms.txt`/`llms.json`,
      NEWS and the three changelogs are reworded to match, and the earlier WPM-T92 and
      WPM-T95 entries are redacted. Verified in a scratch workspace with the real sibling
      crates: 317 unit tests; 62 request tests against PostgreSQL 18 (Podman), including
      pay scales, pay positions and grades with the new id, and migration 50 applied; clippy
      `--all-targets -D warnings` and fmt clean; svelte-check 0, vitest 80, Playwright 45
      (`PW_PORT=4187`); prettier clean on `src`. The migration's update SQL was run by hand
      on a real schema and moved an old-id pay position to the new id, keeping its band and
      step. **Not tested:** migration 50 on a database that already holds old-id rows (the
      suite's database starts empty), and the `role_profiles` update with a matching row.
      The enforcement and Keycloak suites were not run (no auth code changed).
      **Trade-off:** the source no longer names its circular, so a reader cannot trace the
      figures to a document from the spec alone.

- [x] WPM-T119 (2026-10-09) **Every duration in days says "calendar days".** *(traces to
      [calendar-days-or-business-days](calendar-days-or-business-days/index.md))* Every count
      of days in the service is a difference of dates, including leave spans and leave
      balances, so every one is **calendar days**; none is business days. Relabelled:
      - the spec, READMEs, INSTALL and changelogs;
      - API messages: the leave span cap, the leave balance refusal, the rota and swap window
        caps, the time-to-fill insight and its threshold note, the metrics derivation, two
        OpenAPI summaries, the pay reminder task's help and error, and the "30-calendar-day
        review held" joiner checklist item;
      - UI strings in the 13 `-001` locales (`pr.horizon`, `common.days`, `metrics.days`,
        the time-to-fill insight, the CEO period buttons, the pay step eligibility line),
        AI-written and unreviewed;
      - code comments that state a duration.

      Verified: 317 unit tests; 62 request tests (PostgreSQL 18, Podman); clippy
      `--all-targets -D warnings` and fmt clean; svelte-check 0, vitest 80, Playwright 45
      (`PW_PORT=4188`), including the CEO dashboard fit-on-one-screen specs with the longer
      period buttons; prettier clean on `src`. **Not done:** no screenshot was taken of the
      longer labels (the fit specs passed, but nobody looked at the screens); the
      translations are not reviewed by native speakers; API field names such as
      `horizon_days`, `days_ahead` and `days` are unchanged (the rule covers new identifiers
      only). **Finding:** leave entitlements and balances count calendar days, weekends
      included, where employers usually count working days. That is now visible in every
      label. Counting business days would be a behaviour change and is not made here.

## Phase 12 — delivery capacity and oversight readiness (proposed WPM-R56–R70, WPM-D45–D50)

Proposed 2026-10-09, not started. The plan, the proposed requirements and the
decisions are in [plan.md](plan.md); they move into a topic file at WPM-T103.
Generic by design: levels, criteria and measures are configuration, and no real
organization, government, board or oversight framework appears in code, seed
data or tests (WPM-D48).

- [ ] WPM-T103 **Spec round.** *(traces to WPM-R56–R70, WPM-D45–D50)* Move the
      requirements and decisions from [plan.md](plan.md) into
      `delivery-capacity-and-oversight.md`; settle the three open questions in
      plan.md section 6; update [domain-model.md](domain-model.md) (the tables in
      plan.md section 4), [auth.md](auth.md) (the HR-only key-person list, the
      `post_fundings` reads, a read-only partner role), [audit.md](audit.md),
      [regulatory.md](regulatory.md) (`post_fundings`), [glossary.md](glossary.md)
      (skill pool, operations reservation, constraint pool, single point of
      failure, contingent share, funding horizon, oversight level, exit
      criterion, sustain rule), [index.md](index.md), `llms.txt`, and the next
      free ids in `AGENTS/spec-driven-delivery.md`. No code.
- [x] WPM-T104 (2026-10-11) **Pure core: pool supply and capacity.** *(traces to WPM-R56, WPM-R59, WPM-D45, WPM-D46)*
      `rules/capacity.rs`: pool membership by role profile or skill at a minimum; supply as FTE weighted by
      the days employed and not on approved leave, less the operations reservation, in whole hundredths of an
      FTE; the pool × month grid with partner rows; four results (`fits`, `fits_with_partners`, `over`,
      `unknown`); the constraint pool. An unanswered partner makes a short month `unknown`, never `over`.
      Verified by unit tests at each boundary (a pool with no members, an exactly-met demand and one
      hundredth over, a hire part-way through a month, overlapping leave ranges, a partner silent in one
      month, a tie for the constraint pool). Described in [delivery-capacity.md](delivery-capacity.md).
- [x] WPM-T105 (2026-10-11) **Pure core: start check and work-in-progress limit.** *(traces to WPM-R60, WPM-D50)*
      In the same module: failing lines and by how much, the earliest delay in months at which every line is
      known to fit, and the active-programme limit on the constraint pool (the candidate counted once). A
      delay that pushes a line outside the horizon, or into a month that cannot be said, is not a fit.
      Unit tests include a programme that can never fit and a shift past the horizon. **Limit:** proposed
      claims of other programmes are not counted against the one being checked.
- [x] WPM-T106 (2026-10-11) **Skill pools, programme demand, partner commitments.** *(traces to WPM-R56–R58)*
      Migration `000052` (six tables: pools, members, demand, commitments, the work-in-progress limit, start
      decisions; none holds personal data), entities, `controllers/capacity.rs`, nineteen operations in the
      OpenAPI document. Programme by `thing:` URN, partner by `organization:` URN, a first-of-month, a bounded
      positive FTE; a claim can be set `proposed` or `closed` but only becomes `active` through a start
      decision; every write audited; pools, members, demand and commitments soft-deleted. Request tests for
      validation, wrong-kind URNs, duplicates, upsert and soft delete. **Not as the task said:** "planner
      role" is not enforced distinctly, because the policy has no such role; writes are HR writes.
      **Decision to confirm:** a programme is a `thing:` URN because the entity-reference crate has no
      programme type.
- [x] WPM-T107 (2026-10-11) **Capacity view and start check endpoints.** *(traces to WPM-R59, WPM-R60)*
      `GET /api/capacity` (pool × month, horizon, partners shown as unknown where silent, constraint pool,
      derivation text), `POST /api/capacity/start-check` (stores nothing; optional what-if lines) and
      `POST /api/capacity/start-decisions` (proceed or defer, a required reason, the check re-run on the
      server, proceed makes the claims active; the audit entry omits the reason). Verified by a request test
      on a synthetic seed: three full-time and one half-time worker, one on approved leave for a month,
      another with only a *requested* leave (not counted), one pool over-committed in one month, a partner
      silent in another, a failing check with the earliest fit, the limit exceeded, and a deferral then a
      proceed. **Mutation-checked** twice (treating an unanswered partner as zero, and counting unapproved
      leave): each fails the test. Full suites: 353 unit and 66 request tests, clippy and fmt clean.
      **Not verified:** any user interface (none exists), enforcement tests for these routes with sign-in on,
      and behaviour against a large organization (the view loads an organization's workers in memory).
- [x] WPM-T108 (2026-10-11) **Pure core and endpoint: key-person risk.** *(WPM-R61, WPM-D47)* Pure
      `rules::key_person` (`assess`, `bar`, four statuses) and `controllers/key_person.rs`. For each skill marked `critical` on a
      live role profile: **holders** are employed people in the caller's scope whose declared proficiency meets the **highest**
      critical minimum for that skill; **backups** are distinct, current (not ended) named backups who also hold it;
      **ready successors** are distinct people ranked `ready_now` on a live succession plan whose incumbent is a holder. One holder
      with neither is a `single_point_of_failure`; no holder is `no_holder` (a gap, not a single point); two or more is `shared`.
      `GET /api/workforce-intelligence/key-person` (any signed-in caller, counts only, per skill and per department) and
      `GET /api/workforce-intelligence/key-person/named` (the sole holder of each single point of failure by worker number; HR only;
      every read audited). Unit tests (six), a request test on a seeded team (a backup below the bar does not cover, a ready-in-two-years
      successor does not cover, a ready-now one does, a second holder shares it) and enforcement assertions (manager and neighbour read the
      counts and get 403 on the named list; the worker gets 403; HR reads it). **Mutation-checked** (successors ignored; backups ignored;
      bar the lowest; shared read as a single point; unqualified backup counted; any readiness counted; named route open), each failing a
      test. **Not done / limits:** no floor is applied to the counts, because one holder is the thing the register exists to show, so a
      department with one holder reveals that someone holds it (no name; the department can be small); "pool" is the department until
      plans define pools; skill levels are the declared ones, not assessed; no user interface; the successor need not hold the skill.
- [x] WPM-T109 (2026-10-11) **Contingent share and funding horizon.** *(WPM-R62)* The post funding table (WPM-T161), and
      `GET /api/workforce-intelligence/contingent`: contractor and fixed-term share of FTE, each apart, the twelve-month funding
      horizon (people and FTE per month, plus funding already ended), and the **trend** of the share from the snapshots split by
      basis (WPM-T139): `ok`, or `insufficient_history` with no points when fewer than three usable dates span under 60 calendar
      days (WPM-D27). A date counts only if every row on it has the split (an older row is unknown, never a zero) and at least 10
      people were employed. HR only and audited. The floor is the equality-monitoring default of 10; the department breakdown shows
      only when every department reaches it, a month of one to nine people is withheld, and no total is given. Export and erasure
      with the worker were done in WPM-T161. **Retention:** `post_fundings` is not soft-deleted (clearing it, or erasing the worker,
      deletes the row), so there is no deleted state for the sweep to hold; the retention schedule says so, and says the snapshot
      counts are kept. Unit tests for the share, the horizon and the trend, request tests, and an HR-only assertion in the
      conversion enforcement binary; **mutation-checked** (floor ignored for months, for departments and for the trend; route open
      to all; unsplit read as zero; span ignored; fixed-term counted as contractor), each failing a test. **Not done:** the "pool"
      is the department until plans define pools; a user interface (WPM-T143). The split is not added to the per-department rows of
      `headcount-history`, because a department of a few people would reveal who is contingent.
      Original scope: Migration
      for `post_fundings` (kind, end date; no money). Contingent share per pool
      from `employment_type` `contractor` and `fixed_term` (shown separately), with
      trend from headcount snapshots split by basis (WPM-T139)
      (`insufficient_history` when too short, as WPM-D27). Funding horizon per
      pool per month. Retention list, subject access export and erasure wiring,
      each checked by a request test.
- [x] WPM-T110 (2026-10-11) **Conversion lever in workforce plans.** *(WPM-R63)* The forecast offers
      `convert_contingent` (after `hire`) for a department with a shortfall **and** at least one contractor or fixed-term
      worker employed today; with no contract FTE, or no shortfall, it is not offered. The evidence is `contract_fte_now` on
      each department row: headcount and FTE, contractors and fixed-term staff apart (`rules::planning::contract_fte`). Unit
      tests (counts per basis, the lever offered only with a shortfall and contract FTE), an assertion in the request test of
      plans by basis, and a Playwright assertion that the lever reads in words; **mutation-checked** (offered always; fixed-term
      counted as another basis), each failing a test. The lever's label is in the 13 locales. **Not done:** the funding horizon
      the requirement lists as evidence is not shown in the plan, because it is HR-only and audited (WPM-T109), so the plan
      points to the contingent view instead; the lever does not yet read open conversion plans (WPM-T164); `contract_fte_now`
      is not drawn in the UI; the 12 non-English labels are machine-written and unreviewed.
- [x] WPM-T111 (2026-10-11) **Governance load register.** *(WPM-R64, WPM-D45)* Migration `000067`
      (`governance_commitments`: organization, name, role, senior, kind, frequency, minutes, holders). Pure
      `rules::governance`: occurrences a year per frequency, person-minutes = occurrences × minutes × people, hours a month in
      tenths rounded to nearest, **summed before rounding**; a role is senior if any of its commitments says so. Routes:
      `GET/POST /api/governance-commitments?organization=`, `PUT/DELETE /api/governance-commitments/{pid}`,
      `GET /api/governance-commitments/load?organization=` (hours per role, heaviest first, and the senior and all-roles totals,
      with a `basis` sentence saying it is an estimate). Organization-scoped (out of scope is `404`), every write audited, bad kind,
      frequency, minutes, holders, blank role or a non-organization URN is `422`. No per-person rows: the role is a text label and
      `holders` is a count. Unit tests (eight) and a request test for the monthly totals, refusals, change, removal and scoping;
      **mutation-checked** (senior filter ignored; people not multiplied; seniority decided by the last entry; rounding down;
      weekly count; zero people allowed), each failing a test. **Not done:** a user interface; the role label is free text, so
      nothing stops someone typing a person's name there (the guide says not to, and a role is not checked against the job
      titles); who may write is the organization scope only, not a named role; no enforcement test that a partner role is
      refused, because reads are open to any caller in scope; the hours are entered estimates and nothing checks them against
      calendars (WPM-D45: no timesheets).
- [x] WPM-T112 (2026-10-12) **Pure core: oversight criteria and the sustain rule.**
      *(WPM-R65, WPM-R66, WPM-D48, WPM-D49)* `rules::oversight`: `meets` (the threshold itself meets it, `at_most` or `at_least`),
      `evaluate_measure` (looks back from the latest period one period at a time and counts the run), `evaluate_criterion` (met only
      when every linked measure is; not met when any is definitely not; otherwise unknown; no measure is unknown, never vacuously met),
      `validate_spec` (direction, sustain 1 to 120 periods) and `validate_reported` (an evidence note and a source document).
      The answer is `met`, `not_met` or `unknown`, with the run, the periods counted, how many rest on a reported reading rather than
      a derived one, and the reason the run stopped (`sustained`, a breach, no reading or a `null` reading, with the period). A `null`
      or missing reading is never a pass and never a breach; it makes the answer unknown unless a breach is found first. Nothing in
      the module can output a level change (WPM-D49). 13 unit tests (threshold edges both ways, runs, an old breach outside the window,
      null, a missing period, a breach after a gap, too little history, mixed derived and reported, criteria); **mutation-checked**
      (either edge made exclusive; null skipped; breach read as unknown; a definite breach outweighed by unknown; an empty criterion
      read as met; reported not counted; sustain off by one), each failing a test. Skipping a missing period makes the loop run forever,
      which a test run would show as a hang, not a failure. **Not done:** storing anything (WPM-T113), the measures (WPM-T114); periods
      are whole numbers the caller numbers consecutively, so calendar months and quarters are the caller's mapping, and a measure whose
      period is not monthly is not yet defined.
- [x] WPM-T113 (2026-10-12) **Oversight levels, positions, criteria, measures.** *(WPM-R65,
      WPM-R66)* Migration `000068` (five tables), `controllers/oversight.rs`, nine operations in the OpenAPI document. An organization
      adds its own levels (ordinal 1 to 20, a name; nothing is pre-loaded), **records** a position (level, effective date, deciding body
      as free text, published reason; all required), adds exit criteria to a level, measures to a criterion (threshold, direction
      `at_most` or `at_least`, a sustain rule of 1 to 120 months) and enters monthly readings. A value needs an evidence note and a
      source document; `null` says the data is missing. `GET /api/oversight/status?organization=` returns the scale, the positions
      newest first, and for the criteria of the **current** level the verdict of `rules::oversight` as of the last complete month, with
      the run, the required length, why the run stopped (with the month) and how many months rest on a reported reading. It never
      changes a level. Scoped to the organization (out of scope is `404`); every write audited; removing a level with a position or a
      criterion is refused. The seed task adds a three-level scale, one position, one criterion and one measure, every name starting
      "Synthetic" and flagged `synthetic`. One request test (empty start, scale, refusals, position, criterion and measure, a short
      run, a null month, a breach, a threshold-equal value, no level movement, removal); **mutation-checked** (null read as zero; the
      current month counted; evidence not required; reading not aligned to the month), each failing the test. Full suites: 535 unit
      and 90 request tests. **Not done / limits:** only `reported` measures can be created (a derived measure would have no readings
      until WPM-T114); the criteria shown are those of the level the organization is at, which this task takes to be the exit criteria
      of that level; no enforcement test with sign-in on, so the organization scope on these routes is checked by the shared helper
      and not by a test of its own; writes are open to any caller in the organization's scope (the policy has no oversight role);
      no user interface; nothing yet marks a criterion for the level above.
- [x] WPM-T114 **Derived workforce measures.** *(WPM-R67)* A measure is now `derived` or `reported`. A derived measure names a
      computation (`derivation`, paired with `origin` by a CHECK, migration `000069`) and takes its unit; it takes no entered reading
      (a `PUT` is refused). The status computes one reading per month, only for the `sustain` months the rule needs, and shows them as
      `derived_values`. Three derivations, pure in `rules::derived`: `turnover_rate` (the metrics layer's rate for one calendar
      month, basis points), `contingent_share` (contractor plus fixed-term FTE over all FTE, from the last snapshot in the month) and
      `overcommitted_pools` (pools `over` that month, from the capacity view). Each is `null`, never `0`, when it cannot speak (no
      one to divide by, below the floor of 10, a snapshot row from before the split by basis, no snapshot, no pool, a partner who has
      not answered); a `null` stops the run, so it is never a pass. `GET /api/oversight/derivations` returns each definition. The
      candidate measures (sickness absence, the pulse, required training) are defined in
      [workforce-measures.md](workforce-measures.md) and not built. Unit tests per derivation (rounding, floor, missing split,
      unknown cell) and one request test (the catalogue, four refusals, the values shown for each measure, a null month, a boundary
      value meeting an at-most, no pool being unknown, an over pool, nothing stored); **mutation-checked** (the earliest snapshot used
      instead of the newest; the closing headcount taken at the start of the month; a missing split read as zero), each failing a test.
      Full suites: 541 unit and 91 request tests, enforcement, clippy, fmt. **Not done / limits:** single points of failure and
      governance hours are not derived, because neither is dated, so a past month cannot be computed (they join when the pack freezes
      them, WPM-T116); the three candidates are definitions only, and required training is blocked on a data change; the capacity
      figure for a past month is computed from the data on file now and moves if that data is corrected; the turnover floor is applied
      to the larger of the two headcounts, which is a choice the metrics layer does not make; nothing checked against real data; the
      seed adds no derived measure; no user interface.
- [x] WPM-T115 **Early warning and time to report.** *(WPM-R68, WPM-D82)* Migration `000070` adds `early_warnings` (kind, the pool or
      measure, `first_true_on`, `cleared_on`, `acknowledged_on`; one open row per kind and subject, enforced by a partial unique
      index). A sweep (`POST /api/early-warnings/sweep?organization=`, and the daily task `early_warning_sweep`) finds the
      conditions true now (a pool short in any of the next six months; a measure of the current level in breach for the last
      complete month), opens a warning for each new one, closes those that stopped, and tells the organization's HR administrators
      with a new reference-only notification kind `early_warning` (the name of the pool or measure, no figure). `GET
      /api/early-warnings?organization=` lists them with days open, days to acknowledge and the time to report; `POST
      /api/early-warnings/{pid}/acknowledge` is audited and works once. Time to report is the longest calendar days to
      acknowledgement, null while any warning is unacknowledged, and is a derived oversight measure (`time_to_report`) per month.
      Pure rules in `rules::early_warning` (reconcile, days, time to report) with unit tests; one request test (two warnings open,
      HR told twice, a second sweep changes nothing, no figure in the text, unknown until all acknowledged, the longest not the
      quickest, a cleared condition, a returning one as a new warning, the derived measure); **mutation-checked** (shortest instead
      of longest; unacknowledged skipped; breach read in the wrong month; never cleared), each failing the test. Full suites: 546
      unit and 92 request tests, enforcement, clippy, fmt. **Not done / limits:** the recipient is the HR administrators, not an
      owner, because pools and measures have none (WPM-D82); the pool threshold is fixed at any shortfall in six months, with no
      per-pool setting; "first true" is the first sweep that saw it, so it is as late as the sweep is; no scheduling of the task is
      configured here; an unanswered partner makes a pool-month unknown, not over, so it does not warn; no email, and no user
      interface; the sweep is open to any caller in the organization's scope.
- [x] WPM-T116 **Monthly pack and partner view.** *(WPM-R69, WPM-D83)* Migration `000071` adds `oversight_packs` (organization, as-of
      date, month, a JSON payload), append-only by a trigger. `POST /api/oversight/packs` freezes the oversight status (position,
      criteria, measures, verdicts; the same function the status route uses) and the capacity view (pools by name, month cells,
      shortfall, constraint pool; no member, partner or programme) as of today; `GET /api/oversight/packs?organization=` lists
      them newest first without payloads; `GET /api/oversight/packs/{pid}` returns the stored payload, the same for every audience.
      A new membership role `partner`: a caller whose live memberships are all `partner` may read packs in their scope and nothing
      else, and may write nothing (the need-to-know middleware; pure rules `partner_may` and `is_partner_only`). Unit tests for the
      two rules; a request test (frozen pack unchanged by later data, a later pack shows the change, newest first, no worker in the
      payload); an **enforcement test with sign-in on** (a partner and a member read the identical payload; the payload carries no
      worker number, display name, `worker:` or `person:`; a partner is refused the live status, capacity, workers, pools, early
      warnings, the derivation list and every write; a partner who is also a member is not restricted; a partner of another
      organization gets `404`; direct SQL update and delete of a pack fail); **mutation-checked** (a partner may read anything; any
      partner role restricts; pack read ignoring scope; the guard switched off), each failing the enforcement test. Full suites: 548
      unit and 93 request tests, every enforcement binary, clippy, fmt. **Follow-up pass (same task), after review:** the pack now also carries the key-person counts (skills across the organization, no department row, no person) and the governance totals (no role); the daily-or-monthly task `oversight_pack_freeze` freezes the month for each organization with a position and skips one that already has it; a mistaken pack is withdrawn (`POST /api/oversight/packs/{pid}/withdraw`, migration `000072`, a separate append-only row with the date and reason, shown beside the unchanged payload to every reader); a partner can also read `/api/me/organizations/scope` to find their organizations; the pack leaves out the free-text deciding body of a position (the status route keeps it); freezing and withdrawing are for an administrator (`hr_admin` or `org_admin` of the organization, or a token with HR, payroll, service or administrator rights), refused `403` otherwise. Tests added: the scheduled freeze is idempotent for a month and the next month is frozen; the enforcement test now has an ordinary member and a partner-who-is-a-member refused the freeze, an administrator allowed by role, the withdrawal (once, with a reason, unchanged payload, same mark for partner and member), the key-person and governance figures as numbers with no roles, and the deciding body absent; **mutation-checked** again (deciding body kept in the current position; kept in the list; anyone may freeze; withdraw twice; freeze twice), each failing a test. Full suites: 548 unit, 94 request, every enforcement binary. **Not done / limits:** no user interface (the pack page is part of WPM-T118); the pack's key-person and governance figures are not yet derived as oversight measures month by month (a pack freezes them, a later task can read them back); nothing schedules the task here, it is run by the deployment's scheduler; a withdrawn pack still reads (with the mark), because the record of what was shown stays; the role gate matters only where the policy lets a non-administrator write, since the shipped policy already limits writes to HR, payroll, service and administrator tokens; a partner cannot read any other `/api/me` route.
- [x] WPM-T117 **Cutover readiness.** *(WPM-R70)* Migration `000073` adds `cutovers` (programme, site, window of at most 92 calendar
      days, optional rota), `cutover_roles` (role profile, the course that trains it, headcount) and `cutover_pools`. `POST
      /api/cutovers`, `POST /api/cutovers/{pid}/roles` and `/pools`, `DELETE /api/cutovers/{pid}`, `GET /api/cutovers?organization=`,
      and `GET /api/cutovers/{pid}/readiness`. Pure rules in `rules::cutover` (trained staff, hypercare, key-person risk, overall,
      window) with unit tests; the controller gathers trained people at the site (completed the course on or before the window's
      first day, certificate lasting through the window), the uncovered days of the rota (`rotas::compute`, so leave and swaps count)
      and the key-person status of the skills in the listed pools. Each check is `ready`, `at_risk` or `unknown` with reasons; the
      overall result is the worst, and an unknown is never ready. A shortfall that people with no recorded site could close is
      unknown, not at risk. The answer names no one and says the go/no-go is a human decision. One request test (refusals; every
      check unknown then ready; an unplaced person making it unknown; a known shortfall; a late completion, a lapsing certificate, a
      trained person at another site and a trained person in another role not counted; one holder then two; a skill outside the
      listed pools not counted; a rota that starts late; no rota; the list and removal); **mutation-checked** (completion date
      ignored; completion judged at the window's end; expiry ignored; everyone counted as in the role; skills of other pools
      included; site ignored; covered days read as uncovered), each failing the test. Topic file: [cutover-readiness.md](cutover-readiness.md).
      Full suites at first build: 558 unit, 95 request, every enforcement binary, clippy, fmt.
      **Follow-up pass (same task), after review:** key-person risk is now read **at the site** (only people recorded there count as
      holders or backups; a holder elsewhere in the organization does not cover; holders with no site on file make a site risk
      unknown, not at risk); a site is matched by its name and its **aliases** (`site_aliases`, up to ten, migration `000074`),
      without case, punctuation or spacing (`St. Mary's  Hospital` equals `st marys hospital`); the training link is checked: a role
      refuses a course the learning records do not know (no catalogue entry, no enrollment), and a course that later disappears from
      them makes the check `unknown` with the reason, not a silent zero; planning (create, add role, add pool, remove) is for an
      administrator of the organization, as for the monthly pack, and reading stays open to the organization's scope; a cutover whose
      window has not ended and whose people side is `at_risk` opens a `cutover_at_risk` early warning in the sweep (WPM-T115) and
      tells the HR administrators, and closes it when the risk passes. New enforcement binary `enforcement_cutover` (a member the
      policy lets write is refused; a partner refused; an administrator of another organization gets `404`; an administrator of the
      organization plans, adds roles and pools and removes; the readiness and list are read by the organization's member, not by
      an outsider, a partner or an anonymous caller). **Mutation-checked** again (key-person ignoring the site; backups from other
      sites counting; a plain lower-case site match; a renamed course not noticed; an unknown course accepted; the wrong cutover
      condition; a role added by a member), each failing a test (one survivor, backups from other sites, led to a stronger test).
      Full suites: 561 unit, 95 request, every enforcement binary. **Not done / limits:** a site spelt a way neither the name nor an
      alias covers is a different site (aliases are the fix, and nothing suggests them); the course link is still the course
      reference text, checked against the learning records when the role is added and again when read, so a renamed course makes
      the check unknown until the role is re-pointed (there is no endpoint to change a role's course: remove the cutover or the role
      and add it again, and roles cannot be removed singly); nothing checks that the sweep runs, as for every early warning; no
      user interface: see WPM-T118 (reads only; planning a cutover is by API).
- [x] WPM-T118 **UI and verification.** *(WPM-R56–R70)* Four pages and a client. `/capacity`: the heatmap of skill pools by month
      (component `CapacityHeatmap`, also used in a frozen pack): each cell gives supply / demand in FTE, and its result as a **mark and
      a word as well as a colour**; an `unknown` month is dashed and hatched with "?", never a zero and never a pass; the constraint
      pool and the programmes drawing on it (with no limit set said so). `/resilience`: the critical skills with holders, backups and
      ready successors, the number of single points of failure, and the governance load (senior hours a month by role); counts and
      hours only. `/oversight`: the current level, the exit criteria with each measure's run ("2 of 3 months"), why a run stopped
      (breach, no reading, a missing reading), and the monthly packs: freeze, open, withdraw with a reason; a refusal for want of
      the administrator role is said in words; a withdrawn pack shows its mark in the list and open; the deciding body is not in a
      pack. `/cutover`: each cutover with the three checks and the worst, each with a mark and word, and the reasons. Shared
      `OrgPicker` (the caller's organizations, or a typed reference with none) and `stateLabel` (the word `unknown` in the
      vocabulary reads "not enough to compare", a pay-comparison meaning, so these pages use `common.unknown`). Ten client functions
      added to `wpm.ts` and to the path-map test in call order. 77 catalogue strings and 28 vocabulary values in the 13 `-001`
      locales; this also adds the 20 vocabulary tokens that earlier tasks (the oversight, early-warning, pack and cutover tasks among them) had put in the service
      without a `values` entry, which the vocabulary test was failing on. The CMS config is regenerated.
      **Verified:** 113 unit tests (path map, parity, no English left outside the catalogue, every server token has a value),
      `svelte-check` 0 errors, prettier clean, build, and **81 Playwright specs** (21 new: five behaviour specs and sixteen
      page × light/dark × desktop/phone checks that the page does not scroll sideways, each with a screenshot). Screenshots were
      **looked at** in light and dark at desktop and phone sizes: the dark ones set the saved Lily theme, since the app's dark mode is
      a theme the picker loads and the browser colour scheme alone leaves the page light (the older `/contingent` "dark" screenshots
      were light for that reason). **Mutation-checked** (an unknown cell tinted as a pass; a cutover unknown marked with a tick; the
      reason a run stopped hidden; a refused freeze swallowed; the withdrawn mark hidden), each failing a spec; the first two needed
      assertions added (the class and the mark), since the specs read the status attribute only. The service was not changed, so the
      Rust suites were not rerun.
      **Not done / limits:** no page to **plan** a cutover, add its roles and pools, record a level or position, enter oversight
      measures and readings or capacity pools and demand (the pages read; the writes are by API); the cutover reasons and the
      oversight and capacity "basis" texts come from the service in English, and the page says so; the early warnings (WPM-T115)
      have no page; the heatmap shows twelve months at most and does not link a pool to its members (by design); "1 months over" is
      not pluralised (the strings carry no plural forms); the new translations are AI-written and unreviewed, like the rest
      ([REVIEW.md](../workforce-planning-management-ui-with-svelte/content/locales/REVIEW.md)); no real-service run of the new pages
      (the live suite has no spec for them); the key-person list reads the caller's whole scope, not the chosen organization (the
      route takes none); screen reader behaviour was not tested beyond the marks and words being text.
      **Follow-up pass (same task), after review:** *Writes:* forms on the pages for planning a cutover (create, add a role, add a pool,
      remove after a confirmation), skill pools (create, add a member, a programme's claim), oversight (a level, the position, a
      criterion, a measure, a reading; a missing value is sent as `null` with no evidence) and a new page `/warnings` (the early
      warnings with days open and time to report, acknowledge, "Look now"); a refusal (403) is said in words and any other failure
      shows the service's message. *English text:* cutover checks now carry `details` (`{code, params}`, same order as the English
      `reasons`; 12 codes) and the page says them in the reader's language, falling back to the English text, with a note, only for a code
      it does not know; the "how this is worked out" texts (capacity, key-person, governance, oversight, cutover, early warnings) are in
      the catalogue, with the service's own English beneath. *Plurals:* the month count is worded without a number-dependent noun
      ("Months over: 1 · unknown: 1"). *Key-person scope:* `GET /api/workforce-intelligence/key-person` and `/named` take
      `?organization=` (outside the caller's scope `404`), and the page asks for the chosen organization. *Live suite:* four specs
      (`tests/live/oversight.spec.ts`) ran against the real service in a scratch workspace and passed (one needed a rerun after the
      service's own `429` rate limit, which the page showed in words). *Screen reader:* the heatmap is checked as a table by role (column
      headers, a row header, a word in each cell, the mark hidden), which is the part that can be tested without a screen reader.
      **Verified:** 561 unit, 95 request and every enforcement binary (`enforcement`, `_conversion`, `_cutover`, `_engagements`, `_equality`,
      `_expenses`, `_flexible`, `_health`, `_me`, `_need_to_know`, `_oversight_pack`, `retention_schedule`, `security`; the Keycloak ones
      need their feature and were not run), clippy, fmt; 113 vitest, `svelte-check`, prettier, build, **94 Playwright specs** (13 new);
      screenshots looked at (light and dark, desktop and phone). **Mutation-checked** (service: no `404` for another organization's
      register, the organization filter ignored, a wrong reason code; UI: percent not converted to basis points, reasons ignoring the
      data, a missing reading sent with evidence, the organization not passed, the refusal not said), each failing a test.
      **Still not done:** the translations (now 88 more strings, including long explanatory texts) are AI-written and unreviewed, and
      added to the review record; no person has read them; a screen reader was not run; removing a level, criterion or measure, and
      changing a pool member or a claim's status, is by API only; the live specs are not part of the default run and the rate limit
      can fail a quick rerun.
      **Second follow-up (2026-10-13): Lily upgrade, a demo tour, two bugs found by using the app.** *Lily:* `@lilydesignsystem/*`
      upgraded (picker bar 0.1 to 0.3, the locale, theme, share and text-size pickers to 0.2, headless 0.4, themes 0.4) and the
      header now carries the **link picker** (a home icon: every page, in the reader's language, the current one marked, locale kept)
      and the **search picker** (sends the query to the directory, which opens with it filled in from `?q=`). Four strings in 13
      locales. The 0.2 pickers add hover tooltips that the headless themes do not position: in flow, one widened its picker's box on
      hover and moved the button out from under the pointer, so a click on the language or text-size button did nothing (found
      because the existing locale-switcher spec failed); the tooltips are now out of flow in the layout CSS, with a spec that hovers
      and clicks every picker. *SSO:* `/signin/sso` (and under any locale) threw a `500`, since SvelteKit's `redirect()` refuses an
      address on another origin; it now returns a plain 303, with a spec. **Not done:** the UI's SSO contract (`/api/auth/sso/start`
      and `/sso/callback`) does not match the sibling authentication service, which exposes `/api/auth/oidc/login` and bridges back
      through the magic-link `/verify?token=`; SSO has not been run end to end against Keycloak. *Request loop:* the role picker
      on `/me` asked for the GDAD role profiles again after every answer when the answer was empty (it read the list length in its
      own effect): 744 requests in three seconds on a service with no such profiles, enough to trip the service's rate limit and
      break every later page; fixed (asked once), with a unit test that fails on the old code. *Demo:* where `WORKFORCE_PLANNING_MANAGEMENT_DEMO_API_URL` names
      a separate service instance that holds only fictitious data (authentication off), signing in as **example@example.com** (no
      email is sent) sets a `demo:` session and opens `/demo`, a guided tour of every page (34 steps in nine sections, the same
      sections as the public tour), and a banner on each page says the data is fictitious with Step n of 34, Previous and Next.
      The demo session reaches that service and nowhere else (no token exchange at the authentication service; with no demo
      configured the `demo:` prefix opens nothing, a `401`); its memberships (an administrator of the demo organization, the first
      permanent worker as "me") are made up in the proxy, since nothing else says who the demo user is. `scripts/demo-data.py`
      (standard library, public API only, so every rule that guards a write applies) fills a seeded service with fictitious
      capacity, governance, oversight, a rota, a cutover, 11 contractors with funding, a conversion plan, a workforce plan, groups,
      learning, a mentorship, reviews, succession, CPD, wellbeing, a pulse survey, announcements, payroll, an expense claim and a
      change initiative: it ran with 0 failed steps and every one of the 34 pages loaded with data and no error. Strings: 11 in 13
      locales. **Verified:** 123 vitest (the demo session, the sign-in branch with and without a demo and for another address, the
      proxy routing and refusal, the made-up memberships, the tour order, the role-picker loop), svelte-check, prettier, build, 106
      Playwright specs (the tour page, Next and Previous, locale kept, no banner for an ordinary session, four screenshot sizes
      checked for sideways scroll and looked at). **Not done / limits:** the demo's caller-specific pages (my leave, the expense
      decisions queue for "my reports") show little, since the demo user has no real identity; the demo is not reset on a timer
      (rerun the script on a fresh database); demo data is loaded by a script, not a Loco task; `/workers` on a phone scrolls
      sideways (not touched here); the demo hint is client-rendered; Keycloak was not launched.
      **Found by the first real trial (Safari engine):** signing in as the example address did nothing. The server set the
      `Secure`, `__Host-` session cookie over `http://localhost`, which Chromium and Firefox keep and Safari (WebKit) refuses, so the
      next page sent the visitor back to sign in; the Playwright specs run Chromium only and passed. On plain http on this machine
      (localhost, 127.0.0.1, ::1) the session now travels in a cookie without the prefix and without `Secure` (`mxi_session`);
      anywhere else only the host-locked cookie counts and a cookie of the other name is ignored (unit-tested both ways, and the
      magic-link and SSO verify routes and sign-out use the same helpers). Checked by signing in with Firefox, Chromium and WebKit
      through Playwright: all three reach the tour and keep the session. The specs still run Chromium only.
      **Third follow-up (2026-10-13): the home page, a board, organizations.** *Home:* the signed-in dashboard's headline is "My
      Home Page" and it has **six tiles** (active workers, open vacancies, succession gaps, and new: single points of failure,
      early warnings not acknowledged, pools over capacity), each linking to its page; the three new ones read across every
      organization the person belongs to, and one that cannot be read shows a dash, never 0. The header says **Sign out** (a POST
      form; best effort at the authentication service, the cookie is cleared regardless) when signed in and **Sign in** when not,
      which it did not before (it always said Sign in and the app had no sign-out control at all). *Board:* `/<locale>/kanban`
      ("My board") shows the signed-in person's development-plan steps on `@lilydesignsystem/svelte-kanban-board`, one column
      for each status (planned, in progress, achieved, abandoned); a card moves by drag or by its Move menu, the move is saved at
      once (`PUT /api/development-plan-items/{pid}`) and the board is read again so a refused move goes back and its reason stays
      shown; marking a step achieved says the declared skill level is unchanged. The existing board component's labels were
      English literals and are now in the catalogue (the requisition board gets them too; "Cards: n", with no plural noun).
      *Organizations:* organizations have no names in this system (a URN), so the demo's are four organizations that have
      people (the seeded one and three regions of 12 people each, with governance, an oversight scale and position, two with a
      skill pool and a claim) and a parent that contains them all (`organization-confederations`); the demo user is an
      administrator of each, made up in the proxy, and "me" (the first permanent worker) has a development plan with a step in
      each of three statuses. **Verified:** 129 vitest, svelte-check, prettier, build, 120 Playwright specs (the six tiles and
      their figures, a failing tile, Sign in versus Sign out signed in and out, signing out, the Welsh headline and button,
      the board's columns, a saved move, a refused move put back, no worker record, no plan, Welsh, four screenshot sizes);
      the demo ran with 0 failed steps and the home page showed 5 organizations and the populated board. **Not done:** converting
      the data tables to `@lilydesignsystem/svelte-data-grid` (see below); the organizations have no names to show in the picker.
      **Data grid:** the grid (0.1.0) renders text cells only (`format` returns a string; no cell snippet), so it cannot hold the
      links, buttons, chips and inputs that 36 of the UI's 73 tables carry, and the other 37 are plain text. Nothing was converted,
      pending a decision on whether to convert only the plain-text tables.
      **Update 2026-10-13:** `@lilydesignsystem/svelte-data-grid` 0.4.0 adds `cell` snippets, `mode="table"`, `rowHeader` and
      `rowAttrs`, so link/chip tables can convert. `DataTable.svelte` wraps it (sortable headers, locale-aware collation, unknown
      sorts last and shows "—"). Converted: `/directory`, `/job-levels`, `/movements`. **Not done:** the other ~70 tables;
      pagination, column visibility and the filter box (each needs new strings in every locale).
      **Update 2026-10-17: SVAR removed.** `/requisitions` (board) and `/workers` (list, with a filter box and 25 per page) now use the
      Lily kanban and `DataTable`; the six `@svar-ui` packages and `svar-filter-augment.d.ts` are gone. The worker filter is a
      single text box over every column (was a per-field rule builder); the worker name is now a link, not row selection.
      Verified: svelte-check 0, 129 vitest, 127 Playwright. Not looked at: screenshots of the two pages; drag on the board.
      **Update 2026-10-14:** `dataTable.*` strings (columns, show column, previous/next page, page status, sort announcement) are
      in all 12 `-001` locales (AI-written, unreviewed); `DataTable` takes `pageSize` (pager shown only when rows overflow) and
      shows the column picker when a column is `hidable`. Converted 31 more tables; 29 stay plain with a comment (headerless
      lists with no header strings, `<tfoot>`/colspan rows, inline forms/selects that must keep focus, matrices, a hidden chart
      table, and `movement-items`, whose spec reads `tr[data-state]`). **Verified:** svelte-check 0 errors, 129 vitest, 121
      Playwright specs pass (one pickers spec failed once in the full run and passed on re-run). **Not checked:** no screenshots
      looked at; no spec exercises the pager or the column picker; column visibility is not yet used by any table.
      **Update 2026-10-14 (headerless tables):** 27 `columns.*` header strings added to the 12 `-001` locales (AI-written,
      unreviewed; fr "Dates"/"Table" allow-listed as the same word). Converted 14 more tables: `workers/[pid]` (5), `workforce`
      (4), `wellbeing` (3), `development` (2), `privacy` (1) — headers now name what the old cells labelled inline (payslips drop
      "Gross:"/"Net:", enrolment conversion drops its prefix). Still plain: `contingent` figures list, `movement-items`,
      `held-items`, the tables with inline forms. **Verified:** svelte-check 0 errors, 129 vitest, 121 Playwright. **Not checked:**
      screenshots.
      **Update 2026-10-14 (upgrade and calendar):** all `@lilydesignsystem` packages raised to latest (calendar 0.3.0, data-grid
      0.5.0, gantt-chart 0.3.0, headless 0.5.0, kanban-board 0.3.0). `CalendarPanel.svelte` wraps `svelte-calendar` (week, four
      weeks, month; weekday and month names from Intl; 12 `calendar.*` strings in the 12 `-001` locales, AI-written, unreviewed)
      and is on `/workforce` (pending leave, shifts), the worker page (leave), `/rota` (on-call runs) and `/cpd` (ledger entries,
      requirement period marked). Events show a text title, never colour alone. **Verified:** svelte-check 0 errors, 129 vitest,
      Playwright (new `calendar.spec.ts`: entry on its day, period marked, view switch, Welsh) and a screenshot looked at.
      **Follow-up 2026-10-14:** registration expiries join the `/cpd` calendar and `/development` gets a certificate-expiry
      calendar (`calendar.expiring`, all 12 locales). Today is outlined, not filled (the fill read poorly in dark). The grid now
      fits a 390px phone without page scroll. Playwright 126 pass; light/dark/phone screenshots of the `/cpd` calendar looked at.
      **Not done:** day-click or drag-to-reschedule, team calendars across organizations; the other calendars (`/workforce`,
      `/rota`, worker page, `/development`) have no screenshots or content assertions.
      **Update 2026-10-17:** all `@lilydesignsystem` packages raised again (calendar 0.5.0, data-grid 0.9.0, gantt-chart 0.5.0,
      kanban-board 0.6.0, pickers 0.2–0.4, themes 0.5.0); svelte-check 0, 129 vitest, 126 Playwright (one full run flaked after
      the install and passed on re-run). New in those versions and not yet used: typed fields and in-place edit (`onFieldEdit`,
      `onCellEdit`), CSV/TSV/Excel export, column reorder and pinning, `virtualize`, calendar agenda view. Export would be a new
      disclosure path, so each use needs a privacy review first (AGENTS/privacy-and-data-rules.md).
      **Follow-up 2026-10-17 (adoption):** `DataTable` now passes `empty`, `footer`, `locale` and `exportName`; `training-plan` and
      `expense-items` are converted (totals rows as footers); the first column is pinned on five wide tables; date columns on
      seven tables use the grid's `date` type (shown in the reader's locale, no longer ISO). Calendars open on the agenda on a
      phone (`calendar.agenda`, `agendaEmpty`), and leave status and shift fill are typed event fields. Kanban columns say when
      they are empty (`kanban.emptyColumn`). **Export** (CSV and Excel, `dataTable.export*`) is on five tables that name no
      one: metrics, training analytics, contingent departments, pay bands, CPD overview. It is a new disclosure path and has no
      requirement or decision entry yet: **a requirement and a decision are still to be written** (spec-first rule).
      **Not done:** in-place editing (`onCellEdit`, `onFieldEdit`) on the grid, calendar and Gantt, which needs a write endpoint
      and a permission decision per table; Gantt task fields; `movable` columns (needs announcement strings).
      **Verified:** svelte-check 0, 129 vitest, 127 Playwright (a new spec downloads the CPD overview CSV and checks that an
      unknown stays a dash); one phone screenshot of the agenda looked at. Localized dates in the grids were not looked at.
WPM-T120–T122 (critical chain buffers) were withdrawn on 2026-10-09 by
[WPM-D55](design.md): critical chain, critical path and similar scheduling
capabilities live in project-portfolio-management. The ids are not reused.

## Phase 13 — production readiness (WPM-R72–R78, WPM-R87–R88, WPM-D52–D54)

Specified in [production-readiness.md](production-readiness.md) (what is built)
and [plan.md](plan.md) section F (what is still proposed: the backup plan and
the data protection impact assessment). Started 2026-10-09 from a review of
what stops a buyer deploying a named version.

- [x] WPM-T123 (2026-10-09) **Standalone build.** *(traces to WPM-R77)* The two shared
      crates, `entity-ref` and `authentication-verifier`, are **copied into**
      `workforce-planning-management-service-with-rust/crates/` (benches, fuzz targets and
      their own locks dropped), and `Cargo.toml` points at them: no `../../` path
      remains. `compose.test.yaml` mounts an in-repo `postgres-init/` instead of the
      missing `../../ci/postgres-init`, and its comments no longer name monorepo
      scripts. Added `Containerfile` (multi-stage, non-root, `LOCO_ENV=production`),
      `config/demo.yaml` and a root `compose.yaml` (PostgreSQL + API; sign-in off,
      explicitly, with a warning). Verified: the service directory **alone** (no sibling
      directories) passes `cargo check --all-targets`, clippy, 328 unit tests and the
      database suites; the `demo` config booted against PostgreSQL 18, ran the migrations
      and answered. **Not verified:** `Containerfile` and `compose.yaml` were never
      built or run (the Podman VM has no outbound network, so base images and crates
      cannot be fetched); a clone into a truly empty directory; the UI is **not
      containerized** (it has only `adapter-auto`, and signing in needs the identity
      service). **Found:** `config/production.yaml` could not parse with `SMTP_USER` and
      `SMTP_PASSWORD` unset (empty values rendered as YAML null); now quoted. **Trade-off:**
      the vendored crates will drift from their upstream; the choice was to copy rather
      than publish to crates.io, which needs the owner's account.
- [~] WPM-T124 (2026-10-09; updated 2026-11-30) **Automated checks.** *(WPM-R77, WPM-R88)*
      Written in `.github/workflows/ci.yml` (documents checks, SHA-pinning check, `zizmor`
      workflow audit, fmt, clippy `-D warnings`, MSRV build, unit tests, database/enforcement/security
      suites against Postgres 18, `cargo deny check`, blocking `api-keycloak` suite, blocking
      OWASP ZAP baseline against the built Containerfile, UI unit/Playwright/axe suites, and
      advisory `pnpm audit`) and `.github/dependabot.yml` (cargo, npm, load tests, and actions
      including the static site). Every non-container/offline check runs locally; database,
      Keycloak, ZAP, and `pnpm audit` require network or container services. **Not done:**
      requiring the jobs through branch protection (a repository setting) and confirming a
      green run on GitHub Actions.
- [x] WPM-T125 (2026-10-09, root `LICENSE.md` added 2026-10-10) **License files.**
      *(WPM-R78)* One full-text file per license in `LICENSE/`: `LICENSE-MIT`,
      `LICENSE-APACHE`, `LICENSE-BSD-3-CLAUSE`, `LICENSE-GPL-2.0`, `LICENSE-GPL-3.0`, taken
      from the SPDX license list (MIT and BSD carry `Copyright (c) 2026 Joel Parker
      Henderson`). `LICENSE/index.md` (and its `README.md` copy) gives the reason for the
      options. A **root `LICENSE.md`** states each subproject's SPDX expression and links
      the texts; README, CITATION.cff, AI_STATEMENT and the special-files spec point at
      it. `scripts/check-licenses.py` checks the manifests' `license` fields against the
      files and against both summaries, and runs in CI. **Not verified:** that GitHub
      detects a license from `LICENSE.md` plus a `LICENSE/` directory (it recognises a
      root file by name and content, and `LICENSE.md` holds an SPDX expression rather
      than a license text, so detection may still fail); and the "why several options"
      wording is the assistant's, for the owner to confirm. The workforce UI's
      `package.json` stays `MIT OR Apache-2.0`, as its spec says.
- [x] WPM-T126 (2026-10-09) **Sign-in enforcement on by default.** *(WPM-R72, WPM-D52)*
      `auth::parse_require_auth`: on unless an explicit `0`/`false`/`no`/`off`.
      `auth::startup_check` (pure) refuses to boot in `production` with enforcement off or
      with no key source; a warning at boot and every ten minutes while it is off; public
      `GET /_posture`. `/metrics.prom` is no longer public. Existing request suites opt out
      through `tests/requests/mod.rs::request_open`. Verified: unit tests for the default
      and the startup check; the enforcement persona matrix (now also: metrics 401 without
      and 200 with a service token; `/_posture` open); the `security` binary running with
      no variable set gets a `401`; **mutation-checked** (flipping the default to off fails
      the unit test and the live test); run for real: the default boot answers `401`,
      `LOCO_ENV=production` with `WORKFORCE_PLANNING_MANAGEMENT_REQUIRE_AUTH=0` or with no key source exits with the
      refusal message, and with a key source boots and answers `401`. **Not done:** the UI
      banner "sign-in not enforced" (the UI would call `/_posture`; nothing reads it yet).
- [x] WPM-T127 (2026-10-09) **Security headers and CORS.** *(WPM-R73)* `src/security.rs`
      (`security_headers`, pure) as the outermost API layer: CSP, nosniff, referrer,
      permissions, COOP, CORP, HSTS over TLS, `no-store` on `/api`. UI:
      `src/lib/security-headers.ts` applied in `hooks.server.ts`, and `csp` in
      `vite.config.ts`. `config/production.yaml` CORS is an allow-list from the required
      `WORKFORCE_PLANNING_MANAGEMENT_CORS_ORIGIN`. Verified: 5 unit tests in the API, 3 in the UI; the `security`
      binary checks the headers on a `200`, a `401` and a `429`; a Playwright spec loads
      `/signin` and `/en-001/tour`, checks the headers and that the policy blocked
      nothing (46 specs pass); run for real in the production environment, an allowed
      origin gets `access-control-allow-origin` and another origin does not.
      **Not done:** the pages behind sign-in were not checked for policy violations (they
      need the stubbed API; only two public pages were); `style-src` still allows
      `'unsafe-inline'`; the Swagger UI policy allows inline scripts; HSTS is only sent
      when the request is over TLS.
- [x] WPM-T128 (2026-10-09) **Rate limiting.** *(WPM-R74, WPM-D54)* In-memory fixed-window
      limiter in `src/security.rs`: 600 requests per minute, and 20 for erase, sweep, import,
      merge, deduplicate, token and export routes; `429` with `Retry-After`; both
      configurable, `0` disables. The caller is the network address, **not** the token:
      the first design keyed on the bearer token or `X-Forwarded-For`, which a guesser
      could vary to avoid every limit; it was changed before this landed.
      `X-Forwarded-For` counts only with `WORKFORCE_PLANNING_MANAGEMENT_TRUST_FORWARDED`. Verified: unit tests (trip,
      window reset, callers and classes apart, zero disables, the key ignoring a token and an
      untrusted header); the `security` binary (trips, `Retry-After`, headers on the `429`,
      varying the token does not help, health exempt, the sensitive class is stricter).
      **Not done:** limits are per instance, so several instances each count alone;
      behind a proxy that does not overwrite `X-Forwarded-For`, spoofing is possible once
      `WORKFORCE_PLANNING_MANAGEMENT_TRUST_FORWARDED` is set; no `tower_governor`.
- [ ] WPM-T129 *(superseded by WPM-T149–T150)* **Backup plan.** *(WPM-R75)* Write `spec/backup-and-restore.md`:
      RPO and RTO defaults, base backups with WAL archiving, a nightly logical dump,
      encryption and off-host storage, retention in calendar days, the erasure ledger
      and its replay, restore drills, and the runbook. Update regulatory.md and the
      retention section.
- [ ] WPM-T130 *(superseded by WPM-T148–T149)* **Erasure ledger and restore drill.** *(WPM-R75, WPM-D53)* Migration
      for `erasure_ledger` (pid, date); the erasure path writes it; a
      `restore_replay_erasures` task re-applies every entry after a given date; a
      scripted drill restores into a scratch database (Podman), replays erasures and
      checks row counts and migrations. Request test: erase, restore an earlier dump,
      replay, and the record is gone again.
- [ ] WPM-T131 *(superseded by WPM-T151)* **Data protection impact assessment.** *(WPM-R76)* Write `spec/dpia.md`:
      the processing, necessity and proportionality, risks to people and their
      likelihood and severity, and the measures in the design, each linked to its
      decision id. Mark it a template completed for the demo, with what a deployer
      must add and who signs it off. Add a checklist line to spec-driven-delivery.md:
      a requirement that adds personal data updates the DPIA.
- [ ] WPM-T132 **Production gates refresh.** *(WPM-R72–R78)* Add gates WPM-G3
      (security headers and rate limits verified on the deployment), WPM-G4 (a restore
      drill passed within the last 90 calendar days) and WPM-G5 (the deployer's DPIA
      signed off), and mark WPM-G1 as code-complete once WPM-T126 lands.

- [~] WPM-T144 (2026-10-09; hardened 2026-11-30) **A release people can pin.** *(WPM-R87)*
      Written, **not yet triggered by a `v*` tag**: `.github/workflows/release.yml` splits
      read-only verification (`verify`) from image publication and release creation (`release`)
      with job-scoped permissions and pinned tool/action versions, builds the API image from
      `Containerfile`, pushes it to GHCR by version and commit, generates a CycloneDX bill of
      materials (`cargo cyclonedx`), and creates a GitHub release with generated notes and the
      bill attached. The first tag is its first end-to-end test. **Not done:** a first tag and
      release; image signing; a UI image.
- [x] WPM-T145 (2026-10-09) **Documents match the code.** *(WPM-R88)*
      `scripts/status.py` generates `spec/implementation-status.md` from the files and
      `--check` fails when it is stale (CI runs it). `scripts/check-links.py` found 56 dead
      relative links; the 50 that pointed at sibling repositories or at files that were never
      here are now plain text (the two example-heavy folders `spec/special-files-for-public-repos`
      and `spec/oxford-spelling`, and `.sota`, are skipped), and the vendored crates' own
      docs were cleaned; it now reports 0, and CI runs it. `scripts/check-days.py` enforces
      `spec/calendar-days-or-business-days` in CI. `lychee` was not used: both scripts run
      offline with no extra tools, but neither fetches external URLs. **Not done:** the
      project-portfolio-management repository's roadmap corrections (another repository);
      the roughly 20 dead links named in the review are in that repository too.

## Phase 14 — programme-linked planning and contingent workforce (proposed WPM-R79–R86, WPM-R98, WPM-D56–D59, WPM-D66)

Proposed 2026-10-09, not started, in response to a user complaint: "It plans
headcount by department, with no link to programmes and minimal tracking of
contractors and fixed-term staff." The research, requirements and decisions are
in [plan.md](plan.md) section G. WPM-T134 and WPM-T136 fix a spec drift and a
payroll defect and need nothing else; do them first.

- [ ] WPM-T133 **Spec round.** *(traces to WPM-R79–R86, WPM-D56–D59)* Move section G
      into `programmes-and-contingent-workforce.md`; update
      [domain-model.md](domain-model.md), [auth.md](auth.md) (rate masking, HR-only
      named lists), [audit.md](audit.md), [regulatory.md](regulatory.md) (new personal
      data, the DPIA once WPM-T131 exists), [glossary.md](glossary.md) (engagement
      basis, engagement end, extension, supplier, engagement route), the index and
      `llms.txt`. No code.
- [x] WPM-T134 (2026-10-10) **Correct the employment type in the spec.** *(traces to WPM-D56)* `spec/domain-model.md`
      listed `full_time | part_time | contract | intern`; the code enforces `permanent | fixed_term |
      contractor | intern`. The spec now matches the code and says the working pattern is `fte_percent`. A
      search of the other specs found no other use of the old values; the OpenAPI text and the UI labels
      were not re-read for them.
- [x] WPM-T135 (2026-10-11) **Pure core: engagements and basis-aware supply.** *(traces to WPM-R79, WPM-R85, WPM-D57)*
      `rules/engagement.rs`: the four bases; which need, allow or refuse an end date (permanent refuses,
      fixed-term and contractor need one, an intern may have one); an end after the start; an extension
      that moves the end later; the reminder window in calendar days (default 60, 1 to 366); the standing of
      an engagement (open-ended, **missing end date**, running, ending soon, **past end undecided**, past end
      decided); much-extended and long-running flags (strictly above the threshold; a month-end start does
      not overflow). An end date is the **last day** of the engagement. `rules/planning.rs`:
      `project_by_basis` projects each basis on its own terms, in headcount and FTE, naming each assumption:
      known end dates for fixed-term, contractor and intern; attrition for **permanent staff only**; someone
      with no end date counted as continuing and counted in the assumptions; permanent staff with no rate
      (`insufficient_history`) give an unknown supply and an unknown total, never zero, while no permanent
      staff is a known zero. Verified by 14 new unit tests (367 in all) including an engagement ending on the
      target date, an extension past it, and no permanent history; clippy and fmt clean; a boundary mutation
      (end on the target date no longer counted) fails a test. **Not done:** nothing calls these yet; the
      forecast endpoint still uses the single attrition rate (WPM-T137, T140 wire them in).
- [x] WPM-T136 (2026-10-10) **Payroll excludes contractors.** *(traces to WPM-R80, WPM-D58)* `rules::payroll::on_payroll` and
      `OFF_PAYROLL_TYPES` (`contractor`); the run's calculation filters them out, and
      `spec/payroll-compensation.md` says so. Verified: a unit test over every employment type (and an
      unknown one stays paid); a request test with a permanent, a fixed-term and a contractor worker, all
      with a salary, giving two payslips and none for the contractor; **mutation-checked** (removing the
      filter fails it). Full suites unchanged: 334 unit and 64 request tests pass, clippy and fmt clean.
      **Behaviour change:** a contractor who was in a run before now gets no payslip. **Not done:** the
      benchmark comparison still includes every worker with a salary (it is not payroll); the contractor's
      rate fields (WPM-T137) do not exist yet.
- [x] WPM-T137 (2026-10-11) **Engagement fields, extensions and contractor details.** *(traces to WPM-R79, WPM-R80)*
      Migration `000053`: `workers.engagement_ends_on`, `engagement_extensions`, `worker_contractor_details`
      and `engagement_status_assessments`. `controllers/engagements.rs` and eight operations in the OpenAPI
      document; the end-date rule on create, on hire and on update (a set date moves only by extension).
      Existing fixed-term and contractor rows get no invented date and are listed by
      `GET /api/engagements/missing-end-date`. The rate is masked like salary; audit entries carry no rate,
      reason or outcome; the three tables are in the subject-access export and the erasure. Verified by three
      request tests (the rule per basis, including hire; the missing list; details, assessments, export and
      erasure) and a new enforcement binary `enforcement_engagements` (payroll and the worker see the rate; HR
      and a stranger see it masked; writing is HR's), **mutation-checked** three ways (the rate unmasked,
      erasure forgetting the details, no end-date check on create). **Differs from the task:** supplier, route
      and rate are in `worker_contractor_details`, not columns on `workers`, so no existing endpoint returns
      the rate; the new tables are not in the retention sweep. The seed gives its fixed-term workers an end date
      and the payroll test now supplies one. Described in [engagements.md](engagements.md).
      **Not verified:** any user interface (none), and the rate against a production policy other than the
      reference.
- [x] WPM-T138 (2026-10-12) **End-of-engagement reminders.** *(traces to WPM-R81)* The Loco task `engagement_end_reminders [days_ahead:N] [as_of:YYYY-MM-DD]`
      (default 60 calendar days; schedule daily) tells the worker's manager and each `hr_admin` of their organization
      about an engagement that **ends inside the window**, and once about one that **has ended with no recorded
      decision**; migration `000061` records each (worker, end date, kind) so it is **idempotent**, and an extension gives a
      new end date and so a new reminder. The notification names the worker and the date and **carries no rate, supplier
      or reason** (verified). `POST /api/workers/{pid}/engagement/decision` records extend, convert or end against the end
      date it settles, by the line manager or a privileged caller, never the worker; the engagement view shows the
      decision and the standing becomes `past_end_decided`; a decision made for one end date settles nothing after an
      extension, and the history is kept; the audit names the event, not the decision. Verified by a request test (manager
      and HR told; a decided one and a permanent one and one outside the window not; a re-run tells no one twice; the
      window moving; an extension; validation; the standing) and a unit test, **mutation-checked** four ways (no
      idempotence, caught by the unique key; a decided engagement still asked about; the rate reaching the notification; no
      past-end reminder). **Also found and fixed:** the OpenAPI entries for the WPM-T137 engagement routes had been lost
      when files were synced from a scratch copy, and twelve learning routes were never documented; all are restored or added,
      and a new unit test (`openapi::tests::every_registered_route_is_documented`, mutation-checked) fails when any route the
      controllers register under `/api` has no path in the document. **Not done:** the task is not
      scheduled by anything in this repository (a deployer's cron runs it, as for the others); HR is the `hr_admin` members
      of the worker's own organization only, not of an organization above it; and a decision of *convert* records intent
      only (conversion plans are WPM-T162 to T164).
- [x] WPM-T139 (2026-10-11) **Snapshots by basis.** *(WPM-R84)* Migration `000065` adds nullable contractor and fixed-term headcount and FTE to `headcount_snapshots`; `snapshot_headcount` fills them (`rules::metrics::snapshot_rows`, tested); older rows are NULL, which means unknown. Not exposed per department. Original scope: Migration adding per-basis
      headcount and FTE to `headcount_snapshots`; the snapshot task fills them; older
      rows report `unknown` for the split. Request test.
- [x] WPM-T140 (2026-10-11) **Programme, FTE and basis on demand lines and requisitions.** *(WPM-R82)* Migration `000066`:
      `plan_demand_lines` gains `programme_ref` (a `thing:` URN), `target_fte_percent` (not stated is unknown, never assumed to be
      the headcount), `basis` (default `permanent`) and `expected_ends_on`; `requisitions` gain `programme_ref`, `basis` and
      `expected_duration_months`. Checks in the database and in `rules::planning`: an end date (or a duration in calendar months)
      is required for `fixed_term` and `contractor`, allowed for `intern`, refused for `permanent`, after the target date, at most
      120 months; an FTE target is between 0 and 100 for each head. The demand-line key now includes basis and programme, so a
      permanent and a fixed-term line for one department, role and date can both exist (**found by a request test: the first
      attempt failed with a 500 on the old unique index, and the migration now replaces it**). **The hire carries the
      requisition's basis, and the end date it implies** (hire date plus the duration, to the day before), unless the hire states
      its own. **The forecast** now projects each basis on its own terms through `project_by_basis` (WPM-T135): permanent staff by
      the attrition rate, fixed-term, contractor and intern on their recorded end dates, so it also gives supply by basis, FTE,
      the FTE gap (only when every line states an FTE), demand by basis and by programme, and a plan-wide list by programme and
      date; the levers add `fixed_term_hire` and `engage_contractor` for a shortfall. 6 new unit tests; 2 request tests.
      **Mutation-checked** six ways (an unknown FTE summed as zero; the duration off by one day; the FTE bound; an end date on the
      target date; the hire ignoring the requisition's basis; supply ignoring end dates), each failing a test. **Not done:** the
      hire does not create a post funding from the requisition's programme (funding stays HR's record, WPM-T161); the supply is
      not split by programme (workers carry a programme only through their funding); a lever is a suggestion, not a plan action;
      the user interface (WPM-T143). **Changed behaviour:** with no permanent staff in a department the supply is now known without
      an attrition rate, where before it was withheld.
- [x] WPM-T141 (2026-10-11) **Programme roll-up.** *(WPM-R83, WPM-D59)* `GET /api/workforce-intelligence/programmes` (HR only,
      audited as `programme_rollup_read`): per programme (the programme URN on a worker's post funding, WPM-T161) and month for twelve
      months from the current one: FTE funded (funding with no end, or ending on or after the first of the month), the contractor and
      fixed-term share of that FTE, engagements ending and funding ending. Programmes are linked through posts, not time recorded.
      Aggregate only: a programme with fewer than 10 people is left out and counted in `withheld_programmes`, a month figure for one to
      nine people is withheld (zero is shown), and no total across programmes is given. `rules::programmes`: 6 unit tests; a request
      test and an HR-only assertion in the conversion enforcement binary. **Mutation-checked** (programme floor ignored; month floor
      ignored; funded figure always shown; the funding end boundary, which a first run did not catch and a test now does), each failing a
      test. **Not done:** plan demand lines by programme (WPM-T140), the user interface (WPM-T143), and programmes owned by
      project-portfolio-management are only references here (the URN is not looked up).
- [x] WPM-T142 (2026-10-11) **Contingent workforce view.** *(WPM-R86)* The engagement figures in
      `GET /api/workforce-intelligence/contingent` (HR only, audited): ending in 0–30, 31–60 and 61–90 calendar days as
      **separate bands** (cumulative figures would let a withheld band be worked out by subtraction), past the end with no
      decision recorded for the current end date, extended more than 2 times, and contractors engaged longer than 24 calendar
      months. One to nine is withheld, zero is shown, no total. And the **named lists** behind each figure:
      `GET /api/engagements/contingent-list?list=` (`ending_within_30`, `ending_31_to_60`, `ending_61_to_90`,
      `past_end_undecided`, `much_extended`, `long_running_contractors`), HR only, **audited** (`contingent_list_read`), by worker
      number, department, basis and dates; no pay, no name, no floor. One definition (`rules::engagement::on_list`) serves the count
      and the list, with a test that they agree. Unit tests for each rule; request tests; the conversion enforcement binary shows the
      worker, the manager and a neighbour refused both the aggregate and the list. **Mutation-checked** (floor ignored; a band made
      cumulative; the decision ignored; a threshold made non-strict; the list route opened to all; a band edge moved), each failing a
      test. **Not done:** headcount and FTE by basis per programme and pool (pools are the department until plans define them;
      programme lines are WPM-T140); the thresholds being configurable (constants); the user interface (WPM-T143).
      Original scope: Aggregates per department,
      pool and programme; ending in the next 30, 60 and 90 calendar days; past end
      with no decision; extended beyond the threshold; contractors over the
      long-running threshold. HR-only named lists with audited reads. Enforcement test
      that a manager sees aggregates only.
- [x] WPM-T143 (2026-10-11) **UI and verification.** *(WPM-R79–R86)* The page `/contingent` (HR; the nav gains it): share of
      FTE for contractors and fixed-term staff apart, the engagement figures, "Show who" by worker number (the read is audited), funding
      ending by month, the trend (`insufficient_history` says so), and the programme roll-up. A figure of one to nine people is
      "withheld", never 0, and no total is shown. The worker page gains an **engagement panel** (basis, end, standing, extensions,
      decision; HR sees the funding beside the contract end with a ⚠ and words when they differ; a contractor's supplier, route and
      rate, **masked** as a state). The plan page's line form takes basis, FTE (empty is unknown) and programme, and the forecast
      shows demand and supply by basis, the FTE gap, demand by programme, and the levers in words (**found by a browser test: they
      printed raw tokens**). Requisition cards show basis, duration and programme. Client functions in the path-map test. **62
      strings and 64 vocabulary values in all 13 `-001` locales**, AI-written and unreviewed; that also fixed the `untranslated` test
      that had been failing, because the vocabularies of WPM-T142, T161 and the conversion plans had no `values` entries. 11 + 1
      Playwright specs (`contingent.spec.ts`) over a stubbed API, including each light and dark theme at a desktop and a
      phone size, whose screenshots were **looked at**: the first phone layout split words ("Sho w who") and clipped a column, and was
      fixed (the three-column table fits; wide tables scroll inside their card). **Mutation-checked** four ways (withheld shown as 0;
      the masked rate not honoured; FTE sent when not stated; a refused read shown as an error), each failing a test. Full suites:
      113 vitest, 60 stubbed Playwright specs and **7 live ones against a real service**, `svelte-check` 0 errors, prettier clean, the CMS
      config current. **Follow-up (2026-10-11):** (1) **the first run against the real API found the proxy forwarded to
      `<root>/x` instead of `<root>/api/x`, so every real call was a 404**; fixed, with a unit test, and `WORKFORCE_PLANNING_MANAGEMENT_API_URL` documented as the
      service root. (2) Requisitions can be **created in the UI** (basis, duration, programme); with no membership to choose from the
      organization URN is typed, also on the plan form (**found by the live run**). (3) The suite's order sensitivity: with a spec file
      sorted before `smoke.spec.ts`, two dashboard specs timed out at "Loading…". It was **not root-caused**: the preview server answered
      every request in under 75 ms (checked through a logging proxy), no request reached the API, and the trace shows the page idle for
      5.4 s while the theme stylesheet "received" for the same time; it affects only specs that start in the first seconds of a parallel
      run, and alone they take 0.2 s. Mitigated by a 20 s `expect` timeout (four full runs, then three, all pass with the file first); a
      real failure still fails, only later. **Not verified / not done:** the live run used enforcement **off** (`WORKFORCE_PLANNING_MANAGEMENT_REQUIRE_AUTH=0`) and
      a fake session cookie, so the UI was not run through the real sign-in and token exchange, nor with the policy refusing a caller; the
      live data was seeded by a script that is not kept (`tests/live/README.md` says what to seed); the live suite is opt-in and not in
      CI; no native-speaker review; Arabic, Urdu and Bengali were not looked at on screen; `contingent.employed` has no plural forms.
- [x] WPM-T161 (2026-10-12) **Funding source on the engagement.** *(traces to WPM-R98, WPM-R62, WPM-R83)* The part of WPM-T109
      this needs: migration `000063` `post_fundings` (one record per worker: kind `core`, `time_limited`, `external` or
      `programme`, optional programme thing: URN, optional end date; **no amount**); `GET/PUT/DELETE /api/workers/{pid}/funding`.
      The read shows the funding **beside the contract end** and how they compare (`matched`, `contract_outlasts_funding`,
      `funding_outlasts_contract`, `funding_open_ended`, `unknown`; an unknown is never a match) with `needs_attention` for the two
      mismatches. Time-limited and external funding need an end; no end before the engagement started. HR reads and writes: the
      handler itself requires HR, because the policy decides by action only (a manager given write access was **found able to
      write it and fixed**, with the enforcement test now covering it). In the subject-access export, erased with the worker, audited
      without values. 10 unit tests, a request test and the conversion enforcement binary; **mutation-checked** (handler not
      requiring HR; comparison swapped; no erasure). **Not done:** the trend and retention sweep of WPM-T109 (the share and the funding horizon now exist); the contingent workforce view (WPM-T142); a user interface. *(traces to WPM-R98, WPM-R62, WPM-R83)* Show each fixed-term and
      contractor engagement's funding source (kind, programme, funding end) beside its contract end date in
      the worker's engagement panel and the contingent workforce view; flag a contract that outlasts its
      funding and a funding that outlasts its contract. Pure core rule and unit tests (equal, contract
      longer, funding longer, funding unknown). Depends on WPM-T109 and WPM-T137.
- [x] WPM-T162 (2026-10-12) **Pure core: conversion plans.** *(WPM-R98, WPM-D66)* `rules/conversion.rs`: the intents
      (`convert`, `extend`, `end`, `undecided`) and statuses (`proposed`, `approved`, `done`, `abandoned`); exactly four
      transitions; "nobody approves their own plan" (two unknown actors count as the same person); "a conversion needs a
      funded permanent post, or a stated reason"; "the decision date falls before the contract end" (not on it); no date
      in the past; a post whose funding ends before the conversion is refused; a reason of at most 500 characters; an
      undecided plan cannot be approved; only an approved conversion is marked done; and the flags
      `past_end_without_approved_plan` and `review_due`. 16 unit tests, one for each rule and each refusal.
- [x] WPM-T163 (2026-10-12) **Conversion plans: table, API and audit.** *(WPM-R98)* Migration `000062` creates
      `conversion_plans` (worker, intent, target date, department, role profile reference, post funding kind and end,
      reason, proposer, approver, status, review date, settled date; **no pay figure**; checks on intent, status, funding
      kind and reason length; at most one open plan per worker, enforced by a partial unique index). Routes:
      `GET/POST /api/workers/{pid}/conversion-plans`, `GET /api/conversion-plans` (open plans and contracts past their end
      with no approved plan, with flags), and `POST /api/conversion-plans/{pid}/approve|abandon|done`; documented in
      OpenAPI. **Reads are HR-only** (classified `Privileged` in `rules/access.rs`); the worker's line manager or a
      privileged caller proposes, approves and carries out, never the worker, and nobody approves their own. **Approving
      records the matching engagement decision** against the current end date in the same transaction. **Marking a
      conversion done makes the worker permanent and clears the contract end in one transaction**; the plan, the extensions
      and the decisions stay as history. Audited without the reason; in the subject-access export; erased with the worker.
      **Hardened (2026-10-12):** approve, abandon and done re-read the plan and the worker under a row lock inside the transaction, so two callers acting at once are taken one after the other (the lock is reasoned about, not proven by a test: the test pool has one connection); a second open plan is refused by the database as well as the handler, and a lost race answers 422, not 500. Verified by a request test (refusals, one open plan, the database rule, the reminder, abandon, approve, export, erase) and the new
      `enforcement_conversion` binary (reference policy plus a `decider` rule: worker, stranger and manager outside the chain
      refused; only HR reads; the proposer cannot approve; done changes the worker; the audit holds no reason).
      **Mutation-checked** five ways (a proposer may approve; done keeps the end date; reads open to all; the reason in the
      reminder; no erasure), each making a test fail. **Not verified:** a contractor converted to permanent keeps their
      contractor details and is not added to payroll by this step (those belong to the processes that own them); an
      organization above the worker's does not decide; no user interface.
- [x] WPM-T164 **Conversion plans feed the planner and the reminders.** *(WPM-R98, WPM-R63, WPM-R81)* **Done
      (2026-10-13), the planner:** each department of the forecast now carries `conversions`: the open plans to convert its people
      to permanent, **agreed** (approved by a person) and **hoped** (only proposed) kept apart, as headcount and FTE (pure
      `rules::planning::conversion_cover`, one unit test; a request test: none, proposed is a hope, approved is agreed and no longer
      a hope, an abandoned plan counts for nothing, the projection is unchanged, the forecast names no one). Neither changes the
      projected supply (an agreed conversion keeps a worker beyond their end date, so the projection understates it; the planner
      decides). The derivation text says so. **Done (2026-10-12):** the end-of-engagement reminder (WPM-T138) names an open plan's status and review date, never its
      reason (verified, mutation-checked); approving a plan records the decision a manager takes; a done conversion changes
      the worker in one transaction; `GET /api/conversion-plans` lists open plans apart from the candidates. **Done (2026-10-18), the UI:** the planning page shows agreed and hoped conversions
      beside the levers in each forecast row, apart and with a note that neither changes the projected supply (an unknown FTE is
      not shown as 0); the worker page has a conversion panel (`ConversionPanel`) that lists the plan and its history, proposes,
      approves, abandons and carries out (the buttons follow the status: approve only a proposed plan, carry out only an approved
      conversion, no form while a plan is open) and shows the service's refusal; the contingent page has a "Conversion plans" list
      of open plans and engagements past their end with none, loaded only on request (the service audits the read), naming workers
      by number and never showing a reason. A caller the service refuses sees no panel and no error. Client functions and types in
      `wpm.ts` (unit-tested paths); 26 keys in `conversion.*`, 4 in `plan.*` and 2 flag values in all 13 locales (AI-written, unreviewed).
      Verified: svelte-check 0 errors; 145 unit tests; 134 Playwright specs, four new (propose, approve and carry out with the
      buttons following status; a refusal and a 403; the contingent list on request with no reason in it) and a planning assertion,
      each **mutation-checked** (approve shown on any status; hoped showing the agreed count; the reason leaking into the list), and I
      looked at screenshots of the panel with no plan and with an approved one. **Run against the real service** (current build,
      fresh database, `scripts/demo-data.py`, sign-in enforcement off, 2026-10-18): the panel showed the demo's proposed plan; approve
      and carry out both returned 200 and the worker became permanent with no end date; the planner's engineering row showed hoped 1
      (1 FTE) as the forecast returned; the contingent list named the engagement with its plan; no HTTP error or page error. That run
      found a missing space in the history line, fixed. **Not verified:** a signed-in non-HR caller (enforcement was off, so the 403 path
      never ran for real); a manager who is not HR proposing through the UI against the real service (the service side is covered: `tests/enforcement_conversion.rs`, run on 2026-10-18 with enforcement on, shows the line manager's proposal accepted, the same manager and the worker refused the plan read with 403, and a manager outside the chain refused the proposal; only the browser path is not run; the panel's propose-only mode, shown when the plan read is refused
      with 403 and the viewer is not the worker, was tested against a stub that refuses the read: the proposal is sent, nothing of the plan is
      shown, the service's refusal is shown; the three behaviours were **mutation-checked** — the 403 handling, the sent notice and the
      worker-themselves guard, the last only after a test was added for it). Read from the code, not run: a 403 on the plan read comes only from
      the need-to-know guard (`workers/{}/conversion-plans` is `Privileged` in `src/rules/access.rs`); the handler itself answers 404 for a
      worker outside the caller's scope and the session layer 401, so a 403 there means "not privileged"; the panel in a locale other than Arabic, Urdu and English on screen (the worker-page panel, with a plan and a flag, was looked at in Arabic at desktop width and in Urdu and English at 375px: right to left mirrored, no horizontal overflow; the propose form, the planner row and the contingent list were looked at in Urdu at 375px against the real service and none overflows sideways, the same three in Arabic checked for overflow only; the planner's row label wraps to a word a line there, as the table's existing "by basis" row does (a wide table on a phone, left alone));
      the planning row and the contingent list in a screenshot; the reminder text on the worker page.

## Phase 15 — operations, information governance, OIDC and locales (WPM-R89–R94, WPM-D60–D64)

Specified in [operations-and-governance.md](operations-and-governance.md), 2026-10-10.
WPM-T146 supersedes the proposed WPM-T129–T131 (backup plan, erasure ledger, impact
assessment), which stay listed in Phase 13 as superseded.

- [x] WPM-T146 (2026-10-10) **Spec round.** *(traces to WPM-R89–R94, WPM-D60–D64)* The topic file
      [operations-and-governance.md](operations-and-governance.md), this phase, the index,
      `llms.txt`/`llms.json`, requirements and design pointers, next free ids (R95, D65, T156).
      No code.
- [x] WPM-T147 (2026-10-10) **Retention schedule per kind.** *(traces to WPM-R91, WPM-D60)* Pure
      `rules::privacy`: `RecordKind` (eight kinds), `kind_of` (every one of the 56 swept tables in
      exactly one kind, pinned), a default horizon per kind (180, 2190, 2190, 730, 730, 1095, 365,
      365 calendar days), `horizon_for` (own override, then legacy `WORKFORCE_PLANNING_MANAGEMENT_RETENTION_DAYS`, then default,
      floored at 30, junk ignored). `GET /api/retention/schedule`; the report and the sweep use each
      table's own horizon; candidates' expired consent uses the recruitment horizon.
      **Changed contract:** `GET /api/retention` and the sweep return `horizons` per kind in place of
      `horizon_days`. Verified: 5 new unit tests; a new binary `tests/retention_schedule.rs` (one
      override set, one junk override ignored; rows deleted 150 and 200 calendar days ago are
      swept for the 100-calendar-day kind and kept or swept correctly for the 180-calendar-day kind); the existing
      privacy request test updated. **Not mutation-checked.** The default horizons are the
      assistant's cautious guesses, to be replaced by the deployer (the schedule says so).
- [x] WPM-T148 (2026-10-10) **Erasure ledger and replay.** *(traces to WPM-R89, WPM-D63)* Migration 51
      `erasure_ledger` (pid, time). The erasure path writes it in the same transaction, and the
      scrub statements moved into one function (`erasure_statements`) used by both the live
      erasure and the replay, so they cannot drift. `replay_erasures` (library) and the loco task
      `replay_erasures [since:YYYY-MM-DD] [file:PATH]`; `file:` imports an exported ledger, and
      a malformed line stops the import (a skipped erasure would be silent). Verified: unit tests
      for the file parser (including SQL in a field); a request test that erases, "restores" the
      person and their note by raw SQL, replays, and checks they are gone again, that a second
      replay is idempotent, that an unknown pid is counted not an error, that `since` limits it,
      and that the replay is audited; and the restore drill (T149) end to end.
      **Design flaw found and fixed on the way:** the ledger lives in the database a restore
      replaces, so an erasure made after the last dump would be lost with it. Hence
      `scripts/export-erasure-ledger.sh` and the `file:` option (WPM-D63). **Not done:**
      point-in-time recovery with WAL, which would make the ledger complete without the file.
- [x] WPM-T149 (2026-10-10) **Backup, restore and the drill.** *(traces to WPM-R89)* `scripts/backup.sh`
      (custom-format `pg_dump`, owner-only, checksum, prune by `BACKUP_RETENTION_DAYS`),
      `scripts/restore.sh` (checksum, refuses a non-empty target, refuses to start without
      `WORKFORCE_PLANNING_MANAGEMENT_BIN` unless `--skip-replay`, replays erasures), `scripts/export-erasure-ledger.sh`,
      `scripts/restore-drill.sh`, and the `restore-drill` job in CI. Run locally against
      PostgreSQL 18: migrate and seed, back up, erase a worker after the backup, export the
      ledger, restore into an empty database, **97 tables match by row checksum**, **51
      migrations recorded**, the erased person is back, the replay erases them again, the real
      service on the restored database answers (39 workers, the erased one a 404): **passed**,
      restore step under a second on the seeded demo. Safety paths checked by hand: a
      non-empty target is refused (exit 3), a corrupted dump fails its checksum, a missing
      `WORKFORCE_PLANNING_MANAGEMENT_BIN` stops **before** anything is restored. **Not verified:** the CI job (never run
      on the hosting platform; it installs the PostgreSQL 18 client from the vendor repository);
      the drill on a database of real size; WAL archiving. It is a smoke test of restored data,
      **not** the full request suite, which truncates its database on boot.
- [x] WPM-T150 (2026-10-10) **Operations documents.** *(traces to WPM-R89, WPM-R90)* `spec/operations/`:
      [backup-and-restore.md](operations/backup-and-restore.md) (RPO and RTO in two tiers: nightly
      dump 24 hours, with WAL archiving 15 minutes; RTO 4 hours; what is and is not proven),
      [deployment.md](operations/deployment.md) (every environment variable, probes, scheduled
      tasks, proxy and TLS), [upgrade-and-migration.md](operations/upgrade-and-migration.md)
      (forward-only, back up first, the way back is a restore) and
      [runbook.md](operations/runbook.md). **Not done:** a Helm chart (the compose file and the
      Containerfile are the deployment artifacts, and neither has been built where this was
      written); the RTO is a target, not a measurement on real data.
- [x] WPM-T151 (2026-10-10) **Information governance pack.** *(traces to WPM-R92, WPM-D61)*
      `spec/governance/`: [dpia.md](governance/dpia.md) (template completed for the demo, twelve
      risks with the evidence for each measure), [data-flow.md](governance/data-flow.md)
      (a Mermaid diagram and the table behind it),
      [record-of-processing.md](governance/record-of-processing.md),
      [retention-schedule.md](governance/retention-schedule.md),
      [assessment-checklist.md](governance/assessment-checklist.md) (46 questions in six sections;
      the count of answers is generated into the status page), [accessibility-statement.md](governance/accessibility-statement.md)
      (says plainly that the software has **not** been audited, with no skip link and no automated
      accessibility test) and [official-language-statement.md](governance/official-language-statement.md).
      **Not done:** a deployer cannot "complete" it from this alone: lawful bases, the data
      protection officer, processors, the privacy notice and every sign-off are theirs, and
      are marked so. No one outside the project has reviewed the pack.
      **Found while writing it:** the content manager at `/admin` loads an unpinned script from
      a public CDN with no integrity check (recorded as a gap), and the new
      `Cross-Origin-Opener-Policy` would have broken its sign-in popup (fixed: the admin path
      gets `same-origin-allow-popups`, tested).
- [x] WPM-T152 (2026-10-10) **Sign-in with Entra ID.** *(traces to WPM-R93, WPM-D62)* The OIDC backend now
      reads Entra's top-level `roles` claim as well as `realm_access.roles`, and takes the
      subject from `oid` when `WORKFORCE_PLANNING_MANAGEMENT_OIDC_SUBJECT_CLAIM=oid` (a token with no `oid` is refused,
      not given its `sub`). [operations/entra-sign-in.md](operations/entra-sign-in.md) documents
      direct and brokered sign-in, the app roles to personas, the settings, and the limits.
      Verified: 3 new unit tests; **`tests/oidc_entra.rs`**, which runs an Entra-compatible OIDC
      provider in the test process (discovery, keys, authorization endpoint, token endpoint with
      PKCE and single-use codes), signs two users in by the authorization-code flow, boots the
      service from the discovery document with sign-in left at its default, and checks a user
      with no role reads but cannot write, `wpm-hr` can write, and a wrong audience, another
      tenant, an expired token, a token signed by another key and an HS256 confusion token are
      each a 401; **mutation-checked** (ignoring `roles` fails the live and the unit tests).
      Clippy clean under the `keycloak` feature; a new CI job. **Not tested:** the interactive
      browser redirect, consent and MFA (the broker's); a live Entra tenant (the provider
      follows the documented token shape and was not captured from one); the Keycloak brokering
      route; group claims. Two throwaway RSA keys are committed under `tests/fixtures/oidc/`
      (a secret scanner may flag them; the README there says why it should not).
- [x] WPM-T153 (2026-10-10) **Move all page text into the catalogue.** *(traces to WPM-R94)* A scanner-based
      transformer (tokenizes the template, respecting tags, quoted attributes and `{expressions}`)
      moved every literal heading, label, button, placeholder, title and message of **41 files** (the
      pages and the components) into `pages.<route>.*` and `comp.<component>.*`, with `{name}`
      placeholders filled by the new `tf()`; the 22 per-route `title` values in `+page.ts` and
      `+page.server.ts` became `titles.*` read through `pageTitle()` (locale from the address, since a
      `load` also runs on the server); about 45 places that printed a server token raw
      (`on_leave`, `ai_assistance`, a status, a category) now go through `tv()` and **199 `values.*`
      entries**; and a few strings in script blocks (notices, kind labels, "Other profiles", sign-in
      link errors) were converted by hand. 710 new keys in all (1,251 in total). Verified: svelte-check
      0 errors; the English output is unchanged (47 Playwright specs, the existing ones untouched
      except for the pay-scale stub names). **Not done / limits:** the **server's own messages** (an
      error the API returns) are shown as the server sends them, in English; **names, titles and
      anything a person typed** are shown as entered; a **token the catalogue does not know** is
      shown humanized in English (the test below pins that every token the server's vocabularies
      define is known, but a status the server computes as a plain string outside those lists, such
      as a registration's `valid`, was added by hand and others may exist); **dates and numbers**
      are shown in ISO form, not localized; the **content manager** at `/admin` is a third-party
      tool with its own languages; plural forms are written "skill(s)" because the catalogue has no
      plural rules.
- [x] WPM-T154 (2026-10-10) **Translate, and test for the untranslated.** *(traces to WPM-R94, WPM-D64)* The 611
      unique new English strings were translated into the 12 other `-001` locales (Arabic, Bengali,
      Welsh, German, Spanish, French, Hindi, Indonesian, Portuguese, Russian, Urdu, Chinese) by the
      AI assistant, validated by a script (every index present once, placeholders identical to the
      English, nothing empty, nothing identical to English unless allowed) and merged in the
      catalogue's own order with only additions to each file. New tests
      (`tests/unit/untranslated.test.ts`): **no literal visible text in any template** (zero found;
      **mutation-checked**: a literal `<p>` added to a page fails it); **no locale repeats English**
      except an allow-list with a stated reason (`tests/unit/untranslated.allow.json`: 4 brands or
      acronyms for every locale, and 1 to 23 cognates or loanwords for ten languages; mutation-checked:
      a repeated English value fails); **every token in the server's Rust vocabularies has a
      `values.*` entry**. Locale parity (existing) passes; 101 unit tests in all. A new Playwright spec
      loads `/cy-001/mentorship` and checks its headings are Welsh and none of the English survives.
      **Not verified:** the quality of any translation (see T155); pages other than the Welsh
      mentorship page were not opened in another language; right-to-left layout of the new strings
      (Arabic, Urdu) was not looked at.
- [ ] WPM-T155 **Professional review of the translations.** *(traces to WPM-R94)* Not done, and cannot be done by
      the assistant. `workforce-planning-management-ui-with-svelte/content/locales/REVIEW.md` records every
      locale as AI-written and not reviewed, with the steps for a reviewer. The allow-list is the first
      place to look: each entry is a word the assistant left as English or a cognate a native speaker
      should confirm. One weak spot seen while reading the older keys: German "Band"
      (a pay band) is probably not what a native speaker would choose.
## Phase 16 — issues register and change requests (proposed WPM-R95–R97, WPM-D65)

Proposed 2026-10-10, not started. They are owned by project-portfolio-management under WPM-D55 and
WPM-D65; the requirement text is in [ppm-issues-and-changes.md](ppm-issues-and-changes.md). WPM's own
tasks are the capacity answer and the contract, below.

- [~] WPM-T156 **Spec round.** *(traces to WPM-R95–R97, WPM-D65)* This phase, the topic file, the index,
      `llms.txt`/`llms.json`, requirements and design pointers, next free ids. Done as text on
      2026-10-10 except the pointers in `index.md`, `llms.txt` and `llms.json` (tracked here).
- [ ] WPM-T157 **Hand the requirements to project-portfolio-management.** *(WPM-R95, WPM-R96)* Copy
      [ppm-issues-and-changes.md](ppm-issues-and-changes.md) into that repository as its FR-14 and the
      change-request requirement, agree the call that WPM answers (programme URN plus proposed deltas),
      and record the agreed contract here. **Outside this repository**: it is not done until that
      repository holds them.
- [x] (2026-10-28) WPM-T158 **What-if capacity answer.** *(WPM-R97, WPM-D46, WPM-D50)* Pure `rules::capacity` addition: given
      the current demand and a set of proposed FTE deltas per pool per month, return the pool-months
      that become or stop being over-committed, the constraint pool before and after, and the
      earliest fitting start; `unknown` where supply or partner commitments are unknown. A
      `POST /api/capacity/what-if` that reads, computes and **stores nothing**. Depends on the
      capacity model (WPM-T104–T107). Unit tests (a delta that fits, one that breaks a pool-month,
      one in an unknown month) and a request test.
      **Done (2026-10-28):** `rules::capacity::{what_if, change_problems, Change, WhatIf, Answer}` over the existing pool views (the cell rule is now one function, `classify`, shared by the view and the what-if):
      a proposal of changes (pool, month, centi-FTE, negative to give back) is applied to the programme's **active** claim, never below what the programme holds; the answer lists only the touched pool-months
      (before and after status and balance), counts those that become or stop being over-committed, names the constraint pool before and after, and finds the **earliest start that fits** by moving the
      whole proposal later a month at a time (an unknown month is not a fit). `unknown` where a partner has not answered; with **no skill pools at all** the answer is `unknown` with its reason, never "no impact".
      `POST /api/capacity/what-if` reads the view, computes and **stores nothing** (`stored: false`); the audit entry holds counts and the answer, never a figure or the programme. 11 unit tests (a change that fits,
      one that breaks a pool-month, one in an unknown month, giving capacity back, the programme floor, not-worse-than-before, the earliest start, none within the horizon, validation, the view unchanged, and the
      view and what-if agreeing on a cell) and a request test (fits; breaks and the constraint pool; the earliest start; giving back more than held; nothing stored; no name, number, partner or other programme
      in the answer; five refusals; an organization with no pools; the audit trail). **Mutation-checked** eight ways (the worse-than-before rule; the programme floor, first with a test that could not tell it from
      the zero clamp, now fixed; an unknown month counted as a fit, likewise; the programme filter; the empty-organization branch), all caught. `cargo test --lib` 991, full `--ignored` suite 176, clippy clean.
      **Not done:** the contingent effect (T159); the proposal's horizon starts at its earliest month and spans at most 24 months; programme demand is read from claims with status `active` (a claim becomes
      active only through a start decision); no UI; PPM's side of the call is unverified.
- [x] (2026-10-28) WPM-T159 **Contingent effect in the what-if answer.** *(WPM-R97)* Where a proposed change moves a
      programme's end date, list the fixed-term and contractor engagements (counts per pool, no names)
      that would end before it. Depends on WPM-T135 and WPM-T142.
      **Done (2026-10-28):** `POST /api/capacity/what-if` takes an optional `programme_new_end`; the answer then carries `contingent_ending`, per pool, the number of fixed-term and contractor
      engagements still running (not terminated, with an end date on or after today) that end **before** it (`rules::capacity::ends_before_programme`; one ending on the new end date itself covers it).
      A pool is matched by the same role-profile and skill test as supply (`holds_sql`, shared with the capacity view). A count under the small-group floor of 5 (`K_ANONYMITY`) is `null`, zero is
      shown, and **there is no total** (a worker can sit in more than one pool, so a total would double-count). Interns are not counted, nor are other organizations' workers. Names no one; the dates
      are read for the count and go no further. Unit tests (the boundaries; the floor, zero and no total) and a request test (counts, floor, a later end, no name, none when no end is given, a bad date);
      **mutation-checked** seven ways (past engagements, the end-date boundary, the floor, the basis filter, the terminated filter, the organization scope), all caught, three after the test gained
      an intern, a terminated worker and another organization's worker that it had lacked. **Not done:** it counts engagements by their own end date, not by the days the programme actually holds them.
- [x] (2026-10-29) WPM-T160 **Verification and documents.** *(WPM-R97)* Enforcement test that the what-if answer names no
      one and that a manager sees counts only; update the DPIA (`spec/governance/dpia.md`), the record of
      processing and the data-flow diagram if WPM stores anything new (it should not).
      **Part done (2026-10-28):** a request test checks the answer names no one (no worker, number, name, partner or other programme) and stores nothing (the same rows before and after); the DPIA and the
      record of processing need no new row because the what-if holds nothing and carries no personal data, and the data-flow diagram is unchanged. **Not done:** the persona enforcement test ("a manager sees counts
      only"): the endpoint answers every caller in the organization's scope with the same pool-month figures, and no persona-matrix test was written; whether that is the right audience is a decision for the
      product owner, because pool supply and demand are planning figures and not a person's data.
      **Finished (2026-10-29):** `tests/enforcement_what_if.rs` (own binary, `--ignored`) runs the persona matrix against the live route with sign-in on: signed out 401; the service, HR and a planner
      (a deployer rule added in the test) 200 with the **same payload**; an ordinary manager 403 (the policy treats a POST as a write and gives a manager none); a partner-only caller 403; another
      organization's HR and an HR caller with no membership 404. Every answer is walked for people keys (`worker_pid(s)`, `person_ref`, `display_name`, `worker_number`, `workers`, `people`, `names`, `email`) and
      for seeded names and the other programme's reference, and `members` must be a bare count; the capacity view is walked the same way for a manager, HR and a planner (200) and refused for a partner (403) and
      another organization (404). **Audience recorded as WPM-D142, proposed, needs product-owner confirmation:** nothing is widened; a manager cannot ask the what-if unless a deployer's policy lets them
      write, and a read-class exception would be a new decision. **Mutation-checked** two ways, both caught (a `worker_pids` key added to the answer; the organization scope check removed). Verified: the new
      test, `cargo test --test enforcement` and `--test mod capacity` (15) against a throwaway Postgres 18, `cargo test --lib` 997, clippy clean. **Not verified:** the peer-supply endpoint is not in the
      matrix (it is read-open like the view and was not walked); no Keycloak or Entra token shapes; the full `--ignored` suite was not rerun.

## Phase 17 — equality impact for scoring (proposed WPM-R99–R101, WPM-D67)

Specified in [plan.md](plan.md) section I. The template and the register of today's scores are in
[equality-impact/](equality-impact/template.md).

- [x] WPM-T165 (2026-10-10) **Template and register.** *(traces to WPM-R99, WPM-D67)* The template
      (`spec/equality-impact/template.md`, thirteen sections) and the register with an assessment for each
      score WPM has today: succession readiness, pipeline stage, assessment band, review rating and mean,
      internal-mobility fit, skill-gap priority, change readiness and insight flags; and the recorded
      decision **not** to build an individual risk-of-loss score. **They are first drafts by the AI
      assistant; no one with equality or legal responsibility has reviewed or approved any of them**, and
      the demo has no real data, so the evidence sections say "not yet measurable". A claim that the
      software tells raters what not to use was found untrue while writing and corrected: that is T167.
- [~] (2026-10-27) WPM-T166 **Scoring register in code.** *(WPM-R99)* `rules::scoring::REGISTER` (id, kind, inputs, the
      decision informed, assessment file, status, review date) and a test that every registered score has
      an assessment with all thirteen sections, a status that is approved or conditional, and a review
      date not yet passed; a lint test that names a new `pub fn` in `rules/` containing score, rank,
      rating, band, readiness or risk that is not in the register.
      **Done in part (2026-10-27):** `rules::scoring::{REGISTER, Entry, Kind, Status, ready_for_use, unassessed, find}`: S1 to S8 from the register document plus **S10**, a
      stated skill level counted on WPM's 1–5 (also added to `spec/equality-impact/register.md`); S9 stays unbuilt and a test says so. Tests (8): ids unique; every AI-register
      feature (S1 to S8) is registered; each assessment names a section that exists in `register.md` and its status agrees with that section's text; a score with no assessment
      (S10) is named and is never ready; the gate needs an approved or conditional status **and** a review date set and not passed; no score is ready today; and the lint
      (a new `pub fn` in `src/rules/` whose name has score, rank, rating, band, readiness or risk must be registered or exempt with a reason; seven exemptions, each with its
      reason, and a test that none is stale). **Mutation-checked:** a probe `pub fn flight_risk_score` made the lint fail; removed, it passes.
      **Not as the task is worded, and why:** (1) the task wants every registered score to have an assessment with **all thirteen sections** and a status that is
      **approved or conditional**; neither is true: the assessments are short drafts in `register.md` (not thirteen-section files) and **no one has approved any of them**, so
      the register says `Draft` and `ready_for_use` is closed for every score. I did not mark anything approved to satisfy the wording. Writing the thirteen sections and
      getting an approval are the deployer's and an equality lead's work; (2) S10 has no assessment yet; (3) `review_by` is unset everywhere for the same reason. **Verified:**
      `cargo test --lib` and `cargo clippy --all-targets -- -D warnings` (see below for the last full run).

- [ ] WPM-T167 **Scores say what they are.** *(WPM-R101)* Add to every score payload and screen: its inputs, "advisory;
      a person decides" and the assessment id; put the "do not use absence, leave, working pattern or
      adjustments" guidance beside the succession rating, the pipeline stage, the review rating and the
      assessment band; strings in the 13 locales under the catalogue rules (WPM-R94).
- [ ] WPM-T168 **Adverse-impact check.** *(WPM-R100)* Pure core: favourable-outcome rate per group, ratio to
      the best-treated group, small groups withheld, input missing treated as unknown; an endpoint taking
      a deployer-supplied grouping and **storing nothing**, HR-only and audited without the grouping.
      Unit tests (a clear gap, equal rates, a small group, an empty group) and a request test that
      nothing is persisted.
- [ ] WPM-T169 **Guards.** *(WPM-R99, WPM-D67, WPM-D68)* A test with a deny-list of fields that must never be inputs to
      any registered score (protected characteristics, union membership or activity, sickness absence,
      leave, adjustments, postcode); a test that no `risk_of_loss`, `flight_risk` or similar individual
      measure exists in the code or API; both mutation-checked.

## Phase 18 — worker unions (proposed WPM-R102–R108, WPM-D68)

Researched in [worker-unions.md](worker-unions.md); specified in [plan.md](plan.md) section J.

- [x] WPM-T170 (2026-10-10) **Concept note.** *(traces to WPM-R102–R108, WPM-D68)* `spec/worker-unions.md`: what unions, recognition,
      collective agreements, works councils and representatives are; which planning acts trigger
      collective duties (the Great Britain and EU consultation rules as examples, with sources); why
      membership is special category data and how a blacklisting history shapes the design; seven
      proposed capabilities and what is deliberately left out. **Researched from web sources with
      the limits stated in the note, partly from the assistant's own knowledge marked unverified; no
      employment lawyer or union has reviewed it.**
- [x] (2026-10-26) WPM-T171 **Guard first.** *(WPM-D68)* Tests that fail if any table, column, export, audit entry, label or time
      kind could reveal membership or representative status; update the impact assessment, record of
      processing and data-flow diagram to say WPM holds none and where a deployer's own check-off sits.
      Done: `tests/no_union_membership.rs`, DB-free. It reads the service and migration sources, the config, the API document and the English
      catalogue and fails on a name that would hold membership or representative status (`union_member*`, `trade_union*`, `steward`, `check_off`,
      `is_representative`, `union_activity` and the like, as whole identifiers or parts of one) or a phrase that would say it ("union member", "shop
      steward", "check-off", "representative status"...). `check_offset` and "Trade Union and Labour Relations Act" pass. DPIA R15, the data-flow
      "does not flow" list and the record of processing now say WPM holds none and that check-off stays in the deployer's payroll. **Verified:** 4 tests
      (the guard flags and passes the right examples; it reads the files it claims to); two **mutation checks** (a `union_member_id` name in a rules file,
      and "Shop steward" in the English catalogue: each failed the right test, then restored). **Not verified:** the deny-list is a floor, not a proof
      (a field that reveals membership under another name passes; a reviewer must catch it); locales other than English are not scanned; no time
      kind, leave kind or deduction label list exists yet to check by value.
- [x] (2026-10-26) WPM-T172 **Pure core: consultation obligations.** *(WPM-R104)* Thresholds and periods as **configuration with a
      named source** (a Great Britain profile and an EU-directive profile as examples, marked as the
      deployer's to confirm); from a proposal (headcount reduction at an establishment, planned
      termination date) say whether a duty may apply, the latest start for consultation, and the checklist of
      notices; the period counted in calendar days. Unit tests at each threshold edge, the 90-calendar-day window,
      and a proposal that crosses it.
      Done: `rules::consultation` (pure, no clock: `today` is an input). A `Profile` is data with a named source: `great_britain()` (20 in 90 calendar days;
      consultation and authority notice 30 calendar days for 20–99 and 45 for 100 or more) and `eu_directive_98_59()` (10 / 10% rounded up / 30 by
      establishment size over 30 calendar days, or 20 in 90 calendar days at any size; notice to the authority 30 calendar days ahead; no invented fixed consultation
      period), each marked for the deployer to confirm. `assess(profile, proposal, today)` returns a suggestion with its evidence (counted against
      needed, window), the latest start and notice dates, days remaining, whether late, the checklist as tokens, `deployer_to_confirm: true`;
      a count under every threshold is `may_apply: false`, not "clear", with no dates and no checklist. Dismissals count together in the best
      window that includes the proposal's date, never summed across windows. An agreed procedure only lengthens the period. A proposal is counts
      and dates; nothing names a person. **Verified:** 10 unit tests (each threshold edge, the 89/90-calendar-day boundary both ways, windows not summed, the
      percentage rounded up, the agreed period, lateness, extreme values); two **mutation checks** (`>=` made `>`, and the window length off by one:
      both failed tests, then restored); clippy pedantic clean. **Not verified:** the thresholds and periods against the statutes (taken from the
      concept note's sources and the assistant's own knowledge of the directive, no lawyer has read them); nothing calls it yet (no endpoint,
      no table: T173–T175 do that). **Note:** the phase lists T171 (the guard tests) first; this was done ahead of it, at the user's choice, and T171 is still open.
- [x] (2026-10-26) WPM-T173 **Recognised bodies and bargaining units.** *(WPM-R102)* Tables and API for bodies and units (rules over
      department, role profile, location, employment basis, grade); the coverage count as a floored
      aggregate; contact is a role. Request tests and enforcement for who may edit.
      Done (service only): migration 92 `recognised_bodies` (name, kind union/works_council/staff_forum, basis, recognised_on, `contact_role`) and `bargaining_units`
      (name and rules over department, location, employment_type, job_title; at least one, enforced by a CHECK); no column for a member, a representative,
      a contact person or who is covered. `rules::bargaining` (pure: validation, `covers`, `coverage`: shown from the floor, withheld under it, `no_one` for a
      rule that matches nobody). `GET/POST /api/recognised-bodies`, `GET/POST /api/recognised-bodies/{pid}/units` (HR; audited without names; in the
      need-to-know table, the OpenAPI document and the UI's copy of it). **Verified:** 6 unit tests; a request test against Postgres 18 (twelve carers in Leeds,
      three in York, a nurse: case and edge spaces do not matter, three and one are withheld, a rule matching nobody is `no_one`, a leaver and a deleted record
      stop being counted, the answer names no worker or number); an enforcement test with real tokens (anonymous 401, a worker 403 on every route, HR 200);
      `route_coverage`; the T171 guard still passes; two **mutation checks** (the floor off by one, caught by the unit test; the controller's floor set to 0,
      caught by the request test) and a third (a location rule matching a worker with no location, caught); clippy pedantic; the full `--ignored` suite (156).
      **Not verified:** no UI (screens belong with T178); **role profile and grade are not unit rules** because the worker record holds neither (only
      department, location, employment type and job title), so the spec's list is narrower here; no way to edit or retire a body or unit; coverage reads the
      four facts of every worker in the organization per request (no 200k timing taken); the floor is the equality-monitoring default (10), not set per
      body; a difference between two units' counts can still hint at a few people (a floor stops a count, not every comparison).
- [x] (2026-10-26) WPM-T174 **Collective agreements as reference data.** *(WPM-R103)* Dated, sourced, versioned agreements linked to a
      unit and to pay-scale and working-time references; "applies to a worker" derived, HR and payroll only,
      never shown as membership. Tests.
      Done (service only): migration 93 `collective_agreements` (title, version, effective_from/to, `source`, and four optional terms: a pay scale id the
      service knows, max weekly hours 1–168, notice weeks 0–104, an agreed consultation period 1–365 calendar days), tied to a bargaining unit, with no column for who it
      applies to. `rules::agreement` (pure: validation, a new version must take effect after the newest, `in_force` = the newest version whose dates include the
      day). `POST/GET /api/bargaining-units/{pid}/agreements` (HR; the same title is a new version) and `GET /api/workers/{pid}/collective-agreements?on=`
      (HR and payroll; **derived** from the unit rules over the worker's department, location, employment type and job title; audited in a transaction; the answer
      names no body, unit or membership and says so). **Verified:** 4 unit tests; a request test against Postgres 18 (versioning, a lapsed agreement, a
      version in force today and on an earlier day, none before the first, a worker the rules do not cover gets none, nothing in the answer names the body, the
      unit or "member"); an enforcement test with real tokens (anonymous 401, a worker 403 on all three routes including their own, HR 200, payroll 200 on the
      worker read); `route_coverage`; the T171 guard; **three mutation checks** (`>=` made `>` on the last day, "covers" made always true, "in force" inverted:
      each caught); clippy pedantic; the audit-in-transaction test caught my first version of the audit write, and it is fixed; full `--ignored` suite (157).
      **Not verified:** nothing reads `consultation_days` yet (T172's `agreed_period_days` is not fed from it: that wiring belongs with T175); working-time
      limits are stored but not applied to the working-time guardrails; `max_weekly_hours` and the pay scale are not checked against each other or against
      pay; no UI (T178); no way to retire or correct an agreement except by a new version; a worker covered by units of two bodies gets both agreements.
- [x] (2026-10-26) WPM-T175 **Consultation register and timeline.** *(WPM-R105)* Per proposal: body, dates, topics, document references,
      outcome; roles not names; audited without text; a timeline view that uses T172.
      Done (service only): migration 94 `consultations` (the body, an optional plan of the organization, the establishment, the threshold profile, size,
      dismissals and earliest termination as counts and dates, topics from a closed list, one document reference with no spaces, begun and ended days, the
      outcome open/agreed/no_agreement/withdrawn, an optional agreement; CHECKs tie "open" to "no end day" and an agreement to "agreed"). **No column for an
      attendee, a representative or what was said.** `rules::consultation_register` (pure: topics cleaned, opening, beginning once, closing, and `timeliness`
      against the latest start: nothing due, no fixed period, not begun with days left, not begun and late, begun in time (the last day counts), begun late).
      `GET/POST /api/consultations`, `POST .../{pid}/begin`, `POST .../{pid}/close`, `GET .../{pid}/timeline` (HR; writes audited without text). The timeline
      runs `rules::consultation::assess` over the record, with the other proposals at the same establishment counted into the window and the longest
      `consultation_days` of the body's agreements in force today as the agreed period, so T174's term is now used. **Verified:** 12 unit tests; a request
      test against Postgres 18 (bad profile, topic, reference, dismissals, plan and body; topics cleaned and ordered; a 60-calendar-day agreed period beating the law's
      30; 25 and 5 at one site counted as 30 while a proposal at another site is not; under the threshold nothing is due; begin once and not in the future;
      closing with a foreign agreement, a mismatched outcome, an unknown outcome and a future day all refused; closed means closed; never begun can only be
      withdrawn; the register holds no attendee, representative, minute or member); an enforcement test with real tokens (anonymous 401, a worker 403 on
      list, open, begin, close and timeline, HR 200); `route_coverage`; the T171 guard; **three mutation checks** (the last-day boundary, the establishment
      filter, the agreed period dropped: each caught); clippy pedantic; the full `--ignored` suite (158). **Not verified:** no UI (T178); the thresholds are
      still the deployer's to confirm (T172); a record cannot be corrected, only closed and a new one opened; the proposal is typed in, not read from a
      workforce plan's demand lines (`plan_pid` is only a link); the authority notice is shown as a date, not tracked as given; no reminder when a latest day
      approaches.
- [x] (2026-10-26) WPM-T176 **Information pack for bargaining.** *(WPM-R106)* On-request aggregates for a unit with the floor, no names, no
      individual pay; each disclosure logged. Tests that a small group is withheld.
      Done (service only): `rules::bargaining_pack` (pure) and `GET /api/bargaining-units/{pid}/information-pack` (HR). For the people the unit's rules cover: headcount and
      FTE by department and by employment type, the pay bands people sit in (no band recorded is its own group, never zero), starters and leavers in the 365 calendar days to
      today, those on a basis other than permanent, and open vacancy posts (a unit defined by location or employment type cannot be matched to a vacancy, and says
      `unknown`). Every count is shown from the floor (10) or withheld; **when exactly one group of a breakdown is withheld the smallest shown one is withheld too**,
      because the total would otherwise give it away; a unit under the floor gives nothing at all. No name, no number, no salary, no one's band, no pid.
      **Reading it is the disclosure and is logged** (`information_pack_disclosed`: who, which unit, when) in a transaction. **Verified:** 8 unit tests; a request
      test against Postgres 18 (25 people, 3 of them contractors: both groups withheld; 12 in band B5 and 13 with none, both shown; 4 open posts; a unit of four gives
      nothing; the location unit says `unknown`; nothing in the pack names a worker, number, salary, or the body; exactly one disclosure logged); an enforcement test
      with real tokens (anonymous 401, a worker 403, HR 200); `route_coverage`; the T171 guard; **three mutation checks** (secondary suppression off, the whole-unit
      floor off, the disclosure not logged under its name: each caught); clippy pedantic; the full `--ignored` suite (159). **Not verified:** no UI (T178); no
      monthly schedule (on request only; "monthly" in WPM-R106 is not built); no read of the disclosure log through the API; complementary suppression is
      within one breakdown, not across breakdowns or across two reads of nearby days (someone who asks on consecutive days and compares can still infer a change);
      the facts of every worker in the organization are read per request (no 200k timing); starters and leavers are matched by the worker's current department
      and title, not the ones they had then; the pack gives FTE per pay band, which is a count of people times their hours, not pay.
- [x] (2026-10-26) WPM-T177 **Facility time as an aggregate; decision gates.** *(WPM-R107, WPM-R108)* Hours per body per period (no per-person
      record); a configurable list of changes that need consultation, shown when someone makes such a change,
      including a new or changed score (link to the equality impact template, section 11).
      Done (service only): migration `m20261026_000095` (`facility_time_periods`: minutes per body per period, optional budget, no column for a person;
      `decision_gates`: change kind + body, unique per organization), `rules::decision_gate` (pure), `controllers::decision_gates` (`GET/POST /api/decision-gates`,
      `GET /api/decision-gates/check`) and facility-time routes in `controllers::bargaining`. Recording an AI-register feature (`PUT /api/ai-register/{feature}`)
      now returns a `decision_gate` pointer for `new_or_changed_score`: the bodies to consult and the equality impact template (section 11), asking for a
      `consultation_pid` and **advising, never blocking**; a reference that is no record is refused (422). **Verified:** 5 new unit tests (860 in all);
      request tests against Postgres 18 for facility time and for the gate (the full `--ignored` suite, 161); enforcement tests with real tokens; the T171 guard
      (5); clippy pedantic clean on the new files. **Not verified:** no mutation checks run for this task; no UI (T178); `cargo fmt` was run but `pnpm lint`,
      gitleaks and `scripts/verify-db-roles.sh` were not; the gate list is data, so which changes the deployer gates is theirs to set; a gate is not
      checked against the body's recognition dates.
- [ ] WPM-T178 **Verification and documents.** *(WPM-R102–R108)* Full suites, screenshots of new screens, strings in the 13
      locales, DPIA and record-of-processing updates; record what was not verified.
      **Part done (2026-10-27):** the 18 new server vocabulary tokens (body kinds, agreement bases, consultation topics, gate kinds) had no `values.*`
      entry, so `untranslated.test.ts` failed; added to all 13 locales and regenerated `static/admin/config.yml`. Ran: `cargo fmt --check`, `cargo clippy
      --all-targets -- -D warnings` (clean), `cargo test --lib` (860), request suite `--test mod -- --ignored --test-threads=1` (161), `enforcement` and
      `enforcement_expenses` (1 each); `pnpm check` (0/0), `pnpm lint`, `pnpm test` (218). **Not done:** there is no UI for T173–T177 yet, so no screens,
      screenshots or Playwright specs; record-of-processing not updated (the DPIA R15 row already covers bodies and units); `gitleaks` is not installed
      here, `scripts/verify-db-roles.sh`, the Keycloak suite and Playwright were not run; the new locale strings are machine-drafted and need a native review.
      **Part done (2026-10-27, UI):** `/bargaining` (recognised bodies, a contact role, units as rules, coverage shown as a count, withheld under the floor or
      "no one"), API client functions, nav entry, 22 strings + title in the 12 full locales (machine-drafted, unreviewed), Playwright spec `bargaining.spec.ts`
      (2 passed, stubbed API). Ran `pnpm check` (0/0), `pnpm lint`, `pnpm test` (218), `cms-config`. **Still not done:** UI for the consultation register,
      information pack, facility time and decision gates (T175–T177); no screenshots looked at; the page was not run against the real service; the full
      Playwright suite, Keycloak suite and `gitleaks` were not run.
      **Part done (2026-10-27, UI, consultation register):** `/consultations` (open a record, the timeline as a suggestion with its evidence and whether
      consultation began in time, record the start, close with an outcome), client functions, nav entry, ~45 strings in the 12 full locales (machine-drafted,
      unreviewed), `consultations.spec.ts` (2 passed, stubbed API). `pnpm check` (0/0), `pnpm lint`, `pnpm test` (218) pass. **Not done:** closing a
      consultation does not link an agreement from the UI; no plan link; information pack, facility time and decision gates (T176, T177) still have no UI;
      not run against the real service; no screenshots looked at.
      **Part done (2026-10-27, UI, information pack, facility time, decision gates):** on `/bargaining` the information pack per unit (withheld cells
      say so; vacancies say "not shown" for a unit defined by location or employment type; the page says reading is logged) and facility time per body per
      period with an over-budget flag; new `/decision-gates` (set a gate; a check that advises and names what the change needs). Client functions, nav
      entry, 38 strings in the 12 full locales (machine-drafted, unreviewed), Playwright specs (7 for the three pages, stubbed API). **Ran:** `pnpm check`
      (0/0), `pnpm lint`, `pnpm test` (218), the full Playwright suite (246 passed, 19 skipped). **Not done:** not run against the real service; no
      screenshots looked at; no axe check on the new pages; Keycloak suite and `gitleaks` not run; a native review of the
      locale strings.
      **Then:** the AI-register page shows the `decision_gate` pointer after recording a feature and takes an optional consultation record reference (spec extended, 2 passed).
      Looked at one screenshot (`/bargaining` with a pack and facility time, stubbed data): empty pack sections printed a bare heading, fixed. Known small fault left: the unit count reads "1 units" (no plural forms in the catalogue). Then ran the real service (a throwaway Postgres 18 under Podman, `WORKFORCE_PLANNING_MANAGEMENT_REQUIRE_AUTH=0`, auto-migrated) with the new live spec
      `tests/live/bargaining.spec.ts`: a body, a unit under the floor with its pack, facility time over budget, a consultation with its timeline and its start,
      and a gate with its check, all against the real API: **passed**. Looked at live screenshots of `/consultations` and `/decision-gates`: the "Body consulted"
      select showed blank (nothing preselected), fixed and re-run (live and stubbed both pass). **Still not done:** the AI-register pointer was not run live;
      a pack over a unit with real workers (the floor met) was not exercised live; `/bargaining` live screenshot not looked at; Keycloak
      (enforcement on, so the HR-only reads are not exercised with real tokens from the UI) and `gitleaks` not run.
      **Live, second run (2026-10-27):** `tests/live/bargaining-pack.spec.ts` against the real service (throwaway Postgres 18 under Podman, enforcement off):
      12 workers made through the API, a body, a unit and a gate; the unit shows "12 covered", its pack shows 12 people and "Care: 12" and no name; recording
      a score on the AI register shows the gate to consult and the equality impact template: **passed**. This closes the live gaps for the pack above the floor
      and the AI-register pointer. Still not run live: enforcement on (real tokens, Keycloak).
      **Record of processing (2026-10-27):** row 16 added to `spec/governance/record-of-processing.md` (retention: none, checked by searching the sweep code for these tables; the lawful basis is the deployer's to fill). Not reviewed by a data protection officer.
      **Accessibility (2026-10-27):** `bargaining-a11y.spec.ts` runs axe (WCAG 2 A and AA) on the three pages with data, a pack, a timeline and a check on screen:
      no violations. Automated rules only: no keyboard walk-through and no screen reader, and not in dark mode or at phone width.

## Phase 19 — SFIA and SFIAplus (proposed WPM-R109–R113, WPM-D69, WPM-D70)

Researched in [sfia.md](sfia.md); specified in [plan.md](plan.md) section K. **No SFIA or SFIAplus
content is ever added to this repository** (WPM-D69).

- [x] WPM-T179 (2026-10-10) **Concept and licence note.** *(traces to WPM-R109–R113, WPM-D69, WPM-D70)* `spec/sfia.md`: what SFIA and SFIAplus are,
      what the licences allow (internal use under the free corporate licence; no distribution or
      publication; downloads need registration), how it fits the existing framework model, five
      requirements and two decisions. **From web sources and the maintainer's summary; the current
      licence text was not read in full and must be checked before any import.**
- [ ] WPM-T180 **The licence guard and record.** *(WPM-R113)* Migration adding to `capability_frameworks` the version,
      redistribution status (`open`, `internal_only`, `unknown`), licence holder, reference, last check
      date and attribution; pure `rules::framework::publishable`; every surface that leaves the
      signed-in organization uses it. Unit tests and an integration test that an unauthenticated request
      and a public job post never carry imported wording of a non-publishable framework.
      **Part done (2026-10-27):** migration `000096` (version, `redistribution` open/internal_only/unknown with a CHECK and default `unknown`,
      licence holder, reference, last check date; `uk-gdad-pcf` and `esco` set `open`), entity fields, pure `rules::framework::{Redistribution, publishable}`
      (only `open` with a recorded attribution; anything else is a no) with 2 unit tests. `cargo fmt`, `cargo clippy --all-targets -- -D warnings` clean,
      `cargo test --lib framework` (15). **Not done:** the migration was not run against Postgres; no surface calls `publishable` yet, because the
      service has no public job-post or unauthenticated framework read today, so the integration test the task names cannot be written until one exists
      (it belongs with the first such surface); no UI for the licence record; `import_framework` and `import_esco` do not yet set version or check date.
- [x] WPM-T181 (2026-10-27) **Pure core: the SFIA CSV contract.** *(WPM-R109, WPM-D70)* Parser and validator for the documented columns
      (skill code, name, category, subcategory, description, level, level description, attributes):
      levels 1 to 7 only, a skill defined at some levels only, no invented level or text, a clear
      refusal naming the column; the `linear` mapping 1, 2, 2, 3, 4, 4, 5 pinned. A **synthetic fixture of
      invented text**, labelled not SFIA.
      **Done:** `rules/sfia.rs` (`parse_skills`, `COLUMNS`, `SFIA_SCALE_MAX`) over the shared RFC 4180 parser; refuses a wrong header, a cell count that does
      not match, a blank required cell, a level outside 1 to 7, a skill whose own fields differ between rows, and a repeated level, each naming row and column.
      Fixture `tests/fixtures/sfia-synthetic/skills.csv` (invented, labelled not SFIA). 6 unit tests incl. the pinned mapping; clippy clean.
      **Not verified:** the contract is this repo's own reading of the documented columns, not checked against a real licensed download; `attributes` is kept as
      one free-text cell; the five generic attributes per level (T183) have no contract yet.
- [x] WPM-T182 (2026-10-27) **`import_sfia` task.** *(WPM-R109, WPM-R113)* Idempotent, records the version, marks skills and levels that a
      newer version drops as retired rather than deleting them, attaches the SFIA code as an external
      reference on the WPM skill, and writes the framework row with `internal_only`. Request tests with
      the fixture; refuses a file with no recorded licence check.
      **Done:** `tasks/import_sfia.rs` (`file:`, `version:`, `licence_checked_on:` required; `licence_holder:`, `licence_reference:` optional); migration `000097`
      (`sfia_skills`, `sfia_skill_levels`, each with `retired_in`); the `sfia` framework row (scale 7, `internal_only` whatever it was before); upsert, then
      skills and levels absent from a newer file are marked retired, and restored if they return; a WPM skill is linked to a code only on an exact normalised
      name match (one per skill, one per code). `GET /api/capability-frameworks` now returns version, redistribution, holder and check date (no wording).
      **Verified** against Postgres 18 (throwaway, Podman): request test (refusals write nothing, idempotent, retire, restore, link), the scheduler-config
      test, the full `--ignored` request suite (162), `cargo test --lib` (868), clippy clean; migrations 000096 and 000097 ran. **Not verified:** a real
      licensed file; the task through `cargo loco task` on the command line (only `import_sfia()` was called); a file with several WPM skills sharing a
      name; no UI for the catalogue (T183, T184); `import_framework` and `import_esco` still do not record a version or check date.
- [x] WPM-T183 (2026-10-27) **Levels of responsibility as a job-level framework.** *(WPM-R110)* Move job-level frameworks to the
      database so an imported framework has the same shape as the coded one; import the seven levels and
      five attributes; a worker's and a role's level can be an SFIA level. UI. Tests.
      **Done:** migration `000098` (`job_level_frameworks`, `job_level_levels`; `redistribution` defaults `unknown`); coded ladders stay as they were, stored ones are
      read beside them (`StoredFramework`, a coded ladder wins on a clashing id), so `/api/job-levels*`, a worker's level and a role's level accept `sfia-levels`
      with the same validation; levels-of-responsibility CSV contract (`rules::sfia::parse_levels`: `level,title,essence,autonomy,influence,complexity,
      knowledge,business_skills`, exactly levels 1 to 7 once each, no blank cell; invented fixture `levels.csv`); `import_sfia levels_file:<path>` (needs the
      licence version and check date; `internal_only`; re-run updates in place). The job-levels page has a framework select and shows attributes; the worker
      and role pickers choose among ladders. 2 strings (`jobLevels.framework`, `jobLevels.attributes`) in the 12 full locales (machine-drafted, unreviewed).
      **Verified:** Postgres 18 (throwaway, Podman): new request test (refusals write nothing, idempotent, listing, attributes, worker and role level, 422 on a
      level the ladder lacks), full `--ignored` request suite (163), `cargo test --lib` (871), clippy clean; `pnpm check` (0/0), `pnpm lint`, `pnpm test` (218),
      `levels-and-pay.spec.ts` (7, stubbed API). **Not verified:** no real SFIA download; the UI was not run against the real service and no screenshot was looked
      at; the worker and role pickers' ladder switch has no Playwright test; attribute names show as the contract's English tokens (underscores to spaces), not
      translated; `GET /api/job-levels*` needs a signed-in caller (kept inside the organization), but the guard `publishable` is not called there because
      the route is not public; the Keycloak suite, axe and `gitleaks` were not run.
- [x] WPM-T184 (2026-10-27) **Native level on declared skills and role requirements.** *(WPM-R111, WPM-D70)* Store the framework's level and scale on a
      declared skill (role requirements already do), show the native level, its description and the
      mapping used; start a role from SFIA skills as ESCO does. Request tests and Playwright;
      strings in the 13 locales (framework wording itself is not translated).
      **Done:** migration `000099` (`worker_skills` gains `source_framework`, `source_level`, `source_scale_max`; a requirement gains `source_framework`, backfilled
      `uk-gdad-pcf` where it had a level); `rules::sfia::to_wpm` (the `linear` map, pinned) and `MAPPING_NAME`; `PUT /api/workers/{pid}/skills` and
      `PUT /api/role-profiles/{pid}/requirements` take `framework` + `framework_level` (the 1–5 may then be left out and is mapped; a stated 1–5 stands; a skill
      that has a SFIA code can only be stated at a level SFIA defines for it; a plain declaration clears the native level, a requirement edit that states none
      leaves the imported one); reads show `mapping` and the framework's own `native_description`; `GET /api/sfia/skills?q=` and `/{code}`;
      `POST /api/role-profiles/from-sfia` (picked skills at defined levels, matched by code, then exact name, else created and linked; refusals create nothing).
      UI: `/roles` start-from-SFIA panel (shown once a `sfia` framework exists), the requirement table shows the native level, the mapping and the wording;
      6 strings in the 12 full locales (machine-drafted, unreviewed). The UI's OpenAPI copy and types regenerated.
      **Verified:** Postgres 18 (throwaway, Podman): new request test (search, show, declare with mapping, the six refusals, stated 1–5, clearing, requirement,
      start-from-SFIA incl. refusals and a taken title), full `--ignored` request suite (164), `cargo test --lib` (872), clippy clean; `pnpm check` (0/0),
      `pnpm lint`, `pnpm test` (218), the full Playwright suite (252 passed, 19 skipped; 2 new, stubbed API). **Not verified:** no real SFIA file; the new panel
      was not run against the real service and no screenshot was looked at; **there is no screen that declares a skill**, so a native level on a declared skill
      is API-only (the existing client function now accepts it); a declared skill's wording is returned but no page shows it; the framework name shows as its slug
      (`sfia`); a created skill's category is `technical` for a planner to correct; no axe check; the Keycloak suite and `gitleaks` were not run.
      **Follow-up (2026-10-27), the gaps listed above:** (1) the framework shows by **name** (`source_framework_name` on requirements and declared skills);
      (2) `category` is the planner's choice on start-from-SFIA (validated against the skill categories; the panel has a select); (3) a new **Declared skills**
      panel on `/me` and the worker page declares a skill on WPM's 1–5 or SFIA's 1–7 and shows the native level, the mapping and the framework's wording (5 strings
      in the 12 full locales, unreviewed); (4) requirement wording moved to its own list under the table after a screenshot showed it running off the edge, and
      the declared line lost a double parenthesis; (5) the `/roles` profile select could show blank after seeding (a value set before its options existed): it is
      re-made when the list arrives. **Run:** a real service (throwaway Postgres 18 under Podman) loaded by the real `cargo run -- task import_sfia` from the
      invented fixtures, and `tests/live/sfia.spec.ts` against it (3 passes; screenshots of `/roles` and the declared panel looked at, both after the fixes);
      axe (WCAG 2 A and AA) on `/roles` with the panel and a SFIA requirement, and on `/me` with a SFIA level: no violations; the Keycloak suite
      (`--features keycloak`, 1 passed, a real Keycloak container: it covers token enforcement, not these routes); `gitleaks` 8 from a container over the repo's own
      files (tracked and untracked, not ignored): 7 findings, all in files not changed here and all already reviewed in `.gitleaksignore`. A scan with `--no-git` over
      the whole directory also reads `target/` and `node_modules/` (57 hits, all build output or those same files) and is the wrong mode: the project scans history.
      **Still not done:** a real SFIA download (licensed; none here); axe was automated rules only (no keyboard walk-through, screen reader, dark mode or phone
      width); the new strings are machine-drafted; I did not see the profile-select assertion fail before the fix; the profile's `Source:` line still shows the raw token
      `sfia:picked-skills`.

- [x] WPM-T185 (2026-10-27) **SFIAplus development resources.** *(WPM-R112)* A documented CSV contract and `import_sfiaplus`, resources
      attached to a skill at a level with the source named and the BCS licence recorded; shown as pointers
      in training recommendations, development plans and the skill-gap view; nothing is booked or
      bought. The format is to be agreed with the licence holder before building.
      **Done, on a provisional format:** the task says the format is to be agreed with the licence holder before building; it was built on this repository's own
      CSV contract at the maintainer's instruction, and **the contract is provisional until the holder agrees it**. Contract (`rules::sfia::parse_resources`):
      `skill_code,level,kind,title,provider,url`; `kind` is `typical_task`, `training`, `certification` or `membership`; a level 1 to 7; a web address only if it starts
      `http://` or `https://` (also a database CHECK); a repeat is refused; invented fixture `resources.csv`. Migration `000100` (`sfiaplus_resources`, `retired_in`).
      `import_sfiaplus file: version: licence_checked_on:` refuses a missing licence check, a SFIA skill not in the imported catalogue and a level SFIA does not define
      for it (nothing is written), is idempotent, retires what a newer file drops, and records the `sfiaplus` framework row as `internal_only` with the BCS licence
      holder, reference and check date. Pointers (`controllers/sfia::pointers_for`) attach to a skill by its SFIA code at the SFIA levels that **count as** the
      WPM 1–5 level a need is at; each names its source, kind, SFIA level, provider and address. Shown in `GET /api/workers/{pid}/training-plan`, `/skill-gaps`
      (only for a need the person is below) and `GET /api/sfia/skills/{code}` (per level). UI: a pointers list under the training plan on `/me` and the worker page
      (source named, "nothing is booked or bought", an address that is not http(s) is never linked; 6 strings in the 12 full locales, unreviewed).
      **Verified:** Postgres 18: request test (refusals write nothing, idempotent, the level a need counts as, a retired resource disappears from the plan, the licence
      record), full `--ignored` suite (165), `cargo test --lib` (874), clippy clean; the real `cargo run -- task import_sfiaplus` loaded 4 invented resources and refused a
      skills file given as resources; `pnpm check`, `pnpm lint`, `pnpm test` (218), the full Playwright suite (256 passed, 19 skipped; `skill-gaps.spec.ts` extended).
      **Not verified:** a real `SFIAplus` file (licensed; none here); the pointers were not looked at in a screenshot or run in the browser against the real service (stubbed
      only); no axe check on the pointers list; pointers appear in the training plan and the skill-gap API, but **not on the development-plan (goals) screens** and
      the skill-gap panel in the UI shows them only through the plan; the first-listed source names the group (all pointers in a list share one source today); the
      Keycloak suite was run once earlier in this session and not again after this change.

- [~] (2026-10-27) WPM-T186 **Equality, privacy and documents.** *(WPM-R111, WPM-R113)* Register the level and skill-level scores in the
      scoring register and complete their assessments (WPM-T166); update the DPIA, the record of processing
      and the assessment checklist (licensed content); record what was not verified.
      **Part done (2026-10-27), the documents:** record of processing row 17 (a skill level stated on a framework's own scale; licensed content, which is not
      personal data), DPIA risks R16 (licensed content passed on) and R17 (a mapped level read as a measured score), assessment checklist 1.6 (third-party licensed
      content). Checked: `python3 scripts/check-links.py` (0 dead), `cargo test --lib` (874).
      **Not done, and why:** (1) *the scoring register*: it did not exist when the documents were written; T166 has since landed in part (`rules::scoring::REGISTER`, with S10 for the mapped level
      and its lint), so the level **is** registered, but with no assessment and status `Draft`; (2) *the equality impact
      assessments*: the mapped 1–5 level and the SFIA-based gap and plan views have none, and one is a judgement a person makes with the deployer's data
      (`spec/equality-impact/template.md`, thirteen sections), not something to write here; R17 names it as the further action; (3) whether **erasure removes** a
      declared level was not checked, and the record of processing says so; (4) the licence terms were not read in full; (5) the documents were not reviewed by a data
      protection officer. T186 stays open until T166 lands and the assessments are made.


## Phase 20 — readiness for large medical and governmental organizations (WPM-R114–R123, WPM-D71–D73)

Assessed in [readiness-assessment.md](readiness-assessment.md); specified in [plan.md](plan.md) section L.

- [x] WPM-T187 (2026-10-11) **Readiness assessment.** *(traces to WPM-R114–R123)* `spec/readiness-assessment.md`: the verdict
      (not ready), what is in the repository's favour, a blocker found by probing the running service under
      enforcement, thirteen gaps with evidence, the gates only people can close, and what was not checked.
- [x] WPM-T188 (2026-10-11) **Need-to-know guard.** *(traces to WPM-R114, WPM-D71)* `rules/access.rs`: the table of every `GET` route
      under `/api` (about 150) with its audience, the relations (stranger, in scope, manager, own) and the
      decision, with unit tests and a test that scans the controllers so a new route must be classified and a
      stale entry cannot linger. `need_to_know.rs`: the middleware, inside the sign-in guard, loading the worker
      (or the review's worker) and the caller's relation, including the management chain up to 20 levels and HR
      by membership of the worker's organization. New binary `enforcement_need_to_know` (eleven callers by six
      classes), **mutation-checked** four ways (the level ignored, only a direct manager, HR of any organization,
      no guard). Before and after the same probe: a stranger went from reading sick-leave reasons, time notes,
      applicants and the audit trail to `403` on all of them. **Two older enforcement tests encoded the old
      behaviour and were changed on purpose**: a stranger no longer gets a masked read of a colleague
      (`enforcement.rs`, and the contractor rate in `enforcement_engagements.rs`). Full suites pass: 376 unit, 69
      request, six enforcement binaries. Described in [auth.md](auth.md).
      **Not verified:** the interface against a real policy and real users (it may now show an error where it
      used to show data a person should not have seen), the Keycloak backend (the guard uses the same claims, but
      that suite needs a container), and load (up to a handful of queries per worker-scoped read). **Limits:**
      applicants are not organization-scoped, so HR of any organization reads them; the guard covers reads only.
- [x] WPM-T189 (2026-10-11) **Append-only, hash-chained audit trail.** *(traces to WPM-R115, WPM-D72)* Migration `000055`: columns
      `chain_seq`, `prev_hash`, `entry_hash`; one SQL function defining the hash; a back-fill of existing rows; an
      insert trigger (under a transaction-scoped advisory lock) and a trigger refusing `UPDATE` and `DELETE`.
      `Audit::verify_chain`, `GET /api/audits/verify` (privileged), the `verify_audit_chain` task (exits with an
      error when broken), and a step in the restore drill that checks the restored chain is intact with the same
      head hash. Verified by three request tests (gapless chain and refused `UPDATE`/`DELETE`; a rewritten row and
      a removed row are found, a truncated tail is *not*, and the head hash differs; sixteen overlapping
      transactions on a separate pool make one chain) and the restore drill passing against a seeded source.
      **Mutation-checked** twice (the verifier ignoring the hash; the insert trigger without its lock, which fails
      with a duplicate `chain_seq`). One test gap found and fixed on the way: the application's test pool holds a
      single connection, so the concurrency test now opens its own pool. Documented in [audit.md](audit.md), the
      runbook and the backup document. **Limits, stated:** a superuser can disable a trigger; cutting the tail
      needs an outside record of the head hash; `TRUNCATE` is not blocked; audit writes serialise and can deadlock
      with row locks in opposite order. **Not verified:** throughput under load (WPM-T196); a migration of a large
      existing audit table (the back-fill is one loop in one transaction); the Keycloak suite.
- [x] WPM-T190 (2026-10-11) **No diagnosis in leave.** *(traces to WPM-R118, WPM-D73)* `rules::leave::validate_reason`: a sick-leave
      request with a reason is refused (a blank one is none); other kinds keep theirs. Migration `000054` scrubs
      the reason from existing sick-leave rows and is **one-way** (the text cannot be restored; take a backup
      first). Verified by a unit test, a request test (three wordings refused, blank accepted and stored empty,
      an annual-leave reason kept), **mutation-checked** (removing the check fails the test), and the scrub
      statement run against real rows in a scratch database (a sick row emptied, an annual row kept); the DPIA,
      the record of processing and the checklist say so. **Not done:** time-entry notes and adjustment words are
      free text that could still hold health detail; the service cannot tell, so they stay a deployer's
      training and policy matter. The migration itself was not run on a database with data from an older release.
- [x] WPM-T191 (2026-10-11) **Production refuses insecure data paths.** *(traces to WPM-R116)* `hardening.rs`: classify the connection
      from its URL (verified and encrypted, encrypted, local, plaintext) and the boot decision; wired into the
      boot after the sign-in check; `timeout_request` in `config/production.yaml`. Verified by two unit tests
      (nineteen URLs, including an IPv6 loopback, a socket, a password that looks like a host, and the
      production, override and non-production cases) and by **booting the real binary** in production against a
      non-loopback address: refused with the instruction; started with the override and a warning; a loopback
      address started with neither; the log shows `timeout_request` and `request_id` loaded and a response
      carries `x-request-id`. Documented in [production-readiness.md](production-readiness.md) and the
      deployment document. **Not verified:** a real TLS connection (the test server has no certificate), and a
      request actually hitting the timeout. **Limit:** `require` encrypts but does not verify the server.
- [x] WPM-T192 (2026-10-11) **Encrypted backups.** *(traces to WPM-R117)* `backup.sh` pipes the dump through AES-256-CBC with PBKDF2 (the
      plaintext never touches the disk), writes a `.hmac` tag and a checksum, and refuses without a key unless
      `WORKFORCE_PLANNING_MANAGEMENT_BACKUP_ALLOW_PLAINTEXT=1`; `restore.sh` checks the tag before decrypting and cleans up its temporary
      directory; the restore drill now runs the encrypted path with a key made for the run. Verified by hand on real
      dumps: no key and no flag refuses (exit 2); a short key refuses; the ciphertext begins `Salted__` and holds no
      table names while the plaintext dump holds 34; a right key restores 107 tables; a wrong key, a one-byte change
      and a missing tag each refuse with exit 4 and leave the target empty; a plaintext restore still works with a
      warning; no decrypted file is left behind; the drill passes. **One bug found and fixed on the way:** the
      cleanup trap returned 1 when there was nothing to clean, which would have overridden the exit status of a
      successful plaintext restore. **Not done:** these checks are a manual session, not an automated test in CI
      (the drill covers the happy path every run); authenticated encryption and key rotation are left to the
      platform or a key management service; the cipher is not authenticated, which the tag compensates for.
- [x] WPM-T193 (2026-10-11) **Threat model.** *(traces to WPM-R121)* `spec/governance/threat-model.md`: assets, actors, trust boundaries,
      and twenty-four threats by STRIDE category, each with the control as built and the gap where there is none;
      every control named was exercised in this phase, and what was not checked is marked **not assessed** (the
      interface's session handling, fuzzing, algorithm confusion, server-side request forgery beyond the short
      timeout, a scanner baseline). **Written by the same assistant that wrote the software and reviewed by no
      one else**; an independent team should redo it (WPM-T201).
- [x] WPM-T194 (2026-10-20) **CI hardening.** *(WPM-R119)* Every `uses:` in `ci.yml` and `release.yml` is pinned to the commit SHA its tag
      pointed at, with the version in a comment (Dependabot's `github-actions` entry updates both). `scripts/check-actions-pinned.py`
      runs in the `docs` job and fails on any action that is not a 40-character SHA; shown to fail on an unpinned `actions/checkout@v7`.
      New `secrets` job: gitleaks 8.30.1, downloaded as a release binary and checked against its published SHA-256, over the whole history.
      It found 7 things, all reviewed: test and development fixtures (throwaway RSA keys in a since-removed directory, a made-up
      idempotency key, loco's default JWT secret in the test and development profiles). They are in `.gitleaksignore` with the reason;
      production reads `JWT_SECRET` from the environment. **Not done:** GitHub's own secret scanning and push protection (a repository
      setting); a pull-request-only trigger (the checks run on every push); `zaproxy/action-baseline` is pinned but is a third-party action
      that runs with the job's permissions; the gitleaks job is not yet a required check.
- [x] WPM-T195 (2026-10-20) **Release integrity.** *(WPM-R119)* The `Containerfile`'s two base images (`rust:1`, `debian:stable-slim`) are pinned
      by their index digest. `release.yml` now takes `id-token` and `attestations` write permission, signs the pushed image by digest with
      cosign (keyless, `sigstore/cosign-installer` and `actions/attest-build-provenance`, both pinned to commit SHAs), attaches SLSA build
      provenance pushed to the registry, and runs `cosign verify` (issuer and this workflow's identity) and `gh attestation verify` before the
      release is created, so an image that cannot be verified is not released. How to check an image is in `spec/production-readiness.md`
      (WPM-R87). Verified: the image builds locally from the digest-pinned bases with the version and revision labels set; the workflow
      parses and every action is pinned. **Run on a runner (2026-10-20, v0.1.2):** the signing, attestation and verification steps all passed in the release workflow before the release was
      created. **Not verified by anyone outside the workflow:** the image's package is private, so `cosign verify` and `gh attestation verify` from a
      machine that is not signed in to the organization cannot be tried; making the package public is a decision for the owner, not taken. **Not done:**
      the digests are refreshed by hand (Dependabot does not read a `Containerfile`); the demo and test images in `compose*.yaml` and the CI
      service containers were not pinned (they are now, WPM-T231); no SBOM attestation (the CycloneDX file is attached, not signed); the
      v0.1.0 and v0.1.1 images stay unsigned.
- [x] WPM-T196 (2026-10-20) **Load evidence and bounded views.** *(WPM-R120, WPM-D90)* `scripts/load-test.sh` seeds one organization at 1k, 10k and 50k workers and
      drives four routes with `oha`; the result is in `BENCHMARKS.md`. The whole-organization views grow with the organization
      (capacity 88 → 518 → 2,202 ms) and **at 50,000 workers requests fail** (pool-acquire timeouts, 19 of 39 on the heavy views, 5 on the paged list).
      So `rules::scale` and `controllers::ensure_scale` refused the directory, the capacity view and the plan forecast with a `422` above
      10,000 workers (`WORKFORCE_PLANNING_MANAGEMENT_MAX_ORG_WORKERS`); WPM-T230 then paged the first two, so the guard now covers the plan views only. Verified: 3 unit tests, a request test (refused at a ceiling of 1, answered above), **mutation-checked**
      (removing the check from the directory fails it). **Not done:** one run on one laptop, 8 connections, auth and rate limits off, no repeat; about fifty other
      reads still load a table with `.all()`; the views are refused, not paged or moved into SQL (the proper fix, and a larger job); the count adds a query to
      each; the load test is not in CI. A deployment with more than 10,000 workers in one organization cannot use those three views until it raises the setting after measuring.
- [x] WPM-T230 (2026-10-20) **Read in pages and batches; split the two largest controllers.** *(WPM-R120, WPM-D90)* `controllers/capacity.rs` (1,411
      lines) and `controllers/planning.rs` (1,214) are directories with a file per section; the route-coverage tests follow `mod.rs`. The
      directory searches, orders and pages in SQL; the capacity view reads in batches of 2,000 and sums (`pool_weighted_days`,
      `supply_from_weighted`, a unit test that batches add up to the whole); the plan views read only the planned departments and skills; the
      guard `WORKFORCE_PLANNING_MANAGEMENT_MAX_ORG_WORKERS` now covers the plan views only. Re-measured in `BENCHMARKS.md`: the directory at 50,000 workers went from 1,229 ms
      and failures to 159 ms and none; capacity no longer fails but is still 2.2 s there (3.0 s before it selected six columns and counted days by interval arithmetic). Verified: all 101 database-backed tests, the unit tests, new
      tests for paging order (case-insensitive, **mutation-checked**), text-not-pattern search and manager-name search. **Not done:** the capacity
      view is still linear (the next step is SQL aggregates); the plan views are still read whole and refused over 10,000; the SQL ordering and
      lower-casing is exact for ASCII names and may differ from Rust's for some non-ASCII ones; the search has no index (`strpos` scans the employed
      rows, then pages), fine at the sizes measured.
- [x] WPM-T243 (2026-10-21) **The remaining whole-table reads.** *(WPM-R142, WPM-D97)* `scripts/load-test.sh` gains `LOAD_SURVEY=<paths>` (one timed
      request per route) and `LOAD_PATHS=<paths>` (the load on chosen routes). The survey of 107 parameterless `GET` routes at 200,000 workers found
      four that failed (`IN` list over the bind limit: skill gaps, training demand, contingent, programmes), two of 22 and 36 MB (mentorship overview,
      org chart) and eight over the bar at 8 connections. All now pass: p95 under 250 ms each (capability analysis 240, skills matrix 163, contingent
      107, org chart 52, mentorship 45, training demand 68, skill gaps 73, capability 165, ergonomics 1, training analytics 1, programmes 3), and
      retention 60 (it scanned 4,000,000 time entries: p50 0.5 s in one run, 1.7 s in another; migration 79 indexes it); the standard set still passes (working time p95 964 ms,
      capacity 1,389 ms, the worst). Parity tests: a skill-gap roll-up of merged role and target needs (**mutation-checked**: weakest importance
      wins, the met boundary, the highest level, case-insensitive department), capability (targets, active plans, completed sittings; mutation-checked
      three ways), grouped shares equal one row per person (rule tests), the org-chart limit and size, the mentorship cap, and every soft-deleting
      table indexed. UI: the org chart and the mentorship page say when they show part (two strings in 13 locales, AI-written, not reviewed);
      Playwright 143, vitest 160, svelte-check 0. *Not checked:* routes that take an id; the gap SQL assumes one current PCF role per worker (a unique
      index says so); the unmatched list of the mentorship page is no longer complete by design.
- [x] WPM-T244 (2026-10-21) **The routes that take a worker or a plan.** *(WPM-R142)* `LOAD_SURVEY` and `LOAD_PATHS` accept `{WORKER}` (a worker from the middle of the
      seed) and `{PLAN}`. The survey of 60 such `GET` routes at 200,000 workers found four that read every worker to answer for a few: upline, downline,
      reports and dotted-line (0.54 to 0.60 s for one request). They now read the chain (one manager at a time up; level by level down; only the
      people on the dotted lines): p95 1.4 ms (upline) and 2.5 ms (the others), no failed request. The other 56 answer in under 150 ms for one request
      (plan forecast 98, plan tolerances 143 for one cold request; both measured under load in T239/T243). Test: a manager who has left breaks the chain above
      and below and cannot be a dotted-line manager (**mutation-checked**: with the employed filter removed it fails). *Not checked:* the downline of
      the top manager of 200,000 returned every report before (cost grows with the team, not the organization); closed in the same task by a `limit` (default 5,000, at most 20,000, nearest first) on `downline` and `reports`, the summary and `total` counting everyone and `truncated` saying whether the list is whole (tested); the seed has no
      reporting hierarchy, so the chain walks were measured short.
- [x] WPM-T242 (2026-10-21) **Open escalations on the CEO dashboard.** *(WPM-R141, WPM-D94)* A seventh tile counts the open escalations of the caller's
      organizations (the same `GET /api/escalations?organization=` inbox, one call per organization in scope) with the age of the oldest in calendar
      days, links to Planning, and shows "—" when it cannot be loaded or the caller has no organization in scope (never 0). The third row is now the trend
      (two columns), the insights and the escalations (one each). Three strings in 13 locales (AI-written, not reviewed). Verified: the CEO smoke spec at both
      screen sizes (seven tiles, none clipped, the count, the oldest age, the link), the whole Playwright suite (140), svelte-check 0, 160 vitest, prettier.
      *Not checked:* with the real service; the insights tile is narrower and shows less of each insight than before.
- [x] WPM-T241 (2026-10-21) **CPD: correct and withdraw a requirement from the page.** *(WPM-R139, WPM-D92)* The CPD page lists the defined requirements with
      Correct (name, amount and period; the unit is shown and sent unchanged) and Withdraw (a second click confirms; recorded entries are kept), over the
      existing `PUT` and `DELETE`. Six strings in 13 locales (AI-written, not reviewed). Verified: a Playwright spec stubbing the API (the body sent, the
      first click only asks, the list updates), svelte-check 0, 160 vitest, prettier. *Not checked:* against the real service in a browser; changing the job
      title restriction is not offered (it is sent unchanged).
- [x] WPM-T240 (2026-10-21) **Working time reads a weekly rollup.** *(WPM-R142, WPM-D96)* `time_entry_weeks` (worker, week, recorded minutes) is kept by a
      trigger and backfilled by migration 78; the view names the workers who can be over from a partial index on heavy weeks, sums their weeks, then
      sums their entries over the exact window, so the answer is unchanged. New tests: the window edges, the rollup equals the entries across an
      insert, update, soft delete, restore and hard delete (**mutation-checked**: moving the window edge fails it), and the floor equals the index.
      At 200,000 workers (the load test now records weekdays only, a 40-hour week of 2,400 minutes, and prints p95): working time p50 458 ms, p95 802 ms,
      p99 862 ms, no failures. Worst case, every worker with a 56-hour week (the index prunes nothing): p50 2.1 s, p99 2.7 s. *Not checked:* a real ledger's
      shape; the trigger's write cost at scale beyond the seeding of 4,000,000 entries, which completed.
- [x] WPM-T239 (2026-10-21) **Hold 200,000 workers.** *(WPM-R142, WPM-D95)* Every measured route meets the bar (p95 under 2 s, none failed at 8 connections)
      on `scripts/load-test.sh 200000`: capacity in SQL, the plan forecast and cost in groups, the key-person register and working time read by the
      database, and working time from a weekly rollup (WPM-T240); the ceiling `WORKFORCE_PLANNING_MANAGEMENT_MAX_ORG_WORKERS` defaults to 200,000. The failures first seen were
      mostly the demo profile's single database connection. *Not done:* about 40 other whole-table reads that no measured route uses (not measured here).
- [x] WPM-T238 (2026-10-20) **The key-person register and working time are read by the database.** *(WPM-R120, WPM-D90)* At 50,000 workers both read every
      worker into memory and failed requests (1.3 s and 1.0 s). The register now reads only the people who hold a critical skill at its bar (the employed
      population is a subquery, the same `is_employed_on` rule written in SQL once in `employed_in_scope_query`), their backups and succession plans in
      batches of 5,000, and nobody when no skill is critical. Working time sums the window's minutes per worker in SQL and brings back only those over
      the ceiling, reads only the shifts inside the window of 28 calendar days either side and their assignments in batches, and reads the workers only for those flagged;
      `workers_checked` is a count. The answers are the same. At 50,000 workers with 10,000 holders and 1,000,000 time entries, one request at a time:
      register 1,292 to 65 ms, working time 965 to 117 ms, no failures; at 8 concurrent connections on the laptop that also hosts the database, 516 and
      916 ms, and working time still lost 3 requests to a pool timeout (`BENCHMARKS.md`). Verified: the existing key-person and working-time request tests
      pass unchanged, working time gained two cases (a rest breach alone flags and shows its total; a turnaround outside the window does not), the
      workforce request tests, clippy. `scripts/load-test.sh` now seeds a critical skill and 20 time entries per worker, so both routes do real work.
      **Not done:** working time's aggregate scans every entry in the window and saturates the pool at 8 concurrent requests at this size (a covering index on
      `worked_on` was tried and changed nothing, 877 ms against 916, so it was not kept); capacity remains linear; about 40 other whole-table reads.
- [x] WPM-T237 (2026-10-20) **The dashboard's counts are made by the database.** *(WPM-R120, WPM-D90)* Measured at 50,000 workers, the workforce overview, metrics and
      insights read every worker and failed requests (about 600 ms). `GET /api/workforce-intelligence/overview` now groups in SQL (department, status,
      type, hire date for tenure, one row per manager, a sum for FTE; a manager is named only if employed on the date) and `period_metrics` counts opening,
      closing, starters and leavers in one query and span of control from one row per manager; the definitions (`is_employed_on`, starters, leavers) are
      written once in SQL. Metrics and insights 655 to 51 ms, the overview 561 to 272 ms, no failures (`BENCHMARKS.md`). Verified: two new request tests
      (groups, fte, tenure, a named and an unnamed manager, an earlier `as_of`; opening, closing, starters, leavers across the period edges) that pass
      against the old code and the new, the 106 existing request tests, clippy. **Not done:** the key-person register and working time still read every worker
      and fail at 50,000; the overview still returns one row per manager (unbounded in an organization with very many managers); the module doc's
      "in-process, datasets are small" was true when written and is amended.
- [x] WPM-T236 (2026-10-20) **The CPD overview counts in the database.** *(WPM-R120, WPM-D90)* `GET /api/cpd/overview` no longer reads every worker and
      every CPD entry: per requirement one aggregate query returns who it applies to, who recorded and who verified at least the required amount (the
      definitions of `applies_to`, `in_period` and `progress`, in SQL), the headcount is a count, and only the registrations that are expired or inside
      the warning window are read. The answers are the same. Verified: a new request test with workers of the title (case and spaces ignored), another
      title, one not yet employed, entries of another unit, outside the period and withdrawn, and registrations expired, expiring, valid and for a
      worker not yet employed, **mutation-checked** (`>=` made `>` fails it); the existing CPD ledger test passes; measured in `BENCHMARKS.md`
      (50,000 workers, 323 ms, no failure). **Not done:** the entry side was not exercised at scale (the load test seeds no CPD entries); about forty
      other whole-table reads remain; the job-title match is exact after lower-casing and trimming, as before (ASCII-exact lower-casing in SQL).
- [x] WPM-T235 (2026-10-20) **Escalations of a breached tolerance.** *(WPM-R141, WPM-D94)* [tolerances.md](tolerances.md#escalations). Migration `000077`
      `plan_escalations` (level 1 to 3, open or decided, the status, deviation and limit at raising and at deciding, one open per plan and dimension,
      checked in the database). `rules::escalation`: the three levels, the decisions, `may_raise` (amber or red only, the refusal says which status it
      found), `clean_note` (at most 500 characters, required for a decision), `days_open` in calendar days, `breaches_without_escalation`. `POST
      /api/workforce-plans/{pid}/escalations`, `POST /api/escalations/{pid}/raise-level`, `POST …/decide` (an administrator of the plan's organization,
      the check shared with frozen oversight packs), `GET …/escalations` and the organization inbox `GET /api/escalations?organization=`; in-app
      notification to the organization's administrators on raising and on a level raise (the note is never copied into it); audited. The tolerances view
      carries each dimension's open escalation and `breaches_without_escalation`. UI: an Escalation column on the Tolerances table (escalate with a note,
      raise level, decide with a reason), a flag for red breaches nobody has been asked about, and a history of decided ones; 18 strings in 13 locales
      (AI-written, not reviewed). Verified: 6 unit tests, a request test through all three levels, the refusals, the decision and a second escalation,
      a new enforcement binary `enforcement_escalations` (a member who may write raises, only an administrator decides, another organization sees
      nothing, `decided_by` is the signed-in person), 3 Playwright specs, screenshots looked at, svelte-check 0, 160 vitest. **Also fixed:** the
      `enforcement_oversight_pack` and `enforcement_cutover` binaries were never run by CI; they pass and now are. **Not done:** nothing escalates by
      itself and nothing chases a late decision; levels are generic names, not tied to a role (who is "the board" is the organization's); a decision does
      not change the tolerance or the plan; no notification to the decider when a level is raised beyond the administrators; the inbox is per organization
      and is not on the CEO dashboard; the note is free text and could hold a name (the form says not to, nothing checks).
- [x] WPM-T234 (2026-10-20) **Tolerances on a workforce plan, with red, amber, green.** *(WPM-R140, WPM-D93)* [tolerances.md](tolerances.md). Migration `000076`
      `plan_tolerances` (plan, dimension, limit, amber share; unique per plan and dimension; checked in the database). `rules::tolerance`: the four
      dimensions (time in calendar days, cost and resources in basis points, risk in roles), `assess` (green, amber, red, unknown; a limit of 0 makes any
      deviation red), `overall` (worst wins; unknown ranks above green), and the four deviations, each `None` when it cannot be worked out. The
      forecast, cost and alignment handlers now return their values through `*_value` functions, so a deviation is read off the one definition of each
      figure; alignment also reports how many succession plans it looked at, so "no plans" is unknown and not 0 risk. `GET
      /api/workforce-plans/{pid}/tolerances`, `PUT` and `DELETE …/{dimension}` (audited; access table and OpenAPI entries). UI: a Tolerances table on
      `/planning` with an overall chip and a chip per dimension that is a colour, a shape (● ▲ ■ ?) and a word, with the deviation, limit and amber share
      editable; 17 strings in 13 locales (AI-written, not reviewed). Verified: 12 unit tests on the edges (the amber and red points, a zero limit, small
      limits, unknown never green, an incomplete cost total never "within budget", saturation), a request test that walks one plan through amber, red,
      green and unknown and the refusals, **mutation-checked** (an unknown made green fails both), 2 Playwright specs (statuses and the PUT/DELETE sent),
      screenshots looked at in light and dark, svelte-check 0, 160 vitest. **Not done:** nothing escalates or notifies when a plan goes red (WPM does not
      know who may accept a breach); no history of a plan's status over time; tolerances only on workforce plans, not on capacity, a cutover or a
      programme; quality and benefits (the other project-management tolerances) have no measure here; the risk figure counts critical roles without a
      ready successor and nothing else; `time` measures overdue demand, not a forecast of slipping; the Welsh word for cost is the English one and is allow-listed.
- [x] WPM-T233 (2026-10-20) **CPD: correct a requirement; pace.** *(WPM-R139, WPM-D92)* `PUT` and `DELETE /api/cpd-requirements/{pid}` (the unit
      cannot change; entries untouched; audited `updated` and `withdrawn`). `rules::cpd::pace`: `met`, `not_started`, `on_track`, `behind`, `missed`,
      days left, the amount needed per 30 calendar days (rounded up) and the amount the straight line gives by today, with its basis in the payload; on every
      requirement of `cpd-progress`. UI: a Pace and a Needed-per-30-calendar-days column and the basis line; five strings in 13 locales (AI-written, not
      reviewed). Verified: 5 unit tests on the edges (exactly on the line, one hundredth short, a one-day period, met winning before and after the
      period), a request test (behind, corrected to on track, unit change refused, withdrawn, entry kept), a Playwright assertion, OpenAPI entries,
      svelte-check 0, 160 vitest. **Not done:** the overview (HR's aggregate) has no pace; the UI cannot yet correct or withdraw a requirement (the
      API can); pace ignores that CPD is lumpy by design (WPM-D92 says so); `GET /api/cpd/overview` still reads every employed worker and every entry
      whole (not paged).
- [x] WPM-T232 (2026-10-20) **Links to the learning management system.** *(WPM-R138, WPM-D91)* `rules::lms::parse_template` (https only, one `{course}`,
      no spaces, a real host with no user-info, at most 500 characters) and `course_url` (the id after the URN's first colon, percent-encoded so it
      cannot add a path, query or host); `WORKFORCE_PLANNING_MANAGEMENT_LMS_COURSE_URL` sets the template, unset means no links. `lms_url` appears on a CPD entry from the
      learning system, a worker's training enrolments, a learning-path step, a skill's catalogue course and a cutover role's course. Migration
      `000075` adds `cpd_entries.course_ref`, set by the completion sync and filled for earlier entries from their text. UI: the LMS chip on a CPD
      entry and the course in a worker's training table open the course in a new tab (`noopener noreferrer`); one new string in 13 locales
      (AI-written, not reviewed by a native speaker). Verified: 3 unit tests (including a course id that tries to add a path, query, fragment and
      second host), a request test (no template, a valid one, three unsafe ones), **mutation-checked**, a Playwright spec, **mutation-checked**,
      svelte-check 0, 160 vitest. **Not done:** the link is not followed or checked (the service does not know the course exists there); an
      unreachable or renamed LMS leaves dead links; one template for the whole deployment (no per-organization LMS); links are not on the certificate
      expiry list, the skills-gap plan or an exported CSV.
- [x] WPM-T231 (2026-10-20) **Every container image is pinned by digest.** *(WPM-R119)* The Postgres and Redis service containers in `ci.yml` (twelve), both
      compose files, the Stalwart `Containerfile` (base and `COPY --from`) and the load-test script name `image:tag@sha256:…` (the multi-arch index
      digest, read from the registry; two pulled by digest to check). `scripts/check-actions-pinned.py` now fails on an image reference without a
      digest in a workflow service, a compose file, a Containerfile or a script, and was shown to fail when a digest was removed. Dependabot gets
      `docker-compose` entries. **Not done:** Dependabot does not read a `Containerfile` or a workflow's service images, so those digests are updated by
      hand; a digest pins what the tag was today, it does not say the image is free of vulnerabilities (no image scan runs); the Keycloak image used by
      the tests and the demo was not among the references the checker found (it is started by the test, by tag).
- [x] WPM-T197 (2026-10-20) **Observability.** *(WPM-R122, WPM-D89)* `src/request_log.rs` is the outermost layer: it sets `X-Request-Id` on
      every response (the caller's if plain, else a UUID; checked on a hostile one) and writes one line per request with the id, method, a
      `route` with identifiers replaced by `{}`, the status and the latency. Loco's request logger, which writes the whole URI, is off in
      all four profiles. `tests/request_log.rs` installs a subscriber, sends a name in the query, a UUID in the path, a token and a user
      agent, and fails if any appears in the captured output; shown to fail when loco's logger is switched back on (it logged the UUID).
      `GET /api/audits/export` returns the trail as JSON Lines (resumable by `after`, capped, `X-Next-After`, no snapshot), classified
      Privileged in the need-to-know table and in the sensitive rate-limit class, with a request test, a unit test that the snapshot
      never leaves, and an OpenAPI entry. New CI step. Verified: 577 unit tests, `mod` (98), `enforcement`, `enforcement_expenses`,
      `security` and `chaos` pass; clippy and `cargo fmt --check` clean. **Not done:** the exported fields were not agreed with a real
      monitoring product; no push (webhook or syslog) transport, only polling; the log has no trace or span ids beyond the request id; a
      lowercase word in a path is kept in the log (WPM-D89); the export has no enforcement-matrix test of its own beyond the table entry.
- [x] WPM-T198 (2026-10-20) **Rate limits across instances.** *(WPM-R74)* `spec/operations/deployment.md` gains "Running more than one
      instance": limits are per instance, so a caller gets N times the limit behind N instances (and N times the sensitive limit); three ways
      to restore a real limit (at the proxy or gateway, recommended; divide the settings by N; sticky routing), why WPM has no shared
      counter (it would make the limiter a dependency of every request), the `WORKFORCE_PLANNING_MANAGEMENT_TRUST_FORWARDED` condition, and what does not need
      sharing. `spec/production-readiness.md` points to it. **Not done:** no shared counter; no test (it is guidance); the proxy snippets
      are named, not given for each product.
- [x] WPM-T199 (2026-10-20) **Least-privilege database roles.** *(WPM-R123)* `postgres-roles/roles.sql` (idempotent) makes `wpm_migrator` (owns and
      changes the schema) and `wpm_app` (rows and sequences only; no create, alter, drop or truncate; no update, delete or truncate on
      `audit_logs`). `scripts/verify-db-roles.sh` migrates as the migrator, shows the runtime role refused nine schema and audit
      changes, then runs every request test (97) as `wpm_app`, each on its own clone of the migrated template database: 95 pass and the 2 tests
      that deliberately tamper with the audit trail are refused by the database. New `api-roles` CI job. `config/test.yaml` gained
      `WORKFORCE_PLANNING_MANAGEMENT_TEST_FRESH_SCHEMA` and `WORKFORCE_PLANNING_MANAGEMENT_TEST_TRUNCATE` (both default on, so nothing else changes). Guidance in `deployment.md`
      ("Database roles"). Verified: the script passes three times locally against Postgres 18. It first showed that the suite resets data
      by recreating the schema, which the runtime role must not do, hence a clone per test. **Not done:** the other DB-gated binaries
      (enforcement, security and so on) were not run as `wpm_app`; the backup and restore role is not defined; the extensions are
      created by an administrator, not by `roles.sql`; row-level security and per-table grants narrower than read-write are not attempted.
- [x] WPM-T200 (2026-10-20) **Token age and revocation.** *(WPM-R72)* `auth::check_token_lifetime` refuses a token whose `exp - iat` exceeds
      `WORKFORCE_PLANNING_MANAGEMENT_MAX_TOKEN_LIFETIME_SECONDS` (default 86400; `0`/`off` removes it) or that has no `iat`, with a `401` that names neither limit nor
      token; both backends (PASETO and Keycloak/Entra) call it after signature and expiry. `spec/auth.md` "Token age and revocation" states
      that revocation is by lifetime and key rotation (there is no list and no introspection) and what the identity provider must do.
      Verified: 3 unit tests of the rule and one per backend; the 10 `enforcement*` binaries and `oidc_entra` pass. The test tokens
      (11 files minted ten thousand million seconds ahead) now live an hour and are issued now. **Not verified:** against a real Keycloak
      (the CI `api-keycloak` job does, and issues five-minute tokens). **Not done:** no revocation list, no `sid` check, and the 24-hour default is a
      judgement: a provider issuing longer tokens must raise the setting.
- [ ] WPM-T201 **Independent penetration test.** *(WPM-R121)* A person's task, recorded here when done. **Not done.**
- [ ] WPM-T202 **Independent accessibility audit.** *(WPM-R121)* A person's task. **Not done.**
- [ ] WPM-T203 **Gates refresh.** *(WPM-R121)* Fold T201, T202 and the existing WPM-T132 gates into one list and keep the
      assessment current when any of them closes. **Not done.**

## Phase 21 — self-service, requests and workplace health requirements (proposed WPM-R124–R130, WPM-D74–D77)

Specified in [self-service-and-worker-requests.md](self-service-and-worker-requests.md) and
[plan.md](plan.md) section M. **Proposed, not built.** The two bounded exceptions (WPM-R125, WPM-R128) need the
deployer's lawful basis and impact assessment before they are switched on.

- [x] WPM-T204 (2026-10-11) **Spec round.** *(traces to WPM-R124–R130, WPM-D74–D77)* The topic note, the plan section and these
      tasks; the two conflicts with earlier decisions named and bounded. **Not reviewed by a data protection
      officer, an occupational-health adviser or an employment lawyer.**
- [x] WPM-T205 (2026-10-11) **The `/api/me` write allow-list.** *(traces to WPM-R130, WPM-D76)* `rules::self_service::WRITES` and `is_write`; the sign-in
      guard skips the policy's action check for those routes only and still requires a valid token; the `me`
      controller resolves the person from the token alone. Unit tests, including a scan of the controller so a
      write route not on the list, or an entry with no route, fails the build. New binary `enforcement_me`.
      **Mutation-checked** three ways (no allow-list in the guard; any contact changeable through `/me`; the list
      widened by a `POST`). Documented in [auth.md](auth.md). **Limit:** the unit scan reads source text; a route
      added by a different mechanism than `.add(` would escape it.
- [x] WPM-T206 (2026-10-11) **Contact details.** *(traces to WPM-R124)* Migration `000056`, `rules/contact_details.rs` (shape only: lengths,
      telephone characters and 5 to 15 digits, an e-mail's outline, a two-capital-letter country), `GET`, `PUT`
      and `DELETE /api/me/contact-details`, and `GET /api/workers/{pid}/contact-details` for HR and payroll (the
      worker and privileged callers only; a read by anyone but the worker is audited). Replaced as a whole, no
      history kept, audit without values, exported and erased with the worker. Verified in `enforcement_me`: bad
      shapes refused naming the field; the audit holds the events and no value; a neighbour refused; the export
      includes it. **Not done:** telling payroll that an address changed (the audit records it; no notification
      is sent); a retention schedule for the table (it goes with the worker's erasure).
- [x] WPM-T207 (2026-10-11) **Emergency contacts by the worker.** *(traces to WPM-R124)* `GET`, `POST`, `PUT`, `DELETE /api/me/emergency-contacts`, reusing the existing
      rules (a limit of five, a ranking, an audit with no detail) by splitting the HR handlers into shared
      functions. Verified: a worker writes their own; a neighbour sees none and cannot change or remove one (404);
      the limit holds; HR still reads them through the existing route; the HR write route stays HR's.
- [x] WPM-T208 (2026-10-11) **My time-off.** *(traces to WPM-R129)* `rules/time_off.rs` (balances per kind and year: allowed, subtracted, taken,
      booked, requested, remaining, and what would remain if requests were approved; a kind with no allowance has
      no remaining figure; past absence by year and kind) and `GET /api/me/time-off?year=`, in calendar days,
      the caller's own, no reason for sick leave, no rate or score. Unit tests at each boundary and a request test
      in fixed past and future years. **Found on the way (new task WPM-T216):** under the reference policy a
      worker cannot request their own leave, because the request is a write only HR may make; this view shows
      requests but cannot create one.
- [x] WPM-T209 (2026-10-11) **Resignations: pure core.** *(traces to WPM-R127, WPM-D77)* `rules/resignation.rs`: the states (logged, withdrawn, accepted,
      rescinded) and who may move them (a worker withdraws only while it is logged; only a person accepts or rescinds);
      the earliest last day from the notice in calendar days (default 28, 0 to 366); a proposal must allow the notice;
      an agreed day between the day logged and 366 calendar days on; a reason optional and from a closed list of eleven
      (no health reasons, no free text); and a summary that withholds a department below the floor and its split by
      reason unless every cell reaches the floor, so a hidden cell cannot be worked out. Seven unit tests.
- [x] WPM-T210 (2026-10-11) **Resignations: records and API.** *(traces to WPM-R127)* Migration `000057` (`resignations`, one open per worker), the worker's side under
      `/api/me/resignation` (log, withdraw, read), and `/api/resignations` (list, summary, accept, rescind) and
      `GET /api/workers/{pid}/resignation`. **Accepting records the agreed last day and opens the leaver process
      (the movement, with its dated checklist) and tells the worker in one transaction; it does not end employment**
      (verified: the worker is still active afterwards). The manager is told it was logged and never the reason; the
      reason is visible to the worker only and in aggregates; audit entries hold none. Exported and erased with the
      worker. Verified in `enforcement_me` by a full scenario (notice and reason refused, one open at a time, manager
      and HR see no reason, a stranger and a manager are refused the list, withdraw then log again, only a person
      with authority accepts, the movement exists and is cancelled on rescind, the aggregate withholds a small group),
      **mutation-checked** three ways (the manager sees the reason; no notice check; acceptance opens no record).
      The movement logic was split into a shared function. **Differs from the plan:** "sets the engagement end" is not
      done, because a permanent engagement has no end date and moving a contingent one earlier is a shortening, not an
      extension; the leaver record carries the agreed day. HR who decides need the `hr` attribute **and** a membership
      in the organization. **Not done:** a screen, a reminder before the agreed day, and the floor is the pulse
      survey's fixed 5, not configurable.
- [x] WPM-T211 (2026-10-11) **Flexible working: pure core.** *(traces to WPM-R126, WPM-D77)* `rules/flexible_working.rs`: nine states and exactly the moves between them (tested over every
      state and action), the decide-by date in calendar months with a month-end clamp, overdue only for a request still
      waiting, the request limit over 12 calendar months ignoring withdrawn ones (zero for none), the appeal window in
      calendar days, request validation, and a closed list of refusal reasons a deployer can replace. Nine unit tests.
- [x] WPM-T212 (2026-10-11) **Flexible working: records, API and reminders.** *(traces to WPM-R126)* Migration `000058`, the worker's side under `/api/me/flexible-working` (ask, list, withdraw, respond to a
      counter-proposal, appeal) and `/api/flexible-working` (the queue, decide, decide an appeal) with `GET
      /api/workers/{pid}/flexible-working`. Configurable by the deployer: decide-by months, requests per year, appeal
      window, refusal reasons. The decider is the worker's line manager (anywhere up the chain) or a privileged
      caller, **never the worker**; an appeal is decided by **someone other than who refused**; the manager is told of
      a request and of an appeal, the worker of every decision; the audit names events and holds no text; exported
      and erased with the worker. **An approved change of hours is a proposal (`hr_to_apply_fte_percent`, the
      counter-proposal's hours after an acceptance); the contract is not changed** (verified). Verified in the new
      `enforcement_flexible` binary (the reference policy plus the one rule a deployer would add to let managers
      write), **mutation-checked** four ways (no decider check; the same person decides the appeal; the first ask's
      hours applied after a counter-proposal; no request limit). **Differs from the plan:** "reminders" are the
      `overdue` flag and `?overdue=true` list, not a scheduled task that notifies. **Not done:** that scheduled
      reminder; a screen; the defaults (two calendar months, two requests a year, 14 calendar days) are starting
      points modelled on common rules and are **not verified against any jurisdiction**.
- [x] WPM-T213 (2026-10-11) **Equality monitoring.** *(traces to WPM-R125, WPM-D74)* `rules/equality_monitoring.rs` (the gate; the deployer's categories, validated; the
      aggregate with a floor; completeness), migration `000059`, `controllers/equality_monitoring.rs`, the worker's
      routes under `/api/me/equality-monitoring`, and `GET /api/equality-monitoring/summary` (privileged, audited).
      **Off unless `WORKFORCE_PLANNING_MANAGEMENT_EQUALITY_MONITORING_BASIS` records the lawful basis; categories alone switch nothing on; a basis
      with no valid categories stops boot; WPM ships no classification.** Only the worker reads their own answers; the
      subject-access export gives them to the worker and a note to anyone else; no audit entry carries a value; erased
      with the worker; a unit test scans the source so no other code names the table. Verified in the new
      `enforcement_equality` binary (off then on in one process; refusals and limits; the aggregate with cells under
      the floor withheld and the department breakdown withheld unless every cell passes; the export; withdrawal; erasure),
      **mutation-checked** (the gate; the floor, caught in both the integration test and the unit test; the export).
      The DPIA (R13), the record of processing, the regulatory note, the equality impact register and the deployment
      document say so. **Not verified:** the interface (none); the categories a real deployer defines; and the legal
      basis, which is the deployer's. **Known limit:** a department breakdown is all-or-nothing, so a deployer with one
      small department sees only organization-wide figures.
- [x] WPM-T214 (2026-10-11) **Workplace health requirements.** *(traces to WPM-R128, WPM-D75)* `rules/health_requirements.rs` (the gate; standing against a due date and a reminder
      window in calendar days; cleared as a yes or no; applicability by department; the re-check date; validation;
      a compliance aggregate with a floor), migration `000060` (`health_requirements`, `worker_health_records`: a status token
      and two dates, **no column for a diagnosis, product, batch or exemption reason**), `controllers/health_requirements.rs`, the
      worker's view under `/api/me/health-requirements`. **Off unless `WORKFORCE_PLANNING_MANAGEMENT_HEALTH_REQUIREMENTS_BASIS` records the lawful basis.**
      **Written only by an occupational-health role:** a new, narrow mechanism, `rules::self_service::ATTRIBUTE_WRITES`, lets a token
      carrying `occupational_health=true` past the HR-only write policy for exactly two routes, and the handler checks the attribute
      again so HR, the service and an administrator are refused. A manager (their reports) and HR get **cleared or not cleared** and
      never the status (checked key by key and by word); the detail is occupational health's and each read is audited; no audit
      entry carries a status; exported to the worker alone; erased with the worker; two unit tests scan the source (nothing else
      names the table; the attribute list matches the routes). Verified in the new `enforcement_health` binary, **mutation-checked**
      five ways (anyone with write rights may record; the manager's list carries the status; no attribute-scoped write in the guard;
      HR may read the detail; the gate ignored). The DPIA (R14), the record of processing, the regulatory note, the domain model, the
      authorization document and the deployment document say so. **Differs from the plan:** "reminders to the worker" are the
      `reminder` flag in their view, not a scheduled notification. **Not verified:** the interface (none); any real occupational
      health arrangement; what a deployer's own rule does with "not cleared" (the software only reports it); and the legal basis,
      which is the deployer's.
- [x] WPM-T215 (2026-10-21) **My details screen, translations and verification.** *(WPM-R124–R130)* `/me/details`, linked from `/me`: contact details (replaced as a whole,
      removable), the emergency contacts component, time off (balances, this year's requests with cancel, past absence, a leave request with no reason field for sick
      leave), flexible working (new request, accept or decline a counter-proposal, appeal a refusal, withdraw, the decide-by date and "overdue"), a resignation (a second
      click to send, withdraw while logged), equality monitoring (off says so; answers changed or taken back one at a time or all) and workplace health requirements
      (off says so; own standing, dates, "cleared" or "not cleared", reminder). Everything is the caller's own through `/api/me`: no worker id is ever sent. 86 strings
      (the page, 9 contact fields, and 8 `values` tokens the vocabularies lacked) in the 13 `-001` locales, written by the assistant and **not reviewed**; the equality and
      health notices are the service's own English text. Playwright `my-details.spec.ts` (7 tests: what each panel sends, the resignation confirmation, the off states,
      no worker record) plus four screenshots read in light and dark at 1280 and 390 px (a phone showed the time-off headings breaking mid-word; the table now scrolls).
      Full suites: Playwright 150, vitest 160, svelte-check 0, prettier clean on `src`. *Not checked:* the page against the real API (the API is stubbed; `enforcement_me`
      covers the routes); a screen reader; right-to-left layout of the new page in Arabic and Urdu (strings only); equality categories and values show as the deployer wrote
      them; the leave-request kinds, flexible-working kinds and resignation reasons are copied into the page from the service's lists.
- [x] WPM-T216 (2026-10-11) **Self-service leave requests.** *(traces to WPM-R129, WPM-R130)* `POST /api/me/leave-requests` and `POST /api/me/leave-requests/{pid}/cancel` on
      the allow-list, sharing the HR route's validation (the balance, a valid span, no reason on sick leave).
      `rules::time_off::can_worker_cancel`: a request awaiting a decision can be cancelled at any time, an approved one
      only before it starts (its days come back); started or finished leave, and one already refused or cancelled, is
      HR's. A worker still cannot approve their own request. Verified in `enforcement_me`, **mutation-checked** twice
      (no cancellation rule; a request of anyone's cancellable).
- [x] WPM-T217 (2026-10-12) **Redis cache, non-personal lookups only.** *(traces to WPM-D78)* Loco's cache provider is now Redis
      in production (`REDIS_URL`) and the demo compose file, and stays in memory in development and test; the `cache_redis`
      feature is on. `src/shared_cache.rs` is a closed list of what may be cached (`Namespace`: organization names, course
      names, ESCO occupation searches), bounded to 250 milliseconds a call and **failing open** (a down Redis is a miss),
      with versioned, generational keys; the ESCO import bumps its generation. Person and worker names never take this
      route. Boot refuses a plaintext `redis://` to another host in production (`WORKFORCE_PLANNING_MANAGEMENT_ALLOW_PLAINTEXT_REDIS` overrides).
      **A flaw found and fixed on the way:** the database transport check treated any host starting `127.` or equal to
      `localhost` prefixes as local, so `127.0.0.1.example.com` skipped the TLS requirement; both checks now parse a
      loopback address. Verified against a real Redis 7 in Podman (`WORKFORCE_PLANNING_MANAGEMENT_TEST_REDIS_URL`): a value shared between two
      handles, invalidation reaching both, an unreachable Redis a quick miss; the running service writing
      `wpm:v1:esco_occupations:0:…` to Redis and answering a repeat search from it; unit tests for the list, keys,
      the person/worker rule, and the URL checks. **Mutation-checked** three ways (ESCO never stored; the generation ignored;
      person names shared), each making a test fail. CI runs a Redis service. **Four gaps found by checking, then closed:** (1) *TLS did not work*: Loco's
      Redis client is built with no TLS, so the documented `rediss://` could not connect; `redis` is now a direct dependency with
      rustls, and (2) because two rustls crypto providers are in the build and none is chosen, a TLS connection **panicked**;
      `shared_cache::install_tls_provider` now chooses `ring` before Loco opens the cache. Verified against a Redis 7 with
      a password and a certificate from a throwaway CA: the password works, a wrong or missing one is a quick miss, `rediss://`
      connects, and the same server is refused when its CA is not trusted; the production configuration was booted for real with a
      password Redis and a TLS Redis (healthy), with a plaintext remote Redis (refused) and with no `REDIS_URL`. (3) *The stale
      `Cargo.lock`* is regenerated (it now passes `cargo metadata --locked` in the repository itself). (4) *`REDIS_URL` is optional*
      in production: unset, the cache is in memory per instance and the boot logs a warning. (5) The name-lookup path is covered by
      `tests/shared_cache_upstream.rs`, which runs a stub sibling service over real HTTP: an organization name is fetched once and
      shared, one cached elsewhere needs no call, a person's name is found in no shared namespace, and a sibling that is down is a
      miss; **mutation-checked** three more ways (person names shared; never stored; never read). **Not verified:** a managed
      Redis service (cluster, sentinel, ACL users) was not tried; the password and TLS tests need `WORKFORCE_PLANNING_MANAGEMENT_TEST_REDIS_*` variables and
      a certificate authority, so CI runs the plain Redis tests only; nothing else is cached yet.
- [x] WPM-T218 (2026-10-11) **Pages for the roles.** *(traces to WPM-R131, WPM-D79)* `locales/en-gb-oxendict/for/<role>/index.md` for ten roles
      (seven chief roles, strategy, security, and governance, risk, compliance), each with a `README.md` symlink, and
      `locales/en-gb-oxendict/for/index.md`; the spec topic is `spec/locales-x-for-roles/`. Each page was written from the specification and
      limited to what is built (key-person risk, the contingent trend and the conversion interface are said to be planned). Verified: the link, days
      and status checks pass. **Not verified:** no person in any of these roles reviewed a page; the facts were read from the spec, not
      re-proven by running the software; only one locale exists.
- [x] WPM-T219 (2026-10-11) **Role pages in the other locales.** *(traces to WPM-R131, WPM-D79)* The ten pages and the index in `en-001`, `en-us`,
      `en-gb` (spelling only), `zh-cn`, `hi-in` and `cy-gb` (translated, one at a time), with `zh-001`, `hi-001` and `cy-001` copied from them. Each
      folder has `index.md`, a `README.md` symlink and a `.locale-peer-id` identical across locales. Verified by a script: every locale has every file,
      the same link targets, headings and table rows as the source, and the same peer ids; the link and days checks pass. **Not verified:** no native
      speaker reviewed the Chinese, Hindi or Welsh text, which was written by an AI and says so on each page; slugs are the same in every locale, not
      native-script; the spelling conversions were checked by search, not by a reader.
- [x] WPM-T220 (2026-10-11) **Role pages in the remaining content locales.** *(traces to WPM-R131, WPM-D79)* The ten pages and the index translated, one
      language at a time, into `de-de` (copied to `de-001`), `es-es` (copied to `es-001`), `fr-001`, `pt-001`, `id-001`, `ru-001`, `ar-001`, `bn-001`
      and `ur-001`, with the same files, peer ids and note as T219. Verified by a script: every folder has every file, the same link targets,
      headings and table rows as the source and the same peer ids; the link and days checks pass. **Not verified:** no native speaker reviewed any
      translation (each page says an AI wrote it); the right-to-left pages (Arabic, Urdu) were not rendered, so their layout is unchecked; role
      names are translated by meaning and may differ from the titles a deployer's organization uses.
- [x] WPM-T221 (2026-10-11) **The UI sends an Idempotency-Key.** *(traces to WPM-R132, WPM-D80)* `api()` in the UI's client adds the header to every
      method but GET, HEAD and OPTIONS, new for each action and reusable on a retry (`idempotencyKey`); `newIdempotencyKey()` falls back to 128
      random bits where `crypto.randomUUID` is missing; the proxy forwards only a plain 16 to 64 character token (`src/lib/idempotency.ts`). 11 unit
      tests (`tests/unit/idempotency.test.ts`), **mutation-checked** four ways (no header; header on reads; a retry's key ignored; the proxy
      forwarding anything), each failing a test. **Not verified:** the browser tests (Playwright) were not run; no real API was called; one
      unrelated unit test (`untranslated.test.ts`, server tokens for equality-monitoring categories with no translation) was already failing
      before this change and still fails. **Not done:** the API ignores the key (WPM-T222).
- [x] WPM-T222 (2026-10-11) **The API recognises a repeated Idempotency-Key.** *(traces to WPM-R132, WPM-D80)* Migration `000064` `idempotency_keys` (caller, key,
      fingerprint, status, content type, response; unique per caller and key); `src/rules/idempotency.rs` (key shape, a length-prefixed SHA-256
      fingerprint of method, path with query and body, what is stored, and the decision: run, replay, clash, wait, take over; 10 unit tests);
      `src/idempotency.rs`, a middleware inside sign-in and need-to-know. Replay, `422` for a different request or a malformed key, `409` while the
      first is running, take-over of a claim older than 300 seconds, failures not kept, expiry after one calendar day, and nothing for a read or a
      keyless request. **Verified** by a request test and by the conversion enforcement binary (the worker, a neighbour and a manager outside the
      chain, sending the proposing manager's own key and request, get `403` and not the stored `200`; HR gets `422`, not a replay). **Mutation-checked**
      five ways (key not tied to the caller; fingerprint ignored; failures stored; never purged; take-over disabled), each failing a test. Also
      the OpenAPI document: a `components` section (the `Idempotency-Key` parameter, the replay header, the `409` and `422` answers, schemas for the
      funding and contingent answers), the key added to every operation that changes something by code, and 4 tests (every `$ref` resolves, only a
      change takes the key, the parameter matches the rules, the funding schemas exist), **mutation-checked** three ways. **Not verified:** behaviour with
      several instances at once or two truly concurrent requests under one key (the claim is a single `INSERT ... ON CONFLICT`, reasoned and not
      raced by a test); a response over 256 KiB is not kept; the UI was not run against this API; the OpenAPI schemas cover only the funding and
      contingent answers, not every older endpoint.
- [x] WPM-T224 (2026-10-11) **A mail server for the demo.** *(traces to WPM-D81)* `deploy/stalwart/` (a `Containerfile` on
      `stalwartlabs/stalwart:v0.16.26` plus the CLI `1.0.13`, `entrypoint.sh`, `plan.ndjson`), a `stalwart` service in `compose.yaml`
      (SMTP on `127.0.0.1:1025`, the management and JMAP port on `127.0.0.1:8025`, healthy only once the plan is applied) that the
      API waits for, `SMTP_HOST` and `SMTP_PORT` for the demo configuration, and `scripts/demo-mailbox.py` to send a test message and
      read the inbox. **Verified by running it (podman 5, Apple silicon):** from nothing the container is ready in about 6 seconds;
      a message to `anyone@wpm.test` over plain SMTP is accepted and read back over JMAP; a message to `someone@example.com` is
      refused with `550 5.1.2 Relay not allowed`; a container restart converges (3 updated, 0 created) and keeps the mail;
      `podman compose up -d stalwart` reports it healthy; the API starts in the `demo` environment with `SMTP_HOST` and `SMTP_PORT`
      set. **Not verified:** that the API itself delivers a message through it (no feature of the service sends email yet: it
      keeps in-app notifications), so delivery was shown with a standard SMTP client only; the full `podman compose up
      --build` of the API image; IMAP, STARTTLS or TLS on any port (the server has a placeholder certificate and the demo uses
      none); other CPU architectures (the CLI binary was copied from the image on this machine, the image is multi-architecture);
      Docker. Found on the way: Stalwart 0.16 starts in a setup mode with no listeners, so the server must be restarted once after
      its setup call, and the CLI needs a writable cache directory (it failed with `Permission denied` as a non-root user).
- [x] WPM-T223 (2026-10-11) **The security-testing brief in every locale, and translated slugs.** *(traces to WPM-R131, WPM-D79)* The page
      `for/independent-security-tester/` (a brief for commissioning an independent test; WPM-T201 stays open) added to every locale: copied or respelled for
      `en-001`, `en-us` and `en-gb`, translated one language at a time for the rest, with the five copy locales recopied. **Slugs are now per locale:** in
      the twelve translated languages (seventeen folders) all eleven page folders are renamed to native-script names and every link between pages, and in
      each locale's index, is rewritten. Verified by a script: every locale has exactly its eleven folders, each with `index.md`, a `README.md` symlink and
      the shared `.locale-peer-id`; link targets, headings and table rows match the source once the slugs are mapped back; the copies equal their sources; the
      link and days checks pass. The brief's folder in each translated locale was then renamed to the translation of the topic, "Independent security testing", and not of the English folder name (`独立安全测试`, `unabhängige-sicherheitsprüfung`, `اختبار-الأمن-المستقل`). **Not verified:** no native speaker reviewed any translation or slug (the right-to-left pages were not rendered); non-ASCII
      folder names were created on macOS and have not been checked out on another platform or served over a web path; the French slug avoids an apostrophe
      (`dinformation`) on purpose; the English `Independent security tester` slug names a role while the page is a brief, which the user chose.
- [x] WPM-T225 (2026-10-18) **Export a table as CSV, TSV or Excel.** *(traces to WPM-R133, WPM-D84)* `@lilydesignsystem` calendar 0.6.0,
      data-grid 0.10.0, gantt-chart 0.7.0 and kanban-board 0.7.0. `DataTable.svelte` offers TSV and a Copy button beside CSV and Excel on tables
      with an export name, a labelled pager, a column select for the search, and uses the grid's `emptyValue` and locale sorting in place of its own
      code. Its labels are now built in `src/lib/data-table-labels.ts` (pure) and gain `filterAnnouncement`; eight keys (`dataTable.exportTsv`,
      `copy`, `copied`, `copyFailed`, `pagination`, `searchField`, `searchAllFields`, `filtered`) in all 12 `-001` locales (AI-written,
      unreviewed). **Found by auditing what each export holds, and fixed:** the metrics export had an empty Value column (a cell snippet exports
      nothing), the pay-band export had bare minor units with no currency, and the training-analytics completion export lacked its workings; each
      now has an `exportValue`. **No action column** exists on the five export tables, so nothing needed `exportable: false`; a future one must
      set it. Verified: svelte-check 0 errors; 145 unit tests, including each locale's bundle against the grid's `missingLabels` (it failed
      13 tests when a label was removed) and the exact list of tables that pass `exportName` (it failed when one was renamed); 130 Playwright
      specs, including TSV, Excel and Copy from `cpd-overview` and `tests/e2e/export.spec.ts` (metrics value column and dashes, pay bands with
      currency; both failed when the `exportValue` lines were removed). **Not verified:** that export covers every page of the filtered rows and
      not only the visible page; the `.xlsx` was checked for its name, not opened; no screenshots of the new select, pager or buttons in any locale
      or on a phone; training-analytics and contingent-departments exports were not downloaded; that `pay-bands` names no one was taken from its
      name; the grid's development warning for missing labels was not read in a browser console.

- [x] WPM-T226 (2026-10-19) **Worker matcher crate.** *(traces to WPM-R134, WPM-D85)* New crate
      `workforce-planning-management-matcher` in `workforce-planning-management-matcher-with-rust/` (own `[workspace]`, no database, no clock;
      deps `chrono`, `serde`, `strsim`, `thiserror`, `unicode-normalization`). `WorkerRecord`, `MatchingEngine`, `MatchConfig` (default, `strict`,
      `lenient`; serialises; validated), `Decision` (`match`/`review`/`no_match`/`insufficient`), `Basis`, `Breakdown`, `NicknameTable`, a normalizer
      (diacritics, email with opt-in Gmail folding, phone to `+digits`, worker number, Soundex) and a scorer; batch `match_one_to_many` and
      `rank_one_to_many`. Pins: unknown is `null` not zero; below `min_fields` is `insufficient`; the same worker number matches only within one
      organization; a different date of birth or a different number in the same organization caps `match` at `review`; `Debug` shows no values;
      the result is symmetric. Verified: 37 unit tests, 7 contract tests and 1 doctest pass; clippy `-D warnings` and `cargo fmt --check` clean;
      four mutations (cap removed, `min_fields` ignored, organization ignored, match threshold unreachable) each failed at least one test.
      **Not done:** the service does not call it (no import or merge wiring, no endpoint); published to crates.io as 0.1.0 on 2026-10-19; no fuzz or property tests;
      the thresholds and weights were tuned on no data, real or synthetic, and the nickname table is English only; no benchmark; no address, no
      transliteration across scripts (a Cyrillic and a Latin spelling of one name will not match).

- [x] WPM-T227 (2026-10-19) **Data-table labels fall back to the Lily label pack.** *(traces to WPM-R135, WPM-D86)* `src/lib/data-table-labels.ts`
      gains `loadPack`, `packLocale` and `withPackFallback`; `DataTable.svelte` loads the pack for `i18n.locale` and lays the catalogue's labels over
      it. Pins: the catalogue wins; a key the catalogue names as undefined stays unset; a regional locale uses its language's pack; each of the
      13 content locales has a pack (loaded lazily, one chunk each). `vite.config.ts` inlines the package for
      Vitest because its `dist/index.js` imports `./label-pack` without an extension. Verified: vitest 160 pass, `svelte-check` 0 errors, build
      and all 135 Playwright specs pass. **Not done:** no check of what a reader hears from the pack's wording, and the packs are unreviewed
      machine drafts; the pack's other helpers (kanban, calendar, Gantt) are not used here.
- [x] WPM-T228 (2026-10-20) **Possible-duplicate check.** *(traces to WPM-R136, WPM-D87, WPM-R134)* The service depends on
      `workforce-planning-management-matcher` 0.1 from crates.io. `src/rules/duplicates.rs` (pure: `split_name`, `possible_duplicates`),
      `src/controllers/duplicates.rs` (`POST /api/workers/possible-duplicates`), the route in `app.rs`, and the OpenAPI entry (the
      route-coverage test caught its absence). Pins: a name alone is `review`; the same number in one organization is `match` with basis
      `worker_number`; another organization's number is no evidence; one word lists no one; at most 10; no email, phone or birth score in
      the answer; read-only. Verified: 9 unit tests and 2 request tests pass; the whole unit suite (570), `mod` (97), `enforcement`,
      `enforcement_expenses` and `security` pass against Postgres 18; clippy `-D warnings` and `cargo fmt --check` clean. **Not done:** no UI
      (the hire form does not call it), no match-on-import, no merge, no per-organization thresholds; not exercised with signed-in callers of
      differing scope (the scope and `Read` checks reuse the directory's, but no enforcement-matrix test covers this route).
- [x] WPM-T229 (2026-10-20) **Chaos testing.** *(traces to WPM-R137, WPM-D88)* `tests/chaos.rs` (own binary, `#[ignore]`d; tokio dev features
      `io-util`, `sync`, `time`): a TCP proxy to Postgres with modes pass, reset, blackhole and slow; a baseline write; reset and blackhole
      each checked for a bounded `5xx` that leaks nothing, no leftover row, and recovery; a slow database; then a seeded monkey of 30 rounds
      of 3 writes in a random mode. Asserts every status is `200` or `5xx`, no leak, workers present are at least the successes and at most the
      attempts, and each has exactly one `created` audit row. New CI step in `api-db`. Verified: passes with three different seeds
      (about 20 seconds each; 54, 39 and 54 of 90 writes succeeded); clippy and `cargo fmt --check` clean. It first failed, and the
      cause is recorded in WPM-D88 (a silent database holds a pool slot until the socket dies). **Not done:** no mutation check that the
      atomicity assertion fails when a write is deliberately split; faults on Redis, the identity service and the mail server are not
      injected; the monkey's requests run one after another, not concurrently; no latency percentiles; only `POST /api/workers`
      is written under fault.
- [x] WPM-T245 (2026-10-21) **API versioning by header, stated and guarded.** *(WPM-R143, WPM-D98)* The behaviour was built in `src/version.rs` from the
      start; this records it as a requirement and a decision, and adds a test (`version::tests::no_route_carries_a_version_segment`) that fails if any
      path in the OpenAPI document is `/api/v<digits>/…`. **Not checked:** the test reads the documented routes, not the router, so an
      undocumented versioned route would not be caught.

## Phase 22 — code quality (assessed 2026-10-21; [plan.md](plan.md) section O)

No new requirement: each task restores a rule in `AGENTS/`. The four defects come first.

- [x] WPM-T246 (2026-10-21) **Training-plan writes name who made them.** *(WPM-R15, WPM-R16)* `controllers/training_plan.rs`
      `add_course`, `remove_course` and `set_hours` take the caller and write an audit row (`skill_course` created and
      deleted; `skill` updated, with the new figure) in the same transaction as the change. The planned role check was not
      needed: the request-level policy already lets only a `Write` holder through (the audit's first reading was wrong;
      plan.md section O says so). Verified: `training_plans_…` request test asserts the actions; with the removal's audit
      action changed it failed (`["created", "nothing"]`); clippy `-D warnings` and `cargo fmt` clean. **Not checked:** no
      enforcement-matrix row was added for these routes (they are covered by the blanket policy test, not by name).
- [x] WPM-T247 (2026-10-21) **A GET changes nothing.** *(WPM-R25, WPM-R26)* `GET /workers/{pid}/wellbeing-prompts` no longer
      stamps `reminded_on`: the multi-dose reminder stays on the list until the worker answers it, and answering it (any
      response) records `reminded_on`, in one transaction with the audit row. The `expect` is gone because the GET no longer
      needs the acknowledgement. Verified: `wellbeing_round_trip` now fetches twice (same answer), answers, then is quiet;
      with the old stamp put back it failed; the other three wellbeing and training tests pass. **Not checked:** the UI was not
      changed or run (its answer buttons already post an acknowledgement, which is what now uses the reminder up).
- [x] WPM-T248 (2026-10-21) **The proxy forwards an allow-list.** *(WPM-D52)* `src/lib/server/proxy.ts` (pure: `forwardHeaders`,
      `isSafeApiPath`); `routes/api/proxy/[...path]/+server.ts` uses both. Forwarded: `accept`, `content-type`, `if-none-match`, a
      plain idempotency key, `accepts-version`, the exchanged bearer and `x-forwarded-for` set to `getClientAddress()`. A browser's
      `authorization`, cookie and `x-forwarded-for` are never passed on; an empty, `.` or `..` segment or a backslash is `400`
      before any call. `production-readiness.md` says so beside the rate-limit note. Verified: 8 tests in
      `tests/unit/proxy.test.ts`; with the old copy-every-header line put back, the no-session test failed; all 168 vitest,
      svelte-check 0 errors, prettier clean. **Not checked:** Playwright (its stubs answer in the browser, so the server route
      never runs there); a real browser against a running API; whether a deployment's adapter reports the right client address
      behind another proxy.
- [x] WPM-T249 (2026-10-21) **The CMS page is pinned and has a policy.** *(WPM-D52, WPM-R73)* `src/lib/server/admin-page.ts`:
      Sveltia CMS 0.230.0 (released 2026-10-06, chosen as at least two weeks old) from unpkg with its `sha384` integrity and
      `crossorigin`, and a CSP for the `/admin` response: the inline language script by its `sha256` hash, Sveltia's documented
      sources (its security page), and `api.github.com`, `www.githubstatus.com` and `avatars.githubusercontent.com` for the
      GitHub backend (the hosts read from the pinned bundle). `production-readiness.md` no longer lists it as a known gap.
      Verified: 2 unit tests (exact version, integrity shape, the hash matches the inline script in three locales, no
      `'unsafe-inline'` or `'unsafe-eval'` for scripts); in Chromium against `vite preview`, `/en-001/admin`, `/cy-001/admin`
      and `/ar-001/admin` render the sign-in screen with no console error or policy violation (Arabic in Arabic, so the hashed
      script ran; Welsh maps to `en-GB` by design); with one character of the hash changed, Chromium blocked the script and
      reported the same digest. Build, svelte-check 0 errors, 170 vitest, prettier clean; Playwright 149 passed, 4 skipped,
      1 failed (`pickers.spec.ts:69`, a hover-position spec; it passed 3 of 3 alone, so it is flaky under load, not caused here).
      **Not checked:** signing in with GitHub, or editing and saving an entry, under the policy (no GitHub login was used), so
      a host the CMS needs only after sign-in may still be missing; Firefox and Safari.
- [x] WPM-T250 (2026-10-23) **Write and audit in one transaction.** `mutate(ctx, |txn| …)` in `controllers/mod.rs`; then move the about 154
      `Audit::record(&ctx.db, …)` calls into the write's transaction, one controller per commit. Decide (plan.md section 6)
      whether `Audit::record` should stop accepting a bare connection. A test that a failing audit insert rolls back the change.
      Done: every `Audit::record` of a change now takes the change's transaction; the 19 left on `&ctx.db` are audits of reads
      (listed in `READ_AUDITS`, guarded by a source test in `models/audit_logs.rs` that fails on any new one outside a
      transaction). Reads that used the pool were moved before `begin()` (the test pool has one connection, so a pool read
      inside a transaction waits forever): `funding`, `grades`, `me`, `escalations`, `oversight_packs` (`pack_payload` then
      `insert_pack`). `career::aspiration_target` split out for the line lint. `Audit::record` stays generic over the connection
      (reads need it). Test: `a_change_whose_audit_row_fails_is_not_kept` (a trigger refuses the audit insert; the skill and
      catalogue course are not kept).
      Verified: clippy pedantic clean, 613 unit tests, the full `--ignored` request suite against a local Postgres, all passing.
      **Not checked:** the UI suites (no UI change); concurrency under load beyond the existing chain test.
- [x] WPM-T251 (2026-10-23) **Shared controller helpers.** `writable_worker` (×9), `ensure_org_in_scope` (×6 plus 23 inline), `ratio_json`
      (×6), a `forbidden(msg)` beside `unprocessable` (about 9 hand-built 403s), and `find_in` in place of local `BATCH`
      constants (`workforce.rs:742`, `key_person.rs:50`). No behaviour change; the request suites pass unchanged.
      Done: `controllers/mod.rs` now owns `writable_worker`, `ensure_org_in_scope`, `ratio_json` and `forbidden`; the local copies
      (7, 6 and 7 files, and the planning and capacity modules) are gone, about 12 inline scope checks call the helper, 11
      hand-built 403s call `forbidden`, and `workforce.rs` and `key_person.rs` use `IN_BATCH` rather than their own constant.
      The two controllers that take a `Uuid` pid (`groups.rs`, `rota_swaps.rs`) keep their own `writable_worker`.
      Verified: clippy pedantic clean, 613 unit tests, the full `--ignored` request suite (115) against a local Postgres, unchanged.
      **Not checked:** inline scope checks that return something other than `NotFound` (`duplicates.rs`, `reporting.rs`,
      `groups.rs`) were left as they are.
- [x] WPM-T252 (2026-10-23) **Responses are views, not rows.** About 46 `format::json(row)` responses (`development.rs`, `workforce.rs`,
      `ergonomics.rs`, `appraisals.rs`, `adjustments.rs`, `hr_core.rs`, `learning.rs`, `notifications.rs`) get `*_json` view
      functions. A guard test that no documented response schema carries `id` or `deleted_at`.
      Done, with a deliberate narrowing: the 27 handlers that answered `format::json(row | updated)` (a bare stored row) now
      answer `row_json(&row)?` (`controllers/mod.rs`), which drops the surrogate `id` and `deleted_at`. That is a deny-list of two
      keys, not a per-entity allow-list of `*_json` views: the entities carry only domain fields the responses already
      exposed, so the leak was those two keys. A new column that must not be disclosed still needs a view. Guards: a unit test
      of `row_json`, and a source test that fails on any `format::json(row | updated | saved)`. The "documented schema" guard in
      the task is not added: `openapi.rs` documents few response schemas and none carries those keys.
      Verified: clippy clean, 615 unit tests, the `--ignored` suite (115): 114 first run, the one failure
      (`engagements::contractor_details_and_assessments`) is a pre-existing flake (it asserts the audit JSON lacks "45000", which a
      hex hash can contain) and passed 3 of 3 alone. **Not checked:** the UI against the changed bodies (it was grepped for `id` and
      `deleted_at` reads: none found).
- [x] WPM-T253 **Arithmetic into the pure core.** `rules::display::{ratio, from_hundredths, from_tenths}` replaces the three
      fixed-point copies and the inline divisions (`learning.rs:1238`, `wellbeing.rs:497`, `cpd.rs:43`, `governance.rs:23`,
      `planning/forecast.rs:50`); pure `*_value` functions for `working_time`, `planning/forecast` and `planning/cost`, with unit
      tests.
      Part 1 done (2026-10-23): `rules::display::{ratio, from_hundredths, from_tenths}` (with unit tests) replace the three
      fixed-point copies (`governance::hours`, `cpd::units`, `forecast::centi`), `talent::ratio` now builds on `display::ratio`,
      and the inline divisions in `learning.rs`, `wellbeing.rs` and `planning/plans.rs` call it. Verified: clippy clean,
      617 unit tests, the `--ignored` request suite (115) against a local Postgres.
      Part 2 done (2026-10-26): the decisions inside those handlers are pure and tested, the handlers keep only reads and JSON:
      `rules::cost::{group_annual, budget_in}` (the reason a group has no cost, in order; a budget only in its own currency),
      `rules::planning::proficiency_split` (the bar is inclusive), `rules::working_time::{breaches_by_worker, is_flagged}`.
      The handlers were not split into whole `*_value` functions: the queries stay where they are. Verified: clippy pedantic clean
      on the lib and bins, 821 unit tests, the `--ignored` request suite (155) against Postgres 18. **Not verified:** no mutation
      check on the new rules; responses were not diffed byte for byte before and after (the request tests pass).
- [ ] WPM-T254 **Paged lists and counts in SQL.** `Page` and `check_offset` on worker- and org-scoped lists (about 68 unpaged);
      `GROUP BY` for `groups.rs:80 member_counts`; filtered reads for `intelligence.rs:653` and `:729`. Seed-200k measurement
      before and after, recorded in `BENCHMARKS.md` (WPM-R142).
      Part 1 done (2026-10-23): `groups.rs member_counts` is a `GROUP BY` in the database, not every membership row counted in Rust
      (the three group request tests pass; clippy clean).
      Part 2 done (2026-10-23): the whole-service and whole-organization lists page: `controllers::{window, paged_select, paged_vec}`
      with `LIST_DEFAULT_LIMIT` 500 (what the capped lists already returned), `x-total-count`/`x-limit`/`x-offset`, and a `400` past
      `MAX_OFFSET`. Counted and cut in SQL: cutovers, requisitions, payroll runs, organization confederations, oversight packs,
      a worker's notifications (unread first, then newest). Cut after the per-row scope or role filter, which the database cannot
      apply: movements, resignations, flexible working, conversion plans, the expense queue. The body is still a plain array
      (the object for packs), so no UI caller changes: the UI's `wpm.ts` calls pass no `limit` and read no headers, so each list
      page shows its first 500. Verified: clippy clean, 619 unit tests, `--ignored` suite 116 incl. the new
      `org_lists_carry_paging_headers_and_refuse_a_deep_offset`.
      Part 3 done (2026-10-26): `intelligence.rs` `succession` and `pipelines` read only the columns they use (plan and readiness; pipeline and
      stage; programme, status and outcome) and group them once, instead of loading every candidate, member and placement row and
      re-filtering the whole list per plan. Verified: clippy pedantic clean, the `--ignored` suite (155, incl. `talent.rs`) against
      Postgres 18. **Not measured:** no timing; the gain is by construction, not by a benchmark.
      Part 4 done (2026-10-26): the UI's "more" control, on one list. The proxy forwards `x-total-count`, `x-limit` and `x-offset`;
      `apiPage` in the client returns the rows with them (a missing or non-numeric header is `null`, never 0);
      `listRequisitionsPage`; `LoadMore.svelte` ("Showing 500 of 501" and a button, nothing when there is no more; `paging.*` in the 13 locales,
      AI-written, unreviewed); `/requisitions` loads 500, shows the control, appends the next page, and a reload after a move or a create re-reads
      every page already loaded. Verified: svelte-check 0 errors, 213 unit tests (3 new for `apiPage`), `pnpm run lint`, Playwright 238 passed / 19 skipped
      (new: a long list pages, a short list has no control; two existing stubs adjusted for the `?limit=500` query). **Not verified:** no screenshot
      looked at; the proxy header forwarding has no test of its own (the stub supplies the headers); only requisitions is wired.
      Part 5 done (2026-10-26): the control is shared. `lib/paged.ts` (pure: `readPages`, `readNext`, `hasMore`; unit-tested, 5 tests) and
      `lib/paged.svelte.ts` (`createPagedLoader`: the rows, total, more flag, a guard against an older answer, a failed "show more"
      kept apart from a failed load so the rows stay). On `/requisitions` (now using it), `/expenses`, `/payroll` and `/movements`;
      `/expenses` starts again from page one when the status changes. Verified: svelte-check 0 errors, lint, 218 unit tests, Playwright 239
      passed / 19 skipped (new: payroll pages, and a failed second page keeps the first). **Not verified:** no screenshot looked at;
      expenses and movements have no paging test of their own (the shared control and loader are tested through requisitions and payroll).
      Part 6 done (2026-10-26): the open conversion plans on `/contingent` page the same way (each page read is audited, and a page is read
      only when asked for). The other lists have no UI caller (cutovers, org-wide resignations and flexible working, a worker's notifications),
      so there is nothing to wire until a screen reads them. Verified: svelte-check 0, lint, 218 unit tests, Playwright all passing.
      **Not verified:** no screenshot; no paging test on `/contingent` (the shared control is tested on requisitions and payroll).
      Part 7 done (2026-11-17): the 200,000-worker measurement, after only. `scripts/load-test.sh` gains `LOAD_LISTS=1`, which seeds a
      requisition and an open leaver movement for one worker in ten; at 200,000 workers, 8 connections: requisitions p95 6.3 ms,
      movements p95 348 ms (it reads every open movement before it cuts), the worker list p95 13.7 ms, none failed
      ([BENCHMARKS.md](../BENCHMARKS.md), "The paged lists"). **Not measured:** the before (the old code was not rebuilt), so there is
      no comparison; the bodies were not inspected; one run.
      **Still open:** per-worker lists (bounded by one person's history, left unpaged on purpose); the early-warning list (its totals
      cover all rows); the seed-200k before (part 7 measured only the after). This task stays open for those.
- [x] WPM-T255 (2026-10-23) **Split the largest controllers.** `learning.rs` (1,433 lines) into a module folder as `planning/` is; a pure
      plan-builder out of `handover::apply` (235 lines) and `lms::apply` (178).
      Done: `controllers/learning.rs` (1,433 lines) is the folder `learning/` (`catalogue` 709, `paths` 204, `mentoring` 171,
      `views` 289, and `mod.rs` with the routes), routes and behaviour unchanged. `handover::apply` (235 lines) is a dispatcher
      over one function per kind, with the pass-or-close decision a pure `rules::movements::disposition` (unit-tested);
      `lms::apply` (178) calls `sync_enrollment` and `record_credit`, and `rules::lms::is_unchanged` is pure and tested.
      The plan-builder is the per-kind function plus the pure decision, not a single plan value: each kind's facts come from
      reads that follow its first read, so a plan could not be built before the transaction without changing what is locked.
      `catalogue.rs` is still the largest section at 709 lines.
      Verified: clippy pedantic clean, 621 unit tests, the `--ignored` suite (116), unchanged.
- [x] WPM-T256 (2026-10-23) **Dependency hygiene.** `reqwest` 0.13 to match the verifier; drop `sqlx-sqlite`; one `sha2` major if the
      upstream allows. `cargo tree -d` before and after in the task note.
      Done: `reqwest` is 0.13 (feature `rustls`, as the verifier uses), so the 0.12 copy is gone; `sqlx-sqlite` is dropped from
      the `sea-orm` features and is out of the tree. `cargo tree -d`: 92 duplicate entries before, 90 after. `sha2` stays at two
      majors (0.10 comes from `sqlx-core` and `ed25519-dalek`, which the service does not control); the service's own 0.11 stays.
      Verified: clippy clean, 621 unit tests, the `--ignored` suite (116).
      **Found, not fixed:** `cargo deny check advisories` fails on RUSTSEC-2026-0385 (`ctutils` 0.4.3, via `digest` 0.11; the
      same version is in the committed lock, so a newly published advisory, not this change), and `deny.toml` carries about ten
      ignore entries that no crate matches any more. Both want their own task.
- [x] WPM-T257 (2026-10-23) **The matcher follows the house lints and is built from the sibling.** `#![forbid(unsafe_code)]`,
      `#![warn(clippy::pedantic)]`, `#![deny(missing_docs)]` (or a `[lints]` table); annotate `scorer.rs:16`; unit tests for
      `record.rs` and `error.rs`; a `[patch.crates-io]` path override in the service for development.
      Done: the matcher's `lib.rs` carries `#![forbid(unsafe_code)]`, `#![warn(clippy::pedantic)]` and `#![deny(missing_docs)]`;
      the 28 pedantic findings and every undocumented field and method are fixed (`# Errors` sections, `#[must_use]`, an
      associated function for `compare_worker_numbers`, one annotated cast in `scorer.rs`). `record.rs` and `error.rs` have unit
      tests (builders, the impossible date, `Debug` showing counts and never values, messages). The service's `Cargo.toml` carries
      the `[patch.crates-io]` path override as a commented block: committed live it would break the Containerfile build and
      rewrite `Cargo.lock`.
      Verified: matcher clippy clean, 50 tests; the override was switched on once and the service checked against the sibling.
- [x] WPM-T258 (2026-10-23) **Request tests for every route.** The about 32 routes in no test (`development.rs` ×8, `movements.rs` ×4,
      `change.rs` ×3, `handover.rs`, `audits.rs`, `expenses.rs` withdraw, `hr_core.rs`, `workforce.rs`); a route-coverage test
      that fails on a route no request test calls; more unit tests for `benchmark.rs`, `tokens.rs`, `audit_export.rs`,
      `adjustments.rs`, `framework_roles.rs` and `job_levels.rs`.
      **Part 1 (2026-10-23):** new request tests for `development.rs` (the review lifecycle, goals, feedback, redaction until
      shared, expiring certificates, succession restate and gaps), `movements.rs` (add item, assign, reopen, cancel),
      `change.rs` (initiative read-back, removing impacts and shifts, the department audit and event views),
      `workforce.rs` (unassign a shift seat) and `hr_core.rs` (end a benefit enrolment). Request suite: 123 pass, clippy clean.
      **Part 2 (2026-10-23):** `mobility.rs` request tests for `opportunities` (own organization only, own title excluded,
      drafts excluded, unknown fit null) and for `/api-docs/openapi.json` and `/swagger-ui`. Found and fixed: the Swagger page
      title read "Patient Flow Service API", left over from another project. Most of the other routes my first scan listed
      are in fact exercised (`framework_roles`, `assessments`, the `/refs/`, `/past`, demand-line and skill-pool deletes,
      expense withdraw, handover actions: tests build those URLs from variables), and `health-requirements` and
      `equality-monitoring` are covered in the `enforcement_*` binaries, not in `tests/requests`.
      **Part 3 (2026-10-23):** unit tests added to `rules::tokens` (every vocabulary non-empty, unique, `snake_case`, listed from
      the source), `benchmark`, `audit_export` (exactly the eight agreed keys, a null actor, the offset kept), `adjustments`
      (the full status matrix: exactly five legal moves), `framework_roles` (limit inclusive, trimmed duplicates) and
      `job_levels`. The controllers named in the task (`adjustments`, `framework_roles`, `job_levels`) hold no pure logic of
      their own; their rules are the modules tested here. Two defects found and fixed in `rules::job_levels`: `level("LL5")`
      resolved to L5 (every leading `L` was stripped; now one prefix), and `next_above(255)` overflowed `u8`.
      Verified: 639 unit tests (was 621), clippy clean.
      **Part 4 (2026-10-23), closing:** `tests/route_coverage.rs` (DB-free, runs in plain `cargo test`) reads every route and
      method from `app::app_routes()` (new; `Hooks::routes` calls it) and fails on a route no test calls. A call is found by
      reading the test sources: a literal URL, or a name bound to one by `let` or by a `for url in [...]` list. Eight
      routes (and the health-requirement `PUT`/`DELETE`) are called through helper closures or tables the scan cannot follow;
      they are in `BUILT_FROM_A_VARIABLE` with the test that calls each, and the test fails if an entry becomes redundant or
      names no route. It is a text scan: it cannot tell that a call asserts anything, and a tail such as `{base}/handover/actions`
      matches by its last two segments, so it can over-credit. Its first method-aware run found real gaps, closed here: the
      collection reads (`lists.rs`: eleven lists and the health probes), `removals.rs` (backup, pool member, demand line,
      tolerance, group and wellbeing-rule restatement, worker and application reads), framework-role clear, and the health
      requirement restate and retire (HR may restate; only the service may retire).
      Verified: request suite 130 pass (Postgres 18, Podman), `enforcement_health` pass, 639 unit tests, clippy clean. The other
      `enforcement_*` binaries were not re-run (only the one edited); `enforcement_health` drops the test database when it ends,
      so run it last or recreate the database.
- [x] WPM-T259 **One error vocabulary.** An internal-invariant helper (logs, answers 500 with no detail) for `Error::string`
      uses (`intelligence.rs:471`, `resignations.rs:59`); drop the bespoke 401 in `funding.rs:86`.
      Done: `controllers::internal(what)` logs the cause and answers 500 `internal error` with no detail; `controllers::unauthorized`
      replaces the bare `Error::Unauthorized` in `funding.rs` and `flexible_working.rs`. Every `Error::string` in `src/controllers/`
      (intelligence, resignations, flexible working, CPD, ESCO, equality monitoring, `row_json`) now uses `internal`. The ones in
      `app.rs` and `src/tasks/` stay: they are start-up and command-line errors read by an operator, not HTTP answers.
      Verified: 640 unit tests (one new), 130 request tests (Postgres 18, Podman), clippy clean. Not run: the `enforcement_*`
      binaries; no test drives an invariant failure through HTTP, so the 500 body is covered by the unit test only.
- [x] WPM-T260 **One loader with a stale guard.** `createLoader()` in `src/lib/` owning loading, error, data and the
      late-response guard; move the about 40 unguarded `$effect` loaders onto it. The worker page uses `Promise.allSettled` and
      an error per panel, so a failed secondary panel hides only itself. A unit test of the guard.
      Part 1 (this commit): `src/lib/loader.svelte.ts` has `createLoader` (data, error, loading, and a late-response guard via
      `latestOnly`) and `settleEach` (each panel's outcome kept apart). Moved onto it: `workers`, `payroll`, `payroll/[pid]`,
      `requisitions/[pid]`, `mentorship`, `development`, `me`, `privacy`, `workforce`, `wellbeing`. `workers/[pid]` loads the worker
      first (a failure there is the page's error), then the thirteen secondary panels with `settleEach` under the same guard;
      a failed panel shows its own `panel-error-<name>` under its heading and the rest still shows.
      Verified: 7 loader unit tests (stale answer and stale error both dropped), 177 unit tests, `svelte-check` 0 errors,
      152 Playwright specs pass (two new in `loader.spec.ts`).
      Not done: the remaining unguarded `$effect` loaders. Several already carry their own `current`/`stale` guard (capacity, ceo,
      contingent, cutover, job-levels, pay-scales, skill-gaps, warnings, resilience); the rest mix load errors with action errors in
      one `error` variable (movements, metrics, groups, planning, roles, rota, skills, learning, cpd, change, kanban,
      requisitions, org-chart, benchmarks, and the `src/lib/components/` panels) and need that split first. No Playwright test
      races two slow responses; the guard is covered by the unit test only. Left open (`[~]`).
      Part 2 (closed): `guardedLoad(fetcher, apply, fail)` in `src/lib/loader.svelte.ts` is the guard without the state, for the
      pages and panels that keep their own; it drops the answer or the failure of a load that a newer one overtook. 40 files
      now use it (the My details panels, the worker's panels, `movements`, `metrics`, `groups`, `skills`, `requisitions`,
      `kanban`, `expenses`, `rota`, `learning`, `cpd`, `change`, `planning`, `roles`, `org-chart`, `benchmarks`, `directory`, the
      dashboard tiles and the rest), 10 use `createLoader`, and 12 keep a guard of their own (listed in
      `tests/unit/loaders-are-guarded.test.ts`, which fails when a new `async function load…` has neither). Where a reset
      comes first (`loadDetail`, `loadView`, `loadWorker`, `loadProgress`) the reset stays in a small wrapper and the read is
      guarded. A multi-step read now applies all of its answer or none, so `JobLevel`, `PayPosition` and `RoleGrade`, which used to
      show the level before the ladder arrived, show nothing new if the ladder fails. Verified: 209 unit tests (three new for
      `guardedLoad`, three for the allowlist), `svelte-check` and prettier clean, 206 Playwright specs. Not done: the
      one-shot mount loads (`RoleGap`, `ContactDetailsPanel`, `HealthPanel`, and the first read on `change`, `cpd`, `learning`,
      `planning` and `roles`) are unguarded because nothing they read changes; still no browser test races two slow responses.
- [x] WPM-T261 **Errors are content.** Every catch goes through `failure()` (`src/lib/write.ts`); status codes 401, 403, 404,
      409, 422 and 5xx map to `t()` keys in the 13 locales (AI-written, marked unreviewed); one `<ErrorNote>` with
      `role="alert"` replaces the 85 `<p class="error">`. Extend `untranslated.test.ts` to script-side error strings.
      Done: `errorKey`/`errorText` in `src/lib/write.ts` map 401, 403, 404, 409, 422, 5xx and a network failure to `errors.*` keys
      in all 13 `-001` locales (AI-written, unreviewed: listed in `content/locales/REVIEW.md`). A 409 or 422 adds the service's own
      message after the words; a 5xx adds nothing. All 77 catch sites now call `errorText`, `createLoader` too, and `failure()`
      keeps the 403 "not allowed" apart. `ErrorNote.svelte` (`role="alert"`) replaced all 84 `<p class="error">` (and the one in
      `WriteResult` and the sign-in page). `untranslated.test.ts` now fails on a script that turns an exception into text itself,
      on an English sentence assigned to an error, on an error paragraph outside `ErrorNote`, and on a missing `errors.*` key.
      Verified: 188 unit tests, `svelte-check` clean, prettier clean, 152 Playwright specs (one assertion changed: a refused write
      now reads the catalogue's words and then the service's message). `pickers.spec.ts` failed once in the full run and passed on
      rerun with the oversight spec. Not checked: the translations by a speaker of each language; no screenshots were looked at;
      the pages still showing a raw service message for a 4xx other than 409/422 now show generic words, which loses detail by design.
- [x] WPM-T262 **Titles and labels.** `+page.ts` with `pageTitle(...)` for the twelve untitled pages; a label or
      `aria-label={t(...)}` for the about 20 unlabelled controls (`workers/[pid]`, `wellbeing`, `requisitions/[pid]`,
      `movements/[pid]`); move the wellbeing placeholder text into the catalogue. An axe check in Playwright on those pages.
      Done: the twelve untitled pages (`benchmarks`, `development`, `org-chart`, `payroll`, `payroll/[pid]`, `privacy`, `requisitions`,
      `requisitions/[pid]`, `wellbeing`, `workers`, `workers/[pid]`, `workforce`) have a `+page.ts` using the new `navTitle()`
      ("Workers — WPM", from the navigation name, in the locale of the address) and a `<title>` from `page.data.title`. The 21
      unnamed controls on `workers/[pid]`, `wellbeing`, `requisitions/[pid]` and `movements/[pid]` have an `aria-label` from the
      catalogue (eight new `labels.*` keys in 13 locales, AI-written, unreviewed); the wellbeing departments placeholder is now a
      catalogue string. `tests/e2e/titles-and-labels.spec.ts` checks all twelve titles and one in German, and runs axe
      (`@axe-core/playwright`, new dev dependency) on three form pages plus a stricter check that no control relies on a placeholder
      as its name (axe accepts a placeholder; it also passed with a label removed, the strict check failed, so it earns its place).
      Also changed: `errorText` now adds the service's message to a 403 as well as 409/422, because a 403's message names the rule
      (a conversion-plan spec relied on it). Verified: 188 unit tests, `svelte-check` clean, prettier clean, 168 Playwright specs.
      Not checked: axe on pages other than those three, colour contrast, or the keyboard order; `movements/[pid]` was changed
      but is not in the axe spec; the new labels were not read by a speaker of each language. The `labels.*` additions are
      recorded in `content/locales/REVIEW.md`.
- [x] WPM-T263 **Types from the OpenAPI document.** `openapi-typescript` into `src/lib/api/schema.d.ts`; the hand-written
      functions in `wpm.ts` typed from it, ending the 75 `Promise<unknown>`; a CI check that the generated file is current.
      Done. `openapi.json` is a copy of what the service serves, kept current by the service test `the_ui_copy_is_current`
      (rewrite with `WORKFORCE_PLANNING_MANAGEMENT_WRITE_OPENAPI=1 cargo test --lib the_ui_copy`); `schema.d.ts` is made by `pnpm api:types` and kept current
      by `tests/unit/schema-current.test.ts`. Both already run in CI (`cargo test --lib`, `vitest run`), so no workflow change.
      `ANSWERS` in `src/openapi.rs` states the answer of 70 write operations, each read off its handler (and the helper that builds
      the body: `row_json` read against the entity in `src/models/_entities/`, `entry_json`, `role_row`, `dotted_json`, `member_json`,
      `level_json`, `position_json`, `measure_json`, `pack_json`, `view`, `own_json`, `view_for`, `list_tolerances` and
      `escalation_json`); `wpm.ts` types every one through `Answer<path, method>`, so the count of `Promise<unknown>` in it is 0
      (it was 65). Part 2 added 32 operations and 25 shapes (`record_schemas()`): no body and `{}` answers, `{pid}`, stored rows with
      their `created_at` and `updated_at` (a `row_json` row keeps both; only `id` and `deleted_at` go), a flexible-working request (one
      shape for withdraw, respond and appeal), a plan's tolerances (set a tolerance answers with the whole view), equality
      monitoring (`oneOf` the disabled and the enabled branch; declare and both withdraws answer with it) and the dotted-line manager
      (the manager's name fields are optional, as the handler leaves them out when the manager is not found).
      Verified: `cargo test --lib` 642 pass (the test that every `ANSWERS` entry names a real operation and a real schema covers the
      new entries), clippy clean, 209 UI unit tests, `svelte-check` clean, prettier clean; a probe file with `@ts-expect-error`
      lines (the disabled equality branch has no `categories`; a status is not a number) failed to compile when the types were wrong
      and compiled with them, so they resolve and are not `any`; it was deleted. Not checked: the schemas against live responses
      (they are read from the code, not run: the request-test binaries were not run for this); the hand-written read types in
      `types.ts` and inline in `wpm.ts` are still hand-written, since the document has no schemas for the reads; `competencies` on an
      appraisal is stored as JSON and typed as a list of strings because the create handler only accepts that; a `row_json` row's enum-like
      columns (`status`, `method`, `kind`) are typed as plain strings, not enums.
- [x] WPM-T264 **Cache the exchanged token.** Per session id until shortly before expiry, cleared on sign-out; a unit test that
      one page load exchanges once.
      Done: `src/lib/server/token-cache.ts` (`TokenCache`, `tokenExpiry`) keeps the exchanged token per session id in server memory
      until 30 s before its `exp` (read from the PASETO message, not verified: the API still verifies every token), shares one
      in-flight exchange among simultaneous calls, remembers at most 1,000 sessions, and does not keep a token whose expiry it cannot
      read. The proxy uses it; sign-out and a `401` from the API forget the token. Verified: 12 new unit tests (nine on the cache,
      three through the proxy handler: twenty calls exchange once with one bearer; a refused token is exchanged again; sign-out
      forgets), 202 UI unit tests, `svelte-check` and prettier clean. Not checked: a real authentication service (the exchange is
      stubbed), the effect on latency, more than one server process (each keeps its own cache; that is correct but untested), and
      `spec/auth.md` now says a session ended elsewhere works for up to one token lifetime here.
- [x] WPM-T265 **UI dependency and config hygiene.** Drop the five unused Lily picker packages and align `share-picker` with
      `svelte-picker-bar`; `adapter-node` in place of `adapter-auto`; remove `apiConditional`; one shared `write()` for
      oversight, capacity and cutover.
      Done: the five Lily picker packages nothing imported (`link`, `locale`, `search`, `text-size`, `theme`) are gone from
      `package.json`, and so is the direct `share-picker`; `+layout.svelte` now takes the `ShareTarget` type from `PickerBar`'s own
      props, so the bar and its share picker cannot drift. They were duplicates: `picker-bar` brings its own, older copies, which
      are what ran before and still do, so the page is unchanged. `adapter-node` replaces `adapter-auto` (`pnpm build` writes
      `build/`; `spec/operations/deployment.md` says how to run it). `apiConditional` and its `Conditional` type are removed.
      `attempt()` in `src/lib/write.ts` is the one place a failed write becomes a `Failure`; oversight (both its helpers), capacity
      and cutover use it and keep their own after-success step. Verified: 203 UI unit tests (one new), `svelte-check` clean,
      prettier clean, `pnpm build` with the Node adapter, 168 Playwright specs. Not checked: running `node build` against a real
      API, a container image (still none for the UI), or the pickers' look beyond what `pickers.spec.ts` and the layout specs assert.
- [x] WPM-T266 **Specs for every area.** Playwright specs for `/change`, `/skills`, `/groups`, `/development`, `/workforce`,
      `/payroll` and `/requisitions/[pid]`; split `smoke.spec.ts` (2,659 lines) into one file per area.
      Done: `smoke.spec.ts` (2,659 lines) is split into fifteen area files plus `sign-in.spec.ts`, with the fixtures and the signed-in
      stubs in `tests/e2e/support.ts` (`signIn`, `WORKER`, `MASKED_WORKER`, `chooseLocale`, `stubSignedIn`); the same 48 tests run,
      the test bodies unchanged. New specs, 28 tests: `change` (6), `skills` (6), `groups` (3), `development` (3), `workforce` (4),
      `payroll-list` (3), `requisition-detail` (3); each also checks the page title, a refusal in words and the empty state.
      Verified: 196 Playwright specs pass (168 before, 4 skipped as before: the My details screenshots), nothing else changed.
      Not checked: that each new spec fails when the page is broken, beyond the few assertions I saw fail first for the wrong
      expected text; no screenshots were taken or looked at. Found, not fixed: `/skills` still has English in its script
      (the aria-labels `Rename …`, `Category of …`, `Merge … into`, the `confirm()` texts and the merge and delete notices), and
      `/requisitions/[pid]` shows the raw stage in its button (`→ screened`), because the untranslated test scans template text
      and not template-literal attributes or script strings.
- [x] WPM-T267 **Split the largest pages.** Panels and forms of `workers/[pid]` (713 lines), `planning` (697) and `roles` (487)
      into components; screenshots before and after in light, dark and a phone width.
      Done: `workers/[pid]` 785 to 470 lines (components `WellbeingPrompts`, `Appraisals`, `AdjustmentRequests`,
      `ErgonomicAssessments` in `src/lib/components/worker/`), `planning` 699 to 399 (`PlanForecast`, `PlanTolerances` in
      `.../planning/`), `roles` 489 to 231 (`EscoOccupationSeed`, `RoleProfileDetail` in `.../roles/`). Each component owns its
      form state and its writes, and tells the page to read again (`onchange`) or what failed (`onfail`); `PlanTolerances` is given
      the page's `run`. `PLAN_BASES` moved into `wpm.ts` since two components need it. Before and after: `tests/e2e/page-shots.spec.ts`
      (runs only with `PAGE_SHOTS=<dir>`) writes a PNG and a text dump of the three pages in light, dark and a 390 px phone, from
      shared stubs in `tests/e2e/fixtures.ts`; the nine before and nine after PNGs are byte-identical and the nine text dumps
      identical. They are not committed (a run writes them). The moved code had almost no browser tests, so `worker-panels.spec.ts` (6)
      and `roles.spec.ts` (4) were added: each write's body, a refused write shown, the disabled buttons. Verified: 206 Playwright
      specs pass (13 skipped: the screenshot specs without their env var), 203 unit tests, `svelte-check` clean, all run after the
      split. Not checked: that the new specs fail on a broken component; interaction states the stubs do not open (an open
      appraisal's report, a shared appraisal, the tolerance forms beyond `tolerance.spec.ts`, the rest of `workers/[pid]`, still 470
      lines, including the leave and payslip tables and the onboarding and notifications lists) look the same: the screenshots are
      of the default state only. `Appraisals` re-reads the open appraisal whenever the page reads the list again (an `$effect`
      with `untrack`), where before the page did it after `load`; that timing is the one behaviour I changed on purpose.

## Phase 23 — regulatory reporting, integration and planning depth (proposed WPM-R144–R158, WPM-D99–D106; [plan.md](plan.md) section N)

- [x] (2026-10-24) WPM-T268 **Spec round.** *(WPM-R144–R158, WPM-D99–D106)* Check every date and threshold in section N against primary
      text (Directive 2023/970 and a chosen transposition, AI Act Article 26 and the Omnibus, ISO 30414:2025, ESRS S1);
      topic files `pay-transparency.md`, `human-capital-reporting.md`, `integrations.md` additions, `positions.md`; the domain
      model, auth, audit, regulatory, glossary, index and `llms.txt`; move the next-free-ids line.
      Done: every date and threshold in plan section N was checked against the primary text where it could be reached, and the
      corrections and the open items are tabled in [plan.md](plan.md) ("Spec round: what changed"). Corrected: the pay gap indicators
      (seven in Article 9(1), no separate "benefits" share; a bonus is a complementary or variable component), the reporting tiers
      (250 or more yearly from 7 June 2027, 150 to 249 every three years from 7 June 2027, 100 to 149 every three years from 7 June 2031),
      the joint pay assessment trigger (at least 5% in a category, not justified, not remedied within six months of reporting), the ESRS
      S1 requirement numbers (the revised set, Delegated Regulation 2026/1563: S1-5, S1-7, S1-12, S1-15) and the AI Act dates (Annex III from
      2 December 2027, Annex I from 2 August 2028, in force 27 July 2026). New topic files: `pay-transparency.md`,
      `human-capital-reporting.md`, `positions.md`; additions to `integrations.md` (R149–R151), `regulatory.md` (R148),
      `payroll-compensation.md` (R154), `joiners-and-leavers.md` (R155), `communication-and-leadership.md` (R156),
      `skills-and-training.md` (R157–R158), and to the domain model, auth sensitivity map, audit, glossary, index, `llms.json` and
      `llms.txt`. The next-free-ids line was already R159, D107, T286 and is unchanged. Verified: `check-links`, `check-days`,
      `llms.py --check` and `status.py` pass. Not checked, and said so in the files: the Directive and the AI Act were read as search
      excerpts of their EUR-Lex text and the Commission's FAQ and AI Act Service Desk pages, not as whole documents, because EUR-Lex answers a
      script with a bot challenge (not bypassed); no national transposition was read; the revised ESRS and ISO 30414:2025 detail is
      secondary or paywalled; paragraph numbers inside Articles 5 and 7 and the rule for putting part-time pay on a comparable basis are
      open for WPM-T269. This is a spec change only: no code, so no suite was run.
- [x] (2026-10-24) WPM-T269 **Pay gap indicators: pure core.** *(WPM-R144, WPM-D99)* `rules::pay_gap`: the seven indicators overall and per
      category, the floor, exclusion counts, `unknown` for one-sided cells. Exhaustive unit tests, including a cell of one.
      Done: `src/rules/pay_gap.rs` (21 unit tests): `report(workers, floor, basis)` returns the seven indicators (mean and median gap
      on total pay, mean and median gap in variable pay, the share of each sex receiving a variable component, four quartile
      compositions, the mean gap per category in basic and in variable pay) as `Figure::{Shown, Withheld, Unknown(reason)}`, plus
      `Exclusions` counted by first reason. Pinned: the signed gap in basis points, exact for a median of two middle values (kept
      rational until one rounding, half away from zero, in `i128`); a cell under the floor on either side withheld, with a cell of one
      woman never shown; a side with nobody `unknown` (`OneSided`), no one `NoWorkers`, a male figure of zero `NoBase`; a variable component
      nobody recorded is not zero and the worker stays in basic pay only; an exclusion count under the floor shown as such; the floor
      refused below the equality monitoring minimum; no worker key and no head count in the serialized report; amounts near the ends
      of `i64` do not wrap; the Directive's three reporting tiers and `next_due` (including 29 February). Mutating the floor
      comparison, the rounding and the no-base guard each made tests fail. Verified: `cargo test --lib` and clippy pedantic clean.
      Not done and said so: the Directive's own rule for the comparable basis of pay is not read, so the module takes pay already on
      one basis and WPM-T270 chooses and records it; the variable-gap basis is a parameter for the same reason; the median per category
      is not computed; nothing reads the database yet. Spec change: a withheld cell carries no count (`spec/pay-transparency.md`).
- [~] (2026-10-24) WPM-T270 **Pay gap indicators: records, API and screen.** *(WPM-R144)* `pay_categories` with a stated basis; an HR-only
      report; enforcement test that it names no one; CSV export with workings.
      Part 1 (API and records; the screen is not built): migration `m20261024_000080_pay_categories` (`pay_categories`: name, basis,
      job titles as JSONB, `set_by`, soft delete, a unique live name per organization, the `deleted_at` index the retention test
      wants, in the sweep list as Pay); `rules::pay_category` (validate, clash, index; 4 tests) and `rules::csv::field`/`row` (RFC 4180
      output with spreadsheet-formula neutralising); `controllers/pay_transparency.rs`: `GET/POST /api/pay-categories`, `PUT/DELETE
      /api/pay-categories/{pid}`, `GET /api/pay-transparency/gap-report` and `/gap-report/csv`, all in OpenAPI and the need-to-know table.
      What it reads and does is in [pay-transparency.md](pay-transparency.md) and corrects the first draft in three places: the
      report needs unmasked salary read (payroll, administrators; HR is refused), categories match job titles (there is no role-profile
      link on a worker), and WPM holds no variable pay, so only the basic-pay gap by category can be shown today. The guard that only
      the equality module reads the declarations now names this controller. Verified (Postgres 18, Podman): 668 unit tests, 133
      request tests (3 new: categories and their refusals, the report off and refusing bad input, and a full report with CSV and
      audit), `enforcement_pay_gap` (new: a worker 403, HR 403 on the report and 200 on categories, payroll 200, outside scope 404,
      no worker pid, name, number or head count in the report or CSV, no figure in an audit snapshot), `enforcement_equality` and
      `enforcement`, clippy pedantic clean, `route_coverage`. Not done: the **screen** (an HR page for the categories and the report,
      with its 13 locales of strings and a screenshot), so the task stays open; a per-category median; the Directive's own rule for the
      comparable basis; the other `enforcement_*` binaries were not re-run.
- [~] (2026-10-24) WPM-T271 **Pay information for the worker and the candidate.** *(WPM-R145)* `POST /api/me/pay-information-requests` with a
      computed due date; HR's answer screen; a pay range required before a requisition is advertised; a guard test that no
      candidate table has a pay-history column.
      Part 1 (rules, records and API; the HR screen is not built): migration `m20261024_000081_pay_information_requests` (dates
      only; one waiting request per worker as a unique partial index; the `deleted_at` index; in the retention sweep list, the
      subject-access export and the erasure); `rules::pay_information` (due date in calendar months with month-end clamping,
      standing open or overdue or answered, one at a time, the answer with each sex's average withheld under the floor, the pay range
      rule; 8 tests); `controllers/pay_information.rs` and the two `/api/me/pay-information-requests` routes in `me.rs` (on the
      self-service list); the answer works out figures on demand and stores none; the requisition `open` transition now refuses a
      vacancy with no pay range (`WORKFORCE_PLANNING_MANAGEMENT_REQUIRE_PAY_RANGE`, on by default), so six existing request-test requisitions were given a
      range. Details and the corrections to the first draft (HR reads salaries masked, so working out the answer is payroll's or an
      administrator's and recording it is HR's; the yearly notice is not built) are in [pay-transparency.md](pay-transparency.md).
      Verified (Postgres 18, Podman): 676 unit tests, 137 request tests (4 new: HR's answer and queue, no equality monitoring, the
      pay range gate, the candidate guard), `enforcement_pay_information` (new: a worker's own requests with the computed due date
      and one at a time, a worker refused the queue, the answer and recording, HR refused the figures, payroll given them, payroll
      refused the write, the answer names no one, the export and the audit hold no figure), `enforcement_pay_gap`, `enforcement_equality`,
      `enforcement`, `enforcement_flexible`, `enforcement_me`, `route_coverage`, clippy pedantic clean, 209 UI unit tests and
      `svelte-check` after regenerating the types. Not done: **HR's answer screen** (and the worker's own page for asking, with the
      13 locales of strings and screenshots), so the task stays open; the yearly notice; a worker's view of an answer (HR gives it to
      them; WPM keeps no copy); the other `enforcement_*` binaries were not re-run.
- [x] (2026-10-24) WPM-T272 **Joint pay assessment trigger.** *(WPM-R146)* Pure rule over the indicators and configured threshold and
      period; a "due" signal linked to the recognised body (Phase 18). It reports; a person records the decision.
      Done: `rules::joint_assessment` (signal unknown, not due, pending or due; threshold either way; the last day in calendar months
      with month-end clamping; a late remedy does not undo it; an assessment outranks a justification; record validation; checked
      configuration; 9 tests), migration `m20261024_000082_pay_assessment_records` (one record per organization, category and report
      date, with the closed outcome list and the justification-iff-justified and outcome-iff-assessed checks), and
      `controllers/pay_assessment.rs` (`GET /api/pay-transparency/joint-assessment`, `GET` and `PUT /api/pay-transparency/assessment-records`).
      It reports; a person records. The link to the recognised body is a recorded name, because Phase 18's bodies are not built.
      Three `values.*` words for the outcomes in the 13 locales (AI-written, unreviewed). Verified (Postgres 18, Podman): 685 unit
      tests, 140 request tests (3 new: the signal across the clock and every recording, a hidden gap and a missing setup, and
      **no audit, no write** (WPM-D107): with an audit table that refuses every insert a category and an assessment record are both
      refused and rolled back), `enforcement_pay_gap` (extended: a worker and HR refused the signal, payroll given it, a worker and
      payroll refused the write, HR recording, no words in the audit), `enforcement_pay_information`, `enforcement_equality`,
      `enforcement`, `route_coverage`, clippy pedantic clean, 209 UI unit tests and `svelte-check` after regenerating the types. Not
      done: a screen for the signal and the records (with the pay gap and pay information screens, WPM-T270 and WPM-T271 part 2);
      the other `enforcement_*` binaries were not re-run.
- [x] (2026-10-24) WPM-T273 **Human capital report.** *(WPM-R147, WPM-D100)* A dated, read-only report from existing measures, each with
      metric name, definition, source and exclusions; `unknown` where WPM cannot compute it; a test that no licensed text is in
      the repo.
      Done: `rules::human_capital` (headcount, and headcount and FTE by employment type; starters, leavers and turnover; time to
      fill, median and mean; training completion; succession coverage of critical roles; each with definition, source, period,
      exclusions and its ISO area and ESRS S1 requirement for **both** the 2023 and the revised 2026/1563 sets; six named metrics WPM
      does not cover listed as gaps; 15 tests), and `controllers/human_capital.rs` (`GET /api/reports/human-capital?organization=&as_of=`,
      HR, payroll, service and administrator callers, in the organization's scope, audited). A count of 1 to 9 is withheld, zero is
      shown, and a rate is withheld with the count that would give it back. Unknown, with a reason: training hours (no source),
      collective agreement coverage (no record), and workforce cost and the pay gap (behind a stricter read, which has its own route).
      The "no licensed text" test is a shape check: everything quoted from a standard is an area, a topic or an identifier of at most
      60 characters with no sentence; it cannot prove that no paragraph was pasted elsewhere. Verified (Postgres 18, Podman): 700 unit
      tests, 141 request tests (1 new: counts, FTE, a small type withheld, turnover from ten leavers, the unknowns, no name, another
      organization empty, the future refused, the audit), `enforcement_pay_gap` (extended: anonymous refused, a worker refused, HR given
      it), `enforcement_pay_information`, `enforcement_equality`, `enforcement`, `enforcement_need_to_know`, `route_coverage`, clippy
      pedantic clean, 209 UI unit tests after regenerating the types. Not done: a screen; the mapping was not compared with ISO's text
      (paywalled) or the revised ESRS datapoints; collective agreement coverage waits for the unions work; the other `enforcement_*`
      binaries were not re-run.
- [~] (2026-10-24) WPM-T274 **AI and scoring deployer register.** *(WPM-R148, WPM-D103)* Extends `rules::scoring::REGISTER` (WPM-T166):
      category, overseer role, informed-on date, log retention; per-decision explanation readable by the person concerned.
      Done in part. `rules::scoring::REGISTER` does not exist (WPM-T166 is open), so the eight scoring features S1 to S8 are listed in
      `rules::ai_register` and T166's lint test is still to do. Built: the rule (category from a closed list, an overseer role and not
      a person, informed dates not in the future, retention with a note when under six months, unknown where nothing is recorded; 6
      tests), migration `m20261024_000083_ai_register_entries`, `controllers/ai_register.rs` (`GET /api/ai-register` for any signed-in
      caller, `PUT /api/ai-register/{feature}` for HR and administrators, audited in the transaction) and the setting
      `WORKFORCE_PLANNING_MANAGEMENT_AI_ACT_APPLIES_FROM`. Five `values.*` words for the categories in the 13 locales (AI-written, unreviewed) and the
      regenerated CMS config. Verified (Postgres 18, Podman): 706 unit tests, 142 request tests (1 new: all unknown at first, a record,
      replace and clear, each fault refused, a short retention explained, S9 not found, and **no audit, no write**), `enforcement_pay_gap`
      (extended: anonymous refused, a worker reads and is refused the write, HR records), `enforcement_pay_information`,
      `enforcement_equality`, `enforcement`, `enforcement_need_to_know`, `route_coverage`, clippy pedantic clean, 209 UI unit tests.
      Not done: **the per-decision explanation** (the person's own factors, Article 86, which was not read); a screen; the link to the
      recognised body; the other `enforcement_*` binaries were not re-run. `cargo fmt` was not clean before this change, and only the
      files touched here were formatted.
- [x] (2026-10-24) WPM-T275 **Read-only MCP server.** *(WPM-R149, WPM-D101)* Tools over existing reads under the caller's token; a test that
      every tool maps to a documented route and that a caller without access is refused; audit per call.
      Done: `rules::mcp` (the pinned revision 2025-11-25, ten tools each one `GET` route, argument checking that lets only a date, a
      UUID, a URN or a number through, the JSON-RPC plan for `initialize`, `ping`, `tools/list`, `tools/call`; 12 tests), and
      `controllers/mcp.rs` (`POST /mcp`; the call is made through a copy of the API router that carries the sign-in and need-to-know
      layers, with the caller's `Authorization`, so there is no service account; audit with the tool name first, refused if it cannot
      be written). `tower` was added as a direct dependency for `oneshot` (already in the lock file). Setting
      `WORKFORCE_PLANNING_MANAGEMENT_MCP_ALLOWED_ORIGINS`. Verified (Postgres 18, Podman): 718 unit tests, 143 request tests (1 new: the answer equals the
      route's own, a 404 stays a tool error, 202 / 405 / 403 / 400 on the transport, one audit row per call, and **no audit, no call**
      with a trigger refusing every audit insert), `enforcement_pay_gap` (extended with real tokens: anonymous 401, a worker refused
      the report by the API, HR given it, a path-traversal argument refused), `enforcement_pay_information`, `enforcement_equality`,
      `enforcement`, `enforcement_need_to_know`, `security`, `route_coverage`, clippy pedantic clean, 209 UI unit tests. Not done:
      OAuth protected-resource metadata and audience binding; resources, prompts and pagination; a client such as Claude or an MCP
      inspector was **not** run against it (the shapes follow the revision's tools and transports pages, and only my own tests
      exercised them); the `keycloak`, `chaos` and other `enforcement_*` binaries were not re-run.
- [x] (2026-10-24) WPM-T276 **SCIM 2.0 outbound.** *(WPM-R150, WPM-D102)* Pure mapping from worker to SCIM `User` with the Enterprise
      extension; a push task over the outbox; tested against Keycloak's SCIM or a stub server; a test that no contact field
      leaves.
      Done, with one change: the task **reconciles from current state instead of reading the outbox** (the outbox exists under one
      event transport only, and a reconcile is idempotent and self-healing). `rules::scim` (the mapping, the active rule, the step,
      the back-off, the base-URL check, a source test that neither the mapping nor the push names a contact field; 11 tests),
      migration `m20261024_000084_scim_pushes`, `tasks/scim_push.rs` (`cargo loco task scim_push`; managers first; `409` resolved by
      `externalId`; failures kept as a status and retried), erasure and the subject export wired. Settings `WORKFORCE_PLANNING_MANAGEMENT_SCIM_BASE_URL`,
      `WORKFORCE_PLANNING_MANAGEMENT_SCIM_TOKEN`, `WORKFORCE_PLANNING_MANAGEMENT_SCIM_ORGANIZATION`. Verified (Postgres 18, Podman) **against a stub SCIM server that I wrote**: 729
      unit tests, 144 request tests (1 new: three created with the manager first and its id carried, a joiner not sent before the
      first day, nothing sent on a second run, a title change and a leaver replaced and deactivated, a `503` recorded as a status only
      and not retried inside the back-off, retried after it, a `409` resolved by `externalId`, and the bearer token on every call; and
      a worker with a personal email, phone and postcode whose bodies hold none of them; the privacy test now checks erasure removes
      the link), `enforcement_pay_gap`, `enforcement_pay_information`, `enforcement_equality`, `enforcement`, `enforcement_need_to_know`,
      `enforcement_me`, `security`, `route_coverage`, clippy pedantic clean. Not done: any real identity provider or Keycloak (none was
      run, so interoperability with Entra ID or Okta is **unverified**); a schedule; the handover's last day as the deprovision date
      (the termination date is used); `PATCH` and groups; the token by reference; a screen or status route for the push state.
- [x] (2026-10-24) WPM-T277 **Outbound webhooks.** *(WPM-R151, WPM-D106)* Subscriptions, HMAC signature, retry with back-off, a delivery
      log with no payload body; a test that payloads hold URNs and kinds only.
      Done: `rules::webhook` (the offered events, the four payload fields, HMAC-SHA256 written out and checked against RFC 4231
      vectors, a signature with a signed timestamp and its verifier, the retry decision, endpoint and secret-reference checks; 8
      tests), migration `m20261024_000085_webhooks` (a delivery has no body column), `controllers/webhooks.rs` (administrators only;
      audited in the transaction), `streaming::emit_on` queues deliveries on the change's own transaction, `tasks/webhook_deliver.rs`
      sends them. Erasure removes the deliveries that name a worker. Verified (Postgres 18, Podman) **against a stub receiver that I
      wrote**: 737 unit tests, 145 request tests (1 new: bad endpoints, internal addresses, a settings name and unoffered kinds
      refused; the secret never returned; an unrequested event and an inactive subscription queue nothing; the signed delivery verifies
      with the secret and fails with another; the body has exactly the four fields and no name or number; the log's columns; a `503`
      retried only after its back-off; a `400` not repeated; **no audit, no subscription**; a rolled-back change queues nothing;
      rename and switch off; removal takes the log), `enforcement_pay_gap` (extended with an administrator token: anonymous 401, a worker
      and HR 403 on every route, the administrator 200), `enforcement_pay_information`, `enforcement_equality`, `enforcement`,
      `enforcement_need_to_know`, `enforcement_me`, `security`, `route_coverage`, clippy pedantic clean, 209 UI unit tests. Not done: any
      real receiver (none was run); a schedule; a "movement" event (none is emitted); protection against a host name that resolves to
      an internal address; replay of a failed delivery; a screen; the other `enforcement_*` binaries were not re-run.
- [x] (2026-10-24) WPM-T278 **Positions: pure core.** *(WPM-R152, WPM-D104)* States and moves, vacancy and over-establishment arithmetic.
      Done: `rules::position` (states, moves and the facts a move needs; validation of cost centre, budget and funding; the per-position
      gap; the establishment per cost centre with the floor; 13 tests, **mutation-checked** with five deliberate faults, each caught).
      Two decisions the spec left open are recorded in `spec/positions.md`: a position's budget is at most 100 FTE percent (one seat), and a
      held position must have its holder unlinked before it is made vacant or abolished. Two `values.*` words (frozen, abolished) in the 13
      locales, AI-written and unreviewed. Verified: 750 unit tests, clippy pedantic clean, 209 UI unit tests. Nothing is stored or
      served yet (records, API and screen are WPM-T279), so no request test applies.
- [x] (2026-10-24) WPM-T279 **Positions: records, API and screen.** *(WPM-R152)* Links to plan demand lines, requisitions and post funding;
      an establishment view per cost centre.
      Done in part: migration `m20261024_000086_positions`, `controllers/positions.rs` (list, plan, change, move, link a holder, link a
      requisition, establishment), the holder shown to privileged callers only, the establishment floored for others, erasure cutting
      the holder link and the subject export listing seats held, and the `/positions` page (establishment, seats, plan a seat, move) in
      the 13 locales (AI-written, unreviewed; German uses VZÄ so it does not repeat English). Verified (Postgres 18, Podman): 750 unit
      tests, 146 request tests (1 new: faults refused; a seat cannot be filled or opened without its facts, and the 422 names the state;
      a requisition or holder of another organization refused; a held seat not abolished or made vacant; the establishment with 50
      over and 40 vacant not netted; planned seats outside it; an unknown holder FTE unknown; an abolished seat final; audit with no
      worker; **no audit, no change**; the privacy test now checks erasure cuts the link and leaves the seat), `enforcement_pay_gap`
      (extended: a worker refused every write, HR sees the holder, a member of the organization sees `held` and no holder, and the
      floor applies to them), the other enforcement binaries listed for T276, `route_coverage`, clippy pedantic clean; UI: 209 unit tests,
      `svelte-check` clean, 4 new Playwright specs and the whole suite (210 passed, 13 skipped; one unrelated test failed once under
      load and passed alone and on the rerun), and light, dark and phone screenshots looked at. **Not done:** the screen has no control
      to link a holder or a requisition (API only); a position is not created from a plan on approval (only recorded when a person
      picks the demand line); **on a phone the two tables wrap letter by letter and the page scrolls sideways** (the shared table
      component and the long organization URN, as on other pages; not fixed here); the plan demand line is not shown on the screen; the
      `keycloak`, `chaos` and other `enforcement_*` binaries were not re-run.
- [x] (2026-10-24) WPM-T280 **Current versus target organization.** *(WPM-R153)* Pure diff over two trees; a screen beside the org chart.
      Closes the `[~]` "Workforce transformation" item in Phase 9.
      Done in part. The spec did not say where a plan's target lives, so it is a set of role nodes in `plan_org_nodes` (decision in
      `spec/positions.md`). `rules::org_shape` (layers, span of control, roles added, removed, larger, smaller, same and moved; the
      floor with the change that would give a small count back; a target check; 9 tests, **mutation-checked**: of five deliberate
      faults four were caught and one was an equivalent mutant), migration `m20261024_000087_plan_org_nodes`, the three plan routes,
      the read-only page `/org-chart/shape` with a link from the org chart, strings in the 13 locales (AI-written, unreviewed; Spanish
      uses "Funciones" so it does not repeat English). Verified (Postgres 18, Podman): 759 unit tests, 147 request tests (1 new: no target,
      faults refused, a flatter target compared with 13 live people over three layers: spans 4.00 against 7.00, ten engineers shown and
      the manager and head withheld with their direction kept, a role moved, a role added, no worker pid or name in the answer,
      replace, and an archived plan not edited), the enforcement binaries and `route_coverage` as for T279, clippy pedantic clean; UI: 209
      unit tests, `svelte-check` clean, 5 new Playwright specs and the whole suite (215 passed, 19 skipped), light screenshot looked at.
      **Not done:** the cost and skills difference (so the Phase 9 item is closed for the shape, not for those); no way to edit the
      target on the screen (API only); one target per plan; the phone screenshot was taken and not looked at; the `keycloak`, `chaos`
      and other `enforcement_*` binaries were not re-run. One earlier webhook request test turned out to depend on the host and
      database clocks agreeing; it now starts its clock a minute on.
- [~] (2026-10-24) WPM-T281 **Pay position analysis.** *(WPM-R154, WPM-D108)* Compa-ratio and range penetration per band, outliers by
      level, department and location, with the floor.
      Done in part: the API, no screen. `rules::pay_range` (pure; compa-ratio and penetration in basis points, penetration not
      clamped and unknown for a one-rate band; groups by band, level, department and location with the floor; a total held back when
      it would give a withheld group away (WPM-D108); outliers as groups against the mean of everyone; 18 unit tests), the route
      `GET /api/reports/pay-range` (payroll-level unmasked salary read, audited with the day only), no table or column. Decision and
      definitions in `spec/payroll-compensation.md`. Verified (Postgres 18, Podman): 777 unit tests, 148 request tests (new: groups,
      a group of three withheld with no count, the total unknown as `would_reveal`, then shown without it with an outlier above and
      below at a 3-point cut-off and none at the default, nothing named, bad input 422), `enforcement_pay_gap` (401, worker 403, HR
      403 masked, payroll 200), `enforcement`, `enforcement_pay_information`, `enforcement_equality`, `enforcement_need_to_know`,
      `enforcement_me`, `security` and `route_coverage`, clippy pedantic clean; UI 209 unit tests (OpenAPI copy and types
      regenerated). Mutation check: seven deliberate faults; one (the floor off by one on a group) survived, so a boundary test was
      added and then caught it. **Not done:** a screen, a CSV, the intermediate step as a reference point, part-time normalisation
      (salary read as full-time-equivalent), the Playwright suite and `svelte-check` (no UI change beyond generated types), and the
      `keycloak` and `chaos` binaries. A lib test (`every_audit_of_a_change_is_in_its_transaction`) needed the read audit listed.
- [~] (2026-10-24) WPM-T282 **Equipment issued and returned.** *(WPM-R155)* Assets and issues; open issues on the leaver checklist.
      Done in part: the API and the leaver gate, no screen. Migration `m20261024_000088_equipment` (`assets`, `asset_issues`; no
      location, cost or value column), `rules::equipment` (5 unit tests; five deliberate faults tried, all caught; a source test
      against location, cost and value words), `controllers/equipment.rs` (asset list and add, issue, return or write-off with a
      reason, a worker's own issues), `POST /api/movements/{pid}/complete` refused while the leaver has equipment out, the subject
      export lists the issues and erasure deletes them and keeps the asset, strings for the kinds and outcomes in the 13 locales
      (AI-written, unreviewed). Verified (Postgres 18, Podman): 782 unit tests, 149 request tests (new: bad assets, a duplicate tag,
      issue refused for the future and a stranger, one holder at a time, the list not naming the holder, the leaver refused with
      equipment out and no longer for it once written off, return bounds, export and erasure), `enforcement_pay_gap` (assets: 401,
      worker 403, HR 200), the other listed `enforcement_*` binaries, `security` and `route_coverage`, clippy pedantic clean; UI 209
      unit tests. **One full request run showed 1 failure that I did not identify; two reruns of the same suite passed (149 of 149).**
      **Not done:** a screen; the owner role as a permission of its own; the manager's count of open issues; equipment as items on the
      leaver checklist and in the handover trail (only the gate and a per-worker list); retiring or importing assets; Playwright and
      `svelte-check` (no UI change beyond strings and types); the `keycloak` and `chaos` binaries.
- [~] (2026-10-24) WPM-T283 **Policies and acknowledgements.** *(WPM-R156, WPM-D105)* Versioned policies by audience; acknowledgement per
      version; manager counts; HR's named, audited record.
      Done in part: the API, no screen. Migration `m20261024_000089_policies` (no column for policy text), `rules::policy` (6 unit
      tests; six deliberate faults tried, all caught), `controllers/policies.rs`, `GET /api/me/policies` and `POST
      /api/me/policy-acknowledgements` (on the self-service write list), strings for the three audiences in the 13 locales (AI-written,
      unreviewed). Found on the way: the reference policy gives a worker no write, so an acknowledgement through
      `/api/workers/{pid}/...` would have been refused for everyone but the service; it is under `/api/me` instead, which also means no
      route acknowledges for someone else. Verified (Postgres 18, Podman): 788 unit tests, 150 request tests (new: bad versions, a
      duplicate name, a version aimed at one department, the newest version replacing the old, counts of 4 and 6 of ten, nothing for a
      team of three, no pid in a count, HR's named list, the list by reference), `enforcement_pay_gap` (a worker adds no policy; HR has no
      route to acknowledge for a worker; the worker's own acknowledgement; the first day kept; a superseded version 422; the named record
      403 for a worker and 200 for HR; counts for the manager as themself), the other listed `enforcement_*` binaries, `security`,
      `route_coverage` (it caught a missing call to the list, now added), clippy pedantic clean; UI 209 unit tests. **Not done:** a
      screen; a reminder notification; role-profile audiences; a policy on the joiners' checklist; erasure and export were extended but
      are not asserted by a test; a manager other than themself without HR access (403) is not asserted; Playwright and `svelte-check`
      (no UI change beyond strings and types); the `keycloak` and `chaos` binaries.
- [~] (2026-10-25) WPM-T284 **Verifiable credentials and the skills crosswalk.** *(WPM-R157, WPM-R158, WPM-D109)* Open Badges 3.0
      issuance with a revocation list; `skill_mappings` with basis and confidence, read by gap analysis; `unknown` for an unmapped skill.
      Done in part: the API, no screen. Pinned and read on 2026-10-25: the Open Badges 3.0.3 context, VC Data Model 2.0, Bitstring
      Status List v1.0 (W3C Recommendation, 15 May 2025). `rules::credential` (Open Badges credential; compact JWS with EdDSA, whose
      key and signature are checked against the RFC 8037 example; CRC-32 and SHA-256 against their standard values; the status list
      as 131 072 bits, left-most first, in a gzip made of stored blocks, which is allowed; 12 tests) and `rules::crosswalk` (7 tests);
      mutation-checked: 13 deliberate faults, 11 caught at first and two found weak (a level boundary and the algorithm check), fixed by
      a test each, now caught. Migration `m20261024_000090_credentials_and_crosswalk`, `controllers/credentials.rs` (issue from the
      caller's own verified CPD entry, list, revoke by the worker or HR, the issuer key and the signed status list), `controllers/
      skill_mappings.rs`, the per-person skill-gap view reading the mappings (`through_mapping`, `related_not_counted`,
      `unmapped_undeclared`), subject access and erasure, the three credential settings, strings in the 13 locales (AI-written,
      unreviewed). The credential names no person and is not stored. Two routes are public (WPM-D109), the only new ones; the
      enforcement test calls them with no token. Verified (Postgres 18, Podman): 807 unit tests, 151 request tests (new: mappings with bad
      input, a duplicate pair, a broader mapping shown and not counted, exact and close grading a met need and a short one, unmapped
      counted, the list), `enforcement_pay_gap` (the issuer key and list with no token; 401; an unverified entry 422; a verified one
      issued and **verified with the published key**; no name or pid in it; one live per entry; the list bit false, then true after HR
      revokes; a worker 403 on the HR route; reissue gets a new place; a worker states no mapping), the other `enforcement_*`
      binaries, `security`, `route_coverage` (it caught an uncalled DELETE, now called), clippy pedantic clean; UI 209 unit tests.
      Added on 2026-10-25 at the user's request, during WPM-T285: a CPD entry may name its skill (`skill_pid`, migration
      `m20261025_000091_cpd_entry_skill`), and a credential from it carries an Open Badges `alignment` for each ESCO and SFIA reference the
      skill has (ESCO first, as a link too); one without a skill has none. Tested: a unit test for the shape, the request test for
      the entry, and the enforcement test (a skill with an ESCO and a SFIA reference: both in the signed credential, in order; an
      entry with no skill: none). A pool of one connection made the first version hang on a second query inside the issuing
      transaction (a 500, `ConnectionAcquire(Timeout)`); the lookups now use the transaction. A self-declared skill is not issued from.
      **Not done:** a screen; the Data Integrity proof form; key rotation; **no third-party Open Badges or VC verifier was run against a credential**; the
      workforce roll-up does not read the crosswalk; transitive mappings; erasure's revocation and the export are not asserted by a test;
      Playwright and `svelte-check`; the `keycloak` and `chaos` binaries.
- [x] (2026-10-25) WPM-T285 **Verification and documents.** *(WPM-R144–R158)* Full suites, enforcement tests for every new route, strings
      in the 13 locales, screenshots of new screens, and what was not checked.
      Verified (Postgres 18, Podman; only the container I started, `wpm-t285-pg`, was stopped): clippy pedantic clean; **807 unit
      tests**, **152 request tests**, and every ignored integration binary: `chaos`, `enforcement`, `enforcement_conversion`,
      `enforcement_cutover`, `enforcement_engagements`, `enforcement_equality`, `enforcement_escalations`, `enforcement_expenses`,
      `enforcement_flexible`, `enforcement_health`, `enforcement_me`, `enforcement_need_to_know`, `enforcement_oversight_pack`,
      `enforcement_pay_gap`, `enforcement_pay_information`, `request_log`, `retention_schedule`, `security`,
      `shared_cache_upstream` and `route_coverage`; and, with the `keycloak` feature, **`oidc_entra` and `keycloak` against a real
      Keycloak container**. UI: `svelte-check` 0 errors and 0 warnings, 209 unit tests, Playwright 215 passed and 19 skipped.
      **Found and fixed here:** (1) `retention_schedule` had been failing since WPM-T270 and WPM-T271: two soft-deleted tables
      (`pay_categories`, `pay_information_requests`) were added to the sweep and a count in that test still said 56 (now 58), which
      no earlier run had caught because that binary had not been re-run; (2) `oidc_entra` and `keycloak` **did not compile** under the
      `keycloak` feature, and did not at commit `046028d` either (checked in a throwaway worktree): reqwest's `query` and `form`
      features are not on in that build, so a dev-dependency now turns them on for tests only; both now pass; (3) the positions page
      on a phone broke words letter by letter and scrolled the page sideways, a defect recorded in WPM-T279: tables now scroll inside
      their own box and never narrow below their words, and a `select` is no wider than its container (one rule in `app.css`, so
      every table gains it; the whole Playwright suite was re-run); the phone screenshots of positions and the organization shape were
      looked at after the change.
      **Enforcement tests for every new route.** The 52 routes added in Phase 23 (from commit `046028d`) were listed from the diff and
      searched for in the enforcement binaries by path: all but one were named in one; the exception, `POST
      /api/asset-issues/{pid}/return`, now has a test (anonymous 401, worker 403, HR 200). **That is a search by path, not a proof that
      each has a refusal test of each kind**; the tasks say which refusals each asserts, and a few are not asserted (named in their
      entries: erasure and the export for equipment, policies and credentials; a non-manager reading a team count).
      **Also done on 2026-10-25 at the user's request:** a CPD entry may name its skill and a credential from it carries the ESCO and
      SFIA references (see WPM-T284).
      Documents: `plan.md` data summary (the tables as built), WPM-D108 and WPM-D109 added there, `AGENTS/spec-driven-delivery.md` next
      free ids now **WPM-R159, WPM-D110, WPM-T286**, the locale review record, `llms.txt` and `llms.json` regenerated, `check-links`,
      `check-days` and `status.py` pass.
      **What Phase 23 left unbuilt or only partly built** (each is in its task): screens for the pay categories and gap report (T270),
      pay information (T271), the joint assessment (T272), the AI register (T274), pay position analysis (T281), equipment (T282),
      policies (T283), credentials and the crosswalk (T284); the per-decision explanation of a score (T274); the cost and skills
      comparison and editing a target on screen (T280); the holder and requisition links on screen (T279); a schedule for `scim_push`
      and `webhook_deliver`; OAuth protected-resource metadata for MCP; the workforce skill-gap roll-up reading the crosswalk; manager
      counts of open equipment.
      **Not checked, in this task or any:** no real SCIM provider, webhook receiver, MCP client, or Open Badges or Verifiable
      Credentials verifier was run against the service (stubs, and the published key, only); the Directive 2023/970, the AI Act and the
      revised ESRS were read as excerpts and a national transposition not at all (WPM-T268); every new string in the 13 locales is
      AI-written and unreviewed; the page-shot harness's "dark" shot is not dark (the app's theme comes from its own picker, not the
      browser's colour scheme), so no dark screenshot of a new screen was looked at; one earlier request-test run showed a failure that
      two reruns did not reproduce (WPM-T282); no load or soak run; no browser other than Chromium.
- [x] (2026-10-25) WPM-T286 **A screen for policies: the worker's own panel on `/me`.** *(WPM-R156, WPM-D105)* `MyPolicies.svelte` lists the
      newest version in force of each policy aimed at the worker (`GET /api/me/policies`): name, version, document reference, audience,
      and where they stand (acknowledged on a day, due by a day, or overdue by whole calendar days), with a button that posts the
      worker's own acknowledgement (`POST /api/me/policy-acknowledgements`). No one can acknowledge for another, so the panel has no
      such control. Strings under `myPolicies.*` in the 13 locales (AI-written, unreviewed; French "Révision" because "Version" repeats
      English). Verified: `svelte-check` 0 errors, 209 unit tests, Playwright 216 passed / 19 skipped (new: an overdue and a waiting
      policy, the acknowledgement posts `{version_pid}` once and the row shows the day). **Not done:** the screens for the manager's
      counts and HR's policy and version editor and named record (T283 stays `[~]` for those); I did not look at a screenshot of the
      panel, on a phone or otherwise; the API is stubbed in the test, not run against the service; no reminder notification.
- [x] (2026-10-25) WPM-T287 **A screen for equipment: a panel on a worker's page and on `/me`.** *(WPM-R155)* `EquipmentPanel.svelte` lists what the
      worker holds and has held (`GET /api/workers/{pid}/equipment`). When the service lets the caller read the organization's assets
      (HR), the panel also adds an asset, gives a free one to the worker, and closes an issue as returned or, with a note, written off.
      A refusal on the asset list hides the controls and is not shown as an error. No location, cost or value is shown or sent.
      Strings under `equipment.*` in the 13 locales (AI-written, unreviewed; Welsh "Label" because "Tag" repeats English). Verified:
      `svelte-check` 0 errors, 209 unit tests, Playwright 218 passed / 19 skipped (new: give then write off with the note required
      and posted; a caller refused the asset list sees no controls). **Not done:** no screenshot looked at, on a phone or otherwise; the
      API is stubbed, not run against the service; the tests drive `/me` and the worker page was not exercised; a manager's count of
      open equipment; the leaver checklist's equipment line on the movements screen; returned-on and issued-on date pickers (today is used).
- [x] (2026-10-25) WPM-T288 **Screens for credentials and the skills crosswalk.** *(WPM-R157, WPM-R158, WPM-D109)* `MyCredentials.svelte` on `/me`: the
      worker's verified CPD entries, each with "issue a credential"; the signed credential is shown once in a read-only box with a
      download link and is not kept; the worker sees when it was issued or revoked and can revoke it. `SkillCrosswalk.svelte` on `/skills`:
      every mapping with its two skills, confidence, basis, source and whether it counts in gap analysis ("Counted" or "Related only"),
      with a form to add one and a button to withdraw one (HR; a refusal is shown in words). Strings under `credentials.*` and
      `crosswalk.*` in the 13 locales (AI-written, unreviewed). Verified: `svelte-check` 0 errors, 209 unit tests, Playwright 220 passed
      / 19 skipped (new: issue, see the credential once, revoke, issue again; a broader mapping shown as related, adding one posts the
      expected body); the existing skills tests needed a stub for the new read, and the panel's error has its own test id so the page's
      does not clash. **Not done:** no screenshot looked at, on a phone or otherwise; the API is stubbed, not run against the service,
      so the credential download and a real verifier were not exercised; HR's revoke of someone else's credential has no screen; the
      crosswalk form does not hide itself from a caller who cannot write; the skill picker on a CPD entry (the API takes `skill_pid`).
- [x] (2026-10-25) WPM-T289 **A skill picker on the CPD entry form.** *(WPM-R157)* `/cpd` loads the catalogue and offers an optional "Skill
      developed" choice; the entry is posted with `skill_pid` only when one is chosen, and an entry that names a skill shows its name in
      the list. A credential issued from such an entry carries the skill's ESCO and SFIA alignments (WPM-T285). Two strings
      (`pages.cpd.skill`, `pages.cpd.no_skill`) in the 13 locales (AI-written, unreviewed). Verified: `svelte-check` 0 errors, 209 unit
      tests, Playwright 221 passed / 19 skipped (new: the body carries `skill_pid`, the row shows the name; with none chosen the body
      has no `skill_pid`). **Not done:** no screenshot looked at; the API is stubbed, so the alignment in a real signed credential was
      not seen from the screen (it is asserted in the service tests, WPM-T285); the picker is a plain list of the whole catalogue with no
      search, so a large catalogue is long; an existing entry's skill cannot be changed or added after the fact.
- [x] (2026-10-25) WPM-T290 **Screens for policies: HR's page and a manager's team counts.** *(WPM-R156, WPM-D105)* `/policies` (in the navigation
      drawer): the organization's policies with every version (reference, effective day, audience, calendar days to acknowledge), a form
      to name a policy, a form to add the next version (department and job-title audiences ask for the value), and the named record of a
      version by worker number, which the service audits when it is opened. `TeamPolicies.svelte` on `/me`: for each policy aimed at the
      manager, "N acknowledged, M waiting" from the floor and "Fewer than 10 people: no count is shown" under it; a version aimed at
      nobody in the team is left out, and no name is listed. Strings under `policies.*`, `teamPolicies.*`, `nav.policies` and
      `titles.policies` in the 13 locales (AI-written, unreviewed). Verified: `svelte-check` 0 errors, 209 unit tests, Playwright 223
      passed / 19 skipped (new: HR adds a policy, a department version posts the expected body, the named record lists both people; a
      manager's counts shown, withheld and absent). **Not done:** no screenshot looked at, on a phone or otherwise; the API is stubbed,
      not run against the service; the manager's panel counts only versions aimed at the manager themself (it takes the version list from
      `GET /api/me/policies`), so a policy aimed at the team but not at its manager is not counted there; the page does not hide itself
      from a caller who cannot write (the service refuses and the words are shown); no way to correct a policy's name; no reminder.
- [x] (2026-10-25) WPM-T291 **A policy can be renamed, and workers are reminded.** *(WPM-R156, WPM-D105)* Both were listed as not built under WPM-T283
      and WPM-T290; the user asked for them. `PATCH /api/policies/{pid}` corrects the name (unique in the organization, its own name is
      no clash, versions and acknowledgements untouched, audited as `policy_renamed` in the same transaction); a rename control on
      `/policies`. `rules::policy::remind_now` (pure) and the loco task `policy_reminders [days_ahead:0-30] [as_of]` push a
      `policy_due` notification to a worker who has not acknowledged the newest version in force aimed at them once its day due is
      within 3 calendar days or past, once per worker and version; the notification names the policy and the day, no text. Not
      scheduled: the operator runs it daily (deployment table updated). Verified (Postgres 18, Podman): clippy pedantic clean; 808
      unit tests (the closed list of notification kinds now has `policy_due`); 153 request tests (new: a clash, an empty and a too-long
      name, an unknown policy, the policy's own name, trimming, a version keeping its title, no audit no write, a window of 3 sends
      nothing for a due day 4 calendar days away and a window of 4 sends one each, idempotent, an acknowledged worker left alone,
      nothing sent for a day when no version was in force); every `enforcement_*` binary, `chaos`, `request_log`, `retention_schedule`,
      `security` and `route_coverage` pass; `enforcement_pay_gap` also asserts 401 unauthenticated, 403 for a worker and 200 for HR on
      the rename. Two faults tried and caught: the window comparison `<=` made `<` (unit test), the `pid != this` filter removed (the
      own-name case). UI: `svelte-check` 0 errors, 209 unit tests, Playwright 223 passed / 19 skipped (rename on `/policies`); one
      earlier full run failed `pickers.spec.ts` once ("locale") and passed three reruns and a full rerun, not explained. **Not done:**
      no screenshot looked at; the notification was not looked at on screen; the `keycloak` binaries not re-run; a second reminder for a
      version still unacknowledged; a reminder to a manager about their team; the task is not scheduled; the rename was not run through
      a real client; `shared_cache_upstream` ran 0 tests here (filtered out).
- [x] (2026-10-25) WPM-T292 **A screen for pay position analysis (`/pay-range`).** *(WPM-R154, WPM-D108)* A page in the navigation drawer that reads
      `GET /api/reports/pay-range` for an organization, an optional "as of" day and an outlier cut-off in points of compa-ratio. It
      shows the basis and derivation the service states, the currency, who was left out (an exact count only from the floor, else
      "fewer than 10"), everyone analysed, and the four groupings (band, job level, department, location): workers, mean compa-ratio,
      range penetration, and the outlier flag as a group. A group under the floor says "Fewer than 10 workers: nothing is shown" and
      no count; a figure that cannot be worked out says why (no pay or band, would reveal a withheld group, a one-rate band). Basis
      points are placed by `format.basisPoints` (digits only; the service did the arithmetic). A caller without a payroll-level read
      sees the app's refusal and no figure. Strings under `payRange.*`, `nav.payRange`, `titles.payRange` in the 13 locales
      (AI-written, unreviewed; four locales needed their own wording for "Compa-ratio"). Verified: `svelte-check` 0 errors, 210 unit
      tests (new: `basisPoints`), Playwright 225 passed / 19 skipped (new: figures, a withheld group, an outlier below, the unknown
      reason, the cut-off sent to the service; a refusal). I looked at a desktop and a 390-pixel screenshot of the page with stub
      data: the table scrolls inside its box on the phone and nothing overflows. **Not done:** the API is stubbed, so the screen was not
      seen with a real report; a grouping with no groups shows only its header row; no dark screenshot; the currency cannot be chosen
      on screen (the service defaults to the most common); the read is audited by the service but the screen does not say so.
- [x] (2026-10-25) WPM-T293 **Pay position screen: the five limits recorded under WPM-T292, and a defect the real run found.** *(WPM-R154, WPM-D108)*
      Asked for by the user. (1) **Seen with a real report:** a real service (`WORKFORCE_PLANNING_MANAGEMENT_REQUIRE_AUTH=0`, Postgres 18 in Podman) with 54
      seeded workers (four groups on band 6, four on band 4; salary set in the database, since no API sets one) and the built UI
      through the proxy; a new live spec `tests/live/pay-range.spec.ts` (skipped without `WORKFORCE_PLANNING_MANAGEMENT_LIVE_API=1`) asserts a small band is
      withheld, a total that would reveal it is withheld, no worker is named, and a currency nobody is paid in leaves the page saying
      so. With enforcement off the service reports no organization scope, so the spec stubs that one call; the report is real.
      (2) **An empty grouping** says "No one is placed in this grouping." instead of a lone header. (3) **Dark screenshot:** looked
      at, in the real dark theme chosen through the theme store (earlier "dark" shots were not dark); the page reads cleanly, as does
      the 390-pixel one. (4) **Currency** can be chosen: a three-letter code, sent upper-cased only when whole. (5) **The page says the
      read is audited** (the day it covers and who opened it, no figure). **Defect found by the real run and fixed:** the service said
      "fewer than 10" left out when nobody was left out, because `rules::pay_range::left(0, floor)` returned `UnderFloor`; my own unit
      test had enshrined it. Zero now says `exactly 0` (it names no one); one to nine is still not counted. A new unit test; spec
      line in `payroll-compensation.md` corrected. Verified: clippy pedantic clean; 809 unit tests; 153 request tests;
      `enforcement_pay_gap`, `enforcement_need_to_know`, `security`; UI `svelte-check` 0 errors, 210 unit tests, Playwright 226
      passed / 19 skipped (new: empty groupings, the audit line, the currency sent only when whole); the live spec 2 passed.
      **Not done:** the rest of the live suite and the other `enforcement_*`, `chaos`, `retention_schedule` binaries were not re-run
      for this change (only the listed ones); the outlier flag was seen only as "not worked out" in the real run, because the
      seeded data withholds the total, so a real "above" or "below" has not been seen on screen (the stubbed test shows it); the
      locale text of the new strings is AI-written; the app's sign-in and scope were not exercised (the live run stubs the scope).
- [x] (2026-10-25) WPM-T294 **A screen for pay categories and the gap report (`/pay-gap`), seen against a real service; a misleading reason fixed.**
      *(WPM-R144)* A page in the navigation drawer: the categories of workers (name, stated basis, job titles one per line; add, edit,
      remove, with the service's words on a refusal) and the seven indicators for an organization, an optional day, an optional
      currency and the choice of how variable pay is taken. Each figure shows women's and men's pay and the gap (positive means men
      are paid more), or says withheld ("fewer than 10 of one sex") or why it is unknown; quartiles, the gap by category, who was left
      out (exact only from the floor or when none), the reporting tier and next due day, the audit line, and a link to the CSV. Pay is
      formatted with `Intl` in the page's locale and the gap by `basisPoints`. Strings under `payGap.*`, `nav.payGap`,
      `titles.payGap` in the 13 locales (AI-written, unreviewed). **Seen against a real service** (`WORKFORCE_PLANNING_MANAGEMENT_REQUIRE_AUTH=0`, equality
      monitoring on with a recorded basis, Postgres 18 in Podman, 48 seeded workers with sex answers and two categories; salary and
      sex set in the database): a live spec `tests/live/pay-gap.spec.ts` (skipped without `WORKFORCE_PLANNING_MANAGEMENT_LIVE_API=1`) asserts the category with
      both sexes over the floor shows a figure and the one with three men is withheld, no worker is named on the page or in the
      CSV, and the CSV link answers. I looked at light, dark and 390-pixel screenshots. **The real run found, and I fixed:** the
      overall indicators said "Nobody in the group" when the truth is that WPM holds no variable pay; `rules::pay_gap` now gives the
      reason `variable_not_recorded` when workers can be compared but nobody's variable pay is recorded (a unit test; two faults
      tried and caught: the override removed, and its non-empty guard removed; one older test's expectation updated). It also showed
      the quartile label repeating "(1 lowest)" on every row and an "Edit" button labelled "Rename"; both fixed. I wrongly wrote in
      the live README that the service empties its database on start; it does not, the Rust request tests do, and the README is
      corrected. Verified: clippy pedantic clean; 810 unit tests; 153 request tests; `enforcement`, `enforcement_equality`,
      `enforcement_pay_gap`, `enforcement_pay_information`, `enforcement_need_to_know`, `enforcement_me`, `security`,
      `retention_schedule`, `route_coverage`; UI `svelte-check` 0 errors, 210 unit tests, Playwright 229 passed / 19 skipped (new: the
      indicators with their reasons, withheld cells, the CSV link; creating a category from titles one per line and removing it; a
      refusal), the live spec 2 passed. A first full Playwright run failed many tests by timeout while another process on the machine
      saturated it; with two workers and a longer timeout they all passed. One request test
      (`pay_assessment` audit-refusal) failed in one full run, with a panic inside the loco test harness, and passed alone and in
      the next full run: not explained. **Not done:** `chaos`, `request_log`, `shared_cache_upstream` and the other `enforcement_*`
      binaries were not re-run for this change; no real variable-pay figure has been seen (WPM holds none); a real figure with a
      negative gap was not seen; the category editor was not seen against the real service (the live run only lists); a median per
      category is not computed (a service gap); sign-in and scope were not exercised (the live run stubs the scope).
- [x] (2026-10-25) WPM-T295 **Screens for pay information: the worker's request and HR's queue and answer.** *(WPM-R145)* `MyPayInformation.svelte` on
      `/me`: the worker's own requests with the day asked and the day due (or overdue, or answered) and a button to ask, disabled while one
      waits (the service also refuses a second); no figure is shown there. `/pay-information` (in the navigation drawer): the queue
      with who asked, a status filter, "Work out the answer" (payroll-level read, audited by the service) showing the worker's own
      pay, their category and its stated basis, and each sex's average, a withheld one saying so with the floor; shown once and not
      stored; "Record as answered" keeps only the day. Strings under `payInfo.*`, `nav.payInformation`, `titles.payInformation` in
      the 13 locales (AI-written, unreviewed). **Seen against a real service** (`WORKFORCE_PLANNING_MANAGEMENT_REQUIRE_AUTH=0`, equality monitoring on, Postgres
      18 in Podman, 48 workers, two categories; two requests inserted in the database because asking needs a token): a live spec
      `tests/live/pay-information.spec.ts` asserts the overdue request leads the queue, the answer for a woman in a category with
      both sexes over the floor shows pay and both averages, the answer for a man in a category with three men withholds his sex's
      average, only the two askers are named, and recording it as answered shows "Answered". I looked at light, dark and the answer
      screenshots. **A defect the real run showed, and its fix:** the derivation text had a stray backslash ("in the same \
      category"): a string continuation written as two backslashes is a literal backslash and a line break. 28 lines in six
      controllers had it (`pay_information`, `positions`, `skill_gaps`, `pay_assessment`, `planning/org_shape`, `training_plan`),
      some from earlier phases; all now use a single backslash, and a unit test (`source_text_guards`) fails if any source line ends
      in a doubled backslash (checked by putting one back). Verified: clippy pedantic clean; 811 unit tests; 153 request tests;
      every `enforcement_*` binary, `chaos`, `request_log`, `retention_schedule`, `security`, `route_coverage`; UI `svelte-check` 0
      errors, 210 unit tests, Playwright 232 passed / 19 skipped (new: ask once and no figure; HR's answer with a withheld average and
      recording; a refusal in words); the live spec 2 passed; a real derivation read with `curl` after the fix. **Not done:** the
      worker's panel was not run against the real service (asking needs a token, and enforcement is off there); no phone screenshot of
      the queue was looked at; no real answer for a worker with no category or no pay was seen (the stubbed UI shows the wording only);
      the yearly notice and a worker's view of an answer are not built (HR gives it to them); `keycloak` and `shared_cache_upstream`
      not run; the new strings are AI-written and unreviewed.
- [x] (2026-10-25) WPM-T296 **A screen for the joint pay assessment: a section of `/pay-gap`.** *(WPM-R146)* `JointAssessment.svelte`, under the indicators and
      using the same organization, day, currency and variable-pay choice: the threshold and the calendar months to remedy; for each
      category its gap in basic pay, the report date, and the signal in words (a joint assessment is due, with the day the period
      ended; pending until a day, or until the gap is reported; not due because the gap is under the threshold, justified, remedied
      or already assessed; cannot be said because the gap is withheld or cannot be worked out); what has been recorded; and a form
      to record, for a category and a report date, a justification (10 to 1,000 characters, stopped by the form when too short), the
      remedy day, the assessment day with its outcome (the closed list) and the representatives by name. It reports; a person
      records. Strings under `jointAssessment.*` in the 13 locales (AI-written, unreviewed; German "Stand" and French "Indication"
      because "Signal" repeats English). **Seen against a real service** (the T294 set-up: Care at a 5.00% gap, Legal withheld): a
      live spec `tests/live/joint-assessment.spec.ts` asserts the real signal is pending until reported, due once a report date
      eight months ago is recorded with nothing justified, and not due once a justification is recorded; the withheld category cannot
      be said. I looked at the screenshot with the due signal. Verified: UI `svelte-check` 0 errors, 210 unit tests, Playwright 233
      passed / 19 skipped (new: due, withheld, recording a justification and an assessment with the expected body and no remedy
      day); the live spec 1 passed (a first attempt failed because its own earlier run had already recorded data, which is why the
      README says to clear the records). **Not done:** the Rust side is unchanged, so its suites were not re-run; the screen was not
      seen on a phone or in the dark; the service's refusals (a justification shorter than ten characters, a remedy dated before the
      report) were not seen on screen: the form stops the first itself and the second was not tried; a remedy and a "remedied"
      signal were not seen against the real service; the link to a recognised body is only a name typed in (Phase 18's bodies are not
      built); the new strings are AI-written and unreviewed.
- [x] (2026-10-25) WPM-T297 **A screen for the AI and scoring register (`/ai-register`).** *(WPM-R148, WPM-D103)* A page in the navigation drawer, readable
      by anyone signed in (it is a notice of how people are scored): the date the Annex III duties apply and whether they now do;
      each of the eight scoring features (S1 to S8) with what it is, who works it out, what it informs and what it is made of (the
      service's own English wording, marked as such), and what the deployer recorded: the category chosen, the overseeing role, when
      representatives and workers were informed, how long logs are kept and why when under six months. A field with nothing recorded
      says "Not recorded", never "none"; a retention under the six months Article 26(6) names is flagged. HR and administrators record a
      feature through a form that replaces what is there (an empty field is cleared); a refusal shows the service's words. The
      service's note that the register is not a classification, a certification or evidence of compliance is shown. Strings under
      `aiRegister.*`, `nav.aiRegister`, `titles.aiRegister` in the 13 locales (AI-written, unreviewed). **Seen against a real
      service** (`WORKFORCE_PLANNING_MANAGEMENT_REQUIRE_AUTH=0`, Postgres 18 in Podman): a live spec `tests/live/ai-register.spec.ts` asserts eight features
      with six unknown fields each, that three months of retention with no reason is refused by the service in words and nothing is
      recorded, and that with a reason it is recorded and flagged. I looked at light, dark and 390-pixel screenshots; the first
      layout stacked nine label-value pairs per card into a very long page, so they now sit side by side on a wide screen (the page is
      about a quarter shorter) and stack on a phone. Verified: UI `svelte-check` 0 errors, 210 unit tests, Playwright 235 passed / 19
      skipped (new: what is recorded and unknown, the short-retention flag, recording with the expected body; a refusal in words); the
      live spec 2 passed. **Not done:** the Rust side is unchanged, so its suites were not re-run; the per-decision explanation
      (Article 86, not read) and the link to a recognised body are not built; the page is still long (eight cards) and was not given
      a way to collapse them; only the new layout's dark and light shots were looked at after the change on the wide screen, not the
      phone; the feature text is English only (it comes from the service); the new strings are AI-written and unreviewed.
- [x] (2026-10-25) WPM-T298 **The workforce skill-gap roll-up reads the skills crosswalk.** *(WPM-R158, WPM-D109)* Listed as not built under WPM-T284: the
      roll-up is counted in SQL (`controllers/gap_sql.rs`) and did not read mappings, so a person whose declared skill was mapped to a
      need was graded as having declared nothing there, while their own view graded it. The SQL now grades a need the person did not
      declare through the best `exact` or `close` mapping from a skill they did declare (a lateral join: the most confident, then the
      highest declared level, as `rules::crosswalk::apply` does); a direct declaration is never overridden; `broader` and `narrower`
      are never counted. This also reaches the other readers of the graded set (the staff below a need, for training hours). The
      roll-up's derivation text says so. A new request test grades the same two people both ways: before any mapping both needs are
      unknown; a broader mapping changes nothing; a close mapping puts one worker above a need and a worker whose exact mapping from a
      lower declared level outranks a close one from a higher level is below it; the person's own view agrees (including
      `through_mapping`); and a direct declaration is not overridden. Two faults tried and caught: the exact-first ordering removed,
      and `broader` admitted. Verified (Postgres 18, Podman): clippy pedantic clean; 811 unit tests; 154 request tests; every
      `enforcement_*` binary, `chaos`, `request_log`, `retention_schedule`, `security`, `route_coverage`. **Not done:** the roll-up does
      not say how many of its figures went through a mapping (the per-person view does); no timing was taken, so the cost of the
      lateral join on a large catalogue of mappings and workers was unmeasured (WPM-T299 measured it and replaced the join; the
      index on `skill_mappings.to_skill_pid` I said was missing is there, `skill_mappings_by_target`); the UI was not touched, so no screen was checked; the `keycloak`
      and `shared_cache_upstream` binaries were not run.
- [x] (2026-10-25) WPM-T299 **The roll-up's crosswalk lookup measured, and made a quarter of the cost.** *(WPM-R158, WPM-R142)* WPM-T298 left the cost unmeasured. On a
      throwaway Postgres 18 (Podman) with 20 000 workers, 500 skills, 40 roles of 12 needs, 500 000 declarations and 3 000 mappings
      (240 000 needs after merging), the grading query alone took **195 ms** before the crosswalk, **1 854 ms** with the per-need
      lateral lookup of T298, and the endpoint answered in **about 3.1 s**. The lookup is now driven from the declarations and joined
      to the merged needs once (`controllers/gap_sql.rs`): **803 ms** for the query and **about 1.1 s** for the endpoint, with the
      same answer (every group's count of met, below and undeclared, 240 000 people over 1 536 groups, 273 skills ranked identically,
      compared against the lateral form), and the "workers with needs" count no longer evaluates the mapping work at all. Two
      intermediate forms were tried and timed (a join per need, 2.0 s; the declaration-driven join with an extra direct-level
      join, 1.4 s) and gave the same results. The T298 request test still grades the same people both ways and its two faults are
      still caught by it. Verified (Postgres 18, Podman): clippy pedantic clean; 811 unit tests; 154 request tests; every
      `enforcement_*` binary, `chaos`, `request_log`, `retention_schedule`, `security`, `route_coverage`. **Not done:** this is one
      dataset on one laptop under heavy load from other processes (the machine's load average was above 70 during the later runs),
      so the numbers say "about a quarter of the cost", not a guarantee; it is still about four times the 195 ms of the query
      without the crosswalk, and no larger dataset (or a department-filtered call) was timed apart from one early department read
      (0.2 s on the lateral form); the roll-up runs the grading twice (rows, and "workers with needs") and the plan still sorts 240 000
      rows, so a materialised or cached roll-up would be the next step if it is too slow; no load test of the endpoint was run; the
      first full run hung for an hour in `chaos` waiting on a package-cache lock held by another project's cargo, and passed when
      run alone.
- [x] (2026-10-25) WPM-T300 **A schedule for the recurring tasks.** *(WPM-R151, WPM-D106)* `scim_push` and `webhook_deliver` were listed as having no schedule, and
      the deployment page said to "schedule each with cron" with no file to start from. `config/scheduler.yaml` is now a job list for
      Loco's own scheduler: `webhook_deliver` every minute, `snapshot_headcount`, `early_warning_sweep`, the four reminder tasks and
      `verify_audit_chain` daily, `oversight_pack_freeze` on the first three days of the month (it is idempotent, so the first run
      writes and the others skip), and `scim_push` every 15 minutes under its own tag `scim`, because it fails every run unless
      `WORKFORCE_PLANNING_MANAGEMENT_SCIM_BASE_URL` and `WORKFORCE_PLANNING_MANAGEMENT_SCIM_TOKEN` are set. Start one with `cargo loco scheduler --config config/scheduler.yaml --tag
      wpm` (or `--tag scim`; `--list` shows the jobs). A new test `tests/scheduler_config.rs` loads the file through Loco's own loader
      (so every job names a real task), fails if a registered task is neither scheduled nor named as run by hand with a reason
      (`seed`, `import_esco`, `import_framework`, `replay_erasures`), and checks every cron has six or seven fields, every job has a tag,
      `scim_push` is not in the default tag, and the daily jobs leave day, month and weekday open; three faults tried and caught (a
      job removed, a task name misspelt, `scim_push` given the default tag). INSTALL, the deployment table and the integrations spec are
      updated; the old INSTALL text named only three tasks. **Seen working:** against a throwaway Postgres 18 migrated with `db
      migrate`, `--list` printed the real file's ten jobs and a scheduler on a copy with three-to-five-second schedules ran
      `webhook_deliver`, `policy_reminders` and `verify_audit_chain` as child processes, each exiting 0 (`{"delivered":0,...}`,
      `{"ok":true,"entries":0,...}`). Verified: `scheduler_config` 2 passed; the rest of the suites were not touched (the change is a
      config file, a test and documents). **Not done:** the real file's own times were not waited for (the check used a copy with
      short ones); a delivery to a real receiver and a SCIM push to a real provider were not seen through the scheduler (their task
      tests and stubs stand as before); the scheduler is not started by `compose.yaml` or any deployment manifest here (there is none
      for the API), so a deployer must start it; two schedulers at once were not tried (the tasks are idempotent, by their tests);
      job output goes to the scheduler's output, so `webhook_deliver` writes a line a minute; time zone is the host's.
- [x] (2026-10-25) WPM-T301 **The outbound webhook flow run against an independent receiver.** *(WPM-R151, WPM-D106)* "No real webhook receiver was ever run" had stood in every
      report. `scripts/check-webhook-flow.py` is a receiver written from the spec alone (it shares no code with the service: it recomputes
      `X-WPM-Signature: t=<unix>,v1=<HMAC-SHA256 of "<t>.<body>">` from the shared secret and checks the timestamp) and a driver for a
      running demo service. Run against the real service (`WORKFORCE_PLANNING_MANAGEMENT_REQUIRE_AUTH=0`, Postgres 18 in Podman, `WORKFORCE_PLANNING_MANAGEMENT_WEBHOOK_SECRET_E2E` set on
      both sides) and, for the first delivery, through the real Loco scheduler running `webhook_deliver` as a child process: a worker
      moved to active queued one delivery with **no body** (the log row has no column for one); the receiver verified the signature, the
      timestamp was fresh, the body was exactly `{id, kind, subject, occurred_at}` with a `worker:<pid>` URN and no name or number, and
      the log said delivered, status 200, attempt 1. A receiver answering **503**: the delivery stayed pending with status 503,
      attempt 1, and the next try one minute later; an immediate second run sent nothing; after the minute, with the receiver answering
      200, the same delivery went through on **attempt 2**. A receiver answering **400**: the delivery was marked failed, status 400,
      and was not sent again. The script passes (`--retry` includes the wait) and is repeatable. Found on the way, in my own use, not in
      the service: a subscription's `secret_ref` must be the whole variable name (`WORKFORCE_PLANNING_MANAGEMENT_WEBHOOK_SECRET_<NAME>`), which the service says
      in words; the task's one-line summary counts every delivery due, including other subscriptions', so the script checks the log of
      its own subscription and not that summary. Verified: the script's checks pass (200, 503 then retry, 400); no Rust or UI file was
      changed, so the suites were not re-run. **Not done:** one receiver, one machine, plain `http` to `127.0.0.1` (the allowed local
      form); `https` and a real third-party receiver were not used; the scheduler's own one-minute schedule was not waited for (a
      copy with a three-second schedule delivered the first); a delivery of `worker_terminated`, `worker_retired` or `leave_approved`
      was not seen (only `worker_activated`); the script was not run against a database holding other subscriptions or real data; the
      receiver was not tried with a wrong secret (the unit tests of `rules::webhook` cover a tampered body and a wrong secret); a
      SCIM provider was not run (WPM-T276 used a stub; Keycloak has no SCIM endpoint), so that item stands.
- [x] (2026-10-25) WPM-T302 **The SCIM push run against an independent SCIM server; a back-off one step too long fixed.** *(WPM-R150, WPM-D102)* The reports said, run after run, that no real SCIM
      provider was ever run (WPM-T276 used a stub of the service's own making). `scripts/check-scim-flow.py` is a SCIM 2.0 server written from
      RFC 7643 and RFC 7644 (bearer authentication; `POST /Users` giving 201 with an `id` and `meta`, and 409 `uniqueness` on a duplicate
      `userName`; `GET /Users?filter=externalId eq "…"` giving a ListResponse; `PUT /Users/{id}` replacing, 404 for an unknown id) and a
      driver for a running demo service; the server also records violations (an attribute outside the core and enterprise schemas that WPM is
      meant to send, any contact or cost detail, an enterprise attribute without its schema URN, a `manager.value` it never issued, a wrong
      content type). Run against the real service (`WORKFORCE_PLANNING_MANAGEMENT_REQUIRE_AUTH=0`, Postgres 18 in Podman) through the real task `scim_push`, scoped to a
      fresh organization by `WORKFORCE_PLANNING_MANAGEMENT_SCIM_ORGANIZATION`: a manager and two reports were created **manager first**, a report's `manager.value` was the
      id the provider gave the manager, `userName` and `employeeNumber` were the employee number, `externalId` a `worker:<pid>` URN, no
      violation; a second push sent nothing (three unchanged); a job-title change gave one `PUT` to that user's own id and no extra user; a user the
      provider already held was found after `POST` answered 409 (`POST`, `GET` by `externalId`, `PUT`) with no duplicate; a 503 was recorded
      (non-zero exit, the next run waits and sends nothing); a rejected bearer token failed the push, created nothing and appeared in nothing the task
      printed; and after the back-off the push went through (`--retry` waits it out). **A defect the real run showed, and its fix:** the spec says a
      failure is retried "one minute doubling", but the task waited **two** minutes after the first failure (it passed the post-increment attempt
      count to `backoff_seconds`, whose index 0 is one minute; the webhook task already subtracted one). The task now subtracts one; the request
      test asserts the first retry is not due at 59 seconds and due at 61, and fails if the old line is put back (checked). The script's own
      checks were proved able to fail by making the server refuse `title`: both "no violation" checks then fail. Verified (Postgres 18, Podman):
      clippy pedantic clean; 811 unit tests; 154 request tests; every `enforcement_*` binary, `chaos`, `request_log`, `retention_schedule`
      (re-run alone after a package-cache lock held by another project's cargo hid its line), `security`, `route_coverage`, `scheduler_config`;
      the SCIM script passes, with the retry. **Not done:** one server I wrote, on `http://127.0.0.1` (the allowed local form), no third-party
      identity provider (Keycloak has no SCIM endpoint; a real Entra or Okta tenant was not available); the server implements only what the task
      calls (no `PATCH`, no `DELETE`, no `/ServiceProviderConfig`, no pagination beyond one page, no ETag or `If-Match`); a leaver's `active:
      false` and a deleted record's deactivation were not run through it (the request test covers them); the manager-before-report ordering
      was seen for one level only; the script was not run against a database holding other organizations (it scopes itself by organization);
      the scheduler's own 15-minute schedule was not waited for.
- [x] (2026-10-25) WPM-T303 **The credential flow run against an independent verifier.** *(WPM-R157, WPM-D109)* "No Open Badges or Verifiable Credentials verifier was ever run" stood in every
      report. `scripts/check-credential-flow.mjs` is a verifier written from RFC 7515 and RFC 8037 (the JWS), the W3C VC Data Model 2.0, Open Badges 3.0
      and the Bitstring Status List v1.0, using only Node's crypto, zlib and fetch; it shares no code with the service. It mints its own test tokens (PASETO
      v4.public with a throwaway key; `--print-env` prints the settings to start a service with) so a worker acts as themself through `/api/me`, which needs sign-in on.
      Run against the real service (sign-in on, the reference ABAC policy, Postgres 18 in Podman, a throwaway signing key): an entry nobody verified is
      refused (422) and with no token 401; the issuer's key is public and is the public half of the key the service was started with; the
      credential is a compact JWS, `alg` EdDSA, `typ` `vc+jwt`, with the issuer's `kid`, **and verifies against the published key**; the contexts are VC 2.0
      then Open Badges 3.0.3; the types are `VerifiableCredential` and `OpenBadgeCredential`; an `AchievementSubject` with no subject id; the alignments carry the
      skill's ESCO (with `targetUrl`) and SFIA references; **no name, employee number, token subject or email** is in it; the status entry is a
      `BitstringStatusListEntry` for revocation; the public list is itself a signed `BitstringStatusListCredential`, purpose revocation, multibase `u`, 131 072
      bits, this credential's bit **0**; another person cannot revoke it (404); after the worker revokes it the bit is **1** on a list that still verifies, and the
      credential's own signature is unchanged; it can be issued again as a new one; a credential with its payload changed, a credential under another key
      and a header saying `alg: none` are all refused. The checks were proved able to fail with two mutants (signatures not checked: both tamper checks fail; a
      wrong expected issuer key: the key check fails). **Found on the way, in the script and not the service:** my first "nothing about the person" check also
      forbade the activity title, but the service names the achievement by it, as the spec says (a badge needs a name); the check now asserts that explicitly.
      **A property worth knowing, not a defect:** the title is free text the worker typed, so personal detail in it would travel in the credential they share.
      Verified: the script passes (and is repeatable: its skill references are unique per run); no Rust or UI file was changed, so the suites were not re-run.
      **Not done:** one verifier I wrote, over `http://localhost`; no third-party Open Badges or wallet verifier (for example the 1EdTech validator) was run, so
      interoperability beyond the standards as I read them is unproven; the Data Integrity proof form and key rotation are not built; status list
      caching and its time-to-live were not checked; a credential for a skill assessment is not built; the worker's `/me` credentials panel was not run
      against this sign-in-on service (the UI needs a session, not a token).
- [x] (2026-10-25) WPM-T304 **OAuth protected-resource metadata for the MCP endpoint, and the MCP server run against an independent client.** *(WPM-R149, WPM-D101)* "OAuth
      protected-resource metadata" stood as not built, and no real MCP client had been run. **Built:** `GET /.well-known/oauth-protected-resource` and
      `.../mcp` (RFC 9728), public (in `is_public_path`), from the new settings `WORKFORCE_PLANNING_MANAGEMENT_MCP_RESOURCE` (the endpoint's URL as clients reach it) and
      `WORKFORCE_PLANNING_MANAGEMENT_MCP_AUTHORIZATION_SERVERS` (comma-separated `https` issuers): 404 until both are set, 500 if they are unusable, never a made-up document. The pure rules
      are in `rules::mcp` (`metadata_path`, `metadata_url`, `protected_resource`, `challenge`; 3 new unit tests: the path-aware well-known path, the document and
      its exact keys, the challenge). Every `401` now carries `WWW-Authenticate: Bearer` (RFC 6750; none did before) and on `/mcp`
      `Bearer resource_metadata="<the metadata URL>"`, as the MCP authorization section asks (`challenge_mw`, outside the sign-in layer). Token audience
      binding is not built: WPM is not an authorization server and does not check that a token was issued for this resource. **Tests:**
      `enforcement_pay_gap` asserts the document is public once configured and 404 before, both well-known paths, the 401 challenge with and without
      the pointer, an API route's 401 without the pointer, and a 500 for an `http` authorization server; two faults tried and caught (the `/mcp`
      path made non-public; the challenge layer removed). **The independent client** `scripts/check-mcp-flow.mjs` is written from the MCP specification
      revision 2025-11-25, JSON-RPC 2.0 and RFC 9728 with Node's fetch, sharing no code with the service, with test tokens minted from a throwaway key
      (`--print-env` prints the settings; sign-in must be on). Against the real service (sign-in on, the reference policy, Postgres 18 in Podman) all its checks
      pass: the 401 challenge and the metadata it points at (public, `resource` equal to the endpoint URL, https authorization servers, header bearer
      method, nothing about anyone); `initialize` echoing the request id and the pinned revision, capability `tools` only, `serverInfo`; the initialized
      notification answered 202 with no body; ping; `tools/list` (ten tools, each with a name, description and object input schema, unique names, none
      read like a write, none declared not read-only); a call the caller may make returning text content; a call the API refuses the caller returning a
      **tool error** (`isError`, saying 403) and not a protocol error; an unknown tool, -32602; a route-steering argument refused; the same tool for another caller
      answering for that caller; an unknown method, -32601; a body that is not JSON, 400 with -32700; a protocol version the server does not speak, 400; an
      `Origin` not listed, 403; `GET` 405; the token echoed nowhere. A mutant client expecting another revision fails four checks. **Found, not fixed:** a worker's
      `DELETE /mcp` is refused 403 by the access policy before the route can answer 405 (a service caller gets 405); the spec allows a refusal and the script
      accepts either. Verified (Postgres 18, Podman): clippy pedantic clean; 814 unit tests; 154 request tests; every `enforcement_*` binary, `chaos`,
      `request_log`, `retention_schedule`, `security`, `route_coverage`, `scheduler_config`. **Not done:** one client I wrote, over `http://localhost`, with no real
      authorization server behind the metadata (its `https://login.example.org/...` is a placeholder), so no real OAuth discovery, dynamic client registration or
      token issuance was exercised; no third-party MCP client (an IDE or an agent SDK) was run, so interoperability beyond my reading of the specification is
      unproven; the audience of a token is not checked; resources, prompts, sampling, `outputSchema` and pagination are not built; `WWW-Authenticate` has no
      `error` or `scope` parameters; the DELETE difference above.
- [x] (2026-10-25) WPM-T305 **Dependencies, the Lily design system, the Dependabot changes and the advisory policy updated.** *(WPM-R119)* **UI:** `@lilydesignsystem/svelte-headless`
      0.5.1 to 0.6.1, `svelte-locale-translations` 0.1.0 to 0.3.0, `themes` 0.5.0 to 0.6.0 and `vite` 8.3.4 to 8.3.5 (exact pins, as before; the
      other Lily packages were already latest; the theme stylesheets regenerate, 57). `svelte-check` 0 errors, 210 unit tests and Playwright 235 passed / 19 skipped,
      unchanged. **TypeScript 7.0.2 was tried and is not adopted:** `svelte-check` 4.7.7 and SvelteKit 3.1.0 fail to load it; TypeScript stays on 6.0.3 and
      the package files were restored. `pnpm audit`: no known vulnerabilities. **Rust:** `cargo update` took 26 compatible updates (`tokio` 1.53.3 to
      1.54.1, `redis` 1.7.1 to 1.8.0, `uuid` 1.28 to 1.29, `brotli`, `cc`, the ICU crates and others); a lookup of every direct dependency of the service and the matcher
      against crates.io found none with a newer breaking line, and the matcher's lockfile had nothing to update. **The three open Dependabot pull requests
      (#14, #15, #16) were applied by hand** (their checks were green): `pnpm/action-setup` 6.1.0 in CI, and Redis 7 to 8 in `compose.yaml` and
      `compose.test.yaml`; the five Redis 7 service images in `ci.yml`, which Dependabot does not read, were moved to the same Redis 8 digest, and INSTALL and
      `spec/testing.md` now say Redis 8. **Advisory policy:** `cargo deny check` warned that eleven of the twelve ignored advisories were "not encountered"; those
      eleven are removed from `deny.toml`, so each fails the build again if it returns, and the one that still matches (RUSTSEC-2024-0449, `unsafe-libyaml`,
      unmaintained, via Loco) stays with its note. `cargo deny check` passes (advisories, bans, licences, sources) and `cargo audit` reports no vulnerability for the service or the
      matcher (one allowed warning: the same crate). `scripts/check-actions-pinned.py`: all pinned. Verified (Postgres 18 and **Redis 8.10.2** in Podman, `WORKFORCE_PLANNING_MANAGEMENT_TEST_REDIS_URL` set):
      clippy pedantic clean on the new lockfile; 814 unit tests; 154 request tests, including `redis_is_shared_between_instances_and_fails_open` against Redis 8 (it skips
      without the variable; checked both ways); every `enforcement_*` binary, `chaos`, `request_log`, `retention_schedule`, `security`, `route_coverage`, `scheduler_config`.
      **Not done:** the GitHub pull requests are not closed and nothing is pushed: the changes are committed locally only (this repository's `origin` pushes to Codeberg and fetches
      from GitHub), so closing #14 to #16 now would point at nothing; the GitHub notifications listed were for other repositories and were left alone; the Redis password and TLS
      variants of the shared-cache tests did not run (their variables are not set); `shared_cache_upstream` ran no test here (it is filtered out); the Keycloak and Entra binaries
      were not re-run; the CI workflow was not run, so the new action and Redis 8 service images are untested in CI; there is no `CLAUDE.md`, and no `*-skill` or `*.github.io`
      folder in this repository or beside it, so nothing was updated there; every agent file is already under 40 000 bytes (the largest is 7 382).
- [x] (2026-10-25) WPM-T306 **CI red after the first push of the session's work: four checks, fixed.** *(WPM-R119, WPM-R123)* After the user asked for `main` to be pushed (71 commits), CI on `3c5755a`
      failed in four jobs and I had closed Dependabot pull requests #14 to #16 naming that commit before its CI had finished. The failures were ours and
      predate the dependency commit: (1) **`cargo fmt --check`**: a great many files across the crate had never been formatted (my earlier rule of not
      running `cargo fmt` on the whole crate left the repository red against its own CI); `cargo fmt` now runs clean over 47 files, which exposed
      three missing semicolons in `rules/position.rs` and a 126-line `issue` in `controllers/credentials.rs` (one `#[allow(clippy::too_many_lines)]`
      with a reason), and one import left unused; clippy pedantic is clean again; (2) **`pnpm lint`**: `src/lib/api/wpm.ts` needed two Prettier
      passes; (3) **gitleaks over the whole history**: two findings, both reviewed fixtures and now in `.gitleaksignore` with a reason (the throwaway Ed25519
      seed in `enforcement_pay_gap.rs`, and a made-up idempotency key in a UI unit test); `gitleaks` 8.30.1 (checksum verified) finds nothing now;
      (4) **`scripts/verify-db-roles.sh`**: seven request tests install a trigger that refuses audit rows (WPM-D107), which is DDL, and failed as the
      least-privilege `wpm_app` (`permission denied for schema public`). They now send that DDL through `crate::requests::ddl`, which uses the schema owner's connection
      `WORKFORCE_PLANNING_MANAGEMENT_TEST_DDL_URL` when the drill sets it and the test's own connection otherwise; the tamper tests' `ALTER TABLE ... DISABLE TRIGGER` stay on the app role and are still
      refused. Run locally against a throwaway Postgres 18: 151 passed and the 2 tamper tests refused by the database; the one other failure was the drill passing an
      empty `WORKFORCE_PLANNING_MANAGEMENT_TEST_REDIS_URL` (CI sets a real one), removed. Also run locally: `pnpm run lint`, `svelte-check`, 210 unit tests, the UI build, 814 Rust unit tests,
      `route_coverage`, `scheduler_config`, the matcher's fmt and clippy, `check-links`, `check-days`, `check-actions-pinned`, `check-licenses`. **A lesson recorded in
      `AGENTS/testing-and-verification.md`:** run what CI runs before pushing. **CI result:** run 40232083345 on `42f58b4` passed all 12 jobs. **Not done:** the pull requests were closed before CI finished and their comments say CI had not run, which was true then; the full enforcement binaries were not
      re-run after `cargo fmt` (the request suite was, through the drill; the formatting is behaviour-neutral).
- [x] (2026-10-26) WPM-T307 **The MCP endpoint refuses a token that was not issued for it.** *(WPM-R159, WPM-D110)* Pure rule `rules::mcp::audience_ok` (the two URLs compared as written
      after trimming spaces and one trailing `/`; nothing lower-cased or resolved; an empty resource never matches). `controllers::mcp::token_is_for_this_resource` reads `WORKFORCE_PLANNING_MANAGEMENT_MCP_RESOURCE`; with it
      unset nothing is bound. In `app.rs`'s `/mcp` branch a token that verifies but whose `aud` is not the resource is a `401` ("not issued for this MCP resource"), which `challenge_mw`
      gives the `resource_metadata` pointer. The service has one audience (the verifier checks one), so the deployer sets `WORKFORCE_PLANNING_MANAGEMENT_TOKEN_AUDIENCE` (or the Keycloak audience) to the resource URL;
      WPM-D110 records why there is no second audience. `scripts/check-mcp-flow.mjs --print-env` now prints `WORKFORCE_PLANNING_MANAGEMENT_TOKEN_AUDIENCE` and the script mints tokens for the resource.
      **Verified:** a unit test of the rule (equal, trailing slash and spaces, other path, other host, case, empty); `enforcement_pay_gap` with real tokens (a token for `main-x-service` is a `401` on `/mcp`
      with the metadata pointer once the resource is set; the earlier cases are unchanged) and a **mutation check** (the binding made always-true: that test failed, then restored); clippy pedantic clean;
      the independent client run against a real service started with the printed settings: all checks passed. **Not verified:** the positive case in Rust (a token whose audience equals the
      resource passes the binding), because that binary's verifier is a process global with the default audience: the client run covers it, with the audience set to the resource; the check that a
      token for another audience is refused ran in the client by the verifier, and the binding's own refusal only in the Rust test; the Keycloak backend (the binding reads the same `aud` claim, but no Keycloak suite was run);
      a deployment that sets `WORKFORCE_PLANNING_MANAGEMENT_MCP_RESOURCE` and leaves the audience at its default now gets `401` on `/mcp` until it sets the audience (documented in `deployment.md`).
- [x] (2026-10-26) WPM-T308 **A manager's count of team equipment.** *(WPM-R160, WPM-D111)* `rules::equipment::team_holding` (pure: `no_one`, `withheld` under the floor, else
      `shown {holding, none}`, never more holding than the team), `GET /api/workers/{pid}/team-equipment-count` (the manager themself or HR; direct reports in work today; people, not items),
      in the need-to-know table and the OpenAPI document, and `TeamEquipment.svelte` on `/me` with `teamEquipment.*` in the 13 locales (AI-written, unreviewed). WPM-D111 records that D35 said "open issues" and this counts
      people. **Verified:** a unit test of the rule; a request test against Postgres 18 (ten reports, three hold, one holds two items and counts once, a return of one of two items keeps the person counted, a return of the
      only item drops them, three reports are withheld, no reports is `no_one`, and the answer holds no item, tag or pid) which also caught my wrong argument order for `is_employed_on` (the compiler's suggested swap was wrong too); an
      enforcement test with real tokens (anonymous 401, a manager reads their own, a worker is refused another manager's with 403, HR reads); `route_coverage`; clippy pedantic; `svelte-check` 0 errors, 210 unit tests, `pnpm run lint`, Playwright 236 passed / 19 skipped
      (new: shown, withheld and no panel for no team). **Not verified:** no screenshot looked at; the API is stubbed in the UI test and the panel was not run against the service; the translations. **Added later (2026-10-26):** the request test now also covers twelve reports where one holds, then one has left and one is soft-deleted: the count goes from 11 to 9 not holding, the holder stays counted (ran against Postgres 18).

## Phase 24 — the electronic staff record, absence and line managers, disability and adjustments, succession, deputies and acting up (proposed WPM-R161–R205, WPM-D112–D133; [plan.md](plan.md) sections P to S)

- [x] (2026-10-27) WPM-T309 **Spec round.** *(WPM-R161–R205, WPM-D112–D133)* Four requests on one day, specified together:
      the electronic staff record and pay deductions ([staff-records-and-pay.md](staff-records-and-pay.md), R161–R178, D112–D120),
      absence, sickness absence, work-related stress and help for line managers ([absence-and-line-managers.md](absence-and-line-managers.md),
      R179–R189, D121–D124), and disability, non-visible disability, neurodivergence and reasonable adjustments
      ([disability-and-adjustments.md](disability-and-adjustments.md), R190–R196, D125–D127), and succession, deputies and acting up
      ([succession-deputies-and-acting-up.md](succession-deputies-and-acting-up.md), R197–R205, D128–D133; succession extends WPM-R12,
      and it found that succession entries are missing from the subject-access export). Each asked-for item was checked against `spec/`
      first: contact details (R124), emergency contacts (R41), voluntary equality monitoring (R125), payroll runs and payslips (R13), skills
      (R43), positions (R152), review cycles, band and step (R54), the compliance view over training enrolments and reasonable
      adjustments (R33) exist and are referenced, not rebuilt. Plan sections P, Q and R, the domain model, auth, audit, regulatory,
      glossary, index, `llms.txt`, `llms.json`, the requirements and design pointers, and the next-free-ids line updated.
      **Checked against sources** (tabled in [staff-records-and-pay.md](staff-records-and-pay.md)): UK student loan thresholds and
      rates for 2026 to 2027 and the multiple-plan and default-plan rules (GOV.UK page fetched); NHS Pension Scheme member tiers from 1
      April 2026 and the 23.7% employer rate (NHSBSA and NHS Employers, through search results, not the page itself); ESR's staff
      group, job role and area of work coding (NHS England guide, search excerpts); Agenda for Change pay progression standards
      (Annex 23 and employers' policies, search excerpts); the Core Skills Training Framework's eleven subjects (Skills for Health,
      search excerpts). **Kept, not reopened:** WPM-D73 (no sick-leave reason: stress is assessed in the work instead, D121), WPM-D25
      (no condition or label: extended by D125), the union stance (no check-off deduction, D119), and WPM-D45/D59/D104 (refined, not
      reversed, by D112). **Not checked:** the student loan rounding rule; the Scottish and Northern Irish pension tiers; the current
      NHS Data Dictionary staff group list; the CSTF's per-subject refresher periods; the break in service agreements disregard; the
      seven-day fit note rule beyond common knowledge (it is configuration, none shipped); the HSE Management Standards text (named,
      not quoted); WDES metric wording; any non-UK jurisdiction. No code, migration, test or string changed, so no suite was run.

**Section P — the electronic staff record and pay deductions**

- [x] (2026-10-28) WPM-T310 **Assignments and categories, pure core.** *(WPM-R161, WPM-R162, WPM-D112, WPM-D116)* The FTE total rule, one primary,
      effective-dated change as end-and-start, job role and staff group agreement, unknown categories.
      **Done:** `rules/assignment.rs`: `fte_total`, `fte_problems` (checks the new start day and every later start inside the new
      assignment; the message names the total), `assignment_problems`, `primary_problems` (exactly one current primary; none current
      says nothing), `end_for_change` (old ends the day before the effective date, so no overlap and no gap), `agreement`
      (`Agrees`/`Mismatch`/`Unknown`; only a stated disagreement is a mismatch) and `category_or_unknown`. Dates are inclusive at both
      ends. 9 unit tests; **mutation-checked** twice (`>` to `>=` on the FTE limit; `<=` to `<` on the change day), both caught.
      `cargo fmt`, `cargo clippy --all-targets -- -D warnings` clean. **Not verified:** nothing is wired in (T311); the full `--ignored`
      request suite was not re-run, as no controller or migration changed. **Choice to confirm:** the cross-organization total
      (R161) is advisory and is not in this module; it belongs with the person-centric record (T313).
- [~] (2026-10-28) WPM-T311 **Assignments and categories, records, API and screen.** *(WPM-R161, WPM-R162)* Migration creating one primary assignment
      per worker from its columns; write-through to the worker row; `positions.holder` to the holding assignment; vocabulary import;
      aggregates with the floor; export and erasure.
      **Part done (2026-10-28), records and API:** migration `000101` (`assignments`; a partial unique index for one open primary; one primary back-filled per
      worker; triggers so a new worker gets a primary, an edit of the worker row's title, department, location or FTE corrects the open primary **in place**, and a
      termination date ends what is open); entity; `GET`/`POST /api/workers/{pid}/assignments` (the worker themself and HR read; HR adds a further assignment; a total over 100
      is a `422` naming it) and `POST /api/assignments/{pid}/change` (end and start; a primary change writes through; `effective_on` today or earlier); categories read
      `unknown` when not recorded; subject-access export and erasure; OpenAPI and the UI's types. **Verified** against Postgres 18 (throwaway, Podman): a request test
      (back-fill and trigger, over-100 refusal, change, write-through, one open primary, trigger correction without history, export, erasure), **mutation-checked** (write-through
      disabled: fails); the full `--ignored` request suite (166), `enforcement`, `enforcement_need_to_know`, `cargo test --lib` (927), clippy clean, `pnpm check` (0/0).
      **Not done:** the category vocabularies and their import, and the job role and staff group agreement check on write (the pure rule exists; with no vocabulary there is nothing
      to ask); `positions.holder` to the holding assignment and `positions.number`; aggregates by staff group, job role and area of work with the floor; ending a non-primary
      assignment; clearing a category; a future-dated change (refused, as nothing would write it through on the day); the screen. **Not verified:** the migration on a database with
      real worker rows (only the back-fill SQL on an empty one, plus the trigger on new rows); a worker whose title or department is over 120 characters is trimmed by the
      trigger, not refused; the UI; the Keycloak suite. **Finding:** a worker edit through the older route changes the open primary in place, so history is made only by
      a change; a deployer who edits the worker row directly loses "what they did on that day".
      **Further part done (2026-10-28), the vocabularies and the agreement check:** migration `000102` (`category_vocabulary`: kind, code, label, standard and its own code
      given together, and a staff group only on a job role; unique per organization, kind and code; none shipped); `GET /api/category-vocabulary?organization=&kind=` (open to a
      signed-in caller in scope) and `POST` (HR); on adding or changing an assignment, a job role whose vocabulary entry names a different staff group than the one recorded is a `422`
      (an unlisted role, a role that names no group, or a blank staff group is `Unknown`, not a mismatch). Request test (entry refusals, uniqueness, listing, both write paths),
      **mutation-checked** (agreement always true: fails); full `--ignored` suite 167, `cargo test --lib` 928, clippy clean. **Not done:** the import of a national list (an ESR
      file), a code outside a non-empty vocabulary is still accepted (the spec does not say it is refused), editing or retiring an entry, a UI. **Also found:** a second change on the
      day an assignment started is refused by the rule (`effective_on` must be after the start), which a HR user will meet when correcting a change made earlier the same day.
      **Further part done (2026-10-28), the aggregates:** `rules::assignment::breakdown` (a person counts once per category, `unknown` is its own cell, a cell under the floor shows
      nothing, **no total is returned** so a hidden cell cannot be found by subtraction) and `GET /api/assignments/breakdown?organization=&by=staff_group|job_role|area_of_work`
      (floor 10, the assignments in force today, no name or worker, the scale ceiling applies). 2 unit tests and a request test (10 workers: a full cell, two under-floor cells, the
      unknown cell, no total, a refused `by`), **mutation-checked** (floor ignored: both fail); full `--ignored` suite 168, `cargo test --lib` 930, clippy clean, `pnpm check` 0/0.
      **Not verified:** complementary suppression across two views (a reader who sets the categories apart by a second request can still difference two cells); the floor is the
      default constant, not the organization's configured one; no UI.

- [~] (2026-10-28) WPM-T312 **Cost centres, financial and subjective coding.** *(WPM-R163–R165, WPM-D116)* Register, unmatched free-text list,
      segment assembly and most-specific-rule derivation in the pure core, position numbers, the coding view.
      **Part done (2026-10-28), the pure core:** `rules/coding.rs`: `structure_problems` and `assemble` (segments from the cost centre, the subjective code, a fixed value or a
      vocabulary kind; a segment with nothing to fill it makes the code incomplete and is named; a value not exactly the segment's length is named and never padded or cut);
      `Rule`, `derive` (the most specific matching rule wins; none is `Uncoded`; a blank fact matches nothing; a rule naming nothing matches nothing; equal matches choose nothing,
      `Ambiguous`), `conflict` (equally specific rules that could match one assignment, including an exact duplicate, are refused when the second is saved), `rule_problems`;
      `CostCentre::open_on`, `check_open` (not in the register, or not open that day, is refused; first and last days are in), `chain` (parents up, loop-safe) and `creates_cycle`.
      12 unit tests, **mutation-checked** three ways (least specific wins; the conflict test ignoring values; the last day excluded), all caught; clippy clean.
      **Not done:** the register, structure and rule tables, API and screens; the unmatched `positions.cost_centre` list; position numbers; the coding view; the cost per cost centre.
      **Not verified:** the pure core above is not wired in on its own; the pay scale band, a rule field, is not yet an assignment fact (T311 holds no band).
      **Further part done (2026-10-28), the register and the assignment link:** migration `000103` (`cost_centres`: code, name, parent, valid from and to, unique per organization;
      `assignments.cost_centre`); `GET /api/cost-centres` (open to a signed-in caller in scope, each with whether it is open today and its parent chain), `POST` (HR; a parent must be
      in the register and open on the first day), `POST /api/cost-centres/{pid}/close` (never deleted, not reopened here), `GET /api/cost-centres/unmatched` (HR: the free-text
      `positions.cost_centre` values that are not a code, with the number of positions, nothing matched or created). Adding or changing an assignment with a `cost_centre` that is not
      in the register or not open on the effective day is a `422`. Request test, **mutation-checked** (open check disabled: fails); full `--ignored` suite 169, `cargo test --lib` 942,
      clippy clean, `pnpm check` 0/0. **Still not done:** the coding structure and subjective rule tables and their endpoints (the pure core exists), position numbers, the coding view,
      the establishment roll-up up the parent chain, the cost per cost centre, `positions.cost_centre` itself pointing at the register, a UI. **Not verified:** a parent that is closed
      later still leaves its children open; the register was not checked against a real finance chart of accounts.
- [~] (2026-10-28) WPM-T313 **Annual service and the person-centric record.** *(WPM-R166, WPM-R167, WPM-D113)* Interval union with a break tolerance
      (pure, clock-free), recognised prior service, `/api/me/record` and the privileged view with other employers reduced to a total.
      **Part done (2026-10-28), the pure core:** `rules/service.rs`: `service` (union of periods with overlaps counted once; a gap up to the
      configured tolerance joins **continuous** service, none set means only touching periods join; total and continuous days and whole
      years, the merged spans, and `None` plus the named references when a period has no start or ends before it starts), `prior_days`
      (recognised prior service, kept apart, never added), `anniversary`. Inclusive days; whole years count from the earliest start, so a
      year ends the day before its anniversary. 12 unit tests, **mutation-checked** twice (the gap comparison; the "reaches the as-of
      date" test for continuous service), both caught; clippy clean. **Not done:** the records (prior-service table, migration), `/api/me/record`,
      the privileged view that reduces other employers to a total, the transferred-training rule, duplicates shown as possible. **Not
      verified:** whole years across several periods are measured from the first start, a reading of R166 that HR should confirm.
- [x] (2026-10-28) WPM-T314 **Statutory and mandatory learning, pure core.** *(WPM-R170, WPM-D117)* Audience matching, the six statuses, refresher
      arithmetic, transferred completions.
      **Done:** `rules/mandatory_learning.rs`: `applies` (audience of staff group, job role, area of work and position against a person's
      current assignments: a stated miss settles it as `No`, a blank category is `Unknown`, any matching assignment is `Yes`, a restricted
      audience with no assignment is `Unknown`, an empty audience is the organization), `status` (the six statuses; the latest completion
      counts; a completion after the as-of date is ignored; a transferred one counts only where the requirement accepts it; once-is-enough
      never expires; due on the as-of day is still in date; `due_soon` inside 90 calendar days), `rollup` (counts per status, `unknown` apart and in
      neither side of the rate, rate `None` with nothing to divide by, `Hidden` below the floor, a floor of 0 read as 1),
      `requirement_problems` (basis, a source for a statutory one, a refresher of at least a month). 15 unit tests, **mutation-checked**
      three ways (expiry on the day itself, the 90-calendar-day edge, a stated miss read as unknown), all caught; clippy clean.
      **Not done:** the records, API and screens (T315); the CSTF mapping (a deployer's import). **Choices to confirm:** `due_soon` counts
      as in date in the rate; the window is a constant, not yet configuration; expiry is the completion date plus the months, with the
      calendar's end-of-month clamp.
- [x] (2026-11-02) WPM-T315 **Statutory and mandatory learning, records, API and screens.** *(WPM-R170)* Requirements, recorded completions, the
      person's, manager's and HR's views, roll-ups with the floor; extends the existing compliance view.
      **Done (API, 2026-11-02):** migration `m20261102_000116` (`learning_requirements`, `learning_completions`); `controllers/mandatory_learning.rs`:
      `GET` and `POST /api/learning-requirements` (HR adds; a statutory one names its source), `POST .../{pid}/completions` (HR records training done
      elsewhere; a future date is refused; another organization of the person marks it transferred), `GET /api/workers/{pid}/mandatory-learning`
      (the person and HR: status, last completion, expiry), `GET /api/learning-requirements/rollup` (HR: per requirement counts and rate with the
      floor, `unknown` apart, nothing named). A completed training enrolment in one of a requirement's courses counts without a row. The completions
      table is in the subject-access export and the erasure statements (appended last). One request test. **Screens (2026-11-02):** `/mandatory-learning` (HR's roll-up per organization: counts per status, the rate, a small group shown as "too few people", unknown in its own column, no name) and a panel on `/me` (the person's own status, last completion and expiry; unknown said in words; not-applicable not listed). 22 strings in the 13 `-001` locales (AI-written, unreviewed); two Playwright tests; the axe sweep covers the new route. **Manager's view (2026-11-02):** `GET /api/workers/{pid}/team-mandatory-learning` (read as the manager, or HR) lists each person below them by name, direct or indirect, with status per applicable requirement; a panel on `/me` shows those due soon, expired, never completed or unknown, and nothing for someone with no reports. One request test, one Playwright test, two more strings. **HR forms and retiring (2026-11-02):** `POST /api/learning-requirements/{pid}/retire` (from today; recorded completions kept; twice keeps the first day) and, on `/mandatory-learning`, forms to add a requirement, record a completion and retire one; 14 more strings; one Playwright test. **Not done here, moved to WPM-T434:** a roll-up by department and staff group; retiring a requirement (the column exists, no route); position audiences (positions
      have no `number` column yet, so an audience that names positions reads `unknown`); the CSTF import; the 90-calendar-day window as configuration.
- [~] WPM-T434 **What WPM-T315 left.** *(WPM-R170, WPM-D168)* **Roll-up by department and staff group done (2026-11-03):** the pure `rollup_by` in `rules/mandatory_learning.rs` (the floor applied to each group on its own; the unrecorded group last; one unit test), and `?by=department|staff_group` on `GET /api/learning-requirements/rollup` (anything else is 400; a person with two contracts counts in both groups; no name), a "Roll up by" choice on `/mandatory-learning` with a group column, five more strings in the 13 locales, one request test (ten people shown, three hidden, a bad `by` refused), one Playwright test. **Due-soon window as configuration done (2026-11-03):** `status` takes the window, and `WORKFORCE_PLANNING_MANAGEMENT_LEARNING_DUE_SOON_DAYS` sets it (1 to 366 calendar days, else 90; `due_soon_window`, two unit tests). **Screenshot looked at (2026-11-03):** `/mandatory-learning` rolled up by staff group; both the count and the share were headed "In date", so the share is now "Share in date" (13 locales). The person's `/me` panel and the manager's panel were not looked at again. **Position audiences done (2026-11-03):** `positions.number` (optional, 1 to 40 characters, unique within an organization; blank is none; a second use is refused in words; an update that leaves it out keeps it), a field on the plan-a-seat form and a column on the list, and a position field on the add-requirement form. A person holding exactly one numbered seat (not abolished) is matched on its number; one who holds none, a seat with no number, or more than one numbered seat reads `unknown`, never not-applicable and never a guess. One request test; two strings in 13 locales (AI-written, unreviewed). **Not done:** the England framework (CSTF) import (needs the framework's published list, which is not in the repository). **Per-requirement window done (2026-11-03):** `learning_requirements.due_soon_days` (null uses the deployment's; 1 to 366 or the request is refused), `window_for` (pure; a stored value out of range falls back, never to zero), a field on the add form, one string in 13 locales, one request test (60 calendar days left is in date under a window of 30 and due soon under 90).
- [x] (2026-11-02) WPM-T316 **Qualifications.** *(WPM-R171)* Declared and verified, role requirements and the qualification gap beside the skill gap.
      **Done (2026-11-02).** The pure core `rules/qualification.rs` (met, declared_only, expired, missing; a declared match is never met; an unrecorded level is not a pass). Tables `qualifications` and `role_qualification_requirements` (migration `m20261102_000117`); wired into the subject-access export and the erasure statements (appended last); the inventory regenerated. Routes: `GET`/`POST /api/workers/{pid}/qualifications` (the person and HR), `POST /api/qualifications/{pid}/verify` (HR, with an evidence reference; twice keeps the first), `DELETE /api/qualifications/{pid}`, `GET`/`POST /api/role-profiles/{pid}/qualification-requirements`. The person's list carries the gap against their current role from `worker_framework_roles`; no role recorded reads `role: null`, never an empty gap. Every write is audited. A panel on `/me` (list, add, verify, remove, the gap), 41 strings in the 13 `-001` locales (AI-written, unreviewed), three Playwright tests, one request test. **Not done here, moved to WPM-T435.**
- [x] WPM-T435 **What WPM-T316 left.** *(WPM-R171)* **Managers reading reports' qualifications done (2026-11-02):** `GET /api/workers/{pid}/team-qualifications` (read as the manager, or HR; each person below them by name, direct or indirect, with their qualifications and the gap; no role recorded is `role: null`), a panel on `/me` listing only people whose role asks for something not met (declared-only is shown as declared), two more strings in 13 locales, one request test, one Playwright test. **HR's verify queue done (2026-11-02):** `GET /api/qualifications/unverified?organization=` (HR; the declared qualifications nobody has verified, oldest first, with the person's name) and a `/qualifications` screen to verify one with an evidence reference; three more strings in 13 locales, one request test, two Playwright tests, an axe check. **Role requirements screen done (2026-11-02):** on `/qualifications`, choose a role profile, read the qualifications it asks for and add one (the existing routes; a framework and its level go together); five more strings in 13 locales, one Playwright test. **Gap roll-up done (2026-11-02):** the pure `rollup` in `rules/qualification.rs` (a group under the floor, or empty, shows nothing; declared-only never counts as met; three unit tests, two mutations caught) and `GET /api/qualifications/rollup?organization=` (HR; per role people currently hold and per requirement, counts met, declared_only, expired, missing and the share met; no name; a person with no role is not counted), shown as a table on `/qualifications`; four more strings in 13 locales, one request test (nine people hidden, ten shown), one Playwright test. **Expiry reminders done (2026-11-02, WPM-D167):** the pure `reminder_for` (today and the window's last day are reminded; a lapse within the window is told once; an older one is a past fact; three unit tests), migration `m20261102_000118` (`qualification_reminders`, one row per qualification, expiry date and kind), the daily task `qualification_expiry_reminders` (scheduled 07:20, `days_ahead:` and `as_of:` arguments, idempotent) telling the person and their manager, the table in the subject-access export and the erasure statements (appended last), the inventory regenerated; one request test (the person and manager are told, outside the window and old lapses are not, a re-run tells no one twice, a renewal is a new reminder). **Not verified:** the task has not been run by the real scheduler. **Screenshot looked at (2026-11-03):** the `/me` qualifications and team panels render with the standing as words (Verified, Met, Declared not yet verified, Not held) and the team panel names only the person with a gap; the add form's fields wrap in one row, as the page's other forms do. No axe run on `/me`. **Mapping to ESCO qualifications is deferred, not built:** `spec/esco/index.md` keeps qualifications and EQF out of scope until a concrete need appears (for example a regulated profession), and ESCO publishes no qualifications download to import. Reopen with a named need.
- [x] (2026-11-05) WPM-T317 **The PADR.** *(WPM-R172, WPM-D176)* Review kind, two sign-offs, frozen versions, the due date, the record, its API and screens.
      **Pure core (2026-10-28):** `rules/padr.rs`: kinds `performance` and `padr`; `SignOffs`, `sign`, `check_editable`, `due_on` and `standing` (twelve months after the last completed PADR; for someone who has never had one, a configured number of months after the primary start, none shipped; otherwise `Unknown`; due today is still current).
      **The record (2026-11-05):** `reviews.kind` and a nullable `cycle_pid`, a partial unique index for one open PADR a person, and `padr_versions` (migration `m20261105_000129`). `controllers/padr.rs`: `GET /api/me/padrs` (your own and everyone below you by name, with due dates and no content), `POST /api/me/reports/{pid}/padrs`, `GET`+`PUT /api/me/padrs/{pid}`, `POST .../sign`, `.../comment`, `.../versions`, and `GET /api/padrs/rollup` (HR; people by standing and department, with the floor of five). A PADR answers only on these routes: `find_review` and the worker's review list leave it out, so the performance lifecycle cannot reach it. New pure rules: `completed_on` (the first completed version, so a correction never moves the due date), `ready_to_sign`, `may_correct`, `valid_needs`, `first_after_months` (`WORKFORCE_PLANNING_MANAGEMENT_PADR_FIRST_AFTER_MONTHS`, 1 to 60, unset is unknown). The latest version is locked for each write, so two people signing at once cannot miss each other's signature. In the subject-access export; erased with the person. Screens: `/me/padr`, `/me/padr/[pid]`, a roll-up on `/development`, a link on `/me`.
      **Derivation of the roll-up and due dates:** the last completed PADR is the latest of each PADR's first completed day; a person's standing is computed from that, or from the start of their current primary assignment and the setting; a person with neither is `unknown`, shown as no date and never as current. Terminated people are excluded.
      **Not done:** HR choosing a reviewer other than the manager who opens it; the manager's action list (WPM-R186) and step readiness (WPM-R173) do not read this yet; the "getting to know your team" item's `padr_due` (WPM-R188) is not fed from it; a PADR is not visible on the worker page. **Not verified:** the concurrent signing lock is not exercised by a test.
- [ ] WPM-T318 **Readiness for the next pay step.** *(WPM-R173, WPM-D120)* Configured standards, the formal-process flag, `unknown` where a
      standard cannot be evaluated.
- [ ] WPM-T319 **Date of birth and age bands.** *(WPM-R169, WPM-D114)* Column, access, the test that no scoring code names it, aggregates.
- [ ] WPM-T320 **Payroll information.** *(WPM-R174, WPM-D115)* No bank or national insurance number column; refusal of look-alikes in free text.
- [ ] WPM-T321 **Deductions.** *(WPM-R175, WPM-D119)* Order, the net-pay floor and held deductions in the pure core; no union check-off.
- [ ] WPM-T322 **Pensions.** *(WPM-R176, WPM-D118)* Schemes, tiers by annualised pensionable pay, memberships, eligibility reporting.
- [ ] WPM-T323 **Student loans.** *(WPM-R177, WPM-D118)* Plans, dated thresholds with source, one undergraduate plan plus postgraduate,
      the default-plan setting, refusal without configuration.
- [x] (2026-11-04) WPM-T324 **My payslips.** *(WPM-R178)* The pure `rules::my_payslips` (the tax year of a date from a configured start, the year to date per tax year and currency, the visibility and query rules; 14 unit tests: both ends of a tax year, a leap day, a calendar year, a start that is not a date, no payslips, a boundary, currencies never added, overflow refused). `GET /api/me/payslips` (the person from the token; approved and paid runs only; audited) with `year_to_date` from the new parameter `payroll.tax_year_start` as `MMDD`, which has **no default**: with none configured the answer is `null` and the screen says so, rather than assuming a year that gives wrong totals. `POST /api/me/payslips/{pid}/query`, `GET /api/payslip-queries`, `POST /api/payslip-queries/{pid}/close`: a query is a comment of up to 500 characters, one open per payslip (a partial unique index), never in an audit entry, and changes no amount. Payroll closes one through `ATTRIBUTE_WRITES`, since the reference policy gives payroll no writes; out of the caller's organizations is a 404. Migration `m20261104_000126`; the table is in the subject-access export, the erasure statements, the retention kinds and the generated inventory. `/me/payslips` (a print stylesheet that prints the one payslip chosen; no file from the server), a link on `/me`, a panel on `/payroll`; 23 strings in 13 locales (AI-written, unreviewed). **Verified:** the unit tests; one enforcement test under sign-in (a calculated run hidden, another person's payslip a 404, no tax year then a derived one, one open query, payroll with no seat refused, a closed query leaving the net unchanged); 7 Playwright tests and axe on the page. **Not done:** the lines for held deductions, student loans and pension tiers, which come with WPM-T321 to T323; a person with records in several organizations sees those of `me_worker` only; the list of closed queries has no screen. **Not checked:** the output of a real printer (Playwright checks the print media rules).
- [ ] WPM-T325 **The staff record screen.** *(WPM-R168)* Assembles the sections; not visible, none recorded and unknown shown apart.

**Section Q — absence, sickness absence, work-related stress, and help for line managers**

- [ ] WPM-T326 **Sickness episodes, certificates and return-to-work conversations.** *(WPM-R179, WPM-R180, WPM-D123)* Episodes derived
      from requests (pure), certificate due, fit note as dates and one answer, the conversation record with versions.
- [ ] WPM-T327 **Review points, long-term absence, keeping in touch, phased return.** *(WPM-R181, WPM-R182, WPM-D122)* Rolling-window
      thresholds (pure), outcomes, contact plans that can pause, phased return weeks.
- [ ] WPM-T328 **Occupational health referrals.** *(WPM-R183, WPM-D123)* Consent before sending; advice not stored; the OH attribute.
- [ ] WPM-T329 **Stress risk assessments.** *(WPM-R184, WPM-D121)* Six areas, actions, "related to work" on an episode, pulse mapping.
- [ ] WPM-T330 **Absence measures.** *(WPM-R185)* Rate, short- and long-term, work-related share, conversations on time; feeds R147.
- [ ] WPM-T331 **The manager's action list.** *(WPM-R186, WPM-R189, WPM-D124)* Derived items (pure, as-of date), own reports by name, HR
      counts per manager with the floor, the people-manager audience, asking HR for help.
- [ ] WPM-T332 **Guidance pages.** *(WPM-R187)* CMS content per locale, labelled generic, linked from each action.
- [ ] WPM-T333 **Changing manager.** *(WPM-R188)* The "getting to know your team" item; no handover of adjustment words.
      **Part done (2026-10-29), not ticked.** Built: the pure core `src/rules/manager_change.rs` (change detection, the dated 60-calendar-day
      window, `GetToKnowItem` with counts, one date and a passport yes/no, and no text field), 6 unit tests including two that fail if
      the payload or the type gains a field or a text type (mutation-checked: window bound, change detection and an added `String`
      field each fail a test). Verified: `cargo test --lib` 866 pass, `cargo clippy --all-targets -- -D warnings` clean. **Not
      built**, because its inputs do not exist yet: the facts come from WPM-T326/T327 (absence plans, review points), T331 (the
      action list the item appears on), T334 (the passport) and T310-series PADR/learning records, none of which is done; so no
      controller, migration, openapi, UI or strings, no request test, and no DPIA or inventory change (nothing is stored or
      exposed). Remaining: wire `items()` into the action list once T331 exists and add the request test there.

**Section R — disability, non-visible disability, neurodivergence and reasonable adjustments**

- [ ] WPM-T334 **The adjustments passport and "working with me".** *(WPM-R190, WPM-R191, WPM-D125, WPM-D126)* Person-owned, keyed by
      `person_ref`, shares by entry and person, withdrawal, re-agreement with a new manager.
- [ ] WPM-T335 **Adjustment reviews, movements, change impact and absence adjustments.** *(WPM-R192, WPM-R193, WPM-D127)* Review dates,
      the movement checklist item, the HR-only count from the floor, `absence_review_points` adjustments, disability leave.
- [ ] WPM-T336 **Candidate adjustments and support schemes.** *(WPM-R194, WPM-R195)* Kept from scorers (a test fails if scoring names the
      table), retention with the application, guaranteed interview opt-in, Access to Work status.
- [ ] WPM-T337 **Disability equality measures.** *(WPM-R196)* From equality monitoring only; `unknown` without it; WDES mapping by number.

**Section S — succession, deputies and acting up**

- [ ] WPM-T338 **Succession on positions and roles.** *(WPM-R197)* Plans linked to a position or role profile, derived incumbent,
      `vacant`, emergency cover, the unlinked free-text plans listed for HR.
- [ ] WPM-T339 **Readiness evidence, review dates, the successor's view.** *(WPM-R198, WPM-R199, WPM-D128, WPM-D129)* Evidence beside
      readiness (no score), development items linked, `not_reviewed`. Notify the successor when they are named, changed or removed
      (role and date only); add `/api/me/succession` showing their own entry without the rank, the other candidates or the incumbent's
      risk; add succession to the subject-access export, with a test of the export round-trip and a test that no setting suppresses the
      notice; interested people from mobility interests.
- [ ] WPM-T340 **Slate equality.** *(WPM-R200)* From equality monitoring only, across critical roles, with the floor.
- [ ] WPM-T341 **Deputies, pure core.** *(WPM-R201, WPM-R202, WPM-D130)* Eligibility, acceptance, when a deputyship is active, routing
      to the first available deputy, the closed scopes, no self-dealing, never-delegated items, and the flexible-working grant (WPM-D133):
      the holder sets it; HR may set it only while the holder is unavailable, and it lapses on their return unless they confirm it;
      the deputy never can; `null`, missing and `false` deny. Tests cover each of these, including HR refused while the holder is
      available.
- [ ] WPM-T342 **Deputies, records, API and screens.** *(WPM-R201, WPM-R202)* Routing in leave, time, expenses (closes the expense
      claims' "approval delegation"), training and return-to-work; `flexible_working:decide` as an ABAC operation with
      `resource.deputy_may_decide_flexible_working`, the holder's grant, HR's grant on their behalf with the notice to the holder and the lapse, confirmation and withdrawal (audited), and an enforcement test that a deputy without the
      grant is refused; "as deputy for" in the audit and on the record; the action list.
- [ ] WPM-T343 **Acting assignments and pay.** *(WPM-R203, WPM-R204, WPM-D131)* Kind `acting`, substantive on hold, acting cover kept
      vacant in the establishment, extensions, pay treatments as configuration, the earnings line and arrears.
- [ ] WPM-T344 **Acting up limits and fairness.** *(WPM-R205, WPM-D132)* Maximum duration on the action lists, expressions of interest,
      open versus direct counts, the equality share from monitoring.
- [x] (2026-10-28) WPM-T345 **Absence categories: paid, unpaid and by policy.** *(WPM-R5, WPM-D73, WPM-D121)* A table of leave categories
      with pay, balance rule and reason rule, replacing the two hard-coded cases; a government holiday kind; a listing by pay.
      **Done:** `rules/absence_category.rs` (`CATEGORIES`: `annual` paid and enforced, `public_holiday` paid with no balance, `sick` by policy,
      may go negative, never a reason, `parental` and `other` by policy and enforced, `unpaid` unpaid with no balance); `rules::leave::check_balance`
      and `validate_reason` read it; `public_holiday` added to `LEAVE_KINDS`; `GET /api/absence-categories?pay=paid|unpaid|policy` (open);
      the time-off picker offers the new kind; its label in all 13 locales (machine-drafted, unreviewed). 6 unit tests, including one that fails if a
      category names a condition or stress, and one that keeps the table in step with `LEAVE_KINDS`; a request test (the listing and each filter, a
      holiday request accepted, a sick request with a reason refused, an unknown kind such as `workplace_stress` refused).
      **Mutation-checked** four ways (a holiday with a balance, an unpaid category marked paid, sick leave allowing a reason, sick leave with an enforced balance),
      all caught. Full `--ignored` suite 170, `cargo test --lib` 948, `pnpm test` 218, clippy and `pnpm check` clean.
      **Not done, on purpose:** a workplace-stress category. It would record a health matter against a person, which WPM-D73 and WPM-D121 rule out;
      stress belongs to the work assessment (absence-and-line-managers.md). If the product owner wants it, that is a decision to reverse D121, not a
      setting. **Also found and fixed:** the earlier T311, T314 and T317 tokens (`site`, `area_of_work`, `job_role`, `staff_group`,
      `occupation_code`, `mandatory`, `performance`, `padr`) had no entry in `values` and the UI unit test failed; labels added in 13 locales,
      two French words that equal the English (`site`, `performance`) allow-listed. **Not verified:** pay by policy is not looked up anywhere (no
      sick pay or entitlement is computed); no entitlement is created for `public_holiday`; a holiday calendar is not built, so a holiday is
      recorded by hand; the Playwright specs, axe and the Keycloak suite were not run.
- [x] (2026-10-28) WPM-T346 **The holiday calendar.** *(WPM-R5, WPM-D116)* Government holidays generated per country or region, not entered one by one.
      **Done:** `rules/holiday.rs` (rule kinds `Fixed`, `Nth`, `Last`, `Easter`; weekend policies `Stays`, `NextWeekday` (a substitute that never lands on another
      holiday, placing weekday holidays first), `Nearest`; Easter by the Gregorian algorithm; `generate`, `is_holiday`, `is_business_day`; packs `GB-ENG`, `US`, `DE`, each
      `verified: false`); migration `000104` (`holidays`, unique per organization, region, natural date and name); `GET /api/holiday-regions`, `GET /api/holidays`
      (open to a signed-in caller in scope), `POST /api/holidays/generate` (HR; idempotent: a row it made is updated, a hand-added row is kept) and `POST /api/holidays` (HR).
      11 unit tests (Easter for six years; England 2026, with the Boxing Day substitute; Christmas on a weekend for 2021, 2022 and 2027 and every year 2015 to 2039 with eight
      distinct weekday days; the US Saturday-to-Friday and Sunday-to-Monday observance, including a New Year observed in the year before; Germany from Easter) and a request test
      (listing, refusals, generation, repetition, regions kept apart, a hand-added day, an update and a kept manual row). **Mutation-checked** five ways (the substitute clash
      check; the weekday-first placement; the Saturday/Sunday direction for `Nearest`; Easter's day; manual rows protected), all caught. `cargo test --lib` 959, clippy clean, `pnpm check` 0/0.
      **Not verified, and why it matters:** **the packs were not checked against any government list**; they are from the author's knowledge and marked unverified. Missing by design:
      Scotland, Northern Ireland, US states, one-off days (a royal funeral, a jubilee), and every other country. **Not done:** a worker's region (so the calendar is per organization and
      region, not yet per person), the leave day count skipping a holiday, a `public_holiday` leave entry created from the calendar, a UI.
- [x] (2026-10-28) WPM-T347 **ESLint and Prettier as one lint gate for the UI.** *(testing and verification)* Prettier checked only `src`; there was no ESLint.
      **Done:** `eslint.config.js` (flat config: `@eslint/js` and `typescript-eslint` recommended, `eslint-plugin-svelte` recommended, Prettier's config last so formatting
      is Prettier's alone); `pnpm lint` is now `eslint .` then `prettier --check` over `src`, `tests`, `scripts` and the config files, so CI's existing `pnpm run lint` step runs both;
      `pnpm lint:fix` and `pnpm format` cover the same files. The first run found **79 problems in 40 files**; 61 were one rule and are off with a recorded reason, 18 were real and
      are fixed (six unused names, two unused assignments, a regex whose character ranges held combining marks, a `let` that was never reassigned, an unneeded `svelte-ignore`).
      56 test and script files were formatted once (formatting only; the 218 unit tests, `pnpm check` 0/0 and the build-free checks are unchanged).
      **Rules turned off, and why:** `svelte/no-navigation-without-resolve` (every link is built by `l()`, which puts the locale in the URL, and `resolve()` knows nothing of it);
      `svelte/prefer-svelte-reactivity` (the three `Map`s are built inside `$derived` as local lookups); `svelte/no-useless-mustaches` (`{" "}` keeps a deliberate space);
      `no-empty-object-type` for `src/app.d.ts` only (SvelteKit's template). `tests/unit/untranslated.allow.json` is left out of Prettier because a script writes it.
      **Verified:** a probe file with an unused variable fails `pnpm lint` at ESLint, and one badly formatted fails it at Prettier; both removed. **Not verified:** the Playwright
      specs were reformatted but not run; CI was not run (the workflow is unchanged because `pnpm run lint` was already a step); the service-side Rust gates are unchanged.
- [x] (2026-10-28) WPM-T348 **Single-use hashed link tokens.** *(auth.md, WPM-D73 spirit)* A token that works once, stored only as a hash.
      **Done:** `rules/link_token.rs` (32 random bytes as 43 URL-safe characters; `well_formed` refuses anything else before it is hashed; `hash` is SHA-256 in hex, checked against two
      standard vectors; a purpose of 1 to 60 snake-case characters; a life of 1 minute to 7 calendar days; `check` with the reason, expiry exclusive); migration `000105` (`link_tokens`, hash
      unique and checked as 64 hex characters, a trigger that refuses any change to `used_at` once set); `models::link_tokens::{issue, consume, purge_expired}` (consume is one atomic
      `UPDATE ... RETURNING`; every refusal looks the same to the caller and the reason goes to the audit trail, never the token). 8 unit tests and a request test (bad purpose or life
      refused; no column for the token and the token text is nowhere in the table; wrong purpose refused without using it up; malformed input; works once; `used_at` cannot be cleared;
      expiry at the minute; reasons in the audit trail and the token not; purge). **Mutation-checked** three ways (the unused test dropped; the purpose test dropped; the expiry test
      dropped), all caught; a fourth (the length test in `well_formed`) is an equivalent mutant because the base64 decode already fixes the length. `cargo test --lib` 967, clippy clean.
      **Not done:** any consumer or endpoint; rate limiting; a scheduled purge; two simultaneous consumes were not tested (the test pool holds one connection), the atomicity rests on the
      single statement. **Not verified:** the full `--ignored` suite was not re-run for this change.
- [x] (2026-10-28) WPM-T349 **Small-cell suppression as one rule, with a guard.** *(WPM-D35)* The floor comparison was written by hand in 17 rule files (about 40 places), with
      different handling of zero, and nothing stopped a table from giving a hidden cell away by subtraction.
      **Done:** `rules/suppression.rs`: `visible(count, floor)` (a zero is shown, a floor of 0 is read as 1) and `with_total(cells, floor)` (hides the cells under the floor and then
      protects the total: if exactly one cell is hidden, the smallest other non-zero cell is hidden too, or the total itself when there is none). An exhaustive test over every table of up
      to five cells with counts 0 to 6 and floors 1 to 4 (about 78,000 tables) checks that a shown count is the real one, that every small cell is hidden, and that a shown total never
      leaves exactly one hidden cell. `assignment::breakdown` and `mandatory_learning::rollup` (the two newest) use `visible`. A guard test fails when any other file under `src/rules/`
      writes its own floor comparison (`< floor`, `>= floor`, `floor.max(1)`, `>= GROUP_FLOOR`) or when a file listed in `OWN_COPY` no longer does, so the list of 17 can only shrink.
      **Verified:** the guard fails for a probe file with `n >= floor` and fails with a stale entry (`appraisal.rs` rewritten); the probe was removed. `cargo test --lib` 976.
      **Not done:** the 17 existing files are not moved to the shared rule (`bargaining_pack` and `pay_range` already do their own complementary suppression and `human_capital`,
      `funding`, `equality_monitoring` and `resignation` do more than a count; each needs its own care and tests); the helper handles counts, not rates or means; it does not defend
      against two overlapping tables read together or against a reader narrowing a hidden count to a range; no controller was changed.
- [x] (2026-10-28) WPM-T350 **No UI page shows API error text.** *(WPM-R94 spirit, WPM-T259, WPM-T261, WPM-T265)* `errorText` added the service's message after the catalogue's words
      for a `403`, `409` or `422`. That text is English whatever the locale, written for developers, and can name a table or a rule.
      **Done:** `errorText` returns the catalogue's words for the status and nothing the service said; `tests/unit/no-api-error-text.test.ts` scans all of `src` (exempting the
      API client, `write.ts`, server code and `+server.ts` routes) and fails when a catch block, a promise `.catch`, or a file that handles `ApiError` reads an error's `message`,
      `body`, `description` or `detail`, or puts the error in a template string; the detector has its own tests. The two Playwright specs that expected the service's words (the payroll `403`,
      the skill-delete `409`) now expect the catalogue's words and that the service's text is absent. **Verified:** the guard fails for a page that reads `cause.message` and for
      a template string of a caught error, and passes on the real source; `pnpm test` 225, `pnpm lint`, `pnpm check` 0/0; the two changed specs pass in Chromium.
      **A cost, stated:** a refusal no longer says *which* field or rule (`"end date is before start date"`); a person sees "That was not accepted". The remedy is a structured error code the
      page maps to its own catalogue sentence, which the service does not return yet. The `invalid` and `conflict` sentences end without a full stop because they used to be followed by a
      colon and the detail; they read as short statements and were not reworded in 12 locales. **Not done:** the service's error bodies are unchanged; server logs still carry the detail.
- [x] (2026-10-28) WPM-T351 **An accessibility (axe) check that covers every route.** *(WPM-R94 spirit, accessibility statement)* Only three specs ran axe and nothing said which pages they missed.
      **Done:** `tests/e2e/axe-routes.ts` (all 56 page routes and the URL visited for each; an `EXCLUDED` table, empty, for any route left out with its reason);
      `tests/e2e/a11y-routes.spec.ts` (axe's WCAG 2 A and AA rules on each route, the report naming the rule, the elements and axe's own explanation with the contrast ratio);
      `tests/unit/axe-covers-every-route.test.ts` (fails when a `src/routes/**/+page.svelte` is in neither table, when a table names a route that is gone, when a route is in both, and when a
      URL does not belong to its route). **It found three real defects, now fixed:** the `ok` chip (4.0:1), the kanban column count (3.98:1, faded with `opacity`) and, by the same
      arithmetic, the `warn` chip (4.18:1); the chip text is darker (`#156a3a`, `#a8480f`, 6.1:1 and 5.3:1) with the border unchanged, and the count uses the muted colour.
      **Verified:** 56 of 56 pass in Chromium; the coverage test passes (5). **Not verified, and what this does not prove:** axe finds some problems, not all (it does not judge reading
      order, focus handling, meaning of text or alternatives that are present but wrong); each route is checked in the state the stubbed API gives it (loading, empty or refused),
      so a page with data on screen is covered only where a specific spec does that (SFIA, bargaining); light theme and the default locale only; no dark theme, no right-to-left locale,
      no phone width; a screen reader was not used; the independent accessibility audit (WPM-T202) remains a person's task.
- [x] (2026-10-28) WPM-T352 **A translation-review register that cannot lie, beside the key-parity test.** *(WPM-R94, WPM-D64)* Key parity (every `-001` locale holds every key, a regional one invents none)
      was already pinned in `wpm.test.ts`; the register (`content/locales/REVIEW.md`) was prose with no test behind it.
      **Done:** `tests/unit/translation-review-register.test.ts` fails when a translated locale has no row or a row names a locale that does not exist, when a locale appears twice, when a row does
      not say who wrote it, when a review is claimed in part (a reviewer without a date, scope and outcome) or with a date that is not a date, and when every row is unreviewed but the page stops
      saying so. The checker has its own tests. The register records today's nine value words as machine-drafted and unreviewed, and names the terms of art a reviewer should check.
      **Verified:** passes on the register; fails with a row removed and with a review claimed in part (restored). **Not done:** no translation was reviewed by a person (WPM-T155 stays open);
      the test checks the register's form, not that a named reviewer exists.
- [x] (2026-10-28) WPM-T353 **A personal-data inventory that is checked, and the gaps it found.** *(WPM-R91, WPM-R92, WPM-D22)* The retention schedule covered the 56 soft-deleting tables; the DPIA and the record of
      processing were prose. Nothing listed every table that holds a person's data or checked that each is exported and erased.
      **Done:** `tests/personal_data_inventory.rs` (no database) reads the migrations for every table with a person column (`worker_pid`, `person_ref` and ten others), and fails when such a table is
      missing from the subject-access export, or is in neither the erasure statements nor `rules::privacy::kind_of`, unless it is named in `NOT_EXPORTED` or `NOT_ERASED_OR_RETAINED` with a reason; it fails
      for an exemption that is no longer needed or names a table that is gone. It writes `spec/governance/personal-data-inventory.md` (66 tables: linked by, export, erasure, retention kind, reason) and fails
      when that is out of date. **It found real gaps, now fixed:** `time_entry_weeks` and `organization_memberships` were in neither the erasure nor the retention schedule; `onboarding_items`,
      `time_entry_weeks` and `organization_memberships` were not exported; an onboarding item's free-text waiver reason survived erasure. Four statements appended to `erasure_statements`
      (weekly totals and memberships deleted, the waiver reason scrubbed, succession entries deleted) and three tables added to the export; the audit counts gained four keys.
      Record of processing rows 18 (assignments) and 19 (link tokens) and DPIA risks R18 and R19 added. **Verified:** a probe table with `worker_pid` and no handling fails the test; removing an
      erasure statement fails it; a request test seeds the four tables, checks the export carries three (and not the succession rating, WPM-D128) and that erasure leaves none of the deleted
      rows and no waiver reason, and fails when the scrub is disabled; full `--ignored` suite 173, `cargo test --lib` 976, clippy clean.
      **Recorded gaps, since closed (2026-10-29):** applicants now have `GET /api/candidates/{pid}/subject-access` (privileged; candidate, applications, interviews with interviewers' notes, assessments and results; audited); the `appraisal_nominations` "not exported" label was wrong (the export carried them as `appraisal_nominations_as_rater`), and the real gap was that the sweep hard-deleted an appraisal and left its nominations and responses, now removed first and the table put on the retention schedule. **Still open:** erasing an applicant on request before consent expires; a redacted view of a person's own succession entry is not built. **Cannot see:** a table linked by a column with another name, personal data in a free-text
      column of a table not keyed to a person, a table built by SeaORM migrations rather than raw SQL, and whether a statement is *right*. The retention schedule's own list of 56 tables was not
      re-derived. **Not verified:** the Keycloak suite; a restore-and-replay drill with the new statements.

## Phase 25 — cross-app bridges, the MHRA, the worldwide target and the documentation site (WPM-R206–R217, WPM-D134–D150; [cross-app-bridges.md](cross-app-bridges.md), [mhra.md](mhra.md), [worldwide.md](worldwide.md))

- [x] (2026-10-28) WPM-T354 **Spec round.** *(traces to WPM-R206–R211, WPM-D134–D136)* [cross-app-bridges.md](cross-app-bridges.md), the registries and [integrations.md](integrations.md).
      Found while writing it: the agency link already exists in part (`worker_contractor_details.supplier_ref`, validated as an `organization:` URN), and the `worker_hired` event carries no
      `person_ref`, so a consumer cannot tell who was hired. **Not read:** PPM's code is not on this machine, and CRM was looked at only as far as its file list and its use of `person_ref`;
      every PPM contract is an assumed shape and marked unverified (WPM-D136). No code, migration or test changed in this task.
- [x] (2026-10-28) WPM-T355 **Hire and termination events carry the person's ref.** *(WPM-R207)* `worker_hired` and `worker_terminated` gain `data` with `person_ref`, `organization_ref` and `effective_on`, nothing else;
      a test pins the exact keys.
      **Done:** `rules::bridge::handoff_data` (one function, keys pinned as `HANDOFF_KEYS`, no personal word in the payload) used in three places: hiring from an application (`worker_hired`, which had `data: None`),
      **direct creation by HR (which emitted only `created`, so no hire event existed: `worker_hired` is now emitted there too)**, and `worker_terminated` and `worker_retired` (their `from` and `to` kept). A request test
      reads the envelopes and pins the exact key set for hire (3) and for termination (5), and that no name or department is in them. **Mutation-checked** three ways (the direct-creation event not emitted; an extra
      field in the payload; the overlap check's employed filter dropped), all caught. **Not done:** CRM's side; a consumer must be idempotent on `event_id` (the outbox is at-least-once); the in-memory transport
      loses events on restart (the outbox transport does not). **Changed behaviour to know:** webhook subscribers to `worker_hired` now also receive it for directly created workers.
- [x] (2026-10-28) WPM-T356 **The supplier's contact.** *(WPM-R206)* `supplier_contact_ref` (a `person:` URN) on contractor details; validated, exported with the worker, erased with them.
      **Done:** migration `000106` (a nullable column, checked as a `person:` URN), the entity, validation through the existing `ref_opt`, and the response; the table was already in the export and the erasure, so the new
      column goes with them. A request test: an organization URN, a string and a malformed `person:` are refused; a valid one is stored and read back; leaving it out clears it. **Not done:** the name lookup (WPM-T358).
- [x] (2026-10-28) WPM-T357 **The overlap check.** *(WPM-R208, WPM-D135)* `POST /api/bridges/overlap`: up to 500 `person:` refs, a yes or no for each, HR under their own token, audited with the count only.
      **Done:** `rules::bridge::{overlap_problems, overlap}` (1 to 500 well-formed `person:` URNs; one answer per distinct ref in the order first seen; nothing about a person not named) and `POST /api/bridges/overlap`
      (HR of the organization, in scope, under the caller's token; employed today means hired, not left, not deleted; the audit entry holds the counts and no reference, written inside a transaction as the audit guard requires,
      which a first version missed and the guard caught). Request test: yes for a worker, no for a stranger, repeats answered once, no pid in the answer, four refused shapes, no reference in the audit trail, and no longer a
      worker once terminated. **Not done:** a push to CRM; the endpoint is not rate limited; it tells an HR caller whether a person they name is employed by their organization, which is the fact HR reads on the worker list.
      Verified: full `--ignored` suite 175, `cargo test --lib` 979, clippy clean, `personal_data_inventory` passes.
- [x] (2026-10-28) WPM-T358 **Supplier and contact names, best-effort.** *(WPM-R206)* Best-effort, cached, never blocking a write. **Re-scoped 2026-10-28:** CRM was read and has no lookup by reference and no person names, so the source is person-service (see `cross-app-bridges.md`, "What CRM was read to say"). **Built:** `GET /api/workers/{pid}/contractor-details` adds `supplier_name` and `supplier_contact_name` through `clients::display_name` (cache, then the owning service in `http` mode); unresolved is `null`, never an error, nothing is stored, and a person's name stays in the process cache only (not the shared one). The write's answer carries no name. **Not verified:** the live call to person-service or an organization service (stub mode only).
- [x] (2026-10-29) WPM-T359 **Capacity what-if for PPM.** *(WPM-R209)* Is WPM-T158 to T160, all done. **Not done here:** PPM's side of the call (T157, outside this repository) and the product owner's confirmation of WPM-D142.
- [x] (2026-10-30) WPM-T360 **Programme demand in.** *(WPM-R210, WPM-R213)* Idempotent on programme and source event. **Closed 2026-10-30** when the product owner fixed the family contract (`cross-app-bridges.md`, "The family contract"): PPM calls the existing `POST /api/capacity/peer-demand` (`{pool_pid: <WPM pool pid>, programme_ref: "thing:<ppm plan pid>", month: YYYY-MM-01, fte_centi, peer_event_id}`) under the forwarded caller's token, and pulls `GET /api/capacity/peer-supply`. The receive route, its idempotence and its refusals were built and tested in WPM-T364 and T366; **nothing in WPM changed for this task.** **Not verified:** PPM's sender (being built by PPM's owners) has not been run against WPM; no end-to-end call with a real forwarded token has been made; whether PPM retries with the same `peer_event_id` after a timeout (which the route needs to stay idempotent) is PPM's to show; an older event replayed after a newer one still overwrote it (T364) *(closed for a peer that sends `sent_at` by WPM-T387, 2026-10-30)*.
- [x] (2026-10-30) WPM-T361 **People-impact out.** *(WPM-R211, WPM-D134, WPM-D135)* Counts with the floor, for a programme. A pull, as the family contract fixed it (`cross-app-bridges.md`).
      **Done:** `rules::people_impact` (pure: `workers_committed`, `contingent_ending`, `over_committed`, each a `Sub::Known` or `Sub::Unknown(reason)`; the floor of ten through `rules::suppression::visible`; no total) and `GET /api/capacity/people-impact?programme=thing:<uuid>&ends_on=&months=` (`capacity/people_impact.rs`): the people employed today whose post the programme funds, by the pools they count towards and in no pool; the fixed-term and contract engagements among them ending on or after today and before `ends_on`; the over and unknown pool-months among those the programme holds a counted claim in. Under the caller's scope; audited in a transaction (`people_impact_asked`, no counts); classified `Open` in `rules::access::READS`; in the OpenAPI document. **Derivation:** see the task's section in `cross-app-bridges.md`; excludes people whose funding has ended, people not employed today, other organizations than the caller's, and claims the pool does not count. **Unknown, not zero:** no funded post (the first two parts), no `ends_on` (WPM holds no programme end date; `ends_on` is an optional parameter added to the fixed contract so PPM can give its plan's end), no counted claim. **Verified:** 6 unit tests; a request test (12 in pool A, 3 in pool B hidden, one contractor in no pool with its end nulled as an older record, one worker of another programme left out; without `ends_on` the ending part is unknown with a reason; with it 10 end in pool A and 0 in B; one over pool-month; no name, number, worker pid or `person:` in the answer; a programme WPM knows nothing of is unknown in all three parts; three malformed requests refused; three audit rows); the persona binary `enforcement_what_if` (HR, a planner and a manager get counts only; another organization's HR is told every part is unknown and no pool is named; a partner 403; signed out 401). **Mutation-checked** twice (the floor removed; an empty programme made known), both caught. **Not tested:** a caller in two organizations; a linked pool the peer has sent nothing to (its months are unknown by T366's rule and are counted in `unknown`, not run here); differencing across overlapping answers. **Not verified:** PPM's call (being built by PPM's owners).
- [x] (2026-10-30) WPM-T372 **A hire or an ending tells a webhook subscriber who.** *(WPM-R151, WPM-R207, WPM-D145, confirmed 2026-10-31; family contract point 5)* For `worker_hired`, `worker_terminated` and `worker_retired` the webhook payload gains `data`, exactly `rules::bridge::handoff_data`'s keys (`person_ref`, `organization_ref`, `effective_on`) plus `from` and `to` for the two endings; every other kind has none; the signature is unchanged.
      **Done:** `rules::webhook::{data_keys, payload_fields, delivery_data, HIRED_DATA_KEYS, ENDED_DATA_KEYS, PAYLOAD_FIELDS_WITH_DATA}` (pure; a kind's keys are pinned; an event lacking a key sends no `data` rather than part; an extra event field never leaves); `payload` takes the kept data. Migration `000108` adds `webhook_deliveries.data` (JSONB, null), with a `CHECK` that allows it only for the three kinds. `streaming::enqueue_webhooks` writes `delivery_data` in the change's transaction; `webhook_deliver` sends it; the delivery log does not list it. **Verified:** 4 unit tests in `rules::webhook` (the pinned-fields test now pins the key set per kind: four fields for `worker_activated` and `leave_approved` even when the event carries `from`/`to`, five with `data` for the three, and the exact `data` keys for each); the request test `webhooks` checks a sent termination (five `data` keys, `from` `offboarding`, `to` `terminated`, `person:` and `organization:` references), a sent hire (`data` equal to the worker's `person_ref`, organization and `hired_on`), a sent activation with no `data`, no name, number or department in either, the log without `data`, and the schema refusing `data` on `leave_approved`. **Mutation-checked** twice: `data` kept for a kind with no keys (unit tests fail) and the event's data passed through unfiltered (the activation's delivery is refused by the schema `CHECK` and the request test fails). **Not done:** the product owner's confirmation of WPM-D145; CRM's receiver (CRM's owners build it); `scripts/check-webhook-flow.py` still subscribes to `worker_activated` only and was not run. **Changed behaviour to know:** an existing subscriber to the three kinds now receives a fifth top-level field.
- [x] (2026-10-28) WPM-T362 **MHRA entry in the regulatory register.** *(WPM-R212)* See [mhra.md](mhra.md). The workforce questions stay open until the linked guidance is read.
- [x] (2026-10-28) WPM-T363 **Pool link to a peer's pool.** *(WPM-R213, WPM-D139)* See `cross-app-bridges.md`, "Working alone, and working together".
      **Done (2026-10-28):** migration `000107` adds `skill_pools.peer_pool_ref` (a lower-case hyphenated UUID, unique per organization among live pools) and `PUT /api/skill-pools/{pid}/peer-link` sets or clears it, audited without the id; the pool JSON shows `peer_pool_ref` and `demand_source`.
- [x] (2026-10-28) WPM-T364 **Sourced demand claims.** *(WPM-R213, WPM-D140, WPM-D141)*
      **Done (2026-10-28):** `programme_demands` gains `source` (`local`/`ppm`), `peer_event_id` and `received_at`; the live-claim index now includes the source, so a received and a local claim for the same programme, pool and month sit side by side. `POST /api/capacity/peer-demand` stores a received claim as `proposed` (a start decision still activates it, WPM-D50), refuses an unlinked pool, and is idempotent on the last event id of a claim. `rules::capacity::counted_source` is the one rule: a linked pool counts `ppm` claims, an unlinked pool `local`, never both; the view, the what-if and the start check all use it. **Not done:** the capacity view does not yet show the claims it ignores beside the counted figure (D140's "entered here"; the claim list shows every claim with its source); an older event replayed after a newer one overwrites it (only the latest event id is remembered; *closed for a peer that sends `sent_at` by WPM-T387*); the receive route is WPM's own definition and PPM has not been read to call it.
- [x] (2026-10-28) WPM-T365 **Outbound supply for a linked pool.** *(WPM-R213, WPM-D135)*
      **Done (2026-10-28):** `GET /api/capacity/peer-supply?pool=&from=&months=` gives a linked pool's supply by month in centi-FTE, **hidden (`null`, `hidden: true`) in any month made up of fewer than five workers** (`rules::capacity::peer_supply` over the shared floor; the headcount is the distinct workers employed in the month, from the same query as the supply). Names no worker, no total, answered under the caller's own token and scope; an unlinked pool is refused. **Not done:** nothing pushes the figure to the peer; the peer asks. Differencing across two linked pools that share a worker is not defended.
- [x] (2026-10-28) WPM-T366 **Standalone and linked tests.** *(WPM-R213, WPM-D138)*
      **Done (2026-10-28):** a request test answers the view and the what-if with the peer unset, silent and removed. Doing it found a real fault: a linked pool the peer had said nothing to counted **zero** demand and so *fit*, against WPM-D141. It is now `unknown` in every month (`rules::capacity::with_demand_unknown`, and `PoolView::demand_known` so a what-if cannot make it fit), until the peer sends a claim; unlinking returns the local figures. Mutation-checked three ways (the floor, the unknown overlay, the what-if keeping it), all caught. WPM makes no outbound call, so "the peer is slow or down" is the same as "silent"; no timing was tested.
- [x] (2026-10-29) WPM-T367 **Worldwide audit of the spec**: 19 rows, see [worldwide.md](worldwide.md). T368 to T371 remain.
- [x] (2026-10-29) WPM-T368 **Jurisdiction profile model**: a design, WPM-D144 (confirmed as written 2026-10-31), five questions for the product owner; see [worldwide.md](worldwide.md). No code.
- [~] WPM-T369 **Second-profile tests.** *(WPM-R214, WPM-D143)* **Part done (2026-10-30):** the check that `src/rules/` names no country, and 10 second-profile tests for the rules that take their limits as parameters. What remains: second-profile tests for the rules that still hard-code one regime (working time, T380; weekend days, T379; the payroll stub, T383; the pay-gap tiers in the controller, T384), which wait on the D144 resolver. Detail in [worldwide.md](worldwide.md).
- [x] (2026-10-30) WPM-T371 **Locale and convention equity check.** *(WPM-R214, WPM-D143)* Done as a check of the spec and the UI; the findings are rows of the audit and became T373 to T386. See [worldwide.md](worldwide.md).
- [x] (2026-10-30) WPM-T370 **Regulatory register by region.** *(WPM-R214, WPM-D143)* Spec only: [regulatory.md](regulatory.md) ends with the register by region, the UK one region among eleven, the others *not yet read*; the wording fixes of audit rows 10 and 11. See [worldwide.md](worldwide.md).
- [x] (2026-10-30) WPM-T373 and WPM-T376 **Money in the UI is worldwide.** *(WPM-R214, WPM-D143)* One formatter and parser (`src/lib/money.ts`, shared in behaviour with the sibling PPM UI's): the currency's own exponent (JPY 0, KWD 3), the page's locale, a decimal comma read, no starting currency. See [worldwide.md](worldwide.md). Percentages on `/planning` remain (T375).
- [x] (2026-10-30) WPM-T375 **Dates and numbers through the page's locale.** *(WPM-R214, WPM-D143)* One module (`src/lib/locale-format.ts`) on `Intl` in the page's locale for numbers, percentages, basis points, FTE and dates; `tf`/`tp` write number placeholders in the page's format; the decimal inputs read the locale's decimal mark through `money.ts`'s parser; a scan test. See [worldwide.md](worldwide.md). Bare counts in markup done in part.
- [x] (2026-10-30) WPM-T374 **Plural rules.** *(WPM-R214, WPM-D143)* `tn(key, count, params)` picks a CLDR plural form with `Intl.PluralRules` in the page's locale; plural groups (`x.one`/`x.other`, six forms in Arabic and Welsh) for the eight "(s)" strings and the English "s" in `FrameworkRolePanel`; a test that every locale holds its language's categories. See [worldwide.md](worldwide.md). Other count strings remain.
- [x] (2026-10-30) WPM-T377 **Right-to-left finish.** *(WPM-R214, WPM-D143)* Logical CSS everywhere in `src/` (`text-align: start` on every table cell), ranges by `formatRange` and "becomes" arrows by `arrow()` (no literal "→"), the share arrow mirrored, a scan that fails on a new physical side or literal arrow, and Playwright with axe on `ar-001` and `ur-001`. Not done: the Lily theme files, the trend chart's direction. See [worldwide.md](worldwide.md).
- [x] (2026-10-30) WPM-T378 **Today, week start and weekend in the UI.** *(WPM-R214, WPM-D143, WPM-D144, WPM-D149)* "Today" is the date in the reader's time zone, and the calendars' first day and weekend come from CLDR (`getWeekInfo`, with a tested fallback table) for the reader's region, as proposed WPM-D149; API values stay ISO dates. Not done: a stored user or organization time zone or region; the service's own "today". See [worldwide.md](worldwide.md).
- [x] (2026-10-31) WPM-T379 **Weekend days and non-Gregorian holidays in the holiday rules.** *(WPM-R5, WPM-R214, WPM-D143, WPM-D144)* The weekend is a parameter of `rules::holiday` (the profile's `holidays.weekend_days`, else the pack's own, and the answer says which); `When::Hijri` (the tabular Islamic calendar, an approximation); an unverified `SA` pack with a Friday and Saturday weekend. See [worldwide.md](worldwide.md).
- [x] (2026-10-31) WPM-T380 **Working-time limits as parameters.** *(WPM-R27, WPM-R214, WPM-D143, WPM-D144)* The tables (`jurisdictions`, append-only `jurisdiction_parameters`, `workers.work_jurisdiction`), three HR endpoints, and the working-time view resolving each worker's limits from their profile; "no limit configured" is counted, never passed; the rollup's index serves any floor; the seed loads an `example` `GB` profile. See [worldwide.md](worldwide.md).
- [x] (2026-10-30) WPM-T381 **Names without a first and last.** *(WPM-R214, WPM-D143, WPM-R136)* The duplicate check compares the one display name as folded tokens in any order and any script (no first or last word; the breakdown is `name` and `worker_number`), and the UI sorts names with `Intl.Collator` in the page's locale (`compareText`). Not done: transliteration, stored name parts. See [worldwide.md](worldwide.md).
- [x] (2026-10-31) WPM-T382 **Addresses, phones and world English wording.** *(WPM-R214, WPM-D143, WPM-D152)* **Part done (2026-10-30):** neutral `en-001` address labels with the British ones in `en-gb` and US ones in `en-us`; no postcode pattern; phone digits in any Unicode decimal digit set, stored as typed. **Part done (2026-10-31):** the address order and label table and the free-text block (WPM-D152 question 1). **Part done (2026-10-31):** a number kept as typed, as ASCII digits and as E.164 where derivable, with a backfill and an HR search by digits (question 2). **Done (2026-10-31):** the country picker, named by `Intl.DisplayNames` in the page's locale, storing the ISO 3166-1 code, with the organization's added codes; the API refuses any other (question 3). Not done: the other `en-001` words a reader may take as British (`rota`, `redundancy`, `payslip`), left for a terminology review. See [worldwide.md](worldwide.md).
- [x] (2026-10-30) WPM-T383 **Payroll stub is not one country's.** *(WPM-R214, WPM-D143)* The stub's allowance, rate, month minutes and the contracted day are parameters (`rules::payroll::TaxStub`, `WORKFORCE_PLANNING_MANAGEMENT_PAYROLL_STUB_*`, `WORKFORCE_PLANNING_MANAGEMENT_PAYROLL_MONTH_MINUTES`, `WORKFORCE_PLANNING_MANAGEMENT_CONTRACTED_DAY_MINUTES`); with none set it is an example in the UK's 2025-26 shape written for GBP, the calculate answer says which, and a run paying anyone in another currency is refused. Not done: a real tax table; one stub per deployment. See [worldwide.md](worldwide.md).
- [x] (2026-10-31) WPM-T384 **Say whose each statutory default is.** *(WPM-R214, WPM-D143, WPM-D144)* **Part done (2026-10-30):** 23 `WORKFORCE_PLANNING_MANAGEMENT_*` settings named with whose their default is (`EU` read *(unverified since WPM-T404: the Directive was seen only as excerpts)*, `GB` unverified or example, or no regime's) in `src/statutory_defaults.rs`, `GET /api/statutory-defaults`, and the gap report's and joint assessment's bases; the pay-gap tiers are configurable (`WORKFORCE_PLANNING_MANAGEMENT_PAY_GAP_TIERS`). What remains: moving the defaults into jurisdiction profiles, which waits for the D144 registry (not confirmed). **Part done (2026-10-31), step 1 of 3:** WPM-D153 (organization-level readers use the organization's home jurisdiction, worker readers the worker's `work_jurisdiction`), migration 115 (`organization_settings.home_jurisdiction`), `PUT /api/home-jurisdiction` (HR of the organization, audited), and the resolver's one entry point for either chain; no reader uses it yet. **Part done (2026-10-31), step 2 of 3:** 18 registry keys (flexible working, resignation notice, pay transparency, eight retention kinds); each reader takes the profile first, then the `WORKFORCE_PLANNING_MANAGEMENT_*` setting, then the default, over the worker's or the organization's chain; `GET /api/statutory-defaults?organization=` and `/statutory-defaults` say where each value came from. Not moved, with the reason: the AI Act date, the sex category, the payroll stub and the contracted day. **Done (2026-10-31), step 3 of 3:** the seed's example profiles hold the defaults they stand for (an `EU` supranational profile with the Directive's five values; the `GB` profile gains the three flexible working ones), every row `example` with a source that says it was not read, and each seed organization has a home jurisdiction; the demo behaves as before. What T384 did not move is WPM-T409. See [worldwide.md](worldwide.md).
- [x] (2026-10-31) WPM-T385 **A seed that is not only GBP.** *(WPM-R214, WPM-D143, WPM-D144)* JPY and KWD amounts beside GBP (2026-10-30); since 2026-10-31 the seed loads three `example` profiles (`GB`, `JP` for the yen organization, `IN` for a new rupee organization at `IN-MH`) and `demo-data.py` records India, then Japan, for two regions. See [worldwide.md](worldwide.md).
- [x] (2026-10-30) WPM-T386 **The workstation checklist is content, not English code.** *(WPM-R214, WPM-D143)* The eight default items are stored by key (`ergonomic_items.item_key`, migration `000111`, existing rows backfilled and also resolved on read) with their English text, translated in all 13 `-001` locales (machine drafts, unreviewed), and named as one regime's example list. Not done: a second regime's list. See [worldwide.md](worldwide.md).
- [x] (2026-10-30) WPM-T387 **The peer withdraws a demand figure, and an older event does not overwrite a newer one.** *(WPM-R215, WPM-D146, WPM-R210, WPM-R213; family contract point 3 as amended 2026-10-30)* Builds on WPM-T364. **Done:** `rules::capacity::peer_demand_outcome` (pure: a new figure is `recorded`, `updated`, `reopened`, `withdrawn`, `already_withdrawn`, `nothing_to_withdraw` or `stale`; stale only when both the event and the last applied one carry `sent_at` and it is strictly older) and `validate_peer_fte_centi` (0 to 1 000 000; a claim entered here still refuses 0). `POST /api/capacity/peer-demand` takes `fte_centi: 0` and an optional `sent_at` (RFC 3339) and answers `{pid, duplicate, outcome, status}`; a withdrawal closes the `ppm` claim, keeps its last figure and sets `peer_withdrawn_at`; an activated claim stops counting and its start decision row is not touched; a later figure reopens the claim as `proposed`. Migration `000109` adds `programme_demands.peer_sent_at` and `peer_withdrawn_at` (the latter allowed only on a closed `ppm` claim); the claim list shows both. Audited `peer_demand_withdrawn` with `was_active` and no figure; a stale event, a repeat and a no-op are not written or audited. OpenAPI and the UI's copy and types regenerated (the UI calls neither route). The contract table is in [cross-app-bridges.md](cross-app-bridges.md), WPM-R215. **Verified:** 3 new unit tests (1,029 in all); a request test (zero for no claim is `nothing_to_withdraw` with no row and the pool still unknown; a figure activated by a real start decision is counted, then withdrawn: closed, 40 kept, `peer_withdrawn_at` set, demand a known zero and `fits`, the decision still listed; the same withdrawal is a duplicate; an older figure replayed is `stale` and does not reopen; zero again is `already_withdrawn`; a new figure reopens as `proposed` and is not counted; an older one after it is stale (with a `+00:00` offset); an event without `sent_at` is applied; a negative figure 422, a bad `sent_at` refused, a local zero 422; two `peer_demand_withdrawn` audit rows naming `was_active` and no figure); the earlier peer tests unchanged. **Not done:** zero for a claim that does not exist stores nothing, so a withdrawal that overtakes its own figure leaves the figure recorded; an event without `sent_at` can still overwrite a newer one. **Not tested:** two withdrawals racing in parallel (the event-id index makes the second a 500 rather than a duplicate, as before for figures). **Not verified:** PPM's sender, changed by PPM's owner in parallel against this contract, has not been run against WPM.
- [x] (2026-10-30) WPM-T388 **A lean worker list for bridges, and the list audits the salary it carries.** *(WPM-R216, WPM-D147, WPM-D7, WPM-D107; found by the live end-to-end run of 2026-10-30, CRM's teams import)* **Done:** `rules::worker_fields` (pure: `parse_fields` against the 20-name allowlist, a repeat kept once, unknown/empty/over 64 names refused; `includes_salary`; `project`). `GET /api/workers?fields=` returns only those fields of each row; absent is the whole record as before; filters, paging, policy, scope and the per-row mask unchanged. Whenever the answer carries a salary unmasked, a `salary_read` audit row per such worker (department, `"via": "list"`, no figure) is written in one transaction before the answer (no audit, no answer). OpenAPI and the UI copy and types regenerated (the UI's own calls do not pass `fields`). Recorded in [cross-app-bridges.md](cross-app-bridges.md) that CRM can now ask for `pid,department,person_ref`; CRM's change is CRM's. **Verified:** 5 unit tests; a request test (two salaried workers in a fresh department: `fields=pid,department,person_ref` gives exactly three keys per row, `x-total-count` 2, and no `salary_read`; `fields=pid,salary_minor` gives two keys and one `salary_read` per worker with `{department, via: list}` and no figure; the whole list is a second salary read; `pid,nmae`, empty, `id`, `pid,deleted_at` and `salary` are 422 and audit nothing); the persona binary `enforcement` (a masked colleague asking for the salary gets `null` and no salary read is recorded; payroll gets the figure and one is recorded; the lean list as payroll records none); `personal_data_inventory` passes. The full request suite, 183 tests with WPM-T387's, passed on a fresh throwaway database (an earlier run on a used one had one boot connection timeout in `skill_gaps`, which passed alone). The persona test found that the list is scoped to the caller's organizations where the single read is not, so payroll is given a membership there; the scope is unchanged. `llms.txt`/`llms.json` refreshed for the migration count T387 changed. **Not done:** the list still serves the whole record by default (a bridge must ask for less); a page of 500 salaried rows writes 500 audit rows in one transaction (not load-tested). **Not verified:** CRM's import with `fields` (CRM's change, not run).
- [x] (2026-10-30) WPM-T389 **Dependencies, actions and images updated; the MSRV moved to N-2 where it can be.** *(WPM-R119)* **Rust:** `cargo update` in the service took 37 compatible updates and added 2 crates
      (`arrow` 60.1, `aws-lc-rs` 1.19, `tonic` 0.14.9, `wasm-bindgen` 0.2.130 and others); the matcher's lockfile had nothing to update. `cargo upgrade` raised the declared minimums to what the lockfile already held
      (`loco-rs` 1.2.0, `tokio` 1.54, `uuid` 1.29, also in `entity-ref`, `redis` 1.8); its dry run with incompatible versions allowed found no newer breaking line for any direct dependency. **MSRV:** stable is 1.99.1, so the
      policy ([rust-msrv-n-minus-2](rust-msrv-n-minus-2/index.md)) says 1.97. The matcher (was 1.99), the migration crate and `entity-ref` (were 1.96) now declare 1.97, and a new CI job `msrv` checks them on it. **The
      service stays at 1.99:** it compiles on 1.97 (`cargo +1.97 check --all-targets --ignore-rust-version`), but the published matcher 0.1.0 it depends on declares 1.99, so cargo would refuse a 1.97 build (WPM-T390).
      **UI:** `pnpm update` (`svelte` 5.57.3, `@types/node` 26.6.6); the Lily `svelte-locale-translations` 0.3.0 to 0.4.0 and `svelte-picker-bar` 0.4.0 to 0.5.1 (exact pins). **Held back:** TypeScript 7.0.2 (tried again;
      `svelte-kit sync` under SvelteKit 3.1.0 fails to load it; stays 6.0.3). `pnpm audit`: one low advisory with no patched release (`deepmerge` 4.3.1, through `@sveltejs/vite-plugin-svelte`, build time only).
      **Actions:** `Swatinem/rust-cache` 2.9.2 to 2.9.3 in both workflows, the change of Dependabot #17 (commit `d1527c8`, checked against the `v2.9.3` tag); every other action was already its latest release.
      The Dependabot branches for Redis 8 and `pnpm/action-setup` 6.1.0 were already applied in WPM-T305. **Images:** new digests for the same tags (`postgres:18` in CI, `postgres:18-alpine` and `redis:8-alpine` in both
      compose files and CI, `rust:1` and `debian:stable-slim` in the service's `Containerfile`) and Stalwart 0.16.26 to 0.16.27. **Held back:** Stalwart 1.0 (a new major; its configuration was not tried).
      `scripts/check-actions-pinned.py`: all pinned. `cargo deny check`: advisories, bans, licences, sources ok; `cargo audit`: the one allowed warning (RUSTSEC-2024-0449, `unsafe-libyaml`, via Loco).
      **Verified (2026-10-30):** service `cargo fmt --check`, clippy pedantic `-D warnings`, 1,034 unit tests; on a throwaway local PostgreSQL 18.4 database, 183 request tests and every `--ignored` binary
      (`enforcement` and the fourteen `enforcement_*`, `security`, `retention_schedule`, `request_log`, `chaos`), and the non-ignored `no_union_membership`, `personal_data_inventory`, `route_coverage`,
      `scheduler_config`, `shared_cache_upstream`; matcher fmt, clippy and 50 tests; the 1.97 checks above; UI `pnpm lint`, svelte-check (0 errors, 0 warnings), 291 vitest, Playwright 325 passed and 19 skipped,
      `pnpm build`. **Not run:** the Keycloak and Entra suites, the Redis-backed shared-cache tests (no Redis here, so they skipped), `scripts/verify-db-roles.sh`, the container image builds, the demo mail server
      on the new Stalwart, the live Playwright specs; CI had not run on these changes when this was written.
- [ ] WPM-T390 **Publish a matcher that declares Rust 1.97, then lower the service's MSRV to 1.97.** *(WPM-T389)* What remains: a maintainer-decided release of `workforce-planning-management-matcher` (0.1.1, with
      `rust-version = "1.97"`; `cargo publish` is irreversible and is the maintainer's call, `AI_STATEMENT.md` §7); then `cargo update -p workforce-planning-management-matcher`, the service's `rust-version` to 1.97, and the
      service added to CI's `msrv` job. Until then the service declares 1.99 although its own code compiles on 1.97.
- [x] (2026-10-30) WPM-T396 **CI runs the seven service test binaries it skipped.** *(WPM-R119, WPM-R123)* Found by the maintenance audit of 2026-10-30: `.github/workflows/ci.yml` ran 19 of the service's 26 test
      binaries beside the request suite, and none of `enforcement_pay_gap`, `enforcement_pay_information`, `enforcement_what_if` (all `#[ignore]`d persona tests) or `no_union_membership`, `personal_data_inventory`,
      `route_coverage`, `scheduler_config` (not ignored, so neither `cargo test --lib` nor an `--ignored` run reaches them). The `api-db` job now runs all seven; a check that every file in `tests/*.rs` is named
      by a `--test` in the workflow finds none missing. **Verified locally (2026-10-30):** all seven pass against a throwaway PostgreSQL 18 database (WPM-T389's run). **Not done:** no script fails CI when a
      new test binary is added without a CI step (the same check, as a script, would be a small follow-up). **Not verified:** the jobs on GitHub's runners until CI runs this commit.
- [x] (2026-10-30) WPM-T391 **The spec matches the code: bridges, worldwide, status, plan and roadmap.** *(WPM-R119)* A read of the spec against the code and the task list. **Fixed:**
      `scripts/status.py` counted only task entries written `- [x] WPM-T…` and missed every dated one (`- [x] (2026-10-30) WPM-T…`), so `implementation-status.md` said 232 done and "highest done
      WPM-T267"; it now counts both (the counts are in that generated file). Tasks kept only in topic files now have a one-line entry here: T369 and T371 are split (T371 is done), and T377 to T386 are listed
      as open. [cross-app-bridges.md](cross-app-bridges.md): the header named only WPM-R206–R211, D134–D136 and T355–T361, now every id it holds and where the ids between them live; D134's URN list said
      `programme:` where the family contract and the code use `thing:`; R206 said CRM's lookup was unread and nothing built, but it was read and names come from the owning service (T358); R208 now names its
      route and body (`organization_ref` and `person_refs`); R210 described an idempotence on `(programme_ref, source_event_id)` and a `programme:` URN, now what the route does (`peer_event_id`, a linked pool,
      `thing:`); "none of it built" under R213 is now "all built" (T363 to T366); D140 says what is not built (the "entered here" figure in the view); the delivery table said T160's persona test was open (it is
      done) and lacked T363 to T366, T372, T387 and T388; a numbered item about PPM's directory had slipped below the R216 section and is back in its list. [design.md](design.md) points to D134–D147. The Phase
      25 heading names its real range. [worldwide.md](worldwide.md): T376's "not done" said the `/planning` percentage inputs were still `type="number"`, but T375 moved them to the locale's decimal input.
      [plan.md](plan.md)'s status said sections P to S were not built (T310 and T314 are done, four are part done) and named only Phases 12 to 14; [roadmap.md](roadmap.md) said "WPM-T1–T97", that Keycloak and the
      enforcement suites were not in CI (they are), and listed the PPM bridge as not started. The twelve lines that `check-days.py` reported for a bare count of days in `auth.md` and here now say calendar days (each is a
      `Duration::days` or a statutory calendar period). **Checked and left:** worldwide.md's open tasks against the UI (11 physical CSS declarations, the "→" ranges, one `type="number"` for headcount), every
      route the bridges document names against `add(...)` in the controllers and against `src/openapi.rs`. **Not done:** a sentence-by-sentence check of the other topic files; the older task entries' counts (each is
      a dated record of its own run and is left as written).
- [x] (2026-10-30) WPM-T392 **A GitHub Pages site, built here and not published.** *(traces to WPM-R217, WPM-D150; [github-pages-site.md](github-pages-site.md), [monorepo-github-pages](monorepo-github-pages/index.md))*
      New subproject [`workforce-planning-management.github.io/`](../workforce-planning-management.github.io/README.md): SvelteKit 3 with `adapter-static` (258 prerendered pages), Svelte 5
      runes, Lily `ThemePicker` (light and dark, from the system preference), `TextSizePicker` and, on every list and brief, `LocalePicker`, which opens the same page in another locale by its
      `.locale-peer-id` (brief directory names are translated). Pages: a new root [`index.md`](../index.md) (the repository had none; it is the home page), `README.md`, `INSTALL.md`, the family bridges
      tutorial, `spec/index.md`, `spec/worldwide.md`, and 21 locale lists with 231 briefs. Dates in running text go through a port of the UI's `locale-format.ts` (`formatDate`, `formatDateRange`,
      `formatInteger`; `src/lib/locale-format.ts`) in the page's locale inside `<time datetime>`; `<html lang dir>` are the page's locale in the prerendered HTML and the CSS is logical only, so
      `ar-001` and `ur-001` are laid out from the right. The UI's colour tokens; a meta CSP with SvelteKit's hashes and no `style` attribute. `scripts/sync-content.mjs` copies the documents into
      `src/content/docs.json` (CI checks it) so the exported repository builds alone; the exported repository deploys with its own pinned `.github/workflows/deploy.yml`. `make publish-github-pages` runs
      [`bin/publish-github-pages`](../bin/publish-github-pages) (`git subtree push --prefix=workforce-planning-management.github.io github-pages main`, after checking the remote, the copy and a clean
      directory). CI job `site`; a Dependabot entry; `check-licenses.py` reads the site's `package.json`. The structure follows PPM's site (its GP-1) so the family's sites build alike.
      **Verified (2026-10-30):** `svelte-check` 0 errors and 0 warnings; `pnpm run build`; Playwright 111 passed on `PW_PORT=4197` (every page answers 200; axe WCAG 2.2 AA, serious and critical, on the
      6 documents, the 21 lists and one brief per locale in light and dark, with no CSP console error; the switcher en-001 → cy-001 → ar-001 on a brief and de-001 → fr-001 on a list; dates in de-001,
      ar-001, zh-001 and en-001 and a range on the README equal `Intl`'s; no date formatted inside code; `ar-001` and `ur-001` right to left with the brand on the right, no overflow and axe clean in both
      themes; no sideways scroll at 390 px; no `style` attribute); the svelte autofixer on every `.svelte` file; `make publish-github-pages` stops with the missing-remote message; `shellcheck` on the script;
      screenshots read (home light, an Arabic brief dark, the Arabic list at phone width). **Not done:** no `github-pages` remote, no exported repository, no push, no sibling clone (WPM-T399, the
      owner's); the deploy workflow has never run. The site's own words are English only; the Bengali briefs write dates in Bengali digits, so they are left as written; two themes only; the first paint
      uses the light fallback tokens; 210 of the 231 briefs are not axe-audited.
- [x] (2026-11-04) WPM-T399 **Publish the GitHub Pages site.** *(WPM-R217, WPM-D150)* At the maintainer's direction: created the public repository `workforce-planning-management/workforce-planning-management.github.io`, set
      its Pages source to GitHub Actions, added the `github-pages` remote and ran `make publish-github-pages`; the first run of the deploy workflow passed, and the site is at <https://workforce-planning-management.github.io/>.
      **Verified:** before the push the content copy was current, `svelte-check` found 0 errors, the build wrote 258 pages and all 111 Playwright and axe tests passed. On the live site a crawl of every internal link reached 258 pages
      with no failed request, a headless Chromium session saw no console or CSP error on the pages it opened, an Arabic brief is `lang="ar-001" dir="rtl"`, the home page does not overflow at 390 pixels wide, and the screenshots were read.
      **Not checked:** axe was not run against the live URL, and browsers other than Chromium. **Not done:** no sibling clone of the export, and no `404.html` (a wrong address gets GitHub's own 404 page).
- [x] (2026-11-04) WPM-T457 **The tutorial, run end to end.** *(WPM-R231)* Every step run from this repository on macOS with PostgreSQL 18 on a throwaway database: migrate, seed, the service with `WORKFORCE_PLANNING_MANAGEMENT_REQUIRE_AUTH=0`, `scripts/demo-data.py` (0 steps failed), the UI with `WORKFORCE_PLANNING_MANAGEMENT_DEMO_API_URL`, and sign-in as example@example.com in Chromium, which opened `/en-001/demo` with the fictitious-data banner and a tour of 35 steps. The tutorial named no way to reach the database, so step 2 now gives `DATABASE_URL` and its default. **Not checked:** a fresh clone on a clean machine (step 1 was not run; the build was an existing checkout), and the other pages of the tour past the first.
- [x] (2026-11-17) WPM-T539 **Test coverage with cargo-tarpaulin.** *The owner asked on 2026-11-17 ("update test coverage using `tarpaulin` crate").* *([testing.md](testing.md))*
      There was no coverage measurement before. `cargo-tarpaulin` 0.37.6 (2026-11-05, outside the minimum publish age), with the
      `llvm` engine, which macOS needs and Linux also takes, so local and CI figures are made the same way. CI's new `coverage`
      job (30-minute limit; the tool from the pinned `taiki-e/install-action`, which lists 0.37.6) holds the domain crate and the
      matcher at **95% or more** and prints the service's unit-test figure. The domain's step restricts the report to its own files
      (`--include-files`), because a `-p` run still lists the service's sources as uncovered: 94.39% that way, against 97.21%.
      **Measured** (`spec/testing.md`): the domain crate 97.21% (7,984 of 8,213 lines), the matcher 98.75% (317 of 321), the
      workspace's unit tests 27.41%, and with every database-backed suite **95.61%** (35,630 of 37,266; 2,895 tests passed, none
      failed, in about 13 minutes): the controllers 95.6%, the rules 98.5%, the tasks 87.4%, `src/auth` 64.9%. The least covered
      files are named there: `scheduler.rs`'s job loop, the demo seeder, the PASETO key fetch and refresh, `compat.rs`, start-up.
      **Not done:** a floor for the whole service, which needs the database run in CI (about 13 minutes instrumented on this laptop,
      under load); the `keycloak` feature's coverage; tests for the least-covered files. **Not checked:** the job in CI.
- [x] (2026-11-17) WPM-T538 **The rules' benchmarks in the domain crate.** *The owner asked on 2026-11-17 ("update benchmarking using `criterion` crate").* *([testing.md](testing.md))*
      Criterion is already the newest release, 0.8.2 (2026-02-04), in the service and the matcher, so there was no version to
      move. What was left over from WPM-T529: `benches/rules.rs` measures the rules, which live in the domain crate, but was a
      bench of the service, so it built and linked the service to time a rule. It is now the domain crate's
      `benches/rules.rs` (`criterion` a dev-dependency there, the lockfile adding only that edge), and runs with
      `cargo bench -p workforce-planning-management-domain --bench rules`; the service keeps `benches/requests.rs`, which measures
      the service's own code. CI, `scripts/bench-compare.py`'s examples, `BENCHMARKS.md`'s guidance, the testing guide and the spec
      say so. **Verified:** both benches run once each (`cargo test … --bench`: 18 and 19); clippy with `-D warnings` on every
      target; fmt; zizmor. **Not measured:** how much sooner the rules bench builds now.
- [x] (2026-11-17) WPM-T527 **Benchmarks of what a request pays apart from the database, and a way to compare two runs.** *The owner asked on 2026-11-17 ("add performance benchmarks").* *(WPM-D195; [testing.md](testing.md))*
      Criterion benchmarks already covered the rules a view runs per worker (WPM-T495); `benches/requests.rs` adds the work around
      them: `access::classify_read` (every `GET`, at the first pattern, one near the end, and no match), `directory::search` (two
      terms in one department, and an empty query) and its JSON, `csv::parse_csv` and `csv::row`, and `link_token::hash`, at
      1,000, 10,000 and 50,000 with inputs made from an index. CI's `api-lint` runs each once (`cargo test --bench requests`).
      `scripts/bench-compare.py` fails when a benchmark is slower than a saved baseline, the whole 95% interval of its change above a
      threshold (10% by default); for one quiet machine, not CI. **Measured** (`BENCHMARKS.md`): on a laptop under a load of about
      16 to 36, so orders of magnitude only; the read classification is 15 ns to 4.6 µs, the directory search 7 to 12 ms at 50,000,
      its JSON 21 ms, the CSV import 48 ms at 50,000. An empty directory query costs more than a narrow one, because it sorts
      everyone with a lowercase per comparison. **Verified:** clippy with `-D warnings` and fmt; `cargo test --bench requests`
      (19 run); the measurement; `bench-compare.py` on Criterion's real output (it failed, as it should, on the same code under a
      rising load) and on made-up estimates (one slower among four: exit 1; the same at a 20% threshold: 0; nothing to compare: 2). **Not done:**
      a run on a quiet machine; 200,000.
- [x] (2026-11-17) WPM-T537 **GitHub's private vulnerability reporting is on.** *The owner asked on 2026-11-17.* *([special-files-for-public-repos](special-files-for-public-repos/index.md))*
      Turned on with `gh api -X PUT repos/workforce-planning-management/workforce-planning-management/private-vulnerability-reporting`;
      the same endpoint now answers `{"enabled":true}` (it said `false` in WPM-T525). `SECURITY.md` 2.1.0: §4 names both private
      routes, the repository's **Report a vulnerability** form first and email second, and drops "email is the only private
      route"; Annex A has the 2.1.0 row; Annex B says `private-vulnerability-reporting: true`. The site's `security.txt` lists the
      form as a second `Contact` (RFC 9116 allows several), and its test checks both. **Verified:** the endpoint's answer; the
      site's `security.txt` test passes. **Not checked:** a report through the form end to end; the site is not republished, so
      the live `security.txt` is unchanged until `make publish-github-pages`.
||||||| parent of a448e063 (WPM-T536: no aws-lc-rs: jsonwebtoken on ring)
- [x] (2026-11-17) WPM-T536 **No `aws-lc-rs`: `jsonwebtoken` on `ring`.** *The owner asked on 2026-11-17 ("eliminate aws-lc-rs dependency; jsonwebtoken pulls it into WPM's keycloak build").*
      `jsonwebtoken` 11 has two backends: `aws_lc_rs`, which WPM used, and `rust_crypto`, which brings the `rsa` crate
      (RUSTSEC-2023-0071). It also takes a `CryptoProvider` of the program's own, and `src/auth/jwt_ring.rs` is one, on `ring`,
      which rustls already uses; it follows `jsonwebtoken`'s own `crypto::aws_lc` module (MIT, credited in the file), whose calls
      `ring` mirrors. It signs and verifies RSA (`RS256`–`RS512`, `PS256`–`PS512`), ECDSA (`ES256`, `ES384`) and `EdDSA`. **It never
      verifies HMAC** (`HS256`–`HS512`): WPM accepts only `RS256` and `ES256`, and refusing HMAC here as well shuts out an
      algorithm-confusion token whatever a caller allows; it still signs HMAC, so the Entra test can make such a token and show it
      refused. It cannot read RSA components from a DER public key (`ring` has no parser), which only `Jwk::from_encoding_key`
      needs. `jsonwebtoken` is built with no features; `ring` becomes an optional dependency under `keycloak` (already in the build
      for rustls). `auth::install_jwt_provider` is called before each verification and by the tests that sign. **Result:**
      `aws-lc-rs` and `aws-lc-sys` are out of `Cargo.lock` entirely (66 lines), in every build and for the tests. **Verified:** a
      real Keycloak 26 (`tests/keycloak.rs`, RS256 tokens from the realm) and the Entra suite (`tests/oidc_entra.rs`, RS256, an
      expired token, a forged one and the HS256 confusion token) pass; the `keycloak` build's 170 lib tests, among them three for
      the provider (ES256 signs and verifies and a changed signature fails; a key of another family is refused; HS256 is signed
      but never verified); clippy with `-D warnings` on every target under both backends; the default build's lib tests;
      `cargo deny check`. **Not checked:** `PS*`, `ES384` and `EdDSA` against a real issuer (Keycloak's keys are `RS256`).
- [x] (2026-11-17) WPM-T535 **chrono accepted as a test-only advisory.** *The owner chose, on 2026-11-17, to accept RUSTSEC-2026-0543 for the test-only route that is left (option 1 of three: accept it, stop checking test dependencies, or wait).*
      After WPM-T530 to WPM-T532 the service, the domain crate and the matcher build no chrono; it remains only in the tests,
      through `axum-test` 21.1.0, whose `expect-json` 1.11.0 requires it with no feature to turn it off (22.0.0-rc.1 likewise),
      both directly and through `axa-test`. `deny.toml` accepts RUSTSEC-2026-0543 with that reason and the condition for taking it
      out (when `expect-json` drops chrono), as its rule for an accepted advisory asks. **Verified:** `cargo deny check` passes:
      advisories, bans, licences and sources. **Not done:** `RUSTSEC-2024-0449` (unsafe-libyaml) is no longer encountered, which
      that rule says to remove; left for the owner.
- [x] (2026-11-17) WPM-T534 **The integration tests that can share a process, in one binary each.** *The owner asked on 2026-11-17 ("fold integration tests into one binary: `tests/main.rs` with mod declarations, because of speed").* *([testing.md](testing.md))*
      Each file under `tests/` was its own binary, and each links the whole service. **`tests/main.rs`** (was `tests/mod.rs`) holds
      the request suites and, under `tests/checks/`, six binaries that need no running service or only their own database:
      `health_command`, `migration_adoption`, `no_union_membership`, `personal_data_inventory`, `route_coverage` and
      `scheduler_config`. **`tests/enforcement/`** holds the twelve suites that need only sign-in on and the reference policy: the
      persona matrix (was `tests/enforcement.rs`), `duplicates`, `engagements`, `me`, `need_to_know`, `payroll_checks`,
      `course_requests`, `individual_goals`, `padr`, `separation_record`, `injury_record` and `learning_economics`; they now sign
      with one throwaway seed (9; four used 11, 12 or 13), because the verifier keeps the first key it is given. **Not folded, and
      why:** sign-in, the ABAC policy and the PASETO verifier are each read once into a `OnceLock`, so a suite that needs another
      policy or setting keeps its own process: eleven `enforcement_*` binaries (an inline policy, or the equality, health or
      refusal-reason settings), `security` (low limits, a lockout), `retention_schedule` (deliberately bad values), `request_log`,
      `chaos` (a proxied database URL), `shared_cache_upstream` (the upstream mode), and `keycloak` and `oidc_entra` under their
      feature. **37 binaries became 20.** **Found:** `enforcement_payroll_checks` was in no CI step; it now runs inside
      `enforcement`. CI loses eleven steps; the checks are `cargo test --test main`; `scripts/verify-db-roles.sh` takes only the
      `requests::` tests from `main`, since `checks::migration_adoption` makes its own database. Docs: about 30 files' paths and
      commands; `spec/testing.md` says which suites share the `enforcement` process. **Measured:** relinking every test binary after
      touching `src/lib.rs`, back to back on one loaded laptop: a median of 18.5 s before (17.5, 18.5, 23.3) and 15.1 s after (14.6,
      15.1, 15.2). **Verified:** the local CI gate on fresh PostgreSQL 18 and Redis 8: every step but `cargo deny` (chrono, accepted
      in WPM-T535 after this ran), 1,592 tests passed and none failed (1,591 before: `payroll_checks` now runs), the roles drill
      among them; `cargo test --test main` runs the 14 checks with no database; 233 ignored tests in `main` (231 request tests and
      2 adoption tests) and 20 in `enforcement`.
- [x] (2026-11-17) WPM-T533 **`axa` 0.20.** *The owner asked on 2026-11-17, approving the exception to the minimum publish age.* *([rust-axum-stack.md](rust-axum-stack.md))*
      From 0.19.0 to 0.20.0, with `axa-test` 0.10.0 to 0.11.0, published minutes before. **One change, and WPM takes the default:**
      Zstd is now an opt-in `zstd` feature of `axa`, and WPM leaves it off, so a request body in `zstd` is a `415` and a client
      that asks only for `zstd` gets an uncompressed answer; gzip, Brotli and deflate are as before. Nothing in WPM's spec, UI or
      tests sends or asks for Zstd (searched). The lockfile drops `zstd`, `zstd-safe` and `zstd-sys`, so the C zstd library is no
      longer built. No code change. **Verified:** the local CI gate on fresh PostgreSQL 18 and Redis 8, with the `kache` compiler
      wrapper off (it failed under load, "cannot pin compiler task", and an earlier quick check did not run because of it): 44 of
      45 steps, 1,591 tests passed, 0 failed; the failure is `cargo deny`'s advisories, on the test-only chrono (WPM-T532).
- [x] (2026-11-17) WPM-T532 **The matcher 0.2.0, on jiff, and the service on it.** *The owner chose this on 2026-11-17 (option B: take chrono out of the build), which included the publish.*
      The matcher's version is 0.2.0, with its changelog's release section (`WorkerRecord::date_of_birth` is a
      `jiff::civil::Date`, breaking, WPM-T528; the MSRV 1.98; the WPM-T526 tests); committed and on `main` (`bd5583e6`) before it
      was published, as `AI_STATEMENT.md` §6 asks. **Published** to crates.io on 2026-11-17 after a clean `cargo publish
      --dry-run` from the main checkout. The domain crate, the only user of the matcher since WPM-T529, asks for `0.2`, resolved
      with `CARGO_RESOLVER_INCOMPATIBLE_PUBLISH_AGE=allow` since it was minutes old; nothing in WPM reads `date_of_birth`. The
      service's own matcher and `unicode-normalization` dependencies, unused since the rules moved, are gone. **Result: chrono is
      in neither the normal nor the build graph** of the service, on every target, under both auth backends (`cargo tree -i chrono
      -e normal,build --target all`: nothing to print). **What is left:** chrono is still a dev-dependency, through `axum-test`
      21.1.0, whose `expect-json` requires it with no feature to turn it off (and 22.0.0-rc.1 likewise), both directly and through
      `axa-test`. `cargo deny` checks dev-dependencies, so its advisories still fail on RUSTSEC-2026-0543 until the owner
      decides: accept it as test-only, set `exclude-dev` in `deny.toml`, or wait for `expect-json`. **Verified:** clippy with
      `-D warnings` on every target under both backends; 1,305 lib tests across the workspace (12, 167 and 1,126); the benchmark
      run; `cargo deny` bans, licences and sources.

- [x] (2026-11-17) WPM-T531 **The scheduler's cron expressions on jiff.** *The owner chose, on 2026-11-17, to take chrono out of the build rather than accept RUSTSEC-2026-0543.* *(WPM-D202)*
      `cron` 0.17, whose schedule takes and gives `chrono` instants, is replaced by `croner` 4.0.3 (published 2026-11-04,
      outside the minimum publish age) with `default-features = false` and its `jiff` feature, which is for `jiff` 0.2, the
      version the service uses. `scheduler::next_after` parses with seconds required and an optional year (the six or seven
      fields the schedule has always written) and searches from the instant as a UTC `Zoned`, not inclusive, as `cron`'s
      `after` did; a search that finds nothing is `None`, as before. The `to_chrono` and `from_chrono` helpers and the service's
      direct `chrono` dependency are gone. **Verified:** a scratch program with both crates compared the next run time of all
      twelve expressions at 286,728 instants (every 7,919 seconds across three years from 2024-12-29, each on the second and half a
      second past it): 0 differ. `tests/scheduler_config.rs` passes, and fails with seconds disallowed; clippy, fmt and the lib
      tests pass. **Left:** chrono still comes in through the published matcher 0.1.0 (the next task).
- [x] (2026-11-17) WPM-T530 **`axa` 0.19.** *The owner asked on 2026-11-17, approving the exception to the minimum publish age.* *([rust-axum-stack.md](rust-axum-stack.md))*
      From 0.17.0 to 0.19.0, with `axa-test` 0.8.0 to 0.10.0, both published that day; the lockfile changes only those two
      (`CARGO_RESOLVER_INCOMPATIBLE_PUBLISH_AGE=allow cargo update -p axa -p axa-test`). **No code change:** 0.18 moves
      `axa-http-client` to reqwest 0.13 and the system trust store and adds `SessionOptions::create_table`; 0.19 moves the job
      queues to jiff; WPM uses neither the `http-client` nor the `queue` feature. **What it changes for WPM:** `axa`'s sqlx no
      longer turns on sqlx's `chrono` feature, so chrono reaches the service only through `cron` and the published matcher 0.1.0
      (RUSTSEC-2026-0543; WPM-T531 removes both). **Verified:** the local CI gate on fresh PostgreSQL 18 and Redis 8, 1,588 tests
      passed and 3 failed: `shared_cache_upstream`, `oidc_entra` and `keycloak`, each with `No rustls crypto provider is
      configured`. None is `axa`'s: since the move to `ring` (`41a104bf`) reqwest has no provider of its own, and those tests build
      a client before anything installs one; they fail on `main` too, and the next commit fixes them. `cargo deny` advisories fail
      on chrono, as before.
- [x] (2026-11-17) WPM-T529 **The domain logic and business rules in their own crate.** *The owner asked on 2026-11-17 ("refactor into new subcrate workforce-planning-management-domain"), after a research pass on splitting the crate.* *(WPM-D203; [rust-axum-stack.md](rust-axum-stack.md))*
      `src/rules/` (126 rule modules) and `src/dates.rs` are now
      `workforce-planning-management-service-with-rust/crates/workforce-planning-management-domain/`, moved with `git mv`; the
      service depends on it by path and version, as on `entity-ref`, and re-exports it (`pub use … as rules`, `pub use …::dates`),
      so no caller, test or bench changed its paths. Its dependencies are value types, a parser and hashes: `jiff`, `serde`,
      `serde_json`, `uuid`, `entity-ref`, the matcher, `unicode-normalization`, `sha2`, `base64` and `ed25519-dalek`; no sqlx,
      Axum, `axa` or tokio, so the compiler now holds the pure core to WPM-D3–D5. **Moved the other way:** `audit_export` (it
      formats the audit row) is `src/audit_export.rs`; the test that every MCP tool is a documented `GET` is in `openapi.rs`.
      **Paths fixed:** the `include_str!` of the spec, migrations, fixtures and `scim_push.rs`; the domain's cross-checks of the
      service's code (`access`, `self_service`, `health_requirements`, `equality_monitoring`) read it from `../../src`, and the
      two "no other code reads this" tests walk both crates. **Guards that would have gone quiet:** the source-text guards in
      `lib.rs`, the jurisdiction-neutrality check and `tests/no_union_membership.rs` scanned `src/` only; each now scans the domain
      crate too, and the union guard asserts that a domain file is read. Mutation-checked: a planted `equality_declarations` in a
      domain file and in a controller are both named. **CI:** `cargo fmt --all`, `clippy --workspace` (both auth backends) and
      `cargo test --workspace --lib`, since a root package's commands cover only itself; `.cargo/mutants.toml` examines the domain
      crate and `scripts/mutants-diff.sh` passes `--workspace` (6,125 mutants listed, 6,098 of them in the domain); `status.py`
      counts the domain's tests. Docs: 23 files' `src/rules/` paths, leaving CRM's own `src/rules/currency.rs` and the historical
      records alone. **Not a speed-up, and not claimed as one:** before the move a research agent built a rules-only crate and
      measured, on a laptop loaded by other work, 34 s against 31 s for the whole crate after touching one rule. **Verified:** the
      local CI gate, as in WPM-T528, on fresh PostgreSQL 18 and Redis 8: 1,293 lib tests across the workspace (1,126 in the domain,
      167 in the service; 1,293 before), clippy clean on every target under both backends, the MSRV checks, the request suite, every
      enforcement and security binary, chaos, the restore drill, Keycloak, Entra and the least-privilege roles: 1,590 passed.
      **Failed:** `cargo fmt --all --check`, on `tests/no_union_membership.rs`, formatted after; `cargo deny`, on chrono
      (RUSTSEC-2026-0543, as WPM-T528); and once in the full serial run, `audit_export::the_department_query_keeps_to_the_department_and_the_time`
      (an empty answer), which passed in the roles drill's rerun of the suite and three times out of three alone on a fresh
      database; its cause was not found. **Not done:** the domain crate is not published, so the service is not publishable
      until it is; moving `benches/rules.rs` into the domain crate.
- [x] (2026-11-17) WPM-T528 **Dates and times are jiff, not chrono.** *The owner asked on 2026-11-17 ("migrate from chrono to jiff").* *(WPM-D202; [rust-axum-stack.md](rust-axum-stack.md))*
      The stack already said "jiff NOT chrono"; chrono was also declared unmaintained that week (RUSTSEC-2026-0543). **The
      versions:** `jiff` 0.2.45 and `jiff-sqlx` 0.2.2, both outside the owner's two-day minimum publish age, so no exception was
      needed (`jiff` 1.0.0 and `jiff-sqlx` 1.0.0, published 2026-11-15, were inside it). **The shape:** sqlx has no jiff feature,
      so `src/sql_time.rs` defines `SqlTimestamp` and `SqlDate`, newtypes over `jiff::Timestamp` and `jiff::civil::Date` with
      sqlx's traits by way of `jiff-sqlx`, `Deref`, `From` and comparison with the jiff value both ways; `sqlx.toml` maps
      `timestamptz` and `date` (and their arrays) to them, so the query macros produce and expect them; `extern crate self as
      workforce_planning_management` lets the override's global path resolve in the crate. Every row struct holds them; rules and
      controllers use the jiff types. `src/dates.rs` has the helpers that stand in for chrono idioms (`today`, `date_of`, `ymd`,
      `start_of_day`, `utc`, `days_between`, `days`, `rfc3339_seconds`). A codemod did the mechanical part across 416 files; four
      agents did the rest by directory, then the lead the integration tests and benches. `scheduler.rs` keeps chrono at the `cron`
      crate's edge, converting through seconds and nanoseconds. **The matcher** is on jiff too: `WorkerRecord::date_of_birth` is
      `Option<jiff::civil::Date>`, a breaking change for its next release (0.2.0); `with_date_of_birth` keeps its signature.
      `tests/load` declared chrono and used none of it; the dependency is gone. **What changed for a client (WPM-D202):** an instant
      is RFC 3339 in UTC with a `Z`; the row types and `capacity/demand.rs`'s three peer fields wrote `+00:00` before. The audit
      export writes UTC (a test that kept a `+02:00` offset now expects the same instant in UTC: a `timestamptz` read back was
      always UTC). A day or month count outside jiff's range (years -9999 to 9999) gives `None` or the existing refusal, not a
      panic; the narrower range touches only extreme years in `holiday` and two year fields. **A defect found and fixed on the
      way:** the first `rfc3339_seconds` rounded where chrono's `SecondsFormat::Secs` cuts off; it now cuts off, and a test pins
      it. **The `.sqlx` cache:** 27 queries regenerated (their column annotations named chrono types, now removed, since the
      override already gives the type). **Verified:** the CI jobs of the service run locally against the worktree on fresh
      PostgreSQL 18 and Redis 8, 44 of 45 steps passing: fmt, clippy with `-D warnings` on every target under both auth backends,
      1,293 lib tests, the benchmark run, the MSRV checks, `cargo sqlx prepare --check`, the request suite (231), every
      enforcement and security binary, the chaos test, the restore drill, the least-privilege roles, the Keycloak and Entra suites:
      1,579 tests passed, 0 failed (1,568 before). The matcher: 58 tests, clippy, fmt and `cargo +1.98 check`. `cargo deny`:
      licences, bans and sources pass for both crates. **Fails: `cargo deny` advisories, on RUSTSEC-2026-0543** (chrono), which
      fails on `main` too and stays until chrono leaves the graph or the owner accepts it: it comes in through `cron`, the `chrono`
      feature `axa` turns on in sqlx, and the published matcher 0.1.0. Adding it to `deny.toml`'s accepted list is the owner's
      decision and was not done. **Not checked:** CI; the UI against the new `Z` timestamps beyond its own tests, which this change did not run; the
      siblings PPM and CRM, which read some WPM instants.
- [x] (2026-11-17) WPM-T526 **Mutation testing with cargo-mutants.** *The owner asked on 2026-11-17 ("improve mutation testing").* *([testing.md](testing.md))*
      Until now mutation testing was by hand: a task broke its code on purpose and wrote "mutation-checked". Now `cargo-mutants`
      27.1.0 has a configuration in each Rust crate. The service's `.cargo/mutants.toml` examines the pure core (`src/rules/**`,
      `src/security.rs`) with the lib's unit tests only, since controllers are tested by the database-backed suites a mutant run
      cannot afford; the matcher's examines the whole crate. `scripts/mutants-diff.sh [base]` tests the mutants in the lines changed
      since a commit (the working tree, so uncommitted changes count), fails on one that survives or hangs, and above a cap (15 for
      the service, 40 for the matcher) tests an even round-robin sample and says so. **It runs in place**, because the service's
      unit tests `include_str!` files from `spec/`, outside the crate, so a copied crate does not build; each file is put back after
      its mutant. CI's new `mutants` job runs it on every push and pull request (`CARGO_INCREMENTAL=1`, a 45-minute limit,
      `cargo-mutants` installed by the pinned `taiki-e/install-action`). **First runs:** the matcher, 195 mutants: 19 survived;
      nine new tests kill them all, so the 192 viable ones are all caught (2 unviable, and `NicknameTable::empty`, which is
      `Default::default`, left out as equivalent). The service, `src/security.rs`, 33 mutants: 6 survived in the security-header
      middleware and `is_https`, which only `tests/security.rs` drove; two new unit tests through a router kill them; 6 more (the
      rate-limit middleware, the posture probe, the route table) need the database and are left out with that reason; 22 caught,
      5 unviable. **Verified:** the matcher's full run, then 18 of 18 caught on `--iterate` after the tests; `src/security.rs`
      in place; the script on the matcher with no changes (nothing to test), with a cap of 5 (a sample of 5 of 9, 4 caught and 1
      unviable) and with a test removed and its line touched (it fails, naming the mutant); the matcher's and the service's
      security tests pass; zizmor, the pinning and time-limit checks and the YAML parse. **Not done:** the rest of the service's
      pure rules, 6,144 mutants (`--list`), which take hours at about a minute each on a shared laptop; a sharded run over `access`,
      `policy`, `link_token`, `privacy`, `org_access`, `idempotency`, `suppression` and `security.rs` (236 mutants) reached only
      `security.rs`'s before it was stopped for time. **Not
      checked:** the job in CI; how long it takes there.
- [x] (2026-11-17) WPM-T525 **A formal security policy.** *The owner asked on 2026-11-17.* *([special-files-for-public-repos](special-files-for-public-repos/index.md))*
      `SECURITY.md` from an informal note to version 2.0.0, in the shape of `AI_STATEMENT.md` (version, status, canonical location,
      review cadence, ISO verbal forms, a change log and a machine-readable annex). New: terms; a scope table (the service, the UI,
      the matcher crate, the site, the build and release, the spec) and what is out of scope (PPM and CRM, others' deployments,
      the sign-in-off demo, volumetric attacks on hosts); supported versions (the latest `v0.1.x` tag and `main`; the latest
      matcher on crates.io); what a report contains, with no real personal data; **target times** (acknowledge 5 and triage 10
      business days; a fix in 30, 60 or 90 calendar days by severity; an update every 14 calendar days), with CVSS v4.0 raised to at least
      high for a masked field, a named person in a roll-up or an undetected change to the audit trail; coordinated disclosure at
      90 calendar days (ISO/IEC 29147), GitHub advisories, CVE ids through GitHub, RustSec for the matcher, credit by default; a safe
      harbour for good-faith testing on one's own copy with synthetic data; the build and release protections. Corrected: the
      old text said there was no CI-driven publish step, but the release workflow publishes the container image (with
      `GITHUB_TOKEN` only). The site serves `/.well-known/security.txt` (`Contact`, `Expires` 2027-11-16, `Policy`, `Canonical`,
      `Preferred-Languages`); its deploy sets `include-hidden-files: true`, because `upload-pages-artifact` v5 leaves out
      dot-directories by default (read in the action's `action.yml` at the pinned commit). A new site test checks the fields and
      that `Expires` is in the future and less than a year away. **Verified:** the build writes `build/.well-known/security.txt`;
      the new test passes, and fails with `Expires` set in the past; the site's whole Playwright suite, 474 passed with `CI=true`; the links, days, status, llms, rumdl and document-copy checks pass. **Not done:**
      GitHub's private vulnerability reporting is off (the API says `enabled: false`), so email is the only private route;
      turning it on is the owner's choice, and the policy would then name it. The target times are the owner's commitment to
      confirm. No PGP key. The site is not published, so `security.txt` is not live until `make publish-github-pages`. No
      lawyer has read the safe-harbour section.
- [x] (2026-11-16) WPM-T507 **The new briefs link to spec files that exist.** *Found in WPM-T505; the owner said next.* `a67b71b2`'s two en-001 briefs linked ten spec files that do not exist, 20 dead links in all (the workforce planning manager's `README.md` is a link to its `index.md`). Each now links the file that covers its row: in the workforce planning manager's, headcount to `positions.md`, demand forecasting to `strategic-workforce-planning.md`, capacity to `delivery-capacity.md`, movements to `joiners-and-leavers.md`, skills to `skills-and-training.md`, succession to `succession-deputies-and-acting-up.md`, and on-call to `people-directory-and-cover.md`; in the chief finance officer's, payroll to `payroll-compensation.md`, financial reporting to `human-capital-reporting.md`, budgeting to `strategic-workforce-planning.md`, compliance to `regulatory.md`, cost analysis to `workforce-measures.md`, and value to `skills-and-training.md`. Only the links change; the rows' words are the owner's. `spec/github-discussions-for-organization-repository/index.md` joins `llms.json`'s optional list, and `llms.txt` is regenerated. **Verified:** `check-links.py` 0 dead links, `llms.py --check`, `check-days.py`, `check-licenses.py`, `check-actions-pinned.py`, `status.py --check`, rumdl; the site's document copy regenerated, svelte-check, build, Playwright (count in the commit). **Not checked:** whether each row's claims match what those files say; CI.
- [x] (2026-11-16) WPM-T506 **The site's tests follow its content.** *Found in WPM-T505; the owner said go.* *([github-pages-site.md](github-pages-site.md))* Four of the site's Playwright tests still described the content before `a67b71b2`. Each now checks what the site says: en-001 has 13 briefs (its own chief finance officer's and workforce planning manager's) and every other locale 11; the date test reads the chief risk officer's brief, as the chief executive's in en-001 no longer has a date; the root home's table is checked for its "Typical fit" row, as the "Suitable for production use" row is gone from it (the `/compare/` pages keep theirs, and their test is unchanged); and the `/compare/` test goes home by the brand, as the header has no Home link. No content or code changes. **Verified:** the site's document copy current, svelte-check 0 errors and 0 warnings, build, Playwright 424 passed. **Not checked:** CI; the 20 dead links and the `llms` entry `a67b71b2` left, which are content.
- [x] (2026-11-16) WPM-T505 **Every Lily package to its latest.** *The owner asked on 2026-11-16, after WPM-T504 had left `svelte-picker-bar` 0.6.0 for the minimum publish age; read as approving the exception.* *([lily-design-system-svelte-with-picker-bar](lily-design-system-svelte-with-picker-bar/index.md), WPM-R247)* The UI: `svelte-calendar` 0.7.0 to 0.7.2, `svelte-data-grid` 0.11.0 to 0.11.2, `svelte-gantt-chart` 0.8.0 to 0.8.2, `svelte-headless` 0.6.1 to 0.9.0, `svelte-kanban-board` 0.8.1 to 0.8.3, `svelte-picker-bar` 0.5.1 to 0.6.0 and `themes` 0.6.0 to 0.6.2; the site the last three; `svelte-locale-translations` is already at its latest, 0.5.0. **Inside the minimum publish age, at the owner's request:** `svelte-headless` 0.9.0 and `svelte-picker-bar` 0.6.0 (both 2026-11-14), each named in both apps' `minimumReleaseAgeExclude` as the earlier exceptions are. **What changes:** the picker bar offers 63 themes, not 57 (Australia agriculture, Brazil, Canada, the European Union, Japan and Singapore), and its search picker becomes optional (both apps still pass it). `svelte-headless` 0.7.0's breaking change renames `tag-input`, which neither app uses; 0.8.0 and 0.9.0 add components and a fix. No code changes; the counts in [github-pages-site.md](github-pages-site.md), [themes-and-contrast.md](themes-and-contrast.md) and the site's README say 63. **Verified** (on `b0922f77`): the UI's install, svelte-check, lint, vitest 343 passed, build, Playwright 517 passed and 19 skipped (axe in light and dark among them); the site's install, document copy current, svelte-check, build, and Playwright 420 passed and 4 failed, the 12 new tests for the six new themes passing (each loads with no CSP error). **The 4 failures are not from this change:** the same 4 fail on `main` without it, and come from `a67b71b2`'s content (233 briefs where the test counts 21 locales of 11; the root home's table has no "Suitable for production use" row; no `time` for 2026-10-11 on `en-001`'s pages; the header has no "Home" link the `/compare/` test clicks). **Not checked:** CI.
- [x] (2026-11-16) WPM-T504 **Lily's ThemePicker 0.3.2.** *The owner asked on 2026-11-16.* *([lily-design-system-svelte-with-picker-bar](lily-design-system-svelte-with-picker-bar/index.md), WPM-R247)* `@lilydesignsystem/svelte-theme-picker` 0.3.0 to 0.3.2 in the UI's and the site's lockfiles. It comes through `svelte-picker-bar` 0.5.1, which asks for `^0.3.0`, so neither `package.json` changes; 0.3.2 was published on 2026-11-06, outside the minimum publish age. It now names `svelte-headless` as a peer, so it shares the app's 0.6.1 rather than keeping its own 0.4.0. **No code changes:** the release adds two options, both off by default, `themeColor` (set `<meta name="theme-color">` from the theme) and `variant: "select"` (a native select); the default listbox is the same, the rest of the diff being formatting. `svelte-picker-bar` 0.6.0 (2026-11-14) is inside the minimum publish age and was left at 0.5.1. **Verified:** the UI's `pnpm install --frozen-lockfile`, svelte-check, lint, vitest 343 passed, build, Playwright 517 passed and 19 skipped (the axe spec in light and dark, and the theme-default spec, among them); the site's install, document copy current, svelte-check, build, Playwright 412 passed (every theme loads with no CSP error). **Not checked:** CI.
- [x] (2026-11-17) WPM-T524 **`axa` 0.17.** *The owner asked on 2026-11-17, approving the exception to the minimum publish age.* *([rust-axum-stack.md](rust-axum-stack.md), [operations/deployment.md](operations/deployment.md))* From 0.15.0 to 0.17.0, with `axa-test` 0.6.0 to 0.8.0; the resolve also moves `axa-postgres-sqlx` 0.2.0 to 0.2.1 and `axa-request-rate-limit` 0.3.0 to 0.3.3, and adds `ppp` 2.3.0 (the PROXY protocol). **Inside the two-day minimum publish age, at the owner's request:** 0.17.0 and `axa-test` 0.8.0 were published that morning; the resolve allowed them with `CARGO_RESOLVER_INCOMPATIBLE_PUBLISH_AGE=allow`. **One code change:** 0.16 adds `service health [--ready] [--port PORT]` to `axa`'s commands, so WPM's `match` gains it, answered as `check` is, on WPM's own configuration and before anything connects (`axa::cli::probe` on the port WPM listens on, or `INTERNAL_PORT` when set). **What does not reach WPM:** the 0.17 fixes to the PASETO and Keycloak guards' empty public prefix (WPM has its own guards, `auth.rs`), the shared rate limit's new keys (WPM counts in memory, `axa::ratelimit::Limiter`), the job queues, sessions, Diesel and idempotency, none of which WPM uses. **What reaches it with no compile error:** a trailing slash on a mounted path is a `308` to the path without it, where it was a `404`; `INTERNAL_PORT` and `PROXY_PROTOCOL_FROM` are read from the environment (unset, nothing changes); a `SHUTDOWN_DRAIN_SECONDS` too large for the clock drains for ever instead of panicking. **Verified:** a build of every target with no compiler warning; fmt, clippy with every target, `cargo deny check`, `cargo sqlx prepare --check`, and every service job in CI run locally, each database job on a fresh PostgreSQL 18 with Redis: 1,568 tests, none failed, plus the 3 new ones. The Keycloak suite failed once on the machine, not the code (the gate's lookup of the Podman socket came back empty), and passed when run again on the socket. Cargo's manifest warning that `mimalloc` is unused was there before. `tests/health_command.rs` runs the binary's `health` against a stub server: a `200` passes and is asked for `/_health/live`, `--ready` asks `/_health/ready` and a `503` fails, and nothing listening fails; CI's `api-db` job runs it with the other plain test files. **Not checked:** `health` against a real running service; `INTERNAL_PORT` and `PROXY_PROTOCOL_FROM` with WPM (no deployment sets them); the trailing-slash redirect has no WPM test; CI.
- [x] (2026-11-16) WPM-T503 **`axa` 0.15.** *The owner asked on 2026-11-16 for 0.15.0 by number, published that day.* *([rust-axum-stack.md](rust-axum-stack.md))* From 0.14.0 to 0.15.0, with `axa-test` 0.5.0 to 0.6.0. **Inside the three-day minimum publish age, at the owner's request:** both were published the same day; the resolve allowed them with `CARGO_RESOLVER_INCOMPATIBLE_PUBLISH_AGE=allow`. **No code changes:** the release adds unique jobs and cron schedules to the job queues, `axa::mail` and `axa::storage`, and changes only the MySQL job queue's `enqueue_on`; WPM uses none of those (no `axa::queue`, `mail` or `storage`, and no MySQL), and the four features it asks for (`cursor-pagination`, `problem`, `ratelimit`, `postgres-sqlx`) are all still there. **Verified:** on Rust 1.100, the pinned toolchain, every service job in CI run locally, each database job on a fresh PostgreSQL 18 with Redis, as in WPM-T498: 45 steps, 1,567 tests, none failed. **Not checked:** the load smoke test and CI, before the commit.
- [x] (2026-11-15) WPM-T502 **An hour's soak.** *WPM-T496 left "a soak long enough to rule out a leak" not done; taken up on the owner's "continue".* *(WPM-R120, WPM-D195; [testing.md](testing.md))* `LOAD_SOAK=3600 LOAD_SAMPLE=30 LOAD_CHECK=1 scripts/load-test.sh 10000` on a release build of `main` with `axa` 0.14 (WPM-T498). **Measured** (`BENCHMARKS.md`): 119 samples over 3,570 s; no request failed and all five streams met the bar (writes p95 11 ms, forecast 59 ms, directory 40 ms); resident memory 23 MiB first, 40 MiB peak, 35 MiB last, so it fell back from its peak rather than climbing to the end; database connections 3 first, then 21 held. **Not shown:** when the peak came (the script keeps first, last and peak only); a soak at 50,000 or longer than an hour; sign-in enforcement under load; a second run. Nothing else heavy ran on the machine during the soak.
- [x] (2026-11-15) WPM-T501 **The site asks for `typescript` as the UI does.** *Found by syncpack in WPM-T494; taken up on the owner's "continue".* The site's `package.json` asked for `typescript` `6.0.3` exactly and the UI's for `^6.0.3`; both now ask for `^6.0.3`. Both files pin Lily's packages and `vite` exactly and give everything else a caret, and the site's exact pin had no recorded reason; a caret on 6 still keeps out TypeScript 7, which `svelte-check` and SvelteKit cannot load (WPM-T305, and again in WPM-T389). The lockfile's specifier changes and it still resolves 6.0.3, so nothing installed changes. **Verified:** `pnpm exec syncpack lint` at the root finds no issues; the site's `pnpm install --frozen-lockfile` (TypeScript 6.0.3), the document copy current, `svelte-check` 0 errors and 0 warnings, and `pnpm run build`. **Not checked:** the site's Playwright suite, since the resolved version is the same; CI.
- [x] (2026-11-15) WPM-T500 **Error text reads as red again in light and dark.** *Found in WPM-T497 and taken up on the owner's "continue".* *(WPM-R247, WPM-D196; [themes-and-contrast.md](themes-and-contrast.md))* WPM-T497 made `.error` Lily's `--lily-error-text`, which holds contrast but keeps only 22 per cent of the error colour, so an error read as body text. It is now `color-mix(in oklab, var(--color-error) 60%, var(--ink))`: computed 5.8:1 on light's page (4.7:1 at 70 per cent, too close) and 8.5:1 on dark's. An oklch mix of the same share was tried first and looked at: the hue turned toward the reading colour's and the red came out plum in light and pink in dark. **Verified:** the UI's axe spec 138 passed (69 routes in light and dark, including the error states most pages show over the stubbed API); screenshots of the home page's error line in light (red) and dark (light red); the UI's full Playwright suite, svelte-check, lint and vitest (counts in the commit). **Not checked:** other themes (not held to it, WPM-R247); error text on a tinted callout, which no page uses with `.error`; CI.
- [x] (2026-11-15) WPM-T499 **The UI uses the browser's light/dark setting.** *The owner asked on 2026-11-15.* *(WPM-R247, WPM-D196; [themes-and-contrast.md](themes-and-contrast.md))* The UI's `ThemePicker` gets `detectFromSystem: true` and `defaultValue: "light"`, as the website's already had, so a reader with no saved theme gets Lily `dark` when the browser asks for dark; before, the UI started in light whatever the browser asked for (found in WPM-T497). A theme saved in the picker still wins. WPM-R247's criterion 2 now says so for both the UI and the website. **Verified:** `tests/e2e/theme-default.spec.ts` 3 (a light and a dark browser with no saved theme; a saved `nord` under a dark browser); before the change a dark browser with no saved theme gave `light` (probed by hand in WPM-T497), which the dark test refuses; the UI's full Playwright suite, svelte-check, lint and vitest (counts in the commit). **Not checked:** a browser with no light/dark setting (Playwright always sends one); the website, unchanged; CI.
- [x] (2026-11-15) WPM-T498 **`axa` 0.14.** *The owner asked on 2026-11-15, approving the exception to the minimum publish age.* *([rust-axum-stack.md](rust-axum-stack.md))* From 0.13.0 to 0.14.0, with `axa-test` 0.5.0 and `axa-cursor-pagination` 0.1.1 to 0.1.2. **Inside the three-day minimum publish age, at the owner's request:** all three were published the same day; the resolve allowed them with `CARGO_RESOLVER_INCOMPATIBLE_PUBLISH_AGE=allow`. **No code changes:** the release is about tenants (on outbox events, jobs, cursors, rate-limit keys and the request span) and MySQL; WPM builds no `config::Http` by hand, and uses neither `axa`'s outbox, its job queues, its MySQL crates nor its auth crates (WPM's outbox is its own). `HTTP_LOG_TENANT` is not added to the deployment guide: only `axa`'s auth guards fill the field, and WPM uses none, so it would always be empty. **Verified:** on Rust 1.100, the pinned toolchain, every service job in CI run locally, each database job on a fresh PostgreSQL 18 with Redis: fmt, clippy with `-D warnings` (default features, and `keycloak` alone), lib tests, the `rules` benchmark run once, `entity-ref` on Rust 1.98, the service on 1.98 with `--ignore-rust-version`, `cargo deny check`, the database, enforcement and security suites, `db migrate`, `sqlx prepare --check`, the OIDC and Keycloak suites, the restore drill and the least-privilege roles run: 45 steps, 1,567 tests, none failed. **Not checked:** CI; the load smoke test.
- [x] (2026-11-15) WPM-T497 **Light and dark must pass; any other theme is the reader's choice.** *The owner asked on 2026-11-15 ("ensure light & dark themes pass; allow other themes that don't pass because the user chooses").* *(WPM-R247, WPM-D196; [themes-and-contrast.md](themes-and-contrast.md))* The UI's axe spec (`tests/e2e/a11y-routes.spec.ts`) runs every page route in the Lily `light` and `dark` themes, where it ran in the default theme only. Dark failed on every page, so three of the UI's own styles changed (no theme file was touched): link text is a new `--link` token, the theme's primary mixed 65 per cent with the reading colour (Lily dark's primary was 3.39:1 on its panel); `button.primary` and `a.btn.primary` are the reading and panel colours inverted, as on the website (dark's primary under its content colour was 4.12:1); `.error` is Lily's `--lily-error-text` (the fixed closed-bed red was 1.8:1 on a dark panel). The website's per-theme test fails on an axe violation only in light and dark; in any other theme it adds the violation to the test as an annotation, and every theme must still load with no CSP error. WPM-R217's criterion 6, WPM-D150's note, the Lily picker-bar pattern and the accessibility statement say so. **Verified:** the UI's axe spec 138 passed (69 routes by two themes; before the style change, 62 dark failed); the UI's full Playwright suite 514 passed, 19 skipped; svelte-check 0 errors, lint clean, vitest 343; the website's Playwright suite 412 passed; screenshots of the home page in light and dark read. **Found:** the UI starts in light even when the browser asks for dark (the website follows the browser); written into criterion 2 rather than changed. **Not done:** the UI does not follow the browser's colour scheme; error text now reads close to the body colour in both themes, so an error is less red than it was; a filled button was not looked at in a screenshot; no keyboard or screen-reader check; CI not run. **Corrected (2026-11-15):** the change to `spec/index.md` left the website's document copy (`src/content/docs.json`) stale, which CI's site job refuses; the copy was regenerated in a commit of its own. The site's Playwright run above had passed on the stale copy, which it does not check.
- [x] (2026-11-15) WPM-T496 **Load scenarios: a ramp, reads and writes at once, a soak, and the bar as an exit status.** *The owner asked on 2026-11-15 ("comprehensive load tests").* *(WPM-R120, WPM-R142, WPM-D95, WPM-D195; [testing.md](testing.md))* `scripts/load-test.sh` gains `LOAD_RAMP` (every path at each concurrency), `LOAD_MIX` (four reads while two connections create workforce plans), `LOAD_SOAK` (the mix for that long, sampling the service's resident memory and the database's connections), `LOAD_CHECK` (exit 1 on a failed request or a p95 over `LOAD_BAR_MS`, 2,000 by default), `LOAD_BIN` and `LOAD_OUT`; its Postgres is 18, pinned to CI's digest, where it was 17. oha's cancellation of the requests in flight when a timed stream ends is not a failure; every other error is. CI's new `load-smoke` job runs the mix at 1,000 workers on the debug build with `LOAD_BAR_MS=0`. **Measured** (`BENCHMARKS.md`): the ramp at 10,000 workers from 8 to 64 connections, 48 streams, all met the bar (capacity p95 1.78 s and working time 1.34 s at 64, the closest); the mix at 50,000, writes p95 27 ms, none failed; a five-minute soak at 10,000, none failed, memory 23 to 39 MiB with the peak last, connections held at the pool's 20. **Checked:** `LOAD_CHECK` exits 0 when every stream meets the bar and 1 when one misses (`LOAD_BAR_MS=1`); shellcheck; zizmor and the pin check on the new job. **Not checked:** the job in CI; sign-in enforcement under load; a soak long enough to rule out a leak.
- [x] (2026-11-15) WPM-T495 **Criterion benchmarks of the rules a view runs per worker, and of the matcher.** *The owner asked on 2026-11-15 ("benchmark tests").* *(WPM-D195; [testing.md](testing.md))* `benches/rules.rs` in the service (capacity supply, the pay gap report, the plan projection and contract FTE, rest breaches by worker, possible duplicates) and `benches/matching.rs` in the matcher (a pair, one record against everyone held, the string scorers), at 1,000, 10,000 and 50,000, with inputs made from an index; `criterion` 0.8.2 (Apache-2.0 OR MIT, Rust 1.86) as a dev dependency of each, without its default plotting and parallel features. CI runs each benchmark once (`cargo test --bench`). **Measured** (`BENCHMARKS.md`): every rule under 1 ms at 50,000 but three; possible duplicates is 220 ms there and grows faster than the organization, so it is the one to watch at 200,000; the pay gap report and rest breaches also grow faster than the size. **Checked:** clippy with `-D warnings` and fmt for both crates, `cargo test --bench` for both, the matcher on Rust 1.98, `cargo deny check` for both with no error. **Not checked:** CI; 200,000.
- [x] (2026-11-15) WPM-T494 **syncpack checks that the UI and the site ask for the same versions.** *The owner asked on 2026-11-14.* A root `package.json`, private and for repository tooling only, holds `syncpack` 15.3.3 as its one dev dependency, installed with pnpm, with `pnpm-lock.yaml` beside it and a root `.gitignore` for its `node_modules`. `.syncpackrc.json` names the root, UI and site manifests, so `pnpm exec syncpack lint` at the root compares the two subprojects. It is not in CI yet. **What it finds today:** `typescript` is `6.0.3` in the site and `^6.0.3` in the UI, left as it is. **Verified:** `pnpm install` at the root, and `syncpack lint` reporting only that. **Not checked:** CI, which does not run it.
- [x] (2026-11-15) WPM-T493 **The demo banner and the demo user's memberships, restored.** *The owner chose this on 2026-11-15.* Commit 9d260a61 (2026-11-12, "Remove demo banner and make tour work without database") removed the banner that tells a demo visitor every person, figure and document is fictitious and walks the tour (Step n of 34, Previous, Next), and made the demo user's memberships static, in an organization `demo-org` with a worker that is not in the demo data, so "me" was no one. Neither the demo task's specification nor its tests changed with it, and CI's `ui` job failed: 7 tests in `tests/e2e/demo.spec.ts`, one in `tests/unit/demo.test.ts`, and lint on the unused `tf`. Reverted whole; the banner still stays off the sign-in page (5a394b19). **Verified:** CI's `ui` job locally, every step: `check`, 343 unit tests, `build`, `lint`, and 445 Playwright tests on a free port. **Not checked:** CI; the demo against a real demo service.
- [x] (2026-11-15) WPM-T492 **Rust 1.100, and the MSRV 1.98.** *The owner asked on 2026-11-15.* *([rust-msrv-n-minus-2](rust-msrv-n-minus-2/index.md))* `rust-toolchain.toml` pins 1.100.0, the stable release of 2026-11-09, where it pinned 1.99.1. Stable minus two is now 1.98, so the matcher and the vendored `entity-ref` declare 1.98, and CI's `msrv` job checks them on it. **The service still declares 1.99,** because the published matcher 0.1.0 it depends on declares 1.99 (WPM-T390); it compiles on 1.98. **Clippy 1.100's `map_unwrap_or` now covers `map(f).unwrap_or_default()`:** the 12 such calls are `map_or_default(f)`, stable since 1.98, so within the MSRV (it does not compile on 1.97). The matcher's manifest also raises the floors of `uuid`, `chrono` and `unicode-normalization` to what its lockfile holds, with two patch updates there. `INSTALL.md`, the two agent guides and the toolchain file no longer name the migration crate, gone since WPM-T466. **Verified:** every service and matcher job in CI run locally on Rust 1.100.0, each database job on a fresh PostgreSQL 18 with Redis: fmt, clippy with `-D warnings` (default features, and `keycloak` alone), the lib, database, enforcement, security, OIDC and Keycloak suites, `sqlx prepare --check`, the restore drill, the least-privilege roles run, the matcher's tests, `cargo deny check` for both; the matcher and `entity-ref` on 1.98, and the whole service on 1.98 with `--ignore-rust-version`: 49 steps, 1,617 tests, none failed. The docs job fails only where it fails at HEAD. **Not checked:** CI; zizmor on the workflow, where only comments, a job name and the toolchain number changed.
- [x] (2026-11-15) WPM-T491 **Playwright 1.65.** *The owner asked on 2026-11-15.* `@playwright/test` 1.64.1 to 1.65.1 in the UI and the site, and so `playwright` and `playwright-core`; `@axe-core/playwright` 4.14.0 is already the newest. **Inside the Dependabot cooldown, at the owner's request:** 1.65.1 was published on 2026-11-13; pnpm's own minimum release age let it through. The lockfiles change only those entries. **Verified:** CI's `site` job locally, every step passing, 412 Playwright tests; CI's `ui` job locally: `check`, `build` and Playwright install pass, and Playwright passes 438 tests on a free port (`PW_PORT=4199`; something else answered on 4173). **Failing, and failing the same way at HEAD on Playwright 1.64.1, so not from this change:** the 7 tests of `tests/e2e/demo.spec.ts`, one unit test in `tests/unit/demo.test.ts` (one demo membership where it expects two), and `pnpm run lint`, on an unused `tf` in `src/routes/+layout.svelte`. **Not checked:** CI.
- [x] (2026-11-14) WPM-T490 **`axa` 0.13.** *The owner asked on 2026-11-14.* *([rust-axum-stack.md](rust-axum-stack.md), [operations/deployment.md](operations/deployment.md))* From 0.12.1 to 0.13.0, with `axa-test` 0.4.0, which needs `axa` 0.13. **Inside the three-day minimum publish age, at the owner's request:** both were published the same day; the resolve allowed them with `CARGO_RESOLVER_INCOMPATIBLE_PUBLISH_AGE=allow`. **No code changes:** WPM builds none of the configuration structs that gained fields, and matches no `axa_redis_cache::Error`. **The cross-site write guard:** `axa`'s standard stack now refuses with `403` a write a browser marks `sec-fetch-site: cross-site` (`cross_site_write_refused`), or one with an `Origin` that is not the host and no `sec-fetch-site` (`origin_mismatch`), unless `CORS_ALLOWED_ORIGINS` lists the origin. It covers `/api`, which is inside `axa::middleware::apply`; `/mcp` is mounted after it, keeps its own `WORKFORCE_PLANNING_MANAGEMENT_MCP_ALLOWED_ORIGINS`, and is not covered. The UI's server proxy forwards neither header, so the UI is unaffected. A request test holds both refusals, a same-origin write and a write from no browser getting through, and a cross-site read answering `200`. **Changes with no compile error:** a compressed request body is decoded before the body limit counts it; a `422` for a value of the wrong type names its JSON Pointer; `DB_URL_FILE` may hold the database URL, and setting it beside `DB_URL` or `DATABASE_URL` stops the boot (both checked against the binary, since WPM passes `DATABASE_URL` to `axa` as `DB_URL`). **Verified:** on Rust 1.99.1, the pinned toolchain, every service job in CI run locally, each database job on a fresh PostgreSQL 18 with Redis: fmt, clippy with `-D warnings` (default features, and `keycloak` alone), lib tests, `entity-ref` on Rust 1.97, `cargo deny check`, the database, enforcement and security suites, `sqlx prepare --check`, the OIDC and Keycloak suites, the restore drill, and the least-privilege roles run: 43 steps, 1,567 tests, none failed; `cargo deny check` with 20 duplicate warnings, as before. One earlier run had a test's boot time out waiting for a pool (`PoolTimedOut`), which passed alone and on the full rerun; `db migrate` timed out the same way once on 0.12 (WPM-T489). **Not checked:** CI; a deployment whose browser pages write from another origin, which an operator lists in `CORS_ALLOWED_ORIGINS`.
- [x] (2026-11-14) WPM-T489 **`axa` 0.12.** *The owner asked on 2026-11-14.* *([rust-axum-stack.md](rust-axum-stack.md))* From 0.11.0 to 0.12.1, with `axa-test` 0.3.0, which needs `axa` 0.12. **Renaming only, on PostgreSQL:** the `sqlx` feature is `postgres-sqlx`, and `axa::sqlx` is `axa::postgres_sqlx` in `src/migrations.rs`. **Not 0.13:** `axa` 0.13.0 and `axa-test` 0.4.0 were published hours earlier, inside the three-day minimum publish age Cargo is set to keep. **Verified:** on Rust 1.99.1, the pinned toolchain, fmt, clippy with `-D warnings` on every target and 1,285 lib tests; on Rust 1.100.0, a build of every target with no compiler warning and every database step CI runs, on PostgreSQL 18 with Redis, none failed (`db migrate` timed out once waiting for a pool and passed on two reruns, with `cargo sqlx prepare --check` after it); `cargo deny check`, with 20 duplicate warnings. **Not checked:** CI.
- [x] (2026-11-10) WPM-T487 **An employee finds their mandatory training and certifications in one place.** *The owner asked on 2026-11-10.* *(WPM-R245, WPM-D192; [help-and-learning.md](help-and-learning.md))* `/me/required`, linked as the first thing on `/me` and as the first task of the employee's walkthrough: **Training you must complete** (each statutory or mandatory requirement that applies, with status, last completion and expiry; not-applicable left out; expired, never completed and due soon marked ▲ with what to do and a link to the person's training record; unknown explained, neither in date nor missing) and **Certifications your role asks for** (the service's standing, the day the answering record expires or that it does not, and unless met what to do and a link to the qualifications panel on `/me`; no role recorded says so, never "all met"). Most urgent first; "Nothing needs doing now" only when both lists loaded and nothing needs attention; each list fails on its own with the error note's next step. No new endpoint and no service file changed: the page reads the two answers `/me`'s panels read; `src/lib/required.ts` orders them and finds which held qualification answers a requirement, mirroring the service's match and preference, never its standing (D192). Anchors added: `#training` on a worker's page, `#my-qualifications` on `/me`. 17 strings in 13 locales (AI-written, unreviewed; one `en-gb` override). **Also fixed:** WPM-T484's error page took the tab's title even when a page failed while showing, which turned three title checks red; it now takes the title only for a missing page. **Verified:** vitest `required.test.ts` 6 (order, attention, the match with kind and levels, the preference, the last day in date), all 343 in 43 files; Playwright `my-required.spec.ts` 7 (the `/me` link, both lists' order and links, all clear, no role, a 500 and a 403 each with its next step, Urdu right to left at 375 px with no sideways scroll) and axe on `/me/required`; the full suite 445 passed, 19 skipped, 0 failed under four workers; svelte-check 0 errors, lint clean, `pnpm build` green; screenshots at desktop (English) and phone (Urdu) read. **Not done:** no "expires soon" mark on a certification (the reminder window is the service's setting and the page does not know it); the training link goes to the record, not to a course, because courses live in the course registry; not looked at in the dark theme; not run against a real service.
- [x] (2026-11-10) WPM-T486 **Learning to use WPM: walkthroughs for an employee, a manager and HR.** *The owner asked on 2026-11-10 ("much better e-learning"; chosen: learning to use WPM).* *(WPM-R244; [help-and-learning.md](help-and-learning.md))* `/tour/employee`, `/tour/manager` and `/tour/hr` (public, under the tour): 14 tasks in all, each a title, a paragraph that names the screen's own labels (where to click, what appears) and a link to the page it starts from; the HR walkthrough says to choose the organization first, because the HR pages show their forms only then. The tour has a "Learn by doing" section and help lists the three; each walkthrough links to the other two and to help; an unknown role is the not-found page. The order and addresses are `src/lib/guides.ts`; the words are content. 43 strings in 13 locales (AI-written, unreviewed: the translations reuse each locale's existing words for every label they quote); `README.md`, `index.md` and the site's `en-001` landing page now name the walkthroughs. **Verified:** written against Playwright screenshots of `/me`, `/me/goals`, `/me/padr`, `/me/payslips`, `/mandatory-learning`, `/qualifications`, `/requisitions`, `/movements` and a worker page over stubs (read; they showed that the HR forms need an organization chosen, now said); vitest `guides.test.ts` (every task's words exist and every task's page is a route in the axe table); Playwright `guides.spec.ts` 5 (the tour and help lead to them, an employee's task links to its page, HR's links, an unknown role, Arabic right to left at 375 px with no sideways scroll) and axe on `/tour/[role]`; screenshots of the employee walkthrough (desktop) and the manager's in Arabic (phone) read; svelte-check 0 errors, lint clean, vitest 337 in 42 files. **Not done:** no screenshots inside the walkthroughs (words only, so they cannot go stale silently in another locale); the walkthroughs are not on the documentation site; the tasks were not run end to end against a real service.
- [~] (2026-11-10) WPM-T485 **Uploading appraisals: the existing path made easy to find; what "upload" means is open.** *The owner asked on 2026-11-10.* *([help-and-learning.md](help-and-learning.md), WPM-R29)* **Part done (2026-11-10):** `/me` links to the person's own record at its 360° appraisals (`/workers/<pid>#appraisals`, where their requests to rate someone else also are); the panel says how a 360 runs; "New 360" takes the competencies the person names (comma separated, up to twelve, the service's limit) instead of three fixed ones, which stay as the starting text. 3 strings in 13 locales (AI-written, unreviewed). **Not done, and why:** no upload. WPM stores no files (WPM-R171) and review content is high sensitivity; recording an appraisal done elsewhere by reference would need a table and a migration, outside this task's limits; a bulk import of responses would bypass "once per rater" (WPM-D21). The three readings and what each needs are in the topic file; the maintainer is asked which is meant (the recommendation is a record of an appraisal done elsewhere with a reference to where the document is held). **Verified:** svelte-check 0 errors; Playwright `worker-panels.spec.ts` (8, including a new test that a 360 is created with the named competencies and that an empty list disables the button) and `appraisal-path.spec.ts` (the `/me` link).
- [x] (2026-11-10) WPM-T484 **Getting help is obvious everywhere.** *The owner asked on 2026-11-10.* *(WPM-R243, WPM-D191; [help-and-learning.md](help-and-learning.md))* A **Help** link in every header (signed in or not) to a public `/help` page, which is in the sitemap: how to report a bug (the repository's issue tracker, what to put in it, never real personal data), that a vulnerability goes by email under `SECURITY.md`, how to ask a question, where tasks are explained (the tour, the website's guides) and what to try on an error, and that a deployer would point it at its own service desk. **Every error says what to try next and links to help:** `ErrorNote` (which every page's failures go through) adds a line chosen from the catalogue's own failure sentence (a refusal or a missing record: ask your manager or HR; a rejected entry: check it and reload; anything else: try again, report it if it persists), never the service's message. A new `+error.svelte` replaces the framework's bare error page with one in the reader's language, linking home and to help. The tour ends with a pointer to help. `README.md`, `index.md` (the site's `/docs/`) and the site's `en-001` landing page have a **Getting help** section; the site's document copy was regenerated. 30 strings in 13 locales (AI-written, unreviewed; one `en-gb` override). **Verified:** svelte-check 0 errors and 0 warnings; `pnpm lint` clean; vitest 333 in 41 files; Playwright `help.spec.ts` 7 (header link, public page and its links, Welsh, the tour's pointer, a 500 and a 403 each with their next step and help link, the not-found page, no sideways scroll at 375 px), and the full suite 427 passed, 19 skipped with 2 title checks failing (*corrected in WPM-T487:* not load, as first thought, but this task's error page setting its own title over a page that failed while showing; it now takes the title only for a missing page); axe on `/help` and on every page, which first failed on the new muted line's link (contrast with the surrounding text) until links in running text were underlined; screenshots of `/help` at 375 px and desktop and of an error note read. `node scripts/sync-content.mjs --check` current. **Not done:** no setting for a deployer's own help channel (D191); landing pages other than `en-001` have no help section; the site itself was not rebuilt or run under Playwright.
- [x] (2026-11-10) WPM-T482 **`axa` 0.11.** *The owner asked on 2026-11-10.* *([rust-axum-stack.md](rust-axum-stack.md), [operations/deployment.md](operations/deployment.md))* From 0.10.0 to 0.11.0, with `axa-test` 0.2.0. **Inside the Dependabot cooldown, at the owner's request:** published the same day, by the owner. **The context's database handle is the `sqlx` pool** now that both database features are on, so the code not yet moved off `SeaORM` (WPM-T466) wraps the same pool in a `SeaORM` connection through `db::orm`, at all 1,101 call sites; `db::pool` is the handle itself. **`DB_URL`:** `axa` reads only `DB_URL`; WPM passes `axa` a lookup that falls back to `DATABASE_URL` when `DB_URL` is unset or blank, because `sqlx`'s own tools read that name and every deployment, script and guide sets it (a unit test covers the order). **The probes moved:** `/_health/live`, `/_health/ready` and `/_health/startup` are the public paths; `/_health`, `/_ping` and `/_readiness` answer `404` and are no longer public (tests on both), and CI, the compose file, the load and restore scripts, the image notes and the operations guides use the new paths. No other renamed setting (`HTTP_CSP`, `BODY_LIMIT_BYTES`, `HEADER_READ_TIMEOUT_SECONDS`, `LOCO_ENV`) and no `body_limit` call was in use. **Changes with no compile error, and what checked them:** a database that cannot serve is a `503` with `Retry-After`, not a `500`; every response gains `cross-origin-opener-policy`, `cross-origin-resource-policy` and `permissions-policy`; a `401` carries `WWW-Authenticate: Bearer` (WPM already sent it); the request suites pass unchanged on all of them. **Verified:** a build of every target with no warning; fmt, clippy, `cargo sqlx prepare --check`, the audit guard, and the full local gates on PostgreSQL 18 with Redis, 1,554 tests, none failed; `cargo deny check`, with the same 21 duplicate warnings as before. **Not checked:** CI; a deployment's own probes, load balancer and uptime checks, which an operator moves.
- [x] (2026-11-09) WPM-T481 **`axa` 0.10.** *The owner asked on 2026-11-09.* *([rust-axum-stack.md](rust-axum-stack.md))* From 0.7.0 to 0.10.0, with `axa-cursor-pagination` 0.1.1 and the new `axa-test` 0.1.0. **Inside the Dependabot cooldown, at the owner's request:** 0.10.0 and `axa-test` were published the same day, by the owner. The test helpers moved from `axa`'s `testing` feature to `axa-test`, a dev-dependency: `axa::testing::prelude` is now `axa_test::prelude` and `axa::TestServer` is `axa_test::TestServer`, in 58 test files; `axum-test` stays to name `TestResponse`. The subcrates' new names (`axa-request-rate-limit`, `axa-problem-details-for-http-apis`, `axa-transactional-outbox`) change no path WPM uses. Nothing else needed code: 0.8 and 0.9 change the outbox, the job queue and idempotency, which WPM does not run, and remove offset paging, which WPM-T478 left. **Verified:** a build of every target with no warning; fmt, clippy, `cargo sqlx prepare --check`, the audit guard, and the full local gates on PostgreSQL 18 with Redis, 1,551 tests, none failed; `cargo deny check`, with the same 21 duplicate warnings as before; then CI, every job green on `04d76e2` (run 42779477610).
- [x] (2026-11-09) WPM-T480 **Update pass, 2026-11-09.** *The owner asked on 2026-11-09.* Every update is at least a week old, as the Dependabot cooldown requires. **Updated:** `taiki-e/install-action` v2.87.31 to v2.89.1 (Dependabot's #18 and #19; #18 asked for v2.87.32); `cron` 0.15 to 0.17 in `Cargo.toml` and the lockfile (Dependabot's #22 changed only the lockfile, which `--locked` refuses against `0.15`; every schedule parses, `tests/scheduler_config.rs`), and the `checkout` and `setup-node` comments name the release their digest is; in the service's lockfile `async-compression` 0.4.52, `compression-codecs` 0.4.47, `async-lock` 3.5.0 and `ctutils` 0.4.8; in the UI `globals` 17.14.0, `svelte-check` 4.7.8 and `vitest` 5.1.0; in the site `marked` 18.1.3 and `svelte-check` 4.7.8. **Held:** what is under a week old (among them `axa-cursor-pagination` 0.1.1, `uuid` 1.29.2, `jiff` 0.2.41, the Lily Design System packages, Playwright 1.65, `vite` 8.3.6, and every base image, all rebuilt from 2026-11-05 on); majors needing their own change (TypeScript 7, `jsdom` 31, `svelte-headless` 0.8, Stalwart 1.0); `generic-array` 0.14.9, which a dependency pins. **Corrected:** the stack is described as moving from SeaORM to `sqlx` in the READMEs and agent files, and `AGENTS/backend-rust.md` says how to write a query; the MSRV document's current value (stable 1.99, MSRV 1.97, the service held at 1.99 by the published matcher, WPM-T390); the workflow's line count; the agent files' updated lines. Every agent file is under 40 KB; there is no `*-skill` folder. **Cleared:** two WPM containers exited two weeks ago and the anonymous volume of one. **Verified:** with the `gap_sql` batch of WPM-T466, fmt, clippy and every command in CI's `api-lint` test step and `api-db` job on a throwaway PostgreSQL 18 with Redis, 1,551 tests, none failed; the UI's type check, lint, 333 unit tests and Playwright, 421 passed and 19 skipped; the site's check and build; links, days, licences, pins. **Not run:** the rest of CI until pushed.
- [x] (2026-11-09) WPM-T479 **A client address can be locked out after its failed sign-ins.** *The owner asked on 2026-11-09.* *(WPM-R242, WPM-D190; [production-readiness.md](production-readiness.md), [rust-axum-stack.md](rust-axum-stack.md))* `axa::ratelimit::lock_out_failures` behind sign-in, set by `LOCKOUT_CLIENT_ADDRESS_AFTER_COUNT` with a 15-minute window, off when unset or `0`, and an unreadable value stops the start (`security::lockout_from`). `rate_limit_mw` puts the address it resolves on the request, so the lockout counts by the same address. Documented in [operations/deployment.md](operations/deployment.md). **Verified:** a build of every target with no warning; a unit test (unset, empty and `0` off; a count on; a word, a negative, a fraction and an overflow refused without being quoted); a request test in `tests/security.rs` (unset: five `401`s from one address stay `401`; at 3: the fourth request is a `429` problem with a `Retry-After` of at most 900, the same client named by a trusted proxy is refused, another address behind it is still `401`, `/_health` still answers; `several` stops the boot); the two rate limit tests beside it unchanged; fmt, clippy, `cargo sqlx prepare --check`, and every command in CI's `api-lint` test step and `api-db` job on a throwaway PostgreSQL 18 with Redis, 1,551 tests, none failed. **Not run:** `keycloak`, `oidc_entra`, two instances; a lockout outlasting its window in real time. **Not claimed:** see WPM-R242; WPM takes no password, so this guards no password here.
- [x] (2026-11-07) WPM-T478 **Lists page by a signed cursor.** *The owner asked on 2026-11-07.* *(WPM-R241, WPM-D189; [production-readiness.md](production-readiness.md), [rust-axum-stack.md](rust-axum-stack.md))* `axa::cursor_pagination` in place of `axa::offset_pagination` on all 16 paged lists. `controllers::Page` is an extractor holding the request's URI, `resolve` refuses `?offset=` and builds the signed page, and `paged_vec`, `paged_select` and the new `with_next` answer with `Link`. The count queries in the notifications, oversight packs and directory are gone, rotas answer a plain list, and the worker list drops the row past its page before the salary audit. `WORKFORCE_PLANNING_MANAGEMENT_CURSOR_KEY` is read at start. The UI follows `Link` through its proxy, "Showing N of M" and `paging.showing` are gone, and the OpenAPI summaries say `cursor`. **Breaking for CRM's teams import**, which pages `/api/workers` with `&offset=`: the owner chose to break it on 2026-11-07, and the change it needs is recorded for CRM's owner in [cross-app-bridges.md](cross-app-bridges.md). **Verified:** a build of every target with no warning; fmt, clippy, `cargo sqlx prepare --check`, and every command in CI's `api-lint` test step and `api-db` job on a throwaway PostgreSQL 18 with Redis, 29 commands, 1,549 tests, none failed, `chaos` among them (new: walking every page once, a cursor refused on another list, filter, edit or forgery, `limit` and `offset` refused, the salary audit counting only rows sent); the UI's type check, lint, 333 unit tests and the whole Playwright suite, 421 passed and 19 skipped. **Not run:** `keycloak`, `oidc_entra`, the restore drill, `msrv`, `deny`, `zap`, `site`; two instances behind a load balancer with and without a shared key; CRM's import against this WPM. A browser calling the API from another origin cannot read `Link`, as it could not read the totals before: `axa`'s CORS exposes only `etag`; the UI reads it server-side.
- [x] (2026-11-07) WPM-T477 **`axa` 0.7.** *The owner asked on 2026-11-07.* *([rust-axum-stack.md](rust-axum-stack.md))* From 0.6.1 to 0.7.0, and `axa-ratelimit` 0.1.0 to 0.2.0. The paging feature is `offset-pagination` and its path `axa::offset_pagination`, their new names; the old ones would go. `SEND_STALL_TIMEOUT_SECONDS` (60) is documented. From 0.6.2, a broken check or not-null constraint answers `422`, not `500`. Nothing else needed code: WPM sets no `ETag`, so the stack's new `304` changes no answer; it builds no `config::Server` or `Verdict` by hand and runs no `axa` queue. **Fixed on the way:** `requests::capacity::early_warnings_open_once…` searched the whole notification JSON for `"100`, which a random id can start with (about one run in 1,400); it now checks each message's words, and that its data holds no number. **Deliberately not done:** cursor paging, which is WPM-T478; `axa-idempotency` and `axa-outbox` in place of WPM's own. **Verified:** a build of every target with no warning; fmt, clippy, `cargo sqlx prepare --check`, and every command in CI's `api-lint` test step and `api-db` job on a throwaway PostgreSQL 18 with Redis, 29 commands, 1,544 tests passed and 1 failed, the flaky test above, which passes after the fix. **Not run:** `keycloak`, `oidc_entra`, the restore drill, `msrv`, `deny`, `zap`, `ui`, `site`; a slow client against the send stall limit.
- [x] (2026-11-07) WPM-T476 **Lists page with `axa::pagination`.** *The owner asked on 2026-11-07.* *(WPM-T40; [AGENTS/backend-rust.md](../AGENTS/backend-rust.md))* `Page` is `axa::pagination::PageParams` and a resolved page is its `Page`, named `Window`; `window.bounds()` replaces `db::bound` and `window.respond(total, rows)` replaces `with_page_headers`, in 16 controllers and the shared helpers; `check_offset` and `db::bound` are gone. `super::resolve` keeps the refusal's `code`, `offset_too_large`, rather than `axa`'s `bad_request`, which a client and `tests/requests/problem.rs` read. **A client may notice:** a `limit` or `offset` that is not a number (`?limit=many`, `?offset=-1`) is the default where it was a `400`, as the comment on `Page` always said. The headers, the limits (500, an offset up to 10,000) and the defaults do not change. **Verified:** the unit tests of `window` and `paged_vec`, rewritten for the new types, with an unreadable value and the offset edge; `tests/requests/pagination.rs` gained `?limit=many&offset=-1` and `?offset=10000`; the request tests of the paged lists (pagination, directory, announcements, oversight packs, rotas, expenses, movements) and `problem`; then every command in CI's `api-lint` test step and `api-db` job on a throwaway PostgreSQL 18 with Redis, 29 commands, 1,545 tests, none failed, `chaos` among them, which also covers WPM-T474 and WPM-T475; fmt, clippy, `cargo sqlx prepare --check`.
- [x] (2026-11-07) WPM-T475 **Handlers read requests with `axa::extract`.** *The owner asked on 2026-11-07.* *(WPM-R238; [production-readiness.md](production-readiness.md))* Every handler's `Json`, `Path` and `Query` are `axa::extract`'s, imported beside `axa::prelude::*` (which still exports Axum's), in 111 files. A rejection is a problem with a fixed `detail` ("The request body is not valid JSON", "The request body does not fit this route", "A value in the URL is not valid", "A query parameter is not valid") in place of Axum's text, which quoted the value: a bad `pid` answered "Cannot parse `pid` with value `…`". Statuses are unchanged. A unit test reads `src/` and fails on a handler that extracts with Axum's; its first run found eight files a hand search had missed. **A client may notice:** the `detail` no longer names the field or the value. **Verified:** a new request test sends a value through each of the four and checks the status, `code`, `detail` and that the value is not in the body; with `consultations` back on Axum's extractors it fails, quoting the value. clippy, fmt. **Found after the commit:** `tests/requests/problem.rs` still expected a rejected body to have no `code`, and failed when it was next run; it now expects `unprocessable_entity` and the fixed `detail`, in WPM-T476's commit. **Not done:** the UI's own proxy; `Form` and `Multipart` stay Axum's, as `axa` has none.
- [x] (2026-11-07) WPM-T474 **The seed is development-only.** *The owner asked on 2026-11-07.* *(WPM-R240, WPM-R237; [production-readiness.md](production-readiness.md))* `Seed` returns `true` from `axa`'s `Task::development_only`, so `Tasks::run` refuses it outside development and test. `scripts/restore-drill.sh` seeds under `APP_ENV=development` and serves under `demo`; [deployment.md](operations/deployment.md) says how to seed a demo database. **Verified:** a new test runs `seed` through `App::register_tasks` under production, `demo` and `staging`, and checks it is refused and wrote nothing; it fails when the marker is taken out. The debug binary on a scratch database refused `task seed` under `demo` and wrote no worker, and seeded 46 under development; under production it stopped earlier, at the boot check for `WORKFORCE_PLANNING_MANAGEMENT_CORS_ORIGIN`. The restore drill passed locally. **Not run:** the release binary.
- [x] (2026-11-07) WPM-T473 **The rate limit on `axa::ratelimit`.** *The owner asked on 2026-11-07.* *(WPM-R74, WPM-D188, WPM-D54, WPM-D187; [production-readiness.md](production-readiness.md), [rust-axum-stack.md](rust-axum-stack.md))* `RateLimiter`, `caller_key` and the process-wide counter are gone; `RateLimits` holds an `axa::ratelimit::Limiter` per class, made with the router, and `rate_limit_mw` keeps its place outside `axa::middleware::apply`. A `429` and every counted response carry `RateLimit-*`; the refusal says `code: too_many_requests`. The caller is a keyed hash. `/_readiness` is exempt. **Deliberately not done:** `lock_out_failures` (WPM-D188). **Verified:** `tests/security.rs` now asserts the `code`, `RateLimit-Limit`, `RateLimit-Remaining` on a refusal and on a request let through, and `Retry-After` equal to `RateLimit-Reset`. Three deliberate breaks each failed it: one count for every caller, no sensitive class, and no headers on what is let through. Then every command in CI's `api-lint` test step and `api-db` job on a throwaway PostgreSQL 18 with Redis, 29 commands, 1,542 tests, none failed, `chaos` among them; clippy then asked for the window to be a `NonZeroU32` constant, after which clippy, fmt, the library's and `tests/security.rs`'s limiter tests, `cargo sqlx prepare --check` and `cargo deny` were rerun, clean. **Not run:** the jobs WPM-T472 did not run, and any real reverse proxy.
- [x] (2026-11-07) WPM-T472 **`axa` 0.6.** *The owner asked on 2026-11-07.* *(WPM-R238, WPM-D186; [rust-axum-stack.md](rust-axum-stack.md))* From 0.5.0 to 0.6.1. `axa::Error` answers RFC 9457 problems itself, so WPM's layer passes them through; it stays for WPM's own layers outside `axa::middleware::apply` (WPM-D186 says why and what deletes it). Unmapped constraint violations answer `409`; `KEEP_ALIVE_TIMEOUT_SECONDS` is documented. The `problem` feature adds nothing now and stays named. No code changed. **Deliberately not done:** `Task::development_only` on `seed`, because the restore drill and a demo deployment seed under `APP_ENV=demo`, which `axa` treats as production (the owner to choose); `axa::extract`'s rejections with `detail`. **Verified:** a build of every target with no warning; fmt, clippy (default features), `cargo sqlx prepare --check`, and every command in CI's `api-lint` test step and `api-db` job on a throwaway PostgreSQL 18 with Redis, 29 commands, 1,543 tests, none failed, `chaos` among them. **Not run:** `keycloak`, `oidc_entra`, the restore drill, `msrv`, `deny`, `zap`, `ui`, `site`; a slow client or a load balancer against the new keep-alive.
- [x] (2026-11-07) WPM-T471 **A caller cannot name its own rate-limit bucket.** *The owner approved this on 2026-11-07.* *(WPM-R239, WPM-D187, WPM-R74, WPM-D54; [production-readiness.md](production-readiness.md), [rust-axum-stack.md](rust-axum-stack.md))* `caller_key` took the first `X-Forwarded-For` entry under `WORKFORCE_PLANNING_MANAGEMENT_TRUST_FORWARDED`, which the caller writes unless the proxy overwrites it. The limit now counts by `axa::client::resolve`, from `TRUSTED_PROXIES`. **WPM-D187 supersedes the note in WPM-T469 that `X-Forwarded-For` stays WPM's own.** `rate_limit_mw` calls `resolve` itself, because it runs outside `axa::middleware::apply` and the address `apply` records is not on the request yet. The retired variable logs a warning at boot and does nothing else. With no address, callers share one bucket; IPv6 counts by its `/64`; an IPv4-mapped address counts as the IPv4 address. `RateLimiter::check` keys on `(key, sensitive)`, since `key ^ sensitive` shared key 2's sensitive slot with key 3's ordinary one. **An operator must act:** behind a proxy, including the UI's, set `TRUSTED_PROXIES`, or every caller shares the proxy's bucket. **Deliberately not done:** the hash stays unkeyed (WPM-D187); `compose.yaml` and `compose.test.yaml` run no proxy, so they do not change. **Verified:** fmt, clippy (default features), and every command in CI's `api-lint` test step and `api-db` job on a throwaway PostgreSQL 18 with Redis, 31 commands, 1,539 tests, none failed, `chaos` and `cargo sqlx prepare --check` among them. `tests/security.rs` has two tests, over a real socket and straight to the router with `ConnectInfo`. Eight deliberate breaks each failed a test: the first entry, the `apply` extension, the header from any peer, the peer alone, the `key ^ sensitive` slot, no `/64`, no canonical form, and no warning. The debug binary was run with `WORKFORCE_PLANNING_MANAGEMENT_TRUST_FORWARDED=1`: it booted and warned, `check` printed the list, and over real connections a forged left entry was refused at the limit and another client was not; with no list, both were refused. **Not run:** the `api-oidc`, `api-keycloak`, `api-roles`, `restore-drill`, `msrv`, `deny`, `zap`, `ui` and `site` jobs, clippy under `--features keycloak`, and any real reverse proxy.
- [x] (2026-11-06) WPM-T470 **Errors as RFC 9457 problem details.** *The owner asked on 2026-11-06.* *(WPM-R238, WPM-D186; [production-readiness.md](production-readiness.md))* `axa` still answers `{"error", "description"}` and WPM's layers answered in plain text, so `src/problem.rs` rewrites every `4xx` and `5xx` as `application/problem+json` with `axa::problem::Problem`: `error` becomes `code`, `description` becomes `detail`, other members and every header stay. It runs inside `axa`'s compression and again outside WPM's layers. `/mcp` JSON-RPC errors stay as they are; the tool copy of the API answers problems too. `axa` feature `problem`. The UI's `ApiError` reads `detail`. OpenAPI: `Problem`, and a `default` answer on every operation, which replaces `PlainTextError`. **A client must change:** the changelog says so. **Verified:** library 1,271 (13 new); fmt, clippy under both auth backends, `cargo deny`; every suite in CI's `service` job on PostgreSQL 18 with Redis, 28 commands, where the one failure was the new test's own assumption, then fixed, and `mod` (218) and `security` rerun green after it; UI vitest 330, svelte-check, lint, Playwright 421 passed and 19 skipped; a real server: a `401` and a handler's `404` read with curl, the `404` gzipped with `HTTP_COMPRESSION=true` and unpacking to a problem, and the same without compression. **Not run:** `chaos`, `keycloak`, `oidc_entra`; a live `408` or panic, which the layer's position covers; `cargo sqlx prepare --check`, as no query changed; Playwright stubs the API, so no browser met a real problem. **Not done:** the UI proxy's own `bad_path` and `no_demo` answers keep their shape; no `type` URIs. Siblings: the PPM bridge file does not read WPM's error bodies; other callers were not searched.
- [x] (2026-11-06) WPM-T469 **`axa` 0.5.** *The owner asked on 2026-11-06.* *(WPM-R237, WPM-D185; [rust-axum-stack.md](rust-axum-stack.md))* From 0.4.0 to 0.5.0. `cli::parse` now refuses `db down`, `db reset` and `db truncate`, so WPM's interim check is deleted, and a test holds the binary to `cli::parse`. The server speaks HTTP/1 only, and holds at most 10,000 connections (`MAX_CONNECTIONS`). `axa-keycloak` and `axa-paseto`, which refuse an undeclared obligation in 0.5, are not used here; `X-Forwarded-For` stays WPM's own (`WORKFORCE_PLANNING_MANAGEMENT_TRUST_FORWARDED`). **Verified:** fmt, clippy (default features), and every suite in CI's `service` job on a throwaway PostgreSQL 18 with Redis, 28 commands, 1,518 tests, none failed; `check` reports `MAX_CONNECTIONS=10000`. **Not run:** the refusals on the real binary (a `db reset` that was not refused would have reached the default local database, and the command was blocked before it ran), so the rule rests on `axa`'s own tests of `refusal` and on the new test that the binary calls `cli::parse`; `chaos`, `keycloak`, `oidc_entra`.
- [x] (2026-11-06) WPM-T468 **`axa` 0.4.** *The owner asked on 2026-11-06.* *(WPM-D183, WPM-D185; [rust-axum-stack.md](rust-axum-stack.md))* From 0.1 to 0.4.0, with the `sqlx` feature in place of `queue`. A client's mistake no longer logs its text at error level. The pool waits 5 seconds for a connection and keeps an idle one 10 minutes, up from 500 ms each. `--help` and `--version` describe WPM, and `check` reports the settings. Production refuses a `DATABASE_URL` that could go in the clear, so the compose demo sets `DB_ALLOW_INSECURE`. The default local database user is now `postgres`; the start pages say so. `check` prints WPM's own configuration, because `axa::cli::check` re-reads the environment and would report `axa`'s timeout and CORS. **Verified:** all suites but `chaos`, `keycloak`, `oidc_entra` and `shared_cache_upstream` locally, `cargo deny`, and the real binary: `--help`, `--version`, `check`, both boot refusals, a demo serve with no search term in the log, and a clean `SIGTERM`. **Found, not fixed:** in production a browser preflight gets a `401` with no CORS headers, because WPM's sign-in layer wraps `axa`'s CORS layer.
- [x] (2026-11-06) WPM-T467 **Destructive commands refused in production.** *(WPM-R237, WPM-D185; [production-readiness.md](production-readiness.md))* `App::run` refuses `db down`, `db reset` and `db truncate` outside development and test, before connecting, and `--environment` cannot lift it. Interim, until `axa` 0.4 does this in `cli::parse`. **Verified:** a unit test over the environments, and the real binary refusing each command. **Not checked:** on a real production database.
- [x] (2026-11-13) WPM-T466 **From SeaORM to `sqlx`.** *The owner asked on 2026-11-05.* *(WPM-D184; [rust-axum-stack.md](rust-axum-stack.md))* On the branch `wpm-sqlx`, in batches. **Done:** `db::pool`, the audit and notification writes for a `sqlx` transaction, `.sqlx/`, the CI drift check, and the controllers `course_requests`, `notifications`, `bridges`, `programmes`, `job_levels`, `transfers`, `category_vocabulary`, `ai_register`, `skill_mappings`, `pay_positions`, `decision_gates`, `coverage_evidence`, `adjustments`, `cost_centres`, `holidays`, `webhooks`, `consultations`, `credentials`, `oversight_derived`, `governance`, `separation`, `pay_range`, the target organization and staff reads of `planning`, `directory`, `human_capital`, `equality_monitoring`, `early_warning`, `key_person`, `pay_assessment`, `lms`, `oversight_packs`, `equipment`, `ergonomics`, `injury_records`, `my_payslips`, and the derived views of `learning`. `db::audit` carries the snapshot, and the audit guard scans it beside `Audit::record`. `updated_at` is not stamped on these writes, as it was not before. `ensure_within_ceiling` holds the scale rule for a count already made. **Verified, for the 18 controllers of 2026-11-06:** after each batch every suite in CI's `service` job on PostgreSQL 18 with Redis, last 28 commands, 1,532 tests, none failed; fmt, clippy, `cargo sqlx prepare --check`. **Not run on these:** `chaos`, `keycloak`, `oidc_entra`. **`directory`, 2026-11-07:** its search is one fixed statement over an array of terms (WPM-D184), which also counts and pages, so the total cannot disagree with the rows. A rota name is lowered in Rust and matched in the statement. New tests: every term must match, a missing location or manager passes no term, a rota beside another term, a page past the end, and, signed in, a manager in an organization the caller cannot read is neither shown nor found. There was no signed-in test of the directory before. Two deliberate faults were each caught, a plain `NOT` and a manager read from all workers. On 100,000 synthetic workers against the old shape, the same counts: a rare two-word search about 76 ms against 158 ms for count and page, no search about 64 ms against 39 ms. **Verified, together with WPM-T471:** every suite in CI's `service` job and `chaos`, 29 commands, 1,543 tests, none failed; fmt, clippy, `cargo sqlx prepare --check`. **Not run on `directory`:** `keycloak`, `oidc_entra`. **`human_capital`, `equality_monitoring`, `early_warning`, 2026-11-07:** the same answers; a declaration is one upsert on its unique key rather than a read and a write. **`key_person`, `pay_assessment`, `lms`, 2026-11-07:** the same answers; the register reads only the four worker columns it uses, and `= ANY` replaces its batches. **Verified, each batch:** 29 commands, 1,543 tests, none failed, including `chaos`; fmt, clippy, `cargo sqlx prepare --check`. **`gap_sql`, 2026-11-09:** the workforce skill-gap reading is one fixed `sqlx::query!` statement for both callers (the organization scope as a `text[]`, the department optional), where it was a statement built as text and run up to three times; it returns the head count with either the roll-up rows or the people below a need, and works out only what it is asked for. The same answers. **Verified:** the skill-gap, crosswalk, SFIA and training-plan request tests; then every command in CI's `api-lint` test step and `api-db` job, 1,551 tests, none failed; fmt, clippy, `cargo sqlx prepare --check`. **`jurisdictions`, 2026-11-09:** its readers (`profiles_for`, `Scope`, `home_jurisdiction`, `organizations_with_a_home`, `deployer_countries`) take the `sqlx` pool, so their 14 calling controllers pass `db::pool`; the three writes are a `sqlx` transaction with `db::audit`. Payroll's calculation reads the profiles before its transaction, as they are append-only and it writes none. A parameter row's `created_at` keeps its `+00:00` form. **Verified:** every command in CI's `api-lint` test step and `api-db` job, 1,551 tests, none failed; fmt, clippy, `cargo sqlx prepare --check`. **`grades`, `skill_gaps`, 2026-11-09:** a worker's level is one upsert on its unique `worker_pid` rather than a read and a write, and clearing one that was never recorded is still a 404, from the delete's count; a role's grade is one `UPDATE ... RETURNING`. The evidence behind a person's gaps (and the training plan's) reads with `= ANY` and in `id` order, and the active-aspiration filter is in the statement. The worker, membership and SFIAplus reads are still the shared SeaORM ones. The same answers. **Verified:** every command in CI's `api-lint` test step and `api-db` job, 1,551 tests, none failed; fmt, clippy, `cargo sqlx prepare --check`. **`assignments`, 2026-11-09:** rows load into the same `assignments::Model` (its timestamps typed by the struct), so the list answers as before; adding, and changing (ending one, starting the next and writing a primary through to the worker row), are one `sqlx` transaction each with `db::audit`; the breakdown counts the organization's workers for the scale rule and reads its assignments with one join instead of a list of pids. **Verified:** every command in CI's `api-lint` test step and `api-db` job, 1,551 tests, none failed; fmt, clippy, `cargo sqlx prepare --check`. **`funding`, 2026-11-09:** a post's funding is one upsert on its unique `worker_pid`; the people employed today are one fixed statement (the scope, a set of pids and the contingent bases as optional parameters) returning `funding::Employed`, only the eight fields the engagement, funding, programme and capacity views read, where it was the whole worker row; `programmes` and `capacity::people_impact` take it. The grouping, the decisions, the extensions and the snapshot trend read with `= ANY` or the scope as a `text[]`. **Verified:** every command in CI's `api-lint` test step and `api-db` job, 1,551 tests, none failed; fmt, clippy, `cargo sqlx prepare --check`. **`pay_transparency`, 2026-11-09:** categories load into the same `pay_categories::Model`, so the list answers as before, and their three writes are a `sqlx` transaction each with `db::audit`; the pay gap report reads the six worker fields it uses, where it read the whole row, and each of its two read audits is written out so the audit guard reads the action. **Verified:** every command in CI's `api-lint` test step and `api-db` job, 1,551 tests, none failed (a first run found the guard could not read an action held in a variable); fmt, clippy, `cargo sqlx prepare --check`. **`resignations` but `accept`, 2026-11-09:** logging, withdrawing and rescinding are `sqlx` transactions with `db::audit` and `db::notify`; one open resignation per worker is still the database's index, now read from the error's constraint name rather than its text; rescinding cancels the leaver record in one statement when it is still open. The list and summary read their workers with one join, where each row looked its worker up. `accept` stays on SeaORM, since it opens the leaver record through `movements::open_in` in a SeaORM transaction. `tests/enforcement_me.rs` now also checks that rescinding cancels that record. **Verified:** every command in CI's `api-lint` test step and `api-db` job, 1,551 tests, none failed; fmt, clippy, `cargo sqlx prepare --check`; a misnamed constraint was caught by the existing check of a second resignation. **`announcements`, 2026-11-09:** posts load into the same `announcements::Model`, so the feed and a post answer as before; posting, editing and retiring are `sqlx` transactions with `db::audit`; marking a post read is one insert that a second read leaves alone (`ON CONFLICT DO NOTHING` on the unique pair), where it was a read and then an insert; the feed's read counts are counted by the database. **Verified:** every command in CI's `api-lint` test step and `api-db` job, 1,551 tests, none failed; fmt, clippy, `cargo sqlx prepare --check`. **The plan's reads, 2026-11-09:** in `planning`, the cost view's benchmark medians, the forecast's snapshots, requirements and skill names, and the alignment view's objectives, links and succession plans read through `sqlx`, the links only for the plan's own lines where every link was read and filtered; the plan, its lines and its writes are still SeaORM. **Verified:** every command in CI's `api-lint` test step and `api-db` job, 1,551 tests, none failed; fmt, clippy, `cargo sqlx prepare --check`. **`capacity::settings`, `planning::objectives`, `planning::tolerances`, 2026-11-09:** the WIP limit and a tolerance are each one upsert on their unique key, where each was a read and then an insert or an update; the tolerance's audit still says `tolerance_set` or `tolerance_changed`, from whether the upsert inserted (`xmax = 0`); a demand line's objectives are replaced by one delete and one insert over the set. New checks: setting a tolerance twice changes the one row and audits `tolerance_set` then `tolerance_changed` (a flipped choice was caught), and the WIP limit set three times, once to none. **Verified:** every command in CI's `api-lint` test step and `api-db` job, 1,551 tests, none failed; fmt, clippy, `cargo sqlx prepare --check`. **`learning::mentoring`, `learning::paths`, 2026-11-09:** a mentorship and its sessions load into the same models, so they answer as before; a status move stamps `started_on` or `ended_on` in the one `UPDATE`; a path's steps are one insert over the list `WITH ORDINALITY`, each at its place from 0; the path list counts its steps in the database; a path's progress reads its members' names and completed courses in one statement, where it was two reads per member. New checks: completing a pairing stamps the end and keeps the start; the steps keep their order and positions, the list counts them, and progress names its member. **Verified:** every command in CI's `api-lint` test step and `api-db` job, 1,551 tests, none failed; fmt, clippy, `cargo sqlx prepare --check`. **`planning::demand_lines`, 2026-11-09:** setting a line is one upsert on the line's unique expression index (no role and no programme each one value), where it was a read on six columns and then an insert or an update; removing a line deletes its objective links and the line in the plan, a 404 from the delete's count. New check: the same key twice, with no role and no programme, keeps one line and changes it. **Verified:** every command in CI's `api-lint` test step and `api-db` job, 1,551 tests, none failed; fmt, clippy, `cargo sqlx prepare --check`. **The plan, 2026-11-09:** `planning::plans` and the shared `scoped_plan`, `plan_lines` and `role_titles` read through `sqlx`, the plan and its lines into the same models, so every plan view answers as before; creating a plan and moving its status are `sqlx` transactions with `db::audit`; the plan list counts each plan's lines in the database, where every line of every plan was read, and a plan reads only its own lines' objective links. New checks: a plan names the objectives each line serves (and none), and the list counts its lines. **`planning::escalations`, 2026-11-09, so `planning` imports no `sea_orm`:** an escalation loads into the same `plan_escalations::Model`, so it answers as before; raising, raising a level and deciding are `sqlx` transactions with `db::audit`, and the administrators' notices go out in the same transaction through `db::notify`; a plan's escalations are ordered open first then newest by the database, where they were sorted after reading; the inbox and the tolerance view's open escalations read through `sqlx`. New check: an HR administrator with a worker record is told of each raising and each level, and the note is never copied (silenced notices were caught). **Verified, with the plan:** every command in CI's `api-lint` test step and `api-db` job, 1,551 tests, none failed; fmt, clippy, `cargo sqlx prepare --check`. **`capacity`'s supply, 2026-11-09:** the statements that decide who counts towards a pool (the view's weighted days, the what-if's contingent ends, the people impact's members) were SQL built as text from the pool's members (`holds_sql`, `pool_supply_sql`); each is now one fixed `sqlx::query!` taking the months and the pool's role profiles, skills and minimum levels as arrays (`capacity::Held`), as WPM-D184 says. A worker counts if any one holds, as before. The pools, members, demand and commitments are still read through SeaORM. **Verified:** the 18 capacity request tests, and `capacity_supply_equals_walking_the_days` caught a minimum level read as strict; every command in CI's `api-lint` test step and `api-db` job, 1,551 tests, none failed; fmt, clippy, `cargo sqlx prepare --check`. **The rest of `capacity`, 2026-11-09, so `capacity` imports no `sea_orm`:** its pools, members, claims and commitments load into the same models through shared reads in `capacity/mod.rs`, so every capacity view answers as before; a claim and a commitment are each one upsert on their live partial unique index, where each was a read and then an insert or an update, and a claim set with no status keeps the one it has; a pool and its members, the peer link, a peer's claim, a start decision (with its claims made active in one statement), and the what-if and people-impact audits are `sqlx` transactions with `db::audit`; the pool list reads every pool's members in one statement, where it was one per pool. New check: a closed claim set again with no status stays closed. **Verified:** every command in CI's `api-lint` test step and `api-db` job, 1,551 tests, none failed; fmt, clippy, `cargo sqlx prepare --check`. **`mobility`, 2026-11-09:** role matching, opportunities, interests and the interest summary read through `sqlx`, only the fields each uses; expressing and withdrawing an interest are `sqlx` transactions with `db::audit`, the duplicate check one `EXISTS` on the same target and a withdrawal one `UPDATE ... RETURNING`, a 404 when there is none. New checks: an interest in another role is not a duplicate, and an interest is withdrawn once. **Verified:** every command in CI's `api-lint` test step and `api-db` job, 1,551 tests, none failed; fmt, clippy, `cargo sqlx prepare --check`. **`intelligence`, 2026-11-09:** every workforce-intelligence view (overview, capability, capability analysis, metrics and insights, headcount history, succession, pipelines) reads through `sqlx`, each a fixed statement with the employed-on-date rule written out, where several were SQL built with `format!` round a shared fragment; the overview's three breakdowns are one statement, and a manager's name comes with the span count rather than in a second read; time-to-fill reads only the requisitions filled in the period, where every requisition was read and filtered. The same answers. **Verified:** the 43 request tests over these views, then every command in CI's `api-lint` test step and `api-db` job, 1,551 tests, none failed; fmt, clippy, `cargo sqlx prepare --check`. **`pay_information`, 2026-11-09:** a request loads into the same model; asking and marking answered are `sqlx` transactions with `db::audit`; the queue reads the requests with their askers in one join, in the caller's organizations, where it read every live worker in the deployment and matched them in memory; an answer reads the six worker fields it uses. The same answers. **Verified:** every command in CI's `api-lint` test step and `api-db` job, 1,551 tests, none failed; fmt, clippy, `cargo sqlx prepare --check`. **`reporting`, 2026-11-09:** a manager's downline is one recursive statement over the workers employed today and visible (`UNION` keeps each person once, so a cycle revisits no one), where it was one read per level; the people on a line load into `reporting::Person`, the five fields the views show; a dotted line is one upsert on its current partial unique index (choosing one already there changes only its note), and ending one is one `UPDATE`, a 404 from its count. The same answers. **Verified:** every command in CI's `api-lint` test step and `api-db` job, 1,551 tests, none failed; fmt, clippy, `cargo sqlx prepare --check`. **Not tested:** a cycle in the solid line through the API. **`organizations`, 2026-11-09:** memberships and confederation edges read and write through `sqlx`; granting and revoking either are `sqlx` transactions with `db::audit` and `streaming::emit_in`, the new `sqlx` form of `emit_on` (the same envelope, outbox row and webhook deliveries on the change's transaction); the confederation list pages with the window's bounds. The caller's own memberships (`memberships::caller_memberships`) are still the shared SeaORM read. **Verified:** every command in CI's `api-lint` test step and `api-db` job, 1,551 tests, none failed; fmt, clippy, `cargo sqlx prepare --check`. **Not tested:** the outbox transport (`WORKFORCE_PLANNING_MANAGEMENT_EVENT_TRANSPORT=outbox`) on these writes; no test runs under it, for `emit_on` either. **`training_plan`, 2026-11-09:** the course catalogue loads into the same `skill_courses::Model`, so it answers as before; adding a course, setting its fee, removing it and setting a skill's hours per level are `sqlx` transactions with `db::audit`; the recommendations read courses, skills and completions with `= ANY`; the demand view reads each person's pid and department, where it read the whole worker row. The same answers. **Verified:** every command in CI's `api-lint` test step and `api-db` job, 1,551 tests, none failed; fmt, clippy, `cargo sqlx prepare --check`. **`rota_swaps`, 2026-11-09:** a swap request loads into the same model; asking, accepting, declining and cancelling are `sqlx` transactions with `db::audit` and `db::notify`, and an accepted swap's stretches become the taker's overrides in one insert over the list; the rota's own reads (`find_rota`, `compute`, `workers_by_pid`) are still the shared SeaORM ones in `rotas`. The same answers. **Verified:** every command in CI's `api-lint` test step and `api-db` job, 1,551 tests, none failed; fmt, clippy, `cargo sqlx prepare --check`. **`rotas`, 2026-11-09, so `rotas` and `rota_swaps` use no SeaORM query:** a rota and its overrides load into the same models; its schedule reads members, overrides, the people named and their approved leave through `sqlx`, the people as `rotas::RotaPerson`, the five fields the schedule and its views read; creating, changing and retiring a rota, and adding and removing an override, are `sqlx` transactions with `db::audit` and `db::notify`; the rotation order is one insert `WITH ORDINALITY`; a taken name is still the database's index, now read from the constraint's name. New check: a re-ordered rotation keeps the order given, numbered from 1. **Verified:** every command in CI's `api-lint` test step and `api-db` job, 1,551 tests, none failed; fmt, clippy, `cargo sqlx prepare --check`. **The caller's memberships, confederation edges and `duplicates`, 2026-11-10, so `organizations` and `duplicates` import no `sea_orm`:** `memberships::caller_memberships`, `caller_scope_refs`, `scope_organization_refs`, `has_role_in` and `confederations::live_edges` read through `sqlx` into the same models and take the `AppContext`, so their 33 calling files pass `ctx`; the duplicate check reads the eight worker columns it uses, where it read whole rows, with the organization scope as an optional `text[]`, and decides each record with `auth::record_attrs`, the columns-only form of `worker_resource_attrs`. The same answers. New test, `tests/enforcement_duplicates.rs`, in CI: signed in, an HR caller with a membership in one organization finds a namesake only there, and is refused another organization; there was no signed-in test of the check before, and a scope filter that let every organization through was caught. **Verified:** every command in CI's `api-lint` test step and `api-db` job, 1,552 tests, none failed; fmt, clippy, `cargo sqlx prepare --check`, the audit guard. **`movements` and `resignations::accept`, 2026-11-10, so neither imports `sea_orm`:** a movement and its items load into the same models; `movements::open_in` takes a `sqlx` connection, so accepting a resignation opens the leaver record, records the decision, tells the person and audits in one `sqlx` transaction; a record's checklist is one insert over the plan; a one-open-record refusal is read from the index's constraint name; every item and record change is a `sqlx` transaction with `db::audit`, the kind's action written out (`joiner_opened`, `leaver_completed`, …) so the audit guard reads it; the list reads each movement with its worker in one join, in the caller's organizations, and every progress in one statement, where it read each worker and each checklist in turn. The workers are still read through the shared `records::find_worker`. New checks: a joiner's record audits each change once, by kind, and a refused change not at all (a swapped action was caught); a leaver's is audited opened then completed, and completing stamps the time. **Verified:** every command in CI's `api-lint` test step and `api-db` job, 1,552 tests, none failed; fmt, clippy, `cargo sqlx prepare --check`, the audit guard. **The shared worker read, 2026-11-10:** `records::worker_by_pid` reads one live worker through `sqlx` into the same `workers::Model`, and 134 of the 138 calls of `records::find_worker` in 55 files now use it; the four left are in `handover`, inside its `SeaORM` transactions, and move with it. The same answers. **Verified:** every command in CI's `api-lint` test step and `api-db` job, 1,552 tests, none failed; fmt, clippy, `cargo sqlx prepare --check`, the audit guard. **`positions`, 2026-11-10, so it imports no `sea_orm`:** a position loads into the same model, so the list answers as before, and the list is one statement with its optional state and cost centre; creating, changing, moving and linking a holder or a requisition are `sqlx` transactions with `db::audit`, an update one statement that keeps a recorded overtime status and number when they are left out; the number, demand-line, holder and requisition checks read one column each; the establishment reads each position with its holder's FTE in one join, where it read the positions and then their holders. New check: a number names one position in an organization, another organization may use it, an update without it keeps it (a fault that cleared it was caught), and the cost centre filters. **Verified:** every command in CI's `api-lint` test step and `api-db` job, 1,553 tests, none failed; fmt, clippy, `cargo sqlx prepare --check`, the audit guard. **The tasks, `need_to_know` and `idempotency`, 2026-11-10:** every scheduled task but `replay_erasures` and `verify_audit_chain` (which move with `privacy` and the audit model) reads and writes through `sqlx`; a reminder's notifications and its "already reminded" row are one transaction per record, where they were separate writes; the SFIA, SFIAplus, ESCO and PCF imports take the pool, upsert on each table's unique key where they read and then branched, and the ESCO copy is one insert of arrays per table, where it was batches of 2,000; the seed is one transaction; the SCIM push state is one upsert on its unique `worker_pid`; `skill_history::record_in` records a level on a `sqlx` transaction. The need-to-know middleware and the idempotency store read and write through `sqlx`. `updated_at` is not stamped, as before. The same answers. **Verified:** every command in CI's `api-lint` test step and `api-db` job, 1,554 tests, none failed; fmt, clippy, `cargo sqlx prepare --check`, the audit guard; the request tests again after the last change, 225 passed. **The other 43 controllers, 2026-11-10, so no controller uses SeaORM:** moved in four groups (payroll and nine more; talent and nine more; assessments and nine more; workforce and ten more), each its own commit; then one pass made them agree. Rows load into the same models or into the columns a handler reads; a read then an insert or an update became one upsert on the table's unique key, and a read per row one statement with `= ANY`; an audit that wrote one of several actions writes each as a literal, so the audit guard reads it; where `SeaORM` read with no order, the statement orders by `id`. The shared SFIA readers (`resolve_native`, `check_defined`, `framework_names`, `native_descriptions`, `pointers_for`) and the ESCO resolution (`pinned_version_in`, `resolve_catalogue_skill_in`) each have one `sqlx` form, in `sfia` and `esco`; `find_in`, `ensure_scale` and `paged_select` are gone; `privacy::replay_erasures` takes the pool. `updated_at` is not stamped, as before. New tests: a pipeline list's health per pipeline with each member named (a member under the wrong pipeline, an unnamed member and a stage move that kept its readiness were each caught); a group renamed, recast and redescribed, and another group's name refused in any case; the audit department query keeps to its department and its time; a framework role's skills, and a selection that declares, withdraws and brings back one row (a declaration that stayed withdrawn was caught). **Verified:** every command in CI's `api-lint` test step and `api-db` job, 1,558 tests, none failed; fmt, clippy, `cargo sqlx prepare --check`, the audit guard. **The migrations, 2026-11-10 (WPM-D193):** the 133 `SeaORM` migrations are `migrations/*.sql`, one file each under the same name, their statements as the `SeaORM` migrator ran them (taken from the database's statement log of a migrator run on an empty database); the database migrated by those files and the one migrated by `SeaORM` dump identically, schema and rows. `migrations::up` adopts a `SeaORM` history (records it as applied up to its last, then runs only what is newer) and refuses a gap or an unknown name; `db down` is refused; `db reset` and the test boot recreate the schema with `axa::sqlx::dangerously_recreate`; a test boot empties its tables with one `DELETE` per table, as before. The phone-number and ergonomic-key checks, the membership guard and the personal-data inventory read the SQL files. The migration crate is gone from the workspace and from CI's MSRV job. New tests: a `SeaORM` history stopped at migration 100 is adopted, the newer 33 run and a second boot changes nothing (with adoption switched off the test failed); a gap stops the boot and migrates nothing; a name maps to its file's version; the phone-plans check failed on a changed calling code. **Verified:** every command in CI's `api-lint` test step and `api-db` job with `migration_adoption` added, 1,564 tests, none failed; fmt, clippy, `cargo sqlx prepare --check`. **The tests and the model helpers, 2026-11-10:** the tests' 251 direct database calls in 64 files run on the pool; `link_tokens` takes a `sqlx` connection; `verify_audit_chain` reads the chain through the audit controller's `verify_chain`; the SeaORM finders, `Audit::record` and the audit reads, the outbox relay's unused poll and ack, `models::notifications`, `skill_history::record`, `streaming::emit_on` and `db::orm` are gone, and the audit guard scans `db::audit` alone. `chaos` points `DB_URL` at its proxy as well as `DATABASE_URL`, since the service reads `DB_URL` first. **Verified:** every command in CI's `api-lint` test step and `api-db` job, 1,564 tests, none failed, `chaos` among them; fmt, clippy, `cargo sqlx prepare --check`. **The entities and the crate, 2026-11-13:** the 180 row types in `src/models/_entities/` are plain structs (the same fields, `chrono`, `uuid` and `serde_json` types and `serde` derives; no `Entity`, `Column`, `ActiveModel` or `Relation`), the `prelude` re-exports and the `ActiveModelBehavior` lines in `models/records.rs` are gone, and so are the `sea-orm` crate and `axa`'s `sea-orm` feature, which takes about 900 lines out of `Cargo.lock`. Five controllers that took `Uuid` or `DateTimeWithTimeZone` from SeaORM's prelude import them directly. The comments that called helpers "still `SeaORM`" are gone. What stays is history: `migrations::up` still adopts a `SeaORM` release's `seaql_migrations`, and the migration files are unchanged, as an applied file may not change. **Verified,** on a clean checkout of `HEAD` with only this change, PostgreSQL 18 and Redis: fmt, clippy, `cargo test` (1,285 library tests), and every command in CI's `api-db` job, 32 steps, none failed, `cargo sqlx prepare --check`, `migration_adoption` and `chaos` among them. **Not run:** `keycloak`, `oidc_entra`, the MSRV check. In the working tree the test build fails for a reason outside this change: an uncommitted bump of `axa-test` to 0.3, which needs `axa` 0.12.
- [x] (2026-11-05) WPM-T465 **From Loco to axa.** *The owner asked on 2026-11-05.* *(WPM-D183; [rust-axum-stack.md](rust-axum-stack.md))* `axa` 0.1 from crates.io replaces `loco-rs`. `App` is plain functions; `config/*.yaml` are gone; the schedule moved from YAML to `src/scheduler.rs` with the same 12 jobs; `src/shared_cache.rs` has its own memory and Redis client; `route_groups` gives the route test its list. **Verified:** library 1,257; request 217 with `WORKFORCE_PLANNING_MANAGEMENT_TEST_REDIS_URL` set against a real Redis; every other test binary, 259 tests and none failed, run before a last change of a test address and four clippy fixes, after which library, request, clippy and fmt were rerun; `request_log` run, which the baseline did not; `scripts/verify-db-roles.sh`, which CI caught failing because the test boot still migrated as the restricted role, then 215 passed and 2 tamper tests refused after the fix; the real binary refused production with no `DATABASE_URL`, no or `*` `WORKFORCE_PLANNING_MANAGEMENT_CORS_ORIGIN`, no token keys and sign-in off, served `demo`, kept a query string out of the log, and exited 0 on SIGTERM; `scheduler --tag wpm` ran a job. **Not run:** `chaos`, `keycloak`, `oidc_entra`; the Redis password and TLS tests need their own addresses set; the container image was not built; the Playwright suite stubs the API and did not run against this service. **Not done:** SeaORM stays; `pg_loco_queue` stays as an empty table on a database that has it.
  *Follow-up (2026-11-06):* the stack tables in every locale, `llms.txt`, `CITATION.cff`, the subproject READMEs and the task notes still named Loco; corrected before the site was published. Changelogs, the task log and dated lessons keep the name, as does the `loco` database user, which `axa` still defaults to.
- [x] (2026-11-05) WPM-T464 **Starting a course from a goal.** *The owner decided on 2026-11-05: a recorded fee of zero enrols directly, and anything else, including an unknown fee, goes to the manager.* *(WPM-R236, WPM-D181, WPM-D182; [individual-goals.md](individual-goals.md))* `rules/course_request.rs`; table `course_requests` (migration `m20261105_000133`), at most one open per person and course, in the subject-access export and erased with the person; `GET`+`POST /api/me/course-requests`, `POST /api/me/course-requests/{pid}/approve|decline|withdraw`, `GET /api/me/team-course-requests`; notification kinds `course_requested` and `course_decided`; `tests/course_requests.rs`; buttons on a goal's courses and a `CourseRequests` panel on `/me/goals`. 10 strings changed or added in 13 locales, AI-written and unreviewed. **Verified:** library 1,253; request 217; 31 test binaries with database-backed scenarios run, 259 tests and none failed, before a last move of six routes that clippy required, after which library, request, `course_requests`, `route_coverage`, `personal_data_inventory`, clippy and fmt were rerun; svelte-check and lint clean; vitest 330; Playwright 421 passed, 19 skipped, Chromium only; `/me/goals` seen at 390 in English and Arabic and at 1280 in English, with no overflow and no axe violation with the panels open. **Not run:** `chaos`, `request_log`, `keycloak`, `oidc_entra`, `shared_cache_upstream`. **Not done:** a manager further up the chain can decide but is not told; two simultaneous direct enrolments on a free course are not prevented by the database, only by the check and a disabled button; no email or push; a person cannot start a course except from a goal.
- [x] (2026-11-05) WPM-T463 **A goal's target and courses.** *(WPM-R233, WPM-R235, WPM-D181; [individual-goals.md](individual-goals.md))* The goal form sets a target level for a skill. A live goal with a skill lists that skill's catalogue courses with hours, fee or "no fee recorded" and the person's standing. A manager opens a report's skill gaps on `/me/goals` and makes one a proposal; on the worker page gaps stay read-only, because knowing the reader's party there would read the person's goals, and audit them, on every visit. Client only, no service change. Four strings in 13 locales, AI-written and unreviewed. The worker page's panel said "My skill gaps" to whoever read someone else's; only the person's own now says that, one more string. **Verified:** svelte-check and lint clean; vitest 330; Playwright 418 passed, 19 skipped, Chromium only; the docs checks. `/me/goals` with both panels open seen at 390 in English and Arabic, before the heading change; no overflow at 390 and 1280. **Not checked:** axe with the panels open; the service was not rebuilt or run, because it did not change. **Not done:** nothing starts a course, closed by WPM-T464; a stored target can be changed but not removed through the form, and the API has no way to remove one short of changing the skill.
- [x] (2026-11-05) WPM-T462 **From a gap to a goal, with evidence beside the claim.** *(WPM-R233, WPM-R234, WPM-D180; [individual-goals.md](individual-goals.md))* A person's skill gap can become a proposed goal, and a gap with an open goal says so instead. A goal with a target level shows the declared level beside it, unknown is not short, and achieved with the level short says both. Migration `m20261105_000132`. Seven strings in 13 locales, AI-written and unreviewed. **Verified:** library 1,249; request 217; all 30 binaries; clippy and fmt; svelte-check and lint clean; vitest 330; Playwright 412 passed, 19 skipped, rerun after the last change; `/me` and `/me/goals` seen at 390 in English and Arabic, and `/me/goals` at 1280 in Arabic, where a screenshot caught the action hidden behind the table scroll at phone width, so it moved under the skill name. **Not done:** a target field on the goal form; the action for a manager; a goal does not yet suggest or start a course.
- [x] (2026-11-05) WPM-T461 **The website in Arabic and Hindi.** *(WPM-R231, WPM-D150; [github-pages-site.md](github-pages-site.md))* The next two languages of the locale rule: landing pages and `/<locale>/start/` for `ar-001` and `hi-in` (copied to `hi-001`), and catalogues for the site's own words, so 11 locales have a landing page and 5 languages a catalogue. The footer, the source line and the not-found message now take their direction from the language, and a code span reads left to right on an Arabic page. AI-written and unreviewed, like the Welsh and Mandarin. `/compare/`, README, Install and the specification stay English. Each footer sentence now ends in its language's own mark, which also corrects Mandarin. **Verified:** svelte-check clean; Playwright 345 passed, including axe and no overflow at 390 on the new pages and every picker on an Arabic brief; the Arabic and Hindi pages seen at 1280 and 390, where the screenshots caught a directory slash on the wrong side and a Latin stop in Hindi, both fixed. **Not checked:** no native speaker read either language; phone and desktop browsers other than Chromium.
- [x] (2026-11-04) WPM-T456 **The site's own not-found page.** *(WPM-R231)* `/404.html` in English, Welsh and Mandarin with a link home in each; asset paths are absolute (`paths.relative: false`) because GitHub Pages serves that file at any address. **Verified:** a Playwright and axe test; the live page at a wrong address.
- [x] (2026-11-04) WPM-T455 **The website's wording in a neutral register.** *(WPM-R231, WPM-D175)* The landing pages, tutorial and comparison pages rewritten in English, Welsh and Mandarin as a business analyst's description; section headings descriptive; the facts unchanged. The role briefs and repository documents the site shows were not changed. Welsh and Mandarin remain AI-written and unreviewed.
- [x] (2026-11-04) WPM-T454 **The website: picker bar, translations, landing pages, tutorial, comparisons.** *(WPM-R217, WPM-R231, WPM-D150, WPM-D175; [github-pages-site.md](github-pages-site.md))* The full Lily `PickerBar` with 57 themes, a static
      `/search/` (and `/<locale>/search/`), landing pages and `/<locale>/start/` in 8 locales (English, Welsh, Mandarin; AI-written, unreviewed), catalogues for the site's own words, `/compare/` and 11 `/compare/<slug>/`, and sitemaps. `/` is now a
      landing page and the document index is at `/docs/`. **Verified:** 323 Playwright and axe tests, including every picker at three widths and its hover colour, every theme on two pages, catalogue parity and each comparison page. **Not checked:** no native speaker has read the translations. The tutorial was run later (WPM-T457).
- [x] (2026-10-30) WPM-T393 **Agent files accurate and current.** *(WPM-R119)* `AGENTS.md` said "Updated 2026-10-07, through WPM-T97" and listed neither the matcher crate, `scripts/`, `docs/` nor the
      workflows; it now does, and says the sibling repositories are not edited from here. `AGENTS/spec-driven-delivery.md`: the next free ids (WPM-R217, D148, T397), Phase 25 as the newest heading (it said
      Phase 11), that every task needs an entry in `tasks.md` because `status.py` counts only that file, and `[~]` for part done; it said no deferral was open. `AGENTS/testing-and-verification.md`: the
      table of what to run was dated 2026-10-06 (317 unit, 62 request, 80 vitest, 45 Playwright); it now has the counts run on 2026-10-30, every test binary, the MSRV check and the repo scripts, and a
      local-PostgreSQL route. `AGENTS/git-and-releases.md`: watching CI after a push, and how Dependabot pull requests are applied and closed (after their commit's CI is green, the lesson of WPM-T306).
      `AGENTS/docs-and-agent-files.md`: `docs/`, and what is still absent. The service's and the UI's `AGENTS.md` (both "through WPM-T97"): the bridges, the 115 rule modules, all sixteen loco tasks and
      the MSRV note; the UI's 56 pages, the locale formatting modules and the current counts. Sizes (`wc -c`, 2026-10-30): the largest is the service's `AGENTS.md`, 8,496 bytes; every file is under 40,000.
      There is no `CLAUDE.md` to update. **Not done:** `backend-rust.md`, `frontend-svelte.md`, `localization.md` and `privacy-and-data-rules.md` were read and left unchanged (nothing in them was found stale).
- [x] (2026-10-30) WPM-T394 **Documentation current, and a tutorial for the family bridges.** *(WPM-R119)* New: [docs/tutorials/family-bridges.md](../docs/tutorials/family-bridges.md), seven steps with `curl`: the
      pool link, peer demand (recorded, duplicate, stale, withdrawn) and supply, people impact, the hire webhook, the overlap check and the lean worker list; linked from the README, INSTALL, NEWS, `AGENTS.md`,
      the service's `index.md` and [cross-app-bridges.md](cross-app-bridges.md). **Run, not only written:** every code block after the server start was extracted from the file and run against a local service
      on a throwaway PostgreSQL 18 database with sign-in off; the outputs shown are from that run. Running it found three things the first draft had wrong (a worker created by HR is `onboarding`, so the
      active list was empty; a pool with no role profile or skill has a known zero supply, not a hidden one; a failed delivery is `pending` with `last_error`) and one fault in the service (WPM-T397). **Updated:**
      the root README (its status said "through WPM-T97" with counts from 2026-10-11; SvelteKit 3, not 2; the matcher was missing from the subprojects; the run command lacked `WORKFORCE_PLANNING_MANAGEMENT_REQUIRE_AUTH=0`), INSTALL
      (counts from early October; `cargo test -- --ignored` would run the request tests in parallel on one database; the MSRV line), NEWS (a milestone for the bridges), the service README and `index.md`
      and the UI README and `index.md` (each said "through WPM-T97" with October counts). **Not verified:** the tutorial with sign-in on and forwarded tokens, the webhook against a listening receiver
      (nothing listened, so no signature was checked), people impact with a funded post, and supply from a pool with members.
- [x] (2026-10-30) WPM-T397 **A reused peer event id is a repeat only for its own pool, programme and month, and tells another organization nothing.** *(WPM-R210, WPM-R215, WPM-D135,
      WPM-D148)* Found 2026-10-30 while running the tutorial (WPM-T394): `POST /api/capacity/peer-demand` looked for a `ppm` claim with the same `peer_event_id` across **every** claim, and the
      unique index was `(source, peer_event_id)`, so an id already applied anywhere, in any organization, was answered `duplicate: true` with that claim's pid and status (seen: two runs reusing
      `ev-2` for different pools; the second got the first's closed claim). The pool lookup and scope check already ran before that lookup in the code as found; the leak was the lookup's reach,
      not only its place. **Fixed as the maintainer decided (WPM-D148):** the body is checked, then the pool is resolved under the caller's scope (unknown or out of scope `404`, unlinked `422`,
      unchanged and the same whatever the id), and only then is a repeat looked for, among the `ppm` claims of that pool, programme and month. **Index:** it was global, which would have refused the
      second key's insert with a `500` (seen by running the new test without the migration), so migration `m20261030_000110_peer_event_per_key` makes it `(pool_pid, programme_ref, month, source,
      peer_event_id)`; its `down` clears the id on all but the earliest claim sharing it, then rebuilds the global index (that SQL was run in a rolled-back transaction on a database holding a shared
      id; the migrator's `down` itself was not run). No pure rule changed (the repeat is a query scope); the doc of `rules::peer_demand_outcome` says what "repeat" now means. PPM is unaffected (its
      ids name the key), recorded in [cross-app-bridges.md](cross-app-bridges.md), with the contract table and the "Not done" paragraph; the tutorial no longer says ids must be unique across
      everything. **Tests:** a request test (`a_reused_peer_event_id_is_a_repeat_only_for_its_own_pool_programme_and_month`): one id across two organizations' pools, two programmes and two months,
      each a fresh `recorded` with its own pid, never the other's; an unlinked pool `422` and an unknown pool `404` whether the id is reused or fresh; a repeat in the same key still `duplicate`
      with that key's pid, changing nothing. The persona binary `enforcement_what_if`, with sign-in on: another organization's HR is refused `404` on this organization's pool for a fresh and a
      reused id alike, and on its own linked pool the reused id is `recorded` with a new pid; each side's repeat is a `duplicate` of its own claim. The withdrawal and `stale` journey
      (`the_peer_withdraws_…`) passes unchanged. **Mutation-checked:** with the old global lookup both new tests fail (`duplicate` with the other claim); with the new lookup and no migration the
      request test fails with a `500`. **Verified (2026-10-30, throwaway local PostgreSQL):** `cargo fmt --check`, `clippy --all-targets -D warnings` clean; 1,034 unit; 184 request (was 183);
      the 22 persona and policy binaries CI runs with `--ignored`. **Not run locally:** `chaos`, Keycloak, `verify-db-roles.sh`, the MSRV check. **Not verified:** PPM's sender against WPM.
- [x] (2026-10-30) WPM-T395 **`llms.json` and `llms.txt` regenerated and complete.** *(WPM-R119)* Per [AGENTS/docs-and-agent-files.md](../AGENTS/docs-and-agent-files.md): entries edited in
      `llms.json`, then `python3 scripts/llms.py`. The status said "WPM-T1–T226", R134 and D85 as of 2026-10-19, now T1–T396, R216, D147 as of 2026-10-30; the UI was "SvelteKit 2"; the service entry
      said 49 migrations (the generated count is 109); the descriptions of `tasks.md`, `requirements.md`, `design.md`, `plan.md`, `roadmap.md` and `audit.md` (empty) named old ranges. Added: the tutorial,
      `CONTRIBUTING.md`, `CHANGELOG.md` and `NEWS.md` under Operate; both subprojects' `spec/index.md` under Code; the subproject changelogs, the live Playwright README, the NHS DTAC notes and the remaining
      repository special files under Optional. Every Markdown file outside the locale pages, the test fixtures and the topic folders' duplicate `README.md` files is now listed. `llms.py --check` passes.
      **The GitHub Pages site** that [monorepo-github-pages](monorepo-github-pages/index.md) specifies does not exist and is not a small step: WPM-T392 records what it needs. There is no `*-skill` folder.
- [x] (2026-10-30) WPM-T398 **A no-figure check in two request tests is not tripped by a random id.** *(WPM-R119)* CI failed on the push of
      WPM-T377 and WPM-T378 (run 41040607406, the `mod` suite, 183 of 184): `a_claim_goes_from_draft_to_reimbursed` asserts that a
      manager's notification carries no amount, and "5500" occurred by chance inside the claim's random UUID (`ca550037-…`), not as an
      amount. The test now checks the notification's text with every UUID and RFC 3339 timestamp blanked
      (`tests/requests/mod.rs::text_without_ids`), and so does the same check in `eligibility_reminders_name_no_pay_and_are_sent_once`,
      which could fail the same way on "40559". The service code is unchanged. **Verified:** `cargo fmt`, `clippy --all-targets -D
      warnings` clean; the four `expenses` and `pay_positions` request tests on a throwaway local PostgreSQL. The full request suite was
      not run locally (CI runs it).
- [x] (2026-10-30) WPM-T400 **A currency's minor unit is ISO 4217's, from one table the UI and the API share.** *(WPM-R214, WPM-D143, WPM-D151)* Fixes
      WPM-T373, whose UI exponent was CLDR's display digits, so a HUF, IDR, COP, PKR or IQD amount typed in the UI was stored at 1/100 (IQD 1/1000) of its
      value. The service gains `rules::currency` and refuses an unknown code with 422 wherever it takes one; `money.ts` uses the same table, held equal by a
      vitest test. Stored amounts are not migrated: what an operator checks is in [worldwide.md](worldwide.md).
- [x] (2026-10-31) WPM-T401 **The payroll stub's settings are tested.** *(WPM-R214, WPM-D143)* The five `WORKFORCE_PLANNING_MANAGEMENT_PAYROLL_*` and `WORKFORCE_PLANNING_MANAGEMENT_CONTRACTED_DAY_MINUTES` settings are read through a lookup and unit-tested (valid, invalid, a non-GBP currency needing its own allowance and rate); a request test calculates under a yen stub and refuses pounds under it; `source: configured` no longer reported when a refused currency left the example in force. Not done: a real tax table. See [worldwide.md](worldwide.md).
- [x] (2026-10-31) WPM-T402 **The AI Act's date and the pay gap's sex category say whose they are; the gap report tested with the deployer's tiers.** *(WPM-R214, WPM-D143)* `WORKFORCE_PLANNING_MANAGEMENT_AI_ACT_APPLIES_FROM` (`EU`, unverified) and `WORKFORCE_PLANNING_MANAGEMENT_PAY_GAP_SEX_CATEGORY` (a starting point) added to `src/statutory_defaults.rs` and `GET /api/statutory-defaults`; a request test of the gap report with `WORKFORCE_PLANNING_MANAGEMENT_PAY_GAP_TIERS` set. Not done: the D144 profiles. See [worldwide.md](worldwide.md).
- [x] (2026-10-31) WPM-T403 **A page that shows whose each default is.** *(WPM-R214, WPM-D143)* `/statutory-defaults` in the UI: a read-only Lily data grid of `GET /api/statutory-defaults` (value in force, whose the default is, whether its source was read, whether it was set); strings in all 13 `-001` locales as unreviewed machine drafts; a Playwright spec and axe. Not done: editing a setting (by design). See [worldwide.md](worldwide.md).
- [x] (2026-10-31) WPM-T404 **The Pay Transparency Directive's defaults say `unverified`, not `read`.** *(WPM-R214, WPM-D143)* WPM-T268 saw the Directive only as search excerpts of its EUR-Lex text and the Commission's FAQ, so its five defaults in `src/statutory_defaults.rs` (and so `GET /api/statutory-defaults`, the gap report's and joint assessment's bases, and the `/statutory-defaults` page) are `unverified`, their references keeping the Article; the spec's wording corrected. Not done: the Directive was not read in this task. See [worldwide.md](worldwide.md).
- [x] (2026-10-31) WPM-T405 **Overtime under a configured contracted day is request-tested.** *(WPM-R4, WPM-R13, WPM-R214)* A request test sets `WORKFORCE_PLANNING_MANAGEMENT_CONTRACTED_DAY_MINUTES` to 360 and checks the timesheet's derived overtime (full and half time) and the payslip's overtime line against it, and that the tax stub still says `example`. No code changed. Not done: a configured day with configured month minutes. See [worldwide.md](worldwide.md).
- [x] (2026-10-31) WPM-T406 **The product owner's decisions of 2026-10-31 are recorded.** *(WPM-D144, WPM-D145, WPM-D149, WPM-D151, WPM-D152)* Spec only: WPM-D144 (the whole jurisdiction profile design, not only its questions 1 to 5), WPM-D145, WPM-D149 and WPM-D151 are confirmed as written; WPM-D152 records the answers (both address forms, a number kept as typed, as ASCII digits and as E.164 where derivable, the country picker with deployer codes); CRM-D16 (one deployer-held HR token for CRM's calls, the overlap check among them) is recorded in [cross-app-bridges.md](cross-app-bridges.md) as the accepted design, no longer an open gap. **Not done:** no code changed; nothing that depends on the decisions is built by this entry (WPM-T379, T380, T382, T384 and T385 follow).
- [x] (2026-10-31) WPM-T407 **The parameter registry and the one resolver.** *(WPM-R214, WPM-D143, WPM-D144)* `rules::jurisdiction`: codes, layers, the chain from the place of work, a registry of five parameters with a combination rule each, `validate` and `resolve` (resolved with its origins, unknown, or a conflict). 14 unit tests, two profiles of a different shape among them, and one holding the spec's registry table equal to the code's. No table or rule uses it yet. See [worldwide.md](worldwide.md).
- [x] (2026-10-31) WPM-T408 **The expense journey's "no amount in the audit" check no longer trips on a hash.** *(WPM-R214; CI run 41182740353)* The least-privilege drill failed `requests::expenses::a_claim_goes_from_draft_to_reimbursed` at its check that the audit trail does not contain `5500` (the claim's amount): the check was a substring test, and the audit JSON's chain hashes and UUIDs hold four hex digits like `5500` by chance. It now looks for the figure as a token of its own (not inside a hash, a UUID or a longer number), in the audit and in the notification check. Not caused by WPM-T406 (spec only); found on its push. **Verified:** the three expense request tests on a throwaway local database, fmt and clippy. **Not done:** the other request tests that test a figure by substring (`engagements.rs` `45000`, `pay_information.rs` `000000`) were not changed; they did not fail.
- [~] WPM-T409 **The statutory settings WPM-T384 did not move.** *(WPM-R214, WPM-D143, WPM-D144, WPM-D153)* **Part done (2026-11-17): the AI Act's date** (see [worldwide.md](worldwide.md), WPM-T409). Still open: `WORKFORCE_PLANNING_MANAGEMENT_PAY_GAP_SEX_CATEGORY` and the pay-gap page's female and male columns (row 36: the equality categories per jurisdiction, a `union` parameter), and the payroll stub with `WORKFORCE_PLANNING_MANAGEMENT_CONTRACTED_DAY_MINUTES` and `WORKFORCE_PLANNING_MANAGEMENT_PAYROLL_MONTH_MINUTES` (D144's statutory deduction schemes, the last step of its order of work). Each stays one value per deployment until then. See [worldwide.md](worldwide.md).

## Phase 26 — statutory pay protections: minimum wage, overtime, workers' compensation, unemployment insurance (WPM-R218–R223 proposed, WPM-D154–D162 confirmed 2026-11-01, WPM-R218 part built; [statutory-pay-protections.md](statutory-pay-protections.md))

- [x] (2026-11-01) WPM-T410 **Spec round: research, assessment and advice.** *(traces to WPM-R218–R223, WPM-D154–D159)* [statutory-pay-protections.md](statutory-pay-protections.md), plan.md
      section T, the register in [regulatory.md](regulatory.md), scope, index, glossary and the human capital gap row. Researched on 2026-11-01 from web search excerpts (not full texts, not
      the primary sources): UK, EU, Germany, US federal and some states, Canada and Australia, with a confidence for each fact and a list of what was not found. **Decisions D154 to D162 were
      drafted by the AI assistant and confirmed by the product owner on 2026-11-01.** No code, migration, parameter or test changed in this task.
      **Update 2026-11-01:** the product owner named the jurisdictions in scope: the United States, the United Kingdom, Germany, Spain, France, Sweden, Denmark, Japan, South Korea, China and India (their order, answered the same day: by population size, India first and Denmark last).
      First-pass research for the other eight is in the topic file's section 5; it adds WPM-D160 ("none by law" is a value; a floor has a basis) and the task WPM-T426.
- [ ] WPM-T411 **Verify every researched figure against its primary source and mark it `read`, for the eleven jurisdictions.** *(WPM-D155)* Needed before any figure ships in an `example` profile; the primary sources are read in their original language (BOE, Légifrance, the Swedish and Danish agencies, MHLW and the prefectural labour bureaux, the Korean Official Gazette, MOHRSS and the provincial notices, the Indian gazette). GOV.UK's
      minimum wage table and HMRC's manual; legislation.gov.uk (National Minimum Wage Regulations 2015, the Employers' Liability Acts, the Employment Rights Act 2025 record rule); the Court's press release
      for C-19/23; the Federal Register notice restoring the 2019 overtime levels; the California Labor Code, Alaska, Nevada and Colorado overtime sources; the IRS FUTA pages; the Government of
      Canada EI notice; the Fair Work Commission decision; Destatis or the Federal Ministry of Labour for Germany. The low-confidence rows of the table in the topic file first.
- [x] (2026-11-05) WPM-T412 **Research what was not found, for the eleven jurisdictions.** *(WPM-R221, WPM-D155)* Output: [injury-and-separation-duties.md](injury-and-separation-duties.md), with sources, how each was read, and the fields WPM-R221 may hold. Injury reporting, schemes, separation duties and unemployment cover in all eleven; US minimum wage and FUTA; RIDDOR; UK holiday pay, the accommodation offset and apprentices; overtime in Germany, Japan, South Korea and India. It corrects the first pass: France's unemployment rate is 4.00 percent, not 4.05; China's 0.5 and 0.5 was a temporary local rate; the UK's 40-year certificate rule is advice; US state separation notices go to the employee; India's Employees' Compensation Act is repealed. **Not done:** every figure is still unverified by a person (WPM-T411). Korean and German statutes were read on mirrors, and many pages through an extraction model. The page's "Not found" section lists what stayed open, including the 2026 FUTA list, final on 10 November. Overtime in Spain and France had no gap and was not redone.
- [x] (2026-11-01) WPM-T413 **Minimum-wage parameters in the registry.** *(WPM-R218, WPM-D144, WPM-D155, WPM-D156, WPM-D160)* Twelve keys in `rules::jurisdiction::REGISTRY` and the spec's table:
      `minimum_wage.{adult_from_age, young_adult_from_age, currency, payments_per_year, near_margin_bp, none_by_law}` and `minimum_wage.hourly_minor.*` and `.monthly_minor.*` for the bands `adult`, `young_adult` and `youth` (floors strictest-min:
      the highest across the layers governs; `none_by_law` is a flag, WPM-D160). The example `GB` profile holds the 2025 and 2026 rates (£12.21 and £12.71 adult, £10.00 and £10.85 for 18 to 20, £7.55 and £8.00 under 18), every row `example`,
      its source saying the GOV.UK table was not read and apprentices are not modelled. **Verified:** the registry and spec-table tests, the neutrality test. **Not done:** every figure is still to be read in its source (WPM-T411).
- [x] (2026-11-01) WPM-T414 **The pure core `rules::minimum_wage`.** *(WPM-R218, WPM-D156, WPM-D160)* Effective pay against an hourly or monthly floor (a monthly floor brought to the period by calendar days, the payments a year and the FTE, in
      integers widened to `i128`); the band from the whole-year age at the period end; the outcomes `below`, `near`, `ok`, `none_by_law` and `unknown` with a reason (`no_floor_configured`, `no_floor_currency`, `currency_mismatch`,
      `no_date_of_birth`, `no_floor_for_band`, `no_hours`, `no_period`, `no_fte`). Fifteen unit tests: the penny at the floor, each band, the near margin, no hours, no floor against none by law, currency, a monthly floor over a year and at half time,
      both bases, the birthday and 29 February, no cut-offs reading no age, and huge values. DB-free and clock-free. `band_for` is exempt in `rules::scoring` with its reason.
- [~] WPM-T415 **The check in the API and the payroll run.** *(WPM-R218, WPM-D156)* **Part done 2026-11-01:** `GET /api/payroll-runs/{pid}/minimum-wage-check`, HR and payroll only (`Privileged`), refused for an organization the caller does not hold, advisory
      (the run is unchanged and can still be approved), `indicative: true` and a note on every answer, counts and unknown reasons, a row per payslip with the band and the outcome and never an age; the audit entry `minimum_wage_checked` holds counts and no
      worker (a read audit in `READ_AUDITS`). The birth date is read from the person service only where the profile has bands, and stored nowhere. OpenAPI path and the UI's types regenerated. A request test over six payslips (above, near, below, no place of work,
      none by law, nothing configured). **Caller test done (2026-11-04):** `tests/enforcement_payroll_checks.rs` (its own binary, under sign-in): no sign-in is 401; someone who is not HR or payroll is 403 on both checks; HR or payroll with no seat in the run's organization is 404 (the run is not said to exist). **Open question for the owner:** the checks are scoped by membership, but the run's own routes (`create`, `get`, `calculate`, `approve`, `pay`, `reopen`, `payslips`) are not, so a token with the HR or payroll attribute reaches any organization's runs there; the personas test in `enforcement.rs` has a service peer creating and calculating a run for an organization it holds no seat in, so this looks deliberate, and it was not changed. **Not done:** keeping the result for the retention a profile sets (a table and a migration). (WPM-T427 is done.)
- [x] WPM-T416 **The minimum-wage screen and its strings.** *(WPM-R218)* A panel beside the payroll run that says the check is indicative; strings in every locale. Built 2026-11-02: the panel on `/payroll/[pid]` (not shown for a draft run) runs the audited read only on a click, shows the server's note, counts per outcome and a row per worker (outcome, reason, band; never an age), and drops a late answer if the run changes. Nine strings (`minWage.*`) in the 13 `-001` locales, AI-written and unreviewed; reasons and bands fall back to their own names where a locale has no words. A client function, a unit test of the path and a Playwright test over a stubbed API (no read on load; no age shown). **Not done:** an accessibility (axe) run and a look at a screenshot of the panel; the server's note is English only.
- [~] WPM-T417 **Overtime parameters and the exempt status.** *(WPM-R219, WPM-D157)* **Done 2026-11-03, except the example profiles and the payslip wording:** four registry parameters (`overtime.bands` as `period:threshold_minutes:multiplier_bp` names or `none`, `overtime.premiums_add`, `overtime.none_by_law`, `overtime.exempt_salary_floor_minor_weekly`), listed in `spec/worldwide.md`; `rules::statutory_overtime::parse_premiums` (a name that does not read is an error, never a skipped band; one unit test) and `Status`; migration `m20261103_000119` adds `positions.overtime_status` (`exempt`, `non_exempt`, `unknown`, default `unknown`); `POST`/`PUT /api/positions` take it (a stray value is 422; an update that leaves it out keeps what was recorded; a change is audited with the new value); a column and a choice on `/positions`, five strings in 13 locales; one request test, one Playwright test. The OpenAPI summaries now say *contractual* overtime for today's derivation. **Not done:** the payslip's own wording in the UI strings and the demo text, and the example profiles. `overtime.{weekly_threshold_minutes, daily_threshold_minutes, double_time_threshold_minutes, multiplier_bp, double_multiplier_bp,
      exempt_salary_floor_minor_weekly}` in the registry; a migration for the post's `overtime_status` (`exempt`, `non_exempt`, `unknown`, default `unknown`); the UI, API docs and payslip line call today's derivation
      *contractual overtime*.
- [~] WPM-T418 **Statutory overtime in the pure core and the payslip.** *(WPM-R219, WPM-D157)* **Advisory check done (2026-11-03):** `GET /api/payroll-runs/{pid}/overtime-check` (HR and payroll; organization in scope) derives each payslip worker's statutory overtime for the run's period from approved time, week by week (`calendar.week_start`, default Monday), with the bands, stacking and none-by-law of the worker's place of work and the status a person recorded on the seat they hold: `derived` (minutes by multiplier and the premium over the base rate), `exempt`, `unknown` (reasons: no place of work, no seat, seats that disagree, status not recorded, unreadable bands), `none_by_law`, `no_limit_configured`, `not_derived` (a monthly band). It changes no payslip; the audit entry holds counts. `weeks`, `derive_period` and `exempt_below_floor` are pure (five more unit tests); one request test. **Payslip done (2026-11-03, WPM-D169, decided by the product owner):** a calculation adds the statutory premium to gross as its own line (`payslips.statutory_overtime_minor`, inside `gross_minor`), derived by the same function as the check; contractual overtime is unchanged; one request assertion set and one unit test. **Screen line done:** the statutory premium column on `/payroll/[pid]`, and a line on `/me/payslips` (WPM-T324). **Not done:** example profiles. **Pure core done (2026-11-03):** `rules/statutory_overtime.rs` (bands per day, week or month with a threshold and a multiplier; overlapping bands take the highest or add, as the rule set says; exempt, unrecorded status and no rules are each said, never zero; the premium on the base hourly rate rounded once; eight unit tests, three mutations caught). **Not done:** the registry parameters and `overtime_status` migration (WPM-T417), the payslip line, the request tests and the example profiles. Weekly, daily and double-time derivation beside `rules::workforce::overtime_minutes`; the payslip line uses the resolved rules;
      example `US` and `US-CA` profiles marked `unverified`; unit and request tests (a 40-hour week, an 8-hour day, a 12-hour day, an exempt post, no rules configured is `no limit configured`). v1 uses the base hourly rate for the
      regular rate and says so.
- [x] WPM-T419 **The exempt salary check.** *(WPM-R219, WPM-D157)* **API done (2026-11-03):** an `exempt` row of the overtime check carries `below_exempt_floor` (true, false, or null where `overtime.exempt_salary_floor_minor_weekly` is not configured), from the pure `exempt_below_floor` (annual salary scaled by FTE over 52 weeks; three unit tests, one request assertion). **UI done (2026-11-03):** `OvertimeCheck.svelte` on the payroll run page, run only on a click; a person who cannot be compared says why in words, an exempt post says "No floor configured" or below/at-or-above the floor; one Playwright test, 23 strings in 13 locales (AI-written, unreviewed). An advisory comparison of an `exempt` post's salary with the resolved weekly floor; never classifies a role from its duties; UI string and test.
- [~] WPM-T420 **Coverage evidence and its expiry reminder.** *(WPM-R220, WPM-D154)* **Screen done (2026-11-03):** `/coverage-evidence` for HR (nav link): the list with each record's standing (ending soon says the days left; no end date is said, never valid), an add form where a private policy must name its insurer and policy reference, and retire; 29 strings in 13 locales (AI-written, unreviewed); two Playwright tests. **API and reminder done (2026-11-03):** `coverage_evidence` (kind, insurer and policy reference, minimum cover with its currency, validity dates, a certificate *reference*; HR only; audited), `GET/POST /api/coverage-evidence` and `POST /api/coverage-evidence/{pid}/retire`, a standing on each record (in force, ending soon, expired, not yet valid, or `no_end_date`, never read as valid) from the pure `rules::coverage_evidence` (three unit tests), and the daily task `coverage_expiry_reminders` (idempotent per record, end date and kind; tells the organization's HR; names the jurisdiction, kind and date and no policy detail; retired records and records with no end date are not reminded); two request tests. **Not done:** a reminder on the person's own page. A record per organization and jurisdiction (kind, insurer and policy reference, minimum cover, valid from and to, certificate
      document reference); the expiry reminder reuses the reminder machinery; HR only; tests.
- [x] (2026-11-05) WPM-T421 **The injury and illness notification record.** *The owner answered yes on 2026-11-05 (question 3).* *(WPM-R221, WPM-D158, WPM-D179)* Built after WPM-T412, whose finding changed the shape: the row proves a report and points to the statutory record, and is never that record. `rules/injury_record.rs` (6 tests); tables `injury_records` and `injury_reports` (migration `m20261105_000131`), with no text column; `GET`+`POST /api/injury-records`, `PUT /api/injury-records/{pid}`, `POST /api/injury-records/{pid}/reports`, `PUT /api/injury-reports/{pid}`, `GET /api/injury-records/rollup`; `/injury-records` for HR in 13 locales (AI-written, unreviewed). One incident owes several reports, and a report stands on the times HR entered, with "no due time" for a law that says "immediately". Any unknown field is refused and a reference takes no spaces, so a description has nowhere to go. A dangerous occurrence may name nobody and hurt nobody. HR, the service and an administrator only, never a manager or payroll; each list read audited with a count. The roll-up is by class for a calendar year, floor 10, HR and payroll; cells go through `rules::suppression`, so none can be worked out from the total. In the subject-access export; erasure clears the worker reference and keeps the row (WPM-D179). **Verified:** `tests/injury_record.rs`, `tests/e2e/injury-records.spec.ts`. **Not done:** no health and safety lead role exists in the reference policy, so WPM-R221's reader is HR alone; the roll-up is not yet in the human capital report (WPM-T425); WPM works out no due time and decides no duty; nothing deletes a row at its keep-until date; the US privacy case, a country's own severity words, the worker's and representative's copies, Korea's confirmation and China's decision date are not held. **Not tested:** no person has compared the classes with any real report.
- [x] (2026-11-05) WPM-T422 **The separation record.** *The owner answered yes on 2026-11-05 (question 4).* *(WPM-R222, WPM-D159)* Built from the leaver record. `rules/separation.rs`; table `separation_records` (migration `m20261105_000130`), keyed to the movement and holding only the final pay date and the pay summary reference; `GET`+`PUT /api/movements/{pid}/separation-record`; `GET /api/separation-records/export?organization=&from=&to=` (CSV, one row per leaver whose last day is in the period, with what is missing; text fields neutralised against spreadsheet formulas); a panel on the movement page and an export form on `/movements`; in the subject-access export; erased with the person; `tests/separation_record.rs`. **Not done:** no filing and no authority's format; the reason list is the leaver list and is not mapped to any country's codes. The gap this entry first recorded, the reason showing on the movement, is closed by WPM-T460.
- [x] (2026-11-05) WPM-T460 **Why someone left is HR's.** *(WPM-R222, WPM-D178)* Before this, `GET /api/movements`, `GET /api/movements/{pid}` and `GET /api/workers/{pid}/movements` gave a leaver's reason and notes to anyone with a seat, which can be a line manager or payroll. Now only the single record carries them, only for a caller who may write the worker's record, audited as `movement_why_read` with no content. Erasure used to leave the reason on the movement after deleting the separation record; it now clears it. **Verified:** `tests/separation_record.rs` reads all three routes as manager, payroll and HR, counts the audit row, and erases the person. Library 1,236; request 216; `enforcement_me` 3; `retention_schedule`, `personal_data_inventory`, `route_coverage`; clippy, svelte-check and lint clean; Playwright 404 passed, 19 skipped. **Not seen by eye:** the movement page as a manager, where the reason is simply absent. **Not done:** resignations are a separate record and already withheld. A person with a seat reading their own movement does not see their reason there, only in the subject-access export.
- [~] WPM-T423 **Employer-side cost lines.** *(WPM-R223, WPM-D159, WPM-D162, WPM-D170)* **Done (2026-11-04); the run page also totals the employer cost per currency (2026-11-04), and a total across runs is not built:** the pure `rules::employer_contribution` (`parse_lines`, `cost_lines`; six unit tests: wage base and year-to-date, half-up rounding, class-keyed rate with no class unresolved, unclassed fallback, unreadable setting refused, negative pay refused); the parameters `employer_contribution.lines` and `employer_contribution.class` (checked when set); `payslips.employer_costs` and `employer_cost_minor` (migration `m20261103_000125`; masked with the amounts); `calculate` costs each worker from their place of work with the year-to-date gross of earlier approved or paid runs; a payslip column in 13 locales (AI-written, unreviewed); one request test (the wage base, the class, no place, nothing configured, and net unchanged) and one Playwright assertion. Original scope: `employer_contribution.<name>.{rate_bp, wage_base_minor}` parameters, a rate that may be keyed by a class the deployer sets (industry, risk tier, activity); cost lines that are not deducted from net; workforce cost includes them; labelled stub;
      invariant tests that net is unchanged.
- [x] (2026-11-17) WPM-T424 **Governance for the new data.** *(WPM-R218, WPM-R221, WPM-R222, WPM-D156, WPM-D158)* The data protection impact assessment, the personal data inventory, the record of processing and the retention
      schedule for the injury record, the separation record, and the date of birth's use for the age band; the equality impact note that the check scores no one.
      **Done:** [the impact assessment](governance/dpia.md) gains R20 (the injury record, health data), R21 (the separation record) and R22 (an age
      from the minimum-wage check), each with the measures in the code and the deployer's action, and its "how are people informed" row names the
      privacy notice and says what it does not cover; [the record of processing](governance/record-of-processing.md) gains rows 21 to 23, the injury
      record marked special category; [the retention schedule](governance/retention-schedule.md) says the three tables are not soft-deleted and not
      swept, that `keep_until` is recorded and nothing acts on it, and what erasure does; [the equality register](equality-impact/register.md) says
      the statutory pay checks score no one, and when one would become a score. The personal data inventory already listed `injury_records` and
      `separation_records` (generated; erasure yes for both), so it is unchanged.
      **Checked against the code:** the migrations (no text column on the injury record; the separation record's four fields), the controllers
      (HR-only reads, each audited with no content; the roll-up's floor; the separation export's audit) and the erasure statements in
      `controllers/privacy.rs`. **Not done:** nothing removes an injury record after `keep_until` (a task if the owner wants it); no data
      protection officer or equality lead has read the entries.
- [x] (2026-11-05) WPM-T425 **Close the human capital gap row.** *(WPM-R147, WPM-R221, WPM-R218)* `rules::human_capital` gains incidents by class and in total, through `rules::suppression`, and `pay_periods_below_minimum_wage`. The check moved into `check_minimum_wage`, shared by its route and the report, with a birth date read at most once per person per request and stored nowhere. An organization with no incident ever recorded shows `unknown`, not zero. Choices for the owner to review: the share counts runs, not people; a legal floor is mapped to no ESRS topic, because it is not the adequate wage ESRS S1 asks about, so "Adequate wages" stays a gap; and the report now reads each person's birth date where a profile has age bands, which WPM-T424's assessment must cover. **Verified:** library 1,247 and request 217 after the last change; `enforcement_pay_gap` and `enforcement_payroll_checks` rerun then; the other 26 binaries passed on the run before it, whose only later change was the shape of one lookup; `tests/requests/human_capital.rs` runs the figures over ten people and eleven runs. `chaos`, `request_log`, `keycloak`, `oidc_entra` and `shared_cache_upstream` were not run. **Not done:** rates per hours worked; a screen, since the report has none; the report's rolling year and `/api/injury-records/rollup`'s calendar year overlap, and two overlapping tables can narrow a withheld cell, which `rules::suppression` says it does not defend against.
- [~] WPM-T426 **"None by law", a floor's basis, and overtime by kind of day.** *(WPM-R218, WPM-R219, WPM-D160)* **Part done 2026-11-01:** the `none_by_law` flag and a floor's basis (hourly or monthly, with the payments a year) are built (WPM-T413, WPM-T414); the overtime half is **part done 2026-11-04**: the rest-day and holiday multipliers are built (`overtime.rest_day_multiplier_bp`, `overtime.holiday_multiplier_bp`, day kinds from the stored holidays and `holidays.weekend_days`, no weekend meaning no rest day); the advisory monthly and annual caps are built too (`overtime.max_monthly_minutes`, `overtime.max_annual_minutes`, flagged `over` in the overtime check, no pay changes); the example profiles for `SE`, `CN`, `ES`, `FR` and `KR` are not. Before WPM-T413: the registry's `none_by_law` state and its source; a `basis` (hourly, daily, monthly) and payments a year for a floor, with
      the conversion in the pure core; overtime as a **sequence of bands** (a period, a threshold, a multiplier: France's 25 then 50 percent, Japan's 60-hour band, a daily band) with the parameters `rest_day_multiplier_bp`, `holiday_multiplier_bp`, `max_monthly_minutes` and an annual cap (Spain's 80 hours), the day kinds taken from the resolved holiday and weekend data (WPM-D149); an organization-layer floor sourced to a
      collective agreement (WPM-D161, confirmed 2026-11-01: one figure with its agreement, clause and validity dates; a warning when past its valid-to date); example profiles for `SE` or `DK` (none by law), `CN` (rest-day and holiday multipliers, a 36-hour monthly cap) and `ES` (a monthly floor in 14 payments), `FR` (banded overtime) and `KR` (premiums that add, a size threshold, and an accident rate by industry class), all `unverified` until WPM-T411 (WPM-D162).
- [x] WPM-T427 **When the age is unknown, still say `below` where pay is under the lowest band's floor.** *(WPM-R218, WPM-D156)* The date of birth is not a column yet (WPM-T319) and is read from the person service, so in a deployment with none, a profile with age bands (the `GB`
      example) answers `no_date_of_birth` for every worker. The pay is `below` for certain when it is under the lowest configured floor whatever the band: say so, and keep `unknown` only where it could be either. Pure-core change and tests.

## Phase 27 — Individual goals tied to reviews (confirmed and built, 2026-11-05)

Spec: [individual-goals.md](individual-goals.md). Decisions WPM-D163 to WPM-D166 are proposals until the product owner confirms them.

- [x] (2026-11-05) WPM-T428 **Goals, pure core.** *(WPM-R224, WPM-D163)* Validity (title, period, measures), status moves, check-ins, the snapshot a review keeps; no score is computed. **Done (2026-11-05).** `rules::individual_goals`, 12 tests; no score, percentage or rank exists.
- [x] (2026-11-05) WPM-T429 **Tables, migration and rights.** *(WPM-R224, WPM-R226)* `goals`, `goal_measures`, `goal_check_ins`; wired into the subject-access export and erasure. **Done (2026-11-05).** `worker_goals` rather than `goals`, which is taken, and `review_goal_outcomes`; export and erasure tested.
- [x] (2026-11-05) WPM-T430 **Goals API.** *(WPM-R224, WPM-D164)* Propose, agree, update, check in, withdraw; ABAC-masked reads, audited; organization-scoped; OpenAPI. **Done (2026-11-05).** Writes under `/api/me`, resolved from the token; HR reads and does not agree; payroll is refused; each read audited with the pid and no content. **Verified:** two scenarios in `tests/individual_goals.rs` on PostgreSQL 18 under the reference policy.
- [x] (2026-11-05) WPM-T431 **The review tie-in.** *(WPM-R225, WPM-D165)* A PADR's objectives are goals; a performance review lists the goals of its period with outcomes; a signed review keeps a snapshot. **Performance reviews (2026-11-05):** a review lists the goals of its cycle's period, the reviewer and the reviewee each record an outcome, and sharing the review freezes a snapshot that later edits do not reach. **The PADR (2026-11-05):** its objectives are the person's goals overlapping its period, without withdrawn ones (`is_objective`); the first signature freezes them on that version; a goal added later is not an objective of that version, and a correction lists them afresh until it is signed. An objective is added from the PADR's page through the same goal form, with the period filled in. **Verified:** `tests/individual_goals.rs` and `tests/padr.rs` on PostgreSQL 18 under the reference policy.
- [x] (2026-11-05) WPM-T458 **The goals screens.** *(WPM-R224, WPM-D166, WPM-D177)* One `GoalForm` for proposing, a manager proposing for someone below them, a PADR's objective and changing a proposal. It sets a skill, a step on the person's plan and `aligns_to`. A goal shows the skill's name, the plan step's skill and the reference as text, never a link. `/api/me/team-goals` now lists everyone below the reader, with or without a goal. The server checks that a skill is in the catalogue and a plan item is on this person's plan. A change by the party who did not propose makes them the proposer (WPM-D177), because otherwise a manager could rewrite a person's goal and agree it alone. **Not done:** a form with more than one measure; a change keeps the measures it does not show.
- [x] (2026-11-05) WPM-T459 **Telling the other person.** *(WPM-R232, WPM-D23)* Notification kinds `goal_waiting`, `padr_opened` and `padr_to_sign`. The pure `waiting_on` chooses who: the direct manager or the person, and nobody when there is no manager, which `/me/goals` then says. The words of a goal go in no notification. `WaitingForYou` on `/me` lists these unread, each linked to where it is done, because a person's notifications otherwise show only on the worker page, and `/me/goals` counts what waits for the reader. **Not done:** a manager further up the chain is not told; no email or push; the notification's `body` on the worker page is English, as for every other kind, though the `/me` panel is translated.
- [x] (2026-11-05) WPM-T432 **Screens and strings.** *(WPM-R224, WPM-R225)* The person's goals, the manager's view by name, the review's goals panel; strings in every locale. **Done (2026-11-05).** `/me/goals` with the team by name, the review's goals on the worker page. **Verified:** 6 Playwright tests and axe on `/me/goals`. 48 strings in 13 locales, AI-written, unreviewed. **Not done:** a manager's proposal form, and setting a skill, plan item or alignment.
- [x] (2026-11-05) WPM-T433 **HR roll-up and guards.** *(WPM-R226, WPM-D163)* Counts by status and department with the floor; the scoring guard test covers every new function. **Done (2026-11-05).** `GET /api/goals/rollup` with a floor of five people, shown on `/development`; the scoring guard passes with no new entry. **Verified:** two scenarios in `tests/individual_goals.rs` on PostgreSQL 18 under the reference policy.

## Local-first CI/CD ([local-ci-cd.md](local-ci-cd.md)), proposed 2026-11-04

Why: the owner finds GitHub-hosted CI unreliable and costly. The assessment, the options table and the risks are in [local-ci-cd.md](local-ci-cd.md); every decision is the owner's (WPM-D171). Order matters: each task pays for the next.

- [ ] WPM-T436 **Measure first.** Time every CI job's commands on this machine, cold and warm, and tabulate them against the durations in the hosted run history, with the number of runs that were down, queued or failed for reasons other than the code. This is the evidence for WPM-D171. (S)
- [ ] WPM-T437 **One entry point.** `scripts/ci-check.sh <stage>` (the CRM pattern), one stage per current job; `ci.yml` steps become calls to it; a test fails if a workflow `run:` step is not such a call or a documented exception. (M)
- [ ] WPM-T438 **A local helper for the service containers.** Start and stop PostgreSQL 18, Redis and Keycloak with the pinned digests under colima or docker, for the database, OIDC, Keycloak, drill and roles stages; `--platform linux/amd64` for the parity-sensitive ones. (M)
- [ ] WPM-T439 **A pre-push gate** (fmt, clippy, lib tests, the doc scripts) installed by `scripts/install-hooks.sh`, skippable by an explicit variable that is recorded. (S)
- [ ] WPM-T440 **Parallel database suites.** A throwaway database per test binary, the binaries run concurrently, each with its own flags; compare wall time with the serial run before and after. (M)
- [ ] WPM-T441 **Attestation.** `scripts/ci-check.sh all` writes `refs/notes/ci` and posts a `local-ci` commit status to each remote that accepts one (GitHub, GitLab, Codeberg), from a clean tree only, with a status-only token. Branch protection requires it. (M)
- [ ] WPM-T442 **Narrow the hosted workflow** to `workflow_dispatch`, tags and a weekly clean-room run; keep `release.yml` as the manual fallback. Needs WPM-T437 and WPM-T441. (S)
- [ ] WPM-T443 **Nightly and weekly local jobs** by `launchd` (gitleaks over history, `cargo deny` advisories, the chaos and mutation runs, ZAP), writing a last-run page. (M)
- [ ] WPM-T444 **Pilot Dagger** on the `api · fmt, clippy, unit tests` and database stages only, timed against plain cargo; adopt only if it is not slower and removes duplication. (M, optional)
- [ ] WPM-T445 **A self-managed GitLab runner** (shell executor) on this machine for the GitLab mirror, as a second opinion. Optional; decide after WPM-T436. (S, optional)

## Learning, upskilling and economic viability ([learning-economics.md](learning-economics.md)), confirmed 2026-11-05

- [x] (2026-11-05) WPM-T446 **A course fee.** *(WPM-R227, WPM-D172)* `skill_courses.fee_minor` and `fee_currency` (both or neither; fee at least 0, currency a known code); no fee is unknown. Catalogue editor field in 13 locales. **Done (2026-11-05).** `PUT /api/skill-courses/{pid}/fee` as well as a fee when a course is added; shown on the catalogue. **Verified:** 33 pure tests, three scenarios in `tests/learning_economics.rs` on PostgreSQL 18 under the reference policy, and Playwright with a stubbed API.
- [x] (2026-11-05) WPM-T447 **The pure core `rules::training_economics`.** *(WPM-R227 to WPM-R230, WPM-D172, WPM-D174)* Plan cost (fees per currency, the courses with no fee counted), the hours cost at a loaded hourly rate, the train-or-hire comparison with every input echoed, and NPV and payback by the shared definitions. Clock-free, DB-free, tests for unknown inputs, rounding, mixed currencies. **Done (2026-11-05).** 33 tests, including the project portfolio's worked examples. No longest accepted payback, so no `too_slow`.
- [x] (2026-11-05) WPM-T448 **A plan's cost.** *(WPM-R227, WPM-R228)* `GET /api/development-plans/{pid}/cost`: fees, hours cost, unresolved parts, per currency. HR and the plan's owner only; the access table, the registry of routes and the personal data inventory updated. UI on the plan page. **Done (2026-11-05).** A masked reader gets `pay_withheld`; a line manager and payroll are refused. **Verified:** 33 pure tests, three scenarios in `tests/learning_economics.rs` on PostgreSQL 18 under the reference policy, and Playwright with a stubbed API.
- [x] (2026-11-05) WPM-T449 **Train or hire.** *(WPM-R229)* Parameters `learning.ramp_up_days` and `recruitment.cost_minor` in the jurisdiction registry (by place of work); `GET /api/positions/{pid}/train-or-hire?candidate=` returning both totals and every input. Advisory. **Done (2026-11-05).** Also `recruitment.currency` and `recruitment.ramp_up_days`, and `learning.on_cost_bp` and `learning.full_time_annual_hours` for the rate. Under the reference policy HR's read is masked, so HR gets `unknown` with no totals; see the file for why. **Verified:** 33 pure tests, three scenarios in `tests/learning_economics.rs` on PostgreSQL 18 under the reference policy, and Playwright with a stubbed API.
- [x] (2026-11-05) WPM-T450 **A stated benefit and its viability.** *(WPM-R230, WPM-D173)* `development_plan_benefits` (plan, year, amount, currency, source, stated by, date); `GET /api/development-plans/{pid}/viability` at the organization's discount rate. No benefit gives `unmeasured`. **Done (2026-11-05).** Stated by HR or by the worker through `/api/me`; one a year per plan; in the subject-access export and erased. Parameter `learning.discount_rate_bp`. **Verified:** 33 pure tests, three scenarios in `tests/learning_economics.rs` on PostgreSQL 18 under the reference policy, and Playwright with a stubbed API. **Corrected (2026-11-05):** the route `DELETE /api/development-plan-benefits/{pid}` was described as HR's, and no test called it. The reference policy gives HR no delete, so HR is refused with a 403. It is an administrator's route, the person removes their own under `/api/me`, and `tests/learning_economics.rs` now pins all three. `route_coverage` had been failing on it since this task, which the task's verification did not run.
- [x] (2026-11-05) WPM-T451 **Learning spend against a budget.** *(WPM-R227)* A learning budget per department and year and the recorded fees against it, per currency, over the recorded spend only (no actuals are invented). **Done (2026-11-05).** `learning_budgets`, at the current catalogue fee and the person's current department; no historic fee is kept. Read by HR and payroll. **Verified:** 33 pure tests, three scenarios in `tests/learning_economics.rs` on PostgreSQL 18 under the reference policy, and Playwright with a stubbed API.
- [ ] WPM-T452 **Bridge to the project portfolio.** *(WPM-R230)* A plan's cost and viability offered to the project portfolio service as an investment line for a project that needs the capability; the portfolio's `UE-` tasks consume it. Owner decision on the contract first. (M, blocked)
- [x] (2026-11-05) WPM-T453 **Screens.** The cost, train-or-hire and viability on the plan and seat pages, in 13 locales (AI-written, unreviewed), with Playwright and axe. **Done (2026-11-05).** `/me/development` (new), a panel on `/positions` and on `/learning`, the fee on the catalogue. **Verified:** 5 Playwright tests and axe on `/me/development`; 330 vitest; svelte-check clean. 79 strings in 13 locales, AI-written, unreviewed. `/me/development` looked at in a screenshot at 390 wide. **Not checked:** the `/positions` and `/learning` panels were not looked at by eye; amounts are typed in minor units; no person has reviewed the strings.

## The path to production ([github-pages-site.md](github-pages-site.md), WPM-R246, WPM-D194), 2026-11-13

- [x] (2026-11-13) WPM-T488 **The path to production, with a readiness slider on every item.** *(WPM-R246, WPM-D194)* Builds on WPM-T454.
      `locales/<locale>/path-to-production/index.md` in all 21 locales (en-001, en-gb, en-gb-oxendict and en-us respelled; cy-gb, zh-cn,
      ar-001, hi-in, de-001, es-001, fr-001, pt-001, id-001, ru-001, bn-001 and ur-001 AI-written, with cy-001, zh-001, hi-001, de-de and es-es
      copies; the build fails if a locale has none), with a `README.md` symlink and one `.locale-peer-id`. It says what production use means,
      the case it is measured against and the three kinds of evidence, then 18 items in three groups (the software; checks by people other than the
      author; the deployer's part), each with the author's estimate as of 2026-11-13, what it rests on and what remains, drawn from the readiness
      assessment and the task entries it cites. The site renders `- **NN%** **Name.** …` lists as cards with a Lily `Slider` (0 to 100, step 5) at the
      estimate, an `aria-valuetext` and an `<output>` in the page's locale, and the author's value beside the reader's once moved (`#lib/ReadinessList.svelte`,
      `renderSegments` in `#lib/server/content.ts`); the build fails on an estimate above 100 or an item without a name. Route, sitemap, search, the
      language picker's alternates and the pages picker entry; four catalogue strings in the five catalogues. Reworded to "not yet ready for production
      use" with a link to the page: the 11 locale homes, `AGENTS.md`, `README.md`, `index.md`, `spec/index.md`, `regulatory.md`, `deployment.md`,
      `readiness-assessment.md`, `governance/threat-model.md`, `locales-x-for-roles/index.md`, both subprojects' README and AGENTS, the 11 comparison
      pages, the DTAC notes, `llms.json` and `scripts/llms.py` (so `llms.txt`).
      **Verified:** `svelte-check` 0 errors and 0 warnings; the build prerenders the page in all 11 locales with 18 sliders each; the svelte autofixer on the
      two new components (it reports only the `{@html}` of build-time, escaped Markdown, as in `Doc.svelte`); Playwright on `PW_PORT=4197`, 377 passed of 381:
      every new page passes axe in light and dark, `/ar-001/path-to-production/` fits 390 px and passes axe, each page's sliders equal the Markdown's
      estimates and are named, a keyboard move shows the reader's value beside the author's, storage is unchanged and a reload restores 75%, and each
      home's notice links to its own page. After the other 10 locales (2026-11-13): every locale's page passes axe in light and dark, `/ur-001/path-to-production/`
      fits 390 px, the sitemap counts 317 addresses, 71 related tests pass, and each translation has the English page's headings, 18 estimates with
      the same values, links and date (checked by script); on a locale without a catalogue the English note carries its own `lang` and `dir`.
      **The 4 failures are not this task's:** the brief count (233, not 231: two untracked `en-001` briefs in the working
      tree) and three tests broken by uncommitted edits made before it (the `en-001` home's "Suitable for production use" row, the CEO brief's
      2026-10-11 date, the header's Home link). **Not done:** the application's own `home.demoNotice` (13 locales) is unchanged (WPM-D194); historical
      records (`CHANGELOG.md`, `NEWS.md`, `tasks.md`, `docs/audits/index.md`) keep their wording; the translations are not reviewed (WPM-T155); no screen
      reader was used; the estimates are one author's judgement.

## Lessons from a Rust rewrite ([lessons/integration-hub-rewrite-it-in-rust/index.md](lessons/integration-hub-rewrite-it-in-rust/index.md)), proposed 2026-11-16

- [x] (2026-11-17) WPM-T508 **A time limit on every CI job.** Set `timeout-minutes` on every job in `ci.yml` and `release.yml`, about twice
  its slowest recent run, and add a check to `check-actions-pinned.py` (or a sibling) that fails on a job without one. (S)
  *The owner said next on 2026-11-17, after the four tasks that change no behaviour were offered; read as confirming this one.*
  Done: every job has `timeout-minutes`, about twice the slowest of three green runs on 2026-11-16 and 2026-11-17 and at least
  10: `api-db` 40 (17 to 19 minutes), `api-roles` 20 (up to 10), `docs`, `api-lint`, `ui`, `site` and `zap` 15 (up to 6), the
  rest 10 (4 or under); `release` 25 (its last two green runs took 9 and 12 minutes). `scripts/check-job-timeouts.py`, a sibling of the
  pinning check, fails on a job with neither `timeout-minutes` nor a job-level `uses`; CI's `docs` job runs it. **Verified:** the
  check passes on both workflows and fails, naming the job, with the release job's limit taken out. **Not checked:** CI; a limit
  that is too tight shows only as a cancelled job on a slow runner.
- [ ] WPM-T509 **The configuration checked whole at start** (WPM-R248, WPM-D199). Replace the first-error returns in
  `app.rs` with a pass that collects every problem and prints them one per line before a port opens. A `Secret` type
  renders as `<redacted>`, and a test checks it. Parsers take values, not variable names, so the tests leave the process
  environment alone. (M)
- [ ] WPM-T510 **No setting read during a request** (WPM-R248). Move `WORKFORCE_PLANNING_MANAGEMENT_PADR_FIRST_AFTER_MONTHS`
  (`controllers/padr.rs`), `WORKFORCE_PLANNING_MANAGEMENT_LEARNING_DUE_SOON_DAYS` (`controllers/mandatory_learning.rs`) and the bridge base URLs
  (`clients.rs`) into the configuration read at start, and add a test that fails if `std::env::var` appears outside the
  configuration module. Needs WPM-T509. (S)
- [ ] WPM-T511 **A planted marker never leaks.** For each module that can put text from a request or a record into an
  error, a log or a webhook, a test sends a distinctive marker through every failure path and asserts it is in neither
  the response nor the captured log. While doing so, scope each database assertion to the run's own keys, with a row
  count. (M)
- [x] (2026-11-17) WPM-T512 **List the requirements no test cites** (WPM-R251). `scripts/trace.py` reads the WPM-R ids marked built and
  the citations in `tests/`, `src/**/tests` and the UI's tests, and prints those with none. Report only, so the first run
  shows the size of the gap. (M)
  *The owner said next on 2026-11-17; read as confirming this one, with WPM-T508 and WPM-T520.* Done: `scripts/trace.py`
  (`--json` for the same as JSON), report only, always exit 0. **What "built" means here:** no requirement carries a mark
  of its own, so a requirement is built when a task marked done cites it anywhere in its entry; a requirement is one with a
  `## WPM-R<n>` heading or a `- **WPM-R<n>` item anywhere in `spec/`. A test cites it when its id is in the service's,
  the matcher's, the UI's or the site's test files, or in a service or matcher source file after its first `#[cfg(test)]`;
  a range such as `WPM-R1–R3` cites each id in it. **The first run:** 250 requirements defined, 231 built, 120 of them
  cited by a test and **111 cited by none** (WPM-R251 among them, built by this entry); every id a done task cites is defined, and the numbers with no definition
  (R18, R19, R71) are ones never used or withdrawn. A citation is a name, not a check, so the count is where the trace is
  missing, not how well anything is tested. **Not done:** failing CI on a gap (WPM-T513, which needs these 111 sorted into
  tests to write and exceptions to allow), and the count in `status.py` (also WPM-T513).
- [ ] WPM-T513 **The trace in CI.** Fail on a built requirement with no citing test, with a short allowlist for each
  exception and its reason; `status.py` reports the traced count beside the test counts. Needs WPM-T512 and the gaps it
  finds. (S)
- [ ] WPM-T514 **Property fuzzing** (WPM-D200). A `fuzz/` crate outside the workspace, on nightly, with one target for
  each of: the matcher's normalisers, the CSV and ESCO import, the cursor decoder, the ABAC policy reader and the
  configuration readers. Each asserts properties only. Crash inputs are kept as seeds, CI replays the seeds on stable
  through a test, and a scheduled job fuzzes for a fixed time. (M)
- [ ] WPM-T515 **Golden files for what WPM sends.** Committed examples of the payroll exports, SCIM payloads, webhook
  bodies and the worked statutory examples, compared in canonical form. The spec says a golden file changes only with a
  decision or a spec change. (M)
- [ ] WPM-T516 **Three outcomes, and a given-up state** (WPM-R249, WPM-D197). Webhook and SCIM deliveries classify each
  answer as accepted, rejected or deferred. A rejected delivery is not retried, and a deferred one that runs out of retries
  is marked given up. The webhook admin screen lists given-up deliveries with the reason, the last answer and the attempt
  count, never the payload. (M)
- [ ] WPM-T517 **Replay a chosen batch** (WPM-R250, WPM-D198). An administrator selects given-up deliveries and replays
  them. Each keeps its event id and gains a replay id; the replay is audited and safe to run again; no payload is logged.
  Needs WPM-T516. (M)
- [ ] WPM-T518 **A catalogue of metric and log-event names** (WPM-R252). List every metric and event, with its labels, in
  [rust-tracing-stack.md](rust-tracing-stack.md). A test asserts the emitted names match the list exactly, and that no
  label value comes from a person's data. Flag any listed metric that nothing emits. (M)
- [x] (2026-11-17) WPM-T519 **A register of deliberate departures.** One table of where WPM departs on purpose from a statute, a
  standard (SCIM, ESCO, SFIA) or a sibling app's contract: what the rule says, what WPM does, why, where it is specified,
  and an empty "confirmed by, date, decision" column for the accountable person. (S)
  *The owner said next on 2026-11-17; read as confirming this one, with WPM-T508, WPM-T512 and WPM-T520.* Done:
  [deliberate-departures.md](deliberate-departures.md), three tables (20 statutes and regulations, 10 standards, 6 sibling
  contracts) and 8 items to confirm, which the files do not plainly frame as chosen. Found by a search agent over `spec/`, then
  25 of its quotations checked against the files (all there, some across a line break) and every cited WPM-R and WPM-D
  checked for a definition; one wrong id (WPM-D178 on the separation documents) was taken out. The "Where" column names files and
  ids, not line numbers, which move. **Not done:** no row is confirmed, and none is reviewed against the law or a standard's
  own text; a departure the specification does not write down is not here.
- [x] (2026-11-17) WPM-T520 **The MSRV read from its declaration.** CI reads `rust-version` from each `Cargo.toml` and checks with that
  toolchain, instead of writing `1.98` by hand. (S)
  *The owner said next on 2026-11-17; read as confirming this one, with WPM-T508.* Done: the `msrv` job reads `rust-version`
  from the matcher's and `entity-ref`'s `Cargo.toml`, fails if either has none, installs those toolchains and checks each crate
  with its own (the values reach the commands through `env`, not into the script). Both say 1.98 today. **Not covered:** the
  service's own `rust-version` (1.99), as before: the service builds on the pinned 1.100 (`rust-toolchain.toml`) and the job
  never checked it. **Verified:** the same `sed` reads 1.98 from both files; `cargo +1.98 check` passes for both crates; zizmor
  finds nothing; the YAML parses. **Not checked:** CI.
- [ ] WPM-T521 **An upgrade and rollback runbook in the hub's shape.** It starts from the property that must hold throughout
  (a rollback needs no data migration, or the step is a migration and says so). Then: the steps in order of least costly
  failure, real commands, "roll back rather than debug forward", and a "before you call it done" checklist. Built from
  [operations/runbook.md](operations/runbook.md) and the restore drill. (S)


## The website's privacy notice ([github-pages-site.md](github-pages-site.md), WPM-R253, WPM-D201), 2026-11-16

- [x] (2026-11-16) WPM-T522 **The site keeps a theme in a cookie and in `localStorage`, only when chosen, and says so in a privacy
      notice.** *(WPM-R253, WPM-D201)* The site's `@lilydesignsystem/svelte-picker-bar` 0.6.0 → 0.7.0, which brings
      `svelte-theme-picker` 0.4.0 (both excluded from the minimum release age in `pnpm-workspace.yaml`, published 2026-11-16).
      `themeProps` gains `cookieName: "wpm-theme"` beside `storageKey: "mxi.wpm.theme"`. The text size is read and written by the
      site (`keptTextSize`, `keepTextSize` in `src/routes/+layout.svelte`), because `TextSizePicker` 0.3.2 writes its key on first
      load. New `docs/website-privacy-notice.md` (moved by WPM-T523 to [`locales/en-001/privacy/index.md`](../locales/en-001/privacy/index.md)) at `/privacy/` (`DOC_PAGES`, the document
      copy, `nav.privacy` in the five catalogues), linked from every footer and listed by the pages picker; `index.md`, the site's
      README and `llms.json` list it. Six new tests in `tests/e2e/site.spec.ts`: a first visit keeps nothing; a chosen theme is in
      `localStorage` and in a `Path=/`, `SameSite=Lax`, cookie lasting about 400 calendar days; the cookie alone and `localStorage` alone each bring
      it back; a cookie naming no theme loads no stylesheet; a chosen text size is kept, comes back, and an unknown one falls back to
      normal; every key the browser holds after choosing (including SvelteKit's `sveltekit:` session keys) is named in the notice,
      and the footer links to it on an English, a Welsh and an Arabic page.
      **Verified:** `svelte-check` 0 errors and 0 warnings; the build prerenders `/privacy/`; Playwright on `PW_PORT=4196` with
      `CI=true`, 431 passed (412 before, the six new tests and the new page's own checks from `DOC_PAGES`, among them axe in light
      and dark); the document copy, links, days, llms, status and rumdl checks pass.
      **Not done:** the WPM UI is unchanged: it still uses picker bar 0.6.0, so its theme and text size are written on a first
      visit, and its privacy notice is the deployer's (assessment checklist 3.10). The `Secure` attribute is set by the picker on
      HTTPS and was not checked (the tests run over HTTP). No lawyer has read the notice's reading of the cookie rules. The footer
      link's label is AI-translated in Welsh, Mandarin, Arabic and Hindi.
- [x] (2026-11-17) WPM-T523 **The privacy notice in every locale, covering the application, and the app's footer links to it.**
      *(WPM-R253, WPM-D201)* Builds on WPM-T522. The notice moves from `docs/website-privacy-notice.md` (`/privacy/`) to
      [`locales/<locale>/privacy/index.md`](../locales/en-001/privacy/index.md) at `/<locale>/privacy/`, in all 21 locales with a
      `README.md` symlink and one `.locale-peer-id`, and now has a second table for the application: `mxi.wpm.theme`,
      `mxi.wpm.text-size`, `mxi.wpm.locale`, the `wpm-locale` cookie (365 calendar days), the sign-in cookie `__Host-mxi_session`
      (`mxi_session` on local HTTP), `sveltia-cms.prefs` on `/admin`, SvelteKit's session keys, and the two pre-rename keys it
      moves. It says the application keeps the theme and text size before the reader chooses. en-gb respelled; en-gb-oxendict
      and en-us as en-001; ar-001, bn-001, cy-gb, de-001, es-001, fr-001, hi-in, id-001, pt-001, ru-001, ur-001 and zh-cn
      AI-written, with cy-001, de-de, es-es, hi-001 and zh-001 copies; each says the checklist it links is in English, as the
      path to production does. The site: a `[locale=locale]/privacy` route, the document copy (`privacies`, the build fails if
      a locale has none), sitemap, search, the language picker's alternates, the pages picker, and the footer link to the
      page's locale (English on the English documents). The UI: a footer on every page with `footer.privacyNotice` (13 base
      catalogues; `REVIEW.md` notes it), `privacyNoticeUrl` in `src/lib/help.ts`, and the CMS config regenerated.
      **Verified:** the site's `svelte-check` 0 errors and 0 warnings and Playwright (`CI=true`, `PW_PORT=4196`) 473 passed,
      among them axe in light and dark on every locale's notice, a test that every translation has the English notice's
      headings, list items, table rows, links and backticked names, the language picker opening the Welsh notice, and the
      footer link from English, Welsh, Arabic and Urdu pages; the UI's `svelte-check` 0 errors, lint clean, vitest 362 passed
      (a new test fails if an app locale has no notice on the website or a storage key or cookie name in the app's code is
      missing from the notice) and Playwright (`PW_PORT=4199`) 521 passed and 19 skipped, among them the footer link's text
      and address in English, Welsh, Arabic and German (`de-de`) and the axe sweep with the footer on every page; the docs
      checks pass.
      **Not done:** the translations are not reviewed (WPM-T155), and the Bengali notice keeps ASCII digits where its path to
      production uses Bengali ones; the application's pickers are unchanged (still picker bar 0.6.0, so they keep the theme
      and text size on a first visit); the footer link opens the project's website, so a deployment with its own notice must
      change `privacyNoticeUrl`; no lawyer has read the notice.
      **Formal Chinese (2026-11-17, at the owner's request):** the Chinese notice (zh-cn, zh-001), the site's `zh-001` catalogue
      and the two UI strings that said 你 now say 您, the formal "you" the rest of the UI already used (141 times); 你们的协议
      became 贵组织的协议. Verified: no 你 is left in any Chinese text; UI vitest 362 passed; the site's catalogue and privacy
      tests, 59, passed.

## Follow-ups left open on 2026-11-17 (proposed; the owner's to confirm)

Each comes out of the work of WPM-T525 to WPM-T539, where the task entry says what was not done.

- [x] (2026-11-19) WPM-T540 **Remove the stale `RUSTSEC-2024-0449` entry from `deny.toml`.** `unsafe-libyaml` is absent from
      the locked dependency graph (`cargo tree -i unsafe-libyaml` finds no package), so its accepted-advisory entry is gone. The
      advisory will fail `cargo deny check` if a dependency brings it back. **Verified:** advisories, bans, licences and sources
      pass `cargo deny check`.
- [x] (2026-11-19) WPM-T541 **Use cargo-mutants' default test profile.** The dormant `[profile.mutants]` in both crates was
      never selected. A controlled matcher run tested the same seven mutants serially and in place against isolated targets: the
      default profile took 37.65 s cold and 15.05 s warm; selecting the non-incremental profile took 43.78 s cold and 15.91 s warm.
      All seven mutants were caught in every run. The slower unused profiles are removed, and each mutation config records the
      deliberate default.
- [x] (2026-11-19) WPM-T542 **Publish the site.** The current site subtree was pushed to the exported repository at
      `91a18e0d`; GitHub's “Deploy to GitHub Pages” workflow 44575244710 passed. The live `/.well-known/security.txt` lists the
      email and GitHub private-advisory form from WPM-T537. **Verified before publishing:** the document copy was current,
      `svelte-check` found 0 errors and 0 warnings, the static build wrote 360 HTML pages, and all 474 Playwright and axe tests
      passed. **Not checked:** browsers other than Chromium or a live-site axe run.
- [x] (2026-11-19) WPM-T543 **Tests for the least-covered files** (WPM-T539). The scheduler's due selection, finite CLI and
      child-start failure paths; the demo seed's documented synthetic shape and non-demo refusal; PASETO key parsing and a live
      periodic refresh; environment-variable compatibility; and production, demo and development start-up configuration now have
      direct tests. Clean full-suite coverage moved `scheduler.rs` 25.5% -> 67.21% (41/61), `tasks/seed.rs` 34.0% -> 68.00%
      (34/50), `auth/paseto.rs` 64.9% -> 72.62% (61/84), `compat.rs` 65.2% -> 83.33% (40/48), and `app.rs` 78.8% -> 82.86%
      (324/391). The run also exposed that the WPM-T552 response guard rejected a safe typed `{status, value}` money result;
      response wrappers now accept a safe value and still reject an unsafe nested integer, while writes remain scalar-only.
- [x] (2026-11-19) WPM-T544 **A coverage floor for the whole service.** CI now runs the default service's unit and
      database-backed suites serially on PostgreSQL 18 and Redis 8, with a 300-second per-test timeout for the chaos suite, and
      fails below **95%**. A clean local run passed at **95.71%** (35,770/37,374). The mutually exclusive Keycloak feature is a
      separate reported-only unit run: 27.92% overall (10,496/37,595), because request suites are excluded, and 60.48% (101/167)
      in `src/auth/keycloak.rs`. **Not checked:** the changed coverage job on GitHub Actions.
- [ ] WPM-T545 **A full mutation run of the domain crate.** 6,108 mutants (`cargo mutants --package
      workforce-planning-management-domain` in the service), which take hours; CI only samples changed lines. Kill or justify
      each survivor, as WPM-T526 did for the matcher and `security.rs`. Best on an idle machine or a scheduled job. (L)
      **Work in progress, 2026-11-20:** focused boundary and malformed-input tests now kill the survivors observed in the first
      partial run; cost-centre traversal is structurally bounded, and stored-gzip reads verify the block complement and size.
      A clean domain run passed 1,148 tests. The authoritative run used the default test profile with the ambient `kache`
      wrapper and test runner unset; it was stopped at the owner's requested handoff after classifying 1,377 mutants: 1,284
      caught, 75 unviable, 18 surviving and no timeouts. The surviving list is retained in
      `/private/tmp/wpm-t545-valid/mutants.out/missed.txt` on the machine; add focused tests or a narrow equivalence exclusion for
      each, then run all 6,108 to completion before checking this task.
- [ ] WPM-T546 **Benchmark figures from a quiet machine** (WPM-T527, WPM-T538): rerun `--bench rules` (in the domain crate) and
      `--bench requests` with nothing else running, replace the figures in `BENCHMARKS.md` that were taken under a load of 16 to
      36, and add 200,000. (S) **Work in progress, 2026-11-20:** both benchmark harnesses now include 200,000; no figures were
      recorded because the mutation run left the machine under heavy load. Run both harnesses when idle and update
      `BENCHMARKS.md` before checking this task.
- [ ] WPM-T547 **Find why `audit_export::the_department_query_keeps_to_the_department_and_the_time` failed once.** An empty
      answer in one long serial run of the request suite (WPM-T529); it passed in the roles drill's rerun and three times alone.
      Suspect the one-minute `since` window or the 2,000-row cap under load. (S) **Work in progress, 2026-11-20:** the cause is
      the cap: the query selected the newest 2,000 rows across every department and only then filtered in memory, so unrelated
      traffic could hide an in-window result. The query now filters the snapshot department in SQL before its 200-row response
      cap, and the regression inserts 2,001 newer unrelated rows. SQLx generated offline metadata for the corrected query on
      2026-11-20, but the owner stopped the preparation during its final `cargo check`; a subsequent focused database-backed
      regression was also stopped before it produced a result. A complete regression run and `cargo sqlx prepare --check`
      remain before checking this task.
      **Evidence, 2026-11-20 (during WPM-T598):** in a fresh local database container the test failed every time, alone and in
      the full suite, and the container's clock read 11:57 UTC while the host read 13:35 UTC. The test takes `since` from the
      host clock and the rows' `created_at` from the database's, so a database clock more than a minute behind makes every row
      look older than the window. That is an environmental cause of the same symptom. The Podman machine's clock was not
      changed. Comparing the window with the database's own `now()` would remove the dependence on the two clocks agreeing.
- [ ] WPM-T548 **Try the `ring` JWT provider's other algorithms against a real issuer** (WPM-T536): `PS256`–`PS512`, `ES384` and
      `EdDSA`; Keycloak's keys are `RS256`, and only `ES256` is checked by a unit test. (S)
- [ ] WPM-T549 **Take out the chrono acceptance when `expect-json` drops chrono** (WPM-T535): watch `axum-test` and
      `expect-json`; then remove `RUSTSEC-2026-0543` from `deny.toml`. (S)

## Worldwide production readiness review (2026-11-19)

- [x] WPM-T550 (2026-11-19) **Reject misplaced digit grouping before a form submits.**
      *(WPM-R214, WPM-D204, [worldwide](worldwide.md))* With the original
      parser, the regression returned 125,000 cents for German `12.50` and
      refused the runtime's own signed Arabic number. The parser now checks
      grouping and accepts the locale's negative prefix. The expense form
      keeps the invalid text for correction. A corrected `1.234,50` sends
      123,450 cents. The two new unit tests failed before the fix and passed
      after it. Verified locally with 364 UI unit tests, Svelte checks (zero
      errors or warnings), lint, and 58 Chromium tests over a production build
      and stubbed API (expenses, pay scales, planning, oversight, and CPD).
      Verification covered all 17 page locales at the parser, and German at
      the form. Live-service writes, other browser engines, and professional
      language review remain outside this check.
- [x] WPM-T551 (2026-11-19) **Resolve local times on the injury form before recording an instant.**
      *(WPM-R221, WPM-R214, WPM-D205)* Occurred, learned, due, and sent times
      each show an editable IANA zone, initially the browser's. Temporal
      resolves the wall-clock time. A skipped time needs correction, and a
      repeated time needs a fresh choice of offset after any time or zone edit.
      Chromium tests inspected the submitted UTC instants across both Berlin
      transitions and for a New York recorder entering a Kolkata incident.
      Verified with 367 UI unit tests, lint, Svelte checks (zero errors and
      warnings), and 9 Chromium tests over a production build and stubbed
      API, including light and dark axe checks. Reviewed the skipped and
      repeated time screenshots at phone width. The live service, other
      browser engines, and professional translation review remain unchecked.
      [Review](plan.md)
- [x] WPM-T552 (2026-11-19) **Preserve exact minor units through the UI and API boundary.**
      *(WPM-R214, WPM-D151, WPM-D206)* The inclusive supported JSON range is
      ±9,007,199,254,740,991 minor units. Decimal entry, display and edit text
      now work from integer digits; excess places round to nearest with an
      exact half towards positive infinity. The service middleware rejects an
      out-of-range `*_minor` body or query with 422 and an unsafe response with
      500. The UI applies the same checks before writes and after reads. A
      database-backed journey created, read, edited and subject-access-exported
      boundary salaries in JPY, EUR, KWD and CLF, then verified that the next
      integer was refused. Verified with 1,126 domain and 171 service unit
      tests, the focused request test, clippy over all targets, 373 UI unit
      tests in 46 files, lint, Svelte checks (zero errors and warnings), and 7
      Chromium planning tests over a production build. Clippy exited cleanly;
      Cargo still reported the manifest's unused `mimalloc` dependency warning.
      The first request-test
      run expected an update response to disclose salary; the established API
      masks that response, so the corrected journey reads after editing and
      passed. The full database suite, full Playwright suite, other browser
      engines and equivalent sibling-application changes were not run or made.
      [Reproduced precision loss](plan.md)

## Customer feedback: planning depth, pay configuration and versioned scenarios ([workforce-planning-and-scenarios.md](workforce-planning-and-scenarios.md)), proposed 2026-11-20

Proposed from customer feedback ([plan.md](plan.md) section X); the owner must confirm the decisions (WPM-D207–D213) before
work starts. Sizes: S, M, L.

- [ ] WPM-T553 **Spec round for section X.** *(WPM-R254–R266, WPM-D207–D213)* Confirm or change the decisions with the owner,
      and settle the open questions in plan.md section X, above all WPM-D211. On confirmation, update the domain model, the
      auth sensitivity map (`pay_scale_admin`, the grade's audience), the audit catalogue, the glossary, and `llms.txt`.
      Mark WPM-D38 as amended by WPM-D207. (S)
- [ ] WPM-T554 **Research what an Agenda for Change employer configures.** *(WPM-R254, WPM-R255)* Read the NHS Terms and
      Conditions handbook and the current pay circular. Cover pay points versus steps, high-cost area supplements, local
      scales, protected pay, and how posts are graded (job evaluation). Record what WPM models and what it leaves out in
      [pay-scales.md](pay-scales.md), with dates read. Keep it a worked example: say how a non-UK scale fits the same shape
      (WPM-R214). (S)
- [ ] WPM-T555 **Pay scale store, pure core.** *(WPM-R254, WPM-D207)* Validation of a scale, its bands, pay points, and
      allowances (order, non-negative minor units, the years on a point, a closed band). Draft and publish states, and maker
      differs from checker. A published version is immutable, and a correction names what it corrects. Effective-date
      resolution picks the version in force on a date. Exhaustive unit tests. (M)
- [ ] WPM-T556 **Pay scale records and API; readers moved to the store.** *(WPM-R254)* Migration and tables. Draft CRUD and
      publish under `pay_scale_admin`. Seed `national-2026-27` from the current constant as a worked example. Pay positions
      (R54), role bands (R53), the position lookup (R51), and pay-range analysis (R154) read the store, and their responses
      are unchanged for the seeded scale. Audit, plus a database-backed suite for maker and checker. (L)
- [ ] WPM-T557 **Pay scale administration screen.** *(WPM-R254)* `/pay-scales` gains drafts, an editor for bands, pay points,
      and allowances, an offered uplift that a person checks against the source, publish with a second person, and version
      history. Localized strings, axe in light and dark themes, phone width. (M)
- [~] WPM-T558 **A post's grade and the establishment by band and pay point.** *(WPM-R255, WPM-D208)* Grade on positions and
      assignments, validated against the published scale on the effective date, with unrecorded meaning `unknown`. Add band and
      pay point columns to the establishment view, with the floor. Show HR where a post's grade and the holder's own band
      differ. Pure core first. (M) **Part done (2026-11-26, WPM-T660):** the grade on a position (`PUT|DELETE
      /api/positions/{pid}/grade`, validated against the published scale; the scales are coded, so not "on the effective date"
      yet). **Built 2026-11-27:** the establishment by band (`bands`) and by band and pay
      point (`pay_points`) beside the cost centres, with the same floor and no netting (an ungraded post is `unknown`, a graded one
      with no pay point `scale:band:unknown`); a grade on an assignment (migration 139), given on `POST
      /api/workers/{pid}/assignments` and on a change, which keeps it when left out (WPM-D112), in the export with the assignment;
      the screen's "Group by" on the establishment. **Not done:** the difference from the holder's own band; a screen for
      assignments (there is none yet, so the assignment grade is API only); a way to clear an assignment's grade.
- [ ] WPM-T559 **Organizational units.** *(WPM-R257)* Unit tree with configurable level names, dated validity, a no-loop check,
      and closure instead of deletion. Map units to cost centres. Resolve `department` to a unit, and list unmatched values
      for HR. A screen beside the org chart. Pure core first. (L)
- [ ] WPM-T560 **Products and services as demand, and critical-service floors, pure core.** *(WPM-R258)* A demand source is a
      programme, a product, or a service URN. A floor per service and pool. `below_floor` per pool-month after other active
      demand. The operations reservation by service. Unit tests for every combination of the four results with a floor. (M)
- [ ] WPM-T561 **Services and floors: records, API, capacity view.** *(WPM-R258)* Migration, endpoints, the capacity view and
      heatmap showing `below_floor`, and the service delivery model (unit, service, pool). The bridge contract note for PPM's
      demand source type. (M)
- [ ] WPM-T562 **Allocation signals, pure core.** *(WPM-R259, WPM-D210)* Find `slack` against a configured share, where no
      demand is `unknown`. Find conflicts against a critical floor. Suggest reallocation from slack pools whose members hold
      the over pool's skills, with the FTE that could move. Compute internal slack matching a partner request or a contractor
      requisition. (M)
- [ ] WPM-T563 **Allocation signals: API and screens.** *(WPM-R259)* Signals in the capacity view, and suggestions with their
      evidence. The internal-first panel on partner requests and contractor requisitions, where proceeding needs a recorded
      reason. Audit the decision, not the reason text. (M)
- [ ] WPM-T564 **Planned versus actual at pool level.** *(WPM-R260, WPM-D211)* Unblocked 2026-11-20 (WPM-D211 decided);
      planned reads confirmed allocations where the pool tracks them (WPM-T597).
      Aggregate actuals per pool, source, and month, entered or received from PPM, with source and age. The variance view, per
      month and cumulative. PPM's contract is to be agreed, and the sibling is not edited from here. (M)
- [ ] WPM-T565 **Scenario lineage and levers, pure core.** *(WPM-R261)* Copy a plan into a scenario that records its parent
      version. Levers: budget change or freeze, hiring freeze, shortage, recruitment lag (observed time to fill, or
      `unknown`), and priority order. The forecast applies each lever and names it in its answer, and unmet lines are listed
      by priority. Exhaustive tests, including a freeze with lag and a shortage larger than supply. (L)
- [ ] WPM-T566 **Scenario versions and comparison.** *(WPM-R261, WPM-D212)* Publish an immutable numbered version that records
      who and when. Compare two to four versions side by side. Adopting a scenario archives the active plan. API, screen, and
      audit. (L)
- [ ] WPM-T567 **Impact analysis and as-is versus to-be.** *(WPM-R262, WPM-R263)* One answer per version covering workforce,
      cost (by cost centre and month, against the budget, masked), skills, training (learning economics estimates), and
      timelines (the start-check delay, and PPM's reply through R209 when linked). The as-is versus to-be view per unit.
      Finish R153's cost and skills difference using the post grade. (L)
- [ ] WPM-T568 **Workforce analysis over combined dimensions.** *(WPM-R256, WPM-D209)* Pure core for the allowlisted query
      shape (up to three dimensions), the floor, and complementary suppression. Property tests show that no withheld cell is
      derivable from shown cells and totals. Cost only for salary readers, with its basis. API with audit of dimensions and
      filters. A table and bar chart screen. (L)
- [ ] WPM-T569 **Map ITIL (Version 5) by name.** *(WPM-R258, WPM-D100, WPM-D213)* With access to the practices, record which
      terms WPM uses (product, service, value stream, AI governance) and where (R258, the deployer register R148). No licensed
      text. If access is not available, record that and map only the terms in public material. (S)
- [ ] WPM-T570 **Say how WPM supports customer-led, agile delivery.** *(WPM-D213)* A help page covering stable team capacity,
      monthly claims, frequent scenarios, and what WPM does not measure (velocity, story points, individuals), with the four
      values cited from the public Manifesto. (S)
- [ ] WPM-T571 **Workforce cost to and from financial planning.** *(WPM-R264)* Export cost by cost centre, financial code,
      month, and scenario version (CSV and JSON, masked, audited). Import budget envelopes, refusing an unknown or closed cost
      centre line by line. Database-backed tests. (M)
- [ ] WPM-T572 **Forecast accuracy.** *(WPM-R265, WPM-D27)* Keep each version's forecast. Compare it with later snapshots per
      unit, reporting mean absolute error and the months compared, or `insufficient_history`. (M)
- [ ] WPM-T573 **Planning overview page.** *(WPM-R266)* Read-only tiles with their as-of times and links. Localized, with axe
      in light and dark themes. (S)

## Supplier assurance for a health buyer ([supplier-assurance.md](supplier-assurance.md)), proposed 2026-11-20

Proposed from security-audit preparation notes ([plan.md](plan.md) section Y). The owner must confirm the decisions
(WPM-D214–D219) before work starts. A **supplier's task** is done by the organization that hosts and supports WPM, not by code;
the entry records only the evidence it needs.

- [ ] WPM-T574 **Read the primary sources and correct the claims table.** *(WPM-R214)* Sources: WHC (2017) 025 in full, the
      WIGTK supplier material and DHCW's third-party accreditation, two or more health boards' supplier policies, the current
      Cyber Essentials requirements (the patch window), the records management code that applies in Wales, and NADEX with Entra.
      Record dates read and what could not be reached. (S)
- [ ] WPM-T575 **Licence note for a hosted supplier.** *(WPM-D214)* In [LICENSE.md](../LICENSE.md): which option a
      supplier should take (MIT or Apache-2.0), why hosting under them creates no duty to disclose changes, and the GPL options'
      distribution duty. Third-party content is licensed apart (SFIA). Not legal advice. (S)
- [ ] WPM-T576 **Support access grants, pure core.** *(WPM-R267)* Grant states (requested, approved, live, expired, revoked),
      requester differs from approver, and the approver is a buyer administrator. Scope matching for record kind, organization,
      department and record. Named sensitive categories. The 8-hour cap, break glass with the 1-hour cap, and review due.
      Exhaustive unit tests. (M)
- [ ] WPM-T577 **Support access: policy, records, API, screen.** *(WPM-R267)* The `support` role in the reference policy, and
      the grant tables and endpoints. Each request checks the grant, and support reads carry the grant id in the audit.
      Administrators can list and revoke grants, and get an in-app notice on break glass. Database-backed tests for expiry and
      revocation on the next request. (L)
- [ ] WPM-T578 **Pin a deployment to its organizations.** *(WPM-R268, WPM-D215)* `WORKFORCE_PLANNING_MANAGEMENT_ORGANIZATION_ALLOWLIST`: refuse
      out-of-list tokens and writes, and refuse to start over foreign rows. Report the pin in the configuration check (WPM-R248,
      proposed). Request tests. (M)
- [ ] WPM-T579 **Require MFA in the token.** *(WPM-R269)* `WORKFORCE_PLANNING_MANAGEMENT_REQUIRE_AUTH_CONTEXT` over `amr` and `acr`, for all requests or
      high-tier reads only. Unit and request tests with Keycloak. Check Entra's `amr` against a real tenant before documenting
      it for Entra. (M)
- [ ] WPM-T580 **Scan the container image.** CI and release scan the image with a pinned scanner, digest-pinned like every
      action. The scan fails on a critical finding with a fix available, and records the rest in the release notes. (S)
- [ ] WPM-T581 **Write the vulnerability-handling policy.** In `SECURITY.md`: how advisories are watched (cargo deny,
      Dependabot, pnpm audit, the image scan) and the project's best-effort response. Say plainly that a contractual window
      (for example 14 calendar days for critical) is the supplier's commitment, not the project's. (S)
- [ ] WPM-T582 **Application-level column encryption.** *(WPM-R270, WPM-D217)* Envelope encryption: a key-provider trait with a
      local test provider and one cloud KMS. A per-organization data key, AES-256-GCM, and a migration per column in scope.
      Rotation by re-wrapping. The service refuses to start without its key. Subject-access export and erasure still work.
      Pure core first. (L)
- [ ] WPM-T583 **Map the retention schedule to the Welsh records code.** After WPM-T574, map
      [retention-schedule.md](governance/retention-schedule.md). Give each record kind its period and the code's entry, or say
      where none fits. Defaults stay configuration. (S)
- [ ] WPM-T584 **Declared residency and processing destinations.** *(WPM-R272, WPM-D216)* `WORKFORCE_PLANNING_MANAGEMENT_DATA_RESIDENCY`, per-destination
      regions, the start check, and `GET /api/admin/processing-destinations`. Document it as the software's half of a
      sub-processor register. (M)
- [ ] WPM-T585 **Processor's inputs to the buyer's DPIA and DPA.** In `spec/governance/processor-inputs.md`: each Article 28(3)
      item mapped to the control and its evidence, the Article 9 data WPM can hold (and the reason fields it refuses), and
      breach-scoping queries over the audit trail. (M)
- [ ] WPM-T586 **Field separation proved by test.** *(WPM-R114, WPM-R267)* Give each row of the field-separation claim (line
      manager, HR, payroll, support, with and without a grant) a named persona-matrix test. That includes **whether a line
      manager learns that a leave is sickness leave**, and fixing or documenting what they see. (M)
- [ ] WPM-T587 **Scope for the independent penetration test.** *(extends WPM-T201)* For a CREST or CHECK tester: role
      segregation among employee, manager, HR, payroll and support; grant bypass; the tenant pin; export endpoints; and the
      infrastructure in the supplier's scope. Use the [tester's brief](../locales/en-001/for/independent-security-tester/index.md). (S)
- [ ] WPM-T588 **Anchor the audit chain outside the database.** *(WPM-R271, WPM-D218)* A signed head published to a sink, a
      verifier reporting `truncated` and `rewritten`, and grant ids in the SIEM export. Tests that cut the tail and rewrite a row
      under a database owner. Close the path-to-production gap. (M)
- [ ] WPM-T589 **Supplier assurance pack template and checklist refresh.** *(WPM-D214, WPM-D61)* Write
      `spec/governance/supplier-assurance-pack.md`, listing each evidence item, where it comes from (the repository, or the
      supplier's), and the shared responsibility matrix. Evidence that no shared or backdoor account exists: sign-in only
      through the identity provider, `svc` limited to service clients. Refresh stale answers in the
      [assessment checklist](governance/assessment-checklist.md): 6.2 (axe tests now run), 6.3 (17 locales), and 4.7–4.9, then
      regenerate the status counts. (M)
- [ ] WPM-T590 **Incident response plan and exercise.** *Supplier's task, with a software part.* The supplier's 24/7 plan, the
      notice hours agreed with the buyer, and a tabletop exercise with its record. Software part: extend the
      [runbook](operations/runbook.md)'s breach section with the audit queries that scope an incident. (M)
- [ ] WPM-T591 **Cyber Essentials Plus and ISO/IEC 27001.** *Supplier's task.* Certification whose scope covers hosting and
      support. Answer assessment checklist 4.14 only with a current certificate. (L)
- [ ] WPM-T592 **WIGTK onboarding and the Article 28 agreement.** *Supplier's task.* DHCW's supplier route as WPM-T574 finds
      it, and the DPA with the buyer: breach hours, sub-processors and audit rights. (L)
- [ ] WPM-T593 **Vetting, UK-based support and insurance.** *Supplier's task.* BPSS or the level the contract sets for anyone
      with production access, support from the UK where required, and cover the buyer asks for. (M)
- [ ] WPM-T594 **Whole-organization export.** *(WPM-R273)* A job covering every table with the organization's rows: JSON Lines
      and CSV, a schema document, the audit trail and last anchor, and a manifest with counts and SHA-256 checksums. Maker and
      checker, a declared destination, audit. A test that every table holding `organization` is covered. (L)
- [ ] WPM-T595 **Destruction run and record.** *(WPM-R274, WPM-D219)* After a confirmed receipt: delete the data, destroy its
      keys (needs WPM-T582), and produce a record of what was destroyed and when each backup set expires. The supplier signs the
      record. (M)
- [ ] WPM-T603 **One deployment, one database.** *(WPM-R277, WPM-D220; follows CRM-R105 in the sibling CRM)* Pure core: validate a
      deployment name, and decide bind, start, refuse-mismatch, refuse-unnamed or warn from (configured, stored, environment),
      with exhaustive tests. Migration: a one-row `deployment` table. The check runs in the boot sequence before migrations and
      before the port opens. Add the `deployment_rename` task, the audit actions `deployment_bound` and `deployment_renamed`,
      and report the name in the configuration check (WPM-R248) and the processing destinations (WPM-R272). Tests: a database
      bound to `a` refuses `b` and does not migrate; the first start binds; production refuses an unnamed service; a named
      database refuses an unnamed service in every environment; the rename refuses a wrong `--from`. Document it in
      [deployment](operations/deployment.md) and the [runbook](operations/runbook.md). (M)

### Per-person allocation (WPM-R275, WPM-D211), decided by the owner 2026-11-20

- [x] WPM-T596 (2026-11-20) **Spec round for per-person allocation.** *(WPM-R275, WPM-D211)* Done: a sensitivity-map row
      in [auth.md](auth.md), the proposed audit actions in [audit.md](audit.md), the model entry in
      [domain-model.md](domain-model.md), DPIA risk R5 rewritten, a proposed purpose in the record of processing, a proposed
      `allocation` retention kind (730 calendar days, beside the schedule's table until the migration exists, so the inventory
      test is not misled), register row S11 (screened: not a score), the glossary, and the WPM-D45 and WPM-D59 amendments.
      **Not done:** the generated personal-data inventory changes only when the table exists (WPM-T598). No equality lead or
      data protection officer has reviewed the screening. The original scope: Add allocations to the auth sensitivity map:
      the person, line managers, HR and the source's owner by policy, audited, with counts for everyone else. Also update the
      domain model, the audit catalogue (set, confirmed, changed, ended, and a named read), the personal-data inventory, the
      record of processing, the retention schedule and the DPIA: a new purpose and the surveillance risk with its controls.
      Then add an equality-impact screening (no score, no use in reviews or pay), the glossary, and the WPM-D45 and WPM-D59
      amendments in [delivery-capacity.md](delivery-capacity.md) and [positions.md](positions.md). (S)
- [x] WPM-T597 (2026-11-20) **Allocation, pure core.** *(WPM-R275)* Built as `allocation` in the domain crate
      (`src/allocation.rs`, 28 unit tests). **Changed from the plan below:** running past the assignment's or engagement's end
      is a per-allocation signal (`runs_past_end`), not a refusal, because an end can be extended (WPM-R79). Starting before
      the assignment, or after it has ended, is refused. A signal `assignment_over_allocated` was added for one assignment over
      its own FTE when the person's total fits. The availability threshold is validated as 1 to 10,000 basis points. A
      grid test over 128 combinations (four FTEs, four leave lengths, eight allocations) checks that over-allocation, leave clash and available partition as specified. Verified:
      `cargo test --lib` in the domain crate passed 1,179 tests (this count includes uncommitted test changes already in
      the working tree in six other modules), and clippy pedantic reports nothing in `allocation.rs`. The crate as a whole
      still has 13 `assert_is_empty` warnings from clippy 1.100 in other modules, which predate this change. **Not run:** the
      service build and its suites, which do not use the module yet. The original scope: validate an allocation: an
      assignment, a source URN, a month range within the assignment and engagement, and `fte_centi` from 1 to the
      assignment's FTE. Available FTE per person-month, weighted by
      days of approved leave as pool supply is. Report `over_allocated`, `available`, `leave_clash` and
      `ends_after_engagement`. Reconcile staffed, understaffed and overstaffed against claims. Tracked versus untracked scope:
      a known zero versus `unknown`. Exhaustive unit tests, including part-time, two assignments, a mid-month start and leave
      across a month boundary. (M)
- [x] WPM-T598 (2026-11-20) **Allocation records and API.** *(WPM-R275, WPM-R276)* Built: migration
      `20261120000134_allocations` (table `allocations` with a partial `deleted_at` index, and
      `capacity_settings.allocation_tracked`); controller `allocations` with `GET`/`POST /api/workers/{pid}/allocations`,
      `PUT`/`DELETE /api/allocations/{pid}`, `POST /api/allocations/{pid}/status`, `GET /api/allocations` (named list for HR
      and resource managers, paged, name order, optional `source`) and `GET /api/allocations/summary` (per pool, source and
      month against the active claim; the floor for callers who may not read names). `allocation_tracked` was added to
      `/api/capacity/settings`; absent keeps the stored value. Audit actions are `allocation_created`, `allocation_changed`,
      `allocation_status_changed`, `allocation_deleted` and `allocations_read`, with no share or source in a snapshot.
      Notification kinds are `allocation_confirmed` and `allocation_changed`. Also wired: the subject-access export, an
      erasure statement (appended last), soft-delete retention under `time_and_leave`, the need-to-know classification
      (`ControllerDecides`), the attribute writes for `resource_manager`, OpenAPI, and the UI's API copy and types.
      **Differences from the requirement**, recorded in the topic file: tracking is per organization, not per pool or unit;
      there is no `/me` route; a source's owner is never a reader; changes have no history table (the audit trail holds them);
      retention uses an existing kind, counted from deletion. A resource manager's write needs the token role (the membership
      role reads only).
      **Verified** against a fresh PostgreSQL 18 container: the new request test
      (`requests::allocations`: validation, tracked and untracked standings, leave clash without the kind, over-allocation,
      notifications, the summary against a claim, the named list, audit snapshots, removal, export and erasure). Also the
      new persona binary `enforcement_allocations` (writes refused for the person, the manager, a colleague, payroll and a
      membership-only resource manager; allowed for HR and a token resource manager; a resource manager refused for their
      own; reads named for the person, the manager, HR and both kinds of resource manager, refused for a colleague and
      payroll; your own read not audited, every other read audited; the summary withheld under the floor for a colleague;
      another organization a 404). The other enforcement binaries passed (`enforcement` 20, `expenses`, `flexible`, `health`,
      `pay_information`). The full `tests/main` suite passed 235 of 236 twice. The first run's failure was this change's own
      (a missing partial `deleted_at` index, caught by `every_soft_deleting_table_has_a_deleted_at_index`, then fixed). The
      second run's was `audit_export::the_department_query_keeps_to_the_department_and_the_time`, which fails in this
      container because of clock skew (see WPM-T547), and passed in the first run. Service lib tests pass apart from
      `jurisdiction_neutrality`, which fails on uncommitted changes in `coverage_evidence.rs`, not this work. Also passed:
      clippy `--all-targets` (only the existing `mimalloc` warning), `cargo fmt --all --check`, `cargo sqlx prepare --check`,
      an offline build, UI Svelte checks (0 errors and warnings) and 373 UI unit tests. **Not run:** the Keycloak container
      suite, the chaos and security binaries, the other enforcement binaries (conversion, cutover, equality, escalations,
      oversight pack, pay gap, what-if) and Playwright. **Corrected 2026-11-20 (during WPM-T602):** the `retention_schedule`
      binary, not run when this entry was written, failed on its count of swept tables (61, now 62 with `allocations`); the
      pin was updated and the binary passes. The original scope: Migration, `allocations` (soft-deleted, with history of changes), and
      `allocation_tracked` on pools and units. Endpoints by person, by source and by pool-month; named reads audited; floors on
      the counts. Subject-access export, erasure and retention sweep. An in-app notice to the person on confirm and change.
      Persona-matrix tests for each audience. (L)
- [~] WPM-T599 **Allocation screens.** *(WPM-R275)* Part done (2026-11-20): the person's own view. `MyAllocations` on `/me` and
      the worker page shows the allocations (source, months, share, status, and when one runs past the end of a job or
      contract) and each month's standing with its signals as icon and words. An untracked month is "—". It shows no score
      and no kind of leave, and renders nothing on a 403. API client `getWorkerAllocations` (path map test); strings in the
      13 base locales (AI-written outside English, unreviewed); CMS config regenerated. Verified: 373 UI unit tests, Svelte
      checks (0 errors, 0 warnings), lint, and `tests/e2e/allocations.spec.ts` in Chromium (5 tests, including axe in the
      light and dark themes) with `levels-and-pay.spec.ts` (8) on the same page. **Part done (2026-11-20, second pass):** the grid at
      `/allocations` (nav link), from `GET /api/allocations`, shows people in the order the service gives (name order), each
      month's standing and signals, and each open allocation with confirm, end and remove actions. "Not theirs to see" is
      shown on a 403. API client `listAllocations`, `setAllocationStatus` and `deleteAllocation` (path map test); strings in
      the 13 base locales; the route is in the axe route list. Verified: 376 UI unit tests, Svelte checks, lint, and 9
      Chromium tests in `allocations.spec.ts` (4 for the grid, including axe light and dark). Third pass (2026-11-20): a form on `/allocations`
      to add an allocation. It takes a person, one of their **current** jobs (from `GET /api/workers/{pid}/assignments`, new
      client `getWorkerAssignments`), a source, months, a share and "confirm now"; client `createAllocation`. Strings in 13
      locales. Verified: 376 UI unit tests, Svelte checks, lint, and 10 Chromium tests, the form included in the axe check in
      both themes. **Not done:** changing an existing allocation's share or months from the page (only confirm, end and
      remove), and the reconciliation in the capacity view. Screenshots of the grid at 390 CSS pixels, light and dark, were
      looked at: the global header style upper-cased people's names, and each allocation's actions sat off-screen inside the
      scrolled table. Names now keep their case, and the detail line stays in view and wraps (the remove button's right edge
      at 301 of 390 pixels; page overflow 0 in both themes). Screenshots at 390 CSS pixels, light
      and dark, were looked at: the first squeezed the table until words broke mid-word, so the table now keeps a minimum
      width and scrolls in its own box (page overflow 0 in both themes), and each signal sits on its own line. **Not
      checked:** other browser engines, and the live service. The original scope: A resource manager's grid (people × months, per source) that flags over-
      allocation, availability and leave clashes; the person's own allocations on `/me`; and the reconciliation in the capacity
      view. No utilization score, no ranking, and available people in name order. Localized, with axe in light and dark
      themes, at phone width. (L)
- [ ] WPM-T600 **Allocation into suggestions and scenarios.** *(WPM-R259, WPM-R261, WPM-R275)* Reallocation suggestions list
      available people holding the skill, for callers who may read allocations. A scenario copies allocations as role-and-unit
      lines that name no one (WPM-D26). (M)
- [x] WPM-T601 (2026-11-20) **The resource manager role.** *(WPM-R276, WPM-R275)* Done: `resource_manager` added to the
      organization roles (`tokens::ORGANIZATION_ROLES`), so `POST` memberships accepts it. A test pins that only an `org_admin`
      grants it, and that it grants nothing to others. The Keycloak mapping `wpm-resource-manager` ⇒ `attrs.resource_manager`
      leaves `access` as `write`, has a unit test, and the test realm defines the role. Pure rules in `allocation`:
      `read_access` (named for the person, line managers, HR, resource managers, and source owners where the policy grants it;
      counts for everyone else), `named_read_is_audited` (all but your own), and `may_write` (HR, and resource managers but not
      for themselves); 3 unit tests. The role's label is in the 13 base locales: AI-written outside English, unreviewed. The
      CMS config was regenerated. Docs: [auth.md](auth.md) personas, mapping and sensitivity map, the Entra app-role table,
      and the glossary. **Deliberately not done:** adding the role to the need-to-know privileged set (it must not widen
      reads), or to `has_privileged_attrs`. Entra's role value needs no code: it arrives in `roles`, which the Keycloak
      backend already reads. **Verified:** domain-crate library tests passed (1,183, a count that includes uncommitted test
      changes in six other modules); the service's Keycloak unit tests passed (22, `--no-default-features --features
      keycloak`); `cargo check --all-targets` passed (one existing `mimalloc` unused-dependency warning); UI unit tests 373/373
      after regenerating the CMS config (the CMS test failed first, as it should); lint clean. **Not run:** the Keycloak
      container suite (`tests/keycloak.rs`) and the database-backed suites. The routes that enforce the role do not exist
      yet (WPM-T598).

## Test coverage towards 100% (started 2026-11-20, the owner's /loop)

- [~] WPM-T602 (2026-11-20) **Domain crate line coverage towards 100%.** *(spec/testing.md, coverage)* Part done (2026-11-20):
      measured with the CI command (`cargo tarpaulin --engine llvm -p workforce-planning-management-domain --lib --include-files
      'crates/workforce-planning-management-domain/src/*'`), the domain crate was **97.80%** (8,196 of 8,380 lines) after
      WPM-T597, **99.21%** (8,310 of 8,376) after the first pass and **99.67%** (8,348 of 8,376) after the second, before one
      more line in `flexible_working` was covered. Tests were added for the gaps a test can reach: the `jurisdiction`
      layer, status and value accessors and names-list limits; holiday weekday mapping, a week with no working day, and the
      rule constructors run at run time; the retention kinds and labels; SFIA rows with the wrong column count; every
      `Standing`, `Alignment`, `Outcome` and `Reminder` token; a bad place and a future learned time on an injury; letters that
      fold without decomposition; tolerance units; a stored job ladder; the minimum-wage default payments; and each payroll
      overflow. The second pass added training-economics rounding and out-of-range checks, an empty rota, the key-person,
      cost-source, ESCO relation, report-kind, balance and redistribution tokens, the resignation and calendar-edge refusals,
      monthly overtime bands, the pay-range floor, a long standard code, a 2,001-role target and a looped one, a long audience
      value, an unknown placement, broadcast and link-local webhook hosts, employer-cost overflow, the calendar's first day, a
      share of nothing, an unknown requisition basis, and withheld FTE. Two branches no input can reach were rewritten so that they say why. In `jurisdiction::resolve_entry`, a
      strictest pick no longer has a `continue` for a value without a rank. In `payroll::compute_payslip_with_premium`, the
      net is a plain subtraction of non-negatives, and `reconcile` still checks it. Domain library tests pass (1,203) and
      clippy reports nothing in the changed files (1,226 tests after the second pass). **Remaining:** 27 lines. 11 of them are in
      the owner's uncommitted files. The rest are guards no input reaches (`assignment::end_for_change`,
      `suppression::with_total`, `worker_fields::parse_fields`, `training_economics` present value), a generic function line the
      tool does not attribute (`working_time`), and branches in `mandatory_learning`, `mcp`, `pay_gap` and `pay_range::stat` still
      to examine. **Deliberately not touched:**
      `capacity.rs`, `coverage_evidence.rs`, `credential.rs`, `bargaining.rs`, `coding.rs` and `consultation.rs`, which hold
      the owner's uncommitted changes. **The service** was remeasured on 2026-11-20 with the CI command against a local
      PostgreSQL 18 container: **96.01%** (36,535 of 38,052 lines; 95.71% on 2026-11-19). That run needed `--timeout 1200`,
      because `requests::scale` passed the 300-second limit under instrumentation on this laptop, and tarpaulin then drops
      the whole binary (a first run reported a false 60.76%). It also skipped two tests failing for reasons outside this
      work: `jurisdiction_neutrality` (the owner's uncommitted `coverage_evidence.rs`) and
      `audit_export::the_department_query_…` (container clock skew, WPM-T547). 1,484 service lines in 135 files remain; the
      largest are `controllers/handover.rs` (88), `app.rs` (67), `controllers/career.rs` (64) and
      `controllers/flexible_working.rs` (49). `controllers/allocations.rs` had 15. After this pass, tests cover its window
      limits, an unknown status, ending a tentative allocation, an administrator's read, and the staffed, overstaffed and
      untracked summaries. The four unreachable empty-window guards became one `bounds` helper. Then
      `requests::movements` gained a handover test for a group lead (passed only to a member, or closed), a rota seat the
      successor already holds (closed), on-call swaps (one passed on, one removed), and the refusals for an unknown or
      terminated successor and a reporting loop. `requests::learning` gained the refusals of a past role, a past skill and
      an aspiration (unknown framework, missing or non-PCF profile, missing or unknown ESCO occupation, unknown skill,
      reversed dates) and a PCF role aspiration's progress. `enforcement_flexible` gained a second scenario: an approval (a trial ending before
      the start is refused), a declined counter-proposal, a late appeal refused, an appeal dismissed with a note
      (`refused_on_appeal`), a bad appeal outcome, an over-long note, and an unknown list status. `requests::payroll` gained a reversed period, a calculated run
      reopened to draft, and a worker with no salary (no payslip, no comparison row). `requests::assessments` gained a
      candidate's sitting tied to an application (a worker subject and another candidate refused), the catalogue's
      non-positive duration and validity and unknown filter category, a raw score without its maximum, a cancelled sitting
      refusing results, and the application and candidate reads. (A completed sitting accepts further results by design: only
      cancelled and expired refuse.) **Remeasured 2026-11-20 after these tests: 96.37%** (36,659 of 38,041; was 96.01%).
      Uncovered lines fell in `handover.rs` from 88 to 34, `career.rs` 64 to 28, `flexible_working.rs` 49 to 23,
      `assessments.rs` 36 to 6 and `allocations.rs` 15 to 3. The run caught a stale `BUILT_FROM_A_VARIABLE` entry in
      `checks::route_coverage` (the past-role route is now called by a literal path), which was removed. Then a new module
      `tests/enforcement/organizations.rs` covers memberships and confederations with sign-in on: an HR admin grants a member
      but not an organization admin; an organization admin grants an HR admin; a plain member grants nothing; an administrator
      grants anything; reversed dates are refused; and `/me/organizations` and the confederation list are read. **Finding:**
      under the reference policy, `delete` is the service's and administrators' only, so an organization admin holding an HR
      token cannot revoke a membership or end a confederation edge. The handler's own role check for those two routes is
      reachable only under a deployer's policy. The test pins this; whether the reference policy should let an organization
      admin revoke is the owner's to decide. The `enforcement` binary passes (21). `enforcement::learning_economics` gained each learning-budget refusal (a
      blank department, a year outside 2000 to 2200, a negative amount, a bad currency) and a read for a year outside the
      calendar. **Remeasured 2026-11-20 on `axa` 0.20.1 and the renamed settings: 96.52%** (36,757 of 38,081; 1,291 lines in
      134 files). The largest gaps left are `app.rs` (67), `shared_cache.rs` (40), `handover.rs` (34), `payroll.rs` (31) and
      `training_economics.rs` (30). Then `requests::lms_links` gained a bounded batch (501 refused), three invalid events, a
      learner with workers in two organizations (ambiguous), and a completion that finishes an open enrolment (`updated`, one
      enrolment). `requests::cpd_requirements` gained the live requirement list with its figures, an entry whose evidence
      link is not http(s) (refused, naming `evidence_url`) and one that is, a registration that expires before it starts, and
      progress listing a registration. `requests::talent` gained the early-career refusals (a non-positive duration,
      off-the-job hours or level, a provider that is not an organization reference, an unknown kind to list by, a placement
      that ends before it starts or is supervised by its own learner, non-positive hours, and hours that would overflow) and a
      withdrawn placement recorded as `withdrawn`. `requests::workforce` gained an entitlement's year and days out of range
      and a duplicate, a pending request rejected, a shift that ends first or needs no one, and one day's rota with its
      assignment (another day empty). `requests::development` gained a reversed cycle, a closed cycle refusing a review
      (closed in the database, as no route closes one), a non-course training reference, an enrolment moved to `in_progress`,
      criticality outside 1 to 5, a candidate's rank below 1 on adding and on restating, and the succession list with its
      bench. A new module `enforcement::announcements` covers announcements with sign-in on: an HR token without an editor
      role is refused, readers see their own department's posts and the organization-wide ones but not another department's,
      a post not yet live is hidden from a reader and shown to its editor, and restating the department (blank keeps, value
      changes, `clear_department` clears). The `enforcement` binary passes (22). **Remeasured after these: 96.84%** (36,877 of 38,081; 1,171 lines in 134 files). Then
      `requests::hr` gained the refusals on the hiring path: a requisition with no headcount or a minimum above its maximum,
      filling an open requisition nobody was hired into, a candidate address with no `@`, the expired-consent candidate list,
      an application to a draft requisition and from a candidate whose consent lapsed, a hire missing its person reference or
      its worker number, an empty and an over-64 onboarding list, and an onboarding item finished twice. It also gained the
      worker record's refusals (on hire: a location over 100 characters, a negative salary, a salary with no currency; on
      restating: a blank name, a share of 0, a long location, a negative salary), a location set with the manager cleared, a
      worker on leave and back then offboarded into retirement, a benefit plan with a negative cost, an enrolment ending
      before it starts, and a second enrolment in the same plan. A new module
      `enforcement::aspirations` covers who sees an aspiration with sign-in on: someone in the person's management chain reads
      as `manager` and sees what was shared with managers or with everyone; anyone else reads as `other` and sees only what was
      shared with everyone; the manager's downline view follows the same rule, read by a stranger as `other`; a private one
      shows to neither. The `enforcement` binary passes (23). `requests::learning` gained a skill merge over initiative shifts, plan
      items and external references (seeded in the database): one of each on an initiative, plan or framework the target also
      has is dropped (the target's stands), the other moves over, and nothing is left on the source. A unit test in
      `controllers::pay_transparency` builds the report with variable pay recorded and checks the CSV's (e) and (f) rows are
      `shown` for 40 of each and `withheld` for 4 of each. Through the API these rows are always `unknown`, as the service holds
      no variable pay yet, so those branches cannot be reached from a request. The report test also asks for
      `variable=recipients_only`. `enforcement::learning_economics` gained a plan with a course no catalogue lists and a
      mentorship step (both hours estimated, the course counted without a fee), a train-or-hire candidate with no pay
      (`unknown`, missing `candidate_pay`) and one from another organization (404), and the budget read with no year. The
      `enforcement` binary passes (24). `requests::movements` gained a leaver whose dotted line, backup role, mentorship, shift
      and tasks, each handed to nobody, are `closed`; a dotted line handed to someone who already has a live one to that report
      ends, leaving one line, not two (checked in the database); and a cancelled record refuses a hand-over of everything.
      `requests::statutory_defaults` gained a flexible-working decision-months setting of `13` and `twelve` (ignored, the
      default stands), ` 3 ` (used), and refusal reasons that are not tokens (the defaults stand). It sits in the integration
      tests because the library forbids `unsafe` and setting the environment needs it. `move_to`'s update arguments
      (lines 483–504) are reported uncovered though every decision test runs that query; read as an instrumentation artefact.
      `requests::mandatory_learning` gained the requirement's refusals (a subject over 120 characters, a source over 200, a
      refresher over 600 months, over 50 courses, a course reference too long; each checked to be refused for its own reason),
      a completion's source over 120 characters, a completion for another organization's worker (404), and a completed
      training enrolment on a listed course counting towards the requirement. `requests::learning` gained the framework
      import refusing a directory that is not the clone, skipping a role whose title a profile it does not own holds
      (`title_taken_skipped` 1), and bringing back a retired framework skill; it now puts back the reference it moves, so
      later imports in the same database find their profile. **A remeasure after these is not valid:** it reported 62.42%
      because the `main` binary's profile was lost (files that suite covers, such as `handover.rs`, read as nearly all
      uncovered). In that run `capability_framework_import_and_progression` failed to boot ("pool timed out while waiting for
      an open connection" during migrations) in a run that took about five hours against the usual 25 minutes. Run on their
      own, alternately, twice each, both import tests pass. Remeasured cleanly on 2026-11-21, every test passing: **97.30%**
      (37,053 of 38,081; 995 lines in 134 files). The largest gaps left: `app.rs` 67, `shared_cache.rs` 40, `payroll.rs` 31,
      `auth/paseto.rs` 25, then `oversight`, `idempotency`, `scheduler` 20 each. Then `requests::capacity` gained an oversight measure removed with
      its readings (the criterion is then `unknown` with no measures), an unknown origin refused, and a position on another
      organization's level refused; `requests::grades` gained a worker's level cleared, read back as none, and a second clear
      refused (404). **Finding:** `rules::oversight::Reason::NoMeasures` is never constructed, so a criterion with no measures
      is `unknown` but never says why, and `reason_json`'s `no_measures` arm cannot be reached. Reporting it would mean a
      criterion-level reason; left for the owner. `requests::expenses` gained a claim filled to its 50 items with the 51st
      refused, an item that cannot be removed once the claim is submitted, and a withdrawn claim that is a draft again and
      takes the removal. `requests::rotas` gained a blank name refused on creating and on restating, a member from another
      organization refused, a description trimmed and then cleared by a blank, a swap listed on the rota with its note, and a
      window that ends before it starts refused. `requests::idempotency` gained an `Idempotency-Key` that is not text
      (422) and a keyed body over 1 MiB (413, refused by the key check itself, not an outer limit). The database-failure
      paths (`unavailable`, a key that cannot be kept or released) are not reached by a request test. `requests::grades`
      gained a worker's level and a role's band recorded on a ladder and a scale the service no longer carries: each shown
      with its stored framework or scale, a null name, and its number or band, not dropped. A new module
      `requests::policy_loading` covers the ABAC policy loading: an unreadable policy file and policy JSON that is not JSON or
      not a policy each fall back to the built-in default (never to no policy), the reference policy differs from the
      default, and `reload_policy` puts it live and then restores the default. The 40 lines of `shared_cache.rs` read as uncovered are the Redis provider, whose tests are
      ignored without `WORKFORCE_PLANNING_MANAGEMENT_TEST_REDIS_URL`; CI sets it, the local runs had not. Against a local Redis
      8 (`wpm-test-redis`, port 6391) the five `requests::shared_cache` tests pass, so that gap is the local set-up, not the
      code. `scheduler::run` (the daemon's wait-and-start loop) is not reached by a test. A unit test in `auth::paseto`
      serves a key set from a local listener: the fetched set wins (one key over a fallback of none), and a fetch that fails
      (503) keeps the fallback. `init` and `spawn_key_refresh` read the environment and so stay with the boot path.
      `requests::change` gained an initiative description over 1,024 characters and an unknown role impact refused, the list
      counting each initiative's affected roles (2) and shifting skills (1), a readiness bar of 6 refused, and a `created`
      role with no reskilling coverage (null, as nobody holds it yet). `enforcement::individual_goals` gained a check-in
      whose status is not one, a goal moved back from `in_progress` to `proposed`, and a review outcome that is not one, each
      refused (422). `requests::engagements` gained a contractor ending in 20 calendar days, listed on `ending_within_30` by worker
      number with no name, no extensions and no decision recorded, and absent from `ending_61_to_90`. `requests::learning`
      gained interest in a requisition: a draft one refused, a note over 500 characters refused, and an open one counted in
      the interest summary by requisition with its title and naming no one. `requests::appraisals` gained 13 competencies
      and a repeated one refused, a `self` nomination and a rater nominated twice refused, a nomination past the limit refused
      ("at most 12 raters"), and the worker's appraisals listed in `draft` with their nominations. `requests::learning` also gained a group's
      skills ordered by how many members declare them and then by name ignoring case (4, then a tie of 3 broken by name), with
      a skill one member declares withheld and counted (`withheld_below_floor` 1). **Remeasured on 2026-11-21 with Redis
      (`WORKFORCE_PLANNING_MANAGEMENT_TEST_REDIS_URL`), every test passing: 97.73%** (37,216 of 38,081; 832 lines in 132
      files; `shared_cache.rs` no longer among the gaps). The largest left: `app.rs` 67 (boot), `payroll.rs` 31,
      `auth/paseto.rs` 25 (boot fetch and refresh), `scheduler.rs` 20 (the daemon loop). `shared_cache_upstream` gained a person's birth date read from
      the stub person service over HTTP, fetched once and answered the second time from the process's own cache (the stub
      counts its calls), and found in no shared namespace. `requests::sfia_import` gained starting a role from SFIA where a
      catalogue skill made after the import is the one skill of its name (linked, and now carrying the SFIA code), and where
      two catalogue skills answer to the name ignoring case (neither is guessed at; a new skill named "… (SFIA)" is made).
      `requests::scim` gained three providers whose push fails: one that accepts a user but gives no id, one that answers
      409 and then finds no user, and an address nothing listens on; each is counted as failed and none as created. The
      16 lines of `tasks/seed.rs` read as uncovered are the error arms of fixed, valid dates (`ymd(2020, 1, 6)` and the
      like) and cannot be reached. `requests::qualifications` gained the length and range refusals: a blank or 201-character
      title, an awarding body over 200 characters, a framework over 40 and a level of 21 on a qualification; a blank title, a
      framework over 40 and a minimum level of 21 on a requirement. `requests::movements` gained a joiner record whose note is
      trimmed, completed once its checklist is done and audited as `joiner_completed`, and a leaver record refused for a
      worker already terminated ("already left"). `requests::learning` gained an ESCO skill search of one character refused,
      and a plan's alignment counting a critical, high-risk succession plan with no bench in a department the plan has demand
      in (one plan and one critical role without a bench in the plan's departments). The ESCO "link the one same-named
      skill" path is left: the ESCO fixture is shared by the existing ESCO tests. It also gained a forecast with no attrition
      assumption reading the organization's own snapshots (three days over 181 calendar days, two departments added per day, 10
      leavers on a mean of 100): `observed_snapshots`, about 2,016 basis points. `enforcement::need_to_know` gained a review
      the guard cannot find and a review path that names no review (the controller answers, not a 403), HR of a parent
      organization reading a child's worker once the confederation is declared (refused before it), and a colleague still
      refused when the management chain ends at a removed record. `requests::talent` gained a development plan naming one
      skill twice (refused) and a plan that cannot be completed while an item is open. `requests::engagements` gained a
      conversion that is approved and then refused when carried out because the person has left, and a plan refused for a
      contractor who has already left. The second-open-plan refusal in `conversion_plans::propose` is reached only by two
      proposals racing (a pre-check handles the ordinary case) and is not tested. `requests::contacts` gained a backup who has
      left refused ("not currently employed") and a fourth backup refused ("at most 3 backups"); `requests::jurisdictions`
      gained a jurisdiction name over 100 characters and a parameter whose code is not a jurisdiction code, each refused.
      `enforcement_oversight_pack` gained a critical skill held by one worker alone: the frozen pack counts at least one single
      point of failure and lists the skill by name with one holder, and still names no worker. `requests::seed_task` gained
      the four reminder tasks (pay progression, qualification expiry, engagement end, policy) run through `Tasks` with
      `as_of` and `days_ahead`, each refusing an `as_of` that is not a date and a `days_ahead` of 9999, joined by the
      coverage-expiry and rota reminders; and the early-warning sweep, oversight pack freeze and headcount snapshot each
      refusing an `as_of` that is not a date. `requests::capacity` gained the early-warning sweep through the API (`POST
      /api/early-warnings/sweep`: nothing changed since the last sweep, so nothing opened or cleared; no organization, 422);
      `enforcement::me` gained the resignation list and the payslip-query queue each refusing an unknown status.
      `requests::learning` gained a transfer that flags a manager left in the old organization
      (`manager_in_other_organization`). **Remeasured on 2026-11-21 with Redis: 97.95%** (37,301 of 38,081; 747 lines in
      127 files). That run's one failure was `checks::route_coverage`: `POST /api/early-warnings/sweep` was still listed as
      reached only through a variable, though the new capacity test now calls it by literal; the stale entry was removed and
      the check passes. A few files read a little worse than the run before though their code did not change (`app.rs`
      67 → 83, `scheduler.rs` 20 → 24, `flexible_working.rs` 19 → 23): boot and environment-dependent paths, taken here as
      the run's environment, not lost tests. A new binary `tests/event_outbox.rs` runs the service under
      `WORKFORCE_PLANNING_MANAGEMENT_EVENT_TRANSPORT=outbox` (read once per process, so its own binary): creating a worker
      writes its event to `event_outbox`, and `GET /api/events/recent` reads it back from there. No test had run the outbox
      transport before. **Correction (WPM-T598):** the `enforcement_allocations` binary added then was never added to CI;
      `ci.yml` now runs it, and `event_outbox`, and every file in `tests/*.rs` is named there (checked).
      `requests::learning` gained a role profile's description and a requirement's note over 1,024 characters refused, a
      requirement with no level refused, and a profile not from a framework with no next level. `requests::capacity` gained
      a cutover's site aliases refused (eleven names, a blank one, one over 200 characters); `enforcement_pay_gap` gained a
      policy name that is blank or over 120 characters refused. `enforcement::padr` gained a review the person signs first
      (the reviewer is the one notified to sign) and a review refused for a report who has left; both run after the
      roll-up assertions, because the roll-up counts only people employed. `requests::positions` gained a position number
      over 40 characters, a requisition refused on an abolished seat, and a seat refused a move to another organization;
      `requests::wellbeing` gained an entitlement and a pulse survey each refused when the window ends before it starts.
      `requests::privacy` gained the exact-money boundary on a query string (`amount_minor` over the range, 422) and inside a
      list (`lines[].budget_minor`, 422), and a JSON body over 2 MiB refused there (413, "request body too large", before
      any handler). `requests::rotas` gained a swap accepted twice (refused, "already accepted") and a swap refused because an
      override gave the requester's days to someone else first ("no longer on call"). `requests::learning` gained a PCF skill
      reference that is not a skill id and an ESCO selection with no occupation, each refused, and an active pairing that has
      never met listed as a stale mentorship with both names and no last session (the existing overview test asks for 3650
      days, which the view clamps to 365, and its pairing met inside that). `requests::capacity` gained a skill pool refused
      with no organization, a blank name, a description over 1,024 characters, and a name already taken.
      `requests::webhooks` gained three deliveries that cannot go: a subscription whose secret is not set ("secret not set"),
      one whose address nothing answers ("request failed"), and one switched off after the event ("subscription off", given
      up at once as `failed`). `enforcement::separation_record` gained a correction to the pay summary reference, which
      replaces the record (the export then shows one row with the new reference); the export and subject-access assertions
      now read the corrected value. `requests::capacity` gained the capacity view refused with no organization, and a
      monthly pack frozen for the capacity test's organization: it carries the pools and names the over-committed pool
      (`Engineering …`) as the constraint, by pool name only. **Remeasured on 2026-11-21 with Redis, every test passing:
      98.23%** (37,408 of 38,081; 640 lines in 123 files). `app.rs`, `scheduler.rs` and `flexible_working.rs` are back to
      67, 20 and 19, which bears out reading the previous run's higher counts as that run's environment. The matcher
      (98.75%) is not remeasured here.

## Settings renamed to `WORKFORCE_PLANNING_MANAGEMENT_*` ([production-readiness.md](production-readiness.md)), 2026-11-20

- [x] WPM-T604 (2026-11-20) **Rename every `WPM_` setting to `WORKFORCE_PLANNING_MANAGEMENT_`.** *(WPM-R278, WPM-D221)* Done:
      1,394 occurrences in 178 files, by a script that left out the changelogs, `NEWS.md`, `src/compat.rs` (edited by hand), the
      identifier `WPM_SCALE_MAX` and the owner's untracked `.vibe/` directories. `compat::env_var` reads the new name, then
      `WPM_`, then `HCM_`, warning once per variable. Where both are set the new name wins and the old one is warned about. A
      name stored under an old prefix (a webhook subscription's `secret_ref`) is read as its current name first. The two direct
      reads (`…PADR_FIRST_AFTER_MONTHS`, `…LEARNING_DUE_SOON_DAYS`) now go through `compat`. The UI's server has `withLegacy` for
      its three variables. Formatting followed the longer names (`cargo fmt`, `prettier`). **A mistake, corrected:** the
      script also rewrote the spec's own descriptions of the *old* prefix (this entry, WPM-R278, WPM-D221,
      `operations/upgrade-and-migration.md`, the service README's upgrade table), which then named the new prefix where the
      old one was meant. Each was found by searching for `HCM_`, legacy and rename beside the new prefix, and restored by hand.
      **Verified:** `compat` unit tests (6) and the UI's `legacy-env` tests (3); domain 1,230; service lib 179 (the one failure
      is `jurisdiction_neutrality`, from the owner's uncommitted `coverage_evidence.rs`); the database suites main 240/240,
      `enforcement` 20, all twelve `enforcement_*` binaries, `security` 3, `retention_schedule`, `request_log`
      (`audit_export::the_department_query_…` skipped for the clock skew of WPM-T547); clippy `--all-targets` (only the
      existing `mimalloc` warning) and `cargo fmt --check`; UI 376 unit tests, Svelte checks, lint; spec checks. **Not run:**
      CI itself, the Keycloak container suite, chaos, Playwright beyond the allocation specs, and a deployment that still sets
      `WPM_` names (the fallback is covered by unit tests only).
- [x] WPM-T605 (2026-11-20) **The last of Loco.rs: the `loco`/`loco` database credentials.** *(WPM-D183; the owner asked on
      2026-11-20)* The framework itself was replaced by `axa` in WPM-T465, and `Cargo.lock` holds no `loco` crate. What was left
      were the superuser `loco` with password `loco` in the test and demo databases, and comments that still described Loco as
      current. Changed to `postgres`/`postgres` in CI (every PostgreSQL service and `DATABASE_URL`/`ADMIN_DATABASE_URL`), the
      root and test `compose` files, `scripts/load-test.sh`, `restore-drill.sh` and `verify-db-roles.sh`, the chaos test's
      defaults, and the testing guide. Comments were reworded in the request, persona-matrix and security tests, the service's
      spec index and `deny.toml`. **Deliberately unchanged:** applied migration files (a comment edit changes the checksum and
      an existing database would refuse to migrate), the sibling repositories' real names (`…-service-with-loco`), the
      `.gitleaksignore` entries that point at old commits, and the history in changelogs, task entries and WPM-D183.
      **Verified:** a fresh PostgreSQL 18 container with superuser `postgres`/`postgres` passed `requests::allocations` (2), the
      ignored checks (2), `retention_schedule` and `enforcement_allocations`. CI itself was not run.
- [x] WPM-T606 (2026-11-20) **`axa` 0.20.0 to 0.20.1.** *The owner asked on 2026-11-20 and, asked whether to wait the five
      hours left of the two-day minimum publish age, approved the exception.* *([rust-axum-stack.md](rust-axum-stack.md))*
      0.20.1 was published at 2026-11-18T22:45Z. Its only change is that the `mail` feature requires `axa-mail` 0.1.2, so
      that `lettre` 0.11.24 is resolved (RUSTSEC-2026-0560 to 0565). WPM does not enable `mail`, and `Cargo.lock` holds neither
      crate, so no code changed. The workspace requirement is now `0.20.1`. The lock was resolved with
      `CARGO_RESOLVER_INCOMPATIBLE_PUBLISH_AGE=allow cargo update -p axa --precise 0.20.1` for this one resolve; Cargo's age
      setting was not changed, and only `axa` moved in `Cargo.lock`. **Verified:** build; service lib 179 (the one failure is
      `jurisdiction_neutrality`, from the owner's uncommitted `coverage_evidence.rs`); domain 1,230; clippy `--all-targets`
      (only the existing `mimalloc` warning); `cargo deny check` (advisories, bans, licences, sources ok); `cargo sqlx prepare
      --check`; the database suites main 240/240 (`audit_export::the_department_query_…` skipped for the clock skew of
      WPM-T547), `enforcement` 21 and `security` 3. Stopping a background coverage run to make the change left the local
      test schema half-migrated; `sqlx migrate run` completed it before the checks. **Not run:** CI, the other enforcement
      binaries, chaos and Keycloak.
- [x] WPM-T607 (2026-11-21) **CI after the 2026-11-21 push to `main`.** *(follow-up to WPM-T552, WPM-T597, WPM-T602)* The push
      `fa7d824f` cleared two jobs that were red on `main` before it (docs, coverage) and left five red. Four were already red
      on the previous run, `6d2686cc`; the fifth (`mutants`) tests only changed lines. Fixed:
      - **clippy `assert_is_empty`** in 13 domain test assertions (`agreement`, `ai_register`, `assignment`, `capacity`,
        `coding`, `consultation_register`, `coverage_evidence`, `crosswalk`, `decision_gate`) and one in
        `tests/enforcement_expenses.rs`, by `clippy --fix`. Local runs had missed them: they ran clippy without `--workspace`,
        so the domain crate's tests were not linted. This was the `api · fmt, clippy, unit tests` job and the OIDC job.
      - **The UI refused a typed aggregate under a `*_minor` key.** `assertExactMinorUnits` (WPM-T552) required a number, but
        the service sends a figure that may be withheld as `{ "status": "shown", "value": 3900000 }`, and its boundary allows
        that wrapper (`money_boundary::invalid_response_minor`). So a pay information answer failed to load in the UI, and the
        `pay-information` end-to-end test failed. The UI now accepts a wrapper when every number inside it is a safe integer;
        unit tests cover a shown and a withheld wrapper, an unsafe value inside one, and a string.
      - **The site's copy of the documents** (`docs.json`) was stale; `pnpm run sync` regenerated it.
      - **`allocation::named_read_is_audited`** audited a person reading their own allocations when they also held HR, line
        manager, resource manager or source owner standing, contrary to its own comment and to WPM-R275 ("every read of another
        person's allocations is audited"). The mutation test found the extra conditions untested. The rule is now a named read
        that is not your own; a unit test pins an HR holder reading their own as not audited.
      **Correction (WPM-T606):** its note blamed the `jurisdiction_neutrality` failure on the owner's uncommitted
      `coverage_evidence.rs`. In fact the committed file already failed it, because the test input `"GB"` had no allow-list
      entry. The entry was added before the push. **Verified locally:** `clippy --workspace --all-targets -D warnings` with
      default features and with `keycloak` clean; the domain tests (1,230) and service lib (182); the allocation request
      and enforcement tests; `cargo mutants -F named_read_is_audited`, 10 caught; UI lint, check, unit (377), and Playwright
      (537 passed, 19 skipped); the site check and `sync-content --check`. The local `cargo mutants` run wrote `mutants.out/`
      into the service directory, which was not ignored and was nearly committed; it is now in the service's `.gitignore`.
      **CI on the fix (`063f5b2f`):** every job green but the site's Playwright run, where one test picked the Welsh option
      by `hasText` and now met two, "Cymraeg" and the new regional draft "Cymraeg - Ariannin" (from `6d2686cc`). It now
      picks the option by its exact accessible name, as the file's other picker tests already did; the site's 647 tests pass
      locally.
      **CI on that (`151f80d3`):** all green but coverage, which timed out twice (a rerun too): tarpaulin's `--timeout 300`
      bounds how long one test binary may go without answering, and the instrumented `main` binary, larger by this
      session's tests, now runs past it (locally it needs 1,200, as recorded under WPM-T602). `ci.yml` now passes
      `--timeout 1200`; the job's own limit is 45 minutes.

- [x] WPM-T608 (2026-11-21) **Locale group `zh`: `zh-th` becomes `zh-tw`, and the missing role pages are added.** The owner's
      localisation run found `locales/zh-th/` (an untranslated copy of `zh-cn`, a typo for Taiwan) and no `zh-tw`.
      - `zh-th` renamed `zh-tw` and converted to Traditional characters with Taiwan wording (OpenCC `s2twp`, then
        平台, 回饋, 複製 by hand); directory slugs converted to match; the site's label is `中文 - 台灣`, its catalogue
        `src/content/locales/zh-tw.json` (`ui()` now prefers a locale's own catalogue over its language's).
      - Added `evaluate`, `for/chief-finance-officer` and `for/workforce-planning-manager` in `zh-cn`, `zh-001`, `zh-tw`
        (they existed only in `en-001`); `.locale-peer-id` added to all three in `en-001` too.
      - A language line (`語言：…`, the 11 endonyms of the owner's example) after each `zh` home's introduction, and a
        `sitemap.xml` in each `zh` locale folder (copied from the built site).
      - Picker labels: `Cymraeg - Prydain Fawr`, `English - Great Britain - Oxford`.
      - **Not done:** the other 18 locales have none of the three role pages or a `sitemap.xml`; `ja`, `ko`, `sw`, `sv`,
        `nl`, `vi`, `da`, `it` are not created. Translations are AI-written, not native-reviewed.
- [x] WPM-T609 (2026-11-21) **Locale group `hi`: the missing role pages, language line and sitemaps.**
      - Added `मूल्यांकन-सूची` (evaluate), `for/मुख्य-वित्त-अधिकारी` and `for/कार्यबल-योजना-प्रबंधक` to `hi-in`, `hi-001`,
        `hi-np`, with the shared `.locale-peer-id` values of WPM-T608 and `README.md` symlinks; rows added to each `for/index.md`.
      - A language line (`भाषा: …`) after each home's introduction, and a `sitemap.xml` in each folder (from the built site).
      - **Not done:** translations are AI-written, not native-reviewed; `hi-np` is a copy of `hi-in` without Nepali edits.
- [x] WPM-T610 (2026-11-21) **Locale group `cy`: the missing role pages, language line and sitemaps.**
      - Added `rhestr-wirio-gwerthuso` (evaluate), `for/prif-swyddog-cyllid` and `for/rheolwr-cynllunio-gweithlu` to `cy-gb`,
        `cy-001`, `cy-ar`, with the shared `.locale-peer-id` values of WPM-T608 and `README.md` symlinks; rows added to each
        `for/index.md`.
      - A language line (`Iaith: …`) after each home's introduction, and a `sitemap.xml` in each folder (from the built site).
      - **Not done:** translations are AI-written, not native-reviewed; `cy-ar` is a copy of `cy-gb` without Argentine
        (Patagonian) Welsh edits.

- [x] WPM-T611 (2026-11-21) **Locale group `ar`: the missing role pages, language line and sitemaps.**
      - Added `قائمة-التقييم` (evaluate), `for/رئيس-الشؤون-المالية` and `for/مدير-تخطيط-القوى-العاملة` to `ar-eg`, `ar-001`,
        `ar-dz`, with the shared `.locale-peer-id` values of WPM-T608 and `README.md` symlinks; rows added to each
        `for/index.md`.
      - A language line (`اللغة: …`) before each home's demo-software note, and a `sitemap.xml` in each folder (from the built site).
      - **Not done:** translations are AI-written, not native-reviewed; `ar-eg` and `ar-dz` are copies of `ar-001` without
        Egyptian or Algerian edits.

- [x] WPM-T612 (2026-11-21) **Locale group `es`: the website in Spanish, role pages, language line and sitemaps.**
      - `es-001`, `es-es` and `es-mx` had briefs, path-to-production and privacy but no home. Added a translated home
        (`index.md`, with the language line `Idioma: …`), `start/`, `lista-de-evaluación/` (evaluate),
        `for/dirección-financiera` and `for/dirección-de-planificación-de-la-plantilla`, with the shared
        `.locale-peer-id` values and `README.md` symlinks; rows added to each `for/index.md`; a `sitemap.xml` in each
        folder (from the built site). `es-es` and `es-mx` copy `es-001`; `es-mx` says "computadora".
      - Site: catalogue `es-001.json` (also used by `es-es`, `es-mx`), `es` in `i18n.ts`, the three locales in
        `HOME_LOCALES`, and the home headline in the e2e table.
      - **Not done:** translations are AI-written, not native-reviewed; `es-es` and `es-mx` have no further regional edits.

- [x] WPM-T613 (2026-11-21) **Locale group `fr`: the website in French, role pages, language line and sitemaps.**
      - `fr-001`, `fr-fr` and `fr-ca` had briefs, path-to-production and privacy but no home. Added a translated home
        (`index.md`, with the language line `Langue: …`), `start/`, `évaluation/` (evaluate),
        `for/direction-financière` and `for/direction-de-la-planification-des-effectifs`, with the shared
        `.locale-peer-id` values and `README.md` symlinks; rows added to each `for/index.md`; a `sitemap.xml` in each
        folder (from the built site). `fr-fr` and `fr-ca` copy `fr-001`; `fr-ca` says "ordinateur local".
      - Site: catalogue `fr-001.json` (also used by `fr-fr`, `fr-ca`), `fr` in `i18n.ts`, the three locales in
        `HOME_LOCALES`, and the home headline in the e2e table.
      - **Not done:** translations are AI-written, not native-reviewed; `fr-fr` and `fr-ca` have no further regional
        edits; the language line uses `Langue:` (no space before the colon) as the locale rule's pattern says, not
        French typography.
- [x] WPM-T614 (2026-11-21) **Locale group `ru`: the website in Russian, role pages, language line and sitemaps.**
      - `ru-001`, `ru-ru` and `ru-by` had briefs, path-to-production and privacy but no home. Added a translated home
        (`index.md`, with the language line `Язык: …`), `start/`, `оценка/` (evaluate),
        `for/финансовый-директор` and `for/директор-по-планированию-персонала`, with the shared
        `.locale-peer-id` values and `README.md` symlinks; rows added to each `for/index.md`; a `sitemap.xml` in each
        folder (from the built site). `ru-ru` and `ru-by` copy `ru-001`.
      - Site: catalogue `ru-001.json` (also used by `ru-ru`, `ru-by`), `ru` in `i18n.ts`, the three locales in
        `HOME_LOCALES`, and the home headline in the e2e table.
      - **Not done:** translations are AI-written, not native-reviewed; `ru-ru` and `ru-by` have no regional edits.
- [x] WPM-T615 (2026-11-21) **Locale group `bn`: the website in Bengali, role pages, language line and sitemaps.**
      - `bn-001`, `bn-bd` and `bn-in` had briefs, path-to-production and privacy but no home. Added a translated home
        (`index.md`, with the language line `ভাষা: …`), `start/`, `মূল্যায়ন/` (evaluate),
        `for/প্রধান-অর্থ-কর্মকর্তা` and `for/প্রধান-জনবল-পরিকল্পনা-কর্মকর্তা`, with the shared
        `.locale-peer-id` values and `README.md` symlinks; rows added to each `for/index.md`; a `sitemap.xml` in each
        folder (from the built site). `bn-bd` and `bn-in` copy `bn-001`.
      - Site: catalogue `bn-001.json` (also used by `bn-bd`, `bn-in`), `bn` in `i18n.ts`, the three locales in
        `HOME_LOCALES`, and the home headline in the e2e table.
      - **Not done:** translations are AI-written, not native-reviewed; `bn-bd` and `bn-in` have no regional edits.
- [x] WPM-T616 (2026-11-21) **Locale group `id`: the website in Indonesian, role pages, language line and sitemaps.**
      - `id-001`, `id-id` and `id-my` had briefs, path-to-production and privacy but no home. Added a translated home
        (`index.md`, with the language line `Bahasa: …`), `start/`, `evaluasi/` (evaluate),
        `for/direktur-keuangan` and `for/direktur-perencanaan-tenaga-kerja`, with the shared
        `.locale-peer-id` values and `README.md` symlinks; rows added to each `for/index.md`; a `sitemap.xml` in each
        folder (from the built site). `id-id` and `id-my` copy `id-001`.
      - Site: catalogue `id-001.json` (also used by `id-id`, `id-my`), `id` in `i18n.ts`, the three locales in
        `HOME_LOCALES`, and the home headline in the e2e table.
      - **Not done:** translations are AI-written, not native-reviewed; `id-id` and `id-my` have no regional edits.
- [x] WPM-T617 (2026-11-21) **Locale group `ja`: the website and every page in Japanese, language line and sitemaps.**
      - `ja-001` and `ja-jp` did not exist. Created `ja-001` in full (home with the language line `言語: …`, `start/`,
        `評価/` (evaluate), `for/` with the index and thirteen role pages in Japanese slugs, `path-to-production/`,
        `privacy/`), with the shared `.locale-peer-id` values, `README.md` symlinks and a `sitemap.xml` (from the built
        site); `ja-jp` copies `ja-001`.
      - Site: catalogue `ja-001.json` (also used by `ja-jp`), `ja` in `i18n.ts`, the two locales in `BRIEF_LOCALES`,
        `HOME_LOCALES` and `LOCALE_LABELS`, and the home headline in the e2e table.
      - **Not done:** translations are AI-written, not native-reviewed; `ja-jp` has no regional edits; the axe tests
        and the picker hover in a browser were not run for `ja`.
- [x] WPM-T618 (2026-11-21) **Locale group `ko`: the website and every page in Korean, language line and sitemaps.**
      - `ko-001` and `ko-kr` did not exist. Created `ko-001` in full (home with the language line `언어: …`, `start/`,
        `평가/` (evaluate), `for/` with the index and thirteen role pages in Korean slugs, `path-to-production/`,
        `privacy/`), with the shared `.locale-peer-id` values, `README.md` symlinks and a `sitemap.xml` (from the built
        site); `ko-kr` copies `ko-001`.
      - Site: catalogue `ko-001.json` (also used by `ko-kr`), `ko` in `i18n.ts`, the two locales in `BRIEF_LOCALES`,
        `HOME_LOCALES` and `LOCALE_LABELS`, and the home headline in the e2e table.
      - **Not done:** translations are AI-written, not native-reviewed; `ko-kr` has no regional edits; the axe tests
        and the picker hover in a browser were not run for `ko`.
- [x] WPM-T619 (2026-11-21) **Locale group `sw`: the website and every page in Swahili, language line and sitemaps.**
      - `sw-001` and `sw-tz` did not exist. Created `sw-001` in full (home with the language line `Lugha: …`, `start/`,
        `tathmini/` (evaluate), `for/` with the index and thirteen role pages in Swahili slugs, `path-to-production/`,
        `privacy/`), with the shared `.locale-peer-id` values, `README.md` symlinks and a `sitemap.xml` (from the built
        site); `sw-tz` copies `sw-001`.
      - Site: catalogue `sw-001.json` (also used by `sw-tz`), `sw` in `i18n.ts`, the two locales in `BRIEF_LOCALES`,
        `HOME_LOCALES` and `LOCALE_LABELS`, and the home headline in the e2e table.
      - **Not done:** translations are AI-written, not native-reviewed; `sw-tz` has no regional edits; the axe tests
        and the picker hover in a browser were not run for `sw`.
- [x] WPM-T620 (2026-11-21) **Locale group `sv`: the website and every page in Swedish, language line and sitemaps.**
      - `sv-001` and `sv-se` did not exist. Created `sv-001` in full (home with the language line `Språk: …`, `start/`,
        `utvärdera/` (evaluate), `for/` with the index and thirteen role pages in Swedish slugs, `path-to-production/`,
        `privacy/`), with the shared `.locale-peer-id` values, `README.md` symlinks and a `sitemap.xml` (from the built
        site); `sv-se` copies `sv-001`.
      - Site: catalogue `sv-001.json` (also used by `sv-se`), `sv` in `i18n.ts`, the two locales in `BRIEF_LOCALES`,
        `HOME_LOCALES` and `LOCALE_LABELS`, and the home headline in the e2e table.
      - **Not done:** translations are AI-written, not native-reviewed; `sv-se` has no regional edits; the axe tests
        and the picker hover in a browser were not run for `sv`.
- [x] WPM-T621 (2026-11-21) **Locale group `nl`: the website and every page in Dutch, language line and sitemaps.**
      - `nl-001` and `nl-nl` did not exist. Created `nl-001` in full (home with the language line `Taal: …`, `start/`,
        `beoordelen/` (evaluate), `for/` with the index and thirteen role pages in Dutch slugs, `path-to-production/`,
        `privacy/`), with the shared `.locale-peer-id` values, `README.md` symlinks and a `sitemap.xml` (from the built
        site); `nl-nl` copies `nl-001`.
      - Site: catalogue `nl-001.json` (also used by `nl-nl`), `nl` in `i18n.ts`, the two locales in `BRIEF_LOCALES`,
        `HOME_LOCALES` and `LOCALE_LABELS`, and the home headline in the e2e table.
      - **Not done:** translations are AI-written, not native-reviewed; `nl-nl` has no regional edits; the axe tests
        and the picker hover in a browser were not run for `nl`.
- [x] WPM-T622 (2026-11-21) **Locale group `vi`: the website and every page in Vietnamese, language line and sitemaps.**
      - `vi-001` and `vi-vn` did not exist. Created `vi-001` in full (home with the language line `Ngôn ngữ: …`, `start/`,
        `đánh-giá/` (evaluate), `for/` with the index and thirteen role pages in Vietnamese slugs, `path-to-production/`,
        `privacy/`), with the shared `.locale-peer-id` values, `README.md` symlinks and a `sitemap.xml` (from the built
        site); `vi-vn` copies `vi-001`.
      - Site: catalogue `vi-001.json` (also used by `vi-vn`), `vi` in `i18n.ts`, the two locales in `BRIEF_LOCALES`,
        `HOME_LOCALES` and `LOCALE_LABELS`, and the home headline in the e2e table.
      - **Not done:** translations are AI-written, not native-reviewed; `vi-vn` has no regional edits; the axe tests
        and the picker hover in a browser were not run for `vi`.
- [x] WPM-T623 (2026-11-21) **Locale group `de`: the website and every page in German, language line and sitemaps.**
      - `de-001`, `de-de` and `de-at` had role pages, `path-to-production/` and `privacy/` but no home, `start/`,
        evaluate page, CFO page or Workforce Planning Manager page. Added them to `de-001` (home with the language line
        `Sprache: …`, `start/`, `bewertung/`, `for/finanzleitung/`, `for/leitung-personalplanung/`), updated the `for/`
        index, pointed the AI-translation notes at `locales/en-001/`, and added the shared `.locale-peer-id` values,
        `README.md` symlinks and a `sitemap.xml` (from the built site). `de-de` and `de-at` copy `de-001`.
      - Site: catalogue `de-001.json` (also used by `de-de` and `de-at`), `de` in `i18n.ts`, the three locales in
        `HOME_LOCALES`, and the home headline in the e2e table.
      - **Not done:** translations are AI-written, not native-reviewed; the older role pages were kept, not
        re-translated; `de-de` and `de-at` have no regional edits; the axe tests and the picker hover in a browser were
        not run for `de`.
- [x] WPM-T624 (2026-11-21) **Locale group `pt`: the website and every page in Portuguese, language line and sitemaps.**
      - `pt-001`, `pt-br` and `pt-pt` had role pages, `path-to-production/` and `privacy/` but no home, `start/`,
        evaluate page, CFO page or Workforce Planning Manager page. Added them to `pt-001` (home with the language line
        `Idioma: …`, `start/`, `avaliação/`, `for/direção-financeira/`, `for/gestão-de-planeamento-de-pessoal/`),
        updated the `for/` index, pointed the AI-translation notes at `locales/en-001/`, and added the shared
        `.locale-peer-id` values, `README.md` symlinks and a `sitemap.xml` (from the built site). `pt-pt` copies
        `pt-001`; `pt-br` copies it with Brazilian spelling edits (planejamento, usuário, e-mail).
      - Site: catalogue `pt-001.json` (shared by all three), `pt` in `i18n.ts`, the three locales in `HOME_LOCALES`,
        and the home headlines in the e2e table.
      - **Not done:** translations are AI-written, not native-reviewed; the older role pages were kept, not
        re-translated; the axe tests and the picker hover in a browser were not run for `pt`.
- [x] WPM-T625 (2026-11-21) **Locale `ur-001`: the website and every page in Urdu, language line and sitemap.**
      - `ur-001` had role pages, `path-to-production/` and `privacy/` but no home, `start/`, evaluate page, CFO page or
        Workforce Planning Manager page. Added them (home with the language line `زبان: …`, `start/`, `جائزہ/`,
        `for/چیف-فنانس-آفیسر/`, `for/ورک-فورس-پلاننگ-مینیجر/`), updated the `for/` index, pointed the AI-translation
        notes at `locales/en-001/`, and added the shared `.locale-peer-id` values, `README.md` symlinks and a 19-URL
        `sitemap.xml` (from the built site).
      - Site: catalogue `ur-001.json`, `ur` in `i18n.ts`, `ur-001` in `HOME_LOCALES`, and the home headline in the e2e table.
      - **Not done:** translations are AI-written, not native-reviewed; the older role pages were kept, not
        re-translated; the axe tests and the picker hover in a browser were not run for `ur`.
- [x] WPM-T626 (2026-11-21) **Locale `da-001`: created in full in Danish, with home, language line, role pages and sitemap.**
      - `da-001` did not exist. Translated all 19 pages (home with the language line `Sprog: …`, `start/`, `vurder/`,
        `for/` and its 13 role pages, `path-to-production/`, `privacy/`) with translated slugs, the shared
        `.locale-peer-id` values, `README.md` symlinks and a 19-URL `sitemap.xml` (from the built site).
      - Site: catalogue `da-001.json` (59 keys, parity with `de-001.json`), `da` in `i18n.ts`, `da-001` in `BRIEF_LOCALES`,
        `HOME_LOCALES` and `LOCALE_LABELS` (`Dansk`), and the home headline in the e2e table.
      - **Not done:** translations are AI-written, not native-reviewed; the axe tests and the picker hover in a browser
        were not run for `da`.
- [x] WPM-T627 (2026-11-21) **Locales `it-001` and `it-it`: created in full in Italian, with home, language line, role pages and sitemaps.**
      - Neither locale existed. Translated all 19 pages into `it-001` (home with the language line `Lingua: …`, `start/`,
        `valuta/`, `for/` and its 13 role pages, `path-to-production/`, `privacy/`) with translated slugs, the shared
        `.locale-peer-id` values, `README.md` symlinks and a 19-URL `sitemap.xml` (from the built site). `it-it` copies
        `it-001` with light edits (`e-mail`).
      - Site: catalogue `it-001.json` (59 keys, parity with `de-001.json`), `it` in `i18n.ts`, both locales in
        `BRIEF_LOCALES`, `HOME_LOCALES` and `LOCALE_LABELS` (`Italiano`, `Italiano - Italia`), and the home headlines in the
        e2e table.
      - **Not done:** translations are AI-written, not native-reviewed; the axe tests and the picker hover in a browser
        were not run for `it`.
- [x] WPM-T628 (2026-11-21) **Fix-ups: `pt-br` catalogue, English `Language:` line, picker-label check.**
      - `pt-br` shared the `pt-001` catalogue, so its title and brand read "Planeamento". Added `pt-br.json` (brand
        "Planejamento de Pessoal", `Compartilhar`, `link`, `e-mail`) and registered it in `i18n.ts`.
      - Added the `Language: …` line to the four English homes (`en-001`, `en-gb`, `en-gb-oxendict`, `en-us`).
      - The Scots, Gàidhlig and Kernewek picker labels: this repository has no such locales or labels, so there was nothing
        to reword or check. `en-gb` reads "English - Great Britain" and `en-gb-oxendict` "English - Great Britain - Oxford".
      - **Not done:** translations are AI-written, not native-reviewed; the axe tests and the picker hover in a browser
        were not run.
- [x] WPM-T629 (2026-11-21) **Fix-ups: stale e2e expectations, `da` catalogue quotes, missing symlink.**
      - Added the missing `locales/en-001/for/chief-finance-officer/README.md` symlink.
      - `da-001.json` search count used escaped quotes, which the empty-string check misread; it now uses `«{query}»`.
      - e2e: the "no empty string" check ignores escaped quotes; privacy shape ignores the `locales/…` path in the
        translation note; brief counts are 13 except the three English variants (11); the root Translations line lists
        all 21 languages; the de picker button is "Sprache" and lands on `/de-001/`.
      - Full e2e run (axe included): 967 passed. **Not done:** the picker hover in a real browser by eye.
- [x] WPM-T630 (2026-11-21) **Update Lily: `svelte-headless` 0.12.0, `svelte-picker-bar` 0.8.0, `themes` 0.7.0.**
      - Bumped the three packages in `package.json` and the lockfile; `pnpm-workspace.yaml` excludes the new versions from the
        publish-age rule in place of the old ones (Lily is the owner's own library).
      - New capability in use, with no code change: the picker bar now labels the NHS themes shortly ("NHS England
        (patients)") and orders the themes as 36 generic ones, then 27 company and public-body ones, each alphabetically. The
        e2e check that expected the UK and US themes last now checks that order and the short names.
      - Not adopted, because this site has no use for them: `card` whole-card links, `statistic` change and as-of time,
        `observation-view` meter, the picker bar's time zone picker (`labels.timeZone`). The site uses only `PickerBar`
        and `Slider`.
      - Verified: build; full e2e (axe included) 966 passed on the first run, then the one stale theme-order test fixed
        and re-run alone (passes). **Not done:** a second full run; the picker in a browser by eye; publish.

- [x] WPM-T631 (2026-11-21) **Unit tests and a coverage gate for the docs site's `src/lib` (the owner's /loop, "aim for test coverage 100%").**
      - The site had only Playwright tests. Added `vitest` 5.1.1 and `@vitest/coverage-v8` (devDependencies, the UI's version) and
        `tests/unit/` for `search.ts`, `i18n.ts`, `locale-format.ts`, `site.ts` and `href.ts` (`$app/paths` stubbed): 43 tests. Extended the same day to `src/lib/server/content.ts` (the build-time content reader: link
        rewriting, dates, the Markdown renderer, readiness lists, the index and sitemaps, and the four load-time locale checks, by
        `vi.doMock` of `docs.json`): 74 tests in all.
      - Measured: **100%** of lines (267/267), statements and functions; branches 95.22% (259/272). The branches not run are
        `?? ""` fallbacks of `split()[0]`, which cannot be undefined, and a few defensive `?? ` defaults in `content.ts`;
        `vitest.config.ts` holds lines, statements and functions at 100 and branches at 95.
      - CI's `site` job runs `pnpm run test:coverage` before the build. Found by writing them: nothing wrong in the code; two of my
        first expectations were wrong (a tie order, and `Intl`'s spaced en dash in a range).
      - **Not done:** the service's remaining 1.77% and the domain's 0.33% (see WPM-T599, WPM-T602) are unchanged.

- [x] WPM-T632 (2026-11-21) **Translate the UI into the site's other locale languages (the owner: "Translate the UI into the locale languages").**
      - The UI had 13 `-001` catalogues; the repository's locales and the docs site have 21 languages. Eight languages had no UI
        catalogue: `da`, `it`, `ja`, `ko`, `nl`, `sv`, `sw`, `vi`. Each is a complete `-001` file of 3,005 keys, with the plural
        groups its language uses (CLDR), written by the AI assistant and **not reviewed by a native speaker** (a row in
        `content/locales/REVIEW.md`). Done serially, one language per commit.
      - Per language: `content/locales/<l>-001/ui.json`; the code in `LOCALES`, `LOCALE_LABELS` and `CMS_UI_LOCALE`
        (`src/lib/locales.ts`); `pnpm cms-config`; the Lily label pack glob in `src/lib/data-table-labels.ts`; the allow-list
        entries for words that are the same as English in that language (`tests/unit/untranslated.allow.json`); the locale count in
        `tests/unit/data-table.test.ts`.
      - Done: `da-001` (Danish; Lily has a `da-001` label pack and the CMS ships `da`) `it-001` (Italian; three plural forms,
        `one`, `many`, `other`, as CLDR gives it) `nl-001` (Dutch) and `sv-001` (Swedish) `sw-001` (Swahili; the CMS ships no Swahili, so it falls back to `en-US`) `ja-001` (Japanese; one plural form, `other`) and `ko-001` (Korean; one plural form) and `vi-001` (Vietnamese; updated for CLDR 49 under WPM-T664). All eight are done. The locale list and count (25) are updated in
        `AGENTS/localization.md`, the UI's `README.md`, the root `README.md` and `llms.json`; the brand names match the docs site's catalogues.
      - Verified for `da-001`, `it-001`, `nl-001`, all eight: 47 unit-test files, 417 tests pass; `pnpm check` has 0 errors; the Playwright `locale-and-chrome` spec passes (5 tests) (key parity, no English left over, label pack, review register,
        CMS config). **Not verified:** the pages read in a browser in the eight new languages; any native-speaker review (the eight are "unreviewed" in `content/locales/REVIEW.md`); the older prose that says "17 locales" in the translated `locales/*` documents.
- [x] WPM-T633 (2026-11-22) **No panic in production code.** *(AGENTS/backend-rust.md)* Clippy's `unwrap_used`, `expect_used`, `panic`,
      `unreachable`, `todo`, `unimplemented`, `indexing_slicing` and `string_slice` are now `deny` in the service and domain crate
      roots, with `clippy.toml` allowing them in tests. About 200 indexing and slicing sites and the `expect` calls in `dates`,
      `ai_register`, the cursor key and the metrics page were rewritten without a panic path. Three `expect` calls stay, each with an
      `#[allow]` and a reason, because they run once at start-up on constants (metrics registry, empty key set, logging defaults).
      Verified: `cargo clippy --workspace --all-targets -- -D warnings` is clean, `cargo fmt --check` is clean, the unit tests pass
      (183 service, 1,230 domain) and the database-backed suite passes (277). **Not verified:** the Keycloak build
      (`--features keycloak`), tarpaulin coverage after the change, and arithmetic overflow, which the arithmetic lint flagged but this
      task did not touch. `gap_sql` now zips six parallel vectors, so a length mismatch would truncate where it used to panic.
- [x] WPM-T634 (2026-11-22) **Checked arithmetic in production code, first batch.** *(spec/rust-checked-arithmetic, RCA-INT-1, RCA-INT-2, RCA-NONE-2)*
      `clippy::arithmetic_side_effects` is now `deny` in the service and domain crate roots and the binary, with tests exempt.
      589 flagged sites in 132 files were removed: counters became iterator counts or `tally::bump`; stored figures use
      `checked_*` and `tally::add`; dates use `checked_add` and `Span::try_days`. Many functions now return `Option` or `Result`
      where an overflow used to panic or wrap, and their callers answer with an error, `null` or an "unknown". The remaining
      plain operators are on values the code bounds itself, each with an `#[allow(..., reason)]`. Verified: `cargo clippy
      --workspace --all-targets -- -D warnings` is clean, `cargo fmt --check` is clean, the unit tests pass (207 service, 1,265
      domain) and the database-backed suite passes (277). **Not verified:** the Keycloak build; line coverage after the change;
      the overflow branches of database-backed handlers, which need about 2^31 rows or an overflowing stored value. **Still open
      against the RCA spec:** `saturating_*`, `wrapping_*` and `clamp` (RCA-INT-4, RCA-INT-6), `Iterator::sum` and `product`
      (RCA-AGG-1), numeric `as` (RCA-CONV-2), `#[allow]` instead of `#[expect(.. "RCA-EXC-n")]` (RCA-EXC-6), the other lints in
      RCA-ENF-1, and `overflow-checks` in the release profile (RCA-ENF-4).
- [x] WPM-T635 (2026-11-22) **Bring production code to spec/rust-checked-arithmetic (RCA), second batch.** *(follow-up to WPM-T634; RCA-INT-4, RCA-INT-6,
      RCA-AGG-1, RCA-CONV-2, RCA-EXC-6, RCA-NONE-2)* In the service and domain crates: every `saturating_*`, `wrapping_*` and
      `overflowing_*` call, every `.sum()` and `.product()`, every `.clamp()` and every numeric `as` on a production figure
      was replaced. Sums use `try_fold` with `checked_add`. Integer to float goes through `exact_float` and `metrics::exact_f64`
      (`None` above 2^53). A bound the code intends is now `checked_*` plus `unwrap_or(NAMED_CONSTANT)` with a comment; where
      the old value was an invented number it is now `None`, an error or "unknown". The arithmetic exceptions are
      `#[expect(.., reason = "RCA-EXC-2: ..")]` on one statement. **Behaviour changes:** a list `limit` of 0, or above its
      documented maximum, on the reporting, skill-gap, HR-core, webhook and ESCO lists is refused with a 422 instead of being
      capped; so are the learning windows (`days` over 365, `expiring_within_days` over 3650, `unmatched_limit` over 1000); an
      FTE outside 0..=100 is unknown (a 500 in payroll) instead of clamped; a pulse cell with an out-of-scale score is
      suppressed; display figures above 2^53 are unknown instead of rounded. **Declared fallbacks that no figure declaration
      names yet (RCA-DECL-4):** `u64::MAX` for a count past `u64` in `allocations`, `usize::MAX` for rows to read and for a
      cache entry too big to hold, `i128::MAX` for the capped echo in `training_economics::assess`. They need declarations.
      Verified: `cargo clippy --workspace --all-targets -- -D warnings` is clean, `cargo fmt --check` is clean, the unit tests
      pass (216 service, 1,289 domain) and the database-backed suite passes (the one failure, `learning_round_trip`, relied on
      the old clamp of `days=3650`; it now asks for 365 and checks 3650 is a 422). **Not verified:** the Keycloak build; line
      coverage; the overflow branches no input can reach (they need more than `usize::MAX` items). **Still open against RCA:**
      the other RCA-ENF-1 lints (`as_conversions`, `float_arithmetic`, `integer_division` and the rest), the
      `disallowed-methods` list (RCA-ENF-2), `overflow-checks` in the release profile (RCA-ENF-4), the figure declarations
      (RCA-DECL-1), and `unwrap_or_default` on the remaining 80 or so non-arithmetic sites.
- [x] WPM-T636 (2026-11-22) **Reject invalid settings and stored values; adopt RCA-ENF-2 and RCA-ENF-4.** *(RCA-IN-2 to RCA-IN-6,
      RCA-DECL-6, RCA-ENF-2, RCA-ENF-4, RCA-ENF-7; follow-up to WPM-T635)* A setting that is **supplied but invalid** now stops the
      start with an error that names it, instead of being replaced by a default or raised to a bound: the due-soon window
      (`LEARNING_DUE_SOON_DAYS`), the organization ceiling (`MAX_ORG_WORKERS`), every retention horizon (`RETENTION_DAYS` and
      `RETENTION_<KIND>_DAYS`, which were ignored for the next source or raised to the 30 calendar days floor), the two rate limits, the two key
      refresh intervals, the contracted day and the payroll stub (which was "ignored with a warning" and fell back to the example).
      An **absent** setting still takes its declared default (RCA-IN-3). `src/settings.rs::validate` checks them all once at start;
      the request path returns a 500 naming the setting if one is somehow invalid. A **stored value** out of range is now an error
      or an unknown, not a repaired value: a course's hours and levels, a skill's hours per level, the week start of the overtime
      derivation (`week_start_invalid`) and a profile's retention range below the floor (unknown). A holiday year is checked, not
      defaulted. The `reader_check` and employer-contribution readers refuse a value that is not a list of names. `clippy.toml` now
      carries the RCA-ENF-2 `disallowed-methods` and `disallowed-types` (plus `f64::clamp`), so `Iterator::sum`, `product`,
      `Option::unwrap_or_default` and the rest fail the build; sums in tests are `try_fold` with `checked_add`. `[profile.release]`
      sets `overflow-checks = true` (RCA-ENF-4). An absent group or optional text is empty, not unknown, and is spelled
      `.or_empty()` (`src/absent.rs`), never for a figure. **Behaviour changes:** a bad setting now stops the start (it used to be
      ignored); `retention_schedule` refuses a junk `RETENTION_PAY_DAYS` (the test now asserts the refusal). **Second batch (same day):** the flexible-working
      settings (decision months, requests per year, appeal days, refusal reasons), the joint-assessment pair, the pay-information
      months and `REQUIRE_PAY_RANGE` (a word that is neither on nor off was read as on), the resignation notice, the PADR lead time
      and `MAX_TOKEN_LIFETIME_SECONDS` (a typo was read as the 24-hour default) are refused at start too, through
      `settings::whole` and `settings::flag`; `0` for a decision window is refused rather than raised to 1. A running service that
      meets one anyway reads it as absent and logs an error (the token limit stays on). The health-requirements floor, the AI Act date and
      the pay-gap tiers follow. `scripts/check-checked-arithmetic.py` runs the RCA-ENF-5 and
      RCA-ENF-7 searches on production code in CI (a hit fails; `// RCA-IN-3: absent only` marks a declared default). It found one
      more: a policy's `acknowledge_within_days` was clamped at 0 and a failed date sum became 0 calendar days, so a corrupt figure made a
      reminder due on the effective day; `policy::standing` is now `None` (unknown, `null` in the API, no reminder) for it.
      **Still open:** the ABAC policy file (its default is deny, a safe fallback the owner may want to keep); a profile pair of joint-assessment
      values that does not check (stored data) still falls back to the defaults; the stored `refresher_months` and job-level
      attributes; the RCA-ENF-1 lint list in `Cargo.toml`; and the figure declarations.
- [x] WPM-T637 (2026-11-22) **Adopt the RCA-ENF-1 lint list and declare the remaining fallbacks.** *(follow-up to WPM-T636; RCA-ENF-1,
      RCA-EXC-6, RCA-DECL-1, RCA-DECL-4, RCA-CONV-1)* The crate roots now deny `allow_attributes`, `allow_attributes_without_reason`,
      `default_numeric_fallback` (all targets, tests exempt), and, outside tests, `integer_division`, `modulo_arithmetic`,
      `as_conversions`, the `cast_*` family, `checked_conversions`, `float_cmp`, `lossy_float_literal` and (service only)
      `float_arithmetic`. The domain crate keeps floats for declared statistics, checked for finiteness (RCA-FLT-2), as the spec's
      lint comment allows. **Done:** 235 literals got their type; every `#[allow]` is an `#[expect]` with a reason (49 stale ones were
      removed) and the 40 glob imports of the controller sections are explicit; divisions and remainders are `checked_div`,
      `checked_rem`, `div_euclid` or `rem_euclid` (Easter, the Hijri calendar, the credential bit list, medians and tax); `as char`
      is `char::from`; the two sqlx nullable-array casts carry a reasoned `expect`; the service's own copy of the float-to-integer
      rounding is the domain's `metrics::rounded_i64`. **Fallbacks:** 18 `unwrap_or(T::MAX)` sites became errors or unknowns (a
      stored count out of range is a server error, `len_u32`, `len_i32`, `count_usize`; a pay step that is not a position leaves the
      standing and pay unknown, not step zero; an oversight run is counted, not converted; `pay_range` no longer clamps; a
      human-capital count that does not fit is `out_of_range`; a request's latency past `u64` is not logged). The ones that are the
      correct answer are declared in [spec/figure-declarations.md](figure-declarations.md) and cite it: `page_limit`,
      `page_offset`, `people_count`, `status_index`, `cache_entry_bytes`, `cost_deviation_bp`, `investment_minor` and
      `benefit_minor` (an echo, with the verdict `Unmeasured`), `lowest_bar`. **Behaviour changes:** the PX lifetime of a cache entry
      past `u64` milliseconds is no expiry; a stored pay step below zero gives `null` progression and annual pay; a department
      headcount that does not fit `i32` stops the snapshot task. **Not verified:** line coverage after the changes. **Still open:**
      `float_arithmetic` in the domain crate (a per-crate decision), and the other `unwrap_or(0)` on conversions.

## Faster tests ([testing-and-verification](../AGENTS/testing-and-verification.md)), 2026-11-23

- [x] WPM-T645 (2026-11-23) **cargo-nextest.** At the owner's request. `.config/nextest.toml` in the service (a `database` test group that
      holds every integration-test binary to one test at a time across binaries, as `--test-threads=1` did per binary; a `ci`
      profile that reports every failure); the unit-test step and the database job in `.github/workflows/ci.yml` run through it,
      with `taiki-e/install-action` pinned to the digest already used; the testing guide lists the commands. Coverage (tarpaulin)
      and the chaos suite (`--nocapture`) are unchanged. **Verified:** all 337 database tests pass under `--profile ci`, each in
      its own process, one at a time, on a local PostgreSQL 18. **Not verified:** that CI passes with it.
- [~] WPM-T646 (2026-11-23) **Database suites in parallel.** Every test boots the app and runs the migrations, so tests cannot
      share a database in parallel: four at a time, 271 of 293 failed on `_sqlx_migrations` and deadlocks. The `parallel` profile
      runs each test in its own database, cloned from a migrated template by the nextest wrapper script
      `scripts/nextest-db.sh` (an experimental nextest feature, enabled in the config), dropped afterwards; the `shared_cache`
      tests, which share a Redis, stay one at a time. **Verified (2026-11-23, a laptop under a load average above 200 from other
      work, so the times are only indicative):** all 337 database tests pass, 293 in `main` in 247 s and 44 in the others in 42 s,
      against about 704 s for the same tests one at a time. The CI database job now runs this with four tests at a time.
      **Not verified:** CI (the runner, the Postgres service's connection limit, Redis in parallel); the job's time there. **Open:**
      tarpaulin (the 15-minute coverage job) still runs `--test-threads=1` on one database, and the same template could serve it
      only through nextest's `llvm-cov`, a different coverage tool; `cargo run -- db migrate` and `cargo sqlx prepare` still build
      the binary again (two minutes of the job).


## axa 0.23 ([rust-axum-stack](rust-axum-stack.md)), 2026-11-24

- [x] WPM-T647 (2026-11-24) **`axa` 0.23.0.** *The owner asked on 2026-11-24 and approved the exception to the minimum publish age* (0.23.0
      and `axa-test` 0.14.0 were published that morning; the resolve allowed them with `CARGO_RESOLVER_INCOMPATIBLE_PUBLISH_AGE=allow`).
      From 0.21.0 to 0.23.0 and `axa-test` 0.12.0 to 0.14.0; the resolve also moves `axa-cursor-pagination` to 0.1.3 and
      `axa-request-rate-limit` to 0.3.4. **No compile change:** WPM builds `Defaults` with `..Defaults::default()`. **One use of the new
      API:** `db` and `task` build their configuration with `Config::for_task_from_lookup`, and production no longer asks them for
      `WORKFORCE_PLANNING_MANAGEMENT_CORS_ORIGIN`, so a migration or a task in production is not refused for a setting only a server uses
      (`App::task_config`; a test shows production refuses a server without the origin and accepts a task without it). **Not adopted, and
      why:** `Defaults::request_timeout_seconds`, `cors_origins`, `hsts` and `compression` (WPM reads its own prefixed variables and sets
      them by environment, `demo` included); `AppRoutes::into_app_with` (WPM's layers are in place and tested, and moving them changes
      the order requests pass through them); `Error::with_detail` (it gives the status's reason as the `code`, where WPM's clients and
      tests rely on `validation`, `unprocessable`, `conflict`); `AppContext::for_test` (WPM's tests boot the whole app). **Verified:** fmt; clippy with every target and `-D warnings`; `cargo deny check`; all 557 service tests in the `parallel`
      profile on a local PostgreSQL. **Not checked:** CI; the keycloak feature's tests.

## Leadership continuity, cover and reorganization ([spec](leadership-continuity-and-reorganization.md), [lessons](lessons/20261124/index.md)), 2026-11-24

Proposed; the owner asked on 2026-11-24 that the lessons be recorded here. Every entry is open and none is started. The four
questions for the owner are in the topic file and are not decided. **Nothing from the source is named in any of these tasks.**

- [~] WPM-T648 (2026-11-24) **Position state history, vacancy age and freeze reasons.** *(WPM-R288, WPM-R289, WPM-D233, WPM-D234)* Builds
      on WPM-R152. **Part done (2026-11-26):** table `position_state_moves` (migrations 135 and 136: from, to, date, `start_known`,
      freeze reason, deciding role, review date, `holder_left`, actor; a trigger refuses an update or a delete), backfilled with one row
      per existing position and `start_known` false, so a post vacant before the history is `start_unknown`, never zero. Every create
      and every status move adds a row, and so does **a holder being unlinked from a post that stays approved, open or frozen**
      (`holder_left`): the vacancy starts that day, not at the last state move, which was made while the post was held. A move to
      `frozen` is refused without a reason from the list, a deciding role and a review date in the future (422); the other moves refuse
      those fields. Domain module `position_history` (pure): `check_freeze`, `vacant_since`, `age_days`, `report`.
      `GET /api/positions/vacancy-age?organization=` (`ControllerDecides` in `rules::access::READS`): open vacancies (approved, open
      or frozen, nobody holds) by cost centre in the bands 0-30, 31-90, 91-180 and 181+, `start_unknown` apart, the frozen, those with
      no review date, those past it, and **abolished posts beside them**; no holder; a cost centre with fewer live posts than the floor
      (10) is withheld for a caller who may not see holders and says so. One index, (organization, position, id), serves the report's
      filter and order. **Not done:** the cut by band and critical role (a position has neither marker yet: by cost centre only); the
      screen; a freeze's link to a change initiative (WPM-T652); listing the findings of a passed review date one by one (counted
      only); a notification when a review date passes; which holder left (WPM-T649). **Fixed after the first push (205b4ad9):** the
      route had no entry in `rules::access::READS`, the migration count in `src/migrations.rs` was not raised, and the UI's
      `openapi.json` copy was not rewritten, so three unit tests failed on that commit; the first push ran only the filtered tests.
      **Verified (2026-11-26):** 11 domain unit tests in `position_history` and all 1,300 of the domain crate; all 219 service unit
      tests; `scripts/mutants-diff.sh 390443f3` with no cap: 38 mutants, 35 caught, 3 unviable, none missed (the floor boundary, the
      overdue comparison and the band edges each have a test); the request test (history row on create, the freeze refusals,
      append-only refused by the database, unknown start, a held post is not a vacancy, a holder leaving adds a row and a vacancy, an
      unlink of nobody adds none, another organization); `cargo clippy --all-targets -- -D warnings`; `cargo fmt --check`; the repo
      checks; `.sqlx` regenerated; UI `pnpm check` and Prettier on the regenerated API copy; every database suite in one serial
      `cargo nextest run --run-ignored all` (338 passed; chaos and the feature-gated suites left out, as CI's filter does);
      `scripts/verify-db-roles.sh` (274 passed as `wpm_app`, 2 tamper tests refused). **Not checked:** the keycloak build, CI.
- [~] WPM-T649 (2026-11-24) **Holder history and continuity in critical posts.** *(WPM-R290, WPM-D233, WPM-D236)* Builds on WPM-T648. The
      owner answered question 1 on 2026-11-24: yes, for critical posts. **Part done (2026-11-26):** table `position_holders` (migration
      137: position, organization, worker, start, `start_known`, end; at most one open tenure per post), backfilled with the holders
      linked now and `start_known` false. `PUT /api/positions/{pid}/holder` closes the open tenure and opens the new one on a change
      of holder; the same holder again changes nothing. A trigger allows only closing an open tenure once and an erasure cutting its
      worker, and refuses every other change and every delete. **Erasure** cuts the worker and ends an open tenure that day, keeping the
      dates (WPM-D236, decided by the owner 2026-11-27); the subject-access export carries `position_holder_history`; the personal-data inventory lists the
      table. `GET /api/positions/{pid}/holders` (`Privileged` in `rules::access::READS`): one post's tenures and its continuity
      over 36 months (tenures, days held, days empty), counted from the day the post's history begins when that is later and saying
      so (`complete`). Pure core: `position_history::continuity` (half-open days, overlaps merged, a same-day tenure is a holder with
      no day, a total that does not fit is unknown). No route counts the posts a person has left. **Built 2026-11-27:** the report for **critical posts**,
      `GET /api/positions/critical-continuity?organization=` (`ControllerDecides`): by cost centre, by band and all together, the
      posts, tenures, days held and days empty in 36 months, posts held today and posts whose history is shorter than the window;
      a group under the floor (10) is withheld for every caller and `suppression::with_total` withholds its complement (pure core
      `position_history::critical_report`; 3 domain tests, 1 request test). The screen: `/positions` shows the report and one seat's
      holders (hidden on a 403). **Not done:** the kind of cover on a tenure (WPM-T651); a retention schedule of its own under the staff-record
      rule (erasure only for now); a view for the post's line manager (privileged callers only); the screen; an erasure of a holder
      of a post in a vacant state does not add a `holder_left` row, so that post's vacancy age counts from its last state move.
      **Verified (2026-11-26):** 5 new domain unit tests (15 in `position_history`, 1,304 in the domain crate); 1 new request test
      (tenures opened, unchanged and closed, a person holding twice, four changes refused by the database, the per-post read and its
      404, the export, erasure keeping the count and naming no one); the 6 other position request tests; all 219 service unit tests
      and the 16 checks (the inventory rewritten with the new table); clippy with every target and `-D warnings`; fmt; `.sqlx` and
      the UI's API copy regenerated; `scripts/mutants-diff.sh 390443f3`: 50 mutants, 46 caught, 4 unviable, none missed; every
      database suite in one serial `cargo nextest run --run-ignored all` (339 passed); `scripts/verify-db-roles.sh` (275 passed as
      `wpm_app`, 2 tamper tests refused). **Not checked:** the keycloak build, CI.
- [ ] WPM-T650 (2026-11-24) **Requisition status history, drafted to accepted.** *(WPM-R292, WPM-R1, WPM-D234, WPM-D235)* The owner asked on
      2026-11-24 that WPM track a requisition's status changes. New tokens `proposed`, `funded`, `evaluating` and `accepted` beside
      today's `draft`, `open`, `interviewing`, `offer`, `filled`, `cancelled` (the old tokens keep their meaning; "advertising" and
      "extending offers" are labels); the legal transitions in the domain crate's `lifecycle.rs` and the token list in `tokens.rs`;
      an append-only history (from, to, date, role, reason on a return or cancellation); time in each stage and from draft to
      filled; funded, unfilled and waiting by stage; `funded` needs the post's funding recorded. The three new stages are a setting,
      off for an existing deployment (the owner decided so on 2026-11-24). Updates WPM-R1's lifecycle,
      `talent-acquisition.md` and the glossary. Not started.
- [ ] WPM-T651 (2026-11-24) **Temporary cover with a whole length.** *(WPM-R291, WPM-D131)* Builds on the acting-up tasks WPM-T338–T344: the
      three distinct categories `acting_up`, `secondment` and `interim` (never merged: each defined in the glossary and shown
      separately beside the total); total time covered per post across renewals and people; the plan that ends each arrangement;
      WPM-D131 for all three. The owner answered question 2 on 2026-11-24: yes, built together with WPM-T338–T344, as three
      distinct categories (the owner's refinement). Not started.
- [ ] WPM-T652 (2026-11-24) **The reorganization clock.** *(WPM-R293)* Builds on WPM-T648. Announced date, promised decision date with a
      history of moves, posts affected, linked freezes; ending an initiative asks for an answer to each hold and a plain message that it
      has ended; at least two options before the decision, one of them keeping the current structure. Not started.
- [ ] WPM-T653 (2026-11-24) **Pulse themes that get an answer.** *(WPM-R294, WPM-D20)* Themes written by a person, an answer, owner role, date and
      link for each; unanswered and overdue themes; a repeated question compared over time with the floor at each point; a new pulse
      shows the last one's unanswered themes. No free text stored. Not started.
- [ ] WPM-T654 (2026-11-24) **Sustained, not only done.** *(WPM-R295, WPM-R66, WPM-R67)* One named workforce measure, a starting value and later
      dates on an initiative, a pulse answer or a programme; `held`, `not held`, `not measured`; no success rate. Not started.
- [ ] WPM-T655 (2026-11-24) **Authority stated beside accountability.** *(WPM-R296, WPM-R201, WPM-R202)* One vocabulary of what a post may decide, a
      limit and a confirmation date, shared with deputies; posts with people to manage and no statement; a statement grants
      nothing. Not started.
- [ ] WPM-T656 (2026-11-24) **A minimum offer for every manager.** *(WPM-R297, WPM-R189)* Builds on WPM-T331. A deployer-set list; coverage by unit
      (current, overdue, unknown); new managers with nothing arranged; the 360 offered to senior roles, floor of three. Not started.
- [ ] WPM-T657 (2026-11-24) **Succession that is ready to use: two additions.** *(WPM-R197–R200)* To WPM-T338–T344: coverage of posts now under
      temporary cover (a vacant critical post with no ready successor first), and a floored count of the reasons internal people
      give for not wanting a role, from a closed list they may skip. Readiness stays a person's judgement (WPM-D128). Not started.
- [ ] WPM-T658 (2026-11-24) **Where to raise a concern: a directory and counts.** *(WPM-R298, WPM-D232)* A directory of routes in every locale, a pulse
      question, and counts entered by each route's owner with `unknown` where none was entered. WPM holds no concerns and links none
      to a worker. The owner answered question 4 on 2026-11-24: the directory is enough for now. Not started.
- [ ] WPM-T659 (2026-11-24) **Who may read the span measure.** *(WPM-R290; [spec](leadership-continuity-and-reorganization.md#also-checked-and-recorded))*
      `GET /api/workforce-intelligence/overview` lists each manager's name with their direct reports, takes no caller and applies no
      `mask`, and the reference policy's last rule lets any signed-in caller read it. The owner decides: say in the specification that
      it is for every signed-in reader (beside the span measure in [workforce-measures.md](workforce-measures.md)), or narrow the read
      to HR and the line and add a test. Found by reading on 2026-11-24; no request was made to confirm it on a running service.
- [x] WPM-T660 (2026-11-26) **A critical-role marker and a band on a position.** *(WPM-R255, WPM-R288, WPM-R290, WPM-D237)* The owner
      decided on 2026-11-26 that positions carry both. Migration 138: `positions.critical` (default false) and the grade
      `grade_scale`, `grade_band`, `grade_pay_point` (a check keeps scale and band together and a pay point from 1). `critical`
      is set on `POST` and `PUT /api/positions` (left out, an update keeps it) and audited when it changes.
      `PUT|DELETE /api/positions/{pid}/grade`: the scale and band must be published and a pay point is a step of the band
      (`rules::position::resolve_grade`); `DELETE` of none is 404; audited with the grade, never an amount. The vacancy-age report
      (WPM-T648) adds `bands` (an ungraded post is in `unknown`, never in a band) and `critical` (the critical posts together,
      `null` when none is marked), each with the same floor; its groups are now named `group`. `band_label` and
      `report_by_band` are exempt from the scoring register with their reasons (posts, not people). This is the grade part of
      WPM-T558 too. **Not done:** the establishment by band and pay point (WPM-T558); a grade on an assignment (WPM-R255); the
      screen; the critical-post continuity report (WPM-T649). **Verified (2026-11-26):** 3 new domain unit tests (1,307 in the
      domain crate, the scoring guard among them); 1 new request test (the marker on create, kept and cleared on update; the grade
      refused for an unknown scale, band or pay point, set, listed and cleared, a second clear 404; the report by band with an
      ungraded post in unknown; the critical group and its absence) and the 7 other position request tests; all 219 service unit tests
      and the 16 checks; `scripts/mutants-diff.sh 3a6fef19`: 16 mutants, 11 caught, 5 unviable, none missed; clippy with every target
      and `-D warnings`; fmt; `.sqlx`, the UI's API copy and its types regenerated; UI `pnpm check`; every database suite in one serial
      `cargo nextest run --run-ignored all` (340 passed); `scripts/verify-db-roles.sh` (276 passed as `wpm_app`, 2 tamper tests
      refused). **Not checked:** the keycloak build, CI.
      **2026-11-27, the screens and the rest of WPM-T649 and WPM-T558, verified:** 1,310 domain unit tests (3 new, the critical
      report and its complement); 2 new request tests (the establishment by band and pay point with the critical report withheld under
      the floor; an assignment's grade refused, set, kept by a change, replaced, exported) and the 15 other position and assignment
      request tests; 219 service unit tests; 16 checks; `scripts/mutants-diff.sh abeeb87c`: 3 mutants, 1 caught, 2 unviable; clippy and
      fmt; the UI: `pnpm check` (0 errors), `pnpm lint`, 417 vitest (the path-map test now covers every position call, which it had
      not), 7 Playwright tests in `positions.spec.ts` (2 new) and axe on `/positions` light and dark with the new panels stubbed;
      screenshots at 1280 px light and 390 px dark read by eye, no page overflow. 46 strings in 21 locales, machine-translated, not
      reviewed by a native speaker. **Fixed on the way:** `values.reorganization`, `values.funding` and `values.demand_review`, which
      WPM-T648's freeze reasons needed and whose absence had failed `untranslated.test.ts` since 205b4ad9 (the UI suite was not run
      then); the accessibility fixture's seats now carry `overtime_status`; the day counts say "calendar days" (`check-days.py`).
      Every database suite in one serial `cargo nextest run --run-ignored all` (342 passed); `scripts/verify-db-roles.sh` (278 passed
      as `wpm_app`, 2 tamper tests refused). **Not checked:** the keycloak build, CI.
- [x] WPM-T661 (2026-11-27) **axa-cursor-pagination 0.1.4: a page a rule filters row by row reads on until it is full.** *The owner
      asked on 2026-11-27 and approved the exception to the minimum publish age* (0.1.4 was two hours old; `cargo update -p
      axa-cursor-pagination` with `CARGO_RESOLVER_INCOMPATIBLE_PUBLISH_AGE=allow`). *(WPM-R241, WPM-D189)* New in 0.1.4:
      `CursorPage::fill(max_scan, fetch, keep)` and `next_link_at`. **Adopted:** `controllers::filled` wraps `fill` for a fetch
      that gives each row's view or `None`, with `scan_budget` of ten pages (at most 5,000 rows a request). `GET
      /api/flexible-working`, whose rows a record policy shows row by row (privileged or the worker's manager), and `GET
      /api/conversion-plans`, whose rows the rules keep only with a plan or a flag, now read in batches of a page and one row in the
      list's order rather than the whole table with a lookup per row; the organization filter of the second moved into SQL. `GET
      /api/expenses`, `/api/movements` and `/api/resignations`, whose conditions are all SQL, now read their page with `LIMIT` and
      `OFFSET` and answer with `window.respond`: exact, and no whole-table read. `paged_vec` is gone. **Behaviour a client may
      notice:** a caller who may see fewer than one row in ten of a filtered list can get a page that is short with a next link, where
      the whole-table read filled it; that says only that rows were skipped. **Not changed, and why:** `/api/announcements` sorts by
      its feed order in Rust after its audience rule, so a batch read in SQL order would page a different order; `/api/allocations`
      reads one organization's people under the ceiling (WPM-R120) and filters them by the window in memory. Both keep `page_offset`.
      **Verified:** 3 new unit tests of `filled` (a page of the even rows is full and the next starts after its last row; a caller who
      sees nothing reads exactly the budget and gets an empty page with a next link; the existing paging tests now run through
      `filled`), 12 in `controllers::tests`; a new step in `tests/enforcement_flexible.rs` (the manager's pages of one are full though
      a hidden request sorts first, each request once, the hidden one never shown); the request tests of the five lists; 220 service unit tests, 16
      checks, 1,310 domain tests; clippy with every target and `-D warnings`; fmt; `cargo deny check`; `.sqlx` regenerated; every
      database suite in one serial `cargo nextest run --run-ignored all` (342 passed); `scripts/verify-db-roles.sh` (278 passed as
      `wpm_app`, 2 tamper tests refused). **Not checked:** the keycloak build; CI.
- [x] WPM-T662 (2026-11-27) **`axa` 0.24.1.** *The owner asked on 2026-11-27 and approved the exception to the minimum publish age*
      (`axa` 0.24.1 and `axa-test` 0.15.1 were 24 minutes old; `cargo update -p axa -p axa-test` with
      `CARGO_RESOLVER_INCOMPATIBLE_PUBLISH_AGE=allow`). From 0.23.0 and `axa-test` 0.14.0. **No code change:** `axa`'s changelog
      says 0.23.1, 0.24.0 and 0.24.1 add and change nothing a service calls, and the build agrees. **Also:** `cookie` 0.18.2 to
      0.18.3, now past the publish age without an exception, and the `RUSTSEC-2026-0594` ignore removed from `deny.toml` as its
      own note asked. **Adopted (2026-11-27):** `Cli::environment` and `Tasks::run_or_list` in `App::run`, each the same as the code it
      replaced (the task list prints the same tab-separated lines; `parse_vars` is no longer imported). **Not adopted, and why:**
      `cli::answer` and `Cli::config`, because WPM's `check` and `health` answer from WPM's own config, read from its prefixed
      settings and old names (`App::config`, `App::task_config`), which `axa`'s defaults do not know; `Settings::retired` and
      `Settings::refuse` (0.23.1), because WPM-D221 rejects refusing to start for an old setting name: it is honoured with a warning. **Verified:** clippy with every target and `-D warnings`; `cargo deny check`; 220 service unit tests;
      the 16 checks; every database suite in one serial `cargo nextest run --run-ignored all` (342 passed);
      `scripts/verify-db-roles.sh` (278 passed as `wpm_app`, 2 tamper tests refused). **Not checked:** the keycloak build; CI.

## Release image verification

- [x] WPM-T663 (2026-11-28) **Build and exercise the API image before release.** *(WPM-R77, WPM-R87)*
      Copy the SQLx migrations and declared Cargo benchmark into the builder and exclude local Cargo output
      from the Podman context. Run the existing CI baseline scan against the built image after it has migrated
      a scratch database, answered the readiness probe, and refused an unsigned workers request.
      **Verified locally:** Podman built the locked release binary and the final image. Its default command in demo mode
      applied all 139 migrations to an empty PostgreSQL 18 database, answered ready, reported sign-in enforced,
      and returned HTTP 401 for an unsigned workers request. The same image in production mode passed
      `scripts/check-mcp-flow.mjs` with a synthetic key and its packaged reference policy, including a signed-in read.
      **Not run locally:** the hosted CI workflow and its ZAP scan.

## Vietnamese count messages

- [x] WPM-T664 (2026-11-28) **Supply both Vietnamese plural forms.** *(WPM-R214, WPM-D143)*
      Each of the nine Vietnamese count messages supplies `one` and `other` with its original placeholders.
      Chromium checks the requirement count at 0, 1, and 2 on the Vietnamese CPD page.
      **Verified:** the plural suite first reported nine missing forms on Node 26.13.1 (ICU 79.1, CLDR 49).
      After the fix, all 417 UI unit tests passed, as did the 14 CPD requirement and locale-switch browser tests on the
      production build. Svelte check reported zero diagnostics, and lint passed. Professional review of the wording
      remains open under WPM-T155. The full browser suite and hosted CI were not run.

## Retry a failed archive restore

- [x] WPM-T665 (2026-11-29) **Roll back an incomplete archive import.** *(WPM-R89, WPM-D63)*
      `scripts/restore.sh` uses one PostgreSQL transaction for the archive and checks a supplied ledger is readable
      before import. Replay follows commit. If replay fails, the script exits with the task's error status and directs
      the operator to resume replay offline. The CI restore drill creates a conflict during index creation, checks
      that zero public tables remain, removes the conflict, and retries on the same database.
      **Verified locally:** before the change a failed primary-key restore left the previously loaded row in place.
      After the change the encrypted PostgreSQL 18 drill passed, including the missing ledger check, all 189 table
      checksums, 139 migrations, the audit-chain head, and the restored service returning 404 for the erased worker.
      A separate restore with a malformed ledger exited with the replay error after import, kept all 139 migrations,
      and completed replay after the ledger was corrected. ShellCheck passed on both scripts.
      Hosted CI and recovery on a deployment-sized database were not run.

## Production-readiness audit of 2026-11-25 ([audit](../docs/audits/production-readiness-2026-11-25.md)), open items

Items 1, 7 and 9 of the audit are WPM-T663, WPM-T665 and WPM-T664. The seven below remain open. Items 2 and 3 share one run-loading convention
(WPM-T666 first); items 4 and 5 share one data model (WPM-T668 first). The independent review source is not named.

- [ ] WPM-T666 (2026-11-29) **One organization boundary across payroll runs.** *(WPM-R13, WPM-D5)* Pilot blocker. The payroll list filters by the caller's
      organizations, but run detail loads by id alone, and create, calculate and the lifecycle transitions lack the check the two statutory-check handlers
      have. Use the existing organization-scope helper for the submitted organization on create and for the owning organization on every run-specific read
      and write; state any deployment-wide service authority explicitly; keep payslip masking and self-service. **Acceptance:** an enforcement test with two
      unrelated organizations, inherited membership, an authorized reader and an authorized writer: list and detail agree, an out-of-scope operation returns
      the specified 404, and a refused write changes no run, payslip, audit entry or event. Settle any ambiguity in `spec/auth.md` in the same change.
- [ ] WPM-T667 (2026-11-29) **Serialize payroll calculation, approval and reopening.** *(WPM-R13)* Builds on WPM-T666. `calculate_run` and `run_transition`
      validate the state before the write transaction and update by run id alone, so two operators can approve and reopen the same calculated run and both
      commit. Lock the scoped run row first (or use a conditional transition that rolls back every dependent write); keep transition, slips, audit and outbox
      in one transaction. **Acceptance:** with two connections and distinct idempotency keys, competing approve and reopen give one legal transition, one
      audit entry and one event; overlapping calculations cannot replace approved slips.
- [ ] WPM-T668 (2026-11-29) **A committed action survives a lost response.** *(WPM-R132)* The business transaction can commit before the idempotency
      response is stored; if storing fails, the claim is deleted and a retry repeats the action. Takeover (after 300 seconds) reads and deletes in separate
      statements, and completion names the claim only by caller and key. Start with one non-repeatable command (opening a payroll run): persist a durable
      command receipt in the same transaction as the mutation, give claim owners a generation (conditional ownership), then list the other keyed mutations
      and state which have the same guarantee. **Acceptance:** drop the response after commit and overlap two recoveries: a retry resolves to the same
      resource with one mutation and one event; clash, in-progress and pre-commit-failure behaviour unchanged. The 256 KiB response limit stays a documented
      exception.
      **Done 2026-12-02 (first slice):** each claim has an owner token (migration `000140`); storing or releasing a response is conditional on it, so a
      stalled request cannot overwrite or delete a successor's claim. Opening a payroll run (`POST /api/payroll-runs`) stores its replay response in the
      same transaction as the run, and rolls back with a 409 if the claim was taken over. Tested: the run and its receipt share one transaction id; a stale
      owner stores nothing. **Done 2026-12-02 (generic slice):** the shared audit write (`db::audit`) stamps the keyed request's claim as committed in the change's own
      transaction (migration `000141`, a task-local claim set by the middleware), so any audited change leaves the mark. A retry that finds a
      committed claim with no stored response gets `200`, `Idempotent-Replayed: true` and `{"committed":true,...}` at any age, and the action is
      not run again; a committed claim is never released or taken over. This also covers the oversized-response case. Tested: the stamp lands in
      the change's transaction, and a lost response (cleared and aged in the table) is answered twice with one change. The recovered answer has no
      original body; the caller reads the resource. **Not done:** a change with no audit entry has no mark (the audit invariant, WPM-R16, says every
      change has one; no scan yet checks keyed routes); takeover still reads then deletes in two statements for an uncommitted claim (the delete
      is conditional on staleness and on no commit); no test drops a real in-flight response or races two recoveries; two mutations that
      each audit twice are not specially treated.
- [ ] WPM-T669 (2026-11-29) **Replay data expires when nobody is calling.** *(WPM-R132, WPM-D9)* Builds on WPM-T668. The expiry delete runs only when the next
      keyed mutation arrives, so an idle installation keeps replay copies of personal-data responses past the retention schedule's one calendar day, and they
      enter backups. Minimize stored response content, enforce logical expiry on read, and delete physically from the scheduler; agree a measurable deadline
      and document it for downtime and after restore. **Acceptance:** the maintenance entry point removes expired synthetic rows with no keyed request in
      between (rows checked directly), fresh receipts survive, and cleanup lag is exposed without identities or response data.
      **Done 2026-12-02:** a scheduled `idempotency_purge` task (hourly) deletes expired rows with no keyed request between; an expired row is never
      read (the read filters on the keep period); the task prints deleted, remaining and the cleanup lag in seconds, naming no caller, key or response.
      Tested with synthetic rows checked directly. **Not done:** minimizing stored response content; the lag is task output, not yet a metric; the
      downtime-and-restore deadline is not yet written in `spec/backup-and-restore.md`'s terms.
- [ ] WPM-T670 (2026-11-29) **The pay period matches the calculation.** *(WPM-R13)* Creation accepts any ordered dates; overtime follows the interval but base
      pay is a monthly amount, so a seven-day run gets a full month. Owner decision needed on the supported calendar; the smallest change accepts complete
      calendar months only and says so in the API and UI. Other frequencies need explicit proration and deduction rules. **Acceptance:** tests for February in
      a leap year, a full month, a partial month and a period crossing month end; stored nonmonthly runs handled, finalized records untouched; the
      illustrative tax source stays visible in every supported flow.
- [ ] WPM-T671 (2026-11-29) **A signed-in browser journey in release verification.** *(WPM-R87, WPM-R77)* After WPM-T663. Neither the default Playwright suite
      nor the live suite shows the browser through the deployed SvelteKit server, token exchange, API authorization and database with enforcement on.
      Add a short journey on the deployable UI and API with the selected identity integration and synthetic data: sign in, read one's own record, one
      authorized write, confirm the audit event, sign out; include one organization-scoped refusal and one expired-session recovery. **Acceptance:** the
      job fails if it skips, uses demo authentication or stubs the API; redacted results are kept against the tested commit and image digest.
- [ ] WPM-T672 (2026-11-29) **Measure planning memory against workforce size.** *(WPM-R142)* `people_by_department` expands each SQL count into one `Person`
      per worker (a single group can be 200,000 entries) while the module comment says memory follows distinct groups. Measure first; keep counts in the
      projection if the numbers justify it, and prove the weighted calculation equals the current one across contract types, FTEs, end dates, unknowns and
      overflow. **Acceptance:** same seed and hardware, peak resident memory, p95, errors and concurrency recorded for both versions in `BENCHMARKS.md`; the
      public path-to-production page, which still says a 10,000-worker planning ceiling, states the measured workload and date.

## Lessons from DHCW's roadmaps repository (proposed 2026-11-29, [lessons](lessons/20261129/index.md))

Requirements WPM-R299–R301 and decisions WPM-D238–D241 are in [browser-session-and-key-hardening.md](browser-session-and-key-hardening.md).
T673–T676 and T678 are partly built; T677 open; T679–T680 proposed; T677 and the remaining open decisions are the owner's.

- [~] WPM-T673 (2026-11-29) **The interface proves a state-changing request is its own.** *(WPM-R299, WPM-D238)* **Part done (2026-11-29):** pure core
      `src/lib/server/same-origin.ts` (`checkSameOrigin`, `checkBodyType`); the API proxy calls it first, the demo path included, reads a body once and
      refuses a type other than JSON with `415` before any token exchange, and logs the method and path only. `Sec-Fetch-Site` wins over `Origin`; both
      missing is refused; `GET` and `HEAD` pass. The own origin is `WORKFORCE_PLANNING_MANAGEMENT_PUBLIC_URL`, which is **required when `APP_ENV=production`**
      (owner's decision, 2026-11-29; `publicUrl` in `src/env.ts`, checked at build and at start, and any non-http(s) value refused everywhere), else the
      request URL's origin. SvelteKit 3.4.1's own origin check covers form content types only, so `/signout` and the sign-in form have
      it and the proxy did not. **Verified:** 21 new unit tests (the public URL's four cases; the method by site matrix, `Origin` alone, look-alike hosts, the body type, the proxy
      refusing with the cookie present and forwarding nothing, the demo session); three idempotency tests now send `Sec-Fetch-Site: same-origin`, as a
      browser does; mutation check: with the guard disabled 10 of the 17 fail; 438 unit tests, ESLint and svelte-check (0 errors) pass; a build and a start with `APP_ENV=production` and no URL are refused, and with it set the build passes; two Playwright specs
      that write (skills, pay-range) pass. **Route table (2026-11-30):** `tests/unit/get-changes-nothing.test.ts` (5 tests) is a static walk of `src/routes` and `hooks.server.ts`: calls that start, finish or end a session appear only in the sign-in form action, `/signout` (POST only) and the two sign-in return loads (`/verify`, `/verify/sso`, the one named GET exception); no other route sets a cookie but the language choice. Mutation check: a session call added to a GET route fails it. It is a source check, not a run: it does not prove the API's own GET routes change nothing. **Browser test (2026-11-30):** `tests/e2e/same-origin-proxy.spec.ts` (3 tests, real Chromium, the real proxy route, nothing stubbed): a form on another port of `localhost` (same site, different origin) and on `127.0.0.1` (another site) posts to `/api/proxy/workers` with the session cookie set and gets `403`; a same-origin JSON POST is not refused for its origin. **Finding:** the `403` there is SvelteKit's own check (a form body is a type it covers; plain-text "Cross-site POST form submissions are forbidden"), which answers before the proxy's guard. A browser cannot send another origin's JSON without a preflight the proxy never grants, so no browser test can reach WPM's own guard; the unit tests do. The proxy's guard is therefore defence in depth for old browsers, `Origin`-less clients and a framework change, and the browser test pins the outcome, not the layer. **Not done:** where the
      single-use sign-in return is bound (the sibling authentication service); trying `SameSite=Strict`; the threat model's T14 reassessed with the test cited (WPM-T675). **Not tested:** a deployment behind a proxy that rewrites `Origin`.
- [~] WPM-T674 (2026-11-29) **A key rollover does not stop sign-in.** *(WPM-R300, WPM-D239)* Pure core first: a refetch policy (cooldown, shared flight, keep
      on failure) with an injected clock and key source, used by the OIDC backend and the PASETO key URL. Measure how long a real rollover leaves the old
      key published before choosing the cooldown and timeout, and make both settings, documented in [auth.md](auth.md) and the runbook. **Acceptance:** the
      five cases in WPM-R300, none using a fixed pause; the existing `unknown_kid_is_401` test still refuses a `kid` no refetch finds.
      **Part done (2026-11-29):** the gate (`src/auth/key_refetch.rs`), both backends, the middleware and extractors, and the setting `..._KEY_REFETCH_COOLDOWN_SECS` (default 60; 0 off) are built. Verified: 51 auth unit tests (PASETO build) and 52 (Keycloak build) pass; clippy clean on both; a mutation check (cooldown test removed) fails 6 of the gate's tests. **Not done:** the 60 s cooldown and 5 s timeout are WPM's starting values, not measured against a real Entra or Keycloak rollover; no test drives the HTTP middleware end to end with a rolled key; the PASETO fetch's own internal timeout is unmeasured.
- [~] WPM-T675 (2026-11-29) **The threat model covers the browser session.** *(WPM-R121)* Builds on WPM-T673. Section 5 of
      [threat-model.md](governance/threat-model.md) leaves "the interface's session handling" out and T14 says "not assessed". Add rows for the sign-in return,
      the session cookie, the token exchange and cache (WPM-T264), the proxy and the demo path; give each row one of five dispositions
      (mitigated and the test that keeps it so, mitigated by design and its task, accepted risk, pending, under review); change `Control as built` rows
      that cite no test to cite one or to say none. The public-gaps question is answered (owner, 2026-11-30: private-first now) and recorded in `SECURITY.md` 2.2.0 §6 and the model's header; the rows still to write must follow it. **Acceptance:** every `mitigated` row names a test that exists (a check script reads the names); no row says "not assessed".
      **Part done (2026-11-30):** T14 reassessed with its tests cited; rows T25 (sign-in return), T26 (session cookie), T27 (token exchange and cache), T28 (proxy), T29 (demo path) added; the session handling is out of section 5's list; T2 now cites the key refetch; the private-first rule is recorded in `SECURITY.md` 2.2.0 §6 and `security.txt`. Dispositions are in the Gap column's wording, not yet a column of their own, and rows T1 to T13 and T15 to T24 are not yet given one. **Not done:** the check script that reads the test names; a standing check that each cited test file exists.
- [~] WPM-T676 (2026-11-29) **Tests wait on state.** *(WPM-D240)* Replace the fixed pauses: `tests/chaos.rs` (two sleeps), `tests/requests/audit_chain.rs` (a
      hold, kept as a named exception with its reason), and the UI's `skills.spec.ts` and `pay-range.spec.ts` (`waitForTimeout(300)`, both asserting that
      nothing was sent: wait on the next response or a sentinel), `tests/unit/role-picker.test.ts` (a 300 ms timer). Add the lint rules: clippy
      `disallowed_methods` for the sleep functions in test targets, and an ESLint restriction for `waitForTimeout` and timers in test files, each with the
      exceptions in the rule. A bounded poll that checks a state is allowed. **Acceptance:** the suites pass ten times in a row under CPU throttling with
      no retry; the rules fail on a sleep added to a test; the exceptions are listed in one place.
      **Part done (2026-11-30), the UI:** `role-picker.test.ts` settles by turns of `tick()`, not a timer; `skills.spec.ts` waits for the dialog it dismisses; `pay-range.spec.ts` asserts after the third letter that no request carried a shorter currency; `contingent.spec.ts` polls the field's validity; ESLint (`no-restricted-syntax` on `waitForTimeout` and `setTimeout` in `tests/`) fails a sleep added to a test (checked with a planted one). The one exception, `page-shots.spec.ts` (animations settle, no state says so), carries its reason in an `eslint-disable-next-line`. Verified: lint clean; skills, pay-range and contingent specs pass (9 and 18). **Part done (2026-11-30), the Rust side:** `clippy.toml` disallows `tokio::time::sleep` (WPM-D240); the six uses carry `#[expect(clippy::disallowed_methods, reason = ...)]`: the schedule's wait, the auth-off reminder, a bounded poll in `paseto.rs`, the injected latency and the poll in `chaos.rs`, and the named hold in `audit_chain.rs`. Verified: clippy on all targets clean (it warned on exactly those six before the attributes); 235 library tests pass. **Not done:** the ten runs under CPU throttling; the full integration suites were not run. **Re-read (2026-11-30):** the two `chaos.rs` sleeps are the injected fault and a bounded poll under a 15 s deadline, both allowed by WPM-D240 and already carrying their reasons; no pause is left to replace. What remains is only the ten throttled runs.
- [ ] WPM-T677 (2026-11-29) **Entra guidance a DHCW reviewer would ask for, and the supplier-assurance row.** *(WPM-R269, WPM-D222)* Builds on WPM-T574. In
      [entra-sign-in.md](operations/entra-sign-in.md) say that email is never a key (the person is `oid`), that a token's `tid` names the directory and not
      an organization (membership comes from WPM's own organization data), that only the deployer's single-tenant issuer is accepted and never `common`
      or `organizations`, and what to do about guest accounts. **Find first** which claim, if any, tells a guest from a member on an access token; do not
      assume one. Update the "NADEX" row in [supplier-assurance.md](supplier-assurance.md) when the primary source is read. **Acceptance:** each statement
      is covered by a test or marked "the provider's"; the guide says what was not tested.
- [~] WPM-T678 (2026-11-29) **Ids a script counts, and guides that are a rulebook.** Extend `scripts/status.py` (or a sibling) to compute the next free
      WPM-R, WPM-D and WPM-T from `spec/` and to fail `--check` when [`AGENTS/spec-driven-delivery.md`](../AGENTS/spec-driven-delivery.md) names different
      ones; replace the hand-edited paragraph of taken ranges with a pointer to the topic files, since each topic file already lists its own. Add to
      [docs-and-agent-files.md](../AGENTS/docs-and-agent-files.md) the test "could a competent agent arrive at this by reading the code and docs the task
      already takes them through?" if the owner agrees (lessons, question 3). **Acceptance:** `status.py --check` fails on a deliberately stale line; the
      guide's id paragraph is shorter than it was; no link breaks (`check-links.py`). **Found today:** the guide named WPM-T666 as next free; tasks run to
      WPM-T672. **Part done (2026-11-30):** `scripts/status.py` computes the next free ids (highest id under `spec/`, plus one) and `--check` fails when the guide names others; verified by a deliberately stale line (exit 1, names the right ids) and the real line (exit 0); the guide's id paragraph went from nine lines to four; `check-links.py` 0 dead links. **Not done:** the "could a competent agent arrive at this" test in docs-and-agent-files.md (waits on the owner, lessons question 3); `ci.yml` already runs `status.py --check`, so the id check is in CI. What remains is the owner's answer on the rulebook test.
- [ ] WPM-T679 (2026-11-30) **One full-stack test runs with sign-in on.** *(WPM-R299, WPM-R300, WPM-D240)* CI runs the UI's stubbed Playwright suite and the service's
      tests; `playwright.live.config.ts` runs against a real service but with `REQUIRE_AUTH=0`, and no workflow runs it. So the path from the session cookie
      through the token exchange to an enforced API call is never run end to end, and WPM-R299 and WPM-R300 are unit-tested only. Size first: what identity
      source CI can start (a throwaway PASETO key set served locally, or the Keycloak container the service's suite already uses), then a job that builds
      the UI, starts the service on a fresh database with enforcement on, signs in, and checks a read, a write, a refused cross-origin write and a request
      signed by a key published after start (WPM-R300). **Acceptance:** a CI job fails if the exchange, the proxy or the enforcement breaks; it waits on
      states, not times. The source repository did this in its CHO-061 (read through commit messages, not run). Proposed.
- [ ] WPM-T680 (2026-11-30) **The page knows whose session it is, and an ended session is not a failure.** *(WPM-R301, WPM-D241)* Pure core first: the pid check
      (match, mismatch, absent) with the proxy refusing `409`; the layout tells the page the pid; a write sends it; on focus the tab compares and drops held
      input on a change; a `401` after a good exchange says the session has ended. Owner to decide the "stay signed in" part (the provider's refresh).
      **Acceptance:** WPM-R301's. Proposed.
- [x] WPM-T681 (2026-12-01) **A write into an organization needs it in the caller's scope.** *(WPM-R302, WPM-D242)* `ensure_org_writable` and `ensure_worker_in_scope`
      (`controllers/mod.rs`) at 81 sites in 19 controllers, exempting the personas by attribute (`is_org_unscoped`) and a person's own record. Found as an
      unspecified working-tree change that made every enforcement test fail with `404`; the fix was to specify it, exempt the personas the tests and the
      policy already rely on, and give the two fixtures that used a membership-less token a membership. Also fixed: the audit streams, the retention report and
      sweep and the memberships list refused every caller when sign-in was on, because the scope function returns `Some` then. **Verified (2026-12-01):** clippy on all
      targets; the whole workspace with the ignored tests, against PostgreSQL: 1,918 passed and 1 failed (`audit_export::the_department_query_keeps_to_the_department_and_the_time`, which passes alone, twice; an earlier full run failed `sfia_import::sfiaplus_resources…` the same way and it passed alone, so both look order-dependent, not reproduced or explained); `tests/enforcement_org_scope.rs` (own
      process, open policy) with a mutation check. **Also tested:** a membership-only caller's status change and update of another organization's worker are `404`. **Not tested:** their read (the need-to-know guard answers `403` first); the 81 sites individually.
- [x] WPM-T682 (2026-12-01) **Subject access, pulse suppression and the audit, retention and wellbeing gates are tested.** *(WPM-R303, WPM-D243, WPM-D35)* Built:
      the export is for the subject and for an unmasked caller who is HR, service or an administrator, not payroll alone; a candidate's export is scoped; leave reasons are
      scrubbed on erasure; the pulse results use complementary suppression; wellbeing uptake is for HR; the erasure statements carry their audit keys. **Verified (2026-12-01):**
      `tests/enforcement/subject_access.rs` (six callers; the payroll-only case fails it with the new gate removed), the candidate scope in `tests/enforcement_org_scope.rs`
      (outside scope `403`, in scope past the scope rule, an operator `200`; a member of another organization may not read the record, which the need-to-know guard answers, so the scope rule on reads is unreachable over HTTP), the pulse test, and `tests/enforcement_gates.rs` (the retention report and sweep, the audit and event streams and wellbeing uptake: an operator reads, a member and an HR admin by membership are refused, uptake admits HR by persona and by membership; each gate fails the test when removed). HR alone gets a masked export (owner's decision, 2026-12-02): the salary and the money sections are withheld (`tests/enforcement/subject_access.rs`).
- [x] WPM-T683 (2026-12-01) **The concurrent writes are tested.** *(WPM-R304, WPM-D244)* `tests/requests/concurrent_writes.rs` races two requests (many pairs, no pauses) for the status change,
      the manager cycle, the time-entry cap, shift double-booking, path enrolment (the loser must be `422`, not the unique key's `409`), leave approval against the balance,
      an expense claim's submission, a swap request's acceptance and a payroll run's calculation. **Each fails with its lock removed** (checked one by one by editing the lock out and
      running the test; the queries that are `query!` macros needed `SQLX_OFFLINE=false` against the live database; the swap test needed both of its locks removed, the inline one and
      the shared `decide`). **Raced 2026-12-03:** the four locks a join cannot catch by luck are tested by holding the row's lock in the test, sending the request, waiting until the database reports a backend waiting for a lock (state, not a clock, WPM-D240), then changing the status and committing: an expense item added, and one removed, as the claim is submitted; a swap accepted as it is cancelled and one cancelled as it is accepted; a payroll run approved as it is approved elsewhere. Each handler waits for the lock, sees the new status and refuses with 422. Each lock was removed in turn (five mutations) and its test failed. **Not done:** a payroll approval against a calculation is covered by the transition's lock and the existing calculate race, not by its own held-lock test. **Verified (2026-12-01):** the whole workspace with the ignored tests, against PostgreSQL.
- [x] WPM-T684 (2026-12-01) **Webhook endpoints are https and not local in production.** *(WPM-R305)* `controllers/webhooks.rs`; a unit test over nine endpoints in both modes (`an_endpoint_is_https_and_not_local_in_production`).
- [x] WPM-T685 (2026-12-02) **The approver's leave list is one paged call, and the workers page is paged.** *(WPM-R306, WPM-D245)*
  `controllers/workforce.rs` (`list_pending_leave`), the `leave-requests` audience in the domain crate, `listLeaveRequestsPage` and
  `listWorkersPage` in the UI, the workforce and workers pages with "show more". **Verified:** the request test and the gate test
  above; `svelte-check`, `eslint` and `vitest` clean. **Not done:** no Playwright test of either page was written or run; the
  other pages the 2026-11-25 review named (the dashboard counts, positions, the directory, the worker pickers, `/planning`,
  `/wellbeing`, `/cutover`) are unchanged; a shift assignment is still counted as a filled seat after the worker's leave is approved,
  and the overnight-shift and inclusive-leave edge cases are not specified. Each needs its own decision.

## From DHCW's roadmaps repository, the commits of 2026-11-30 to 2026-12-02 (proposed 2026-12-02, [lessons](lessons/20261129/index.md))

- [~] WPM-T686 (2026-12-02) **Every wait on the database has a deadline.** *(WPM-R307, WPM-D246)* No statement, lock or keepalive setting was found
  before (search of `src`, `config` and the spec); the pool wait was already bounded by `DB_CONNECT_TIMEOUT` (5000 ms). **Done:** the process
  that serves requests now writes a statement limit (10 s) and a lock limit (5 s) into the connection URL's `options`, so every connection and
  every query inherits them (`apply_database_deadlines` in `app.rs`); `DB_STATEMENT_TIMEOUT_MS` and `DB_LOCK_TIMEOUT_MS` move them and `0` turns
  one off; a task, an import and a migration (`task_config`) keep none; a URL that sets `options` itself is left alone. **Verified:** a unit test of
  every case above; `tests/requests/database_deadlines.rs` against PostgreSQL (`SHOW` reads back both limits; a 5 s sleep is cancelled at the limit
  with `57014`; a lock wait gives up with `55P03`; a task connection has no cap and runs a 1 s sleep). **Not done:** (1) the answer is not yet `503`
  `service.unavailable`: `axa` 0.24 answers `500` for a cancelled statement and a lock timeout, and its own test says a statement timeout is not
  "unavailable" (`axa::error`, `postgres_unavailable`); the pool wait and a lost connection are already `503` there. The fix is in `axa`, not here,
  and is the owner's (their crate). (2) TCP keepalives and a user timeout for a dropped path (`sqlx` has no setting for them; the OS and the
  proxy bound it). (3) No test drives a real request into a lock timeout. (4) The sweep and the imports run as tasks, so they keep no cap; the
  scheduler's own children are tasks too. Owner: the default values, and the `axa` classification.
- [ ] WPM-T687 (2026-12-02) **A release waits for an approver.** *(WPM-R308, WPM-D247)* Add `environment: release` to the `release` job in
  `release.yml` (the `verify` job stays ungated), document in `spec/operations/deployment.md` how to deploy by digest and verify the signature and
  provenance, and record who approves and how that account is kept from agent sessions. The required reviewer is set in the platform, not in this
  repository, so the owner does that part. **Acceptance:** a tag with no approval publishes nothing (shown on a test tag in a fork or after the
  first real release); the guide's commands are the workflow's. Owner: who approves.
- [x] WPM-T688 (2026-12-02) **The local-HTTP cookie is an opt-in, not a leftover.** *(WPM-R299)* `isLocalHttp` is now true only when `APP_ENV` is
  `local`, `development`, `demo` or `test` (and the public address is not https), so an unset, `staging` or `production` value never gets the cookie
  that is not `Secure`, even on a loopback address. `pnpm dev` and both Playwright configs set `APP_ENV=local` unless it is already set. **Verified:**
  `tests/unit/session-cookie.test.ts` (each named environment, unset, `staging`, `production`, `prod`, `preview`; a padded, upper-case value), the
  full Vitest run (444 pass), ESLint, `svelte-check` and Prettier. **Not done:** no Playwright run (the config change is untested here); a
  deployment that ran on `http` with `APP_ENV` unset must now set it, or sign-in sets the `__Host-` cookie, which a browser drops on plain `http`.
- [x] WPM-T689 (2026-12-02) **A script finds private identifiers in a public repository.** *(WPM-R309, WPM-D248)*
  `scripts/check-private-identifiers.py` reads the lines a change adds and the commit messages in a range (`--all` surveys the tree), and finds a run of
  ten or more digits on a line about a project, billing, organisation, folder, customer, account, tenant or workspace; `projects/<digits>`;
  `organizations/`, `folders/` and `billingAccounts/` paths; `*.run.app` hosts; a Workspace customer id; and, in documents and configuration, an email
  address that is not `noreply`, an `example` or `localhost` domain, or one the repository already publishes as a contact (so no address is typed into
  the script). A line opts out with `private-identifiers: ok <reason>`. Secrets stay gitleaks's job. **Verified:** `--self-test` (one case per class,
  and what must pass does); a synthetic document with four classes fails with four findings and exit 1, and the tree passes; `--all` found no
  number, path, service or customer hit in 1,263 UI files and the rest of the tree. CI runs the self-test and the range in the `docs` job.
  **Not done:** the CI step has not run on a real push or pull request; a number with no keyword on its line is not found; no GCP-style project id
  (no fixed shape).
- [x] WPM-T690 (2026-12-02) **A test checks every database routine with `plpgsql_check`.** *(WPM-R307 note; owner may decline)*
  `postgres-check/Dockerfile` is the digest-pinned `postgres:18` CI already uses plus `postgresql-18-plpgsql-check` held to `2.11.1-1.pgdg13+1`
  (the build fails if another version is installed); `tests/requests/plpgsql_check.rs` checks all 9 PL/pgSQL routines (a trigger function against the
  table of one of its triggers) and fails on an error; on the stock image it says so and passes unless `WORKFORCE_PLANNING_MANAGEMENT_REQUIRE_PLPGSQL_CHECK=1`.
  A new CI job `plpgsql-check` builds the image, starts it and runs the test with that variable set. **Verified locally:** the image built under
  Podman, the test passed on it (9 routines, no errors), failed naming a deliberately broken routine, and passed (as "not checked") on the stock
  image. **Not done:** the CI job has not run; the pin will need a deliberate bump when PGDG moves; warnings are not failed on; the main suite and
  the other CI jobs still use the stock image.

## Locales, 2026-12-03 (a locale audit; [github-pages-site.md](github-pages-site.md))

- [x] WPM-T691 (2026-12-03) **The sitemaps are an index with hreflang, built from the site; the English variants are complete.** *(WPM-R310, WPM-D249)*
  `/sitemap.xml` is now a sitemap index (the site's own pages in `/sitemap-site.xml`, then `/<locale>/sitemap.xml` for all 53 locale folders), and
  each locale's file lists every page's translations as hreflang alternates with `x-default` (`routeAlternates`, `sitemapIndexXml`, `siteRoutes`
  in `src/lib/server/content.ts`). `scripts/sync-sitemaps.mjs` copies the built files into `locales/<locale>/sitemap.xml` (now present for the four
  English locales too, which had none) and `--check` runs in CI after the build. `en-gb`, `en-us` and `en-gb-oxendict` were rebuilt from the
  current `en-001`: each gained the evaluate, finance-officer and workforce-planning-manager pages and the changes made to `en-001` since they were
  copied (British `-ise` spelling for `en-gb`; American wording for `en-us`). **Verified:** the site's unit tests (77) with 100% of lines, statements and
  functions in `src/lib`, `svelte-check` clean, a real build (largest locale sitemap about 170 KB), and the end-to-end sitemap test against the built site.
  **Not done:** the other end-to-end tests were not run after this change; the stray `locales/en-us/communications/` (GitHub Discussions drafts,
  not locale pages, with no peer ids) is left where it is, and where it belongs is the owner's call.
- [x] WPM-T692 (2026-12-03) **The four English folders in each non-English locale are named in its language and script.** *(WPM-R311, WPM-D250)* 196
  folders renamed (`for`, `start`, `path-to-production`, `privacy` in 49 locales) from the slug of each page's own translated title, with the 343 relative
  links that named them rewritten against the old layout first. `scripts/sync-content.mjs` finds each section by `.locale-peer-id` and writes `sections`
  into `docs.json`; the four section routes read their page through `sectionPath`, and a link between locale pages resolves through `canonicalRepoPath`, so
  addresses are unchanged. **Verified:** every locale has exactly one folder per section by peer id; `check-links.py` 0 dead; the site's unit tests (79) with
  100% of lines, statements and functions; `svelte-check` clean; a real build with the section pages present in the locales spot-checked (de-de, ja-jp,
  ar-001, cy-001) and the 53 sitemaps unchanged. **Not done:** the folder names are the page titles slugged, so some are long, and a native speaker has not
  reviewed any; the shared `tools/gen_sitemap.py` was not run; the Playwright run is reported separately.
- [x] WPM-T693 (2026-12-03) **A "Getting help" section on the home page of the 12 locales that lacked it.** *(WPM-R311)* `ar-001`, `ar-dz`, `ar-eg`, `cy-001`,
  `cy-ar`, `cy-gb`, `hi-001`, `hi-in`, `hi-np`, `zh-001`, `zh-cn` and `zh-tw` now have the section `en-001` gained (bug and question tracker, security
  problems by email, the in-application Help link), in the formal register, with regional variants copying their base. **Verified:** the site's unit tests (79),
  `svelte-check`, the 53 per-locale home tests, the sitemap and picker-hover tests (51 pass), the earlier full run (920 pass, 51 failed for the causes
  fixed in WPM-T692). **Not done:** the role pages (corrected in WPM-T694: only 31 locales were behind, not all 49). No native speaker has reviewed
  any translation. The site was not published: the live site is still the build before these changes, and `make publish-github-pages` is the owner's step.
- [x] WPM-T694 (2026-12-03) **The role pages of the 31 older translations are current, and `<Footer>` is a real note.** *(WPM-R311)* English's role
  pages ended with a `<Footer>` line the site did not implement, so it printed as the literal text "<Footer>" on every English role page, and
  `en-gb`, `en-us` and `en-gb-oxendict` (rebuilt in WPM-T691) copied it. The site now turns a line that is `<Footer>` into a rule and a standard note in the
  page's language (`roleFooter` in all 23 catalogues, in the formal register; the sentence is written once). 31 locales (the Arabic, Welsh, German, Spanish,
  French, Hindi, Indonesian, Portuguese, Russian, Urdu and Chinese families) had been translated from the older English source and still said things English
  corrected: "no load test exists", "vendored shared crates", a "Known engineering debt" list (actions pinned by tag, images unsigned), a dated "How current this
  is" note and a "See also" line. In those 341 pages the label is now "Perspective" in the language, the two table cells and the performance row say what English
  says, the debt list and the old note are gone, and the 62 supply-chain cells and 31 performance rows were checked by count; `<Footer>` was added to all 637 role
  pages of the 49 locales, before each page's translation note, and the notes now name `en-001`. **Verified:** every role page has exactly one `<Footer>` and ends
  with its translation note; no page lost a section (a first attempt that did was reverted, and a content-loss check was added to the second); `check-links.py` 0
  dead; the site's unit tests (80) with 100% of lines, statements and functions; `svelte-check`; a real build with the marker absent from all 689 role pages; the
  whole Playwright suite (971 pass, 0 fail). **Not done:** the other English changes to the role pages (a few reworded sentences on the governance and security-tester
  pages) are not carried over; no native speaker has reviewed any of it; the 18 locales translated from `en-001` kept their own structure, which differs from English in
  places.
- [x] WPM-T695 (2026-12-03) **Dependabot pull requests assessed, and the CI failures on `main` fixed.** *(WPM-R119)* Five open Dependabot PRs and no open Dependabot
  security alert or issue (read 2026-12-03). **Cause of the red checks:** `cargo deny` failed on `main` itself, so it failed every PR, including one that only
  touches a compose file: RUSTSEC-2026-0620 (`curve25519-dalek` 4.1.3, a wrong scalar multiplication in its AVX-512 backend), which reaches WPM through
  `ed25519-dalek` 2.2.0 ← `rusty_paseto` 0.10.1 ← `authentication-verifier`. WPM is not exposed (stable toolchain; no `target-cpu`, `target_feature` or backend
  `--cfg` anywhere in the repository; the backend is nightly-only in 4.x) and cannot upgrade (the fix is `curve25519-dalek` >= 5.1.0, which needs
  `ed25519-dalek` 3, and the newest `rusty_paseto` requires `ed25519-dalek` ^2), so it is on `deny.toml`'s ignore list with that reason, **for the owner to
  accept**; remove it when `rusty_paseto` moves. **Two more failures were mine:** the UI's privacy-notice test read `locales/<l>/privacy/`, which WPM-T692
  renamed (it now finds the folder by peer id), and the least-privilege drill refused two of my new tests that run DDL as the app role (the deadline test now
  locks an existing row, and the idempotency test sends its DDL through `requests::ddl`, the schema owner's connection). **The PRs:** #45 (an action's pin, patch)
  and #48 (`redis` 1.8.2 → 1.8.3, patch) are safe to merge once CI is green; #49 (`rand` 0.8 → 0.10 in the load-test crate) would have broken that crate's build
  (`thread_rng` and `SliceRandom` are gone), so the bump is done here with the code changed (`rand::rng()`, `IndexedRandom`) and the crate builds; #47 and #50
  (Postgres 18 → 19 in the two compose files) are a major database upgrade and are declined: CI, INSTALL.md, the `plpgsql_check` package and the restore
  drill are version 18, and Dependabot is told to ignore major `library/postgres` updates. **Found by CI afterwards, also mine, and fixed:** Prettier on `src/lib/api/wpm.ts` (the leave-list work, WPM-T685), and four end-to-end tests of the workers and workforce pages that still stubbed the old per-worker calls (they now stub the paged `/leave-requests` and `/workers`); the whole UI Playwright suite then passed (545), which closes the "no Playwright run" gap noted in WPM-T685. **Not done:** a move to PostgreSQL 19 (a planned migration, the owner's);
  the load-test crate was compiled, not run; the CI result of this change is reported separately.

## Post-quantum cryptography, 2026-12-04 ([how WPM applies it](post-quantum-cryptography-in-wpm.md))

- [~] WPM-T696 (2026-12-04) **Offer the hybrid key exchange on the service's own connections; keep an inventory.** *(WPM-R312–R314, WPM-D251–D254)* The service
      installs `rustls`'s `aws-lc-rs` provider with `prefer-post-quantum`; [cryptography-inventory.md](governance/cryptography-inventory.md) and a check on
      the lock files; `cargo deny` bans unaudited post-quantum packages; deployment notes for the proxy and PostgreSQL.
      **Verified (2026-12-04, macOS, Rust 1.100):** the first handshake message of an HTTPS request and of a `rediss://` connection lists
      `X25519MLKEM768` first with a key share (both tests fail with `ring` installed); the inventory check fails with a package left out; `fmt`;
      `clippy` on both builds; unit tests (248, and 251 on the `keycloak` build); the database-backed suites on PostgreSQL 18 (301 request
      tests, enforcement and the rest) with Redis 8; `cargo deny check`; the release binary compiled in the container's Linux build stage.
      **Not done:** the image was not produced (the Podman VM ran out of disk after the compile) or run; the Keycloak container suite; any
      real server's negotiated group; the matcher, UI and site suites (their code did not change); a cryptographer's review.
- [ ] WPM-T697 (2026-12-04) **The database connection offers the hybrid.** *(WPM-R312)* `sqlx` prefers `ring` whenever its `ring` feature is on, and
      `axa` 0.24.2 and `axa-postgres-sqlx` 0.2.1 turn it on; `AppContext` comes from that feature, so WPM cannot drop it. Needs an upstream change that
      lets the application choose the TLS provider, then `sqlx` with `tls-rustls-aws-lc-rs`. **Acceptance:** `cargo tree -e features -i ring` shows no
      `sqlx`; a first-message test on a database connection shows `X25519MLKEM768` first; a connection to PostgreSQL 18 with `ssl_groups` set is measured.
      Until then the highest-priority hop for recorded-traffic risk stays classical.
- [ ] WPM-T698 (2026-12-04) **Decide whether `jsonwebtoken` goes back to its `aws-lc-rs` backend.** *(WPM-D251)* Owner decision. WPM-T536 wrote
      `src/auth/jwt_ring.rs` to keep `aws-lc-rs` out; it is now in the build, so the adapter could be deleted. Removes WPM-T548 if taken.
- [ ] WPM-T699 (2026-12-04) **Make credential signatures replaceable.** *(WPM-D252)* One interface naming the algorithm and key id, the allowed list
      chosen by the verifier, two keys published during a change, and no size assumption. No new algorithm until verifiers support it.
- [ ] WPM-T700 (2026-12-04) **Measure what is negotiated.** *(WPM-R312)* Record the group per outbound hop (the HTTP client does not report it), and
      add an `openssl s_client` check of proxy and database to the deployment drill.
