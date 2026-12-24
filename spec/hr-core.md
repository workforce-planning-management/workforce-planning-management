# Pillar 3 — HR service delivery & admin

## The employee record

The single source of **employment** truth (identity stays upstream):
status lifecycle `onboarding → active ⇄ on_leave → offboarding →
terminated | retired`, employment facts (type, FTE, department, job
title, location), the manager edge, hire/termination dates, and the
salary (minor units — **sensitive**, masked by default). Terminating
an employee stamps date + reason, cancels future shift assignments,
and closes open enrollments (all audited). Somebody who withdraws their
notice goes from `offboarding` back to `active`, and so back into payroll;
while an accepted resignation stands, it is recorded as rescinded first
(WPM-T820).

### WPM-R323 — Ending employment has a date and settles what is open (proposed)

Proposed 2026-12-22 from the [audit](../docs/audits/2026-12-22.md); not built. Moving a worker to `terminated` or `retired` takes an **effective date**: not before the hire date, by
default the leaver record's last day, else today. In the same transaction, shift assignments after that date are cancelled, open
benefit enrolments end on it, and posts held are released, each audited. *Today:* the date is always today, and only the status
and that date change, which is less than the paragraph above says. (WPM-T768)

## Org chart

Derived from `manager_pid`: the tree is materialized per request
(`GET /org-chart?root=`), cycles are refused at write (the DFS check
patient-flow uses for dependencies), and a manager's **team** view is
one query — the manager ABAC persona is scoped by exactly this edge.

## Self-service

The same API serves three personas via ABAC (no separate endpoints):

- **Employee** — reads their own record (salary visible to self),
  requests leave, sees their payslips, their shifts, their reviews.
- **Manager** — reads their team's records (salary masked unless
  granted), approves leave, sees team calendars and review states.
- **HR / payroll** — full remit per policy; payroll fields visible
  only to the payroll persona.

Ownership is expressed with the family's `$sub` policy template
(`resource.person = $sub`-style rules); see [auth.md](auth.md).

## Benefits administration

Plans (health / pension / perk, with employee+employer costs) and
per-employee enrollments with effective ranges. Enrollment changes
are audited; enrollments whose effective range overlaps the run period feed payslip deduction lines
(pension) in payroll ([payroll-compensation.md](payroll-compensation.md), WPM-D256). A plan cannot be deleted while enrollments are
active (soft-close instead).

## Health & wellbeing entitlements

Configurable entitlement rules evaluated over **non-clinical** facts
only (age via the upstream person record, role, department), in two
kinds: `health` (e.g. NHS vaccination cohorts — flu for frontline
roles, shingles at 65+) and `benefit` (benefits awareness — EAP, eye
tests, cycle-to-work), the latter optionally linked to a benefit plan
so the prompt signposts enrolment and goes quiet once an enrolment is
live on the reporting date (`starts_on <= today` and `ends_on` absent
or `>= today`; derived, never stored — WPM-D18). Eligible employees see an
informational prompt in self-service and record one acknowledgement
(`booked | done | declined | dismissed`); one optional reminder for
multi-dose courses, shown until the employee answers it (reading the prompts changes nothing). Acknowledgements are employee-owned and
aggregate-only for HR — never manager-visible; WPM stores no
vaccination status or clinical data ([design.md](design.md)
WPM-D17/D18; [requirements.md](requirements.md) WPM-R25, WPM-R26).
