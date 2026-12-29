# Workforce Planning Management — SvelteKit front-end

The browser client for the
[JSON API sibling](../workforce-planning-management-service-with-rust/):
HR, manager, and employee self-service views over the full
employment lifecycle — hiring boards, onboarding, time and leave,
rotas with working-time and ergonomic-issue panels, the employee
record and org chart, wellbeing prompts and the anonymous pulse,
reviews and 360° appraisals, notifications, reasonable adjustments,
training and learning, succession, payroll runs, salary
benchmarking, and the privacy/retention admin area — and, since the original
delivery, workforce metrics and insights, an employee directory, an on-call
rota, announcements, skill gaps with a training plan, joiners and leavers, and a
**one-screen CEO dashboard** sized for an iPad.

> ⚠️ **Demo software, not yet ready for production use** ([the path to
> production](../locales/en-001/path-to-production/index.md)); synthetic data
> only. See [spec/regulatory](../spec/regulatory.md).

**Status (2026-10-30):** the original demonstration through WPM-T97, and the
UI of the later tasks in [../spec/tasks.md](../spec/tasks.md) (57 pages).
`pnpm lint` and svelte-check clean (0 errors, 0 warnings); **308 vitest and 335
Playwright tests** pass, 19 skipped (`page.route`-stubbed — runs without the Rust
service); the production build is green. Quick start: `pnpm install && pnpm dev` (expects the API
sibling on :1241; `pnpm test` / `pnpm exec playwright test`; `pnpm run coverage` measures both together and fails below 95.75% of lines, WPM-T803).

## Environment variables

Server-side only (`src/lib/server/config.ts`); the browser never
sees these — every request goes through the same-origin BFF proxy.
See `.env.example`.

| Variable | Default | Meaning |
| --- | --- | --- |
| `WORKFORCE_PLANNING_MANAGEMENT_API_URL` | `http://localhost:1241` | workforce-planning-management root URL (no `/api`); the proxy forwards `/api/proxy/x` to `<root>/api/x` |
| `AUTH_API_URL` | `http://localhost:1241` | authentication-service base URL — magic-link login + session→PASETO exchange |
| `APP_ENV` | _(blank)_ | the environment's name. `pnpm dev` and the Playwright configs set `local`. The session cookie that is not `Secure` on plain `http://localhost` is used **only** when this is `local`, `development`, `demo` or `test`; blank, `staging` and `production` always get the host-locked `Secure` cookie (WPM-T688) |
| `WORKFORCE_PLANNING_MANAGEMENT_PUBLIC_URL` | _(blank)_ | public address of this site for `/sitemap.xml` and `/robots.txt`; blank = the request origin (set it behind a proxy). It is also the origin a state-changing proxy request must come from (WPM-R299). **Required when `APP_ENV=production`**: the build and the server refuse to start without it, so set it where the build runs too |

Both default to the same port because every family service defaults
to `:1241`; point them at distinct ports/hosts when running the
auth service and this service side by side.

## Stack

SvelteKit 3 · Svelte 5 runes · TypeScript strict · SPA mode with a
same-origin BFF proxy (session cookie → short-lived PASETO; no token
in browser JS) · **25 content locales under `/<locale>/` routes** (e.g.
`/en-001/workers`, `/cy-001/workers`; `/en/…` redirects to `/en-001/…`) with
strings as content in `content/locales/<locale>/ui.json` edited through
**Sveltia CMS** at `/<locale>/admin/` · Lily Design System (headless +
ThemePicker + LocalePicker) · inline-SVG charts following the data-viz method ·
vitest + Playwright (`page.route`-stubbed).

### Sitemap and robots.txt

`/sitemap.xml` is generated per request: every public page (`/`, `/tour`,
`/signin`) in every locale — 25 × 3 URLs — each with `hreflang` alternates for its
sibling locales and `x-default` → `en-001` (a `<language>-001` locale is its bare
language; `en-gb` is `en-GB`). `/robots.txt` names it and keeps crawlers off the
API, the CMS and sign-out. Signed-in pages are never listed (they redirect to
sign-in); the list of public pages is shared with the sign-in gate
(`src/lib/publicPages.ts`), so the two cannot drift. Code: `src/lib/sitemap.ts`
(pure, unit-tested) and the two `+server.ts` routes.

### Localization in practice

```sh
pnpm dev                         # then open /en-001/ , /cy-001/ , /de-001/ …
pnpm cms-config                  # regenerate static/admin/config.yml from en-001
pnpm cms-config:check            # fails if it is stale (a unit test does too)
```

A new UI string goes in `content/locales/en-001/ui.json` **and** every other
`-001` locale (the parity test fails otherwise); regional locales (`en-gb`,
`en-us`, `de-de`, `es-es`) hold only overrides. Use `t("key")` for text,
`tp("key", { n })` for server-derived text with `{n}` placeholders, and
`l("/path")` for every internal link so the locale prefix is kept. See the
[locales spec](../spec/locales-for-global-sharing-with-svelte/index.md).

## Views

| Area               | Views                                                                       |
| ------------------ | --------------------------------------------------------------------------- |
| Talent acquisition | requisition board (Lily kanban), application pipeline, candidate pool, onboarding tracker |
| Workforce          | team approvals, department rota, working-time flags, ergonomic issues       |
| HR core            | employee list (Lily data grid) + profile (masked salary unless entitled), org chart, benefits |
| Wellbeing          | `/wellbeing`: entitlement rules + aggregate uptake & conversion + pulse results; `/privacy`: retention report + sweep |
| Development        | review panel, `/learning` (skills matrix, analytics, paths), `/mentorship`, succession + gap report |
| Payroll            | run screen (draft → calculated → approved), payslips, benchmarking table    |
| People and cover   | `/directory` (search; away / covered by / on call), `/rota` (on-call rotation, swaps, swap requests), `/announcements` (feed, editors' post form), emergency contacts + backups + my on-call on the profile |
| Skills and training | `/skill-gaps` (workforce gaps, training time, catalogue editor), "My skill gaps" + training plan on the profile, `/skills`, `/roles`, `/planning`, `/groups`, `/cpd` |
| Joiners and leavers | `/movements` (open records with progress), `/movements/{pid}` (dated checklist, last-day handover, audit trail) |
| Leadership         | `/ceo` (six tiles, one screen, no scrolling — 2160 × 1620 px, an iPad 9th gen), `/metrics` (shared metrics + insights, period picker) |
| Self-service (profile) | my record + payslips + leave + reviews, wellbeing prompts, pulse card, notifications, my 360 requests, 360 panel, ergonomics checklist, reasonable adjustments, "Download my data", erase (terminated only) |

The employee **profile page is the self-service hub** — most
per-person features surface there as panels; masked fields render as
first-class masked states (an em dash / "Hidden"), never as errors
or fake zeros.
