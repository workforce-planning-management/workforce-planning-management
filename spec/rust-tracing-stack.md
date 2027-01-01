# Rust tracing stack and observability catalogue

> Source of truth for emitted Prometheus metrics and structured `tracing` log events
> (`WPM-R252`, `WPM-T518`). Checked by `tests/checks/metrics_catalogue.rs` in CI:
> any metric emitted by the service but missing from the catalogue, any metric listed
> here that nothing emits, or any label carrying personal data fails the build.

## Stack

| Concern | Crate | Notes |
| --- | --- | --- |
| Structured logging | `tracing`, `tracing-subscriber` | JSON in production, compact in development |
| Metrics exposition | `prometheus` | Served at `GET /metrics.prom` (authenticated under enforcement) |
| Request logging | `src/request_log.rs` | One structured line per request (`route_label` masks identifiers as `{}`) |

## Metric catalogue

Every Prometheus metric emitted by `GET /metrics.prom` (`src/metrics.rs` and
`src/controllers/metrics.rs`). No metric carries a label derived from a person's data.

| Metric name | Kind | Labels | Emitted in | Purpose |
| --- | --- | --- | --- | --- |
| `worker_hired_total` | counter | — | `src/controllers/hr_core.rs`, `src/controllers/acquisition.rs` | Workers hired directly or from an application |
| `worker_activated_total` | counter | — | `src/controllers/hr_core.rs` | Workers transitioning from onboarding to active |
| `worker_terminated_total` | counter | — | `src/controllers/hr_core.rs` | Workers terminated |
| `leave_decided_total` | counter | — | `src/controllers/workforce.rs` | Leave requests decided (approved or rejected) |
| `payroll_calculated_total` | counter | — | `src/controllers/payroll.rs` | Payroll runs calculated |
| `workers_active` | gauge | — | `src/controllers/metrics.rs` | Active workers counted on scrape (omitted if DB is unreadable) |
| `requisitions_open` | gauge | — | `src/controllers/metrics.rs` | Open/in-flight requisitions counted on scrape (omitted if DB is unreadable) |
| `leave_pending` | gauge | — | `src/controllers/metrics.rs` | Leave requests awaiting decision (omitted if DB is unreadable) |
| `idempotency_cleanup_lag_seconds` | gauge | — | `src/controllers/metrics.rs` | Age in seconds of the oldest expired idempotency replay row past its keep period (`WPM-R132`, `WPM-T669`) |
| `scheduled_job_last_success_timestamp_seconds` | gauge | `job` | `src/metrics.rs` | Unix timestamp when each scheduled job last succeeded (`job` is the static job name from `src/scheduler.rs`) |

## Log-event catalogue

Every structured `tracing` span and event family emitted by the service (`src/`).
Field values are operational identifiers, counts, durations, status codes, or error
summaries — never names, email addresses, salaries, tokens, secrets, or free-text
person records (`WPM-R122`, `WPM-R252`).

| Source module | Span / event family | Level(s) | Structured fields |
| --- | --- | --- | --- |
| `src/request_log.rs` | `http-request` span, `request finished` | `info` | `request_id`, `method`, `route`, `status`, `latency_ms` |
| `src/need_to_know.rs` | `need-to-know: read refused`, `need-to-know: decision failed, refusing` | `warn`, `error` | `audience`, `error` |
| `src/idempotency.rs` | Key check/persist/release failures and stalled-request rollback | `warn`, `error` | `error` |
| `src/money_boundary.rs` | Exact-money JSON response boundary refusals | `error` | `field` |
| `src/auth.rs` | ABAC policy load/reload/watch and key refetch timeout | `info`, `warn`, `error` | `why`, `secs` |
| `src/auth/paseto.rs` | PASETO key-set fetch, refresh, refetch, and polling | `info`, `warn`, `error` | `url`, `keys`, `secs`, `error` |
| `src/auth/keycloak.rs` | Keycloak JWKS fetch, refresh, refetch, ACR requirement, and polling | `info`, `warn` | `url`, `keys`, `status`, `requires`, `secs`, `error` |
| `src/scheduler.rs` | Scheduled job start, missed-run catch-up, overlap skip, exit failure, shutdown | `info`, `warn`, `error` | `job`, `status`, `cause` |
| `src/app.rs` | Startup configuration warnings (auth off, Redis absent, cursor key, lockout, health basis, equality monitoring on) | `info`, `warn` | `categories`, `floor` |
| `src/deployment.rs` | Deployment database binding warnings and confirmation | `info`, `warn` | `deployment` |
| `src/tenant_pin.rs` | Organization pin summary and cross-org refusal | `info`, `warn` | `organizations` |
| `src/migrations.rs` | SeaORM migration history adoption and wording reconciliation | `info` | `adopted`, `through`, `version` |
| `src/compat.rs` | Legacy pre-rename environment variable and ABAC entity warnings | `warn` | `legacy_variable`, `current_variable`, `legacy_entity`, `current_entity` |
| `src/clients.rs` | Outbound upstream lookup degradation to bare URN | `debug` | `status`, `error` |
| `src/shared_cache.rs` | Shared cache failure and timeout degradation to miss | `debug` | `what`, `error` |
| `src/settings.rs` | Startup settings validation error | `error` | — |
| `src/controllers/metrics.rs` | Live scrape DB fallback warnings (workforce gauges, cleanup lag, job runs) | `warn` | `error` |
| `src/controllers/mcp.rs` | MCP audit failure refusal and protected-resource config errors | `error` | `error`, `why` |
| `src/controllers/mod.rs` | Internal invariant failure | `error` | `invariant` |
| `src/controllers/assessments.rs` | Assessment scheduled debug event | `debug` | `assessment_pid` |
| `src/controllers/lms.rs` | Ignored LMS course URL configuration warning | `warn` | — |
| `src/controllers/pay_assessment.rs` | Ignored joint pay-assessment configuration warning | `warn` | — |
| `src/controllers/statutory_defaults.rs` | Unusable jurisdiction profile parameter fallback warning | `warn` | — |
| `src/tasks/*.rs` | Scheduled reminder, snapshot, sweep, import, freeze, seed, and erasure-replay summaries | `info`, `warn`, `error` | `as_of`, `org`, `month`, `pack`, `window`, `days_ahead`, `sent`, `told`, `written`, `frozen`, `opened`, `cleared`, `expiring`, `expired`, `ending`, `ended_undecided`, `entries`, `considered`, `reapplied`, `missing`, `levels`, `workers`, `organization`, `yen_organization`, `coverage`, `report`, `error` |

## Configuration

Environment variables (`.env` or process environment):

| Variable | Default | Purpose |
| --- | --- | --- |
| `RUST_LOG` | `info` | `tracing-subscriber::EnvFilter` directive |
| `OTLP_SERVICE_NAME` | crate name | Service name attribute |
| `OTLP_ENDPOINT` | — | Optional OTLP collector endpoint |

In `config/*.yaml`, the `logger:` block controls format (`compact` / `json`), level, and pretty backtraces.

## Where to look first

- Health: `GET /api/health`
- Prometheus scrape: `GET /metrics.prom`
- Audit history: `GET /api/audit/recent`, `GET /api/<plural>/{id}/audit`
