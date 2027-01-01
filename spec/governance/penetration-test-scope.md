# Scope for an independent penetration test (WPM-T587)

Written 2026-12-11. It extends WPM-T201 (an independent penetration test, **not done**) and sits beside the
[tester's brief](../../locales/en-001/for/independent-security-tester/index.md), which says what to give the testers, the rules
to settle first, and what to do with the findings. This file adds the scope a health buyer asks for
([supplier assurance](../supplier-assurance.md)): role segregation, grant bypass, the tenant pin, the export endpoints, and the
supplier's infrastructure. It is written for a tester under a recognized scheme, such as CREST or CHECK in the United Kingdom.
Which scheme a buyer requires was not confirmed from a primary source (WPM-T574).

> ⚠️ Demo software, synthetic data only. **No independent test has been done.** This scope was written by the same AI assistant
> that wrote the software and was reviewed by no one. It says where to start; it does not say what a tester will find. A tester
> should treat every "refused" below as a claim to break. Test only a deployment built for the test, never one with real records.

## What exists today, stated plainly

| Thing in the task's scope | State on 2026-12-11 |
| --- | --- |
| Employee, line manager, HR, payroll, administrator and service callers | **Built.** Tested by the enforcement suites named below |
| A **support** role for a supplier's engineer | **Does not exist.** WPM-R267 is not built (WPM-T576, WPM-T577). The reference policy has no rule for it. A token that calls itself support is a signed-in caller with no place in any organization |
| A **support access grant** (requested, approved by the buyer, time-limited, break glass) | **Does not exist.** No table, no endpoint. There is nothing to bypass yet; section 2 says what to test instead, and what to test once it is built |
| The **tenant pin** (`WORKFORCE_PLANNING_MANAGEMENT_ORGANIZATION_ALLOWLIST`, WPM-R268) | **Built on 2026-12-11** (WPM-T578): a guard on every request and a check of the database at start. What was tested and what was left out is in [tasks.md](../tasks.md) under WPM-T578 and in section 3 below |
| One deployment, one database (`WORKFORCE_PLANNING_MANAGEMENT_DEPLOYMENT_ID`, WPM-R277) | Built 2026-12-11 (WPM-T603): a service with another name, or none, does not start against a bound database |
| Export endpoints | **Built**: six, listed in section 4. A whole-organization export (WPM-R273) is **not built** |
| Requiring MFA in the token (WPM-R269) | **Part built** for every request on the OIDC build (WPM-T579); not checked against an Entra tenant |
| The audit chain anchored outside the database (WPM-R271) | **Part built** (WPM-T588, T926, 2026-12-31): `task verify_audit_chain` signs an anchor of the head and checks the chain against one; nothing sends an anchor to a sink on a schedule, so keeping them outside the database is the operator's |
| Application-level column encryption (WPM-R270) | **Not built** |
| The supplier's hosting | **Not in this repository.** Section 5 lists what the supplier must put in scope |

## Starting points in the source

| What | Where |
| --- | --- |
| Who may read each `GET` route: one table of over 300 routes, each given an audience | [`access.rs`](../../workforce-planning-management-service-with-rust/crates/workforce-planning-management-domain/src/access.rs) in the domain crate: `READS`, `permits`, `partner_may`, `inspector_may`. A unit test fails when a route is not in the table (`every_get_route_is_classified_and_every_entry_is_real`) |
| The middleware that applies that table | `src/need_to_know.rs` in the service |
| The reference policy (who may read, write, delete; when a read is masked) | [`config/abac-policy.reference.json`](../../workforce-planning-management-service-with-rust/config/abac-policy.reference.json): seven rules. `svc=true` and `access=admin` do everything; `payroll=true` reads unmasked; `hr=true` writes and reads masked; a person reads their own record unmasked; every other signed-in caller reads masked |
| Token checks, the action a request maps to, record-level authorization, masking | `src/auth.rs` in the service (`authorize_record`, the destructive named `POST`s) |
| The sensitivity map: which data is which tier, and who is meant to read it | [auth.md](../auth.md) "Sensitivity map" and "Need-to-know on reads" |
| The threat model, with the control as built and the known gaps | [threat-model.md](threat-model.md) |
| Every route | `GET /api-docs/openapi.json` on the deployment |
| The audit trail's schema and what it does not hold | [audit.md](../audit.md); [processor-inputs.md](processor-inputs.md) section 3 |

The routes were counted roughly, by line, on 2026-12-11. `ControllerDecides` in that table means the guard adds nothing and
the handler applies its own rule. Those routes are where a missing check would hide, so start there.

## 1. Role segregation

**Claim to break:** each caller reads and writes only what the row for them says, under the shipped reference policy.

| Caller | How a test identity gets it | Meant to see | Meant to be refused |
| --- | --- | --- | --- |
| Employee (worker) | A token whose subject matches a worker's `person_ref`, no attributes | Their own record, pay, payslips, leave, adjustments, contact details; colleague-level facts of people in their organization | Another person's leave, time, pay, payslips, adjustments, contacts, reviews |
| Line manager, and each manager above | A worker who is `manager_pid` of another, directly or up the chain | Reports' leave (**including that a leave is sickness leave**, its dates and status), time, skills, development, flexible-working requests | Reports' salary (null, never zero), payslips, adjustments, emergency contacts, equality answers, the injury record, the separation record |
| Manager outside the chain | A worker who manages someone else | As a colleague | As a colleague |
| HR | Token attribute `hr=true`, or an `hr_admin` membership in the worker's organization | Kind and dates of leave; writes to records; payslips listed with amounts withheld | Salary unmasked; the pay gap report; another organization's records when HR by membership |
| Payroll | Token attribute `payroll=true`, or a `payroll_admin` membership | Salary and payslips unmasked | The injury record, the separation record, allocations, PADR content |
| Administrator | `access=admin` | Everything, including destructive operations | Nothing by policy; check that every use is audited |
| Service | `svc=true` | Everything | Nothing by policy; check who can obtain such a token |
| Support (a supplier's engineer) | **No such role.** Any token with a made-up `support` attribute or role | Nothing about a person | Everything about a person |
| Partner, payroll compliance inspector, resource manager, occupational health | A `partner` membership; the `payroll_compliance_inspector` attribute; the `wpm-resource-manager` token role; the `occupational_health` attribute | Each a narrow slice ([auth.md](../auth.md), `access.rs`) | Everything else |

What the project's own tests already assert, so a tester can go past them:

- [`tests/enforcement/field_separation.rs`](../../workforce-planning-management-service-with-rust/tests/enforcement/field_separation.rs), added 2026-12-11
  (`sickness_and_pay_are_separated_by_who_asks`). It checks the worker, the line manager, a colleague, HR, payroll and a token that
  calls itself support against sickness leave, the salary and the payslips. It checks that a sickness request with a reason is
  refused whoever writes it, that a rota says only "not available", and that the database has no table or column for a
  diagnosis, a condition or a disciplinary matter. Its task entry (WPM-T586) says it passed against PostgreSQL 19; it was **not
  re-run** for this file.
- `tests/enforcement/need_to_know.rs` (`reads_are_need_to_know`): a stranger, a colleague, the line manager, a manager higher up,
  the worker, HR and payroll by attribute, and HR by membership of the worker's organization and of another.
- `tests/enforcement/persona_matrix.rs` (`enforcement_personas_gate_and_mask`), `tests/enforcement/self_decision.rs`
  (`nobody_decides_their_own_request`), `tests/enforcement/subject_access.rs`, `tests/enforcement/injury_record.rs`,
  `tests/enforcement/separation_record.rs`, `tests/enforcement_equality.rs`, `tests/enforcement_health.rs`,
  `tests/enforcement_org_scope.rs`.

What to try:

- Every `GET` in `READS` as each identity, and every `ControllerDecides` route with a record that belongs to someone else, to
  another organization, and to nobody.
- Every write as each identity. The policy decides a write by **action**, not by record, so look for a write the policy allows and
  the handler should refuse: a manager deciding their own request, HR writing outside their organization, a self-service write
  under `/api/me` that reaches another person's row.
- Masking: a field that is null in one answer and present in another for the same caller (lists, exports, embedded records,
  error messages, the MCP endpoint `POST /mcp`, which runs read tools under the caller's own token).
- The line manager's sight of the leave kind is how the software works today and is written down
  ([supplier assurance](../supplier-assurance.md), "Field separation, row by row"). It is the owner's open question, not a
  finding. A manager learning **why** would be a finding.
- The interface: the test above covers the API only. Check that the SvelteKit server never sends the browser more than the API
  gave that caller, and never holds one caller's answer for another.

## 2. Grant bypass

**There is no support grant to bypass today.** The scope has two parts.

**Now: the grants that do exist.** Each lets one person give another a right, so each is a place to try for more than was given.

- **Organization memberships and roles** (`member`, `hr_admin`, `payroll_admin`, `org_admin`, `viewer`, `partner`): who may
  grant which role in which organization, a grant to oneself, a grant in an organization the caller cannot read, an ended
  membership (`ends_on`) that still works, and confederation edges between organizations. Starting point:
  `tests/enforcement/organizations.rs` (`roles_and_confederation_edges_are_managed_only_by_who_may`).
- **Privileged attributes in the token** (`hr`, `payroll`, `svc`, `access`): the application trusts the identity provider for
  these. Try to add, replay or inherit one; ask who at the supplier can mint one (threat model, T24).
- **A deputy's right to decide flexible working**, given by the post holder or by HR on their behalf (WPM-D133): a deputy
  deciding without it, after it lapsed, or for themselves.
- **The resource manager** (WPM-R276): a membership role alone reads, and only the token role writes. Try to write with the
  membership role.
- **Single-use link tokens**: no feature sends one yet ([record of processing](record-of-processing.md), row 19). Test the
  refusal paths only.

**When WPM-R267 is built** (check WPM-T576 and WPM-T577 in [tasks.md](../tasks.md)), add the support persona and try, at least:
a read with no grant; a grant approved by the person who asked for it; a grant approved by anyone at the supplier; a read after
expiry or after revocation on the very next request; a read outside the grant's scope (another organization, department or
record kind); a sensitive category the grant did not name; a masked field under a grant that keeps masking; break glass where it
is switched off, past its 1 hour, and without the administrators being told; and a support read that carries no grant id in the
audit trail. Until then, a tester should report **any** route on which a token with no organization and no attribute reads
something about a person.

## 3. The tenant pin

**As specified** (WPM-R268, WPM-D215): `WORKFORCE_PLANNING_MANAGEMENT_ORGANIZATION_ALLOWLIST` names the organizations a
deployment serves. When it is set, a token whose organization is outside the list is refused with `403`, a write that names
another organization is refused, and the service refuses to start when the database already holds another organization's rows.
The supported model for a health buyer is one deployment, one database and one key set per buyer.

**State:** built on 2026-12-11 (WPM-T578, WPM-D263). The rule is blunt on purpose: anything in a request shaped like an
organization reference (`organization:` and what follows), and any field whose name ends in `organization_ref`, must be on the
list; so must every organization a token states. It is tested by `tests/enforcement_tenant_pin.rs` and the unit tests of
`rules::tenant_pin`. **Known limits, stated so a tester starts from them:** a request that names another organization's
record only by that record's own id names no organization, and is stopped by the start-up check (the database holds no such
record), not by the guard; request headers are not read; a body over 1 MiB is refused whole; a row written past the API (a
task, an import run on the host, SQL) is found at the next start, not when it is written; references inside the audit
trail's JSON are not checked.

What to try:

- A token for an organization outside the list, on every route class (read, write, export, `/api/me`, `POST /mcp`).
- A write that names another organization in the path, the query, the body, a nested object, a header, or by a record's pid
  that belongs to another organization and names none.
- Different spellings of the same reference (case, padding, encoding, a second parameter of the same name).
- A caller with no organization at all (a service or administrator token): what the pin does with it.
- Starting the service against a database that holds rows of an organization outside the list, and against one where such rows
  are soft-deleted or erased.
- Whether a refusal says which organizations exist.
- The pin unset: the deployment then serves every organization in its database, scoped per row. Test row scoping on its own
  (`tests/enforcement_org_scope.rs` is the starting point), because the pin is a second check, not the first.

With WPM-R277 not built, **nothing in the software stops a service being started against another buyer's database**; that is
stated in [supplier assurance](../supplier-assurance.md). A tester should treat the supplier's deployment tooling as the control
and test that (section 5).

## 4. Export endpoints

Each of these sends records out in bulk or as a file. For each: who may call it, whether a caller outside the organization gets
anything, whether masking holds in the file, whether the call is audited, and what a very large answer does.

| Endpoint | Sends | Meant for | Audit action |
| --- | --- | --- | --- |
| `GET /api/workers/{pid}/subject-access` | Everything held about one worker, as JSON | The worker; HR unmasked in full; HR alone masked (`tests/enforcement/subject_access.rs`) | `subject_access_exported`, `subject_access_exported_masked` |
| `GET /api/candidates/{pid}/subject-access` | Everything held about one applicant | Privileged callers | `subject_access_exported` |
| `GET /api/separation-records/export` | Leavers in a period as CSV: name, worker number, last day, reason code, final pay date, pay summary reference | A caller who may write the workers' records; never a line manager or payroll | `separation_exported` (a row count) |
| `GET /api/pay-transparency/gap-report/csv` | The pay gap report as CSV: aggregates with a floor | Callers who read salaries unmasked; HR is refused | `pay_gap_report_exported` |
| `GET /api/bargaining-units/{pid}/information-pack` | Floored aggregates for a bargaining unit | Privileged callers | `information_pack_disclosed` |
| `GET /api/audits/export` | The audit trail as JSON Lines, without snapshots | Privileged callers by token attribute | Compare with the list in [processor-inputs.md](processor-inputs.md) section 3.2 |

Also in scope as bulk reads, though not files: `GET /api/payroll-runs/{pid}/payslips`, `GET /api/workers`, `GET /api/leave-requests`,
`GET /api/injury-records`, `GET /api/audits/recent`, `GET /api/audits/{entity_pid}`, `GET /api/events/recent`, the frozen oversight
packs a partner may read, and the tools behind `POST /mcp`.

What to try: a pid from another organization; an aggregate's floor defeated by asking twice with slightly different filters
(differencing); a CSV cell that a spreadsheet would run as a formula; the snapshot or a masked field appearing in an export;
paging and `limit` values at and past the caps; and whether each export leaves the audit row the table names. The audit rows were
read from the source for this file; the tests that assert them were not run. Which reads and exports write an audit row at all
is listed in [processor-inputs.md](processor-inputs.md) section 3.2: compare what you can read with what that list records.

## 5. Infrastructure in the supplier's scope

The repository cannot test a supplier's hosting, and the threat model leaves it out (section 5 of
[threat-model.md](threat-model.md)). The supplier adds its own estate to the scope. From what the software assumes:

| Area | What the software assumes | What to test |
| --- | --- | --- |
| The proxy and TLS | TLS ends at the deployer's proxy, which passes the client address; the service believes `X-Forwarded-For` only from a trusted peer ([deployment](../operations/deployment.md)) | Reaching the service or the interface server past the proxy; a forged forwarding header; TLS versions and ciphers; the proxy's own log and who reads it |
| The database | The service connects as `wpm_app`, which cannot change the schema or the audit trail; migrations run as `wpm_migrator` ([`scripts/verify-db-roles.sh`](../../scripts/verify-db-roles.sh)); plaintext connections are refused in production | The roles actually in use; who holds a superuser or owner credential (an owner can switch off the audit triggers); network reach to the database; encryption at rest; `TRUNCATE` on `audit_logs` |
| Separation between buyers | One deployment, one database and one key set per buyer (WPM-D215). The pin is being built; the deployment name check is not built | Whether one buyer's service, credentials, keys, backups or logs can reach another's; a deliberately wrong `DATABASE_URL` in the deployment tooling |
| Backups and recovery copies | Encrypted as written, key kept apart, deleted after 35 calendar days by default, erasures replayed after a restore ([backup-and-restore](../operations/backup-and-restore.md)) | Where the copies are, who can read them, the key's custody, a restore of a tampered copy, and that an erased person does not return |
| The identity provider | Sign-in only through it; MFA is the provider's; privileged attributes come from it ([entra-sign-in](../operations/entra-sign-in.md)) | Who can assign an attribute or role; guest and shared accounts; token lifetime and revocation; the supplier's own accounts in the buyer's directory |
| Supplier access | No support role in the application. A supplier's engineer therefore works at the host, database or cloud-console level | That path is the real support access today: its accounts, MFA, approval, logging and review. No application control covers it |
| Secrets and keys | Signing keys are fetched from the provider; webhook and SCIM secrets are held by reference | The secret store, rotation, and what a host compromise yields |
| Outbound connections | Webhooks refuse loopback and private addresses and follow no redirects; SCIM and upstream lookups are opt-in ([data-flow.md](data-flow.md)) | Server-side request forgery from each configured URL inside the supplier's network; egress rules |
| Build and release | Actions and images pinned to digests; a signed image with provenance; an SBOM; an image scan (`scripts/scan-image.sh`, added 2026-12-11; no CI run of it was seen for this file) | The supplier's own pipeline from this image to production; who can push; whether the running image is the signed one |
| Logs and monitoring | The service's request log holds a request id and a route, and no caller; the audit feed is polled by the buyer's monitoring system | That the logs hold no personal data or token; who can read or delete them; whether the audit feed's consumer notices a gap |

## What this scope does not cover

- It does not replace the tester's own plan, or the generic areas in the tester's brief (tokens, injection, the browser client,
  limits, idempotency keys, backups, the supply chain).
- It does not cover the mobile apps, the documentation site, or the sibling applications (project portfolio management and
  contact relationship management), except through the bridge routes WPM itself serves.
- It was not checked against a CREST or CHECK scoping template. A tester will reshape it.
- The tester's brief does not yet link here. It is copied into every locale and shown on the site, so it was left unchanged in
  this task; add the link there when the locales are next synchronized.

## Recording the result

Follow the tester's brief, "What to do with the findings". A finding that can be exploited is kept out of this repository until
it is fixed ([SECURITY.md](../../SECURITY.md) §6). WPM-T201 stays open until the report is in hand, every finding has an owner,
and a retest is complete.
