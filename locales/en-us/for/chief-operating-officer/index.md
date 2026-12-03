# For the Chief Operating Officer

**Perspective:** do we have the right people, in the right place, at the right time, and
what breaks if someone is away?

## What you get

| You want to know | Where WPM answers | Read |
| --- | --- | --- |
| Can a team cover absence | Backups per person, the on-call rotationtion with swaps and reminders, and a cover view that says plainly when nobody is available | [people-directory-and-cover.md](../../../../spec/people-directory-and-cover.md) |
| Time, attendance and leave | Time entries, leave requests with an approval path, accruals, and shifts | [workforce-management.md](../../../../spec/workforce-management.md) |
| Are working-time limits being respected | Advisory working-time guardrails; they warn and do not block | WPM-R27, same file |
| Capacity by skill, month by month | Skill pools, supply and program demand, partner commitments, the constraint pool, and a start check that is a suggestion, with recorded start decisions | [delivery-capacity.md](../../../../spec/delivery-capacity.md) |
| What we will need and where the gap is | Workforce plans, forecast and gap analysis by department and by role | [strategic-workforce-planning.md](../../../../spec/strategic-workforce-planning.md) |
| Which contracts end soon | An end date by engagement basis, extensions with history, reminders before an end, a list of engagements missing an end date, and conversion plans | [engagements.md](../../../../spec/engagements.md) |
| Where contingent staff are a large share | The share of FTE that is contractor and that is fixed-term, each apart, and the funding that ends month by month | `GET /api/workforce-intelligence/contingent` (WPM-T109) |
| Joiners and leavers | Dated checklists, and a last-day handover | [joiners-and-leavers.md](../../../../spec/joiners-and-leavers.md) |
| Skills gaps and training time | Gap analysis with the evidence a recommendation rests on | [skills-and-training.md](../../../../spec/skills-and-training.md) |

## How to read the capacity view

Capacity is planned by skill pool, not by person. A pool-month comes to one of four results, and an undeclared
skill is *unknown*, not a shortfall. The start check is a suggestion, and a person records the decision to start.
Critical chain and critical path scheduling are not here: they belong to project-portfolio-management.

## Limits

- Contingent share has no trend yet: it needs headcount snapshots split by basis (WPM-T139, not built).
- A pool for the contingent view is the department until plans define pools.
- Shift scheduling and payroll tax calculations are not a substitute for your rostering or payroll systems.
- Several views load an organization's records into memory; no load figure has been measured
  ([readiness-assessment.md](../../../../spec/readiness-assessment.md), gap 8).

<Footer>
