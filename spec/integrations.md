# Integrations

WPM is a consumer of the Main X Index family; it holds **EntityRef
URNs** and never duplicates upstream records.

| Service | Used for | How |
|---|---|---|
| person-service | the human | `person:<pid>` on Employee and (optionally) Candidate; display names resolved best-effort |
| worker-service | professional identity | `worker:<pid>` on Employee; interviewers |
| organization-service | the employer | `organization:<pid>` on Employee, PayrollRun |
| course-service | training | `course:` / `courseinstance:` URNs on TrainingEnrollment |
| authentication-service | SSO + ABAC attrs | offline PASETO via `authentication-verifier`; persona attributes |

Client modules follow the stub-first pattern (patient-flow
`clients.rs`): display-name lookups are read-only, cached,
best-effort, and never block writes. Only a `2xx` answer is a name: the text of an
error is not. Each process forgets a name or a birth date after 15 minutes, so a correction or an
erasure at the owner reaches WPM within that time (30 minutes for an organization or course
name, which the shared cache also holds), and holds at most 4 MiB of each (WPM-T787). The wellbeing engine adds a
second best-effort person lookup — the **birth date** (for age-banded
entitlement rules, WPM-R25): cached, used only to derive a whole-year
age, **never stored** in a WPM table; an unknown birth date honestly
fails an age-banded rule rather than guessing.

## The `employed_by` edge

The registry's cross-service link `employed_by` (worker →
organization, with `role` and validity dates) is the identity-level
assertion the family's link-graph aggregates. WPM's Employee record
is the operational layer above it. **Roadmap**: on hire/termination
WPM emits the corresponding `entity_links` write (or a `linked` /
`unlinked` event) so the registry edge tracks employment facts
automatically — until then the two layers are maintained
independently, and this file is the record of that gap.

## Bridges to the sibling apps

The two siblings that overlap WPM most, contact-relationship-management and project-portfolio-management, are bridged by references and aggregates only; see [cross-app-bridges.md](cross-app-bridges.md) (WPM-R206–R211).

## Events

Family envelope via the `WORKFORCE_PLANNING_MANAGEMENT_EVENT_TRANSPORT` seam (default
`memory`; Postgres outbox rows share the mutation's transaction under
`outbox`; any other word stops the service at its start, WPM-T823). Event kinds are listed in [audit.md](audit.md).

## Proposed additions (WPM-R149–R151; spec round WPM-T268, 2026-10-24)

Three ways for other systems to read WPM or be told by it. None adds a read or a field the API does not already have, and none
carries a personal field outward (WPM-D101, WPM-D102, WPM-D106). Delivery: WPM-T275 to WPM-T277.

### WPM-R149 — A read-only MCP server

- **What.** A [Model Context Protocol](https://modelcontextprotocol.io/) server that exposes existing reads as tools (my details,
  my time off, plan totals, aggregates). **Every tool maps to a documented route** of this API, and a test fails if one does not
  (WPM-T275); there is no tool without an endpoint and no write tool.
- **Whose access.** The tool call is made **under the caller's own token**, passed to the API, so the API's policy decides, not the
  server: a caller without access is refused exactly as on the endpoint, and there is **no service account** with wider rights
  (WPM-D101). Each call is audited with the tool name.
- **Transport and authorization.** MCP over HTTP is an OAuth 2.1 resource server: the MCP spec made servers resource servers in its
  2025-06-18 revision and added OpenID Connect discovery in 2025-11-25, and the authorization section was reported revised again in
  2026 (unconfirmed). WPM-T275 **pins one dated revision** of the MCP specification at build time and says which; a later revision is
  a change, not a surprise.
- **Not done.** No tool that returns what the API would mask; no cross-caller cache (a result is for one token).

**Built (WPM-T275).** `POST /mcp`, Streamable HTTP of the pinned revision **2025-11-25** (the tools and transports pages were read
on 2026-10-24): JSON replies, no session, no server-sent events (`GET` and `DELETE` answer 405), a notification answers 202, an
`MCP-Protocol-Version` other than the pinned one answers 400, and an `Origin` header is refused (403) unless listed in
`WORKFORCE_PLANNING_MANAGEMENT_MCP_ALLOWED_ORIGINS` (an agent sends none). Methods: `initialize`, `ping`, `tools/list`, `tools/call`; the only capability is
`tools`. Ten tools in `rules::mcp::TOOLS`, each one `GET` route (my contact details, my time off, plans and a plan's forecast, the
workforce overview, metrics, headcount history, the human capital report, the AI register). A call goes **in process through the
API's own router** with the caller's `Authorization` header and the same sign-in and need-to-know layers, so the API's refusal is the
tool's (a tool error naming the status), and a value that is not a date, a UUID, a URN or a number is refused before any request
is made, so no argument can steer a call to another route. Each call writes an audit row with the tool name before it is made; if
that cannot be written the call is not made (WPM-D107). Tests: every tool is a documented `GET` of the OpenAPI document and is
classified in the need-to-know table; no tool name reads like a write; an enforcement test with real tokens (anonymous 401, a worker
refused the report by the API itself, HR given it, a worker given the AI register, a path-traversal argument refused).
**OAuth protected-resource metadata is built** (WPM-T304, RFC 9728): `GET /.well-known/oauth-protected-resource` and `.../mcp`, public, from
`WORKFORCE_PLANNING_MANAGEMENT_MCP_RESOURCE` and `WORKFORCE_PLANNING_MANAGEMENT_MCP_AUTHORIZATION_SERVERS` (404 until both are set, 500 if they are unusable); every `401` carries
`WWW-Authenticate: Bearer`, and on `/mcp` `resource_metadata="<the metadata URL>"`. **Run against an independent client** (`scripts/check-mcp-flow.mjs`).
**Audience binding is built** (WPM-R159, WPM-D110, WPM-T307): with `WORKFORCE_PLANNING_MANAGEMENT_MCP_RESOURCE` set, `/mcp` refuses a token whose `aud` is not that URL (`401`, "not
issued for this MCP resource"), compared as written after trimming spaces and one trailing `/`. The service has one audience, so the deployer sets
`WORKFORCE_PLANNING_MANAGEMENT_TOKEN_AUDIENCE` (or the Keycloak audience) to the same URL. **Not built:** a separate audience for `/mcp` and the API; WPM is not an
authorization server and issues no token; resources, prompts, sampling and pagination; `outputSchema` for the tools; a rate limit of its own
beyond the service's (a tool call is one request to the endpoint, not counted again inside).

### WPM-R150 — SCIM 2.0 outbound provisioning

- **What.** Joiners, movers and leavers are pushed as SCIM 2.0 `User` resources (RFC 7643 and RFC 7644) with the **Enterprise User
  extension** (`employeeNumber`, `manager`, `department`, and `costCenter` where known) to an identity provider that consumes SCIM
  (Entra ID and Okta do). The push is a task over the event outbox (below), retried, and idempotent.
- **Employment attributes only.** The payload has employee number, display name as the person service resolves it, title,
  department, manager, active state and dates. **No contact detail leaves** (WPM-D23, WPM-D102): a test fails if a contact field is
  reachable from the mapping. The leaver's **deprovision date is the last day** from the handover ([joiners-and-leavers.md](joiners-and-leavers.md)), not
  the date WPM learned of it.
- **Testing.** Against a stub SCIM server. Whether Keycloak can be a SCIM target (it has no SCIM endpoint in its core as far as
  this round found; third-party extensions exist) is **unconfirmed**; WPM-T276 says what it tested.

**Built (WPM-T276).** The task `scim_push` (`rules::scim` is the pure mapping, `tasks/scim_push.rs` the push). **It reconciles
rather than replays the outbox**: for each worker it works out the `User` that should exist today, compares a SHA-256 fingerprint with
what was last sent (`scim_pushes`: the provider's id, the fingerprint, the retry state, no body), and creates (`POST /Users`) or
replaces (`PUT /Users/{id}`) only when it differs. That is idempotent, mends itself after an outage and does not depend on
`WORKFORCE_PLANNING_MANAGEMENT_EVENT_TRANSPORT` (the outbox exists under one transport only). A `409` is resolved by finding the provider's user by
`externalId` and replacing it. A `404` for a user WPM knew means the provider lost it: the user is created again (WPM-T788). For a
person no longer active nothing is created, so a first run makes no accounts for those who left before it (WPM-T820); they are taken as closed only when a lookup by `externalId` finds nobody, since a `404` alone
may be a wrong address. A failure is recorded as `HTTP <status>` (never the provider's body). A transient one (no answer, `408`, `429`, `5xx`, a lookup
that gives no answer after a `409`, a user who is gone again between the lookup and the `PUT`) is retried with a back-off of one minute
doubling to a day, ten tries in all, and is then given up. Any other answer is a refusal and that body is not sent again by itself
(WPM-D197). **What is held back is that body only** (WPM-T873): a later change to the person's record is sent at once, and a
deactivation is tried on every run that its back-off allows, whatever was refused before. A `401` is a fault in the settings, not
in the person's record: the run stops there, nothing is marked refused, and the next run tries again; a `403` is likewise never
marked refused or given up and is retried with back-off (WPM-D288). The summary counts held rows (`held`) and says when the token was
refused (`credentials_refused`), and the task exits non-zero while either is so. After the provider's side is put right,
`cargo run -- task scim_push retry_held:true` releases every held row to be sent once more, each release audited. Managers are sent first so the Enterprise `manager` carries the provider's own id. Mapping: `userName`
and `employeeNumber` are the employee number (WPM holds no login), `externalId` is `worker:<pid>`, plus display name, title,
`department` and `active`. **No `costCenter`** (WPM holds no cost centre) and **no `name` parts, emails, phone numbers or addresses**.
`active` follows the headcount definition: not before the first day, and not on or after the termination date. A deleted
record is deactivated if it was ever sent. Settings: `WORKFORCE_PLANNING_MANAGEMENT_SCIM_BASE_URL` (https, or http to this machine), `WORKFORCE_PLANNING_MANAGEMENT_SCIM_TOKEN`,
`WORKFORCE_PLANNING_MANAGEMENT_SCIM_ORGANIZATION`. Erasure deletes the `scim_pushes` row and the subject export lists it. **A schedule** is in `src/scheduler.rs` (every 15 minutes, tag `scim`, WPM-T300). **Run against an independent SCIM server** (`scripts/check-scim-flow.py`, WPM-T302): managers first, an unchanged worker skipped, one `PUT` for a change, a `409` resolved by `externalId`, a `503` and a rejected token recorded and not leaked, the refused token stopping the run, and the first retry one minute after the first failure. **Not built:** a deprovision on the handover's last day (WPM uses
the termination date, by the headcount definition, so a leaver is deactivated from that date, which may be a day before the last
day worked); `PATCH`; groups; the token held by reference (it is read from the environment); a test against Keycloak (it has no SCIM
endpoint in its core as far as this round found) or any real identity provider: **only a stub server was used**.

### WPM-R151 — Outbound webhooks

- **What.** Subscribers register an endpoint and the event kinds they want (hire, movement, leave approved, last day). Each delivery
  is **signed** with an HMAC of the body under a per-subscriber secret kept by reference, **retried with back-off**, and listed in a
  **delivery log that holds no payload body** (status, attempt, time).
- **Payload.** URNs and event kinds only (`worker:<pid>`, `leave_approved`), **never a personal field** (WPM-D106). A subscriber that
  needs more reads it through the API under its own access. A test fails if a payload field outside the allow-list is added.
  **For a hire or an ending** (`worker_hired`, `worker_terminated`, `worker_retired`) the payload also carries `data`, exactly the
  handoff references and date (WPM-D145, WPM-T372); every other kind has none.

**On screen** (WPM-T885, 2026-12-31): the delivery log shows one subscription's rows at a time, never the previous one's while
the next is read. It asks for the newest 500, the most one answer holds, and says when there may be older ones.

**Built (WPM-T277).** Administrators (`access=admin`; HR is refused) manage `POST/GET /api/webhook-subscriptions`,
`PUT/DELETE /api/webhook-subscriptions/{pid}` and read `GET .../{pid}/deliveries`. A subscription has an endpoint, kinds from the
offered list (`worker_hired`, `worker_activated`, `worker_terminated`, `worker_retired`, `leave_approved`), a **secret reference**
(the name of an environment variable, `WORKFORCE_PLANNING_MANAGEMENT_WEBHOOK_SECRET_<NAME>`, so it cannot point at any other setting) and an on/off flag.
The endpoint is `https` to a host that is not an internal address literal, or `http` to this machine, with no credentials, query or
fragment. **Deliveries are queued in the transaction of the change** (`streaming::emit_on` writes one row per matching active
subscription), so a change that rolls back tells nobody. The task `webhook_deliver` sends them: the payload is `{id, kind, subject,
occurred_at}` where `subject` is the URN (`worker:<pid>`, `leave_request:<pid>`), signed `X-WPM-Signature: t=<unix>,v1=<HMAC-SHA256
of "<t>.<body>">` with the timestamp inside the signature, no redirects followed, a 10 second timeout. 2xx is delivered; a network
failure, `408`, `429` and `5xx` are retried with a back-off of one minute doubling to a day, ten tries in all; any other answer is a
refusal and is not repeated. The log keeps the HTTP status and a short reason; **there is no column for a body**. *(Since WPM-T372,
WPM-D145: a hire or an ending keeps its handoff `data` in the delivery row, which the schema allows for those three kinds
only and the log does not list.)* Erasure deletes the
deliveries that name the worker. Settings: the secret variables only. **A schedule** is in `src/scheduler.rs` (every minute, WPM-T300). **Run against an independent receiver** (`scripts/check-webhook-flow.py`, WPM-T301): a signed, fresh delivery whose body holds exactly the four fields, a 5xx retried after the back-off and a 4xx not repeated. **Not built:** the other events in the spec's list ("movement": WPM emits no movement event on the
transport); the secret rotated without a gap. An administrator sees the delivery log on the `/webhooks` screen and can replay a chosen
batch of given-up deliveries (WPM-R250, WPM-D198); a replay for a subscription that is off is refused with `422`, so nothing that
was given up is turned into a permanent rejection (WPM-T878).

**Bounded delivery across subscribers (WPM-R151, WPM-D106, WPM-T788, WPM-T837).** A run claims at most 200
deliveries, up to 50 per subscriber. Consider each subscriber's oldest due delivery before taking a second from
any subscriber, breaking ties by due time then delivery ID. Up to 16 subscribers send concurrently, each in order.
A retry stops that subscriber for the run. Another subscriber can use the free slot. The two-minute window for
starting sends includes waiting for a subscription and resolving its host. Release untried claims without counting
attempts. A send has a 15-second budget including name resolution. Claims expire after five minutes if the worker
stops. Sign each delivery at send time. **When a delivery is sent**, the host name is
looked up, a name that leads to an internal address is refused, and the connection goes to the addresses that were checked, so a name
cannot change between the check and the send. A delivered delivery is kept for 30 calendar days and a given-up one for 90 (WPM-D270), by
the daily task `webhook_log_purge`; one still waiting is never deleted by it.

### Decisions

- **WPM-D101 — An agent sees what the caller sees.** The MCP server is an adapter over existing endpoints under the caller's token.
  No tool exists without an endpoint, and there is no service account.
- **WPM-D102 — Provisioning sends employment facts only.** SCIM carries employee number, manager, department, title and active
  state; contact details stay with the person service (WPM-D23).
- **WPM-D288 — What is refused is one body, not one person.** A provider's refusal holds back exactly what was refused. Deactivating
  someone who has left matters more than not repeating a refused request, so it is tried again for as long as they are not
  deactivated; a refused token stops the run and marks nothing.
- **WPM-D106 — Events leave as references.** Webhook and SCIM payloads carry URNs and kinds; a subscriber that needs more reads it
  through the API with its own access.
- **WPM-D270 — The webhook log is kept 30 calendar days, or 90 when a delivery was given up (2026-12-24).** A delivery names the record it
  was about and, for a hire or an ending, the person by reference, so it is not kept for ever. A given-up one is kept longer so that an
  administrator has time to find out why and to replay it (WPM-T517). *Rejected alternative:* a setting for each period, which can be added when a deployer's
  basis needs another one. **The two periods are for the owner to confirm.**
- **WPM-D145 — A hire or an ending tells a subscriber who, by reference** *(proposed 2026-10-30; confirmed by the product owner,
  2026-10-31)*. For `worker_hired`, `worker_terminated` and `worker_retired` the webhook payload gains `data` holding **exactly**
  the keys of `rules::bridge::handoff_data`: `person_ref`, `organization_ref` and `effective_on`, plus `from` and `to` for the two
  endings, and nothing else. Every other kind has no `data`. The signature is unchanged (`x-wpm-signature: t=<unix>,v1=<hex
  HMAC-SHA256 of "<t>.<body>">`). *Why:* a subject of `worker:<pid>` alone does not tell a subscriber which person was hired, and the
  subscriber that needs it (CRM) keys its contacts by `person_ref`; asking it to read WPM's worker record under a token of its own
  for one field is the wide read WPM-D134 and D135 avoid. *Consistent with WPM-D106:* references and a date, no name, number,
  department, pay or any other personal field. *Consistent with WPM-D134:* it is the same handoff the event transport has carried since
  WPM-T355, cut to the same keys. *Rejected:* `data` on every kind (an activation's `from`/`to` says nothing a subscriber needs);
  the whole event `data` passed through (a field added to an event would leave by accident); part of a handoff when the event lacks
  a key (none is sent rather than half). *Cost:* the delivery row keeps the handoff, a `person:` reference, for as long as the
  delivery is kept; it is erased with the worker (erasure deletes the deliveries that name them) and is not shown in the delivery log.

