# Threat model (WPM-T193, assessed 2026-10-11)

A starting threat model for a deployer's security team to adapt, not a security review. It lists what could go
wrong at each boundary, the control that answers it **as built**, and where there is a gap. Every control
named exists and was exercised in the session that wrote this; a control the author did not check is marked
**not assessed**. Written alongside [the readiness assessment](../readiness-assessment.md), whose verdict is
that the software is not yet ready for production use in a high-assurance organization ([the path to
production](../../locales/en-001/path-to-production/index.md) lists what remains).

> **Reporting rule (2026-11-30).** This model lists controls and the tests that keep them, with no severity scores. A newly found, exploitable gap is reported privately first and is not written here until it is fixed ([SECURITY.md](../../SECURITY.md) §6).

> ⚠️ **Demo software.** A deployer completes their own model for their environment, and has it tested by
> people who did not write the software (WPM-T201).

## 1. What is protected

| Asset | Why it matters | Where it is |
| --- | --- | --- |
| Employment and pay records | Personal data; pay is sensitive | PostgreSQL |
| Health-adjacent data: leave kinds, adjustments, ergonomics, wellbeing acknowledgements | Special-category data under UK and EU law when it reveals health | PostgreSQL |
| Applicants' details | Personal data of people who are not employees | PostgreSQL |
| The audit trail | Evidence of who did what; the basis of accountability | PostgreSQL, hash-chained |
| Token keys, database credentials, backup keys | Anyone holding them acts as the service or reads everything | The deployer's secret store; environment |
| Backups | A complete copy of everything | Off-host storage |
| The software supply chain | A change here reaches every deployment | Repository, CI, registry |

## 2. Actors

A signed-in employee; a line manager; HR; payroll; a resource manager (`resource_manager`); an occupational health clinician (`occupational_health`); an external partner (`partner`); a service peer or MCP agent; sibling applications (CRM, PPM); an administrator; an **insider with database access**; an **outsider on the network**; an applicant; the identity provider; a contributor or a compromised dependency; the operator of the host.

## 3. Trust boundaries

1. **Browser ↔ interface server ↔ API.** Callers present a bearer token the API verifies; the interface adds
   security headers and a content security policy.
2. **API ↔ identity provider.** The API fetches signing keys (short timeout, no redirects) and verifies tokens;
   it never holds a client secret or an authorization code (WPM-D62).
3. **API ↔ database.** One connection pool. In production the connection must use TLS across a network
   (WPM-R116).
4. **Database ↔ backups.** Encrypted at write (WPM-R117).
5. **Repository ↔ CI ↔ registry ↔ deployment.**

## 4. Threats, controls and gaps

Categories are STRIDE: spoofing, tampering, repudiation, information disclosure, denial of service,
elevation of privilege.

| # | Cat. | Threat | Control as built | Gap / status |
| --- | --- | --- | --- | --- |
| T1 | S | A request without a valid identity | Sign-in on by default; production refuses to start with it off or without a key source; a bad, expired or tampered token is `401` (WPM-R72); `WORKFORCE_PLANNING_MANAGEMENT_MAX_TOKEN_LIFETIME_SECONDS` caps accepted token lifetimes (default 86,400 seconds / 1 calendar day) | Token revocation remains the identity provider's and is undocumented here (WPM-T200) |
| T2 | S | A forged token | Signature, issuer, audience and expiry checked; keys refreshed; tested with forged, expired and tampered tokens | The algorithm is fixed to RS256 and ES256 whatever the header says (test: the keycloak backend's allow-list). A key rollover is handled by a bounded, shared refetch (WPM-R300; `src/auth/key_refetch.rs` tests; **not measured** against a real provider's rollover). Algorithm confusion beyond that allow-list: **not assessed** |
| T3 | I | A signed-in person reads records they have no need for | The need-to-know guard classifies every `GET` and a test fails on an unclassified route (WPM-R114, D71); record-level checks where the controller decides; masking of pay | **Reads only.** A route classified `Open` or `ControllerDecides` is as safe as that classification; the table is reviewed by people, not proven |
| T4 | I | A manager reads a report's most personal records | Worker records are split into in-scope, with-managers and self-only; the manager is excluded from the last | Depends on `manager_pid` being right; a wrong reporting line widens access |
| T5 | I | A diagnosis or reason is stored where many can read it | Sick-leave requests refuse a reason (WPM-D73); adjustments and ergonomics record the barrier and the change, never the cause | Free-text fields elsewhere (time-entry notes, adjustment words) can still hold health detail; the service cannot tell |
| T6 | E | A signed-in person writes what only HR may | The policy gates every write by action; destructive operations need `access=admin`; self-service writes use an explicit allow-list (`rules::self_service::is_write`, WPM-R130, WPM-D76) and handlers verify record ownership and organization scope | Per-record write rules live in controllers rather than a single declarative engine; ongoing enforcement tests cover each boundary |
| T7 | E | An insider with a SQL prompt rewrites or removes an audit entry | `UPDATE` and `DELETE` on `audit_logs` are refused by the database; entries are hash-chained and verifiable (WPM-R115) | A superuser can disable the trigger. Cutting the **tail** is invisible without a head hash recorded elsewhere. `TRUNCATE` is not blocked |
| T8 | R | A person denies an action | Every mutation and sensitive read writes an audit row naming the actor, in the same transaction | An actor is the token's subject; a shared account defeats it. Some reads of lower-tier data are not audited |
| T9 | T | Data changed in transit to the database | TLS is required across a network in production; `verify-full` recommended (WPM-R116) | `require` encrypts without verifying the server; the override exists and is logged |
| T10 | I | A stolen backup | Backups are encrypted as written, with the plaintext never on disk (WPM-R117) | The key's custody is the deployer's. The cipher is not authenticated encryption, which the tag compensates for. Backups made before this change are plaintext |
| T11 | I | An erased person returns from a backup | The erasure ledger is replayed after a restore (WPM-D63) | Backups older than the retention are deleted by the script, not by the platform |
| T12 | T | Injection into the database | The data layer uses bound parameters. The erasure statements are built with `format!` from a typed UUID, not from request text | The raw statements were read, not fuzzed; **not assessed** with a scanner |
| T13 | T | Cross-site scripting | A restrictive content security policy, nonces, and the framework's escaping; strings come from a catalogue; OWASP ZAP baseline runs as a blocking CI job (`.github/workflows/ci.yml`) | The content manager's page loads an unpinned script (a known gap in WPM-R73); ZAP exercises the demo API image, not the authenticated UI |
| T14 | S | Cross-site request forgery | **Mitigated by test (2026-11-30).** The API uses bearer tokens, not cookies. The interface server's proxy refuses a state-changing request unless `Sec-Fetch-Site` is `same-origin` or, with no Fetch Metadata, `Origin` equals its own origin, and refuses a body that is not JSON (WPM-R299, WPM-D238). Tests: `tests/unit/same-origin.test.ts`, `tests/unit/proxy-same-origin.test.ts` (a cross-site POST carrying the session is refused and forwards nothing; the demo session obeys it); mutation-checked, 10 of 17 fail with the guard off. The session cookie is also `SameSite=Lax` | Unit-tested only: a real-browser test (`tests/e2e/same-origin-proxy.spec.ts`) shows a cross-origin form is refused, but by SvelteKit's own check, which answers first; the proxy's own guard is reached by unit tests only (WPM-T673). A deployment behind a proxy that rewrites `Origin` is **not tested**; the own origin is `WORKFORCE_PLANNING_MANAGEMENT_PUBLIC_URL`, required in production. `Lax` stays until `Strict` is shown to leave the sign-in return working |
| T15 | I | Server-side request forgery through fetched keys | The few outbound fetches use short timeouts and no redirects | The fetched URL is the operator's configuration; **not assessed** beyond that |
| T16 | D | A flood of requests | Rate limits per network address, a 2 MB body limit, a request timeout (WPM-R74, R116) | Limits are per instance; the directory and capacity view read in pages and batches and the plan views refuse over 10,000 workers (WPM-D90), but about fifty other reads load a table whole and the load evidence is one laptop run (WPM-T196) |
| T17 | D | A slow request holds a connection | The production configuration times requests out | A request that hits the limit was not exercised in a test |
| T18 | D | Audit writes serialise and deadlock under load | Chosen for correctness (WPM-D72) and documented | Throughput not measured |
| T19 | I | Personal data in logs | Logs are JSON; the limiter keeps no address; a request identifier is on every response | A test that logs hold no query string or personal data does not exist (WPM-T197) |
| T20 | E | A malicious or compromised dependency | `cargo deny`, version-pinned shared crates, GitHub Actions and container images pinned to full commit SHAs/digests (`scripts/check-actions-pinned.py` and `zizmor` in CI), a software bill of materials on release, Dependabot | No secret scanning; no image signature or provenance (WPM-T194, WPM-T195) |
| T21 | E | A malicious change merged | A single maintainer with machine gates; the AI statement says how AI is used | No second reviewer by design; branch protection is a setting not yet applied |
| T22 | I | Equality or union data misused | Trade-union membership is structurally forbidden (WPM-D68; `tests/checks/no_union_membership.rs`). Equality monitoring (`equality_declarations`, WPM-D74) and workplace health requirements (`worker_health_records`, WPM-D75) are built, off until a lawful basis is recorded, restricted to the worker (and occupational health for health status), and reported only as suppressed aggregates | Lawful basis recording and deployer DPIA sign-off remain the deployer's responsibility |
| T23 | I | A score used to discriminate | Scores advise; an equality impact register ([register.md](../equality-impact/register.md)) and an AI / scoring register in code (`controllers::ai_register`, WPM-R152) exist | The equality impact register's assessments are unapproved drafts for the deployer to sign off |
| T24 | E | An insider abuses a privileged attribute | Privilege is an attribute or an `hr_admin`/`payroll_admin` role, reads of pay are audited | No break-glass procedure, no periodic access review, no separation of duties between granting and using |
| T25 | S | The sign-in return (`/verify`, `/verify/sso`) is replayed, or forged to set a session | These two `GET`s are the only ones that set a session; each carries a code the authentication service issued. A route-table test fixes that no other `GET` starts, ends or changes a session (`tests/unit/get-changes-nothing.test.ts`). The failures are tested (`tests/unit/verify-sso.test.ts`: no code, upstream down, upstream refuses) | **Relies on the authentication service.** That the code is single-use, short-lived and bound to the request is that service's property, not tested here; the reliance is recorded under WPM-T673 |
| T26 | I | The session cookie is stolen or sent where it should not be | `__Host-` prefixed, `HttpOnly`, `Secure`, path `/`, `SameSite=Lax`; plain http is accepted only on this machine (`tests/unit/session-cookie.test.ts`); sign-out clears it. The session id is opaque and holds no claim | **Mitigated** for the cookie's attributes by that test. **Under review:** `Strict`. The cookie's lifetime and server-side revocation are the authentication service's, not tested here |
| T27 | E | A token exchanged for a session is leaked or outlives its session | The exchanged bearer never reaches the browser; it is cached in this server's memory only, per session, 30 seconds short of expiry, and forgotten at sign-out (`tests/unit/token-cache.test.ts`, `tests/unit/proxy-token.test.ts`). The API still checks signature, expiry and lifetime on every request | **Accepted risk.** A session ended at the authentication service keeps working until its token expires (the bound `spec/auth.md` states). A memory dump of the interface server holds live tokens |
| T28 | E | The proxy is used to reach an API path the page never meant, or to forward a caller's own credentials | The browser's `Authorization` is never forwarded, only the exchanged token; only an allow-list of headers is sent; a dot-segment path is refused with `400` and nothing is called (`tests/unit/proxy.test.ts`) | **Mitigated** for those cases by the test. Encoded-segment variants beyond those listed in `isSafeApiPath`'s test were **not fuzzed** |
| T29 | I | The demo session reaches real data | A demo session is sent only to the configured demo service, never exchanged, and opens nothing where no demo is configured (`tests/unit/demo.test.ts`) | **Mitigated by test** while `WORKFORCE_PLANNING_MANAGEMENT_DEMO_API_URL` is right. **Accepted:** pointing it at a real service is a deployer's mistake the code cannot detect; INSTALL says never to |
| T30 | I | Server-side request forgery or DNS rebinding via outbound webhook deliveries | Webhook targets must use HTTPS in production, reject loopback, private, link-local, CGNAT, and IPv4-mapped IPv6 addresses, resolve DNS before connecting, refuse internal resolved IPs, pin resolved addresses on the HTTP client, disable redirects, and sign payloads with HMAC-SHA256 (`crates/workforce-planning-management-domain/src/webhook.rs`, `src/tasks/webhook_deliver.rs`); deliveries are claimed with `FOR UPDATE SKIP LOCKED` | Tested in unit tests for IP/URL validation; live DNS rebinding and end-to-end delivery under concurrency require integration tests |
| T31 | E | An MCP agent escalates privilege beyond its caller's token | `POST /mcp` verifies the caller's bearer token and checks `token_is_for_this_resource(&claims.aud)`, then dispatches each tool call through the API router's own sign-in and need-to-know middleware under the same token (WPM-R149, WPM-D101) | Protected-resource metadata is public by design (RFC 9728); downstream tool safety depends on the API's own policy and controller scope checks |
| T32 | I | A single-use link token is leaked from database backups or logs | Only the SHA-256 hash of a link token is stored, never the raw token (`spec/governance/record-of-processing.md` row 19) | Expiry purging (`purge_expired`) is not yet wired to a recurring schedule |

## 5. What this model leaves out

Physical and host security, network segmentation and the reverse proxy; the identity provider's own security;
denial of service at the network layer; and any threat specific to a
deployer's sector. It also leaves out the people threats a technical model cannot reach: training, joiner and
leaver discipline, and the care taken with exports.

## 6. Using it

Add a row for every new route class, table and integration. A threat with no control is a task, not a footnote.
Review it when the readiness assessment changes, and before any production use.
