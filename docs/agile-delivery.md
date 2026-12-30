# Customer-led, agile delivery with WPM (WPM-D213, WPM-T570)

This note explains how WPM's workforce planning model fits customer-led, agile
product and service delivery — and what WPM deliberately leaves out.

## Alignment with the Agile Manifesto

The [Manifesto for Agile Software Development](https://agilemanifesto.org/)
states four values (quoted from the public Manifesto):

1. **Individuals and interactions** over processes and tools
2. **Working software** over comprehensive documentation
3. **Customer collaboration** over contract negotiation
4. **Responding to change** over following a plan

WPM is built to give teams, service owners, and planners honest capacity facts
so they can respond to change without turning workforce planning into
individual surveillance.

## How WPM supports agile delivery

- **Stable team capacity over individual task tracking (`WPM-D45`, `WPM-R56`):**
  skill pools model the collective FTE of teams and capabilities (accounting for
  contracted FTE, joiners/leavers, approved leave, and an explicit operations
  reservation for running live services) rather than micromanaging tasks or
  hours per person.
- **Monthly claims and per-person allocation without timesheets (`WPM-R57`,
  `WPM-R260`, `WPM-R275`, `WPM-D211`):** programmes, products, and services make
  monthly FTE claims on pools, and where an organization enables allocation
  tracking, resource managers record planned monthly allocations (never actual
  hours worked or individual utilization ratings). Aggregate planned-versus-actual
  comparisons stay at the pool level (`GET /api/capacity/planned-vs-actual`).
- **Frequent scenarios and start checks (`WPM-R36`, `WPM-R60`, `WPM-R261`):**
  before starting new work, a read-only start check (`POST /api/capacity/start-check`)
  and what-if analysis (`POST /api/capacity/what-if`) show bottlenecks,
  constraint pools, and delay options immediately — a person decides and records
  the decision, rather than freezing a single annual plan.
- **Internal capability first (`WPM-R259`, `WPM-D210`):** contingent staff and
  partner commitments sit beside internal skill pools so teams see internal
  capacity and skills gaps transparently before defaulting to external supply.

## What WPM deliberately does not measure

To protect psychological safety, team autonomy, and data-minimization rules
(`WPM-D28`, `WPM-D45`, `WPM-D67`, `WPM-D211`):

- **No team velocity or story points:** delivery throughput and backlog sizing
  belong in the team's own delivery tools, not in an HR or workforce system.
- **No individual utilization scores, productivity rankings, or timesheets:**
  per-person allocations exist only to prevent overload, highlight leave clashes,
  and show availability — never for performance reviews, pay, or ranking.
- **No automated staffing decisions or individual flight-risk scores:** every
  start check, forecast, and gap flag is advisory; a person decides.

## Related documentation

- [ITIL (Version 5) public terminology map](itil-terminology-map.md) (`WPM-R258`, `WPM-D100`, `WPM-T569`)
