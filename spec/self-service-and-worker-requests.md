# Self-service, requests and workplace health requirements (WPM-R124–R130, proposed)

Requested 2026-10-11 as six capabilities. **Built so far (2026-10-11): the `/api/me` surface and its write
allow-list, contact details, emergency contacts by the worker, my time-off, self-service leave requests,
resignations, flexible working requests, equality monitoring and workplace health requirements** (WPM-T205–T214,
WPM-T216). **All six requested capabilities exist at the API level, and the screen (`/me/details`, WPM-T215, built 2026-10-21) shows them**; the tasks are in [tasks.md](tasks.md) Phase 21. Generic by design: any legal right a deployer must honour (for example a
statutory right to request flexible working, a notice period, an occupational-health duty) is a
**configuration they own**, never hard-coded, and the examples below are examples.

> ⚠️ **Two of these cut across earlier design decisions and are bounded on purpose.** Equality
> monitoring stores protected characteristics, and workplace immunization records are health data. Until
> now WPM held neither (its principle is "what must not be stored gets no column", WPM-D17, D24, D25, and
> `regulatory.md`: employment facts, not demographics). They are built only as the **bounded exceptions**
> WPM-D74 and WPM-D75, **off by default**, and a deployer switches each on only by recording the lawful
> basis they rely on. Both are special-category data under UK and EU data protection law (Article 9) and
> need the deployer's own impact assessment first. Nothing here is legal advice.

## The surface: `/api/me`

Everything a worker does about themself lives under `/api/me/...`, so the person is the caller's own
`sub` and never a path parameter someone could change. The blanket policy lets only HR, service and
administrator callers write; a self-service write is therefore an **explicit allow-list** of routes that
the guard lets through and whose handler checks that the record is the caller's own (WPM-D76). All other
writes are unchanged.

## WPM-R124 — Self-service updates

A worker updates, without HR: **home address**, **telephone numbers**, **personal e-mail** and their
**emergency contacts** (which exist today but are written by HR).

- Contact details are in their own table, not on the worker row that many endpoints return. A worker
  reads and changes their own; HR and payroll read them (need-to-know, `rules/access.rs`: self and
  privileged only); a manager does not.
- A change is audited **without the values**; the previous value is not kept (minimisation). A change of
  address tells payroll *that* it changed, not what it is.
- Exported with the worker and erased with them. Validation is by shape (length, a telephone number's
  characters), never by lookup. No country's shape is assumed (WPM-T382): a postcode is any text of up to 20 characters with no
  control character; a telephone number's 5 to 15 digits may be typed in ASCII, full-width or any Unicode decimal digit set the rule
  lists (Arabic-Indic, Devanagari, Bengali, Thai and others), for contact details and emergency contacts alike. Values are stored as
  typed (trimmed); how an address is ordered and how a number is stored are WPM-D152 (confirmed 2026-10-31). Beside the structured
  fields, an address may be one free-text block (`address_text`, up to 500 characters on up to 10 lines) in the person's own order,
  which the UI offers for a country its address table lacks. A telephone number is kept as typed and, derived beside it, as
  ASCII digits (search and export) and as E.164 where it can be derived without guessing (`rules::phone`): HR finds a
  worker by number over those forms, never the typed text. The country is an ISO 3166-1 alpha-2 code, or one the worker's
  organization added as a national jurisdiction code (such as `XK`); any other is refused.

## WPM-R125 — Equality and diversity monitoring (bounded, off by default)

Voluntary, self-declared protected characteristics (for example ethnic origin, religion or belief,
sexual orientation, disability status, sex, age band) so an employer can monitor the equality of its
workforce and the quality of that data (WPM-D74).

- **Off until a deployer enables it and records the lawful basis** (`WORKFORCE_PLANNING_MANAGEMENT_EQUALITY_MONITORING_BASIS`). The
  categories and their allowed values are the deployer's configuration; every category always offers
  **prefer not to say**, and a worker can change or withdraw a declaration at any time.
- Held in its own table, readable and writable **by the worker only**. **No one else reads an individual's
  declaration**: not the manager, not HR, not payroll.
- The only output is an **aggregate** (per department and category), with small groups withheld below a
  floor the deployer sets (default 10), together with whatever else it takes for a withheld count not to follow from the
  number who answered (every offered value is listed, at zero where nobody chose it), and a **completeness** figure (how many have declared) that
  names no value. That feeds the adverse-impact check of the equality impact assessment
  ([equality-impact/template.md](equality-impact/template.md), WPM-R100) as a grouping the deployer
  chooses.
- **Never an input to any score, ranking, selection or decision about a person.** A test fails if any
  registered score reads these columns (the guard of WPM-T169, extended).
- Exported with the worker, erased with them, not in the retention sweep, in the DPIA and the record of
  processing as special-category data.

## WPM-R126 — Flexible working requests

A worker asks for a different working arrangement; a person decides.

- A request names the kind (hours, times, days, place of work, job share, compressed hours, other), a
  proposed start, what the worker thinks the effect on the team is and how it might be managed. The
  manager decides, within a **decide-by date the software computes** from a configurable period (the
  default and the number of requests allowed in a year are the deployer's: a statutory regime may fix
  both), to **approve**, **approve with changes** (a counter-proposal the worker accepts or refuses),
  or **refuse** with a reason from a closed list the deployer configures plus a note. A refusal can be
  **appealed** once. Overdue requests are flagged to the manager and HR.
- An approved arrangement may carry a **trial period**. Approving a change of hours produces a
  **proposal** for HR to apply to the worker's `fte_percent`; the software **never changes a contract
  by itself** (WPM-D77). It also feeds the delivery-capacity view as a suggestion.
- The request, its decision and its reasons are the worker's and their manager's and HR's; the audit
  names the event, not the text.

**Proposed (WPM-R202, WPM-D133):** a deputy may decide a flexible working request only when the manager they deputise for has
granted it, or HR has while that manager is unavailable; the default is no ([succession-deputies-and-acting-up.md](succession-deputies-and-acting-up.md)).

## WPM-R127 — Resignations

A worker logs their intent to resign; a person accepts it.

- `POST /api/me/resignation` (built) records the date, the **proposed last day** and an optional reason from a
  closed list (never required; free text is not asked for). The earliest last day is computed from the
  notice rule the deployer configures. The worker can **withdraw** before it is accepted.
- The manager and HR are told *that* it was logged, not the reason. HR **accepts** it, sets the agreed last
  day and, in one transaction, opens the leaver process (the joiner and leaver movements that exist) and
  sets the engagement end. The software **never terminates anyone** (WPM-D77); a withdrawal after
  acceptance is a conversation, not a button.
- Reasons feed an aggregate only (by department, with the small-group floor), and are not in any score.

## WPM-R128 — Workplace health requirements (bounded, off by default)

Records of the **corporate requirements** a role or area sets, such as required immunizations (WPM-D75).

- A deployer defines requirements (a name and the roles or areas that need them) and a re-check period.
  For each worker the record is: the requirement, a **status** (`up_to_date`, `due`, `overdue`,
  `exempt_recorded`, `declined`), the date it was recorded and the next due date. **No clinical detail**:
  no diagnosis, no product or batch, no reason for an exemption (an exemption is *recorded as exempt* by
  occupational health, and the reason stays in their system). The record is written by an
  **occupational-health role**; the worker reads their own.
- A manager sees only **cleared** or **not cleared** for a requirement their area has, never the status
  detail, and only for their reports. HR sees the same. Occupational health sees the detail.
- Reminders go to the worker (a configurable number of calendar days ahead). Aggregates give compliance
  by area with the small-group floor.
- Off until enabled with a recorded lawful basis (`WORKFORCE_PLANNING_MANAGEMENT_HEALTH_REQUIREMENTS_BASIS`). Exported with the
  worker and erased with them. A health requirement is never an input to any score.

## WPM-R129 — My time-off

A single read-only view, `GET /api/me/time-off`, built on the leave data that exists:

- per leave kind and year: the **allowance**, days **taken**, days **booked** (approved, in the future),
  days **requested** and awaiting a decision, and days **remaining**, all in calendar days or business
  days as the deployer's rule says (each figure states which);
- **history** by year: the absences taken, as kind, dates and length. **Sick leave shows dates and days
  only, never a reason** (WPM-D73); and it is the worker's own, so it does not go to the manager from here;
- the worker's open and past requests with their status, and a way to request or cancel (existing routes).

No derived "absence score" or trigger point is computed: that would be a score about a person and needs an
equality impact assessment first (WPM-R99).

## WPM-R130 — The `/api/me` surface and its guard

The allow-list of self-service write routes (WPM-D76), the rule that the handler resolves the person from
the verified token, a test that lists every write route a plain signed-in caller can reach and fails when a
new one appears, and a screen, **My details**, in the interface for R124–R129.

## WPM-R318 — What a person keeps about their own work

A person changes these about themselves without HR, each by a route of its own under `/api/me` (WPM-D264, WPM-T760, WPM-T761, WPM-T783):

| What | Routes under `/api/me` |
| --- | --- |
| A declared skill | `PUT /skills` |
| Current role in a framework, and its skills | `PUT` and `DELETE /framework-roles/{framework}`, `PUT …/skills` |
| Career history | `POST /framework-roles/{framework}/past`, `POST /skill-history/past` |
| Aspirations | `POST /aspirations`, `PUT` and `DELETE /aspirations/{pid}` |
| Who covers for them | `POST /backups`, `PUT` and `DELETE /backups/{pid}` |
| Groups | `POST` and `DELETE /groups/{pid}/membership` |
| Qualifications | `GET` and `POST /qualifications`, `DELETE /qualifications/{pid}` |
| Rota swaps | `POST /rotas/{pid}/swap-requests`, `POST /swap-requests/{pid}/accept`, `…/decline` and `…/cancel` |
| A wellbeing prompt's answer | `POST /wellbeing-acknowledgements` |
| A pulse survey's answer | `POST /pulse-surveys/{pid}/responses` |
| A 360 answer, as a nominated rater | `POST /appraisals/{pid}/responses` |
| A request for a reasonable adjustment | `POST /adjustment-requests` |
| Interest in a role or an open requisition | `POST /mobility-interests`, `DELETE /mobility-interests/{pid}` |
| An announcement they have read | `POST /announcements/{pid}/read` |
| Expense claims | `POST /expense-claims`, `POST /expense-claims/{pid}/items`, `DELETE /expense-items/{pid}`, `POST /expense-claims/{pid}/submit`, `…/withdraw` and `…/cancel` |

- The rules are those of HR's route for the same thing, and the code is the same; only who is asking differs. The entry is audited, and
  says it was not made on the person's behalf.
- A row that is not the caller's own is a `404`. In a swap, only the colleague asked may accept or decline, and only the person who
  asked may cancel.
- A person joins a group as a **member**. Naming a lead stays with HR; a lead who joins again stays one.
- A qualification a person adds is **declared**. Only HR marks it verified.
- **A person with several worker records says which one is meant** with `?worker={pid}` (WPM-D269). Without it, the earliest one still
  employed is meant. A record that is not the caller's own is a `404`, as one that does not exist is. A route about one row (a claim, a
  backup, a swap) needs no choice: the row belongs to one of the caller's records, whichever it is.
- **A pulse answer never names the record in the address.** It may name it in the body (`worker_pid`); `?worker=` is refused there with
  `422`. The answer keeps no author by this route either, not even against its idempotency key (WPM-R28, WPM-D20).
- Interest may be shown only in a requisition of the record's own organization, as only those are offered; any other is a `404`.
- Deciding stays where it was: nobody approves, rejects or reimburses a claim, or decides an adjustment, under `/api/me`.
- **A screen offers a control only to someone who may use it.** `GET /api/workers/{pid}/access` says whether the caller may write this
  record (`write`) and may write the organization's records as HR does (`manage`). It is advice for a screen: every write is still
  checked on its own.

## WPM-R326 — The interface does not lose or invent a person's data (built in part)

From the [audit](../docs/audits/2026-12-22.md) of 2026-12-22; T775 to T782 are built. It holds for every screen, not only a person's own.

- A form that replaces a whole record is not offered until that record has been read. (WPM-T775)
- Dismissing a prompt or a dialog sends nothing. (WPM-T776)
- Typed text stays after a reload or a refusal, and a write over a version the writer has not read is refused (WPM-D271). The person is shown
  what the record says now beside their own text, and chooses. Nothing is signed while there is unsaved text. (WPM-T777)
- A reply to a save or removal can clear or replace only the draft it was sent for. Text entered since
  then stays editable and is never marked saved. If a read after a write fails, retry only reads.
  Hide stale entries and decisions, and keep review drafts available without allowing a signature
  until the latest version is known (WPM-T803, contact details, emergency contacts, backups, expenses,
  yearly reviews, time off, and reasonable adjustments). A refused agreement keeps its practical note
  with that request. Confirm a cancellation by leave kind and dates, and a final adjustment decision
  by category, without repeating private words (WPM-R33, WPM-R129).
- One action has one idempotency key until it succeeds. While it is under way a second press sends nothing, and the page says that it is saving when
  that takes more than a moment. This holds for the mobile apps too, which show their own progress. (WPM-T778, WPM-D272)
- A failed read says it failed, in the place of what it would have shown, and hides nothing else. It is never shown as empty, none or zero, and the
  records of the last organization chosen are never left under the name of the next. A secondary read that the service refuses is left out without
  an error: nothing broke. On the worker record a table and its calendar appear only after the
  corresponding read succeeds. A failed leave read must not make the calendar look free (WPM-T779, WPM-T803).
- A number that cannot be read is refused, never dropped or replaced. (WPM-T780)
- A write that cannot be taken back asks first, and names what it is about. One that is easily redone does not. (WPM-T828)

## Decisions

- **WPM-D264 Each thing a person may change about themselves has its own route; the policy is not widened (the owner, 2026-12-19).** A
  rule that let a person write their own worker record would have been one line, and would have let them write their salary, grade and
  manager: the policy sees an action on a record, not the field. The cost is a longer allow-list, which a test holds to the routes that
  exist (WPM-D76).
- **WPM-D269 A person with several records names one in the query, and a pulse answer names it in the body (2026-12-23).** The record could
  have been a path segment (a second copy of every route), or a "current record" kept for the session (state that a second tab changes
  unseen). A query parameter is read in one place for every `/api/me` route, and leaving it out keeps what those routes did before. The
  person is still taken from the token alone: the parameter can choose only among their own records. A pulse answer is the exception
  because an address is written to the logs of whatever stands in front of the service, beside the caller's network address.
- **WPM-D74 Equality monitoring data is the one deliberate exception to "no demographics", and it is
  bounded.** Opt-in per worker and per deployment, self-declared, readable only by the worker,
  aggregate-only with a small-group floor, never an input to a person-level decision. It supersedes the
  reading of WPM-D17's principle that WPM holds no protected characteristic, for self-declared monitoring
  data only.
- **WPM-D75 A workplace health requirement records the status, never the reason.** The record answers
  "is this person cleared for this requirement?" and nothing about their health beyond it. It is the narrow
  exception to the rule that WPM holds no health data, and is off by default.
- **WPM-D76 Self-service writes are an explicit allow-list under `/api/me`.** The policy still gates every
  other write; a new self-service route is added to the list and to its test, or it does not exist.
- **WPM-D77 A request from a worker is decided by a person, and the software computes the dates.** Flexible
  working and resignation never change a contract, an end date or a pay figure by themselves; they produce
  a decision to take and, when it is taken, a proposal or a recorded change. (Compare WPM-D66.)

## What is not specified

The legal duties of a particular jurisdiction (which requests are statutory, the notice a contract needs,
which requirements an occupational-health regime imposes); retention periods for the new tables (the
deployer's schedule, with the defaults reasoned in [governance/retention-schedule.md](governance/retention-schedule.md));
and translation of the new screens (the catalogue rules of WPM-R94 apply).
