# Testing and verification

**Run it, look at it, and report exactly what you verified.** A claim you did not
run is a defect. Current state and strategy: [`spec/testing.md`](../spec/testing.md).

## What to run

How many tests there are now is in [`spec/implementation-status.md`](../spec/implementation-status.md), which is generated; do not write a count here.

| Where | Command | Expect |
| --- | --- | --- |
| Service | `cargo test --lib` | the unit tests |
| Service | `cargo test --test main -- --ignored --test-threads=1` | the request tests (need Postgres; **serial** — they share a database) |
| Service | `cargo nextest run --workspace --lib` | the unit tests with cargo-nextest (WPM-T645); one process per test, a failure report that names the test |
| Service | `cargo nextest run --run-ignored all -E 'kind(test) & !binary(chaos) & !binary(keycloak) & !binary(oidc_entra) & !binary(redis_transport)'` | every database suite in one run, one test at a time on one database (the `default` profile; needs `DATABASE_URL`) |
| Service | `cargo nextest run --profile parallel --run-ignored all -E '…'` (same filter) | the same tests in parallel, each in its own database cloned from a migrated template by `scripts/nextest-db.sh` (create `wpm_template`, run `db migrate` on it, point `DATABASE_URL` at the `postgres` database; WPM-T646). CI runs this. A shared database cannot be used in parallel: every test boots the app and migrates |
| Service | `cargo test --test <binary> -- --ignored --test-threads=1` | `main` holds the request suites and the checks (`cargo test --test main` runs the checks alone); `enforcement` holds every suite that needs only sign-in on and the reference policy (the persona matrix among them); the fifteen `enforcement_*` binaries, `security`, `retention_schedule`, `request_log`, `chaos` and `shared_cache_upstream` each need a policy or a setting of their own, so each is its own process, because the auth flags, the policy and the verifier are read once per process (WPM-T534; the list CI runs is in `.github/workflows/ci.yml`) |
| Repo | `scripts/test-redis-transport.sh` | Temporary password-protected Redis over TLS, trusted and untrusted roots in separate processes (Redis with TLS, redis-cli, OpenSSL and Python 3) |
| Service | `cargo test --test chaos -- --ignored --nocapture` | database faults through a proxy; the seed is printed |
| Service | `cargo test --no-default-features --features keycloak --test keycloak -- --ignored` | real Keycloak 26 via Testcontainers (`oidc_entra` likewise, with no container) |
| Service | `cargo clippy --all-targets -- -D warnings` | clean (pedantic) |
| Service | `cargo +1.98 check --locked -p entity-ref` | the MSRV, the `rust-version` in `crates/entity-ref/Cargo.toml` (CI's `msrv` job reads it there; the matcher likewise in its own directory) |
| Service | `cargo test --locked -p workforce-planning-management-domain --bench rules` and `cargo test --locked --bench requests` | each Criterion benchmark runs once (`cargo bench --bench …` measures; the matcher's is `matching`; `scripts/bench-compare.py` fails on a run slower than a saved baseline, on one quiet machine) |
| Service | `cargo llvm-cov -p workforce-planning-management-domain --lib --summary-only --fail-under-lines 99` (and `cargo llvm-cov --summary-only --fail-under-lines 99` in the matcher) | CI's `coverage`: the domain crate and the matcher at 99% or more (99.62% and 100% on 2026-12-24); `--workspace --lib --tests -- --include-ignored --test-threads=1 --skip redis_transport_` with a database gives the whole service, held at 98% (98.64% on 2026-12-24) |
| Repo | `scripts/mutants-diff.sh [base]` | CI's `mutants`: every mutant in the changed lines of the service's rules and the matcher is caught (`cargo mutants` in a crate's directory is the full run; the script mutates files in place and puts each back) |
| Repo | `LOAD_MIX=1 LOAD_CHECK=1 LOAD_BAR_MS=0 scripts/load-test.sh 1000` | CI's `load-smoke`: no failed request under mixed reads and writes (by hand, without `LOAD_BAR_MS=0`: the 2 s p95 bar) |
| UI | `pnpm lint` | ESLint, then Prettier: clean |
| UI | `pnpm check` | svelte-check: 0 errors, 0 warnings |
| UI | `pnpm test` | Vitest: all pass |
| UI | `PW_PORT=<free port> pnpm exec playwright test` | all pass but the few it skips, against a stubbed API (4173 is the default port and is often taken) |
| UI | `pnpm build` | green |
| UI | `pnpm exec playwright test tests/e2e/a11y-routes.spec.ts` | axe (WCAG 2 A and AA) on every page route; add a new page to `tests/e2e/axe-routes.ts` or `pnpm test` fails |
| Site | `node scripts/sync-content.mjs --check`, `pnpm run check`, `pnpm run build`, `PW_PORT=<free port> CI=true pnpm exec playwright test` in `workforce-planning-management.github.io/` | copy current; 0 errors; all pass (axe light and dark, locale switch, `ar-001` and `ur-001` right to left, dates) |
| Repo | `python3 scripts/status.py --check`, `llms.py --check`, `check-links.py`, `check-days.py`, `check-licenses.py`, `check-actions-pinned.py`, `check-job-timeouts.py` (and `trace.py`, a report of built requirements no test cites, not a gate) | each clean; CI's `docs` job runs them |

`CONTRIBUTING.md` also asks for `cargo fmt --check`, `cargo clippy --all-targets
-- -D warnings` and `pnpm lint` (`eslint .` then `prettier --check` over `src`, `tests`,
`scripts` and the config files; `pnpm lint:fix` repairs what it can). **As of 2026-10-06 all
three were clean across the repo; the ESLint half of `pnpm lint` was added 2026-10-28 (WPM-T347)** — the service under both auth backends
(default and `--features keycloak`) — after the whole-repo pass recorded in the
changelog. Keep them clean; if you cannot run one, say so rather than claiming a
green gate. A justified `#[allow(clippy::…)]` carries a reason comment.

**Fast local smoke loop (WPM-T763):** `sh scripts/ci-local.sh --changed` (`make test-changed`) or `sh scripts/ci-local.sh --smoke` (`make smoke`) runs cheap-first format, checked-arithmetic, lint, doc, clippy/check, and unit checks (`--fast` adds `--all-targets` clippy, `cargo doc`, bench compile, `pnpm build`, and site unit/sitemaps). Run `sh scripts/install-hooks.sh` to enable `.githooks/pre-commit` and `.githooks/pre-push` (deduplicated across mirrored push URLs; `WPM_PRE_PUSH_MODE=smoke|fast|off`).

**Run what CI runs before you push, not only the tests.** On 2026-10-25 a push of many commits turned CI red on four checks that no
per-task test run had covered: `cargo fmt --check` (run `cargo fmt`, then clippy again: it can expose lints), `pnpm lint` (Prettier can need two
`--write` passes), `gitleaks detect --redact` over the whole history (a reviewed test fixture goes in `.gitleaksignore` as
`<commit>:<file>:<rule>:<line>` with a reason), and `scripts/verify-db-roles.sh` (the request suite as the least-privilege role: a test that
runs DDL must go through `crate::requests::ddl`, which uses the schema owner's `WORKFORCE_PLANNING_MANAGEMENT_TEST_DDL_URL` in that drill).

## Running the service tests

The two shared crates (`entity-ref`, `authentication-verifier`) are vendored in
`workforce-planning-management-service-with-rust/crates/`, so the service builds and
tests from a fresh clone; no scratch workspace is needed. To run the
database-backed suites:

1. (Only if you want to keep `target/` out of your checkout, copy the service —
   `rsync -a --delete --exclude target --exclude .git` — and run there.)
2. Start a throwaway Postgres 19 with **Podman** (never Docker) on a free port:
   `podman run -d --rm --name <unique> -e POSTGRES_USER=postgres -e POSTGRES_PASSWORD=postgres
   -e POSTGRES_DB=workforce_planning_management_test -p 55440:5432 --tmpfs
   /var/lib/postgresql <postgres-19-image>`; wait a few seconds.
3. `DATABASE_URL=postgres://postgres:postgres@localhost:55440/workforce_planning_management_test
   cargo test --test main -- --ignored --test-threads=1` in the service directory.
   A local PostgreSQL works as well: `createdb -U postgres -O <you> <throwaway name>`, point
   `DATABASE_URL` at it, and `dropdb -U postgres <name>` afterwards. A database reused across
   runs can time out at boot (seen once in `skill_gaps`, WPM-T388); use a fresh one.
4. For Keycloak: `export DOCKER_HOST="unix://$(podman machine inspect --format
   '{{.ConnectionInfo.PodmanSocket.Path}}')"` and `TESTCONTAINERS_RYUK_DISABLED=true`.
5. `podman stop` your container afterwards. **Do not touch containers you did not
   start.**

## Writing tests

- **Rules**: unit tests beside the code; edge cases, ties, empty, unknown.
- **Request tests**: one journey per capability in `tests/requests/<area>.rs`,
  `#[ignore = "requires PostgreSQL …"]`, `#[serial]`. Use `seed_worker!` and
  `activate!` (in `tests/requests/mod.rs`), `an_org()`, and a per-test tag so
  rows from other tests do not collide. Pin the refusals (422/404) and the
  negative cases (hidden from whom, "no one named"), not just the happy path.
  Data the API cannot create (a PCF role, an organization membership) can be
  inserted with `ctx.db.execute_unprepared`.
- **Date-dependent tests** derive dates from "today" so they do not rot; avoid
  assumptions about weekdays.
- **Front-end**: every client function goes in the path-map test; every new view
  gets a Playwright spec over `page.route` stubs (an unstubbed call is a 404 and
  loud). Check *behaviour* (states, refusals, empty states), not just text.
- **Layout-critical screens** (the CEO dashboard) are fit-tested at the target
  viewport(s) for page scroll, tile bounds and per-tile clipping, and the
  screenshot is **read by a person**.

## Reporting

In the task entry and in your hand-off, say: what you ran (counts), what you did
not (and why), anything you fixed along the way, and anything that failed — with
the output, not a summary.
