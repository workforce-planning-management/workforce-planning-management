# Design decisions

Numbered, stable; tasks ([tasks.md](tasks.md)) trace to them.

The [topic index](index.md) also lists decisions held beside their requirements, including
[WPM-D107 on refusing an unaudited write](audit.md) and [WPM-D171 on local CI](local-ci-cd.md).
Find individual ids in the [decision index](#decision-index).

## WPM-D1 — Consumer application, identities by URN

WPM is the operational employment layer over the family registries:
`person:` (the human), `worker:` (professional identity),
`organization:` (employer), `course:`/`courseinstance:` (training).
It stores URNs + cached display names, never demographic copies.
The registry's `employed_by` link stays identity-level; emitting it
from hire/termination is roadmap ([integrations.md](integrations.md)).

## WPM-D2 — Normalized relational schema

Employment data is constraint-heavy (unique employee numbers,
balances, pipelines, payslip totals), so the schema is normalized
Rust + Axum + Axa — not DTO-as-JSONB. All-plural table names (the older
`create_table` pluralization lesson).

## WPM-D3 — Every lifecycle is a pure-core state machine

Requisition, application, employee status, leave, review, payroll
run: one transition table each in DB-free `rules/` modules,
exhaustively unit-tested; controllers only wire them. Illegal
transition ⇒ `422` naming the current state (the patient-flow
pattern).

## WPM-D4 — Money in minor units

`i64` minor units + ISO-4217 everywhere (salary, bands, benefit
costs, payslips, benchmarks); arithmetic refuses overflow; no floats.
Payslip reconciliation (`net = gross − Σ deductions`) is a pure-core
invariant checked before persist.

## WPM-D5 — Payroll is a derivation, not an editor

`calculate` derives payslips from upstream facts (salary, FTE,
approved overtime, benefit enrolments) with stub tax tables; humans
approve or return to draft — they never edit payslip lines. Approved
runs are immutable; corrections are a new run (roadmap: supplemental
runs).

## WPM-D6 — Personas are policy, not code

One API surface; employee/manager/HR/payroll are ABAC policy
profiles over `attrs` + record-level `resource.*` attrs + `$sub`
ownership. Salary/review/succession masking is the `mask` obligation,
not bespoke endpoints.

## WPM-D7 — Sensitive reads are audited

Beyond the family mutation-audit baseline: reads of salary-bearing
records, payslips, review content, and succession plans write audit
rows ([audit.md](audit.md)) — the GDPR-accountability substrate.

## WPM-D8 — Consent-bounded candidate pool

Candidates carry `consent_until`; expiry removes them from search
and queues them for purge. Data minimisation is a design property,
not a policy afterthought.

## WPM-D9 — Transactional integrity

Hire (application → employee), leave approval (decision + balance),
payroll approval, and every audit/outbox write share the mutation's
transaction; approval races serialize on row locks (`FOR UPDATE`).

## WPM-D10 — LMS = enrollments over course-service

No course content in WPM: TrainingEnrollment references the family
course registry; WPM adds only status, completion, and certificate
expiry — the thinnest LMS that satisfies WPM-R11.

## WPM-D11 — Stub-first upstream clients

Display-name (and, for wellbeing age-banding, birth-date) lookups,
config-selected between `http` and `stub` via a single `Mode` enum,
cached, best-effort — the service boots and tests with no siblings
running (the patient-flow precedent). **As shipped** (`src/clients.rs`)
this converged to one generic `EntityRef`-keyed resolver plus a
`Mode::{Stub,Http}` switch rather than a per-entity trait — the same
convergent simplification patient-flow's own `clients.rs` made (every
upstream lookup does the same GET-and-extract-a-name-field), not a
deviation worth re-litigating.

## WPM-D12 — Family fixtures from day one

The controllers, models and rules layout, forbid-unsafe + clippy-pedantic, OpenAPI +
Swagger, `Accepts-version`, OTLP + `/metrics.prom`, Podman, input
caps, `404` mapping at `find_by_pid` call sites, enforcement tests
in their own binary (the OnceLock lesson), 17-locale i18n in the
front-end from the start (the PPM lesson).

## WPM-D13 — Assessment categories are a closed vocabulary with one deliberate overlap

The category↔scale mapping is data
(`rules::assessment::category_permits`), not convention: a result on a
scale the category does not measure is a `422`. The single exception
is `psychometric`, which accepts aptitude and personality scales
because a psychometric test covers both by definition. Without this
rule the profile views would silently mix families and the "what has
not been assessed" list would be meaningless.

Assessment scores are **integers** (percentile 0–100; whole raw
points out of a whole maximum) — the same discipline as money, for
the same reason: a stored float invites rounding drift into a record
someone is judged by. The only float is a reported *mean*, and it is
always accompanied by its numerator and denominator.

## WPM-D14 — Development plans report claimed and verified progress separately

Marking a plan item `achieved` is a claim by a manager; the
employee's **declared proficiency** reaching the target is evidence.
WPM computes and returns both
(`rules::talent::plan_progress` / `verified_progress`) rather than
letting one stand in for the other, and completing an item never
mutates the declared proficiency — that stays a separate, evidenced
act.

## WPM-D15 — Regulated-programme obligations are state-machine preconditions

An apprenticeship's off-the-job training hours are a legal
requirement, so completing a placement below the declared minimum is
**refused** (`rules::talent::may_complete_placement`), in the same way
activation is gated on onboarding items (WPM-D5). Recording the
obligation and then not enforcing it would make the record worse than
useless. Withdrawal forces the `withdrawn` outcome so a withdrawn
placement can never be counted as a conversion.

## WPM-D16 — Analytics carry their terms

Every ratio the workforce-intelligence layer returns is
`{numerator, denominator, value}` and is `null` — never `0` — when
the denominator is zero (`rules::talent::ratio`). Denominators are
chosen to be honest rather than flattering: conversion divides by
*completed* placements (a running one has not had the chance to
convert); plan progress keeps *abandoned* items in the denominator.
Every payload also carries a `derivation` string, because a coverage
number computed from declarations is not a measurement of ability and
must not read like one.

## WPM-D17 — Wellbeing prompts hold acknowledgements, never health data

Public-health eligibility can derive from special-category data (an
immunosuppressed cohort qualifies for the NHS shingles vaccine at
50+). WPM refuses that branch by design: entitlement rules may
predicate only on non-clinical facts the platform already holds or
can resolve — age from the upstream person record, role, department —
so a prompt can never disclose *why* someone qualifies beyond
age/role, and the rule vocabulary has no place to put a diagnosis.
The stored artifact is the employee's **acknowledgement** of a prompt
(`booked | done | declined | dismissed`) — an HR workflow fact — not
a vaccination status, which is clinical and stays out of WPM
entirely. Acknowledgements are `$sub`-owned; HR sees aggregate counts
only (WPM-D16 terms); managers see nothing.

## WPM-D18 — Awareness prompts signpost; they never enrol

The benefits-awareness generalisation (WPM-R26) is one engine with a
`kind` label, not a second prompting mechanism — the predicate and
acknowledgement vocabularies stay closed and shared. A rule tied to a
benefit plan gains no "enrol" action: enrolment stays the WPM-R9
endpoint with its own refusals, and the prompt merely carries the plan
reference. The reverse dependency is **derived, never stored**: an
employee with a live enrolment in the linked plan stops seeing the
prompt, computed per request from `benefit_enrollments`, so awareness
state cannot drift from enrolment truth.

## WPM-D19 — Working-time guardrails advise; they never block

The WPM-R27 signals surface in a read-only view and gate nothing: a
shift assignment that would breach the 11-hour rest gap, or a week
that pushes the 17-week average over 48 hours, is **flagged, not
refused**. Blocking would encode legal judgement WPM cannot make — the
regulations carry opt-outs, sector carve-outs, and compensatory-rest
rules that are a deployment's call, not the platform's. The same
honesty rules as every derived view apply: WPM-D16 terms on the
average, recorded (not merely approved) time in the numerator — a
safety signal must not wait for a manager's approval — and the
derivation named in the payload.

## WPM-D20 — Pulse responses are anonymous by construction, k-floored on read

A pulse answer is only honest if it cannot come back to the author, so
anonymity is structural, not procedural: the response row has **no
author column** — not a nullable one, not a hash. A hashed author
would be pseudonymous (linkable by anyone holding the table), and a
"we promise not to look" column is not a control. Two consequences are
accepted and stated rather than hidden: duplicate submissions cannot
be prevented (the results view counts *responses*, never
*respondents*, and its derivation says so), and the submission audit
row carries **no actor** — the WPM-R16 audit invariant records that a
submission happened, not who made it, because an actor-stamped row
would silently defeat the whole design. The same holds for what a
submission leaves behind: its `Idempotency-Key` is held under no caller
and without a fingerprint of the body, the response keeps the day and
not the moment, and the audit row names the survey and not the response.
On the read side a
**k-anonymity floor (k = 5)** guards the small-cell attack: a
department with fewer than 5 responses would make answers guessable by
elimination, so the cell is marked suppressed and its statistics —
including its response count — are withheld; the overall block obeys
the same floor. The floor is a constant in the pure rules, not
configuration: a deployment that could quietly set k = 1 has no floor.

## WPM-D21 — 360° rater anonymity is procedural, not structural — and says so

The pulse (WPM-D20) achieves anonymity by storing no author. A 360°
appraisal cannot: it must enforce **one response per invited rater**,
show **who has not yet responded** (chasing is half the process), and
scope responses to a nomination's group — all of which require the
response row to link to the nomination. So the guarantee is different
in kind and stated plainly: the link **exists in the store** but no
API surface ever discloses rater-level content — the detail view
shows *who* responded, never *what*; the report shows only group ×
competency aggregates and group-pooled comments. The small-group
attack is answered with a **group floor of 3** (a pure-rules
constant) on `peer` and `report` cells — count withheld below it,
same posture as WPM-D20 — while `manager` and `self` disclose at
n = 1 by convention: a manager's feedback is accountable feedback,
and the self view is the subject's own words. Choosing the pulse's
structural anonymity here would have quietly traded away response
enforcement and completion tracking; choosing silence about the
stored link would have overclaimed. Neither is acceptable — the
trade-off is the design.

## WPM-D22 — Erasure anonymises; retention deletes; neither pretends

Two different rights, two different mechanics. **Erasure** cannot be
deletion in an HR system: payroll and right-to-work records carry
multi-year statutory duties, so deleting them to honour one right
would breach another. Erasure therefore **anonymises**: identity
fields are scrubbed in place (display name, the `person:`/`worker:`
URN links, employee number, salary), authored free text is scrubbed, what
is about the person only is deleted (a retention horizon starts at a
soft-delete, so a row nothing closes would stay for ever), and so are
the outbox events about the worker, with the employee number scrubbed
from the events about their time, leave, shifts and plans; the subject's
appraisals are closed, and the employee row is soft-deleted — while
payslips and payroll rows survive, keyed to an internal pid that no
longer resolves to a person. It is refused while employment is
active: the relationship is the lawful basis. **Retention** is the
opposite mechanic: soft-deleted rows past the horizon are
hard-deleted, and expired-consent candidates are scrubbed — the
candidate pool's duty is to *lose* data. The horizon has a floor
(30 calendar days) precisely because a configurable horizon of zero would
silently turn every soft-delete into a hard-delete. And one thing is
refused honestly: WPM cannot erase what the upstream identity
services hold — the export and erasure cover WPM's own store, and
coordination with person/worker services is the deployment's duty
(stated, not simulated).

## WPM-D23 — Notifications are in-app, reference-only, and event-born

WPM stores no email address or phone number — identities are URNs and
demographics stay upstream — so a "send an email" feature would
either invent a contact-details store (violating the scope boundary)
or silently do nothing. Notifications are therefore **in-app**: rows
written by WPM's own lifecycle transitions in the same handler that
makes the change, listed on the employee's own surface
(`$sub`-owned), marked read by their owner. Two rules keep them
safe: they are **reference-only** — a kind, a neutral body, and pids/
names, never scores, comments, salary, or any masked-tier value
(a notification list is a read path like any other, and the WPM-D21
"no rater-level content on any endpoint" guarantee must survive it) —
and they are **owned data**, so erasure deletes them and the
subject-access export includes them. Outbound channels (email, push,
chat) are a deployment integration over the upstream person service's
contact details, deliberately out of WPM.

**Concurrent reminders (WPM-T851).** PostgreSQL enforces one notification per
worker and event for on-call turns (WPM-R42) and policy versions (WPM-R156).
Each job counts only rows it inserts. Reading notification history before
writing cannot settle which of two schedulers sends the reminder. The first
existing row by id holds the key. Migration 156 marks any later copies as
historical repeats so their ids, contents and read states survive the upgrade.

## WPM-D24 — Ergonomic assessments assess the workstation, not the body

A DSE assessment sits one step from health data: "wrist pain" is a
symptom, "keyboard too high" is equipment. WPM records only the
second kind — the item vocabulary names equipment and environment
checks, the note field is for equipment descriptions, and **no
symptom, condition, or adjustment-reason field exists** (the same
unrepresentability move as WPM-D17: what must not be stored gets no
column). An employee who needs adjustments for a health reason is
routed through occupational-health referral outside WPM; the
assessment can record *that the chair was changed*, never *why the
person needed it*. Issue visibility is rota-tier (named employees,
like the WPM-R27 flags): a broken chair is an operational fact, not a
sensitive one — precisely because the design keeps the sensitive part
out.

## WPM-D25 — Adjustments record the barrier and the change, never a diagnosis

The strongest version of "you do not need a diagnosis letter" is a
schema that cannot hold one. An adjustment request (WPM-R33) has
three text fields — the barrier, its impact on the work, the change
that would reduce it — and a closed suggestion category. There is
**no condition field, no neurodiversity label, no medical-evidence
flag**: the same unrepresentability move as WPM-D17 (no health cohort
column) and WPM-D24 (no symptom field). This is not only privacy —
it changes the conversation the tool hosts: the request is evaluated
on whether the change is practicable, not on whether the person can
prove a category. That is the inclusive posture, and it is the shape
of the duty in the UK's Equality Act 2010 (the duty attaches to the
barrier, and many adjustments are simply good management nobody needs
to qualify for). The design follows the barrier, not one statute;
other jurisdictions' duties are *not yet read*
([regulatory.md](regulatory.md)). The words are still sensitive — asked-for adjustments can
invite inference — so they are content-tier: masked reads keep
category + status and withhold the words, reads are audited, erasure
scrubs, and **no aggregate reporting surface exists**: a
per-department count would invite exactly the inference the schema
refuses to store.

## WPM-D26–D28 — Strategic workforce planning

A plan is a draft world, forecasting is transparent rules, and gaps are
aggregate with suggestions-only levers: see
[strategic-workforce-planning.md](strategic-workforce-planning.md).

## WPM-D29–D37 — People, skills, joiners/leavers, communication, localization

Recorded beside the requirements they shape:

- **WPM-D44** a locale has one address, its full code; a bare language is a tag to match, never a
  route or a directory — [locales](locales-for-global-sharing-with-svelte/index.md).
- **WPM-D43** a bare `/` is decided by the browser's language, everything else by the server
  — [locales](locales-for-global-sharing-with-svelte/index.md).
- **WPM-D42** a claim is financial and personal, and no one is their own approver —
  [expense-claims.md](expense-claims.md).
- **WPM-D41** a pay position is a salary and a reminder promises nothing —
  [pay-scales.md](pay-scales.md).
- **WPM-D39** a level is not a salary, and an unstated fact is unknown; **WPM-D40**
  a worker's level is high-sensitivity and a level–band link is the editor's
  statement, not a derivation —
  [job-levels.md](job-levels.md).
- **WPM-D38** a pay scale is transcribed, dated and sourced, and its lookup
  stores nothing — [pay-scales.md](pay-scales.md).
- **WPM-D29** the directory is deliberately narrow; **WPM-D30** emergency
  contacts are other people's data; **WPM-D31** cover and on-call say
  "nobody" rather than guess —
  [people-directory-and-cover.md](people-directory-and-cover.md).
- **WPM-D32** unknown is not a number, and aggregates name no one;
  **WPM-D33** a recommendation states its basis —
  [skills-and-training.md](skills-and-training.md).
- **WPM-D34** a handover is a person's act, recorded; access is revoked, not
  transferred — [joiners-and-leavers.md](joiners-and-leavers.md).
- **WPM-D35** read receipts count, they do not watch; **WPM-D36** a dashboard
  is a view of existing derivations, and it fits —
  [communication-and-leadership.md](communication-and-leadership.md).
- **WPM-D37** the URL carries the locale; strings are content —
  [locales-for-global-sharing-with-svelte](locales-for-global-sharing-with-svelte/index.md).

## WPM-D55 — Scheduling lives in project-portfolio-management, not here

Decided 2026-10-09.

**Decision.** Critical chain capabilities, critical path capabilities and
similar scheduling and project-control capabilities live in the sibling
project-portfolio-management
service, not in WPM. That covers:

- critical chain project management: chains, project, feeding and capacity
  buffers, drum schedules, buffer status and fever charts;
- the critical path method: task networks, dependencies, float and the
  critical path;
- similar techniques: PERT estimates, resource-levelled schedules, Gantt
  charts, schedule baselines and earned value.

**What WPM keeps.** Workforce capacity: who is employed, FTE, leave, skills,
skill pools, the operations reservation, partner commitments, and the capacity
view with its constraint pool (proposed WPM-R56–R60 in [plan.md](plan.md)).
WPM publishes capacity per pool per month for project-portfolio-management to
schedule against, with programmes referenced by `EntityRef` URN. WPM stores no
tasks, durations, dependencies, estimates, buffers or schedule progress.

**Why.**

- One owner per concept. WPM owns the employment relationship and its
  operational state ([index.md](index.md), [scope.md](scope.md)); programmes
  and their schedules belong to project-portfolio-management.
- A schedule kept in two services drifts.
- Task estimates and progress in an HR system invite their use as individual
  performance data.

**Consequences.**

- Proposed WPM-R71, proposed WPM-D51 and tasks WPM-T120–T122 are withdrawn
  from [plan.md](plan.md) and [tasks.md](tasks.md). Their ids are not reused.
- The start check (proposed WPM-R60) answers "is there capacity?", never
  "when does each task happen?".
- The integration point is a capacity contract between the two services (the
  roadmap's "WPM ↔ PPM bridge").

## WPM-D112–D133 — Staff records, absence, disability, succession, deputies and acting up (proposed)

An assignment is a contract, not a timesheet; a person is followed by `person_ref`; date of birth is held for pay and pension
only; bank details and the national insurance number get no column; codes are configuration and uncoded is unknown; payroll
arithmetic is dated configuration with its source; a deduction says nothing about why
([staff-records-and-pay.md](staff-records-and-pay.md), D112–D120). Stress is assessed in the work; a review point starts a
conversation and there is no Bradford factor; certificates and occupational health advice are held elsewhere; a manager gets a
to-do list, not a file ([absence-and-line-managers.md](absence-and-line-managers.md), D121–D124). No label, ever; the person
owns disclosure; adjust the rule, not the record ([disability-and-adjustments.md](disability-and-adjustments.md), D125–D127). Readiness is a judgement shown with its evidence;
a successor is told, by the software, every time; a deputy holds named authority, not confidences; acting cover does not fill a
vacancy; who acts up is counted; the holder, or HR while the holder is unavailable, lets a deputy decide flexible working, and the default is no ([succession-deputies-and-acting-up.md](succession-deputies-and-acting-up.md), D128–D133).

## WPM-D134–D149 — Cross-app bridges, a regulator's own guidance, worldwide by design

A bridge carries references and counts, never records; an inbound call acts under the caller's own token; a contract that was not
read is not built against; each app owns its model, a pool link is set by a person, a linked pool's facts have one owner and a
silent peer is unknown, not zero; a hire or an ending tells a subscriber who, by reference; a peer withdraws a figure without
undoing a person's decision, and a reused event id is a repeat only within its own claim; a list that carries a salary is a salary read
([cross-app-bridges.md](cross-app-bridges.md), D134–D136, D138–D141, D146–D148; D145 in [integrations.md](integrations.md)).
A regulator's requirements come from its guidance, not its landing page ([mhra.md](mhra.md), D137). The what-if tells everyone it
answers the same thing ([ppm-issues-and-changes.md](ppm-issues-and-changes.md), D142). Jurisdiction is data, held as dated, sourced
profiles; a calendar's today, week start and weekend are the reader's; an organization-level reader uses the organization's home
jurisdiction ([worldwide.md](worldwide.md), D143, D144, D149, D153).

## WPM-D150 — The documentation site

The site carries a committed copy of the documents so the exported repository builds alone, keeps links on the site
where it can, is English around the documents, offers only the audited themes, and is published by the owner
([github-pages-site.md](github-pages-site.md)).

## WPM-D151 — A currency's minor unit is the ISO 4217 one, held in one table

The API and the UI take a currency's exponent from the same ISO 4217 table, never from Unicode CLDR's display digits, and
the API refuses a code the table does not hold ([worldwide.md](worldwide.md), D151).

## WPM-D152 — Addresses and telephone numbers keep what the person typed

A postcode has no pattern and a telephone number's digits may be in any script; both are stored as typed. Confirmed 2026-10-31: a
per-country address order and label table with a free-text fallback; a number kept as typed, as ASCII digits and as E.164 where it
can be derived (never guessed); a country picker storing the ISO 3166-1 code, with deployer-added codes ([worldwide.md](worldwide.md), D152).

## WPM-D153 — Whose chain a reader resolves

A reader about the organization as a whole resolves the chain of the organization's home jurisdiction, which HR sets; a reader about
one worker, that worker's `work_jurisdiction`. Unset, or with no row, either falls back to its `WORKFORCE_PLANNING_MANAGEMENT_*` setting and then its default,
and says which it used. Confirmed by the product owner, 2026-10-31 ([worldwide.md](worldwide.md), D153).

## WPM-D52, WPM-D54 — Secure by default; rate limits keep no history

Sign-in is enforced unless explicitly turned off, production refuses an open or
keyless start, and the rate limiter names callers by network address and keeps
nothing — [production-readiness.md](production-readiness.md).

## WPM-D191 — Help points to the project's own channels

The issue tracker and the security policy that `CONTRIBUTING.md` and `SECURITY.md` name; nothing invented, and the page says a
deployer would point it at its own service desk ([help-and-learning.md](help-and-learning.md)).

## WPM-D192 — What is required of me reads what the panels read

No new endpoint; the standing is the service's, and the page only finds which held record answers a requirement, to show its
expiry ([help-and-learning.md](help-and-learning.md)).

## WPM-D196 — WPM vouches for light and dark; the reader owns any other theme

Only light and dark fail a run on an axe violation; another theme's result is reported on the website and unchecked in the UI.
The UI's link, filled-control and error text use tokens that hold 4.5:1 rather than a theme's fill colours
([themes-and-contrast.md](themes-and-contrast.md)).

## WPM-D201 — The website keeps a choice in two places, only when it is made, and names every key

The theme is kept in `localStorage` and a first-party cookie, so either alone restores it; nothing is written until the reader
chooses; a test checks the privacy notice names every key the browser holds; one notice on the website, in every locale, covers the website and the application, whose footer links to it; no consent
banner, because each item gives the service the reader asked for ([github-pages-site.md](github-pages-site.md)).

## WPM-D204 — Validate localized digit grouping before conversion

Money, FTE, and percentage inputs use the group widths and separators of the
page locale. The German expense case and acceptance criteria are in
[worldwide.md](worldwide.md).

## WPM-D205 — Resolve injury record times in the selected zone

The recorder can set a zone for each timestamp and must resolve a repeated
clock time before submission. See the [worldwide specification](worldwide.md).

## WPM-D206 — Minor units stay exact at the JSON boundary

Money remains a JSON number within the inclusive exact-integer range shared
by Rust, PostgreSQL and supported browsers. Decimal entry and display retain
every digit, and either side refuses an amount outside the range. See the
[worldwide specification](worldwide.md).

## WPM-D207–D213 — Planning depth from customer feedback (decided by the owner 2026-11-22)

Pay scales become dated, sourced data published by two people (WPM-D207, amending WPM-D38); a post's grade is a reference, not
pay (WPM-D208); combined analysis suppresses by complement (WPM-D209); internal first is evidence, not a block (WPM-D210);
WPM tracks per-person allocation but not per-person effort, amending WPM-D45 and WPM-D59 (WPM-D211, decided by the owner); a compared scenario is an immutable version (WPM-D212); customer-led
delivery is served by stable team capacity (WPM-D213). See
[workforce-planning-and-scenarios.md](workforce-planning-and-scenarios.md).

## WPM-D214–D219 — Supplier assurance (decided by the owner 2026-11-22)

The repository holds templates and the supplier holds its pack (WPM-D214); a health buyer gets its own deployment
(WPM-D215); residency is declared, not detected (WPM-D216); encrypt what is never computed on (WPM-D217); the audit trail
holds no IP address (WPM-D218); a backup is erased when it expires (WPM-D219); a database knows whose it is (WPM-D220). See [supplier-assurance.md](supplier-assurance.md).

## WPM-D238–D241 — Browser session and signing-key hardening (proposed 2026-11-29)

The same-origin proof is the control and the cookie's `SameSite` is the second layer (WPM-D238); an unknown `kid` is attacker-controlled, so a key refetch is bounded, shared and fails closed (WPM-D239); a test waits on a state and never on a time, with named exceptions (WPM-D240); a sign-in return in another browser asks first (WPM-D314). See [browser-session-and-key-hardening.md](browser-session-and-key-hardening.md). Each decision is the owner's.

## WPM-D242–D244 — Organization scope on writes, subject access and locks (2026-12-01)

A write uses the scoped read's `404`, with the personas by attribute exempt (WPM-D242); an export's audience is the narrowest of its tables (WPM-D243); a lock is taken and the state re-read inside the transaction (WPM-D244); two people writing one record name the revision they read, and an old one is refused `409` (WPM-D271); a role held by membership bounds what a role-opened read shows (WPM-D312). See [organization-scope-and-concurrent-writes.md](organization-scope-and-concurrent-writes.md).

## WPM-D245 — One list call that joins the name, not a fan-out (2026-12-02)

The approver's leave list is answered in one query with the worker's name, a page at a time, not by fetching each worker's requests. See [lists-that-do-not-truncate.md](lists-that-do-not-truncate.md).

## WPM-D246–D248 — Deadlines as connection defaults, approval in the platform, a scan for identifiers (proposed 2026-12-02)

Limits are set on each connection as it opens and an expired wait is a `503`; a release waits on a protected environment's reviewer; a script
finds private identifiers by class, with a reasoned allowlist. See [bounded-waits-and-release-approval.md](bounded-waits-and-release-approval.md).

## WPM-D249 — The sitemap index names the per-locale files, and the repository copy is generated (2026-12-03)

See [github-pages-site.md](github-pages-site.md).

## WPM-D250 — Folder names come from the translated page titles; addresses stay English (2026-12-03)

See [github-pages-site.md](github-pages-site.md).

## WPM-D231–D237 — Leadership continuity, cover and reorganization (proposed 2026-11-24)

No score for trust, culture, morale or leadership, and no ranking of units (WPM-D231); WPM holds no concerns (WPM-D232);
position states and holders are recorded as history, never overwritten (WPM-D233); an unknown start is unknown, never zero
(WPM-D234); a measure that can be gamed has its opposite beside it, and a figure about few people is withheld (WPM-D235); an
erasure cuts the person from a tenure and keeps its dates (WPM-D236, decided by the owner 2026-11-27); a post is critical because HR says so, and
an ungraded post is unknown in a report by band (WPM-D237, the owner's decision of 2026-11-26). See
[leadership-continuity-and-reorganization.md](leadership-continuity-and-reorganization.md). Each decision is the owner's.

## WPM-D222 — OpenID Connect only; no SAML until a customer needs it (decided 2026-11-21)

WPM signs people in through OpenID Connect only; SAML is added when a customer needs it, as its own requirement, decision
and task. A provider that speaks only SAML can be brokered through Keycloak (not tested with WPM). See [auth.md](auth.md).

## WPM-D224–D229 — Mobile apps (proposed 2026-11-23)

The apps call the service directly with a bearer token and no mobile BFF (WPM-D224); a pure core first, on the phone too
(WPM-D225); Lily from a checkout until Lily publishes its mobile packages (WPM-D226); nothing personal is kept on the phone
(WPM-D227); no analytics and no third-party SDK (WPM-D228); device posture is the identity provider's to judge, never the app's (WPM-D229); the service and the apps share their messages as files (WPM-D275). See [mobile-apps.md](mobile-apps.md).

## WPM-D251–D254 — Post-quantum key exchange first (2026-12-04)

`aws-lc-rs` is the TLS provider the service installs (this reverses part of WPM-T536), signatures wait, the hybrid is preferred and never
required, and unaudited post-quantum packages are banned. See [post-quantum-cryptography-in-wpm.md](post-quantum-cryptography-in-wpm.md).

## WPM-D256 — Benefit enrolment period overlap in payroll (2026-12-07)

A benefit enrolment deducts in a payroll run when its effective dates overlap `[period_start, period_end]`, with no intra-period proration in v1. See [payroll-compensation.md](payroll-compensation.md).

## WPM-D257 — A payroll run's roster is who was employed in the period (2026-12-10)

A run pays a salaried, on-payroll worker employed on at least one day of `[period_start, period_end]`, judged from `hired_on` and
`terminated_on`, not from today's status; an ended status counts only with a termination date. See [payroll-compensation.md](payroll-compensation.md).

## WPM-D258 — jemalloc, not MiMalloc, for the static build (2026-12-10)

The musl build's global allocator is jemalloc through `tikv-jemallocator`, with its background purge thread turned on at start through
`tikv-jemalloc-ctl`; other targets keep the system allocator. The owner's choice; it reverses the stack's earlier "MiMalloc not jemalloc".
See [rust-axum-stack.md](rust-axum-stack.md).

## WPM-D259 — Government audit through an anonymous compliance inspector (2026-12-10)

Payroll is auditable by government entities through a payroll compliance inspector who sees only anonymous, small-group-suppressed
aggregates of finalised runs; the `payroll` persona's reach is unchanged. The owner's decision on WPM-T743. See [payroll-compensation.md](payroll-compensation.md).

## WPM-D260 — A withheld payslip amount is `null` and says so, never zero (2026-12-10)

Under the `mask` obligation the service used to answer a payslip with every amount set to `0` and both lists of lines empty. A reader,
a total or an export could take that for a payslip that pays nothing, which is what "an unknown is never a zero" forbids, and the
interface could only guess from the shape. Every payslip in an answer now carries `withheld` (`true` or `false`), and a withheld one has
`null` for `gross_minor`, `net_minor`, `statutory_overtime_minor`, `employer_cost_minor`, `deductions` and `employer_costs`; the
run, the worker and the currency stay, so the reader still sees that a payslip exists. A masked salary was already `null`; this makes
payslips the same. The row's internal `id` and `deleted_at` are no longer in the answer (as WPM-T252 intended for every row).
**The cost:** a client that read a masked amount as a number must accept `null`; the bundled interface does, and keeps reading the older
all-zero shape as withheld when no flag is sent. **Rejected:** leaving the amounts out (an absent field is easy to default to 0); a flag
beside zeros (the zeros would still be summed). See [auth.md](auth.md) and WPM-T723 in [tasks.md](tasks.md).

## WPM-D261 — A payroll run is one whole calendar month, until proration exists (2026-12-10)

A run accepted any ordered dates and paid a monthly amount for them, so a seven-day run paid a month. Rather than invent proration
and deduction rules for other frequencies, the period is held to the only one the calculation pays correctly: the first to the last day
of one month (`rules::payroll::is_whole_calendar_month`). The refusal names the reason. **Rejected for now:** prorating by days (which
days, calendar or working, is a rule of the place of work and of the contract, not ours to guess); silently widening a short period
to its month. See [payroll-compensation.md](payroll-compensation.md).

## WPM-D262 — The authentication context is an any-of list, checked for every request, and never ignored (2026-12-11)

WPM-R269 lets a buyer make WPM refuse a token whose sign-in did not show what they require. The setting
`WORKFORCE_PLANNING_MANAGEMENT_REQUIRE_AUTH_CONTEXT` is a list of `amr:VALUE` and `acr:VALUE`; any one is enough, compared
exactly (`rules::auth_context`, pure). **Chosen:** one rule for every request, since a rule for some routes only needs a
second list that can drift from the need-to-know table; fail closed three ways (a setting that does not read stops the start;
the PASETO build, whose tokens carry neither claim, does not start with the setting; a token showing neither claim meets
nothing); the refusal names the requirement and nothing of the token, and only after the signature is good. **Rejected:**
all-of semantics (providers state one class, and a deployer who wants two methods names the class that means both); guessing
`mfa` from other `amr` values; a default requirement (what a provider states differs, and a wrong default locks everyone out).
See [supplier-assurance.md](supplier-assurance.md).

## WPM-D263 — The organization pin judges the request's text, not its meaning (2026-12-11)

WPM-R268 pins a deployment to its organizations. Forty tables hold an organization reference and about 150 handlers check
scope, so a rule added handler by handler would miss one. **Chosen:** one guard, just inside the sign-in guard, that does not
understand requests: every organization reference mentioned anywhere in the path, the query or a write's body, and every
field named `…organization_ref`, must be on the list (`rules::tenant_pin`, pure); and one check at start that asks the
database's catalogue which columns hold an organization and refuses to start over a row off the list. The two cover each
other: the guard stops a foreign reference arriving, and the start-up check means no foreign record exists to be reached by
its own id. **Rejected:** a check inside each handler (drifts); a database constraint per table (forty migrations, and the
list is a deployment's setting, not schema); trusting row-level scope alone (it is what a pin is meant not to rest on).
**Accepted cost:** a pinned deployment refuses a request that merely mentions another organization in free text. See
[supplier-assurance.md](supplier-assurance.md).

## WPM-D265 — Build JSON-LD from page metadata and Markdown FAQ headings, never a duplicate file (2026-12-20)

WPM-R319 adds Schema.org JSON-LD structured data and `/faq/` to the documentation site. **Chosen:** a pure `src/lib/jsonld.ts`
module renders `@graph` at prerender time from each page's canonical route, title, locale, brand, and (on `/faq/`) Q&A items
extracted directly from `docs/faq/index.md` via `marked`, escaping `<` as `\u003c`; omitted on `/404.html`. **Rejected:** a
separate hand-written FAQ JSON file (drifts from the Markdown) or claiming production readiness. See
[github-pages-site.md](github-pages-site.md).

## WPM-D266 — The hourly rate comes from the full-time salary (2026-12-22)

WPM-R320. The salary field is the full-time-equivalent figure, and the month's minutes are a full-time month's. Dividing a base already scaled by
FTE by those minutes scales the rate twice. **Decided:** hourly rate = full-time annual salary / 12 / the full-time month's minutes, for contractual
overtime and for the statutory premium; FTE scales base pay only. **Rejected:** scaling the month's minutes by FTE, which gives the same figure with
more rounding. See [payroll-compensation.md](payroll-compensation.md).

## WPM-D267 — A monthly minimum wage is compared by the month for a monthly run (decided by the owner, 2026-12-25)

WPM-R218. The floor for a period is a share of the year by calendar days, but a run is always one calendar month (WPM-D261) paid one twelfth of the
year. So the same pay passed in February and failed in January. **Decided:** for a whole calendar month, compare with one twelfth of the yearly
floor, scaled by FTE, **rounded down to a whole minor unit** (a payslip cannot hold the fraction of a floor that does not divide, so pay of
exactly the floor is never `below` for want of it); keep the share by calendar days for any other period, which only a run opened before
WPM-D261 can have. This changes what WPM-T414 described. **Rejected:** the share by calendar days for a month as well, whose answer depends on the month's length. See
[statutory-pay-protections.md](statutory-pay-protections.md).

## WPM-D268 — Coverage floors only rise, and the interface is measured with all its tests (proposed 2026-12-22, part built 2026-12-24)

WPM-R327. CI held the service at 95% while it measured 98.01%, so three points could be lost unseen, and nothing measured the interface.
**Proposed:** each floor is set just under the last measured figure and is raised, never lowered, until it is 99%; the interface's figure joins its
unit and browser tests, since most screens are tested only in a browser; generated files are left out and named. **Rejected:** a 99% gate at once,
which would block every change until 872 lines are covered; counting unit tests only, which would ask for tests that repeat the browser's.
**Limit:** a covered line is not a correct one (WPM-T765 is on a covered line), so a fault still needs a test of its behaviour. **Built for the
service (WPM-T802):** floors of 98% for the service and 99% for the domain crate and the matcher. **Built for the interface (WPM-T803):** the browser's own (V8) coverage is read after every page of the Playwright suite, over a production build that keeps its source
maps, and is joined by line with Vitest's; a line counts when either ran it. The server's files (`hooks.server.ts`, `+server.ts`) run in Node, where the
browser tests cannot see them, so only unit tests count for those. See [testing.md](testing.md).

**Rust tool version (WPM-T725, WPM-R119).** Pinning the installer alone leaves the coverage tool free
to change between runs. Use the same exact version for the install request and the check of the
installed command in the coverage job. An upgrade then has one value to review.

## WPM-D277 — Give each payroll calculation a new revision

The payslip read identifies the calculation that approval must match under lock. A pending calculation keeps its
exceptions for review across retries. See [payroll and compensation](payroll-compensation.md).

## WPM-D278–D281 — Rootless Podman containerization, secret mounts, independent signing, and scan gates (2026-12-25)

Static MUSL `FROM scratch` API image with `cargo-auditable` and `mmdebstrap` + `buildah` shared Debian base recipe (WPM-D278); fail-closed `<SETTING>_FILE` secret mounts across all secret settings (WPM-D279); independent OpenSSH Ed25519 signing (`ssh-keygen -Y`), portable `.oci.tar` archives, and replaceable self-hosted `zot` OCI registry in place of keyless Sigstore/cosign and GitHub-bound attestations (WPM-D280); and blocking fixable `HIGH`/`CRITICAL` findings plus CISA KEV with mandatory package coverage checks and expiring exceptions (WPM-D281). See [containerization-in-wpm.md](containerization-in-wpm.md).

## WPM-D283 — One native build per architecture, signed and joined in one job (2026-12-27)

WPM-R336. A matrix job builds each architecture on a runner of that architecture, starts both images with
`scripts/container-smoke.sh`, scans them and writes an unsigned bundle whose files are named for the architecture
(`scripts/container-release.sh --arch ARCH --unsigned`). One job downloads both, signs each
(`scripts/container-sign.sh`), verifies both offline and compares their release identifiers before it pushes `vX.Y.Z-ARCH`, and then publishes `vX.Y.Z` and the commit
tag as lists holding both (`scripts/container-publish.sh --arch amd64 --arch arm64`; the revision first and the version tags
last, since WPM-D311). The signatures cover each
architecture's image digest; the list itself is not signed. Running the workflow by hand does everything up to the first
push with a throwaway key.

## WPM-D282 — Bind each operation to its own database and resources (2026-12-27)

WPM-R335. A restored database and its source can share a deployment name. Pass the chosen URL in both
`DB_URL` and `DATABASE_URL` and clear inherited file settings in the scripts that select a database.
Keep the service's normal configuration precedence elsewhere. Use the container ID returned by Podman.
Give scratch databases and role checks unique names and record ownership only after creation succeeds.
The restore drill exercises the standard role names, so reserve both together or refuse the run.

## WPM-D292 — The mentorship overview is a privileged, scoped read (2026-12-31)

The overview names people and who mentors whom, so it is not one of the open aggregates. It is read by privileged callers, for
the organizations they may list (WPM-D242), and a pairing shows only when both its people are in them. The owner may change
this to an open read of counts alone.

## WPM-D293 — A band distribution needs five people (2026-12-31)

`GET /api/assessments/analytics` counts the sittings of the caller's organizations and gives a scale's band distribution only
when at least five people have a banded result on it, naming the scales it withholds. Five is the floor of pulse results. The
route stays open. Comparing two readings can still tell a reader who knows the other results what a newly added one was; nothing
is kept to prevent that. The owner may raise the floor or make the route privileged.

## WPM-D294 — Deleting a worker record does not end what can be asked of it (2026-12-31)

A soft-deleted worker can still be read by subject access and erased, whatever status the record was deleted in: nothing is
employed through a deleted record. The retention sweep erases a worker whose record is past its horizon, with a ledger entry,
before it removes the row. The owner may instead have deletion refused while employment is open.

## WPM-D295 — A message says whose names it holds (2026-12-31)

A notification that names somebody records their id in its data (`worker_pid`, and `also_worker_pid` for a second), and
erasing that person removes it, whoever it was sent to. Messages written earlier were linked from the records they came from;
where a name could not be linked it was taken out of the text, or the message removed. Notifications still have no retention
horizon. The owner may give them one.

## WPM-D296 — Erasing a worker erases their own applicant record (2026-12-31)

A hire records the person reference on the applicant record. Erasing a worker scrubs the applicant record with that reference,
the notes on its applications and interviews, and its assessments, unless another live worker record of the same person still
needs them. The application rows stay as the history of the vacancy. Erasing an applicant who was never hired is still a
separate route that is not built. The owner may change what stays.

## WPM-D297 — What was written about a swept applicant goes too (2026-12-31)

When the retention sweep has scrubbed or removed an applicant record, it clears the notes on their applications and interviews
and deletes their assessments. A record with no consent date is swept once the recruitment horizon has passed since the last
change to it or to an application of theirs, while no application is open. This is a starting point, not legal advice; the owner
may choose another horizon or require a consent date.

## WPM-D298 — Withheld counts of people hide at least the floor between them (2026-12-31)

In the organization diff and the equality summary, hiding one more cell is not enough: two groups of one show as a total of two,
which is one each. Cells are withheld until those hidden hold at least the floor together, or the total goes. It costs some
figures that could have been shown in a small organization. The owner may return to the one extra cell.

## WPM-D310 — Overtime reads the post held in the period (2026-12-31)

A payroll run and the overtime check take each worker's grade and seat from the post tenures (`position_holders`), not only
from the post held today: a leaver whose post was freed, and a mover, keep the premium of the post they worked in. A tenure
touching the period wins, the latest-reaching one first; where none does, the earliest recorded after it. *Rejected:* the
post held today (a freed or changed post silently drops or changes the premium). The owner may change this, for example to
split a period between two posts by time entry.

## WPM-D315 — Nobody sets their own pay or employment status (2026-12-31)

A caller with the power to write worker records is refused on their own pay and employment status; see
[auth.md](auth.md). The owner may change this.

## WPM-D313 — Wellbeing uptake withholds a small group (2026-12-31)

The uptake view names nobody, but a count over one or two people can still be read as theirs, the more so once it covers one
organization. A rule that somebody, but fewer than five, answered is withheld whole; a rule nobody answered still shows its
zeroes. Five is the floor the pulse uses. *Rejected:* withholding single cells (the rate and the other cells give them back).
The owner may change the floor, or remove it.

## Decision index

<!-- begin topic index -->

| File | IDs |
| --- | --- |
| [absence-and-line-managers.md](absence-and-line-managers.md) | WPM-D121, WPM-D122, WPM-D123, WPM-D124 |
| [audit.md](audit.md) | WPM-D107 |
| [auth.md](auth.md) | WPM-D222, WPM-D290 |
| [bounded-waits-and-release-approval.md](bounded-waits-and-release-approval.md) | WPM-D246, WPM-D247, WPM-D248 |
| [browser-session-and-key-hardening.md](browser-session-and-key-hardening.md) | WPM-D238, WPM-D239, WPM-D240, WPM-D241, WPM-D314 |
| [communication-and-leadership.md](communication-and-leadership.md) | WPM-D35, WPM-D36, WPM-D105, WPM-D301 |
| [containerization-in-wpm.md](containerization-in-wpm.md) | WPM-D278, WPM-D279, WPM-D280, WPM-D281, WPM-D311 |
| [cross-app-bridges.md](cross-app-bridges.md) | WPM-D134, WPM-D135, WPM-D136, WPM-D138, WPM-D139, WPM-D140, WPM-D141, WPM-D146, WPM-D147, WPM-D148 |
| [disability-and-adjustments.md](disability-and-adjustments.md) | WPM-D125, WPM-D126, WPM-D127 |
| [expense-claims.md](expense-claims.md) | WPM-D42 |
| [github-pages-site.md](github-pages-site.md) | WPM-D150, WPM-D175, WPM-D194, WPM-D201, WPM-D249, WPM-D250, WPM-D265 |
| [help-and-learning.md](help-and-learning.md) | WPM-D191, WPM-D192 |
| [human-capital-reporting.md](human-capital-reporting.md) | WPM-D100 |
| [individual-goals.md](individual-goals.md) | WPM-D163, WPM-D164, WPM-D165, WPM-D166, WPM-D177, WPM-D180, WPM-D181, WPM-D182 |
| [integrations.md](integrations.md) | WPM-D101, WPM-D102, WPM-D106, WPM-D145, WPM-D270, WPM-D288 |
| [job-levels.md](job-levels.md) | WPM-D39, WPM-D40 |
| [joiners-and-leavers.md](joiners-and-leavers.md) | WPM-D34 |
| [leadership-continuity-and-reorganization.md](leadership-continuity-and-reorganization.md) | WPM-D231, WPM-D232, WPM-D233, WPM-D234, WPM-D235, WPM-D236, WPM-D237, WPM-D289, WPM-D302 |
| [learning-economics.md](learning-economics.md) | WPM-D172, WPM-D173, WPM-D174 |
| [lessons/integration-hub-rewrite-it-in-rust/index.md](lessons/integration-hub-rewrite-it-in-rust/index.md) | WPM-D197, WPM-D198, WPM-D199, WPM-D200 |
| [lists-that-do-not-truncate.md](lists-that-do-not-truncate.md) | WPM-D245 |
| [local-ci-cd.md](local-ci-cd.md) | WPM-D171 |
| [locales-x-for-roles/index.md](locales-x-for-roles/index.md) | WPM-D79 |
| [mhra.md](mhra.md) | WPM-D137 |
| [mobile-apps.md](mobile-apps.md) | WPM-D224, WPM-D225, WPM-D226, WPM-D227, WPM-D228, WPM-D229, WPM-D275 |
| [operations-and-governance.md](operations-and-governance.md) | WPM-D60, WPM-D61, WPM-D62, WPM-D63, WPM-D64, WPM-D84, WPM-D86 |
| [organization-scope-and-concurrent-writes.md](organization-scope-and-concurrent-writes.md) | WPM-D242, WPM-D243, WPM-D244, WPM-D259, WPM-D271, WPM-D312 |
| [pay-scales.md](pay-scales.md) | WPM-D38, WPM-D41 |
| [pay-transparency.md](pay-transparency.md) | WPM-D99 |
| [payroll-compensation.md](payroll-compensation.md) | WPM-D108, WPM-D256, WPM-D257, WPM-D277 |
| [people-directory-and-cover.md](people-directory-and-cover.md) | WPM-D29, WPM-D30, WPM-D31 |
| [plan.md](plan.md) | WPM-D45, WPM-D46, WPM-D47, WPM-D48, WPM-D49, WPM-D50, WPM-D51, WPM-D53, WPM-D56, WPM-D57, WPM-D58, WPM-D59, WPM-D66, WPM-D67, WPM-D68, WPM-D71, WPM-D72, WPM-D73, WPM-D103, WPM-D110, WPM-D111 |
| [positions.md](positions.md) | WPM-D104 |
| [post-quantum-cryptography-in-wpm.md](post-quantum-cryptography-in-wpm.md) | WPM-D251, WPM-D252, WPM-D253, WPM-D254 |
| [ppm-issues-and-changes.md](ppm-issues-and-changes.md) | WPM-D65, WPM-D142 |
| [production-readiness.md](production-readiness.md) | WPM-D52, WPM-D54, WPM-D78, WPM-D80, WPM-D81, WPM-D82, WPM-D83, WPM-D88, WPM-D89, WPM-D90, WPM-D95, WPM-D96, WPM-D97, WPM-D98, WPM-D195, WPM-D221, WPM-D272, WPM-D273 |
| [rust-axum-stack.md](rust-axum-stack.md) | WPM-D183, WPM-D184, WPM-D185, WPM-D186, WPM-D187, WPM-D188, WPM-D189, WPM-D190, WPM-D193, WPM-D202, WPM-D203 |
| [self-service-and-worker-requests.md](self-service-and-worker-requests.md) | WPM-D74, WPM-D75, WPM-D76, WPM-D77, WPM-D264, WPM-D269 |
| [sfia.md](sfia.md) | WPM-D69, WPM-D70 |
| [skills-and-training.md](skills-and-training.md) | WPM-D32, WPM-D33, WPM-D91, WPM-D92, WPM-D109 |
| [staff-records-and-pay.md](staff-records-and-pay.md) | WPM-D112, WPM-D113, WPM-D114, WPM-D115, WPM-D116, WPM-D117, WPM-D118, WPM-D119, WPM-D120, WPM-D167, WPM-D168, WPM-D176 |
| [statutory-pay-protections.md](statutory-pay-protections.md) | WPM-D154, WPM-D155, WPM-D156, WPM-D157, WPM-D158, WPM-D159, WPM-D160, WPM-D161, WPM-D162, WPM-D169, WPM-D170, WPM-D179, WPM-D276 |
| [strategic-workforce-planning.md](strategic-workforce-planning.md) | WPM-D26, WPM-D27, WPM-D28 |
| [succession-deputies-and-acting-up.md](succession-deputies-and-acting-up.md) | WPM-D128, WPM-D129, WPM-D130, WPM-D131, WPM-D132, WPM-D133 |
| [supplier-assurance.md](supplier-assurance.md) | WPM-D214, WPM-D215, WPM-D216, WPM-D217, WPM-D218, WPM-D219, WPM-D220 |
| [themes-and-contrast.md](themes-and-contrast.md) | WPM-D196 |
| [tolerances.md](tolerances.md) | WPM-D93, WPM-D94 |
| [worker-matching.md](worker-matching.md) | WPM-D85, WPM-D87 |
| [workforce-planning-and-scenarios.md](workforce-planning-and-scenarios.md) | WPM-D207, WPM-D208, WPM-D209, WPM-D210, WPM-D211, WPM-D212, WPM-D213, WPM-D284, WPM-D285, WPM-D286, WPM-D287, WPM-D300, WPM-D303, WPM-D304, WPM-D305, WPM-D306, WPM-D307, WPM-D308, WPM-D309 |
| [worldwide.md](worldwide.md) | WPM-D143, WPM-D144, WPM-D149, WPM-D151, WPM-D152, WPM-D153, WPM-D204, WPM-D205, WPM-D206, WPM-D255 |

<!-- end topic index -->
