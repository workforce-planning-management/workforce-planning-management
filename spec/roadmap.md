# Roadmap

Beyond the queue in [tasks.md](tasks.md) (WPM-T1 to WPM-T388 as of 2026-10-30; the open and part-done
tasks there, and the proposals in [plan.md](plan.md), are not repeated here). Items are grouped by
whether a decision, a dependency or just time stands in the way.

## Deferred by decision

None open. *Employee expense claims* — the one table-stakes gap in the
open-source HR comparison — was deferred on 2026-10-05 and **delivered on
2026-10-07** ([expense-claims.md](expense-claims.md), WPM-T97). Its follow-ons
(approved claims into a payroll run, receipt files, mileage and per-diem rates,
category limits) are listed there under "Not done".

## Next candidates (from the benchmark scan, `.sota/last-scan.json`)

- Grievance / helpdesk ticketing; job-offer terms (the requisition has an
  `offer` state but no offer document); employee referrals; push notifications to the mobile apps (the apps
  themselves were proposed 2026-11-23, [mobile-apps.md](mobile-apps.md)); geofenced / biometric clock-in; swap-style requests for other
  rota-like bookings.

## Later: from the lessons of an independent review (2026-11-24)

Each becomes its own requirement when a deployer asks ([the lessons](lessons/20261124/index.md), ideas 11 to 17; the first ten are
[WPM-R288–R298](leadership-continuity-and-reorganization.md)).

- **Protected time for professional leads:** planned hours on the role's assignment and the hours released, as two facts; roles
  with none planned; a group may name its lead roles.
- **Early leaving:** leavers within a set time of joining, by unit, with the floor, beside the resignation reasons (WPM-R127).
- **Change load:** active initiatives that reach one department in one month, as a number and a list, with no threshold.
- **Plans seen by those who deliver them:** before a plan becomes `active`, which units were asked, when, and what changed.
- **Decisions explained:** an announcement template (what was decided, why, what changes, what stays, what is not yet known, and
  when it will be said). Receipts stay counts (WPM-D35).
- **Recognition:** a thank-you from any worker to a team, public by choice, with no points, counts or ranking.
- **Not a candidate:** holding concerns or grievances of the speaking-up kind (WPM-D232); a directory of routes is WPM-R298.

## Follow-ups on delivered work

- **Notifications:** outbound delivery (email/push over the upstream person
  service's contact details — in-app is delivered; WPM-D23 keeps contact details
  out of WPM); a reminder for unread announcements; a reminder when a leaver's
  last day is near.
- **Skills and training:** gaps against a *next* role (promotion readiness);
  ESCO role requirements; trends over time; course prerequisites, cost and
  availability; the upstream course catalogue; booking a place.
- **Joiners and leavers:** requisition and appraisal ownership in the handover;
  automatic start of the handover on the last day; returning to work.
- **Dashboards:** drill-down to the underlying rows; a date-range control on the
  trend line; other screens sized for other devices.
- **Localization:** a native-speaker review of every translation; exercising the
  Sveltia CMS end to end with a GitHub login; publishing the `<repo>.github.io` site (see
  [github-pages-site.md](github-pages-site.md) — published 2026-11-04, WPM-T399).
- **Auth:** the Keycloak, Entra and enforcement suites run in CI (`.github/workflows/ci.yml`); a
  caller in two organizations is not covered by the people-impact tests (WPM-T361).
- **Cross-app bridges:** PPM's sender and puller and CRM's webhook receiver and lean-list import have
  not been run against WPM; the capacity view does not yet show an ignored local figure as "entered
  here" (WPM-D140); see "Not done" in [cross-app-bridges.md](cross-app-bridges.md).

## Still on the original list

- **`employed_by` edge emission** — write the registry's cross-service link on
  hire/termination ([integrations.md](integrations.md)).
- **Payroll payment execution** — bank-file (BACS/SEPA) export; real statutory
  tax tables per jurisdiction.
- **Vendor integrations** — e-signature, background-check and job-board
  providers behind the onboarding/requisition checklists.
- **Compensation reviews** — salary-change workflows with approval chains.
- **Multi-org / group payroll** — consolidated reporting for a corporate group.
- **WPM ↔ PPM bridge** ([WPM-D55](design.md): scheduling lives in PPM) — **built on WPM's side
  2026-10-28 to 2026-10-30** as the pool link, peer demand and supply, the what-if and people impact
  ([cross-app-bridges.md](cross-app-bridges.md)); allocations of named WPM employees in PPM are not
  planned (a bridge carries counts, WPM-D134).
- **Adjustment review cadence**, **DSE re-assessment scheduling**,
  **360 → development-plan linking**.

## Delivered since the original roadmap

People analytics over the arithmetic dashboards (WPM-T44 metrics, T69
insights, T83–T85 CEO dashboard), the on-call rota, the employee directory,
skills gap analysis and training time, joiners and leavers, and the
announcement feed; then the plan's sections A to O (Phases 12 to 23: delivery
capacity, production readiness, programmes and the contingent workforce,
operations, SFIA, unions, self-service, regulatory reporting, outbound
webhooks), the cross-app bridges, and the first worldwide tasks (money, dates,
numbers and plural rules in the page's locale).
