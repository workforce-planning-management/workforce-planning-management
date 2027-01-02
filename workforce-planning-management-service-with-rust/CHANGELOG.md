# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Fixed

- Mutation tests run with cargo-nextest, so a mutant that makes a test hang no longer leaves that test running (WPM-T526).
  Install `cargo-nextest` to run `cargo mutants` or `scripts/mutants-diff.sh`.

## [0.5.0] - 2027-01-01

### Security

- A worker's or review's id in an address is read as the handler reads it, however it is written; a segment that is no
  id is 404.
- The workforce-intelligence views, the succession gaps, an application's sittings and payroll reads follow the caller's
  organizations; metrics, insights and gaps take `organization`.
- A write about a person of another organization is answered 404, and the shift list no longer names their assignments.
- The membership list is limited to organizations the reader administers, and a read allowed by a membership role shows
  that role's organizations only.
- An unmasked read of an application's assessment results is audited.
- **Breaking:** the mentorship overview is for privileged callers and their organizations.
- Assessment analytics covers the caller's organizations and withholds a scale's distribution under five people; the
  wellbeing uptake view is scoped and withholds small groups.
- Workforce analysis, planned-versus-actual and concern-route counts withhold more, so that no withheld figure follows
  from the shown ones; public concern-route access returns only active routes.
- **Breaking:** the compliance summary, the equality summary and the organization diff no longer give a withheld count
  back. The diff's current `headcount` and `span` may be null, and `change` may be `withheld`.
- A deleted worker record can still be erased and exported, and the retention sweep erases a worker before removing the
  row.
- Erasure removes messages that name the person and their own applicant record; hiring records the person reference.
- The retention sweep clears what was written about swept applicants, and sweeps applicants with no consent date.
- Nobody may set their own pay or change their own employment status.
- Answers no longer carry internal row ids or deletion marks; the API documentation page loads pinned,
  integrity-checked assets.
- A change after a refused or given-up SCIM push, including deactivating a leaver, is sent.
- **Before upgrading, take a backup.** Migration 169 links earlier messages and applicant records and removes those of
  people already erased, so some old message text is shortened or deleted.

### Changed

- Requisitions with no record of funding are reported as funding unknown; a history that starts part way has no
  total (WPM-T878, WPM-T879).

- **Breaking:** the cost export is the current salary run rate; it refuses a scenario version, gives each budget
  once per cost centre and month, counts people left out, and has no financial code (WPM-T863).

- A refusal for a value outside a closed set names the allowed values and no longer repeats the value sent
  (WPM-T892).

- The scoring, logging, audit-route and post-quantum checks cover more forms (WPM-T893).

### Added

- `POST /api/temporary-covers/{pid}/end` ends or corrects a temporary cover (WPM-T876).

- Workforce planning: a grade per post and pay scales, combined workforce analysis, capacity signals and an
  internal-first check, scenario copies with levers, published versions and their comparison, adoption, a
  financial-planning budget import and cost export, and forecast accuracy (WPM-R254–R266, WPM-T553–T573;
  migrations 139 to 165).

- Daily `link_token_purge` scheduled task removing expired `link_tokens` hashes (threat model T32,
  WPM-T858).

- Concern-route directory and owner-entered quarterly counts (`concern_routes`,
  `concern_route_quarterly_counts`, migration 160; `GET`/`POST /api/concern-routes`,
  `PUT /api/concern-routes/{pid}/quarterly-counts/{quarter}`) with small-group floor suppression
  and `unknown` for unentered quarters; holds no concerns (WPM-R298, WPM-D232, WPM-T658).

- Temporary cover tracking on positions (`position_temporary_covers`, migration 159) with three
  distinct categories (`acting_up`, `secondment`, `interim`), whole-length renewal totals, end plans,
  `POST`/`GET /api/positions/{pid}/temporary-covers`, and `GET /api/positions/temporary-cover-summary`
  (WPM-R291, WPM-D131, WPM-T651).

- Append-only requisition status history (`requisition_status_moves`, migration 158), optional
  `proposed`/`funded`/`evaluating` stages (`WORKFORCE_PLANNING_MANAGEMENT_REQUISITION_OPTIONAL_STAGES`,
  off by default), `accepted` stage, `GET /api/requisitions/{pid}/history`, and
  `GET /api/requisitions/pipeline-metrics?organization=` (WPM-R292, WPM-R1, WPM-D234, WPM-D235, WPM-T650).

- Three-outcome delivery classification (`accepted`, `rejected`, `deferred` → `given_up`) for
  webhooks and SCIM, `?status=` filtering on `GET /api/webhook-subscriptions/{pid}/deliveries`,
  and audited idempotent batch replay via `POST /api/webhook-subscriptions/{pid}/deliveries/replay`
  carrying `X-WPM-Replay` while keeping the original `event_id` (migration 157; WPM-R249, WPM-R250,
  WPM-D197, WPM-D198, WPM-T516, WPM-T517).

- Domain tests follow a part-time worker through conversion and compare overdue
  decisions on the worker record with the contingent workforce list (WPM-T727).

- PostgreSQL request tests check rota gaps and cancellation when sickness approval overlaps a
  shift assignment, on either side of the availability check (WPM-T711).

### Fixed

- A payroll run and the overtime check keep the overtime premium of somebody who has left or moved since the period
  (WPM-D310, WPM-T910).

- Returning somebody to active closes their earlier leaver record; a hire ended before starting is not paid for the
  month; a leaver recorded late is counted in the headcount history (WPM-T910).

- Pay of exactly the monthly minimum is no longer reported as below it (WPM-T910).

- Ending employment no longer deadlocks with an edit to the same post or enrolment; an engagement reminder nobody can
  receive is tried again (WPM-T910).

- The child rows of shifts and reviews are indexed (migration 170); the retention sweep covers the soft-deleting
  tables it missed; a US New Year's Day observed on 31 December is in that year's calendar (WPM-T910).

- With the public concern directory setting on, active routes can be read without signing in (WPM-T875).

- Overtime worked before leaving keeps its premium when the seat has been released, and a withdrawn notice no
  longer dates a later ending, for notices withdrawn from now on (WPM-T877).

- Temporary cover days include the planned end day and count overlapping days once (WPM-T876).

- Requisitions already in an optional stage can move on after the stages are turned off; seeded requisitions have a
  history row (WPM-T879).

- A webhook replay to a subscription that is off is refused; the bargaining information pack counts evaluating and
  accepted requisitions as open posts (WPM-T878).

- The webhook flow check expects the current status words; the SCIM flow check covers a refused token (WPM-T878).

- Two settings are documented, and an unreadable value of either stops the start (WPM-T878).

- Scenario versions share a unit's supply between its demand lines, take a shortage once, measure FTE demand
  against FTE, and keep unknown supply unknown (WPM-T859).

- Levers that cannot act are listed as not applied; a budget amount in another currency is refused (WPM-T860).

- Published scenario versions cannot be changed, including by a concurrent save (migration 166); adoption
  re-checks status; copies keep the target organization; unreadable levers are an error (WPM-T861).

- Forecast accuracy compares only what came after publication, and says it measures the baseline (WPM-T862).

- A budget import refuses a figure older than the one in force and records replaced figures (WPM-T864).

- Workforce analysis names its cost currency and is unknown across more than one; vacancy is unknown where a post
  cannot be placed or the date is not today; post-grade cost needs a recorded pay point; leavers are not counted on
  their first day out; payroll may run it (WPM-T866).

- The slack threshold is an organization setting recorded with each internal-first decision (migration 167); slack
  keeps critical floors and needs a claim that month; suggestions skip people already counted; internal-first
  matches by role, counts a person once and says when it cannot tell; floor conflicts can be unknown (WPM-T868).

- A pool's reservation cannot drop below its service slices; demand references are trimmed; typed actuals name a
  demand source, corrections are audited, and only the service records `ppm` (WPM-T869, WPM-T870).

- Adverse-impact answers are not kept for an Idempotency-Key (WPM-T870).

- Erasing a worker still linked to a post in an older record now starts the vacancy and closes the
  tenure together. Replaying a restore uses the original erasure date and keeps freeze reviews (WPM-T649).

- The load generator uses the seeded worker and real request bodies for five writes, including
  in mixed runs. Ramp-up increases the shared rate gradually. The CLI documents local workers
  and stress warnings and drops the unused `--prometheus` and `--check-memory` options (WPM-T749).

- Redis password and TLS tests require real fixtures. CI runs them separately and starts a fresh
  process for each trust store so cached roots cannot mask a refusal (WPM-T852).

- Overlapping rota and policy reminder jobs now send and count each reminder once. Migration 156
  keeps existing copies and their read states. Pause the scheduler during the upgrade (WPM-T851).

## [0.4.2] - 2026-12-27

### Fixed

- Scheduler history now uses the same database settings as tasks, including mounted credentials.
  Listing jobs works without database settings. An unreadable mount gives a startup error (WPM-T838).

- Each webhook run claims at most 200 deliveries, with up to 50 per subscriber and 16 concurrent sends.
  A delayed subscription read or DNS lookup cannot start a late HTTP request (WPM-T837).

- Parallel database tests isolate both service and schema changes in the test clone and report cleanup failures.
  The role drill uses separate login roles for each run with the same grants as the deployment (WPM-T844, WPM-T845).

### Changed

- Updated `axa` to 0.31.1, `axa-test` to 0.22.1, `async-trait` to 0.1.95, `curve25519-dalek` to 4.1.4 and `redis` to 1.8.6 (WPM-T846).

- Refreshed `Cargo.lock` (`rusty_paseto 0.10.2`, resolving `RUSTSEC-2026-0714`, removed from `deny.toml`), updated
  `tests/keycloak.rs` to `quay.io/keycloak/keycloak:26.8.4`, and fixed two `rustdoc` intra-doc links in
  `workforce-planning-management-domain` (`dates.rs` and `statutory_overtime.rs`) (WPM-T835).

## [0.4.1] - 2026-12-26

### Added

- **Fail-closed `<SETTING>_FILE` secret mounts** (WPM-R332, WPM-D279, WPM-T834): `REDIS_URL_FILE`,
  `WORKFORCE_PLANNING_MANAGEMENT_PASETO_KEYS_FILE`, `WORKFORCE_PLANNING_MANAGEMENT_CURSOR_KEY_FILE`,
  `WORKFORCE_PLANNING_MANAGEMENT_CREDENTIAL_SIGNING_KEY_FILE`, `WORKFORCE_PLANNING_MANAGEMENT_SCIM_TOKEN_FILE`, and
  `WORKFORCE_PLANNING_MANAGEMENT_WEBHOOK_SECRET_<NAME>_FILE`, validated at boot alongside `DB_URL_FILE`.
- **Static MUSL `FROM scratch` Containerfile with `cargo-auditable`** (WPM-R331, WPM-D278, WPM-T834): embeds
  `.dep-v0` dependency metadata, verifies zero `INTERP`/`NEEDED`, ships CA certificates, IANA time-zone data,
  `/app/config`, and `/app/os-data-packages.tsv` under numeric `USER 10001:10001`.
- Renamed `postgres-check/Dockerfile` to `postgres-check/Containerfile` (non-root `USER 999:999`), hardened
  `compose.test.yaml`, and digest-pinned `quay.io/keycloak/keycloak` in `tests/keycloak.rs`.

### Changed

- Upgraded `axa` `0.27.0` to `0.31.0` and `axa-test` `0.18.0` to `0.22.0` (with `axa-postgres-sqlx 0.2.5`,
  `axa-cursor-pagination 0.1.7`, `axa-request-rate-limit 0.3.9`, and `axa-environment 0.2.2`), skipping the
  seven-calendar-day cooldown at owner request, and raised `rust-version` from `1.98` to `1.99` (`entity-ref` and
  `workforce-planning-management-domain` remain `1.98`). Also updated `croner 5.1.2`, `tokio 1.55.0`, `jiff 1.1.1`,
  and `uuid 1.30.0`.

## [0.4.0] - 2026-12-25

### Breaking changes

- **Approval requires the revision read with the payslips** (WPM-T830). Pass the `Payroll-Revision` header value as
  `?revision=` on approval and on the new paged exceptions read. Reopen and recalculate legacy pending runs. A large
  calculation returns null for both exception lists. Capped employer costs with mixed currencies are unresolved.

### Changed

- **A place with a daily and a weekly overtime band states whether daily overtime counts towards the week** (WPM-D276, WPM-T826): the new jurisdiction setting `overtime.daily_counts_towards_weekly`.
  It was always counted, which can pay more than the law of the place asks. *Upgrade:* where both kinds of band are set, state this setting before the next payroll run: until then the calculation is refused (`422`), naming the place.
- **Ending employment has a last day and settles what is open** (WPM-R323, WPM-T768). `POST /api/workers/{pid}/status` with `terminated` or `retired` takes an optional `last_day`; without
  it, the leaver record's is used, else the worker is out of work from today as before. In the same transaction the shifts that start after it are cancelled, open benefit
  enrolments end on it and the posts held are released, each audited. *Upgrade:* a leaver whose recorded last day is still to come can no longer be ended without stating a `last_day`
  (`422`), and a shift, an enrolment or a post is refused for somebody who has left.
- **Lists show every organization to a token that may open each record in any** (WPM-T819). With sign-in on, a token whose attributes carry `hr`, `payroll`, `svc` or
  `access=admin` was shown only the organizations it is a member of, so with no membership a list was empty although each record could be opened. Workers, the directory, the
  org chart, vacancies, applicants, succession, training, skills, ergonomics, working time, health clearance and the headcount history now follow the single record.
  *Upgrade:* give these attributes only to people who may see every organization; use an `hr_admin` or `payroll_admin` membership for the rest, who see what they saw.

### Fixed

- A scheduled turn due while the last successes load runs once (WPM-T831).
- The domain rules require matcher 0.3.2 for the name comparison and phone extension fixes (WPM-T831, WPM-T717).
- **A monthly minimum wage is compared by the month** (WPM-D267, WPM-T773). The floor followed the number of calendar days, so pay of exactly the monthly minimum was `below`
  in a month of 31, and pay 7.5% under it was `ok` in February. A check of an old run may now answer differently; hourly floors are unchanged.

## [0.3.0] - 2026-12-25

A minor version, because some requests must now carry more and some answers changed: read every line marked *Upgrade*.

### Security

- **Four reads were too wide for a colleague or an employee of another organization** (WPM-T804). With sign-in on and the pid known:
  `GET /api/appraisals/{pid}/report` gave any colleague the scores others had given somebody (and the comments, under a policy without a mask), and
  `GET /api/assessments/{pid}` that somebody sat a test, when, and the notes on it. Both are now read by the person and by HR, and the report by the line managers.
  `GET /api/workers/{pid}/aspirations` and `/downline-aspirations` answered across organizations, with names, job titles and what was shared with "everyone"; they
  answer `404` outside the caller's organizations.

### Changed

- **Payroll, salary lists and the audit chain at size** (WPM-T789). A payroll run reads and writes a thousand people at a time: 20,000 people took 2.9 s where they
  took 80.1 s, with the same payslips. Reads that name many people record their audit entries in one statement, a list of expense claims reads its items once, and the
  audit chain is checked in ranges. *Upgrade:* migration `20261224000153` adds two indexes; writes to `benefit_enrollments` and `workers` wait while they are built.
- **The time-off answer has a schema** (WPM-T794, WPM-D275). `GET /api/me/time-off` is described member by member in the OpenAPI document. The answer itself is unchanged, and
  a test holds it to the file both mobile apps read.
- **A start that migrates runs its migrations without the limits on a request's statements** (WPM-T791), as `db migrate` always has.

- **A yearly review and a goal are changed, signed and agreed by revision** (WPM-D271, WPM-T777). `GET /api/me/padrs/{pid}` answers a `revision` and a `sign_revision`, and
  every goal a `revision`. *Upgrade:* `PUT /api/me/padrs/{pid}`, `PUT /api/me/goals/{pid}` and `POST /api/me/goals/{pid}/agree` need `revision` in the body, and
  `POST /api/me/padrs/{pid}/sign` needs `sign_revision`. Another revision is refused `409`, so nobody replaces, signs or agrees words they have not read.
- **Candidates, expiring training and succession plans are paged** (WPM-R306, WPM-T785): 500 rows at most, with `Link: rel="next"` while more follow. They are filtered
  before they are cut, so a page is no longer short, or empty, because of rows the caller may not see. *Upgrade:* a client that read up to 1,000
  candidates in one call must follow the link.
- List rows no longer carry the internal `id` or `deleted_at` (WPM-T252, WPM-T785); use `pid`. The audit log keeps its `id`.
- **The org chart leaves out people who have left**, and its size does not count them. A person whose manager is not in the chart is a root, where they and everyone
  under them used to be missing (WPM-T785).
- **Leave requests no longer overlap** (WPM-R325, WPM-T770). A request that shares a day with the same person's requested or approved leave is refused with `422`, whatever
  the kinds: cancel approved holiday before recording sick leave for the same days. Overlapping requests made earlier stay, but only one can be approved.
- **A shift is handed over only to someone who can work it**: the double-booking and leave checks apply, and a bulk handover lists the shifts it could not move.
- **Hiring obeys the requisition and the worker rules** (WPM-R324, WPM-T769). A hire is refused (`422`) when the requisition is not open, interviewing or at offer, or
  when its headcount is used, and when the FTE is not from 1 to 100, the salary is negative or has no currency. A candidate has one live application for a
  requisition. Changing a worker follows the same rules: a first salary needs its currency, and a job title cannot be blank. *Upgrade:* migration 000151 puts
  the figures' rules in the database; rows already outside them are marked `figures_before_rules` and stay writable (the migration has the query that lists them).
- A performance review's goals and feedback are refused (`422`) once the review is shared (WPM-T771).

### Fixed

- **A stalled request no longer repeats a change its retry already made** (WPM-T829). A request that waits so long that a retry takes over its `Idempotency-Key` is rolled back and
  answers `409`. Before, only opening a payroll run was protected, and both changes were kept. A request without a key is not covered, as before.
- **A person reads the lists that are theirs** (WPM-T827). With sign-in on, `GET /api/workers/{pid}/policies`, `/qualifications`, `/assignments`, `/equipment` and
  `/mandatory-learning` refused the person themself, so "My mandatory learning" never loaded. A colleague and the line manager are still refused.
- **A misspelt setting or value is refused, not taken for something else** (WPM-T823). An event transport that is neither `memory` nor `outbox` stops the start: it used
  to select the one that loses events at a restart. Overtime bands that cannot be read are refused when they are recorded. *Upgrade:* check
  `WORKFORCE_PLANNING_MANAGEMENT_EVENT_TRANSPORT` before you update.
- **Names and dates** (WPM-T823). A deleted skill or wellbeing entitlement gives its name back (migration `20261224000154`). A department or job title in a health
  requirement, continuing-development target, policy, wellbeing rule or announcement matches whatever its spaces and case, accented letters included. A new employee
  has a policy's days from their first day, not from before they were hired. A joint pay assessment or remedy dated in the future is refused, a renamed pay category
  keeps its assessment records, and a resignation can be logged only for a last day that can be accepted.
- **Records changed or left meanwhile** (WPM-T823). A joiner or leaver record that was closed meanwhile is not closed again and takes no more items. A frozen post keeps its
  review date when its holder leaves. An FTE that would take a worker's assignments over 100% is refused. An open conversion plan is listed also for a
  worker with no contract end. A coverage reminder with nobody to go to is sent once somebody has the `hr_admin` role.
- **A wellbeing entitlement's `info_url` is an `https://` address** (WPM-T824). *Upgrade:* one without it is refused with `422` when the entitlement is next saved.
- **Plans and cover say what is not known** (WPM-T821). `GET /api/workforce-plans/{pid}/cost` uses the forecast's projection, contract end dates included, and its
  `affordability.within_budget` and `remaining_minor` are `null` when a group could not be costed and the rest is within the budget. *Upgrade:* a client must accept
  `null` there. A time or resources tolerance is `unknown` when a line that could be in breach is not known. An on-call swap taken by somebody who is away leaves the
  day uncovered. Training completion for a past date leaves out enrolments made after it.
- **Merging two skills takes everything along** (WPM-T821): skill pools, courses, mappings, the skill history, aspirations, goals and continuing-development entries.
  `GET /api/skills/{pid}/usage` gains `in_pools`, `in_courses` and `in_personal_records`, and a skill any of them uses cannot be deleted.
- **Two people changing one plan, escalation, engagement, conversion plan or allocation at once** (WPM-T821): the second is refused (`409`, or `422` where the state no longer
  allows it) instead of writing over the first.
- **`early_warning_sweep`** sweeps organizations that have only cutovers, goes on past one that fails, and then fails, naming it (WPM-T821).
- **Employment and learning records** (WPM-T820). `POST /api/workers/{pid}/status` takes `offboarding` back to `active`; correcting an assignment that another has followed
  leaves the person's current record alone; an older learning-system event changes nothing; a first SCIM run makes no account for somebody who has left. A manager reads
  their team's qualifications, and a person their own engagement and their own aspirations in `training-plan` and `skill-gaps`.
- **A subject-access export has everything that hangs off a person's records** (WPM-R30, WPM-T784): the goals and feedback of their reviews, the feedback they wrote for
  colleagues, development plan items, assessment results, mentorship sessions, ergonomic items and injury reports. It named none of these as missing. Succession
  planning, and what the person recorded about others in their job, are now named as left out. The person's own copy also withholds the goals and feedback of a
  review not shared yet, and a masked caller gets the scale and band of an assessment only.
- An erasure also scrubs the focus of the person's mentorships, and clears the leaving risk and expected vacancy on a succession plan for the role they held (WPM-T784).
- Decisions on flexible working, resignations, individual goals and positions are made on the record as it is at that moment, so two at once cannot both succeed, and the yearly
  limit on flexible working requests holds (WPM-R304, WPM-T771). The answer to a flexible working request and its notification are saved together.
- **The start check and the what-if give one answer for one case** (WPM-D141, WPM-T774). A linked pool whose peer has sent no demand is `unknown` in the start check
  (outcome `unknown_demand`, no available figure), where it said "fits"; the what-if no longer offers a start that puts part of the programme past
  the horizon, nor gives back more than the programme holds. A finished programme no longer counts against the work-in-progress limit.
- **A payroll run says which benefits it did not deduct** (WPM-T772): a cost in another currency than the pay was left out without a word, and is now in the calculation's
  `benefits_not_deducted`. A run's payslips stay readable after a worker in it is deleted (they answered `404`), and are read in one query. The overtime
  check no longer reads a missing salary as 0.
- **`/metrics.prom` counts the workforce** (WPM-T786): `workers_active`, `requisitions_open` and `leave_pending` were always 0. They are counted at each scrape and
  left out when the database does not answer; `requisitions_open` includes interviewing and offer. `worker_hired_total` counts workers created directly too.
- **One slow webhook subscriber no longer holds up the others** (WPM-T788). Each is sent to at the same time, at most 50 deliveries in a run; after one that must be
  retried, the rest of that subscriber's wait for the next run and are not counted as tried. A signature carries the time of its own send. The log is now kept
  for 30 calendar days once delivered and 90 once given up, by the new daily task `webhook_log_purge`. *Upgrade:* schedule that task if you do not use the service's
  scheduler; its first run deletes the older rows.
- **Provisioning creates a user the identity provider has lost** (WPM-T788), where it answered `404` at every try. Nobody who has left is created again.
- **The scheduler stops cleanly and makes up a missed run** (WPM-T790). On SIGTERM it starts nothing new and waits for the running jobs. At start it runs, once, each job
  that was due since its last success, which migration 000152 keeps. `/metrics.prom` has `scheduled_job_last_success_timestamp_seconds` for each job.
- **An upstream error is no longer taken as a name** (WPM-T787), such as "Not Found", and names and birth dates looked up from other services are forgotten after 15
  minutes, where they were kept until the service restarted.
- A person with several records can query a payslip, state a plan's benefit and withdraw a course request for any of them (WPM-D269, WPM-T817).

## [0.2.4] - 2026-12-23

### Security

- **An erasure removes the person's events** (WPM-R30, WPM-D22). With the `outbox` event transport the service keeps the events it published, and an
  erasure left the ones that name the worker. It now deletes them, scrubs the employee number from the events about their time, leave,
  shifts and development plans, and does the same to the events held in memory. *Upgrade:* **migration 000150 does the same for everyone
  already erased**, and it cannot be undone. Subscribers that read an event earlier keep their copy, and so do backups taken before the upgrade.

### Added — what an employee does for themselves (WPM-R318, WPM-D269, WPM-T761, WPM-T783)

- **An employee can answer, ask and claim for themselves under the reference policy**, which lets only HR use the older routes. New under
  `/api/me`: pulse, 360 and wellbeing answers, adjustment requests, mobility interests, marking an announcement read, and an expense
  claim from its first draft to submitting, withdrawing or cancelling it. HR's routes are unchanged.
- **A person with several worker records says which one is meant**: `?worker={pid}` on any `/api/me` route. Without it, the earliest one still
  employed, as before. The exception is a pulse answer, which takes `worker_pid` in its body so that no address log can name who answered.
- `GET /api/workers/{pid}/access` says what the caller may do with a record, so that a screen offers only controls that will work.

### Changed

- `axa` 0.27.0 with `axa-test` 0.18.0 (WPM-T815). No code changes.

### Fixed

- A person can read which announcements they have read (`GET /api/workers/{pid}/announcement-reads`); the reference policy refused it.
- A person with several records can change a backup, aspiration, qualification or swap of any of them, not only of the default one.

## [0.2.3] - 2026-12-23

### Security

- **A review says nothing to its subject until it is shared** (WPM-R10). `GET /api/reviews/{pid}` gives the rating, text, goals and feedback of an
  unshared review only to its reviewer and HR; anyone else who may open it gets the status and `"withheld": true`. The answers to an edit
  and a status change follow the same rule. Payroll no longer reads an unshared review. A person's own subject-access export withholds the
  same and says so; HR's export has it in full.
- **A pulse response leaves nothing that leads to its author** (WPM-R28, WPM-D20). Its `Idempotency-Key` is held under no caller and without a
  fingerprint of the body, the response keeps the day and not the moment, and the audit entry names the survey.
  *Upgrade:* migration 000148 deletes the stored keys of earlier submissions and reduces stored times to the day. **Backups and
  dumps taken before the upgrade still hold both**; a key row lived for one calendar day, so each holds at most the day before it.
- **An erasure removes what is about the person only** (WPM-R30, WPM-D22): reviews with their goals and feedback, development plans, declared
  skills, training and path enrolments, programme placements, pipeline memberships and assessments. The employee number is scrubbed
  with the name, feedback they gave a colleague loses its words and author, and a membership recorded without a worker goes unless they have
  another live record in the organization. *Upgrade:* **migration 000149 deletes the same for everyone already erased**, and it cannot be undone.
  It cannot find a membership recorded by person alone for them, because the reference is gone: check `organization_memberships` by hand.
- **Many leave decisions, or manager changes by a caller scoped to one organization, no longer stall the service** (WPM-R304). A transaction
  needs one database connection; a test reads the source for any that would wait for a second.

### Changed — `axa` 0.26.1, `authentication-verifier` 0.10.0 (WPM-T797, 2026-12-23)

- `axa` 0.25.0 to 0.26.1 with `axa-test` 0.17.1; `authentication-verifier` 0.9.4 to 0.10.0, whose key-set fetch now offers the post-quantum hybrid
  first; `testcontainers` 0.29.2 (tests only). No code changed. RUSTSEC-2026-0714 (`rusty_paseto` 0.10.1) does not affect the service
  and is excepted in `deny.toml` until 0.10.2 is seven calendar days old (WPM-T812).

### Fixed — payroll, upgrades and headcount history, from the audit of 2026-12-22

- **Overtime pays the same hourly rate at every FTE** (WPM-R320, WPM-D266, WPM-T765). The rate was scaled by FTE, so a 50% worker was paid half of it,
  in contractual overtime and in the statutory premium. Payslips already calculated are not changed.
- **A person working their notice is paid** (WPM-R321, WPM-T766): `offboarding` with no termination date counts as employed.
  `POST /api/payroll-runs/{pid}/calculate` answers with `left_off`: each worker employed in the month who has no payslip, with a reason code.
- **An organization has one live payroll run for a month** (WPM-R322, WPM-T767). A second is refused with `422` naming the first.
  *Upgrade:* migration 000147 deletes nothing. Where several runs share a month, the one that got furthest keeps it; the others are marked
  `repeats_month` and cannot be calculated, approved or paid.
- **A database migrated by v0.1.4 can be upgraded** (WPM-T808). Five of its migrations were reworded afterwards, and the migrator refused it. Exactly
  those earlier checksums are now accepted. Migration 000146 moves stored webhook secret names to the current prefix.
- **Headcount snapshots count leavers** (WPM-T809). With no `as_of`, `snapshot_headcount` records yesterday; recording today early in the
  morning missed everyone who left later that day. History already recorded is not corrected, so attrition worked out from it stays too low.

## [0.2.2] - 2026-12-20

### Added — credential signature agility and two-key rotation (WPM-T699, 2026-12-20)

- Refactored `controllers/credentials.rs` issuer loading onto `SigningKeyMaterial` and `VerifyingKeyMaterial`, supporting optional `WORKFORCE_PLANNING_MANAGEMENT_CREDENTIAL_SIGNING_ALGORITHM`, `_SIGNING_KEY_ID`, `_PREVIOUS_PUBLIC_KEY`, `_PREVIOUS_KEY_ID`, and `_PREVIOUS_ALGORITHM` (refusing invalid algorithms, half-configured rotation, and colliding `kid`s with `422`), and publishing `"alg"` and `"jwks"` on `GET /api/credentials/issuer` while preserving `"kid"` and `"jwk"`.
- Updated dependencies (`workforce-planning-management-matcher 0.3.0`, `jiff 1.1.1`, `aws-lc-rs 1.20.0`, `croner 5.1.0`, `redis 1.8.5`, `rustls 0.23.49`, `sha2 0.11.3`, `tokio 1.54.2`, and `tests/load` `metrics 0.25.1` / `metrics-exporter-prometheus 0.19.0`) and added `overflow-checks = true` under `[profile.release]` in `tests/load/Cargo.toml`.

### Added — reads of more high-tier records are audited (WPM-T758, 2026-12-18)

- `emergency_contacts_read`, `expense_claims_read`, `expense_claim_list_read`, `job_level_read`, `pay_position_read` and `position_holders_read`:
  who read whose, and a count where it helps; never the content. A person's read of their own writes nothing.

### Added — own-record routes under `/api/me` (WPM-R318, WPM-D264, WPM-T760, 2026-12-19)

- A person declares skills, sets and clears their framework role, records past roles and skills, keeps aspirations and backups, joins and
  leaves groups, adds and removes qualifications, and asks for and answers rota swaps, each by a route under `/api/me`. HR's routes and the
  reference policy are unchanged.

### Fixed — a person can read their own job level and pay position (WPM-T759, 2026-12-18)

- `GET /api/workers/{pid}/job-level` and `…/pay-position` refused the person themselves under the reference policy. They now answer, and
  carry `may_change`: whether the caller may set or clear the record.

### Fixed — found by the checks on the 2026-12-11 work (WPM-T755, 2026-12-18)

- An emergency contact's name and relationship are limited to 200 characters, as the message says; the limit had counted bytes, so a
  name in many scripts was refused far earlier.
- SCIM provisioning does not follow a redirect: an answer that points elsewhere counts as a failed push.
- `scripts/restore.sh` refuses a production restore with no `WORKFORCE_PLANNING_MANAGEMENT_DEPLOYMENT_ID` before the import; the erasure
  replay would otherwise have failed after it, since the service does not start unnamed in production.
### Changed — a withheld payslip amount is `null`, never zero (WPM-T723, WPM-D260, 2026-12-10)

- **Breaking for a client that reads a masked payslip.** `GET /api/payroll-runs/{pid}/payslips` and `GET /api/workers/{pid}/payslips`:
  every payslip carries `withheld` (`true` or `false`). Under the `mask` obligation `gross_minor`, `net_minor`,
  `statutory_overtime_minor`, `employer_cost_minor`, `deductions` and `employer_costs` are `null`; they were `0` and `[]`, which read as
  pay of nothing. The internal `id` and `deleted_at` are no longer in these answers.

### Fixed — a timesheet's daily overtime is from the whole day, and the list is paged (WPM-T709, 2026-12-10)

- `GET /api/workers/{pid}/time-entries` took the first 1,000 entries and derived each day's overtime from the rows it kept, so a day cut
  by the limit showed too little, with no sign of the cut. It now answers a page (`?limit=`, default and most 500; `Link: rel="next"`
  while more follow; a larger limit is `422`), and each date's overtime is totalled over every entry of that date, so a date split by
  the page boundary shows the same figure on both pages. **A caller that relied on 1,000 rows in one answer must follow the link.**

### Changed — a payroll run's period is one whole calendar month (WPM-T670, WPM-D261, 2026-12-10)

- `POST /api/payroll-runs` refuses a period that is not the first to the last day of one month (`422`), and `calculate` refuses a stored
  run of another period: base pay is a monthly amount, so a seven-day run was paid a month. Calculated and finalised runs are untouched.
  **Before upgrading**, list drafts that will no longer calculate:
  `SELECT pid, period_start, period_end FROM payroll_runs WHERE deleted_at IS NULL AND status = 'draft' AND (period_start <> date_trunc('month', period_start)::date OR period_end <> (date_trunc('month', period_start) + interval '1 month')::date - 1);`

### Added — a database knows which deployment it serves (WPM-T603, WPM-R277, WPM-D220, 2026-12-11)

- `WORKFORCE_PLANNING_MANAGEMENT_DEPLOYMENT_ID`: the first start with a name binds the database to it; a service with another name, or none,
  does not start and does not migrate. Production refuses to start unnamed. `task deployment_rename from:<old> to:<new>`.
  **Upgrading:** set the name in production before deploying this version.

### Added — a read of another person's leave is audited (WPM-T753, WPM-R114, 2026-12-11)

- `leave_read` (requests or balances of one person, read by someone else) and `leave_list_read` (the approver's list): who, which
  view and how many rows; never the kind or the dates.

### Added — a deployment can be pinned to its organizations (WPM-T578, WPM-R268, WPM-D263, 2026-12-11)

- `WORKFORCE_PLANNING_MANAGEMENT_ORGANIZATION_ALLOWLIST`: with it set, the service does not start over a database that holds another
  organization's rows, and answers `403` to a token or a request that names an organization off the list. Unset, nothing changes.

### Tests — field separation, row by row (WPM-T586, 2026-12-11)

- `tests/enforcement/field_separation.rs`: who learns that leave is sickness leave, who reads the salary and the payslips, and that
  no table or column can hold a diagnosis or a disciplinary matter. No code changed. It records that a line manager sees the kind
  of a report's leave.

### Added — a token can be required to show a multi-factor sign-in (WPM-T579 part, WPM-R269, WPM-D262, 2026-12-11)

- `WORKFORCE_PLANNING_MANAGEMENT_REQUIRE_AUTH_CONTEXT` (OIDC build): a list of `amr:VALUE` and `acr:VALUE`; a token that shows none
  is `401`. Unset, nothing changes. A value that does not read, or the setting on the PASETO build, stops the start.

### Added — one read for a screen that shows every item (WPM-T722, 2026-12-11)

- `GET /api/workforce-plans`: `target_headcount_total` on each plan (`null` with no lines), and `?include=demand_lines` for the lines.
- `GET /api/pulse-surveys/results`: every survey's k-floored results, each as the single read gives it.
- `GET /api/cutovers/readiness?organization=`: every cutover's readiness, paged, the basis once.

### Fixed — an inspector can sign in through Keycloak or Entra (WPM-T746, WPM-R316, 2026-12-10)

- The realm role `wpm-payroll-compliance-inspector` is now mapped to the inspector's token attribute, as `spec/auth.md` said it was.
  Before, such a token was an ordinary signed-in caller and was refused the compliance reads.

### Added — the rota says which seats are not covered (WPM-T711, part, 2026-12-10)

- `GET /api/shifts`: each assignment carries `available` (false when its person has approved leave on a day the shift touches; never
  the kind of leave), and each shift `cover: {assigned, available, gap}`. An assignment to a duty that ends at midnight before a leave
  day is no longer refused. An assignment in this answer no longer carries the row's `id` and `deleted_at`.

### Fixed — the rota is asked for by a window of days and paged (WPM-T710, 2026-12-10)

- `GET /api/shifts` takes `?from=&to=` (every shift any part of which falls in those UTC days, one under way included) and answers a
  page (default 500, `Link: rel="next"`). **A caller that read up to 1,000 shifts in one answer must follow the link.**

### Fixed — a registration that has not started is not "valid" (WPM-T713, WPM-R317, 2026-12-10)

- A professional registration whose `registered_on` is after today has the status `not_started` on
  `GET /api/workers/{pid}/registrations` and in `cpd-progress`, and `GET /api/cpd/overview` counts it as neither expiring nor expired.
  The status is an expiry status from the two recorded dates, not a verification against the regulator's register.

### Fixed — the load tester counts failures, reports real percentiles and paces by rate (WPM-T706–T708, 2026-12-10)

- `tests/load/`: a response is a failure unless its status is one the scenario expects; percentiles are nearest-rank over the recorded
  samples and the duration is set; requests per second is a rate with a phase deadline, so 1 per second with a warm-up finishes. Its
  scenarios still send no valid credentials, so its figures are not to be quoted (WPM-T749).

### Fixed — the container build skips `target/` under a Docker-compatible builder (WPM-T750, 2026-12-10)

- A `.dockerignore` beside `.containerignore`: `podman compose` through docker-compose read neither and sent `target/` to the build.

### Added — a payroll compliance inspector for government audit (WPM-R316, WPM-D259, WPM-T744, 2026-12-10)

- Token attribute `payroll_compliance_inspector`: `GET /api/payroll-compliance/runs` and `GET /api/payroll-compliance/runs/{pid}` give
  finalised runs and their anonymous minimum-wage and overtime outcome counts, each count under the small-group floor withheld. An
  inspector is refused every other route and every write.

## [0.2.1] - 2026-12-10

### Fixed — a payroll run pays who was employed in its period (WPM-T740, WPM-D257, 2026-12-10)

- `calculate_run` chose staff by today's status (`active`, `on_leave`), so a July run calculated in August paid the August hire and
  left out the person who worked July and has since left. It now reads every salaried, on-payroll worker who is not `onboarding` and
  keeps those `rules::payroll::on_payroll_roster` admits: employed on at least one day of the period by `hired_on` and
  `terminated_on`; an ended status counts only with a termination date. Pay, FTE and proration are unchanged (WPM-T670).

### Changed — PostgreSQL 19 (WPM-T741, 2026-12-10)

- The test, compose, load-test and `plpgsql_check` images are `postgres:19` (`postgresql-19-plpgsql-check` 2.12.1); CI's database
  jobs run on 19. **Upgrading:** an existing PostgreSQL 18 database moves with `pg_upgrade` or a dump and restore with a version 19
  `pg_dump`; the migrations are unchanged.

### Changed — jemalloc for the musl build (WPM-T742, WPM-D258, 2026-12-10)

- The musl build's global allocator is `tikv-jemallocator` 0.8 in place of `mimalloc`; `tikv-jemalloc-ctl` 0.8 turns on the
  background purge thread at start. Other targets keep the system allocator.

### Changed — dependencies (2026-12-10)

- `jiff` 1.1.0 (with `jiff-core` and `jiff-static` 1.1.0) and lockfile patch updates; Rust toolchain pin 1.100.1.

### Fixed — payroll run organization boundary, row-locked transitions, and live payslip uniqueness (WPM-T666, WPM-T667, WPM-T720, 2026-12-07)

- `ensure_payroll_org_in_scope`, `scoped_run`, and `payroll_scope_refs` in `controllers::payroll` enforce one organization-scope boundary across `create_run`, `list_runs`, `get_run`, `calculate_run`, `approve_run`/`pay_run`/`reopen_run`, `run_payslips`, `benchmark_comparison`, `minimum_wage_check`, and `overtime_check` (while keeping payslip masking and self-service `/api/me/payslips`, with `access=admin` holding deployment-wide authority); documented in `spec/auth.md` and `spec/organization-scope-and-concurrent-writes.md`.
- `calculate_run` and `run_transition` now lock the scoped `payroll_runs` row with `SELECT status FROM payroll_runs WHERE id = $1 AND deleted_at IS NULL FOR UPDATE` inside the write transaction and re-check the state transition before updating payslips, run status, audit log, and event stream in one transaction.
- Migration `20261207000144_payslips_live_unique.sql` adds the partial unique index `payslips_live_run_worker_idx` on `payslips (run_pid, worker_pid) WHERE deleted_at IS NULL`.

**Upgrading:** before running migration `000144` against an existing database, confirm there are no duplicate live payslips for any run and worker:

```sql
SELECT run_pid, worker_pid, count(*)
  FROM payslips
 WHERE deleted_at IS NULL
 GROUP BY run_pid, worker_pid
HAVING count(*) > 1;
```

### Fixed — Unicode scalar counting for leave reasons and text caps (WPM-T737, 2026-12-07)

`rules::leave::validate_reason` enforces `MAX_REASON_CHARS = 500` Unicode scalar values after trimming (matching the mobile contract), and `validation::Problems::{cap_text, cap_list}` now count Unicode scalar values rather than UTF-8 bytes when reporting character limits.

**Upgrading:** approved and paid payroll runs are immutable and untouched. Operators reviewing historical runs calculated before this fix can identify any already-approved payslips carrying a plan deduction from an enrolment outside `[period_start, period_end]` with:

```sql
SELECT r.pid AS run_pid, r.period_start, r.period_end, p.pid AS payslip_pid,
       b.name AS plan_name, e.starts_on, e.ends_on
  FROM payslips p
  JOIN payroll_runs r ON r.pid = p.run_pid AND r.deleted_at IS NULL
  JOIN benefit_enrollments e ON e.worker_pid = p.worker_pid AND e.deleted_at IS NULL
  JOIN benefit_plans b ON b.pid = e.plan_pid AND b.deleted_at IS NULL
 WHERE p.deleted_at IS NULL AND r.status IN ('approved', 'paid')
   AND (e.starts_on > r.period_end OR e.ends_on < r.period_start)
   AND EXISTS (
       SELECT 1 FROM jsonb_array_elements(p.deductions) d
        WHERE d->>'label' = b.name
   );
```

### Fixed — benefit enrolment effective dates in payroll and wellbeing (WPM-D256, WPM-T734, WPM-T735, 2026-12-07)

- Payroll `calculate_run` (`rules::payroll::enrollment_covers_period`) now deducts only benefit enrolments whose effective dates overlap `[period_start, period_end]` (`starts_on <= period_end` and `ends_on` absent or `>= period_start`, whole-period charge matching v1 monthly pay). Enrolments that ended before the period or start after it are excluded.
- Wellbeing `worker_prompts` and `uptake` (`rules::wellbeing::enrollment_live_on`) now require `starts_on <= today` as well as `ends_on` absent or `>= today`, so future enrolments neither silence prompts nor inflate enrolment conversion.

### Changed — parallel database test harness (WPM-T738, WPM-T646, 2026-12-07)

`scripts/nextest-db.sh` defaults `WORKFORCE_PLANNING_MANAGEMENT_TEST_FRESH_SCHEMA=false` and `WORKFORCE_PLANNING_MANAGEMENT_TEST_TRUNCATE=false` when running against freshly cloned template databases, and `.config/nextest.toml` adds a four-worker `parallel-database` group for `[profile.parallel]` while keeping `shared_cache` tests serialized under the `redis` group.

## [0.2.0] - 2026-12-07

**Upgrading:** no migration or setting changes. A `keycloak`-build embedder that called `auth::install_jwt_provider` removes the call.

### Security

`serde_json` 1.0.157, which the service now requires, for [RUSTSEC-2026-0649](https://rustsec.org/advisories/RUSTSEC-2026-0649) and [RUSTSEC-2026-0650](https://rustsec.org/advisories/RUSTSEC-2026-0650). `pin-project-lite` 0.2.19 replaces a yanked version.

### Changed — `axa` 0.25.0; `aws-lc-rs` in place of `ring` (WPM-T697, T698, 2026-12-06)

`axa` 0.25.0 (and `axa-test` 0.16.0) no longer turns on `sqlx`'s `ring` variant, so the database connection uses `aws-lc-rs` and offers `X25519MLKEM768` first. The `keycloak` build verifies tokens with `jsonwebtoken`'s `aws-lc-rs` backend; `auth::install_jwt_provider` is gone, as no provider needs choosing. HMAC tokens are refused as before, by the allowed list. `ring` is still linked by dependencies.

## [0.1.6] - 2026-12-05

**Upgrading:** run the migrations (`db migrate`). Under the Keycloak/Entra backend, check your policy before upgrading: see Security. A pay run already calculated is not changed.

### Security (WPM-T730)

- A person can no longer approve their own time entry or leave request, nor agree or put in place their own adjustment request. In 0.1.5 and earlier the check never matched.
- Under the `keycloak` backend, signing in without a role no longer carries `access=write`: `wpm-admin` gives `admin`, `wpm-hr` gives `write`, and anyone else has no `access` attribute. **A custom policy that relied on `access=write` for all staff must name another attribute.**
- Pulse survey results hide more departments when what the overall figures hold beyond the shown ones is fewer than five responses.
- A failed upstream lookup no longer logs the address, which ends in the person's identifier.
- Approving a time entry, logging placement hours, moving a placement or a position, and handing over a direct report now read the record under a lock, so two requests at once cannot both succeed.

### Changed — dependency updates (2026-12-05)

`redis` 1.8.3 and `clap` 4.6.10. The domain rules are `workforce-planning-management-domain` 0.2.0.

### Fixed — future-dated time entries (WPM-T704, 2026-12-05)

- `POST /api/workers/{pid}/time-entries` takes an optional `time_zone` (IANA name, WPM-R315: an organization may be in multiple time zones) and refuses a `worked_on` after today in it, or in UTC when none is sent, with 422. A caller ahead of UTC that sends none cannot record its new day until UTC reaches it. Migration `000143` adds the column; stored entries have no zone. The zone data is built into the binary.

### Fixed — pay and leave records (WPM-T701–T703, 2026-12-05)

- A workweek that begins before a payroll period counts towards its overtime thresholds; the run pays the premium of its own days, and the overtime check shows the same. **Runs already calculated are not changed.**
- A leave grant counts the days already approved; `negative_balance` is set when leave is approved. A migration raises stored balances to their approved days (never lowers one).

### Changed — the post-quantum hybrid is offered on the service's own connections (WPM-R312–R314, WPM-T696, 2026-12-04)

The service installs `rustls`'s `aws-lc-rs` provider instead of `ring`, so requests it makes (identity keys, lookups, webhooks, SCIM) and `rediss://` connections offer `X25519MLKEM768` first. No setting changes. A build needs a C compiler for `aws-lc-sys`. **The database connection does not offer it** (WPM-T697). Not a claim of quantum safety; no real peer was measured.

### Added — a key rollover no longer stops sign-in (WPM-R300, WPM-T674, part done)

A token naming a `kid` the service does not hold now makes it fetch the provider's key set again, at most once per cooldown (`WORKFORCE_PLANNING_MANAGEMENT_KEY_REFETCH_COOLDOWN_SECS`, default 60, `0` off), shared by every request waiting, with a 5 s timeout. A failed or empty fetch keeps the keys held. Applies to the Keycloak/Entra key set and the PASETO key URL; the hourly refresh also refuses an empty set.

## [0.1.5] - 2026-11-29

### Changed — `mimalloc` is a musl-only dependency

The allocator is linked only on musl targets (`src/bin/main.rs`), so it is now a target-specific dependency; Rust 1.100 no longer warns of an unused dependency.

### Fixed — release image build (WPM-T663, 2026-11-28)

The builder now includes the SQLx migrations and the benchmark target declared in the Cargo manifest.
CI builds this image and checks readiness and sign-in against a disposable database before the ZAP scan.

### Changed — `axa` 0.24.1 (WPM-T662, 2026-11-27)

`axa` 0.23.0 to 0.24.1 and `axa-test` 0.14.0 to 0.15.1, at the owner's request inside the minimum publish age. `App::run` uses
`Cli::environment` and `Tasks::run_or_list`, which do what the code they replace did; `cli::answer`, `Cli::config` and
`Settings::retired` are not used (WPM's own config, WPM-D221).
`cookie` 0.18.3, and the `RUSTSEC-2026-0594` ignore is gone from `deny.toml`.

### Changed — axa-cursor-pagination 0.1.4: filtered lists read in batches (WPM-T661, 2026-11-27)

`axa-cursor-pagination` 0.1.3 to 0.1.4 (the owner approved the publish-age exception). `controllers::filled` uses the new
`CursorPage::fill`: `/api/flexible-working` and `/api/conversion-plans` read a page and one row at a time until the page is full,
within ten pages, instead of the whole table. `/api/expenses`, `/api/movements` and `/api/resignations` page in SQL. `paged_vec` is
removed.

### Added — the critical-post report, the establishment by band and pay point, and an assignment's grade (2026-11-27)

`GET /api/positions/critical-continuity` (WPM-T649): the continuity of the critical posts by cost centre, by band and in total, a
group under the floor withheld for every caller with its complement. The establishment adds `bands` and `pay_points` (WPM-T558).
Migration 139: an assignment's grade, given on add and replaced or kept by a change (WPM-R255).

### Added — a critical marker and a grade on a position (WPM-T660, 2026-11-26)

Migration 138: `positions.critical` and a grade (scale, band, pay point). `critical` on create and update; `PUT|DELETE
/api/positions/{pid}/grade` validated against the published scales. The vacancy-age report adds `bands` (ungraded is `unknown`) and
`critical`; its groups are named `group`. The owner's decision of 2026-11-26 (WPM-D237).

### Added — the state history of a position, vacancy age and freeze reasons (WPM-T648, part, 2026-11-26)

Table `position_state_moves` (append-only, backfilled with an unknown start); every position move is a dated row; a move to `frozen`
needs a reason, a deciding role and a future review date; `GET /api/positions/vacancy-age` counts open vacancies by cost centre and
age, with unknown starts and abolished posts beside them and small centres withheld. Domain module `position_history`.

### Added — the holder history of a position (WPM-T649, part, 2026-11-26)

Table `position_holders` (migration 137): one tenure per holder, opened and closed by `PUT /api/positions/{pid}/holder`, guarded by a
trigger that allows only a close and an erasure's cut. Erasure keeps the dates and names no one (WPM-D236); the subject-access export
carries the person's tenures. `GET /api/positions/{pid}/holders` (privileged): one post's tenures and its continuity over 36 months.
Pure core `position_history::continuity`.

### Fixed — a holder leaving starts the vacancy; the route is classified (WPM-T648, 2026-11-26)

Unlinking the holder of a post that stays approved, open or frozen adds a `holder_left` row (migration 136), so the vacancy age
starts that day rather than at the last state move. `/positions/vacancy-age` is in `rules::access::READS`; the migration count
and the UI's OpenAPI copy are current, which three unit tests on the first commit had failed for. Boundary tests for the floor, the
overdue review date and the age bands, so every mutant in the change is caught.

### Changed — reading your own allocations is not audited, whatever else you hold (WPM-T607, 2026-11-21)

`allocation::named_read_is_audited` audits a named read of another person's allocations, and no longer a person reading
their own because they also hold HR or a manager's standing (WPM-R275). Domain test assertions use `assert_eq!` against an
empty list (clippy `assert_is_empty`).

### Changed — `axa` 0.20.1 (WPM-T606, 2026-11-20)

`axa` 0.20.0 to 0.20.1, at the owner's request inside the minimum publish age. Only the unused `mail` feature changed; no code
changes.

### Changed — settings are named `WORKFORCE_PLANNING_MANAGEMENT_*` (WPM-R278, WPM-T604, 2026-11-20)

- `compat` reads the new name, then `WPM_`, then `HCM_`, warning once per variable; the new name wins where both are set,
  and a name stored before the rename (a webhook `secret_ref`) still finds its variable. Two direct reads now go through it.

### Added — per-person allocation records and API (WPM-T598, 2026-11-20)

- Migration `20261120000134_allocations`: table `allocations` and `capacity_settings.allocation_tracked`.
- `GET`/`POST /api/workers/{pid}/allocations`, `PUT`/`DELETE /api/allocations/{pid}`, `POST /api/allocations/{pid}/status`,
  `GET /api/allocations` (named, HR and resource managers) and `GET /api/allocations/summary` (counts with the floor);
  `allocation_tracked` on `/api/capacity/settings`.
- Audit actions `allocation_created`, `allocation_changed`, `allocation_status_changed`, `allocation_deleted` and
  `allocations_read`; notification kinds `allocation_confirmed` and `allocation_changed`; subject-access export, erasure, and
  the `time_and_leave` retention kind. Resource managers' writes pass the policy on the token role (`ATTRIBUTE_WRITES`).
- Tests: `tests/requests/allocations.rs` and the persona binary `tests/enforcement_allocations.rs`.

### Added — the resource manager role (WPM-T601, 2026-11-20)

- `resource_manager` in the organization roles; Keycloak realm role `wpm-resource-manager` maps to
  `attrs.resource_manager`; the allocation access rules `read_access`, `named_read_is_audited` and `may_write` (WPM-R276).
  Not privileged for need-to-know.

### Added — per-person allocation rules (WPM-T597, 2026-11-20)

- `allocation` in the domain crate (WPM-R275, WPM-D211): allocation statuses and moves, validation against the assignment,
  day-weighted contracted and available FTE, the over-allocated, leave-clash, available and assignment-over signals,
  `runs_past_end`, `sum_confirmed` and `reconcile` against pool demand; 28 unit tests. Not yet wired to a table or route.

### Changed — mutation tests retain incremental builds (WPM-T541)

The unused non-incremental `mutants` Cargo profile is removed after controlled
cold and warm matcher runs found cargo-mutants' default test profile faster.

### Changed — stale advisory exception removed (WPM-T540)

`unsafe-libyaml` is absent from the locked graph, so RUSTSEC-2024-0449 is no
longer ignored and will fail `cargo deny` if it returns.

### Added — a 95% whole-service coverage gate (WPM-T543, WPM-T544)

CI runs unit and database-backed suites under tarpaulin and fails below 95%; a
clean run is 95.71% (35,770/37,374). Direct tests exercise scheduler selection
and process starts, the demo seed, PASETO refresh, compatibility variables and
start-up configuration. The alternate Keycloak unit build is reported separately.

### Fixed — typed money results pass the JSON boundary (WPM-T552)

A safe `{status, value}` result is accepted on response fields ending in
`_minor`; an unsafe nested integer still fails closed, and request writes remain
scalar-only.

### Fixed — exact minor units at the JSON boundary (WPM-T552)

Every JSON body, query and response field ending in `_minor` stays within the
inclusive exact-integer range shared with browser clients. Writes outside it
receive 422, and a stored or derived value outside it fails the response
instead of crossing JSON with changed digits.

### Added — coverage with cargo-tarpaulin (WPM-T539)

`cargo tarpaulin --engine llvm`: the domain crate 97.21% from its own tests, held at 95% in CI; the service with its
database-backed suites 95.61%, the controllers 95.6%. The figures and the least-covered files are in `spec/testing.md`.

### Changed — the rules' benchmarks move to the domain crate (WPM-T538)

`benches/rules.rs` is now `crates/workforce-planning-management-domain/benches/rules.rs`, run with
`cargo bench -p workforce-planning-management-domain --bench rules`, so it no longer builds the service. Criterion stays at
0.8.2, its newest release.

### Added — `benches/requests.rs` (WPM-T527)

Criterion benchmarks of what a request pays apart from the database: `access::classify_read`, `directory::search` and its JSON,
`csv::parse_csv` and `csv::row`, and `link_token::hash`. CI runs each once.

### Changed — `jsonwebtoken` on `ring`, and no `aws-lc-rs` (WPM-T536)

Under `--features keycloak`, `jsonwebtoken` uses `auth::jwt_ring`, a provider on `ring` (adapted from `jsonwebtoken`'s own
`aws_lc` module, MIT), in place of its `aws_lc_rs` backend: RSA, ECDSA and EdDSA, and HMAC never verified. `aws-lc-rs` and
`aws-lc-sys` leave the build, so `ring` is the only crypto library in either backend. The real-Keycloak and Entra suites pass.

### Changed — chrono accepted as test-only (WPM-T535)

`deny.toml` accepts RUSTSEC-2026-0543 (chrono, unmaintained), which now reaches only the tests, through `axum-test`'s
`expect-json`; the service builds none. `cargo deny check` passes.

### Changed — two test binaries where there were nineteen (WPM-T534)

`cargo test --test main` (was `--test mod`) runs the request suites with `-- --ignored` and the source and configuration checks
without; `cargo test --test enforcement -- --ignored` runs the twelve suites that need only sign-in and the reference policy,
signing with one test key. The other `enforcement_*`, `security`, `retention_schedule`, `request_log`, `chaos`,
`shared_cache_upstream`, `keycloak` and `oidc_entra` binaries are unchanged, as each needs a setting of its own.

### Changed — `axa` 0.20 (WPM-T533)

`axa` 0.19.0 to 0.20.0 and `axa-test` 0.10.0 to 0.11.0. **Zstd is opt-in** in `axa` 0.20 and WPM does not turn it on: a
request body in `zstd` is now a `415`, and a client that asks only for `zstd` gets an uncompressed answer; gzip, Brotli and
deflate are unchanged. Nothing in WPM, its UI or its tests sends or asks for Zstd. The lockfile drops `zstd`, `zstd-safe` and
`zstd-sys`. No code change.

### Changed — the matcher 0.2 (WPM-T532)

The domain crate depends on `workforce-planning-management-matcher` 0.2.0; the service's unused direct dependencies on the
matcher and on `unicode-normalization` are removed. The service builds no `chrono`; its tests still do, through `axum-test`.

### Changed — `croner` in place of `cron` (WPM-T531)

The schedule's six-field expressions are parsed by `croner` 4.0.3 (`jiff` feature, no default features): seconds required, an
optional year, UTC. `next_after` takes and gives `jiff::Timestamp` with no conversion, and the direct `chrono` dependency is
gone. Checked against `cron` 0.17 on all twelve expressions at 286,728 instants: the next run time is the same at every one.

### Changed — `axa` 0.19 (WPM-T530)

`axa` 0.17.0 to 0.19.0 and `axa-test` 0.8.0 to 0.10.0; the lockfile changes only those two. No code change: 0.18 moves
`axa-http-client` to reqwest 0.13 and the system trust store, and 0.19 moves the job queues to jiff, and WPM uses neither the
`http-client` nor the `queue` feature. `axa`'s sqlx no longer enables `chrono`, which leaves `cron` and the published matcher
0.1.0 as chrono's only routes in (RUSTSEC-2026-0543).

### Changed — the domain crate (WPM-T529, WPM-D203)

The pure rules (`src/rules/`, 126 modules besides `audit_export`) and the date helpers (`src/dates.rs`) move to
`crates/workforce-planning-management-domain`, a path and version dependency like `entity-ref`; `lib.rs` re-exports it as
`rules` and `dates`. `audit_export` stays in the service (`src/audit_export.rs`), because it formats the audit row, and the MCP
tools' route check moves to `openapi.rs`. The source-text guards and `tests/no_union_membership.rs` scan both crates; the
domain's cross-checks of the service's code read it from `../../src`. `.cargo/mutants.toml` examines the domain crate, and
`scripts/mutants-diff.sh` passes `--workspace`. Run the domain's tests alone with `cargo test -p workforce-planning-management-domain`.

### Changed — `jiff` in place of `chrono` (WPM-T528, WPM-D202)

Every date and instant is `jiff::civil::Date` or `jiff::Timestamp`, with `jiff` 0.2.45 and `jiff-sqlx` 0.2.2. Rows hold the
newtypes `sql_time::SqlTimestamp` and `SqlDate`, which `sqlx.toml` maps `timestamptz` and `date` to; `dates` has the helpers
that stand in for chrono idioms. **An instant is serialised in UTC with a `Z`** rather than `+00:00`, the audit export included.
A day or month count outside jiff's range gives `None` or the existing refusal instead of a panic. `chrono` stays only in
`scheduler.rs`, for `cron`'s API. The `.sqlx` cache is regenerated (27 queries whose annotations named chrono types).

### Added — mutation testing (WPM-T526)

`.cargo/mutants.toml` points cargo-mutants at the pure core (`src/rules/`, `src/security.rs`) with the lib's unit tests, and
leaves out the security wiring only the database-backed `security` binary drives. Two new unit tests drive the security-header
middleware through a router: the headers, HSTS only over TLS, and a handler's own `Cache-Control` kept.

### Changed — `axa` 0.17 (WPM-T524)

`axa` 0.15.0 to 0.17.0 and `axa-test` 0.6.0 to 0.8.0. `workforce-planning-management health [--ready] [--port PORT]` asks the
service on this machine for `/_health/live` (or `/_health/ready`) and exits non-zero unless it answers `2xx` in 5 seconds, for an
image with no `curl`. A trailing slash on a mounted path is now a `308` to the path without it, not a `404`. `INTERNAL_PORT` and
`PROXY_PROTOCOL_FROM` are new, optional settings.

### Added — the AI Act's date in the jurisdiction profile (WPM-T409, part)

A `date` shape in the parameter registry and the key `ai_act.applies_from`. `GET /api/ai-register?organization=` gives the date
for that organization (its home's profile, then `WPM_AI_ACT_APPLIES_FROM`, then the default) and `applies_from_came_from`.
Without `organization` the register answers as before, with `applies_from_came_from` added.

## [0.1.4] - 2026-11-16

### Fixed

The published package now includes `migrations/`, which `sqlx::migrate!` and `include_str!` read at compile time. Without it
`cargo publish` could not verify the package tarball.

### Changed — axa 0.15 (WPM-T503)

`axa` 0.14.0 to 0.15.0, with `axa-test` 0.6.0. No code changes. The release adds unique jobs and cron schedules to the job
queues, `axa::mail` and `axa::storage`, and changes only the MySQL job queue's `enqueue_on`; WPM uses none of those parts, so
nothing changes for an operator.

### Changed — axa 0.14 (WPM-T498)

`axa` 0.13.0 to 0.14.0, with `axa-test` 0.5.0 and `axa-cursor-pagination` 0.1.2. No code changes. The release carries a tenant
on outbox events, jobs, cursors, rate-limit keys and, with `HTTP_LOG_TENANT`, the request span, and adds MySQL session
settings; WPM uses none of those parts, so nothing changes for an operator.

### Changed — axa 0.13 (WPM-T490)

`axa` 0.12.1 to 0.13.0, with `axa-test` 0.4.0. No code changes. **An operator may need to act:** a browser that writes to the
service from another site is refused with `403`, code `cross_site_write_refused` (or `origin_mismatch` with no `sec-fetch-site`),
unless its origin is in `CORS_ALLOWED_ORIGINS`. This is `/api` only: `/mcp` is outside `axa`'s stack and keeps its own
`WPM_MCP_ALLOWED_ORIGINS`. The UI is unaffected: its server proxy sends neither header. **A client may notice:** a compressed request body (`gzip`, `deflate`, `br`, `zstd`) is decoded,
and the body limit counts the decoded bytes; a JSON body with a value of the wrong type gets `errors: [{"pointer": …}]` in its
`422`; `DB_URL_FILE` may hold the database URL, and setting it beside `DB_URL` or `DATABASE_URL` stops the boot.

### Changed — axa 0.12 (WPM-T489)

`axa` 0.11.0 to 0.12.1, with `axa-test` 0.3.0. For a service on PostgreSQL the upgrade is renaming: the `sqlx` feature is
`postgres-sqlx`, and its module is `axa::postgres_sqlx`. Nothing a client or an operator sees changes.

### Changed — the service listens on port 1241, not 5150

**An operator must act:** the default `PORT` and the production port are `1241`, and so are the container's `EXPOSE`, `compose.yaml`
and the UI's default API address. Move any probe, proxy or firewall rule that names 5150, or set `PORT=5150` to keep the old port.

### Changed — `sqlx` is the only database library; SeaORM is gone (WPM-D184, WPM-T466)

The table row types in `src/models/_entities/` are plain structs that `sqlx::query_as!` reads into, with the same fields, types and
JSON as before. The `sea-orm` crate and `axa`'s `sea-orm` feature are removed, and with them about 900 lines of `Cargo.lock`.
Nothing a client or an operator sees changes. A database that a `SeaORM` release migrated is still adopted (WPM-D193).

### Changed — the migrations are SQL files that `sqlx` runs (WPM-D193, WPM-T466)

The 133 migrations are `migrations/*.sql`, statement for statement the same. A database a `SeaORM` release migrated is adopted on
its first `db migrate`: its history is recorded and only newer migrations run. **`db down` is refused:** the migrations are
forward only, so roll back by restoring a backup. The `workforce-planning-management-migration` crate is no longer built.

### Changed — axa 0.11 (WPM-T482)

`axa` 0.10.0 to 0.11.0. **An operator must act before deploying:** the health probes moved to `/_health/live` (liveness), `/_health/ready` (readiness) and `/_health/startup`; `/_health`, `/_ping` and `/_readiness` answer `404`, so move every probe, load balancer and uptime check first. The database is `DB_URL`; `DATABASE_URL` still works when `DB_URL` is unset. **A client may notice:** a database that cannot serve answers `503` with `Retry-After`, not `500`, and every response carries `cross-origin-opener-policy`, `cross-origin-resource-policy` and `permissions-policy`.

### Changed — axa 0.10 (WPM-T481)

`axa` 0.7.0 to 0.10.0. The request-level test helpers are the new `axa-test` dev-dependency, in place of `axa`'s `testing` feature. Nothing a client or an operator sees changes: WPM runs no `axa` outbox, queue or idempotency, and pages by cursor already.

### Added — a failed sign-in lockout, off by default (WPM-R242, WPM-D190, WPM-T479)

Set `LOCKOUT_CLIENT_ADDRESS_AFTER_COUNT` to the number of `401`s one client address may earn in 15 minutes; at that count every request from it is a `429` until they end. Unset or `0` is off; a value that is not a whole number stops the start. Behind a proxy, set `TRUSTED_PROXIES`, or one client's expired tokens lock out everyone behind it.

### Changed — lists page by a signed cursor, with no total (WPM-R241, WPM-D189, WPM-T478)

**Breaking for every client that pages.** A list answers a bare array and, while more rows follow, `Link: <...>; rel="next"`; follow it to the end. `X-Total-Count`, `X-Limit` and `X-Offset` are gone. `?offset=` is a `422`, and so is a `limit` that is zero, not a number or over 500, which used to be clamped or defaulted. A cursor fits only the list and filters it came from. **An operator must act** when more than one instance runs: set `WPM_CURSOR_KEY` (base64url, at least 32 bytes) to the same value on each. **CRM's teams import fails** with `422` until CRM follows `Link`.

### Changed — axa 0.7 (WPM-T477)

`axa` 0.6.1 to 0.7.0. **A client may notice:** a write that breaks a check or not-null constraint answers `422` with `code: unprocessable_entity`, not `500`; a client that has stopped reading a response is dropped after `SEND_STALL_TIMEOUT_SECONDS` (60).

### Changed — lists page with `axa::pagination` (WPM-T476)

**A client may notice:** a `limit` or `offset` that is not a number is the default (`limit` the endpoint's, `offset` `0`), where it was a `400`. An offset past 10,000 is still a `400` with `code: offset_too_large`, and `X-Total-Count`, `X-Limit` and `X-Offset` are as before.

### Security — a request that cannot be read is refused without quoting it (WPM-T475)

**A client may notice:** a malformed body, path or query value answers the same status with a fixed `detail` ("The request body is not valid JSON", "The request body does not fit this route", "A value in the URL is not valid", "A query parameter is not valid"). It no longer names the field or repeats the value, which could have been a token or a name pasted by mistake.

### Security — the seed runs only in development or test (WPM-R240, WPM-T474)

**An operator must act** to seed a demo database: run `task seed` with `APP_ENV=development` for that one command. Under production, `demo` or any other environment it is refused and writes nothing.

### Changed — the rate limit is counted by `axa::ratelimit` (WPM-D188, WPM-T473)

**A client may notice:** a `429` says `code: too_many_requests` and has no `detail`, where it said "rate limit exceeded; retry later"; it and every counted response carry `RateLimit-Limit`, `RateLimit-Remaining` and `RateLimit-Reset`. The settings, the two classes, `0` to disable a class and `Retry-After` are as before, and `/_readiness` is never limited. The caller is held as a keyed hash, and at most 100,000 callers are held. Counts start afresh each time the router is built.

### Changed — axa 0.6 (WPM-T472)

`axa` 0.5.0 to 0.6.1. Its own errors are RFC 9457 problems now, so they pass through WPM's problem layer untouched, and the bodies a client sees are as before. **A client may notice:** a violated unique or foreign key that no handler maps answers `409`, not `500`; a rejected JSON body's `code` is `bad_request`, `payload_too_large`, `unsupported_media_type` or `unprocessable_entity` by status; a `408` and a failing `/_readiness` are problems. An idle connection now closes after `KEEP_ALIVE_TIMEOUT_SECONDS` (75), not at the header read limit, and a slow client's response is no longer cut off at that limit.

### Security — the rate limit keys on the address `axa` resolves (WPM-R239, WPM-D187, WPM-T471)

**An operator must act.** Behind a proxy, including the UI's own, list it in `TRUSTED_PROXIES`, or every caller shares the proxy's bucket. `WPM_TRUST_FORWARDED` took the first `X-Forwarded-For` entry, which the caller writes unless the proxy overwrites it, so a proxy that appended gave each forged value a fresh limit. It does nothing now; boot logs a warning if it is set and carries on. The header is believed only from a listed peer and is read from the right. IPv6 counts by its `/64`, and an IPv4-mapped address counts as the IPv4 address. `RateLimiter::check` no longer lets one key's sensitive count fall in the neighbouring key's ordinary slot.

### Changed — errors are RFC 9457 problem details (WPM-T470)

**A client must change.** Every `4xx` and `5xx` is now `application/problem+json`, in place of `{"error", "description"}` from handlers and plain text from the layers. `description` is now `detail`, and `error` is now `code`. Statuses and headers do not change. JSON-RPC errors on `/mcp` do not change.

### Changed — axa 0.5 (WPM-T469)

`axa` 0.4.0 to 0.5.0. `cli::parse` refuses `db down`, `db reset` and `db truncate`, which replaces WPM's own check. The server speaks HTTP/1 only.

### Changed — axa 0.4 (WPM-T468)

`axa` 0.1 to 0.4.0. **A deployment should run `check` first.** Production now refuses a `DATABASE_URL` with no `sslmode` on a remote host, so a
plaintext path needs `DB_ALLOW_INSECURE=true` as well as `WPM_ALLOW_PLAINTEXT_DATABASE=1`, and refuses a setting that does not parse.
`DB_CONNECT_TIMEOUT` is 5 seconds and `DB_IDLE_TIMEOUT` 10 minutes by default, up from 500 ms each. Shutdown stops waiting after 25 seconds
(`SHUTDOWN_TIMEOUT_SECONDS`). The default local database user is `postgres`. `db down`, `db reset` and `db truncate` need `AXA_DESTROY_DATA=true`.

### Changed — from Loco to axa (WPM-T465)

`axa` replaces `loco-rs`; see the repository changelog (WPM-D183).

### Added — starting a course from a goal (WPM-T464)

A recorded fee of zero enrols at once; anything else goes to a manager (WPM-R236).

### Added — the injury record (WPM-R221, WPM-D179, WPM-T421)

`rules::injury_record`; `injury_records` and `injury_reports` (migration `m20261105_000131`); `/api/injury-records`, its reports and roll-up, and `/api/injury-reports/{pid}`; `tests/injury_record.rs`. A row proves a report and points to the statutory record. It takes no description.

### Changed — why someone left is HR's (WPM-D178, WPM-T460)

`GET /api/movements`, `GET /api/workers/{pid}/movements` and every movement write's response no longer carry `reason` or `notes`. `GET /api/movements/{pid}` carries them only for a caller who may write the worker's record, audited as `movement_why_read`. Erasure now clears the reason as well as the notes.

### Added — the separation record (WPM-R222, WPM-T422)

`rules::separation`; `separation_records` (migration `m20261105_000130`); `GET`+`PUT /api/movements/{pid}/separation-record`; `GET /api/separation-records/export`; `tests/separation_record.rs`.

### Added — the PADR record (WPM-R172, WPM-R225, WPM-D176, WPM-T317, WPM-T431)

`reviews.kind`, a nullable `cycle_pid` and `padr_versions` (migration `m20261105_000129`); `controllers/padr.rs`: `GET /api/me/padrs`, `POST /api/me/reports/{pid}/padrs`, `GET`+`PUT /api/me/padrs/{pid}`, `.../sign`, `.../comment`, `.../versions`, `GET /api/padrs/rollup`; `WPM_PADR_FIRST_AFTER_MONTHS` (no default); `tests/padr.rs`.

### Changed — goals (WPM-R232, WPM-D177, WPM-T458, WPM-T459)

`goal_waiting`, `padr_opened` and `padr_to_sign` notifications. A goal's skill and plan item are now checked, and a goal shows their names. `/api/me/team-goals` lists everyone below the reader, with or without a goal. `GET /api/workers/{pid}/goals` says `has_manager`. A change by the party who did not propose a goal makes them the proposer. `find_review` and a worker's review list now leave out PADRs.

### Added — individual goals (WPM-R224 to WPM-R226, WPM-T428 to WPM-T433)

`rules::individual_goals`; `worker_goals`, `goal_measures`, `goal_check_ins`, `review_goal_outcomes`; `GET /api/workers/{pid}/goals`, `/api/me/team-goals`, `/api/goals/rollup` and `/api/reviews/{pid}/individual-goals`; writes under `/api/me`; sharing a review freezes a snapshot.

### Added — what learning costs and returns (WPM-R227 to WPM-R230, WPM-T446 to WPM-T451)

`rules::training_economics`; a fee on `skill_courses`, `development_plan_benefits`, `learning_budgets`; `GET /api/development-plans/{pid}/cost` and `/viability`; `GET /api/positions/{pid}/train-or-hire`; benefits by HR and through `/api/me`; `GET` and `PUT /api/learning-budgets`; `PUT /api/skill-courses/{pid}/fee`; seven jurisdiction parameters with no default. Figures from pay follow the salary mask.

### Added — my payslips (WPM-R178, WPM-T324)

`GET /api/me/payslips`, `POST /api/me/payslips/{pid}/query`, `GET /api/payslip-queries` and `POST /api/payslip-queries/{pid}/close`; `rules::my_payslips`; the parameter `payroll.tax_year_start`; migration `m20261104_000126_payslip_queries`. Payroll may close a query through `ATTRIBUTE_WRITES`.

### Added — advisory overtime caps (WPM-T426)

Parameters `overtime.max_monthly_minutes` and `overtime.max_annual_minutes`. For a non-exempt worker with bands (or day-kind multipliers) configured, `GET /api/payroll-runs/{pid}/overtime-check` adds `caps`: for each configured cap, its limit, the worker's overtime minutes and whether that is `over` it. The month runs to the end of the run and the year from 1 January; a week counts toward the month or year it begins in and is never split. A cap not configured is absent, never "within". The caps change no pay and no payslip. `rules::statutory_overtime` gained `weeks_beginning_between` and `over_cap`.

### Added — overtime by kind of day (WPM-T426)

Parameters `overtime.rest_day_multiplier_bp` and `overtime.holiday_multiplier_bp` (10000 to 100000). A minute a non-exempt worker works on a stored public holiday of the place of work, or on a day in its `holidays.weekend_days`, is paid at that multiplier, combined with the overtime bands as one more band (the highest applies, or the premiums add where `overtime.premiums_add` is on). A holiday outranks a rest day. With no weekend configured no day is a rest day; it is never guessed. A place with only these parameters and no bands now derives. `rules::statutory_overtime` gained `DayKind`, `Kinds`, `derive_kinds` and `weeks_with`.

### Added — employer-side cost lines on a payslip (WPM-R223, WPM-D170, WPM-T423)

Parameters `employer_contribution.lines` and `employer_contribution.class`; `payslips.employer_costs` and `employer_cost_minor` (migration `m20261103_000125`); `rules::employer_contribution`. A calculation costs each line on gross up to a yearly wage base, never deducts it from net, and says a class-keyed rate with no class set is unresolved instead of costing it as nothing.

### Added — position audiences for learning requirements (WPM-T434)

`positions.number` (migration `m20261103_000124`; optional, unique within an organization), accepted on `POST` and `PUT /api/positions`. A learning requirement whose audience names positions is matched on the number of the one numbered seat a person holds; no seat, an unnumbered seat or several numbered seats read `unknown`.

### Added — coverage evidence and its expiry reminder (WPM-R220, WPM-D154, WPM-T420)

`GET/POST /api/coverage-evidence`, `POST /api/coverage-evidence/{pid}/retire` (HR only; audited); migrations `m20261103_000122` (`coverage_evidence`) and `m20261103_000123` (`coverage_reminders`); `rules::coverage_evidence::{standing, problems}`; the daily task `coverage_expiry_reminders` (scheduled 07:25, idempotent). A record with no end date is `no_end_date`, never valid. The certificate is a reference, never a copy.

### Added — a learning requirement's own due-soon window (WPM-D168, WPM-T434)

`POST /api/learning-requirements` takes `due_soon_days` (1 to 366, else 422); null uses `WPM_LEARNING_DUE_SOON_DAYS`, else 90. Migration `m20261103_000121`; `rules::mandatory_learning::window_for`.

### Changed — a payroll calculation adds the statutory overtime premium to gross (WPM-D169, WPM-T418)

`POST /api/payroll-runs/{pid}/calculate` derives each worker's statutory overtime with the function the advisory check uses (now one shared `statutory_outcome`) and adds the premium to gross; `payslips.statutory_overtime_minor` (migration `m20261103_000120`, default 0) says how much of the gross it is, and masking zeroes it. `rules::payroll::compute_payslip_with_premium`; `compute_payslip` is the same with no premium. A payslip changes only where a seat is marked non-exempt, a place of work is set and bands are configured for it; with nothing configured every payslip is as before. Contractual overtime is unchanged and the two add.

### Added — an advisory statutory-overtime check (WPM-R219, WPM-D157, WPM-T418, WPM-T419)

`GET /api/payroll-runs/{pid}/overtime-check`; `rules::statutory_overtime::{weeks, derive_period, exempt_below_floor, Outcome::NotDerived}`; `Derived::premium_minor(rate, per_minutes)`. One request test; the audit entry (`overtime_checked`) is a read holding counts.

### Added — overtime parameters and a position's overtime status (WPM-R219, WPM-D157, WPM-T417)

Registry keys `overtime.bands`, `overtime.premiums_add`, `overtime.none_by_law`, `overtime.exempt_salary_floor_minor_weekly`; `rules::statutory_overtime::{parse_premiums, Status}`; migration `m20261103_000119_position_overtime_status`; `overtime_status` on `POST`/`PUT /api/positions`. One request test.

### Added — mandatory learning by group, a configurable due-soon window (WPM-R170, WPM-D168, WPM-T434)

`rules::mandatory_learning::rollup_by` and `due_soon_window`; `?by=department|staff_group` on the learning roll-up (the floor applies to each group; a bad value is 400); `WPM_LEARNING_DUE_SOON_DAYS` (1 to 366 calendar days, else 90). One request test.

### Added — qualifications and the qualification gap (WPM-R171, WPM-T316)

`rules::qualification` (met, declared_only, expired, missing); tables `qualifications` and `role_qualification_requirements` (migration `m20261102_000117`), in the subject-access export and erasure; `GET`/`POST /api/workers/{pid}/qualifications`, `POST /api/qualifications/{pid}/verify` (HR, evidence reference required), `DELETE /api/qualifications/{pid}`, `GET`/`POST /api/role-profiles/{pid}/qualification-requirements`. No role recorded gives `role: null`. **Not done:** the manager's view, an HR requirements screen (WPM-T435).

### Added — statutory and mandatory learning: records and API (WPM-R170, WPM-T315 in part, WPM-D117)

Requirements (`statutory`, which names its source, or `mandatory`) with a refresher, courses and an audience; completions HR records for training done elsewhere (a completed training enrolment in one of the courses counts without a row); `GET /api/workers/{pid}/mandatory-learning` for the person and HR; `GET /api/learning-requirements/rollup` for HR, counts and a rate with the floor, `unknown` counted apart, no name. Two tables (migration `m20261102_000116`), wired into the subject-access export and erasure. `GET /api/workers/{pid}/team-mandatory-learning` gives a manager their reports by name with status per requirement. `POST /api/learning-requirements/{pid}/retire`. **Not done:** a roll-up by department, position audiences (WPM-T434).

### Added — the advisory minimum-wage floor check (WPM-R218, WPM-T413 to WPM-T415 in part, WPM-D154 to WPM-D162)

`GET /api/payroll-runs/{pid}/minimum-wage-check`: HR and payroll only, organization-scoped, advisory. Each payslip's gross against the floor for the worker's age band, as of the period's last day, from jurisdiction parameters resolved from
the worker's place of work: `below`, `near`, `ok`, `none_by_law` or `unknown` with a reason, and `unknown` is never `ok`. Twelve registry keys (`minimum_wage.*`), the pure core `rules::minimum_wage` (15 unit tests), the example `GB` rates for 2025 and 2026
(`example`, the source not read), the OpenAPI path and the UI's types, a request test, and a counts-only audit entry `minimum_wage_checked`. **Not done:** keeping results, a screen, apprentices, and the full answer when the date of birth is unknown (pay under the lowest band's floor is still `below`, WPM-T427); the
birth date is read from the person service only where a profile has bands, and is stored nowhere.

### Added — example profiles hold the statutory defaults (WPM-T384 step 3)

`tasks::seed`: `example_profile_eu()` (an `EU` supranational code with `pay_transparency.information_months` 2,
`pay_range_required` true, `joint_assessment_percent` 5, `joint_assessment_months` 6 and the three `reporting_tiers`, from 2026-06-07),
loaded into the GBP organization; `example_profile_gb()` gains `flexible_working.decision_months` 2, `requests_per_year` 2 and the
nine `refusal_reasons` (from 2024-04-06); `organization_settings.home_jurisdiction` is `GB`, `JP` and `IN` for the three seed
organizations. Every row `example`, its source saying it was not read. No seed home is under `EU`, so its rows resolve for no one in the
seed and the GBP organization's organization-level readers take the (identical) defaults. A unit test reads each example row through
its setting's reader and checks it equals the default. **Verified:** the seed on a throwaway database and the list for the GBP
organization. **Not run:** `scripts/demo-data.py`.

### Changed — statutory defaults are read from jurisdiction profiles first (WPM-T384 step 2, WPM-D153)

18 registry keys: `flexible_working.{appeal_calendar_days, decision_months, refusal_reasons, requests_per_year}`,
`resignation.notice_calendar_days`, `pay_transparency.{information_months, joint_assessment_months, joint_assessment_percent,
pay_range_required, reporting_tiers}` and `retention.<kind>.days` for the eight kinds; a `flag` shape in `rules::jurisdiction`.
`controllers::statutory_defaults::pick` is the one order: the profile over the reader's chain (a worker's `work_jurisdiction` or the
organization's home), else the setting, else the default, with `came_from`. **API additions:** `GET /api/statutory-defaults` takes
`?organization=` and adds `key`, `reader`, `came_from` and, for a worker-level setting, `by_place`; `GET /api/retention/schedule`
takes `?organization=` and adds `came_from` and `profile_key`; `GET /api/retention` adds `horizons_from`; the gap report's and the joint
assessment's `*_basis` add `came_from`; the flexible working request's answer adds `basis`, the resignation's `notice_basis`, the pay
information request's `due_on_basis`. `POST /api/jurisdiction-parameters` refuses refusal reasons that are not lowercase tokens and
tiers that do not parse. **Behaviour:** the retention sweep takes, per kind, the longest of the deployment's horizon and every
organization's profile (never sooner). **Not moved:** `WPM_AI_ACT_APPLIES_FROM`, `WPM_PAY_GAP_SEX_CATEGORY`, the payroll stub settings
and `WPM_CONTRACTED_DAY_MINUTES`. **Not tested:** the three `/api/me` answers' new fields; the sweep's deletions at a profile's horizon.

### Added — an organization's home jurisdiction (WPM-T384 step 1, WPM-D153)

Migration `000115`: `organization_settings (organization_ref PRIMARY KEY, home_jurisdiction)`, a jurisdiction code or `NULL`. New route
`PUT /api/home-jurisdiction` (`{organization_ref, home_jurisdiction}`; `null` or blank clears), HR of the organization only, refused
with 422 for a malformed code or one whose chain over the organization's recorded links cannot be built, audited
`home_jurisdiction_set` with the code before and after. `GET /api/jurisdiction-profiles` adds `home_jurisdiction`.
`controllers::jurisdictions::Scope` gives a reader its chain: a worker's `work_jurisdiction` or the organization's home (an unrecorded
one is unknown, `no_work_jurisdiction` or `no_home_jurisdiction`). **Not done:** no reader uses `Scope` yet. **Tested:** one request
test, and the 403s under sign-in in `enforcement_me`. **Not run locally:** the least-privilege drill, the MSRV check.

### Changed — a contact address's country is ISO 3166-1 or the organization's own (WPM-T382, WPM-D152)

**Breaking for API clients:** `PUT /api/me/contact-details` refuses (422) a two-letter country that is not an officially assigned ISO
3166-1 code (`src/rules/data/iso-3166-1-alpha-2.txt`, 249 codes) unless the worker's organization has recorded it as a national
jurisdiction code (such as `XK`). New `GET /api/me/countries` lists those added codes. **Not verified:** the code list against ISO's
own platform. **Not done:** stored rows with a code now refused are not rewritten.

### Added — a telephone number kept as typed, as ASCII digits and as E.164; search by number (WPM-T382, WPM-D152)

`rules::phone` derives a number's ASCII digits (any digit set the shape rule reads) and its E.164 form, only from a `+` number or, for
a worker's own number, from the address's country else the `work_jurisdiction` country, when `src/rules/data/calling-codes.tsv` (91
countries, unverified) holds it; otherwise null. Migration 114 adds the derived columns to `worker_contact_details` and
`emergency_contacts` and backfills existing rows in SQL. Writes fill them; a change of `work_jurisdiction` re-derives them. The
contact-details reads, the emergency contact list and the subject-access export carry them. New `GET /api/contact-details/search`
(HR of the organization) matches over the stored forms, names no number, and audits `contact_details_found` per worker found.
**Not done:** an extension is not split off; no country outside the table gets a derived form. **Not verified:** the calling-code
table against ITU-T E.164.

### Added — an address as one free-text block (WPM-T382, WPM-D152)

Migration 113 adds `worker_contact_details.address_text`: the whole address as one block in the person's own order, beside the
structured fields, which stay. `PUT /api/me/contact-details` takes it (up to 500 characters on up to 10 lines; line breaks unified to
`\n`; any other control character refused with 422) and both reads return it; the subject-access export carries it with the row.
**Not done:** the service does not format an address for export or payroll, and holds no per-country order (the UI's table does).

### Added — example India and Japan profiles in the seed (WPM-T385)

`cargo run -- task seed` loads an `example` `JP` profile for the yen organization (its workers at `JP`) and adds a third organization of
three workers paid in INR at `IN-MH` under an `example` `IN` profile (the state recorded under the country, with no rows of its own).
Each source says it was not read against its Act; no rest floor is set in either. `ExampleProfile` rows hold their value as JSON text.
**Not done:** payroll for the yen or rupee organizations; a request test of the seed.

### Changed — the holiday rules' weekend is a parameter; a tabular Islamic day; a pack of another shape (WPM-T379)

`rules::holiday::generate` and `is_business_day` take the weekend days; `Weekend::Nearest` is the nearest working day (unchanged for a
Saturday and Sunday weekend). `When::Hijri` gives a fixed day of the tabular Islamic calendar (an approximation of a sighted or announced
date). A new unverified `SA` example pack: a Friday and Saturday weekend, two Eids, two fixed days. `POST /api/holidays/generate` uses the
organization's `holidays.weekend_days` for the region, else the pack's weekend, and answers `weekend_days` and `weekend_from`; `GET
/api/holiday-regions` lists each pack's weekend and now has four packs. **Not done:** lunisolar calendars; the length of each Eid
holiday. **Not verified:** the `SA` pack against an official source.

### Changed — working-time limits come from jurisdiction profiles (WPM-T380)

**Breaking for API readers of `GET /api/workforce/working-time`:** `over_48h` is now `over_average`, `reference_weeks` is gone from the
answer (each flagged row's `average_weekly.denominator_weeks` and `limits` say it), `average_weekly` is `null` where the average is not
configured, and `not_configured` counts workers with no limit. Each worker's limits resolve from their organization's profile over the
chain of their `work_jurisdiction`; with none configured nothing is flagged and the worker is counted, never passed. Migration
`000112`: `jurisdictions`, append-only `jurisdiction_parameters`, `workers.work_jurisdiction` (HR-only through `PUT /api/workers/{pid}`),
and an index on `time_entry_weeks (week_start, minutes, worker_pid)` in place of the partial index fixed at 2,720 minutes. New routes,
HR of the organization, audited by code and key: `GET /api/jurisdiction-profiles`, `POST /api/jurisdictions`, `POST
/api/jurisdiction-parameters`. `rules::working_time` holds no constant. The seed loads an `example` `GB` profile (17 weeks, 48 hours,
11 hours, not read against the Regulations) for the GBP organization. **Not tested:** the 403s under sign-in (no enforcement binary
added); the least-privilege drill (left to CI). **Not done:** `work_jurisdiction` on create; a profile screen.

### Fixed — the expense journey's audit check is not tripped by a hash (WPM-T408)

`a_claim_goes_from_draft_to_reimbursed` checked that the audit trail held no `5500` with a substring test, which a chain hash or UUID can
satisfy by chance (CI run 41182740353). It now looks for the figure as a token of its own. Test code only. **Not done:** two other
substring checks of a figure (`45000`, `000000`) were left; they have not failed.

### Added — the jurisdiction parameter registry and resolver (WPM-T407)

`rules::jurisdiction` (pure): jurisdiction codes and layers, `chain` from the place of work over the organization's recorded parents
(no parent guessed), `REGISTRY` (five parameters: `calendar.week_start`, `holidays.weekend_days` and the three `working_time` limits,
each with a shape, unit and combination rule), `validate`, and `resolve`, which gives a value with every row it came from, `unknown`
(`no_work_jurisdiction` or `not_configured`) or a `conflict`. 14 unit tests, among them two profiles of a different shape and the spec's
registry table held equal to the code. **Not done:** nothing reads it yet: no table, endpoint or rule (WPM-T380 is next); no shipped
entry uses the `union` or `bounded` rules.

### Added — a request test of overtime under a configured contracted day (WPM-T405)

`overtime_counts_from_a_configured_contracted_day`: with `WPM_CONTRACTED_DAY_MINUTES=360`, a full-time worker's 600 regular minutes
give 240 overtime (150 under the example) and a half-time worker's 300 give 120 (75), in `GET /api/workers/{pid}/time-entries` and in
the payslip's gross; the calculate answer says `contracted_day_minutes` 360 and `source: example`. No code changed. **Not done:** a
configured day with configured month minutes.

### Fixed — the Directive's defaults say `unverified`, not `read` (WPM-T404)

The `directive!` origin in `statutory_defaults` is `unverified` (it was `read`), and its reference says the Article was taken in
WPM-T268 from search excerpts of the EUR-Lex text and the Commission's FAQ, not the whole text. This changes `default_from.status` for
`WPM_PAY_INFORMATION_MONTHS`, `WPM_REQUIRE_PAY_RANGE`, `WPM_JOINT_ASSESSMENT_THRESHOLD_PERCENT`, `WPM_JOINT_ASSESSMENT_MONTHS` and
`WPM_PAY_GAP_TIERS` in `GET /api/statutory-defaults`, `reporting_basis`, `threshold_basis` and `remedy_basis`. No status was added, so
the OpenAPI document is unchanged. Tests: a unit test `the_directive_is_not_claimed_as_read`; the statutory-defaults and gap-report
request tests expect `unverified`. **Not done:** the Directive was not read in this change.

### Added — `WPM_AI_ACT_APPLIES_FROM` and `WPM_PAY_GAP_SEX_CATEGORY` in the statutory defaults (WPM-T402)

`statutory_defaults::DEFAULTS` holds 25 settings: `WPM_AI_ACT_APPLIES_FROM` (area `ai_register`, `EU`, `unverified`) and
`WPM_PAY_GAP_SEX_CATEGORY` (`pay_transparency`, `starting_point`). `controllers::ai_register::applies_from` is `pub(crate)`;
`controllers::pay_transparency::sex_category` is new and shared by the gap report and the pay information answer (the value is now
trimmed). Tests: the table-equals-code unit test covers both; the statutory-defaults request test checks both and a set value of each;
`the_report_uses_the_deployers_tiers_and_says_whose_they_are` (a configured tier, two tiers, `none`, a list with a bad entry, an
unmonitored sex category 422, a padded one accepted). **Not done:** the D144 profiles. **Not tested:** the CSV with configured tiers.

### Fixed — the payroll stub's settings are tested (WPM-T401)

`controllers::payroll::tax_stub` and `contracted_day` read through a lookup (`tax_stub_from`, `contracted_day_from`), so the parsing
is unit-tested with a table instead of the process environment. `tax_stub_from` reports `configured` only when a deployer's value is in
force: a non-GBP `WPM_PAYROLL_STUB_CURRENCY` without its own allowance and rate keeps the example and is no longer reported as
configured. Tests: 6 unit tests (valid, blank, invalid and out-of-range values, the currency rule, the contracted day's range) and a
request test (`a_configured_yen_stub_calculates_and_refuses_pounds`: 500,000 yen gross, 40,000 tax, 460,000 net; a GBP worker under the
yen stub is 422). **Not done:** a real tax table. **Not tested:** overtime under a configured contracted day in a request.

### Changed — the seed is not only GBP (WPM-T385, part)

`cargo run -- task seed` adds a second organization of three workers paid in JPY (exponent 0), a JPY requisition and benchmark, and a
KWD (exponent 3) benchmark and benefit plan, beside the GBP organization. The demo's payroll run stays on the GBP organization, since
the stub is written for GBP (WPM-T383). Verified by migrating and seeding a throwaway database and running `scripts/demo-data.py`
against it. **Not done:** the example India and Japan profiles (wait for the D144 registry); no worker paid in a 3-exponent currency.

### Added — whose each statutory default is, and configurable pay-gap tiers (WPM-T384, part)

`src/statutory_defaults.rs` names, for 23 `WPM_*` settings, whose their default is (a D144-shaped jurisdiction code, the source, and
`read`, `unverified`, `example` or `starting_point`); `GET /api/statutory-defaults` (open to any signed-in caller) answers each one's
value in force, whether it was set, the default and `default_from`. The gap report answers `reporting_basis` and the joint assessment
signal `threshold_basis` and `remedy_basis`. `rules::pay_gap::parse_tiers` and `WPM_PAY_GAP_TIERS` (or `none`) replace the Directive's
fixed tiers. `pay_assessment::configured`, `pay_information::answer_months` and `privacy::horizons` are now `pub(crate)`. Tests: 3 unit
tests and a request test. **Not done:** moving the defaults into jurisdiction profiles (waits for the unconfirmed D144 registry); the
`GB` references were not read against the Act's text (they say `unverified`). **Not tested:** the gap report with a configured
`WPM_PAY_GAP_TIERS` in a request.

### Changed — the payroll stub is parameters, written for one currency (WPM-T383)

`rules::payroll::TaxStub` holds the stub's currency, monthly allowance (minor units of that currency), flat rate and working minutes
in a month; `compute_payslip`, `stub_tax_minor` and `overtime_pay_minor` take it, and `rules::workforce::overtime_minutes` and
`contracted_day_minutes` take the full-time day. The deployer sets them with `WPM_PAYROLL_STUB_CURRENCY`,
`WPM_PAYROLL_STUB_ALLOWANCE_MINOR`, `WPM_PAYROLL_STUB_RATE_PERCENT`, `WPM_PAYROLL_MONTH_MINUTES` and `WPM_CONTRACTED_DAY_MINUTES`;
unset, the stub is `TaxStub::example()`, named as the UK's 2025-26 shape and written for GBP. `calculate` answers `tax_stub` and refuses
(422, naming the worker and both currencies, nothing written) a run that would pay anyone in another currency. Tests: 3 unit tests new
or extended, the payroll request test extended and one added. **Not done:** a real tax table; more than one stub per deployment.
**Not tested:** the settings themselves (no test sets them).

### Changed — the default workstation checklist is stored by key (WPM-T386)

`rules::ergonomics::DSE_ITEMS` holds `{key, text}` pairs and says whose list it is (an example in the shape of one regime's
assessment). Migration `000111` adds `ergonomic_items.item_key` and backfills it for rows holding one of the eight default sentences;
new default items store their key and the English text. The worker's assessments and the issues report answer `item_key` (the stored
key, else the key of a default sentence held word for word, else `null` for a custom item). Tests: 4 unit tests, the request test
extended (keys, custom item, an old-style row). **Not tested:** the backfill on a database with pre-migration rows; `down`.

### Changed — no one country's postcode or phone digits (WPM-T382, proposed WPM-D152)

`rules::contact_details::validate_postcode` no longer holds a postcode to 12 ASCII letters, digits, spaces and hyphens: any text of up to
20 characters with no control character is taken. A telephone number's 5 to 15 digits may be ASCII, full-width (`fold_width`) or any of
the 31 Unicode decimal digit sets in `DIGIT_ZEROS` (`digit_value`, `phone_digits`), for contact details and for emergency contacts
(`rules::emergency::phone_ok`); the value is still stored as typed. The country error names no country (it said "such as GB").
Tests: 2 new and 2 extended unit tests. **Not done:** the address order per country, a normalised stored number and a country picker
are proposed WPM-D152's questions and were not built.

### Changed — the duplicate check compares the whole name, in any script and order (WPM-T381, WPM-R136)

`rules::duplicates` no longer splits `display_name` into a first and a last word for the matcher (`split_name` is gone). `name_tokens`
folds the name (NFKC, lower case, punctuation as boundaries, diacritics dropped only in Latin, Greek and Cyrillic, Arabic and Hebrew
optional vowel marks dropped) and `name_similarity` compares the tokens in any order: the same letters without spaces score 1, one word
against several lists no one, otherwise a best-pair alignment weighted by letters. The worker number is still the matcher's rule. **API
change:** `POST /api/workers/possible-duplicates` answers `breakdown: {name, worker_number}` instead of the matcher's five name, birth
and contact fields (no UI calls it). `unicode-normalization` is now a direct dependency (it was already in the build). Tests: 16 unit
tests (8 new: Latin, Greek, Cyrillic, Han, katakana, Arabic, Devanagari and Bengali names, family name first, with and without spaces,
particles, one-word names, symmetry). **Not done:** transliteration across scripts; the matcher's English nickname table is no longer
applied to this check.

### Added — the ISO 4217 minor-unit table; unknown currency codes are refused (WPM-T400, WPM-D151)

`src/rules/currency.rs` holds `MINOR_UNITS` (the active ISO 4217 codes and their exponents, the same entries as the sibling project
portfolio management and contact relationship management services' tables) with `exponent`, `is_known` and `check`, and
`Problems::require_currency` / `currency_opt` use it. A currency that is not three capital letters in the table is now refused with 422
on an expense claim, a plan budget, the plan cost, pay-range and pay-transparency queries and a contractor's rate (each checked only the
shape before), and on a worker's salary (create and update), a requisition's and a hire's salary, a benefit plan and a benchmark (which
checked only that it was not blank, or nothing). `XAU`, `XDR` and `XXX` are not in the table. Amounts are unchanged: the API never
scaled them and still does not. Tests: 6 unit tests and 1 request test (HUF, IDR, COP, IQD, PKR taken; `ZZZ`, `XAU`, `jpy` refused).
**Not done:** codes already stored outside the table are not looked for, and no stored amount is rewritten (see the root changelog for
what an operator checks). **Not run locally:** `chaos`, Keycloak, `verify-db-roles.sh`, the enforcement binaries.

### Fixed — two no-figure checks are not tripped by a random id (WPM-T398)

The request tests that check a notification carries no amount (`expenses`, `pay_positions`) now blank UUIDs and timestamps first:
CI failed once when "5500" occurred inside a claim's random UUID. Test-only; the full request suite was run by CI, not locally.

### Fixed — a reused peer event id is a repeat only for its own pool, programme and month (WPM-T397, WPM-D148)

`POST /api/capacity/peer-demand` looked for a repeat of `peer_event_id` across every `ppm` claim, so a caller who reused an id was
answered `duplicate` with another claim's pid and status, even a claim in another organization. It now checks the body, resolves the
pool under the caller's scope (refusals unchanged), and looks for a repeat only among the claims of that pool, programme and month; the
same id for another key is a new event there. Migration `m20261030_000110_peer_event_per_key` moves the unique index
`programme_demands_peer_event` from `(source, peer_event_id)` to `(pool_pid, programme_ref, month, source, peer_event_id)`. PPM's ids
name the key, so PPM is unaffected. **Not verified:** the migration's `down` through the migrator (its SQL was run in a rolled-back
transaction); `chaos`, Keycloak and the least-privilege drill were not run locally; PPM's sender against WPM.

### Changed — dependencies (WPM-T389)

`cargo update` took 37 compatible updates and added 2 crates (`arrow` 60.1, `aws-lc-rs` 1.19, `tonic` 0.14.9, `wasm-bindgen` 0.2.130 and others);
the declared minimums move to what the lockfile already held: `loco-rs` 1.2.0, `tokio` 1.54, `uuid` 1.29 (and in `entity-ref`),
`redis` 1.8. `cargo upgrade --incompatible allow --dry-run` found no newer breaking line for any direct dependency. The migration
crate and `entity-ref` declare `rust-version = "1.97"` (spec/rust-msrv-n-minus-2: stable is 1.99.1). **The service still declares
1.99**: it compiles on 1.97 (`cargo +1.97 check --all-targets --ignore-rust-version`), but the published matcher 0.1.0 declares 1.99,
so a 1.97 build would be refused until a matcher declaring 1.97 is published (WPM-T390). The `Containerfile`'s Rust and Debian base
images and `compose.test.yaml`'s Postgres 18 and Redis 8 images are on new digests of the same tags.

### Added — a lean worker list, and the list audits the salary it carries (WPM-T388, WPM-R216, WPM-D147)

`GET /api/workers?fields=pid,department,person_ref` returns only the named fields of each row (an allowlist of 20; an unknown name is
`422`); absent, the whole record as before. Policy, scope, paging and the mask are unchanged. A list that carries an unmasked salary now
writes a `salary_read` audit row per such worker (`"via": "list"`, no figure) before answering, as the single read does. **Not done:**
the whole record is still the default. **Not verified:** CRM's teams import asking for the lean list (CRM's change); a 500-row salaried
page's audit cost.

### Changed — the peer can withdraw a demand figure, and an older event no longer overwrites a newer one (WPM-T387, WPM-R215, WPM-D146)

`POST /api/capacity/peer-demand` takes `fte_centi: 0` to withdraw the `ppm` claim for that pool, programme and month (closed, last
figure kept, `peer_withdrawn_at` set; an active claim stops counting and its start decision is kept), and an optional `sent_at`
(RFC 3339): an event older than the last applied one is ignored. The answer gains `outcome` (`recorded`, `updated`, `reopened`,
`withdrawn`, `already_withdrawn`, `nothing_to_withdraw`, `stale`, `duplicate`) and `status`; `pid` is `null` when there is no claim.
Migration `000109` adds `programme_demands.peer_sent_at` and `peer_withdrawn_at`. **Not done:** a withdrawal that overtakes its own
figure stores nothing, so the figure arriving second is recorded; an event without `sent_at` is applied in arrival order as before.
**Not verified:** PPM's sender against WPM.

### Added — a check that the pure core names no country, and second-profile tests (WPM-T369, done in part)

`src/jurisdiction_neutrality.rs` (test-only): every identifier and string literal in `src/rules/` is checked against country and
region names, single-jurisdiction law and body names, and upper-case country codes; comments are not checked. 27 allow-list entries,
each with a reason; a stale entry fails; 4 tests, including a planted name. `src/rules/second_profile.rs` (test-only): 10 tests that run
collective consultation, holiday generation, retention horizons, joint pay assessment, the pay-information period, pay-gap tiers,
flexible working, resignation notice and the currency checks with a synthetic second profile of another shape. 1,026 unit tests (was
1,012). **No behaviour changed.** **Not done:** the working-time constants, the holiday weekend (Saturday and Sunday) and the payroll
stub take no profile (WPM-T380, T379, T383); the check is lexical and catches only the names on its lists.

### Changed — a hire or an ending tells a webhook subscriber who (WPM-T372, proposed WPM-D145)

`worker_hired`, `worker_terminated` and `worker_retired` deliveries gain `data`: exactly `person_ref`, `organization_ref` and
`effective_on`, plus `from` and `to` for an ending. Other kinds are unchanged; so is the signature. Migration `000108` adds
`webhook_deliveries.data`, allowed by the schema for those three kinds only and not shown in the delivery log. **An existing
subscriber to those kinds now receives a fifth field.** **Not verified:** CRM's receiver; `scripts/check-webhook-flow.py` was not run;
WPM-D145 awaits the product owner's confirmation.

### Added — people-impact for a programme (WPM-T361)

`GET /api/capacity/people-impact?programme=thing:<uuid>` (optional `ends_on`, `months`) and `rules::people_impact`: counts only, under
the caller's scope, audited. The people whose post the programme funds by pool; the fixed-term and contract engagements among them
ending before `ends_on`; the over and unknown pool-months it holds a counted claim in. Each part is known or `unknown` with a reason:
WPM holds no programme end date, so without `ends_on` the second part is unknown, never zero. A count of people under ten is hidden
and there is no total. **Not verified:** PPM's call to it (being built); a caller in two organizations was not tested. `cargo fmt`
also reformatted two lines of `tests/enforcement_what_if.rs` that were already unformatted.

### Added — applicant subject access, and an appraisal's invitations swept with it (WPM-T353)

`GET /api/candidates/{pid}/subject-access` (privileged, audited) gives an applicant their record, applications, interviews with the interviewers' notes, assessments and results. The retention sweep now deletes an appraisal's nominations and responses before the appraisal, which they used to outlive; `appraisal_nominations` is on the retention schedule. The inventory's three stale exemptions are gone.

### Added — names for a contractor's supplier and contact (WPM-T358)

`GET /api/workers/{pid}/contractor-details` shows `supplier_name` and `supplier_contact_name`, best-effort through the existing display-name client: `null` when unknown, nothing stored.

### Added — what a linked pool gives its peer, and unknown demand (WPM-T365, T366)

`GET /api/capacity/peer-supply`: supply by month, hidden where fewer than five workers make it up. **Fixed:** a linked pool its peer had said nothing to counted zero demand and showed as fitting; it is now unknown in every month, and a what-if cannot make it fit.

### Added — a pool can be linked to a peer's pool (WPM-T363, T364)

`PUT /api/skill-pools/{pid}/peer-link`, `POST /api/capacity/peer-demand` and `programme_demands.source`. Standalone, nothing changes; linked, the pool counts the peer's demand claims and not its own, never both, and unlinking returns it to its own at once. Migration `000107`.

### Added — the capacity what-if (WPM-T158)

`POST /api/capacity/what-if` and `rules::capacity::what_if`: what a proposed change to a programme's demand does (pool-months that become or stop being over-committed, the constraint pool before and after, the earliest start that fits). Reads and computes; stores nothing; names no one; `unknown` where a partner has not answered or the organization has no pools. With `programme_new_end` it also counts, per pool, the fixed-term and contractor engagements still running that end before it (WPM-T159): a count under five is hidden, zero is shown, and there is no total.

### Added — bridges to the sibling apps (WPM-T355 to T357)

`worker_hired` (now also for a worker created directly), `worker_terminated` and `worker_retired` carry `person_ref`, `organization_ref` and `effective_on` (`rules::bridge`); migration `000106` adds `supplier_contact_ref` to contractor details; `POST /api/bridges/overlap` answers, for up to 500 `person:` references the caller holds, whether each is a worker today. References and aggregates only; the PPM half is specified and unbuilt (`spec/cross-app-bridges.md`).

### Added — a checked personal-data inventory (WPM-T353)

`tests/personal_data_inventory.rs` and the generated `spec/governance/personal-data-inventory.md` (66 person-keyed tables). Found and fixed: weekly time totals and organization memberships were never erased, and three tables were missing from the subject-access export; an onboarding waiver reason survived erasure. Erasure gains four statements (appended) and the audit counts four keys.

### Added — small-cell suppression as one rule (WPM-T349)

`rules::suppression::{visible, with_total}`: the floor written once, with complementary suppression so a hidden cell cannot be found by subtracting from a shown total (checked on about 78,000 small tables), and a test that fails when another rule file writes its own floor comparison. Seventeen files still hold their own copy and are listed to be moved.

### Added — single-use link tokens (WPM-T348)

Migration `000105`, `rules::link_token` and `models::link_tokens::{issue, consume, purge_expired}`: a link token is 32 random bytes shown once, stored only as its SHA-256 hash, bound to a purpose, expiring, and consumed by one atomic update. Every refusal looks the same to the caller; the reason goes to the audit trail. No consumer yet.

### Added — the holiday calendar (WPM-T346)

Migration `000104`, `rules::holiday` and `GET /api/holiday-regions`, `GET`/`POST /api/holidays`, `POST /api/holidays/generate`: public holidays generated from a region's rules (fixed dates, nth or last weekdays, Easter offsets, weekend substitutes), repeatable, with hand-added days kept. Packs for `GB-ENG`, `US` and `DE` are unverified examples.

### Added — absence categories (WPM-T345)

`rules::absence_category` and `GET /api/absence-categories?pay=`: each kind of leave is paid, unpaid or by policy, with its balance and reason rule; `public_holiday` is a new kind (paid, no balance). No category for a condition or for workplace stress (WPM-D73, WPM-D121).

### Added — assignments (WPM-T310, WPM-T311 in part)

Migration `000101`: `assignments` (title, department, location, optional categories where `NULL` is unknown, the FTE the contract says, the days it runs; one open primary per
worker by a partial unique index), one primary back-filled per existing worker, and two triggers on `workers` so older writers keep working (a new worker gets a primary; an edit to
title, department, location or FTE corrects the open primary in place; a termination date ends what is open). `GET` and `POST /api/workers/{pid}/assignments` and
`POST /api/assignments/{pid}/change` (ends one the day before and starts another; a primary change writes through to the worker row). Migration `000102` and `GET`/`POST /api/category-vocabulary`: per-organization category vocabularies (none shipped); a job role and staff group that the vocabulary says disagree are a `422`.
Migration `000103`, `GET`/`POST /api/cost-centres`, `/api/cost-centres/{pid}/close` and `/api/cost-centres/unmatched`: the cost centre register; an assignment's `cost_centre` must be open on its effective day.
`rules::coding` is the pure core for financial and subjective coding.
`rules::assignment`, `rules::service`,
`rules::mandatory_learning` and `rules::padr` are the pure cores for T310, T313, T314 and T317. Assignments are in the subject-access export and erased with the person.

### Added — SFIA and SFIAplus imports, native levels and pointers (WPM-T180 to T185)

Migrations `000096` to `000100`: framework licence record (`version`, `redistribution` open/internal_only/unknown, holder, reference, check date; `rules::framework::publishable`),
`sfia_skills` and `sfia_skill_levels`, `job_level_frameworks` and `job_level_levels`, native level columns on `worker_skills` and `source_framework` on requirements, and
`sfiaplus_resources`. Tasks `import_sfia` (`file:`, `levels_file:`) and `import_sfiaplus`, each refusing a missing `licence_checked_on`. `PUT /api/workers/{pid}/skills` and
`PUT /api/role-profiles/{pid}/requirements` take `framework` + `framework_level`; reads show `mapping`, `native_description` and `source_framework_name`. New:
`GET /api/sfia/skills`, `GET /api/sfia/skills/{code}`, `POST /api/role-profiles/from-sfia`; the job-level routes read stored ladders beside the coded one; the training
plan and skill gaps carry `sfiaplus_pointers`. `GET /api/capability-frameworks` shows version, redistribution, holder and check date.

### Added — the information pack for bargaining (WPM-T176), the consultation register and its timeline (WPM-T175), collective agreements (WPM-T174), recognised bodies and bargaining units (WPM-T173), consultation rules (WPM-T172), a guard (WPM-T171)

`GET/POST /api/recognised-bodies` and `GET/POST /api/recognised-bodies/{pid}/units` (HR): a union, works council or staff forum the organization recognises, with a contact **role**, and the units it covers as rules over department, location, employment type and job title. Coverage is a count from the floor and never a list; no member or representative is held (WPM-D68). Collective agreements hang off a unit as dated, sourced, versioned reference data (`/api/bargaining-units/{pid}/agreements`); which apply to a worker is derived from the unit rules, for HR and payroll, and names no body (`/api/workers/{pid}/collective-agreements`). `GET /api/bargaining-units/{pid}/information-pack` gives a body the aggregates for its unit (counts from the floor, complementary suppression, a unit under the floor gives nothing, no name or salary); reading it is logged. `/api/consultations` is the register (a proposal as counts and dates, the body, topics, a document reference, dates and outcome; no attendee or minute) and its timeline reads `rules::consultation` (pure, GB and EU example profiles, the deployer's to confirm) with any longer period an agreement sets. `tests/no_union_membership.rs` fails the build if anything names membership or representative status.

### Added — a manager's count of team equipment (WPM-T308)

`GET /api/workers/{pid}/team-equipment-count`: how many direct reports hold equipment, from the floor, never which items or who. A panel on `/me`.

### Added — MCP audience binding (WPM-T307)

With `WPM_MCP_RESOURCE` set, `POST /mcp` refuses a bearer token whose audience is not that URL (`401`, with the metadata pointer). Set `WPM_TOKEN_AUDIENCE`
(or the Keycloak audience) to the same URL. Unset, nothing changes.

### Changed — lockfile and advisory policy (WPM-T305)

`cargo update` (26 compatible updates, including `tokio`, `redis` and `uuid`); `compose.test.yaml` starts Redis 8. `deny.toml` keeps one accepted advisory (`unsafe-libyaml`, unmaintained, via Loco) and drops eleven that no longer match anything, so they fail the build again if they return. `cargo deny check` and `cargo audit` pass.


### Changed — the wellbeing reminder stays until it is answered (WPM-T247)

`GET /api/workers/{pid}/wellbeing-prompts` no longer writes: it used to mark the one multi-dose reminder as sent while serving it, so a prefetch or retry used it up. The reminder now stays on the list until the worker answers it, and answering it marks it sent.

### Fixed — course-catalogue changes are audited (WPM-T246)

`POST /api/skills/{pid}/courses`, `DELETE /api/skill-courses/{pid}` and `PUT /api/skills/{pid}/training-hours` now record who made the change, in the same transaction as the change.

### Changed — upline, downline, reports and dotted-line read only the people they need (WPM-T244)

`GET /api/workers/{pid}/upline`, `/downline`, `/reports` and `/dotted-line` gave the same answers after reading every worker; at 200,000 workers that took 0.55 s a request. They now follow the chain, so the cost grows with the team, not the organization. `downline` and `reports` list at most `limit` people (default 5,000, at most 20,000), nearest first; the summary and `total` count everyone and `truncated` says whether the list is whole.

## [0.1.3] - 2026-10-21

One organization of 200,000 workers now answers every measured view within 2 seconds at the 95th percentile with eight connections and no failed request (WPM-R142; method and numbers in `BENCHMARKS.md`).

**Upgrade notes:**

- Database: migrations `000078` (`time_entry_weeks`, kept by a trigger on `time_entries`, backfilled from existing entries) and `000079` (a partial index on `deleted_at` for every soft-deleting table) run on start. On a large database the backfill and the indexes take time and the backfill holds writes to `time_entries`; run them in a quiet window.
- `GET /api/learning/mentorship-overview` names the newest 200 unpaired workers (`unmatched_limit`, at most 1,000) and always gives `unmatched_total`; it is no longer a complete list.
- `GET /api/org-chart` returns at most 5,000 people, roots first (`limit`, at most 20,000); `GET /api/org-chart/size` gives the total.

### Changed — every view holds 200,000 workers (WPM-T243)

Skill gaps, training demand, contingent share, programmes, capability, capability analysis, the skills matrix, training analytics, ergonomics and the retention report count in the database or read ids in batches of 5,000. Four of them failed outright at 200,000 workers (over Postgres's 65,535-parameter limit). Answers are unchanged apart from the two bounded lists above.

### Added — a weekly rollup for working time (WPM-T240)

`GET /api/workforce/working-time` reads `time_entry_weeks` to find the weeks that could breach the limit, then sums the exact window; answers are unchanged.

### Added — escalations on the CEO dashboard (WPM-T242) and CPD requirements can be corrected or withdrawn in the UI (WPM-T241)

### Changed — the workforce overview and metrics are counted by the database (WPM-T237)

`GET /api/workforce-intelligence/overview`, `/metrics` and `/insights` give the same answers; at 50,000 workers they went from about 600 ms with failed requests to 50 to 270 ms with none.

### Changed — the CPD overview counts in the database (WPM-T236)

`GET /api/cpd/overview` gives the same answers without reading every worker and entry into memory.

### Added — escalations of a breached tolerance (WPM-T235)

`POST /api/workforce-plans/{pid}/escalations` takes an amber or red dimension to level 1 (`plan_owner`); `POST /api/escalations/{pid}/raise-level` goes up to `board` then `executive`; `POST …/decide` (an administrator of the organization) closes it with a decision and a note. `GET /api/escalations?organization=` lists the open ones. The tolerances view gains `escalation` per dimension and `breaches_without_escalation`. Migration `000077`.

## [0.1.2] - 2026-10-20

This release is signed (cosign, keyless) and carries SLSA build provenance; both are checked by the release workflow before the GitHub release is created, and the commands to check them yourself are in `spec/production-readiness.md`. `workforce-planning-management-migration` is released at the same version; `workforce-planning-management-matcher` stays at 0.1.0.

**Upgrade notes** (each is detailed below):

- Database: migrations `000075` (`cpd_entries.course_ref`) and `000076` (`plan_tolerances`) run on start; both only add.
- A bearer token whose lifetime (`exp` minus `iat`) is over `WPM_MAX_TOKEN_LIFETIME_SECONDS` (default 86400) is refused. A provider that issues longer tokens needs the setting raised.
- The request log format changed: loco's `http-request` span with `http.uri` and `http.user_agent` is gone, replaced by a line with `request_id`, `method`, `route`, `status` and `latency_ms`. A log search or alert on the old fields needs updating.
- The plan forecast and cost views answer `422` when they would read more than `WPM_MAX_ORG_WORKERS` workers (default 10,000).
- Every container image used by CI, the compose files and the Stalwart image is pinned by digest.

### Added — tolerances on a workforce plan (WPM-T234)

`GET /api/workforce-plans/{pid}/tolerances` and `PUT|DELETE …/tolerances/{dimension}`: the largest deviation allowed in `time` (calendar days), `cost` and `resources` (basis points) and `risk` (roles), and a red, amber or green status for each and overall, with the deviation and its basis. An unknown deviation is `unknown`, never green. The alignment view gains `succession_plans_in_plan_departments`. Migration `000076`.

### Added — CPD requirements can be corrected; progress has a pace (WPM-T233)

`PUT|DELETE /api/cpd-requirements/{pid}`. Each requirement in `GET /api/workers/{pid}/cpd-progress` gains `pace` (`status`, `days_left`, `needed_per_30_days`, `expected_by_today`, `basis`), a straight-line comparison that says it is one.

### Added — links to the learning management system (WPM-T232)

`WPM_LMS_COURSE_URL` (a `https` template with `{course}`) turns a course URN into a link: `lms_url` on CPD entries from the learning system, training enrolments, learning-path steps, skill courses and cutover roles. Unset means `null`. Migration `000075` adds `cpd_entries.course_ref`.

### Changed — views read in pages and batches (WPM-T196, WPM-T230)

`GET /api/directory` searches, orders and pages in the database; `GET /api/capacity` reads workers in batches and adds up the supply; the plan forecast and cost views read only the departments the plan names. Answers are unchanged. The plan views answer `422` when they would read more than `WPM_MAX_ORG_WORKERS` workers (default 10,000). **Upgrade note:** a plan over 10,000 workers loses its forecast and cost until the setting is raised; measure first with `scripts/load-test.sh`. `controllers/capacity.rs` and `controllers/planning.rs` are split into directories (no route changes).

### Changed — request log (WPM-T197)

**Log format change:** loco's request logger (`http-request` span with `http.uri`, `http.user_agent`) is replaced by a line with `request_id`, `method`, `route`, `status` and `latency_ms`. A log search or alert keyed on the old fields needs updating. New `GET /api/audits/export` (JSON Lines, privileged).

### Added — token lifetime limit and least-privilege database roles (WPM-T199, WPM-T200)

A bearer token whose `exp - iat` is longer than `WPM_MAX_TOKEN_LIFETIME_SECONDS` (default 86400; `0` or `off` for none), or that has no `iat`, is `401`. **Upgrade note:** a provider that issues tokens longer than 24 hours needs the setting raised. `postgres-roles/roles.sql` creates `wpm_migrator` and `wpm_app`; the service needs nothing new to run as `wpm_app`. The test profile reads `WPM_TEST_FRESH_SCHEMA` and `WPM_TEST_TRUNCATE` (default on).

### Added — chaos testing (WPM-T229)

`tests/chaos.rs` puts a fault-injecting proxy between the app and Postgres (reset, silent, slow) and runs a seeded random monkey during writes. It checks that failures are quick, plain `5xx`s that leak nothing, that writes are all-or-nothing, and that the service heals. Seed printed; `WPM_CHAOS_SEED` replays. New CI step.

### Added — possible-duplicate check (WPM-T228)

`POST /api/workers/possible-duplicates` lists existing workers a new hire might already be, using the published `workforce-planning-management-matcher`. Read-only; names and worker numbers only; a name alone is `review`, only a shared worker number is `match`.

## [0.1.1] - 2026-10-19

First release with the fixes below: 0.1.0 still sent `X-Powered-By`, and its container image had no OCI labels. `workforce-planning-management-migration` is released at the same version.

### Removed — the unused vendored `crates/authentication-verifier`

- The build has used crates.io 0.9.1 since the switch; the directory was dead weight. `entity-ref` stays vendored. Current-state docs that said both shared crates were vendored now say what is true (history entries are unchanged).

### Added — OCI labels on the image

- The `Containerfile` takes `VERSION` and `REVISION` build arguments and sets the `org.opencontainers.image.{title,description,source,licenses,version,revision}` labels. The release workflow passes the crate version and the commit, and fails before pushing if the image's labels disagree with the crate version, the tag or the commit. The builder stage never had git, so nothing was dropped.

### Fixed — no `X-Powered-By` header

- `server.ident: ""` in every config removes loco's `X-Powered-By: loco.rs`, the one OWASP ZAP baseline finding (rule 10037). `tests/security.rs` now asserts the header is absent on every checked route (it failed before the config change).

### Added — Redis for the local test run

- `compose.test.yaml` starts Redis 7 beside Postgres under Podman (port override `TEST_REDIS_PORT`), matching CI. With `WPM_TEST_REDIS_URL` set, the Redis shared-cache tests run (5 pass, including password and TLS) instead of skipping. Docs that called `authentication-verifier` vendored, or the MSRV 1.96, are corrected.

### Changed — ready to package for crates.io

- `migration` is now `workforce-planning-management-migration` (library name still `migration`) with a README, and is publishable; the
  `migration` name on crates.io belongs to another project. `entity-ref` (0.2) carries a version next to its path; `authentication-verifier`
  now comes from crates.io (0.9.1; the vendored copy under `crates/` was identical and is no longer used by the build). The package now ships `config/` and the changelog
  beside `src/` (the service reads `config/<environment>.yaml` at start). Not yet published.

### Changed — dependencies

- `sha2` 0.10 → 0.11 and `prometheus` 0.13 → 0.14, and the lockfile brought up to date within the declared ranges (127 packages). The ZAP
  baseline action is 0.15.0. Verified: all targets compile; 562 unit tests, the 95 request tests and every enforcement binary pass against
  PostgreSQL. Not run: the Keycloak and Entra suites (they need containers).

### Changed — the crate, the binary and the databases are named `workforce-planning-management`

- The package, the `[[bin]]` and `default-run` are now `workforce-planning-management` (was `…-service`); the Rust crate path is
  `workforce_planning_management`. The default database names drop `_service`: `workforce_planning_management_development`, `_test`
  and `_demo`. An existing local database is renamed with `ALTER DATABASE workforce_planning_management_service_development RENAME TO
  workforce_planning_management_development;` (and the same for `_test` and `_demo`), or `DATABASE_URL` is set to the old name.
  The directory `workforce-planning-management-service-with-rust` is unchanged. Container releases build and push with Podman.

### Changed — the planner shows conversion plans (WPM-T164)

- Each department of `GET /api/workforce-plans/{pid}/forecast` carries `conversions`: `agreed` (approved plans to convert) and `hoped`
  (proposed), each a headcount and FTE. Aggregate, naming no one; neither changes the projected supply.

### Changed — cutover reasons as data, key-person for one organization (WPM-T118 follow-up)

- Each cutover check now also carries `details`: its reasons as `{code, params}`, in the same order as the English `reasons`, so a client can
  say them in its own language. `GET /api/workforce-intelligence/key-person` and `/named` take `?organization=` (outside the caller's scope
  is `404`).

### Added — cutover readiness (WPM-T117)

- `cutovers`, `cutover_roles`, `cutover_pools` (migration `000073`) and `GET /api/cutovers/{pid}/readiness`: trained staff per required
  role at the site, hypercare cover from the on-call rota over the window, and key-person risk in the pools the cutover depends on;
  each `ready`, `at_risk` or `unknown` with reasons, the worst overall, an unknown never ready, no one named, and the go/no-go left to a
  human. 558 unit and 95 request tests.

### Changed — cutover readiness follow-up (WPM-T117)

- Key-person risk is read at the site; a site is matched by name and aliases (`site_aliases`, migration `000074`) without case or
  punctuation; a role refuses an unknown course and a renamed one makes the check unknown; planning is for an administrator; an
  at-risk cutover opens a `cutover_at_risk` early warning. New enforcement binary `enforcement_cutover`. 561 unit and 95 request tests.

### Added — monthly oversight pack and the partner role (WPM-T116)

- `oversight_packs` (migration `000071`, append-only by trigger): `POST /api/oversight/packs` freezes the oversight status and a
  capacity view with no person in it; `GET /api/oversight/packs` and `/{pid}` return the stored payload, identical for every
  audience. New membership role `partner`: a caller who holds only that role may read packs in their scope and nothing else, and
  write nothing. Follow-up: the pack carries key-person counts and governance totals; `oversight_pack_freeze` task (idempotent per month); withdrawal of a mistaken pack (migration `000072`, a separate mark); a partner can read `/api/me/organizations/scope`; the free-text deciding body is left out; freezing and withdrawing are for an administrator. 548 unit, 94 request tests and a new enforcement binary.

### Added — early warning and time to report (WPM-T115)

- `early_warnings` (migration `000070`): a pool over-committed in the next six months, or an oversight measure in breach for the last
  complete month, opens one warning dated by the first sweep that saw it, closes when it stops, and tells the HR administrators with
  a reference-only `early_warning` notification. `POST /api/early-warnings/sweep`, `GET /api/early-warnings`, `POST
  /api/early-warnings/{pid}/acknowledge`, and the daily task `early_warning_sweep`. Time to report (the longest calendar days to
  acknowledge; null while any is open) is a fourth derived oversight measure. 546 unit and 92 request tests.

### Added — derived workforce measures for the oversight criteria (WPM-T114)

- A measure may be `derived`: it names `turnover_rate`, `contingent_share` or `overcommitted_pools` and takes that computation's unit.
  The status computes the months a sustain rule needs and returns them as `derived_values`; a month the data cannot speak for is
  `null` and is never a pass. A derived measure takes no entered reading. `GET /api/oversight/derivations` lists the definitions.
  Migration `000069` adds `derivation`, paired with `origin` by a CHECK. Single points of failure and governance hours are not
  derived (neither is dated); the candidate measures are defined in `spec/workforce-measures.md` and not built. 541 unit and 91 request tests.

### Added — oversight levels, positions, criteria, measures and readings (WPM-T113)

Migration `000068`. `POST /api/oversight/levels|positions|criteria|measures`, `PUT /api/oversight/measures/{pid}/readings`, `DELETE`
for levels, criteria and measures, and `GET /api/oversight/status?organization=`: the organization's own scale, its recorded
positions, and for the criteria of the level it is at, whether each sustain rule is met as of the last complete month. A reported
value needs an evidence note and a source document; the service never changes a level. The seed task adds a scale labelled synthetic.

### Added — the sustain rule for oversight criteria (WPM-T112)

`rules::oversight` (pure, no route yet): a measure meets its threshold, in a stated direction, for N consecutive periods; a criterion
is met when every linked measure is. A `null` or missing reading breaks the run and the verdict says which period and why; the rules
never output a level change.

### Added — key-person risk (WPM-T108)

`GET /api/workforce-intelligence/key-person`: for each skill marked critical on a role profile, the employed holders at the highest
critical minimum, their qualified backups and ready successors, and a status (`no_holder`, `single_point_of_failure`,
`covered_single_holder`, `shared`), overall and per department. Counts only. `GET .../key-person/named` gives the sole holder of each
single point of failure by worker number: HR only, audited.

### Added — the governance load register (WPM-T111)

Migration `000067`. `GET/POST /api/governance-commitments`, `PUT/DELETE /api/governance-commitments/{pid}` and
`GET /api/governance-commitments/load`: recurring commitments of a **role** (meeting, review, return, self-assessment; frequency;
minutes; people who take part), and the hours a month they absorb per role and for senior roles. An estimate, not a timesheet; no
person is recorded; scoped to the organization; every write is audited.

### Added — the conversion lever in workforce plans (WPM-T110)

A department with a shortfall and contract FTE today is offered `convert_contingent`; each forecast row carries `contract_fte_now`
(contractors and fixed-term staff apart). The funding horizon stays in the HR-only contingent view.

### Added — a mail server for the demo (WPM-T224)

`compose.yaml` runs Stalwart (`deploy/stalwart`) as a catch-all sink for `wpm.test` that refuses to relay; the demo configuration reads
`SMTP_HOST` and `SMTP_PORT` (defaults unchanged). `scripts/demo-mailbox.py` sends a test message and reads the inbox.

### Added — programme, FTE and basis on demand lines and requisitions (WPM-T140)

Migration `000066`. A demand line carries a programme, an FTE target (unknown when not stated) and a basis with an end date; a
requisition carries a programme, a basis and an expected duration; a hire carries the basis and the end date onto the worker. The forecast
projects each basis on its own terms and reports demand and supply by basis, FTE, and demand by programme; shortfall levers add a
fixed-term hire and a contractor. With no permanent staff, supply no longer waits for an attrition rate.

### Added — programme roll-up (WPM-T141)

`GET /api/workforce-intelligence/programmes` (HR only, audited): per programme and month, FTE funded, the contractor and fixed-term share,
engagements ending and funding ending. A programme under the floor is left out, a figure for one to nine people is withheld, and no total
across programmes is given.

### Added — snapshots by basis, the contingent trend and the named lists (WPM-T139, WPM-T109, WPM-T142)

Migration `000065` adds contractor and fixed-term headcount and FTE to the headcount snapshots (older rows stay unknown). The contingent
view gains a `trend` (insufficient_history until three usable dates span 60 calendar days) and `GET /api/engagements/contingent-list?list=`
names the people behind each engagement figure by worker number (HR only, audited).

### Added — contingent workforce view, engagement figures (WPM-T142)

`GET /api/workforce-intelligence/contingent` gains an `engagements` object: engagements ending in 0–30, 31–60 and 61–90 calendar days
(separate bands, never running totals), past their end with no decision, extended more than twice, and contractors engaged longer than
24 calendar months. A count of one to nine is withheld, zero is shown, and no total is given. The two thresholds are constants.

### Added — idempotency keys (WPM-T222)

A request that changes something and carries an `Idempotency-Key` runs once per caller: the response of a success is kept for one calendar
day and returned again (with `Idempotent-Replayed: true`) for the same request; the same key with a different request is `422`; a repeat
while the first runs is `409`; a failure is not kept. Migration `000064`. The OpenAPI document gains `components` (the key parameter, the
replay header, the `409` and `422` answers and schemas for the funding and contingent answers) and the key on every operation that changes something.

### Added — contingent share and funding horizon (WPM-T109, part)

`GET /api/workforce-intelligence/contingent` (HR only, audited): the share of FTE that is contractor and that is fixed-term, each
apart, and for the next twelve months the people whose funding ends in each month (and those whose funding has already ended).
Aggregate only. The department breakdown shows only when every department reaches the small-group floor; a month with some but
fewer than the floor is withheld, and no total is given, so a withheld figure cannot be worked out.

### Changed — the cache is Redis in production (WPM-T217)

`cache: kind: Redis` with `REDIS_URL` in production (optional: unset, it is in memory with a warning) and the demo; `rediss://` works (TLS added to the Redis client, the rustls provider chosen at boot); development and tests stay in memory. Only non-personal lookups
are cached (organization and course names, ESCO searches), every call fails open, and a plaintext `redis://` to another host
stops a production boot unless `WPM_ALLOW_PLAINTEXT_REDIS=1`. **Fixed:** a database host such as `127.0.0.1.example.com` was
treated as local and skipped the TLS requirement.

### Added — post funding beside the contract end (WPM-T161)

`/api/workers/{pid}/funding` (migration `000063`): the funding kind, programme and end date, compared with the contract end; HR only,
checked by the handler itself. Conversion-plan changes are now taken under a row lock, and a lost race on a second open plan answers 422.

### Added — conversion plans (WPM-T162, T163; part of T164)

What a person intends for a fixed-term, contractor or intern engagement: convert, extend, end or undecided (migration `000062`,
`/api/workers/{pid}/conversion-plans`, `/api/conversion-plans`). Proposed by the line manager or HR and approved by someone else;
one open plan at a time; no pay figure; HR-only reads; audited without the reason; exported and erased with the worker. Approval
records the engagement decision; marking a conversion done makes the worker permanent in one transaction. The end-of-engagement
reminder names the plan's status and review date, never its reason.

### Added — end-of-engagement reminders and decisions (WPM-T138)

The task `engagement_end_reminders [days_ahead:N] [as_of:YYYY-MM-DD]` (default 60 calendar days; run it daily) tells the manager
and HR once about each engagement that is ending, and about one that has ended with no decision; no rate or supplier is in the
notification. `POST /api/workers/{pid}/engagement/decision` records extend, convert or end against the end date it settles.
Migration `000061`. The OpenAPI document again lists the engagement routes of WPM-T137, which a mis-sync had dropped.

### Added — workplace health requirements, off by default (WPM-T214)

Whether a worker meets a requirement their area sets, such as a required immunization (migration `000060`). **Off unless
`WPM_HEALTH_REQUIREMENTS_BASIS` records the lawful basis you rely on.** A status and two dates, never a reason. Written only by a
token carrying `occupational_health=true`; a manager and HR see only cleared or not cleared; the detail is occupational health's.
Health data: do your own impact assessment first.

### Added — equality and diversity monitoring, off by default (WPM-T213)

Voluntary, self-declared monitoring answers (migration `000059`). **Off unless `WPM_EQUALITY_MONITORING_BASIS` records the
lawful basis you rely on**, with `WPM_EQUALITY_CATEGORIES` defining the categories (WPM ships none). Only the worker reads
their own answers; the only output is an aggregate with small groups withheld. Special-category data: do your own impact
assessment first.

### Added — flexible working requests (WPM-T211, T212)

A worker asks for a different working arrangement (`POST /api/me/flexible-working`); the software computes the decide-by
date (calendar months, default 2) and limits requests (default 2 in 12 calendar months); a line manager or HR decides
(approve, refuse with a reason from the deployer's list, or counter-propose), never the worker themself; a refusal can be
appealed once to someone else. An approved change of hours is a proposal for HR to apply; the contract is not changed.
Migration `000058`. Defaults are starting points to confirm for your jurisdiction.

### Added — resignations (WPM-T209, T210)

A worker logs an intent to resign (`POST /api/me/resignation`: a proposed last day that allows the notice, in calendar
days, default 28 and set with `WPM_RESIGNATION_NOTICE_CALENDAR_DAYS`; an optional reason from a closed list) and can
withdraw it until a person accepts. The manager is told it was logged, never why. Accepting (`POST
/api/resignations/{pid}/accept`) records the agreed last day, opens the leaver process and tells the worker; it does
not end employment. Migration `000057`.

### Added — `/api/me`: contact details, emergency contacts and time-off (WPM-T205–T208)

A worker changes their own home address, telephone numbers, personal e-mail and emergency contacts, and reads their own
allowances, days remaining and past absence. The writes are an explicit allow-list that skips the HR-only write policy
for those routes only (a valid token is still required; the handler resolves the person from it). Migration `000056`
adds `worker_contact_details`. HR and payroll read contact details at `GET /api/workers/{pid}/contact-details`
(audited). A worker also requests and cancels their own leave (WPM-T216); approving it is still a decision for someone with authority.

### Security — backups are encrypted by default (WPM-T192)

**Behaviour change.** `scripts/backup.sh` refuses to run without `WPM_BACKUP_KEY_FILE` (a file whose first line is
a passphrase of at least 32 characters) unless `WPM_BACKUP_ALLOW_PLAINTEXT=1`. It writes `wpm-….dump.enc` with a
`.hmac` tag; `scripts/restore.sh` needs the same key for a `.enc` file and checks the tag first. Backups made
before this are plaintext `.dump` files and restore as before.

### Security — production refuses a plaintext database connection and times requests out (WPM-T191)

**Behaviour change in production.** Boot refuses a `DATABASE_URL` that reaches another host without
`sslmode=require`, `verify-ca` or `verify-full` (a loopback address or a Unix socket is exempt); set
`WPM_ALLOW_PLAINTEXT_DATABASE=1` to accept the risk explicitly. A request running longer than
`WPM_REQUEST_TIMEOUT_MS` (default 30000) is answered `408`.

### Security — the audit trail is append-only and hash-chained (WPM-T189)

Migration `000055`: the database refuses `UPDATE` and `DELETE` on `audit_logs`, and each entry carries a hash of
its content and the entry before it. New: `GET /api/audits/verify`, the `verify_audit_chain` task, and the entries
now carry `chain_seq`, `prev_hash` and `entry_hash`. Existing entries are chained by the migration. Record the head
hash outside the database. Audit writes now serialise on a lock until their transaction ends.

### Changed — sick leave takes no reason (WPM-T190)

**Behaviour change, and a one-way migration.** `POST /api/workers/{pid}/leave-requests` with `kind: sick` now refuses
a `reason`: a diagnosis is health data the service has no need to hold. Migration `000054` removes the reason from
sick-leave requests already stored; the text cannot be restored. Other kinds keep their reason.

### Security — reads are need-to-know (WPM-T188)

**Behaviour change.** With sign-in on, a signed-in caller could read a colleague's sick-leave request (with its
reason), time-entry notes, every applicant's details and the audit trail. A guard now classifies every `GET`:
reference data and aggregates stay open to any signed-in caller; applicants, payroll runs, the audit trail,
succession and similar are HR, payroll, service and administrator only; a worker's personal records are for the
worker, their line managers up the chain and privileged callers; the most personal (adjustment requests, benefit
enrolments, payslips, wellbeing, notifications) for the worker and privileged callers only. The reference policy
is unchanged. A deployment whose interface showed a person data outside their need will now see `403`.

### Added — engagement end dates, extensions and contractor details (WPM-T137)

`engagement_ends_on` (the last day; required for fixed-term and contractor, optional for an intern, refused for
permanent), dated extensions, a contractor's supplier, route and rate (masked like salary) and employment-status
assessments. Migration `000053`. **Behaviour change:** creating or hiring a fixed-term or contractor worker now
needs `engagement_ends_on`, and a permanent worker is refused one. Existing rows keep no end date and are listed
by `GET /api/engagements/missing-end-date`.

### Added — engagement rules and basis-aware supply projection, not yet wired in (WPM-T135)

`rules::engagement` (end-date rules per basis, extensions, the end-of-engagement window in calendar days,
standing, flags) and `rules::planning::project_by_basis`. No endpoint uses them yet.

### Added — delivery capacity (WPM-T104–T107)

Skill pools, programme demand and partner commitments (`/api/skill-pools`, `/api/programme-demands`,
`/api/partner-commitments`), the pool × month `GET /api/capacity` view with a constraint pool, the
`POST /api/capacity/start-check` suggestion and recorded `start-decisions`, and the organization's
work-in-progress limit. A month in which a partner has made no commitment is unknown, never zero. Migration
`000052` adds six tables, none holding personal data.

### Changed — payroll runs exclude contractors (WPM-T136)

A contractor is paid against invoices, not through payroll, so `POST /api/payroll-runs/{pid}/calculate`
produces no payslip for an `employment_type` of `contractor`. Permanent, fixed-term and intern workers are
unchanged. The spec's employment types now match the code.

### Added — operations, governance and OIDC (WPM-T147–T152)

Migration 51 `erasure_ledger` and the task `replay_erasures [since:] [file:]`; `RecordKind` and
`horizon_for` in `rules::privacy` with `GET /api/retention/schedule`; the OIDC backend reads Entra's
top-level `roles` claim and, with `WPM_OIDC_SUBJECT_CLAIM=oid`, the object id as the subject; test
binaries `retention_schedule` and `oidc_entra`; `config/demo.yaml` now reads `PORT`.

### Changed — retention is per record kind

See the root changelog. The request and sweep payloads carry `horizons`, not `horizon_days`.

### Added — production readiness (WPM-T123–T128, T144)

`src/security.rs` (security headers, per-address rate limiting with a stricter class,
`GET /_posture`), `auth::startup_check` and `auth::parse_require_auth`, vendored
`crates/entity-ref` and `crates/authentication-verifier`, `postgres-init/`, `deny.toml`,
`Containerfile`, `config/demo.yaml`, a CORS allow-list in `config/production.yaml`
(`WPM_CORS_ORIGIN` required), and a new `security` test binary. New environment:
`WPM_RATE_LIMIT_PER_MINUTE`, `WPM_RATE_LIMIT_SENSITIVE_PER_MINUTE`, `WPM_TRUST_FORWARDED`,
`WPM_HSTS`, `WPM_CORS_ORIGIN`.

### Changed — BREAKING: enforcement on by default; metrics need a token

`WPM_REQUIRE_AUTH` defaults on. `/metrics.prom` is no longer a public path. Request
suites opt out through `tests/requests/mod.rs::request_open`.

### Fixed — `config/production.yaml` could not parse with `SMTP_USER` and `SMTP_PASSWORD` unset

The empty values rendered as YAML null; they are quoted now.

### Changed — durations say "calendar days" (WPM-T119)

Refusal messages (leave span, leave balance, rota and swap windows), the time-to-fill
insight and threshold note, the metrics derivation, two OpenAPI summaries, the pay
reminder task's help and error, and the joiner checklist's "30-calendar-day review held"
item now say "calendar days". Field names are unchanged.

### Changed — generic pay scale (WPM-T102)

The scale is `rules::pay_scale::national_2026_27` with id `national-2026-27`, name
"Public-sector pay scale 2026/27", framework `banded-pay`, nation `national`, and a
generic source. Allowance names lose the place name. Migration 50
(`m20261009_000050_generic_pay_scale_id`) moves every stored scale id in
`worker_pay_positions` and `role_profiles` to the new id; its `down` is a no-op.
Figures, bands, steps and behaviour are unchanged.

### Added — expense claims (WPM-T97)

Migration 49 (`expense_claims`, `expense_items`), `rules::expenses`, 12 routes under
`/api/expense-claims`, notification kinds `expense_submitted` and `expense_decided`, export and
erasure wired, and the `tests/enforcement_expenses.rs` binary (the not-your-own-claim rule).

### Added — pay positions (WPM-T96)

Migration 48 (`worker_pay_positions`), `rules::pay_position`, `/api/workers/{pid}/pay-position`, the
`pay_progression_reminders` task and the `pay_step_due` notification kind; export and erasure wired.

### Added — grades (WPM-T94)

Migration 47 (`worker_job_levels`; grade columns on `role_profiles`), `rules::grade`,
`/api/workers/{pid}/job-level` and `/api/role-profiles/{pid}/grade`; privacy export and
erasure wired.

### Added — job levels (WPM-T93)

`rules::job_levels` (Google technical levels L3–L11) and `GET /api/job-levels`, `/{id}`,
`/{id}/levels/{code}`. Reference data; no pay; unstated fields are null.

### Added — pay scales (WPM-T92)

`rules::pay_scale` (the national 2026/27 pay scale from the government's pay
circular; `locate`, `progression`) and `GET /api/pay-scales`, `/{id}`,
`/{id}/position`. Reference data, stateless, no migration.

### Added — WPM-T41–T89 (2026-10-02 → 2026-10-06)

A summary; the authoritative per-task record, with what was verified and what
was not, is [../spec/tasks.md](../spec/tasks.md).

- **Strategic planning and frameworks:** capability analysis, the shared
  metrics layer, headcount snapshots (`snapshot_headcount` task), workforce
  plans and forecast, role profiles, the UK GDAD PCF and ESCO imports, CPD,
  mobility, change initiatives, career history, aspirations, reporting lines,
  groups, organization memberships, confederations and transfers.
- **People and cover:** `GET /api/directory`; emergency contacts and backups
  (`/api/workers/{pid}/emergency-contacts|backups|cover`); the on-call rota
  (`/api/rotas`, overrides, swap requests, notifications, the `rota_reminders`
  task); announcements with department audiences, https links and read counts.
- **Skills and training:** `/api/workers/{pid}/skill-gaps`,
  `/api/workforce-intelligence/{skill-gaps,training-demand,insights}`,
  `/api/workers/{pid}/training-plan`, and the skill course catalogue.
- **Joiners and leavers:** `/api/movements` with dated checklists and the
  last-day handover (`…/handover`, `…/handover/all`, `…/handover/actions`).
- **Migrations 18–46** (explicit SQL); the retention sweep list now covers 55
  tables; subject access and erasure cover every new person-keyed table.
- **Auth:** the `keycloak` backend now compiles and verifies tokens (an
  `attrs_from_keycloak_claims` borrow error and an `InvalidAlgorithm` on every
  token were fixed, WPM-T73); the enforcement and Keycloak suites run and pass.
- **Tests:** 297 unit tests and 54 database-backed request tests.

### Added — list pagination headers (WPM-T40)

No controller emitted `X-Total-Count`/`X-Limit`/`X-Offset`, and the two
highest-traffic list endpoints capped with a hardcoded `.limit(...)`
rather than accepting `?limit=&offset=` — the family-wide contract in
`agents/share/restful.md`. Added the shared `Page`/`with_page_headers`
pagination helpers (`MAX_LIMIT` 500, `MAX_OFFSET` 10 000) to
`src/controllers/mod.rs`, ported from the sibling entity services.
`GET /api/employees` and `GET /api/benefit-plans` now accept
`?limit=&offset=`, clamp `limit` rather than reject it, bound `offset`
(`400` past `MAX_OFFSET`, SEC-G7), and stamp all three response headers;
the employee list's total reflects its `?department=`/`?status=` filter.
New DB-gated tests in `tests/requests/pagination.rs`. See
spec/tasks.md WPM-T40.

### Added — `require_ref` test coverage for Worker/Organization/Course (WPM-T37)

`src/validation.rs`'s `ref_rules` unit test only ever exercised
`EntityType::Person`, even though `controllers/hr_core.rs`,
`acquisition.rs`, `development.rs`, `payroll.rs`, and `talent.rs` all
call the shared `require_ref` helper with `EntityType::Worker`/
`::Organization`/`::Course`/`::CourseInstance` too. New
`ref_rules_wrong_type_worker_organization_and_course` test pins both
the wrong-type rejection and the matching-type acceptance for `Worker`,
`Organization`, and `Course`. See `../spec/tasks.md` WPM-T37.

### Added — declared MSRV (Rust 1.95)

- `Cargo.toml` now declares `rust-version = "1.95"`, the repository's
  **current stable minus three** floor
  (`spec/rust-msrv-n-minus-3/index.md`). Sourced from `ci/msrv.txt` and
  enforced by `scripts/ci-check.sh msrv`, which asserts the declared
  value matches that file and then compiles the crate — `--all-targets`,
  so benches and tests count — against the 1.95 toolchain. Behaviour is
  unchanged; what changes is that the floor is now a checked claim
  rather than an unstated assumption.
  *(Corrected 2026-09-06: `Cargo.toml` now declares `rust-version =
  "1.96"`, matching `ci/msrv.txt` and the repository's current **N-2**
  policy (`spec/rust-msrv-n-minus-2/index.md`) — the policy tightened
  from N-3 to N-2 after this entry was written. No behaviour change;
  `Cargo.toml`, `ci/msrv.txt`, and `scripts/ci-check.sh msrv` already
  agreed on 1.96 before this correction.)*

### Changed — loco-rs 1.0.1 (2026-08-02)

- **loco-rs 0.16 → 1.0.1**: sea-orm 1.1 → 2.0, sea-orm-migration →
  2.0, sea-query → 1.0. No feature-list changes (default feature set).
- **One raw `Statement` call site** in `src/controllers/privacy.rs`
  (the retention report's per-table soft-delete count) moves to
  `query_one_raw`.
- **`ColType::PkAuto` now generates a 64-bit primary key.** Of this
  crate's ~50 tables, exactly one (`audit_logs`) goes through loco's
  schema DSL and moves from `i32` to `i64`; every other table —
  employees, the acquisition/workforce/development/payroll/talent/
  wellbeing/pulse/notifications/learning/ergonomics/adjustments
  domains, and `event_outbox` — is created with raw SQL and stays
  `i32`, unaffected.
- A `useless_conversion` in `src/models/event_outbox.rs` and a
  pre-existing `needless_borrows_for_generic_args` in
  `src/controllers/mod.rs`, both surfaced by the same clippy run.
- No behavioural change; verified with the full DB-gated suite (20
  tests, unchanged count) against a freshly migrated Postgres 18.

### Added — reasonable adjustments (WPM-T36 / WPM-R33, 2026-07-25)

- Neurodiversity-inclusive adjustment requests (new WPM-D25): the
  **barrier** faced, its **impact** on the work, and the **change**
  that would reduce it — all required, in the requester's own words.
  **No diagnosis, condition, or medical-evidence column exists**: a
  diagnosis is never required to ask, and the schema has nowhere to
  put one. Practical suggestion categories (quieter workspace,
  written instructions, agendas in advance, flexible breaks, clear
  priorities, equipment, schedule, other).
- Lifecycle `requested → agreed|declined|withdrawn`;
  `agreed → in_place|withdrawn`; decisions carry a practical note,
  are audited, and notify the employee in-app (category + state,
  never the words). Content-tier masking: masked reads withhold the
  words; unmasked reads audited. Erasure scrubs; subject access
  includes requests verbatim; the sweep list grows to 41. No
  aggregate reporting surface exists, deliberately.

### Added — ergonomic (DSE) assessments + cognitive testing (WPM-T34/T35, 2026-07-25)

- **Ergonomics (WPM-R32, new WPM-D24)**: workstation assessments with
  the default 8-item DSE checklist (no item names a symptom — the
  workstation, never the body; a test pins it), `ok`/`issue` answers
  with equipment notes, an every-item-answered completion gate, and a
  rota-tier department issues report. Erasure scrubs and closes them;
  subject access includes them; both tables join the sweep (40).
- **Cognitive testing (WPM-R20)**: a fifth assessment category with
  standard index scales (verbal comprehension, working memory,
  processing speed, spatial reasoning, fluid reasoning). No composite
  "IQ number" exists; `selection` instruments refuse cognitive scales
  (no silent hiring use); `psychometric` batteries span them; masking,
  audited reads, and distribution-only analytics apply unchanged.

### Added — 360° notifications (WPM-T33 / WPM-R31, 2026-07-25)

- In-app notifications (new WPM-D23: in-app, reference-only,
  event-born — WPM holds no contact details, so outbound channels are
  a deployment integration, stated not simulated). Moving an
  appraisal to `collecting` notifies every rater (self included);
  `shared` notifies the subject. Bodies carry a neutral line and the
  appraisal reference — never scores or comments.
- `GET /api/employees/{pid}/notifications` (unread first,
  `$sub`-owned) + `POST /api/notifications/{pid}/read` (owner-only).
  Erasure deletes them; the subject-access export includes them.

### Added — auth activation surface (WPM-T31 / WPM-G1, 2026-07-25)

- `config/abac-policy.reference.json` — the `auth.md` personas as a
  shipped, verified policy: svc/admin everything, payroll unmasked
  read, HR write + masked read, `$sub` self-read, masked fallback.
  The enforcement binary now mounts **this file** via
  `WPM_ABAC_POLICY_FILE`, so the runbook and the verification cannot
  drift. Activation runbook added to spec `auth.md` (with the engine's
  known limits stated).
- **Fixed** two masking gaps found during verification:
  `GET …/subject-access` refused (`403`) to masked callers — a full
  export cannot be "masked"; the 360 report withholds comments
  (review-content tier) from masked callers while keeping the numeric
  aggregates (`comments_withheld` flag).
- Matrix extensions: payroll vs HR read masking, subject-access
  self/masked split, `/erase` + `/sweep` destructive gating, and
  svc-erase of an active employment still refused (the lawful basis
  holds regardless of privilege).

### Added — subject rights & retention (WPM-T30 / WPM-R30, 2026-07-25)

- `GET /api/employees/{pid}/subject-access` — everything WPM holds for
  one employee in a single audited JSON document, with exclusions
  named rather than hidden (pulse responses are structurally
  impossible to attribute; other raters' 360 content is third-party;
  upstream identity records are the deployment's coordination duty).
- `POST /api/employees/{pid}/erase` — erasure **as anonymisation**
  (new WPM-D22): identity fields scrubbed (tombstone `person:` URN),
  authored free text scrubbed, appraisals-as-subject closed,
  acknowledgements deleted, row soft-deleted; payroll/financial rows
  remain under statutory retention keyed to a pid that identifies no
  one. Refused while employment is open. Audited with counts.
- `GET /api/retention` + `POST /api/retention/sweep` — soft-deleted
  rows past the horizon are hard-deleted across all 38 soft-deleting
  tables and expired-consent candidates are scrubbed;
  `WPM_RETENTION_DAYS` defaults 365 and **floors at 30** (a zero
  horizon would turn soft-delete into hard-delete).
- `/erase` and `/sweep` are destructive-classified
  (`DESTRUCTIVE_POST_SUFFIXES` grew to 5) ⇒ `access=admin` under
  enforcement. Closes the code side of gate WPM-G2.

### Added — rater self-service for 360s (WPM-T29 / WPM-R29, 2026-07-25)

- `GET /api/employees/{pid}/appraisal-requests` — the rater's own
  pending requests (`collecting`, nominated, not yet responded) with
  subject, group, and competencies; `$sub`-owned; responding clears
  the request. Discloses only what the rater already knows.

### Added — 360° appraisals (WPM-T28 / WPM-R29, 2026-07-25)

- Multi-rater appraisals around a subject employee: declared
  competencies, nominations by group (`self | manager | peer |
  report`; self automatic; ≤ 12 raters; ≥ 3 non-self to start
  collecting), a one-way lifecycle (draft → collecting → shared;
  nominations freeze, responses close at shared), and `$sub`-owned
  once-per-rater responses (every declared competency scored 1–5).
- Rater anonymity is **procedural** (new WPM-D21): the store links a
  response to its nomination (once-per-rater + completion tracking
  need it) but no endpoint serves rater-level content — the detail
  view shows who responded, the shared-only report shows group ×
  competency count + mean and group-pooled alphabetised comments,
  with `peer`/`report` cells withheld below 3 responses (count
  included); `manager`/`self` disclose at 1 by convention. Report
  reads audited; development-facing, not a payroll input.

### Added — anonymous wellbeing pulse (WPM-T27 / WPM-R28, 2026-07-25)

- Surveys (`/api/pulse-surveys`: name, one question, active window)
  and anonymous 1–5 responses. **Anonymous by construction**
  (WPM-D20): the stored row is survey + department + score + date —
  no author column exists; the submission audit row is actor-less; no
  handle is returned to the submitter. Submitting is `$sub`-owned and
  window-gated (`422` on a closed survey).
- `GET /api/pulse-surveys/{pid}/results` — k-floored aggregate
  (k = 5, a pure-rules constant): per-department + overall cells,
  each suppressed (count withheld) or disclosed (count, distribution,
  mean); counts are responses, never respondents, and the derivation
  says so.

### Added — working-time guardrails (WPM-T26 / WPM-R27, 2026-07-25)

- `GET /api/workforce/working-time?department=&as_of=` — advisory
  Working Time Regulations signals derived entirely from data WPM
  already holds: the 17-week average of **recorded** (not merely
  approved) minutes with WPM-D16 terms and the 48-hour flag (integer
  boundary comparison), plus 11-hour rest-gap breaches across recent
  and planned shift assignments (±28 calendar days). Flags only — nothing is
  refused (new WPM-D19); visibility equals the rota's.
- `rules/working_time.rs` (pure): panic-free average/boundary/rest-gap
  arithmetic; overlaps clamp to 0, malformed intervals are skipped.

### Added — enrolment conversion in the uptake view (WPM-T25 / WPM-R26, 2026-07-25)

- `GET /api/wellbeing/uptake` rows for plan-linked rules gain
  `enrolment_conversion`: distinct acknowledgers now live-enrolled in
  the linked plan / distinct acknowledgers, with WPM-D16 terms
  (`null`, never `0`); `null` for rules with no linked plan; derived
  per request, never stored (WPM-D18); still aggregate-only.

### Added — benefits-awareness engine (WPM-T24 / WPM-R26, 2026-07-25)

- `wellbeing_entitlements` generalises with a closed `kind`
  (`health | benefit`; existing rows default `health`) and an optional
  `benefit_plan_pid` (must name a live plan; refused on a `health`
  rule). Predicate + acknowledgement vocabularies unchanged (WPM-D17).
- A plan-linked prompt carries the plan reference and goes quiet
  automatically for an employee with a live enrolment in that plan —
  derived per request from `benefit_enrollments`, never stored
  (WPM-D18); enrolment remains `POST …/benefit-enrollments`.
- `GET /api/wellbeing-entitlements?kind=` filters (unknown kind
  `422`); uptake rows carry the kind.
- Tests: kind-vocabulary pin + the DB-gated
  `benefits_awareness_round_trip` (kind gate, dead-plan 404,
  enrolment-quietens, filter, null-not-zero rate).

### Added — wellbeing health-entitlement prompts (WPM-T23 / WPM-R25, 2026-07-24)

- Migration `m20260724_000011_wellbeing`: `wellbeing_entitlements`
  (configurable rules — name, description, info URL, age band,
  department / job-title lists, dose count, active window; there is
  deliberately no column a health-status cohort could be expressed in,
  per WPM-D17) + `entitlement_acknowledgements` (one row per
  employee + entitlement, `booked | done | declined | dismissed`).
- `rules/wellbeing.rs` (pure): panic-free whole-year age arithmetic
  (leap-day birthdays included), age-band / department / job-title /
  active-window eligibility where an **unknown age fails a banded
  rule**, and the prompt machine (unacknowledged ⇒ prompt;
  `booked`/`done` on a multi-dose course ⇒ exactly one reminder;
  declining is final).
- `controllers/wellbeing.rs`: rule CRUD
  (`/api/wellbeing-entitlements`), the self-service prompt view
  (`GET /api/employees/{pid}/wellbeing-prompts`, employee-owned via
  the `$sub` ownership attrs; serving a reminder stamps it), the
  acknowledgement upsert (audited), and the HR
  `GET /api/wellbeing/uptake` view — **aggregate counts only** with
  WPM-D16 `{numerator, denominator, value}` terms; no individual
  appears and no manager view exists.
- `clients.rs`: best-effort `birth_date` lookup for `person:` refs
  (stub-first, cached, never stored in a WPM table) so age bands can
  evaluate; `prime_birth_date` for tests.
- Tests: 12 pure pins + the DB-gated `wellbeing_round_trip`
  (cohort scoping, unknown-age honesty, primed-DOB age match,
  closed response vocabulary, decline-is-final, the single reminder,
  aggregate-only uptake, audit row, soft-close). OpenAPI covers the
  five new paths (`spec_shape` extended).

### Changed — renamed to workforce planning management (`HCM` → `WPM`, 2026-07-23)

The project, its crate, its env prefix, its ABAC entity, and its
database names moved from *human capital management* / `HCM` to
**workforce planning management** / `WPM`. Compatibility shims cover
everything a running deployment cannot change atomically:

- **Env prefix.** `WPM_*` is read first, falling back to the legacy
  `HCM_*` spelling with a one-off deprecation warning naming the
  replacement (`src/compat.rs::env_var`, wired through every read in
  `auth.rs` / `streaming.rs` / `clients.rs`). This is a safety fix as
  much as a convenience: an `HCM_REQUIRE_AUTH=1` that stopped being
  read would turn **authentication off**.
- **ABAC entity** `"hcm"` → `"wpm"`. A mounted policy whose rules key on
  `entity: "hcm"` is rewritten at load and warn-logged
  (`compat::migrate_policy_entity`). Same reasoning: a stale entity
  condition fails *silently* — the rule stops matching and the decision
  falls through to the default, so a policy that used to deny could
  start allowing with nothing in the logs. Only the `entity` key is
  touched; a subject attribute whose value happens to be `"hcm"` is left
  alone.
- **Front-end storage.** `mxi.hcm.theme` / `mxi.hcm.locale` are adopted
  under the `mxi.wpm.*` keys on a returning user's next visit, so nobody
  loses their theme or language.
- **Database names** changed with no automatic migration — see
  "Upgrading across the 2026-07-23 rename" in the README for the
  `ALTER DATABASE` statements. A deployment that sets `DATABASE_URL`
  explicitly is unaffected.

Both shims are transitional and documented with their removal
condition. Pinned by 5 unit tests in `compat.rs` (prefix mapping,
entity migration in both JSON shapes, narrowness, idempotence,
malformed-policy safety) and 5 front-end tests
(`tests/unit/rename-migration.test.ts`).

### Added — talent strategy: succession, upskilling, reskilling, pipelines, apprenticeships, internships, workforce intelligence (WPM-T22, 2026-07-23)

- **Development plans** (`development_plans` + `development_plan_items`):
  `upskill` (deepen the current role — no target role) vs `reskill`
  (build toward a named different role), enforced rather than
  conventional. Items pair a catalog skill with a
  `current_level -> target_level` step (1-5, strictly increasing), a
  method, and a due date. Plans report **declared** progress (items
  marked achieved) *and* **verified** progress (declared proficiency
  actually reaching the target) — a claim never stands in for the
  outcome.
- **Talent pipelines** (`talent_pipelines` + `pipeline_members`) for
  succession / hiring / early careers / internal mobility. Stages
  `identified -> assessing -> developing -> ready -> placed`, `exited`
  from any open stage, and a deliberate `ready -> developing`
  regression so the bench cannot be overstated. Health counts the live
  pool only.
- **Early careers** (`early_career_programs` + `program_placements`):
  apprenticeships, internships, and graduate schemes. An
  apprenticeship must declare its off-the-job training hours, only an
  `active` placement accrues them, and **a placement cannot be
  completed below the minimum** — the refusal names both numbers.
  Withdrawal forces the `withdrawn` outcome, so it can never be
  counted as a conversion; conversion rate divides by *completed*
  placements only.
- **Succession planning** deepened: `risk_of_loss` and
  `vacancy_expected_on` on the plan, `PUT /api/succession-plans/{pid}`
  and `PUT /api/succession-candidates/{pid}` (readiness may go
  **down**), bench-coverage classification, and the
  single-point-of-failure rule (uncovered at criticality >= 4, or >= 3
  when the incumbent is a high flight risk).
- **Workforce intelligence** (`/api/workforce-intelligence/*`):
  `overview` (headcount, FTE, tenure buckets, spans of control),
  `capability` (declared skill coverage + gaps, plans in flight,
  assessment coverage), `succession` (bench strength + single points
  of failure), `pipelines` (funnel + early-career conversion). Every
  rate carries `{numerator, denominator, value}` and is `null` — never
  `0` — when there is nothing to divide; nothing is imputed; every
  payload names its derivation; no individual's sensitive data
  appears.
- Pure core `rules/talent.rs` (14 tests) + migration
  `m20260723_000010_talent`; DB-gated request suites
  `development_plans_track_claimed_and_verified_progress` and
  `pipelines_apprenticeships_and_intelligence`.

### Added — assessments: aptitude, personality, psychometric, selection (WPM-T21, 2026-07-23)

- **Instrument catalog** (`assessment_instruments`): a named test, its
  category, the scales it reports, its duration and validity. A scale
  outside its category is a `422` — except `psychometric`, which spans
  aptitude **and** personality by definition.
- **Sittings** (`assessments`) against a candidate or an employee,
  optionally tied to an application (a mismatched application /
  candidate pair is refused). Lifecycle
  `scheduled -> in_progress -> completed -> expired` (+ `cancelled`);
  completing requires at least one result and derives `expires_on`
  from the instrument's validity.
- **Per-scale results** (`assessment_results`): whole-number raw /
  max / percentile (0-100) with the band derived
  (`low` < 10, `below_average` < 30, `average` < 70,
  `above_average` < 90, `high` >= 90). Scores are integers — the same
  discipline as money.
- **Derived views**: per-subject profile (current reading per scale,
  the scales *not* assessed, selection-suitability mean), the hiring
  view `GET /api/applications/{pid}/assessments`, and aggregate
  analytics with band distributions but no individual score.
- **Sensitive**: the ABAC `mask` obligation is honoured on every read
  path (scale and band survive; raw scores, percentiles, and
  narratives do not) and unmasked reads of scored results are audited.
- Pure core `rules/assessment.rs` + migration
  `m20260723_000009_assessments`; DB-gated `assessment_round_trip`.

### Added — learning & development (WPM-T20, 2026-07-20)

- Skills framework (catalog + declared employee proficiency 1-5 with
  optional target), learning paths (ordered course steps +
  per-employee enrolment with honest progress from completed training
  enrolments), and mentorships (proposed->active->completed lifecycle
  + session log). Derived views: the per-department skills matrix +
  gaps, training analytics (completion ratio + cert expiry), and the
  mentorship overview (load, unmatched, stale). Migration
  `m20260720_000008_learning`.

### Added

- **Qualification expiry reminders (WPM-T435, WPM-D167, 2026-11-02).** The daily task `qualification_expiry_reminders [days_ahead:N] [as_of:YYYY-MM-DD]` tells the person and their manager about a qualification expiring within the window (default 60 calendar days) or lapsed within it, once per qualification, expiry date and kind; migration `m20261102_000118_qualification_reminders`; in the subject-access export and erasure; scheduled at 07:20.
- **The qualification gap rolled up by role (WPM-T435, 2026-11-02).** `GET /api/qualifications/rollup?organization=`: per role people currently hold and per requirement, the counts met, declared_only, expired and missing and the share met, from the floor; HR only; names no one.
- **HR's queue of unverified qualifications (WPM-T435, 2026-11-02).** `GET /api/qualifications/unverified?organization=`: the declared qualifications nobody has verified, oldest first, with the person's name; HR only.
- **A manager reads their reports' qualifications (WPM-T435, 2026-11-02).** `GET /api/workers/{pid}/team-qualifications`: each person below the manager by name, with their qualifications and the gap against their current role; read as the manager or HR. A shared `role_and_gap` helper now serves this and the person's own list.
- 2026-07-18 — WPM-T1–T17 implementation round: full Loco service
  (copy-adapted from patient-flow). 7 migrations / 25 tables, pure
  `rules/` core (lifecycle machines for employee / requisition /
  application / leave / review / payroll; leave balances; overtime;
  shift conflicts; org-chart cycle check; payslip arithmetic with
  the `net = gross − Σ deductions` persist gate and overflow
  refusal; benchmark flags), five pillar controllers (hr_core /
  acquisition / workforce / development / payroll) + audits / docs /
  metrics, offline PASETO + ABAC with `resource.person` `$sub`
  ownership and salary/payslip `mask` obligations, sensitive-read
  audits, event seam (memory/outbox), OpenAPI (57 paths) + Swagger,
  `Accepts-version` negotiation, Prometheus gauges, seed task
  (synthetic 40-employee org). 71 unit + 7 request + 1 enforcement
  tests green against Postgres 18; clippy-pedantic clean.

- 2026-07-18 — WPM-T0 specification round: cross-cutting spec
  (`../spec/`) with the five-pillar domain, SDD trio
  (requirements WPM-R1–R17, design WPM-D1–D12, tasks WPM-T*), and
  this edition's doc scaffold. No code yet.
