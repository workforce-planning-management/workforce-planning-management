# Changelog

Repo-level change summary. **Each subproject's `CHANGELOG.md` is the
authoritative, detailed history for that subproject** (Keep a
Changelog format); this file records repo-wide events only. Milestone
narrative lives in [NEWS.md](NEWS.md).

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [Unreleased]

## Service 0.5.0, domain rules 0.5.0 and matcher 0.3.4 - 2027-01-01

### Security

- Access, retention, erasure, sign-in and disclosure fixes in the service, the browser client and both mobile apps;
  see each subproject's changelog. The crates are not yet published and no container image carries these
  fixes; the `v0.4.0` images do not. Build from `main` to have them (WPM-T936, WPM-T937).

### Fixed

- The weekly scan asks for the released image under its real tag, and checks all Rust features and the npm packages.

- A release publishes by commit, signs and verifies, and adds the version tags last; a released version is not replaced.

- A change to a migration that any release has shipped fails CI; `restore.sh` says what to run when the backup is older
  than the program.

- `backup.sh` and `export-erasure-ledger.sh` choose the database as the service does, and refuse when `DB_URL` and
  `DATABASE_URL` differ (WPM-T891).

- The restore drill checks that the backup it takes is encrypted (WPM-T891).

- The breach-scoping queries find the financial cost export and reads of payroll exceptions (WPM-T893).

- The upgrade runbook lists migrations to 168 and says 157 changes data (WPM-T894).

- The privacy notices name the second sign-in cookie, `__Host-mxi_csrf`.

- The documentation site's combined sitemap list now includes each locale's search page.
  The individual sitemaps already included them (WPM-T727).

- Release packaging now stops if an image has missing or malformed system package data,
  including either required API package (WPM-T725).

- CI pins the Rust coverage tool and checks its installed version before measuring lines (WPM-T725).

- CI checks the Rust load scenarios against the disposable service and verifies the stored changes
  after the timed streams. Technology guides now point to the recorded measurements (WPM-T749).

- CI lists built requirements with no test citation. The report now includes Swift, Android,
  and repository script tests. The requirements and design indexes link individual ids
  to their topic files, and the documentation checks flag stale links (WPM-T727).

- Local fast CI rebuilds the documentation site before checking its sitemaps. Tests that render the full
  site share the expected search documents and have a 30-second limit (WPM-T854).

- Timed load checks fail when a stream has no usable p95. Reports keep unknown latency distinct from zero
  (WPM-T853).

- Packaging an image preserves the other architecture's files. Publishing checks both release versions and
  revisions before loading or pushing either architecture (WPM-T856).

### Added

- Scheduled daily `link_token_purge` task (`04:45` UTC, tag `wpm`) deleting expired single-use
  link token hashes (`link_tokens`), closing threat model T32's recurring purge gap (WPM-T858).

- `GET /metrics.prom` now exposes `idempotency_cleanup_lag_seconds` (seconds the oldest expired
  idempotency replay copy has waited past its keep period, with no identities or payloads), and
  `spec/operations/backup-and-restore.md` records the post-restore and downtime purge deadline
  (WPM-R132, WPM-T669).

- Concern-route directory and owner-entered quarterly counts (`concern_routes` and
  `concern_route_quarterly_counts`, migration 160; `GET`/`POST /api/concern-routes`,
  `PUT /api/concern-routes/{pid}/quarterly-counts/{quarter}`): floored counts, `unknown` when
  unentered, optional unauthenticated directory via `WORKFORCE_PLANNING_MANAGEMENT_CONCERN_ROUTES_PUBLIC`,
  and zero concern records held in WPM (WPM-R298, WPM-D232, WPM-T658).

- Post-level temporary cover tracking (`acting_up`, `secondment`, `interim` kept separate beside
  total calendar days across renewals, with closed end plans `return`, `recruit`, `abolish`,
  `not_decided`; never fills a vacancy in the establishment): `position_temporary_covers`
  (migration 159), `POST`/`GET /api/positions/{pid}/temporary-covers`, and
  `GET /api/positions/temporary-cover-summary?organization=` (WPM-R291, WPM-D131, WPM-T651).

- Requisition status history and pipeline measures (`proposed`, `funded`, `evaluating`, `accepted`
  beside existing stages; optional stages controlled by `WORKFORCE_PLANNING_MANAGEMENT_REQUISITION_OPTIONAL_STAGES`,
  off by default): append-only `requisition_status_moves` table (migration 158),
  `GET /api/requisitions/{pid}/history`, and `GET /api/requisitions/pipeline-metrics?organization=`
  with calendar-day stage durations, unknown-start handling, and cancelled counts beside funded time
  (WPM-R292, WPM-R1, WPM-D234, WPM-D235, WPM-T650; UI screens deferred).

- Webhook and SCIM deliveries now classify each attempt as accepted, rejected (never retried),
  or deferred (retried up to the limit, then marked `given_up`). Administrators can list given-up
  webhook deliveries by subscription (`?status=given_up`, without payloads) and replay a chosen
  batch via `POST /api/webhook-subscriptions/{pid}/deliveries/replay` with the original event id
  and a new `X-WPM-Replay` id, audited and idempotent on re-run (WPM-R249, WPM-R250, WPM-D197,
  WPM-D198, WPM-T516, WPM-T517; UI screen deferred).

- Releases build both images for `linux/arm64` as well as `linux/amd64`, each on a runner of its own architecture, and
  publish `vX.Y.Z` serving both (WPM-R336, WPM-T856). The release workflow can be run by hand to rehearse without
  publishing. **Not yet used for a tagged release.**

### Changed

- The requirements trace no longer counts a specified or left-out requirement as built (WPM-T890).

- Workforce planning supply and cost projections (`src/controllers/planning/{staff,forecast,cost}.rs`)
  now compute directly over SQL-grouped `WeightedPerson` counts instead of repeating one `Person`
  struct per worker in memory (WPM-R142, WPM-D95, WPM-T672).

- Rust MSRV raised to `1.99` (`N-2` for stable Rust `1.101.0`) across the matcher,
  `entity-ref`, domain, load-test, and service manifests (WPM-T857).

- Release assets are now named for their architecture (`wpm-api-amd64.oci.tar`, `release-manifest-arm64.json`), so
  verifying a release needs `scripts/container-verify.sh --arch amd64` (or `arm64`). Bundles from earlier releases
  still verify without `--arch`.

## Service 0.4.2 - 2026-12-27

### Fixed

- Webhook delivery now limits work per run and per subscriber, and the scheduler reads mounted database
  credentials for history as well as tasks (WPM-T837, WPM-T838).

- Restore and test scripts pin each service command to its selected database. Load tests and database drills
  clean up only their own resources. A refused load test preserves the previous log (WPM-T839, WPM-T844, WPM-T845).

### Changed

- Aligned CI, the UI container and Pages on pnpm 12.31.0 (WPM-T846).

- Updated the API, UI and site dependencies and pinned both mobile builds to Lily `8173b0d0b0` (WPM-T846).

- **Dependency refresh, Stalwart 1.3.2, Keycloak 26.8.4, and Lily mobile pin update** (WPM-T835): updated Cargo
  lockfiles (`rusty_paseto 0.10.2` resolving `RUSTSEC-2026-0714`), npm packages across UI and site (holding
  `typescript` at `^6.0.3` until `typescript-eslint` and `svelte-check` support TypeScript 7), Stalwart (`v1.3.2` +
  CLI `2.0.2` with `defaultHostname`), Keycloak (`26.8.4`), GitHub Actions (`taiki-e/install-action v2.91.10`,
  `actions/upload-pages-artifact v5.0.1`), CI tools (`zizmor 1.33.1`, `cargo-nextest 0.9.154`, `oha 1.17.0`,
  `cargo-deny 0.22.3`), and the mobile apps' Lily Design System pin (`5fa23cf2cf`, `com.lilydesignsystem`).
  Supersedes Dependabot PRs #115, #116, and #117.

## Service 0.4.1, domain rules 0.4.1 and matcher 0.3.3 - 2026-12-26

### Added

- **Rootless Podman containerization and independent supply chain** (WPM-R330–R334, WPM-D278–D281, WPM-T834, WPM-T833, WPM-T715):
  `FROM scratch` static MUSL API image with `cargo-auditable` and jemalloc, hardened non-root UI and compose stacks,
  fail-closed `<SETTING>_FILE` secret mounts, shared Debian `mmdebstrap` + `buildah` base recipe (`deploy/base/`),
  `HIGH`/`CRITICAL` + CISA KEV vulnerability scan gate with mandatory package coverage checks, independent OpenSSH
  Ed25519 signing/offline verification replacing keyless Sigstore/cosign and GitHub attestations, self-hosted `zot`
  registry configuration (`deploy/zot/`), Dependabot `docker` tracking for `Containerfile`s, and a 4-step independence
  test script (`scripts/test-container-independence.sh`). See [containerization-in-wpm.md](spec/containerization-in-wpm.md)
  and [container-supply-chain-inventory.md](spec/governance/container-supply-chain-inventory.md).

### Changed

- Upgraded `axa` `0.27.0` to `0.31.0` and `axa-test` `0.18.0` to `0.22.0` (with `axa-postgres-sqlx 0.2.5`,
  `axa-cursor-pagination 0.1.7`, `axa-request-rate-limit 0.3.9`, and `axa-environment 0.2.2`), skipping the
  seven-calendar-day cooldown at owner request, and raised the service `rust-version` to `1.99`.

## Service 0.4.0, domain rules 0.4.0 and matcher 0.3.2 - 2026-12-25

- Review the [service upgrade notes](workforce-planning-management-service-with-rust/CHANGELOG.md) for
  organization-wide access, last days of employment, and overtime bands. The [domain API](workforce-planning-management-service-with-rust/crates/workforce-planning-management-domain/CHANGELOG.md)
  changes the inputs to overtime and minimum wage calculations.
- Payroll approval now requires the calculation revision. Upgrade the interface with the service and apply migration 155.
  Reopen and recalculate any run still awaiting approval at upgrade. See [payroll review](spec/payroll-compensation.md) (WPM-T830).
- Mobile retries, scheduled jobs, name matching and coverage checks follow the 25 December audit (WPM-T831).

## Service 0.3.0 and domain rules 0.3.0 - 2026-12-25

The interface, site and mobile app entries below landed since service 0.2.4.

### Security

- Service: four reads of a colleague's or another organization's records are narrowed (WPM-T804). See the service's changelog, which also lists every *Upgrade* note.

### Added — the interface's coverage is measured and held (WPM-T803, 2026-12-24)

- `pnpm run coverage` joins the interface's unit and browser tests: 95.35% of lines. A new CI job, `ui-coverage`, fails below 95%.
- The faults the new tests found are fixed: a list that could not be read is no longer called empty, and HR's roll-ups offer every organization. See the interface's changelog.

### Fixed — the site's search and what search engines read (WPM-T795, 2026-12-24)

- A search keeps its results when one language's index cannot be fetched, and draws twenty at a time. Each page has its own description, in its own language, and `hreflang` values are ones search engines accept.

### Fixed — English text left in every language (WPM-T781, 2026-12-24)

- Text built in the interface's code is translated, the service's own explanations are marked as English, and symbol-only buttons have names. New checks hold it.

### Fixed — a person reads the lists that are theirs (WPM-T827, 2026-12-24)

- With sign-in on, a person was refused their own policies, qualifications, assignments, equipment and mandatory learning, so "My mandatory learning" never loaded.

### Fixed — the last findings of the 2026-12-22 audit's second pass (WPM-T822 to WPM-T825, 2026-12-24)

- Interface: a refused change says so, nothing irreversible is one click, nothing hidden is sent, and a 360's scores and comment start empty for every rater.
- Service: a misspelt event transport stops the start, and overtime bands that cannot be read are refused. A deleted skill or wellbeing entitlement gives its name back.
  Several joiner, leaver, position, policy and pay-assessment records follow their own rules (the service's changelog lists them). *Upgrade:* check
  `WORKFORCE_PLANNING_MANAGEMENT_EVENT_TRANSPORT`, and run migration `20261224000154`.
- Both apps: an entry in the error list goes to the part of the form it is about. Android announces what was done.
- Scripts and CI: `cargo deny` reads the crates of every build, `make run-demo` starts both halves of the demo, and the site is published only from `main`.

### Fixed — plans, cover and records that said more than they knew (WPM-T820, WPM-T821, 2026-12-24)

- A plan is no longer shown as within its budget, or a tolerance as green, while a part of it is not known. A swap taken by somebody who is away is shown as a gap.
- Merging two skills takes everything with it: pools, courses, mappings, history, and people's own goals, aspirations and learning entries.
- A person who withdraws their notice goes back to `active`. Late events from a learning system no longer undo newer ones. People see their own engagement and
  aspirations, and managers their team's qualifications.

### Fixed — documents that described an older state (WPM-T805, 2026-12-24)

- The chief security officer's brief no longer lists four gaps that are closed, in every language. `SECURITY.md`, the threat model and the deployment guide say what is
  true today: the scheduled and image scans, the branch rule, and that the service sends no mail.

### Changed — one check for every gate, and no release without green CI (WPM-R308, WPM-T799, 2026-12-24)

- CI ends with one job, `every gate`, that is green only when all the others are, so a branch rule needs one name. A push to `main` no longer cancels the run before it.
- The release workflow stops when CI did not succeed on the tagged commit.
- CI builds the API's image once instead of twice and installs its Markdown linter instead of compiling it. A weekly workflow checks the locked crates and the
  newest release's image for new advisories (WPM-T801).

### Changed — payroll and the audit trail at size (WPM-T789, 2026-12-24)

- A payroll run reads and writes a thousand people at a time, not one: 20,000 people took 2.9 s where they took 80.1 s (one laptop, debug build), with the same payslips.
- A read that names many people records its audit entries in one statement, and the audit chain is checked in ranges, so a long one no longer meets the time limit of a
  single statement. *Upgrade:* one migration adds two indexes, on `benefit_enrollments` and `workers`; writes to those tables wait while they are built.
- A service that migrates when it starts (the demo, development) no longer holds its migrations to the time limits for a request (WPM-T791).

### Fixed — a restore ends with a service that can start (WPM-T800, 2026-12-24)

- `scripts/restore.sh` says when the service's own database user still needs its grants, and the drill starts the service as that user. *Upgrade:* restore as
  `wpm_migrator` between two runs of `postgres-roles/roles.sql` (`spec/operations/backup-and-restore.md`).
- `scripts/export-erasure-ledger.sh` no longer replaces a ledger that holds erasures the database has lost: it exits with 3 and leaves the file.

### Fixed — the mobile apps say what happened (WPM-T793, 2026-12-24)

- Both apps confirm a leave request, warn when it goes below the balance and show its year; a sign-in that the phone cannot store is said, not lost.

### Fixed — a subject-access export is whole, or says what it leaves out (WPM-T784, 2026-12-24)

- Service: the export has the goals and feedback of reviews, development plan items, assessment results, mentorship sessions, ergonomic items and injury reports, and
  names succession planning as left out. An erasure also scrubs a mentorship's focus and the leaving risk on a plan for the erased holder's role.

### Fixed — a double click or a retry does a thing once (WPM-T778, 2026-12-24)

- Interface and both mobile apps: the same request again is one action with one idempotency key until it succeeds, so a double click or a lost answer no longer
  makes two records.

### Fixed — typed text survives, and nobody signs words they have not read (WPM-T777, 2026-12-24)

- Service: changing, signing or agreeing a yearly review or a goal names the revision that was read, and is refused (`409`) when the other person changed it
  since. Interface: the page shows their words beside yours and keeps what you typed.

### Fixed — a failed read is never shown as none (WPM-T779, 2026-12-24)

- Interface: a page says what it could not read, in its own place, and shows the rest; another organization's records are never left under the name of the one
  just chosen.

### Fixed — typed numbers (WPM-T780, 2026-12-24)

- Interface: a number that cannot be read is refused by the field's name, where nine forms dropped it, cut it short or sent it as something else; fees, budgets,
  benefits and minimum cover are typed as ordinary amounts, not in cents.

### Fixed — lists and the org chart (WPM-T785, 2026-12-24)

- Service: candidates, expiring training and succession plans are filtered before they are cut, and paged; the org chart leaves out leavers and keeps the people
  who reported to them. Interface: the development page offers the rest of a long list.

### Fixed — webhooks, provisioning and the scheduler (WPM-T788, T790, 2026-12-24)

- Service: one slow webhook subscriber no longer holds up the others, and the webhook log is kept 30 or 90 calendar days; provisioning creates a user the identity
  provider has lost; the scheduler stops cleanly, makes up a missed run and reports when each job last succeeded (one migration).

### Fixed — from the audit (WPM-T769, T772, T774, T786, T787, 2026-12-24)

- Service: a hire obeys its requisition and the worker rules (one migration); a payroll run says which benefits it did not deduct and stays readable when a
  worker is deleted; the start check and the what-if agree, and an unknown demand is not a fit. The workforce figures in
  `/metrics.prom` are counted, not 0; an error from another service is no longer taken as a name. Interface: the run's page shows those benefits.

### Fixed — from the audit (WPM-T770, T771, T792, T811, T817, 2026-12-24)

- Service: leave requests no longer overlap, a handed-over shift is checked, and the remaining decisions are judged under a lock.
- Interface: payslips, goals, reviews and development plans say which of a person's records they are about; too many requests says so.
- Android app: sign-in no longer needs Android 13. A new check in CI, `scripts/check-android-api.py`, compares the app's platform calls with the oldest version supported.

## Service 0.2.4 and domain rules 0.2.4 - 2026-12-23

### Security

- Service: an erasure removes the person's events from the outbox. A migration does it for people already erased: read the upgrade note in the
  service's changelog first.

### Changed

- Codefloe replaces Codeberg as the code host in the EU: the evaluation page in every locale, the push addresses and the CI notes (WPM-T816).
- Dependencies: `axa` 0.27.0, four Lily components, and `install-action` 2.91.3 in CI.

## Service 0.2.3 and domain rules 0.2.3 - 2026-12-23

### Security

- Service: unshared reviews are withheld from their subject, pulse responses leave nothing that leads to their author, an erasure removes
  what is about the person only, and leave decisions at once no longer stall the service. Two migrations delete stored data: read the
  upgrade notes in the service's changelog first.

### Fixed — checks that passed without checking (WPM-T796–T798, 2026-12-23)

- `make test` fails when a demo test fails: `bin/test-demo` stops at the first failure and each option does what it says.
  `bin/test-github-discussions` fails when a page is wrong. The link and day-wording checks, the hooks and the change classifier read
  files whose names are not ASCII; 1,274 Markdown files had been skipped, and none held a fault.
- Dependabot: its own sign-off no longer fails the identifier check, and the `axa` crates update together. The four waiting service updates are applied.

### Fixed — wrong pay, lost data and a blocked upgrade, from the audit (WPM-T765–T767, T775, T776, T808–T810, 2026-12-22)

- Service: overtime pays one rate at every FTE; people working their notice are paid, and a run names who it leaves out; one payroll run for an
  organization and month; a v0.1.4 database can be upgraded; daily headcount snapshots count leavers. Interface: contact details cannot be
  wiped by a failed read, Cancel sends nothing, and Approve acts on the claim shown. Details and upgrade notes in each subproject's changelog.

### Added — an audit, and the work from it (WPM-T765–T807, 2026-12-22)

- [docs/audits/2026-12-22.md](docs/audits/2026-12-22.md): 179 findings in two passes, test coverage against 99%, and an advised order. The specification gains the
  proposed WPM-R320–R327 and WPM-D266–D268, plan section AC and 43 tasks, which cover the first pass.

## Service 0.2.2, domain rules 0.2.2, and matcher 0.3.1 - 2026-12-20

### Added — PQC credential signature agility, JSON-LD, and `/faq/` (WPM-T699, WPM-R319, WPM-D265, WPM-T764, 2026-12-20)

- Service / domain: algorithm-tagged `SignatureAlgorithm`, `SigningKeyMaterial`, `VerifyingKeyMaterial`, `jwks`, `sign_with`, and `verify_with` in `credential.rs`, plus two-key rotation env vars and `"alg"` / `"jwks"` on `GET /api/credentials/issuer` (WPM-T699).
- Documentation site (`workforce-planning-management.github.io/`): published [`docs/faq/index.md`](docs/faq/index.md) at `/faq/` with `nav.faq` across all 23 catalogues (22 non-English labels AI-written and unreviewed) and Schema.org JSON-LD `@graph` (`WebPage` / `FAQPage`, `WebSite` `SearchAction`, honest demo `SoftwareApplication` / `SoftwareSourceCode`, SPDX licenses, author ORCID) omitted on `/404.html` (WPM-R319, WPM-D265, WPM-T764).
- Dependencies, CI, and docs: updated Cargo and pnpm dependencies (`matcher 0.3.0`, `jiff 1.1.1`, `aws-lc-rs 1.20.0`, `croner 5.1.0`, `rustls 0.23.49`, `redis 1.8.5`, `sha2 0.11.3`, `tokio 1.54.2`, SvelteKit 3.5.3, Vite 8.4.4, `metrics 0.25.1`, `metrics-exporter-prometheus 0.19.0`), folded matcher contract tests into `tests/main.rs`, added `[profile.mutants]` to matcher and `overflow-checks = true` under release in `tests/load`, pinned `taiki-e/install-action` 2.91.1 and `actions/setup-node` 7.2.0, added `service` to the CI `msrv` job, bumped `SECURITY.md` to 2.3.1 (`v0.2.x`) and renewed `security.txt` expiry (`2027-12-01T00:00:00Z`), and harmonized specs, agent guides, skills, `llms.*`, and `spec/implementation-status.md`.

### Added — local smoke-first CI runner, change classifier, and pure-CPU test speed-ups (WPM-T762, WPM-T763, 2026-12-18)

- Added `scripts/ci-changes.sh` (`--local-projects`, `--needs-script-docs`) and `scripts/test-ci-changes.sh`, `scripts/ci-local.sh` (`--smoke`, `--changed [base]`, `--fast`, `--list`, `make smoke`, `make test-changed`), `.githooks/pre-push` with 4-mirror `pushurl` deduplication (`target/ci-local/pre-push.stamp`), `scripts/install-hooks.sh`, and `scripts/test-ci-local.sh`.
- Matcher `Cargo.toml` profiles (`[profile.dev.package."*"] opt-level = 2`, `[profile.test] opt-level = 1` + `overflow-checks = true`, `[profile.release] overflow-checks = true`) and Vitest `// @vitest-environment node` on 55 pure non-DOM UI unit test files (warm `vitest run` down from 7.00 s to 2.33 s across 62 files / 523 tests).
- Added [spec/tests/optimizations/index.md](spec/tests/optimizations/index.md) and linked it from [spec/index.md](spec/index.md), [spec/testing.md](spec/testing.md), `llms.json`, and `llms.txt`.
- **Not done / not verified:** `scripts/ci-local.sh --fast`, mobile `swift-test` / `kotlin-test` against a real Lily checkout, database/Playwright/container suites, and a live 4-mirror push were not run in this worktree (mirror deduplication was verified in throwaway repositories via `scripts/test-ci-local.sh`).

### Changed — Lily packages, themes and a record editor (WPM-T755–T758, 2026-12-18)

- Interface and site: the current `@lilydesignsystem` packages (a standing publish-age exception for that scope, approved by the owner) and
  every installed theme in the picker. Interface: an emergency contact can be edited. Service: six more kinds of read are audited. The
  checks that failed on the 2026-12-11 work are fixed. Details in each subproject's changelog.

### Added — supplier assurance: a pin, a name, a sign-in condition, read audits (WPM-T578, T579, T586, T603, T753, 2026-12-11)

- Service: a deployment can be pinned to its organizations, and a database knows which deployment it serves (production does not start
  unnamed); a token can be required to show a multi-factor sign-in (OIDC build); reads of another person's leave are audited; a test
  holds who learns what, field by field. Details and upgrade notes in the service's changelog.
### Security — the images are scanned, and the policy says how advisories are handled (WPM-T580, WPM-T581, 2026-12-11)

- `scripts/scan-image.sh` (Trivy from a digest-pinned image) runs in CI on both images and in the release before the push; a critical
  finding with a fix fails it. `SECURITY.md` 2.3.0 says what watches for advisories, what does not, and whose commitment a
  contractual fix window is.

### Added — the interface in the container demo, checked end to end (WPM-T715, WPM-T752, 2026-12-11)

- `podman compose up --build -d --wait` now brings up the web interface with the API. `scripts/demo-smoke.py` signs in, reads and
  saves through it; a `demo-smoke` CI job does the same with both images. A save through the interface had been refused (see the
  interface's changelog).

### Documentation — drift corrected (WPM-T727 part, WPM-T726, WPM-T718, WPM-T719, 2026-12-11)

- Threat-model rows T1, T20 and T33 to T35; record-of-processing rows 30 to 40; the DTAC C3.3 note; the operator's guide on CORS
  precedence, the interface behind a TLS proxy and three scheduled tasks it did not name; what happens to encrypted backups made before
  2026-11-30; a restore drill that runs the restore script's own replay. The tutorials are pages of the documentation site.

### Changed — toward health and government use, 2026-12-10 (WPM-T706–T709, T713, T723, T724, T750; WPM-R317, WPM-D260)

- Service: a paged timesheet whose daily overtime is from the whole day; `not_started` for a registration that has not begun; a withheld
  payslip amount is `null` and flagged, never `0`; the load tester's counts, percentiles and pacing. Details in the service's changelog.
- Interface: "Withheld" in place of 0.00, a blank tolerance not saved as 0, a skip-to-content link, the remaining unlocalized labels.
- Documents: two tutorials (`docs/tutorials/first-hour.md`, `docs/tutorials/evaluating-for-health-and-government.md`); the demo tutorial
  under `locales/`, in every locale, named settings that do not exist (`WORKFORCE_REQUIRE_AUTH` for
  `WORKFORCE_PLANNING_MANAGEMENT_REQUIRE_AUTH`, and others), so following it left sign-in on; corrected.
- `compose.yaml`: the API's health check calls the binary by its path, so `podman compose up --wait` passes.
- `spec/plan.md` section AB orders the open work for this audience.

### Changed — 2026-12-10 update pass (WPM-T740–T742)

- Assessed `docs/audits/codex-2026-12-03.md` into `spec/tasks.md` and removed it; fixed its first finding (a payroll run's roster, WPM-T740).
- PostgreSQL 19 everywhere a version is pinned (WPM-T741); jemalloc in place of MiMalloc for the musl build (WPM-T742, WPM-D258).
- Dependencies: Rust 1.100.1, `jiff` 1.1, syncpack 15.5, and the UI and site npm patch and minor updates (Svelte 5.60, Playwright 1.65.2).
- Closed Dependabot #60 as superseded by commit `073e1fd0`.

### Fixed — payroll run organization boundary, row-locked transitions, and live payslip uniqueness (WPM-T666, WPM-T667, WPM-T720, 2026-12-07)

- Enforced one organization-scope boundary across all payroll run endpoints in the Rust service and aligned `spec/auth.md` and `spec/organization-scope-and-concurrent-writes.md` (`WPM-T666`).
- Serialized `calculate_run` and run lifecycle transitions with `FOR UPDATE` row locking inside the write transaction (`WPM-T667`).
- Added partial unique index `payslips_live_run_worker_idx` via migration `000144` to guarantee at most one live payslip per run and worker (`WPM-T720`).

### Fixed — mobile leave UTC cancellation date and 500-scalar reason contract (WPM-T736, WPM-T737, 2026-12-07)

- Both mobile apps now evaluate leave cancellation eligibility against the service's UTC calendar date and refresh when returning to the foreground.
- The service (`domain` + `validation.rs`) and both mobile apps now count Unicode scalar values consistently for leave reasons (up to 500) and text length caps.

### Fixed — benefit enrolment date filtering in payroll and wellbeing (WPM-D256, WPM-T734, WPM-T735, 2026-12-07)

- Payroll calculation now deducts benefit plans only when the worker's enrolment dates overlap the run period (whole-period charge in v1).
- Wellbeing prompts and uptake conversion now count an enrolment as live only when it has started (`starts_on <= today` and `ends_on` absent or `>= today`).

### Changed — audit triage and parallel database test harness (WPM-T732, WPM-T738, WPM-T739, 2026-12-07)

- Assessed the two 2026-12-07 audit notes into `WPM-T734`–`WPM-T739` and removed `docs/audits/codex/`.
- Updated `scripts/nextest-db.sh` and `.config/nextest.toml` so parallel cloned-database tests use clean template clones directly and run up to four threads concurrently while keeping shared Redis tests serialized (`WPM-T738`).
- Applied Dependabot #60 (`taiki-e/install-action` 2.90.11) across `.github/workflows/ci.yml` (`WPM-T732`).

## Service 0.2.0 - 2026-12-07

### Security

`serde_json` 1.0.157 for RUSTSEC-2026-0649 and RUSTSEC-2026-0650.

### Changed — `axa` 0.25.0; `aws-lc-rs` in place of `ring` (WPM-T697, T698, 2026-12-06)

The database connection now offers the post-quantum hybrid key exchange. `ring` is still linked: dependencies require it.

## Service 0.1.6 and domain rules 0.2.0 - 2026-12-05

### Security (WPM-T730)

Own-request approval is refused; Keycloak sign-in without a role no longer carries write access (**check a custom policy**); pulse results hide more small groups; lookup failures no longer log addresses; several state changes take a lock. Details in the [service changelog](workforce-planning-management-service-with-rust/CHANGELOG.md).

### Changed — dependency updates (2026-12-05)

`redis` 1.8.3, `clap` 4.6.10, `vite` 8.4.0, `marked` 18.3.0, Lily `svelte-picker-bar` 0.11.0, `themes` 0.10.0 and `svelte-locale-translations` 0.7.0, and two CI actions.

### Fixed — time entry and long lists (WPM-T704, T705, 2026-12-05)

Each time entry may name its own time zone, since an organization may be in several; a day after today in it (or in UTC) is refused. In the web interface, "Show more" no longer stays disabled when the list refreshes while a page is loading.

### Fixed — pay and leave records (WPM-T701–T703, 2026-12-05)

A workweek split between two payroll runs keeps its overtime premium. Leave approved before its entitlement is granted is counted, and the negative-balance flag is set at approval.

### Changed — post-quantum cryptography and the audit files (WPM-T696–T715, 2026-12-04)

[How WPM applies the post-quantum guidance](spec/post-quantum-cryptography-in-wpm.md) and a [cryptography inventory](spec/governance/cryptography-inventory.md) are new. The files in `docs/audits/` were assessed into [spec/tasks.md](spec/tasks.md) and removed.

### Changed — organization scope on writes and related hardening (WPM-R302–R305, WPM-D242–D244, WPM-T681–T684, 2026-12-01)

A write into an organization now needs it in the caller's scope (`404` otherwise); HR, payroll, service, administrator and occupational-health personas by attribute, and a person's own record, are outside that rule. Subject access is for the subject, HR and administrators; a pulse result hides the complementary department; webhook endpoints must be https and not local in production; several state changes take a lock. Found as an unspecified change that broke the integration suite; specified, fixed (audit, retention and membership gates had refused every caller with sign-in on) and tested in part. See [spec/organization-scope-and-concurrent-writes.md](spec/organization-scope-and-concurrent-writes.md); WPM-T682–T684 list what is untested.

### Changed — lessons from DHCW's roadmaps repository (WPM-R299–R301, WPM-D238–D241, WPM-T673–T680, 2026-11-29)

In progress (WPM-T673–T676 and WPM-T678 partially built; WPM-T677 open). An assessment of a public Digital Health and Care Wales repository against WPM identified three
hardening items (same-origin proof on state-changing interface proxy requests, bounded key refetch on unknown key ids, and removing fixed pauses in tests) and two documentation updates (covering browser session handling in the threat model, and automating the "next free ids" check). See [the lessons](spec/lessons/20261129/index.md).

### Fixed — retrying a database restore (WPM-T665, 2026-11-29)

A failed archive import now rolls back its schema and data. The restore script checks a supplied erasure
ledger before import and reports how to resume if replay fails after the import commits.

### Added — mobile apps for iPhone and Android (proposed; WPM-R280–R284, WPM-T638–T642, 2026-11-23)

Two new subprojects, merged into `main` on 2026-12-05: `workforce-planning-management-mobile-app-with-swift` (Swift 6, SwiftUI,
Lily for Swift) and `workforce-planning-management-mobile-app-with-kotlin` (Kotlin, Jetpack Compose, Lily for Kotlin). The first
slice: connect and sign in through the system browser with PKCE, my time off, request and cancel leave. A pure core first; the
token only in the platform's secure store; nothing personal kept on the phone; no service change. English only; not yet run
against a service or on a device; no CI yet.

### Decided — OpenID Connect only, no SAML until a customer needs it (WPM-D222, 2026-11-21)

Sign-in stays OpenID Connect only. SAML is added when a customer needs it, as its own requirement; a provider that speaks only
SAML can meanwhile be brokered through Keycloak (not tested with WPM).

### Changed — `axa` 0.20.1 (WPM-T606, 2026-11-20)

`axa` 0.20.0 to 0.20.1, at the owner's request inside the minimum publish age. Only the unused `mail` feature changed; no code
changes.

### Changed — test and demo databases use `postgres`/`postgres` (WPM-T605, 2026-11-20)

The last trace of Loco.rs: the `loco`/`loco` superuser in CI, compose and scripts is now `postgres`/`postgres`.

### Changed — settings are named `WORKFORCE_PLANNING_MANAGEMENT_*` (WPM-R278, WPM-T604, 2026-11-20)

Every `WPM_*` setting is now `WORKFORCE_PLANNING_MANAGEMENT_*`, in the service, the UI, scripts, CI, compose and deploy
files. The old `WPM_*` and `HCM_*` names are still read, with a warning, for one release (WPM-D221).

### Added — one deployment, one database proposed (WPM-R277, 2026-11-20)

A deployment name bound into its database at the first start and checked at every start, before migrations, so a service
never starts against another buyer's database. Follows CRM-R105 in the sibling CRM. Proposed; WPM-T603.

### Added — supplier assurance proposed for a health buyer (2026-11-20)

`spec/supplier-assurance.md` and plan section Y: what a supplier hosting WPM for NHS Wales must evidence, what the software
already answers, and proposed support access grants, a tenant pin, MFA, column encryption, audit anchoring, residency, and
exit export and destruction (WPM-R267–R274, WPM-D214–D219, WPM-T574–T595). Nothing built.

### Added — per-person allocation in the service (WPM-T598, 2026-11-20)

Allocations can be recorded, confirmed, read with their month standings, and summarized against programme claims; named reads
are limited and audited. No screen yet.

### Added — the resource manager role (WPM-R276, WPM-T601, 2026-11-20)

A `resource_manager` organization role and the `wpm-resource-manager` identity-provider role, for the people who plan
allocations; it reads and writes allocations only.

### Changed — WPM tracks per-person allocation (WPM-D211, 2026-11-20)

The owner decided that WPM records a person's planned allocation per programme, product and service by month (WPM-R275,
WPM-T596–T600), amending WPM-D45 and WPM-D59; timesheets stay out.

### Added — planning depth proposed from customer feedback (2026-11-20)

Assessment and proposals in `spec/workforce-planning-and-scenarios.md` and plan section X: configurable pay scales and a
grade per post (Agenda for Change as the worked example), combined analysis, organizational units and services, allocation
signals, versioned scenarios with impact, and finance export (WPM-R254–R266, WPM-D207–D213, WPM-T553–T573). Nothing built.

### Changed — the documentation site is current (WPM-T542, 2026-11-19)

The accumulated site and documentation changes are published at
<https://workforce-planning-management.github.io/>; the live security notice
includes GitHub's private-advisory form.

### Changed — mutation tests retain incremental builds (WPM-T541, 2026-11-19)

The service and matcher use cargo-mutants' default test profile after controlled
cold and warm runs found the dormant non-incremental profile slower.

### Changed — stale advisory exception removed (WPM-T540, 2026-11-19)

`unsafe-libyaml` is no longer in the locked Rust dependency graph, so
RUSTSEC-2024-0449 is no longer accepted by `cargo deny` and will fail policy if
it returns.

### Added — a 95% whole-service coverage gate (WPM-T543, WPM-T544, 2026-11-19)

CI now runs the service's database-backed suites under tarpaulin and fails below
95%; the clean measurement is 95.71% (35,770/37,374). Direct tests cover the
former low points, and the alternate Keycloak unit build is reported separately.

### Fixed — exact minor units through the service and UI (WPM-T552, 2026-11-19)

Typed money is converted and formatted from decimal digits, and the service
and UI enforce the shared exact JSON integer range on writes and reads.

### Added — test coverage with cargo-tarpaulin (WPM-T539, 2026-11-17)

CI's `coverage` job holds the domain crate and the matcher at 95% of lines (97.21% and 98.75% today); with every database-backed
suite, the service as a whole is at 95.61%.

### Added — benchmarks of a request's own work, and a comparison script (WPM-T527, 2026-11-17)

`cargo bench --bench requests` measures the read classification, the directory search and its JSON, the CSV import and export,
and a link token's hash; `scripts/bench-compare.py` fails on a run slower than a saved baseline, on one quiet machine.

### Changed — no `aws-lc-rs` in the Keycloak build (WPM-T536, 2026-11-17)

`jsonwebtoken` signs and verifies through a small provider on `ring`, which the service already uses for TLS, so `aws-lc-rs`
is gone from every build. The provider never verifies an HMAC token.

### Changed — GitHub's private vulnerability reporting is on (WPM-T537, 2026-11-17)

A vulnerability can be reported privately through the repository's Security tab as well as by email. `SECURITY.md` 2.1.0 and
the site's `security.txt` name both.

### Changed — the integration tests in fewer binaries (WPM-T534, 2026-11-17)

`tests/main.rs` holds the request suites and the checks; `tests/enforcement/` holds every suite that needs only sign-in and the
reference policy. 37 test binaries became 20, and relinking them after a library change is about a fifth quicker. The suites
that need a setting of their own stay apart. `enforcement_payroll_checks`, which CI never ran, now runs.

### Changed — `axa` 0.20 (WPM-T533, 2026-11-17)

`axa` 0.19.0 to 0.20.0 and `axa-test` 0.10.0 to 0.11.0, at the owner's request inside the minimum publish age. Zstd is now an
opt-in feature of `axa`, and WPM leaves it off: responses are compressed with gzip, Brotli or deflate, and the C zstd library
is no longer built.

### Changed — the matcher 0.2.0, published, and no chrono in the service (WPM-T532, 2026-11-17)

`workforce-planning-management-matcher` 0.2.0, on jiff, is on crates.io, and the domain crate uses it. chrono is now in neither
the service's normal nor its build graph; it remains only as a test dependency, through `axum-test`.

### Changed — the scheduler's cron expressions on jiff (WPM-T531, 2026-11-17)

`cron` is replaced by `croner` 4.0.3 with its `jiff` feature, so the scheduler is jiff from end to end and the service has no
`chrono` dependency of its own; chrono now reaches it only through the published matcher 0.1.0.

### Changed — `axa` 0.19 (WPM-T530, 2026-11-17)

`axa` 0.17.0 to 0.19.0 and `axa-test` 0.8.0 to 0.10.0, at the owner's request inside the minimum publish age. `axa` no longer
turns on sqlx's `chrono` feature, so chrono now reaches the service only through `cron` and the published matcher 0.1.0.

### Changed — the domain logic and business rules are their own crate (WPM-T529, 2026-11-17)

`src/rules/` is now `workforce-planning-management-service-with-rust/crates/workforce-planning-management-domain/`, a crate with
no database, web framework, runtime or clock (WPM-D203). The service re-exports it as `rules`, so every path still works.
Not a build speed-up: the separation is the point. CI's fmt, clippy and unit tests now cover the whole workspace.

### Changed — dates and times are jiff, not chrono (WPM-T528, 2026-11-17)

The service and the matcher use `jiff` for every date and instant, as `spec/rust-axum-stack.md` asked (WPM-D202). An instant in
an API answer now ends in `Z` (`2026-11-17T09:30:00Z`) where some ended in `+00:00`; days are unchanged. chrono stays only where
another crate needs it: `cron`, the sqlx feature `axa` turns on, and the published matcher 0.1.0.

### Added — mutation testing with cargo-mutants (WPM-T526, 2026-11-17)

CI's new `mutants` job tests the mutants in each push's changed lines of the service's pure rules and of the matcher
(`scripts/mutants-diff.sh`), and fails on one that survives. The matcher now catches every viable mutant (nine new tests); the
service's security headers gained the two unit tests the first run showed were missing.

### Added — a formal security policy (WPM-T525, 2026-11-17)

`SECURITY.md` 2.0.0 sets out the scope and what is out of it, the supported versions, what a report contains, target times by
severity, coordinated disclosure with advisories and CVE ids, credit, and a safe harbour. The site serves a matching
`/.well-known/security.txt` (RFC 9116), and its deploy now includes that dot-directory.

### Added — a register of deliberate departures (WPM-T519, 2026-11-17)

[spec/deliberate-departures.md](spec/deliberate-departures.md) lists 36 places where WPM departs on purpose from a statute, a
standard or a sibling app's contract, and 8 more to confirm, each with a column for the accountable person's sign-off.

### Added — a report of the requirements no test cites (WPM-T512, 2026-11-17)

`scripts/trace.py` lists each requirement a done task cites that no test names. Report only: the first run finds 111 of 231.

### Changed — the MSRV job reads `rust-version` (WPM-T520, 2026-11-17)

CI checks the matcher and `entity-ref` on the toolchain each `Cargo.toml` declares, so raising a crate's `rust-version` moves
the check with it.

### Changed — a time limit on every CI job (WPM-T508, 2026-11-17)

Every job in `ci.yml` and `release.yml` stops at about twice its slowest recent run, instead of GitHub's six hours, and
`scripts/check-job-timeouts.py` fails CI on a job without a limit.

### Changed — `axa` 0.17 (WPM-T524, 2026-11-17)

The service moves from `axa` 0.15 to 0.17, inside the minimum publish age at the owner's request. It gains a `health` command,
and a trailing slash on an API path redirects instead of answering `404`.

### Added — the privacy notice in every locale, and the app's footer links to it (WPM-T523, 2026-11-17)

The notice now covers the WPM application as well as the website: the application keeps the theme, text size and language,
the sign-in cookie and the content editor's settings, and the notice says so, including that the application keeps the
theme and text size before the reader chooses. It is at `/<locale>/privacy/` in all 21 locales (AI-written translations,
not reviewed), moved from `docs/website-privacy-notice.md` and from `/privacy/`. Every page of the application ends with a
footer linking to the notice in its language.

### Added — the website's privacy notice, and a theme kept in a cookie as well (WPM-T522, 2026-11-16)

The website keeps a chosen theme in `localStorage` and in a first-party cookie, so either alone brings it back, and keeps a
chosen text size in `localStorage`. Nothing is kept until the reader chooses; a first visit used to keep the theme and
the text size it started with. A new page, `/privacy/`, linked from every footer, says what the site keeps, why, and how to remove it. The site's
picker bar is 0.7.0 (theme picker 0.4.0); the UI's is unchanged.

### Changed — every Lily package to its latest, and 63 themes (WPM-T505, 2026-11-16)

In the UI and the site. The theme picker offers six more themes: Australia agriculture, Brazil, Canada, the European Union,
Japan and Singapore. Nothing else a reader sees changes.

### Added — an hour's soak (WPM-T502, 2026-11-15)

At 10,000 workers under mixed reads and writes for an hour, no request failed, memory rose to 40 MiB and fell back to 35 MiB,
and the database connections held at the pool's size. Results are in `BENCHMARKS.md`.

### Changed — the site and the UI ask for the same TypeScript (WPM-T501, 2026-11-15)

The site asked for `typescript` `6.0.3` exactly and the UI for `^6.0.3`; both now ask for `^6.0.3`, and `syncpack lint` is
clean. The installed version is still 6.0.3.

### Fixed — error text is red again (WPM-T500, 2026-11-15)

Since WPM-T497 an error in the UI read almost as body text. It is red again in light and dark, and still holds WCAG contrast.

### Changed — Lily's ThemePicker 0.3.2 in the UI and the site (WPM-T504, 2026-11-16)

From 0.3.0 to 0.3.2, in both lockfiles. Nothing a reader sees changes: the release adds two options that WPM does not turn on.

### Changed — the service is on `axa` 0.15 (WPM-T503, 2026-11-16)

From 0.14.0 to 0.15.0, with `axa-test` 0.6.0. No code changes and nothing for an operator to do: the release adds unique
and cron jobs, mail and object storage, which WPM does not use. See the service's `CHANGELOG.md`.

### Changed — the UI follows the browser's light/dark setting (WPM-T499, 2026-11-15)

A reader who has not chosen a theme gets light or dark from the browser's setting, as on the website; a theme chosen in
the picker still wins.

### Changed — the service is on `axa` 0.14 (WPM-T498, 2026-11-15)

From 0.13.0 to 0.14.0, with `axa-test` 0.5.0. No code changes and nothing for an operator to do: the release adds tenant
support and MySQL settings that WPM does not use. See the service's `CHANGELOG.md`.

### Changed — light and dark must pass; other themes are the reader's choice (WPM-T497, 2026-11-15)

Axe checks every UI page and the website in the light and the dark theme, and a violation there fails the run. Any other
Lily theme stays on offer and is not held to it; the website reports its violations without failing. The UI's links,
filled buttons and error text now hold contrast in dark ([spec/themes-and-contrast.md](spec/themes-and-contrast.md)).

### Added — load scenarios and benchmarks (WPM-T495, WPM-T496, 2026-11-15)

`scripts/load-test.sh` has a concurrency ramp, reads and writes at once, a soak and `LOAD_CHECK`, which fails a run that misses
the bar; CI's `load-smoke` job fails on any failed request under mixed load. Criterion benchmarks measure the rules a view runs
per worker and the matcher; CI runs each once. Results are in `BENCHMARKS.md`.

### Added — syncpack, for dependency versions across the UI and the site (WPM-T494, 2026-11-15)

A root `package.json`, for tooling only, holds `syncpack`; `pnpm exec syncpack lint` at the root says where the UI and the site ask
for different versions of the same package. Not in CI yet.

### Fixed — the demo banner is back (WPM-T493, 2026-11-15)

Every demo page again says the data is fictitious, with the tour's Step n of 34, and the demo user is a real demo worker.
See the UI's `CHANGELOG.md`.

### Changed — Rust 1.100; the MSRV is 1.98 (WPM-T492, 2026-11-15)

The pinned toolchain is 1.100.0. The matcher and `entity-ref` declare 1.98, stable minus two, and CI checks them on it; the
service still declares 1.99 (WPM-T390). Nothing a user sees changes.

### Changed — Playwright 1.65 (WPM-T491, 2026-11-15)

`@playwright/test` 1.64.1 to 1.65.1 in the UI and the site, for their browser tests only. Nothing a user sees changes.

### Changed — the service is on `axa` 0.13 (WPM-T490, 2026-11-14)

From 0.12.1 to 0.13.0, with `axa-test` 0.4.0. **An operator may need to act:** a browser on another site that writes to the
service is refused unless its origin is in `CORS_ALLOWED_ORIGINS`. The UI, which calls the service through its own server, is
unaffected. See the service's `CHANGELOG.md`.

### Changed — the service is on `axa` 0.12 (WPM-T489, 2026-11-14)

From 0.11.0 to 0.12.1, with `axa-test` 0.3.0: renamed features and modules, and nothing a client or an operator sees changes. See
the service's `CHANGELOG.md`.

### Changed — the API's port is 1241, not 5150 (2026-11-13)

The service, its container and `compose.yaml`, the UI's default API address, CI, the check and demo scripts, and every document
use port 1241. **An operator must act:** move whatever names 5150, or set `PORT=5150`. See the service's `CHANGELOG.md`.

### Changed — the service uses `sqlx` alone; SeaORM is gone (WPM-D184, WPM-T466, 2026-11-13)

The last of the move from SeaORM to `sqlx`: the table row types are plain structs, and the `sea-orm` crate is no longer a dependency.
Nothing a client or an operator sees changes. See the service's `CHANGELOG.md`.

### Added — the path to production, with a readiness slider on every item (WPM-R246, WPM-D194, WPM-T488, 2026-11-13)

`/<locale>/path-to-production/` on the site, from `locales/<locale>/path-to-production/index.md` in all 21 locales: what production use would
mean for WPM, and 18 items between WPM and it, each with the author's dated estimate from 0 to 100 per cent, what it rests on and what remains, shown
with a Lily slider that a reader may move (nothing is saved). Every "not a production HR or payroll system" notice now says "not yet ready for
production use" and links to the page. Not done: the application's own home notice, and a review of the translations.

### Added — an employee's mandatory training and certifications in one place (WPM-R245, WPM-D192, WPM-T487, 2026-11-10)

`/me/required`, first on My profile: what is mandatory, what is due or overdue, which certifications the role requires and when
they expire, each with a link to act.

### Added — walkthroughs for learning WPM (WPM-R244, WPM-T486, 2026-11-10)

Task-by-task walkthroughs for an employee, a manager and HR, reached from the tour and the help page.

### Added — getting help (WPM-R243, WPM-D191, WPM-T484, 2026-11-10)

A Help link in every header of the app, a help page, and every error saying what to try with a link to help. `README.md`, the
documentation index and the site's English landing page have a Getting help section pointing to the issue tracker.

### Security — a caller can no longer name its own rate-limit bucket (WPM-R239, WPM-D187, WPM-T471, 2026-11-07)

**An operator must act.** Behind a proxy, set `TRUSTED_PROXIES`, or every caller shares the proxy's bucket. `WPM_TRUST_FORWARDED` does nothing now, and boot warns if it is set.

### Changed — from Loco to axa (WPM-D183, WPM-T465, 2026-11-05)

The service runs on Axum and axa. Settings are environment variables, `APP_ENV` names the environment, and the scheduler is `workforce-planning-management scheduler`. Automatic ETags are gone, and `JWT_SECRET` and `SMTP_*` are no longer read.

### Added — starting a course from a goal (WPM-R236, WPM-D182, WPM-T464, 2026-11-05)

A person enrols at once on a course whose recorded fee is zero. Anything else, including an unknown fee, goes to a manager above them to approve or decline.

### Added — a goal's target and courses (WPM-R233, WPM-R235, WPM-T463, 2026-11-05)

The goal form sets a target level, a live goal lists the courses for its skill with their fees, and a manager can make a report's skill gap a proposal. Nothing enrols anyone.

### Added — from a skill gap to a goal, with evidence beside the claim (WPM-R233, WPM-R234, WPM-T462, 2026-11-05)

A person can make a skill gap a proposed goal, and a goal with a target level shows their declared level beside it. Evidence never moves a goal.

### Added — incidents and legal pay floors in the human capital report (WPM-R147, WPM-T425, 2026-11-05)

The report counts work-related incidents by class, with small groups withheld, and gives the share of pay periods with a payslip below a legal minimum, which is indicative. An organization that has never recorded an incident shows unknown, not zero.

### Added — the website in Arabic and Hindi (WPM-R231, WPM-T461, 2026-11-05)

Landing pages, the demo tutorial and the site's own words in Arabic and Hindi, written by AI and not reviewed by native speakers. The comparison pages and repository documents stay English.

### Added — the injury record and the research behind it (WPM-R221, WPM-T412, WPM-T421, 2026-11-05)

What an employer must report and hand over in the eleven jurisdictions, with sources, in `spec/injury-and-separation-duties.md`. An injury record that proves a report and points to the statutory record, with no description.

### Changed — why someone left is HR's (WPM-D178, 2026-11-05)

### Added — the separation record (WPM-R222, 2026-11-05)

HR adds the final pay date and a pay summary reference to a leaver record and exports a period's leavers as a CSV, with every gap named, for a payroll service to submit. WPM submits nothing.

### Added — the PADR record and the goals screens (WPM-R172, WPM-R232, 2026-11-05)

A manager opens a personal development review with someone below them, both write it, and both sign. Its objectives are the person's goals in its period, frozen at the first signature; a correction is a new version and never moves the due date. HR reads counts and no content. A manager can now propose a goal from a screen, a goal can link a skill, a plan step and an outside objective, and the other person is told when something waits for them.

### Added — individual goals (WPM-R224 to WPM-R226, 2026-11-05)

A person and a manager agree a goal and follow it through the year with measures and check-ins, a review lists the goals of its period with both outcomes and freezes a snapshot when shared, and HR sees counts with a floor. Nothing scores a goal. The PADR link waits for the PADR record.

### Added — what learning costs and returns (WPM-R227 to WPM-R230, 2026-11-05)

A course can carry a fee, a plan shows its fees beside the cost of its hours, a seat compares training a candidate with hiring, a stated benefit gives payback and net present value, and a department sees recorded fees against a budget. Unknown stays unknown and says what is missing. Decisions WPM-D172 to WPM-D174 confirmed by the owner; the bridge to the project portfolio (WPM-T452) is still open.

### Added — my payslips (WPM-R178, WPM-T324, 2026-11-04)

A person's own payslips from approved and paid runs at `/me/payslips`, with the year to date per tax year and currency, a printable payslip, and a query that payroll sees and closes and that changes no amount. The tax year start is the parameter `payroll.tax_year_start`, with no default: with none configured no year to date is shown. Details in the service and UI changelogs.

### Fixed — the tutorial says how the service finds its database (WPM-T457, 2026-11-04)

Run end to end for the first time, the tutorial left a reader with a connection timeout: step 2 now gives `DATABASE_URL` and its default.

### Added — the website's own not-found page (WPM-T456, WPM-R231, 2026-11-04)

A wrong address on the site now shows a page in English, Welsh and Mandarin with a link home, in place of GitHub's generic error.

### Changed — the website's wording is neutral (WPM-T455, WPM-D175, 2026-11-04)

The landing pages, tutorial and comparison pages read as a business analyst's description, in English, Welsh and Mandarin (AI-written, unreviewed). The facts are unchanged.

### Changed — the website welcomes visitors: picker bar, translations, tutorial and comparisons (WPM-T454, WPM-R231, WPM-D175, 2026-11-04)

<https://workforce-planning-management.github.io/> is now a landing page (benefits, features, a comparison, who it is for), with a guided tutorial at `/<locale>/start/`, comparisons at `/compare/<slug>/`, the full Lily picker bar (all 57 themes, search and share), the site's own words in English, Welsh and Mandarin (AI-written, unreviewed), and sitemaps. The document index moved from `/` to `/docs/`. Not done: the other 13 locales have no landing page.

### Added — the GitHub Pages documentation site is published (WPM-T399, WPM-R217, WPM-D150, 2026-11-04)

The site built in WPM-T392 is live at <https://workforce-planning-management.github.io/>, exported with `make publish-github-pages` to the new repository `workforce-planning-management/workforce-planning-management.github.io` and deployed by its GitHub Actions workflow. Not done: a sibling clone of the export, and a `404.html` for the site.

### Added — an advisory statutory-overtime check for a payroll run (WPM-R219, WPM-D157, WPM-T418, WPM-T419, 2026-11-03)

`GET /api/payroll-runs/{pid}/overtime-check` (HR and payroll) derives each worker's statutory overtime for the run's period from approved time, week by week, using the bands configured for their place of work and the overtime status a person recorded on their seat. An exempt seat is `exempt` (with whether its salary is below the configured weekly floor), a seat nobody recorded or a worker with no seat is `unknown`, and a place with no bands is `no_limit_configured`; none of them reads as no overtime. It changes no payslip, and a monthly band is not derived.

### Added — overtime parameters and a position's overtime status (WPM-R219, WPM-D157, WPM-T417, 2026-11-03)

Four registry parameters (`overtime.bands`, `overtime.premiums_add`, `overtime.none_by_law`, `overtime.exempt_salary_floor_minor_weekly`) and a position's `overtime_status` (`exempt`, `non_exempt`, `unknown`; migration `m20261103_000119`; default `unknown`, a person's entry and never inferred). `/positions` shows it and takes it when a seat is planned. The API docs call today's derivation contractual overtime. No figure is built in; nothing reads the parameters yet.

### Added — statutory overtime as bands, the pure core (WPM-R219, WPM-D162, WPM-T418, 2026-11-03)

`rules::statutory_overtime`: bands per day, week or month (a threshold in minutes and a multiplier in basis points); where bands overlap the rule set takes the highest or adds the premiums; an exempt post, an unrecorded status and no configured rules are each said and never read as no overtime; the premium on the base hourly rate is rounded once. Nothing is wired to the registry, the payslip or the API yet, and no figure is built in.

### Added — mandatory learning rolled up by group, and a configurable due-soon window (WPM-R170, WPM-D168, WPM-T434, 2026-11-03)

`GET /api/learning-requirements/rollup?by=department` (or `staff_group`) adds each requirement's counts per group, each group meeting the floor of ten on its own; a group not recorded is its own row and a person with two contracts counts in both. `/mandatory-learning` has a "Roll up by" choice, and the share column is headed "Share in date" so it no longer repeats the count's heading. The due-soon window is set by `WPM_LEARNING_DUE_SOON_DAYS` (1 to 366 calendar days; anything else is the default 90). Five more strings in 13 locales (AI-written, unreviewed). Not done: position audiences and the England framework import.

### Added — qualifications and the qualification gap (WPM-R171, WPM-T316, 2026-11-02)

A person's qualifications, declared until HR verifies them with an evidence reference (no certificate stored), and the gap against the qualifications their current role asks for. A declared one is never shown as met. Details in the service and UI changelogs; the rest is WPM-T435.

### Added — managers read their reports' qualifications (WPM-R171, WPM-T435, 2026-11-02)

`GET /api/workers/{pid}/team-qualifications` lists each person below a manager by name with their qualifications and the gap against their current role (a work record, as for mandatory learning), and a panel on `/me` lists reports whose role asks for something not held verified and in date. No role recorded is not shown as clean. A daily task now reminds the person and their manager when a qualification is about to expire (WPM-D167). HR also gets a queue of declared qualifications awaiting verification (`GET /api/qualifications/unverified`, a `/qualifications` screen).

### Security — the matcher crate gets a cargo-deny gate (2026-11-01)

The matcher now has a `deny.toml` (the policy CRM's matcher uses) and the `deny` CI job checks it, as it already checked the service. The zizmor lint exits clean: every Dependabot entry has a cooldown of 7 calendar days, release steps pass expressions through `env`, and the matcher crate is watched.

### Security — workflow lint matched across the family (2026-10-31)

- `zizmor` runs in CI (`workflow-lint`). Checkouts no longer persist credentials; the release job uses no build cache.
- `scripts/check-actions-pinned.py` gained `--actions-only`, ignores `*:local` images and YAML aliases, and checks anchored images (the same file is now in PPM and CRM, which pin every image by digest too).
- `rust-toolchain.toml` pins Rust 1.99.1 for the whole repository, as PPM and CRM do (CI used whatever stable the runner had). `cargo fmt --check` is clean under it; the MSRV job names its own toolchain.
- README: "Works on its own".

### Added — example profiles hold the statutory defaults; WPM-T384 is done (step 3)

The demo seed puts the Pay Transparency Directive's values in an example `EU` profile and the flexible working values in the example
`GB` profile, and gives each demo organization a home jurisdiction; the demo behaves as before. Every row is an example that says it
was not read. What WPM-T384 did not move (the AI Act date, the sex category, the payroll stub) is WPM-T409, not started.

### Changed — statutory defaults are read from jurisdiction profiles first (WPM-T384 step 2, WPM-D153)

Flexible working, the resignation notice, pay information, the pay range gate, the joint assessment, the pay-gap tiers and the eight
retention horizons are now read from the organization's jurisdiction profile first (a worker's place of work, or the organization's
home jurisdiction), then the `WPM_*` setting, then the default; the statutory defaults page says, per organization, which. **Not
moved:** the AI Act date, the sex category and the payroll stub, each with its reason in the task. **Not tested:** the new `*_basis`
fields on the three `/api/me` answers.

### Added — an organization's home jurisdiction (WPM-T384 step 1, WPM-D153)

The product owner's decision of 2026-10-31 is recorded: a reader about the organization as a whole uses the chain of the
organization's home jurisdiction, which HR sets; a reader about one worker uses that worker's. The service stores it and HR can set it;
**no reader uses it yet** (the next steps of WPM-T384).

### Changed — the country picker; WPM-T382 is done (WPM-D152 question 3)

The country of an address is picked by name in the page's language and stored as its ISO 3166-1 code; an organization may add a code
ISO 3166-1 lacks (such as `XK`) as a national jurisdiction code, and the API refuses any other. **Not verified:** the 249-code list.

### Added — telephone numbers kept three ways (WPM-T382, WPM-D152 question 2)

A number is kept as typed, as ASCII digits (search, export) and as E.164 where it can be derived from a `+` or a known country, never
guessed; existing rows are backfilled; HR can find a worker by number. **Not verified:** the calling-code table (91 countries). Also
fixes the stale `spec/implementation-status.md` of the previous push (counted from files not yet committed).

### Changed — addresses follow the country's order, or are one free-text block (WPM-T382, WPM-D152 question 1)

The contact details form shows the address in the chosen country's order and with its labels for ten countries, and offers one
free-text block (a new column) for a country the table lacks. **Not verified:** the ten entries were not read against their source
(Google libaddressinput data). The stored forms of a telephone number and the country picker (D152 questions 2 and 3) follow.

### Added — example India and Japan jurisdiction profiles in the demo (WPM-T385)

The seed and `scripts/demo-data.py` load example profiles for India (a federal chain: a state under the country) and Japan beside the
UK-shaped one, every value labelled `example`, none read against its law. **Not done:** moving the other `WPM_*` defaults into profiles
(WPM-T384 remains open).

### Changed — public holidays follow the organization's weekend, and one rule kind is not Gregorian (WPM-T379)

A substitute holiday follows the weekend days in the organization's jurisdiction profile (or the example pack's own), a holiday can be a
fixed day of the tabular Islamic calendar, and a fourth example pack (Saudi Arabia, unverified) has a Friday and Saturday weekend.
**Not done:** lunisolar calendars. **Not verified:** the new pack.

### Changed — working-time limits come from jurisdiction profiles (WPM-T380)

The working-time guardrails no longer hold 17 weeks, 48 hours and 11 hours in code: each worker's limits come from their organization's
profile for where the work is done, a worker with none configured is counted as "no limit configured" (never as a pass), and the demo
seed loads an `example` profile in the UK's shape. HR records codes and append-only parameter rows through three new endpoints.
**Not done:** a screen for profiles. **Not tested:** the HR-only refusals under sign-in.

### Added — the jurisdiction parameter registry and its one resolver (WPM-T407)

The pure core of WPM-D144 in the service: a registry of five parameters, the chain of jurisdiction codes from the place of work, and
`resolve`, which says where each value came from and answers "unknown", never a number, when nothing is configured. **Not done:** no
table, endpoint or rule uses it yet.

### Changed — the product owner's decisions of 2026-10-31 are recorded (WPM-T406)

WPM-D144 (the jurisdiction profile design as written), WPM-D145, WPM-D149 and WPM-D151 now say they are confirmed; WPM-D152 records
the answers (both address forms, a telephone number kept as typed, as ASCII digits and as E.164 where it can be derived, the country
picker with deployer-added codes); CRM's one deployer-held HR token (CRM-D16) is recorded as the accepted design in
`spec/cross-app-bridges.md`. Spec only. **Not done:** nothing that depends on these decisions is built by this change.

### Added — overtime under a configured contracted day is request-tested (WPM-T405)

A request test sets `WPM_CONTRACTED_DAY_MINUTES` and checks that both the timesheet's derived overtime and the payslip's overtime line
count from the deployer's day, scaled by FTE. No code changed. **Not done:** the day together with configured month minutes. **Not
tested:** any reader of the day other than the timesheet and payroll.

### Fixed — the Pay Transparency Directive's defaults no longer claim to have been read (WPM-T404)

The five defaults that rest on Directive (EU) 2023/970 said `read`, but the Directive was only ever seen as search excerpts of its
EUR-Lex text and the Commission's FAQ (WPM-T268). They now say `unverified` in `GET /api/statutory-defaults`, the gap report and joint
assessment bases, and the `/statutory-defaults` page; each reference keeps its Article and says it came from excerpts. **Not done:** the
Directive was not fetched or read now, so the values themselves are no better checked than before. **Not tested:** the page's
"read" label, which no row uses any more.

### Added — a page that shows whose each default is (WPM-T403)

`/statutory-defaults` in the UI shows, read only, each setting's value in force, whose its default is, whether that source was read, and
whether the deployment set it. Its strings in the 12 other languages are machine drafts, unreviewed. **Not done:** changing a setting
from the page (by design); the jurisdiction shown as a translated name. **Not tested:** right to left and phone width beyond axe; against
a real service.

### Added — whose the AI Act date and the pay gap's sex category are (WPM-T402)

`GET /api/statutory-defaults` now also lists `WPM_AI_ACT_APPLIES_FROM` (the EU's, **unverified**: the date came from the Commission's
AI Act Service Desk, not the amending act) and `WPM_PAY_GAP_SEX_CATEGORY` (a starting point, no regime's), and the pay gap report is
request-tested with the deployer's own reporting tiers. **Not done:** moving the defaults into jurisdiction profiles (waits for the
D144 registry); the Digital Omnibus itself was not read. **Not tested:** the CSV and the AI register's answer with the settings changed.

### Fixed — the payroll stub's settings are tested (WPM-T401)

The payroll stub's five settings are now tested: unit tests for every valid and invalid shape, and a request test that a deployer's
yen stub calculates and refuses a worker paid in pounds. A calculation no longer says its stub was `configured` when a currency was
refused for want of its own allowance and rate and the example stayed in force. **Not done:** a real tax table; more than one stub per
deployment. **Not tested:** the overtime line and the timesheet's overtime with a configured contracted day, in a request.

### Changed — the demo data is not only GBP (WPM-T385, part)

The seed adds an organization paid in yen with a requisition and a benchmark in yen, and a benchmark and a benefit plan in Kuwaiti
dinars; `scripts/demo-data.py` adds expense claims in yen and dinars, each amount in its currency's own minor unit. **Not done:** the
example India and Japan jurisdiction profiles, which wait for the D144 registry; the yen and dinar amounts were not looked at in the UI.
**Missed, then fixed:** the documentation site's copy of the documents was not re-synced before the push, and CI's site job failed.

### Added — whose each statutory default is (WPM-T384, part)

Every `WPM_*` setting whose default is one regime's value (flexible working, resignation notice, pay information, the joint pay
assessment, retention, the payroll stub) now says whose: the EU Directive's Articles (read), Great Britain's flexible working rules
(unverified), an example, or a starting point that is no regime's, in `GET /api/statutory-defaults` and in the spec. The pay-gap
reporting tiers are configurable (`WPM_PAY_GAP_TIERS`, or `none`). **Not done:** moving the defaults into jurisdiction profiles, which
waits for the D144 registry, not yet confirmed; the female and male columns of the pay-gap page.

### Changed — the payroll stub is not one country's (WPM-T383)

The stub tax's allowance and rate, the working minutes in a month and the 7.5-hour contracted day are settings; unset, the stub is an
example in the UK's 2025-26 shape written for GBP, the calculation says so, and a payroll run that would pay anyone in another currency
is refused instead of being taxed with pounds read as another unit. **Not done:** a real tax table; one stub per deployment, so an
organization paying in two currencies cannot run payroll for both. **Not tested:** the new settings themselves.

### Changed — the workstation checklist is translatable content (WPM-T386)

The eight default ergonomic checklist items are stored by key (a new `ergonomic_items.item_key`, existing rows backfilled) with their
English text, shown in the reader's language in all 13 shipped languages (machine drafts, unreviewed), and named as one regime's example
list. **Not done:** a second regime's list.

### Changed — addresses and phones assume no one country (WPM-T382, proposed WPM-D152)

A postcode has no pattern (any text up to 20 characters), a telephone number's digits may be typed in any Unicode decimal digit set or
full width, and both are stored as typed. The world English address labels are neutral ("Postal code", "State, province or region"),
with the British words in `en-gb` and US ones in `en-us`. The address order per country, the stored form of a number and a country
picker are questions for the product owner (proposed WPM-D152, spec/worldwide.md); none was built.

### Changed — names are compared whole and sorted by the page's locale (WPM-T381)

The service's duplicate check no longer takes the first word as the given name and the last as the family name: the one display name is
folded script-aware and compared in any token order, so a family name written first, a one-word name and a name written without spaces
are compared correctly; the answer's breakdown is now `name` and `worker_number`. The UI sorts names and labels with `Intl.Collator` in
the page's locale. **Not done:** transliteration across scripts (spec/worldwide.md, WPM-T381).

### Fixed — a currency's minor unit is ISO 4217's, from one table the UI and the API share (WPM-T400, WPM-D151)

The UI's `money.ts` (WPM-T373) took the exponent from `Intl`, which gives Unicode CLDR's display digits; for 16 codes (HUF, IDR, COP,
PKR, IQD among them) those differ from the ISO 4217 minor unit the API stores, so a forint amount typed in the UI was stored at a
hundredth of its value. The service gains `rules::currency` (the ISO 4217 table, the shape of the sibling apps') and refuses a code
outside it with 422 wherever it takes a currency; the UI uses the same table, held equal by a vitest test, and `Intl` only as the
fallback for a code it does not hold. **Stored amounts that could be wrong (not migrated):** only on a deployment that ran `main` between commit 5c9286f (WPM-T373) and this
fix (T373 is in no release; v0.1.3 predates it): an expense item (`expense_items.amount_minor`, by its claim's `currency`) or a plan
budget (`workforce_plans.budget_minor`, `budget_currency`) typed in the UI in AFN, ALL, COP, HUF, IDR, IRR, KPW, LAK, LBP, MGA, MMK,
PKR, SOS, SYP or YER is 1/100 of what was meant, and in IQD 1/1000. An operator lists those rows from that window and corrects one by
hand only where the person confirms what they typed: an API client that sent ISO minor units then stored the right amount, and the
two cannot be told apart (spec/worldwide.md, WPM-T400).
**Not done:** no migration; codes already stored are not checked.

### Added — a GitHub Pages documentation site, built and not published (WPM-T392, WPM-R217, WPM-D150)

New subproject `workforce-planning-management.github.io/` (SvelteKit `adapter-static`, Svelte 5 runes, Lily pickers): the root
`index.md` (new; the repository had none), README, INSTALL, the family bridges tutorial, the spec index, `spec/worldwide.md` and the
231 role briefs in 21 locales, with a locale switcher that opens the same brief by its `.locale-peer-id`, dates in the page's locale
as the UI's `locale-format.ts` shows them, and Arabic and Urdu laid out from the right. `make publish-github-pages` runs
`bin/publish-github-pages` (`git subtree push`); CI job `site` (content copy, svelte-check, build, Playwright with axe). **Not done:** no
`github-pages` remote, no exported repository and no push (WPM-T399, the maintainer's); the exported repository's deploy workflow
has never run; the site's own words are English only; 210 of the 231 briefs are not axe-audited.

### Changed — the UI's today, week start and weekend are the reader's (WPM-T378, WPM-D149)

Today is the reader's date, not the UTC date, and the calendars' first day and weekend follow CLDR for the reader's region. Proposed
WPM-D149 records the choice (the browser, no stored setting yet). See the UI changelog for what was not done.

### Changed — right-to-left pages are laid out from the right (WPM-T377)

Logical CSS throughout the UI, date ranges written by `Intl`'s `formatRange` instead of a literal "→", arrows that point along the
page's direction, and a scan and Playwright tests in Arabic and Urdu. See the UI changelog for what was not tested.

### Fixed — a reused peer event id no longer answers with another organization's claim (WPM-T397)

The repeat check of `POST /api/capacity/peer-demand` is scoped to the event's own pool, programme and month, after the pool and scope
checks, and the unique index matches (WPM-D148). See the service changelog for what was not verified.

### Changed — `llms.json` and `llms.txt` current (WPM-T395)

The status (it said WPM-T1–T226 as of 2026-10-19), the stack and the stale descriptions are current, and every current document is
listed, among them the tutorial and the repository's special files.

### Added — a tutorial for the family bridges (WPM-T394)

[docs/tutorials/family-bridges.md](docs/tutorials/family-bridges.md) walks through the pool link, peer demand and supply, people
impact, the hire webhook, the overlap check and the lean worker list, and was run against a local service. The READMEs, `index.md`
files, INSTALL and NEWS are current. Running it found that a reused peer event id is answered with another claim, across
organizations (WPM-T397, open).

### Changed — agent files brought up to date (WPM-T393)

`AGENTS.md` (was "through WPM-T97"), the `AGENTS/` files and the two subproject `AGENTS.md` now give the current test counts,
the matcher and `scripts/`, the Dependabot practice, the next free ids and how a task is recorded. Every file is under 9,000 bytes.

### Fixed — the spec matches the code (WPM-T391)

`scripts/status.py` missed every dated task entry, so the generated status said 232 tasks done and the highest WPM-T267; it now
counts 314 and WPM-T396. `spec/cross-app-bridges.md` names every id it holds and describes the routes as built; `plan.md`,
`roadmap.md` and `worldwide.md` are current; every duration says calendar days. A GitHub Pages site is recorded as open (WPM-T392).

### Fixed — CI runs every service test binary (WPM-T396)

Seven of the service's test binaries never ran in CI (three persona tests and four that are not `#[ignore]`d, which neither
`cargo test --lib` nor an `--ignored` run reaches). The `api-db` job now runs them. They pass locally.

### Changed — dependencies, actions and images updated (WPM-T389)

Rust lockfile updates within range (`loco-rs` 1.2.0, `tokio` 1.54, `uuid` 1.29 and `redis` 1.8 now also the declared minimum);
the UI's `svelte` 5.57.3, `@types/node` 26.6.6, and the Lily `svelte-locale-translations` 0.4.0 and `svelte-picker-bar` 0.5.1;
`Swatinem/rust-cache` 2.9.3 (Dependabot #17); new digests for the Postgres 18, Redis 8, Rust and Debian images and Stalwart
0.16.27. The matcher, the migration crate and `entity-ref` declare the N-2 MSRV, Rust 1.97, and a new CI job checks them on it;
the service stays at 1.99 until a matcher declaring 1.97 is published (WPM-T390). **Held back:** TypeScript 7 (SvelteKit 3.1.0
does not load it) and Stalwart 1.0 (a new major, not tried). See the subproject changelogs and WPM-T389.

### Added — a lean worker list for bridges (WPM-T388)

`GET /api/workers?fields=` lets CRM's teams import ask for `pid,department,person_ref` only, and the list now audits each salary it
carries as the single read does (WPM-R216, WPM-D147). **Not verified:** CRM asking for it. See the service changelog.

### Changed — PPM can withdraw a demand figure it sent (WPM-T387)

The family contract's demand route takes `fte_centi: 0` to withdraw a claim and an optional `sent_at` so an older event cannot overwrite
a newer one (WPM-R215, WPM-D146; `spec/cross-app-bridges.md`). **Not verified:** PPM's sender against WPM. See the service changelog.

### Added — plural rules in the UI (WPM-T374)

`tn(key, count)` chooses a CLDR plural form with `Intl.PluralRules` in the page's locale. The eight "(s)" strings and the English "s" in
the skills save button are plural groups, with the forms each language needs (six in Arabic and Welsh, four in Russian, one in Chinese),
machine-translated and unreviewed. **Not done:** about 30 other strings that fill a count. See the UI changelog.

### Changed — the UI's numbers and dates are in the reader's format (WPM-T375)

Numbers, percentages, FTE and dates in the UI go through one module, `src/lib/locale-format.ts` (`Intl` in the page's locale): "30 Oct
2026" or "30.10.2026" rather than "2026-10-30", "12,5 %" in German, Bengali digits on a Bengali page. Decimal inputs on `/planning`,
`/capacity` and `/cpd` read the locale's decimal mark. The API is unchanged. **Not done:** every bare count in markup; ranges still use
"→" (WPM-T377). **Not verified:** screenshots; a live service. See the UI changelog.

### Changed — the UI's money is worldwide (WPM-T373, WPM-T376)

The UI shows and reads money with the currency's own minor unit (JPY 0, KWD 3) and the reader's number format, including a decimal
comma, and no form starts with a currency. One module, `src/lib/money.ts`, shared in behaviour with the sibling PPM UI's. The API is
unchanged. **Not done:** other numbers and percentages (WPM-T375). **Not verified:** screenshots; a live service. See the UI changelog.

### Added — the pure core names no country, and second-profile tests (WPM-T369, done in part)

The service's `cargo test --lib` now fails if `src/rules/` names a country, a region or one jurisdiction's law in code (an allow-list
with a reason per entry; a planted name is caught), and runs each rule that takes its limits as parameters with a second, differently
shaped synthetic profile. **Not done:** no rule was refactored; the working-time limits, the holiday weekend days and the payroll stub
still hard-code one regime (WPM-T380, T379, T383). See the service changelog.

### Added — the locale and convention equity check (WPM-T371)

[`spec/worldwide.md`](spec/worldwide.md) records 39 findings against the UI and the API, each with file and line: 9 right, 9 partial, 21
gaps, filed as WPM-T373 to WPM-T386. The worst: the UI shows and stores money as if every currency had two decimals (a JPY amount is a
hundredth of its value), there are no plural rules (and one string writes an English "s" into every language), and the holiday rules fix
the weekend at Saturday and Sunday. **Read-only:** no behaviour and no wording changed; nothing was run in a browser; the CMS was not
examined.

### Changed — the regulatory register is by region (WPM-T370)

[`spec/regulatory.md`](spec/regulatory.md) ends with a register by region: international standards, the EU, the UK, and nine more
regions marked *not yet read*. The DPIA, adjustments and right-to-work wording names its jurisdiction (worldwide audit rows 10 and 11).
Spec only; no law of any region was read for it.

### Changed — webhook payloads for a hire or an ending name the person by reference (WPM-T372, proposed WPM-D145)

So CRM can tell who was hired or left: `data` with `person_ref`, `organization_ref`, `effective_on` (and `from`, `to` for an ending),
nothing else. Proposed; CRM's receiver is being built and has not been run against it.

### Added — people-impact for a programme, the pull PPM makes (WPM-T361)

`GET /api/capacity/people-impact?programme=thing:<uuid>`: counts only, floored at ten, no total, each part known or unknown with its
reason. See the service changelog. Not run against PPM.

### Changed — the family contract with PPM and CRM recorded; programme demand in closed (WPM-T360)

At the product owner's direction (2026-10-30) [`spec/cross-app-bridges.md`](spec/cross-app-bridges.md) records the contract the three
apps share: a PPM plan is `thing:<plan pid>` here, each side's `peer_pool_ref` holds the other's pool pid, PPM sends demand to the
existing `POST /api/capacity/peer-demand` and pulls `GET /api/capacity/peer-supply` under the caller's token, people-impact is a pull,
and the hire and leaving handoff goes to CRM over webhooks. WPM-T360 is closed: the receive route already existed and no code changed.
**Not verified:** PPM's sender and CRM's receiver are being built by their owners and have not been run against WPM. CRM's team
import now sends one deployer-held token (CRM-R87), not the caller's own; the `worker:` against `person:` question is still open.

### Added — who may ask the capacity what-if, tested (WPM-T160; ticks WPM-T359)

`tests/enforcement_what_if.rs` runs each persona against the what-if and the capacity view: the service, HR and a planner get the same counts-only answer, an ordinary manager and a partner-only caller are refused, and another organization is not found. Mutation-checked. The audience is recorded as WPM-D142, **proposed, needs product-owner confirmation**; nothing was widened. No service code changed.

### Added — SFIA and SFIAplus, from the deployer's own licensed files (WPM-T180 to T185; T186 part)

WPM ships no SFIA or SFIAplus content. `import_sfia` (skills, and `levels_file:` for the seven levels of responsibility) and `import_sfiaplus` (development pointers; a
**provisional** file format until the licence holder agrees it) load the deployer's own CSVs, refuse a missing licence check, record each framework's version,
redistribution status, holder and check date, and keep what a newer file drops, marked retired. A role can start from SFIA skills; a declared skill or a requirement keeps
SFIA's own level, counted on WPM's 1–5 by the stated `linear` rule and shown with the framework's wording; the training plan and skill-gap views carry SFIAplus pointers
(nothing is booked or bought). T186 is open: the scoring register (T166) does not exist and the equality assessments are not made. Details: [`spec/sfia.md`](spec/sfia.md), [`spec/tasks.md`](spec/tasks.md).

### Added — changing manager, pure core (WPM-T333, part)

`rules::manager_change`: the dated "getting to know your team" item for a new report (counts, a PADR date and whether a passport exists; no
adjustment words, no text field), with tests that fail if the payload gains one. Not wired to an endpoint: it waits for the action list (WPM-T331).

### Added — specification: the electronic staff record, absence and line managers, disability and adjustments, succession, deputies and acting up (WPM-T309)

Proposed, not built: four topic files and Phase 24 (WPM-T310–T344). [`spec/staff-records-and-pay.md`](spec/staff-records-and-pay.md)
(assignments, coding, annual service, the person-centric record, statutory and mandatory learning, qualifications, the PADR,
payroll information, deductions, pensions, student loans, my payslips), [`spec/absence-and-line-managers.md`](spec/absence-and-line-managers.md)
(sickness absence without reasons, return-to-work, review points, occupational health, stress assessed in the work, the manager's
action list) and [`spec/disability-and-adjustments.md`](spec/disability-and-adjustments.md) (an adjustments passport the person owns,
absence rules that adjust, candidate adjustments, disability measures from voluntary monitoring only) and [`spec/succession-deputies-and-acting-up.md`](spec/succession-deputies-and-acting-up.md)
(succession on positions with evidence beside readiness, deputies with scoped authority, acting up with its pay, limits and fairness).

### Added — a manager's count of team equipment (WPM-T308)

`GET /api/workers/{pid}/team-equipment-count`: how many direct reports hold equipment, from the floor, never which items or who. A panel on `/me`.

### Added — MCP audience binding (WPM-T307)

With `WPM_MCP_RESOURCE` set, `POST /mcp` refuses a bearer token whose audience is not that URL (`401`, with the metadata pointer). Set `WPM_TOKEN_AUDIENCE`
(or the Keycloak audience) to the same URL. Unset, nothing changes.

### Changed — dependencies and Redis 8 (WPM-T305)

The Lily design system packages are on their latest releases (`svelte-headless` 0.6.1, `svelte-locale-translations` 0.3.0, `themes` 0.6.0), with `vite` 8.3.5; the Rust lockfile took 26 compatible updates (`tokio` 1.54.1, `redis` 1.8.0, `uuid` 1.29.0 and others). The three Dependabot changes are applied (`pnpm/action-setup` 6.1.0; Redis 8 in both compose files, and in CI, which Dependabot does not read). Eleven stale advisory ignores are gone from `deny.toml`. TypeScript 7 was tried and is not adopted: `svelte-check` and SvelteKit do not load it yet.


### Added — request log without personal data, and an audit export (WPM-R122, WPM-T197)

One log line per request with a request id and a route such as `/api/workers/{}`: no query string, header, body or caller. Loco's own logger, which wrote the whole URI, is off. `GET /api/audits/export` returns the audit trail as resumable JSON Lines for a security monitoring system, without snapshots.

### Added — rate-limit guidance, least-privilege database roles, a token lifetime limit (WPM-T198, T199, T200)

Behind several instances rate limits multiply; `deployment.md` says what to add. `postgres-roles/roles.sql` makes a migrator role and a runtime role that cannot change the schema or the audit trail, and `scripts/verify-db-roles.sh` (CI job `api-roles`) runs the request tests as that role. The service refuses a token whose lifetime exceeds `WPM_MAX_TOKEN_LIFETIME_SECONDS` (default 24 hours).

### Added — a signed, attested release image (WPM-R119, WPM-T195)

The release workflow signs the image by digest (cosign, keyless), attaches SLSA build provenance and verifies both before it creates the release; the `Containerfile`'s base images are pinned by digest. Not yet run on a runner: the next tag is its first test. Checking an image: [spec/production-readiness.md](spec/production-readiness.md).

### Added — CI hardening (WPM-R119, WPM-T194)

Every GitHub Action is pinned to a commit SHA (`scripts/check-actions-pinned.py` fails an unpinned one), and a `secrets` job runs gitleaks over the whole history; the seven reviewed findings are test fixtures, listed with reasons in `.gitleaksignore`.

### Added — worker matcher crate (WPM-R134, WPM-D85, WPM-T226)

`workforce-planning-management-matcher-with-rust/`: a pure crate that scores whether two worker records are the same person, with each field's score and what the decision rests on; no national identifiers; a differing date of birth caps a match at review. The service calls it for one read-only question, `POST /api/workers/possible-duplicates` (WPM-T228). Published to crates.io as 0.1.0 (2026-10-19). Details: [its changelog](workforce-planning-management-matcher-with-rust/CHANGELOG.md), [spec](spec/worker-matching.md).

### Added — delivery capacity API (WPM-T104–T107)

Skill pools, programme demand, partner commitments, the capacity view, the start check and recorded
start decisions. API only. See `spec/delivery-capacity.md`.

### Changed — payroll runs exclude contractors (WPM-T136)

A contractor gets no payslip; the spec's employment types now match the code (WPM-T134).

### Proposed — not built (WPM-R95–R113)

Issues register and change requests, contractor and fixed-term conversion plans, an equality impact
template for any scoring, worker unions without individual membership, and SFIA/SFIAplus imported
from the deployer's own licence.
### Added — operations, information governance, OIDC sign-in and every page in every locale (WPM-R89–R94)

Backup, restore and a CI-run restore drill with an erasure ledger; deployment, upgrade and runbook
documents; a retention schedule per record kind; an information governance pack
(`spec/governance/`); sign-in with Microsoft Entra ID, tested against an in-process Entra-compatible
OIDC provider; and all page text in the catalogue in 13 languages (AI-written, unreviewed:
`content/locales/REVIEW.md`). See `spec/operations-and-governance.md`.

### Changed — `GET /api/retention` and the sweep return `horizons` per record kind

`horizon_days` is gone from the report, the sweep response and its audit entry. Each record kind has
its own horizon (`WPM_RETENTION_<KIND>_DAYS`); `WPM_RETENTION_DAYS` still applies to any kind without
its own. New: `GET /api/retention/schedule`.

### Added — production readiness (WPM-R72–R74, R77, R78, R87, R88)

Sign-in is enforced by default; security headers on the API and UI; rate limiting; CORS
allow-list; `/metrics.prom` needs a token. The two shared crates are vendored so the
service builds from a fresh clone. CI (`.github/workflows/ci.yml`, written, not yet run),
Dependabot, a release workflow, a container demo, and license texts in `LICENSE/`.
Documents are checked: links, calendar days, license fields, and a generated
`spec/implementation-status.md`. See `spec/production-readiness.md`.

### Changed — BREAKING: sign-in enforcement is on by default

`WPM_REQUIRE_AUTH` was off unless set; it is now on unless set to `0`/`false`/`no`/`off`.
Run local development with `WPM_REQUIRE_AUTH=0`. `LOCO_ENV=production` refuses to start with
it off or with no token key source.

### Changed — licence files live in `LICENSE/`

`LICENSE.md` moved to `LICENSE/index.md` (with a `README.md` copy); links in README,
AI_STATEMENT, CITATION.cff and the agent files point there.

### Added — scheduling belongs to project-portfolio-management (WPM-D55)

Critical chain, critical path and similar scheduling capabilities live in
project-portfolio-management; WPM supplies workforce capacity. The proposed critical
chain work (WPM-R71, WPM-T120–T122) is withdrawn.

### Changed — durations say "calendar days" (WPM-T119)

Every duration in days in the spec, docs, API messages and UI strings now says "calendar
days", following `spec/calendar-days-or-business-days`.

### Changed — the pay scale is generic (WPM-T102)

The pay scale no longer names a specific health service or government. Its id is now
`national-2026-27`, and migration 50 moves stored ids to it. The figures are unchanged.
See `spec/pay-scales.md`.

### Added — calendar days or business days

`spec/calendar-days-or-business-days`: every duration in days says which kind of day.

### Added — browser language for `/` (WPM-T98)

A bare `/` with no remembered locale redirects by `navigator.languages`; see
`spec/locales-for-global-sharing-with-svelte/index.md`.

### Added — expense claims (WPM-T97)

Claims of dated, categorised items, approved by someone other than the claimant (manager or HR),
then reimbursed; the claimant's own claim is never in their decision queue; draft/submitted claims are
cancelled and free text scrubbed on erasure. The last open deferral. See `spec/expense-claims.md`.

### Added — pay position and eligibility reminders (WPM-T96)

A worker's pay band and step (person and HR only; no figure in the audit entry or the
reminder), the date they become eligible for the next step, and the daily task
`pay_progression_reminders`. See `spec/pay-scales.md`.

### Added — grades (WPM-T94)

A worker's job level (person and HR only; audited without the level; exported and erased
with the person) and a role's job level and pay band, with panels on `/me`, the worker
page and `/roles`. No level-to-band equivalence is derived. See `spec/job-levels.md`.

### Added — Google technical job levels (WPM-T93)

Reference ladder L3–L11 (`/api/job-levels`) and a `/job-levels` page; no pay, unstated
fields are null; an unofficial source, said so. See `spec/job-levels.md`.

### Added — national pay scale (WPM-T92)

The national 2026/27 pay scale from the government's pay circular, with a salary-placement and
progression lookup (`/api/pay-scales`) and a `/pay-scales` page. Stateless; see
`spec/pay-scales.md`.

### Changed — whole-repo lint pass (2026-10-06)

`cargo fmt`, `cargo clippy --all-targets -- -D warnings` (both auth backends) and
`pnpm lint` are now clean across the repository; previously only new files had been
kept clean. Mechanical: formatting, twelve `assert!(….is_empty())` test assertions,
a wildcard import in `auth/paseto.rs`, and one justified `#[allow]`. Full suites
re-run afterwards (297 unit, 54 request, enforcement, 68 vitest, 28 Playwright).

### Added — WPM-T37–T89 (2026-09-28 → 2026-10-06)

Detailed history: each subproject's `CHANGELOG.md` and
[spec/tasks.md](spec/tasks.md). Headlines:

- Strategic workforce planning, the metrics layer and insights, role profiles
  and capability frameworks (UK GDAD PCF, ESCO), career history and aspirations,
  reporting lines, groups, organization memberships and transfers.
- The employee directory, emergency contacts, backups (cover), the on-call rota
  (swaps, swap requests, reminders), announcements, and a one-screen CEO
  dashboard for an iPad (9th gen).
- Skills gap analysis, training time recommendations, joiners and leavers with a
  last-day handover.
- 17 content locales under `/<locale>/` routes with aliases, strings edited
  through Sveltia CMS.
- The Keycloak backend verified against a real Keycloak 26; two defects fixed.
- Spec: new topic files (`people-directory-and-cover`, `skills-and-training`,
  `joiners-and-leavers`, `communication-and-leadership`), requirements
  WPM-R39–R50, design decisions WPM-D29–D37; `llms.txt` and `llms.json`; a root `AGENTS.md` with `AGENTS/*` topic files.

### Changed

- `AI_STATEMENT.md` 1.1.0: authorizes AI to merge a pull request into
  `main` and to judge an already-merged version bump ready to release
  — executing `cargo publish` (service) or `npm publish` (front-end) —
  each against an explicit checklist; `GOVERNANCE.md` and
  `CONTRIBUTING.md` updated to match. Also corrects a contradiction
  inherited from the vendored template: the standing `Co-Authored-By`
  commit trailer is attribution only, not disclosure (§10).
- Made both subprojects publish-eligible: removed `"private": true`
  from the front-end's `package.json` (also fixed a stale
  copy-pasted `description` naming a different sibling project's
  domain) and corrected the service's `Cargo.toml` `repository` field,
  which pointed at the parent monorepo rather than this repository.

### Added

- Root special files per
  [spec/special-files-for-public-repos](spec/special-files-for-public-repos/index.md):
  README.md, LICENSE.md, CITATION.cff, NEWS.md, COMPARISONS.md,
  BENCHMARKS.md, INSTALL.md, CONTRIBUTING.md, RFC.md, CODEOWNERS,
  MAINTAINERS.md, CHANGELOG.md, AI_STATEMENT.md, GOVERNANCE.md,
  SECURITY.md.
