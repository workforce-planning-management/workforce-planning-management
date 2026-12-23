//! Records whose readers change with their state, and one that keeps no author, under the reference policy:
//!
//! - a review says nothing to the person reviewed, or to a manager who is not its reviewer, until it is shared (WPM-R10);
//! - a pulse response leaves no row anywhere that names who gave it, with or without an `Idempotency-Key` (WPM-R28, WPM-D20).

use axa_test::prelude::*;
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use ed25519_dalek::SigningKey;
use rusty_paseto::core::{Footer, Key, Paseto, PasetoAsymmetricPrivateKey, Payload, Public, V4};
use serde_json::{Value, json};
use serial_test::serial;
use sha2::{Digest, Sha256};
use workforce_planning_management::app::App;

const ISSUER: &str = "authentication-service";
const AUDIENCE: &str = "main-x-service";
/// Throwaway Ed25519 seed — mints test tokens only, never a secret.
const SEED: [u8; 32] = [9; 32];

/// The published-key-set JSON + `kid` for the test key.
fn keys_and_kid() -> (Value, String) {
    let public = SigningKey::from_bytes(&SEED).verifying_key().to_bytes();
    let kid = URL_SAFE_NO_PAD.encode(Sha256::digest(public));
    let keys = json!({
        "keys": [{ "kty": "OKP", "crv": "Ed25519", "use": "sig",
                   "kid": kid, "x": URL_SAFE_NO_PAD.encode(public) }]
    });
    (keys, kid)
}

/// Mint a PASETO `v4.public` with a given `sub` and ABAC attributes.
fn sign_as(kid: &str, sub: &str, attrs: &[(&str, &[&str])]) -> String {
    let attrs_map: serde_json::Map<String, Value> = attrs
        .iter()
        .map(|(key, values)| ((*key).to_string(), json!(values)))
        .collect();
    let iat: i64 = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()
        .and_then(|d| i64::try_from(d.as_secs()).ok())
        .expect("the clock is after 1970");
    let payload = json!({
        "sub": sub,
        "email": "person@example.com", "name": "Test Person",
        "iss": ISSUER, "aud": AUDIENCE,
        "exp": iat + 3_600, "iat": iat,
        "sid": "test-sid", "attrs": attrs_map,
    })
    .to_string();
    let keypair = SigningKey::from_bytes(&SEED).to_keypair_bytes();
    let key = Key::<64>::from(keypair);
    let private = PasetoAsymmetricPrivateKey::<V4, Public>::from(&key);
    let footer = format!(r#"{{"kid":"{kid}"}}"#);
    let mut builder = Paseto::<V4, Public>::builder();
    builder.set_payload(Payload::from(payload.as_str()));
    builder.set_footer(Footer::from(footer.as_str()));
    builder.try_sign(&private).expect("sign")
}

/// The shipped reference policy.
const REFERENCE_POLICY_FILE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/config/abac-policy.reference.json"
);

fn enforce(keys: &Value) {
    unsafe {
        std::env::set_var("WORKFORCE_PLANNING_MANAGEMENT_REQUIRE_AUTH", "1");
        std::env::set_var(
            "WORKFORCE_PLANNING_MANAGEMENT_PASETO_KEYS",
            keys.to_string(),
        );
        std::env::set_var(
            "WORKFORCE_PLANNING_MANAGEMENT_ABAC_POLICY_FILE",
            REFERENCE_POLICY_FILE,
        );
    }
}

/// A worker made by the service.
macro_rules! worker {
    ($request:expr, $svc:expr, $org:expr, $person:expr, $number:expr, $manager:expr) => {{
        let manager: Option<&String> = $manager;
        let made = $request
            .post("/api/workers")
            .add_header("authorization", $svc.clone())
            .json(&json!({
                "person_ref": format!("person:{}", $person), "organization_ref": $org, "worker_number": $number,
                "display_name": $number, "employment_type": "permanent", "department": "engineering",
                "job_title": "Engineer", "hired_on": "2026-01-05", "manager_pid": manager,
            }))
            .await;
        assert_eq!(made.status_code(), 200, "{}", made.text());
        made.json::<Value>()["pid"].as_str().unwrap().to_string()
    }};
}

async fn join(ctx: &axa::AppContext, person: uuid::Uuid, org: &str, worker: &str, role: &str) {
    sqlx::query(
        "INSERT INTO organization_memberships (pid, person_ref, organization_ref, worker_pid, role, starts_on)
         VALUES (gen_random_uuid(), $1, $2, $3::uuid, $4, '2026-01-05')",
    )
    .bind(format!("person:{person}"))
    .bind(org)
    .bind(worker)
    .bind(role)
    .execute(workforce_planning_management::db::pool(ctx))
    .await
    .unwrap();
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test --test enforcement -- --ignored`"]
#[allow(clippy::too_many_lines)] // every status against every reader, read top to bottom
async fn a_review_says_nothing_to_its_subject_until_it_is_shared() {
    let (keys, kid) = keys_and_kid();
    enforce(&keys);
    let bearer =
        |sub: &str, attrs: &[(&str, &[&str])]| format!("Bearer {}", sign_as(&kid, sub, attrs));
    let [person, reviewer, boss, hr, hr_self] = [(); 5].map(|()| uuid::Uuid::new_v4());
    let svc = bearer("svc-user", &[("svc", &["true"])]);
    request::<App, _, _>(|request, ctx| async move {
        let org = format!("organization:{}", uuid::Uuid::new_v4());
        let w_boss = worker!(request, svc, org, boss, "CR-B", None);
        let w_reviewer = worker!(request, svc, org, reviewer, "CR-R", Some(&w_boss));
        let w = worker!(request, svc, org, person, "CR-W", Some(&w_reviewer));
        let w_hr = worker!(request, svc, org, hr, "CR-H", None);
        let w_self = worker!(request, svc, org, hr_self, "CR-S", Some(&w_reviewer));
        for (p, worker, role) in [
            (person, &w, "member"),
            (reviewer, &w_reviewer, "member"),
            (boss, &w_boss, "member"),
            (hr, &w_hr, "hr_admin"),
            (hr_self, &w_self, "hr_admin"),
        ] {
            join(&ctx, p, &org, worker, role).await;
        }
        let post = |path: String, body: Value| {
            let (request, svc) = (&request, svc.clone());
            async move {
                let r = request
                    .post(&path)
                    .add_header("authorization", svc)
                    .json(&body)
                    .await;
                assert_eq!(r.status_code(), 200, "{path}: {}", r.text());
                r.json::<Value>()
            }
        };
        let cycle = post(
            "/api/review-cycles".into(),
            json!({ "name": "CR cycle", "period_start": "2026-01-01", "period_end": "2026-12-31" }),
        )
        .await;
        for subject in [&w, &w_self] {
            let made = post(
                format!(
                    "/api/review-cycles/{}/reviews",
                    cycle["pid"].as_str().unwrap()
                ),
                json!({ "worker_pid": subject, "reviewer_ref": format!("worker:{w_reviewer}") }),
            )
            .await;
            let r = made["pid"].as_str().unwrap().to_string();
            post(
                format!("/api/reviews/{r}/goals"),
                json!({ "title": "secret goal", "weight_percent": 50 }),
            )
            .await;
            post(
                format!("/api/reviews/{r}/feedback"),
                json!({ "author_ref": format!("worker:{w_boss}"), "content": "secret feedback" }),
            )
            .await;
            let edited = request
                .put(&format!("/api/reviews/{r}"))
                .add_header("authorization", svc.clone())
                .json(&json!({ "rating": 2, "content": "secret text" }))
                .await;
            assert_eq!(
                edited.json::<Value>()["content"],
                "secret text",
                "the service reads what it wrote"
            );

            let the_person = if *subject == w { person } else { hr_self };
            for status in ["draft", "submitted", "calibrated", "shared"] {
                if status != "draft" {
                    post(format!("/api/reviews/{r}/status"), json!({ "to": status })).await;
                }
                let shared = status == "shared";
                // The person's own export follows the same rule, and says what it leaves out; HR's has it in full.
                for (name, token, reads) in [
                    (
                        "their own export",
                        bearer(&the_person.to_string(), &[]),
                        shared,
                    ),
                    ("the service's export", svc.clone(), true),
                    ("HR's export", bearer(&hr.to_string(), &[]), true),
                ] {
                    // The export is rate limited as a sensitive read: for the second subject, only their own.
                    if *subject != w && name != "their own export" {
                        continue;
                    }
                    let got = request
                        .get(&format!("/api/workers/{subject}/subject-access"))
                        .add_header("authorization", token)
                        .await;
                    assert_eq!(got.status_code(), 200, "{name}, {status}: {}", got.text());
                    let body: Value = got.json();
                    assert_eq!(
                        body["reviews"].as_array().unwrap().len(),
                        1,
                        "{name}, {status}"
                    );
                    assert_eq!(
                        body["reviews"][0]["rating"].is_null(),
                        !reads,
                        "{name}, {status}"
                    );
                    assert_eq!(
                        got.text().contains("secret text"),
                        reads,
                        "{name}, {status}"
                    );
                    assert_eq!(
                        body["exclusions"].to_string().contains("not shared yet"),
                        !reads,
                        "{name}, {status}"
                    );
                }
                for (name, token, reads) in [
                    (
                        "the person reviewed, HR or not",
                        bearer(&the_person.to_string(), &[]),
                        shared,
                    ),
                    (
                        "a manager who is not the reviewer",
                        bearer(&boss.to_string(), &[]),
                        shared,
                    ),
                    (
                        "payroll",
                        bearer("payroll-user", &[("payroll", &["true"])]),
                        shared,
                    ),
                    ("the reviewer", bearer(&reviewer.to_string(), &[]), true),
                    ("HR of the organization", bearer(&hr.to_string(), &[]), true),
                    ("the service", svc.clone(), true),
                ] {
                    let got = request
                        .get(&format!("/api/reviews/{r}"))
                        .add_header("authorization", token)
                        .await;
                    assert_eq!(got.status_code(), 200, "{name}, {status}: {}", got.text());
                    let text = got.text();
                    let body: Value = got.json();
                    assert_eq!(body["withheld"], !reads, "{name}, {status}");
                    assert_eq!(text.contains("secret"), reads, "{name}, {status}: {text}");
                    assert_eq!(
                        body["review"]["rating"].is_null(),
                        !reads,
                        "{name}, {status}"
                    );
                    assert_eq!(body["review"]["status"], status, "{name}");
                    assert_eq!(
                        body["goals"].as_array().unwrap().len(),
                        usize::from(reads),
                        "{name}, {status}"
                    );
                    assert_eq!(
                        body["feedback"].as_array().unwrap().len(),
                        usize::from(reads),
                        "{name}, {status}"
                    );
                }
            }
        }
    })
    .await;
}

/// How many rows of each table hold one of these texts, in any column.
async fn mentions(
    ctx: &axa::AppContext,
    texts: &[&str],
) -> std::collections::BTreeMap<String, i64> {
    let pool = workforce_planning_management::db::pool(ctx);
    let tables: Vec<String> = sqlx::query_scalar(
        "SELECT table_name::text FROM information_schema.tables WHERE table_schema = 'public' AND table_type = 'BASE TABLE'",
    )
    .fetch_all(pool)
    .await
    .unwrap();
    let mut found = std::collections::BTreeMap::new();
    for table in tables {
        let any = texts
            .iter()
            .map(|t| format!("t::text LIKE '%{t}%'"))
            .collect::<Vec<_>>()
            .join(" OR ");
        let n: i64 = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
            "SELECT count(*) FROM \"{table}\" t WHERE {any}"
        )))
        .fetch_one(pool)
        .await
        .unwrap();
        found.insert(table, n);
    }
    found
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test --test enforcement -- --ignored`"]
async fn a_pulse_response_leaves_no_row_that_names_its_author() {
    const DATES_SQL: &str =
        include_str!("../../migrations/20261223000148_pulse_response_dates.sql");
    let (keys, kid) = keys_and_kid();
    enforce(&keys);
    let sub = format!("submitter-{}", uuid::Uuid::new_v4());
    let svc = format!("Bearer {}", sign_as(&kid, &sub, &[("svc", &["true"])]));
    request::<App, _, _>(|request, ctx| async move {
        let pool = workforce_planning_management::db::pool(&ctx);
        let org = format!("organization:{}", uuid::Uuid::new_v4());
        let w = worker!(request, svc, org, uuid::Uuid::new_v4(), "PU-1", None);
        let survey = request.post("/api/pulse-surveys").add_header("authorization", svc.clone())
            .json(&json!({ "name": "PU survey", "question": "How are you?" })).await;
        assert_eq!(survey.status_code(), 200, "{}", survey.text());
        let survey = survey.json::<Value>()["pid"].as_str().unwrap().to_string();

        let before = mentions(&ctx, &[&sub, &w]).await;
        let key = format!("pulse-key-{}", uuid::Uuid::new_v4());
        for (attempt, replayed) in [(1, false), (2, true)] {
            let sent = request.post(&format!("/api/pulse-surveys/{survey}/responses"))
                .add_header("authorization", svc.clone()).add_header("idempotency-key", key.clone())
                .json(&json!({ "worker_pid": w, "score": 2 })).await;
            assert_eq!(sent.status_code(), 200, "{}", sent.text());
            assert_eq!(sent.headers().contains_key("idempotent-replayed"), replayed, "attempt {attempt}");
        }
        assert_eq!(mentions(&ctx, &[&sub, &w]).await, before, "no table gained a row naming the caller or the worker");

        let responses: i64 = sqlx::query_scalar("SELECT count(*) FROM pulse_responses").fetch_one(pool).await.unwrap();
        assert_eq!(responses, 1, "the repeat was recognised");
        // The key's row says nothing about the body either: it is what any other person's would be.
        let fingerprint: String = sqlx::query_scalar("SELECT fingerprint FROM idempotency_keys WHERE idem_key = $1").bind(&key).fetch_one(pool).await.unwrap();
        let path = format!("/api/pulse-surveys/{survey}/responses");
        assert_eq!(Some(fingerprint), workforce_planning_management::rules::idempotency::fingerprint("POST", &path, &[]));
        // Only the day is kept.
        let day_only = "SELECT count(*) FROM pulse_responses WHERE created_at = submitted_on::timestamp AT TIME ZONE 'UTC' AND updated_at = created_at";
        let dated: i64 = sqlx::query_scalar(day_only).fetch_one(pool).await.unwrap();
        assert_eq!(dated, 1);
        let named: i64 = sqlx::query_scalar("SELECT count(*) FROM audit_logs a JOIN pulse_responses r ON r.pid = a.entity_pid").fetch_one(pool).await.unwrap();
        assert_eq!(named, 0, "the trail names the survey, not the response");

        // What an earlier release stored: the exact time, and a key row that names the caller. The migration removes both.
        sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
            "UPDATE pulse_responses SET created_at = now(), updated_at = now();
             INSERT INTO idempotency_keys (actor, idem_key, fingerprint, committed_at) SELECT '{sub}', 'earlier-key-00000001', 'x', created_at FROM pulse_responses;
             INSERT INTO idempotency_keys (actor, idem_key, fingerprint, response_body) VALUES ('{sub}', 'earlier-key-00000002', 'x', convert_to('{{\"submitted\":true}}', 'UTF8'));
             INSERT INTO idempotency_keys (actor, idem_key, fingerprint, committed_at) VALUES ('{sub}', 'another-key-00000001', 'x', now() - interval '1 hour');"
        ))).execute(pool).await.unwrap();
        sqlx::raw_sql(DATES_SQL).execute(pool).await.unwrap();
        let kept: Vec<String> = sqlx::query_scalar("SELECT idem_key FROM idempotency_keys WHERE actor = $1 AND idem_key LIKE '%-0000000%'").bind(&sub).fetch_all(pool).await.unwrap();
        assert_eq!(kept, ["another-key-00000001"], "only the unrelated key is left");
        let dated: i64 = sqlx::query_scalar(day_only).fetch_one(pool).await.unwrap();
        assert_eq!(dated, 1, "the stored time is the day again");
    })
    .await;
}
