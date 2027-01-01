//! Payroll & compensation (WPM-R13, WPM-R14): runs (draft →
//! calculated → approved → paid), derived payslips (WPM-D5: payroll
//! is a derivation, not an editor), and salary benchmarking.
//! Payslip reads honour the `mask` obligation via the owning
//! worker's record-level ABAC pass (WPM-R15).

use super::row_json;
use crate::absent::AbsentIsEmpty as _;
use crate::sql_time::SqlDate;
use axa::extract::{Json, Path, Query};
use axa::prelude::*;
use jiff::civil::Date;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use uuid::Uuid;

use super::{ensure_valid, ensure_worker_in_scope, record_rejection, unprocessable};
use crate::auth::{self, MaybeAuthUser};
use crate::db;
use crate::metrics::Metrics;
use crate::models::_entities::{benchmarks, payroll_runs, payslips, workers};
use crate::models::records;
use crate::rules::{benchmark, lifecycle, payroll as rules, workforce};
use crate::streaming;
use crate::validation::Problems;

/// A live payroll run by pid, else 404.
async fn find_run(ctx: &AppContext, pid: Uuid) -> Result<payroll_runs::Model> {
    sqlx::query_as!(
        payroll_runs::Model,
        r#"SELECT created_at AS "created_at: _", updated_at AS "updated_at: _", id, pid, organization_ref, period_start,
                  period_end, status, approved_by, notes, deleted_at AS "deleted_at: _"
             FROM payroll_runs WHERE pid = $1 AND deleted_at IS NULL"#,
        pid,
    )
    .fetch_optional(db::pool(ctx))
    .await?
    .ok_or(Error::NotFound)
}

/// Check that `organization_ref` is inside `caller`'s payroll organization scope: deployment-wide token attribute personas
/// (`hr`, `payroll`, `svc`, `access=admin`) act across organizations; every other caller needs direct or inherited
/// confederation membership, else `404` (WPM-R13, WPM-R302, WPM-D242, WPM-T666).
async fn ensure_payroll_org_in_scope(
    ctx: &AppContext,
    caller: &MaybeAuthUser,
    organization_ref: &str,
) -> Result<()> {
    super::list_scope_of(ctx, caller, Some(organization_ref)).await?;
    Ok(())
}

/// Load a live payroll run by `pid` within `caller`'s organization scope, else `404` (WPM-T666).
async fn scoped_run(
    ctx: &AppContext,
    caller: &MaybeAuthUser,
    pid: &str,
) -> Result<payroll_runs::Model> {
    let run = find_run(ctx, records::parse_pid(pid)?).await?;
    ensure_payroll_org_in_scope(ctx, caller, &run.organization_ref).await?;
    Ok(run)
}

/// Caller's organization scope filter for payroll list/comparison reads: `None` when
/// sign-in is off or the caller holds a deployment-wide attribute persona (`WPM-T666`).
async fn payroll_scope_refs(
    ctx: &AppContext,
    caller: &MaybeAuthUser,
) -> Result<Option<Vec<String>>> {
    super::list_scope(ctx, caller).await
}

/// A run's live payslips, or one worker's, in the order they were made.
async fn live_payslips(
    connection: &mut sqlx::PgConnection,
    run: Option<Uuid>,
    worker: Option<Uuid>,
) -> Result<Vec<payslips::Model>> {
    Ok(sqlx::query_as!(
        payslips::Model,
        r#"SELECT created_at AS "created_at: _", updated_at AS "updated_at: _", id, pid, run_pid, worker_pid, currency,
                  gross_minor, deductions, net_minor, statutory_overtime_minor, employer_cost_minor, employer_costs,
                  deleted_at AS "deleted_at: _"
             FROM payslips
            WHERE deleted_at IS NULL AND ($1::uuid IS NULL OR run_pid = $1) AND ($2::uuid IS NULL OR worker_pid = $2)
            ORDER BY id"#,
        run,
        worker,
    )
    .fetch_all(connection)
    .await?)
}

/// The workers with these pids, soft-deleted or not, by pid.
async fn workers_by_pid(
    ctx: &AppContext,
    pids: &[Uuid],
) -> Result<std::collections::BTreeMap<Uuid, workers::Model>> {
    Ok(sqlx::query_as!(
        workers::Model,
        r#"SELECT created_at AS "created_at: _", updated_at AS "updated_at: _", id, pid, person_ref,
                  upstream_worker_ref, organization_ref, worker_number, display_name, status, employment_type,
                  fte_percent, department, job_title, location, work_jurisdiction, manager_pid, salary_minor,
                  salary_currency, hired_on, terminated_on, engagement_ends_on, deleted_at AS "deleted_at: _"
             FROM workers WHERE pid = ANY($1) ORDER BY id"#,
        pids,
    )
    .fetch_all(db::pool(ctx))
    .await?
    .into_iter()
    .map(|worker| (worker.pid, worker))
    .collect())
}

/// An audit of a read, which has no write to share a transaction with.
async fn read_connection(ctx: &AppContext) -> Result<sqlx::pool::PoolConnection<sqlx::Postgres>> {
    Ok(db::pool(ctx).acquire().await?)
}

// ─── The stub's parameters (the deployer's, with example defaults; WPM-T383) ──

/// Where a setting is read from: the process environment in the service, a table in a test
/// (WPM-T401), so the parsing is tested without mutating the environment.
type Lookup<'a> = &'a dyn Fn(&str) -> Option<String>;

/// The process environment, through the legacy-name fallback.
fn from_env(name: &str) -> Option<String> {
    crate::compat::env_var(name)
}

fn setting(lookup: Lookup<'_>, name: &str) -> Option<String> {
    lookup(name).filter(|v| !v.trim().is_empty())
}

/// A whole-number setting: `None` when it is absent (blank is absent), an error naming it when it is supplied but is not a
/// whole number (RCA-IN-2, RCA-IN-4). It is never ignored in favour of the example.
fn parsed<T: std::str::FromStr>(lookup: Lookup<'_>, name: &str) -> Result<Option<T>, String> {
    let Some(text) = setting(lookup, name) else {
        return Ok(None);
    };
    text.trim()
        .parse::<T>()
        .map(Some)
        .map_err(|_| format!("{name} must be a whole number, not {text:?}"))
}

/// The full-time contracted day in minutes: `WORKFORCE_PLANNING_MANAGEMENT_CONTRACTED_DAY_MINUTES`, 1 to 1,440; the example's
/// 450 (7.5 hours) when it is absent. Overtime is the recorded time beyond it (FTE-scaled).
///
/// # Errors
///
/// A setting that is supplied but is not a whole number of minutes from 1 to 1,440 (RCA-IN-2, RCA-IN-4).
pub fn contracted_day() -> Result<i32, String> {
    contracted_day_from(&from_env)
}

/// [`contracted_day`] read through `lookup`.
fn contracted_day_from(lookup: Lookup<'_>) -> Result<i32, String> {
    const NAME: &str = "WORKFORCE_PLANNING_MANAGEMENT_CONTRACTED_DAY_MINUTES";
    match parsed::<i32>(lookup, NAME)? {
        None => Ok(workforce::CONTRACTED_DAY_MINUTES), // WPM-T383: absent means the example's day
        Some(minutes) => workforce::validate_contracted_day(minutes)
            .map(|()| minutes)
            .map_err(|why| format!("{NAME}: {why}")),
    }
}

/// The payroll stub in force and whether the deployer configured it. `WORKFORCE_PLANNING_MANAGEMENT_PAYROLL_STUB_CURRENCY`,
/// `WORKFORCE_PLANNING_MANAGEMENT_PAYROLL_STUB_ALLOWANCE_MINOR` (minor units of that currency, a month) and
/// `WORKFORCE_PLANNING_MANAGEMENT_PAYROLL_STUB_RATE_PERCENT` replace the example; `WORKFORCE_PLANNING_MANAGEMENT_PAYROLL_MONTH_MINUTES` the working
/// minutes in a month. A currency other than the example's is taken only with its own allowance and
/// rate, so the example's pounds are never read as another currency's units; a setting that does not
/// check is refused.
///
/// # Errors
///
/// A setting that is supplied but does not check (RCA-IN-2, RCA-IN-4): it is never ignored in favour of the example, and the
/// example is never half applied.
pub fn tax_stub() -> Result<(rules::TaxStub, bool), String> {
    tax_stub_from(&from_env)
}

/// [`tax_stub`] read through `lookup`.
fn tax_stub_from(lookup: Lookup<'_>) -> Result<(rules::TaxStub, bool), String> {
    let example = rules::TaxStub::example();
    let currency = setting(
        lookup,
        "WORKFORCE_PLANNING_MANAGEMENT_PAYROLL_STUB_CURRENCY",
    )
    .map(|c| c.trim().to_string());
    let allowance = parsed::<i64>(
        lookup,
        "WORKFORCE_PLANNING_MANAGEMENT_PAYROLL_STUB_ALLOWANCE_MINOR",
    )?;
    let rate = parsed::<i64>(
        lookup,
        "WORKFORCE_PLANNING_MANAGEMENT_PAYROLL_STUB_RATE_PERCENT",
    )?;
    let month = parsed::<i64>(
        lookup,
        "WORKFORCE_PLANNING_MANAGEMENT_PAYROLL_MONTH_MINUTES",
    )?;
    // Configured means a deployer's value is in force, not merely present (WPM-T401).
    let mut configured = false;
    let mut stub = example.clone();
    if let Some(m) = month {
        stub.month_minutes = m;
        configured = true;
    }
    match currency {
        Some(code) if code != example.currency && (allowance.is_none() || rate.is_none()) => {
            return Err(
                "WORKFORCE_PLANNING_MANAGEMENT_PAYROLL_STUB_CURRENCY needs WORKFORCE_PLANNING_MANAGEMENT_PAYROLL_STUB_ALLOWANCE_MINOR and \
                 WORKFORCE_PLANNING_MANAGEMENT_PAYROLL_STUB_RATE_PERCENT for that currency"
                    .to_string(),
            );
        }
        other => {
            configured |= other.is_some() || allowance.is_some() || rate.is_some();
            if let Some(code) = other {
                stub.currency = code;
            }
            if let Some(a) = allowance {
                stub.allowance_minor = a;
            }
            if let Some(r) = rate {
                stub.rate_percent = r;
            }
        }
    }
    stub.validate()
        .map_err(|why| format!("the payroll stub settings do not check: {why}"))?;
    Ok((stub, configured))
}

/// `POST /api/payroll-runs` body.
#[derive(Debug, Deserialize)]
struct RunPayload {
    organization_ref: String,
    period_start: Date,
    period_end: Date,
    #[serde(default)]
    notes: Option<String>,
}

/// `POST /api/benchmarks` body.
#[derive(Debug, Deserialize)]
struct BenchmarkPayload {
    job_title: String,
    currency: String,
    min_minor: i64,
    median_minor: i64,
    max_minor: i64,
    source: String,
    as_of: Date,
}

/// A `{pid}` reference response.
#[derive(Debug, Serialize)]
struct PidRef {
    pid: String,
}

/// `POST /api/payroll-runs` — open a draft run.
#[debug_handler]
async fn create_run(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    claim: Option<axum::Extension<crate::idempotency::Claim>>,
    Json(payload): Json<RunPayload>,
) -> Result<Response> {
    let mut problems = Problems::new();
    problems.require_ref(
        "organization_ref",
        entity_ref::EntityType::Organization,
        &payload.organization_ref,
    );
    if payload.period_end < payload.period_start {
        problems.push("period_end is before period_start".to_string());
    } else if !rules::is_whole_calendar_month(payload.period_start, payload.period_end) {
        // Base pay is a monthly amount: any other period would be paid a whole month (WPM-T670).
        problems.push(rules::WHOLE_MONTH_REASON.to_string());
    }
    problems.cap_opt("notes", payload.notes.as_deref());
    ensure_valid(&problems.into_vec())?;
    ensure_payroll_org_in_scope(&ctx, &caller, &payload.organization_ref).await?;
    let pid = Uuid::new_v4();
    let mut tx = db::pool(&ctx).begin().await?;
    // One live run for an organization and month (WPM-R322). A request racing this one waits on the unique index, then inserts
    // nothing.
    let opened = sqlx::query!(
        "INSERT INTO payroll_runs (pid, organization_ref, period_start, period_end, status, approved_by, notes, deleted_at)
         VALUES ($1, $2, $3, $4, 'draft', NULL, $5, NULL)
         ON CONFLICT DO NOTHING",
        pid,
        payload.organization_ref,
        SqlDate(payload.period_start),
        SqlDate(payload.period_end),
        payload.notes,
    )
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if opened == 0 {
        let first = sqlx::query_scalar!(
            "SELECT pid FROM payroll_runs
              WHERE organization_ref = $1 AND period_start = $2 AND period_end = $3 AND deleted_at IS NULL AND NOT repeats_month",
            payload.organization_ref,
            SqlDate(payload.period_start),
            SqlDate(payload.period_end),
        )
        .fetch_one(&mut *tx)
        .await?;
        return Err(unprocessable(&format!(
            "the organization already has a payroll run for this month: {first}"
        )));
    }
    db::audit(&mut tx, "payroll_run", pid, "created", caller.actor(), None).await?;
    streaming::emit_in(
        &mut tx,
        "payroll_run",
        "created",
        &pid.to_string(),
        "",
        caller.actor(),
        None,
    )
    .await?;
    // The receipt for a repeated request is written in this transaction (WPM-T668): a run that committed is never
    // opened a second time because the response was lost. If the claim was taken over, nothing is kept.
    let body = serde_json::to_vec(&PidRef {
        pid: pid.to_string(),
    })
    .map_err(|e| Error::string(&e.to_string()))?;
    if !crate::idempotency::record_in(&mut tx, claim.as_deref(), 200, &body).await? {
        return Err(Error::CustomError(
            axum::http::StatusCode::CONFLICT,
            ErrorDetail::new(
                "conflict",
                "this Idempotency-Key was taken over by another request",
            ),
        ));
    }
    tx.commit().await?;
    format::json(PidRef {
        pid: pid.to_string(),
    })
}

/// `GET /api/payroll-runs`.
#[debug_handler]
async fn list_runs(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    page: super::Page,
) -> Result<Response> {
    let window = super::window(&page)?;
    let refs = payroll_scope_refs(&ctx, &caller).await?;
    let (limit, offset) = window.bounds();
    let rows = sqlx::query_as!(
        payroll_runs::Model,
        r#"SELECT created_at AS "created_at: _", updated_at AS "updated_at: _", id, pid, organization_ref, period_start,
                  period_end, status, approved_by, notes, deleted_at AS "deleted_at: _"
             FROM payroll_runs
            WHERE deleted_at IS NULL AND ($1::text[] IS NULL OR organization_ref = ANY($1))
            ORDER BY id LIMIT $2 OFFSET $3"#,
        refs.as_deref(),
        limit,
        offset,
    )
    .fetch_all(db::pool(&ctx))
    .await?;
    Ok(window.respond(rows.iter().map(row_json).collect::<Result<Vec<_>>>()?))
}

/// `GET /api/payroll-runs/{pid}`.
#[debug_handler]
async fn get_run(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Path(pid): Path<String>,
) -> Result<Response> {
    let run = scoped_run(&ctx, &caller, &pid).await?;
    format::json(super::row_json(&run)?)
}

/// How many people a run reads and writes at once: four reads and one write for each thousand, where it was five statements for each
/// person. A batch bounds what is held in memory: a thousand people's time entries for about five weeks (WPM-T789).
const RUN_BATCH: usize = 1000;

/// One approved time entry, as a run reads it.
struct RunTime {
    worked_on: SqlDate,
    kind: String,
    minutes: i32,
}

/// One live enrolment and what its plan costs the worker.
struct RunPlan {
    name: String,
    currency: String,
    worker_cost_minor: i64,
    starts_on: SqlDate,
    ends_on: Option<SqlDate>,
}

/// What a payroll run reads about a batch of people, by person. Someone with none has no entry.
#[derive(Default)]
struct RunReads {
    time: HashMap<Uuid, Vec<RunTime>>,
    plans: HashMap<Uuid, Vec<RunPlan>>,
    /// The overtime status of each seat they hold.
    seats: HashMap<Uuid, Vec<String>>,
    /// The gross pay of each earlier run of the year.
    earlier: HashMap<Uuid, Vec<(String, i64)>>,
}

async fn run_reads(
    connection: &mut sqlx::PgConnection,
    people: &[Uuid],
    read_from: Date,
    run: &payroll_runs::Model,
    earlier_runs: &[Uuid],
) -> Result<RunReads> {
    let mut out = RunReads::default();
    for row in sqlx::query!(
        "SELECT worker_pid, worked_on, kind, minutes FROM time_entries
          WHERE worker_pid = ANY($1) AND status = 'approved' AND worked_on >= $2 AND worked_on <= $3 AND deleted_at IS NULL
          ORDER BY id",
        people,
        SqlDate(read_from),
        run.period_end,
    )
    .fetch_all(&mut *connection)
    .await?
    {
        out.time.entry(row.worker_pid).or_default().push(RunTime {
            worked_on: row.worked_on,
            kind: row.kind,
            minutes: row.minutes,
        });
    }
    // Each live enrollment's live plan, in enrollment order.
    for row in sqlx::query!(
        r#"SELECT e.worker_pid, p.name, p.currency, p.worker_cost_minor, e.starts_on, e.ends_on
             FROM benefit_enrollments e
             CROSS JOIN LATERAL (
                 SELECT name, currency, worker_cost_minor FROM benefit_plans
                  WHERE pid = e.plan_pid AND deleted_at IS NULL LIMIT 1
             ) p
            WHERE e.worker_pid = ANY($1) AND e.deleted_at IS NULL
            ORDER BY e.id"#,
        people,
    )
    .fetch_all(&mut *connection)
    .await?
    {
        out.plans.entry(row.worker_pid).or_default().push(RunPlan {
            name: row.name,
            currency: row.currency,
            worker_cost_minor: row.worker_cost_minor,
            starts_on: row.starts_on,
            ends_on: row.ends_on,
        });
    }
    for (worker, status) in seats_in_period(
        &mut *connection,
        people,
        run.period_start.get(),
        run.period_end.get(),
    )
    .await?
    {
        out.seats.entry(worker).or_default().push(status);
    }
    if !earlier_runs.is_empty() {
        for row in sqlx::query!(
            "SELECT worker_pid, currency, gross_minor FROM payslips
              WHERE run_pid = ANY($1) AND worker_pid = ANY($2) AND deleted_at IS NULL",
            earlier_runs,
            people,
        )
        .fetch_all(&mut *connection)
        .await?
        {
            out.earlier
                .entry(row.worker_pid)
                .or_default()
                .push((row.currency, row.gross_minor));
        }
    }
    Ok(out)
}

/// The overtime status of each post a worker held in `from`..=`to`, from the holder history (WPM-R219, WPM-R290, WPM-D310). Who
/// holds a post today is not the question: ending employment releases it, so somebody who left in the period would hold none. A
/// tenure that was over before the period does not count. Of those that touch it, the ones reaching furthest into it count, so a
/// move within the period leaves the post moved to. A tenure whose start is not known is taken to have begun before the period.
/// Where none touches it (the link was recorded after the period), the first recorded after it counts.
async fn seats_in_period(
    connection: &mut sqlx::PgConnection,
    people: &[Uuid],
    from: Date,
    to: Date,
) -> Result<Vec<(Uuid, String)>> {
    Ok(sqlx::query!(
        r#"WITH held AS (
               SELECT worker_pid, position_pid, started_on, (NOT start_known OR started_on <= $3::date) AS touches,
                      LEAST(COALESCE(ended_on, $3::date + 1), $3::date + 1) AS until
                 FROM position_holders
                WHERE worker_pid = ANY($1) AND (ended_on IS NULL OR ended_on > $2::date)
           ), ranked AS (
               SELECT worker_pid, position_pid,
                      rank() OVER (PARTITION BY worker_pid
                                   ORDER BY touches DESC, CASE WHEN touches THEN until END DESC,
                                            CASE WHEN NOT touches THEN started_on END) AS place
                 FROM held
           )
           SELECT DISTINCT r.worker_pid AS "worker_pid!", p.id, p.overtime_status
             FROM ranked r JOIN positions p ON p.pid = r.position_pid
            WHERE r.place = 1
            ORDER BY p.id"#,
        people,
        SqlDate(from),
        SqlDate(to),
    )
    .fetch_all(connection)
    .await?
    .into_iter()
    .map(|row| (row.worker_pid, row.overtime_status))
    .collect())
}

/// The payslips of one batch, a column each, for one insert.
#[derive(Default)]
struct PayslipRows {
    pid: Vec<Uuid>,
    worker_pid: Vec<Uuid>,
    currency: Vec<String>,
    gross_minor: Vec<i64>,
    deductions: Vec<serde_json::Value>,
    net_minor: Vec<i64>,
    statutory_overtime_minor: Vec<i64>,
    employer_cost_minor: Vec<i64>,
    employer_costs: Vec<serde_json::Value>,
}

impl PayslipRows {
    async fn write(&self, connection: &mut sqlx::PgConnection, run: Uuid) -> Result<()> {
        sqlx::query!(
            "INSERT INTO payslips (pid, run_pid, worker_pid, currency, gross_minor, deductions, net_minor,
                                   statutory_overtime_minor, employer_cost_minor, employer_costs)
             SELECT s.pid, $1, s.worker_pid, s.currency, s.gross_minor, s.deductions, s.net_minor,
                    s.statutory_overtime_minor, s.employer_cost_minor, s.employer_costs
               FROM unnest($2::uuid[], $3::uuid[], $4::text[], $5::bigint[], $6::jsonb[], $7::bigint[],
                           $8::bigint[], $9::bigint[], $10::jsonb[]) WITH ORDINALITY
                 AS s (pid, worker_pid, currency, gross_minor, deductions, net_minor,
                       statutory_overtime_minor, employer_cost_minor, employer_costs, n)
              ORDER BY s.n",
            run,
            &self.pid,
            &self.worker_pid,
            &self.currency,
            &self.gross_minor,
            &self.deductions,
            &self.net_minor,
            &self.statutory_overtime_minor,
            &self.employer_cost_minor,
            &self.employer_costs,
        )
        .execute(connection)
        .await?;
        Ok(())
    }
}

/// `POST /api/payroll-runs/{pid}/calculate` — derive one payslip per
/// salaried in-scope worker (never a contractor, WPM-D58) from salary × FTE, **approved**
/// overtime in the period, and benefit worker-costs; stub tax
/// (WPM-R13, WPM-D5). Re-calculation replaces the run's payslips
/// (drafts only — the lifecycle gate enforces it).
#[expect(
    clippy::too_many_lines,
    reason = "one linear derivation walk per worker"
)]
#[debug_handler]
async fn calculate_run(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Path(pid): Path<String>,
) -> Result<Response> {
    let run = scoped_run(&ctx, &caller, &pid).await?;
    lifecycle::check("payroll run", lifecycle::PAYROLL, &run.status, "calculated")
        .map_err(|e| unprocessable(&e))?;
    // A run stored before periods were checked may span a week or a quarter. It is not calculated as if it were a
    // month; it stays as it is, readable, and a finalised one is not touched (WPM-T670).
    if !rules::is_whole_calendar_month(run.period_start.get(), run.period_end.get()) {
        return Err(unprocessable(rules::WHOLE_MONTH_REASON));
    }
    // Everyone of the organization is read, so that whoever is left off the run is named with a reason (WPM-R321).
    let everyone = sqlx::query_as!(
        workers::Model,
        r#"SELECT created_at AS "created_at: _", updated_at AS "updated_at: _", id, pid, person_ref,
                  upstream_worker_ref, organization_ref, worker_number, display_name, status, employment_type,
                  fte_percent, department, job_title, location, work_jurisdiction, manager_pid, salary_minor,
                  salary_currency, hired_on, terminated_on, engagement_ends_on, deleted_at AS "deleted_at: _"
             FROM workers
            WHERE deleted_at IS NULL AND organization_ref = $1
            ORDER BY id"#,
        run.organization_ref,
    )
    .fetch_all(db::pool(&ctx))
    .await?;
    let mut staff = Vec::new();
    let mut left_off = Vec::new();
    for worker in everyone {
        // Who was employed in the period, not who is employed today (WPM-T740); never a contractor (WPM-D58).
        match rules::run_standing(
            &worker.status,
            &worker.employment_type,
            worker.salary_minor.is_some(),
            worker.hired_on.get(),
            worker.terminated_on.map(SqlDate::get),
            run.period_start.get(),
            run.period_end.get(),
        ) {
            rules::RunStanding::Paid => staff.push(worker),
            rules::RunStanding::LeftOff(reason) => left_off.push(serde_json::json!({
                "worker_pid": worker.pid,
                "worker_number": worker.worker_number,
                "reason": reason,
            })),
            rules::RunStanding::Outside => {}
        }
    }
    // Jurisdiction parameters for the statutory overtime premium (WPM-D169), resolved once for the organization. Read before
    // the transaction: they are append-only and this run writes none.
    let profiles = super::jurisdictions::profiles_for(
        crate::db::pool(&ctx),
        std::slice::from_ref(&run.organization_ref),
    )
    .await?;
    let mut tx = db::pool(&ctx).begin().await?;
    // Serialize concurrent calculation and lifecycle transitions on the run row (WPM-T667):
    // re-check the status under `FOR UPDATE` before touching payslips.
    let (locked_status, repeats_month): (String, bool) = sqlx::query_as(
        "SELECT status, repeats_month FROM payroll_runs WHERE id = $1 AND deleted_at IS NULL FOR UPDATE",
    )
    .bind(run.id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Error::NotFound)?;
    if repeats_month {
        return Err(unprocessable(REPEATS_MONTH_REASON));
    }
    lifecycle::check(
        "payroll run",
        lifecycle::PAYROLL,
        &locked_status,
        "calculated",
    )
    .map_err(|e| unprocessable(&e))?;
    // A workweek that began before the period counts towards its thresholds (WPM-D169), so time and holidays are read back to it.
    let read_from =
        crate::controllers::tally::date_minus_days(run.period_start.get(), WEEK_BEFORE_DAYS)?;
    // Replace any prior calculation for this run.
    sqlx::query!("DELETE FROM payslips WHERE run_pid = $1", run.pid)
        .execute(&mut *tx)
        .await?;
    let (stub, stub_configured) = tax_stub().map_err(|message| Error::string(&message))?;
    let full_day = contracted_day().map_err(|message| Error::string(&message))?;
    let no_profile = super::jurisdictions::Profile::default();
    let profile = profiles.get(&run.organization_ref).unwrap_or(&no_profile);
    let holidays = holiday_dates(
        &mut tx,
        &run.organization_ref,
        read_from,
        run.period_end.get(),
    )
    .await?;
    // Earlier runs of the same calendar year, for the wage base of an employer cost line (WPM-D170): approved or paid, ending before
    // this period starts.
    let earlier_runs: Vec<Uuid> = {
        sqlx::query!(
            "SELECT pid, period_end FROM payroll_runs
              WHERE organization_ref = $1 AND status IN ('approved', 'paid') AND period_end < $2 AND pid <> $3",
            run.organization_ref,
            run.period_start,
            run.pid,
        )
        .fetch_all(&mut *tx)
        .await?
        .into_iter()
        .filter(|r| r.period_end.year() == run.period_end.year())
        .map(|r| r.pid)
        .collect()
    };
    let mut count: u64 = 0;
    let mut benefits_not_deducted = Vec::new();
    for batch in staff.chunks(RUN_BATCH) {
        let pids: Vec<Uuid> = batch.iter().map(|worker| worker.pid).collect();
        let mut reads = run_reads(&mut tx, &pids, read_from, &run, &earlier_runs).await?;
        let mut slips = PayslipRows::default();
        for worker in batch {
            let Some(salary) = worker.salary_minor else {
                continue;
            };
            // A salary stored before a currency was required is taken as the stub's currency.
            let currency = worker
                .salary_currency
                .clone()
                .unwrap_or_else(|| stub.currency.clone());
            // Approved time in the period → overtime minutes.
            let entries = reads.time.remove(&worker.pid).or_empty();
            let mut days: std::collections::BTreeMap<Date, (i32, i32)> =
                std::collections::BTreeMap::new();
            for entry in entries
                .iter()
                .filter(|entry| entry.worked_on >= run.period_start)
            {
                let slot = days.entry(entry.worked_on.get()).or_default();
                if entry.kind == "overtime" {
                    crate::controllers::tally::add(&mut slot.1, entry.minutes)?;
                } else {
                    crate::controllers::tally::add(&mut slot.0, entry.minutes)?;
                }
            }
            let overtime: i64 = days
                .values()
                .try_fold(0_i64, |sum, (regular, explicit)| {
                    let day = workforce::overtime_minutes(
                        *regular,
                        *explicit,
                        worker.fte_percent,
                        full_day,
                    )?;
                    sum.checked_add(i64::from(day))
                })
                .ok_or_else(|| {
                    crate::controllers::internal("overtime minutes could not be computed")
                })?;
            // Benefit worker-costs effective during the run period. One in another currency is not deducted, and the answer says so.
            // Each live enrollment's live plan whose effective dates overlap the run, in enrollment order.
            let plans = reads.plans.remove(&worker.pid).or_empty();
            let mut benefit_costs = Vec::new();
            for plan in &plans {
                if rules::enrollment_covers_period(
                    plan.starts_on.get(),
                    plan.ends_on.map(SqlDate::get),
                    run.period_start.get(),
                    run.period_end.get(),
                ) && plan.worker_cost_minor > 0
                {
                    if plan.currency.eq_ignore_ascii_case(&currency) {
                        benefit_costs.push((plan.name.clone(), plan.worker_cost_minor));
                    } else {
                        benefits_not_deducted.push(serde_json::json!({
                            "worker_pid": worker.pid,
                            "worker_number": worker.worker_number,
                            "plan": plan.name,
                            "currency": plan.currency,
                        }));
                    }
                }
            }
            // The statutory premium: derived only for a person recorded as non-exempt, in a place with bands configured. Anything else adds
            // nothing, and the advisory check says why (WPM-D169).
            let seats = reads.seats.remove(&worker.pid).or_empty();
            let mut worked: std::collections::BTreeMap<Date, u32> =
                std::collections::BTreeMap::new();
            for entry in entries.iter().filter(|entry| entry.kind != "on_call") {
                crate::controllers::tally::add(
                    worked.entry(entry.worked_on.get()).or_default(),
                    u32::try_from(entry.minutes.max(0_i32)).unwrap_or(0),
                )?;
            }
            let found = statutory_outcome(
                Some(worker),
                &seats,
                &worked,
                None,
                &OutcomeContext {
                    profile,
                    from: run.period_start.get(),
                    as_of: run.period_end.get(),
                    currency: &currency,
                    month_minutes: stub.month_minutes,
                    holidays: &holidays,
                },
            );
            // Paying no premium here would leave out overtime the place's bands say is due (WPM-D276).
            if found.reason == Some(crate::rules::statutory_overtime::DAILY_COUNTS_NOT_STATED) {
                return Err(unprocessable(&format!(
                    "payslip for {}: {} sets a daily and a longer overtime band, and overtime.daily_counts_towards_weekly does not say \
                     whether minutes past the daily one also count towards the other",
                    worker.worker_number,
                    worker
                        .work_jurisdiction
                        .as_deref()
                        .unwrap_or("the place of work"),
                )));
            }
            let premium = if found.name == "derived" {
                found
                    .extra
                    .get("premium_minor")
                    .and_then(serde_json::Value::as_i64)
                    .unwrap_or(0)
                    .max(0)
            } else {
                0
            };
            let slip = rules::compute_payslip_with_premium(
                &stub,
                &currency,
                salary,
                worker.fte_percent,
                overtime,
                premium,
                &benefit_costs,
            )
            .map_err(|e| unprocessable(&format!("payslip for {}: {e}", worker.worker_number)))?;
            // The persist gate re-checks the invariant (WPM-R13).
            rules::reconcile(&slip).map_err(|e| unprocessable(&e))?;
            let history = reads.earlier.remove(&worker.pid).or_empty();
            let earlier = if history.iter().all(|(unit, _)| unit == &currency) {
                Some(
                    history
                        .into_iter()
                        .map(|(_, gross)| gross)
                        .try_fold(0_i64, i64::checked_add)
                        .ok_or_else(|| {
                            unprocessable(&format!(
                                "payslip for {}: earlier gross pay is too large to total",
                                worker.worker_number
                            ))
                        })?,
                )
            } else {
                None
            };
            let (employer_cost, employer_costs) = employer_costs_for(
                profile,
                worker,
                run.period_end.get(),
                slip.gross_minor,
                earlier,
            )
            .map_err(|e| unprocessable(&format!("payslip for {}: {e}", worker.worker_number)))?;
            slips.pid.push(Uuid::new_v4());
            slips.worker_pid.push(worker.pid);
            slips.currency.push(currency);
            slips.gross_minor.push(slip.gross_minor);
            slips
                .deductions
                .push(serde_json::to_value(&slip.deductions)?);
            slips.net_minor.push(slip.net_minor);
            slips.statutory_overtime_minor.push(premium);
            slips.employer_cost_minor.push(employer_cost);
            slips.employer_costs.push(employer_costs);
            crate::controllers::tally::bump(&mut count);
        }
        slips.write(&mut tx, run.pid).await?;
    }
    let revision = Uuid::new_v4();
    for items in [&left_off, &benefits_not_deducted] {
        for batch in items.chunks(RUN_BATCH) {
            sqlx::query!(
                "INSERT INTO payroll_exceptions (run_pid, worker_pid, reason, plan, currency)
                 SELECT $1, worker_pid, reason, plan, currency FROM jsonb_to_recordset($2)
                 AS item(worker_pid uuid, reason text, plan text, currency text)",
                run.pid,
                serde_json::Value::Array(batch.to_vec())
            )
            .execute(&mut *tx)
            .await?;
        }
    }
    sqlx::query!(
        "UPDATE payroll_runs SET status = 'calculated', calculation_revision = $2 WHERE id = $1",
        run.id,
        revision
    )
    .execute(&mut *tx)
    .await?;
    db::audit(
        &mut tx,
        "payroll_run",
        run.pid,
        "payroll_run_calculated",
        caller.actor(),
        Some(serde_json::json!({
            "payslips": count, "left_off": left_off.len(), "benefits_not_deducted": benefits_not_deducted.len(),
        })),
    )
    .await?;
    streaming::emit_in(
        &mut tx,
        "payroll_run",
        "payroll_run_calculated",
        &run.pid.to_string(),
        "",
        caller.actor(),
        Some(serde_json::json!({ "payslips": count })),
    )
    .await?;
    tx.commit().await?;
    Metrics::global().payroll_calculated_total.inc();
    // Preserve small inline answers. Large lists are available only by page.
    let mut answer = serde_json::json!({
        "pid": run.pid,
        "revision": revision,
        "status": "calculated",
        "payslips": count,
        // Whose figures the tax line used: the deployer's, or the example written for GBP (WPM-T383).
        "tax_stub": {
            "currency": stub.currency,
            "allowance_minor": stub.allowance_minor,
            "rate_percent": stub.rate_percent,
            "month_minutes": stub.month_minutes,
            "contracted_day_minutes": full_day,
            "source": if stub_configured { "configured" } else { "example" },
            "note": "a stub, not any country's tax; the example is the shape of the UK's 2025-26 personal \
                     allowance and basic rate, written for GBP, and a payslip in another currency is refused",
        },
    });
    attach_exceptions(&mut answer, left_off, benefits_not_deducted);
    format::json(answer)
}

// A bounded writer avoids copying an unbounded list to decide whether it fits the replay cache.
fn attach_exceptions(
    answer: &mut serde_json::Value,
    omitted: Vec<serde_json::Value>,
    benefits: Vec<serde_json::Value>,
) {
    use serde_json::Value;
    let empty = omitted.is_empty() && benefits.is_empty();
    answer["left_off"] = Value::Array(omitted);
    answer["benefits_not_deducted"] = Value::Array(benefits);
    if !empty {
        let mut buffer = vec![0; crate::rules::idempotency::MAX_STORED_RESPONSE_BYTES];
        if serde_json::to_writer(buffer.as_mut_slice(), &answer).is_err() {
            answer["left_off"] = Value::Null;
            answer["benefits_not_deducted"] = Value::Null;
        }
    }
}

/// Why a run stored before one run a month was enforced goes no further (WPM-R322).
const REPEATS_MONTH_REASON: &str = "another payroll run already covers this organization and month, so this one cannot be \
calculated, approved or paid";

/// One non-calculate run transition (`draft` reopen / `approved` /
/// `paid`), via the lifecycle table.
async fn run_transition(
    ctx: &AppContext,
    caller: &MaybeAuthUser,
    pid: &str,
    to: &str,
    revision: Option<Uuid>,
) -> Result<Response> {
    let run = scoped_run(ctx, caller, pid).await?;
    lifecycle::check("payroll run", lifecycle::PAYROLL, &run.status, to)
        .map_err(|e| unprocessable(&e))?;
    let mut tx = db::pool(ctx).begin().await?;
    // Lock the run row so concurrent approve / reopen / calculate calls serialize and cannot both commit (WPM-T667).
    let locked = sqlx::query!(
        "SELECT status, repeats_month, calculation_revision FROM payroll_runs WHERE id = $1 AND deleted_at IS NULL FOR UPDATE",
        run.id
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Error::NotFound)?;
    let from = locked.status;
    let repeats_month = locked.repeats_month;
    // Reopening is allowed: it moves the run away from being paid.
    if repeats_month && to != "draft" {
        return Err(unprocessable(REPEATS_MONTH_REASON));
    }
    lifecycle::check("payroll run", lifecycle::PAYROLL, &from, to)
        .map_err(|e| unprocessable(&e))?;
    if to == "approved" {
        require_revision(revision, locked.calculation_revision)?;
    }
    if from == "calculated" {
        sqlx::query!("DELETE FROM payroll_exceptions WHERE run_pid = $1", run.pid)
            .execute(&mut *tx)
            .await?;
    }
    let row = sqlx::query_as!(
        payroll_runs::Model,
        r#"UPDATE payroll_runs
              SET status = $2::text, calculation_revision = CASE WHEN $2 = 'draft' THEN NULL ELSE calculation_revision END, approved_by = CASE WHEN $2::text = 'approved' THEN $3 ELSE approved_by END
            WHERE id = $1
        RETURNING created_at AS "created_at: _", updated_at AS "updated_at: _", id, pid, organization_ref, period_start,
                  period_end, status, approved_by, notes, deleted_at AS "deleted_at: _""#,
        run.id,
        to,
        caller.actor(),
    )
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Error::NotFound)?;
    let snapshot = Some(serde_json::json!({ "from": from }));
    // One literal action per transition.
    match to {
        "approved" => {
            db::audit(
                &mut tx,
                "payroll_run",
                row.pid,
                "payroll_run_approved",
                caller.actor(),
                snapshot,
            )
            .await?;
        }
        "paid" => {
            db::audit(
                &mut tx,
                "payroll_run",
                row.pid,
                "payroll_run_paid",
                caller.actor(),
                snapshot,
            )
            .await?;
        }
        "draft" => {
            db::audit(
                &mut tx,
                "payroll_run",
                row.pid,
                "payroll_run_draft",
                caller.actor(),
                snapshot,
            )
            .await?;
        }
        _ => return Err(super::internal("an unknown payroll run transition")),
    }
    let kind = format!("payroll_run_{to}");
    streaming::emit_in(
        &mut tx,
        "payroll_run",
        &kind,
        &row.pid.to_string(),
        "",
        caller.actor(),
        None,
    )
    .await?;
    tx.commit().await?;
    format::json(row_json(&row)?)
}

/// `POST /api/payroll-runs/{pid}/approve`.
#[debug_handler]
async fn approve_run(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Path(pid): Path<String>,
    Query(review): Query<Review>,
) -> Result<Response> {
    run_transition(&ctx, &caller, &pid, "approved", review.revision).await
}

/// `POST /api/payroll-runs/{pid}/pay`.
#[debug_handler]
async fn pay_run(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Path(pid): Path<String>,
) -> Result<Response> {
    run_transition(&ctx, &caller, &pid, "paid", None).await
}

/// `POST /api/payroll-runs/{pid}/reopen` — calculated → draft.
#[debug_handler]
async fn reopen_run(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Path(pid): Path<String>,
) -> Result<Response> {
    run_transition(&ctx, &caller, &pid, "draft", None).await
}

/// Payslip read + mask helper: the record-level pass runs against the
/// **owning worker's** attributes, so the same policy that masks an
/// worker's salary masks their payslips.
async fn masked_payslips(
    ctx: &AppContext,
    caller: &MaybeAuthUser,
    rows: Vec<payslips::Model>,
) -> Result<Vec<serde_json::Value>> {
    // One read for all of them, deleted workers included: a run stays readable when a worker's record is deleted (WPM-T772).
    let owners: Vec<Uuid> = rows.iter().map(|slip| slip.worker_pid).collect();
    let workers: std::collections::HashMap<Uuid, workers::Model> = sqlx::query_as!(
        workers::Model,
        r#"SELECT created_at AS "created_at: _", updated_at AS "updated_at: _", id, pid, person_ref,
                  upstream_worker_ref, organization_ref, worker_number, display_name, status, employment_type,
                  fte_percent, department, job_title, location, work_jurisdiction, manager_pid, salary_minor,
                  salary_currency, hired_on, terminated_on, engagement_ends_on, deleted_at AS "deleted_at: _"
             FROM workers WHERE pid = ANY($1)"#,
        &owners,
    )
    .fetch_all(db::pool(ctx))
    .await?
    .into_iter()
    .map(|worker| (worker.pid, worker))
    .collect();
    let mut out = Vec::with_capacity(rows.len());
    for slip in rows {
        let worker = workers.get(&slip.worker_pid).ok_or(Error::NotFound)?;
        let obligations = auth::authorize_record(
            caller,
            authentication_verifier::Action::Read,
            &auth::worker_resource_attrs(worker),
        )
        .map_err(record_rejection)?;
        out.push(auth::payslip_view(
            super::row_json(&slip)?,
            obligations.iter().any(|o| o == "mask"),
        ));
    }
    Ok(out)
}

#[derive(Deserialize)]
struct Review {
    revision: Option<Uuid>,
}

fn require_revision(sent: Option<Uuid>, current: Option<Uuid>) -> Result<()> {
    let sent =
        sent.ok_or_else(|| unprocessable("read the payslips and supply the calculation revision"))?;
    if Some(sent) != current {
        return Err(super::conflict(
            "the payroll calculation changed; read it again",
        ));
    }
    Ok(())
}

async fn read_revision(tx: &mut sqlx::PgConnection, pid: Uuid) -> Result<Option<Uuid>> {
    sqlx::query_scalar!(
        "SELECT calculation_revision FROM payroll_runs WHERE pid = $1 AND deleted_at IS NULL FOR SHARE", pid
    ).fetch_optional(tx).await?.ok_or(Error::NotFound)
}

/// A page of the omissions still awaiting payroll approval, for exactly this calculation.
#[debug_handler]
async fn exceptions(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Path(pid): Path<String>,
    Query(review): Query<Review>,
    page: super::Page,
) -> Result<Response> {
    let run = scoped_run(&ctx, &caller, &pid).await?;
    let window = super::window(&page)?;
    let (limit, offset) = window.bounds();
    let mut tx = db::pool(&ctx).begin().await?;
    let current = sqlx::query_scalar!(
        "SELECT calculation_revision FROM payroll_runs WHERE pid = $1 AND status = 'calculated' AND deleted_at IS NULL FOR SHARE",
        run.pid
    ).fetch_optional(&mut *tx).await?.flatten();
    require_revision(review.revision, current)?;
    let items = sqlx::query_scalar!(
        r#"SELECT jsonb_strip_nulls(jsonb_build_object('worker_pid', e.worker_pid, 'worker_number', w.worker_number,
            'reason', e.reason, 'plan', e.plan, 'currency', e.currency)) AS "item!"
           FROM payroll_exceptions e JOIN workers w ON w.pid = e.worker_pid
           WHERE e.run_pid = $1 ORDER BY e.id LIMIT $2 OFFSET $3"#,
        run.pid,limit,offset
    ).fetch_all(&mut *tx).await?;
    db::audit(
        &mut tx,
        "payroll_run",
        run.pid,
        "payroll_exceptions_read",
        caller.actor(),
        None,
    )
    .await?;
    tx.commit().await?;
    Ok(window.respond(items))
}

/// `GET /api/payroll-runs/{pid}/payslips` — the run's payslips; the
/// read is audited (WPM-D7).
#[debug_handler]
async fn run_payslips(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Path(pid): Path<String>,
) -> Result<Response> {
    let run = scoped_run(&ctx, &caller, &pid).await?;
    // Keep the header and the payslips on the same calculation, even for an empty run.
    let mut tx = db::pool(&ctx).begin().await?;
    let revision = read_revision(&mut tx, run.pid).await?;
    let rows = live_payslips(&mut tx, Some(run.pid), None).await?;
    tx.commit().await?;
    db::audit(
        &mut *read_connection(&ctx).await?,
        "payroll_run",
        run.pid,
        "payslips_read",
        caller.actor(),
        None,
    )
    .await?;
    let mut answer = format::json(masked_payslips(&ctx, &caller, rows).await?)?;
    if let Some(id) = revision {
        answer.headers_mut().insert(
            "payroll-revision",
            id.to_string()
                .parse()
                .map_err(|_| super::internal("invalid payroll revision"))?,
        );
    }
    Ok(answer)
}

/// `GET /api/workers/{pid}/payslips` — one worker's payslips
/// (self-service surface, WPM-R8); audited.
#[debug_handler]
async fn worker_payslips(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Path(pid): Path<String>,
) -> Result<Response> {
    let worker = records::worker_by_pid(&ctx, records::parse_pid(&pid)?).await?;
    ensure_worker_in_scope(&ctx, &caller, &worker).await?;
    let rows = live_payslips(&mut *read_connection(&ctx).await?, None, Some(worker.pid)).await?;
    db::audit(
        &mut *read_connection(&ctx).await?,
        "worker",
        worker.pid,
        "payslips_read",
        caller.actor(),
        None,
    )
    .await?;
    format::json(masked_payslips(&ctx, &caller, rows).await?)
}

/// `POST /api/benchmarks`.
#[debug_handler]
async fn create_benchmark(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Json(payload): Json<BenchmarkPayload>,
) -> Result<Response> {
    let mut problems = Problems::new();
    problems.require_text("job_title", &payload.job_title);
    problems.require_currency("currency", &payload.currency);
    problems.require_text("source", &payload.source);
    if payload.min_minor < 0
        || payload.min_minor > payload.median_minor
        || payload.median_minor > payload.max_minor
    {
        problems.push("band must satisfy 0 <= min <= median <= max".to_string());
    }
    ensure_valid(&problems.into_vec())?;
    let pid = Uuid::new_v4();
    let mut tx = db::pool(&ctx).begin().await?;
    sqlx::query!(
        "INSERT INTO benchmarks (pid, job_title, currency, min_minor, median_minor, max_minor, source, as_of, deleted_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, NULL)",
        pid,
        payload.job_title,
        payload.currency,
        payload.min_minor,
        payload.median_minor,
        payload.max_minor,
        payload.source,
        SqlDate(payload.as_of),
    )
    .execute(&mut *tx)
    .await?;
    db::audit(&mut tx, "benchmark", pid, "created", caller.actor(), None).await?;
    tx.commit().await?;
    format::json(PidRef {
        pid: pid.to_string(),
    })
}

/// `GET /api/benchmarks`.
#[debug_handler]
async fn list_benchmarks(State(ctx): State<AppContext>) -> Result<Response> {
    let rows = sqlx::query_as!(
        benchmarks::Model,
        r#"SELECT created_at AS "created_at: _", updated_at AS "updated_at: _", id, pid, job_title, currency, min_minor,
                  median_minor, max_minor, source, as_of, deleted_at AS "deleted_at: _"
             FROM benchmarks WHERE deleted_at IS NULL ORDER BY id LIMIT 500"#
    )
    .fetch_all(db::pool(&ctx))
    .await?;
    format::json(super::rows_json(&rows)?)
}

/// `GET /api/benchmarks/comparison?organization=<ref>` — every
/// salaried worker vs the newest benchmark for their job title:
/// `below_min` / `within` / `above_max` (WPM-R14). Salary values are
/// **not** echoed — only the flags — so the view is compensation-
/// persona data without leaking amounts; the read is audited.
#[derive(Debug, Deserialize)]
struct ComparisonParams {
    organization: String,
}

#[debug_handler]
async fn benchmark_comparison(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Query(params): Query<ComparisonParams>,
) -> Result<Response> {
    // `params.organization` outside the caller's scope ANDs down to
    // zero rows here — no separate 403 needed for this read.
    let refs = payroll_scope_refs(&ctx, &caller).await?;
    let staff = sqlx::query!(
        "SELECT pid, job_title, department, salary_minor, salary_currency FROM workers
          WHERE deleted_at IS NULL AND organization_ref = $1 AND salary_minor IS NOT NULL
            AND ($2::text[] IS NULL OR organization_ref = ANY($2))
          ORDER BY id",
        params.organization,
        refs.as_deref(),
    )
    .fetch_all(db::pool(&ctx))
    .await?;
    let bands = sqlx::query!(
        "SELECT pid, job_title, currency, min_minor, max_minor FROM benchmarks
          WHERE deleted_at IS NULL ORDER BY as_of DESC, id"
    )
    .fetch_all(db::pool(&ctx))
    .await?;
    let mut rows = Vec::new();
    for worker in &staff {
        let (Some(salary), Some(currency)) =
            (worker.salary_minor, worker.salary_currency.as_deref())
        else {
            continue;
        };
        let band = bands
            .iter()
            .find(|b| b.job_title.eq_ignore_ascii_case(&worker.job_title));
        let flag = band.and_then(|b| {
            benchmark::compare(salary, currency, b.min_minor, b.max_minor, &b.currency)
        });
        rows.push(serde_json::json!({
            "worker_pid": worker.pid,
            "job_title": worker.job_title,
            "department": worker.department,
            "benchmark_pid": band.map(|b| b.pid),
            "flag": flag,
        }));
    }
    db::audit(
        &mut *read_connection(&ctx).await?,
        "benchmark",
        Uuid::nil(),
        "comparison_read",
        caller.actor(),
        None,
    )
    .await?;
    format::json(serde_json::json!({ "organization": params.organization, "rows": rows }))
}

/// What the minimum-wage check says about itself on every answer (WPM-D156).
const MINIMUM_WAGE_NOTE: &str = "Indicative only. Each payslip's gross is compared with the minimum wage for the worker's age band \
     where the worker's place of work is recorded and a floor is configured. Accommodation, tips, piece work, apprentices and which pay \
     the law counts are not modelled. An ok is not a statement that an employer complies, and nothing here blocks the run.";

/// One run's minimum-wage comparison: what the check route answers and the human capital report counts.
pub(crate) struct WageCheck {
    /// Payslips compared.
    pub payslips: usize,
    /// Payslips by outcome, every outcome present.
    pub counts: std::collections::BTreeMap<&'static str, u64>,
    /// Why payslips were `unknown`.
    pub reasons: std::collections::BTreeMap<&'static str, u64>,
    /// A row per payslip: worker, outcome, reason, band.
    pub rows: Vec<serde_json::Value>,
}

/// Compare each payslip of a run with the minimum wage for the worker's age band, as of the period's last day. `known_births` holds the
/// birth dates already read in this request, so a report over several runs asks the person service once for each person; it is dropped
/// with the request and nothing is stored. Authorizing and auditing are the caller's.
#[expect(
    clippy::too_many_lines,
    reason = "payslips → workers → hours → floors → outcome, linearly"
)]
pub(crate) async fn check_minimum_wage(
    ctx: &AppContext,
    run: &payroll_runs::Model,
    known_births: &mut std::collections::BTreeMap<String, Option<Date>>,
) -> Result<WageCheck> {
    use crate::rules::jurisdiction::Resolution;
    use crate::rules::minimum_wage as mw;
    use serde_json::json;
    use std::collections::BTreeMap;
    use std::str::FromStr;

    let slips = live_payslips(&mut *read_connection(ctx).await?, Some(run.pid), None).await?;
    let worker_pids: Vec<Uuid> = slips.iter().map(|slip| slip.worker_pid).collect();
    let people: BTreeMap<Uuid, workers::Model> = workers_by_pid(ctx, &worker_pids).await?;
    // Recorded minutes in the period, by worker. On-call entries are not hours worked.
    let entries = sqlx::query!(
        "SELECT worker_pid, minutes FROM time_entries
          WHERE worker_pid = ANY($1) AND worked_on >= $2 AND worked_on <= $3 AND kind <> 'on_call' AND deleted_at IS NULL",
        &worker_pids,
        run.period_start,
        run.period_end,
    )
    .fetch_all(db::pool(ctx))
    .await?;
    let mut minutes: BTreeMap<Uuid, i64> = BTreeMap::new();
    for entry in entries {
        crate::controllers::tally::add(
            minutes.entry(entry.worker_pid).or_default(),
            i64::from(entry.minutes),
        )?;
    }
    let profiles = super::jurisdictions::profiles_for(
        crate::db::pool(ctx),
        std::slice::from_ref(&run.organization_ref),
    )
    .await?;
    let empty = super::jurisdictions::Profile::default();
    let profile = profiles.get(&run.organization_ref).unwrap_or(&empty);
    let as_of = run.period_end.get();
    let period = mw::Period::between(run.period_start.get(), run.period_end.get())
        .ok_or_else(|| super::internal("the run's day count overflowed"))?;

    let mut counts: BTreeMap<&'static str, u64> = ["below", "near", "ok", "none_by_law", "unknown"]
        .into_iter()
        .map(|name| (name, 0))
        .collect();
    let mut reasons: BTreeMap<&'static str, u64> = BTreeMap::new();
    let mut rows = Vec::with_capacity(slips.len());
    for slip in &slips {
        let Some(worker) = people.get(&slip.worker_pid) else {
            crate::controllers::tally::bump(counts.entry("unknown").or_default());
            crate::controllers::tally::bump(reasons.entry("worker_not_found").or_default());
            rows.push(json!({ "worker_pid": slip.worker_pid, "outcome": "unknown", "reason": "worker_not_found", "band": null }));
            continue;
        };
        let place = worker.work_jurisdiction.as_deref();
        let (outcome, band_name) = if place.is_none() {
            (mw::Outcome::Unknown("no_work_jurisdiction"), None)
        } else {
            let get = |key: &str| profile.resolve(key, place, as_of);
            let int = |key: &str| get(key).integer();
            let mut floors = mw::Floors::default();
            for band in mw::Band::ALL {
                let floor = mw::Floor {
                    hourly_minor: int(band.hourly_key()),
                    monthly_minor: int(band.monthly_key()),
                };
                match band {
                    mw::Band::Adult => floors.adult = floor,
                    mw::Band::YoungAdult => floors.young_adult = floor,
                    mw::Band::Youth => floors.youth = floor,
                }
            }
            let none_by_law = matches!(
                get(mw::NONE_BY_LAW_KEY),
                Resolution::Resolved { value, .. } if value.as_flag() == Some(true)
            );
            let currency = match get(mw::CURRENCY_KEY) {
                Resolution::Resolved { value, .. } => {
                    value.as_names().and_then(|names| names.into_iter().next())
                }
                _ => None,
            };
            // The birth date is read from the person service only when the profile has age bands, used for the whole-year age
            // at the period's end, and stored nowhere (WPM-D114, WPM-D156). None where it is not known.
            let adult_from = int(mw::ADULT_FROM_AGE_KEY);
            let age = if adult_from.is_some_and(|years| years > 0) {
                let known = if let Some(known) = known_births.get(&worker.person_ref) {
                    *known
                } else {
                    let read =
                        if let Ok(person) = entity_ref::EntityRef::from_str(&worker.person_ref) {
                            crate::clients::birth_date(&person).await
                        } else {
                            None
                        };
                    known_births.insert(worker.person_ref.clone(), read);
                    read
                };
                known.map(|born| mw::completed_years(born, as_of))
            } else {
                None
            };
            let band = mw::band_for(age, adult_from, int(mw::YOUNG_ADULT_FROM_AGE_KEY));
            let inputs = mw::Inputs {
                pay_minor: slip.gross_minor,
                worked_minutes: minutes.get(&slip.worker_pid).copied().unwrap_or(0),
                period,
                fte_percent: i64::from(worker.fte_percent),
                payments_per_year: int(mw::PAYMENTS_PER_YEAR_KEY)
                    .unwrap_or(mw::DEFAULT_PAYMENTS_PER_YEAR),
                near_margin_bp: int(mw::NEAR_MARGIN_BP_KEY).unwrap_or(0),
            };
            let outcome = mw::check(
                band,
                &floors,
                none_by_law,
                currency.as_deref(),
                &slip.currency,
                &inputs,
            );
            (
                outcome,
                band.ok().filter(|_| floors.any()).map(mw::Band::name),
            )
        };
        crate::controllers::tally::bump(counts.entry(outcome.name()).or_default());
        if let Some(reason) = outcome.reason() {
            crate::controllers::tally::bump(reasons.entry(reason).or_default());
        }
        rows.push(json!({
            "worker_pid": slip.worker_pid,
            "outcome": outcome.name(),
            "reason": outcome.reason(),
            "band": band_name,
        }));
    }
    Ok(WageCheck {
        payslips: slips.len(),
        counts,
        reasons,
        rows,
    })
}

/// `GET /api/payroll-runs/{pid}/minimum-wage-check` — an advisory comparison of each payslip's gross with the minimum wage for the
/// worker's age band, as of the period's last day (WPM-R218, WPM-D156, WPM-D160). HR and payroll only, and only for organizations the
/// caller holds. The floors are jurisdiction parameters resolved from each worker's place of work; with none configured the answer is
/// `unknown`, never `ok`, and a jurisdiction recorded as setting no statutory floor answers `none_by_law`. The date of birth is used
/// only to pick a band and no age is returned or stored. The audit entry holds counts, never names.
#[debug_handler]
async fn minimum_wage_check(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Path(pid): Path<String>,
) -> Result<Response> {
    use serde_json::json;

    let run = scoped_run(&ctx, &caller, &pid).await?;
    let check = check_minimum_wage(&ctx, &run, &mut std::collections::BTreeMap::new()).await?;
    db::audit(
        &mut *read_connection(&ctx).await?,
        "payroll_run",
        run.pid,
        "minimum_wage_checked",
        caller.actor(),
        Some(json!({ "payslips": check.payslips, "counts": check.counts, "unknown_reasons": check.reasons })),
    )
    .await?;
    format::json(json!({
        "run_pid": run.pid,
        "period_start": run.period_start,
        "period_end": run.period_end,
        "indicative": true,
        "note": MINIMUM_WAGE_NOTE,
        "payslips": check.payslips,
        "counts": check.counts,
        "unknown_reasons": check.reasons,
        "workers": check.rows,
    }))
}

/// The employer-side cost lines for one payslip, from the worker's place of work (WPM-R223, WPM-D159, WPM-D170): the total and the JSON
/// stored on the payslip. Nothing configured, or no place of work, is no lines; a class-keyed line with no class set is stored as
/// `{"name", "unresolved": true}` and costs nothing, so it is said and never read as zero cost. A setting that does not read refuses the
/// calculation, because skipping a line would understate cost.
fn employer_costs_for(
    profile: &super::jurisdictions::Profile,
    worker: &workers::Model,
    as_of: Date,
    gross_minor: i64,
    earlier_gross_minor: Option<i64>,
) -> std::result::Result<(i64, serde_json::Value), String> {
    use crate::rules::employer_contribution as ec;
    use crate::rules::jurisdiction::Resolution;
    let Some(place) = worker.work_jurisdiction.as_deref() else {
        return Ok((0, serde_json::json!([])));
    };
    let get = |key: &str| profile.resolve(key, Some(place), as_of);
    let Resolution::Resolved { value, .. } = get("employer_contribution.lines") else {
        return Ok((0, serde_json::json!([])));
    };
    let names = value
        .as_names()
        .ok_or_else(|| "employer_contribution.lines must be a list of names".to_string())?;
    let lines = ec::parse_lines(&names)?;
    let class = match get("employer_contribution.class") {
        Resolution::Resolved { value, .. } => {
            value.as_names().and_then(|names| names.into_iter().next())
        }
        _ => None,
    };
    let outcome =
        ec::cost_lines_with_history(&lines, class.as_deref(), gross_minor, earlier_gross_minor)?;
    let total = outcome.total_minor()?;
    let mut shown = serde_json::to_value(&outcome.costs).map_err(|e| e.to_string())?;
    if let Some(list) = shown.as_array_mut() {
        list.extend(
            outcome
                .unresolved
                .iter()
                .map(|n| serde_json::json!({ "name": n, "unresolved": true })),
        );
    }
    Ok((total, shown))
}

/// What the overtime check says about itself on every answer (WPM-D157).
const OVERTIME_NOTE: &str = "Indicative only. Statutory overtime is derived from approved time, week by week, using the bands configured for the \
     worker's place of work, and only for a post a person recorded as not exempt. The premium is the extra over the base rate (the \
     monthly base over the minutes in a month). A calculated payslip includes this premium in gross (WPM-D169), so this check shows what a calculation adds. Which pay the law counts, a regular rate with bonuses, \
     rest days and holidays are not modelled, and a monthly band is not derived. Exemption is a person's entry, never worked out from duties.";

/// One worker's statutory-overtime outcome for a period (WPM-R219, WPM-D157, WPM-D162): the reason it could not be derived (if any),
/// the outcome name, and any extra fields (`overtime_minutes`, `minutes_at`, `premium_minor`, `currency`, or `below_exempt_floor`).
/// Shared by the advisory check and by the payroll calculation, so the two can never disagree. It reads nothing; every input is passed.
struct StatutoryOutcome {
    /// Why the answer is `unknown` or `not_derived`; `None` for every other outcome.
    reason: Option<&'static str>,
    /// `derived`, `exempt`, `unknown`, `no_limit_configured`, `none_by_law` or `not_derived`.
    name: &'static str,
    /// The figures of a derived or exempt row; an empty object otherwise.
    extra: serde_json::Value,
}

/// The observed dates of an organization's stored holidays between two dates, by region. A holiday is a day of the place it was recorded
/// for, never of another.
async fn holiday_dates(
    connection: &mut sqlx::PgConnection,
    organization: &str,
    from: Date,
    to: Date,
) -> Result<std::collections::BTreeMap<String, std::collections::BTreeSet<Date>>> {
    let mut found: std::collections::BTreeMap<String, std::collections::BTreeSet<Date>> =
        std::collections::BTreeMap::new();
    for h in sqlx::query!(
        "SELECT region, observed_on FROM holidays WHERE organization_ref = $1 AND observed_on >= $2 AND observed_on <= $3",
        organization,
        SqlDate(from),
        SqlDate(to),
    )
    .fetch_all(connection)
    .await?
    {
        found.entry(h.region).or_default().insert(h.observed_on.get());
    }
    Ok(found)
}

/// How far before a period the workweek holding its first day can have begun.
const WEEK_BEFORE_DAYS: i64 = 6;

/// What [`statutory_outcome`] reads besides the worker: the organization's resolved profile, the date it is resolved at, the currency,
/// the minutes in a pay month and the stored holidays by region.
#[derive(Clone, Copy)]
struct OutcomeContext<'a> {
    profile: &'a super::jurisdictions::Profile,
    /// The first day of the period being derived.
    from: Date,
    as_of: Date,
    currency: &'a str,
    month_minutes: i64,
    holidays: &'a std::collections::BTreeMap<String, std::collections::BTreeSet<Date>>,
}

/// Derives [`StatutoryOutcome`] for one worker. `seats` is the overtime status recorded on each seat the worker holds, `on_days` the
/// approved minutes worked by day (on-call excluded; it may start up to a week before the period), `as_of` the date the jurisdiction parameters are resolved at.
#[expect(
    clippy::too_many_lines,
    reason = "worker → place → seats → status → bands → period, linearly"
)]
fn statutory_outcome(
    worker: Option<&workers::Model>,
    seats: &[String],
    on_days: &std::collections::BTreeMap<Date, u32>,
    year_days: Option<&std::collections::BTreeMap<Date, u32>>,
    at: &OutcomeContext<'_>,
) -> StatutoryOutcome {
    use crate::rules::jurisdiction::Resolution;
    use crate::rules::statutory_overtime as ot;
    use serde_json::json;

    let OutcomeContext {
        profile,
        from,
        as_of,
        currency,
        month_minutes,
        holidays,
    } = *at;
    let unknown = |reason: &'static str| (reason, "unknown");
    let mut extra = json!({});
    let (reason, name): (Option<&'static str>, &'static str) = 'outcome: {
        let Some(worker) = worker else {
            let (r, n) = unknown("worker_not_found");
            break 'outcome (Some(r), n);
        };
        let Some(place) = worker.work_jurisdiction.as_deref() else {
            let (r, n) = unknown("no_work_jurisdiction");
            break 'outcome (Some(r), n);
        };
        let get = |key: &str| profile.resolve(key, Some(place), as_of);
        if matches!(
            get("overtime.none_by_law"),
            Resolution::Resolved { value, .. } if value.as_flag() == Some(true)
        ) {
            break 'outcome (None, "none_by_law");
        }
        let status = match seats {
            [] => {
                let (r, n) = unknown("no_position");
                break 'outcome (Some(r), n);
            }
            [first, rest @ ..] if rest.iter().all(|s| s == first) => {
                ot::Status::parse(first).unwrap_or(ot::Status::Unknown)
            }
            _ => {
                let (r, n) = unknown("positions_disagree");
                break 'outcome (Some(r), n);
            }
        };
        if status == ot::Status::Exempt {
            // A salary nobody recorded is not a salary of nothing: whether it is under the floor is not known.
            let below = worker.salary_minor.and_then(|salary| {
                ot::exempt_below_floor(
                    salary,
                    worker.fte_percent,
                    get("overtime.exempt_salary_floor_minor_weekly").integer(),
                )
            });
            extra = json!({ "below_exempt_floor": below });
            break 'outcome (None, "exempt");
        }
        if status == ot::Status::Unknown {
            let (r, n) = unknown("status_not_recorded");
            break 'outcome (Some(r), n);
        }
        let bands = match get("overtime.bands") {
            Resolution::Resolved { value, .. } => {
                value.as_names().map(|names| ot::parse_premiums(&names))
            }
            _ => None,
        };
        let kinds = ot::Kinds {
            rest_day_bp: get("overtime.rest_day_multiplier_bp")
                .integer()
                .and_then(|n| u32::try_from(n).ok()),
            holiday_bp: get("overtime.holiday_multiplier_bp")
                .integer()
                .and_then(|n| u32::try_from(n).ok()),
        };
        let bands = match bands {
            None if kinds == ot::Kinds::default() => {
                break 'outcome (None, "no_limit_configured");
            }
            None => Vec::new(),
            Some(Err(_)) => {
                let (r, n) = unknown("bands_unreadable");
                break 'outcome (Some(r), n);
            }
            Some(Ok(bands)) => bands,
        };
        let rules = ot::Rules {
            bands,
            stacking: if matches!(
                get("overtime.premiums_add"),
                Resolution::Resolved { value, .. } if value.as_flag() == Some(true)
            ) {
                ot::Stacking::Add
            } else {
                ot::Stacking::Highest
            },
            daily_counts: match get("overtime.daily_counts_towards_weekly") {
                Resolution::Resolved { value, .. } => value.as_flag(),
                _ => None,
            },
            kinds,
        };
        // Absent means Monday, the declared default (WPM-T383); a stored value that is not a weekday number is corrupt (RCA-IN-6).
        let week_start = match get("calendar.week_start").integer() {
            None => 1,
            Some(day) => {
                let Ok(day) = u32::try_from(day) else {
                    let (r, n) = unknown("week_start_invalid");
                    break 'outcome (Some(r), n);
                };
                day
            }
        };
        // A day's kind comes from the place's stored holidays and its configured weekend. With no weekend configured no day is a
        // rest day: it is never guessed.
        let weekend = match get("holidays.weekend_days") {
            Resolution::Resolved { value, .. } => value
                .as_weekdays()
                .and_then(|days| crate::rules::holiday::weekend_from_iso(&days))
                // A weekend that does not read is none configured, and no day is a rest day; the profile check (WPM-T384) refuses one.
                .unwrap_or(Vec::new()),
            _ => Vec::new(),
        };
        let kind_of = |date: Date| {
            if holidays.get(place).is_some_and(|set| set.contains(&date)) {
                ot::DayKind::Holiday
            } else if weekend.contains(&date.weekday()) {
                ot::DayKind::Rest
            } else {
                ot::DayKind::Ordinary
            }
        };
        match ot::derive_from(status, &rules, on_days, week_start, from, kind_of) {
            ot::Outcome::Derived(d) => {
                // One rate at every FTE: the full-time month's (WPM-R320, WPM-D266).
                let base = worker
                    .salary_minor
                    .and_then(|salary| rules::full_time_month_minor(salary).ok());
                extra = json!({
                    "overtime_minutes": d.overtime_minutes(),
                    "minutes_at": d.minutes_at,
                    "premium_minor": base.and_then(|b| d.premium_minor(b, month_minutes)),
                    "currency": currency,
                });
                // The advisory caps: overtime in the calendar month up to the run's end and in the calendar year, over the weeks that
                // begin there. A cap that is not configured is absent, never "within".
                if let Some(year_days) = year_days {
                    let month_start = as_of.first_of_month();
                    let year_start =
                        crate::dates::ymd(i32::from(as_of.year()), 1, 1).unwrap_or(as_of);
                    let used = |from: Date| {
                        let weeks = ot::weeks_beginning_between(year_days, week_start, from, as_of)
                            .and_then(|days| ot::weeks_with(&days, week_start, kind_of))?;
                        match ot::derive_period_kinds(status, &rules, &weeks) {
                            ot::Outcome::Derived(d) => d.overtime_minutes(),
                            _ => None,
                        }
                    };
                    let mut caps = serde_json::Map::new();
                    for (name, key, from) in [
                        ("monthly", "overtime.max_monthly_minutes", month_start),
                        ("annual", "overtime.max_annual_minutes", year_start),
                    ] {
                        let limit = get(key).integer();
                        if let (Some(limit), Some(minutes)) = (limit, used(from)) {
                            caps.insert(
                                name.to_string(),
                                json!({
                                    "limit_minutes": limit,
                                    "overtime_minutes": minutes,
                                    "over": ot::over_cap(minutes, Some(limit)),
                                }),
                            );
                        }
                    }
                    if let Some(object) = extra.as_object_mut() {
                        object.insert("caps".to_string(), serde_json::Value::Object(caps));
                    }
                }
                (None, "derived")
            }
            ot::Outcome::NotDerived(why) => (Some(why), "not_derived"),
            ot::Outcome::NoLimitConfigured => (None, "no_limit_configured"),
            ot::Outcome::Exempt => (None, "exempt"),
            ot::Outcome::Unknown => (Some("status_not_recorded"), "unknown"),
        }
    };
    StatutoryOutcome {
        reason,
        name,
        extra,
    }
}

/// `GET /api/payroll-runs/{pid}/overtime-check` — an advisory derivation of statutory overtime for each payslip's worker over the run's
/// period (WPM-R219, WPM-D157, WPM-D162). HR and payroll only, for organizations the caller holds. It changes no payslip. The bands are
/// jurisdiction parameters resolved from the worker's place of work; with none configured the answer is `no_limit_configured`, a
/// jurisdiction that sets none by law answers `none_by_law`, an exempt post answers `exempt` (with whether its salary is below the
/// configured weekly floor, or `null` where none is configured), and a post nobody recorded answers `unknown`, never "no overtime".
/// The audit entry holds counts, never names.
#[debug_handler]
async fn overtime_check(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Path(pid): Path<String>,
) -> Result<Response> {
    use serde_json::json;

    let run = scoped_run(&ctx, &caller, &pid).await?;
    let check = check_overtime(&ctx, &run).await?;
    db::audit(
        &mut *read_connection(&ctx).await?,
        "payroll_run",
        run.pid,
        "overtime_checked",
        caller.actor(),
        Some(
            json!({ "payslips": check.payslips, "counts": check.counts, "reasons": check.reasons }),
        ),
    )
    .await?;
    format::json(json!({
        "run_pid": run.pid,
        "period_start": run.period_start,
        "period_end": run.period_end,
        "indicative": true,
        "note": OVERTIME_NOTE,
        "payslips": check.payslips,
        "counts": check.counts,
        "reasons": check.reasons,
        "workers": check.rows,
    }))
}

/// One run's statutory-overtime derivation: what the check route answers, and the counts the compliance summary shows.
pub(crate) struct OvertimeCheck {
    /// Payslips derived.
    pub payslips: usize,
    /// Payslips by outcome, every outcome present.
    pub counts: std::collections::BTreeMap<&'static str, u64>,
    /// Why an outcome was not derived.
    pub reasons: std::collections::BTreeMap<&'static str, u64>,
    /// A row per payslip: worker, outcome, reason, and the derivation.
    pub rows: Vec<serde_json::Value>,
}

/// Derive statutory overtime for each payslip's worker over a run's period. Authorizing and auditing are the caller's.
#[expect(
    clippy::too_many_lines,
    reason = "payslips → workers → posts → time → rules → outcome, linearly"
)]
pub(crate) async fn check_overtime(
    ctx: &AppContext,
    run: &payroll_runs::Model,
) -> Result<OvertimeCheck> {
    use serde_json::json;
    use std::collections::BTreeMap;

    let slips = live_payslips(&mut *read_connection(ctx).await?, Some(run.pid), None).await?;
    let worker_pids: Vec<Uuid> = slips.iter().map(|slip| slip.worker_pid).collect();
    let people: BTreeMap<Uuid, workers::Model> = workers_by_pid(ctx, &worker_pids).await?;
    // The status a person recorded on each seat a worker held in the period, as the calculation reads it.
    let mut seats: BTreeMap<Uuid, Vec<String>> = BTreeMap::new();
    for (holder, status) in seats_in_period(
        &mut *read_connection(ctx).await?,
        &worker_pids,
        run.period_start.get(),
        run.period_end.get(),
    )
    .await?
    {
        seats.entry(holder).or_default().push(status);
    }
    // The caps count whole weeks from the start of the year, so the time and the holidays are read from a week before 1 January.
    let year_from = crate::controllers::tally::date_minus_days(
        crate::dates::ymd(i32::from(run.period_end.year()), 1, 1).unwrap_or(run.period_start.get()),
        6,
    )?;
    // A workweek that began before the period counts towards its thresholds (WPM-D169), as in the calculation.
    let read_back =
        crate::controllers::tally::date_minus_days(run.period_start.get(), WEEK_BEFORE_DAYS)?;
    let year_from = year_from.min(read_back);
    // Approved minutes by worker and day. On-call entries are not hours worked.
    let entries = sqlx::query!(
        "SELECT worker_pid, worked_on, minutes FROM time_entries
          WHERE worker_pid = ANY($1) AND status = 'approved' AND worked_on >= $2 AND worked_on <= $3
            AND kind <> 'on_call' AND deleted_at IS NULL",
        &worker_pids,
        SqlDate(year_from),
        run.period_end,
    )
    .fetch_all(db::pool(ctx))
    .await?;
    let mut days: BTreeMap<Uuid, BTreeMap<Date, u32>> = BTreeMap::new();
    let mut year_days: BTreeMap<Uuid, BTreeMap<Date, u32>> = BTreeMap::new();
    for entry in entries {
        let (worker, on) = (entry.worker_pid, entry.worked_on);
        let minutes = u32::try_from(entry.minutes.max(0_i32)).unwrap_or(0);
        crate::controllers::tally::add(
            year_days
                .entry(worker)
                .or_default()
                .entry(on.get())
                .or_default(),
            minutes,
        )?;
        if on.get() >= read_back {
            crate::controllers::tally::add(
                days.entry(worker).or_default().entry(on.get()).or_default(),
                minutes,
            )?;
        }
    }
    let profiles = super::jurisdictions::profiles_for(
        crate::db::pool(ctx),
        std::slice::from_ref(&run.organization_ref),
    )
    .await?;
    let empty = super::jurisdictions::Profile::default();
    let profile = profiles.get(&run.organization_ref).unwrap_or(&empty);
    let as_of = run.period_end.get();
    let month_minutes = tax_stub()
        .map_err(|message| Error::string(&message))?
        .0
        .month_minutes;

    let mut counts: BTreeMap<&'static str, u64> = [
        "derived",
        "exempt",
        "unknown",
        "no_limit_configured",
        "none_by_law",
        "not_derived",
    ]
    .into_iter()
    .map(|name| (name, 0))
    .collect();
    let mut reasons: BTreeMap<&'static str, u64> = BTreeMap::new();
    let no_days = BTreeMap::new();
    let holidays = holiday_dates(
        &mut *read_connection(ctx).await?,
        &run.organization_ref,
        year_from,
        run.period_end.get(),
    )
    .await?;
    let mut rows = Vec::with_capacity(slips.len());
    for slip in &slips {
        let found = statutory_outcome(
            people.get(&slip.worker_pid),
            seats.get(&slip.worker_pid).map_or(&[][..], Vec::as_slice),
            days.get(&slip.worker_pid).unwrap_or(&no_days),
            Some(year_days.get(&slip.worker_pid).unwrap_or(&no_days)),
            &OutcomeContext {
                profile,
                from: run.period_start.get(),
                as_of,
                currency: &slip.currency,
                month_minutes,
                holidays: &holidays,
            },
        );
        let (reason, name, extra) = (found.reason, found.name, found.extra);
        crate::controllers::tally::bump(counts.entry(name).or_default());
        if let Some(reason) = reason {
            crate::controllers::tally::bump(reasons.entry(reason).or_default());
        }
        let mut row = json!({ "worker_pid": slip.worker_pid, "outcome": name, "reason": reason });
        if let (Some(object), Some(more)) = (row.as_object_mut(), extra.as_object()) {
            object.extend(more.clone());
        }
        rows.push(row);
    }
    Ok(OvertimeCheck {
        payslips: slips.len(),
        counts,
        reasons,
        rows,
    })
}

/// What the compliance summary says about itself on every answer (WPM-R316).
const COMPLIANCE_NOTE: &str = "Anonymous and indicative. Counts of a finalised run's payslips by minimum-wage and statutory-overtime \
     outcome; a count under the small-group floor is withheld, and so is any count or total that would let it be worked out. No \
     person, pay figure or identifier is shown. An ok is not a statement that an employer complies.";

/// The finalised states a compliance inspector may see: a draft or calculated run is still being worked on.
const FINAL_STATES: &[&str] = &["approved", "paid"];

/// `GET /api/payroll-compliance/runs` — the finalised payroll runs of every organization, for a payroll compliance inspector
/// (WPM-R316): which run, where, when, and its state. Not the approver or the notes, which can name a person.
#[debug_handler]
async fn compliance_runs(State(ctx): State<AppContext>, page: super::Page) -> Result<Response> {
    let window = super::window(&page)?;
    let (limit, offset) = window.bounds();
    let finals: Vec<String> = FINAL_STATES.iter().map(|s| (*s).to_string()).collect();
    let rows = sqlx::query!(
        r#"SELECT pid, organization_ref, period_start AS "period_start: SqlDate", period_end AS "period_end: SqlDate", status
             FROM payroll_runs
            WHERE deleted_at IS NULL AND status = ANY($1)
            ORDER BY id LIMIT $2 OFFSET $3"#,
        &finals,
        limit,
        offset,
    )
    .fetch_all(db::pool(&ctx))
    .await?;
    Ok(window.respond(
        rows.iter()
            .map(|r| {
                serde_json::json!({
                    "pid": r.pid,
                    "organization_ref": r.organization_ref,
                    "period_start": r.period_start,
                    "period_end": r.period_end,
                    "status": r.status,
                })
            })
            .collect::<Vec<_>>(),
    ))
}

/// A suppressed table as JSON: each outcome's count or `null` where withheld, and the total or `null`.
fn suppressed_json(
    table: &crate::rules::suppression::Suppressed<&'static str>,
) -> serde_json::Value {
    let cells: serde_json::Map<String, serde_json::Value> = table
        .cells
        .iter()
        .map(|(name, n)| ((*name).to_string(), serde_json::json!(n)))
        .collect();
    serde_json::json!({ "counts": cells, "total": table.total })
}

/// `GET /api/payroll-compliance/runs/{pid}` — one finalised run's anonymous compliance summary (WPM-R316, WPM-D259): payslips by
/// minimum-wage outcome and by statutory-overtime outcome, and the reasons an outcome was unknown, each count under the small-group
/// floor withheld with complementary suppression. A run that is not approved or paid is `404`. The read is audited, with counts.
#[debug_handler]
async fn compliance_summary(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Path(pid): Path<String>,
) -> Result<Response> {
    use serde_json::json;

    let run = find_run(&ctx, records::parse_pid(&pid)?).await?;
    if !FINAL_STATES.contains(&run.status.as_str()) {
        return Err(Error::NotFound);
    }
    let floor = crate::rules::equality_monitoring::DEFAULT_FLOOR;
    let wage = check_minimum_wage(&ctx, &run, &mut std::collections::BTreeMap::new()).await?;
    let overtime = check_overtime(&ctx, &run).await?;
    // Each pair of tables: the outcomes, and the reasons behind the outcomes named, which are withheld with them.
    let tables = |outcomes: &std::collections::BTreeMap<&'static str, u64>,
                  reasons: &std::collections::BTreeMap<&'static str, u64>,
                  carriers: &[&str]| {
        let cells = |counts: &std::collections::BTreeMap<&'static str, u64>| {
            counts.iter().map(|(k, v)| (*k, *v)).collect::<Vec<_>>()
        };
        let outcomes = rules::compliance_counts(&cells(outcomes), floor);
        let reasons = rules::compliance_reasons(&outcomes, carriers, &cells(reasons), floor);
        (suppressed_json(&outcomes), suppressed_json(&reasons))
    };
    let payslips = rules::compliance_counts(
        &[("payslips", u64::try_from(wage.payslips).unwrap_or(u64::MAX))],
        floor,
    );
    let (outcomes, reasons) = tables(&wage.counts, &wage.reasons, &["unknown"]);
    let minimum_wage = json!({ "outcomes": outcomes, "unknown_reasons": reasons });
    let (outcomes, reasons) = tables(
        &overtime.counts,
        &overtime.reasons,
        &["unknown", "not_derived"],
    );
    let overtime_table = json!({ "outcomes": outcomes, "reasons": reasons });
    let body = json!({
        "run_pid": run.pid,
        "organization_ref": run.organization_ref,
        "period_start": run.period_start,
        "period_end": run.period_end,
        "status": run.status,
        "indicative": true,
        "note": COMPLIANCE_NOTE,
        "small_group_floor": floor,
        "payslips": payslips.total,
        "minimum_wage": minimum_wage,
        "overtime": overtime_table,
    });
    db::audit(
        &mut *read_connection(&ctx).await?,
        "payroll_run",
        run.pid,
        "compliance_summarized",
        caller.actor(),
        Some(json!({ "minimum_wage": minimum_wage, "overtime": overtime_table })),
    )
    .await?;
    format::json(body)
}

/// The payroll routes.
pub fn routes() -> Routes {
    Routes::new()
        .prefix("/api")
        .add("/payroll-runs", post(create_run))
        .add("/payroll-runs", get(list_runs))
        .add("/payroll-runs/{pid}", get(get_run))
        .add("/payroll-runs/{pid}/calculate", post(calculate_run))
        .add("/payroll-runs/{pid}/approve", post(approve_run))
        .add("/payroll-runs/{pid}/pay", post(pay_run))
        .add("/payroll-runs/{pid}/reopen", post(reopen_run))
        .add("/payroll-runs/{pid}/payslips", get(run_payslips))
        .add("/payroll-runs/{pid}/exceptions", get(exceptions))
        .add(
            "/payroll-runs/{pid}/minimum-wage-check",
            get(minimum_wage_check),
        )
        .add("/payroll-runs/{pid}/overtime-check", get(overtime_check))
        .add("/payroll-compliance/runs", get(compliance_runs))
        .add("/payroll-compliance/runs/{pid}", get(compliance_summary))
        .add("/workers/{pid}/payslips", get(worker_payslips))
        .add("/benchmarks", post(create_benchmark))
        .add("/benchmarks", get(list_benchmarks))
        .add("/benchmarks/comparison", get(benchmark_comparison))
}

#[cfg(test)]
mod tests {
    #[test]
    fn large_exceptions_are_paged_without_truncating_either_list() {
        use serde_json::json;
        for size in [10, 256 * 1024, 16 * 1024 * 1024] {
            let mut answer = json!({"revision":"v1"});
            super::attach_exceptions(
                &mut answer,
                vec![json!({"reason":"no_salary"})],
                vec![json!({"plan":"x".repeat(size)})],
            );
            assert_eq!(answer["revision"], "v1");
            for key in ["left_off", "benefits_not_deducted"] {
                assert_eq!(answer[key].is_null(), size > 10);
            }
            assert!(answer.to_string().len() < 1024);
        }
    }

    use super::*;

    /// A lookup over a fixed table, standing in for the environment.
    fn table(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> + use<> {
        let owned: Vec<(String, String)> = pairs
            .iter()
            .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
            .collect();
        move |name: &str| {
            owned
                .iter()
                .find(|(k, _)| k == name)
                .map(|(_, v)| v.clone())
        }
    }

    fn stub(pairs: &[(&str, &str)]) -> Result<(rules::TaxStub, bool), String> {
        tax_stub_from(&table(pairs))
    }

    fn day(pairs: &[(&str, &str)]) -> Result<i32, String> {
        contracted_day_from(&table(pairs))
    }

    #[test]
    fn nothing_set_is_the_example() {
        assert_eq!(stub(&[]), Ok((rules::TaxStub::example(), false)));
        // Blank counts as unset.
        assert_eq!(
            stub(&[
                ("WORKFORCE_PLANNING_MANAGEMENT_PAYROLL_STUB_CURRENCY", "  "),
                (
                    "WORKFORCE_PLANNING_MANAGEMENT_PAYROLL_STUB_RATE_PERCENT",
                    ""
                )
            ]),
            Ok((rules::TaxStub::example(), false))
        );
    }

    #[test]
    fn a_whole_stub_in_another_currency_is_taken() {
        let (yen, configured) = stub(&[
            (
                "WORKFORCE_PLANNING_MANAGEMENT_PAYROLL_STUB_CURRENCY",
                " JPY ",
            ),
            (
                "WORKFORCE_PLANNING_MANAGEMENT_PAYROLL_STUB_ALLOWANCE_MINOR",
                "100000",
            ),
            (
                "WORKFORCE_PLANNING_MANAGEMENT_PAYROLL_STUB_RATE_PERCENT",
                "10",
            ),
            (
                "WORKFORCE_PLANNING_MANAGEMENT_PAYROLL_MONTH_MINUTES",
                "9600",
            ),
        ])
        .unwrap();
        assert!(configured);
        assert_eq!(
            yen,
            rules::TaxStub {
                currency: "JPY".to_string(),
                allowance_minor: 100_000,
                rate_percent: 10,
                month_minutes: 9_600,
            }
        );
    }

    #[test]
    fn another_currency_needs_its_own_allowance_and_rate() {
        // The example's pounds are never read as yen: with either missing, the settings are refused, naming the currency setting.
        for pairs in [
            &[("WORKFORCE_PLANNING_MANAGEMENT_PAYROLL_STUB_CURRENCY", "JPY")][..],
            &[
                ("WORKFORCE_PLANNING_MANAGEMENT_PAYROLL_STUB_CURRENCY", "JPY"),
                (
                    "WORKFORCE_PLANNING_MANAGEMENT_PAYROLL_STUB_ALLOWANCE_MINOR",
                    "100000",
                ),
            ][..],
            &[
                ("WORKFORCE_PLANNING_MANAGEMENT_PAYROLL_STUB_CURRENCY", "JPY"),
                (
                    "WORKFORCE_PLANNING_MANAGEMENT_PAYROLL_STUB_RATE_PERCENT",
                    "10",
                ),
            ][..],
        ] {
            let error = stub(pairs).unwrap_err();
            assert!(
                error.contains("PAYROLL_STUB_CURRENCY needs"),
                "{pairs:?}: {error}"
            );
        }
        // The month minutes are their own setting and still apply.
        let (s, configured) = stub(&[(
            "WORKFORCE_PLANNING_MANAGEMENT_PAYROLL_MONTH_MINUTES",
            "9600",
        )])
        .unwrap();
        assert!(configured);
        assert_eq!(s.currency, "GBP");
        assert_eq!(s.month_minutes, 9_600);
    }

    #[test]
    fn the_examples_own_currency_may_change_one_figure() {
        let (s, configured) = stub(&[(
            "WORKFORCE_PLANNING_MANAGEMENT_PAYROLL_STUB_RATE_PERCENT",
            "25",
        )])
        .unwrap();
        assert!(configured);
        assert_eq!(
            s,
            rules::TaxStub {
                rate_percent: 25,
                ..rules::TaxStub::example()
            }
        );
        let (s, configured) = stub(&[
            ("WORKFORCE_PLANNING_MANAGEMENT_PAYROLL_STUB_CURRENCY", "GBP"),
            (
                "WORKFORCE_PLANNING_MANAGEMENT_PAYROLL_STUB_ALLOWANCE_MINOR",
                "0",
            ),
        ])
        .unwrap();
        assert!(configured);
        assert_eq!(s.allowance_minor, 0);
    }

    #[test]
    fn a_setting_that_does_not_check_is_refused_and_never_half_applied() {
        for pairs in [
            // Not ISO 4217, or not upper case.
            &[
                ("WORKFORCE_PLANNING_MANAGEMENT_PAYROLL_STUB_CURRENCY", "XYZ"),
                (
                    "WORKFORCE_PLANNING_MANAGEMENT_PAYROLL_STUB_ALLOWANCE_MINOR",
                    "1",
                ),
                (
                    "WORKFORCE_PLANNING_MANAGEMENT_PAYROLL_STUB_RATE_PERCENT",
                    "1",
                ),
            ][..],
            &[
                ("WORKFORCE_PLANNING_MANAGEMENT_PAYROLL_STUB_CURRENCY", "jpy"),
                (
                    "WORKFORCE_PLANNING_MANAGEMENT_PAYROLL_STUB_ALLOWANCE_MINOR",
                    "1",
                ),
                (
                    "WORKFORCE_PLANNING_MANAGEMENT_PAYROLL_STUB_RATE_PERCENT",
                    "1",
                ),
            ][..],
            // Out of range.
            &[
                (
                    "WORKFORCE_PLANNING_MANAGEMENT_PAYROLL_STUB_RATE_PERCENT",
                    "101",
                ),
                (
                    "WORKFORCE_PLANNING_MANAGEMENT_PAYROLL_MONTH_MINUTES",
                    "9600",
                ),
            ][..],
            &[(
                "WORKFORCE_PLANNING_MANAGEMENT_PAYROLL_STUB_ALLOWANCE_MINOR",
                "-1",
            )][..],
            &[("WORKFORCE_PLANNING_MANAGEMENT_PAYROLL_MONTH_MINUTES", "0")][..],
            &[(
                "WORKFORCE_PLANNING_MANAGEMENT_PAYROLL_MONTH_MINUTES",
                "99999999",
            )][..],
        ] {
            let error = stub(pairs).unwrap_err();
            assert!(error.contains("do not check"), "{pairs:?}: {error}");
        }
        // Not a whole number: refused, naming the setting.
        for (name, text) in [
            (
                "WORKFORCE_PLANNING_MANAGEMENT_PAYROLL_STUB_RATE_PERCENT",
                "12.5",
            ),
            (
                "WORKFORCE_PLANNING_MANAGEMENT_PAYROLL_STUB_ALLOWANCE_MINOR",
                "lots",
            ),
        ] {
            let error = stub(&[(name, text)]).unwrap_err();
            assert!(error.contains(name), "{name}: {error}");
        }
    }

    #[test]
    fn the_contracted_day_is_one_to_a_full_day() {
        const NAME: &str = "WORKFORCE_PLANNING_MANAGEMENT_CONTRACTED_DAY_MINUTES";
        assert_eq!(day(&[]), Ok(workforce::CONTRACTED_DAY_MINUTES));
        assert_eq!(day(&[(NAME, " 480 ")]), Ok(480));
        assert_eq!(day(&[(NAME, "1")]), Ok(1));
        assert_eq!(day(&[(NAME, "1440")]), Ok(1_440));
        for junk in ["0", "1441", "-5", "7.5h", "eight hours"] {
            let error = day(&[(NAME, junk)]).unwrap_err();
            assert!(error.contains(NAME), "{junk}: {error}");
        }
    }
}
