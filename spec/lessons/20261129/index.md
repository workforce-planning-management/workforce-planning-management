# Lessons from DHCW's roadmaps repository (WPM, proposed 2026-11-29)

> **Status: proposed, not built.** This file is an assessment and advice. Nothing in it changes how WPM behaves today. The ideas
> that survived checking became proposed requirements **WPM-R299–R300**, decisions **WPM-D238–D240** and tasks **WPM-T673–T678**
> in [browser-session-and-key-hardening.md](../../browser-session-and-key-hardening.md), [plan.md](../../plan.md) section AA and
> [tasks.md](../../tasks.md). Each is still the owner's to confirm.

## Where the ideas come from, and what was read

The source is the public repository `DHCW-Digital-Health-and-Care-Wales/roadmaps`, created 2026-11-10. Digital Health and Care
Wales (DHCW) uses it to publish its products' Now / Next / Later roadmaps: a React editor, a static public site, and a FastAPI
service over PostgreSQL 18 that is replacing a Google Spreadsheet. It is not a workforce system, so it is **not a comparator**
and is not added to [COMPARISONS.md](../../../COMPARISONS.md). It matters for another reason: DHCW is the buyer
[supplier-assurance.md](../../supplier-assurance.md) uses as its worked example, and this is how that buyer's own engineers
design sign-in, sessions and tests, written down and reviewed.

**Evidence base, and its limits.** Read on 2026-11-29: the subject lines of the 40 most recent commits (2026-11-25 to
2026-11-28); the full messages and file lists of four of them (`1e15420d`, `b9d63f63`, `1a444938`, `434f3422`); ADR-018 (sign-in
and sessions), ADR-019 (authorisation), ADR-020 (one origin, headers), part of ADR-015 (database); the identity threat model; and
the guide on writing agent instructions. Some long ADR lines were cut when read, so the ADRs were read in part. **No code of that
repository was read or run**; what it "does" is what its accepted decisions and commit messages say. WPM was checked by reading
`spec/`, the UI's server code, `keycloak.rs`, `security.rs` and the test directories, and by search. No WPM test was run.

## Advice, in one paragraph

WPM and the roadmaps repository share a threat: a browser that signs in through an identity provider (Entra, for DHCW) and then
makes state-changing calls with a session cookie. On most points WPM is already level (the headers, the token checks, `oid`
as the person key, the log redaction). On three points the other repository is ahead and the gap is real: **WPM's interface
server accepts a state-changing request on the session cookie alone**, with no proof the request came from its own pages
(WPM-R299); **a provider's key rollover is not picked up until the next hourly refresh** (WPM-R300); and **tests still pause for
fixed times** (WPM-D240). Two more are about WPM's own records: its threat model **leaves session handling out** and marks T14
"not assessed", and its hand-edited "next free ids" line is **wrong today**. Build the same-origin proof first: it is small,
and it closes the one threat row the model leaves open.

## What was checked, row by row

| The roadmaps repository | WPM today (checked 2026-11-29) | Verdict | Here |
| --- | --- | --- | --- |
| A state-changing request needs `Sec-Fetch-Site: same-origin`, or an `Origin` equal to its own where a browser sends no Fetch Metadata; a body must be `application/json`; every other `GET` changes nothing, and a test says so (ADR-020) | The interface server's `/api/proxy/[...path]` accepts `POST`, `PUT`, `PATCH` and `DELETE` for the holder of the `__Host-` session cookie, `SameSite=Lax`, and checks no origin and no content type. `hooks.server.ts` adds none. Threat T14 says "not assessed" | **Gap.** `Lax` keeps a cross-site `POST` from carrying the cookie in current browsers, so this is defence in depth and an old-browser and same-site case, not an open door; but it is the only control, and unproved | WPM-R299, D238, T673 |
| An unknown `kid` triggers one rate-limited refetch with a timeout; keys are kept across a provider outage; an unreachable key set fails closed; tests cover a rollover (ADR-018) | `keycloak.rs` refreshes the key set on a timer (default one hour) and refuses an unknown `kid` (`unknown_kid_is_401`); a refetch failure keeps the current keys | **Gap.** After a provider rolls a signing key, every new token is refused until the next timer, for up to an hour | WPM-R300, D239, T674 |
| Algorithm allow-list, issuer, audience, expiry with a minute's skew | `RS256` and `ES256` only, whatever the header says; issuer, audience, expiry; a maximum token lifetime (WPM-T200) | At parity; WPM adds the lifetime limit. Nonce and `azp` belong to a sign-in client, which WPM's API is not | None |
| Entra: key on `oid`, never `sub` and never email; a token's `tid` does not say which organization a person belongs to; a single-tenant issuer, never `common`; refuse guest accounts (ADR-018) | `oid` required and never replaced by `sub`; tenant issuer; a v1 token refused ([entra-sign-in](../../operations/entra-sign-in.md)). The guide does not say that email is not a key, that `tid` is not an organization, or what to do about guests | **Partly.** The keying is right; the guide is silent on three points a DHCW reviewer will ask about | WPM-T677 |
| `no-store` on everything not public, `nosniff`, `default-src 'none'` on API responses, `frame-ancestors`, HSTS, opener, referrer and permissions policies (ADR-020) | `security.rs` and `security-headers.ts` set `no-store`, `default-src 'none'; frame-ancestors 'none'`, referrer, permissions and opener policies, and HSTS | At parity on what was read. **Not checked:** how the API treats the `Host` header, whether the interactive docs route is off in production, Trusted Types | None |
| The OIDC `code` and `state` reach request logs, accepted because both are single-use and log access is restricted (ADR-018) | `request_log.rs` replaces the framework's logger because that one records the whole URI with its query (header comment read; not run) | At parity, probably ahead; not verified by running | None |
| A STRIDE threat model flow by flow; every row has one of five dispositions, and `Mitigated` cites a standing test; a public design model beside a private record of ratings and unfixed gaps; sign-off in phases before real data (threat model) | [A STRIDE table](../../governance/threat-model.md) with a control and a gap per row. It **leaves session handling out** (section 5). Rows say "as built" but do not cite the test that keeps them true | **Partly.** The shape is right; the scope has a hole exactly where the one real gap is | WPM-T675 |
| Fixed pauses are banned in tests by a lint rule; tests wait on an event, a faked clock or the promise itself (`1e15420d`) | Fixed pauses remain: `tests/chaos.rs` (300 ms, 250 ms), `tests/requests/audit_chain.rs` (a 20 ms hold), the UI's `skills.spec.ts` and `pay-range.spec.ts` (`waitForTimeout(300)`) and `role-picker.test.ts` (a 300 ms timer) | **Gap, small.** Each is a flake waiting for a slow machine | WPM-D240, T676 |
| Guides are a rulebook, not a record of work; a check enforces their size and that they cite no record id; a retro closes the ways a rulebook grows (`b9d63f63`, authoring guide) | `AGENTS/spec-driven-delivery.md` carries a hand-edited paragraph of ids that has gone stale before. It says the next free task is WPM-T666; tasks run to WPM-T672. The same drift was found and fixed on 2026-11-24 | **Gap, and a recurring one.** A number that a script can count should not be typed | WPM-T678 |
| PostgreSQL 18 with forced row-level security per tenant, definer roles, a permission catalogue in code, single-use invitations, guarded identity linking (ADR-015, 018, 019) | One deployment, one database (WPM-D220); the reference policy and the need-to-know guard; identity belongs to the provider | **Not taken.** A different architecture on purpose. Nothing here fits WPM without breaking WPM-D220 | None |
| Two languages, Cloud Run in `europe-west2`, edge rate limits, no real data in an environment without the load balancer, a phased cyber sign-off before real data | 53 locale folders, Welsh among them; the host is the deployer's; the readiness gates ([cutover-readiness](../../cutover-readiness.md)) | Signals about what DHCW's reviewers expect; used for the supplier-assurance row below | WPM-T677 |

**Two checks that came out clean.** Multi-factor sign-in: both projects leave it to the provider and neither relies on an `amr`
claim (WPM-R269). Response headers: no difference found.

## Sequencing

1. **The same-origin proof** (R299, T673): small, and it settles T14.
2. **Key rollover** (R300, T674): one pure function with an injected clock, and a real availability fault.
3. **The threat model's session rows** (T675), once 1 has landed, so each row can cite its test.
4. **Reading the Entra points against primary sources** (T677), with WPM-T574.
5. **Fixed pauses** (D240, T676) and **generated ids** (T678), whenever there is a quiet hour.

## Questions for the owner

1. **Public gaps. Decided 2026-11-30: private-first now** ([SECURITY.md](../../../SECURITY.md) §6). The question as asked: The roadmaps repository's rule is that a newly found, exploitable gap in accepted or deployed code is reported
   to the owner privately first, never in a commit, pull request or review thread, and its public model carries no severity
   scores. WPM's model publishes its gaps openly, and **this change publishes the same-origin gap**. The advice is to keep WPM
   open while it is demo software on synthetic data (the path to production says so) and to adopt the private-first rule from
   the day any deployment is known to hold real data. Decide which, and where it is written (`SECURITY.md`, the model).
2. **`Lax` or `Strict`.** The same-origin proof is the control either way. Should T673 also try `SameSite=Strict`, as ADR-018
   does? The advice is yes, only if the sign-in return still works, and to keep `Lax` if it does not. WPM's sign-in return is a
   cross-site navigation into `/signin/sso`, which is why the other repository lands its callback on a static page and then asks
   who the person is.
3. **The rulebook test.** Adopt "could a competent agent arrive at this by reading the code and docs the task already takes
   them through? If so, leave it out" for `AGENTS/`, with a check (T678)? The advice is yes for the ids and the status
   narrative, and no for the rest until someone shows the guides are too long.

## Risks

- **A guard that breaks a legitimate client.** The proxy serves only the interface's own pages today; a script that posts to it
  would be refused. That is intended: such a client calls the API with a bearer token.
- **A refetch is a fetch.** An attacker who sends many tokens with random `kid`s must not make the service fetch each time;
  hence one fetch per cooldown, shared (WPM-D239).
- **Copying a number.** The cooldown and timeout in D239 are WPM's choices, not figures taken from the source.

## Limits of this advice

One repository, four days of commits, read through its decisions and commit messages, not its code. Its decisions are
accepted by its owner, not proved by use: the repository's own threat model says the design is for review before any hosted
deployment. Nothing shows that its controls work. WPM's gaps are found by reading; none is demonstrated by an exploit, and none
was attempted.

## Addendum, 2026-11-30: the commits of 2026-11-29 and 2026-11-30

Read from commit messages and file lists only: eight more changes (`668330fe`, `0946e51a`, `64b262e2` and their retros). No code read or run. Two
points are new for WPM, and a third is a note.

- **A full-stack test with sign-in on** (`64b262e2`, their CHO-061): their CI had tested the editor against a fake API and the API without the editor,
  "never the two together", so they added a job that runs both on a fresh database with a local mock identity provider. WPM has the same gap: the live
  Playwright config runs with `REQUIRE_AUTH=0` and no workflow runs it, so the exchange, the proxy and enforcement are never run together. **WPM-T679.**
- **Whose session is this tab?** (`668330fe`, `0946e51a`): their editor asserts the person on a signed-in write, checks on tab focus whether someone
  else has signed in and drops held work if so, and tells an ended session from a failure. WPM's cookie is shared by every tab and its UI maps a `401`
  to one generic message. **WPM-R301, WPM-D241, WPM-T680.**
- **Note:** a test that fakes every timer can stall jsdom's frame loop, because it runs frames on `setInterval` (`0b6aa5e7`); relevant when WPM-T676
  touches `role-picker.test.ts`.

## Addendum, 2026-12-02: the commits of 2026-11-30 to 2026-12-02

Read on 2026-12-02 from commit messages and file lists, plus ADR-021 and the start of the public hosting runbook in full: about 25 changes
from `5b3af0d7` to `45affea8`. **No code was read or run**, and nothing was run on WPM; the WPM facts were found by search (`grep` over `src`,
`config`, `spec`, the workflows and the migrations). The repository's own GitHub API was read unauthenticated, because the organisation's
single sign-on blocks the CLI.

| What they did | WPM today (checked 2026-12-02) | Verdict | Here |
| --- | --- | --- | --- |
| `1c485705` (CHO-049): every database wait bounded (statement 10 s, lock 5 s, dropped path 10 s, pool wait), expiry is `503` `service.unavailable`, the purge runner keeps the network limits only | No such setting found; row locks added by T683 can wait without end | **Real gap** | T686, R307 |
| `94811e12`, ADR-021: deploys run in the cloud with no stored key; an image is promoted by digest, never rebuilt, provenance verified first; the owner approves each promotion in a gate outside GitHub, because agent sessions hold the `main` bypass so "neither a GitHub approval nor a push alone proves a human chose to release" | `release.yml` signs, attests and verifies, and its `verify` job needs the tagged commit to be on `main`, but whoever can push to `main` and push a `v*` tag publishes; no environment gate | **Real gap** | T687, R308 |
| `4d4a85ad` (CHO-067): the non-`Secure` local cookie only when the environment is explicitly `local`, off the cloud, loopback origin | `isLocalHttp` is false in production and with an https public URL, true for any other loopback `http` address | **Partly**: tightened already, but a negative rule | T688 |
| `45affea8` (CHO-068): a public hosting runbook that names steps and classes of control but holds no project, organisation or account identifier; a search over the changed files, the commit message and the PR body before committing | A private-first rule for exploitable gaps (SECURITY.md §6), no scan for identifiers | **Gap** | T689, R309 |
| `b5909359` (CHO-064): routines in checked `.sql` files, a database image with a pinned `plpgsql_check`, every routine checked in a rolled-back transaction | Eight migrations define functions; the test image is stock | **Optional** | T690 |
| `a28610ef`: a hung test ends after 120 s; raw sockets bounded | Jobs have `timeout-minutes`; no per-test limit | Not adopted: a job limit bounds a hang, at the cost of a slow failure | none |
| `728ad266`: a retro adds a check only for a slip that reached the default branch or recurred | The open owner decision on a rulebook test for `AGENTS/` | A fact for that decision, not a task | none |
| `395a79ec`, `5eb8b0d8`, `20542ccb`, `f0d61adb`, `026b50ae`, `6b1a8f22`, `44467dcb`, `bc2f3e32`: tenant-owned roadmaps under forced row-level security and change sets, `{en, cy}` on the wire, typed route constructors, worktree reaping, CI skipping for skills, a second-opinion skill, a healthcheck interval | One deployment, one database, locale files as content; nothing to adopt | Not applicable | none |

Two more notes. ADR-021's rule that real data never precedes purges, security-event export and alerting matches WPM's
[path to production](../../../locales/en-001/path-to-production/index.md), and WPM-T669 (replay copies purged on a schedule) is one of those
purges. And ADR-021 records its owner's decisions with dates; the three here (deadlines, approver, the checked image) are left for the owner in
the same way.
