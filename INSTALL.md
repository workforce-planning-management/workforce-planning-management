# Install

How to build and run both Workforce Planning Management subprojects from source.

## Try the demo (a guided tour with fictitious data)

The demo needs a **separate** service instance that holds nothing real, because it runs with authentication
off. In the service directory: create an empty database, `cargo run -- db migrate`, `cargo run -- task seed`,
start it with `WORKFORCE_PLANNING_MANAGEMENT_REQUIRE_AUTH=0` (and, since a tour clicks quickly, `WORKFORCE_PLANNING_MANAGEMENT_RATE_LIMIT_PER_MINUTE=6000`), then
fill it from the repository root:

```sh
python3 scripts/demo-data.py http://localhost:1241
```

Start the UI with `WORKFORCE_PLANNING_MANAGEMENT_DEMO_API_URL=http://localhost:1241`. On the sign-in page, sign in as
**example@example.com** (no email is sent): you land on `/demo`, a tour of every page, and a banner on each
page says the data is fictitious and offers Previous and Next. With `WORKFORCE_PLANNING_MANAGEMENT_DEMO_API_URL` unset there is no
demo and that address signs in like any other. Never point `WORKFORCE_PLANNING_MANAGEMENT_DEMO_API_URL` at a service that holds real
data: a demo session reaches only that service, with no authentication.

## Prerequisites

- **Rust** — stable (pinned to `1.100.1` in `rust-toolchain.toml`). The service,
  the matcher crate, and `entity-ref` all declare `rust-version = "1.98"`, the
  project's N-2 policy.
- **Podman** (not Docker) — for the service's test database and Redis.
- **PostgreSQL 19 and Redis 8** — provided by
  `workforce-planning-management-service-with-rust/compose.test.yaml`;
  no host install needed for development.
- **Node.js 26** and **pnpm** — for the SvelteKit front-end
  (`"engines": { "node": "=26" }` in its `package.json`).

## Build and run the service

```sh
cd workforce-planning-management-service-with-rust
cargo run -- db migrate    # apply migrations
cargo run -- task seed     # synthetic orgs: ~40 employees paid in GBP, 3 in JPY
WORKFORCE_PLANNING_MANAGEMENT_REQUIRE_AUTH=0 cargo run -- start   # JSON API, port 1241; sign-in enforcement is on by default,
                                                                   # so local development without an identity service opts out
```

```sh
cargo test --lib           # DB-free unit tests (1,034 on 2026-10-30)
cargo test --test main -- --ignored --test-threads=1   # request tests (184; needs Postgres — see below)
cargo test --test enforcement -- --ignored --test-threads=1   # auth persona matrix
```

### Schedule the tasks

Several tasks do nothing unless something runs them. The job list is
[`src/scheduler.rs`](workforce-planning-management-service-with-rust/src/scheduler.rs), for the service's own scheduler;
start **one** next to the server:

```sh
cargo run -- scheduler --tag wpm     # webhooks, headcount snapshot, warnings, reminders, audit-chain check
cargo run -- scheduler --tag scim    # only where WORKFORCE_PLANNING_MANAGEMENT_SCIM_BASE_URL and WORKFORCE_PLANNING_MANAGEMENT_SCIM_TOKEN are set
cargo run -- scheduler --list        # what is scheduled, and when
```

The mandatory-learning "due soon" window is 90 calendar days; set `WORKFORCE_PLANNING_MANAGEMENT_LEARNING_DUE_SOON_DAYS` (1 to 366) on the service to change it.

Or schedule the same tasks yourself (cron, a systemd timer, a Kubernetes CronJob) with `cargo run -- task <name>`; the table in
[spec/operations/deployment.md](spec/operations/deployment.md) says how often each one wants to run.

Optional imports: `cargo run -- task import_framework` (UK GDAD PCF) and
`import_esco` (ESCO occupations and skills) — see the task entries in
[spec/tasks.md](spec/tasks.md) for the data files they read.

## Run the service's DB-gated tests

```sh
podman compose -f compose.test.yaml up -d --wait
export WORKFORCE_PLANNING_MANAGEMENT_TEST_REDIS_URL=redis://localhost:6379   # the Redis-backed tests skip without it
cargo test --test main -- --ignored --test-threads=1   # serial: the tests share one database
podman compose -f compose.test.yaml down
```

## Build and test the mobile apps (proposed)

The apps are specified in [spec/mobile-apps.md](spec/mobile-apps.md). Both take Lily Design System from a checkout of the Lily monorepo (WPM-D226). Set `LILY_DESIGN_SYSTEM_DIR` to it, or
check it out at `../../lilydesignsystem/lily-design-system` beside this repository.

```sh
cd workforce-planning-management-mobile-app-with-swift     # Xcode 26 or later, iOS 18 SDK
swift test                                                 # WPMCore 44, WPMUI 13 (2026-11-23)
xcodebuild -project App/WorkforcePlanningManagement.xcodeproj -scheme WorkforcePlanningManagement \
  -destination 'generic/platform=iOS Simulator' build
```

```sh
cd workforce-planning-management-mobile-app-with-kotlin    # a JDK 17+ and an Android SDK with platform 37.2
./gradlew :core:test :app:testDebugUnitTest :app:assembleDebug :app:lintDebug   # core 37, app 29 (2026-11-23)
```

Neither has signed in against the authentication service; for a local service a debug build accepts a pasted token.

## Build and run the front-end

```sh
cd workforce-planning-management-ui-with-svelte
cp .env.example .env       # WORKFORCE_PLANNING_MANAGEMENT_API_URL / AUTH_API_URL — both default
                            # to http://localhost:1241
pnpm install
pnpm dev                   # expects the service running (stub mode is fine)
```

```sh
pnpm lint                  # eslint, then prettier --check
pnpm check                 # svelte-kit sync && svelte-check
pnpm test                  # vitest (291 on 2026-10-30)
pnpm exec playwright test  # 335 pass, 19 skip; page.route-stubbed, no running service needed
                           # (PW_PORT=<free port> if 4173 is taken)
pnpm build
```

Open `http://localhost:5173/` — it redirects to your locale, e.g.
`/en-001/`. Every page is served under its locale (`/cy-001/workers`).

### Edit the translations

The UI strings are content: `content/locales/<locale>/ui.json`. Edit them in a
file, or in the browser with Sveltia CMS at `/<locale>/admin/` (it signs in with
GitHub and commits to the repository). After adding a key to `en-001`, add it to
every other `-001` locale and run `pnpm cms-config` to regenerate
`static/admin/config.yml`; the tests fail if either is missed.

### The CEO dashboard

`/ceo` is built for one screen: an iPad (9th generation), 2160 × 1620 pixels =
1080 × 810 CSS pixels at 2×. In Chrome DevTools use a custom device of 1080 × 810
with a device pixel ratio of 2 to see it as intended.

## Run the demo in containers

From a fresh clone, with no sibling repositories:

```sh
podman compose up --build -d --wait
curl http://localhost:1241/_health/live
```

This needs Podman and nothing else: no Rust, Node.js or pnpm. It starts PostgreSQL, Redis, a demo mail server
(Stalwart: a catch-all for `wpm.test` that delivers nothing outside; read it with
`python3 scripts/demo-mailbox.py`), the API on port 1241 and the UI on port 5173, all bound to `127.0.0.1`.
**It turns sign-in enforcement off** (`WORKFORCE_PLANNING_MANAGEMENT_REQUIRE_AUTH: "0"` in `compose.yaml`, with a
warning in the log) because the demo has no identity service; use synthetic data only.

The UI runs from its own hardened image (`workforce-planning-management-ui-with-svelte/Containerfile`, WPM-T715): the
SvelteKit app built for Node, as `USER 10001:10001` on a read-only filesystem. The API runs **`FROM scratch`** as a
static MUSL binary with `cargo-auditable` metadata, CA certificates, and IANA time-zone data (WPM-R331). Open
`http://localhost:5173/en-001/signin` and sign in as **example@example.com**. Both images are built by
`scripts/container-build.sh`, scanned with `scripts/scan-image.sh` (blocking fixable `HIGH`/`CRITICAL` findings and
CISA KEV), packaged as signed portable `.oci.tar` archives by `scripts/container-release.sh`, and verified offline
with `scripts/container-verify.sh` (WPM-R330–R334). One limit,
found by running it: to publish the UI on another host port, set `ORIGIN` to the new address as well, or
the sign-in form is refused. `python3 scripts/demo-smoke.py http://localhost:5173` checks the demo end to end
through the UI: sign-in, a read, a save, and a save from another site refused. To work on the UI itself, stop that container
(`podman compose stop ui`) and use `pnpm dev` as in "Build and run the front-end" above.

[docs/tutorials/first-hour.md](docs/tutorials/first-hour.md) goes on from here, step by step: seed this
demo, fill it with `scripts/demo-data.py`, open the UI, read the audit trail and clean up.

## Running the service tests

`entity-ref` is vendored in `workforce-planning-management-service-with-rust/crates/`
and `authentication-verifier` comes from crates.io, so a fresh clone builds and tests
on its own. Start a throwaway Postgres and Redis and run the suites (the request
suite runs serially, and each of the other test binaries in its own process):

```sh
cd workforce-planning-management-service-with-rust
podman compose -f compose.test.yaml up -d --wait
export WORKFORCE_PLANNING_MANAGEMENT_TEST_REDIS_URL=redis://localhost:6379   # Postgres on 5432, Redis on 6379; both have port overrides
cargo test                                   # unit tests, no database
cargo test --test main -- --ignored --test-threads=1
cargo test --test enforcement -- --ignored --test-threads=1
cargo test --test enforcement_expenses -- --ignored --test-threads=1
cargo test --test security -- --ignored --test-threads=1
cargo test --test chaos -- --ignored --nocapture   # database faults; WORKFORCE_PLANNING_MANAGEMENT_CHAOS_SEED=<n> replays a run
scripts/verify-db-roles.sh                         # the request tests as the least-privilege role (postgres-roles/roles.sql); a few minutes
podman compose -f compose.test.yaml down
```

CI (`.github/workflows/ci.yml`) runs the same commands and every other enforcement
binary, plus `cargo fmt`, `clippy -D warnings`, `cargo deny`, the MSRV check, the
Keycloak and Entra suites, the front-end checks and Playwright.

## Tutorials

[docs/tutorials/](docs/tutorials/index.md) lists them. [family-bridges.md](docs/tutorials/family-bridges.md) walks through every bridge to
the sibling apps with `curl` against a throwaway service; [first-hour.md](docs/tutorials/first-hour.md) is the first hour with the
container demo; [evaluating-for-health-and-government.md](docs/tutorials/evaluating-for-health-and-government.md) is a reading
list and a set of questions for an evaluator.

## Auth

The service enforces sign-in **by default** (`WORKFORCE_PLANNING_MANAGEMENT_REQUIRE_AUTH`; only an
explicit `0` disables it, and `production` refuses to start that way). See
[spec/auth.md](spec/auth.md) to point it at your token keys and mount a real
ABAC policy, and
[SECURITY.md](SECURITY.md) before exposing either subproject to
untrusted callers.
