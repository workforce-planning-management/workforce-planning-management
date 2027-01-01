# Deployment guide (WPM-R90)

> ⚠️ **Demo software, not yet ready for production use** ([the path to production](../../locales/en-001/path-to-production/index.md)); synthetic data only.
> [regulatory.md](../regulatory.md) lists what production would additionally need.

## Two ways to run it

| | Container demo | A real deployment |
| --- | --- | --- |
| How | `podman compose up --build` at the repository root | Build the image or the binary yourself; run behind a TLS-terminating proxy |
| Sign-in | **Off**, explicitly, so the demo needs no identity service | **On** (the default). Token keys required |
| `APP_ENV` | `demo` | `production` (refuses to start with sign-in off or no key source) |
| Data | Synthetic | Whatever the deployer's own impact assessment permits |
| Exposure | Bound to `127.0.0.1` only | Never expose the demo |

The compose file starts PostgreSQL, Redis, a demo mail server, the API, and the UI with explicit numeric non-root UIDs/GIDs, read-only root filesystems, dropped capabilities, `no-new-privileges`, CPU/memory/PID limits, an `internal: true` backend network for the database and cache, and loopback-only host ports (WPM-R332). **The API runs `FROM scratch`** as a static MUSL executable with `cargo-auditable` metadata, CA certificates, IANA time-zone data, and `config/` (WPM-R331). **The UI has its own image** (`workforce-planning-management-ui-with-svelte/Containerfile`, WPM-T715; built by the compose file and published by `scripts/container-release.sh` / `.github/workflows/release.yml`): it builds for Node (`adapter-node`, since WPM-T265), `pnpm build`, then `node build` as `USER 10001:10001` with `WORKFORCE_PLANNING_MANAGEMENT_API_URL` pointing at the API and `ORIGIN` set to the address people type. A deployer on another platform swaps the adapter.

## Verifying and deploying a release bundle (WPM-R333, WPM-D280)

Deploy images by digest from a replaceable OCI registry (`WORKFORCE_PLANNING_MANAGEMENT_CONTAINER_REGISTRY`; see `deploy/zot/` for a self-hosted `zot` option) or load the verified portable `.oci.tar` archive directly without a registry. Before deploying, verify the release manifest, Ed25519 signature, OCI blob digests, CycloneDX 1.5 SBOM, and SLSA v1.0 provenance offline against a separately trusted `allowed_signers` file:

```sh
scripts/container-verify.sh \
  --bundle ./release-bundle \
  --arch amd64 \
  --allowed-signers deploy/signing/allowed_signers \
  --signer-identity release@workforce-planning-management.example \
  --load
```

## Secret mounts (`<SETTING>_FILE`, WPM-R332, WPM-D279)

Secret settings accept a mounted read-only file path via `<SETTING>_FILE` so secrets stay out of image layers, build arguments, compose environment literals, and logs. Setting both `<SETTING>` and `<SETTING>_FILE`, or pointing `<SETTING>_FILE` at a missing, unreadable, or blank file, stops start-up: `DB_URL_FILE` (via `axa`), `REDIS_URL_FILE`, `WORKFORCE_PLANNING_MANAGEMENT_PASETO_KEYS_FILE`, `WORKFORCE_PLANNING_MANAGEMENT_CURSOR_KEY_FILE`, `WORKFORCE_PLANNING_MANAGEMENT_CREDENTIAL_SIGNING_KEY_FILE`, `WORKFORCE_PLANNING_MANAGEMENT_SCIM_TOKEN_FILE`, `WORKFORCE_PLANNING_MANAGEMENT_AUDIT_ANCHOR_KEY_FILE`, and `WORKFORCE_PLANNING_MANAGEMENT_WEBHOOK_SECRET_<NAME>_FILE`.

## Required settings (production)

Whose each regime-shaped default is (a jurisdiction code, its source, and whether that source was read) is listed by
`GET /api/statutory-defaults`, with the value in force and whether you set it (WPM-T384). A default is a starting point to confirm,
not a statement that your deployment is under that regime.

| Variable | Required | Default | What it does |
| --- | --- | --- | --- |
| `DB_URL` (or `DATABASE_URL`) | yes | none | PostgreSQL 19 connection string. `axa` reads `DB_URL`; WPM falls back to `DATABASE_URL` when it is unset or blank, the name `sqlx`'s own tools read (WPM-T482). From `axa` 0.13, `DB_URL_FILE` may name a file that holds it instead, as a mounted secret does; set it alone, as with `DB_URL` or `DATABASE_URL` also set the service does not start (WPM-T490). **In production it must require TLS across a network**: add `?sslmode=verify-full` (best: the server's certificate is checked) or `require` or `verify-ca`; boot refuses a plaintext connection to another host. A loopback address or a Unix socket needs no TLS |
| `REDIS_URL` (or `REDIS_URL_FILE`) | no | none: an in-memory cache per instance, with a boot warning (demo: `redis://127.0.0.1:6379`) | Redis for the service's cache, shared by every instance (WPM-D78). It holds only non-personal lookups (organization and course names, ESCO searches) and a Redis that is down is a cache miss, never an error. Use `rediss://` across a network; boot refuses a plaintext `redis://` to another host. `REDIS_URL_FILE` mounts it from a secret file (set only one, WPM-D279) |
| `WORKFORCE_PLANNING_MANAGEMENT_ALLOW_PLAINTEXT_REDIS` | no | off | Set to `1` only if the network path to Redis is protected another way and you accept the risk; boot then logs a warning |
| `WORKFORCE_PLANNING_MANAGEMENT_ALLOW_PLAINTEXT_DATABASE` | no | off | Set to `1` only if the network path to the database is protected another way (a private link, a tunnel) and you accept the risk; boot then logs a warning every start |
| *(profiles first)* | | | **Since WPM-T384 (WPM-D153)** the flexible working, resignation notice, pay information, pay range, joint assessment, pay-gap tier and retention settings below are the **fallback**: an organization's jurisdiction profile is read first (over a worker's `work_jurisdiction` for a reader about one worker, over the organization's home jurisdiction for one about the organization), then the setting, then the default. `GET /api/statutory-defaults?organization=` says which each value came from |
| `WORKFORCE_PLANNING_MANAGEMENT_RESIGNATION_NOTICE_CALENDAR_DAYS` | no | `28` | The notice a resignation must allow (0 to 366 calendar days); a worker's proposed last day cannot be earlier unless HR agrees one |
| `WORKFORCE_PLANNING_MANAGEMENT_FLEXIBLE_DECISION_MONTHS`, `WORKFORCE_PLANNING_MANAGEMENT_FLEXIBLE_REQUESTS_PER_YEAR`, `WORKFORCE_PLANNING_MANAGEMENT_FLEXIBLE_APPEAL_CALENDAR_DAYS` | no | `2`, `2`, `14` | Flexible working: calendar months a decision may take (1 to 12), requests a worker may make in 12 calendar months (`0` for no limit), calendar days to appeal a refusal. A jurisdiction may fix these; **confirm them** |
| `WORKFORCE_PLANNING_MANAGEMENT_FLEXIBLE_REFUSAL_REASONS` | no | a built-in list of nine | Comma-separated lowercase tokens a refusal must choose from; replace to match the grounds your jurisdiction allows |
| `WORKFORCE_PLANNING_MANAGEMENT_EQUALITY_MONITORING_BASIS` | no | off | **Equality monitoring is off unless this is set** to the lawful basis you rely on, in your words (for example a reference to your assessment). It is special-category data: do your own impact assessment first. Boot logs a warning that it is enabled |
| `WORKFORCE_PLANNING_MANAGEMENT_EQUALITY_CATEGORIES` | with the basis | none | A JSON object of category to list of values, for example `{"sex":["female","male"]}`. **WPM ships no classification**: the categories and their values are yours to define, as lowercase tokens; `prefer_not_to_say` is always offered. Boot refuses a basis with no valid categories |
| `WORKFORCE_PLANNING_MANAGEMENT_EQUALITY_FLOOR` | no | `10` | The smallest group an aggregate may show (at least 5) |
| `WORKFORCE_PLANNING_MANAGEMENT_PAYROLL_STUB_CURRENCY`, `WORKFORCE_PLANNING_MANAGEMENT_PAYROLL_STUB_ALLOWANCE_MINOR`, `WORKFORCE_PLANNING_MANAGEMENT_PAYROLL_STUB_RATE_PERCENT` | no | `GBP`, `104750`, `20` | The payroll **stub**'s tax (demo only, not any country's tax; WPM-T383): the currency it is written for, the monthly tax-free allowance in that currency's minor unit, and the flat rate above it (0 to 100). The defaults are an example in the shape of the UK's 2025-26 personal allowance and basic rate. Another currency is taken only with its own allowance and rate; a run that would pay anyone in a currency other than the stub's is refused |
| `WORKFORCE_PLANNING_MANAGEMENT_PAYROLL_MONTH_MINUTES`, `WORKFORCE_PLANNING_MANAGEMENT_CONTRACTED_DAY_MINUTES` | no | `9750`, `450` | Working minutes in a month for the overtime rate (1 to 44,640), and the full-time contracted day (1 to 1,440 minutes; overtime is time beyond it, scaled by FTE). Starting points, no regime's: change both together |
| `WORKFORCE_PLANNING_MANAGEMENT_PAY_INFORMATION_MONTHS` | no | `2` | Calendar months HR has to answer a worker's pay information request, 1 to 12 (the Directive's period is two months, WPM-R145) |
| `WORKFORCE_PLANNING_MANAGEMENT_PAY_GAP_TIERS` | no | `250:1:2027-06-07,150:3:2027-06-07,100:3:2031-06-07` | The pay-gap reporting tiers (WPM-T384): `from_workers:every_years:first_report_on`, comma-separated, or `none` for no reporting duty. The default is the EU Directive's Article 9; set what your national law says |
| `WORKFORCE_PLANNING_MANAGEMENT_REQUIRE_PAY_RANGE` | no | on | A vacancy must state its pay range (a minimum and a maximum) before it is opened. **On by default** (Article 5 of the Pay Transparency Directive); turn it off (`0`, `false`, `no`, `off`) only where the Directive does not apply |
| `WORKFORCE_PLANNING_MANAGEMENT_AI_ACT_APPLIES_FROM` | no | `2027-12-02` | The date the AI Act's Annex III duties apply to a deployer (`YYYY-MM-DD`); shown on the AI register. The date moved once already, so it is configuration, not code |
| `WORKFORCE_PLANNING_MANAGEMENT_MCP_ALLOWED_ORIGINS` | no | none | Comma-separated `Origin` values that may call `POST /mcp` from a browser. An agent sends no `Origin` and is unaffected; any other `Origin` is refused (DNS-rebinding protection). `/mcp` is outside `axa`'s stack, so `CORS_ALLOWED_ORIGINS` does not apply to it |
| `CORS_ALLOWED_ORIGINS` | no | none | Read only when `WORKFORCE_PLANNING_MANAGEMENT_CORS_ORIGIN` is unset or blank, and only in production and production-like environments. Comma-separated origins that a browser page may call `/api` from; production refuses `*`. **From `axa` 0.13 it also lets them write:** a browser's `POST`, `PUT`, `PATCH` or `DELETE` that is marked `sec-fetch-site: cross-site`, or that has an `Origin` other than the service's own host and no `sec-fetch-site`, is refused with `403` unless its origin is listed here (WPM-T490). The UI needs no entry: it calls the service from its own server, which sends neither header (its `handleFetch` hook sends those calls as plain server calls, WPM-T752; `scripts/demo-smoke.py` checks a save end to end) |
| `WORKFORCE_PLANNING_MANAGEMENT_MCP_RESOURCE` | for MCP clients that discover OAuth | none | The URL of the MCP endpoint as clients reach it (`https`, or `http` to this machine), for example `https://wpm.example/mcp`. Set, `/mcp` also refuses any token whose audience is not this URL, so set `WORKFORCE_PLANNING_MANAGEMENT_TOKEN_AUDIENCE` (or the Keycloak audience) to the same value. With `WORKFORCE_PLANNING_MANAGEMENT_MCP_AUTHORIZATION_SERVERS` it turns on the OAuth protected-resource metadata (RFC 9728) at `/.well-known/oauth-protected-resource` and `.../mcp`, and the `401` from `/mcp` points at it. Unset, the metadata answers 404 |
| `WORKFORCE_PLANNING_MANAGEMENT_MCP_AUTHORIZATION_SERVERS` | with `WORKFORCE_PLANNING_MANAGEMENT_MCP_RESOURCE` | none | Comma-separated issuer URLs (`https`) of the authorization servers whose tokens the deployment accepts. WPM is not an authorization server: this states what the deployer configured |
| `WORKFORCE_PLANNING_MANAGEMENT_SCIM_BASE_URL` | for `scim_push` | none | The identity provider's SCIM 2.0 base URL (`https`, or `http` to this machine). Run `cargo run -- task scim_push` on a schedule |
| `WORKFORCE_PLANNING_MANAGEMENT_CONCERN_ROUTES_PUBLIC` | no | off | `1`, `true` or `yes` lets anyone, signed in or not, read an organization's directory of **active** concern routes (`GET /api/concern-routes?organization=`, WPM-R298). Quarterly counts (`quarter`) and inactive routes always need a signed-in caller in scope, and so does every change. Whoever knows an organization's reference can then read its active routes, so put nothing in a route that is not meant to be public |
| `WORKFORCE_PLANNING_MANAGEMENT_REQUISITION_OPTIONAL_STAGES` | no | off | `1`, `true` or `yes` adds the requisition stages `proposed`, `funded` and `evaluating` (WPM-R292). After it is turned off, a requisition already in one of them can still be moved on by the moves of the longer pipeline. A value that does not read stops the start |
| `WORKFORCE_PLANNING_MANAGEMENT_CREDENTIAL_ISSUER` | for credentials | none | The issuer's public URL (`https`, or `http` to this machine), the id in each credential and the base of the revocation list's address |
| `WORKFORCE_PLANNING_MANAGEMENT_CREDENTIAL_SIGNING_KEY` (or `_FILE`) | for credentials | none | The Ed25519 signing key: 32 bytes, base64url. Held outside the database; never logged or returned. Without it issuing answers 422. Use `_FILE` with a secret mount (WPM-D279) |
| `WORKFORCE_PLANNING_MANAGEMENT_CREDENTIAL_ISSUER_NAME` | no | the issuer URL | The issuer's name as a verifier shows it |
| `WORKFORCE_PLANNING_MANAGEMENT_SCIM_TOKEN` (or `_FILE`) | for `scim_push` | none | The bearer token for the SCIM service. Never logged or stored. Use `_FILE` with a secret mount (WPM-D279) |
| `WORKFORCE_PLANNING_MANAGEMENT_AUDIT_ANCHOR_KEY` (or `_FILE`) | to sign or check an audit anchor | none | The HMAC key for `verify_audit_chain`: at least 16 bytes, held outside the database and, for the anchor to mean anything, out of reach of whoever administers it. Never logged. The task also takes `key_file:<path>` (WPM-R271) |
| `WORKFORCE_PLANNING_MANAGEMENT_SCIM_ORGANIZATION` | no | all | Only provision this organization's workers (`organization:<uuid>`) |
| `WORKFORCE_PLANNING_MANAGEMENT_CURSOR_KEY` (or `_FILE`) | with more than one instance | a key per process | Signs every list's cursors (WPM-R241): base64url of at least 32 random bytes, such as `openssl rand -base64 32 \| tr '+/' '-_' \| tr -d '='`. Never logged or returned. A value that is not base64url or is too short stops the start. Unset, each instance makes its own, so behind a load balancer a cursor from one is refused by another with `422`; changing it refuses the cursors already handed out, which a client recovers from by starting again at the first page. Use `_FILE` with a secret mount (WPM-D279) |
| `WORKFORCE_PLANNING_MANAGEMENT_WEBHOOK_SECRET_<NAME>` (or `_FILE`) | for each webhook subscription | none | The signing secret of a webhook subscription whose `secret_ref` is this name. Held outside the database, never stored, returned or logged. Run `cargo run -- task webhook_deliver` on a schedule. Use `_FILE` with a secret mount (WPM-D279) |
| `WORKFORCE_PLANNING_MANAGEMENT_PAY_GAP_SEX_CATEGORY` | no | `sex` | The equality category the pay gap report reads as female or male (values `female` and `male`; any other value counts as left out). It must be one of `WORKFORCE_PLANNING_MANAGEMENT_EQUALITY_CATEGORIES`, and the report needs equality monitoring on (WPM-R144) |
| `WORKFORCE_PLANNING_MANAGEMENT_HEALTH_REQUIREMENTS_BASIS` | no | off | **Workplace health requirements are off unless this is set** to the lawful basis you rely on, in your words. It is health data: do your own impact assessment and agree the role with your occupational health provider first. Only a token with the attribute `occupational_health=true` can record a status |
| `WORKFORCE_PLANNING_MANAGEMENT_HEALTH_FLOOR` | no | `10` | The smallest group the compliance counts may show (at least 5) |
| `WORKFORCE_PLANNING_MANAGEMENT_REQUEST_TIMEOUT_MS` | no | `30000` | In production, a request running longer is answered `408`; rounded up to whole seconds. Production reads this and not `axa`'s `REQUEST_TIMEOUT_SECONDS`. Outside production there is no limit unless `REQUEST_TIMEOUT_SECONDS` sets one, and the container demo has none |
| `WORKFORCE_PLANNING_MANAGEMENT_CORS_ORIGIN` | yes | none | The browser origin allowed to call the API directly (several, separated by commas, are accepted; `*` never). A server does not start without it or `CORS_ALLOWED_ORIGINS`. **When both are set, this one is used and `CORS_ALLOWED_ORIGINS` is not read.** `db` and `task` commands do not need it. Outside production and production-like environments neither is read: no browser origin may call the API directly, and the demo's interface calls it from its own server |
| `WORKFORCE_PLANNING_MANAGEMENT_PASETO_KEYS_URL`, `WORKFORCE_PLANNING_MANAGEMENT_PASETO_KEYS`, or `_FILE` | one key source | none | The token keys (PASETO backend); `_FILE` mounts a JSON key set from a secret file (WPM-D279). Or `WORKFORCE_PLANNING_MANAGEMENT_KEYCLOAK_JWKS_URL` (OIDC backend, see [entra-sign-in.md](entra-sign-in.md)) |
| `WORKFORCE_PLANNING_MANAGEMENT_DEPLOYMENT_ID` | in production | none | Names the deployment (WPM-R277): 1 to 64 characters from lower-case letters, digits and hyphens, starting with a letter. The first start with a name binds the database to it; after that a service with another name, or none, does not start and does not migrate. Production refuses to start unnamed. To rename on purpose: `task deployment_rename from:<old> to:<new>`, then change this setting |
| `WORKFORCE_PLANNING_MANAGEMENT_ORGANIZATION_ALLOWLIST` | no | none | Pins the deployment to the organizations it serves (WPM-R268): organization references separated by commas. With it set, the service does not start over a database that holds another organization's rows, and refuses with `403` any token or request that names an organization off the list. A value that does not read stops the start. Do not seed a pinned deployment with the demo data, which creates organizations of its own |
| `WORKFORCE_PLANNING_MANAGEMENT_REQUIRE_AUTH_CONTEXT` | no | none | OIDC build only (WPM-R269). A comma-separated list of `amr:VALUE` and `acr:VALUE`, such as `amr:mfa` or `acr:urn:your:class`. A token is accepted only if its sign-in shows one of them; any other is `401`. A value that does not read stops the start, and so does setting it on the PASETO build, which cannot check it. Find what your provider states before you set it: a value it never sends locks everyone out |
| `WORKFORCE_PLANNING_MANAGEMENT_TOKEN_ISSUER`, `WORKFORCE_PLANNING_MANAGEMENT_TOKEN_AUDIENCE` | no | `authentication-service`, `main-x-service` | Expected `iss` and `aud` (PASETO) |
| `WORKFORCE_PLANNING_MANAGEMENT_KEYCLOAK_ISSUER`, `WORKFORCE_PLANNING_MANAGEMENT_KEYCLOAK_AUDIENCE` | with the OIDC backend | none | Expected `iss` and `aud` |
| `WORKFORCE_PLANNING_MANAGEMENT_ABAC_POLICY_FILE` or `WORKFORCE_PLANNING_MANAGEMENT_ABAC_POLICY` | recommended | built-in default | The authorization policy; start from `config/abac-policy.reference.json` (hot-reloads) |
| `PORT`, `HOST` | no | `1241`, `http://localhost` | Listen port; the host used in links |
| `DB_MIN_CONNECTIONS`, `DB_MAX_CONNECTIONS`, `DB_CONNECT_TIMEOUT`, `DB_IDLE_TIMEOUT` | no | `2`, `20`, `5000`, `600000` | Pool sizes, and timeouts in milliseconds |
| `DB_STATEMENT_TIMEOUT_MS`, `DB_LOCK_TIMEOUT_MS` | no | `10000`, `5000` | The server's limit on one statement and on a wait for a lock, in milliseconds (WPM-R307); the database ends the wait with its own error. `0` turns one off. They apply to the process that serves requests only: a task, an import and a migration are not capped. A `DB_URL` that sets `options` itself keeps its own (WPM sets none). A cancelled statement answers `500`, not `503`, until `axa` classifies it (WPM-T686) |
| `DB_ALLOW_INSECURE` | no | off | `axa`'s own refusal of a production `DB_URL` with no `sslmode` on a remote host. A plaintext path needs this as well as `WORKFORCE_PLANNING_MANAGEMENT_ALLOW_PLAINTEXT_DATABASE`. The compose demo sets it |
| `MAX_CONNECTIONS` | no | `10000` | Open connections the server holds; more wait to be accepted. The server speaks HTTP/1 only, so a proxy in front offers HTTP/2 |
| `KEEP_ALIVE_TIMEOUT_SECONDS` | no | `75` | How long an idle connection is kept, counted from the last byte written. A load balancer that keeps idle connections longer needs a higher value, or it can reuse one as it closes and answer `502` |
| `SEND_STALL_TIMEOUT_SECONDS` | no | `60` | How long a response may wait on a client that has stopped reading before the connection is dropped. Any byte that goes through starts it again, so a slow download is unaffected (`axa` 0.7) |
| `HTTP_REQUEST_HEADER_READ_TIMEOUT_SECONDS` | no | `30` | How long a client may take to send a request's headers before the connection is dropped (`axa` 0.11; it was `HEADER_READ_TIMEOUT_SECONDS`) |
| `SHUTDOWN_DRAIN_SECONDS` | no | `0` | After `SIGTERM`, how long `/_health/ready` answers `503` while the service still serves, so a load balancer stops sending it requests first (`axa` 0.11). On Kubernetes set a little more than the cluster takes to remove a pod, and keep `terminationGracePeriodSeconds` above it plus `SHUTDOWN_TIMEOUT_SECONDS` |
| `INTERNAL_PORT` | no | none | A second listener for the health probes and `/metrics.prom` alone, which the main port then answers `404`; `health` asks it (`axa` 0.16, WPM-T524). Not yet tried with WPM |
| `PROXY_PROTOCOL_FROM` | no | none | Address ranges whose connections start with a PROXY protocol header (version 1 or 2) naming the client, for a layer-4 load balancer; a connection from them without one is closed (`axa` 0.16, WPM-T524). Not yet tried with WPM |
| `SHUTDOWN_TIMEOUT_SECONDS` | no | `25` | How long to wait for requests in flight after `SIGTERM`. Keep it under the orchestrator's own limit; `0` waits for as long as they take |
| `AXA_DESTROY_DATA` | no | off | Confirms `db down`, `db reset` or `db truncate` in development or test. They are refused elsewhere (WPM-R237) |

## Behaviour switches

| Variable | Default | Effect |
| --- | --- | --- |
| `WORKFORCE_PLANNING_MANAGEMENT_REQUIRE_AUTH` | on | Only an explicit `0`/`false`/`no`/`off` disables sign-in; production refuses that |
| `WORKFORCE_PLANNING_MANAGEMENT_RATE_LIMIT_PER_MINUTE` | 600 | Requests per caller per minute (`0` disables) |
| `WORKFORCE_PLANNING_MANAGEMENT_RATE_LIMIT_SENSITIVE_PER_MINUTE` | 20 | Erase, sweep, import, merge, token and export routes |
| `TRUSTED_PROXIES` | none | Comma-separated addresses or CIDR ranges of your proxies, such as `10.0.0.5,192.168.1.0/24`. **Needed behind any proxy**: see [Proxy and TLS](#proxy-and-tls). A bad list stops production from starting; elsewhere it logs a warning and trusts no proxy |
| `LOCKOUT_CLIENT_ADDRESS_AFTER_COUNT` | off | `401`s one client address may earn in 15 minutes before every request from it is refused with `429` until they end (WPM-R242). Unset or `0` is off; a value that is not a whole number stops the start. The address is counted as the rate limit counts it, so behind a proxy set `TRUSTED_PROXIES`, or one client's expired tokens lock out every client behind it |
| `WORKFORCE_PLANNING_MANAGEMENT_TRUST_FORWARDED` | retired | Does nothing (WPM-D187). If it is set, boot logs a warning. Remove it and set `TRUSTED_PROXIES` |
| `WORKFORCE_PLANNING_MANAGEMENT_MAX_TOKEN_LIFETIME_SECONDS` | `86400` | The longest token lifetime accepted (`exp` minus `iat`); a longer one, or one with no issue time, is `401`. `0` or `off` removes the limit. Tighten it to what your identity provider issues, see [Token age and revocation](../auth.md#token-age-and-revocation-wpm-r72-wpm-t200) |
| `WORKFORCE_PLANNING_MANAGEMENT_MAX_ORG_WORKERS` | `200000` | The most employed workers the plan forecast and cost views will read for one request (the workers of the departments the plan names); over it they answer `422`. The default is the largest size the load test ran with no failure; raise it only after running `scripts/load-test.sh` on your hardware (see `BENCHMARKS.md`) |
| `WORKFORCE_PLANNING_MANAGEMENT_LMS_COURSE_URL` | unset | A link template to a course in your learning management system, e.g. `https://lms.example.org/course/{course}`. `{course}` is replaced by the id of the course URN. `https` only, one placeholder, a real host with no user-info; anything else is ignored with a warning in the log. Unset means no links. See [skills-and-training](../skills-and-training.md) (WPM-R138, WPM-D91) |
| `WORKFORCE_PLANNING_MANAGEMENT_HSTS` | off | Send HSTS even when the request is not seen as TLS |
| `WORKFORCE_PLANNING_MANAGEMENT_RETENTION_DAYS` | unset | Legacy: one horizon for every record kind without its own override |
| `WORKFORCE_PLANNING_MANAGEMENT_RETENTION_<KIND>_DAYS` | per kind | Retention per record kind; see [retention-schedule](../governance/retention-schedule.md) |
| `WORKFORCE_PLANNING_MANAGEMENT_EVENT_TRANSPORT` | `memory` | Event transport: `memory` or `outbox`; any other word stops the start (WPM-T823) |
| `WORKFORCE_PLANNING_MANAGEMENT_UPSTREAM_MODE` | `stub` | Upstream identity lookups: `stub` or `http` |
| `WORKFORCE_PLANNING_MANAGEMENT_CREDENTIAL_ISSUER` | unset | Public issuer URL for Open Badges 3.0 credentials (`https` required, WPM-R157) |
| `WORKFORCE_PLANNING_MANAGEMENT_CREDENTIAL_SIGNING_KEY` | unset | Active base64url private signing key for credential issuing (never stored in the DB) |
| `WORKFORCE_PLANNING_MANAGEMENT_CREDENTIAL_ISSUER_NAME` | issuer URL | Display name published on credentials and `/api/credentials/issuer` |
| `WORKFORCE_PLANNING_MANAGEMENT_CREDENTIAL_SIGNING_ALGORITHM` | `EdDSA` | Active credential signing algorithm (`SignatureAlgorithm::parse`; unknown values refuse with `422`, WPM-T699) |
| `WORKFORCE_PLANNING_MANAGEMENT_CREDENTIAL_SIGNING_KEY_ID` | `<issuer>#key-1` | Active key identifier (`kid`) published on tokens and `/api/credentials/issuer` |
| `WORKFORCE_PLANNING_MANAGEMENT_CREDENTIAL_PREVIOUS_PUBLIC_KEY` | unset | Retiring base64url public key published beside the active key in `jwks` during rotation (requires `_PREVIOUS_KEY_ID`) |
| `WORKFORCE_PLANNING_MANAGEMENT_CREDENTIAL_PREVIOUS_KEY_ID` | unset | Retiring key identifier (`kid`); must differ from the active `kid` (requires `_PREVIOUS_PUBLIC_KEY`) |
| `WORKFORCE_PLANNING_MANAGEMENT_CREDENTIAL_PREVIOUS_ALGORITHM` | `EdDSA` | Algorithm of the retiring public key during rotation |

The UI reads `WORKFORCE_PLANNING_MANAGEMENT_API_URL`, `AUTH_API_URL` and `WORKFORCE_PLANNING_MANAGEMENT_PUBLIC_URL`.

### The interface behind a TLS proxy

The interface is a Node server (`@sveltejs/adapter-node`). Behind a proxy that ends TLS, its own settings matter as much as the
service's. These are the adapter's, read at start (from the adapter's `handler.js`, version 6.0.6; **none was run behind a real proxy
here**, WPM-T726):

| Variable | Default | What it is for behind a proxy |
| --- | --- | --- |
| `WORKFORCE_PLANNING_MANAGEMENT_PUBLIC_URL` | none; required when `APP_ENV=production` | The public `https` address. Sign-in returns, sign-out, the sitemap and the check that a state-changing request is the interface's own (WPM-R299) use it, and not the address the proxy connected to |
| `ORIGIN` | none | The adapter's own idea of the public origin, for anything that reads the request URL. Set it to the same value as the public URL. Without it the adapter builds the origin from `PROTOCOL_HEADER` (or `https`) and the `Host` header |
| `ADDRESS_HEADER`, `XFF_DEPTH` | none, `1` | **Set these, or every person shares one rate-limit bucket.** The interface passes the caller's address to the service as `X-Forwarded-For`; unset, that address is the proxy's. Use `ADDRESS_HEADER=x-forwarded-for` and set `XFF_DEPTH` to the number of proxies you run in front of the interface, so a header the caller wrote is not believed. Then list the interface's own address in the service's `TRUSTED_PROXIES` ([Proxy and TLS](#proxy-and-tls)) |
| `PROTOCOL_HEADER`, `HOST_HEADER`, `PORT_HEADER` | none | Only where `ORIGIN` cannot be fixed (several public names). Set them only when your proxy overwrites these headers on every request |
| `BODY_SIZE_LIMIT` | `512K` | The largest request body the interface accepts; a larger one is refused before it reaches the service |
| `HOST`, `PORT` | `0.0.0.0`, `3000` | Where the interface listens. Bind it to the address the proxy reaches, not a public one |

The proxy must also send `X-Forwarded-Proto: https` to the interface: its security headers send HSTS only for a request seen as TLS.

## Mail in the demo

`compose.yaml` runs a Stalwart mail server (`deploy/stalwart`, WPM-D81). **The service sends no mail
and reads no mail setting**; the server is there to receive what a later feature, or your own test, sends. It serves one domain,
`wpm.test`; every message to it lands in `inbox@wpm.test`; a message to any other domain is refused, so nothing leaves the machine. From the host: SMTP on `127.0.0.1:1025` (no login), the account page, management and JMAP
on `http://127.0.0.1:8025` (`inbox@wpm.test` and `wpm-demo-mail`; the administrator is `admin` and `wpm-demo-admin`).
`python3 scripts/demo-mailbox.py --send` sends a test message and lists the inbox. **These are demo constants: do not reuse them,
and do not publish the ports.**

## Proxy and TLS

**Post-quantum key exchange** ([what WPM does and does not do](../post-quantum-cryptography-in-wpm.md)): prefer the group
`X25519MLKEM768` at the proxy, and on PostgreSQL set `ssl_groups = 'X25519MLKEM768:X25519:prime256v1'` (its default has no hybrid). The
service's own database connection offers the hybrid with `aws-lc-rs` (`axa` 0.25.0, WPM-T697). Measure what each hop negotiates.

Terminate TLS at a proxy. It must send `X-Forwarded-Proto: https` (for HSTS), and it must
add the address it saw to `X-Forwarded-For`, by appending or by overwriting. **List every
proxy in `TRUSTED_PROXIES`**, including the UI's server when the UI calls the API through
its own proxy, by the address the service sees it connect from. The header is believed
only from a listed peer, and is read from the right, so a caller cannot pick its own
rate-limit bucket (WPM-R239). Without the list, every caller behind the proxy shares the
proxy's one bucket, which is safe but coarse, and at the default limit it can refuse real
users.

Name the proxies themselves. A client inside a listed range can write the entries to the
left of its own, so do not list a whole network that callers are in. `check` prints the
list the service read.

## Running more than one instance (WPM-T198)

Every instance counts rate limits **on its own**, in memory. Behind N instances a caller can make up to N times the
configured limit, and the sensitive limit (erase, sweep, import, merge, token and export routes) is N times as loose, because
the load balancer spreads one caller's requests over all of them. WPM has no shared counter, and adding one (Redis) would make
the rate limiter a dependency whose outage blocks every request, so that is left to the deployer. Do one of these:

1. **Limit at the proxy or gateway** (recommended): enforce the per-client limit where all traffic meets, for example nginx `limit_req`,
   an ingress controller's rate-limit annotations, or your cloud's WAF. Keep WPM's own limits as a second, looser layer.
2. **Divide the limits by the number of instances**: with 3 instances set `WORKFORCE_PLANNING_MANAGEMENT_RATE_LIMIT_PER_MINUTE=200` and
   `WORKFORCE_PLANNING_MANAGEMENT_RATE_LIMIT_SENSITIVE_PER_MINUTE=7`. This is right only when the balancer spreads one caller's requests evenly, and it is
   wrong while instances are being added or removed.
3. **Pin a caller to an instance** (sticky routing by client address): then each caller meets one counter again. It costs even load
   and does not survive an instance restart.

Whatever you choose, name callers correctly: list every proxy in `TRUSTED_PROXIES` (above), or
every caller shares the proxy's bucket. The sensitive limit is the one that matters most, since it protects irreversible routes.
What does **not** need sharing: the cache (use `REDIS_URL`, WPM-D78), tokens (stateless), and the policy (each instance reloads its file).

## Database roles (WPM-R123, WPM-T199)

The service should not connect as a role that can change the schema. [`postgres-roles/roles.sql`](../../workforce-planning-management-service-with-rust/postgres-roles/roles.sql)
makes two:

| Role | Used by | May |
| --- | --- | --- |
| `wpm_migrator` | `db migrate`, as a deliberate step | create, alter and drop what WPM owns |
| `wpm_app` | the running service (`DATABASE_URL`) | select, insert, update and delete rows, and use sequences. **Not** create, alter, drop or truncate a table, create a role, or update, delete or truncate `audit_logs` |

```sh
psql "$ADMIN_DATABASE_URL" -v ON_ERROR_STOP=1 \
  -v migrator_password="$WORKFORCE_PLANNING_MANAGEMENT_MIGRATOR_PASSWORD" -v runtime_password="$WORKFORCE_PLANNING_MANAGEMENT_APP_PASSWORD" \
  -f postgres-roles/roles.sql                      # once, before the first migration
DATABASE_URL=postgres://wpm_migrator:...@db/wpm workforce-planning-management db migrate
psql ... -f postgres-roles/roles.sql               # again after every migration: it grants on what was just created
# start the service with DATABASE_URL=postgres://wpm_app:...@db/wpm (production has auto_migrate: false)
```

The audit trail is already append-only by trigger for every role; removing the privilege as well means a stolen runtime credential is
refused by the privilege check before the trigger, and cannot switch the trigger off (that needs ownership). Create the extensions
(`citext`, `unaccent`, `pg_trgm`, `pgcrypto`) as an administrator before the first migration. `scripts/verify-db-roles.sh` proves the
grants on a scratch server (CI's `api-roles` job). Each run creates a pair of roles with a unique suffix and applies
the same grants through `roles.sql` (WPM-R335). It migrates as the schema owner, checks each refusal and runs the request
tests as the runtime user. It leaves existing databases and role passwords alone. It does not cover your backup role, which needs its own grants. A restore runs as
`wpm_migrator` between two runs of `roles.sql` ([backup-and-restore.md](backup-and-restore.md), WPM-T800).

## Probes

`GET /_health/live` (liveness), `GET /_health/ready` (readiness: the database answers, and a `503` with the `code`
`shutting_down` once the service starts to drain), `GET /_health/startup` (startup, optional), and `GET /_posture`
(`{"auth_enforced": true|false}`: alert if it is false in production). axa 0.11 moved the probes (WPM-T482): `/_health`,
`/_ping` and `/_readiness` now answer `404`, so move a liveness or readiness probe, a load balancer or an uptime check
before the upgrade, or the orchestrator restarts the service again and again. `GET /metrics.prom`
needs a bearer token; give the scraper a service token.
`workforce-planning-management health` (with `--ready` for readiness, `--port` for another port) asks the service on the same machine
and exits non-zero unless it answers `2xx` in 5 seconds, for a container probe in an image with no `curl` (`axa` 0.16, WPM-T524).

## Logs and the audit feed (WPM-R122, WPM-T197)

Each request writes one line (JSON in production): `request_id`, `method`, `route` (`/api/workers/{}`), `status`, `latency_ms`. It holds
no query string, header, body or caller, so the log can go to a shared system without a personal-data review of its own. The response's
`X-Request-Id` is the same id: ask a user for it when they report a problem, and search for it. Send your proxy's request id in
`X-Request-Id` (plain characters only) to carry one id through both.

For a security monitoring system, poll `GET /api/audits/export?after=<last chain_seq>` with a privileged service token. It returns JSON
Lines, oldest first, resumable, with the chain hashes and no snapshots. Keep the last `X-Next-After` you were given. The export is rate
limited as a sensitive route; poll every minute or so, not every second.

## Scheduled tasks

Nothing runs these by itself. [`src/scheduler.rs`](../../workforce-planning-management-service-with-rust/src/scheduler.rs) lists every
recurring task for the service's scheduler (`cargo run -- scheduler --tag wpm`; `--tag scim` where SCIM is set up;
`--list` shows the jobs). Run **one** scheduler per deployment. Overlapping rota and policy
reminder jobs count only newly inserted messages (WPM-T851). Avoid relying on other jobs to tolerate overlap. A
test fails if a task is neither scheduled there nor named as run by hand. Or schedule each with cron, a timer or a Kubernetes CronJob.

**Scheduler configuration** (WPM-D279, WPM-T838). The scheduler reads its history and records successful runs
with the task configuration, including a mounted `DB_URL_FILE`. A conflicting or unreadable address file stops
startup with a configuration error. Listing jobs needs no configuration or database. If the configured database
or history table is temporarily unavailable, the scheduler logs the failure and keeps the schedule.

**Stopping and missed runs** (WPM-T790). On SIGTERM or SIGINT the scheduler starts nothing new and waits for the jobs that are
running, so give it a grace period longer than your slowest job; a second signal ends the wait. It records when each job last
succeeded (`scheduled_jobs`), and at start runs at once, one time, any job that should have run since. That makes up a day's
reminders or sweep, but `snapshot_headcount` still records yesterday only, so a stop of several days leaves days with no figure. A job
with no recorded success waits for its turn. A turn due while the scheduler reads that history runs as soon as the
read finishes. A late wake-up runs each due job once (WPM-T831). Alert on `time() - scheduled_job_last_success_timestamp_seconds` from `/metrics.prom`,
which has one series for each job that has ever succeeded. A job run by cron or a CronJob instead records nothing there.

| Task | When | Why |
| --- | --- | --- |
| `task webhook_deliver` | every minute | Sends the queued webhook deliveries; retries are spaced by the task's own back-off |
| `task scim_push` | every 15 minutes | Reconciles the SCIM provider; needs `WORKFORCE_PLANNING_MANAGEMENT_SCIM_BASE_URL` and `WORKFORCE_PLANNING_MANAGEMENT_SCIM_TOKEN`, and fails every run without them |
| `task early_warning_sweep` | daily | Opens and closes early warnings; the day a condition is first true is the day of the first sweep that saw it |
| `task oversight_pack_freeze` | first days of the month | Freezes last month's oversight pack, once per organization and month |
| `task verify_audit_chain` | daily | Checks the audit hash chain; exits with an error when it is broken. With `sign:true key_id:<name>` it also prints a signed anchor of the head (the last line), to keep outside the database; with `anchor:<file>` it checks the chain against one, and fails as `truncated` or `rewritten` (WPM-R271) |
| `task snapshot_headcount` | daily | Records yesterday, the last day that is over, unless given `as_of:`. Headcount history cannot be backfilled |
| `task engagement_end_reminders` | daily | Tells the manager and HR about an engagement ending within 60 calendar days (`days_ahead:N`), or ended with no decision; once per end date |
| `task rota_reminders` | daily | Tells whoever's on-call turn starts tomorrow |
| `task pay_progression_reminders` | daily | Tells who becomes eligible for a pay step within 30 calendar days |
| `task qualification_expiry_reminders` | daily | Tells a person and their manager about a qualification expiring within 60 calendar days (`days_ahead:N`) or just expired |
| `task coverage_expiry_reminders` | daily | Tells an organization's HR that workers' compensation or liability cover ends within 60 calendar days (`days_ahead:N`) or has ended |
| `task idempotency_purge` | hourly | Deletes the stored replay copies of keyed requests once they are a calendar day old, even when nobody is calling ([retention-schedule](../governance/retention-schedule.md)); prints the count deleted, the count left and how long the oldest waited |
| `task webhook_log_purge` | daily | Deletes webhook deliveries past their keep period: 30 calendar days once delivered, 90 once given up ([retention-schedule](../governance/retention-schedule.md)); prints the count |
| `task link_token_purge` | daily | Deletes expired single-use link token hashes (`link_tokens`); prints the count (WPM-T858) |
| `task policy_reminders` | daily | Reminds workers who have not acknowledged a policy aimed at them, once the day due is within 3 calendar days (or past); once per version |
| `POST /api/retention/sweep` | daily or weekly | Hard-deletes rows past their kind's retention horizon (an admin action) |
| `scripts/backup.sh` | nightly or more often | [backup-and-restore.md](backup-and-restore.md) |
| `scripts/export-erasure-ledger.sh` | every few minutes | Keeps erasures safe across a restore; alert on exit code 3 |

## First start

```sh
cargo run -- db migrate     # or let the demo config migrate on start
cargo run -- task seed      # demo only: a synthetic organization
```

`task seed` runs only in development or test (WPM-R240). A release binary defaults to production, so a demo database is seeded once with `APP_ENV=development` set for that one command, and served under `demo`.

Production does not auto-migrate (`auto_migrate: false`): run `db migrate` as a deliberate
step, after a backup ([upgrade-and-migration.md](upgrade-and-migration.md)).
