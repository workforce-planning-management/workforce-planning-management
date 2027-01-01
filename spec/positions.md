# Positions, and the organization now and as planned

A **position** is a budgeted seat that exists whether or not anyone holds it (WPM-R152, WPM-D104). The **current-versus-target
organization** view compares the live structure with the one a plan intends (WPM-R153). Proposed in [plan.md](plan.md)
section N; common in public sector and health, where the establishment (the approved number of posts) is a control in its own
right ([strategic-workforce-planning.md](strategic-workforce-planning.md), [engagements.md](engagements.md) for post funding).

## WPM-R152 — Positions

- **A position** has a cost centre, a budgeted **FTE**, a funding kind (the same kinds as post funding: `core`, `time_limited`,
  `external`, `programme`, with the programme as a `thing:` URN and an end date where the kind needs one), a state and, once held,
  a **link** to the worker. It carries **no amount of pay** (WPM-D104): the budget is FTE, and cost is derived from the pay scale
  where the caller may see salaries, as the plan cost view does.
- **States and moves.** `planned → approved → open → filled`, with `frozen` (not to be filled for now) and `abolished` (ended)
  reachable from the states a deployer's rules allow. `open` means a requisition exists for it; `filled` means a worker holds it. A
  state change is a person's decision, audited; a move the rules refuse is a `422` naming the state it is in (the same shape as
  the requisition and plan lifecycles).
- **Vacancy and over-establishment** are arithmetic over the positions, not records: **vacancy** is budgeted FTE minus the FTE
  held; **over-establishment** is FTE held beyond budget, shown beside the position that holds it, never hidden by netting against a
  vacancy elsewhere. A position with no holder FTE recorded is vacancy `unknown`, not the whole budget.
- **Links** to a plan demand line (a plan's target headcount becomes positions on approval, never silently), to the requisition that
  fills it, and to the post funding of the worker who holds it. Each link is one pid; nothing is copied.
- **Views.** An **establishment view per cost centre**: budgeted, held, vacant, over, and by state. A position's holder is HR-only
  (a manager sees the count and the state, as with plan lines); the establishment totals have no holder in them.
- **Not done.** No per-person time allocation across positions (WPM-D45, WPM-D59; a person's allocation to *work* is WPM-R275, which leaves the seat unchanged); no salary on a position; no automatic
  requisition on `open`.

**Built, pure core only (WPM-T278).** `rules::position`: the six states and fifteen moves (`planned → approved → open → filled`, `frozen`
and `abolished` as above; `abolished` is final; `filled` can go back to `open` or `approved` when the holder leaves). The
facts a move needs: `open` needs a linked requisition, `filled` needs a linked holder, a held position is not made vacant or abolished
until its holder is unlinked (so abolishing one settles what happens to the worker first, WPM-D104), and a frozen position may keep
its holder. A position is one seat: **budget 1 to 100 FTE percent**. Funding is the post-funding kinds with the same end-date rule,
and `programme` names a `thing:` URN. Per position, vacancy and over-establishment are `max(budget - held, 0)` and
`max(held - budget, 0)`, and unknown when the holder's FTE is not recorded. Per cost centre they are **added over positions** and never
netted. Only `approved`, `open`, `filled` and `frozen` positions make the establishment; a planned one is a proposal and an abolished one
is gone; the vacancy that sits in frozen positions is shown apart. For a caller who may not see who holds what, a centre with
fewer positions than the floor withholds held, vacant and over (the budget and the count name no one). Records, the API and the
screen are WPM-T279.

**Built, state history and vacancy age (WPM-T648, part, 2026-11-26).** Table `position_state_moves`: one row for every move of a position (from, to, date, actor), added and never changed (a trigger refuses an update or a delete), backfilled once with `start_known` false. Unlinking the holder of a post that stays approved, open or frozen adds a row too (`holder_left`, from and to the same state), and the vacancy starts there: a post held in a vacant state was not vacant. A move to `frozen` is made with a reason (`reorganization`, `funding`, `demand_review`, `other`), the role that decided and a review date in the future, or it is refused (WPM-R289). `GET /api/positions/vacancy-age` counts open vacancies by cost centre and age, with the unknown starts, the frozen and the overdue reviews apart and the abolished posts beside them (WPM-D234, WPM-D235); it names no holder and withholds a small cost centre from a caller who may not see holders. Pure core: `rules::position_history`.

Erasure also releases any post still held by the worker, including on a restored database.
The vacancy starts on the erasure date recorded in the ledger (WPM-R288, WPM-R290,
[WPM-D236](leadership-continuity-and-reorganization.md)).

**Built, the reports by band and for critical posts, and the screens (WPM-T649, WPM-T558, 2026-11-27).** The establishment adds `bands` and `pay_points` beside its cost centres (an ungraded post is `unknown`). `GET /api/positions/critical-continuity` adds up the continuity of the critical posts by cost centre and by band, withholding a group under the floor for every caller, with its complement. `/positions` shows the establishment grouped by cost centre, band or pay point, the vacancy age, the critical-post continuity, one seat's holders (HR only; hidden on a 403), a critical box when planning a seat, and "Grade a seat".

**Built, the critical marker and the grade (WPM-T660, 2026-11-26).** `positions.critical` is HR's statement that the post is critical (WPM-D237), set on create and update and audited when it changes. `PUT|DELETE /api/positions/{pid}/grade` records the band and pay point the post is graded at, against a published scale (WPM-R255): a reference, never an amount. The vacancy-age report gives its figures by band (an ungraded post is `unknown`) and for the critical posts together.

**Built, records, API and screen (WPM-T279).** Table `positions` (no column for pay; a position is never deleted, it is abolished).
Routes: `GET/POST /api/positions`, `PUT /api/positions/{pid}`, `POST .../{pid}/status`, `PUT .../{pid}/holder`, `PUT .../{pid}/requisition`,
`GET /api/positions/establishment`. Writes are HR's (the policy's write action); every change is audited in the transaction with a
state and never a worker. **The holder is shown to HR, payroll, service and administrators only**; a reader who is a member of the
organization gets `held: true|false`, and the establishment withholds held, vacant and over for a centre under the floor (10) for
them. A holder or a requisition must belong to the same organization. A plan demand line is recorded on a position (`demand_line_pid`)
only when a person chooses it at creation: **no position is created from a plan on approval, silently or otherwise**, so that link is
one-way for now. The link to the holder's post funding is derived through the holder, not stored. Erasure cuts the holder link and
leaves the seat. The screen `/positions` shows the establishment, the seats, a form to plan a seat and a move control; **linking a
holder or a requisition is not on the screen** (API only).

## WPM-R153 — Current versus target organization

- **A diff, not a record.** The pure core (WPM-T280) takes two trees, the live reporting structure (the cycle-safe manager forest,
  WPM-T2) and a plan's target structure, and returns what changed: **span of control** by manager (direct reports, before and after),
  **layers** (depth of the tree), **roles added, removed and moved** (by role profile), and the **cost and skills** difference of the
  roles added and removed, as the plan cost and capability views already count them.
- **Aggregate by role, not by person.** The diff names roles and departments. Where it must say how many people sit in a role it gives
  a count, with the floor; it never lists the people a restructure would move (that is a decision for a person, with a consultation
  where the law requires one: [worker-unions.md](worker-unions.md)).
- **A screen beside the org chart**, read-only, closing the open "Workforce transformation" item of Phase 9.

**Built (WPM-T280).** `rules::org_shape` (the pure diff) and, in the planning controller, `GET` and `PUT
/api/workforce-plans/{pid}/target-organization` and `GET /api/workforce-plans/{pid}/organization-diff`. **The spec did not say where
a plan's target structure lives, so this decides:** a target is a set of **role nodes** (key, parent key, department, title, headcount)
held in `plan_org_nodes`, replaced whole by `PUT`, checked for unique keys, present parents and no loop; there is no way to name a
person. The live side is the workers employed today in the plan's organization, reduced to a manager link, a department and a title
before comparing. Compared: **layers**; **span of control** (manager seats, mean and widest; in the target a node's headcount is
its seats and its children's headcounts are its reports, so the widest is rounded up); and **roles by title** (case-insensitive):
added, removed, larger, smaller or the same, and **moved** when the departments it is in now and in the plan differ. A count of people
in a role under the floor (10) is withheld, and so is what would give it back: the change (`withheld`, or `removed` where the plan
drops the role), the next smallest roles' counts until those withheld hold at least the floor between them (so that neither the
headcount nor two small roles together give one back, WPM-D298), and the current headcount and span where no other role can cover it. A plan's own numbers are not about people and are always shown. **Not built:**
the cost and skills difference of the roles added and removed (it needs a unit cost per role the plan cost view takes from other
data); a way to draw or edit the target on the screen (it is set through the API); a target per scenario within one plan.

**Proposed 2026-11-20:** a grade per position, the establishment by band and pay point, and R153's cost and skills difference
(WPM-R255, WPM-R263 in [workforce-planning-and-scenarios.md](workforce-planning-and-scenarios.md)).

## Design decisions

- **WPM-D104 — A position is a seat, not a person.** Positions hold budgeted FTE and a funding kind; the holder is a link. Moving a
  person does not change the position, and abolishing a position does not delete a worker. No per-person time allocation (WPM-D45,
  WPM-D59). Rejected: a position per worker ("headcount as positions") because it would make the establishment a copy of the staff
  list and lose the vacancy.
