# Changelog

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this crate adheres to
[Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.5.0] - 2027-01-01

### Security

- The withholding, access and erasure rules behind the service 0.5.0 security fixes.

### Fixed

- Pay scale resolution is per organization, and a retired correction stays superseding (WPM-T865).

### Changed

- **Breaking:** `ScenarioDemandLine` (`supply_on`, optional supply), `LineForecast`, `ScenarioForecast`,
  `evaluate_accuracy` (`published_on`), `resolve_in_force` (`organization_ref`) and the cost export types
  (WPM-T859–T865).

- Raise `rust-version` to `1.99` (N-2 MSRV for stable Rust 1.101.0; WPM-T857).

### Added

- `planning::{WeightedPerson, group_headcount, project_by_basis_groups, contract_fte_groups}`
  projecting workforce supply and contract FTE directly from SQL-grouped counts without per-worker
  expansion (WPM-R142, WPM-D95, WPM-T672).

- `concern_routes` module (`CONFIDENTIALITY_KINDS`, `check_route`, `check_quarter`, `check_counts`,
  `publish_counts`) for concern-route directory validation and floored quarterly counts (WPM-R298,
  WPM-D232, WPM-T658).

- `temporary_cover` module (`CATEGORIES`, `END_PLANS`, `check_cover`, `summarize_post`,
  `summarize_organization`) keeping `acting_up`, `secondment`, and `interim` separate beside total
  calendar days and enforcing `fills_vacancy = false` (WPM-R291, WPM-D131, WPM-T651).

- `requisition_history` module (`check_move`, `stage_durations`, `summarize_pipeline`, `MOVE_REASONS`),
  `lifecycle::REQUISITION_EXTENDED`, `lifecycle::requisition_transitions`, `lifecycle::is_requisition_return`,
  and expanded `tokens::REQUISITION_STATUSES` / `lifecycle::HIRING` (WPM-R292, WPM-R1, WPM-D234, WPM-D235, WPM-T650).

- `webhook::{DeliveryOutcome, Disposition, classify_http_status, classify_attempt, ReplayDecision, replay_decision, check_replay_batch, MAX_REPLAY_BATCH, REPLAY_HEADER}`
  and `scim::{classify_http_status, classify_attempt}` for three-outcome delivery classification
  and administrator-chosen batch replay (WPM-R249, WPM-R250, WPM-D197, WPM-D198, WPM-T516, WPM-T517).

- Tests compare overdue engagements with HR's list and check how becoming permanent
  affects snapshots and forecasts (WPM-R81, WPM-R84, WPM-R85, WPM-T727).

## [0.4.1] - 2026-12-26

### Changed

- Require matcher 0.3.3 and update `jiff` 1.1.1 and `uuid` 1.30.0.

## [0.4.0] - 2026-12-25

### Added

- `employer_contribution::cost_lines_with_history` leaves capped contributions unresolved when earlier earnings
  are in a different currency (WPM-T830). The existing single-currency function remains available.
- `lifecycle::first_day_out` and `lifecycle::is_ended`: the first day out of work of somebody whose employment ends (WPM-R323, WPM-T768).
- `overtime.daily_counts_towards_weekly`, a jurisdiction parameter, and `statutory_overtime::DAILY_COUNTS_NOT_STATED` (WPM-D276, WPM-T826).

### Changed

- Require matcher 0.3.2 so the review floor applies only to an equal given name or listed nickname (WPM-T831).
- **Breaking:** `statutory_overtime::Rules` has `daily_counts`. With a daily and a longer band and no answer there, the outcome is `NotDerived` (WPM-D276, WPM-T826).
- **Breaking:** `minimum_wage::Inputs` takes a `period` (`Period::CalendarMonth` or `Period::Days`) in place of `period_days`. A monthly floor for a whole calendar month is one
  twelfth of the yearly figure, whatever the month's length (WPM-D267, WPM-T773).

## [0.3.0] - 2026-12-25

A minor version, because five public items changed shape (marked **Breaking**).

### Added

- `lifecycle::HIRING` and `lifecycle::check_hire`: whether a requisition can take one more hire (WPM-R324).
- `revision`: the revision of a record's content, and the check that a writer read what is there now (WPM-D271).
- `same_text`: whether two names are the same whatever their case and spaces (WPM-T823).
- `is_https_address`: whether an address is one a page may link to (WPM-T824).

### Changed

- **Breaking:** `cost::against_budget` takes whether the cost is complete, and its parts can be unknown (WPM-T821).
- **Breaking:** `lms::EnrollmentAction::Complete` names the enrolment a completion is recorded on, which is decided from all of the person's enrolments (WPM-T820).
- **Breaking:** `joint_assessment::validate_record` and `policy::standing` take one more argument each (WPM-T823).
- `offboarding` to `active` is a move that is allowed: notice taken back (WPM-T820).
- A policy's days run from the person's first day when that is later than the policy's; a proposed last day must be one that can be accepted (WPM-T823).
- **Breaking:** `skill_merge::Usage` also counts skill pools, courses and personal records (WPM-T821).

### Fixed

- `capacity::start_check` answers `unknown_demand` for a pool whose demand is not known, where it said "fits" (WPM-D141, WPM-T774).
- `capacity::what_if`: a start that puts a change outside the view is not a fit, and a pool or month the view does not hold is `Unknown`; the changes for one
  pool and month are added together before the limit on what can be given back, which is what is held in the month they land in.
- A tolerance is `unknown` when a line that could be in breach is not known, and a swap taken by somebody who is away leaves the day uncovered (WPM-T821).

## [0.2.4] - 2026-12-23

### Added

- `self_service::WRITES` has a person's own pulse, 360 and wellbeing answers, adjustment requests, mobility interests, announcements read and
  expense claims (WPM-R318); `access::READS` has `workers/{}/access`.

### Changed

- `idempotency::author_is_not_kept` also covers a person's own pulse answer, `me/pulse-surveys/{}/responses` (WPM-R28, WPM-D20).

## [0.2.3] - 2026-12-23

### Added

- `payroll::run_standing` and `RunStanding`: whether a person is paid in a run, and why not; working their notice counts as employed (WPM-R321).
- `payroll::full_time_month_minor`: the full-time month that overtime is priced from.
- `idempotency::author_is_not_kept` and `NO_AUTHOR`: the requests whose key is held under no caller (WPM-R28, WPM-D20).

### Fixed

- Overtime pays the same hourly rate at every FTE (WPM-R320, WPM-D266).

## [0.2.2] - 2026-12-20

### Added — credential signature agility (WPM-T699, 2026-12-20)

- Added `SignatureAlgorithm` (`EdDsa`), redacted-`Debug` `SigningKeyMaterial`, `VerifyingKeyMaterial`, `jwks`, `sign_with`, and `verify_with` (enforcing verifier algorithm allow-list, required `kid` and `alg`, and key-algorithm match) in `credential.rs`, keeping legacy helpers.
- Updated `workforce-planning-management-matcher` requirement from `0.2` to `0.3` and updated dependencies.

## [0.2.0] - 2026-12-05

### Changed — breaking

- `idempotency::Existing` has a new field `committed`, and `idempotency::Decision` a new variant `Committed`.

### Added

- Named time zones for a day's date (`dates::TimeZone`, `date_in`, `named_zone`) and `workforce::check_worked_on` (WPM-R315, WPM-T704). The time zone data is built in.
- Overtime for a workweek split between pay periods (WPM-T701).
- `webhook::is_internal_ip`.

### Security

- `suppression::with_total_and_hidden_floor`: the cells a total hides must together reach the floor (WPM-T730).
- A webhook address literal in the CGNAT range, or an IPv4-mapped IPv6 form of an internal address, is internal.

## [0.1.0] - 2026-11-29

### Added — the crate (WPM-T529, WPM-D203)

The domain logic and business rules of WPM, moved from the service's `src/rules/` and `src/dates.rs` with no change to what
they do: 126 rule modules and the date helpers, and their 1,126 unit tests. The service depends on it by
path and version.
