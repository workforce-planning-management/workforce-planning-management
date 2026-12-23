//! **`/api/me`: what a worker does about themself** (WPM-R124, WPM-R129, WPM-R130, WPM-D76).
//!
//! Every route here resolves the person from the verified token alone: there is no worker id in
//! the path for anyone to change. The writes among them are the explicit allow-list in
//! [`crate::rules::self_service`]; they skip the policy's action check (which lets only HR write)
//! and nothing else, and a valid token is still required.
//!
//! - **Contact details**: home address, telephone numbers, personal e-mail. Replaced as a whole;
//!   the audit entry says they changed, never what they were; the old value is not kept.
//! - **Emergency contacts**: the existing rules (a limit, a ranking), written by the worker.
//! - **My time-off**: allowances, days remaining and past absence, read-only. No reason for sick
//!   leave, and no score of any kind.
//!
//! HR and payroll read a worker's contact details at `GET /api/workers/{pid}/contact-details`
//! (the worker and privileged callers only, by the need-to-know guard); that read is audited.

use axa::error::ErrorDetail;
use axa::extract::{Json, Path};
use axa::prelude::*;
use serde::Deserialize;
use serde_json::json;

use super::contacts::{
    ContactPayload, ContactUpdate, add_contact_for, delete_contact_for, find_contact,
    list_contacts_for, update_contact_for,
};
use super::equality_monitoring::{
    DeclarePayload, declare_for, view_for as view_equality_for,
    withdraw_for as withdraw_equality_for,
};
use super::flexible_working::{
    AppealPayload, RequestPayload, RespondPayload, appeal_for, create_for as create_flexible_for,
    list_for as list_flexible_for, respond_for, withdraw_for as withdraw_flexible_for,
};
use super::health_requirements::view_for as view_health_for;
use super::pay_information::{
    ask_for as ask_pay_information_for, list_for as list_pay_information_for,
};
use super::resignations::{LogPayload, latest, log_for, own_json, withdraw_for};
use super::workforce::{LeaveRequestPayload, create_leave_for, decide_leave};
use super::{record_rejection, unprocessable};
use crate::auth::{self, MaybeAuthUser};
use crate::db;
use crate::models::_entities::{worker_contact_details, workers};
use crate::models::records;
use crate::rules::contact_details as contact_rules;
use crate::rules::phone as phone_rules;
use crate::rules::time_off as time_rules;

/// The refusal of a caller with no valid token.
fn sign_in_first() -> Error {
    Error::CustomError(
        axum::http::StatusCode::UNAUTHORIZED,
        ErrorDetail::new("unauthorized", "sign in to use /api/me"),
    )
}

/// The caller's own worker record: the one the request names (`?worker={pid}`, WPM-D269), else, for a person with several
/// (in several organizations), the earliest one still employed, else the earliest. A named record that is not the
/// caller's own is a `404`, as one that does not exist is.
pub(crate) async fn me_worker(ctx: &AppContext, caller: &MaybeAuthUser) -> Result<workers::Model> {
    let named = caller
        .named_record()
        .map(|raw| {
            raw.parse::<uuid::Uuid>()
                .map_err(|_| unprocessable("worker must be the pid of one of your own records"))
        })
        .transpose()?;
    my_record(ctx, caller, named).await
}

/// The caller's own worker record with this pid, else as [`me_worker`] chooses. For a route that takes the record in its body.
pub(crate) async fn my_record(
    ctx: &AppContext,
    caller: &MaybeAuthUser,
    named: Option<uuid::Uuid>,
) -> Result<workers::Model> {
    let Some(claims) = caller.claims() else {
        return Err(sign_in_first());
    };
    let mut rows = sqlx::query_as!(
        workers::Model,
        r#"SELECT created_at AS "created_at: _", updated_at AS "updated_at: _", id, pid, person_ref,
                  upstream_worker_ref, organization_ref, worker_number, display_name, status, employment_type,
                  fte_percent, department, job_title, location, work_jurisdiction, manager_pid, salary_minor,
                  salary_currency, hired_on, terminated_on, engagement_ends_on, deleted_at AS "deleted_at: _"
             FROM workers WHERE person_ref = $1 AND deleted_at IS NULL ORDER BY id"#,
        format!("person:{}", claims.sub),
    )
    .fetch_all(db::pool(ctx))
    .await?;
    if let Some(pid) = named {
        return rows
            .into_iter()
            .find(|w| w.pid == pid)
            .ok_or(Error::NotFound);
    }
    if let Some(i) = rows.iter().position(|w| w.terminated_on.is_none()) {
        return Ok(rows.swap_remove(i));
    }
    rows.into_iter().next().ok_or(Error::NotFound)
}

/// The worker a row belongs to, when that is the caller, whichever of their records it is; else a `404`.
pub(crate) async fn my_row_owner(
    ctx: &AppContext,
    caller: &MaybeAuthUser,
    worker_pid: uuid::Uuid,
) -> Result<workers::Model> {
    let Some(claims) = caller.claims() else {
        return Err(sign_in_first());
    };
    let worker = records::worker_by_pid(ctx, worker_pid).await?;
    if !crate::rules::career::is_self(&claims.sub, &worker.person_ref) {
        return Err(Error::NotFound);
    }
    Ok(worker)
}

// ─── Contact details ────────────────────────────────────────────────────────

fn details_json(row: &worker_contact_details::Model) -> serde_json::Value {
    json!({
        "address_line1": row.address_line1,
        "address_line2": row.address_line2,
        "city": row.city,
        "region": row.region,
        "postcode": row.postcode,
        "address_text": row.address_text,
        "country": row.country,
        "phone_mobile": row.phone_mobile,
        "phone_mobile_digits": row.phone_mobile_digits,
        "phone_mobile_e164": row.phone_mobile_e164,
        "phone_home": row.phone_home,
        "phone_home_digits": row.phone_home_digits,
        "phone_home_e164": row.phone_home_e164,
        "personal_email": row.personal_email,
        "on_behalf": row.on_behalf,
    })
}

async fn details_of(
    ctx: &AppContext,
    worker_pid: uuid::Uuid,
) -> Result<Option<worker_contact_details::Model>> {
    details_on(&mut *db::pool(ctx).acquire().await?, worker_pid).await
}

/// A worker's contact details, read on `connection`.
async fn details_on(
    connection: &mut sqlx::PgConnection,
    worker_pid: uuid::Uuid,
) -> Result<Option<worker_contact_details::Model>> {
    Ok(sqlx::query_as!(
        worker_contact_details::Model,
        r#"SELECT created_at AS "created_at: _", updated_at AS "updated_at: _", id, worker_pid, address_line1, address_line2,
                  city, region, postcode, address_text, country, phone_mobile, phone_home, personal_email,
                  phone_mobile_digits, phone_mobile_e164, phone_home_digits, phone_home_e164, recorded_by, on_behalf
             FROM worker_contact_details WHERE worker_pid = $1"#,
        worker_pid,
    )
    .fetch_optional(connection)
    .await?)
}

/// The derived forms of a worker's two numbers (WPM-D152): ASCII digits, and E.164 read in the address's country, else
/// the country of the place the work is done.
fn phone_forms(
    country: Option<&str>,
    mobile: Option<&str>,
    home: Option<&str>,
    work_jurisdiction: Option<&str>,
) -> (phone_rules::Forms, phone_rules::Forms) {
    let country = phone_rules::country_for(country, work_jurisdiction);
    (
        phone_rules::forms(mobile, country),
        phone_rules::forms(home, country),
    )
}

/// Re-derive the E.164 forms of `worker`'s numbers after the place of work changed (an address country, where there is
/// one, still wins). Runs on the caller's connection or transaction.
///
/// # Errors
///
/// A database error.
pub(crate) async fn refresh_phone_forms(
    connection: &mut sqlx::PgConnection,
    worker: &workers::Model,
) -> Result<()> {
    let Some(row) = details_on(&mut *connection, worker.pid).await? else {
        return Ok(());
    };
    let (mobile, home) = phone_forms(
        row.country.as_deref(),
        row.phone_mobile.as_deref(),
        row.phone_home.as_deref(),
        worker.work_jurisdiction.as_deref(),
    );
    if mobile.e164 == row.phone_mobile_e164 && home.e164 == row.phone_home_e164 {
        return Ok(());
    }
    sqlx::query!(
        "UPDATE worker_contact_details SET phone_mobile_e164 = $2, phone_home_e164 = $3 WHERE id = $1",
        row.id,
        mobile.e164,
        home.e164,
    )
    .execute(connection)
    .await?;
    Ok(())
}

/// `GET /api/me/contact-details` — the caller's own, or `null`.
#[debug_handler]
async fn get_my_details(State(ctx): State<AppContext>, caller: MaybeAuthUser) -> Result<Response> {
    let worker = me_worker(&ctx, &caller).await?;
    let row = details_of(&ctx, worker.pid).await?;
    format::json(json!({ "contact_details": row.as_ref().map(details_json) }))
}

/// `GET /api/me/countries` — the country codes the caller's organization has added that ISO 3166-1 lacks (WPM-D152), for the
/// contact details picker; the ISO 3166-1 codes themselves are the UI's own list, named by the browser.
#[debug_handler]
async fn my_countries(State(ctx): State<AppContext>, caller: MaybeAuthUser) -> Result<Response> {
    let worker = me_worker(&ctx, &caller).await?;
    let added =
        super::jurisdictions::deployer_countries(crate::db::pool(&ctx), &worker.organization_ref)
            .await?;
    format::json(json!({
        "deployer_codes": added
            .into_iter()
            .map(|(code, name)| json!({ "code": code, "name": name }))
            .collect::<Vec<_>>(),
    }))
}

/// `PUT /api/me/contact-details` body. A field left out, or blank, is cleared: this replaces the
/// whole record.
#[derive(Debug, Default, Deserialize)]
struct DetailsPayload {
    #[serde(default)]
    address_line1: Option<String>,
    #[serde(default)]
    address_line2: Option<String>,
    #[serde(default)]
    city: Option<String>,
    #[serde(default)]
    region: Option<String>,
    #[serde(default)]
    postcode: Option<String>,
    /// The whole address as one free-text block (WPM-D152), for a country the UI's table lacks.
    #[serde(default)]
    address_text: Option<String>,
    #[serde(default)]
    country: Option<String>,
    #[serde(default)]
    phone_mobile: Option<String>,
    #[serde(default)]
    phone_home: Option<String>,
    #[serde(default)]
    personal_email: Option<String>,
}

impl DetailsPayload {
    fn cleaned(&self) -> contact_rules::Details {
        let c = |v: &Option<String>| contact_rules::clean(v.as_deref());
        contact_rules::Details {
            address_line1: c(&self.address_line1),
            address_line2: c(&self.address_line2),
            city: c(&self.city),
            region: c(&self.region),
            postcode: c(&self.postcode),
            address_text: contact_rules::clean_block(self.address_text.as_deref()),
            country: c(&self.country).map(|v| v.to_ascii_uppercase()),
            phone_mobile: c(&self.phone_mobile),
            phone_home: c(&self.phone_home),
            personal_email: c(&self.personal_email),
        }
    }
}

/// `PUT /api/me/contact-details` — replace the caller's own details. The audit entry says they
/// changed, not what they were; the previous value is not kept.
#[debug_handler]
async fn set_my_details(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Json(payload): Json<DetailsPayload>,
) -> Result<Response> {
    let worker = me_worker(&ctx, &caller).await?;
    let details = payload.cleaned();
    contact_rules::validate(&details).map_err(|e| unprocessable(&e))?;
    if let Some(country) = &details.country {
        let added: Vec<String> = super::jurisdictions::deployer_countries(
            crate::db::pool(&ctx),
            &worker.organization_ref,
        )
        .await?
        .into_iter()
        .map(|(code, _)| code)
        .collect();
        contact_rules::validate_country_known(country, &added).map_err(|e| unprocessable(&e))?;
    }
    let (mobile, home) = phone_forms(
        details.country.as_deref(),
        details.phone_mobile.as_deref(),
        details.phone_home.as_deref(),
        worker.work_jurisdiction.as_deref(),
    );
    let mut tx = db::pool(&ctx).begin().await?;
    // One record per worker, replaced as a whole.
    let saved = sqlx::query_as!(
        worker_contact_details::Model,
        r#"INSERT INTO worker_contact_details
                  (worker_pid, address_line1, address_line2, city, region, postcode, address_text, country, phone_mobile,
                   phone_home, phone_mobile_digits, phone_mobile_e164, phone_home_digits, phone_home_e164, personal_email,
                   recorded_by, on_behalf)
           VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, false)
           ON CONFLICT (worker_pid) DO UPDATE
              SET address_line1 = EXCLUDED.address_line1, address_line2 = EXCLUDED.address_line2, city = EXCLUDED.city,
                  region = EXCLUDED.region, postcode = EXCLUDED.postcode, address_text = EXCLUDED.address_text,
                  country = EXCLUDED.country, phone_mobile = EXCLUDED.phone_mobile, phone_home = EXCLUDED.phone_home,
                  phone_mobile_digits = EXCLUDED.phone_mobile_digits, phone_mobile_e164 = EXCLUDED.phone_mobile_e164,
                  phone_home_digits = EXCLUDED.phone_home_digits, phone_home_e164 = EXCLUDED.phone_home_e164,
                  personal_email = EXCLUDED.personal_email, recorded_by = EXCLUDED.recorded_by, on_behalf = false
           RETURNING created_at AS "created_at: _", updated_at AS "updated_at: _", id, worker_pid, address_line1,
                     address_line2, city, region, postcode, address_text, country, phone_mobile, phone_home, personal_email,
                     phone_mobile_digits, phone_mobile_e164, phone_home_digits, phone_home_e164, recorded_by, on_behalf"#,
        worker.pid,
        details.address_line1,
        details.address_line2,
        details.city,
        details.region,
        details.postcode,
        details.address_text,
        details.country,
        details.phone_mobile,
        details.phone_home,
        mobile.digits,
        mobile.e164,
        home.digits,
        home.e164,
        details.personal_email,
        caller.actor(),
    )
    .fetch_one(&mut *tx)
    .await?;
    db::audit(
        &mut tx,
        "worker",
        worker.pid,
        "contact_details_set",
        caller.actor(),
        None,
    )
    .await?;
    tx.commit().await?;
    format::json(json!({ "contact_details": details_json(&saved) }))
}

/// `DELETE /api/me/contact-details` — remove them all (none recorded is a 404).
#[debug_handler]
async fn clear_my_details(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
) -> Result<Response> {
    let worker = me_worker(&ctx, &caller).await?;
    let row = details_of(&ctx, worker.pid).await?.ok_or(Error::NotFound)?;
    let mut tx = db::pool(&ctx).begin().await?;
    sqlx::query!("DELETE FROM worker_contact_details WHERE id = $1", row.id)
        .execute(&mut *tx)
        .await?;
    db::audit(
        &mut tx,
        "worker",
        worker.pid,
        "contact_details_cleared",
        caller.actor(),
        None,
    )
    .await?;
    tx.commit().await?;
    format::empty()
}

/// `GET /api/workers/{pid}/contact-details` — for HR and payroll (and the worker). Each read by
/// someone other than the worker is audited, without the values.
#[debug_handler]
async fn get_worker_details(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Path(pid): Path<String>,
) -> Result<Response> {
    let worker = records::worker_by_pid(&ctx, records::parse_pid(&pid)?).await?;
    auth::authorize_record(
        &caller,
        authentication_verifier::Action::Read,
        &auth::worker_resource_attrs(&worker),
    )
    .map_err(record_rejection)?;
    let row = details_of(&ctx, worker.pid).await?;
    if row.is_some() && auth::acting_for_other(&caller, &worker.person_ref) {
        db::audit(
            &mut *db::pool(&ctx).acquire().await?,
            "worker",
            worker.pid,
            "contact_details_read",
            caller.actor(),
            None,
        )
        .await?;
    }
    format::json(json!({ "contact_details": row.as_ref().map(details_json) }))
}

/// A worker a telephone search found.
struct Found {
    pid: uuid::Uuid,
    worker_number: String,
    display_name: String,
}

#[derive(Debug, Deserialize)]
struct PhoneSearch {
    organization: String,
    phone: String,
}

/// `GET /api/contact-details/search?organization=&phone=` — HR finds the workers of an organization whose own mobile or
/// home number is `phone` (WPM-D152). The comparison is over the stored ASCII digits and E.164 forms, never the typed
/// text, so a number typed in Arabic-Indic digits is found by one typed in ASCII. The answer names the workers and
/// which of their numbers matched, never a number; each worker found is audited (`contact_details_found`), without it.
#[debug_handler]
async fn search_by_phone(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    axa::extract::Query(q): axa::extract::Query<PhoneSearch>,
) -> Result<Response> {
    super::ensure_valid(&super::pay_transparency::organization_problems(
        &q.organization,
    ))?;
    super::ensure_org_in_scope(&ctx, &caller, &q.organization).await?;
    if !super::policies::privileged(&ctx, &caller, &q.organization).await? {
        return Err(super::forbidden(
            "searching contact details by telephone number is HR's",
        ));
    }
    if phone_rules::search_digits(&q.phone).is_none_or(|k| k.len() < phone_rules::SEARCH_MIN) {
        return Err(unprocessable(&format!(
            "phone must be a telephone number with at least {} digits after any leading zeros",
            phone_rules::SEARCH_MIN
        )));
    }
    // Each live worker of the organization with contact details: who they are, and the stored forms of their numbers.
    let rows = sqlx::query!(
        "SELECT w.pid, w.worker_number, w.display_name, d.phone_mobile_digits, d.phone_mobile_e164,
                d.phone_home_digits, d.phone_home_e164
           FROM worker_contact_details d JOIN workers w ON w.pid = d.worker_pid
          WHERE w.organization_ref = $1 AND w.deleted_at IS NULL",
        q.organization,
    )
    .fetch_all(db::pool(&ctx))
    .await?;
    let mut found = Vec::new();
    for details in rows {
        let worker = Found {
            pid: details.pid,
            worker_number: details.worker_number.clone(),
            display_name: details.display_name.clone(),
        };
        let matched: Vec<&str> = [
            (
                "phone_mobile",
                &details.phone_mobile_digits,
                &details.phone_mobile_e164,
            ),
            (
                "phone_home",
                &details.phone_home_digits,
                &details.phone_home_e164,
            ),
        ]
        .into_iter()
        .filter(|(_, digits, e164)| {
            phone_rules::matches(digits.as_deref(), e164.as_deref(), &q.phone)
        })
        .map(|(field, _, _)| field)
        .collect();
        if !matched.is_empty() {
            found.push((worker, matched));
        }
    }
    found.sort_by(|a, b| a.0.worker_number.cmp(&b.0.worker_number));
    let mut tx = db::pool(&ctx).begin().await?;
    for (worker, _) in &found {
        db::audit(
            &mut tx,
            "worker",
            worker.pid,
            "contact_details_found",
            caller.actor(),
            None,
        )
        .await?;
    }
    tx.commit().await?;
    format::json(json!({
        "workers": found.iter().map(|(w, matched)| json!({
            "pid": w.pid,
            "worker_number": w.worker_number,
            "display_name": w.display_name,
            "matched": matched,
        })).collect::<Vec<_>>(),
    }))
}

// ─── Emergency contacts ─────────────────────────────────────────────────────

/// `GET /api/me/emergency-contacts`.
#[debug_handler]
async fn list_my_contacts(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
) -> Result<Response> {
    let worker = me_worker(&ctx, &caller).await?;
    list_contacts_for(&ctx, &worker).await
}

/// `POST /api/me/emergency-contacts`.
#[debug_handler]
async fn add_my_contact(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Json(payload): Json<ContactPayload>,
) -> Result<Response> {
    let worker = me_worker(&ctx, &caller).await?;
    add_contact_for(&ctx, &caller, &worker, payload).await
}

/// `PUT /api/me/emergency-contacts/{pid}` — one of the caller's own; anyone else's is a 404.
#[debug_handler]
async fn update_my_contact(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Path(pid): Path<String>,
    Json(payload): Json<ContactUpdate>,
) -> Result<Response> {
    let worker = me_worker(&ctx, &caller).await?;
    let row = find_contact(&ctx, &pid).await?;
    if row.worker_pid != worker.pid {
        return Err(Error::NotFound);
    }
    update_contact_for(&ctx, &caller, &worker, row, payload).await
}

/// `DELETE /api/me/emergency-contacts/{pid}`.
#[debug_handler]
async fn delete_my_contact(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Path(pid): Path<String>,
) -> Result<Response> {
    let worker = me_worker(&ctx, &caller).await?;
    let row = find_contact(&ctx, &pid).await?;
    if row.worker_pid != worker.pid {
        return Err(Error::NotFound);
    }
    delete_contact_for(&ctx, &caller, &worker, row).await
}

// ─── My time-off ────────────────────────────────────────────────────────────

/// Query for the time-off view.
#[derive(Debug, Deserialize)]
struct TimeOffQuery {
    year: Option<i32>,
}

/// `GET /api/me/time-off?year=` — allowances, days taken, booked and remaining, the year's
/// requests, and past absence by year. In calendar days. Read-only, and the caller's own.
#[debug_handler]
async fn my_time_off(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    axa::extract::Query(query): axa::extract::Query<TimeOffQuery>,
) -> Result<Response> {
    let worker = me_worker(&ctx, &caller).await?;
    let today = crate::dates::today();
    let year = query.year.unwrap_or_else(|| i32::from(today.year()));
    let entitlements: Vec<time_rules::Entitlement> = sqlx::query!(
        "SELECT kind, year, entitled_days, used_days FROM leave_entitlements
          WHERE worker_pid = $1 AND deleted_at IS NULL ORDER BY id",
        worker.pid,
    )
    .fetch_all(db::pool(&ctx))
    .await?
    .into_iter()
    .map(|e| time_rules::Entitlement {
        kind: e.kind,
        year: e.year,
        entitled: e.entitled_days,
        used: e.used_days,
    })
    .collect();
    let rows = sqlx::query!(
        "SELECT pid, kind, start_on, end_on, days, status, reason FROM leave_requests
          WHERE worker_pid = $1 AND deleted_at IS NULL ORDER BY start_on, id",
        worker.pid,
    )
    .fetch_all(db::pool(&ctx))
    .await?;
    let requests: Vec<time_rules::Request> = rows
        .iter()
        .map(|r| time_rules::Request {
            kind: r.kind.clone(),
            start_on: r.start_on.get(),
            end_on: r.end_on.get(),
            days: r.days,
            status: r.status.clone(),
        })
        .collect();
    let balances: Vec<serde_json::Value> = time_rules::balances(&entitlements, &requests, today)
        .ok_or_else(|| unprocessable("a leave total is too large to show"))?
        .into_iter()
        .filter(|b| b.year == year)
        .map(|b| {
            json!({
                "kind": b.kind, "year": b.year, "entitled": b.entitled, "used": b.used,
                "taken": b.taken, "booked": b.booked, "requested": b.requested,
                "remaining": b.remaining,
                "remaining_if_requested_approved": b.remaining_if_requested_approved,
            })
        })
        .collect();
    let year_requests: Vec<serde_json::Value> = rows
        .iter()
        .filter(|r| i32::from(r.start_on.year()) == year)
        .map(|r| {
            json!({
                "pid": r.pid, "kind": r.kind, "start_on": r.start_on, "end_on": r.end_on,
                "days": r.days, "status": r.status,
                // Sick leave never carries a reason (WPM-D73); nothing is shown for it.
                "reason": if r.kind == "sick" { None } else { r.reason.clone() },
            })
        })
        .collect();
    let history: Vec<serde_json::Value> = time_rules::history(&requests, today)
        .ok_or_else(|| unprocessable("a leave total is too large to show"))?
        .into_iter()
        .map(|(y, absences)| {
            json!({
                "year": y,
                "absences": absences.into_iter().map(|a| json!({
                    "kind": a.kind, "absences": a.absences, "days": a.days,
                })).collect::<Vec<_>>(),
            })
        })
        .collect();
    format::json(json!({
        "unit": "calendar_days",
        "as_of": today,
        "year": year,
        "balances": balances,
        "requests": year_requests,
        "history": history,
        "derivation": "remaining = days allowed less the days the service has already subtracted for approved \
                       requests. Taken is approved and over; booked is approved and still to come or under \
                       way; requested awaits a decision. A kind with no allowance recorded has no remaining \
                       figure (unknown, not zero). A request counts in the year it starts. Past absence \
                       counts approved requests that are over. No rate, trigger or score is computed.",
    }))
}

// ─── My leave requests ──────────────────────────────────────────────────────

/// `POST /api/me/leave-requests` — request leave for the caller. The same checks as HR's route:
/// the balance, and no reason on sick leave. A person with authority still decides it.
#[debug_handler]
async fn request_my_leave(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Json(payload): Json<LeaveRequestPayload>,
) -> Result<Response> {
    let worker = me_worker(&ctx, &caller).await?;
    create_leave_for(&ctx, &caller, &worker, payload).await
}

/// `POST /api/me/leave-requests/{pid}/cancel` — cancel one of the caller's own requests while it
/// awaits a decision, or once approved if it has not started. Anyone else's is a 404.
#[debug_handler]
async fn cancel_my_leave(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Path(pid): Path<String>,
) -> Result<Response> {
    let worker = me_worker(&ctx, &caller).await?;
    let request = sqlx::query!(
        "SELECT status, start_on FROM leave_requests WHERE pid = $1 AND worker_pid = $2 AND deleted_at IS NULL",
        records::parse_pid(&pid)?,
        worker.pid,
    )
    .fetch_optional(db::pool(&ctx))
    .await?
    .ok_or(Error::NotFound)?;
    time_rules::can_worker_cancel(
        &request.status,
        request.start_on.get(),
        crate::dates::today(),
    )
    .map_err(|e| unprocessable(&e))?;
    decide_leave(&ctx, &caller, &pid, "cancelled").await
}

// ─── My resignation ─────────────────────────────────────────────────────────

/// `GET /api/me/resignation` — the caller's latest, with the reason they gave, or `null`.
#[debug_handler]
async fn my_resignation(State(ctx): State<AppContext>, caller: MaybeAuthUser) -> Result<Response> {
    let worker = me_worker(&ctx, &caller).await?;
    let row = latest(&ctx, worker.pid).await?;
    let notice = super::resignations::notice_for(&ctx, &worker).await?;
    format::json(json!({ "resignation": row.as_ref().map(|r| own_json(r, &notice)) }))
}

/// `POST /api/me/resignation` — log an intent to resign (a proposed last day that allows the
/// notice, and optionally a reason from a closed list). A person accepts it; nothing ends here.
#[debug_handler]
async fn log_my_resignation(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Json(payload): Json<LogPayload>,
) -> Result<Response> {
    let worker = me_worker(&ctx, &caller).await?;
    log_for(&ctx, &caller, &worker, payload).await
}

/// `POST /api/me/resignation/withdraw` — take it back while it awaits acceptance.
#[debug_handler]
async fn withdraw_my_resignation(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
) -> Result<Response> {
    let worker = me_worker(&ctx, &caller).await?;
    withdraw_for(&ctx, &caller, &worker).await
}

// ─── My pay information requests ────────────────────────────────────────────

/// `GET /api/me/pay-information-requests` — the caller's own requests, newest first, each with its due date and standing.
#[debug_handler]
async fn my_pay_information_requests(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
) -> Result<Response> {
    let worker = me_worker(&ctx, &caller).await?;
    list_pay_information_for(&ctx, &worker).await
}

/// `POST /api/me/pay-information-requests` — ask for your own pay level and the average pay, by sex, of your category of
/// workers. No body; the due date is computed.
#[debug_handler]
async fn ask_pay_information(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
) -> Result<Response> {
    let worker = me_worker(&ctx, &caller).await?;
    ask_pay_information_for(&ctx, &caller, &worker).await
}

// ─── My policies ────────────────────────────────────────────────────────────

/// `GET /api/me/policies` — the policies the caller is asked to acknowledge, and where they stand.
#[debug_handler]
async fn my_policies(State(ctx): State<AppContext>, caller: MaybeAuthUser) -> Result<Response> {
    let worker = me_worker(&ctx, &caller).await?;
    super::policies::list_for(&ctx, &worker).await
}

/// `POST /api/me/policy-acknowledgements` — the caller says they have read the newest version in force aimed at them.
#[debug_handler]
async fn acknowledge_my_policy(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Json(payload): Json<super::policies::AckPayload>,
) -> Result<Response> {
    let worker = me_worker(&ctx, &caller).await?;
    super::policies::acknowledge_for(&ctx, &caller, &worker, payload).await
}

// ─── My flexible working requests ───────────────────────────────────────────

/// `GET /api/me/flexible-working` — the caller's own requests, newest first, each with its
/// decide-by date and whether it is overdue.
#[debug_handler]
async fn my_flexible_requests(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
) -> Result<Response> {
    let worker = me_worker(&ctx, &caller).await?;
    list_flexible_for(&ctx, &worker).await
}

/// `POST /api/me/flexible-working` — ask for a different working arrangement. A person decides.
#[debug_handler]
async fn request_flexible(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Json(payload): Json<RequestPayload>,
) -> Result<Response> {
    let worker = me_worker(&ctx, &caller).await?;
    create_flexible_for(&ctx, &caller, &worker, payload).await
}

/// `POST /api/me/flexible-working/{pid}/withdraw`.
#[debug_handler]
async fn withdraw_flexible(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Path(pid): Path<String>,
) -> Result<Response> {
    let worker = me_worker(&ctx, &caller).await?;
    withdraw_flexible_for(&ctx, &caller, &worker, &pid).await
}

/// `POST /api/me/flexible-working/{pid}/respond` — accept or decline a counter-proposal.
#[debug_handler]
async fn respond_flexible(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Path(pid): Path<String>,
    Json(payload): Json<RespondPayload>,
) -> Result<Response> {
    let worker = me_worker(&ctx, &caller).await?;
    respond_for(&ctx, &caller, &worker, &pid, payload).await
}

/// `POST /api/me/flexible-working/{pid}/appeal` — appeal a refusal, once, within the window.
#[debug_handler]
async fn appeal_flexible(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Path(pid): Path<String>,
    Json(payload): Json<AppealPayload>,
) -> Result<Response> {
    let worker = me_worker(&ctx, &caller).await?;
    appeal_for(&ctx, &caller, &worker, &pid, payload).await
}

// ─── My equality monitoring declarations ────────────────────────────────────

/// `GET /api/me/equality-monitoring` — whether monitoring is on, the categories on offer, and the
/// caller's own declarations. Only the worker can read their own.
#[debug_handler]
async fn my_equality(State(ctx): State<AppContext>, caller: MaybeAuthUser) -> Result<Response> {
    let worker = me_worker(&ctx, &caller).await?;
    view_equality_for(&ctx, &worker).await
}

/// `PUT /api/me/equality-monitoring` — declare, or change, answers for the categories given.
/// Voluntary; `prefer_not_to_say` is always an answer.
#[debug_handler]
async fn declare_my_equality(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Json(payload): Json<DeclarePayload>,
) -> Result<Response> {
    let worker = me_worker(&ctx, &caller).await?;
    declare_for(&ctx, &caller, &worker, payload).await
}

/// `DELETE /api/me/equality-monitoring` — take back every answer.
#[debug_handler]
async fn withdraw_my_equality(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
) -> Result<Response> {
    let worker = me_worker(&ctx, &caller).await?;
    withdraw_equality_for(&ctx, &caller, &worker, None).await
}

/// `DELETE /api/me/equality-monitoring/{category}` — take back one answer.
#[debug_handler]
async fn withdraw_my_equality_category(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Path(category): Path<String>,
) -> Result<Response> {
    let worker = me_worker(&ctx, &caller).await?;
    withdraw_equality_for(&ctx, &caller, &worker, Some(&category)).await
}

// ─── My workplace health requirements ───────────────────────────────────────

/// `GET /api/me/health-requirements` — each requirement that applies to the caller, with their own
/// standing, dates and whether a reminder is due. Only they and occupational health see the detail;
/// their manager and HR are told only whether they are cleared. Off unless a deployer enables it.
#[debug_handler]
async fn my_health_requirements(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
) -> Result<Response> {
    let worker = me_worker(&ctx, &caller).await?;
    view_health_for(&ctx, &worker).await
}

/// The `/api/me` routes.
pub fn routes() -> Routes {
    own_answer_routes(own_work_routes(course_routes(Routes::new().prefix("/api"))))
        .add("/me/contact-details", get(get_my_details))
        .add("/me/contact-details", put(set_my_details))
        .add("/me/contact-details", delete(clear_my_details))
        .add("/me/countries", get(my_countries))
        .add("/me/emergency-contacts", get(list_my_contacts))
        .add("/me/emergency-contacts", post(add_my_contact))
        .add("/me/emergency-contacts/{pid}", put(update_my_contact))
        .add("/me/emergency-contacts/{pid}", delete(delete_my_contact))
        .add("/me/time-off", get(my_time_off))
        .add("/me/leave-requests", post(request_my_leave))
        .add("/me/equality-monitoring", get(my_equality))
        .add("/me/equality-monitoring", put(declare_my_equality))
        .add("/me/equality-monitoring", delete(withdraw_my_equality))
        .add(
            "/me/equality-monitoring/{category}",
            delete(withdraw_my_equality_category),
        )
        .add("/me/health-requirements", get(my_health_requirements))
        .add(
            "/me/pay-information-requests",
            get(my_pay_information_requests),
        )
        .add("/me/pay-information-requests", post(ask_pay_information))
        .add("/me/payslips", get(super::my_payslips::my_payslips))
        .add("/me/padrs", get(super::padr::mine_and_team))
        .add("/me/reports/{pid}/padrs", post(super::padr::open))
        .add("/me/padrs/{pid}", get(super::padr::detail))
        .add("/me/padrs/{pid}", put(super::padr::edit))
        .add("/me/padrs/{pid}/sign", post(super::padr::sign))
        .add("/me/padrs/{pid}/comment", post(super::padr::comment))
        .add("/me/padrs/{pid}/versions", post(super::padr::correct))
        .add("/me/goals", post(super::individual_goals::propose_mine))
        .add("/me/team-goals", get(super::individual_goals::team_goals))
        .add(
            "/me/reports/{pid}/goals",
            post(super::individual_goals::propose_for_report),
        )
        .add("/me/goals/{pid}", put(super::individual_goals::edit))
        .add(
            "/me/goals/{pid}/agree",
            post(super::individual_goals::agree),
        )
        .add(
            "/me/goals/{pid}/status",
            post(super::individual_goals::move_status),
        )
        .add(
            "/me/goals/{pid}/check-ins",
            post(super::individual_goals::check_in),
        )
        .add(
            "/me/reviews/{pid}/goals/{goal}/outcome",
            put(super::individual_goals::record_outcome),
        )
        .add(
            "/me/development-plans/{pid}/benefits",
            post(super::training_economics::add_my_benefit),
        )
        .add(
            "/me/development-plan-benefits/{pid}",
            delete(super::training_economics::delete_my_benefit),
        )
        .add(
            "/me/payslips/{pid}/query",
            post(super::my_payslips::raise_query),
        )
        .add("/me/credentials", post(super::credentials::issue))
        .add("/me/credentials", get(super::credentials::mine))
        .add(
            "/me/credentials/{pid}/revoke",
            post(super::credentials::revoke_mine),
        )
        .add("/me/policies", get(my_policies))
        .add("/me/policy-acknowledgements", post(acknowledge_my_policy))
        .add("/me/flexible-working", get(my_flexible_requests))
        .add("/me/flexible-working", post(request_flexible))
        .add(
            "/me/flexible-working/{pid}/withdraw",
            post(withdraw_flexible),
        )
        .add("/me/flexible-working/{pid}/respond", post(respond_flexible))
        .add("/me/flexible-working/{pid}/appeal", post(appeal_flexible))
        .add("/me/resignation", get(my_resignation))
        .add("/me/resignation", post(log_my_resignation))
        .add("/me/resignation/withdraw", post(withdraw_my_resignation))
        .add("/me/leave-requests/{pid}/cancel", post(cancel_my_leave))
        .add("/workers/{pid}/contact-details", get(get_worker_details))
        .add("/contact-details/search", get(search_by_phone))
}

/// What a person keeps about their own work (WPM-R318): skills, career, cover, groups, qualifications and swaps. Each shares its code with
/// HR's route for the same thing.
fn own_work_routes(routes: Routes) -> Routes {
    routes
        .add("/me/skills", put(super::learning::declare_my_skill))
        .add(
            "/me/framework-roles/{framework}",
            put(super::framework_roles::set_my_selection),
        )
        .add(
            "/me/framework-roles/{framework}",
            delete(super::framework_roles::clear_my_selection),
        )
        .add(
            "/me/framework-roles/{framework}/skills",
            put(super::framework_roles::set_my_skills),
        )
        .add(
            "/me/framework-roles/{framework}/past",
            post(super::career::add_my_past_role),
        )
        .add(
            "/me/skill-history/past",
            post(super::career::add_my_past_skill),
        )
        .add("/me/aspirations", post(super::career::add_my_aspiration))
        .add(
            "/me/aspirations/{pid}",
            put(super::career::update_my_aspiration),
        )
        .add(
            "/me/aspirations/{pid}",
            delete(super::career::delete_my_aspiration),
        )
        .add("/me/backups", post(super::contacts::add_my_backup))
        .add("/me/backups/{pid}", put(super::contacts::update_my_backup))
        .add(
            "/me/backups/{pid}",
            delete(super::contacts::delete_my_backup),
        )
        .add(
            "/me/groups/{pid}/membership",
            post(super::groups::join_my_group),
        )
        .add(
            "/me/groups/{pid}/membership",
            delete(super::groups::leave_my_group),
        )
        .add("/me/qualifications", get(super::qualifications::mine))
        .add("/me/qualifications", post(super::qualifications::add_mine))
        .add(
            "/me/qualifications/{pid}",
            delete(super::qualifications::remove_mine),
        )
        .add(
            "/me/rotas/{pid}/swap-requests",
            post(super::rota_swaps::request_my_swap),
        )
        .add(
            "/me/swap-requests/{pid}/accept",
            post(super::rota_swaps::accept_mine),
        )
        .add(
            "/me/swap-requests/{pid}/decline",
            post(super::rota_swaps::decline_mine),
        )
        .add(
            "/me/swap-requests/{pid}/cancel",
            post(super::rota_swaps::cancel_mine),
        )
}

/// Starting a course (WPM-R236). Here and not in its controller, below `routes`, because the route guards scan what follows its prefix.
fn course_routes(routes: Routes) -> Routes {
    routes
        .add("/me/course-requests", get(super::course_requests::mine))
        .add("/me/course-requests", post(super::course_requests::start))
        .add(
            "/me/course-requests/{pid}/approve",
            post(super::course_requests::approve),
        )
        .add(
            "/me/course-requests/{pid}/decline",
            post(super::course_requests::decline),
        )
        .add(
            "/me/course-requests/{pid}/withdraw",
            post(super::course_requests::withdraw),
        )
        .add(
            "/me/team-course-requests",
            get(super::course_requests::team),
        )
}

/// What a person answers, asks for and claims for themselves (WPM-R318, WPM-T761, WPM-T783).
fn own_answer_routes(routes: Routes) -> Routes {
    routes
        .add(
            "/me/pulse-surveys/{pid}/responses",
            post(super::wellbeing::submit_my_response),
        )
        .add(
            "/me/wellbeing-acknowledgements",
            post(super::wellbeing::acknowledge_mine),
        )
        .add(
            "/me/appraisals/{pid}/responses",
            post(super::appraisals::respond_mine),
        )
        .add(
            "/me/adjustment-requests",
            post(super::adjustments::create_mine),
        )
        .add(
            "/me/mobility-interests",
            post(super::mobility::express_mine),
        )
        .add(
            "/me/mobility-interests/{pid}",
            delete(super::mobility::withdraw_mine),
        )
        .add(
            "/me/announcements/{pid}/read",
            post(super::announcements::mark_mine_read),
        )
        .add("/me/expense-claims", post(super::expenses::create_mine))
        .add(
            "/me/expense-claims/{pid}/items",
            post(super::expenses::add_my_item),
        )
        .add(
            "/me/expense-items/{pid}",
            delete(super::expenses::remove_my_item),
        )
        .add(
            "/me/expense-claims/{pid}/submit",
            post(super::expenses::submit_mine),
        )
        .add(
            "/me/expense-claims/{pid}/withdraw",
            post(super::expenses::withdraw_mine),
        )
        .add(
            "/me/expense-claims/{pid}/cancel",
            post(super::expenses::cancel_mine),
        )
}
