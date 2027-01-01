# Pillar 3 — HR service delivery & admin

## The employee record

The single source of **employment** truth (identity stays upstream):
status lifecycle `onboarding → active ⇄ on_leave → offboarding →
terminated | retired`, employment facts (type, FTE, department, job
title, location), the manager edge, hire/termination dates, and the
salary (minor units — **sensitive**, masked by default). Terminating
an employee stamps date + reason, cancels future shift assignments,
closes open benefit enrollments and releases the posts they hold (all
audited, WPM-R323 below). Somebody who withdraws their
notice goes from `offboarding` back to `active`, and so back into payroll, and their leaver records are cancelled with it (WPM-T877),
so that a withdrawn notice never dates a later ending;
while an accepted resignation stands, it is recorded as rescinded first
(WPM-T820).

### WPM-R323 — Ending employment has a date and settles what is open

Proposed 2026-12-22 from the [audit](../docs/audits/2026-12-22.md); the owner decided on 2026-12-25 that the service does this; built the same day (WPM-T768).
Moving a worker to `terminated` or `retired` takes an optional **last day** (`last_day` on `POST /api/workers/{pid}/status`).

- **Which day.** The one stated, else the last day on the newest leaver record that was not cancelled. With neither, the worker is out of work from
  today, as before, except somebody ended from `onboarding`, who never started: they are out from the hire date, so were employed, and are
  paid, for no day. `terminated_on` holds the **first day out of work**, the day after the last, which is what every figure reads it as.
- **A notice withdrawn ends its record.** Going from `offboarding` back to `active` cancels the worker's leaver records, in the same
  transaction and audited, so an old one never dates a later ending.
- **What is refused (`422`).** A last day before the hire date, and one still to come: until then the person is employed and paid, so the record stays in
  `offboarding`, or somebody states an earlier day. A day nobody stated (from a leaver record, or the hire date) with time recorded after it: state
  `last_day`. A last day with any other status is refused too.
- **What is settled, in the same transaction.** Shift assignments that start after the last day are cancelled; one that starts on it stays, whenever it ends. Open benefit enrolments
  end on the last day, and one that had not begun is removed. Posts held are released: a `filled` post goes back to `approved`, since a filled post has a
  holder, and an approved, open or frozen one keeps its state; its vacancy counts from that day ([positions.md](positions.md)). Each is audited on its own record with the reason
  `employment_ended`, and the ending's own entry holds the counts.
- **Nothing is opened afterwards.** A shift that starts after the last day, an enrolment that runs past it and a post are refused for somebody who has left.

*Not settled here:* reports, on-call turns, group memberships, equipment and the rest of what a leaver holds, which are handed over by a person on the leaver record
([joiners-and-leavers.md](joiners-and-leavers.md)). Shifts can be handed over there until the ending cancels them, so hand them over first. *No screen ends employment yet*; it is
done through the API.

*Acceptance:* `tests/requests/ending.rs`: each shift, enrolment and post above, before and after; the refusals change nothing; the five ways the last day
is found; a withdrawn notice leaves no record to date a later ending; time worked after a recorded day is not ended over; and somebody who never started
is out from the hire date.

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
