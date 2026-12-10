# Changelog

## Unreleased

- 2026-12-07: Fixed leave cancellation clock and reason length unit (WPM-T736, WPM-T737, spec/mobile-apps.md). `CalendarDate.utc(_:)`
  evaluates today in UTC matching the service, `TimeOffView` refreshes eligibility on returning to `.active`, and
  `LeaveDraft.problems` counts Unicode scalar values up to 500.
- 2026-11-23: First slice (WPM-T638, spec/mobile-apps.md). `WPMCore`, the pure core: time-off and leave-request models,
  problem details, request building with `Accepts-version: 1.0`, the connection rules, PKCE (S256) sign-in pieces, the
  cancel rule, the day span and the sick-leave reason rule. `WPMUI`: connect, sign in through the system browser, my time
  off, request leave, cancel with confirmation, sign out, a Keychain token store, a development-only pasted token, and a
  cover over the app-switcher snapshot. An Xcode app project in `App/`. English strings only. AI-written and unreviewed.
