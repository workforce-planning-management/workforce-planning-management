# Pillar 5 — Payroll & compensation

## Payroll runs

A run covers one organization and period and is a strict state
machine: `draft → calculated → approved → paid`, each transition
audited with actor. **Calculate** produces one payslip per worker
employed during the period (WPM-D257) from pure-core arithmetic. **A contractor is never on payroll** (WPM-D58): they are paid
against invoices through their supplier, so a run produces no payslip for an `employment_type` of
`contractor` even when a rate is recorded in the salary field. A permanent, fixed-term or intern
worker is paid as usual:

- **Gross** — the salary pro-rated to the period (FTE-aware), plus
  overtime minutes × the derived rate.
- **Deductions** — kinded lines (`tax`, `social`, `pension`,
  `other`); v1 rates come from configured stub tables (percentages),
  **not** jurisdiction-complete tax law (documented limitation) —
  pension lines derive from benefit enrollments whose effective range
  overlaps the run period (WPM-D256).
- **Net** — gross − Σ deductions, with the invariant enforced in
  code (a payslip that doesn't reconcile refuses to persist) and
  every amount an overflow-checked i64 in minor units.

Recalculation is allowed from `draft`/`calculated` only; `approved`
freezes the slips; `paid` is a record of fact, not a payment
execution (bank-file export is roadmap). Payslips are visible to the
payroll persona and to each employee (their own, via self-service);
every payslip read is audited.

### The pay period is one calendar month (WPM-D261, WPM-T670, 2026-12-10)

Base pay is the annual salary over twelve, and nothing prorates it. So a run's period is **one complete calendar month, its first day
to its last**: `POST /api/payroll-runs` refuses any other period with `422` and stores nothing, and `calculate` refuses a run already
stored with another period rather than pay a month for a week. A stored run is otherwise left alone: it reads as before, and one
already calculated or finalised keeps its payslips and its transitions. A worker who joins or leaves inside the month is still paid
the whole month (WPM-T740's "not done"): proration, other pay frequencies (weekly, fortnightly, four-weekly) and their deduction
rules are not built, and each is the owner's decision before it is.

### Overtime rate, notice, and one run a month (WPM-R320–R322, 2026-12-22)

From the [audit](../docs/audits/2026-12-22.md) of 2026-12-22; built the same day. Runs already calculated, approved or paid keep their payslips.

- **WPM-R320 — Overtime pays the same hourly rate at every FTE.** The rate comes from the full-time salary (WPM-D266), for contractual overtime and the
  statutory premium. (WPM-T765)
  Whether the premium is due follows the seats held **in the run's period**, so a person who has since left, and whose seat was
  released, is paid it as they would have been. The holder history dates a tenure by when it was recorded, so where it shows none in
  the period the seats held now count, and failing those the tenures that ended after the period began (WPM-T877).
- **WPM-R321 — A run pays a person working their notice, and names who it leaves out.** `offboarding` with no `terminated_on` counts as employed, which
  amends WPM-D257. The calculation makes a list of each worker whose dates touch the month and who has no payslip, with a reason code:
  `off_payroll`, `onboarding`, `no_end_date`, `status_unknown` or `no_salary`; the run's page shows them after a calculation. Someone who left
  before the month or joins after it is not listed. (WPM-T766)
- **WPM-R322 — An organization has one live run for a month.** A second is refused with `422` naming the first; the database enforces it. A
  supplementary run would need its own kind and rules, and none is specified. Where a database already held several runs for a month, the
  one that got furthest keeps it and the others are marked `repeats_month`: readable, never deleted, and not calculated, approved or paid.
  (WPM-T767)

### Reviewing a calculation (WPM-T830, 2026-12-25)

- **WPM-R329 — Approve only the calculation reviewed.** A payroll reviewer sees the organization and period in the list,
  on the run and when confirming approval or payment. Leaving a run or loading another calculation removes its controls
  and wage check immediately. Late answers cannot restore them. A failed read offers no approval.
  The page reads all exceptions, one page at a time, before enabling approval, even after a reload or a replay.
- **WPM-D277 — Give each calculation a new revision.** A run can return to the same status with different payslips.
  `GET /api/payroll-runs/{pid}/payslips` returns `Payroll-Revision` with the rows, even for an empty calculation.
  `POST /api/payroll-runs/{pid}/approve?revision=…` compares it under the run lock. A missing revision gives 422
  and a different calculation gives 409. Reopening clears the revision. Reopen and calculate again before approving
  an older run without one. Approved and paid runs keep their existing treatment.
- `GET /api/payroll-runs/{pid}/exceptions?revision=…` follows the usual `limit`, `cursor` and `Link` rules.
  It returns each omitted worker and reason (WPM-R321) or undeducted benefit and currency for the pending calculation.
  Both inline lists are null when the calculation answer would exceed the 256 KiB replay limit. The page reads the
  saved exceptions in either case. Approval and reopening clear them. Erasure removes that worker's exceptions.
- If earlier gross earnings used against an annual cap include a different currency, that contribution is unresolved.
  Uncapped lines still use the current pay. No conversion is inferred.

### What a run leaves out, and what stays readable (WPM-T772, 2026-12-24)

- A benefit's worker cost in another currency than the person's pay is not converted and is on no payslip. Small calculation answers list each in
  `benefits_not_deducted` (worker, plan and currency), and the run's page shows them after a calculation.
- A run's payslips stay readable when the record of someone in it is deleted.
- A salary nobody recorded is unknown in the overtime check, never 0: whether an exempt post is under the floor, and the premium, are then `null`.

### Compliance inspection (WPM-R316, WPM-D259)

Payroll is auditable by government entities. A **payroll compliance inspector** (token attribute `payroll_compliance_inspector`,
[auth.md](auth.md)) reads two routes and nothing else:

- `GET /api/payroll-compliance/runs` — the approved and paid runs of every organization: `pid`, `organization_ref`, period and
  status. Not `approved_by` (a person) or `notes` (free text that can name one). Drafts and calculated runs are still being worked
  on and are not shown.
- `GET /api/payroll-compliance/runs/{pid}` — one finalised run's anonymous summary: payslips by minimum-wage outcome (`below`,
  `near`, `ok`, `none_by_law`, `unknown`) and by statutory-overtime outcome, and the reasons an outcome was unknown. Each table goes
  through the small-group rule (`rules::payroll::compliance_counts`, floor 10, WPM-D35): a count under the floor is `null`, and so is
  the next count or the total that would let it be worked out; the number of payslips is `null` under the floor too.
  The reasons add up to the outcomes they explain (`unknown`; for overtime also `not_derived`), so while one of those
  outcomes is withheld every reason and the reasons' total are withheld with it. No worker id,
  name, age band or pay figure appears. A run that is not finalised is `404`. Each read is audited (`compliance_summarized`), with the
  suppressed counts.

The UI shows both at `/payroll-compliance` (WPM-T745); a withheld count reads "Withheld", never 0.

The inspector is confined by the need-to-know guard (`access::inspector_may`): any other request, read or write, is `403`. HR,
payroll, service and administrator tokens may read the two routes too; an organization membership alone may not, because the
figures span the deployment.

## Salary benchmarking

Benchmarks record market min/median/max per job title (+ optional
location) in a currency, dated `as_of`. The comparison view joins
active employees to their title's benchmark and flags:

- `below_min` — retention risk, and
- `above_max` — cost outlier,

with the portfolio-style rollup per department. Benchmarks are data
the deployment loads (import or manual entry) — WPM does not scrape
market data.

## Pay position analysis (WPM-R154; spec round WPM-T268, built WPM-T281)

How pay sits inside its band, as an aggregate. For each band of a pay scale ([pay-scales.md](pay-scales.md)):

- **Compa-ratio**: pay divided by the band's midpoint, per group (a band, a level, a department, a location), and **range
  penetration**: how far through the band from its minimum to its maximum the pay sits. Both are shown with the number of workers behind
  them. A band with no midpoint or no pay in the group gives `unknown`, not zero.
- **Outliers** by level, department and location: groups whose compa-ratio sits far from the others' (the rule and its cut-off are
  configuration, stated in the payload), shown as groups, never as named workers. **The floor applies** (WPM-D32): a group under it is
  withheld, and a total that would reveal a withheld group is not shown.
- **Who reads it.** HR and payroll roles that may already read salaries; a caller who may not sees `unknown` with the reason, as the plan cost
  view does (WPM-D93).
- **What it is not.** It is the **evidence** a future compensation review (roadmap) would use, not the review: it proposes no pay
  change and no worker's pay is compared with another's. Delivery: WPM-T281.

**Built (WPM-T281).** `GET /api/reports/pay-range?organization=&as_of=&cutoff=`, in `rules::pay_range` (pure) and
`controllers/pay_range.rs`. It needs the same unmasked salary read as the pay gap report (payroll, the service, administrators; HR
reads salaries masked and is refused, a worker is refused), and every read is audited (`pay_range_report_read`, naming the day only).
Nothing is stored: no table, no column, no export or erasure wiring.

- **Inputs.** Employed workers of the organization on the day (headcount definition). Pay is the salary on the worker record, which
  WPM holds as full-time-equivalent annual; the band is the worker's recorded pay position (scale and band), the level their
  recorded job level, the department and location from the worker record. Pay in another currency than the analysis currency (the
  `currency` query, else the most common among workers with a band) counts as no pay.
- **Definitions.** Midpoint is the middle of the band's entry and top steps (an intermediate step is not used). Compa-ratio is pay
  over midpoint in basis points (10 000 at the midpoint); range penetration is 0 at the entry step and 10 000 at the top and is **not
  clamped**, so pay outside the band shows as under 0 or over 10 000. A band of one rate (band 2) has a compa-ratio but its
  penetration is `unknown` (`no_width`). Group figures are the mean of the workers' ratios, rounded half up; integer arithmetic.
- **Groupings** by band, level (`framework:number`), department and location; a worker with no level or location is in a group
  called `unrecorded`, which is subject to the floor like any other.
- **Floor and the total (WPM-D108).** A group under the floor (10, `DEFAULT_FLOOR`) is `withheld` with no count. The total is shown
  only when no grouping has withheld groups that together are fewer than the floor (one small group would otherwise be the total less
  the others); else it is `unknown` with the reason `would_reveal`, and no outlier is called, since there is nothing to compare with.
  Workers left out (no pay; pay but no band on a known scale) are counted by reason and the count shows only from the floor, except that none is said as none (nobody is picked out by it).
- **Outliers.** A shown group whose mean compa-ratio is more than the cut-off from the mean of everyone analysed: `above` or `below`
  with the distance, else `no`. The cut-off is a query in whole percentage points, 1 to 50, default 10, and is stated in the payload.
  Groups only; no worker is named and no worker's pay is compared with another's.
- **Tests.** 18 unit tests (boundaries, the floor and one under it, the total held back and released, the cut-off exactly, single
  rate bands, no pay is not zero, a source test that an entry carries no pid or name), six deliberate faults tried and all caught; a
  request test against Postgres (groups, withholding, the total, outliers, the default cut-off, nothing named, bad input); the
  enforcement test (401, worker 403, HR 403 masked, payroll 200).
- **Not built:** a screen; a CSV; the intermediate step as a reference point; part-time pay normalisation (the salary field is read
  as full-time-equivalent, as the pay gap report reads it); a comparison across years; a pay change proposal (by design).

### Decisions

- **WPM-D108 — A total is not shown when it would give a withheld group away.** Withholding a small group is not enough if the total
  and the other groups are shown: the small group is their difference. A total is therefore shown only when, in every grouping, the
  withheld groups together reach the floor (or there are none). Groups and totals both carry no count below the floor.

- **WPM-D256 — A benefit enrolment contributes to payroll when its effective dates overlap the run.** An enrolment (`starts_on`,
  optional `ends_on`) is included in a payroll run covering `[period_start, period_end]` if and only if
  `starts_on <= period_end` and `ends_on` is either absent or `>= period_start` (both bounds inclusive; inverted ranges never
  match). Enrolments that ended before `period_start` or begin after `period_end` contribute nothing and emit no deduction line.
  Matching v1's whole-period base pay (WPM-T670), an overlapping enrolment charges the plan's full `worker_cost_minor` without
  intra-period day proration; proration belongs with non-monthly pay frequencies if WPM-T670 adopts them. Already-approved and
  paid runs remain immutable and untouched.

- **WPM-D257 — A payroll run's roster is who was employed in the period, not who is employed today.** A salaried, on-payroll worker
  is on a run for `[period_start, period_end]` when employed on at least one day of it, by the service's one definition of
  employed (`hired_on <= day` and `terminated_on` absent or `> day`, `rules::metrics::is_employed_on`). Status `active` and
  `on_leave` count on their dates; `offboarding`, `terminated` and `retired` count only with a `terminated_on` to judge them by;
  `onboarding` never does. So a July run calculated or recalculated in August pays the July leaver and not the August hire
  (`rules::payroll::on_payroll_roster`, WPM-T740). Pay and FTE are still today's values, and a mid-period start or end is still
  paid a whole period: effective-dated pay and proration belong to WPM-T670.
