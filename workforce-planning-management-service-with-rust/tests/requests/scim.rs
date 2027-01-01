//! SCIM 2.0 outbound provisioning (WPM-R150, WPM-D102), against a stub SCIM server that records every call: managers first,
//! idempotent, retried with back-off, deactivated on leaving, and no contact detail anywhere in a body.

use jiff::{Timestamp, civil::Date};
use std::sync::{Arc, Mutex};

use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::routing::{post, put};
use axum::{Json, Router};
use serde_json::{Value, json};
use serial_test::serial;
use workforce_planning_management::tasks::scim_push::{Config, Summary, release_held, run};

use super::{a_person, an_org};
use sqlx::Row;

#[derive(Default)]
struct Stub {
    calls: Mutex<Vec<(String, String, Value)>>,
    tokens: Mutex<Vec<String>>,
    fail: Mutex<Option<u16>>,
    conflict: Mutex<bool>,
    /// The provider has lost its users: `PUT` answers 404 and a lookup finds nobody (or, with `fail` set, answers that status).
    lost: Mutex<bool>,
    /// What `PUT` answers instead of accepting, when set.
    put_status: Mutex<Option<u16>>,
    next: Mutex<u32>,
}

type Shared = Arc<Stub>;

fn note(s: &Stub, headers: &HeaderMap, method: &str, path: &str, body: Value) {
    s.tokens.lock().unwrap().push(
        headers
            .get("authorization")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .to_string(),
    );
    s.calls
        .lock()
        .unwrap()
        .push((method.to_string(), path.to_string(), body));
}

async fn post_user(
    State(s): State<Shared>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> (StatusCode, Json<Value>) {
    note(&s, &headers, "POST", "/Users", body);
    if let Some(code) = *s.fail.lock().unwrap() {
        return (
            StatusCode::from_u16(code).unwrap(),
            Json(json!({ "detail": "SECRET-BODY-FROM-IDP" })),
        );
    }
    if *s.conflict.lock().unwrap() {
        return (StatusCode::CONFLICT, Json(json!({})));
    }
    let mut n = s.next.lock().unwrap();
    *n += 1;
    (
        StatusCode::CREATED,
        Json(json!({ "id": format!("idp-{n}") })),
    )
}

async fn put_user(
    State(s): State<Shared>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<Value>,
) -> (StatusCode, Json<Value>) {
    note(&s, &headers, "PUT", &format!("/Users/{id}"), body);
    if let Some(code) = *s.put_status.lock().unwrap() {
        return (StatusCode::from_u16(code).unwrap(), Json(json!({})));
    }
    if *s.lost.lock().unwrap() {
        return (StatusCode::NOT_FOUND, Json(json!({})));
    }
    (StatusCode::OK, Json(json!({ "id": id })))
}

async fn find_user(
    State(s): State<Shared>,
    headers: HeaderMap,
    Query(q): Query<std::collections::HashMap<String, String>>,
) -> (StatusCode, Json<Value>) {
    note(&s, &headers, "GET", "/Users", json!(q));
    if let Some(code) = *s.fail.lock().unwrap() {
        return (StatusCode::from_u16(code).unwrap(), Json(json!({})));
    }
    if *s.lost.lock().unwrap() {
        return (StatusCode::OK, Json(json!({ "totalResults": 0 })));
    }
    (
        StatusCode::OK,
        Json(json!({ "Resources": [{ "id": "idp-existing" }] })),
    )
}

async fn serve(stub: Shared) -> String {
    let app = Router::new()
        .route("/Users", post(post_user).get(find_user))
        .route("/Users/{id}", put(put_user))
        .with_state(stub);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    url
}

async fn hire(
    request: &axa_test::TestServer,
    org: &str,
    number: &str,
    manager: Option<&str>,
    hired_on: &str,
) -> String {
    let created: Value = request
        .post("/api/workers")
        .json(&json!({
            "person_ref": a_person(), "organization_ref": org, "worker_number": number,
            "display_name": format!("Scim {number}"), "employment_type": "permanent",
            "department": "engineering", "job_title": "Engineer", "hired_on": hired_on,
            "manager_pid": manager,
        }))
        .await
        .json();
    created["pid"].as_str().expect("pid").to_string()
}

fn today() -> Date {
    workforce_planning_management::dates::today()
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
#[allow(clippy::too_many_lines)] // one scenario read top to bottom
async fn workers_are_provisioned_once_with_employment_facts_and_retried_when_the_provider_fails() {
    crate::requests::request_open(|request, ctx| async move {
        let stub: Shared = Arc::default();
        let base = serve(stub.clone()).await;
        let org = an_org();
        let manager = hire(&request, &org, "S-1", None, "2020-01-05").await;
        let report = hire(&request, &org, "S-2", Some(&manager), "2020-01-05").await;
        let _later = hire(&request, &org, "S-3", Some(&manager), "2020-01-05").await;
        let future = hire(&request, &org, "S-4", None, &(today() + workforce_planning_management::dates::days(30)).to_string()).await;
        // Personal contact details exist, and must not leave.
        for pid in [&manager, &report] {
            sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
                    "INSERT INTO worker_contact_details (worker_pid, personal_email, phone_mobile, postcode, on_behalf) VALUES ('{pid}', 'private.person@example.org', '+44 7700 900123', 'ZZ1 1ZZ', false)"
                ))).execute(workforce_planning_management::db::pool(&ctx))
                .await
                .unwrap();
        }
        let cfg = Config { base_url: base, token: "scim-secret".into(), organization: Some(org.clone()) };
        let now = Timestamp::now();

        // First run: three created, the not-yet-joined worker skipped, the manager first.
        let first = run(&ctx, &cfg, today(), now).await.unwrap();
        assert_eq!(first, Summary { created: 3, skipped: 1, ..Summary::default() });
        {
            let calls = stub.calls.lock().unwrap();
            let posts: Vec<&Value> = calls.iter().filter(|c| c.0 == "POST").map(|c| &c.2).collect();
            assert_eq!(posts[0]["userName"], "S-1", "the manager is sent first");
            let enterprise = "urn:ietf:params:scim:schemas:extension:enterprise:2.0:User";
            assert!(posts[0][enterprise].get("manager").is_none());
            assert_eq!(posts[1][enterprise]["manager"], json!({ "value": "idp-1" }), "a report carries the provider's id for the manager");
            assert_eq!(posts[1][enterprise]["employeeNumber"], "S-2");
            assert_eq!(posts[1]["externalId"], format!("worker:{report}"));
            assert!(stub.tokens.lock().unwrap().iter().all(|t| t == "Bearer scim-secret"));
            // No contact detail, name of a relative or address left.
            let everything = serde_json::to_string(&*calls).unwrap().to_lowercase();
            for private in ["private.person", "example.org", "7700", "zz1 1zz", "postcode", "phone", "email"] {
                assert!(!everything.contains(private), "{private} left in {everything}");
            }
        }

        // Second run: nothing to do, nothing sent.
        let before = stub.calls.lock().unwrap().len();
        assert_eq!(run(&ctx, &cfg, today(), now).await.unwrap(), Summary { unchanged: 3, skipped: 1, ..Summary::default() });
        assert_eq!(stub.calls.lock().unwrap().len(), before);

        // A change in title replaces one user; a leaver is deactivated.
        sqlx::raw_sql(sqlx::AssertSqlSafe(format!("UPDATE workers SET job_title = 'Senior Engineer' WHERE pid = '{report}'"))).execute(workforce_planning_management::db::pool(&ctx)).await.unwrap();
        let left = (today() - workforce_planning_management::dates::days(1)).to_string();
        sqlx::raw_sql(sqlx::AssertSqlSafe(format!("UPDATE workers SET terminated_on = '{left}' WHERE worker_number = 'S-3'"))).execute(workforce_planning_management::db::pool(&ctx)).await.unwrap();
        let third = run(&ctx, &cfg, today(), now).await.unwrap();
        assert_eq!(third, Summary { replaced: 2, unchanged: 1, skipped: 1, ..Summary::default() });
        {
            let calls = stub.calls.lock().unwrap();
            let puts: Vec<&(String, String, Value)> = calls.iter().filter(|c| c.0 == "PUT").collect();
            assert!(puts.iter().any(|c| c.2["userName"] == "S-3" && c.2["active"] == false), "the leaver is deactivated");
            assert!(puts.iter().any(|c| c.2["userName"] == "S-2" && c.2["title"] == "Senior Engineer"));
        }

        // The future joiner is sent once their first day comes.
        let joined = run(&ctx, &cfg, today() + workforce_planning_management::dates::days(30), now).await.unwrap();
        assert_eq!(joined.created, 1, "{joined:?}");
        let _ = future;

        // A provider failure is recorded as a status and retried after a back-off; nothing of its body is kept.
        sqlx::raw_sql("DELETE FROM scim_pushes WHERE worker_pid = (SELECT pid FROM workers WHERE worker_number = 'S-4')").execute(workforce_planning_management::db::pool(&ctx)).await.unwrap();
        *stub.fail.lock().unwrap() = Some(503);
        let failed = run(&ctx, &cfg, today() + workforce_planning_management::dates::days(30), now).await.unwrap();
        assert_eq!(failed.failed, 1, "{failed:?}");
        let rows = sqlx::query("SELECT last_error, attempts FROM scim_pushes WHERE last_error IS NOT NULL").fetch_all(workforce_planning_management::db::pool(&ctx)).await.unwrap();
        assert_eq!(rows.len(), 1);
        let error: String = rows[0].try_get("last_error").unwrap();
        assert_eq!(error, "HTTP 503");
        assert!(!error.contains("SECRET"));
        let waiting = run(&ctx, &cfg, today() + workforce_planning_management::dates::days(30), now).await.unwrap();
        assert_eq!(waiting.waiting, 1, "inside the back-off nothing is sent");
        // The first retry is one minute away, as the spec says ("one minute doubling"): not yet at 59 seconds, due at 61.
        let early = run(&ctx, &cfg, today() + workforce_planning_management::dates::days(30), now + jiff::SignedDuration::from_secs(59)).await.unwrap();
        assert_eq!(early.waiting, 1, "{early:?}");
        let on_time = run(&ctx, &cfg, today() + workforce_planning_management::dates::days(30), now + jiff::SignedDuration::from_secs(61)).await.unwrap();
        assert_eq!(on_time.failed, 1, "one minute after the first failure it is tried again (and fails again, as the provider is still down): {on_time:?}");
        *stub.fail.lock().unwrap() = None;
        let later = run(&ctx, &cfg, today() + workforce_planning_management::dates::days(30), now + jiff::SignedDuration::from_mins(5)).await.unwrap();
        assert_eq!(later.created, 1, "after the wait it is tried again and works: {later:?}");

        // A user the provider already has is found by externalId and replaced, not duplicated.
        sqlx::raw_sql("DELETE FROM scim_pushes WHERE worker_pid = (SELECT pid FROM workers WHERE worker_number = 'S-1')").execute(workforce_planning_management::db::pool(&ctx)).await.unwrap();
        *stub.conflict.lock().unwrap() = true;
        let again = run(&ctx, &cfg, today() + workforce_planning_management::dates::days(30), now + jiff::SignedDuration::from_mins(10)).await.unwrap();
        assert_eq!(again.created, 1, "{again:?}");
        assert!(stub.calls.lock().unwrap().iter().any(|c| c.0 == "PUT" && c.1 == "/Users/idp-existing"));
    })
    .await;
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
// WPM-T788: a user the provider has lost is created again. A leaver is not, and is taken as closed only when the provider says that
// it has nobody by that id: a 404 alone may be a wrong address.
async fn a_user_the_provider_lost_is_created_again_and_a_leaver_is_not() {
    crate::requests::request_open(|request, ctx| async move {
        let stub: Shared = Arc::default();
        let org = an_org();
        let stays = hire(&request, &org, "SL-1", None, "2020-01-05").await;
        let leaves = hire(&request, &org, "SL-2", None, "2020-01-05").await;
        let cfg = Config {
            base_url: serve(stub.clone()).await,
            token: "scim-secret".into(),
            organization: Some(org),
        };
        let now = Timestamp::now();
        let pool = workforce_planning_management::db::pool(&ctx);
        assert_eq!(run(&ctx, &cfg, today(), now).await.unwrap().created, 2);

        *stub.lost.lock().unwrap() = true;
        sqlx::query("UPDATE workers SET job_title = 'Lead' WHERE pid = $1::uuid")
            .bind(&stays)
            .execute(pool)
            .await
            .unwrap();
        assert_eq!(
            run(&ctx, &cfg, today(), now).await.unwrap(),
            Summary {
                created: 1,
                unchanged: 1,
                ..Summary::default()
            }
        );

        // The provider answers nothing usable: the leaver is still to be closed.
        sqlx::query("UPDATE workers SET terminated_on = current_date - 2 WHERE pid = $1::uuid")
            .bind(&leaves)
            .execute(pool)
            .await
            .unwrap();
        *stub.fail.lock().unwrap() = Some(404);
        assert_eq!(
            run(&ctx, &cfg, today(), now).await.unwrap(),
            Summary {
                failed: 1,
                unchanged: 1,
                ..Summary::default()
            }
        );
        *stub.fail.lock().unwrap() = None;
        let posts = || {
            stub.calls
                .lock()
                .unwrap()
                .iter()
                .filter(|c| c.0 == "POST")
                .count()
        };
        let before = posts();
        let later = now + jiff::SignedDuration::from_mins(5);
        assert_eq!(
            run(&ctx, &cfg, today(), later).await.unwrap(),
            Summary {
                gone: 1,
                unchanged: 1,
                ..Summary::default()
            }
        );
        assert_eq!(
            posts(),
            before,
            "no account is made for someone who has left"
        );
        assert_eq!(
            run(&ctx, &cfg, today(), later).await.unwrap(),
            Summary {
                unchanged: 2,
                ..Summary::default()
            },
            "and it is not asked about again"
        );
    })
    .await;
}

/// A SCIM server whose answers are fixed: `POST /Users` answers `post`, a lookup answers `found`.
async fn fixed(post: (u16, Value), found: Value) -> String {
    let app = Router::new().route(
        "/Users",
        axum::routing::post(move || {
            let (code, body) = post.clone();
            async move { (StatusCode::from_u16(code).unwrap(), Json(body)) }
        })
        .get(move || {
            let found = found.clone();
            async move { Json(found) }
        }),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    url
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
// A provider that accepts a user but gives no id, one that answers 409 and then cannot find the user, and one that is not
// there at all: each push is a failure, recorded, and nothing is taken as sent.
async fn a_push_with_no_id_an_unresolved_conflict_or_no_provider_fails() {
    crate::requests::request_open(|request, ctx| async move {
        let now = Timestamp::now();
        let cases = [
            (
                "no id",
                fixed((201, json!({})), json!({ "Resources": [] })).await,
            ),
            (
                "unresolved conflict",
                fixed((409, json!({})), json!({ "Resources": [] })).await,
            ),
            ("no provider", "http://127.0.0.1:1".to_string()),
        ];
        for (why, base) in cases {
            let org = an_org();
            let pid = hire(
                &request,
                &org,
                &format!("SF-{}", uuid::Uuid::new_v4().simple()),
                None,
                "2024-01-05",
            )
            .await;
            request
                .post(&format!("/api/workers/{pid}/status"))
                .json(&json!({ "to": "active" }))
                .await
                .assert_status_ok();
            let cfg = Config {
                base_url: base,
                token: "scim-secret".into(),
                organization: Some(org),
            };
            let summary = run(&ctx, &cfg, today(), now).await.unwrap();
            if why == "unresolved conflict" {
                assert_eq!(summary.rejected, 1, "{why}: {summary:?}");
                assert_eq!(summary.failed, 0, "{why}: {summary:?}");
            } else {
                assert_eq!(summary.failed, 1, "{why}: {summary:?}");
                assert_eq!(summary.rejected, 0, "{why}: {summary:?}");
            }
            assert_eq!(summary.created, 0, "{why}: {summary:?}");
        }
    })
    .await;
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
// A person's record goes to the configured provider and nowhere else: an answer that points elsewhere is a failure.
async fn a_redirect_is_a_failure_and_nothing_is_sent_to_where_it_points() {
    crate::requests::request_open(|request, ctx| async move {
        for code in [301, 302, 307, 308] {
            let elsewhere: Shared = Arc::default();
            let target = format!("{}/Users", serve(elsewhere.clone()).await);
            let app = Router::new().route(
                "/Users",
                post(move || {
                    let target = target.clone();
                    async move {
                        (
                            StatusCode::from_u16(code).unwrap(),
                            [(axum::http::header::LOCATION, target)],
                        )
                    }
                }),
            );
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let base_url = format!("http://{}", listener.local_addr().unwrap());
            tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });

            let org = an_org();
            let number = format!("SR-{}", uuid::Uuid::new_v4().simple());
            hire(&request, &org, &number, None, "2020-01-05").await;
            let cfg = Config {
                base_url,
                token: "scim-secret".into(),
                organization: Some(org),
            };
            let summary = run(&ctx, &cfg, today(), Timestamp::now()).await.unwrap();
            assert_eq!(summary.rejected, 1, "{code}: {summary:?}");
            assert_eq!(summary.failed, 0, "{code}: {summary:?}");
            assert_eq!(summary.created, 0, "{code}: {summary:?}");
            // WPM-D197: a rejected SCIM push is not retried automatically.
            let again = run(&ctx, &cfg, today(), Timestamp::now()).await.unwrap();
            assert_eq!(again.held, 1, "{code}: {again:?}");
            assert_eq!(again.rejected, 0, "{code}: {again:?}");
            assert!(
                elsewhere.calls.lock().unwrap().is_empty(),
                "{code}: the record was sent on"
            );
        }
    })
    .await;
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
/// WPM-T820: the first run makes no account for someone who had already left, and closes one the provider holds.
async fn a_first_run_makes_no_account_for_someone_who_has_left() {
    crate::requests::request_open(|request, ctx| async move {
        let stub: Shared = Arc::default();
        let org = an_org();
        let left = hire(&request, &org, "SF-1", None, "2020-01-05").await;
        sqlx::query("UPDATE workers SET terminated_on = current_date - 2 WHERE pid = $1::uuid")
            .bind(&left)
            .execute(workforce_planning_management::db::pool(&ctx))
            .await
            .unwrap();
        let cfg = Config {
            base_url: serve(stub.clone()).await,
            token: "scim-secret".into(),
            organization: Some(org),
        };
        let now = Timestamp::now();
        *stub.lost.lock().unwrap() = true;
        let methods = || -> Vec<String> {
            stub.calls
                .lock()
                .unwrap()
                .iter()
                .map(|c| c.0.clone())
                .collect()
        };
        for want in [
            Summary {
                gone: 1,
                ..Summary::default()
            },
            Summary {
                unchanged: 1,
                ..Summary::default()
            },
        ] {
            assert_eq!(run(&ctx, &cfg, today(), now).await.unwrap(), want);
            assert_eq!(methods(), ["GET"], "one lookup, and nothing is created");
        }

        // A provider that does hold one is told to close it.
        *stub.lost.lock().unwrap() = false;
        sqlx::query("DELETE FROM scim_pushes WHERE worker_pid = $1::uuid")
            .bind(&left)
            .execute(workforce_planning_management::db::pool(&ctx))
            .await
            .unwrap();
        let again = run(&ctx, &cfg, today(), now).await.unwrap();
        assert_eq!(
            again,
            Summary {
                replaced: 1,
                ..Summary::default()
            }
        );
        let last = stub.calls.lock().unwrap().last().cloned().unwrap();
        assert_eq!((last.0.as_str(), &last.2["active"]), ("PUT", &json!(false)));
    })
    .await;
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
/// Threat model T33: a planted SCIM bearer token marker is redacted in `Config::Debug` and never
/// appears in stored `scim_pushes.last_error` or the task summary even on 401/500/unreachable failures.
async fn the_scim_bearer_token_is_redacted_in_debug_and_never_stored_in_errors() {
    const MARKER: &str = "WPM-SCIM-TOKEN-MARKER-998877";
    crate::requests::request_open(|request, ctx| async move {
        let org = an_org();
        hire(&request, &org, "SM-1", None, "2020-01-05").await;
        let bad_base = fixed((401, json!({ "detail": MARKER })), json!({})).await;
        let cfg = Config {
            base_url: bad_base,
            token: MARKER.to_string(),
            organization: Some(org),
        };
        assert!(!format!("{cfg:?}").contains(MARKER));
        let summary = run(&ctx, &cfg, today(), Timestamp::now()).await.unwrap();
        assert_eq!((summary.failed, summary.rejected), (1, 0));
        assert!(summary.credentials_refused);
        assert!(!json!(summary).to_string().contains(MARKER));
        let errors: Vec<Option<String>> = sqlx::query_scalar("SELECT last_error FROM scim_pushes")
            .fetch_all(workforce_planning_management::db::pool(&ctx))
            .await
            .unwrap();
        for err in errors.into_iter().flatten() {
            assert!(!err.contains(MARKER), "token leaked into last_error: {err}");
        }
    })
    .await;
}

/// Every `PUT` body the stub has received since `from`.
fn puts_since(stub: &Stub, from: usize) -> Vec<Value> {
    stub.calls.lock().unwrap()[from..]
        .iter()
        .filter(|c| c.0 == "PUT")
        .map(|c| c.2.clone())
        .collect()
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
// WPM-T873: what a provider refused is not sent again as it was, and a later change, above all that someone has left, is.
async fn someone_who_leaves_is_deactivated_after_an_earlier_push_was_refused() {
    crate::requests::request_open(|request, ctx| async move {
        for refusal in [400_u16, 401, 403] {
            let stub: Shared = Arc::default();
            let org = an_org();
            let number = format!("SD-{}", uuid::Uuid::new_v4().simple());
            let pid = hire(&request, &org, &number, None, "2020-01-05").await;
            let cfg = Config {
                base_url: serve(stub.clone()).await,
                token: "scim-secret".into(),
                organization: Some(org),
            };
            let now = Timestamp::now();
            let pool = workforce_planning_management::db::pool(&ctx);
            assert_eq!(run(&ctx, &cfg, today(), now).await.unwrap().created, 1);
            sqlx::query("UPDATE workers SET job_title = 'Lead' WHERE pid = $1::uuid")
                .bind(&pid)
                .execute(pool)
                .await
                .unwrap();
            *stub.put_status.lock().unwrap() = Some(refusal);
            let _ = run(&ctx, &cfg, today(), now).await.unwrap();
            *stub.put_status.lock().unwrap() = None;
            sqlx::query("UPDATE workers SET terminated_on = current_date - 2 WHERE pid = $1::uuid")
                .bind(&pid)
                .execute(pool)
                .await
                .unwrap();
            let before = stub.calls.lock().unwrap().len();
            let later = now + jiff::SignedDuration::from_hours(48);
            let summary = run(&ctx, &cfg, today(), later).await.unwrap();
            assert!(
                puts_since(&stub, before)
                    .iter()
                    .any(|u| u["active"] == false),
                "{refusal}: the leaver is deactivated: {summary:?}"
            );
        }
    })
    .await;
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
// WPM-T873: a push given up on after ten tries is held as it is, and a later change is still sent.
async fn a_given_up_push_does_not_hold_back_a_later_change() {
    crate::requests::request_open(|request, ctx| async move {
        let stub: Shared = Arc::default();
        let org = an_org();
        let pid = hire(&request, &org, "SG-1", None, "2020-01-05").await;
        let cfg = Config {
            base_url: serve(stub.clone()).await,
            token: "scim-secret".into(),
            organization: Some(org),
        };
        let mut now = Timestamp::now();
        let pool = workforce_planning_management::db::pool(&ctx);
        assert_eq!(run(&ctx, &cfg, today(), now).await.unwrap().created, 1);
        sqlx::query("UPDATE workers SET job_title = 'Lead' WHERE pid = $1::uuid")
            .bind(&pid)
            .execute(pool)
            .await
            .unwrap();
        *stub.put_status.lock().unwrap() = Some(503);
        for _ in 0..10 {
            run(&ctx, &cfg, today(), now).await.unwrap();
            now += jiff::SignedDuration::from_hours(25);
        }
        let status: String = sqlx::query_scalar("SELECT status FROM scim_pushes WHERE worker_pid = $1::uuid")
            .bind(&pid)
            .fetch_one(pool)
            .await
            .unwrap();
        assert_eq!(status, "given_up");
        *stub.put_status.lock().unwrap() = None;
        let before = stub.calls.lock().unwrap().len();
        let held = run(&ctx, &cfg, today(), now).await.unwrap();
        assert!(puts_since(&stub, before).is_empty(), "the same body is not sent again by itself");
        assert_eq!(held.held, 1, "{held:?}");
        // An operator releases it, and it goes as it is.
        assert_eq!(release_held(&ctx, cfg.organization.as_deref()).await.unwrap(), 1);
        let released: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM audit_logs WHERE entity_pid = $1::uuid AND action = 'scim_push_released'",
        )
        .bind(&pid)
        .fetch_one(pool)
        .await
        .unwrap();
        assert_eq!(released, 1);
        assert_eq!(run(&ctx, &cfg, today(), now).await.unwrap().replaced, 1);
        sqlx::query("UPDATE workers SET job_title = 'Head' WHERE pid = $1::uuid")
            .bind(&pid)
            .execute(pool)
            .await
            .unwrap();
        let before = stub.calls.lock().unwrap().len();
        sqlx::query("UPDATE workers SET terminated_on = current_date - 2 WHERE pid = $1::uuid")
            .bind(&pid)
            .execute(pool)
            .await
            .unwrap();
        run(&ctx, &cfg, today(), now).await.unwrap();
        assert!(puts_since(&stub, before).iter().any(|u| u["active"] == false));
    })
    .await;
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
// WPM-T874: after a conflict, a lookup that gives no answer and a user who has gone again are tried again later.
async fn an_unanswered_lookup_or_a_vanished_user_is_tried_again() {
    crate::requests::request_open(|request, ctx| async move {
        let now = Timestamp::now();
        for (why, lookup, put_code) in [
            ("unanswered lookup", 503_u16, 200_u16),
            ("vanished user", 200, 404),
        ] {
            let app = Router::new()
                .route(
                    "/Users",
                    post(|| async { StatusCode::CONFLICT }).get(move || async move {
                        (
                            StatusCode::from_u16(lookup).unwrap(),
                            Json(json!({ "Resources": [{ "id": "idp-7" }] })),
                        )
                    }),
                )
                .route(
                    "/Users/{id}",
                    put(move || async move { StatusCode::from_u16(put_code).unwrap() }),
                );
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let base_url = format!("http://{}", listener.local_addr().unwrap());
            tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
            let org = an_org();
            let number = format!("SV-{}", uuid::Uuid::new_v4().simple());
            hire(&request, &org, &number, None, "2020-01-05").await;
            let cfg = Config {
                base_url,
                token: "scim-secret".into(),
                organization: Some(org),
            };
            let summary = run(&ctx, &cfg, today(), now).await.unwrap();
            assert_eq!(summary.failed, 1, "{why}: {summary:?}");
            assert_eq!(summary.rejected, 0, "{why}: {summary:?}");
            let later = run(&ctx, &cfg, today(), now).await.unwrap();
            assert_eq!(
                later.waiting, 1,
                "{why}: it has a time to be tried again: {later:?}"
            );
        }
    })
    .await;
}
