# Workforce Planning Management — Specification

This directory is the **single source of truth** for the cross-cutting
Workforce Planning Management (WPM) specification, shared by both editions.
Each subproject's own `spec/` adds stack-specific detail and links back
here.

> ⚠️ **Demo software, not yet ready for production use** ([the path to
> production](../locales/en-001/path-to-production/index.md)). This project models
> WPM practice for demonstration and integration purposes. It is not
> a payroll system of record, not employment-law advice, and holds no
> real personal data. See [regulatory.md](regulatory.md).

## What this project is

An **all-in-one HR platform** managing an organization's workforce
through the whole employee lifecycle — hiring to retirement. Where
traditional HR software handles administrative record-keeping, WPM
adds **strategic workforce optimization and talent development**:

1. **Talent acquisition & onboarding** — requisitions, an applicant
   tracking pipeline, a candidate pool, digitized onboarding.
2. **Workforce management** — time & attendance, absence/leave,
   shift scheduling, advisory working-time guardrails.
3. **HR service delivery** — the employee record as the single source
   of employment truth, org charts, self-service, benefits, wellbeing
   & benefits-awareness prompts, the anonymous pulse, ergonomic (DSE)
   assessments, reasonable adjustments, in-app notifications, and
   subject rights (access / erasure / retention).
4. **Talent management & development** — performance reviews, 360°
   multi-rater appraisals, training via the family's course registry,
   assessments (aptitude / personality / psychometric / selection /
   cognitive), skills & learning paths, mentorships, development
   plans, talent pipelines, early careers, succession, workforce
   intelligence.
5. **Payroll & compensation** — payroll runs, payslips, salary
   benchmarking.

Cross-cutting capabilities added since the five pillars were first
delivered: **people & cover** (employee directory, emergency contacts,
backups, the on-call rota), **skills gaps and training time**,
**joiners and leavers** with a last-day handover, **announcements**, a
**CEO dashboard** and workforce insights, strategic workforce planning
(WPM-R34–R38), job-capability frameworks (UK GDAD PCF, ESCO), reporting
lines and groups, organization memberships and transfers, and
**25 content locales** served under `/<locale>/` routes (and **53 locales** for the documentation site and role briefs).

It is a **consumer application** (the case-folder / patient-flow /
project-portfolio-management shape): it does not register identities
itself. A human is a person-service
record; their professional identity is a
worker-service record; the
employer is an organization-service
record; training courses live in the
course-service. WPM owns only
the **employment relationship and its operational state**: employee
records, requisitions, applications, time, leave, shifts, benefits,
reviews, enrollments, succession, payroll — always referencing
identities by `EntityRef` URN, never duplicating them.

## Two editions

| Subproject                                                                                                     | Role                           | Stack                                   |
| -------------------------------------------------------------------------------------------------------------- | ------------------------------ | --------------------------------------- |
| [workforce-planning-management-service-with-rust](../workforce-planning-management-service-with-rust/)         | Back-end JSON API              | Rust + Axum + Axa, PostgreSQL   |
| [workforce-planning-management-ui-with-svelte](../workforce-planning-management-ui-with-svelte/) | HR / manager / self-service UI | SvelteKit 3, Svelte 5 runes, TypeScript |

## Specification (topic files)

| File                                               | Covers                                                                                    |
| -------------------------------------------------- | ----------------------------------------------------------------------------------------- |
| [purpose.md](purpose.md)                           | Problem statement, goals, the five pillars                                                |
| [scope.md](scope.md)                               | In/out of scope; the boundary with the identity services                                  |
| [domain-model.md](domain-model.md)                 | Employee, Requisition, Application, TimeEntry, LeaveRequest, Shift, Review, Appraisal, PayrollRun, … |
| [talent-acquisition.md](talent-acquisition.md)     | Pillar 1: ATS pipeline, candidate pool, onboarding checklists                             |
| [workforce-management.md](workforce-management.md) | Pillar 2: time & attendance, absence, scheduling, working-time guardrails                 |
| [hr-core.md](hr-core.md)                           | Pillar 3: the employee record, org chart, self-service, benefits, wellbeing, adjustments  |
| [talent-development.md](talent-development.md)     | Pillar 4: reviews, 360°s, LMS via course-service, assessments, succession                 |
| [strategic-workforce-planning.md](strategic-workforce-planning.md) | Forecast talent and skill needs, gap analysis vs future goals, strategic alignment (WPM-R34–R38) |
| [esco/index.md](esco/index.md) | ESCO: the EU occupations, skills, and qualifications classification — what it is, licence, how WPM relates |
| [uk-gdad-pcf/index.md](uk-gdad-pcf/index.md) | UK Government Digital and Data Profession Capability Framework — shape, licence, mapping to WPM role profiles and CPD |
| [payroll-compensation.md](payroll-compensation.md) | Pillar 5: payroll runs, review (WPM-R329, WPM-D277), payslips, benchmarking                                            |
| [people-directory-and-cover.md](people-directory-and-cover.md) | Employee directory, emergency contacts, backups (cover), the on-call rota with swaps and reminders (WPM-R39–R42) |
| [expense-claims.md](expense-claims.md) | Expense claims: items, approval by someone other than the claimant, reimbursement (WPM-R55) |
| [self-service-and-worker-requests.md](self-service-and-worker-requests.md) | Proposed: self-service updates, equality monitoring (bounded, off by default), flexible working, resignations, workplace health requirements (bounded, off by default), my time-off (WPM-R124–R130) |
| [readiness-assessment.md](readiness-assessment.md) | Assessment of readiness for large medical and governmental organizations: verdict, a blocker found by probing, thirteen gaps with evidence, the gates only people can close (WPM-R114–R123) |
| [engagements.md](engagements.md) | Built: the end date by engagement basis, extensions with history, a contractor's supplier, route and masked rate, status assessments, and the list of engagements missing an end date (WPM-R79, R80) |
| [delivery-capacity.md](delivery-capacity.md) | Built: skill pools, programme demand, partner commitments, the pool × month capacity view, the constraint pool, the start check and recorded start decisions (WPM-R56–R60) |
| [deliberate-departures.md](deliberate-departures.md) | Where WPM departs on purpose from a statute, a standard or a sibling app's contract: what the rule says, what WPM does, why, where it is specified, and a column for the accountable person to confirm each (WPM-T519) |
| [workforce-measures.md](workforce-measures.md) | Built: the derived oversight measures (turnover, contingent share, over-committed pools) and the rules they follow (WPM-R67); defined, not built: sickness absence, the pulse, required training; not derivable until the pack freezes them: single points of failure and governance hours |
| [cutover-readiness.md](cutover-readiness.md) | Built: the people side of a go-live at a site: trained staff per role, hypercare cover, key-person risk; ready, at_risk or unknown with reasons (WPM-R70) |
| [pay-scales.md](pay-scales.md) | A national public-sector pay scale (2026/27), salary placement and progression lookup, a worker's band and step with eligibility reminders (WPM-R51, R54) |
| [job-levels.md](job-levels.md) | Google technical job levels L3–L11 as reference data; a worker's level and a role's level and pay band (WPM-R52–R53) |
| [skills-and-training.md](skills-and-training.md)   | Skills gap analysis and training time recommendations (WPM-R43–R44); a registration's expiry status (WPM-R317) |
| [joiners-and-leavers.md](joiners-and-leavers.md)   | Joiner / leaver records with dated checklists; a leaver's last-day handover and audit trail (WPM-R45–R46) |
| [communication-and-leadership.md](communication-and-leadership.md) | Announcement feed, workforce insights, the CEO dashboard (WPM-R47–R49)         |
| [locales-for-global-sharing-with-svelte/index.md](locales-for-global-sharing-with-svelte/index.md) | Locales end to end; **how WPM applies it** — content locales, `/en-001/` routes (one address per locale), Sveltia CMS (WPM-R50) |
| [integrations.md](integrations.md)                 | Upstream family services; EntityRef URNs; `employed_by` links                             |
| [auth.md](auth.md)                                 | SSO, ABAC personas (employee / manager / HR / payroll), masking                           |
| [audit.md](audit.md)                               | Audit trail, events, sensitive-read logging                                               |
| [architecture.md](architecture.md)                 | Editions, layering, pure-core rules, persistence                                          |
| [testing.md](testing.md)                           | Test strategy per edition                                                                 |
| [tests/optimizations/index.md](tests/optimizations/index.md) | Test and local CI optimization rules, execution tiers, cache boundaries, and measured timings (WPM-T762, WPM-T763) |
| [sfia.md](sfia.md) | Proposed: SFIA and SFIAplus as a capability framework, imported from the deployer's own licensed download and never shipped (WPM-R109–R113) |
| [worker-unions.md](worker-unions.md) | Research and proposal: recognised bodies, collective agreements, consultation obligations and aggregate information, never individual membership (WPM-R102–R108) |
| [equality-impact/template.md](equality-impact/template.md) | An equality impact template for any scoring, with the register of today's scores and a draft assessment for each ([register](equality-impact/register.md), WPM-R99–R101) |
| [ppm-issues-and-changes.md](ppm-issues-and-changes.md) | Proposed: the issues register (FR-14) and change requests, owned by project-portfolio-management, with WPM answering the people impact (WPM-R95–R97) |
| [operations-and-governance.md](operations-and-governance.md) | Operations pack (backup and restore, deployment, upgrade, runbook), information governance pack, retention per record kind, Entra ID sign-in, every page in every locale, export of a table as CSV, TSV or Excel, data-table label fallback (WPM-R89–R94, WPM-R133, WPM-R135) |
| [locales-x-for-roles/index.md](locales-x-for-roles/index.md) | A page for each chief role and for governance, risk and compliance, per locale, in [`locales/en-gb-oxendict/for/`](../locales/en-gb-oxendict/for/index.md) (WPM-R131, WPM-D79) |
| [production-readiness.md](production-readiness.md) | Sign-in on by default, security headers, rate limiting, standalone build and CI, license texts, releases, generated status, chaos testing of the database (WPM-R72–R74, R77, R78, R87, R88, R137), and what a page downloads (WPM-R328) |
| [tolerances.md](tolerances.md) | Tolerance on a workforce plan: the largest deviation allowed in time, cost, resources and risk, and a red, amber or green status for each and for the plan, with the working shown; an unknown is never green (WPM-R140, WPM-D93) |
| [worker-matching.md](worker-matching.md) | The worker matcher crate: decide whether two worker records are the same person, with the working shown; a score proposes, it never merges; the read-only possible-duplicates check (WPM-R134, WPM-D85, WPM-R136, WPM-D87) |
| [pay-transparency.md](pay-transparency.md) | Proposed: the EU Pay Transparency Directive: the seven pay gap indicators and the floor, pay information for the worker and none asked of the candidate, and the joint pay assessment trigger, with what the spec round checked (WPM-R144–R146) |
| [human-capital-reporting.md](human-capital-reporting.md) | Proposed: a dated, read-only report mapped to ISO 30414:2025 and the revised ESRS S1, a mapping and never a copy (WPM-R147) |
| [staff-records-and-pay.md](staff-records-and-pay.md) | Proposed: the electronic staff record — assignments, categories, cost centres, financial and subjective coding, annual service, the person-centric record, statutory and mandatory learning, qualifications, the PADR, payroll information, deductions, pensions, student loans, my payslips (WPM-R161–R178) |
| [absence-and-line-managers.md](absence-and-line-managers.md) | Proposed: sickness episodes and fit notes, return-to-work, review points, long-term absence, occupational health, work-related stress, and the line manager's action list and guidance (WPM-R179–R189) |
| [disability-and-adjustments.md](disability-and-adjustments.md) | Proposed: an adjustments passport, "working with me", adjustment reviews, absence rules that adjust, candidate adjustments, support schemes, disability equality measures from monitoring only (WPM-R190–R196) |
| [cross-app-bridges.md](cross-app-bridges.md) | Bridges to contact-relationship-management (agency and supplier link, hire handoff over events and webhooks, overlap check) and project-portfolio-management (capacity what-if, programme demand in, people-impact out, the pool link): references and aggregates, never records; the family contract fixed 2026-10-30 (WPM-R206–R213) |
| [mhra.md](mhra.md) | The MHRA as a named regulator; what its landing page supports (nothing about staff) and the questions left open until its guidance is read (WPM-R212, WPM-D137) |
| [succession-deputies-and-acting-up.md](succession-deputies-and-acting-up.md) | Proposed: succession on positions with evidence beside readiness, deputies with scoped authority, and acting up with its pay, limits and fairness (WPM-R197–R205) |
| [positions.md](positions.md) | Proposed: positions as budgeted seats, vacancy and over-establishment, and the current-versus-target organization (WPM-R152–R153) |
| [workforce-planning-and-scenarios.md](workforce-planning-and-scenarios.md) | Proposed 2026-11-20 from customer feedback, part built: configurable pay scales and a grade per post (Agenda for Change as the worked example), combined analysis with suppression, organizational units and services, allocation signals, versioned scenarios with levers and impact, finance export, forecast accuracy, and per-person allocation (WPM-R254–R266, WPM-R275, WPM-D207–D213) |
| [leadership-continuity-and-reorganization.md](leadership-continuity-and-reorganization.md) | Proposed 2026-11-24: the state and holder history of a position, vacancy age, cover with a whole length, requisition approval steps, a reorganization clock, answered pulse themes, authority beside accountability, a minimum offer for managers, and a directory of routes for raising a concern (WPM-R288–R298, WPM-D231–D237) |
| [supplier-assurance.md](supplier-assurance.md) | Proposed 2026-11-20, part built: hosting and supporting WPM for a health buyer (NHS Wales as the worked example): support access granted by the buyer, a deployment pinned to one buyer, MFA required, column encryption, an anchored audit chain, declared residency, whole-organization export and a destruction record, one deployment per database; the shared responsibility matrix (WPM-R267–R274, WPM-R277, WPM-D214–D220) |
| [github-pages-site.md](github-pages-site.md) | Published at <https://workforce-planning-management.github.io/>: the static website (landing pages, a tutorial, comparisons, the documents) in `workforce-planning-management.github.io/`, exported with `git subtree` as [monorepo-github-pages](monorepo-github-pages/index.md) describes (WPM-R217, WPM-D150) |
| [mobile-apps.md](mobile-apps.md) | Proposed 2026-11-23: native iPhone (Swift, SwiftUI, Lily for Swift) and Android (Kotlin, Jetpack Compose, Lily for Kotlin) apps over the one API; sign-in through the system browser with PKCE, the token in the platform's secure store, my time off, request and cancel leave; a pure core first; nothing personal kept on the phone; phones and tablets, managed and personal devices record text never copyable (WPM-R280–R286, WPM-D224–D229) |
| [statutory-pay-protections.md](statutory-pay-protections.md) | Proposed: minimum wage, overtime, workers' compensation and unemployment insurance: what was researched (with its confidence), what WPM holds, and the advice (WPM-R218–R223, WPM-D154–D162); first-pass research for the US, GB, Germany, Spain, France, Sweden, Denmark, Japan, South Korea, China and India |
| [injury-and-separation-duties.md](injury-and-separation-duties.md) | What an employer must report when someone is hurt and hand over when someone leaves, in the eleven jurisdictions, with sources (WPM-T412) |
| [individual-goals.md](individual-goals.md) | Individual goals with measures and check-ins, tied to the PADR and performance reviews; a signed review keeps a snapshot; no score; team and company OKRs referenced, never held (WPM-R224–R226, WPM-D163–D166) |
| [post-quantum-cryptography](post-quantum-cryptography/index.md) | General guidance: rules and dates, standards, an inventory, an order of work and what each language has |
| [post-quantum-cryptography-in-wpm.md](post-quantum-cryptography-in-wpm.md) | The hybrid key exchange on the service's own connections, the [cryptography inventory](governance/cryptography-inventory.md), what is still classical and what a deployer must do (WPM-R312–R314, WPM-D251–D254) |
| [containerization-with-podman/index.md](containerization-with-podman/index.md) | General guidance: rootless Podman, `Containerfile`, OCI images, minimal runtimes, privilege limits, independent signing, and independence testing |
| [containerization-in-wpm.md](containerization-in-wpm.md) | How WPM applies rootless Podman containerization: `FROM scratch` MUSL API image, hardened UI/compose, secret mounts, `HIGH`/`CRITICAL`/KEV scan gate, independent Ed25519 signing, `zot`, and the [supply-chain inventory](governance/container-supply-chain-inventory.md) (WPM-R330–R334, WPM-D278–D281) |
| [worldwide.md](worldwide.md) | The target is worldwide, not US or UK: jurisdiction is data, standards adopted as profiles, locales equal (WPM-R214, WPM-D143) |
| [regulatory.md](regulatory.md)                     | Demo status; UK GDPR / employment-records posture; subject rights (WPM-R30)               |
| [roadmap.md](roadmap.md)                           | Beyond the v1 queue                                                                       |
| [glossary.md](glossary.md)                         | ATS, FTE, LMS, requisition, accrual, …                                                    |
| [licenses/index.md](licenses/index.md)             | The licence options and the SPDX expression                                               |

## Specification-driven delivery (SDD)

Three lock-step files drive delivery:

- [requirements.md](requirements.md) — numbered requirements (`WPM-R*`)
  with user stories and acceptance criteria.
- [design.md](design.md) — numbered design decisions (`WPM-D*`).
- [tasks.md](tasks.md) — **the live delivery checklist** (`WPM-T*`),
  phased; every task traces to design and requirement ids.

A change starts in `requirements.md`, is shaped in `design.md`, is
queued in `tasks.md`, and only then lands as code in a subproject.
**No code lands without the spec describing it.**

**Current status (updated 2026-11-30):** live task, controller, migration, OpenAPI,
test, and locale counts (25 UI locales; 53 brief locales under `locales/`) are generated
from the repository into [implementation-status.md](implementation-status.md) by
`scripts/status.py`. See [tasks.md](tasks.md) for active and proposed work and
[testing.md](testing.md) for suite structure.

The load-bearing design thread (decisions WPM-D17–D25, extended by
WPM-D29–D36): **what must
not be stored gets no column** (no health cohort, no symptom, no
diagnosis, no pulse author), **what must not be disclosed gets no
endpoint** (no rater-level 360 content, no per-adjustment reporting),
and **every limit is stated in the payload rather than hidden**
(derivation strings, named exclusions, `null`-not-zero rates,
k-floors that withhold their counts). Since WPM-T69 the same thread
runs through the newer surfaces: an undeclared skill is *unknown*, not a
shortfall (WPM-D32); a cover or on-call day with nobody available says so
(WPM-D31); a training recommendation states what it rests on (WPM-D33);
announcement read receipts are counts, never names (WPM-D35).

## References

- Sibling consumer apps (the shape this follows):
  patient-flow,
  case-folder,
  project-portfolio-management
- Family contracts: cross-service-linking
  (the `employed_by` worker→organization edge is a registry v1 kind),
  authentication-sessions,
  authorization-attributes,
  security
- **Local-first CI/CD (proposed):** [local-ci-cd.md](local-ci-cd.md).
- **Organization scope on writes, subject access, concurrent writes, webhook endpoints:** [organization-scope-and-concurrent-writes.md](organization-scope-and-concurrent-writes.md) (WPM-R302–R305).
- **Lists that do not cut off or fan out:** [lists-that-do-not-truncate.md](lists-that-do-not-truncate.md) (WPM-R306).
- **Bounded waits, an approved release, no private identifiers (proposed):** [bounded-waits-and-release-approval.md](bounded-waits-and-release-approval.md) (WPM-R307–R309), from the 2026-12-02 addendum to [lessons/20261129/index.md](lessons/20261129/index.md).
- **Browser session and signing-key hardening (proposed):** [browser-session-and-key-hardening.md](browser-session-and-key-hardening.md) (WPM-R299–R301), from [lessons/20261129/index.md](lessons/20261129/index.md).
- **Leadership continuity, cover and reorganization (proposed):** [leadership-continuity-and-reorganization.md](leadership-continuity-and-reorganization.md) (WPM-R288–R298), from [lessons/20261124/index.md](lessons/20261124/index.md).
- **Lessons from a Rust rewrite (proposed):** [lessons/integration-hub-rewrite-it-in-rust/index.md](lessons/integration-hub-rewrite-it-in-rust/index.md).
- **Learning, upskilling and economic viability:** [learning-economics.md](learning-economics.md).
- **Help, learning to use WPM, and what is required of me:** [help-and-learning.md](help-and-learning.md).
- **Themes and contrast (light and dark must pass; any other theme is the reader's choice):** [themes-and-contrast.md](themes-and-contrast.md).
