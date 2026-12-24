# Test and Local CI Optimization Specification (TO)

**Status:** active specification covering `WPM-T762`, `WPM-T763`, `WPM-T645`, `WPM-T646`, `WPM-T534`, `WPM-T738`, `WPM-D171`, and `WPM-D203` (2026-12-18). This document specifies the normative rules, invariants, cache boundaries, change-classification contracts, execution tiers, and verification harnesses that keep local testing fast and CPU-frugal without weakening safety, privacy, security, or release guarantees.

The key words `MUST`, `MUST NOT`, `REQUIRED`, `SHALL`, `SHALL NOT`, `SHOULD`, `SHOULD NOT`, `RECOMMENDED`, `MAY`, and `OPTIONAL` in this document are to be interpreted as described in RFC 2119 and RFC 8174.

Related specifications: [Specification index](../../index.md), [Testing](../../testing.md), [Local-first CI/CD](../../local-ci-cd.md), [Architecture](../../architecture.md), and [Rust checked arithmetic](../../rust-checked-arithmetic/index.md).

---

## 1. Problem & Non-Weakening Safety Invariants

Interactive edits, hook runs, and multi-agent verification previously saturated local CPU and wall clock because: (1) compiler wrapper overrides (`kache`, `RUSTC_WRAPPER`, `CC`) forced unnecessary native rebuilds when alternating between interactive shell `cargo` runs and local runner scripts; (2) pure-CPU matcher tests ran under unoptimized dev/test profiles while 55 pure TypeScript UI unit suites booted redundant `jsdom` browser environments; (3) running every lint, link, build, integration binary, and documentation check serially on every edit delayed feedback for minutes; and (4) `git push` across `origin`'s four mirror `pushurl` destinations re-ran pre-push checks for each mirror.

Optimizations in this repository are governed by four strict non-weakening invariants:

- **TO-SAFE-1 (No assertion or threshold weakening).** An optimization MUST NOT delete tests, relax assertions, skip failing tests to force green, lower a coverage floor (WPM-R327), weaken Clippy `deny` rules, or silence a census test.
- **TO-SAFE-2 (Arithmetic overflow checking stays enabled).** Every `[profile.test]` and `[profile.release]` configuration MUST keep `overflow-checks = true` (`RCA-ENF-4`). Increasing optimization levels (`opt-level = 1` or `2`) MUST NOT disable runtime overflow or debug assertions in tests.
- **TO-SAFE-3 (No silent skips).** Any check omitted by `--smoke` or `--changed` MUST be deferred explicitly to `--fast` or CI, and any gate narrowed by `WPM_CI_ONLY` MUST be recorded as `off`. A gate that cannot run due to missing local prerequisites MUST emit `SKIP` with its reason and exit non-zero (`exit 2`) unless `WPM_CI_ALLOW_SKIP=1` is explicitly set.
- **TO-SAFE-4 (Deferred checks run upstream before merge/release).** Every gate deferred from `--smoke` or `--changed` (service integration binaries under `tests/*.rs`, Criterion `--bench` checks, `rustdoc`, UI `pnpm run build`, Playwright browser suites, site sitemaps/unit tests, Postgres/Redis/Keycloak/Entra suites, MSRV, `cargo mutants`, LLVM coverage, `load-smoke`, `cargo deny`, `gitleaks`, `zizmor`, and OWASP ZAP) MUST remain enforced by `--fast`, [`Makefile`](../../../Makefile), or [`.github/workflows/ci.yml`](../../../.github/workflows/ci.yml).

---

## 2. Execution Tiers & Gate Ordering

Verification operates across explicit local and hosted tiers so routine feedback takes seconds while clean-room verification remains complete:

| Tier | Entry point | Scope | Default stop behaviour | When run |
|---|---|---|---|---|
| 0 (`pre-commit`) | [`.githooks/pre-commit`](../../../.githooks/pre-commit) | `rumdl check --config .rumdl.toml` on staged Markdown files | Stop on error | Every `git commit` |
| 0b (`pre-push`) | [`.githooks/pre-push`](../../../.githooks/pre-push) | `--smoke` (`WPM_PRE_PUSH_MODE=smoke\|fast\|off`) for pushed changed projects + `docs`, deduplicated across 3 mirrors | Fail-fast in `--smoke` | Every `git push` |
| 1a (`--changed`) | [`scripts/ci-local.sh`](../../../scripts/ci-local.sh) `--changed [base]` (`make test-changed`) | Dirty tree (else `HEAD~1..HEAD`, else `<base>..HEAD` + worktree); selects touched local projects via [`scripts/ci-changes.sh`](../../../scripts/ci-changes.sh); defaults to `--smoke` | Fail-fast (`--keep-going` overrides) | After each focused edit |
| 1b (`--smoke`) | `sh scripts/ci-local.sh --smoke` (`make smoke`) | Cheap-first 3-stage pipeline across selected projects (no integration binaries, `rustdoc`, benchmarks, `ui-build`, DB, Playwright, or containers) | Fail-fast (`--keep-going` overrides) | Quick cross-repo confidence |
| 1c (`--fast`) | `sh scripts/ci-local.sh --fast` | Adds `--all-targets` clippy, full matcher tests, Criterion `--bench` compile checks, `cargo doc`, UI `pnpm run build`, site sitemaps & unit tests, and unconditional `docs-ci-*` | Keep-going (`--fail-fast` overrides) | Pre-merge local verification |
| 2 (CI & heavy local) | [`.github/workflows/ci.yml`](../../../.github/workflows/ci.yml) & [`Makefile`](../../../Makefile) | Clean `x86-64` Linux (+ `mobile.yml` / `release.yml`): parallel DB suites (`wpm_template`), Redis, Keycloak, Entra OIDC, restore drill, load-smoke, coverage, mutants, MSRV, Playwright, ZAP | Independent per job | Every push, PR, and release |

- **TO-TIER-1 (Cheap-first ordering in `--smoke`).** [`scripts/ci-local.sh`](../../../scripts/ci-local.sh) `--smoke` MUST execute in three stages:
  1. Zero-build checks (`matcher-fmt`, `service-fmt`, `service-checked-arithmetic`, `ui-lint`, `docs-status`, `docs-llms`, `docs-links`, `docs-days`, `docs-licenses`, `docs-actions-pinned`, `docs-job-timeouts`, `docs-private-identifiers`, `docs-markdown`, `docs-ci-changes` + `docs-ci-local` when `WPM_SMOKE_SCRIPT_TESTS=1` or `--needs-script-docs` is `true`, and `site-sync`);
  2. Compile, clippy, and type checks (`matcher-clippy`, `service-clippy` with `--workspace --lib --bins`, `ui-check`, and `site-check`);
  3. Fast unit suites (`matcher-test` `--lib`, `service-test` `--workspace --lib`, `ui-unit`, plus `swift-test` and `kotlin-test` when their platforms and Lily checkout are available).
- **TO-TIER-2 (Fail-fast default in `--smoke`).** `--smoke` MUST stop after the first failing gate unless `--keep-going` is supplied, while `--fast` MUST continue across all selected gates unless `--fail-fast` is supplied.
- **TO-TIER-3 (No-op exit on empty change set).** `sh scripts/ci-local.sh --changed` MUST exit `0` without compiling or running any test tool when no files changed in scope (clean tree with no `HEAD~1`, empty diff, or `ci-changes.sh --local-projects` producing an empty set).
- **TO-TIER-4 (`--changed` diff base selection).** Without `[base]`, `--changed` MUST inspect uncommitted working-tree changes (`git diff --name-only HEAD`, `git diff --cached --name-only`, and untracked non-ignored files) when non-empty, and otherwise inspect `HEAD~1..HEAD`. With `[base]`, it MUST inspect `<base>..HEAD` plus working-tree changes; `--changed upstream` MUST resolve `@{upstream}` with fallback to `git merge-base HEAD origin/main`.

---

## 3. Path Classification & Cross-Project Census Integrity

All automated selection of CI jobs (`rust`, `service`, `ui`, `site`, `swift`, `kotlin`) and local project slices (`matcher`, `service`, `ui`, `site`, `swift`, `kotlin`, `docs`, plus `--needs-script-docs`) MUST have a single source of truth in [`scripts/ci-changes.sh`](../../../scripts/ci-changes.sh).

- **TO-CHG-1 (Conservative catch-all).** Any changed path not explicitly matched by a rule in `scripts/ci-changes.sh` MUST enable every CI job and every local project (`matcher service ui site swift kotlin docs`) and set `--needs-script-docs` to `true`, so new build files or workflows cannot silently bypass checks.
- **TO-CHG-2 (Documentation & shared-input precedence).** Docs-only and generator inputs (`workforce-planning-management-*/CHANGELOG.md`, `workforce-planning-management.github.io/CHANGELOG.md`, `.rumdl.toml`, `scripts/status.py`, `scripts/llms.py`, `scripts/check-*.py` except `check-checked-arithmetic.py`, `*.md`, `spec/*`, `AGENTS/*`, `docs/*`, `skills/*`, `LICENSES/*`, `llms.txt`, `llms.json`, `CITATION.cff`, `CODEOWNERS`) MUST trigger `docs` without full builds, except shared inputs read by tests or site sync (`spec/worldwide.md`, `spec/index.md`, `spec/integrations.md`, `spec/operations/deployment.md`, `spec/governance/*`, `spec/equality-impact/register.md`, `index.md`, `README.md`, `INSTALL.md`, `docs/tutorials/*`, `docs/compare/*`, `locales/*/privacy/*`), which MUST precede catch-alls and trigger every reading project.
- **TO-CHG-3 (Matcher isolation in CI).** Changes inside `workforce-planning-management-matcher-with-rust/*` MUST set `rust=true` and `service=false` in CI mode (and `matcher` in `--local-projects` mode, with `Cargo.lock` also adding `service` locally for the `cryptography_inventory` check), because the service builds against the published crates.io matcher in `Cargo.lock`.
- **TO-CHG-4 (Domain & UI cross-project asymmetry).** Edits under `workforce-planning-management-service-with-rust/crates/workforce-planning-management-domain/src/*` MUST trigger `rust=true`, `service=true`, and `ui=true` (locally `service ui`) because UI unit suites (`money.test.ts`, `ergonomics.test.ts`, `countries.test.ts`, `untranslated.test.ts`) read domain files. Edits under `workforce-planning-management-ui-with-svelte/*` (outside `*.md`) MUST enable both `ui=true` and `rust=true` in CI (so `no_union_membership`, `cryptography_inventory`, and `openapi` checks run) while emitting only `ui` in `--local-projects`.
- **TO-CHG-5 (External-file-read census enforcement).** [`scripts/test-ci-changes.sh`](../../../scripts/test-ci-changes.sh) MUST statically scan source and test files across matcher, service, UI, and `sync-content.mjs` for external path references and MUST fail if any referenced file fails to trigger the reading project in CI mode (and `service=true` when the reading Rust file carries `#[ignore`).
- **TO-CHG-6 (`script_docs` gating in `--smoke`).** `docs-ci-changes` and `docs-ci-local` MUST run in `--smoke` only when `--needs-script-docs` returns `true` (e.g., edits to `scripts/*`, `.githooks/*`, `.rumdl.toml`, or unknown paths) or `WPM_SMOKE_SCRIPT_TESTS=1`, and unconditionally in `--fast`.

---

## 4. Rust, Cargo & Clippy Build-Cache and Profile Rules

- **TO-RUST-1 (Crate-root lint placement for Clippy fingerprint sharing).** Checked-arithmetic and safety lints that tests are exempt from under `RCA-SCOPE-4` MUST be declared in crate roots via `#![cfg_attr(not(test), deny(...))]` in [`workforce-planning-management-service-with-rust/src/lib.rs`](../../../workforce-planning-management-service-with-rust/src/lib.rs) and [`crates/workforce-planning-management-domain/src/lib.rs`](../../../workforce-planning-management-service-with-rust/crates/workforce-planning-management-domain/src/lib.rs), and `#![deny(...)]` in [`src/bin/main.rs`](../../../workforce-planning-management-service-with-rust/src/bin/main.rs). Clippy commands MUST pass `-- -D warnings` with no extra `-D clippy::...` CLI flags so Cargo's fingerprint cache remains shared across invocations.
- **TO-RUST-2 (`kache` stripping without invalidating `cc-rs`).** [`scripts/ci-local.sh`](../../../scripts/ci-local.sh) MUST strip `kache/shims` from `PATH` and unset `RUSTC_WRAPPER`, `CARGO_BUILD_RUSTC_WRAPPER`, and `CC_KNOWN_WRAPPER_CUSTOM` by default (unless `WPM_CI_KEEP_CACHE=1`). It MUST unset `CC`, `CXX`, `HOST_CC`, and `HOST_CXX` **only** when their existing values contain `kache`, and MUST NOT export a default `CC` or `CXX`, preventing `cc-rs` from rebuilding native dependencies when alternating between shell `cargo` and `ci-local.sh`.
- **TO-RUST-3 (Smoke library targets only).** `service-test` in `--smoke` MUST run `--workspace --lib --locked` (via `cargo nextest` when installed, else `cargo test`) and `service-clippy` MUST run `--workspace --lib --bins --locked`, deferring `tests/*.rs` integration binaries, Criterion `--bench` checks, and `rustdoc` (`cargo doc`) to `--fast` and CI. `matcher-test` in `--smoke` MUST run `--lib --locked`, deferring integration tests, doc tests, and `matching` bench checks to `--fast`.
- **TO-RUST-4 (Domain crate & `entity-ref` boundary, `WPM-D203`).** Pure business rules live in `crates/workforce-planning-management-domain` alongside vendored `crates/entity-ref` with zero Axum/`sqlx`/Tokio dependencies ([`spec/architecture.md`](../../architecture.md)), allowing rule unit tests and `cargo mutants` to compile and re-run without relinking the HTTP server.
- **TO-RUST-5 (Folded vs process-isolated integration binaries, `WPM-T534`).** [`tests/main.rs`](../../../workforce-planning-management-service-with-rust/tests/main.rs) folds `requests/` and `checks/` into one binary, and [`tests/enforcement/main.rs`](../../../workforce-planning-management-service-with-rust/tests/enforcement/main.rs) folds the suites sharing sign-in and the reference policy. Because `WORKFORCE_PLANNING_MANAGEMENT_REQUIRE_AUTH`, the ABAC policy, and the verifier are read once per process into `OnceLock`, suites needing distinct policies or process-wide settings stay in dedicated binaries (`enforcement_*.rs`, `security.rs`, `retention_schedule.rs`, `request_log.rs`, `chaos.rs`, `shared_cache_upstream.rs`, `event_outbox.rs`, plus feature-gated `keycloak.rs` and `oidc_entra.rs`).
- **TO-RUST-6 (Selective matcher optimization profiles, `WPM-T762`).** [`workforce-planning-management-matcher-with-rust/Cargo.toml`](../../../workforce-planning-management-matcher-with-rust/Cargo.toml) MUST keep `[profile.dev]` (`debug = "line-tables-only"`, `split-debuginfo = "unpacked"`), `[profile.dev.package."*"]` (`debug = false`, `opt-level = 2`), `[profile.test]` (`opt-level = 1`, `overflow-checks = true`), `[profile.mutants]` (`inherits = "test"`, `debug = "none"`, `incremental = false`), and `[profile.release]` (`overflow-checks = true`). The service keeps `[profile.mutants]` (`inherits = "test"`, `debug = "none"`, `incremental = false`) without raising `[profile.test]` globally across its dependency tree.
- **TO-RUST-7 (Worktree `CARGO_TARGET_DIR` isolation).** When verification runs inside a temporary `git worktree`, callers SHOULD set a worktree-local `CARGO_TARGET_DIR` so concurrent builds never stall on `.cargo-lock`.

---

## 5. Nextest & Parallel Database Test Execution

- **TO-NX-1 (`cargo-nextest` for unit suites, `WPM-T645`).** `matcher-test` and `service-test` in [`scripts/ci-local.sh`](../../../scripts/ci-local.sh) MUST prefer `cargo nextest run` when installed for process-level parallelism and clear per-test failure attribution, falling back explicitly to `cargo test`.
- **TO-NX-2 (Serial fallback on shared database).** [`workforce-planning-management-service-with-rust/.config/nextest.toml`](../../../workforce-planning-management-service-with-rust/.config/nextest.toml) MUST keep `[test-groups] database = { max-threads = 1 }` as `[profile.default]` when integration binaries share a single PostgreSQL database.
- **TO-NX-3 (Parallel cloned-database testing via `wpm_template`, `WPM-T646`, `WPM-T738`).** `[profile.parallel]` in `.config/nextest.toml` MUST invoke [`scripts/nextest-db.sh`](../../../workforce-planning-management-service-with-rust/scripts/nextest-db.sh) (`database-per-test` wrapper) to create an ephemeral database cloned from a pre-migrated `${WPM_TEMPLATE_DB:-wpm_template}` template (`WORKFORCE_PLANNING_MANAGEMENT_TEST_FRESH_SCHEMA=false`, `WORKFORCE_PLANNING_MANAGEMENT_TEST_TRUNCATE=false`), run `parallel-database` tests with `max-threads = 4`, keep `test(/shared_cache/)` serialized in `[test-groups] redis = { max-threads = 1 }`, and drop each clone unconditionally on exit.

---

## 6. Front-End (Vitest, SvelteKit), Site & Mobile Rules

- **TO-UI-1 (Per-file `node` environment for non-DOM Vitest suites, `WPM-T762`).** Pure TypeScript unit test files under `workforce-planning-management-ui-with-svelte/tests/unit/` that do not require browser DOM APIs MUST declare `// @vitest-environment node` at line 1 (55 of 62 files), overriding the `jsdom` default in [`vite.config.ts`](../../../workforce-planning-management-ui-with-svelte/vite.config.ts). The 7 DOM, component, and SvelteKit-redirect suites (`career-components.test.ts`, `demo.test.ts`, `framework-role-panel.test.ts`, `lily-components.test.ts`, `rename-migration.test.ts`, `role-picker.test.ts`, `verify-sso.test.ts`) MUST retain `jsdom`.
- **TO-UI-2 (Production build and Playwright deferred from `--smoke`).** `ui-unit` in `--smoke` and `--fast` runs `pnpm exec vitest run`; `pnpm run build` runs in `--fast`, while Playwright e2e suites (`PW_PORT` isolation) remain in `Makefile` / CI.
- **TO-UI-3 (Avoid redundant `pnpm install` when `node_modules` is populated).** Local runs invoke `ui-lint`, `ui-check`, `ui-unit`, `site-check`, and `site-unit` directly against populated `node_modules/.bin` directories, emitting `SKIP` when dependencies are absent.
- **TO-UI-4 (Site sync and sitemap gating).** When `workforce-planning-management.github.io/` is present, `--smoke` runs `site-sync` ([`sync-content.mjs`](../../../workforce-planning-management.github.io/scripts/sync-content.mjs) `--check`) and `site-check` (`pnpm run check`), while `--fast` adds `site-sitemaps` ([`sync-sitemaps.mjs`](../../../workforce-planning-management.github.io/scripts/sync-sitemaps.mjs) `--check`) and `site-unit`.
- **TO-UI-5 (Mobile smoke gating).** `--smoke` and `--fast` run `swift-test` and `kotlin-test` when their paths are selected and platform tools plus a Lily checkout (`LILY_DESIGN_SYSTEM_DIR` or sibling path) are present, emitting `SKIP` cleanly when absent.

---

## 7. Pre-Push Hook & Multi-Mirror Deduplication

- **TO-HOOK-1 (Git env clearing in runners).** [`scripts/ci-local.sh`](../../../scripts/ci-local.sh) and [`scripts/test-ci-local.sh`](../../../scripts/test-ci-local.sh) MUST clear `$(git rev-parse --local-env-vars)` so hook invocations never leak parent git variables into nested or throwaway repositories.
- **TO-HOOK-2 (Smoke default & mode override in `pre-push`).** Installed via [`scripts/install-hooks.sh`](../../../scripts/install-hooks.sh) (`core.hooksPath .githooks`), [`.githooks/pre-push`](../../../.githooks/pre-push) MUST classify pushed commits (`remote_sha..local_sha`, or merge-base with `origin/main` on new branches) via `scripts/ci-changes.sh --local-projects` (plus `docs` whenever commits are pushed) and execute `sh scripts/ci-local.sh --smoke` by default (`WPM_PRE_PUSH_MODE=smoke|fast|off`; `WPM_PRE_PUSH_DRY_RUN=1`).
- **TO-HOOK-3 (3-mirror SHA-256 stamp deduplication).** Because `origin` pushes across three mirrors, `pre-push` MUST compute a SHA-256 fingerprint over `(mode, run_script_docs, HEAD, git status --porcelain, git diff HEAD)` and store it with the verified project set in `target/ci-local/pre-push.stamp`:
  - Consecutive mirror pushes with identical state whose required projects are already stamped MUST skip in `< 0.1 s`;
  - If an older mirror lags behind and needs extra projects under the same state, `pre-push` MUST run **only** the missing delta projects and store the union;
  - Any failing gate, working-tree edit, `HEAD` change, or mode change MUST prevent or invalidate the stamp (`WPM_PRE_PUSH_NO_CACHE=1` bypasses it).
- **TO-HOOK-4 (Uncommitted-change warning).** Because local checks run against the working tree while git pushes commits, `pre-push` MUST warn when checked project directories contain uncommitted tracked modifications (`--untracked-files=no`).

---

## 8. Measured Evidence

All figures below were measured on macOS (`arm64`) during `WPM-T762` and `WPM-T763` (2026-12-18) and `WPM-T534` (2026-11-17):

### 8.1 Component CPU & Wall-Time Reductions (`WPM-T762`, `WPM-T534`, `WPM-T645`)

| Target / Gate | Before | After | Reduction |
|---|---|---|---|
| Matcher `cargo test --locked` (67 tests: 59 lib, 7 integration, 1 doc) | `0.75 s` warm | `0.51 s` warm (`0.00 s` test exec once built) | ~32% warm command time |
| UI `pnpm exec vitest run` (62 files / 523 tests, cold) | `8.66 s` (`9.56 s` wall) | `3.55 s` (`4.14 s` wall, pass 1) | ~57% wall |
| UI `pnpm exec vitest run` (62 files / 523 tests, warm) | `7.00 s` (`7.55 s` wall) | `2.33 s` (`2.87 s` wall, pass 2; env setup `59%` -> `13%`) | ~62% wall / ~67% test time |
| Service `cargo nextest run --locked --workspace --lib` (1,622 tests) | — | `7.46 s` warm (`6.664 s` nextest summary) | Process-parallel baseline |
| Service test-binary consolidation (`WPM-T534`, 37 -> 20 binaries) | `18.5 s` median relink | `15.1 s` median relink | ~18% relink time |

### 8.2 Slice & Mode Timings (`WPM-T763`)

| Run mode / Slice | Scope | Wall time |
|---|---|---|
| `WPM_CI_ONLY=matcher sh scripts/ci-local.sh --smoke` | `matcher` smoke slice | `1.53 s` |
| `WPM_CI_ONLY=site sh scripts/ci-local.sh --smoke` | `site` smoke slice | `2.29 s` |
| `WPM_CI_ONLY=docs sh scripts/ci-local.sh --smoke` | `docs` smoke slice | `5.76 s` |
| `WPM_CI_ONLY=service sh scripts/ci-local.sh --smoke` | `service` smoke slice | `8.76 s` |
| `WPM_CI_ONLY=ui sh scripts/ci-local.sh --smoke` | `ui` smoke slice | `12.74 s` |
| `sh scripts/ci-local.sh --smoke` | Full local smoke pipeline | `30.94 s` |
| `sh scripts/ci-local.sh --changed` | Changed-scope smoke run | `34.68 s` |

---

## 9. Verification Harness & Regression Censuses

- **TO-VER-1 (Classifier & 25-entry census).** [`scripts/test-ci-changes.sh`](../../../scripts/test-ci-changes.sh) (`docs-ci-changes` gate) verifies fixed path classifications, `--local-projects`, `--needs-script-docs`, exit code `64` on unknown flags, and the 25-entry external-file-read census across matcher, service, UI, and site sync.
- **TO-VER-2 (Runner & 3-mirror hook harness).** [`scripts/test-ci-local.sh`](../../../scripts/test-ci-local.sh) (`docs-ci-local` gate) verifies `--smoke --list`, `--fast --list`, `WPM_CI_ONLY`, exit `64` validation, `--changed` diff scopes, `--fail-fast` vs `--keep-going`, and inside a throwaway repository tests 3-mirror single execution, older-mirror delta execution, failure non-stamping, dirty-tree/mode invalidation, and `WPM_PRE_PUSH_MODE=off`.
- **TO-VER-3 (Repository document & arithmetic gates).** `docs-*` smoke gates continuously enforce `rumdl check --config .rumdl.toml .`, `python3 scripts/check-days.py`, `python3 scripts/check-links.py`, `python3 scripts/check-private-identifiers.py --all`, `python3 scripts/check-checked-arithmetic.py`, `python3 scripts/status.py --check`, and `python3 scripts/llms.py --check`.

---

## 10. Deferred Work & Open Optimization Backlog

- **TO-OPEN-1 (Local attestation & hosted workflow narrowing, `WPM-D171`).** Signed local attestations (`refs/notes/ci`), commit-status posting, and narrowing `.github/workflows/ci.yml` (`WPM-T436`–`WPM-T445` in [`spec/local-ci-cd.md`](../../local-ci-cd.md)) remain proposed.
- **TO-OPEN-2 (Remaining CI runtime work & full `--fast` / mobile matrix).** `WPM-T739` tracks remaining hosted CI runtime items; running `ci-local.sh --fast` across all targets and exercising `swift-test` / `kotlin-test` against a real Lily checkout were not completed in the `WPM-T763` worktree.
- **TO-OPEN-3 (Live 3-mirror remote push check).** Multi-mirror stamp deduplication was verified in throwaway local bare repositories (`scripts/test-ci-local.sh`), not yet against a live 3-mirror push.
