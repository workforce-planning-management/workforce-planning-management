# Changelog

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this crate adheres to
[Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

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
