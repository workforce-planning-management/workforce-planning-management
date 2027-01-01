# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Security

- A token that arrives after the server address changed is dropped; a change of address, or a token with no saved
  address, deletes it.
- An answer that arrives after its session ended is dropped.

### Changed

- Pinned the Android build to Lily `8173b0d0b0` (WPM-T846).

### Fixed

- TalkBack reads the chosen date on the leave form; a failed cancellation is shown on the request (WPM-T910).

- A delayed refresh can no longer replace the latest time-off view or show an old error after a year change,
  submission, or cancellation (WPM-T850).

- A failed retry of the same leave request or cancellation restarts its ten-minute retry window (WPM-T831).

### Added — tests against the service's own messages (WPM-T794, WPM-D275, 2026-12-24)

- The core reads and builds the messages in the service's `tests/contracts/mobile/`, which the service's own test answers with. Tests of the transport over a local socket, and
  of the token's file with a stand-in for the Android Keystore. The lines the tests run are reported: core 90.7%, app 85.0%. Not run on a device.

### Fixed — errors lead to their field, and outcomes are announced (WPM-T825, 2026-12-24)

- An entry in the error list opens the date it is about, or goes to the kind or the reason. What was done, and what failed, is a live region that TalkBack reads out.
- A screen that is made again (turned or resized) no longer handles the sign-in redirect a second time. Not run on a device or with TalkBack.

### Fixed — the app says what happened (WPM-T793, 2026-12-24)

- A request that asks for more days than are left says so when it is sent, and the year the leave starts in is shown.
- A failure of the Android Keystore no longer closes the app: a new key is tried once, and otherwise the person stays signed in until the app closes and is told.
  Not run on a device.

### Fixed — one action, one key (WPM-T778, WPM-D272, 2026-12-24)

- A leave request and a cancellation carry an `Idempotency-Key`, and a retry of the same one keeps it until something succeeds, so a lost answer no longer
  asks for leave twice (`ActionKeys` in `core`). Not run on a device.

### Fixed — sign-in before Android 13 (WPM-T792, 2026-12-24)

- Sign-in called forms of `URLEncoder` and `URLDecoder` that exist only from Android 13 (API 33), so it would have failed on the older versions the app
  supports (from Android 7). It uses the older forms. CI now checks every platform call of `core` against `minSdk`. Not run on an Android 7 device.

### Fixed — UTC leave cancellation date and Unicode scalar reason cap (WPM-T736, WPM-T737, 2026-12-07)

- Added `Leave.serviceDate` in `core` and wired `MainActivity` to evaluate cancellation eligibility against UTC today (refreshing on resume), matching the service.
- Changed `Leave.problems` reason length check from UTF-16 `.length` to `codePointCount` (500 Unicode scalar values).

### Added — the first slice of the Android app (WPM-T639, 2026-11-23)

- `core`, a pure Kotlin module: the time-off and leave models, problem
  details, request building with `Accepts-version: 1.0`, the connection rules,
  PKCE `S256` and the sign-in callback check, and the leave rules mirrored from
  the service (cancellable, the inclusive day span, no reason for sick leave).
- `app`: connect, sign in through a Custom Tab with the `wpm-mobile://signin`
  redirect, my time off (with "Not recorded" for an unknown allowance and the
  service's derivation), request leave, cancel a request after confirming,
  sign out; the token encrypted with an Android Keystore key; backup off and
  `FLAG_SECURE`; a debug-only developer token field; light and dark through
  Lily's tokens; English strings.
- Lily Design System for Kotlin from a checkout, as a composite build
  (WPM-D226).
