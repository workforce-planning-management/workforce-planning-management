# Browser session and signing-key hardening (proposed 2026-11-29)

> **Status: in progress.** Requirements **WPM-R299–R301**, decisions **WPM-D238–D241** and tasks **WPM-T673–T680**
> (T673–T676 and T678 are partly built; T677 is open — see [tasks.md](tasks.md)). Remaining open decisions are the owner's to confirm. The assessment and the evidence are in
> [lessons/20261129/index.md](lessons/20261129/index.md); read its "Evidence base" first, since no code of the source was run.

Two faults in how WPM treats a signed-in browser and a provider's keys, and one rule for tests. The interface server
(`workforce-planning-management-ui-with-svelte`) holds the session in an `HttpOnly`, `Secure` `__Host-` cookie and calls the API
with a short-lived token it exchanged for it ([auth.md](auth.md), WPM-T18, WPM-T264). The API verifies tokens statelessly against
the provider's published keys ([auth.md](auth.md), WPM-R72).

## Requirements

### WPM-R299 — A state-changing request through the interface server proves it came from the interface

The interface server's API proxy (`/api/proxy/…`) changes data on the strength of the session cookie. It must also see proof that
the request was made by one of its own pages.

- A request whose method is not `GET` or `HEAD` is served only if its `Sec-Fetch-Site` header is `same-origin`, or, when the
  browser sends no Fetch Metadata, its `Origin` header equals the interface's own origin. Anything else, including both missing,
  is refused with `403` and a code that names neither header's value. A script that is not a browser calls the API with a bearer
  token, not this proxy.
- The interface's own origin is `WORKFORCE_PLANNING_MANAGEMENT_PUBLIC_URL` when set, and otherwise the origin of the request URL
  as the adapter derives it (the adapter's `ORIGIN` setting; forwarded headers only if the deployer turns them on). It is never
  read from a request header by this code. **The public URL is required when `APP_ENV=production`** (the API's own switch):
  the interface's settings refuse a blank one at build and at start, and refuse any value that is not an http or https address,
  in every environment (decided by the owner, 2026-11-29).
- A request body must carry the content type its route declares; the default is `application/json`. A body of any other type is
  refused with `415` before it is forwarded.
- **Every `GET` and `HEAD` the interface serves changes nothing**, and a test walks the route table to say so. The single-use
  sign-in return is the one `GET` that sets a session; it is bound by its own single-use code, and T673 records where that
  binding is checked. Starting single sign-on also leaves a mark that a sign-in was begun, which is no session.
- **A sign-in return is taken at once only in the browser that asked for it (WPM-D314).** In any other browser the interface
  spends nothing and asks first; only its own button, a form that another origin cannot post, goes on.
- A demo session obeys the same rule.
- A refusal writes one log line with the request id and the method and path, and no header values.

*Acceptance:* a matrix test over `same-origin`, `same-site`, `cross-site` and `none` for each of `POST`, `PUT`, `PATCH`, `DELETE`
and `GET`; the same over `Origin` alone; a browser test in which a form on another origin posts to the proxy and is refused with
the session cookie present; a mutation check (removing the guard fails the matrix).

### WPM-R300 — A provider's key rollover does not stop sign-in

When a token names a `kid` the verifier does not hold, the verifier may fetch the provider's key set again, **at most once per
cooldown, shared by every caller that is waiting**, then decide. It never fetches on a timer's schedule alone.

- If the refetch finds the `kid`, the token is verified against it. If not, the token is refused with `401`, and no further fetch
  happens until the cooldown ends.
- A failed or slow fetch (timeout, non-success status, a body that is not a key set) **keeps the keys already held** and refuses
  the token. An empty key set is never stored over a good one.
- A redirect is never followed, as today. The periodic refresh stays.
- The algorithm allow-list and the claim checks (WPM-R72, WPM-T200) are unchanged and apply after the key is found.
- Both key backends are covered: the OIDC one (`keycloak.rs`) and the PASETO key URL ([auth.md](auth.md)).

*Acceptance:* with an injected clock and a fake key source: a rollover (old key, then a token signed by a new `kid`) verifies
after one fetch; fifty concurrent tokens with one unknown `kid` cause one fetch; a thousand tokens with random `kid`s cause one
fetch per cooldown; a fetch that fails keeps the old keys and refuses the token; a cooldown that has not ended refuses without a
fetch. Fixed pauses are not used (WPM-D240).

### WPM-R301 — A tab knows whose session it holds, and a change of person discards held work (proposed 2026-11-30)

The interface's cookie is shared by every tab of a browser. A tab left open as one person must not act as another.

- The interface server tells a page who the session is for (the person's pid, never more). A page that is going to change data sends
  the pid it believes it is. The proxy refuses a state-changing request whose pid differs from the session's, with `409` and a code
  that names neither pid.
- When a tab regains focus it asks who the session is for. If that is not who the tab was loaded for, the tab says so, drops unsaved
  form input, and offers sign-in again; it shows no data of the first person after that.
- A session that has ended is told apart from a failure: a `401` from the API after a good exchange says "your session has ended"
  with a way to sign in again (a new tab keeps held work), not the generic refusal.
- A session near its end offers "stay signed in" only if the identity provider can extend it; otherwise it says how long is left.

*Acceptance:* a unit test of the pid check (match, mismatch, no pid sent); a browser test with two tabs of one context, the second
signing in as another person, the first's next save refused and its form emptied; a mutation check (the check removed fails both).

## Design decisions

### WPM-D238 — The same-origin proof is the control; the cookie's `SameSite` is the second layer

A cookie's `SameSite` setting is not enough alone: a host on the same registrable domain is same-site and not same-origin, and
some browsers send no `Sec-Fetch-Site`. So WPM-R299 does not lean on the cookie. The cookie stays `Lax` until T673 shows that
`Strict` leaves the sign-in return working (the return is a cross-site navigation; a `Strict` cookie is not sent on it). The
source repository records the same reasoning in its ADR-020. **Rejected:** a per-session anti-forgery token, which adds stored
state to get a result Fetch Metadata and `Origin` already give. The framework's own origin check (SvelteKit 3.4.1, read 2026-11-29) applies only to a form content type or a missing content
type, and not in development; an `application/json` request passes it, so it covers `/signout` and the sign-in form and does not
cover the proxy.

### WPM-D314 — A sign-in return in another browser asks first (2026-12-31)

A link or code is single-use, but it did not say who asked for it, so somebody could send another person a link to the
sender's own account and have them sign in to it without noticing. Asking for a link, or starting single sign-on, now leaves a
cookie for an hour (`__Host-`, httpOnly, naming nobody); the return is taken at once where it is present, and otherwise the
page asks before anything is spent, because a mail link is often opened on another device. **Not done:** a value tied to the
one link, which needs the authentication service to carry it back; the mark proves only that some sign-in was begun here
within the hour. The owner may change this, for example to refuse the other browser outright. **Rejected:** refusing it (it
would break reading mail on a phone).

### WPM-D239 — A key refetch is bounded, shared and fails closed

An unknown `kid` is attacker-controlled input, so it must not become a request to the provider. The cooldown, the timeout and
the shared fetch bound it. The starting values are WPM's own and are settings: a **cooldown of 60 seconds** and a **timeout of 5
seconds**, to be set from what a real provider's rollover looks like (T674). A provider outage then costs new sign-ins only, as
today, and never the sessions already open.

### WPM-D240 — A test waits on a state, never on a time

A test waits for an event, a change in what it can observe, a faked clock, or a promise. It does not sleep for a fixed time. A
bounded poll that checks a state (a loop with a timeout that asks "is the key loaded?") is a wait on a state and is allowed.
Where a test must hold something open on purpose, as `audit_chain.rs` holds a transaction so writers overlap, the hold is a named
exception with its reason beside it. A test that asserts that something did **not** happen waits on a positive signal that comes
after it (the next response, a sentinel write), not on a pause. A lint rule enforces this, with the exceptions listed in the rule
and not scattered.

### WPM-D241 — The person is asserted on a write; the page is told who it is, and no more (proposed 2026-11-30)

A shared cookie cannot say which tab acted, so the write says. The pid is already known to the signed-in person, so telling the page it
adds no disclosure. **Rejected:** a per-tab session (it changes sign-in for every user); a fixed-interval poll for the person (a focus
event and the write's own check are enough, and a poll is a timer a test must wait on, WPM-D240). The source repository's editor does the
same two things (its commits #357 and #361); read through commit messages only, not run.

## Tasks

[WPM-T673–T680](tasks.md): the same-origin proof (T673); the key refetch (T674); the threat model's session rows (T675); the fixed
pauses and their lint rule (T676); the Entra guide and the supplier-assurance row (T677); generated ids and the guides as a
rulebook (T678); a full-stack test with sign-in on (T679); the person asserted on a write and session expiry told apart from a failure (T680).

## What this deliberately does not do

- **No change to the API's bearer-token model.** The API does not use cookies, so the proof is the interface server's.
- **No session store, no linking, no invitations.** The source repository's server-side sessions, identity linking and
  invitations belong to an application that owns its people; WPM's identity belongs to the provider (WPM-D220, WPM-D222).
- **No tenant row-level security.** WPM is one deployment, one database (WPM-R277, WPM-D220).
- **No new multi-factor rule.** WPM-R269 stands: the provider enforces it.
