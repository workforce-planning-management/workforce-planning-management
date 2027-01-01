# ITIL (Version 5) public terminology map (WPM-R258, WPM-D100, WPM-D213, WPM-T569)

This page records how Workforce Planning Management (WPM) maps public ITIL
(Version 5) terms by name to WPM's requirements and endpoints.

## Access and licensing note

Under `WPM-D100` and `WPM-D213`, **no licensed ITIL text is copied or stored in
this repository**. Access to PeopleCert Plus licensed practice guides (the 34
ITIL practices) was **not available** when this mapping was written
(2026-12-30); accordingly, this document maps **only** the terms that appear in
publicly accessible material cited in
[spec/workforce-planning-and-scenarios.md](../spec/workforce-planning-and-scenarios.md)
(the public PeopleCert *ITIL AI Governance (Version 5)* certification overview:
product management, service management, operations, transformation, value
streams, and AI governance).

ITIL is a registered trademark of PeopleCert. Naming a term here indicates how a
deployer using ITIL vocabulary can locate the corresponding WPM capability; it
does not claim certification or reproduce practice definitions.

## Term-by-term map

| Public ITIL term | Where WPM uses it | Requirements & endpoints | What WPM deliberately leaves outside WPM |
| --- | --- | --- | --- |
| **Product** | First-class demand source URN (`product:<id>`) on monthly capacity claims, start checks, what-if checks, per-person allocations, and pool-level actuals. | `WPM-R258`, `WPM-R260`, `WPM-R275`; `PUT /api/programme-demands`, `POST /api/capacity/start-check`, `POST /api/capacity/what-if`, `PUT /api/capacity/actuals` | Product backlogs, roadmaps, velocity, story points, and product ownership metadata (`WPM-D134`, `WPM-D213`). |
| **Service** | First-class demand source URN (`service:<id>`), critical-service minimum FTE floors (`below_floor` advisory warnings), service delivery model (organizational unit × service × skill pool), and per-service operations reservations. | `WPM-R258`, `WPM-R56`; `GET`/`PUT`/`DELETE /api/service-floors`, `GET`/`PUT`/`DELETE /api/service-delivery`, `GET`/`PUT /api/skill-pools/{pid}/service-reservations`, `GET /api/capacity` | Service catalogue records, CMDB configuration items, SLAs, and incident/problem tickets (`WPM-D134`). |
| **Value stream** | End-to-end capacity flow across stable skill pools: identifying the constraint pool and WIP limit, spotting under-used (`slack`) pools, flagging critical-service conflicts, and suggesting skill-matched reallocations without auto-applying them. | `WPM-R59`, `WPM-R60`, `WPM-R259`, `WPM-D213`; `GET /api/capacity`, `GET /api/capacity/signals`, `GET /api/capacity/internal-first` | Individual throughput metrics, utilisation scores, or team velocity tracking (see [agile-delivery.md](agile-delivery.md)). |
| **Operations** | Explicit pool-level operations reservation (`operations_reservation_bp`) and per-service reservation slices so run-the-service capacity is separated from change demand before checking fit. | `WPM-R56`, `WPM-R258`; `POST`/`PUT /api/skill-pools`, `GET`/`PUT /api/skill-pools/{pid}/service-reservations` | On-call paging systems, runbooks, and operational telemetry. |
| **Transformation** | Strategic workforce plans, change initiatives, cutover readiness, and scenario levers (budget, hiring freeze, shortage, recruitment lag, priority order). | `WPM-R36`, `WPM-R261`; `/api/workforce-plans`, `/api/change-initiatives`, `/api/cutovers` | Project schedules and task critical paths, which belong to project-portfolio-management (`WPM-D55`). |
| **AI governance** | The AI deployer register recording AI systems in scope, combined with WPM's strict human-in-the-loop boundary: every capacity signal, reallocation suggestion, start check, and forecast is advisory only, and automated employment decisions or individual flight-risk scores are prohibited. | `WPM-R148`, `WPM-D28`, `WPM-D50`, `WPM-D67`; `GET /api/ai-register` | Model training pipelines, model cards, and external AI system registries beyond WPM's deployer register. |

## Related documentation

- [Customer-led, agile delivery with WPM](agile-delivery.md) (`WPM-D213`, `WPM-T570`)
- [Workforce planning depth specification](../spec/workforce-planning-and-scenarios.md) (`WPM-R258`)
- [Cross-app bridges](../spec/cross-app-bridges.md) (`WPM-D134`)
