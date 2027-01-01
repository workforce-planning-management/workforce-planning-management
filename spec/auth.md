# Authentication & authorization

The family stack unchanged
(authentication-sessions,
authorization-attributes):
cookie sessions + BFF for humans, offline PASETO v4.public for
services, blanket guard `WORKFORCE_PLANNING_MANAGEMENT_REQUIRE_AUTH` (default **on** since WPM-D52:
only an explicit `0`/`false`/`no`/`off` disables it, which is logged and
refused in the `production` environment, as is starting with no token key
source), shared ABAC engine.

## Personas as policy (not code)

One API; five typical policy personas expressed over `attrs`:

| Persona | Typical rules |
|---|---|
| **employee** | read own record/payslips/reviews (`resource.person = $sub` ownership template); write own leave requests |
| **manager** | read team records (salary masked), approve team leave, run team reviews — scoped by `resource.manager` / department |
| **hr** | full employee lifecycle in their remit (`resource.department`), reviews, succession |
| **payroll** | payroll runs + payslips + salary fields |
| **payroll compliance inspector** | external, e.g. a government labour or tax inspectorate (WPM-R316): `GET /api/payroll-compliance/runs` and `GET /api/payroll-compliance/runs/{pid}`, anonymous aggregates of finalised runs only; every other route `403`, no write; not privileged for need-to-know |
| **resource manager** | read and write people's allocations in the organization, not their own (WPM-R276); no salary, leave kind or other HR record; not privileged for need-to-know |

## Record-level attributes

Handlers derive per-record attrs for the second ABAC pass:
`resource.department`, `resource.person` (the employee's person URN,
enabling `$sub`-style self rules), `resource.status`. The `mask`
obligation redacts **salary, payslip amounts, and review content**
while leaving employment facts visible — the corridor-screen posture
applied to HR.

## Sensitivity map

| Data | Tier |
|---|---|
| salary / payslips / benchmarks-vs-salary | highest — payroll persona + self |
| review content, succession, background-check outcomes | high — HR + involved parties |
| leave kinds (esp. sick/parental) | high — self + manager + HR |
| employment facts (title, department, dates) | medium |
| requisitions, shift plans | low |
| an expense claim (where someone has been and what they spent) | high — the claimant, their manager and HR see it; others get a 404; **the claimant never decides their own claim, even as HR**; no amount or text in the audit entry or notification (WPM-D42) |
| a worker's pay band and step (is a salary) | high — the person + HR only; the audit entry and the reminder name no band, step or amount (WPM-D41) |
| a worker's job level (seniority; tracks pay) | high — the person + HR only; the audit entry names no level (WPM-D40) |
| emergency contacts (third-party personal data) | high — the person + HR only; a manager cannot read them |
| a worker's own contact details, and finding a worker by telephone number | high — the person, HR and payroll read them; only HR of the organization searches by number (`GET /api/contact-details/search`, outside its organizations a 404); the answer names the workers and which number matched, never a number; each worker found is audited (WPM-D152) |
| skill aspirations | private unless shared (`manager` / `everyone`); never in workforce roll-ups |
| directory, backups, on-call, announcements (live) | low — anyone who can read the organization; the directory shows *away*, never why |
| scheduled / expired announcements; posting, editing | `hr_admin` / `org_admin` of that organization (when auth is on) |
| announcement read receipts | the reader's own; editors see a count only |
| joiner / leaver records, handover | HR and whoever may write the worker's record; scoped to organizations the caller can read |
| pay gap report (WPM-R144) | highest — callers who may read salaries unmasked (payroll, administrators; **HR, who reads them masked, is refused**), in the organization's scope; aggregates with the floor, no worker named, every read and export audited ([pay-transparency.md](pay-transparency.md)) |
| human capital report (WPM-R147) | high — HR, payroll, service and administrator callers, in the organization's scope; aggregates with the floor, no worker named, every read audited with the date only ([human-capital-reporting.md](human-capital-reporting.md)) |
| joint pay assessment signal and records (WPM-R146) | highest for the signal (the same unmasked salary read as the report; HR is refused); the records are read by privileged callers and written by those the policy lets write; the audit holds the dates and whether, never the words or a figure |
| pay categories (WPM-R144) | medium — read by privileged callers; written by those the policy lets write; no personal data |
| a pay information request (WPM-R145) | high — the worker (their own, by `/api/me`) and privileged callers (who asked, when due: no figure); the answer is worked out only for a caller who may read salaries unmasked and recorded only by one who may write; the audit entry names no figure |
| the AI and scoring register (WPM-R148) | medium — read by any signed-in caller (it is a notice of how people are scored); written by HR and administrators |
| MCP tools (WPM-R149), webhook subscriptions (WPM-R151), SCIM (WPM-R150, proposed) | high — administrators only; a secret is held by reference and never read back |
| positions (WPM-R152) | medium — HR and planners; the holder link is HR only, a manager sees counts |
| position holder history (WPM-R290) | high — one post at a time (`/api/positions/{pid}/holders`), privileged callers only; the vacancy age report (WPM-R288) names no one and withholds a small cost centre from other members of the organization |
| pay position analysis (WPM-R154) | highest — roles that may read salaries; groups under the floor withheld |
| equipment issues (WPM-R155) | low — HR writes and lists assets, the worker sees their own issues; a manager sees how many of their team hold equipment, from the floor, never which (WPM-R160) |
| policy acknowledgements (WPM-R156) | medium — the worker's own; a manager sees counts; HR sees names (audited) |
| credential issuances, skill mappings (WPM-R157–R158) | low — the worker's own issuances; HR or an administrator may revoke; the issuer key and the revocation list are public by design (WPM-D109); mappings are reference data, read by any signed-in caller, written by HR |
| assignments, categories, coding, cost centres (WPM-R161–R165) | medium — employment facts; vocabularies and coding rules are reference data; cost per cost centre only to callers who may read salaries |
| the person-centric record (WPM-R167) | high — the person sees all; a privileged caller sees rows in organizations they can read and, for others, only the service total and that another employment exists (WPM-D113) |
| date of birth (WPM-R169) | high — the person, HR and payroll; never a manager; never read by scoring (WPM-D114) |
| statutory and mandatory learning, qualifications (WPM-R170–R171) | medium — the person, their managers by name, HR; roll-ups with the floor |
| a course request (WPM-R236) | the person and a manager above them; a manager decides, and nobody decides their own |
| a separation record (WPM-R222) | high — HR, the service and an administrator of the organization; **never a line manager or payroll**, because the reason affects eligibility; each read audited with the pid |
| an injury or illness record (WPM-R221, WPM-D179) | high — HR, the service and an administrator of the organization; **never a line manager or payroll**; holds no description, no injury and no disease; each list read audited with a count; counts by class at or above the floor to HR and payroll |
| why someone left: a movement's reason and notes (WPM-D178) | high — HR, the service and an administrator, on `GET /api/movements/{pid}` only, audited as `movement_why_read`; **no list carries them**; a manager or a colleague with a seat sees the dates and the checklist; a person reads their own in the subject-access export |
| PADR content (WPM-R172) | high — the person, the reviewer and managers in the chain; **HR reads the roll-up's counts and no content**, payroll nothing; each read audited with the pid (WPM-D176) |
| a formal-process flag (WPM-R173) | high — HR only; yes or no and a date, never what (WPM-D120) |
| individual goals, measures, check-ins and their review outcomes (WPM-R224 to WPM-R226) | high — the person, a manager in their chain and HR with a seat; not payroll; each read audited with the goal's pid and no content; HR reads and does not agree |
| a plan's cost of hours and viability, and train or hire (WPM-R228 to WPM-R230) | high — worked from pay, so they follow the salary mask: the plan's worker, HR masked, an unmasked privileged reader; never a line manager; an unmasked read of someone else's records `salary_read` |
| payroll details, deductions, pension membership, student loan plans, payslip queries (WPM-R174–R178) | highest — payroll, HR and the person; no bank details or NI number exist (WPM-D115) |
| certificates, return-to-work, review points, keeping in touch, phased return (WPM-R179–R182) | high — the person, their managers up the chain, HR; never a reason |
| occupational health referrals (WPM-R183) | high — the person, the manager who referred, HR; the OH steps need the `occupational_health` attribute; advice is not stored |
| stress risk assessments (WPM-R184) | high, content-tier — the person, their managers up the chain, HR; reads audited |
| the manager's action list (WPM-R186) | the manager's own direct reports by name, what is due never why; HR sees counts per manager with the floor |
| adjustments passport, "working with me" (WPM-R190–R191) | highest for the passport — the person, and only those they share it with, entry by entry (WPM-D126); the profile at the visibility the person sets |
| candidate adjustments (WPM-R194) | high — the arranging recruiter and HR; **never a scorer** |
| jurisdiction profiles (WPM-D144) | low — no personal data; read and written by HR of the organization (`GET /api/jurisdiction-profiles`, `POST /api/jurisdictions`, `POST /api/jurisdiction-parameters`); a worker's `work_jurisdiction` is set by HR only, not by the person (WPM-T380); the organization's home jurisdiction (`PUT /api/home-jurisdiction`) is set by HR of the organization only (WPM-D153); what a profile resolves to, with its code and source, is shown to any caller in scope of the organization by `GET /api/statutory-defaults?organization=` (configuration, no personal data; WPM-T384) |
| the count of in-place adjustments in a change's impact (WPM-R192) | HR only, from the floor, no name, no words (WPM-D127) |
| succession plans and evidence (WPM-R197–R199) | high — HR, as now; the successor reads their own entry (role, readiness, emergency cover, dates, linked development) through `/api/me/succession` and their export, and is notified of it, never the rank, other candidates or the incumbent's risk (WPM-D129); slate equality aggregate with the floor |
| deputyships (WPM-R201) | low — anyone who can see the position's holder; a deputy's decisions are scoped (WPM-R202) and never reach confidences or pay (WPM-D130); deciding flexible working is the ABAC operation `flexible_working:decide`, permitted to a deputy only when `resource.deputy_may_decide_flexible_working` is `true`, which the holder sets, or HR on the holder's behalf while the holder is unavailable, lapsing on their return (default `null`, denied; WPM-D133) |
| per-person allocations (WPM-R275, WPM-D211; built WPM-T598) | high — named to the person (their own, through `/api/workers/{pid}/allocations`), their line managers, HR and resource managers (WPM-R276); a source's owner is never established, because WPM records no owner of a programme. Written by HR and by a resource manager holding the **token role** `wpm-resource-manager` (a membership role alone reads, and the policy refuses its writes), never by a resource manager for themselves. Payroll is not a reader. Everyone else sees counts with the floor (10) in the summary, and in planned-versus-actual (R260). Every read of another person's allocations is audited. No utilization rate exists to read |
| acting assignments (WPM-R203–R205) | medium — as assignments; the pay treatment is salary-tier; fairness counts with the floor |

Every read of a highest/high-tier record that names a person is **audited** when someone else reads it (see
[audit.md](audit.md); the actions that exist are listed in [processor-inputs.md](governance/processor-inputs.md)). A row above
that names a feature not yet built has no read to audit; the audit is part of building it.

## Need-to-know on reads (WPM-R114, WPM-D71)

The policy engine decides by *action*, and the reference policy lets every signed-in caller read (masking
only money). So a caller holding no attributes could read a colleague's sick-leave request with its
reason, their time-entry notes, every applicant's e-mail address and the audit trail. A guard now sits inside
the sign-in guard and decides each `GET` under `/api` from a table in code
([`rules/access.rs`](../workforce-planning-management-service-with-rust/crates/workforce-planning-management-domain/src/access.rs)):

| Audience | Who may read |
| --- | --- |
| **Open** | Any signed-in caller: reference data and aggregates (pay scales, job levels, role profiles, the directory, capacity views, workforce plans, …) |
| **Controller decides** | The controller loads the record and applies its own rule (expense claims, appraisals, emergency contacts, pay position, subject access, …) |
| **Privileged** | HR, payroll, service and administrator callers only: applicants, requisitions, payroll runs, the audit trail and event feed, succession and pipelines, the retention report, the mentorship overview (which names people; then narrowed to the caller's organizations, WPM-D292), … |
| **Worker, in scope** | The worker, their line managers, privileged callers, and anyone in an organization the worker is in (reports, cover, on-call, groups, the worker's employment record) |
| **Worker, with managers** | The worker, their line managers **up the chain**, and privileged callers (leave, time, skills, training, development plans, reviews, onboarding, …) |
| **Worker, self only** | The worker and privileged callers; not the manager (adjustment requests, benefit enrolments, payslips, wellbeing prompts, notifications, assessment profile, mobility interests, ergonomic assessments, contractor details) |

**Organization scope on payroll runs (WPM-R13, WPM-R302, WPM-D242, WPM-T666):** callers holding a deployment-wide attribute (`hr`, `payroll`,
`svc`, or `access=admin`, checked by `has_privileged_attrs`) list, read, check, and act on payroll runs across organizations (subject to ABAC actions
and payslip masking: a masked payslip says `withheld` and its amounts and lines are `null`, never `0`, WPM-D260). Callers authorized by organization membership alone (`payroll_admin` or `hr_admin` in their organization or a confederation
parent) see only those organizations in `GET /api/payroll-runs` and get `404` on any out-of-scope run read, check, create, or transition.
The privileged exception list follows the same run scope (WPM-R329). Worker
self-service payslips (`/api/me/payslips`, `/api/workers/{pid}/payslips`) remain unchanged.

**Privileged** means an attribute (`hr`, `payroll` or `svc` is `true`, or `access` is `admin`) **or** an
`hr_admin` / `payroll_admin` membership: in the worker's organization (or one that contains it) for a route
about a worker; in any organization for a route that is not about one, which the role opens and the
organizations it is held in then bound ([WPM-D312](organization-scope-and-concurrent-writes.md)). A
test fails when a `GET` route is added without a classification, and when a table entry matches no route.

**The guard reads an id as the handler does.** The worker's or review's id in the address is percent-decoded before it is looked
up, so every way of writing it gets the same answer. A segment that is not an id names nothing: `404`.

Writes are unchanged: they need `hr`, `svc` or `admin` at the policy. The guard is a no-op while sign-in is
off, which production refuses. **Limits:** the line-manager rule follows `manager_pid`, so it is only as good as
that data; the guard does not mask fields inside an allowed response (a manager reading `leave-requests` sees
the kind of leave; sick leave no longer carries a reason, WPM-T190); and it covers reads only.

## Self-service writes under `/api/me` (WPM-R130, WPM-D76)

The policy lets only HR, service and administrator callers write, and it cannot say "a worker may change *their own*
record" because it sees an action and not the record. So a short list, `rules::self_service::WRITES`, names the
routes under `/api/me` that skip the policy's action check (the caller must still hold a valid token), and each
handler resolves the person from that token alone: there is no worker id in the path to change. Today the list is
`PUT` and `DELETE /api/me/contact-details`, `POST`, `PUT`, `DELETE` on `/api/me/emergency-contacts`, `POST /api/me/leave-requests` with its `…/{pid}/cancel`, `POST /api/me/resignation` with its `…/withdraw`, `POST /api/me/pay-information-requests` (WPM-R145), what a person keeps about their own work (WPM-R318: skills, current and past framework roles, skill history, aspirations, backups, group membership, qualifications, their own rota swaps, pulse, 360 and wellbeing answers, adjustment requests, mobility interests, announcements read and their own expense claims), and `POST /api/me/flexible-working` with its `…/withdraw`, `…/respond` and `…/appeal`. Deciding a flexible working request is an ordinary write: under the reference policy only HR can; a deployer gives line managers the power to decide with a policy rule, and the service then limits them to their own reports. A worker still cannot approve their own leave. A unit test
scans the `/api/me` controller so a write route not on the list, or a list entry with no route, fails the build.
A second short list, `rules::self_service::ATTRIBUTE_WRITES`, names routes whose write passes the policy's action check for
a token carrying a stated attribute, where the policy cannot name the role; today only `PUT` and `DELETE
/api/workers/{pid}/health-requirements/{req_pid}` for `occupational_health=true`. The handler checks the attribute again,
so HR, the service and an administrator cannot record a health status (WPM-D75).

### Nobody sets their own pay or employment status (WPM-D315)

A caller who may write worker records is still refused (`403`) a change of salary or salary currency on a record that is
their own (`person_ref` is `person:{sub}`), and any change of its employment status. Someone else with the same power makes
the change. Figures already on record, sent back with another change, are no change. The check is the service's, since
the policy cannot name the record's person. **Tests:** `tests/enforcement/self_decision.rs`.

**Decision (2026-12-31).** Refuse, as for one's own time entry, leave, adjustment and expense claim: it is the usual
separation of duties. An organization with only one person who may write pay has the service account or another
administrator make their change. The owner may change this, for example to allow it with a second approver.

Everything else a plain worker tries to write is still `403`. A person with several worker records gets the earliest
one still employed, or the one of their own that `?worker={pid}` names (WPM-D269).

## Token age and revocation (WPM-R72, WPM-T200)

WPM verifies a bearer token **statelessly**: the signature, the issuer, the audience, the expiry, and (from WPM-T200) the lifetime.
It keeps no list of revoked tokens and does not call the identity provider on a request. So **a stolen token works until it
expires**, and the only controls are how long tokens live and the keys that sign them.

**What WPM checks.** `exp - iat` must not exceed `WORKFORCE_PLANNING_MANAGEMENT_MAX_TOKEN_LIFETIME_SECONDS` (default `86400`, 24 hours; `0` or `off` removes the
limit). A longer token, or one with no `iat`, is `401` with a reason that names neither the limit nor the token. Both token backends do
this, after the signature and expiry checks. The default admits what the usual providers issue (Keycloak minutes, Entra about an hour)
and refuses one meant to live for days. **Set it to what your provider actually issues**, plus a margin.

**What the identity provider must do.**

- **Issue short-lived access tokens** (an hour at most; minutes is better) and renew them with a refresh token, which the provider can
  revoke. A short token is WPM's only revocation.
- **Put `iat` and `exp` in every token.** A token without `iat` is refused.
- **Revoke at the source**: disabling a user or ending a session at the provider stops renewal, so the longest an ended session works
  here is one token lifetime. If that is too long for your risk, shorten the lifetime; do not expect WPM to be told.
- **Rotate signing keys** and publish the old key's removal. WPM reloads the key set while running (`WORKFORCE_PLANNING_MANAGEMENT_PASETO_KEYS_URL`,
  `WORKFORCE_PLANNING_MANAGEMENT_KEYCLOAK_JWKS_URL`); taking a key out of the set refuses every token it signed, which is the emergency revocation for a leaked
  signing key or a mass compromise.
- **Keep audience and issuer exact** (`WORKFORCE_PLANNING_MANAGEMENT_TOKEN_AUDIENCE`, `WORKFORCE_PLANNING_MANAGEMENT_TOKEN_ISSUER`), so a token for another application is refused.

**The UI keeps the token it exchanged (WPM-T264).** The proxy exchanges a session for a token once and reuses it for every call
until 30 seconds before its `exp`, in server memory only, with at most 1,000 sessions remembered. Sign-out forgets it at once, and
so does a `401` from the API. It does not shorten the bound above, since the API checks every token itself; it means a session ended
at the authentication service keeps working here for up to one token lifetime, as it already could with a token in hand.

**The session's CSRF value.** The authentication service gives each session a second value (`__Host-mxi_csrf`) and wants it
back in `X-CSRF-Token` on every call made with the session cookie. The UI keeps it in an httpOnly cookie on its own address
(`mxi_csrf` on plain http on a developer's machine), sends it on each token exchange, the one before sign-out included, so
sign-out ends the session at the authentication service, and clears it with the session cookie.

**Not done.** No revocation list or introspection call (they would make the provider a dependency of every request); no check of the
`sid` against the provider; no refresh handling (that belongs to the UI's session, not the API).

## The UI's session exchange (WPM-T880, 2026-12-31)

The authentication service issues two values at sign-in: the session id (`__Host-mxi_session`) and the session's CSRF token
(`__Host-mxi_csrf`), and it answers `403` to a session exchange that does not send the token back in `x-csrf-token`.

- Both verify routes (`/verify` and `/verify/sso`) keep both values, each in an **httpOnly** cookie on the UI's own origin: the
  browser's scripts never send the token, so they cannot read it. On plain `http` on a developer's own computer the cookies are
  `mxi_session` and `mxi_csrf`, as for the session alone (WPM-T688).
- The hook reads both into `locals`; the proxy's exchange and sign-out send the token. Sign-out clears both cookies. A new
  session that comes without a token drops the one kept from an earlier session.
- A session kept by an earlier build has no token cookie. It has to be opened again.

`tests/unit/auth-csrf.test.ts` runs sign-in, a proxied call and sign-out against a stand-in that refuses an exchange without the
token. **Not verified:** against the running authentication service.

## Native mobile clients (proposed 2026-11-23, WPM-D224)

The iPhone and Android apps ([mobile-apps.md](mobile-apps.md)) are **public clients** (RFC 8252): they sign in through the system
browser with an authorization code and PKCE, keep the PASETO in the platform's secure store and send it as `Authorization: Bearer`.
The service verifies it exactly as above and decides with the same policy and the `/api/me` allow-list; nothing in the service
changes and no audience is added. A `401` signs the app out. **Not verified:** that the sibling authentication service offers that
flow; its endpoint paths are the apps' configuration.

## Single-use link tokens (WPM-T348)

A link in a message that lets one person do one thing once (confirm an address, answer a request) carries a **token** that works exactly once.

- **The token is 32 random bytes, shown once, in the link.** Only its SHA-256 hash is stored (`link_tokens.token_hash`); there is no column that could hold the
  token, so a copy of the table holds nothing that works as a link. The token is never written to the audit trail, a log or a response after it is issued.
- **A token has a purpose, an expiry and a use.** A link made for one purpose cannot be used for another (and a wrong-purpose attempt does not use it up); it lives
  1 minute to 7 calendar days; and consuming it is one atomic `UPDATE ... WHERE` that checks hash, purpose, expiry and unused together, so two people presenting the same link at
  once cannot both succeed. A trigger refuses any later change to `used_at`.
- **A refusal says nothing.** An unknown, malformed, used, expired or wrong-purpose token returns the same answer to the caller. The reason is in the audit trail
  (`link_token_refused`, with `reason`), so an operator can tell a stale link from a guess.
- **Consumers.** None yet: this is the primitive. A feature that sends a link calls `models::link_tokens::issue` and `consume`; it chooses the purpose and the life.
- **Not done:** rate limiting of consume attempts; purging on a schedule (`purge_expired` exists but nothing calls it); the token in a URL fragment or POST body versus a
  query string is the consumer's choice, and a query string can reach a log.

## Activation runbook (WPM-G1)

Before WPM-D52 the shipped default was wide open (the family posture).
Enforcement is now **on by default**, so activation is giving the service
what it enforces *with*, not flipping a flag:

1. **Mount a policy.** Start from the shipped reference,
   [`config/abac-policy.reference.json`](../workforce-planning-management-service-with-rust/config/abac-policy.reference.json)
   — svc/admin do everything, `payroll=true` reads unmasked,
   `hr=true` writes and reads **masked** (salary stays payroll+self),
   `resource.person = $sub` reads the own record unmasked, and every
   other authenticated caller gets the masked-read fallback. Point
   `WORKFORCE_PLANNING_MANAGEMENT_ABAC_POLICY_FILE` at your copy (it hot-reloads on change) or
   inline it via `WORKFORCE_PLANNING_MANAGEMENT_ABAC_POLICY`.
2. **Point at the keys.** `WORKFORCE_PLANNING_MANAGEMENT_PASETO_KEYS_URL` (boot-fetched +
   refreshed) or `WORKFORCE_PLANNING_MANAGEMENT_PASETO_KEYS`; set `WORKFORCE_PLANNING_MANAGEMENT_TOKEN_ISSUER` /
   `WORKFORCE_PLANNING_MANAGEMENT_TOKEN_AUDIENCE` if they differ from the defaults.
3. **Leave the flag alone.** Enforcement is on by default; the flag
   `WORKFORCE_PLANNING_MANAGEMENT_REQUIRE_AUTH` is read once at boot (restart to change). Do not set it
   to `0` outside local development: the service logs a warning every ten
   minutes while it is off, `GET /_posture` reports `auth_enforced: false`, and
   `APP_ENV=production` refuses to start.
4. **Verify.** `cargo test --test enforcement -- --ignored` runs the
   persona matrix against the reference policy shape: public paths
   open; 401 without a token; masked vs self vs payroll reads;
   destructive ops (`delete`, `/erase`, `/sweep`) admin-only; the
   subject-access export masked for HR alone (WPM-R303) and refused to payroll alone; 360 report
   comments withheld from masked callers.

Known engine limits a deployment must plan around (stated, not
hidden): the blanket guard evaluates without record attributes, so a
rule cannot say "a person may write their own record". Employees need
no such rule: what they may do for themselves has routes under `/api/me`
(above). **Do not give staff `access=write` for this.** The reference
policy does not read it, and a policy that does lets them write their
colleagues' records too. Department-scoped manager rules are written
per department (`{"manager": ["true"],
"resource.department": ["engineering"]}`) because subject-vs-resource
attribute equality has no template.

## Keycloak as the identity provider (WPM-G2)

By default WPM never talks to an identity provider itself — it
verifies PASETO tokens (`WORKFORCE_PLANNING_MANAGEMENT_PASETO_KEYS_URL`/`WORKFORCE_PLANNING_MANAGEMENT_PASETO_KEYS` above,
the `paseto` Cargo feature, on by default) minted by the sibling
**authentication service**
(authentication-sessions),
and every front-end (this one included) reaches that service only
through its own BFF server, per `AGENTS.md` §3 — no OIDC/Keycloak
library in this repo or the Rust service. Pointing that authentication
service at Keycloak as its upstream IdP is entirely its own
configuration; this section exists so a deployment doesn't have to
rediscover the claim mapping from scratch.

A second, independent integration point exists for a deployment that
wants this service to skip the sibling authentication service
entirely and verify a Keycloak-issued JWT itself: the `keycloak` Cargo
feature (mutually exclusive with `paseto` — see
`workforce-planning-management-service-with-rust/Cargo.toml`'s
`[features]` table and `src/auth/keycloak.rs`'s module docs for its
own `WORKFORCE_PLANNING_MANAGEMENT_KEYCLOAK_*` environment). It uses the *same* claim-mapping
table below, so a deployment can switch which component talks to
Keycloak without re-deriving the realm-mapper configuration.

1. **Register a confidential client** in the Keycloak realm for the
   authentication service (not per front-end — WPM's front-ends only
   ever redirect to the authentication service's own
   `/api/auth/sso/start`, never to Keycloak directly). Redirect URI is
   the authentication service's own callback, not any WPM app's.
2. **Configure the authentication service's upstream IdP** via its own
   `AUTH_OIDC_*` environment:
   - `AUTH_OIDC_ISSUER_URL` — the realm issuer, e.g.
     `https://keycloak.example/realms/wpm`.
   - `AUTH_OIDC_CLIENT_ID` / `AUTH_OIDC_CLIENT_SECRET` — the
     confidential client from step 1.
   - `AUTH_OIDC_SCOPES` — `openid email profile`, plus whatever scope
     carries the realm/client roles and group path used below (Keycloak
     ships these on `email profile` by default; a custom scope is only
     needed for the organization mapper).
3. **Map Keycloak claims to the `attrs` this policy already reads**
   (client scope → *Mapper Type* in Keycloak's admin console; every
   mapper below is a **User Realm Role**, **User Client Role**, **Group
   Membership**, or **User Attribute** mapper writing into a named
   token claim, which the authentication service then copies verbatim
   into the PASETO's `attrs` map — it does not invent new attribute
   names, only relays Keycloak's):

   | WPM `attrs` key | Keycloak source | Mapper shape |
   |---|---|---|
   | `hr` | realm role `wpm-hr` | role present ⇒ `attrs.hr = ["true"]` |
   | `payroll` | realm role `wpm-payroll` | role present ⇒ `attrs.payroll = ["true"]` |
   | `resource_manager` | realm role `wpm-resource-manager` | role present ⇒ `attrs.resource_manager = ["true"]` (WPM-R276); not an administrator and gets no `access` level; its allocation writes pass on the role itself |
   | `payroll_compliance_inspector` | realm role `wpm-payroll-compliance-inspector` | role present ⇒ `attrs.payroll_compliance_inspector = ["true"]` (WPM-R316); give it no other role: with `hr`, `payroll`, `svc` or `access=admin` beside it the token is that persona, not an inspector |
   | `svc` | realm role `wpm-svc` | role present ⇒ `attrs.svc = ["true"]` (granted only to a service-account client, never a human realm user) |
   | `access` | realm roles `wpm-admin`, `wpm-hr` | `wpm-admin` ⇒ `attrs.access = ["admin"]`; else `wpm-hr` ⇒ `attrs.access = ["write"]`; otherwise no `access` attribute. A person's own writes go through the self-service routes, which do not read it |
   | `department` | group path, e.g. `/org/engineering` | group membership ⇒ the path's leaf segment, `attrs.department = ["engineering"]` (one row per department group the user is in) |
   | `organization_ref` | a custom user/group attribute holding the org's URN (see [`memberships.rs`](../workforce-planning-management-service-with-rust/src/models/memberships.rs) for the multi-organization membership model this feeds) | attribute mapper ⇒ `attrs.organization_ref = ["organization:<uuid>", …]`, multi-valued for a person in several organizations |

   `resource.person = $sub` self-rules need no mapper: `$sub` is
   Keycloak's own `sub` claim, relayed as-is.
4. **Verify** the same way as the activation runbook above: mint a
   token for a Keycloak test user with each role/group combination and
   run `cargo test --test enforcement -- --ignored` against it, plus a
   manual round trip through `/signin` → *Sign in with SSO* → Keycloak
   login → back at `/`, confirming the front-end's dashboard shows the
   organizations and role the group/attribute mappers above should
   produce.

**Not yet wired**: today only this front-end links to
`/signin/sso`; every sibling front-end in the family still shows only
the magic-link form and needs the same link added (`../signin/sso`
redirect route + the button, both trivial per-app copies of this
app's `src/routes/signin/+page.svelte` and
`src/routes/signin/sso/+server.ts`) — tracked as a follow-up, not
attempted here since those repos aren't part of this change.

## WPM-D222 — OpenID Connect only; no SAML until a customer needs it (decided by the owner, 2026-11-21)

**Decision.** WPM signs people in through OpenID Connect only. It does not speak SAML, and no SAML work is planned. SAML is
added only when a customer needs it, and then as its own requirement, decision and task.

**Why.**

- Every identity provider WPM is set up and tested with serves OpenID Connect: Keycloak (above) and Microsoft Entra ID
  ([entra-sign-in](operations/entra-sign-in.md)). The supplier-assurance checklist accepts single sign-on through Entra,
  OpenID Connect or SAML, so OpenID Connect meets it ([supplier-assurance](supplier-assurance.md)).
- A second protocol is a second set of signature, clock and replay checks to get right and keep right, on the path that
  decides who is let in. Building it for no customer adds attack surface and maintenance and gains nothing.
- A customer whose own provider speaks only SAML can still be served without WPM code: Keycloak can broker a SAML identity
  provider and hand WPM an OpenID Connect sign-in. **This is Keycloak's documented feature and has not been tested with WPM.**

**What would reopen it.** A customer whose identity provider cannot issue OpenID Connect, and for whom brokering through
Keycloak is not acceptable. Then the work starts from a requirement that names that customer's need. This decision is not
amended quietly.

**What it does not change.** Multi-factor sign-in stays the identity provider's to enforce; WPM-R269 lets WPM
require proof of it in the token (built 2026-12-11 for the OIDC build, WPM-T579:
`WORKFORCE_PLANNING_MANAGEMENT_REQUIRE_AUTH_CONTEXT`, [supplier-assurance.md](supplier-assurance.md)). The tokens WPM accepts stay as they are (PASETO from the authentication service).

## WPM-D290 — The UI takes its BFF plumbing from `axa-sveltekit-bff` (recorded 2026-12-31; adopted 2026-12-30)

**Context.** The server half of the UI holds sessions, exchanges them for tokens and forwards requests. The same plumbing is
needed by the sibling applications' UIs, and each copy was maintained separately.

**Decision.** The UI depends on the published npm package `axa-sveltekit-bff`, pinned to an exact version (`0.1.0`). It uses it
for the authentication client and its time limits (`src/lib/server/auth.ts`), the session and CSRF cookie names and parsing
(`src/lib/server/session.ts`), the bounded read of a proxied request body, and the security header set. The proxy's origin,
path and body-type guards, the token cache and the plain-http cookie rule stay in this repository.

**Consequences.**

- The package runs on the server and handles the session and its tokens, so an update is reviewed like a change to this
  repository's own authentication code. It is never picked up by a version range.
- `0.1.0` was taken inside the minimum publish age, by an exception the owner approved on 2026-12-30
  (`pnpm-workspace.yaml`). The exception names that one version.
- What the application promises is pinned by this repository's own tests (sign-in, proxy, cookies, headers), not by the
  package's.
- The alternative, keeping the code here, is what to return to if the package's behaviour and this specification part.
