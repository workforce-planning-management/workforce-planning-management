# Pillar 1 — Talent acquisition & onboarding

## Requisitions (the opening)

A requisition is the funded opening: title, department, headcount,
salary band, hiring manager. Its pipeline is a strict state machine
(`draft → open → interviewing → offer → accepted → filled | cancelled`,
with `offer → filled` still legal and optional stages `proposed`, `funded`,
and `evaluating` enabled via `WORKFORCE_PLANNING_MANAGEMENT_REQUISITION_OPTIONAL_STAGES`,
off by default; WPM-R1, WPM-R292) — pure-core rules, off-path actions refused
with the current state named (the PPM proposal-pipeline pattern). `filled` is
reached when hires meet headcount.

Every status move is recorded in the append-only `requisition_status_moves`
table (migration 158, WPM-T650): `GET /api/requisitions/{pid}/history` returns
moves and calendar-day stage durations (unknown starts reported as `null`,
never zero; WPM-D234), and `GET /api/requisitions/pipeline-metrics?organization=`
reports funded-unfilled waiting by stage, proposed waiting, returns by stage
and reason, and cancelled counts beside funded time (WPM-D235), naming no person.

When several applicants have offers, each worker number draft belongs to one application. A refusal keeps
the draft for retry. A successful hire clears only that application’s draft (WPM-T830).

## Applications (the ATS pipeline)

Each application binds a candidate to a requisition and advances
`received → screened → interviewing → offer → hired | rejected |
withdrawn`. Interview rows record scheduling (when, kind, an
optional `worker:`/`person:` interviewer ref) and outcomes, so the
pipeline view answers "who is waiting on whom". **Hire** is the
conversion moment: an offer-stage application mints the Employee
record (`status = onboarding`) with the agreed salary, links back to
the application for provenance, and counts toward the requisition's
headcount.

### WPM-R324 — Hiring obeys the requisition and the worker rules

From the [audit](../docs/audits/2026-12-22.md) of 2026-12-22; built 2026-12-24. The requisition is locked and judged when the worker is created: a hire is
refused when the requisition is not in a hiring state (`open`, `interviewing` or `offer`) or its headcount is used. A candidate has one live
application for a requisition: a rejected or withdrawn one does not count, so they may apply again. The worker created passes the same
checks as one created directly or changed: FTE from 1 to 100, a salary that is not negative, and a currency beside it. The database holds
those three as well; a row stored earlier outside them is marked `figures_before_rules` and stays writable, so it can be corrected, ended
or erased. An application made twice before this stays as it is. (WPM-T769)

## Selection testing

Hiring decisions lean on **selection tests** — job simulations, skills
assessments, and judgement tests — alongside interviews. WPM records
them through the assessment surface
([talent-development.md](talent-development.md) § Assessments): a
sitting is booked against the **candidate** and, when it belongs to a
hiring process, against the **application** (the service refuses a
sitting whose application belongs to a different candidate, so a
result can never be filed against the wrong person).

`GET /api/applications/{pid}/assessments` is the hiring view: what the
candidate has been asked to do, how many sittings are still
outstanding, and how the completed ones read.
`GET /api/candidates/{pid}/assessment-profile` gives the
cross-category picture including `selection_suitability` — the mean
percentile of current selection results.

That figure is **reported, never prescriptive**: WPM does not rank
candidates, does not recommend a hire, and does not gate a stage
transition on a score. Assessment results are one input a human
weighs, and the payload says so (every derived figure names its
derivation and is `null` rather than zero when nothing was measured).

## Candidate pool

Candidates persist beyond a single application (source: applied /
referral / sourced), with tags for discovery and an optional
`person_ref` when they match a person-service record. Retention is
**consent-bounded** (`consent_until`); expired-consent candidates are
excluded from search and flagged for purge (see
[regulatory.md](regulatory.md)). A new requisition searches the pool
by tags/title before advertising.

## Onboarding

Hiring seeds a per-employee checklist from a template: contract
signature, background check, right-to-work, tax forms, equipment,
induction training. Items complete or are explicitly waived (audited);
the employee can only **activate** (`onboarding → active`) when every
item is closed — the "ready before day one" guarantee as a state-machine
precondition rather than a hope.

## Views

- Requisition board: pipeline columns with application counts.
- Application list per requisition, stage-ordered, with interview
  schedules and ageing.
- Candidate pool search (tags, title, source, consent state).
- Onboarding tracker: new hires × open checklist items, due dates.
