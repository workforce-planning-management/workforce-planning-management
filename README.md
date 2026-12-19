# Workforce Planning Management (WPM)

An **all-in-one HR platform** demonstrating the employee lifecycle
hire to retire: talent acquisition & onboarding, workforce management
(time, leave, scheduling, the on-call rota), HR service delivery (employee
record and directory, org chart, self-service, benefits, wellbeing,
ergonomics, subject rights), talent management & development (reviews, 360°s,
training, skills gaps and training time, succession), strategic workforce
planning, joiners and leavers, announcements, a one-screen CEO dashboard, and
payroll & compensation — in **25 locales**. See
[spec/index.md](spec/index.md) for the full specification.

> ⚠️ **Demo software, not yet ready for production use** ([the path to
> production](locales/en-001/path-to-production/index.md) says what it would
> need and how ready each part is); statutory calculations are illustrative stubs; no real personal
> data anywhere in the repository. See
> [spec/regulatory.md](spec/regulatory.md).

**Status (2026-10-30):** the demonstration was implemented through WPM-T97 (2026-07-18 to
2026-10-07); since then production readiness, operations and information governance, delivery
capacity, programmes and the contingent workforce, SFIA, unions, self-service, regulatory reporting,
outbound webhooks, the [cross-app bridges](spec/cross-app-bridges.md) to the sibling
project-portfolio-management and contact-relationship-management apps, and the first
[worldwide](spec/worldwide.md) tasks have been built. Much is still proposed or part done: see
[spec/tasks.md](spec/tasks.md) and the generated counts in
[spec/implementation-status.md](spec/implementation-status.md). Verified on 2026-10-30, on a
throwaway PostgreSQL 18 database: 1,040 service unit tests, 185 database-backed request tests and
every enforcement, security, retention, request-log, chaos and inventory binary; the UI's lint,
svelte-check, 291 unit tests and 325 Playwright tests over a stubbed API (19 skipped). Not rerun on
that date: the Keycloak and Entra suites (CI runs them), the Redis-backed shared-cache tests (no Redis
here), and the live Playwright specs against a real service. See each subproject's README and
[spec/testing.md](spec/testing.md).

## Getting help

- **Found a bug?** Open an issue in the [issue tracker](https://github.com/workforce-planning-management/workforce-planning-management/issues):
  say which page or command, what you did, what you expected and what happened. Never paste real personal data; WPM holds
  synthetic data only.
- **Something confusing?** Ask in the issue tracker and say it is a question. A confusing screen or document is worth
  reporting too.
- **A security problem?** Email the maintainer as [SECURITY.md](SECURITY.md) says, not in a public issue.
- **Learning a workflow?** In the app, the **Help** link in every header opens the help page, with the walkthroughs for an
  employee, a manager and HR (`/tour/employee`, `/tour/manager`, `/tour/hr`) and the tour; every error message links there too. The demo tutorial is at
  [locales/en-001/start/index.md](locales/en-001/start/index.md); install and test steps are in [INSTALL.md](INSTALL.md).
- **Contributing?** See [CONTRIBUTING.md](CONTRIBUTING.md) (an issue or an email before large work).

## Subprojects

| Subproject | Role | Stack |
| --- | --- | --- |
| [workforce-planning-management-service-with-rust](workforce-planning-management-service-with-rust/) | Back-end JSON API | Rust, Axum and axa, `sqlx`, PostgreSQL |
| [workforce-planning-management-ui-with-svelte](workforce-planning-management-ui-with-svelte/) | HR / manager / self-service UI | SvelteKit 3, Svelte 5 runes, TypeScript |
| [workforce-planning-management-mobile-app-with-swift](workforce-planning-management-mobile-app-with-swift/) | iPhone and iPad app for the worker (proposed; first slice: sign in, my time off, request and cancel leave) | Swift 6, SwiftUI, Lily Design System for Swift |
| [workforce-planning-management-mobile-app-with-kotlin](workforce-planning-management-mobile-app-with-kotlin/) | Android app for the worker (proposed; the same first slice) | Kotlin, Jetpack Compose, Lily Design System for Kotlin |
| [workforce-planning-management-matcher-with-rust](workforce-planning-management-matcher-with-rust/) | Worker-record matcher crate (published; the service uses the crates.io copy) | Rust, no database, no clock |

Each subproject is self-contained: it owns its own `README.md`,
`AGENTS.md` (working agreements), `CHANGELOG.md`, and `spec/`
(stack-specific detail; the cross-cutting specification lives at the
repo root in [spec/](spec/)).

WPM is a **consumer application**: it does not register identities
itself. A person is a `person-service` record, their professional
identity a `worker-service` record, the employer an
`organization-service` record; training courses live in
`course-service`. WPM owns only the employment relationship and its
operational state, referencing identities by `EntityRef` URN, never
duplicating them. See [spec/scope.md](spec/scope.md) and
[spec/integrations.md](spec/integrations.md).

## Running

```sh
# Back-end
cd workforce-planning-management-service-with-rust
cargo run -- db migrate && cargo run -- task seed
WORKFORCE_PLANNING_MANAGEMENT_REQUIRE_AUTH=0 cargo run -- start   # sign-in is enforced by default; this opts out for local use only

# Front-end (in another shell)
cd workforce-planning-management-ui-with-svelte
pnpm install && pnpm dev
```

See [INSTALL.md](INSTALL.md) for prerequisites and the full build/test
commands.

## What it does

| Area | Highlights |
| --- | --- |
| Hiring and the record | requisitions, applicant pipeline, onboarding, worker records, org chart, reporting lines, groups |
| Workforce | time and leave, shifts with working-time guardrails, **the on-call rota** (swaps, reminders), emergency contacts, **backups**, **the directory** |
| Development | reviews, 360°s, assessments, learning, CPD, **skills gap analysis**, **training time recommendations**, **mandatory learning** (compliant, due soon, expired, never completed; a small group is never shown), **qualifications** (declared, then verified by HR, with a gap against the role), succession |
| Leadership | strategic workforce planning, metrics and **insights**, **a CEO dashboard on one iPad screen** |
| Joiners and leavers | dated checklists; a leaver's **last-day handover** with an audit trail |
| Communication | **announcements** with audiences, links and read counts |
| Rights and wellbeing | wellbeing prompts, the anonymous pulse, adjustments, subject access / erasure / retention |
| Global | 25 content locales at `/en-001/`, `/cy-001/`, … each at its one full-code address; strings edited through Sveltia CMS |

Design stance (see [spec/index.md](spec/index.md)): what must not be stored gets
no column; what must not be disclosed gets no endpoint; an unknown is never a
zero; roll-ups name no one; every estimate says what it rests on.

## Specification-driven delivery (SDD)

Three lock-step files drive delivery: [spec/requirements.md](spec/requirements.md)
(`WPM-R*`), [spec/design.md](spec/design.md) (`WPM-D*`), and
[spec/tasks.md](spec/tasks.md) — the live delivery checklist (`WPM-T*`).
A change starts in `requirements.md`, is shaped in `design.md`, is
queued in `tasks.md`, and only then lands as code. **No code lands
without the spec describing it.**

## Works on its own

This repository builds, runs and is tested **without** the contact-relationship (CRM) or project-portfolio (PPM)
repositories: nothing here depends on their code. The bridges are opt-in: a peer-pool link set by hand, a webhook
subscription you create, and routes that answer only under the caller's own token. A bridge carries references and
counts, never a record. Walk-through: [docs/tutorials/family-bridges.md](docs/tutorials/family-bridges.md).

## Documentation

- [spec/index.md](spec/index.md) — the cross-cutting specification
  (purpose, scope, domain model, the five pillars, the newer topic files,
  auth, audit, architecture, testing, regulatory posture, roadmap, glossary).
- [INSTALL.md](INSTALL.md) — build, run, test, schedule the tasks, edit
  translations.
- [docs/tutorials/](docs/tutorials/index.md) — the tutorials:
  [your first hour](docs/tutorials/first-hour.md) (the container demo with
  fictitious data, in the browser and with `curl`) and
  [evaluating WPM for a health or government body](docs/tutorials/evaluating-for-health-and-government.md)
  (where each assurance document is, what stays with the deployer, and the
  questions to answer before a pilot).
- [docs/tutorials/family-bridges.md](docs/tutorials/family-bridges.md) — a
  worked tour of the bridges to the sibling apps (pool link, peer demand and
  supply, people impact, the hire and leave webhooks, the overlap check, the
  lean worker list). [NEWS.md](NEWS.md), [CHANGELOG.md](CHANGELOG.md),
  [COMPARISONS.md](COMPARISONS.md), [BENCHMARKS.md](BENCHMARKS.md).
- [AGENTS.md](AGENTS.md) and [AGENTS/](AGENTS/spec-driven-delivery.md) — working
  agreements for humans and AI agents (spec-driven delivery, backend, frontend,
  privacy and data rules, localization, testing, git, docs).
- [llms.txt](llms.txt) and [llms.json](llms.json) — a map of this repository
  for AI agents.
- [CONTRIBUTING.md](CONTRIBUTING.md) — ground rules and how to
  contribute.
- [AI_STATEMENT.md](AI_STATEMENT.md) — how AI tools are used to
  develop this software.

## License

See [LICENSE.md](LICENSE.md) (texts in [LICENSES/](LICENSES)). Each subproject declares its own SPDX
license expression in its manifest.
