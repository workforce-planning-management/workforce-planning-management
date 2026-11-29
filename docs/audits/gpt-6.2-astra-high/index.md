# Workforce Planning Management audit for healthcare use

25 November 2026 · Repository revision `390443f363c4653861f712c52c432a582a79553f`

**Recommendation. Keep WPM in synthetic-data evaluation. Fix the shift board
before asking a ward manager to assess it.** A later shift can disappear as
rota history grows. A worker assigned before their leave is approved can still
count towards a filled shift. Either defect changes the answer to the ordinary
handover question, “Who is available on this ward?” A more elaborate staffing
model would inherit both errors. [Shift and leave controller][workforce] ·
[Workforce screen][board]

The best first healthcare use is planning protected training time. A workforce
planner can compare the release of staff for training with the capacity reserved
to keep services running, inspect missing partner commitments, and take an
option to the service lead. This exercises the existing role, learning, and
capacity models without requiring patient records. A worker may qualify for
several skill pools, so adding their separate supplies overstates the staff
available. Test one department and one release decision first.
[Delivery capacity specification][capacity] · [Training specification][training]

## Findings that affect a handover

### 1. The day rota can omit a shift that exists

`list_shifts` orders live shifts by start time, takes the first 1,000, and
then applies the requested date in Rust. With 1,000 earlier shifts in the
same department, a date containing the next shift can return an empty list.
The workforce screen calls the same endpoint without a date or department.
Its calendar therefore also loses later shifts. There is no continuation
indicator in this response. [Shift query][workforce] · [Client request][api] ·
[Calendar and table][board]

**Observed through the API.** A department/date request returned one synthetic
shift. After inserting 1,000 older shifts for the same department into the
isolated database, the identical request returned zero. The unfiltered
department request returned 1,000. The target shift had not been edited.

**Repair first.** Query shifts intersecting the visible time window in SQL,
apply the department filter there, then page with a stable tie-breaker. Have
the calendar request its visible window and distinguish an incomplete result
from an empty ward. Accept when the same target shift is visible before and
after inserting 1,000 earlier shifts, and every row in a busy window is
reachable exactly once. Include a shift already under way at the start of
the window. [Existing request tests][requests]

### 2. An approved absence can leave an apparently filled seat

The assignment handler checks existing approved leave. In the other direction,
`decide_leave` updates the leave and its balance. The board counts live
assignment rows without rechecking availability. The on-call rota already
derives availability from employment and approved leave, so WPM can give
different answers about the same worker on the same date. A second issue is
visible in the transaction boundary. Assignment checks for overlap precede
the write transaction, and the assignment table has an index on worker but
no constraint against overlapping bookings. Concurrent planners could both
pass that check. The existing shift-conflict test covers sequential bookings
and leave approved before assignment. [Assignment and approval][workforce] ·
[Assignment schema][schema] · [On-call computation][rotas] · [Request test][requests]

**Observed through the API.** I assigned one synthetic worker to a shift
requiring one person, then requested and approved annual leave for that date.
The approval returned `approved`. Reading the shift still returned one live
assignment against one required seat. The board renders those two values as
`1 / 1`. The browser display itself was checked in source.

**Repair both write orders.** Keep the planned assignment and its history.
Recalculate available cover when leave changes, give the rota owner an
actionable gap, and disclose only unavailability on the staffing view.
Serialize conflicting changes for the same worker or enforce an equivalent
database invariant. Test assignment before and after approval, cancellation
restoring availability, simultaneous writes, and the same worker scheduling
back-to-back duties. Acceptance requires an accurate available count after
commit and an audit record of the decision. Sickness approval should proceed
even when cover needs arranging.

### 3. Site midnight changes which duty or absence is seen

The API date filter uses the UTC date of the shift start. The calendar places
that start on the reader's local date. The leave check converts both shift
endpoints to UTC dates and compares inclusive date ranges. For example, a
shift ending exactly at 00:00 UTC on Thursday can conflict with leave starting
Thursday even though the last instant worked was Wednesday. An overnight shift
can also cover a ward after midnight while a start-date filter omits it from
that date. The worldwide specification addresses the reader's zone and leaves
a stored organization zone for a later decision. [UTC conversion][dates] ·
[Leave overlap][leave] · [Shift controller][workforce] · [Worldwide decisions][world]

**Agree a ward time convention.** Keep start and end as instants, associate an
IANA time zone with the duty site, and evaluate overlap using intervals that
include the start and exclude the end. Show the duty site's time zone to a
remote planner. Test an exact-midnight finish, a shift spanning midnight, and
both clock changes in Europe/London with a planner viewing from another zone.
Document how legacy shifts with no reliable site are resolved.

### 4. Reading a shift board depends on reading individual leave records

The workforce page lists workers and then requests each worker's leave history
in a single `Promise.all`. It waits for that to succeed before fetching shifts.
A single refused or failed leave request sends the entire page down the error
path. The worker list defaults to 500 and this client reads only its first page,
so a pending request from a worker on a later page can also be missing. This
couples staffing visibility to personnel access and makes load grow with the
number of workers before the first shift appears. [Workforce page loader][board] ·
[Worker query and default limit][workers] · [Client paging helpers][paging]

**Give each panel its own access and failure state.** Fetch the authorized shift
window directly. Provide a scoped, paged pending-approvals query for managers
that returns only the fields needed for the decision. Test a rota reader without
leave-detail access, an unavailable leave service, and a pending request beyond
the first worker page. Measure round trips and time to first usable shift in a
ward-sized and a multi-site fixture. The [existing benchmarks][benchmarks]
provide a method, but do not measure this browser journey.

## What a healthcare organization would need

| Decision | What WPM can show today | Proposed change and evidence of success |
| --- | --- | --- |
| Can the ward release staff for training? | Monthly pool supply, training records, demand, and operations reservations. A monthly surplus can coexist with a short night shift. | Show the affected duties alongside the proposed release. In a simulation, a service lead can spot the night shortfall even when monthly capacity fits. |
| Who can cover a role? | A shift has a department and required headcount. The UI divides assignments by that headcount. The persisted shift lacks the location described in the scheduling spec. | Give each duty a stable site and unit, plus locally agreed role, competence, supervision, and time requirements. Show planned, available, and confirmed-present hours separately. Two people booked with the wrong skill mix must leave the required role visibly open. |
| Has a professional check been completed? | WPM records a body, optional reference, and dates. The API derives registration status solely from expiry. A future expiry can yield `valid` even before a future registration start. | Label the current display as expiry status. Have credentialling staff verify identity and role suitability in the authoritative process. Carry a scoped result, source reference, verifier, verification time, and review date. Test future start, withdrawn confirmation before expiry, missing evidence, and a stale source. |
| Is a go-live staffed throughout its window? | Cutover counts people employed on the first date whose training covers the window. Hypercare checks daily on-call cover. A trained worker leaving mid-window can still satisfy the trained-staff count. | Keep the existing definition visible. If a site needs shift-by-shift coverage, show that as a separate check. An early departure and a simultaneous call on the same trained person must surface as unresolved cover. |

The first two rows build on WPM's capacity and shift models. The registration
recommendation also resolves an ownership question. The scope assigns
professional identity to the worker service, while WPM stores local
registration records. Define which source owns a correction or withdrawal
before integrating a register. Expose a role-specific outcome to a planner.
Keep investigation narratives, occupational-health reasons, patient identity,
and case notes in the systems responsible for them.
[Capacity][capacity] · [Scheduling specification][scheduling] ·
[Registration controller][cpd] · [Expiry rule][expiry] ·
[Service boundary][scope] · [Cutover computation][cutover]

**England provides a concrete reference case.** CQC's guidance on Regulation 18
connects staffing with competence, supervision, leadership, and changing care
needs. NICE SG1 gives the nurse in charge a shift-level assessment and escalation
role on acute adult inpatient wards. It distinguishes planned, required, and
available nursing hours. A locally approved staffing plan can supply aggregate
requirements to WPM with site, time, source, and revision. The responsible
clinician assesses actual patient need in the care workflow. If demand is stale,
show its age and who can confirm it. Other settings and jurisdictions need their
own evidence before adopting these rules. [CQC Regulation 18][cqc] ·
[NICE SG1, sections 1.4 and 1.5][nice]

For registration, NHS Employers' standard asks the employer to verify the
person against the appropriate regulator and consider restrictions relevant to
the post. A course completion, job title, match score, or unexpired local entry
cannot establish those facts. A partial or unavailable feed should produce
“verification needed” with an authorized route to resolve it. The check can be
tested with synthetic bank staff, permanent staff, and a supervised trainee in
the same shift. [NHS Employers registration and qualification checks][nhse]

## Project assessment beyond the rota

- **Keep the pure rules and test their composition.** The Rust domain suite
  exercises arithmetic, state transitions, suppression, and access rules
  without a database or clock. The errors above arise where SQL selection,
  multiple writes, or rendering changes the meaning of correct inputs. Add
  database-backed tests for those sequences and one browser journey through the
  real API for each staffing decision. [Test strategy][testing] ·
  [Workforce request suite][requests] · [Browser workforce tests][uitests]
- **Keep the privacy boundaries.** Workplace health requirements are off until
  a deployer records a lawful basis. Occupational health records a bounded
  status, the manager view exposes clearance, and the rules restrict reuse.
  Apply the same discipline to professional verification. Test what a scheduler
  can infer from gap messages, exports, and audit views. Preserve human review
  of candidate worker matches before linking training or credentials to a
  person. [Health requirement rules][health] · [Worker matching][matching]
- **Treat procurement evidence as versioned.** The October NHS assessment says
  actions were tag-pinned and automated accessibility tests were absent. The
  release workflow at this revision pins actions and includes image signature
  and provenance verification, and the UI has an axe route suite. The cutover
  topic likewise still says there is no UI, although a cutover page exists.
  Preserve dated assessments, and produce a release-specific evidence index
  linking each current claim to its source, run, assessor, and outstanding
  human decision. [Dated DTAC assessment][dtac] · [Release workflow][release] ·
  [Accessibility suite][axe] · [Cutover topic][cutoverspec] · [Cutover page][cutui]
- **Make recovery meaningful to a shift coordinator.** The restore guide
  distinguishes a database recovery target from a deployer's measured result.
  Rehearse an outage across a handover. Use the site's approved downtime rota,
  timestamp it, record cover changes during the outage, and reconcile them with
  the restored system before resuming use. Record elapsed recovery time, the
  last trustworthy roster revision, and every unresolved discrepancy.
  [Backup and restore guide][restore] · [Production readiness][production]

## Order of work and accountable decisions

1. **Engineering and the product owner — correct what the demo already
   promises.** Land the date-window query and availability reconciliation
   first. Add the midnight, concurrent-booking, and failed-panel cases above.
   Record approved changes in the existing requirement, decision, task, and
   test process. Use the synthetic fixture as a release regression.
   [Delivery agreements][delivery]
2. **Workforce lead, credentialling lead, and nurse in charge — evaluate one
   synthetic ward.** Agree who owns each source, how recent it must be, and who
   may resolve an unknown. At a simulated handover, record missed gaps, false
   alerts, and time to identify the accountable person. Include a late absence,
   a redeployment that leaves the originating ward short, and a registration
   update during a shift. Any missed known shortfall warrants correction and
   another rehearsal before progressing.
3. **Manufacturer and prospective provider — decide the intended use in
   writing.** Assess strategic planning and near-real-time staff deployment
   separately. For an English deployment, use NHS England's applicability
   process for DCB0129 (manufacture) and DCB0160 (deployment and use). Where
   applicable, involve the Clinical Safety Officer, maintain a hazard log and
   safety case, and assign an owner to each residual risk. If proposed claims
   extend into diagnosis, monitoring a patient, or treatment recommendations,
   commission a separate medical-device qualification assessment for the
   intended market. The repository's existing DTAC answers are a starting
   point for that conversation. [NHS England clinical safety assurance][dcb] ·
   [MHRA software guidance][mhra] · [Repository DTAC assessment][dtac]
4. **Provider operations, information governance, and intended users —
   assemble deployment evidence.** Exercise the downtime scenario, complete
   the local data protection impact assessment, and close the independent
   security and accessibility reviews. Observe a bank coordinator and a ward
   manager completing a handover with keyboard and screen reader access.
   Verify the language used for “assigned”, “available”, and “unverified” with
   staff who will act on it. The provider owns any eventual go-live decision.
   [Existing production gates][production] · [Governance assessment][governance]

## Evidence and limitations

This is an AI-authored engineering assessment of the named checkout. England
was selected because the repository contains an NHS procurement assessment.
External guidance was consulted on 25 November 2026. The recommendations
describe candidate changes for the product owner and prospective provider.

| Check performed | Result and interpretation |
| --- | --- |
| Rust service build and domain tests | `cargo build --locked --bin workforce-planning-management` succeeded. `cargo test --locked -p workforce-planning-management-domain --lib` passed all 1,289 tests. This exercises the pure rules. |
| Shift API checks | Ran the built service on loopback with sign-in disabled and a fresh PostgreSQL 18 database. Used normal API writes for the worker, shift, assignment, and leave, and SQL solely to seed older shifts. Both observations in findings 1 and 2 were reproduced. |
| Svelte unit suite | `pnpm test` ran 417 tests. 416 passed. The Vietnamese plural-group test failed because the content has `other` where the test expected `one, other`, including the CPD requirement count. Local Node 26.13.1 with ICU 79.1 reports those two categories for `vi-001`. Compare supported runtimes and have a Vietnamese reviewer verify the wording before changing content. [Plural tests][plural] |
| Source inspection | Traced shift listing, assignment, leave approval, on-call availability, registration expiry, cutover readiness, the workforce screen, migrations, and existing tests. Concurrent scheduling, timezone examples, and role-specific screen failures are source-derived findings. |
| Assurance limits | This review did not run full CI, identity-provider or browser suites, load tests, a restore drill, or an independent security or accessibility assessment. There was no live deployment, patient data, staff interview, clinical validation, or patient-outcome measurement. |

[workforce]: ../../../workforce-planning-management-service-with-rust/src/controllers/workforce.rs
[board]: ../../../workforce-planning-management-ui-with-svelte/src/routes/workforce/+page.svelte
[capacity]: ../../../spec/delivery-capacity.md
[training]: ../../../spec/skills-and-training.md
[api]: ../../../workforce-planning-management-ui-with-svelte/src/lib/api/wpm.ts
[requests]: ../../../workforce-planning-management-service-with-rust/tests/requests/workforce.rs
[schema]: ../../../workforce-planning-management-service-with-rust/migrations/20220101000003_workforce.sql
[rotas]: ../../../workforce-planning-management-service-with-rust/src/controllers/rotas.rs
[dates]: ../../../workforce-planning-management-service-with-rust/crates/workforce-planning-management-domain/src/dates.rs
[leave]: ../../../workforce-planning-management-service-with-rust/crates/workforce-planning-management-domain/src/leave.rs
[world]: ../../../spec/worldwide.md
[workers]: ../../../workforce-planning-management-service-with-rust/src/controllers/hr_core.rs
[paging]: ../../../workforce-planning-management-ui-with-svelte/src/lib/api/client.ts
[benchmarks]: ../../../BENCHMARKS.md
[scheduling]: ../../../spec/workforce-management.md
[cpd]: ../../../workforce-planning-management-service-with-rust/src/controllers/cpd.rs
[expiry]: ../../../workforce-planning-management-service-with-rust/crates/workforce-planning-management-domain/src/cpd.rs
[scope]: ../../../spec/scope.md
[cutover]: ../../../workforce-planning-management-service-with-rust/src/controllers/cutover.rs
[cqc]: https://www.cqc.org.uk/guidance-regulation/providers/regulations-service-providers-and-managers/health-social-care-act/regulation-18
[nice]: https://www.nice.org.uk/guidance/sg1/chapter/Recommendations
[nhse]: https://www.nhsemployers.org/publications/professional-registration-and-qualification-checks-standard
[testing]: ../../../spec/testing.md
[uitests]: ../../../workforce-planning-management-ui-with-svelte/tests/e2e/workforce.spec.ts
[health]: ../../../workforce-planning-management-service-with-rust/crates/workforce-planning-management-domain/src/health_requirements.rs
[matching]: ../../../spec/worker-matching.md
[dtac]: ../../../docs/united-kingdom/national-health-service/digital-technology-assessment-criteria/2.0/index.md
[release]: ../../../.github/workflows/release.yml
[axe]: ../../../workforce-planning-management-ui-with-svelte/tests/e2e/a11y-routes.spec.ts
[cutoverspec]: ../../../spec/cutover-readiness.md
[cutui]: ../../../workforce-planning-management-ui-with-svelte/src/routes/cutover/+page.svelte
[restore]: ../../../spec/operations/backup-and-restore.md
[production]: ../../../locales/en-001/path-to-production/index.md
[delivery]: ../../../AGENTS/spec-driven-delivery.md
[dcb]: https://www.england.nhs.uk/long-read/digital-clinical-safety-assurance/
[mhra]: https://www.gov.uk/government/publications/medical-devices-software-applications-apps
[governance]: ../../../spec/governance/assessment-checklist.md
[plural]: ../../../workforce-planning-management-ui-with-svelte/tests/unit/plurals.test.ts
