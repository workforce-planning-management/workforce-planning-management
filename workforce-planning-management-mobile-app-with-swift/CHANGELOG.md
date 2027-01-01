# Changelog

## Unreleased

### Security

- A token that arrives after the server address changed is dropped.
- The privacy cover also covers sheets and dialogs.

- A failed cancellation is shown on the request and announced; a late 401 from an ended session is ignored; year
  buttons are read as years (WPM-T910).

- A delayed refresh can no longer replace the latest time-off view or show an old error after a year change,
  submission, or cancellation (WPM-T850).

- 2026-12-27 (WPM-T846). Pinned the iOS build to Lily `8173b0d0b0`.

- 2026-12-25 (WPM-T831). A failed retry of the same leave request or cancellation restarts its ten-minute retry window.

- 2026-12-24: A redirect is not followed, so a request and its token go only to the address the person gave; Android already did this (WPM-T794). The core reads and builds
  the messages in the service's `tests/contracts/mobile/` (WPM-D275). Tests of the transport over a local socket, and of the Keychain item that would be written.
  `make coverage` reports the lines the tests run: core 89.7%, screens 34.3%. Not run on a device; no test opens the Keychain.
- 2026-12-24: An entry in the error list goes to the part of the form it is about, and a refusal by the service is read out instead of being an entry that does
  nothing (WPM-T825). "1 absence", not "1 absences". Not run on a device or with VoiceOver.
- 2026-12-24: The app says what happened (WPM-T793). A sent request and a cancellation are confirmed, with a warning when the request asks for more days than are
  left, and the year the leave starts in is shown. The warning that a sign-in could not be saved is now visible. Not run on a device or with VoiceOver.
- 2026-12-24: One action, one key (WPM-T778, WPM-D272). A leave request and a cancellation carry an `Idempotency-Key`, and a retry of the same one keeps it
  until something succeeds, so a lost answer no longer asks for leave twice. `ActionKeys` in `WPMCore`. Not run on a device.
- 2026-12-07: Fixed leave cancellation clock and reason length unit (WPM-T736, WPM-T737, spec/mobile-apps.md). `CalendarDate.utc(_:)`
  evaluates today in UTC matching the service, `TimeOffView` refreshes eligibility on returning to `.active`, and
  `LeaveDraft.problems` counts Unicode scalar values up to 500.
- 2026-11-23: First slice (WPM-T638, spec/mobile-apps.md). `WPMCore`, the pure core: time-off and leave-request models,
  problem details, request building with `Accepts-version: 1.0`, the connection rules, PKCE (S256) sign-in pieces, the
  cancel rule, the day span and the sick-leave reason rule. `WPMUI`: connect, sign in through the system browser, my time
  off, request leave, cancel with confirmation, sign out, a Keychain token store, a development-only pasted token, and a
  cover over the app-switcher snapshot. An Xcode app project in `App/`. English strings only. AI-written and unreviewed.
