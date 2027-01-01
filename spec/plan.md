# Plan — delivery capacity, oversight readiness and production readiness

Status: **proposed** (2026-10-09; sections N and O added 2026-10-21; sections P to S added 2026-10-27; section T added 2026-11-01), and **mostly built** as of
2026-10-30. **For what to do next, read section AC (2026-12-22, after an audit) first, then section AB (2026-12-10, health and government use).** Delivery is queued in [tasks.md](tasks.md) as Phases 12 to 24, one phase per section or group of sections. Sections A to
O (Phases 12 to 23) are built except for the tasks still open or part done there: WPM-T103, T124, T129 to T133, T144, T155 to
T157, T166 to T169, T178, T180, T186, T201 to T203, T254, T270, T271, T274 and T281 to T284. **Sections P to S (Phase 24) have
only begun:** the two pure cores WPM-T310 and T314 are done, T311 to T313 and T317 are part done, and T315, T316 and T318 to T344
are open. The cross-app bridges and the worldwide target that came after this plan are in
[cross-app-bridges.md](cross-app-bridges.md) and [worldwide.md](worldwide.md) (Phase 25). When the work starts, the requirements and decisions
below move into topic files (`delivery-capacity-and-oversight.md` for sections
A to D, `production-readiness.md` for section F,
`programmes-and-contingent-workforce.md` for section G), and the "next free ids" line in
[AGENTS/spec-driven-delivery.md](../AGENTS/spec-driven-delivery.md) moves on.

> Generic by design. This plan uses the public concept of escalation: a
> government or oversight body places an organization at a level of heightened
> oversight and sets exit criteria. It is not modelled on, and carries no data
> from, any real organization, government or framework. Levels, criteria and
> measures are **configuration**, never code.

## 1. Why

Organizations that deliver large change programmes with partner organizations
often fail in a recognizable pattern, and an oversight body may escalate them:

| Pattern | What the workforce data would have shown |
|---|---|
| Programmes started without checking capacity | Demand per skill pool exceeds supply for months ahead. |
| The same few teams sit on every programme | One or two constraint pools are over-committed while the others are not. |
| Partners hold the people the programme needs | Partner capacity is promised, unconfirmed or unknown. |
| Problems surface late | An over-commitment that was visible weeks before anyone reported it. |
| Growth "not matched by delivery maturity" | A rising share of contract staff in core roles, and posts on time-limited funding. |
| Over-reliance on key individuals | Critical skills held by one employed person with no backup or successor. |
| Leaders absorbed by recovery work | Recurring governance commitments that consume senior hours. |
| Exit criteria that are judgement calls | No quantified measure, so no evidence-based route to a lower level. |

WPM already holds most of the inputs: workers, FTE, employment type, skills
and proficiency, role profiles, leave, backups, succession, headcount
snapshots, workforce plans and the pulse. What it lacks is **demand from
programmes**, **partner commitments**, and a way to **track an oversight
position against measurable criteria**. This plan adds those, under the
repo's existing rules: pure core first, aggregates name no one, unknown is
never zero, and every estimate says what it rests on.

## 2. Capabilities

### A. Delivery capacity

- **WPM-R56 Skill pools.** A pool groups role profiles and skills into a
  plannable unit (for example integration engineering, test analysis, data
  migration, safety assurance, training, service management). A worker counts
  toward a pool through their role profile or declared skills at a minimum
  proficiency. Each pool has an **operations reservation**: the share of its
  FTE kept for running live services, so change capacity is not overstated.
- **WPM-R57 Programme demand.** A demand claim says how much FTE a programme
  needs from a pool in each month. The programme is referenced by `EntityRef`
  URN (the project-portfolio-management service owns programmes; WPM does not
  copy them). This delivers the roadmap's "WPM ↔ PPM bridge" at pool level.
- **WPM-R58 Partner commitments.** A partner organization (organization-service
  URN) can record capacity per pool per month as `requested`, `committed` or
  `confirmed`. Commitments are aggregate FTE and never name partner staff.
- **WPM-R59 Capacity view.** A pool × month heatmap of supply (employed FTE,
  less the operations reservation, less approved leave) against demand, with
  partner rows. It flags over-commitment and identifies the **constraint
  pool**: the one most over-committed over the horizon. A missing partner
  commitment shows as *unknown*, not as zero (WPM-D46).
- **WPM-R60 Start check and work-in-progress limit.** Before a programme's
  demand is marked `active`, the service reports whether every pool can carry
  it, which months fail, and the earliest start date that fits. An
  organization can set a limit on the number of active programmes drawing on
  the constraint pool. The result is a **suggestion with its evidence**; a
  person decides and the decision is recorded (WPM-D50). It is a capacity
  answer only; scheduling the work belongs to project-portfolio-management
  (WPM-D55).

### B. Workforce resilience

- **WPM-R61 Key-person risk.** For each critical skill (marked critical on a
  role profile), the service counts employed holders at the minimum
  proficiency, ranked backups and ready successors. One holder with no backup
  and no successor is a **single point of failure**. The aggregate (counts per
  pool and skill) names no one. The named list is visible to HR only, and
  every read is audited (WPM-D47).
- **WPM-R62 Contingent share and funding horizon.** The service reports the
  share of FTE with `employment_type` `contractor` or `fixed_term` per pool,
  each shown separately, with its trend over time from headcount snapshots
  split by basis (WPM-R84). A new optional post funding record (source
  kind `core`, `time_limited` or `external`, plus an end date) gives a
  **funding horizon** view: the FTE whose funding ends each month, per pool.
  Amounts of money are not stored; the record holds kind and end date only.
- **WPM-R63 Conversion lever.** Workforce plans (WPM-R36) gain the lever
  "convert contingent to permanent" beside hire, reskill, promote and
  redeploy. The lever is listed with its evidence: the contract FTE in that
  pool and the funding horizon. The forecast shows contractor and fixed-term
  FTE separately at the forecast's starting date. The monthly funding view
  stays behind its HR check and audit. Link to it in the reader's language
  without reading it on the planning page (WPM-T110, WPM-T803).
- **WPM-R64 Governance load.** A register of recurring governance
  commitments (meeting, review, return, self-assessment) with frequency and
  estimated hours **per role**, not per person. It totals senior hours per
  month absorbed by oversight, so an organization can show which commitments
  to drop. There are no timesheets (WPM-D45).

### C. Oversight readiness (generic escalation)

- **WPM-R65 Oversight levels and position.** An organization configures a
  level scale (ordered names, for example five levels from routine to the
  highest intervention). It records its position history: the level, the
  effective date, the body that decided it (named as free text by the
  organization) and the published reason. Nothing is pre-loaded.
- **WPM-R66 Exit criteria and measures.** Each level carries exit criteria.
  Each criterion links to one or more measures, each with a threshold,
  direction and period, plus a **sustain rule** (N consecutive periods). A
  measure is either **derived** from WPM data (computed) or **reported**
  (entered with an evidence note and a named source document). The service
  shows, for each criterion, whether the sustain rule is met, by which
  measures, and over which periods. It never changes the level itself
  (WPM-D49).
- **WPM-R67 Derived workforce measures.** Measures come from three places:
  - **existing:** turnover, from the WPM-T44 metrics layer;
  - **new with A to C:** contingent share in constraint pools, single points
    of failure, over-committed pool-months, governance hours, and time to
    report (R68);
  - **candidates that need a definition first:** a sickness absence rate from
    leave records, the anonymous pulse (only within its existing disclosure
    floors), and training completion for courses marked as required.

  Each measure states its derivation, exclusions and period, and is `null`
  when the data is missing.
- **WPM-R68 Early warning.** When a pool becomes over-committed beyond its
  threshold, or a measure crosses into breach, the owner receives an in-app
  notification. The service records the date the condition first became true
  and the date it was acknowledged, so **time to report** becomes a measure
  in its own right.
- **WPM-R69 One pack for every audience.** A monthly snapshot of the oversight
  position, criteria, measures and the capacity view, frozen as of a date. The
  internal board, the oversight body and partner organizations read the same
  payload. Partners get a read-only role that sees aggregates and no named
  lists.

### D. Go-live workforce readiness

- **WPM-R70 Cutover readiness.** For a programme go-live at a site, the
  service checks the people side:
  - trained staff per required role (a completed course linked to the
    programme) against the role's headcount at that site;
  - hypercare cover, reusing the on-call rota for the cutover window;
  - key-person risk in the pools the cutover depends on.

  It reports `ready`, `at_risk` or `unknown` with reasons. Clinical or
  operational go/no-go stays a human decision outside WPM.

### E. Scheduling (withdrawn)

Critical chain buffers were proposed here as WPM-R71 and withdrawn on
2026-10-09 by [WPM-D55](design.md): critical chain, critical path and similar
scheduling capabilities live in project-portfolio-management. WPM supplies the
pool capacity and constraint pool (R59) that those schedules use.

### F. Production readiness

**Status (2026-10-10):** WPM-R72, R73, R74, R77, R78, R87 and R88 are built and
specified in [production-readiness.md](production-readiness.md). WPM-R75 (backup
and restore) and WPM-R76 (data protection impact assessment) are **superseded**
by WPM-R89 and WPM-R92 in [operations-and-governance.md](operations-and-governance.md),
which are built (WPM-D53 became WPM-D63). Where the two differ, production-readiness.md is the built behaviour (for
example, the limiter names callers by network address, not by token or
`X-Forwarded-For`).

These capabilities are prerequisites for any use beyond a demo. They extend
the existing production gates WPM-G1 and WPM-G2 in [tasks.md](tasks.md).

- **WPM-R72 Login enforcement is on by default.** `WORKFORCE_PLANNING_MANAGEMENT_REQUIRE_AUTH` defaults
  to on. Running without it needs an explicit `WORKFORCE_PLANNING_MANAGEMENT_REQUIRE_AUTH=0`, logs a
  warning at boot and on a timer, and shows a "sign-in not enforced" banner in
  the UI. With enforcement on and no key source or policy configured, the
  service refuses to start rather than starting open (WPM-D52).
- **WPM-R73 Security headers.** The API and the UI send:
  - `Strict-Transport-Security` (when served over TLS);
  - `Content-Security-Policy`, with nonces or hashes from the SvelteKit
    `csp` setting, `frame-ancestors 'none'` and no `unsafe-inline` scripts;
  - `X-Content-Type-Options: nosniff`, `Referrer-Policy:
    strict-origin-when-cross-origin`, a restrictive `Permissions-Policy`, and
    `Cross-Origin-Opener-Policy: same-origin`;
  - `Cache-Control: no-store` on every API response that carries personal data.

  A test asserts each header on representative routes, including error
  responses.
- **WPM-R74 Rate limiting.** Requests are limited per authenticated subject
  and per client address, with stricter limits on token, export, erasure,
  sweep and bulk routes. A refusal is `429` with `Retry-After`. Limits are
  configuration with safe defaults. Client addresses are held only in memory
  for the length of the window and are never logged in full (WPM-D54).
- **WPM-R75 Backup and restore.** A written backup plan, plus the means to
  carry it out:
  - **targets:** a recovery point objective (RPO) and recovery time
    objective (RTO) that a deployment sets, with defaults stated (for
    example RPO 15 minutes with WAL archiving, RTO 4 hours);
  - **method:** PostgreSQL base backups plus WAL archiving for
    point-in-time recovery, and a nightly logical dump for portability;
    backups are encrypted, stored off the host, and hold no plaintext
    secrets;
  - **retention:** backups expire after a stated number of calendar days
    (default 35 calendar days), so erased data does not live on in backups
    indefinitely;
  - **erasure after restore:** restoring a backup replays every erasure made
    after the backup was taken, from an erasure ledger, before the service
    accepts traffic (WPM-D53);
  - **drills:** a scripted restore into a scratch database, run on a
    schedule, that checks row counts, migrations and the erasure replay, and
    records the result;
  - **runbook:** who restores, how, and how the restore is announced.
- **WPM-R76 Data protection impact assessment (DPIA).** A DPIA for the
  processing WPM performs, as Article 35 of the GDPR (in the EU) and of the
  UK GDPR (in the UK) expects for systematic evaluation of employees and
  special-category data; other jurisdictions' impact-assessment duties are
  *not yet read* ([regulatory.md](regulatory.md)) (health-related
  adjustments, wellbeing, assessments). It covers the nature, scope, context
  and purposes; necessity and proportionality; the risks to people; and the
  measures already in the design (the WPM-D17–D25 thread, masking, k-floors,
  retention, erasure, audit). It is a **template completed for the demo**: a
  deployer must complete it for their own processing, with their data
  protection officer's advice and sign-off. It is reviewed whenever a
  requirement adds personal data.
- **WPM-R77 Buildable from its own repository, with automated checks.** A
  fresh clone builds and tests with no sibling directories:
  - the `entity-ref` and `authentication-verifier` crates come from a
    registry or a pinned git revision, not `../../` paths;
  - the test compose file carries its own Postgres init scripts.

  A CI workflow runs on every push and pull request: `cargo fmt`, clippy
  `-D warnings`, unit tests, database request tests against a Postgres
  service, the enforcement and Keycloak suites, svelte-check, vitest,
  Playwright, prettier, a Markdown link check, a check that durations say
  calendar or business days, and dependency audits (`cargo deny` or
  `cargo audit`, and `pnpm audit`). A failing check blocks a merge.
- **WPM-R78 Licence files.** A root `LICENSE.md` (the SPDX summary, the reason
  for the options, and links to the texts) and a `LICENSES/` directory holding
  the full text of every licence the subprojects offer, one
  `LICENSES/<lowercase-spdx-id>/index.md` each
  (MIT, Apache-2.0, BSD-3-Clause, GPL-2.0-only, GPL-3.0-only, OGL-UK-3.0 and
  CC-BY-SA-4.0). The API offers all seven; the UI offers MIT and Apache-2.0.

  `LICENSE.md` links to each text. The `license` fields in `Cargo.toml`
  and `package.json` and the files agree, and a CI check keeps them in step.

### G. Programme-linked planning and contingent workforce

Added 2026-10-09 in response to a user complaint: "It plans headcount by
department, with no link to programmes and minimal tracking of contractors and
fixed-term staff." Research against the code confirms each part:

| Complaint | What the code does today |
|---|---|
| Plans headcount by department | A plan demand line is department × optional role profile × target date × **integer headcount** (`plan_demand_lines`). The forecast groups by department and target date. FTE is not planned, even though snapshots record it. |
| No link to programmes | No plan, demand line, requisition or worker field references a programme. The only programme link is proposed (WPM-R57, pool-level demand). |
| Minimal tracking of contractors and fixed-term staff | `employment_type` is one of `permanent`, `fixed_term`, `contractor`, `intern`, and only one view uses it (a count per type in workforce intelligence). There is no expected end date, no extension history, no supplier, and no rate. The forecast's opening supply counts every employed worker alike and applies one attrition rate, so a fixed-term contract ending next month counts as supply. Snapshots are not split by type. |

Two further findings:

- **The spec and code disagree.** [domain-model.md](domain-model.md) says
  `employment_type` is `full_time | part_time | contract | intern`; the code
  (`rules/tokens.rs`) enforces `permanent | fixed_term | contractor | intern`.
  Working pattern (full-time or part-time) is already `fte_percent`.
- **Payroll includes contractors.** A payroll run calculates a payslip for
  every active or on-leave worker with a salary, whatever their
  `employment_type`, so a contractor with a recorded rate in the salary field
  gets a payslip. Contractors are usually paid against invoices, not payroll.

Improvements:

- **WPM-R79 Engagement basis and end date.** `employment_type` is the
  engagement basis and stays separate from the working pattern
  (`fte_percent`); the spec is corrected to the code's four values
  (WPM-D56). A new `engagement_ends_on` date is **required** for `fixed_term`
  and `contractor`, optional for `intern`, and refused for `permanent`. An
  **extension** is recorded as a dated entry (previous end, new end, reason),
  so the history shows how many times an engagement was extended.
- **WPM-R80 Contractor details.** For `contractor`: the supplier (an
  organization-service URN for an agency or the contractor's own company), the
  engagement route (`agency`, `own_company`, `statement_of_work`, `direct`), a
  rate with its basis (day or hour), and an optional employment-status
  assessment (outcome, date, reviewer) that a deployment can require for its
  jurisdiction. The rate is masked like salary (payroll, HR and self only).
  **Contractors are excluded from payroll runs** (WPM-D58).
- **WPM-R81 End-of-engagement reminders.** A daily task tells the manager and
  HR when a fixed-term or contractor engagement ends within a configured
  window (default 60 calendar days), once per end date. With nobody to tell (no
  manager and no HR administrator) nothing is recorded as sent, so the reminder
  is still given once somebody can receive it. The reminder asks for
  a decision (extend, convert to permanent, or let it end) and records it.
  An engagement past its end date with no decision is flagged in the
  contingent workforce view, never silently treated as continuing.
- **WPM-R82 Programme link on plans and requisitions.** A demand line gains an
  optional programme (`EntityRef` URN, owned by project-portfolio-management),
  an **FTE** target alongside headcount, and an engagement basis (permanent,
  fixed-term or contractor, with an expected end for the last two). A
  requisition gains the same programme, basis and expected duration. The
  forecast reports by department **and** by programme, and plan levers add
  "fixed-term hire" and "engage a contractor", each with its end date.
- **WPM-R83 Posts funded by a programme.** The post funding record
  (WPM-R62) gains an optional programme URN. A programme roll-up shows, per
  programme and month: funded FTE, the share that is fixed-term or contractor,
  engagements ending, and funding ending. Programmes are linked through posts
  and plans, not through time recording (WPM-D59). If every programme falls
  below the reporting threshold, show how many were withheld. Only a report
  with no visible or withheld programmes can say there are none (WPM-T803).
- **WPM-R84 Snapshots by basis.** Headcount snapshots record headcount and FTE
  per engagement basis as well as in total. Snapshots taken before this change
  report the split as `unknown`, not as zero.
- **WPM-R85 Basis-aware supply projection.** The forecast projects each basis
  on its own terms: fixed-term and contractor FTE leaves on its known
  `engagement_ends_on` unless an extension is recorded, and the attrition rate
  applies to permanent staff only, observed from permanent snapshots where
  there is enough history (WPM-D57). The payload names each assumption and
  shows headcount and FTE.
- **WPM-R86 Contingent workforce view.** For HR and planners, per department,
  pool and programme: headcount and FTE by basis; engagements ending in the
  next 30, 60 and 90 calendar days; engagements past their end with no
  decision; engagements extended more times than a configured threshold; and
  contractors engaged continuously for longer than a configured number of
  calendar months (conversion or status-review candidates). Aggregates name no
  one. The named lists are HR-only and audited. Opening a list requests its
  worker numbers. Closing it or switching lists discards outstanding replies,
  even if the same list is opened again. A failed programme read leaves the
  engagement and funding figures available and vice versa. Retry only the
  failed read (WPM-R326, WPM-T803).

**Added 2026-10-10 — track contractors and fixed-term staff properly.** The four things a
planner needs on every contingent engagement are now each a named requirement: the **contract end
date** (WPM-R79, with its extensions), the **supplier** (WPM-R80), the **funding source** with its
own end (WPM-R62, tied to the engagement by WPM-R98) and a **conversion plan** (WPM-R98):

- **WPM-R98 Funding source and conversion plan.** Every fixed-term or contractor engagement shows
  its **funding source** (kind `core`, `time_limited`, `external` or `programme`, the programme URN
  where there is one, and the funding's own end date) beside its contract end date, taken from the
  post funding record (R62, R83). An engagement whose contract outlasts its funding, or whose
  funding outlasts its contract, is flagged. A **conversion plan** records the intent for an
  engagement (`convert`, `extend`, `end` or `undecided`), a target date, the **permanent post** it
  would become (department and role profile, with that post's funding source), the reason, who
  proposed it and who approved it (never the same person), a status (`proposed`, `approved`,
  `done`, `abandoned`) and a review date. Rules in a pure core: a plan to convert needs a funded
  permanent post, or states why it has none; the decision date falls before the contract end; an
  engagement past its end with no approved plan is flagged (R81); a done conversion closes the old
  engagement and starts the permanent record without losing the history. The workforce plan's
  "convert contingent to permanent" lever (R63) reads these plans, so a planner sees which
  conversions are already agreed and which are only a hope. Employment-status rules for
  contractors, any agency conversion fee and notice duties are the deployer's to check; the
  software records the decision and does not decide them.
  The worker page waits for each proposal or decision and its refresh before
  accepting another. A refusal keeps the proposal. Approval, abandonment and
  completion ask first by worker number, intent and target date, omitting the
  reason. An undecided plan cannot be approved. A failed read offers a retry
  without repeating the decision (WPM-R326, WPM-T803).
- **WPM-D66 A conversion is a decision someone makes and records, never an automatic outcome of
  length of service.** The software lists candidates (R86) and keeps the plan; it never converts,
  extends or ends an engagement by itself. Approval can record an engagement
  decision, so the worker page reads the engagement again. Completion can also
  change the department and employment type, so the page refreshes the worker
  before offering any further proposal (WPM-R98, WPM-T803).

### H. Issues register and change requests (proposed 2026-10-10)

Requested alongside the project-control work: an **issues register** (the portfolio tool's FR-14) and
**change requests**, each with their **people impact**. They are project-control records, so they
belong to project-portfolio-management, not here (WPM-D55, WPM-D65); the requirement text is in
[ppm-issues-and-changes.md](ppm-issues-and-changes.md) (WPM-R95 issues register, WPM-R96 change
requests, WPM-R97 people impact). WPM's part is small: a **what-if capacity answer** for proposed
demand changes (WPM-T158), which depends on the capacity model in section A.

### I. Equality impact assessment for any scoring (proposed 2026-10-10)

Requested: a template for any scoring, such as succession readiness or risk of loss. The template
and the assessments completed for the scores WPM has today are written
([equality-impact/template.md](equality-impact/template.md),
[equality-impact/register.md](equality-impact/register.md)); they are first drafts that no one has
approved. What is proposed in code:

- **WPM-R99 Scoring register and assessment gate.** Every score derived about a person is listed
  in a register in code (`rules::scoring`: id, kind, inputs, the decision it informs, the
  assessment file, status). A test fails when a registered score has no assessment file with every
  section, when its status is not approved (or approved with conditions), or when its review date has
  passed. A lint test flags a new public function in `rules/` whose name says score, rank, rating,
  band, readiness or risk and that is not in the register.
- **WPM-R100 Adverse-impact check.** A run-time check that takes a **grouping the deployer
  supplies** (from equality data they hold elsewhere), computes favourable-outcome rates and the
  ratio to the best-treated group for a registered score, withholds small groups, and **stores
  nothing**, not even the answer kept for an `Idempotency-Key` (R132). It produces the evidence for section 6 of the assessment. WPM holds no protected
  characteristic, unless a deployer enables the bounded, off-by-default monitoring data of WPM-D74
  (section M), in which case the grouping can come from it as aggregates only.
- **WPM-R101 Scores say what they are.** Every score payload and screen states its inputs,
  that it is advisory and a person decides, and which assessment covers it; rater-facing forms
  carry the guidance on what not to use (absence, leave, working pattern, adjustments).
- **WPM-D67 A score without an approved equality impact assessment does not ship, and an
  individual risk-of-loss score is not built.** Scores advise; a person decides (WPM-D28, D50).
  Department-level attrition is offered instead.

### J. Worker unions (proposed 2026-10-10)

Researched in [worker-unions.md](worker-unions.md). The finding: a workforce plan is what triggers
collective duties (consultation on redundancies and restructuring, bargaining over pay), so the tool
should model **obligations, bodies, agreements and aggregate information**, and must **not**
store who is a member or a representative (special category data, and a history of misuse).

- **WPM-R102 Recognised bodies and bargaining units** (organization-level reference data; coverage
  as a floored aggregate). **WPM-R103 Collective agreements** as reference data. **WPM-R104
  Consultation obligations calendar** (configurable thresholds, a suggestion with its evidence).
  **WPM-R105 Consultation register** (roles, not names). **WPM-R106 Information pack for
  bargaining** (aggregates only, each disclosure logged). **WPM-R107 Facility time as an
  aggregate.** **WPM-R108 Decision gates** (changes that need consultation, including new scoring).
- **WPM-D68 Union membership and representative status are never stored, and nothing may reveal
  them.** No column, flag, deduction label, time-off kind or attendee list. Check-off stays in the
  deployer's payroll process.

### K. SFIA and SFIAplus (proposed 2026-10-10)

Researched in [sfia.md](sfia.md): SFIA (seven levels of responsibility, five generic attributes,
147 skills in version 9) as a third capability framework beside the UK GDAD PCF and ESCO, and
BCS's SFIAplus training and certification detail on top. **The licence is the design**: the free
corporate licence is for internal use and forbids distribution, so WPM ships no SFIA content and
**imports** the deployer's licensed download.

- **WPM-R109 `import_sfia`** (a documented CSV contract, idempotent, versioned). **WPM-R110
  Levels of responsibility** as an imported job-level framework. **WPM-R111 SFIA skills in role
  profiles and declared skills with the native level kept.** **WPM-R112 SFIAplus development
  resources** (optional import; pointers in training recommendations and development plans).
  **WPM-R113 The licence guard and record** (version, redistribution status, holder, check date,
  attribution; nothing licensed on a public surface).
- **WPM-D69 Licensed content is imported by the licensee, never shipped.** **WPM-D70 The
  framework's own scale is kept and the mapping to 1–5 is shown** (`linear`: 1, 2, 2, 3, 4, 4, 5).

### L. Readiness for large medical and governmental organizations (assessed 2026-10-11)

The assessment is in [readiness-assessment.md](readiness-assessment.md): the verdict is **not ready**, with one
blocker found by probing the running service (any signed-in caller could read a colleague's sickness record,
applicants' details and the audit trail) and a list of gaps with evidence.

- **WPM-R114 Reads are need-to-know.** A table in code classifies every `GET` route as open to any signed-in
  caller, or limited to privileged callers (HR, payroll, service, admin, or an `hr_admin` membership), or to the
  worker's own record: the worker, their line managers up the chain, and privileged callers; the most sensitive
  worker records (health-adjacent, wellbeing, notifications) the worker and privileged callers only. A route not
  in the table fails a test, so a new route cannot be open by omission.
- **WPM-R115 The audit trail is append-only and tamper-evident.** The database refuses `UPDATE` and `DELETE` on
  `audit_logs`, and each entry carries a hash of its content and the previous entry's hash; a task verifies the
  chain and reports the first break.
- **WPM-R116 Production refuses insecure data paths.** Boot refuses when the database connection does not require
  TLS (unless an explicit, logged override is set), and the server applies a request timeout.
- **WPM-R117 Backups are encrypted.** `scripts/backup.sh` encrypts the dump with a key the operator supplies and
  the restore script decrypts it; an unencrypted backup needs an explicit flag and says so.
- **WPM-R118 Health detail is not stored.** A sick-leave request records that it is sick leave and its dates,
  never a reason (WPM-D73).
- **WPM-R119 Supply-chain integrity.** Actions pinned to commit SHAs, secret scanning, signed images with build
  provenance, base images pinned by digest. CI must install an exact version of the Rust coverage tool
  and verify it before applying the line coverage floors (WPM-T725).
- **WPM-R120 Evidence under load.** A repeatable load test, bounded work per request for views that load an
  organization's records, and a recorded result. The Rust scenarios must exercise the seeded service's
  actual routes, increase the shared start rate gradually during ramp-up, and demonstrate every expected
  stored change in both write-heavy and mixed runs (WPM-D195, WPM-T749).
- **WPM-R142 Two hundred thousand workers.** One organization of 200,000 workers is a supported size, not a ceiling
  to be refused at (supersedes the 10,000 refusal of WPM-D90 once every view meets it; WPM-D95).
- **WPM-R143 API versioning by header.** The API is at `/api`, and a client selects a version with the `Accepts-version`
  request header; no URL carries a version (`/api/v1`, `/api/v2` are not used) (WPM-D98).
- **WPM-R121 Independent assurance.** A penetration test, an accessibility audit, a signed-off impact
  assessment, a translation review: recorded as gates, not claimed.
- **WPM-R122 Observability.** A request identifier on every response and in every log line; a test that logs hold
  no query strings or personal data; an audit export for a security monitoring system.
- **WPM-R123 Least-privilege database roles** and network guidance for the deployer.
- **WPM-D71 Need-to-know is decided by a table in code, not by omission.** A route is classified or a test fails.
- **WPM-D72 The audit trail is protected by the database, not only by convention.**
- **WPM-D73 A diagnosis has no column.** Health detail is not asked for, and where free text could hold it the
  field is refused or discouraged by design.

### M. Self-service, requests and workplace health requirements (proposed 2026-10-11)

Six capabilities requested together; the full text is in
[self-service-and-worker-requests.md](self-service-and-worker-requests.md). Two cut across earlier design
decisions (protected characteristics; health data) and are therefore **bounded exceptions, off by default**,
enabled only with a recorded lawful basis.

- **WPM-R124 Self-service updates** (home address, telephone numbers, personal e-mail, emergency contacts).
  **WPM-R125 Equality and diversity monitoring** (voluntary, self-declared, readable only by the worker,
  aggregate-only). **WPM-R126 Flexible working requests** (a person decides; the software computes the dates).
  **WPM-R127 Resignations** (logged by the worker, accepted by HR; never an automatic termination).
  **WPM-R128 Workplace health requirements** (immunizations as a cleared/not-cleared status, no clinical
  detail). **WPM-R129 My time-off** (allowances, days remaining, history; no sick-leave reason).
  **WPM-R130 The `/api/me` surface**, its self-service write allow-list, and one screen.
- **WPM-R131 A page for each role, per locale** — [locales-x-for-roles/index.md](locales-x-for-roles/index.md). **WPM-D79** the
  pages link to the specification and copy no changing figure.
- **WPM-D74** equality monitoring data is a bounded exception to "no demographics". **WPM-D75** a health
  requirement records the status, never the reason. **WPM-D76** self-service writes are an explicit allow-list.
  **WPM-D77** a worker's request is decided by a person; the software computes dates and never changes a
  contract.

### N. Regulatory reporting, integration and planning depth (proposed 2026-10-21)

From a scan on 2026-10-21 of open-source HR (Frappe HRMS, Odoo, Horilla, OrangeHRM), commercial
planning and HCM products (Workday Adaptive Planning, Orgvue, ChartHop, Lattice, HiBob, Rippling) and
the standards and law that reach HR software in 2026 to 2027. Each item was checked against `spec/`
first; none is built or already proposed. Most sources were secondary (vendor and law-firm summaries),
so the spec round (WPM-T268, 2026-10-24) checked every date and threshold below against the primary text where it could be reached;
what it changed and what it could not check is in [Spec round: what changed](#spec-round-what-changed-wpm-t268) at the end of this
section. The details now live in topic files: [pay-transparency.md](pay-transparency.md) (R144–R146),
[human-capital-reporting.md](human-capital-reporting.md) (R147), [regulatory.md](regulatory.md) (R148),
[integrations.md](integrations.md) (R149–R151), [positions.md](positions.md) (R152–R153),
[payroll-compensation.md](payroll-compensation.md) (R154), [joiners-and-leavers.md](joiners-and-leavers.md) (R155),
[communication-and-leadership.md](communication-and-leadership.md) (R156) and [skills-and-training.md](skills-and-training.md)
(R157–R158). Delivery is Phase 23 (WPM-T268–T285).

**Regulatory set** (one thread: equality data, worker representatives, honest aggregates):

- **WPM-R144 Pay gap indicators.** The seven indicators of Article 9(1) of the EU Pay Transparency Directive
  (2023/970; transposition was due 7 June 2026; first reports 7 June 2027 for 150 or more workers, 2031 for 100 to 149):
  the mean and median gender pay gap, the mean and median gap in complementary or variable components, the share of
  female and of male workers receiving them, the share in each pay quartile, and the gap by category of workers of equal
  value. (The first draft listed a "share receiving benefits"; there is no such indicator.)
  Computed in the pure core from pay scales (WPM-R51) and the bounded, off-by-default equality data
  (WPM-R125, WPM-D74). Cells under the floor are withheld; workers with no recorded sex are excluded
  and counted (WPM-D99). Each category says the basis on which its roles count as equal value.
- **WPM-R145 Pay transparency for the worker and the candidate.** A worker may ask for their own
  pay level and the average pay, by sex, for their category; the answer is due within a configured
  period (two months in the directive, Article 7) and the clock is computed, not assumed. A requisition carries
  a pay range before it is advertised, and the candidate record has no pay-history field.
- **WPM-R146 Joint pay assessment trigger.** Where a category's unexplained gap is at or above a
  configured threshold (5% in the directive, Article 10) and is neither justified nor corrected within the configured period (six months from the report in the directive), the
  service reports that a joint assessment with worker representatives is due (links to section J).
  It reports; a person decides (WPM-D49 spirit).
- **WPM-R147 Human capital report.** A dated, read-only report built from measures WPM already
  holds, mapped to ISO 30414:2025 metric names and to the ESRS S1 own-workforce disclosure requirements as the
  revised set (Delegated Regulation 2026/1563) numbers them (headcount and FTE by contract type, departures and turnover,
  collective-bargaining coverage, training hours, remuneration; time to fill and workforce cost are ISO 30414 measures with no
  ESRS S1 datapoint). Every figure carries its definition, source and
  exclusions; a measure WPM cannot compute is `unknown`, not zero. ISO text is licensed, so the
  repo maps names and copies no text (WPM-D100, as SFIA in section K).
- **WPM-R148 AI and scoring deployer register.** Extends the scoring register (WPM-R99) with what a
  deployer of a high-risk HR system must keep under the EU AI Act (Article 26): its Annex III
  category, the person responsible for human oversight, the date workers and their representatives
  were informed, the log-retention period (at least six months), and a per-decision explanation the
  person concerned can read. A feature with no recorded overseer shows `unknown` (WPM-D103). The
  Annex III date moved to 2 December 2027 (Digital Omnibus on AI, in force 27 July 2026); it is configuration, not code.

**Integration:**

- **WPM-R149 Read-only MCP server.** Exposes existing reads (my details, my time-off, plan totals,
  aggregates) as Model Context Protocol tools, under the caller's own token, each call audited.
  It adds no read the API does not already have (WPM-D101).
- **WPM-R150 SCIM 2.0 outbound provisioning.** Joiners, movers and leavers pushed as SCIM `User`
  with the Enterprise extension (`employeeNumber`, `manager`, `department`) to an identity provider
  (Entra ID, Okta, Keycloak). Employment attributes only; contact details stay upstream (WPM-D23,
  WPM-D102). The leaver's deprovision date is the last day from the handover.
- **WPM-R151 Outbound webhooks.** Signed (HMAC), retried, per-subscriber delivery of the outbox's
  events (hire, movement, leave approved, last day). Payloads carry URNs and event kinds, never
  personal fields (WPM-D106).

**Planning depth:**

- **WPM-R152 Position management.** A budgeted position (a seat with FTE, cost centre and funding)
  exists independently of whoever holds it: planned, approved, open (a requisition), filled, frozen,
  abolished. Vacancy is budgeted minus held FTE; over-establishment is held beyond budget. Links
  plan demand lines (WPM-T47), requisitions (WPM-R1) and post funding (section G). Common in public
  sector and health (section L) (WPM-D104).
- **WPM-R153 Current versus target organization.** Closes the open "Workforce transformation" item
  in Phase 9: a diff between the live structure and a plan's target, with span of control, layers,
  cost, skills, and roles added, removed and moved. Pure core over the cycle-safe tree (WPM-T2).
- **WPM-R154 Pay position analysis.** Compa-ratio and range penetration per band, with outliers by
  level, department and location, as aggregates with the floor. It is the evidence a future
  compensation review (roadmap) would consume, not the review itself.

**Table-stakes in the open-source field:**

- **WPM-R155 Equipment issued and returned.** Assets issued to a worker and returned, linked to the
  leaver checklist (Horilla, Odoo and Frappe all have it). No location tracking.
- **WPM-R156 Policies and acknowledgements.** Versioned policies assigned by audience, with a dated
  acknowledgement per version. Managers see counts (WPM-D35); HR sees the individual record where
  evidence is required (WPM-D105).

**Differentiators for skills:**

- **WPM-R157 Verifiable credentials out.** A completed CPD record or demonstrated skill issued as a
  signed Open Badges 3.0 credential, with its ESCO or SFIA code. The worker holds it; WPM keeps the
  issuance record only.
- **WPM-R158 Skills framework crosswalk.** Mappings between ESCO, SFIA and other frameworks so a
  skill declared in one counts in gap analysis under another. Each mapping states its basis and
  confidence; a skill with no mapping is `unknown`. Licensed taxonomies are handled as SFIA is.
- **WPM-R159 The MCP endpoint takes only tokens meant for it.** When `WORKFORCE_PLANNING_MANAGEMENT_MCP_RESOURCE` is set, `POST /mcp` accepts a bearer token only if
  its audience is that URL (RFC 8707 and the MCP authorization section); a token for another audience is a `401` that points at the
  metadata. Unset, nothing is bound and the token only has to verify.
- **WPM-R160 A manager sees how many of their team hold equipment.** The count of direct reports in work who hold equipment, and of those who
  hold none, from the equality-monitoring floor; under it nothing. No item, kind or name.

#### Spec round: what changed (WPM-T268)

Checked 2026-10-24 against the Directive's EUR-Lex text (as search excerpts: EUR-Lex refused scripted access), the Commission's FAQ on
the Directive, the AI Act Service Desk's Articles 26 and 113, the EFRAG knowledge hub's list of the revised ESRS S1 requirements, and ISO's
announcement of the 2025 edition.

| Item | The proposal said | The sources say | Action |
| --- | --- | --- | --- |
| R144 indicators | seven, including a share receiving benefits | seven in Article 9(1): the share receiving *complementary or variable components*, no separate benefits share; (g) is the per-category gap | Corrected |
| R144 first reports | "June 2027 for 150 or more" | 250 or more: yearly from 7 June 2027; 150 to 249: every three years from 7 June 2027; 100 to 149: every three years from 7 June 2031 | Corrected |
| R145 answer period | two months | "a reasonable period and in any event within two months" (Article 7) | Confirmed, with the wording |
| R145 pay history | no pay-history field | Article 5 forbids asking applicants about pay history; the range must be given in the notice or before the interview | Confirmed |
| R146 trigger | 5% unexplained gap, not corrected in a configured period | at least 5% in a category, not justified, and not remedied within six months of reporting (Article 10(1)) | Corrected: justification is a recorded step; six months is the default |
| R147 ESRS numbers | not given | revised set: S1-5, S1-7, S1-12, S1-15 (2023 set S1-6, S1-8, S1-13, S1-16) | Added to the mapping |
| R147 ISO | ISO 30414:2025 | second edition, published 24 August 2025; metric lists paywalled | Confirmed; titles unconfirmed |
| R148 Annex III date | "reported as moved to 2 December 2027" | Article 113 amended: Annex III 2 December 2027, Annex I 2 August 2028 | Confirmed; configuration |
| R148 duties | oversight, six-month logs, informed workers | Article 26(2), (6) and (7); (11) informing the person subject to a decision | Confirmed; (11) added |
| Transposition | "due 7 June 2026" | due 7 June 2026; four Member States in full by 30 June 2026, others partial or phased | Recorded as uneven; dates are configuration |
| R150 Keycloak SCIM | "tested against Keycloak's SCIM or a stub server" | no SCIM endpoint in Keycloak's core found | Marked unconfirmed; stub server is the target |

**Not checked** (open for the delivery tasks): the Directive's own rule on putting part-time pay on a comparable basis for the
indicators; the paragraph numbers inside Articles 5 and 7; any national transposition; ISO 30414:2025's metric titles; the revised ESRS
S1's datapoint detail, optionality and phase-in; AI Act Article 86 and Annex III point 4 as worded; the MCP revision to pin; and whether
Keycloak can serve SCIM.

### O. Code quality (assessed 2026-10-21)

A read-only audit of the service, the matcher and the UI on 2026-10-21. Counts came from grep and
scripts, not the compiler, so treat them as close, not exact. Two findings were checked by hand
and confirmed: the three training-plan write routes take no caller and write no audit, and a GET
of wellbeing prompts writes to the database. (The audit first said the training-plan writes had
no role check either. That was wrong: the request-level policy in `require_auth_mw` lets only a
`Write` holder through; only the need-to-know layer passes non-GETs on.) No new requirement is needed: each item restores a rule the repo already has
([AGENTS/backend-rust.md](../AGENTS/backend-rust.md),
[AGENTS/frontend-svelte.md](../AGENTS/frontend-svelte.md),
[AGENTS/privacy-and-data-rules.md](../AGENTS/privacy-and-data-rules.md)). Delivery is Phase 22
(WPM-T246–T267), and it should run before Phase 23.

**Defects (fix first):**

- `controllers/training_plan.rs` `add_course`, `remove_course`, `set_hours`: no caller and no
  audit row, so a change to the course catalogue names no one. (Fixed by WPM-T246.)
- `controllers/wellbeing.rs:343-352`: `GET …/wellbeing-prompts` stamps `reminded_on` (a prefetch
  uses up the one reminder), with no audit and the only `expect` in request handling. (Fixed by
  WPM-T247.)
- UI `routes/api/proxy/[...path]/+server.ts:57-62`: forwards every browser header except four, so
  with no session a browser-supplied `authorization` reaches the API; dot segments are not refused.
- UI `routes/admin/+server.ts:42`: the CMS script loads from unpkg with no version and no SRI, and
  this response has no content security policy.

**Service:**

- About 154 `Audit::record(&ctx.db, …)` calls sit outside the write's transaction (65 use `&txn`):
  a failed audit insert leaves a change with no audit row.
- Copied helpers: `writable_worker` ×9, `ensure_org_in_scope` ×6 (and 23 inline copies),
  `ratio_json` ×6, about 9 hand-built 403s, `BATCH` constants beside `find_in`.
- About 46 responses serialize raw rows (`development.rs`, `workforce.rs`, `hr_core.rs` and others),
  exposing internal `id`, `deleted_at` and any future column.
- Arithmetic in controllers that belongs in the pure core, now the domain crate (three fixed-point-to-display copies; the
  bodies of `working_time`, `planning/forecast.rs`, `planning/cost.rs`).
- About 68 of 78 list handlers are unpaged; `intelligence.rs` and `groups.rs` load whole tables to
  count.
- Large functions and files: `handover::apply` (235 lines), `lms::apply` (178), `learning.rs` (1,433).
- Dependencies: two `reqwest` majors (0.12 direct, 0.13 through the verifier), `sqlx-sqlite`
  enabled and unused, two `sha2` majors.
- The matcher has no `forbid(unsafe_code)`, pedantic or `missing_docs` lints, and the service builds
  it from crates.io, so local matcher changes never reach the service's tests.
- About 32 of 468 routes are in no request test (most in `development.rs`, `movements.rs`,
  `change.rs`); several rules modules have one or two tests.
- `Error::string` (a 500) for invariants; a bespoke 401 in `funding.rs`.

**UI:**

- About 40 `$effect` loaders lack the stale-response guard; the worker page (713 lines) runs six
  calls in series after seven in parallel, and one failed panel blanks the page.
- `cause instanceof Error ? cause.message : String(cause)` in 67 files: untranslated service text
  reaches every locale. Only 6 of 85 error paragraphs have `role="alert"`.
- Twelve pages have no title (WCAG 2.4.2); about 20 form controls have no label.
- `src/lib/api/wpm.ts` (4,477 lines) is typed by hand, with 75 functions returning `Promise<unknown>`,
  while the service publishes OpenAPI.
- The proxy exchanges a token on every call (about 13 per worker page) with no cache.
- Lily picker packages installed twice (direct pins at newer minors than `svelte-picker-bar` uses;
  five never imported); `adapter-auto`; an unused `apiConditional`.
- Seven areas no Playwright spec visits (`/change`, `/skills`, `/groups`, `/development`,
  `/workforce`, `/payroll`, `/requisitions/[pid]`); `smoke.spec.ts` is 2,659 lines.

**Checked and clean:** no TODO or FIXME; `unsafe` forbidden; every `/api` path is in the OpenAPI
document; money is `i64` minor units; casts are few and annotated; every `too_many_lines` allow has a
reason; no Svelte 4 syntax, no `any`, no `{@html}`; strict TypeScript; strict `kit.csp`.

### P. The electronic staff record and pay deductions (proposed 2026-10-27)

Requested together: electronic staff records, payroll information, assignment categories (where you work, what you do, areas of
work), demographics, contact information, emergency contacts, statutory and mandatory learning, qualifications and skills, cost
centres, financial coding, subjective coding, assignments, a person-centric view across roles and organizations, annual reviews,
the PADR, payslips, deductions, pensions and student loan deductions. Each was checked against `spec/` first: contact details,
emergency contacts, voluntary equality monitoring, payroll runs and payslips, skills, positions and review cycles exist, and are
referenced rather than rebuilt. The full text is in [staff-records-and-pay.md](staff-records-and-pay.md).

- **WPM-R161 Assignments** (a worker holds one or more; FTE is a contract fact). **WPM-R162 Assignment categories** (site, area
  of work, job role, staff group, occupation code; national lists imported). **WPM-R163 Cost centres**, **WPM-R164 Financial
  coding**, **WPM-R165 Subjective coding** (derived by rules; uncoded is unknown). **WPM-R166 Annual service across all roles**.
  **WPM-R167 The person-centric record**. **WPM-R168 The staff record screen** (assembles; adds no read). **WPM-R169 Date of
  birth** for pay and pension, and age bands in aggregate. **WPM-R170 Statutory and mandatory learning**. **WPM-R171
  Qualifications**. **WPM-R172 Annual reviews and the PADR**. **WPM-R173 Readiness for the next pay step**. **WPM-R174 Payroll
  information**. **WPM-R175 Deductions**. **WPM-R176 Pensions** (tiered member contributions). **WPM-R177 Student loan
  deductions**. **WPM-R178 Managing your payslips**.
- **WPM-D112–D120**: see section 3.

### Q. Absence, sickness absence, work-related stress, and help for line managers (proposed 2026-10-27)

Requested after section P: better management of absences, sickness absence and stress absence, and better help for line managers.
Full text in [absence-and-line-managers.md](absence-and-line-managers.md). It keeps WPM-D73 (a sick-leave request has no reason).

- **WPM-R179 Sickness episodes and fit notes** (dates and one answer, no content). **WPM-R180 Return-to-work conversations**.
  **WPM-R181 Absence review points** (configured; start a conversation; no Bradford factor). **WPM-R182 Long-term absence,
  keeping in touch and phased return**. **WPM-R183 Occupational health referrals** (consent first; advice stays with OH).
  **WPM-R184 Stress risk assessments about the work** (the six Management Standards areas). **WPM-R185 Absence measures**
  (never by reason). **WPM-R186 The manager's action list** (derived, what is due, never why). **WPM-R187 Guidance at the point
  of need** (content per locale). **WPM-R188 Changing manager**. **WPM-R189 Managers' own learning and support**.
- **WPM-D121–D124**: see section 3.

### R. Disability, non-visible disability, neurodivergence and reasonable adjustments (proposed 2026-10-27)

Requested after section Q. Full text in [disability-and-adjustments.md](disability-and-adjustments.md). It extends WPM-R33 and
keeps WPM-D25 (no condition, no label, no evidence flag).

- **WPM-R190 An adjustments passport the person owns** (follows the person; shared by them). **WPM-R191 "Working with me"**
  (offered to everyone; visibility the person's). **WPM-R192 Reviewing adjustments, and keeping them through change**.
  **WPM-R193 Absence rules that adjust** (disregard episodes or raise a threshold; disability leave). **WPM-R194 Adjustments for
  candidates** (never seen by a scorer). **WPM-R195 Government support schemes** (Access to Work in Great Britain; status and
  dates only). **WPM-R196 Disability equality measures, from voluntary monitoring only** (WDES mapped, not copied).
- **WPM-D125–D127**: see section 3.

### S. Succession, deputies and acting up (proposed 2026-10-27)

Requested after section R. Succession exists (WPM-R12); deputies and acting up do not. Full text in
[succession-deputies-and-acting-up.md](succession-deputies-and-acting-up.md).

- **WPM-R197 Succession on positions and roles** (incumbent derived; emergency cover). **WPM-R198 Readiness with its evidence
  beside it**. **WPM-R199 Review dates, and the successor's own view** (the successor is notified when named, changed or removed; their entry in self-service and the export).
  **WPM-R200 The equality of slates** (voluntary monitoring only). **WPM-R201 Naming a deputy**. **WPM-R202 Authority while
  deputising** (closed scopes; never confidences or pay; flexible working only with the holder's grant, or HR's while the holder is unavailable; default no). **WPM-R203 Acting assignments** (substantive kept; cover does not fill a
  vacancy). **WPM-R204 Pay while acting up**. **WPM-R205 Limits and fairness**.
- **WPM-D128–D133**: see section 3.

### T. Statutory pay protections: minimum wage, overtime, workers' compensation, unemployment insurance (researched and advised 2026-11-01)

Requested after section S: "research minimum wage protections, overtime, workers' compensation, and unemployment insurance; assess and
advise." Full text, the research with its confidence, the assessment and the advice in
[statutory-pay-protections.md](statutory-pay-protections.md). **Proposed, not built.** WPM already derives contractual overtime and holds
dated jurisdiction parameters (WPM-D144); it has no minimum wage check, no statutory overtime rules, no injury or coverage record and no
separation record.

- **WPM-R218 Minimum-wage floor check** (advisory; effective hourly pay against the floor for the worker's age band; `no floor configured` when unset).
  **WPM-R219 Overtime rules and exempt status** (contractual overtime named so; weekly, daily and double-time rules as parameters; a recorded
  `overtime_status`). **WPM-R220 Workers' compensation and employer's liability coverage evidence** (with an expiry reminder).
  **WPM-R221 Work-related injury and illness notification record** (the fact, never clinical detail; counts above the floor).
  **WPM-R222 Separation record** (from the leaver record; an export for HR). **WPM-R223 Employer-side statutory cost lines** (stubs, not
  deducted from net).
- **WPM-D154–D162**: see section 3.
- **Jurisdictions in scope (product owner, 2026-11-01):** the United States, the United Kingdom, Germany, Spain, France, Sweden, Denmark, Japan, South Korea, China and
  India. The first-pass research for them, and what it changes (a recorded "none by law", a floor with a basis, floors set below the nation, overtime by kind of day), is in
  [statutory-pay-protections.md](statutory-pay-protections.md).

## 3. Design decisions (proposed)

- **WPM-D45 Capacity is planned by pool, not by person.** Supply comes from
  FTE and leave that WPM already holds. No timesheets and no per-person
  allocation percentages. Team-level planning gets most of the value without
  creating surveillance data. *Amended 2026-11-20 by WPM-D211 (the owner's
  decision): per-person allocation is recorded, with guards; no timesheets
  still holds.*
- **WPM-D46 Unknown capacity is unknown.** A month with no partner commitment,
  or a pool with no declared skills, reports `unknown`, and the heatmap shows
  it. Over-commitment is never computed against an assumed zero.
- **WPM-D47 Key-person risk is about roles, not people.** The register exists
  to fund backups and succession, not to judge anyone. Aggregates carry counts
  only. The named list is HR-only, audited, and not in any pack or partner
  view.
- **WPM-D48 Oversight regimes are configuration.** No level names, criteria,
  thresholds or bodies ship in code or seed data, other than a synthetic demo
  scale clearly labelled synthetic. The product does not represent any real
  framework.
- **WPM-D49 Evidence, not verdicts.** The service reports whether a
  criterion's measures meet its sustain rule. A change of level is recorded by
  a person with the deciding body and date. Reported measures show their
  source, so derived and asserted evidence are never mixed silently.
- **WPM-D65 Issues and change requests are PPM's; WPM answers "what does this do to our people?"**
  See [ppm-issues-and-changes.md](ppm-issues-and-changes.md). WPM stores no issue, change request or
  baseline.
- **WPM-D50 Sequencing is a suggestion.** As with workforce plan levers
  (WPM-D28), the start check proposes; a person decides; the decision and its
  reason are kept.
- **WPM-D51** (withdrawn by WPM-D55; the id is not reused).
- **WPM-D52 Secure by default.** A fresh install enforces sign-in. Turning it
  off is an explicit, logged and visible act, and a missing key source or
  policy stops the service instead of opening it.
- **WPM-D53 A restore does not undo an erasure.** The erasure ledger holds
  only the erased record's pid and the erasure date, which is enough to replay
  the erasure and holds no other personal data. Backups expire, so the
  ledger's entries can expire with them.
- **WPM-D54 Rate limits keep no history.** Limits count in memory per window.
  No address or subject is stored or logged beyond the window, so the limiter
  adds no personal data.
- **WPM-D56 Engagement basis is not working pattern.** Whether someone is
  permanent, fixed-term, a contractor or an intern is one fact; how much they
  work is another (`fte_percent`). Mixing them (`full_time`, `part_time` and
  `contract` in one list) cannot describe a part-time fixed-term worker.
- **WPM-D57 A known end date beats an assumed rate.** Where an engagement has
  an end date, the forecast uses it. A uniform attrition rate applied to
  everyone hides a cliff of contracts ending together.
- **WPM-D58 Contractors are not on payroll.** Contractors are paid against
  invoices through their supplier, so payroll runs exclude them. Their rate is
  still personal and sensitive, and is masked like salary.
- **WPM-D59 Programmes link through posts and plans, not time.** A worker's
  link to a programme is the funding of their post or the plan line they fill,
  both facts HR already holds. There are no per-person time allocations, in
  keeping with WPM-D45. *Amended 2026-11-20 by WPM-D211: a person's planned
  allocation to a programme is recorded (WPM-R275); posts and plans remain the
  funding link.*
- **WPM-D99 A pay gap is withheld, never guessed.** A cell under the floor shows "withheld", a
  worker with no recorded sex is excluded and the exclusion counted, and an indicator with too few
  people on either side is `unknown`. The categories of equal value are configuration with a stated
  basis, never inferred from job titles.
- **WPM-D100 Standards are mapped, not copied.** ISO 30414 and ESRS S1 figures use the standard's
  metric name and an identifier; the repo holds no licensed text, as with SFIA (WPM-D69).
- **WPM-D101 An agent sees what the caller sees.** The MCP server is an adapter over existing
  endpoints under the caller's token. No tool exists without an endpoint, and no service account.
- **WPM-D102 Provisioning sends employment facts only.** SCIM carries employee number, manager,
  department, title and active state; contact details stay with the person service (WPM-D23).
- **WPM-D103 A register records; it does not certify.** The AI deployer register says what was
  recorded and shows `unknown` where nothing was. It is not evidence of compliance by itself.
- **WPM-D104 A position is a seat, not a person.** Positions hold budgeted FTE and funding kind;
  the holder is a link. No per-person time allocation (WPM-D45, WPM-D59).
- **WPM-D105 Acknowledgements are counted for managers.** Managers see how many have acknowledged
  a version; the named record is HR-only and audited.
- **WPM-D106 Events leave as references.** Webhooks and SCIM payloads carry URNs and kinds; a
  subscriber that needs more reads it through the API with its own access.
- **WPM-D108 A total is not shown when it would give a withheld group away.** Pay position
  analysis shows a total only when, in every grouping, the withheld groups together reach the floor.
- **WPM-D109 A verifier needs no account, and learns nothing about a person.** The issuer key and
  the revocation list are public; a credential names no person; the signing key is held outside
  the database.
- **WPM-D110 One audience for the service, equal to the MCP resource.** The token verifier checks one audience, so the MCP
  endpoint is bound by requiring that audience to be the resource URL, not by a second verifier. The deployer sets
  `WORKFORCE_PLANNING_MANAGEMENT_TOKEN_AUDIENCE` (or the Keycloak audience) to the `WORKFORCE_PLANNING_MANAGEMENT_MCP_RESOURCE` URL; a token for any other audience is refused on
  `/mcp` (and by the verifier on the API). Rejected: a second audience for `/mcp` only (a second verifier to keep in step through key
  rotation on both backends, and the call inside the service would then need the caller's claims passed in rather than the token,
  which touches every extractor).

- **WPM-D111 A manager's equipment count is of people, not items.** WPM-D35 said "a count of their team's open issues"; the count is of
  reports holding at least one item, so a count cannot say how much one person holds. The floor and the withheld answer are the policy
  counts' (WPM-D105).

- **WPM-D112 An assignment is a contract, not a timesheet.** Refines D45, D59 and D104: two jobs are two assignments, never a
  split of one person's time ([staff-records-and-pay.md](staff-records-and-pay.md), as are D113 to D120).
- **WPM-D113 A person is followed by `person_ref`; another employer's record stays with that employer.**
- **WPM-D114 Date of birth is held for pay and pension, and never scores anyone.** A bounded exception, like D74.
- **WPM-D115 Bank details and the national insurance number get no column.**
- **WPM-D116 Codes are configuration, and uncoded is unknown.**
- **WPM-D117 Statutory is not mandatory, and an unknown audience is not compliance.**
- **WPM-D118 Payroll arithmetic is dated configuration with its source.**
- **WPM-D119 A deduction says nothing about why, and none reveals union membership.**
- **WPM-D120 Progression readiness reports evidence; a person moves the step.**
- **WPM-D121 Stress is assessed in the work, not recorded in the person** ([absence-and-line-managers.md](absence-and-line-managers.md),
  as are D122 to D124).
- **WPM-D122 A review point starts a conversation and never acts; no Bradford factor.**
- **WPM-D123 A certificate and an occupational health report are evidence held elsewhere.**
- **WPM-D124 A manager gets a to-do list, not a file.** No free-text notes about a person.
- **WPM-D125 No label, ever** ([disability-and-adjustments.md](disability-and-adjustments.md), as are D126 and D127).
- **WPM-D126 The person owns disclosure.**
- **WPM-D127 Adjust the rule, not the record.**
- **WPM-D128 Readiness is a judgement shown with its evidence, never a computed score**
  ([succession-deputies-and-acting-up.md](succession-deputies-and-acting-up.md), as are D129 to D132).
- **WPM-D129 A successor is told, by the software, every time.** No confidential plans; the person sees their own entry, not the rank, the other candidates or the incumbent's risk.
- **WPM-D130 A deputy holds named authority, not the manager's confidences.**
- **WPM-D131 Acting cover does not fill a vacancy.**
- **WPM-D132 Acting up is a door to promotion, so who walks through it is counted.**
- **WPM-D134 A bridge carries references and aggregates, never records** ([cross-app-bridges.md](cross-app-bridges.md), as are D135 and D136).
- **WPM-D135 An inbound call acts under the caller's token; there is no bridge service account.**
- **WPM-D136 A contract that was not read is not built against.**
- **WPM-D138 to D141** each app is complete without the other; a link is an explicit mapping; one owner per fact for a linked pool; an unreachable peer shows the last figure with its age, else `unknown` ([cross-app-bridges.md](cross-app-bridges.md)).
- **WPM-D133 The holder, or HR while the holder is unavailable, lets a deputy decide flexible working, and the default is no.**
  The ABAC operation `flexible_working:decide` permits a deputy only when the grant is `true`; `null`, missing and `false` deny.
  HR's grant lapses when the holder is available again.
- **WPM-D154 to D162** (drafted 2026-11-01 by the AI assistant and **confirmed by the product owner the same day**; full text in
  [statutory-pay-protections.md](statutory-pay-protections.md)): WPM checks and warns and never decides an entitlement or files (D154); every
  statutory figure is a dated, sourced registry parameter, `unverified` until a person reads the source (D155); the minimum-wage check is
  indicative, advisory in v1 and keeps no age (D156); contractual overtime stays, statutory premium is parameters, and exempt status is a
  human-recorded fact (D157); injury records hold the fact and never the medical detail (D158); employer contributions are cost lines and
  never deductions from net (D159); "none by law" is a recorded value, and a floor has a basis (D160); a collective-agreement floor may be entered, narrowly (D161, *confirmed by the product owner 2026-11-01*); overtime is a sequence of bands and an employer rate may follow a class the deployer sets (D162).

## 4. Data and privacy summary

| New table | Holds | Personal data? |
|---|---|---|
| `skill_pools`, `skill_pool_members` (role profile or skill) | Pool definitions, operations reservation | No |
| `programme_demands` | Programme URN, pool, month, FTE, status | No |
| `partner_commitments` | Partner organization URN, pool, month, FTE, status | No |
| `post_fundings` | Worker, funding kind, end date | Yes (employment data; HR-only, retention-listed, in subject access export) |
| `governance_commitments` | Role, kind, frequency, hours | No |
| `oversight_levels`, `oversight_positions`, `exit_criteria`, `measures`, `measure_readings` | Configuration and readings | No (readings are aggregates) |
| `capacity_signals` | Condition, first-true date, acknowledged date | No |
| `erasure_ledger` | Erased record pid, erasure date | Pseudonymous (pid only); expires with the oldest backup |
| `workers` (new columns `engagement_ends_on`, supplier, route, rate) | End date, supplier URN, route, rate and basis | Yes (rate masked like salary; in export; erased) |
| `engagement_extensions` | Worker, previous end, new end, reason, decided by | Yes (HR-only; in export; erased) |
| `engagement_status_assessments` | Worker, outcome, date, reviewer | Yes (HR-only; in export; erased) |
| `post_fundings` | Worker, funding kind, programme URN, end date; no amount | Yes (HR-only; in export; erased) |
| `conversion_plans` | Worker, intent, dates, post funding kind, reason, proposer, approver, status | Yes (HR-only; in export; erased; no pay figure) |
| `plan_demand_lines`, `requisitions` (new columns) | Programme URN, FTE, basis, expected duration | No |
| `headcount_snapshots` (new columns) | Headcount and FTE per basis | No (aggregate) |
| `pay_categories` (section N) | Category of equal value, member job titles, stated basis | No |
| `pay_information_requests` | Worker, asked on, due on, answered on | Yes (HR-only; in export; erased) |
| `ai_register_entries` | Feature, Annex III category, overseer role, informed on, log retention | No |
| `webhook_subscriptions`, `webhook_deliveries` | Endpoint, secret reference, event kinds; a delivery's subject URN, status and attempts, **no body**; for a hire or an ending, the handoff `data` (a `person:` and an `organization:` reference, a date, the status change; proposed WPM-D145) | No for subscriptions (secrets by reference only); a delivery names a worker URN and, for those kinds, a person reference (erased with the worker) |
| `scim_pushes` | Worker, the provider's id, a fingerprint, retry state; no body | Yes (a link; erased) |
| `plan_org_nodes` | A plan's target structure: role key, parent role, department, title, headcount | No (roles, never people) |
| `positions` | Cost centre, budgeted FTE, funding kind, state, holder link | Holder link only (HR-only) |
| `assets`, `asset_issues` | Asset kind and tag; worker, issued on, returned on | Yes (in export; erased) |
| `policies`, `policy_versions`, `policy_acknowledgements` | Name; version, title, document reference (no text), audience; worker, version, date | Acknowledgements yes (HR-only by name; in export; erased) |
| `credential_issuances` | Worker, kind, source entry, issued on, revoked on, SHA-256 of the credential; **not the credential** | Yes (in export; on erasure revoked and cut from the person) |
| `skill_mappings` | From skill, to skill, confidence, basis, source, who and when | No |
| `cpd_entries` (new column `skill_pid`) | The skill an entry developed, optional | No (the entry already is personal and is handled as before) |
| `assignments` (section P) | Worker, position, categories, cost centre, FTE, dates, primary | Yes (employment data; in export; erased) |
| `category_vocabularies`, `cost_centres`, `coding_structures`, `subjective_rules` | Codes, labels, sources, rules | No |
| `positions` (new column `number`) | A position number | No |
| `prior_service_periods` | Person, dates, basis, recorded by | Yes (HR; in export; erased) |
| `workers` (new column `date_of_birth`) | Date of birth | Yes (person, HR and payroll; never scored; in export; erased) |
| `learning_requirements`, `learning_completions` | Subject, basis, refresher, audience; worker, requirement, date, source | Completions yes (in export; erased) |
| `qualifications` | Worker, kind, title, body, level, dates, verified by, evidence reference; no certificate | Yes (in export; erased) |
| `reviews` (new columns `kind`, sign-offs), `padr_versions` | PADR content and signatures | Yes (high; in export; scrubbed on erasure) |
| `formal_process_flags` | Worker, live yes/no, date; no detail | Yes (HR-only; in export; erased) |
| `payroll_details` | Payroll number, frequency, tax code, NI category, starter declaration, provider reference; **no bank details or NI number** | Yes (highest; payroll, HR, self) |
| `deduction_instructions` | Worker, kind, amount or rate, dates, cap, reference; no reason | Yes (highest; in export; erased) |
| `pension_schemes`, `pension_tiers`, `pension_memberships` | Scheme and tiers; worker, scheme, status, dates; no opt-out reason | Memberships yes (highest) |
| `student_loan_plans`, `student_loan_thresholds` | Worker, plan, notice dates; plan, year, threshold, rate, source | Plans yes (highest) |
| `payslip_queries` | Payslip, comment, status | Yes (self and payroll) |
| `sickness_certificates` (section Q) | Episode, dates covered, may-be-fit-with-adjustments yes/no; **no content** | Yes (health-adjacent; in export; erased) |
| `return_to_work_conversations`, `absence_reviews` | Dates, held by, support offered, actions, outcome | Yes (in export; scrubbed on erasure) |
| `keeping_in_touch_plans`, `phased_return_plans` | Frequency, method, contact dates; weekly pattern | Yes (in export; erased) |
| `oh_referrals` | Status, consent, dates, work questions; **no advice** | Yes (in export; erased) |
| `stress_risk_assessments` | Six areas, concern level, actions; no symptom | Yes (content-tier; scrubbed on erasure) |
| `adjustment_passports`, `passport_shares` (section R) | The person's words; who it is shared with, when | Yes (person-owned; content-tier; in export; erased) |
| `working_with_me_profiles` | Preferences and words; visibility | Yes (person-controlled; in export; erased) |
| `candidate_adjustments` | Three fields as WPM-R33; never scored | Yes (deleted with the application) |
| `succession_plans` (section S; new columns position, role profile, review date), `succession_candidates` (emergency cover flag) | Links and flags | Yes (as now; **now in the subject-access export**) |
| `deputyships`, `deputy_scopes`, `unavailability` | Position, deputy, rank, standing or window, accepted, scopes, the holder's flexible-working grant (`null` = no); a holder's day unavailable | Yes (employment data; in export; erased) |
| `assignments` (kind `acting`, on-hold), `acting_extensions`, `acting_opportunities`, `acting_interests` | Acting period, extent, pay treatment; extensions; an opportunity, who expressed interest, the basis of the choice | Yes (in export; erased) |
| `support_scheme_applications` | Scheme, status, dates, reference; no amount or report | Yes (person-owned; in export; erased) |

Every one of these updates [domain-model.md](domain-model.md). The named
key-person list and `post_fundings` update [auth.md](auth.md) and
[audit.md](audit.md), and `post_fundings` updates
[regulatory.md](regulatory.md).

## 5. Order

Section G (Phase 14) fixes a payroll defect and a spec drift, and needs no
other section: its payroll exclusion (WPM-T136) should land as soon as
possible. Section F (production readiness, Phase 13) is independent of A to E
and should run first among the larger pieces: it gates any use beyond a demo. Within it, R77 (standalone build and
CI) comes first so every later change is checked automatically.

For sections A to D (Phase 12):

1. Spec round (topic file, requirements, decisions, model, auth, audit,
   glossary, index, `llms.txt`).
2. Pure core: pool supply, capacity arithmetic, start check, key-person
   count, sustain-rule evaluation, readiness. Each is DB-free and clock-free,
   with exhaustive unit tests.
3. Migrations and controllers: A, then B, then C, then D.
4. UI: capacity heatmap, resilience panel, oversight position and criteria,
   the monthly pack, and cutover readiness.
5. Verification and documentation.

A comes first because B's contingent share, C's derived measures and D's
readiness all read pools.

For sections N and O (2026-10-21): Phase 22 (section O) first, its four defects before anything
else, because the later phases add controllers that should start from the shared transaction and
scope helpers. Then Phase 23 (section N): the regulatory set (R144–R148), then integration
(R149–R151), then planning depth (R152–R154), then the rest.

For section T (2026-11-01): the research round that closes the gaps in what is known (WPM-T411, WPM-T412) first, because every
figure is a parameter a person must read in its source. Then the minimum-wage floor check (R218), which needs no new data; then overtime (R219),
coverage evidence (R220) and the separation record (R222); the injury notification (R221) only after the research on what authorities require; employer cost
lines (R223) last.

For sections P, Q and R (2026-10-27): the spec round (WPM-T309) first; then section P from assignments and categories outward,
because coding, learning audiences, the action list and pensions read them; then section Q, whose action list (R186) reads P's
learning, PADR and step readiness; then section R, whose absence adjustment (R193) needs Q's review points. The two screens that
assemble others, the staff record (R168) and the action list (R186), come last in their sections. Section S follows: succession
on positions needs assignments (R161); deputies need the action list (R186); acting up needs assignments and pay (R175–R176).

## 6. Open questions

- Should oversight readiness (C) live in WPM, or in project-portfolio-management
  with WPM supplying the workforce measures? This plan puts it in WPM because
  most of its measures are workforce measures. Moving it later would mean
  keeping only R67 and R69 here.
- Should partner organizations write their own commitments (they would need a
  partner login and role), or should the planning organization record them?
  This plan assumes the planning organization records them, with a `source`
  note.
- Should the funding horizon carry money? This plan says no (WPM-D45 spirit:
  kind and date are enough to see the cliff).
- Where do the sibling crates come from: crates.io releases, or a pinned git
  revision? Which CI host runs the checks?
- Should rate-limit counts be shared across instances (which needs a shared
  store), or held per instance?
- Who owns the DPIA for the demo: the maintainers, with a named reviewer?
- Should a contractor's rate live in WPM at all, or only the fact of the
  engagement, with rates in a procurement system?
- Which reminder window and extension threshold are sensible defaults, and
  should a jurisdiction setting supply them?
- Section N: which member state's transposition of 2023/970 is the demo's reference, given that
  thresholds and periods differ between them? Is the AI Act's Annex III date now 2 December 2027 in
  the Official Journal? Is the simplified ESRS S1 delegated act final, and which pay-gap datapoint
  did it keep?
- Section N: should the MCP server live in this repo or beside the API as its own crate? Should
  SCIM also accept the identity provider's inbound feed, or only push?
- Section O: should audit writes outside a transaction be fixed controller by controller, or should
  `Audit::record` stop accepting a bare connection so the compiler finds every one?

- Sections P to R: is date of birth in WPM (WPM-D114) acceptable, or should pension eligibility be a recorded fact from the payroll
  provider so WPM holds no date of birth at all? Should a payslip query allow attachments? Which jurisdictions beyond the UK should
  the deduction configuration be checked against first?
- Section P: should a costing split of one assignment across cost centres be added (it is a split of pay, not of time), and
  should the worker row's department, title and FTE columns later be retired in favour of the primary assignment?
- Section Q: should "related to work" on an episode be offered at all, or should the stress risk assessment simply be offered
  after every episode? Who writes the generic guidance pages, and who reviews them before a deployer relies on them?
- Section T: advisory or blocking for the minimum-wage check; the set and the order of the eleven jurisdictions are answered (2026-11-01: by population size, India first); whether the
  injury record is wanted and who may read it; whether a separation record belongs in WPM; who confirms each profile's figures against the source, and how often.
  Full list in [statutory-pay-protections.md](statutory-pay-protections.md).
- Section R: is the HR-only count of in-place adjustments in a change's impact view (WPM-D127) the right exception to WPM-D25, or
  should a change only prompt HR to ask the people in scope?


## 7. Out of scope

- Programme schedules, critical chain, critical path and similar scheduling
  techniques, budgets and earned value. These belong to
  project-portfolio-management (WPM-D55); WPM supplies capacity.
- Clinical or operational go/no-go decisions.
- Any real oversight framework, organization, government or board, as data or
  as seed.
- Individual time tracking.

## U. Individual goals tied to reviews (proposed 2026-11-02)

Full text: [individual-goals.md](individual-goals.md). **Built.** A worker's goals, with measures and check-ins, feed the PADR
(WPM-R172) and the performance review; a signed review keeps a snapshot (WPM-D165). Goals are review-confidential (WPM-D164), never scored or
ranked across people (WPM-D163), and team or company OKRs are referenced by an optional alignment reference, never held (WPM-D166), so WPM works
alone. Requirements WPM-R224 to WPM-R226; tasks WPM-T428 to WPM-T433 (Phase 27).

## Local-first CI/CD (2026-11-04)

Research and advice are in [local-ci-cd.md](local-ci-cd.md); the tasks are WPM-T436 to WPM-T445 in [tasks.md](tasks.md). In one line: make the local machine the place CI runs and records its result, and make hosted runners a weekly second opinion. Order: measure; one entry point; local containers; a pre-push gate; parallel database suites; an attestation and commit status; narrow the hosted workflow; nightly jobs. Not taken: `act` as the plan, a Forgejo runner, a GitHub self-hosted runner.

## Learning, upskilling and economic viability (2026-11-04)

[learning-economics.md](learning-economics.md): WPM knows what people need to learn but not what learning costs or returns. Proposed: a course fee (unknown is never free), the cost of the hours beside the fees, a train-or-hire comparison, and a stated benefit with payback and net present value (no benefit is unmeasured, never not viable). Tasks WPM-T446 to WPM-T453 in [tasks.md](tasks.md). Not taken: valuing a skill from market pay, attributing a business result to a course, ranking people by return on training.

## V. Lessons from a Rust rewrite (proposed 2026-11-16)

[lessons/integration-hub-rewrite-it-in-rust/index.md](lessons/integration-hub-rewrite-it-in-rust/index.md) assesses 16 engineering and process ideas from an HL7 v2
integration hub being rewritten in Rust, spec-driven as WPM is. **Advised order:**

1. The cheap safety rules: a time limit on every CI job; the whole configuration checked at start, with every error
   reported together; and a planted marker that never reaches a response or a log.
2. What makes the spec checkable: a list of requirements no test cites; property fuzzing of the pure code that reads
   untrusted input; and golden files for what WPM sends to other systems.
3. The missing operational feature: given-up webhook deliveries, shown and replayed in a batch an administrator chooses.

The hub's single gate and run record fold into the local-first CI work already planned (WPM-T437, WPM-T441). Proposed
WPM-R248 to WPM-R252 and WPM-D197 to WPM-D200; tasks WPM-T508 to WPM-T521. Every decision is the owner's.


## W. Worldwide production readiness review (2026-11-19)

A German expense entry of `12.50` produced 125,000 euro cents in the UI
parser. The form had no way to distinguish that result from an intentional
entry of `1.250,00`. WPM-T550 fixes the point where the original text is
still available. For any demo data under review, compare a suspect item
with its original claim before correcting it. The stored cents alone cannot
identify affected items. [Worldwide decision WPM-D204](worldwide.md)

The review identified two other boundaries that could change a value before
the service sees it.
The proposed order reflects the consequence of recording the wrong value.

1. **Incident and report times (WPM-T551).** The injury form converts each
   local time with `new Date(local).toISOString()`. In a runtime set to
   Berlin, entering 02:30 on 29 March 2026 yielded 03:30 local. On 25 October
   the same entry selected the first of two possible instants. WPM-T551 makes
   the zone visible and requires the recorder to resolve both cases before
   saving. [Worldwide decision WPM-D205](worldwide.md)
2. **Large budgets and salaries (WPM-T552).** The service accepts integer
   minor units, while the UI reads a decimal amount into a JavaScript
   `number` before scaling it. With two decimal places, `70368744177664.01`
   became `7036874417766402` minor units. Define the range that survives the
   full write, read, edit, and export journey. WPM-T552 sets the inclusive
   JSON boundary at ±9,007,199,254,740,991 minor units and preserves the
   decimal digits on either side of it. [Worldwide decision WPM-D206](worldwide.md)

**Deployment advice.** Keep trials on synthetic records. Before the first
deployment with real records, have professional reviewers exercise the target
languages in the actual workflows (WPM-T155), commission the independent
security and accessibility assessments (WPM-T201–T202), and rehearse recovery
on the intended platform, including replay of erasures (WPM-G4). The deployer's
privacy sign-off (WPM-G5) and validation of any payroll rules it intends to
use (WPM-G2) also remain open. [Path to production](../locales/en-001/path-to-production/index.md)


## X. Customer feedback: planning depth, pay configuration and versioned scenarios (assessed 2026-11-20)

A customer sent a list of goals, needs, two bonus frameworks and scenario capabilities for workforce planning, with NHS Agenda
for Change named. Each item was checked against `spec/`. The full assessment, proposed requirements **WPM-R254–R266** and
decisions **WPM-D207–D213** are in [workforce-planning-and-scenarios.md](workforce-planning-and-scenarios.md); tasks
**WPM-T553–T573** are in [tasks.md](tasks.md). Nothing is built, and every decision is the owner's.

**Assessment.** The current-state pillar answers most of the list already: headcount and FTE, roles, levels, a role's band
and a worker's band and step, positions and the establishment, pools with programme demand and the constraint pool, the
start check, contingent tracking, plans with forecast, competency gap and cost, and the org-shape diff. The gaps fall into five
groups.

1. **Pay configuration (the customer's sharpest need).** Scales are code constants (WPM-D38), so an authorized user cannot
   change a band, pay point or value, and a post has no grade. R254 makes scales dated, sourced data published by two people
   (WPM-D207); R255 gives a post its band and pay point as a reference, not an amount (WPM-D208).
2. **Combined analysis.** Aggregates exist one dimension at a time. R256 allows up to three combined, with complementary
   suppression, because a floor per cell does not stop recovery by subtraction (WPM-D209).
3. **Structure and services.** No directorate or team levels and no services as demand. R257 adds organizational units and the
   service delivery model; R258 lets products and services claim capacity and gives a critical service a floor, the bottleneck
   warning.
4. **Scenarios.** Plans coexist but have no lineage, versions, levers beyond attrition, or comparison. R261 adds budget change or
   freeze, hiring freeze, shortage, recruitment lag and priority levers, with immutable versions (WPM-D212); R262 assembles the
   impact on workforce, cost, skills, training and timelines; R263 is the as-is versus to-be view; R265 measures forecast accuracy
   against later snapshots.
5. **Allocation and finance.** Slack, conflict, reallocation suggestions and an internal-first check (R259, WPM-D210); planned
   versus actual at pool level (R260, WPM-D211); the cost forecast out to finance and budget envelopes in (R264); an overview
   page (R266).

**Where the feedback meets an existing decision.** "Resource allocation", "over-allocation" and "planned versus actual effort"
read naturally as per-person allocation percentages and timesheets. WPM-D45 and WPM-D59 declined both. **The owner decided on
2026-11-20 that WPM tracks per-person allocation** (WPM-D211, WPM-R275). A person's planned share of time per programme,
product or service is recorded, with over-allocation, availability and clashes with leave. Named reads are limited and
audited, tracking is switched on per scope, and no utilization score exists. Timesheets stay out, so actual effort remains a
pool aggregate (R260), and scheduling stays in PPM (WPM-D55). The first draft of this section kept WPM-D45; it was rewritten
the same day.

**Bonus frameworks.** ITIL (Version 5) is real (released 2026 by PeopleCert, with AI Governance as its extension module), but its
practices are available only to members, so WPM maps names (product, service, value stream) and copies no text (WPM-D100,
WPM-T569). The AI governance part already has a home in the deployer register (R148). The Agile Manifesto is served by stable
team capacity and cheap, frequent re-planning, never by individual velocity (WPM-D213, WPM-T570).

**Advice to the customer.** WPM can meet the Agenda for Change asks (configurable scales, a grade per post, reporting by band
and pay point) and the scenario asks as proposed. It deliberately won't track individuals' time or effort, and it hands
timeline impact to the portfolio tool. Treat it as demo software on synthetic data until the path to production is complete.

**Order.** The spec round and the two research tasks come first (WPM-T553–T554). Then pay configuration (T555–T558), because it is
the customer's sharpest need and others read it. Organizational units and analysis follow (T559, T568), then services and
allocation signals (T560–T563). After those come scenarios and impact (T565–T567, T572), then finance and the overview (T571,
T573). Per-person allocation (T596–T600) follows organizational units and services (T559–T561), because an allocation names
a demand source and is tracked per unit; planned versus actual (T564) reads it.

### Open questions (section X)

- ~~WPM-D211: keep allocation at pool level, or allow per-person allocation?~~ **Answered 2026-11-20: WPM tracks per-person
  allocation** (WPM-R275). **"Resource manager" is a role** (answered 2026-11-20, WPM-R276): a membership role an `org_admin`
  grants, or the identity-provider role `wpm-resource-manager`. Still open: should the owner of a demand source see named
  allocations to it by default, or only when the deployer turns that on?
- Should per-person actual effort follow later (a timesheet), or stay out? WPM-D211 keeps it out for now.
- Where do actuals come from: PPM through the bridge, the pool owner by hand, or both? Does PPM's contract (not yet agreed)
  carry them?
- Who holds `pay_scale_admin`: HR, payroll or a separate role? Is a second person always required to publish, or can a small
  deployer turn that off with a recorded reason?
- Should a scenario's hiring freeze move positions to `frozen` when the scenario is adopted, or only report the effect?
- Organizational units versus cost centres: two trees (proposed), or the cost-centre tree with levels?
- Which service catalogue owns products and services (a CMDB, PPM or a WPM register)? WPM-D134 says WPM keeps only references.
- Should ABAC scope by unit subtree replace the flat `department` attribute?


## Y. Supplier assurance for a health buyer: NHS Wales as the worked example (assessed 2026-11-20)

The owner supplied preparation notes for a security audit by NHS Wales of an organization that hosts, supplies and supports
WPM. The assessment, proposed requirements **WPM-R267–R274** and decisions **WPM-D214–D219** are in
[supplier-assurance.md](supplier-assurance.md); tasks **WPM-T574–T595** are in [tasks.md](tasks.md). Nothing is built, and
every decision is the owner's.

**Assessment.** The notes are right about the central point: the buyer assesses **the supplier**, not the open-source
project. About half of what they list is organizational: the Article 28 agreement, Cyber Essentials Plus, ISO/IEC 27001, WIGTK
onboarding, vetting, UK-based support, a 24/7 incident service and insurance. No code meets those; they are supplier's tasks
(WPM-T590–T593). Several figures in the notes (24 to 48 hours for a breach notice, 14 calendar days for critical patches,
vetting levels) were **not found in a primary source** and are recorded as unverified until WPM-T574 reads them.

The software's position is strong where WPM's design rules already bite. No sickness reason can be recorded (WPM-D73), no
diagnosis column exists, and there is no disciplinary case record at all, so the hardest field-separation question has the
best answer: the field does not exist. Pay is masked and reads are need-to-know. Sign-in goes only through the identity
provider, with no local passwords and no shared accounts. The audit trail is hash-chained and exportable to a SIEM, and backups
are encrypted. The licences (MIT or Apache-2.0 among the options; no AGPL) permit hosted supply without disclosing changes.

**The gaps the software should close**, in order of what a buyer's test would find first:

1. **Support access** (R267): there is no support role, so today a supplier's engineer would need an administrator account.
   That is the "unmonitored vendor access" the buyer fears most. Grants approved by the buyer, scoped, expiring and audited fix it.
2. **Exit** (R273, R274): no whole-organization export and no destruction record. Both are contractual must-haves.
3. **Isolation and residency** (R268, R272, R277): a pin to one buyer, a database that knows which deployment it belongs to
   and refuses any other (R277, added 2026-11-20 to match CRM-R105 in the sibling CRM), and a declared, checked list of where
   data goes, which is also the software's half of the sub-processor register.
4. **Audit anchoring** (R271): the open "truncated tail" gap on the path to production.
5. **MFA required** (R269) and **column encryption** (R270) for free text and special-category fields, not for salary
   (WPM-D217).

**Advice.** Do not answer "met" for any control until its evidence exists (WPM-D61). Begin the long-lead supplier items now,
in parallel with the software work: Cyber Essentials Plus, the ISO/IEC 27001 scope, DHCW onboarding, and booking a CREST or
CHECK tester. Build R267 and R273–R274 before the test is booked, so the tester exercises them. Keep the buyer's configuration
and the supplier's certificates out of this public repository (WPM-D214). Until the path to production is complete, offer
WPM to a buyer only as a pilot on synthetic data.

**Order.** WPM-T574 (sources) and WPM-T589 (the pack template and a refresh of stale checklist answers) come first. Then
support access (T576–T577, T586), exit (T594–T595), the deployment binding, the pin and residency (T603, T578, T584), anchoring (T588), MFA (T579),
encryption (T582), and scanning and the SLA (T580–T581). The pen-test scope (T587) follows those. The supplier's tasks
(T590–T593) run alongside from the start.

### Open questions (section Y)

- Who is the supplier: the owner's own organization, or a partner? The answer decides who holds the supplier's tasks.
- Break glass (R267): offer it at all, and if so, is 1 hour right?
- Column encryption (WPM-D217): is leaving salary in the clear acceptable to the buyer, or must it be encrypted at the cost of
  moving aggregates into the service?
- IP address in the audit trail (WPM-D218): refuse, or offer it as a buyer's setting?
- Which key management service, and is a hardware-backed key required?
- Destruction of backups (WPM-D219): is "destroyed on expiry, with dates" acceptable, or must backups be held per buyer so that
  destroying a key destroys them at once?

## Z. Lessons from an independent review of a large organization (proposed 2026-11-24)

[lessons/20261124/index.md](lessons/20261124/index.md) assesses 17 ideas from a published independent review of how one large
organization sets direction, takes decisions, leads its people and follows through. The source is anonymous on purpose, and
nothing recorded from it names it or quotes it. The owner asked on 2026-11-24 that the ideas be recorded here, in
[tasks.md](tasks.md) and in the spec. The requirements **WPM-R288–R298**, decisions **WPM-D231–D237** and tasks
**WPM-T648–T659** are in [leadership-continuity-and-reorganization.md](leadership-continuity-and-reorganization.md). Nothing
is built, and every decision is the owner's.

**Assessment.** The review's loop was: leaders changed often, posts stayed empty or were covered temporarily while a long
reorganization was undecided, authority moved upward, people stopped speaking, and less got done. WPM can show the structural
half from facts about positions and dates, with no judgement of anyone. It holds positions and statuses, vacancy FTE, dated
extensions, change initiatives and consultation windows, an anonymous pulse and succession plans, but **no dates on a position's
state, no history of who held a post, no approval step on a requisition, and no clock on a reorganization**. Those are what
the four first ideas add.

**Advised order.**

1. State and holder history (T648, T649), because each month without it loses history that cannot be rebuilt.
2. Vacancy age, hold reasons and review dates (T648); requisition status history (T650).
3. Acting up, secondment and interim, three distinct categories, on the acting-up work already specified (T651); then the reorganization clock (T652).
4. Answered feedback and the sustained rule (T653, T654).
5. Authority, succession and the manager offer (T655, T657, T656); the directory of routes (T658).
6. The rest (protected time for leads, early leaving, change load, plans seen by those who deliver them, decisions explained,
   recognition) wait on the [roadmap](roadmap.md) until a deployer asks.

**Kept away from, on purpose (WPM-D231, WPM-D232).** Any score for trust, culture, morale or leadership; tracking leaders'
visits; conduct records; free-text manager notes; promotion-fairness inference; ranking of units; and **holding concerns**, which
WPM should not do because it is HR's system and many concerns are about managers and HR.

**Risks.** Measures become targets (a vacancy age can be cut by abolishing the post, so abolished posts sit beside it); an
approval step must not be added where a deployer had none; leadership data is about few people, so when in doubt withhold, and
say so.

### Open questions (section Z)

- ~~May WPM keep who held a position and when, for how long, and for which roles (R290)?~~ **Decided 2026-11-24: yes**, for critical posts, under the staff-record retention rule.
- ~~Do `secondment` and `interim` join the acting assignment while it is unbuilt (R291)?~~ **Decided 2026-11-24: yes**, as three distinct categories (`acting_up`, `secondment`, `interim`), tracked as WPM-T651.
- ~~Question 3.~~ **Decided 2026-11-24:** track a requisition's status changes (drafted, proposed, funded, advertising,
  interviewing, evaluating, extending offers, accepted), WPM-R292; `proposed`, `funded` and `evaluating` are a setting, off for
  an existing deployment.
- ~~Is a directory of routes plus counts enough for speaking up (R298)?~~ **Decided 2026-11-24: yes, for now.**
- Who may read the span measure, every signed-in caller or HR and the line (T659)?

## AA. Lessons from DHCW's roadmaps repository (proposed 2026-11-29)

[lessons/20261129/index.md](lessons/20261129/index.md) assesses what the public repository of Digital Health and Care Wales's roadmap
editor (the worked-example buyer of section Y) does for sign-in, sessions, keys, tests and guides, and checks each point against
WPM by reading. The requirements **WPM-R299–R301**, decisions **WPM-D238–D241** and tasks **WPM-T673–T680** are in
[browser-session-and-key-hardening.md](browser-session-and-key-hardening.md). T673–T676 and T678 are in progress; T677 and the remaining open decisions below are the owner's.

**Assessment.** Most of it WPM already matches: algorithm allow-list, issuer, audience and lifetime checks, `oid` as the person
key, `no-store` and the security headers, query redaction in the request log. The architecture that does not fit (forced
row-level security per tenant, server-side sessions, identity linking, invitations) is left out on purpose, since WPM is one
deployment and one database and identity belongs to the provider. Three faults are real, and two records are wrong.

**Advised order.**

1. The interface's proxy proves a state-changing request is its own (T673). The model's T14 says "not assessed".
2. A provider's key rollover stops sign-in until the next hourly refresh; bound a refetch on an unknown key id (T674).
3. The threat model covers the session it leaves out, with a test cited for every row it calls mitigated (T675).
4. Entra guidance and the supplier-assurance row, with the primary-source reading already queued as T574 (T677).
5. No fixed pauses in tests (T676); ids a script counts, and guides that are a rulebook (T678).
6. One full-stack test with sign-in on, since the proxy and the key refetch are unit-tested only (T679).
7. A tab knows whose session it holds; an ended session is not a failure (T680, R301).

**Decided 2026-11-30:** the private-first rule for an exploitable gap applies now, to the maintainer and agents too ([SECURITY.md](../SECURITY.md) §6).

**Open questions (section AA).** `Lax` or `Strict` on the session cookie? Adopt the rulebook test for `AGENTS/`? The advice on each is in the lessons file.

**Addendum 2026-12-02.** The commits since (about 25, read by message and file list, no code) add five points, in
[bounded-waits-and-release-approval.md](bounded-waits-and-release-approval.md): a deadline on every database wait (T686), a release approved in
a protected environment (T687), the local-HTTP cookie as an explicit opt-in (T688), a scan for private identifiers (T689) and `plpgsql_check`
(T690, optional). Advised order: T686 first (it closes a hang that T683's locks make possible), then T687, T688, T689; T690 only if the owner
wants the image. **Built 2026-12-02:** T686 (deadlines set; the `503` answer needs `axa`), T688, T689, T690. **Open owner decisions:** the default deadlines, the `axa` classification, who approves a release (T687).

## AB. Next for health and government use (2026-12-10)

A pass against the goal "production use for medical, clinical, hospital and governmental organizations". It built seven open tasks
and ordered the rest. The order below comes from reading the open entries in [tasks.md](tasks.md), not from a new assessment of each,
and it changes no gate: WPM stays demonstration software ([the path to production](../locales/en-001/path-to-production/index.md)).

**Built in this pass** (each entry in [tasks.md](tasks.md) says what was verified and what was not):

| Task | What changed | Why it matters to this audience |
| --- | --- | --- |
| WPM-T709 | A worker's timesheet is paged, and a day's overtime is from the whole day | A long timesheet no longer under-reports overtime without a word |
| WPM-T713 (WPM-R317) | A registration that has not started is `not_started`, and the screen says the status is an expiry status | A clinician's registration is not shown as valid before it begins, and nothing implies the register was checked |
| WPM-T723 (WPM-D260) | A withheld payslip amount is `null` and flagged in the API, and "Withheld" on screen; a blank tolerance is not saved as 0 | Hidden pay cannot be read, totalled or exported as pay of nothing |
| WPM-T724 | A skip-to-content link; the remaining unlocalized labels | Keyboard and screen-reader users reach the content; WCAG 2.2 AA bypass blocks |
| WPM-T706–T708, WPM-T749 | The load tester counts failures, reports measured percentiles, and ramps up against seeded routes | CI checks five stored changes per scenario. Capacity measurements still come from the shell script |
| WPM-T750 | Two tutorials for a newcomer and an evaluator | A buyer can try the demo and find each assurance document |

**Built since** (2026-12-11 and 2026-12-18; again, each entry says what was verified):

| Task | What changed | Why it matters to this audience |
| --- | --- | --- |
| WPM-T578 (WPM-R268) | A deployment can be pinned to the organizations it serves | One buyer's service refuses another organization's data and tokens |
| WPM-T603 (WPM-R277) | A database knows which deployment it serves; production does not start unnamed | A service cannot be started against another buyer's database by mistake |
| WPM-T579, part (WPM-R269) | A token can be required to show a multi-factor sign-in | The buyer's sign-in policy is enforced by the service too |
| WPM-T586 | Tests hold who learns what, field by field | Evidence for a data protection impact assessment |
| WPM-T760 (WPM-R318) | A person keeps their own skills, career history, aspirations, backups, groups, qualifications and swaps | The profile page works for an employee with sign-in on, and their pay and grade stay out of reach |
| WPM-T753, WPM-T758 (WPM-R114) | Reads of leave, emergency contacts, expense claims, job level and post holders are audited | "Who looked at this person's record?" has an answer |

**Advised order for what is open.**

1. **Records that can still be wrong.** WPM-T670 (the pay period matches the calculation), WPM-T710 and WPM-T711 (the shift board shows
   every shift, and leave approved after assignment shows as a gap), WPM-T712 (a time zone for the duty site; the owner decides where
   it lives), WPM-T668 and WPM-T669 (a committed action survives a lost response). A rota that reads as filled when it is not is the
   nearest thing here to a patient-safety hazard.
2. **Decisions before any healthcare use (the owner).** WPM-T714: site, role, competence and supervision per duty; the verification
   source and date of a registration (WPM-R317 says what is missing); the downtime rota; clinical safety assurance where it applies.
   Spec first; none is built.
3. **Sign-in and the session.** WPM-T673 to WPM-T680 (the proxy's own-request proof, key rollover, one full-stack test with sign-in
   on, an ended session), WPM-T579 (multi-factor context required in the token), WPM-T746 (the inspector's realm role).
4. **What a health buyer's supplier assurance asks for.** WPM-T576 to WPM-T578 (support access approved by the buyer, a deployment
   pinned to its organizations), WPM-T580 (scan the image), WPM-T687 (a release waits for an approver), WPM-T725 (the release gates),
   WPM-T715 (a container image for the interface).
5. **Operator documents that match the code.** WPM-T726, WPM-T718, WPM-T719, WPM-T727.
6. **Lists and screens.** WPM-T721, WPM-T722, WPM-T751 (what this pass found and left), WPM-T728.
7. **People other than the author.** WPM-T201 (penetration test), WPM-T202 (accessibility audit with assistive-technology users),
   WPM-T155 (professional translation review). No software task replaces these, and each locale string added here is one more
   unreviewed translation.

**Open questions (section AB).** Should a masked payslip's `null` amounts be a breaking change note for integrators in the next
release, or wait for a major version (WPM-D260 took the first)? Should the Rust generator be kept long term?
It now checks scenarios in CI. Only `scripts/load-test.sh` supplies quoted timings (WPM-T749).

## AC. After the audit of 2026-12-22 (proposed 2026-12-22)

The [audit](../docs/audits/2026-12-22.md) of `08bb9d86` found 93 things to correct: 9 high, 47 medium and 37 low. Security and privacy findings
are handled privately and come before step 3. The tasks are WPM-T765 to WPM-T807 in [tasks.md](tasks.md); the new requirements are WPM-R320 to
WPM-R327. This order goes ahead of section AB's, whose open tasks keep their own order after it.

**Advised order.** Step 1 was built on 2026-12-22, with WPM-T808 to T810 from the audit's second pass, whose other findings are not yet tasks.
Step 2 was built on 2026-12-23.

1. **Wrong pay and lost data.** WPM-T765 (overtime for part-time workers), T766 (people working their notice), T767 (one run a month), T775 (contact
   details), T776 (Cancel). Small changes, each with a test that fails first.
2. **Checks that mislead.** WPM-T796 (`make test`), T797 (Dependabot), T798 (documents that are skipped). Small, and the rest relies on them.
3. **People who are blocked.** WPM-T783 with T761 (what employees may do), T792 (Android sign-in).
4. **Employment records.** WPM-T768 to T774 in the service, T777 to T780 in the interface.
5. **Coverage to 99%.** WPM-T802 to T804. Each fault fixed in steps 1 to 4 brings its own tests, so measure again before starting.
6. **Operations and speed.** WPM-T782, T786 to T791, T799 to T801.
7. **The rest.** WPM-T781, T784, T785, T793 to T795, T805 to T807.

**Open questions (section AC), for the owner.**

| Question | Advice |
| --- | --- |
| Are arrears owed for part-time overtime in runs already paid (T765)? | This is demonstration data; say so in the changelog, and leave paid runs as they are |
| Is a supplementary run for a month wanted (WPM-R322)? | Not until one is specified with its own kind |
| Does ending employment cancel shifts and close enrolments (WPM-R323)? | Yes, as [hr-core.md](hr-core.md) already says. **Decided so, 2026-12-25** |
| May leave requests overlap (WPM-R325)? | No (built so on 2026-12-24, WPM-T770; say if it should change) |
| Is a monthly minimum wage compared by the month (WPM-D267)? | Yes, for a run of one calendar month. **Decided so, 2026-12-25** |
| Is 99% the floor for the interface, with unit and browser tests together (WPM-D268)? | As the goal, reached by a floor that only rises |
