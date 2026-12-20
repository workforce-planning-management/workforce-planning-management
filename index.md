# Workforce Planning Management — documentation index

**All-in-one HR for the employee lifecycle, from hire to retire.**

Workforce Planning Management (WPM) is an all-in-one HR platform for the
employee lifecycle, hire to retire, written as demonstration software with
synthetic data only. This page is the way in to its documents; it is also the
documentation page of the website
([`workforce-planning-management.github.io/`](workforce-planning-management.github.io/README.md)).

> ⚠️ **Demo software, not yet ready for production use.** See
> [the path to production](locales/en-001/path-to-production/index.md) and
> [spec/regulatory.md](spec/regulatory.md).

## Start here

- **[README.md](README.md)**: what WPM is, its status, the subprojects and how
  to run them.
- **[INSTALL.md](INSTALL.md)**: install, build and test, step by step.
- **[Your first hour](docs/tutorials/first-hour.md)**: start the container demo,
  load fictitious data, and read a worker, a roll-up that hides a small group
  and the audit trail, in the browser and with `curl`.
- **[Evaluating WPM for a health or government body](docs/tutorials/evaluating-for-health-and-government.md)**:
  what it does and does not do, where each assurance document is, and the
  questions to answer before a pilot.
- **[The family bridges tutorial](docs/tutorials/family-bridges.md)**: seven
  steps with `curl` through the bridges to the sibling project-portfolio-management
  and contact-relationship-management apps.
- **[FAQ](docs/faq/index.md)**: common questions about getting started,
  planning and hiring, employee and manager tasks, and privacy and deployment.
- **[The privacy notice](locales/en-001/privacy/index.md)**: what the website
  and the application keep in your browser (your theme, text size and language,
  the application's sign-in cookie, and scroll positions for a tab), why, and how
  to remove it; in every locale.

## Getting help

- **A bug or a question:** open an issue in the
  [issue tracker](https://github.com/workforce-planning-management/workforce-planning-management/issues), and say whether it is
  a bug or a question. Never paste real personal data.
- **A security problem:** by email, as [SECURITY.md](SECURITY.md) says, not in a public issue.
- **How to do a task in the app:** the **Help** link in the app's header opens the help page and the walkthroughs for an employee,
  a manager and HR; every error message links there too.

## The specification

- **[spec/index.md](spec/index.md)**: the single source of truth, its topic
  files and the requirements, design decisions and tasks.
- **[spec/worldwide.md](spec/worldwide.md)**: the target is worldwide, not the
  US or the UK; jurisdiction is data, and every locale is equal.
- **[spec/readiness-assessment.md](spec/readiness-assessment.md)**: the
  verdict for a high-assurance organization (not yet ready for production use;
  [the path to production](locales/en-001/path-to-production/index.md) lists what remains).

## Role briefs

A page for each chief role and for governance, risk and compliance, in 53
locales: start with the [English source](locales/en-gb-oxendict/for/index.md)
or the [World English](locales/en-001/for/index.md) list, and see
[locales-x-for-roles](spec/locales-x-for-roles/index.md) for how they are
written. Every translation was written by an AI assistant and has not been
reviewed by a native speaker.

## The subprojects

- [The service](workforce-planning-management-service-with-rust/index.md): the
  Rust JSON API.
- [The UI](workforce-planning-management-ui-with-svelte/index.md): the
  SvelteKit client.
- [The matcher](workforce-planning-management-matcher-with-rust/README.md): the
  worker-record matcher crate.
- [The mobile apps](spec/mobile-apps.md): native iPhone/iPad (Swift 6, SwiftUI)
  and Android (Kotlin, Jetpack Compose) clients (proposed).

## For contributors and agents

[CONTRIBUTING.md](CONTRIBUTING.md), [AGENTS.md](AGENTS.md),
[CHANGELOG.md](CHANGELOG.md), [NEWS.md](NEWS.md) and [llms.txt](llms.txt).
