//! A deployment pinned to the organizations it serves (WPM-R268, WPM-D215, WPM-T578): the setting, the check of the
//! database at start, and the guard on every request. What "names another organization" means is the pure rule in
//! [`crate::rules::tenant_pin`].

use std::sync::Arc;

use axum::{
    body::{Body, to_bytes},
    extract::{Request, State},
    http::{Method, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
};

pub use crate::rules::tenant_pin::Pin;
use crate::rules::tenant_pin::{self as rule, REFUSAL};

/// The setting that names the organizations this deployment serves.
pub const SETTING: &str = "WORKFORCE_PLANNING_MANAGEMENT_ORGANIZATION_ALLOWLIST";

/// The pin from the environment. Unset or blank is none.
///
/// # Errors
///
/// The setting does not read. The message names the setting and the rule, never the value.
pub fn from_env() -> Result<Option<Pin>, String> {
    rule::parse(crate::compat::env_var(SETTING).as_deref())
        .map_err(|rule| format!("{SETTING}: {rule}"))
}

/// The columns that hold an organization reference, as the database's own catalogue lists them, so a table added
/// later is checked without being named here.
async fn organization_columns(pool: &sqlx::PgPool) -> sqlx::Result<Vec<(String, String)>> {
    sqlx::query_as(
        r"SELECT c.table_name::text, c.column_name::text
            FROM information_schema.columns c
            JOIN information_schema.tables t
              ON t.table_schema = c.table_schema AND t.table_name = c.table_name
           WHERE c.table_schema = current_schema()
             AND t.table_type = 'BASE TABLE'
             AND c.column_name LIKE '%organization\_ref'
             AND c.data_type IN ('text', 'character varying')
           ORDER BY 1, 2",
    )
    .fetch_all(pool)
    .await
}

/// A name from the catalogue as a quoted identifier.
fn quoted(identifier: &str) -> String {
    format!("\"{}\"", identifier.replace('"', "\"\""))
}

/// Where the database holds rows of an organization the pin does not serve: each `table.column` and how many such
/// organizations it holds. Removed rows count: they are still another's data. Empty when there are none.
///
/// # Errors
///
/// A database error.
pub async fn foreign_rows(pool: &sqlx::PgPool, pin: &Pin) -> sqlx::Result<Vec<(String, i64)>> {
    let mut found = Vec::new();
    for (table, column) in organization_columns(pool).await? {
        let (t, c) = (quoted(&table), quoted(&column));
        let others: i64 = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
            "SELECT count(DISTINCT lower({c})) FROM {t} WHERE {c} IS NOT NULL AND lower({c}) <> ALL($1)"
        )))
        .bind(pin.organizations())
        .fetch_one(pool)
        .await?;
        if others > 0 {
            found.push((format!("{table}.{column}"), others));
        }
    }
    Ok(found)
}

/// At start: a pinned service does not serve a database that holds another organization's rows (WPM-R268). The
/// refusal names the tables and how many organizations, never which.
///
/// # Errors
///
/// The database holds such rows, or could not be read.
pub async fn check_database(pool: &sqlx::PgPool, pin: &Pin) -> Result<(), String> {
    let found = foreign_rows(pool, pin).await.map_err(|error| {
        format!("{SETTING}: the database could not be checked against the pin: {error}")
    })?;
    if found.is_empty() {
        tracing::info!(
            organizations = pin.organizations().len(),
            "this deployment is pinned to its organizations, and the database holds no other's rows"
        );
        return Ok(());
    }
    let places: Vec<String> = found
        .iter()
        .map(|(place, others)| format!("{place} ({others})"))
        .collect();
    Err(format!(
        "{SETTING}: the database holds rows of organizations this deployment is not pinned to, in {}. \
         This is the wrong database for this deployment, or the list is incomplete; the service does not start",
        places.join(", ")
    ))
}

fn refused() -> Response {
    tracing::warn!("organization pin: a request that names another organization was refused");
    (StatusCode::FORBIDDEN, REFUSAL).into_response()
}

/// The guard on every request of a pinned deployment (WPM-R268): a token that states an organization off the list,
/// a path or query that names one, or a write whose body names one, is `403`. It sits inside the sign-in guard, so the
/// token is verified before it is read.
pub async fn tenant_pin_mw(State(pin): State<Arc<Pin>>, req: Request, next: Next) -> Response {
    if let Some(crate::auth::CachedClaims(claims)) =
        req.extensions().get::<crate::auth::CachedClaims>()
        && claims
            .attrs
            .get("organization_ref")
            .is_some_and(|held| pin.token_names_another(held))
    {
        return refused();
    }
    let address = req
        .uri()
        .path_and_query()
        .map_or_else(|| req.uri().path().to_string(), ToString::to_string);
    if pin.text_names_another(&address) {
        return refused();
    }
    if matches!(*req.method(), Method::GET | Method::HEAD | Method::OPTIONS) {
        return next.run(req).await;
    }
    let (parts, body) = req.into_parts();
    let Ok(bytes) = to_bytes(body, crate::rules::idempotency::MAX_REQUEST_BYTES).await else {
        return (StatusCode::PAYLOAD_TOO_LARGE, "request body too large").into_response();
    };
    if body_names_another(&pin, &bytes) {
        return refused();
    }
    next.run(Request::from_parts(parts, Body::from(bytes)))
        .await
}

/// A body is judged as JSON when it is JSON (so an escaped reference is read as the handler reads it), and as text
/// either way (so a body that is not JSON, such as an import, is judged too).
fn body_names_another(pin: &Pin, bytes: &[u8]) -> bool {
    if bytes.is_empty() {
        return false;
    }
    if let Ok(json) = serde_json::from_slice::<serde_json::Value>(bytes)
        && pin.json_names_another(&json)
    {
        return true;
    }
    pin.text_names_another(&String::from_utf8_lossy(bytes))
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: &str = "organization:0c4f1e2a-0000-4000-8000-00000000000a";
    const OTHER: &str = "organization:0c4f1e2a-0000-4000-8000-0000000000ff";

    fn pin() -> Pin {
        rule::parse(Some(A)).unwrap().unwrap()
    }

    #[test]
    fn a_body_is_judged_as_json_and_as_text() {
        let pin = pin();
        assert!(!body_names_another(&pin, b""));
        assert!(!body_names_another(
            &pin,
            br#"{"display_name":"Test Worker"}"#
        ));
        assert!(!body_names_another(
            &pin,
            format!(r#"{{"organization_ref":"{A}"}}"#).as_bytes()
        ));
        assert!(body_names_another(
            &pin,
            format!(r#"{{"organization_ref":"{OTHER}"}}"#).as_bytes()
        ));
        assert!(body_names_another(&pin, br#"{"organization_ref":"acme"}"#));
        // Escaped in JSON, so the raw text does not show it; the parsed body does.
        let escaped = format!(r#"{{"note":"{}"}}"#, OTHER.replace(':', "\\u003a"));
        assert!(!String::from_utf8_lossy(escaped.as_bytes()).contains("organization:"));
        assert!(body_names_another(&pin, escaped.as_bytes()));
        // Not JSON at all: an import, a form, or a broken body.
        assert!(body_names_another(
            &pin,
            format!("worker_number,organization_ref\nE-1,{OTHER}\n").as_bytes()
        ));
        assert!(body_names_another(
            &pin,
            format!("organization={}", OTHER.replace(':', "%3A")).as_bytes()
        ));
        assert!(
            body_names_another(
                &pin,
                format!(r#"{{"organization_ref":"{OTHER}""#).as_bytes()
            ),
            "truncated JSON"
        );
        assert!(!body_names_another(&pin, &[0xff, 0xfe, 0x00]));
    }

    #[test]
    fn a_catalogue_name_is_quoted() {
        assert_eq!(quoted("workers"), "\"workers\"");
        assert_eq!(quoted("odd\"name"), "\"odd\"\"name\"");
    }
}
