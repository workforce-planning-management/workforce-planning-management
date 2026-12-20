---
name: workforce-planning-management-skill
description: Use when the user wants to understand, run, try, evaluate or integrate Workforce Planning Management (WPM), an open-source HR platform demo with a Rust JSON API and a SvelteKit UI. Covers what it is and is not, the guided demo, install, where documentation lives, the privacy rules an answer must respect, and how to report a problem. For changing WPM's own code, spec or releases, use workforce-planning-management-maintainer-skill instead.
---

# Workforce Planning Management (WPM): using the project

WPM is an all-in-one HR platform that demonstrates the employee lifecycle from hire to retire (people directory, leave and scheduling, skills and training, workforce planning, payroll and compensation, wellbeing, subject rights), in many locales. It is two subprojects plus a library:

| Directory | What it is |
| --- | --- |
| `workforce-planning-management-service-with-rust/` | JSON API: Rust, Axum, PostgreSQL |
| `workforce-planning-management-ui-with-svelte/` | The UI for employees, managers and HR: SvelteKit, Svelte 5, TypeScript (25 locales) |
| `workforce-planning-management-matcher-with-rust/` | A worker-record matcher crate, published to crates.io |
| `workforce-planning-management.github.io/` | Static documentation site (53 locales, tutorials, FAQ, comparisons) |
| `workforce-planning-management-mobile-app-with-swift/` | iPhone and iPad app (Swift 6, SwiftUI, proposed) |
| `workforce-planning-management-mobile-app-with-kotlin/` | Android app (Kotlin, Jetpack Compose, proposed) |

## Say this first, every time it matters

- **It is demo software, not ready for production use.** It holds synthetic data only. Statutory calculations (tax, pensions and so on) are illustrative stubs. Do not tell anyone it can run payroll or hold real employee data. `locales/en-001/path-to-production/index.md` says what production would need; `spec/regulatory.md` covers the regulatory position.
- **Never put real personal data in it, in an issue, or in a prompt.** The demo's data is fictitious.
- **Say what you did and did not check.** If you could not run something, say so instead of implying it works.

## Try it (the guided demo)

The demo needs its **own** service instance with authentication off and fictitious data. Never point it at a service that holds real data.

1. Prerequisites: stable Rust, Podman (not Docker), PostgreSQL 19, Node.js 26 and pnpm. `INSTALL.md` has the exact versions and the compose file for a test database.
2. From the repo root, `make run-demo-service` and `make run-demo-ui` (or `make run-demo` for both). `make help` lists the targets.
3. In the UI, sign in as `example@example.com` (no email is sent). You land on `/demo`, a tour of every page, with a banner saying the data is fictitious.

Manual route, if `make` does not suit: in the service directory run `cargo run -- db migrate`, `cargo run -- task seed`, then start it with `WORKFORCE_PLANNING_MANAGEMENT_REQUIRE_AUTH=0`; load demo data with `python3 scripts/demo-data.py http://localhost:1241`; start the UI with `WORKFORCE_PLANNING_MANAGEMENT_DEMO_API_URL=http://localhost:1241`. Read `INSTALL.md` for the current commands rather than relying on this summary, since flags move.

## Find the answer in the right place

- **What does it do, and why?** `spec/index.md` is the map; requirements are `WPM-R*`, decisions `WPM-D*`, tasks `WPM-T*`. `spec/tasks.md` says what is built, part done or only proposed, and `spec/implementation-status.md` has generated counts. **A requirement is not a feature that exists:** check its task's status before telling a user that WPM does something.
- **How do I use a screen?** The in-app **Help** link, the walkthroughs at `/tour/employee`, `/tour/manager`, `/tour/hr`, `locales/en-001/start/index.md`, `docs/tutorials/index.md`, and `docs/faq/index.md`.
- **How do I install or deploy?** `INSTALL.md`, `spec/operations/deployment.md`, `deploy/`.
- **How does sign-in work?** `spec/auth.md`; Entra and Keycloak setup is in `spec/operations/entra-sign-in.md`.
- **How does it compare to other systems?** `COMPARISONS.md`, with its stated limits.
- **A machine-readable map of the repo:** `llms.txt` and `llms.json`.
- **Linking to sibling apps (project portfolio, contact relationship):** `spec/cross-app-bridges.md` and `docs/tutorials/family-bridges.md`. WPM bridges to them by references and counts only.

## Rules for answering about the data model

WPM makes privacy choices on purpose. Do not suggest working around them:

- What must not be stored has no column; what must not be disclosed has no endpoint.
- An unknown is never shown as zero. Roll-ups name no one. An estimate says what it rests on.
- Access is decided by the API's policy, not by hiding things in the UI.

If a user wants a field or a report that cuts across these, point them to `AGENTS/privacy-and-data-rules.md` and `spec/` and say it needs a requirement and a decision first, not a quick patch.

## Integrating with the API

The service is a JSON API with an OpenAPI description (the UI keeps a generated copy). Calls carry a bearer token from the configured identity provider; the UI's own proxy exchanges its session cookie for one. A script should call the API with a bearer token, not the UI's `/api/proxy`. Read `spec/auth.md` before writing a client, and use the API's own interactive documentation only on a non-production instance.

## Reporting a problem or contributing

- **Bug or confusing screen:** open an issue in the project's GitHub tracker. Say which page or command, what you did, what you expected and what happened. No real personal data.
- **Security problem:** do not open a public issue; follow `SECURITY.md`.
- **Contributing:** read `CONTRIBUTING.md` first and raise an issue or email before large work. A contribution that includes AI-generated content says so in the pull request (`AI_STATEMENT.md`). Contributors working inside the code should use `workforce-planning-management-maintainer-skill`.

## Do not

- Claim production readiness, legal compliance or a verified result you did not run.
- Edit the sibling apps (PPM, CRM) from this repository.
- Invent counts, version numbers or task ids; read them from `spec/implementation-status.md`, `CHANGELOG.md` or the code.
