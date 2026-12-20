---
name: workforce-planning-management-maintainer-skill
description: Use when changing Workforce Planning Management (WPM) itself: its spec, Rust service, SvelteKit UI, matcher crate, locales, documentation site, CI, dependencies or releases. Encodes the spec-first loop, the pure-core rule, the verification and reporting standard, the checks CI runs, and the git, push and publish rules. For simply using or trying WPM, use workforce-planning-management-skill instead.
---

# Workforce Planning Management: maintaining the project

Read `AGENTS.md` first, then the `AGENTS/` file for the area you touch. `AGENTS.md` and the files under `spec/` are authoritative; this skill is a working summary and can be stale. Where they disagree, the spec wins: fix the other file or change the spec on purpose in the same change. Before anything else, read `spec/index.md` and the topic files relevant to the change.

## The five rules

1. **Spec first.** A behavioural change is a requirement (`WPM-R*`), a design decision (`WPM-D*`, only when a choice needs explaining), a task (`WPM-T*`), code and tests, landed together. Then update the task entry with what was actually verified. See `AGENTS/spec-driven-delivery.md`.
2. **Pure core first.** Rules are database-free and clock-free (the clock is injected), tested exhaustively, then wired into controllers or handlers. Service rules live in the domain crate `crates/workforce-planning-management-domain/`. See `AGENTS/backend-rust.md`.
3. **What must not be stored gets no column; what must not be disclosed gets no endpoint.** An unknown is never a zero; roll-ups name no one; an estimate says what it rests on. See `AGENTS/privacy-and-data-rules.md` before adding a table, field, aggregate or read.
4. **Verify, then say exactly what you verified.** Run the suites, look at screenshots, and record what was not checked. A claim you did not run is a defect. See `AGENTS/testing-and-verification.md`.
5. **The URL carries the locale and strings are content.** See `AGENTS/localization.md` and `AGENTS/frontend-svelte.md`.

## Layout

- `spec/`: source of truth. `requirements.md`, `design.md`, `tasks.md`, topic files, `governance/` (threat model), `operations/`, `lessons/`. `spec/implementation-status.md` is generated; never edit it.
- `workforce-planning-management-service-with-rust/`: API (`src/controllers/`, `src/auth/`, `migrations/`, `tests/`, vendored `crates/`).
- `workforce-planning-management-ui-with-svelte/`: UI (`src/routes/`, `src/lib/`, `content/locales/`, `tests/`). It is a backend-for-frontend: a `__Host-` session cookie is exchanged for a short-lived token the API proxy injects.
- `workforce-planning-management-matcher-with-rust/`: published crate; the service uses the crates.io copy.
- `workforce-planning-management-mobile-app-with-swift/` and `workforce-planning-management-mobile-app-with-kotlin/`: native iOS and Android apps (proposed; pure core first, taking Lily from `LILY_DESIGN_SYSTEM_DIR`).
- `workforce-planning-management.github.io/`: the static docs site, exported by `make publish-github-pages`.
- `scripts/`: the checks CI runs. `llms.json` is the source of `llms.txt`.
- Siblings (PPM, CRM) are separate repositories. **Do not edit them from here**, and name them in plain text, not as links.

## Making a change

1. Find the next free ids (`python3 scripts/status.py --check` verifies the line in `AGENTS/spec-driven-delivery.md`; do not hand-count). Put the new task under the newest phase heading in `spec/tasks.md`, in the existing dense entry shape: id, date, title, what it traces to, what it does, what is deliberately not done, and the verification.
2. Write the requirement and decision (in `spec/requirements.md`/`design.md` or the topic file, with a pointer from the index files).
3. Write the pure rule and its tests first, then the wiring, then the UI.
4. Mark the task `[x]` only when finished; use `[~]` with "Part done" and a "Not done" list otherwise. Never overstate.
5. Update the owning subproject's `CHANGELOG.md` (and the root one where the change is cross-cutting), the README or `.env.example` for a new setting, and regenerate `spec/implementation-status.md` and `llms.*`.
6. A new page route must be added to `tests/e2e/axe-routes.ts` or the UI tests fail. A user-visible string goes through the locale content, not into a component.
7. Settings that are wrong should refuse to start (a bad number, a blank required value), not fall back silently.

## Verification: what to run

Run what CI runs, not only the tests you touched. The authoritative table is `AGENTS/testing-and-verification.md`; counts there date quickly, so read them from a run. In short:

- **Service:** `cargo fmt`, `cargo clippy --all-targets -- -D warnings` (pedantic; run again after fmt), `cargo test --lib`, `make ci-minimum-supported-rust-version`, `make test-benchmarks`, `make test-coverage`; database suites with a Postgres 19 test database via `cargo test --test <binary> -- --ignored --test-threads=1` (serial: they share a database) or nextest with the `parallel` profile. Auth is chosen by a Cargo feature (`paseto` default, or `keycloak`): test both when you touch `src/auth/`. Request tests that run DDL go through `crate::requests::ddl`. Pure domain code uses checked arithmetic and explicit error returns (the `RCA-*` rules: no panicking unwrap, expect, indexing, or unchecked arithmetic in production).
- **Local fast gates:** `make smoke` (`scripts/ci-local.sh --smoke`), `make test-changed` (`scripts/ci-local.sh --changed`).
- **UI:** `pnpm lint` (ESLint then Prettier), `pnpm check` (svelte-check), `pnpm test` (Vitest), `PW_PORT=<free port> pnpm exec playwright test` (stubbed API), `pnpm build`. A build or start with `APP_ENV=production` needs `WORKFORCE_PLANNING_MANAGEMENT_PUBLIC_URL`.
- **Repo:** `python3 scripts/status.py --check`, `llms.py --check`, `check-links.py`, `check-days.py`, `check-licenses.py`, `check-actions-pinned.py`, `check-job-timeouts.py`; `gitleaks detect --redact` over history.
- **Mutation check** a new guard: disable it and confirm the new tests fail, then restore. A test that cannot fail proves nothing. `scripts/mutants-diff.sh` is CI's version for the service's rules.
- **Tests wait on a state, never on a time** (WPM-D240): no fixed sleeps; use an event, a faked clock or a promise, and name any deliberate hold with its reason.

Report precisely: which commands ran, the counts, and what you did not run (Redis-backed tests, Keycloak/Entra suites that CI runs, live Playwright against a real service, a deployment behind a rewriting proxy). Playwright specs with a stubbed API show a page works, not that the API behaves.

## Security-sensitive areas

Treat as higher risk and read the threat model (`spec/governance/threat-model.md`) first: `src/auth/` and the UI's `src/lib/server/` and `/api/proxy` (same-origin proof, WPM-R299; bounded key refetch, WPM-R300), anything that logs, and anything that crosses the privacy rules. Do not weaken a check to make a test pass. Report vulnerabilities per `SECURITY.md`, not in public commits or issues.

## Git

- Branch per change from `main`, merged with `--no-ff`; never squash, never commit straight to `main` unless the maintainer directs it in this session. If unsure, ask: the written rule is the branch.
- One logical change per commit; say what and why; reference the task id (`… (WPM-T89)`). Add the attribution trailer your session specifies. Stage deliberately: no scratch files, `test-results/`, build output or machine paths.
- **Commit or push only when asked.** `origin` has several push URLs, so one `git push` updates every remote; show what is local-only (`git log origin/main..`) when asking. Never force-push or rewrite pushed history.
- After a push, watch CI (`gh run list --branch main`, `gh run watch <id>`) and fix red with a further commit. Do not call work done on a local run alone.
- Dependabot pull requests are applied by hand with the rest of a dependency pass; close each with a comment naming the commit once CI on it is green. Container and workflow image digests are updated by hand; every action and image stays pinned to a digest.
- AI-generated contributions say so in the pull-request description. AI tooling may merge or publish only as `AI_STATEMENT.md` sections 6 and 7 allow, and never without a maintainer-decided *what*.

## Releases

A release is a version bump already on `main`, green gates, an accurate changelog and nothing else pending. **Publishing to a registry (`cargo publish`, `npm publish`) is irreversible: confirm first.** The matcher crate is published separately; the service consumes the published copy (see the `[patch.crates-io]` note in the service's `Cargo.toml`). The OpenAPI copy in the UI is regenerated per release. See `AGENTS/git-and-releases.md` and `GOVERNANCE.md`.

## Documentation and agent files

Documentation follows the spec's style and citation practice: do not improvise structure. Dates are absolute (`check-days.py` checks day-of-week claims). Links to the sibling apps are plain text. When you change `AGENTS.md`, the `AGENTS/` guides or add a file worth mapping, update `llms.json` and regenerate `llms.txt`. Numbers a script can count (next free ids, status counts) are generated or checked, never typed from memory. See `AGENTS/docs-and-agent-files.md`.

## Open owner decisions

Some choices are the owner's, not yours: for example the public-gaps policy for the threat model, `SameSite` `Lax` versus `Strict`, and whether to adopt a rulebook test for the `AGENTS/` guides (see `spec/lessons/20261129/index.md`). Record a proposal, mark it proposed, and ask; do not decide it silently.

## Do not

- Land code without the spec and tests, or a spec change without bringing the other files into line.
- Add a column or endpoint that breaks the privacy rules, or show an unknown as zero.
- Edit sibling repositories, `spec/implementation-status.md` by hand, or generated `llms.txt` by hand.
- Claim a result you did not run, or hide a skipped check.
