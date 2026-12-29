# Workforce Planning Management front-end — edition spec

Stack-specific specification for the Svelte edition. The
**cross-cutting spec at [`../../spec/`](../../spec/index.md) is the
single source of truth**; this file adds only what is specific to
this edition.

<!-- PRO-H8, 2026-08-28: removed the stale "grows topic files ... as
     WPM-T18/T19 land" promise — WPM-T18/T19 delivered 2026-07-18 and
     the whole T20–T36 front-end run delivered through 2026-07-25
     (spec/tasks.md) with no topic files (routes/components/i18n)
     ever split out; this index.md stayed the single edition-spec
     file throughout, by outcome rather than by plan. -->

## Stack

SvelteKit 3 · Svelte 5 **runes only** · TypeScript strict · SPA
mode + same-origin BFF proxy · vitest + Playwright. Copy-adapt from
the sibling family front-ends (drift-accepted; the
project-portfolio-management front-end's operational views, i18n,
and `money()` are the closest source). BFF auth per
[../../spec/auth.md](../../spec/auth.md).

## Edition-specific decisions (so far)

- **Compiler diagnostics** (WPM-T855). Local and CI runs of `pnpm check` must
  fail on warnings as well as errors. Use derived declarations for reactive
  template values, class attributes for conditional styling and the SvelteKit
  form attachment for progressive enhancement.

- **Personas shape navigation, policy shapes data**: the same routes
  serve employee/manager/HR/payroll; what renders depends on what
  the API returns (masked fields render as first-class masked
  states, not errors).
- **Content locales served under `/<locale>/` routes** (WPM-R50, WPM-D37):
  strings are content in `content/locales/<locale>/ui.json` (edited through
  Sveltia CMS), the URL carries the locale (one full-code address each; a bare language is not forwarded), regional
  locales hold overrides only. See the
  [locales spec](../../spec/locales-for-global-sharing-with-svelte/index.md).
- **Money**: minor units + ISO-4217 in, one locale-aware `money()`
  out; no client-side float arithmetic.
- **No client-held tokens**: mutations via server routes (session
  cookie + CSRF).

## Edition-specific implementation notes (as landed)

- **Catalogue checks** (WPM-R50). The [locale tests](../tests/unit/locales.test.ts)
  check every key in each `-001` catalogue and compare `static/admin/config.yml`
  with the output of `pnpm cms-config`. Regional catalogues may hold a subset.
- **Layout**: `src/hooks.ts` (locale `reroute`), `src/hooks.server.ts`
  (session, unprefixed-path redirects, `<html lang dir>`),
  `src/lib/{locales.ts,i18n.svelte.ts,ceo.ts,api/{client,types,wpm}.ts,
components/*,server/*}`, `content/locales/*/ui.json`, `scripts/cms-config.mjs`,
  `static/admin/`, routes per the README table;
  the proxy strips cookies, stamps `Accepts-version: 1.0`, and
  carries the session→PASETO exchange seam.
- **Masked money**: `money(null, …)` renders an em dash and the
  employee list/profile render `common.masked` — never a fake 0.
- **Testing**. Vitest checks money formatting, locale parity, routing, the CMS
  configuration, the API path map, and dashboard helpers. Playwright runs against
  `vite preview` with a stubbed API. The [live suite](../tests/live/README.md)
  exercises a running service separately. The [generated status](../../spec/implementation-status.md)
  lists declared test and locale counts. The [testing specification](../../spec/testing.md)
  records measured coverage and its minimum.

- **Lily Design System** (WPM-R247). On installation,
  [sync-themes.mjs](../scripts/sync-themes.mjs) copies the installed Lily
  stylesheets to `static/assets/themes`. The [theme tests](../tests/unit/themes.test.ts)
  check the picker catalogue against the installed package. The app stores
  the choice in `mxi.wpm.theme` and sets `lang` and `dir` itself.

- **Self-service and worker records**. A person opens their own record at
  `/me`. Personal details, goals, development reviews, and payslips have
  routes under `/me`. The worker profile at `/workers/[pid]` shows the panels
  the caller may read. See [self-service](../../spec/self-service-and-worker-requests.md).

- **Dashboards and charts** (WPM-R48): `/ceo` is sized for an iPad (9th
  generation), 2160 × 1620 px = 1080 × 810 CSS px @2×, in `em` off the
  viewport's short side; charts are inline SVG following the data-viz method
  (one 2 px series, direct label, hover/touch crosshair, a visually hidden
  table, light and dark tokens). Component-local classes are `cx-`-prefixed
  because `.tile` / `.hero` are global.
- **Links keep the locale**: use `l("/path")` (or `localePath`); `goto` too.
- The [route tree](../src/routes/) includes the locale-aware `/admin` shell.

## Delivery

WPM-T18/T19 **delivered 2026-07-18**; the front-end halves of
WPM-T20–T36 **delivered 2026-07-20 → 2026-07-25**; every later task
(WPM-T37–T97) lands its UI beside its API — see
[../../spec/tasks.md](../../spec/tasks.md).
- [x] **WPM-T37: `/verify` crashed with a raw 500 when the authentication service was unreachable.** *(resolved 2026-09-06.)* `src/routes/verify/+page.server.ts` called `await verifyMagicLink(fetch, token)` with no `try`/`catch`. A network-level failure (the authentication service unreachable, timed out, connection reset) makes `fetch` throw rather than resolve — uncaught, that propagated out of `load` and SvelteKit rendered its generic 500 error page instead of this route's own friendly UI. The same bug class was found and fixed first in `place-front-end-with-svelte` (T-26) and `thing-front-end-with-svelte` (T-23); ported here.
  - **Resolved.** A `try`/`catch` around the call, a new `"serviceUnavailable"` error variant, and its message in `+page.svelte`.
  - **Acceptance:** `tests/unit/verify.test.ts` (new) unit-tests the `load` function directly — pinning `missingToken`, the new `serviceUnavailable` (fetch rejects), and `invalidToken` (non-ok response) branches — verified to fail with the `try`/`catch` reverted and pass with it restored. Three-part change: spec (here) + code + test.
