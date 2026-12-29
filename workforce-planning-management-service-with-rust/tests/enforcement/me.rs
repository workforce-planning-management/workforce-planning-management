//! `/api/me` under enforcement (WPM-R8, WPM-R124, WPM-R129, WPM-R130, WPM-D76).
//!
//! Its own test binary (the auth flag and policy are cached in process-wide `OnceLock`s), against
//! the shipped reference policy, which lets only HR, service and administrator callers write. A
//! plain signed-in worker can still change their own contact details and emergency contacts
//! because those routes are on the explicit self-service list, and only those: every other write
//! stays refused, and nobody can touch another person's record through `/api/me`.

use axa_test::prelude::*;
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use ed25519_dalek::SigningKey;
use rusty_paseto::core::{Footer, Key, Paseto, PasetoAsymmetricPrivateKey, Payload, Public, V4};
use serde_json::{Value, json};
use serial_test::serial;
use sha2::{Digest, Sha256};
use sqlx::Row;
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

/// The matrix runs against **the shipped reference policy file**
/// (`config/abac-policy.reference.json`, WPM-G1) — so what the
/// runbook tells a deployment to mount is exactly what is verified:
/// svc/admin everything; `payroll=true` unmasked read; `hr=true`
/// write + masked read; `$sub` self-read unmasked; masked-read
/// fallback for every other authenticated caller.
const REFERENCE_POLICY_FILE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/config/abac-policy.reference.json"
);

/// One boot, the worker, a neighbour, a stranger with no record, and HR.
#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test --test enforcement -- --ignored`"]
#[allow(clippy::too_many_lines)] // one scenario read top to bottom
async fn a_worker_manages_only_their_own_details() {
    let (keys, kid) = keys_and_kid();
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
    let (p1, p2, p3) = (
        uuid::Uuid::new_v4(),
        uuid::Uuid::new_v4(),
        uuid::Uuid::new_v4(),
    );
    let bearer = |t: String| format!("Bearer {t}");
    let me = bearer(sign_as(&kid, &p1.to_string(), &[]));
    let neighbour = bearer(sign_as(&kid, &p2.to_string(), &[]));
    let no_record = bearer(sign_as(&kid, &p3.to_string(), &[]));
    let svc = bearer(sign_as(&kid, "svc-user", &[("svc", &["true"])]));
    let hr = bearer(sign_as(&kid, "hr-user", &[("hr", &["true"])]));

    request::<App, _, _>(|request, ctx| async move {
        let org = format!("organization:{}", uuid::Uuid::new_v4());
        let make = |person: uuid::Uuid, number: &'static str| {
            let request = &request;
            let (t, org) = (svc.clone(), org.clone());
            async move {
                let r = request.post("/api/workers").add_header("authorization", t.clone()).json(&json!({
                    "person_ref": format!("person:{person}"), "organization_ref": org,
                    "worker_number": number, "display_name": format!("Test Worker {number}"),
                    "employment_type": "permanent", "department": "engineering",
                    "job_title": "Engineer", "hired_on": "2023-01-05",
                })).await;
                assert_eq!(r.status_code(), 200, "{number}");
                let pid = r.json::<Value>()["pid"].as_str().unwrap().to_string();
                request.post(&format!("/api/workers/{pid}/status")).add_header("authorization", t)
                    .json(&json!({ "to": "active" })).await.assert_status_ok();
                pid
            }
        };
        let w1 = make(p1, "ME-1").await;
        let w2 = make(p2, "ME-2").await;
        let put = |url: String, token: String, body: Value| {
            let request = &request;
            async move { request.put(&url).add_header("authorization", token).json(&body).await }
        };

        // ── Contact details ─────────────────────────────────────────────────────────────
        let none: Value = request.get("/api/me/contact-details").add_header("authorization", me.clone()).await.json();
        assert_eq!(none["contact_details"], Value::Null);
        let good = json!({ "address_line1": "1 High Street", "city": "Leeds", "postcode": "LS1 4AP",
                           "country": "gb", "phone_mobile": "+44 7700 900123", "personal_email": "me@example.org" });
        // Without a token, or with a junk one, the write is refused as unauthenticated.
        assert_eq!(request.put("/api/me/contact-details").json(&good).await.status_code(), 401);
        assert_eq!(put("/api/me/contact-details".into(), "Bearer v4.public.junk".into(), good.clone()).await.status_code(), 401);
        // A signed-in person with NO worker record has nothing to change.
        assert_eq!(put("/api/me/contact-details".into(), no_record.clone(), good.clone()).await.status_code(), 404);
        // Bad shapes are refused, naming the field. A postcode has no pattern, only a length (WPM-T382).
        for (field, value) in [("phone_mobile", "nope"), ("personal_email", "a@b"), ("country", "GBR"), ("postcode", "123456789012345678901")] {
            let mut bad = good.clone();
            bad[field] = json!(value);
            let r = put("/api/me/contact-details".into(), me.clone(), bad).await;
            assert_eq!(r.status_code(), 422, "{field}");
            assert!(r.text().contains(field), "{field} named");
        }
        // The worker writes their own, past a policy that lets only HR write.
        let saved = put("/api/me/contact-details".into(), me.clone(), good.clone()).await;
        assert_eq!(saved.status_code(), 200);
        let saved: Value = saved.json();
        assert_eq!(saved["contact_details"]["country"], "GB", "country is stored in capitals");
        // The number is kept as typed, as ASCII digits and in E.164 (WPM-D152).
        assert_eq!(saved["contact_details"]["phone_mobile"], "+44 7700 900123");
        assert_eq!(saved["contact_details"]["phone_mobile_digits"], "447700900123");
        assert_eq!(saved["contact_details"]["phone_mobile_e164"], "+447700900123");
        assert_eq!(saved["contact_details"]["phone_home_e164"], Value::Null);
        // Only HR searches by number: the worker is refused, HR finds them.
        let search = |token: String| {
            let (request, org) = (&request, org.clone());
            async move {
                request.get("/api/contact-details/search").add_header("authorization", token)
                    .add_query_param("organization", org).add_query_param("phone", "07700 900123").await
            }
        };
        // HR searches within an organization it belongs to; the worker belongs to none here.
        sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
            "INSERT INTO organization_memberships (pid, person_ref, organization_ref, role, starts_on) \
             VALUES ('{}', 'person:hr-user', '{org}', 'hr_admin', '2023-01-05')", uuid::Uuid::new_v4()))).execute(workforce_planning_management::db::pool(&ctx)).await.unwrap();
        assert_eq!(search(me.clone()).await.status_code(), 404, "outside the organizations the worker may search: not found");
        let found = search(hr.clone()).await;
        assert_eq!(found.status_code(), 200, "{}", found.text());
        let found: Value = found.json();
        assert_eq!(found["workers"][0]["pid"], w1.as_str());
        // The country is ISO 3166-1, or a code the organization added (WPM-D152): XK is refused until HR records it.
        let kosovo = json!({ "country": "XK", "city": "Prishtina" });
        let refused = put("/api/me/contact-details".into(), me.clone(), kosovo.clone()).await;
        assert_eq!(refused.status_code(), 422);
        assert!(refused.text().contains("country"));
        let none: Value = request.get("/api/me/countries").add_header("authorization", me.clone()).await.json();
        assert_eq!(none["deployer_codes"], json!([]));
        request.post("/api/jurisdictions").add_header("authorization", hr.clone())
            .json(&json!({ "organization_ref": org, "code": "XK", "layer": "national", "name": "Kosovo" })).await.assert_status_ok();
        // The organization's home jurisdiction is HR's to set (WPM-D153): the worker and a neighbour are refused, HR is not.
        let home = json!({ "organization_ref": org, "home_jurisdiction": "XK" });
        for (token, who) in [(me.clone(), "the worker"), (neighbour.clone(), "a neighbour"), (no_record.clone(), "no record")] {
            assert_eq!(put("/api/home-jurisdiction".into(), token, home.clone()).await.status_code(), 403, "{who}");
        }
        assert_eq!(request.put("/api/home-jurisdiction").json(&home).await.status_code(), 401, "no token");
        let set: Value = put("/api/home-jurisdiction".into(), hr.clone(), home.clone()).await.json();
        assert_eq!(set["home_jurisdiction"], "XK");
        let added: Value = request.get("/api/me/countries").add_header("authorization", me.clone()).await.json();
        assert_eq!(added["deployer_codes"], json!([{ "code": "XK", "name": "Kosovo" }]));
        assert_eq!(put("/api/me/contact-details".into(), me.clone(), kosovo).await.status_code(), 200);
        assert_eq!(put("/api/me/contact-details".into(), me.clone(), json!({ "country": "QZ" })).await.status_code(), 422, "not added");
        put("/api/me/contact-details".into(), me.clone(), good.clone()).await.assert_status_ok();
        // It is replaced as a whole: a field left out is cleared.
        let replaced: Value = put("/api/me/contact-details".into(), me.clone(), json!({ "city": "York" })).await.json();
        assert_eq!(replaced["contact_details"]["city"], "York");
        assert_eq!(replaced["contact_details"]["phone_mobile"], Value::Null);
        // The free-text block (WPM-D152) is kept in the person's own order, its line breaks unified; a control character is refused.
        let block: Value = put("/api/me/contact-details".into(), me.clone(),
            json!({ "address_text": "\r\n〒100-0001  \r\n東京都千代田区\r\n1-1\n", "country": "JP" })).await.json();
        assert_eq!(block["contact_details"]["address_text"], "〒100-0001\n東京都千代田区\n1-1");
        assert_eq!(block["contact_details"]["address_line1"], Value::Null);
        let r = put("/api/me/contact-details".into(), me.clone(), json!({ "address_text": "a\tb" })).await;
        assert_eq!(r.status_code(), 422);
        assert!(r.text().contains("address_text"));
        put("/api/me/contact-details".into(), me.clone(), good.clone()).await.assert_status_ok();

        // Everything else stays refused for the same person: the allow-list is not a loophole.
        assert_eq!(request.post("/api/me/contact-details").add_header("authorization", me.clone()).json(&good).await.status_code(), 403, "a POST is not on the list");
        assert_eq!(put(format!("/api/workers/{w1}"), me.clone(), json!({ "department": "board" })).await.status_code(), 403, "the HR route stays HR's");
        assert_eq!(
            request.post(&format!("/api/workers/{w1}/emergency-contacts")).add_header("authorization", me.clone())
                .json(&json!({ "name": "A", "relationship": "friend", "phone": "01632 960001" })).await.status_code(),
            403,
            "the HR contact route stays HR's"
        );

        // Who reads them: the worker and HR; a neighbour is refused, and HR's read is audited.
        let url = format!("/api/workers/{w1}/contact-details");
        assert_eq!(request.get(&url).add_header("authorization", neighbour.clone()).await.status_code(), 403);
        assert_eq!(request.get(&url).add_header("authorization", me.clone()).await.status_code(), 200);
        let hr_read: Value = request.get(&url).add_header("authorization", hr.clone()).await.json();
        assert_eq!(hr_read["contact_details"]["address_line1"], "1 High Street");
        let audits: Value = request.get(&format!("/api/audits/{w1}")).add_header("authorization", svc.clone()).await.json();
        let text = serde_json::to_string(&audits).unwrap();
        assert!(text.contains("contact_details_set") && text.contains("contact_details_read"));
        assert_eq!(text.matches("contact_details_read").count(), 1, "the worker's own read is not audited, HR's is");
        assert!(!text.contains("High Street") && !text.contains("example.org") && !text.contains("900123"), "no value in the audit");
        // The neighbour's own record is untouched by any of it.
        let theirs: Value = request.get("/api/me/contact-details").add_header("authorization", neighbour.clone()).await.json();
        assert_eq!(theirs["contact_details"], Value::Null);
        // Subject access includes it.
        // (The export is for the subject and unmasked callers, so the worker asks for their own.)
        let export: Value = request.get(&format!("/api/workers/{w1}/subject-access")).add_header("authorization", me.clone()).await.json();
        assert_eq!(export["contact_details"][0]["postcode"], "LS1 4AP");
        // Clear: once, then a 404.
        assert_eq!(request.delete("/api/me/contact-details").add_header("authorization", me.clone()).await.status_code(), 200);
        assert_eq!(request.delete("/api/me/contact-details").add_header("authorization", me.clone()).await.status_code(), 404);

        // ── Emergency contacts ──────────────────────────────────────────────────────────
        let contact = json!({ "name": "Test Contact", "relationship": "sibling", "phone": "01632 960001" });
        let added = request.post("/api/me/emergency-contacts").add_header("authorization", me.clone()).json(&contact).await;
        assert_eq!(added.status_code(), 200);
        let c1 = added.json::<Value>()["pid"].as_str().unwrap().to_string();
        let listed: Vec<Value> = request.get("/api/me/emergency-contacts").add_header("authorization", me.clone()).await.json();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0]["on_behalf"], false, "the worker wrote it themself");
        // A neighbour sees none of it and cannot change or remove it.
        let theirs: Vec<Value> = request.get("/api/me/emergency-contacts").add_header("authorization", neighbour.clone()).await.json();
        assert!(theirs.is_empty());
        assert_eq!(put(format!("/api/me/emergency-contacts/{c1}"), neighbour.clone(), json!({ "phone": "01632 960999" })).await.status_code(), 404);
        assert_eq!(request.delete(&format!("/api/me/emergency-contacts/{c1}")).add_header("authorization", neighbour.clone()).await.status_code(), 404);
        let changed = put(format!("/api/me/emergency-contacts/{c1}"), me.clone(), json!({ "phone": "01632 960002" })).await;
        assert_eq!(changed.status_code(), 200);
        assert_eq!(changed.json::<Value>()["phone"], "01632 960002");
        // The existing limit of five still holds.
        for n in 0..4 {
            let r = request.post("/api/me/emergency-contacts").add_header("authorization", me.clone())
                .json(&json!({ "name": format!("Test Contact {n}"), "relationship": "friend", "phone": "01632 960003" })).await;
            assert_eq!(r.status_code(), 200, "contact {n}");
        }
        let sixth = request.post("/api/me/emergency-contacts").add_header("authorization", me.clone()).json(&contact).await;
        assert_eq!(sixth.status_code(), 422);
        assert_eq!(request.delete(&format!("/api/me/emergency-contacts/{c1}")).add_header("authorization", me.clone()).await.status_code(), 200);
        // HR still reads them through the existing route.
        let hr_list: Vec<Value> = request.get(&format!("/api/workers/{w1}/emergency-contacts")).add_header("authorization", hr.clone()).await.json();
        assert_eq!(hr_list.len(), 4);

        // ── My time-off ─────────────────────────────────────────────────────────────────
        let post = |path: String, body: Value| {
            let request = &request;
            let t = svc.clone();
            async move {
                let r = request.post(&path).add_header("authorization", t).json(&body).await;
                assert_eq!(r.status_code(), 200, "{path}");
                r.json::<Value>()
            }
        };
        for (kind, year, days) in [("annual", 2024, 25), ("sick", 2024, 30), ("annual", 2099, 25)] {
            post(format!("/api/workers/{w1}/leave-entitlements"), json!({ "kind": kind, "year": year, "entitled_days": days })).await;
        }
        let approve = |pid: String| {
            let request = &request;
            let t = svc.clone();
            async move { request.post(&format!("/api/leave-requests/{pid}/approve")).add_header("authorization", t).await.assert_status_ok(); }
        };
        let holiday = post(format!("/api/workers/{w1}/leave-requests"), json!({ "kind": "annual", "start_on": "2024-03-04", "end_on": "2024-03-06", "reason": "family holiday" })).await;
        approve(holiday["pid"].as_str().unwrap().to_string()).await;
        let sick = post(format!("/api/workers/{w1}/leave-requests"), json!({ "kind": "sick", "start_on": "2024-05-06", "end_on": "2024-05-07" })).await;
        approve(sick["pid"].as_str().unwrap().to_string()).await;
        let booked = post(format!("/api/workers/{w1}/leave-requests"), json!({ "kind": "annual", "start_on": "2099-06-01", "end_on": "2099-06-02" })).await;
        approve(booked["pid"].as_str().unwrap().to_string()).await;
        post(format!("/api/workers/{w1}/leave-requests"), json!({ "kind": "annual", "start_on": "2099-07-01", "end_on": "2099-07-01" })).await;

        let past: Value = request.get("/api/me/time-off?year=2024").add_header("authorization", me.clone()).await.json();
        assert_eq!(past["unit"], "calendar_days");
        let annual = past["balances"].as_array().unwrap().iter().find(|b| b["kind"] == "annual").unwrap();
        assert_eq!((annual["entitled"].as_i64(), annual["taken"].as_i64(), annual["remaining"].as_i64()), (Some(25), Some(3), Some(22)));
        let sick_b = past["balances"].as_array().unwrap().iter().find(|b| b["kind"] == "sick").unwrap();
        assert_eq!((sick_b["taken"].as_i64(), sick_b["remaining"].as_i64()), (Some(2), Some(28)));
        // History: the finished absences of 2024, sick leave as days only.
        let h = past["history"].as_array().unwrap().iter().find(|y| y["year"] == 2024).unwrap();
        let sick_h = h["absences"].as_array().unwrap().iter().find(|a| a["kind"] == "sick").unwrap();
        assert_eq!((sick_h["absences"].as_i64(), sick_h["days"].as_i64()), (Some(1), Some(2)));
        let reqs = past["requests"].as_array().unwrap();
        assert!(reqs.iter().any(|r| r["reason"] == "family holiday"), "the worker's own reason on annual leave is shown to them");
        assert!(reqs.iter().filter(|r| r["kind"] == "sick").all(|r| r["reason"].is_null()), "never a reason for sick leave");
        // The future year: booked and requested, with what would remain.
        let future: Value = request.get("/api/me/time-off?year=2099").add_header("authorization", me.clone()).await.json();
        let f = &future["balances"].as_array().unwrap()[0];
        assert_eq!((f["booked"].as_i64(), f["requested"].as_i64(), f["remaining"].as_i64(), f["remaining_if_requested_approved"].as_i64()), (Some(2), Some(1), Some(23), Some(22)));
        // A year with nothing recorded is empty, not zero-filled.
        let empty: Value = request.get("/api/me/time-off?year=1999").add_header("authorization", me.clone()).await.json();
        assert!(empty["balances"].as_array().unwrap().is_empty());
        // The neighbour sees nothing of it, and the response carries no worker id to ask for.
        let theirs: Value = request.get("/api/me/time-off?year=2024").add_header("authorization", neighbour.clone()).await.json();
        assert!(theirs["balances"].as_array().unwrap().is_empty() && theirs["history"].as_array().unwrap().is_empty());
        assert!(!serde_json::to_string(&past).unwrap().contains(&w1));
        // ── Requesting and cancelling leave ─────────────────────────────────────────────
        let mine = |path: String, token: String, body: Value| {
            let request = &request;
            async move { request.post(&path).add_header("authorization", token).json(&body).await }
        };
        // The HR route stays HR's; the worker uses their own.
        assert_eq!(
            mine(format!("/api/workers/{w1}/leave-requests"), me.clone(), json!({ "kind": "annual", "start_on": "2099-08-03", "end_on": "2099-08-04" })).await.status_code(),
            403
        );
        // The same checks apply: no reason on sick leave, a balance, a valid span.
        let refused = mine("/api/me/leave-requests".into(), me.clone(), json!({ "kind": "sick", "start_on": "2099-08-10", "end_on": "2099-08-10", "reason": "flu" })).await;
        assert_eq!(refused.status_code(), 422);
        assert_eq!(mine("/api/me/leave-requests".into(), me.clone(), json!({ "kind": "annual", "start_on": "2099-09-10", "end_on": "2099-12-30" })).await.status_code(), 422, "over the balance");
        assert_eq!(mine("/api/me/leave-requests".into(), no_record.clone(), json!({ "kind": "annual", "start_on": "2099-08-03", "end_on": "2099-08-04" })).await.status_code(), 404, "no worker record");
        let made = mine("/api/me/leave-requests".into(), me.clone(), json!({ "kind": "annual", "start_on": "2099-08-03", "end_on": "2099-08-04" })).await;
        assert_eq!(made.status_code(), 200);
        let r1 = made.json::<Value>()["pid"].as_str().unwrap().to_string();
        // It is the worker's own: a neighbour cannot cancel it, and sees it nowhere.
        assert_eq!(mine(format!("/api/me/leave-requests/{r1}/cancel"), neighbour.clone(), json!({})).await.status_code(), 404);
        // The worker cannot approve their own request: that is still a decision for HR.
        assert_eq!(mine(format!("/api/leave-requests/{r1}/approve"), me.clone(), json!({})).await.status_code(), 403);
        // Cancelling one awaiting a decision works; so does an approved one that has not started,
        // and the days come back.
        assert_eq!(mine(format!("/api/me/leave-requests/{r1}/cancel"), me.clone(), json!({})).await.status_code(), 200);
        assert_eq!(mine(format!("/api/me/leave-requests/{r1}/cancel"), me.clone(), json!({})).await.status_code(), 422, "already cancelled");
        let again = mine("/api/me/leave-requests".into(), me.clone(), json!({ "kind": "annual", "start_on": "2099-08-03", "end_on": "2099-08-04" })).await;
        let r2 = again.json::<Value>()["pid"].as_str().unwrap().to_string();
        approve(r2.clone()).await;
        let before: Value = request.get("/api/me/time-off?year=2099").add_header("authorization", me.clone()).await.json();
        let rem_before = before["balances"].as_array().unwrap()[0]["remaining"].as_i64().unwrap();
        assert_eq!(mine(format!("/api/me/leave-requests/{r2}/cancel"), me.clone(), json!({})).await.status_code(), 200);
        let after: Value = request.get("/api/me/time-off?year=2099").add_header("authorization", me.clone()).await.json();
        assert_eq!(after["balances"].as_array().unwrap()[0]["remaining"].as_i64().unwrap(), rem_before + 2, "the two days came back");
        // Leave that is over is HR's to change.
        assert_eq!(mine(format!("/api/me/leave-requests/{}/cancel", holiday["pid"].as_str().unwrap()), me.clone(), json!({})).await.status_code(), 422);

        // No token, no view.
        assert_eq!(request.get("/api/me/time-off").await.status_code(), 401);
        let _ = w2;
    })
    .await;
}

/// A resignation: logged by the worker, seen by the manager and HR without the reason, accepted by a
/// person into a leaver record, never ending employment by itself.
#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test --test enforcement -- --ignored`"]
#[allow(clippy::too_many_lines)] // one scenario read top to bottom
async fn a_resignation_is_logged_by_the_worker_and_decided_by_a_person() {
    let (keys, kid) = keys_and_kid();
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
    let (worker_p, mgr_p, other_p, hr_p) = (
        uuid::Uuid::new_v4(),
        uuid::Uuid::new_v4(),
        uuid::Uuid::new_v4(),
        uuid::Uuid::new_v4(),
    );
    let bearer = |t: String| format!("Bearer {t}");
    let me = bearer(sign_as(&kid, &worker_p.to_string(), &[]));
    let manager = bearer(sign_as(&kid, &mgr_p.to_string(), &[]));
    let other = bearer(sign_as(&kid, &other_p.to_string(), &[]));
    let svc = bearer(sign_as(&kid, "svc-user", &[("svc", &["true"])]));
    let hr = bearer(sign_as(&kid, "hr-user", &[("hr", &["true"])]));
    // HR who decides: the attribute that lets them write, and a membership in the organization.
    let hr_m = bearer(sign_as(&kid, &hr_p.to_string(), &[("hr", &["true"])]));

    request::<App, _, _>(|request, ctx| async move {
        let org = format!("organization:{}", uuid::Uuid::new_v4());
        let make = |person: uuid::Uuid, number: &'static str, manager_pid: Option<String>| {
            let request = &request;
            let (t, org) = (svc.clone(), org.clone());
            async move {
                let mut body = json!({
                    "person_ref": format!("person:{person}"), "organization_ref": org,
                    "worker_number": number, "display_name": format!("Test Worker {number}"),
                    "employment_type": "permanent", "department": "engineering",
                    "job_title": "Engineer", "hired_on": "2023-01-05",
                });
                if let Some(m) = manager_pid { body["manager_pid"] = json!(m); }
                let r = request.post("/api/workers").add_header("authorization", t.clone()).json(&body).await;
                assert_eq!(r.status_code(), 200, "{number}");
                let pid = r.json::<Value>()["pid"].as_str().unwrap().to_string();
                request.post(&format!("/api/workers/{pid}/status")).add_header("authorization", t)
                    .json(&json!({ "to": "active" })).await.assert_status_ok();
                pid
            }
        };
        let w_mgr = make(mgr_p, "RS-M", None).await;
        let w = make(worker_p, "RS-W", Some(w_mgr.clone())).await;
        let _ = make(other_p, "RS-O", None).await;
        let w_hr = make(hr_p, "RS-H", None).await;
        for (person, wp) in [(worker_p, &w), (mgr_p, &w_mgr), (hr_p, &w_hr)] {
            sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
                "INSERT INTO organization_memberships (pid, person_ref, organization_ref, worker_pid, role, starts_on) \
                 VALUES ('{}', 'person:{person}', '{org}', '{wp}', '{role}', '2023-01-05')", uuid::Uuid::new_v4(), role = if person == hr_p { "hr_admin" } else { "member" }))).execute(workforce_planning_management::db::pool(&ctx)).await.unwrap();
        }
        let today = workforce_planning_management::dates::today();
        let day = |n: i64| (today + workforce_planning_management::dates::days(n)).to_string();
        let post = |path: String, token: String, body: Value| {
            let request = &request;
            async move { request.post(&path).add_header("authorization", token).json(&body).await }
        };

        // Nothing logged yet.
        let none: Value = request.get("/api/me/resignation").add_header("authorization", me.clone()).await.json();
        assert_eq!(none["resignation"], Value::Null);
        // The notice (28 calendar days by default) is enforced; a reason must be on the list.
        let early = post("/api/me/resignation".into(), me.clone(), json!({ "proposed_last_day": day(10) })).await;
        assert_eq!(early.status_code(), 422);
        assert!(early.text().contains("ask HR"));
        assert_eq!(post("/api/me/resignation".into(), me.clone(), json!({ "proposed_last_day": day(40), "reason": "my manager shouts" })).await.status_code(), 422);
        assert_eq!(request.post("/api/me/resignation").json(&json!({ "proposed_last_day": day(40) })).await.status_code(), 401);
        // A signed-in person with no worker record cannot log one for anyone.
        let nobody = bearer(sign_as(&kid, &uuid::Uuid::new_v4().to_string(), &[]));
        assert_eq!(post("/api/me/resignation".into(), nobody, json!({ "proposed_last_day": day(40) })).await.status_code(), 404);
        // Logged by the worker, past a policy that lets only HR write.
        let logged = post("/api/me/resignation".into(), me.clone(), json!({ "proposed_last_day": day(40), "reason": "pay_or_benefits" })).await;
        assert_eq!(logged.status_code(), 200);
        assert!(logged.json::<Value>()["pid"].is_string());
        assert_eq!(post("/api/me/resignation".into(), me.clone(), json!({ "proposed_last_day": day(41) })).await.status_code(), 422, "one open at a time");

        // The worker sees their own reason. The manager and HR see that it was logged, and not why.
        let own: Value = request.get("/api/me/resignation").add_header("authorization", me.clone()).await.json();
        assert_eq!(own["resignation"]["reason"], "pay_or_benefits");
        assert_eq!(own["resignation"]["notice_calendar_days"], 28);
        for (name, token) in [("manager", manager.clone()), ("HR", hr.clone())] {
            let seen = request.get(&format!("/api/workers/{w}/resignation")).add_header("authorization", token).await;
            assert_eq!(seen.status_code(), 200, "{name}");
            let text = seen.text();
            assert!(text.contains(&day(40)) && !text.contains("pay_or_benefits") && !text.contains("reason"), "{name} must not see the reason: {text}");
        }
        assert_eq!(request.get(&format!("/api/workers/{w}/resignation")).add_header("authorization", other.clone()).await.status_code(), 403, "a stranger sees nothing");
        // The manager is told. The notification names no reason.
        let told: Value = request.get(&format!("/api/workers/{w_mgr}/notifications")).add_header("authorization", manager.clone()).await.json();
        let told_text = serde_json::to_string(&told).unwrap();
        assert!(told_text.contains("resignation_logged") && told_text.contains("has logged a resignation"));
        assert!(!told_text.contains("pay_or_benefits"));
        // The list is for HR, and has no reason.
        assert_eq!(request.get("/api/resignations").add_header("authorization", other.clone()).await.status_code(), 403);
        assert_eq!(request.get("/api/resignations").add_header("authorization", manager.clone()).await.status_code(), 403, "a manager does not list resignations");
        let listed = request.get("/api/resignations").add_header("authorization", hr_m.clone()).await;
        assert_eq!(listed.status_code(), 200);
        assert!(!listed.text().contains("pay_or_benefits"));
        let unknown = request.get("/api/resignations?status=pending").add_header("authorization", hr_m.clone()).await;
        assert_eq!(unknown.status_code(), 422, "{}", unknown.text());
        // The audit names the event and holds no reason.
        let audits = request.get(&format!("/api/audits/{w}")).add_header("authorization", svc.clone()).await.text();
        assert!(audits.contains("resignation_logged") && !audits.contains("pay_or_benefits"));

        // Withdrawn by the worker while it is waiting; then logged again.
        assert_eq!(post("/api/me/resignation/withdraw".into(), me.clone(), json!({})).await.status_code(), 200);
        assert_eq!(post("/api/me/resignation/withdraw".into(), me.clone(), json!({})).await.status_code(), 422, "already withdrawn");
        let again = post("/api/me/resignation".into(), me.clone(), json!({ "proposed_last_day": day(35) })).await;
        let r2 = again.json::<Value>()["pid"].as_str().unwrap().to_string();
        // One open at a time: the database's unique index is the refusal, in words.
        let twice = post("/api/me/resignation".into(), me.clone(), json!({ "proposed_last_day": day(36) })).await;
        assert_eq!(twice.status_code(), 422);
        assert!(twice.text().contains("already logged a resignation"), "{}", twice.text());

        // Only a person with authority accepts it; the worker cannot accept their own.
        assert_eq!(post(format!("/api/resignations/{r2}/accept"), me.clone(), json!({})).await.status_code(), 403);
        assert_eq!(post(format!("/api/resignations/{r2}/accept"), manager.clone(), json!({})).await.status_code(), 403);
        assert_eq!(post(format!("/api/resignations/{r2}/accept"), hr_m.clone(), json!({ "agreed_last_day": day(-1) })).await.status_code(), 422, "not before it was logged");
        let accepted = post(format!("/api/resignations/{r2}/accept"), hr_m.clone(), json!({ "agreed_last_day": day(30) })).await;
        assert_eq!(accepted.status_code(), 200);
        let movement = accepted.json::<Value>()["movement_pid"].as_str().unwrap().to_string();
        // The leaver process is open for the agreed day; employment itself has NOT ended.
        let row = sqlx::query(sqlx::AssertSqlSafe(format!("SELECT kind, status, effective_on::text AS day FROM movements WHERE pid = '{movement}'"))).fetch_optional(workforce_planning_management::db::pool(&ctx)).await.unwrap().unwrap();
        assert_eq!(row.try_get::<String, _>("kind").unwrap(), "leaver");
        assert_eq!(row.try_get::<String, _>("status").unwrap(), "open");
        assert_eq!(row.try_get::<String, _>("day").unwrap(), day(30));
        let status = request.get(&format!("/api/workers/{w}")).add_header("authorization", hr_m.clone()).await.json::<Value>();
        assert_eq!(status["status"], "active", "accepting a resignation does not end employment");
        assert!(status["terminated_on"].is_null());
        // The worker is told; they cannot take it back now, only HR can record that it was set aside.
        let told_worker: Value = request.get(&format!("/api/workers/{w}/notifications")).add_header("authorization", me.clone()).await.json();
        assert!(serde_json::to_string(&told_worker).unwrap().contains("resignation_decided"));
        let late = post("/api/me/resignation/withdraw".into(), me.clone(), json!({})).await;
        assert_eq!(late.status_code(), 422);
        assert!(late.text().contains("talk to HR"));
        assert_eq!(post(format!("/api/resignations/{r2}/accept"), hr_m.clone(), json!({})).await.status_code(), 422, "not twice");
        assert_eq!(post(format!("/api/resignations/{r2}/rescind"), me.clone(), json!({})).await.status_code(), 403);
        assert_eq!(post(format!("/api/resignations/{r2}/rescind"), hr_m.clone(), json!({})).await.status_code(), 200);
        // The leaver record it opened, still open, is cancelled with it.
        let cancelled = sqlx::query(sqlx::AssertSqlSafe(format!("SELECT status FROM movements WHERE pid = '{movement}'"))).fetch_optional(workforce_planning_management::db::pool(&ctx)).await.unwrap().unwrap();
        assert_eq!(cancelled.try_get::<String, _>("status").unwrap(), "cancelled");
        let row = sqlx::query(sqlx::AssertSqlSafe(format!("SELECT status FROM movements WHERE pid = '{movement}'"))).fetch_optional(workforce_planning_management::db::pool(&ctx)).await.unwrap().unwrap();
        assert_eq!(row.try_get::<String, _>("status").unwrap(), "cancelled", "setting it aside cancels the open leaver record");

        // The aggregate withholds a group this small: nobody can be picked out.
        let summary: Value = request.get("/api/resignations/summary").add_header("authorization", hr_m.clone()).await.json();
        assert_eq!(summary["floor"], 5);
        assert!(summary["departments"].as_array().unwrap().iter().all(|d| d["count"].is_null() && d["reasons"].is_null()));
        // Subject access includes it; erasure removes it with the rest.
        let export: Value = request.get(&format!("/api/workers/{w}/subject-access")).add_header("authorization", me.clone()).await.json();
        assert_eq!(export["resignations"].as_array().unwrap().len(), 2);
    })
    .await;
}

/// My payslips (WPM-R178, WPM-T324): a person sees approved and paid runs only and never another person's payslip; the year
/// to date is withheld with no tax year start and derived with one; a query reaches payroll, who close it, and it changes
/// no amount.
#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test --test enforcement -- --ignored`"]
#[allow(clippy::too_many_lines)] // one scenario read top to bottom
async fn my_payslips_are_mine_and_a_query_changes_no_amount() {
    let (keys, kid) = keys_and_kid();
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
    let (p1, p2) = (uuid::Uuid::new_v4(), uuid::Uuid::new_v4());
    let bearer = |t: String| format!("Bearer {t}");
    let me = bearer(sign_as(&kid, &p1.to_string(), &[]));
    let neighbour = bearer(sign_as(&kid, &p2.to_string(), &[]));
    let svc = bearer(sign_as(&kid, "svc-user", &[("svc", &["true"])]));
    let payroll = bearer(sign_as(&kid, "payroll-user", &[("payroll", &["true"])]));
    let hr = bearer(sign_as(&kid, "hr-user", &[("hr", &["true"])]));
    let payroll_elsewhere = bearer(sign_as(
        &kid,
        "payroll-elsewhere",
        &[("payroll", &["true"])],
    ));

    request::<App, _, _>(|request, ctx| async move {
        let org = format!("organization:{}", uuid::Uuid::new_v4());
        for person in ["hr-user", "payroll-user"] {
            sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
                    "INSERT INTO organization_memberships (pid, person_ref, organization_ref, role, starts_on) \
                     VALUES ('{}', 'person:{person}', '{org}', 'hr_admin', '2023-01-05')",
                    uuid::Uuid::new_v4()
                ))).execute(workforce_planning_management::db::pool(&ctx))
            .await
            .unwrap();
        }
        let mut workers = Vec::new();
        for (person, number) in [(p1, "PS-1"), (p2, "PS-2")] {
            let created: Value = request
                .post("/api/workers")
                .add_header("authorization", svc.clone())
                .json(&json!({
                    "person_ref": format!("person:{person}"), "organization_ref": org,
                    "worker_number": number, "display_name": format!("Person {number}"),
                    "employment_type": "permanent", "department": "engineering",
                    "job_title": "Engineer", "hired_on": "2020-01-05",
                    "salary_minor": 3_600_000, "salary_currency": "GBP",
                }))
                .await
                .json();
            let pid = created["pid"].as_str().expect("worker pid").to_string();
            request
                .post(&format!("/api/workers/{pid}/status"))
                .add_header("authorization", svc.clone())
                .json(&json!({ "to": "active" }))
                .await
                .assert_status_ok();
            workers.push(pid);
        }
        let run: Value = request
            .post("/api/payroll-runs")
            .add_header("authorization", svc.clone())
            .json(&json!({ "organization_ref": org, "period_start": "2026-07-01", "period_end": "2026-07-31" }))
            .await
            .json();
        let run_pid = run["pid"].as_str().expect("run pid").to_string();
        request
            .post(&format!("/api/payroll-runs/{run_pid}/calculate"))
            .add_header("authorization", svc.clone())
            .await
            .assert_status_ok();

        // A calculated run can still change, so the person does not see it and cannot query it.
        let mine = |token: String| {
            let request = &request;
            async move {
                let response = request
                    .get("/api/me/payslips")
                    .add_header("authorization", token)
                    .await;
                response.assert_status_ok();
                response.json::<Value>()
            }
        };
        assert_eq!(mine(me.clone()).await["payslips"], json!([]));
        let slips: Value = request
            .get(&format!("/api/workers/{}/payslips", workers[0]))
            .add_header("authorization", svc.clone())
            .await
            .json();
        let slip_pid = slips[0]["pid"].as_str().expect("payslip pid").to_string();
        let query_url = format!("/api/me/payslips/{slip_pid}/query");
        let early = request
            .post(&query_url)
            .add_header("authorization", me.clone())
            .json(&json!({ "comment": "Too soon" }))
            .await;
        assert_eq!(early.status_code(), 404);

        let revision = request.get(&format!("/api/payroll-runs/{run_pid}/payslips")).add_header("authorization", svc.clone()).await.header("payroll-revision").to_str().unwrap().to_owned();
        request
            .post(&format!("/api/payroll-runs/{run_pid}/approve?revision={revision}"))
            .add_header("authorization", svc.clone())
            .await
            .assert_status_ok();

        // Approved: visible, with the lines, and only the person's own. No tax year start, so no year to date.
        let seen = mine(me.clone()).await;
        let listed = seen["payslips"].as_array().expect("payslips");
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0]["pid"], slip_pid.as_str());
        assert_eq!(listed[0]["period_end"], "2026-07-31");
        assert_eq!(listed[0]["query"], Value::Null);
        assert!(listed[0]["net_minor"].as_i64().expect("net") > 0);
        assert!(!listed[0]["deductions"].as_array().expect("lines").is_empty());
        assert_eq!(seen["year_to_date"], Value::Null, "never a guessed tax year");
        let net_before = listed[0]["net_minor"].clone();

        // With a tax year start, the year to date is derived and matches the one payslip.
        request
            .post("/api/jurisdictions")
            .add_header("authorization", hr.clone())
            .json(&json!({ "organization_ref": org, "code": "XA", "layer": "national" }))
            .await
            .assert_status_ok();
        request
            .post("/api/jurisdiction-parameters")
            .add_header("authorization", hr.clone())
            .json(&json!({ "organization_ref": org, "code": "XA", "key": "payroll.tax_year_start", "value": 406,
                           "effective_from": "2000-01-01", "source": "synthetic test profile", "status": "example" }))
            .await
            .assert_status_ok();
        request
            .put(&format!("/api/workers/{}", workers[0]))
            .add_header("authorization", svc.clone())
            .json(&json!({ "work_jurisdiction": "XA" }))
            .await
            .assert_status_ok();
        let seen = mine(me.clone()).await;
        let year = &seen["year_to_date"][0];
        assert_eq!(year["starts_on"], "2026-04-06");
        assert_eq!(year["ends_on"], "2027-04-05");
        assert_eq!(year["payslips"], 1);
        assert_eq!(year["net_minor"], net_before);

        // Someone else's payslip does not exist for this caller; an empty comment is refused.
        let other = request
            .post(&query_url)
            .add_header("authorization", neighbour.clone())
            .json(&json!({ "comment": "Not mine" }))
            .await;
        assert_eq!(other.status_code(), 404);
        let empty = request
            .post(&query_url)
            .add_header("authorization", me.clone())
            .json(&json!({ "comment": "   " }))
            .await;
        assert_eq!(empty.status_code(), 422);

        // A query: one open at a time, seen by payroll with its period, refused to anyone else.
        let raised: Value = request
            .post(&query_url)
            .add_header("authorization", me.clone())
            .json(&json!({ "comment": " The overtime looks short " }))
            .await
            .json();
        assert_eq!(raised["comment"], "The overtime looks short");
        assert_eq!(raised["open"], true);
        let again = request
            .post(&query_url)
            .add_header("authorization", me.clone())
            .json(&json!({ "comment": "Again" }))
            .await;
        assert_eq!(again.status_code(), 422);
        let refused = request
            .get("/api/payslip-queries")
            .add_header("authorization", neighbour.clone())
            .await;
        assert_eq!(refused.status_code(), 403);
        let queue: Value = request
            .get("/api/payslip-queries")
            .add_header("authorization", payroll.clone())
            .await
            .json();
        let found = queue
            .as_array()
            .expect("queries")
            .iter()
            .find(|q| q["pid"] == raised["pid"])
            .expect("payroll sees the query");
        assert_eq!(found["display_name"], "Person PS-1");
        assert_eq!(found["period_end"], "2026-07-31");
        assert_eq!(found["comment"], "The overtime looks short");
        let bad_status = request
            .get("/api/payslip-queries?status=pending")
            .add_header("authorization", payroll.clone())
            .await;
        assert_eq!(bad_status.status_code(), 422, "{}", bad_status.text());

        // Payroll with no seat in this organization neither sees it nor can close it.
        let elsewhere: Value = request
            .get("/api/payslip-queries")
            .add_header("authorization", payroll_elsewhere.clone())
            .await
            .json();
        assert!(
            elsewhere
                .as_array()
                .expect("queries")
                .iter()
                .all(|q| q["pid"] != raised["pid"]),
            "a query stays in its organization"
        );

        // Only payroll or HR closes it, once, and the payslip is unchanged.
        let close_url = format!(
            "/api/payslip-queries/{}/close",
            raised["pid"].as_str().expect("query pid")
        );
        let not_theirs = request
            .post(&close_url)
            .add_header("authorization", me.clone())
            .await;
        assert_eq!(not_theirs.status_code(), 403);
        let outside = request
            .post(&close_url)
            .add_header("authorization", payroll_elsewhere.clone())
            .await;
        assert_eq!(outside.status_code(), 404);
        let closed: Value = request
            .post(&close_url)
            .add_header("authorization", payroll.clone())
            .await
            .json();
        assert_eq!(closed["open"], false);
        let twice = request
            .post(&close_url)
            .add_header("authorization", payroll.clone())
            .await;
        assert_eq!(twice.status_code(), 422);
        let after = mine(me.clone()).await;
        assert_eq!(after["payslips"][0]["net_minor"], net_before);
        assert_eq!(after["payslips"][0]["query"]["open"], false);

        // A person may raise a new query once the last is closed.
        request
            .post(&query_url)
            .add_header("authorization", me.clone())
            .json(&json!({ "comment": "One more thing" }))
            .await
            .assert_status_ok();
    })
    .await;
}

/// The directory names no one outside the caller's organizations, and neither does its search: a
/// manager in another organization is not shown, and a word from that manager's name finds nothing,
/// or a search would tell the caller who manages whom.
#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test --test enforcement -- --ignored`"]
async fn the_directory_search_stops_at_the_organizations_the_caller_can_read() {
    let (keys, kid) = keys_and_kid();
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
    let (one, both) = (uuid::Uuid::new_v4(), uuid::Uuid::new_v4());
    let bearer = |t: String| format!("Bearer {t}");
    let in_one = bearer(sign_as(&kid, &one.to_string(), &[]));
    let in_both = bearer(sign_as(&kid, &both.to_string(), &[]));
    let svc = bearer(sign_as(&kid, "svc-user", &[("svc", &["true"])]));

    request::<App, _, _>(|request, ctx| async move {
        let tag = uuid::Uuid::new_v4().simple().to_string();
        let (ours, theirs) = (
            format!("organization:{}", uuid::Uuid::new_v4()),
            format!("organization:{}", uuid::Uuid::new_v4()),
        );
        let hire = |org: String, number: &'static str, name: String| {
            let (request, svc) = (&request, svc.clone());
            async move {
                let r = request
                    .post("/api/workers")
                    .add_header("authorization", svc)
                    .json(&json!({
                        "person_ref": format!("person:{}", uuid::Uuid::new_v4()),
                        "organization_ref": org, "worker_number": number, "display_name": name,
                        "employment_type": "permanent", "department": "engineering",
                        "job_title": "Engineer", "hired_on": "2023-01-05",
                    }))
                    .await;
                assert_eq!(r.status_code(), 200, "{}", r.text());
                r.json::<Value>()["pid"].as_str().unwrap().to_string()
            }
        };
        let boss = hire(theirs.clone(), "B-1", format!("Zebedee Boss {tag}")).await;
        let report = hire(ours.clone(), "R-1", format!("Report {tag}")).await;
        for (person, org) in [(one, &ours), (both, &ours), (both, &theirs)] {
            sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
                "INSERT INTO organization_memberships (pid, person_ref, organization_ref, role, starts_on) \
                 VALUES ('{}', 'person:{person}', '{org}', 'member', '2023-01-05')",
                uuid::Uuid::new_v4()))).execute(workforce_planning_management::db::pool(&ctx)).await.unwrap();
        }
        // a line across two organizations: written directly, whatever the route allows
        sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
            "UPDATE workers SET manager_pid = '{boss}' WHERE pid = '{report}'"))).execute(workforce_planning_management::db::pool(&ctx)).await.unwrap();

        let search = |token: String, q: String| {
            let request = &request;
            async move {
                let r = request
                    .get("/api/directory")
                    .add_query_param("q", q)
                    .add_header("authorization", token)
                    .await;
                assert_eq!(r.status_code(), 200, "{}", r.text());
                r.json::<Vec<Value>>()
            }
        };

        // Someone in both organizations proves the line is there to be found.
        let seen = search(in_both.clone(), format!("zebedee report {tag}")).await;
        assert_eq!(seen.len(), 1, "{seen:?}");
        assert_eq!(seen[0]["manager_name"], format!("Zebedee Boss {tag}"));
        assert_eq!(search(in_both.clone(), tag.clone()).await.len(), 2);

        // Someone in one of them sees their own colleague, with no manager's name...
        let seen = search(in_one.clone(), tag.clone()).await;
        assert_eq!(seen.len(), 1, "the manager is not listed: {seen:?}");
        assert_eq!(seen[0]["display_name"], format!("Report {tag}"));
        assert_eq!(seen[0]["manager_name"], Value::Null);
        // ...and the manager's name is no way to find them.
        let seen = search(in_one.clone(), format!("zebedee {tag}")).await;
        assert!(seen.is_empty(), "{seen:?}");
    })
    .await;
}

/// WPM-T760: what a person may change about themselves beyond their details has a route of their own. Each works for the person under
/// the shipped policy; HR's route for the same thing stays refused to them; and a neighbour cannot reach another's row.
#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test --test enforcement -- --ignored`"]
#[allow(clippy::too_many_lines)] // one scenario read top to bottom
async fn a_person_keeps_their_own_skills_career_cover_groups_and_swaps() {
    let (keys, kid) = keys_and_kid();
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
    let (p1, p2, p3) = (
        uuid::Uuid::new_v4(),
        uuid::Uuid::new_v4(),
        uuid::Uuid::new_v4(),
    );
    let bearer = |t: String| format!("Bearer {t}");
    let me = bearer(sign_as(&kid, &p1.to_string(), &[]));
    let neighbour = bearer(sign_as(&kid, &p2.to_string(), &[]));
    let no_record = bearer(sign_as(&kid, &p3.to_string(), &[]));
    let svc = bearer(sign_as(&kid, "svc-user", &[("svc", &["true"])]));

    request::<App, _, _>(|request, ctx| async move {
        let org = format!("organization:{}", uuid::Uuid::new_v4());
        let tag = uuid::Uuid::new_v4().simple().to_string();
        let pool = workforce_planning_management::db::pool(&ctx);
        let get = |url: String, token: String| {
            let request = &request;
            async move { request.get(&url).add_header("authorization", token).await }
        };
        let post = |url: String, token: String, body: Value| {
            let request = &request;
            async move { request.post(&url).add_header("authorization", token).json(&body).await }
        };
        let put = |url: String, token: String, body: Value| {
            let request = &request;
            async move { request.put(&url).add_header("authorization", token).json(&body).await }
        };
        let delete = |url: String, token: String| {
            let request = &request;
            async move { request.delete(&url).add_header("authorization", token).await }
        };
        let ok = |r: axum_test::TestResponse, what: &str| {
            assert_eq!(r.status_code(), 200, "{what}: {}", r.text());
            r.json::<Value>()
        };
        let pid_of = |v: &Value| v["pid"].as_str().expect("a pid").to_string();

        let mut workers = Vec::new();
        for (person, number) in [(p1, "OWN-1"), (p2, "OWN-2")] {
            let made = ok(post("/api/workers".into(), svc.clone(), json!({
                "person_ref": format!("person:{person}"), "organization_ref": org,
                "worker_number": number, "display_name": format!("Test Worker {number}"),
                "employment_type": "permanent", "department": "engineering",
                "job_title": "Engineer", "hired_on": "2023-01-05",
            })).await, number);
            let pid = pid_of(&made);
            ok(post(format!("/api/workers/{pid}/status"), svc.clone(), json!({ "to": "active" })).await, "active");
            sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
                "INSERT INTO organization_memberships (pid, person_ref, organization_ref, role, starts_on) \
                 VALUES ('{}', 'person:{person}', '{org}', 'member', '2023-01-05')", uuid::Uuid::new_v4())))
                .execute(pool).await.unwrap();
            workers.push(pid);
        }
        let (w1, w2) = (workers[0].clone(), workers[1].clone());
        // Groups and rotas are made by someone who belongs to the organization, the service included.
        sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
            "INSERT INTO organization_memberships (pid, person_ref, organization_ref, role, starts_on) \
             VALUES ('{}', 'person:svc-user', '{org}', 'hr_admin', '2023-01-05')", uuid::Uuid::new_v4())))
            .execute(pool).await.unwrap();
        let skill = pid_of(&ok(post("/api/skills".into(), svc.clone(), json!({ "name": format!("OWN {tag}"), "category": "technical" })).await, "skill"));
        let role = pid_of(&ok(post("/api/role-profiles".into(), svc.clone(), json!({ "job_title": format!("OWN role {tag}") })).await, "role"));
        sqlx::query("UPDATE role_profiles SET framework_slug = 'uk-gdad-pcf' WHERE pid = $1")
            .bind(uuid::Uuid::parse_str(&role).unwrap()).execute(pool).await.unwrap();
        sqlx::query(r#"INSERT INTO skill_external_refs (pid, skill_pid, framework_slug, "ref", label) VALUES ($1, $2, 'uk-gdad-pcf', $3, 'OWN')"#)
            .bind(uuid::Uuid::new_v4()).bind(uuid::Uuid::parse_str(&skill).unwrap()).bind(format!("pcf:{tag}"))
            .execute(pool).await.unwrap();

        // ── HR's routes stay HR's, and the new ones need a person with a record ─────────────────────────
        let declared = json!({ "skill_pid": skill, "proficiency": 3 });
        let goal = json!({ "kind": "skill", "skill_pid": skill, "target_level": 4, "horizon": "within_1y" });
        let cover = json!({ "backup_pid": w2 });
        let award = json!({ "kind": "professional", "title": "Chartered Engineer" });
        // Whole paths, so the route-coverage check does not read a `{name}` here as a call to every route.
        for (own, body) in [
            ("/api/me/skill-history/past", json!({ "skill_pid": skill, "proficiency": 2, "started_on": "2020-01-01", "ended_on": "2020-12-31" })),
            ("/api/me/aspirations", goal.clone()),
            ("/api/me/backups", cover.clone()),
            ("/api/me/qualifications", award.clone()),
        ] {
            let hrs = own.replace("/api/me/", &format!("/api/workers/{w1}/"));
            assert_eq!(post(hrs, me.clone(), body.clone()).await.status_code(), 403, "HR's route for {own}");
            assert_eq!(post(own.to_string(), no_record.clone(), body.clone()).await.status_code(), 404, "{own} with no record");
            assert_eq!(request.post(own).json(&body).await.status_code(), 401, "{own} with no token");
        }
        assert_eq!(put(format!("/api/workers/{w1}/skills"), me.clone(), declared.clone()).await.status_code(), 403);
        assert_eq!(put("/api/me/skills".into(), no_record.clone(), declared.clone()).await.status_code(), 404);

        // ── Skills, current role, history ───────────────────────────────────────────────────────────────
        let mine = ok(put("/api/me/skills".into(), me.clone(), declared.clone()).await, "declare");
        assert_eq!(mine["worker_pid"], w1.as_str(), "the person is the token's");
        assert_eq!(mine["proficiency"], 3);
        let selected = json!({ "selections": [{ "ref": skill, "proficiency": 4 }] });
        assert_eq!(put("/api/me/framework-roles/uk-gdad-pcf/skills".into(), me.clone(), selected.clone()).await.status_code(), 422, "a role first");
        let chosen = ok(put("/api/me/framework-roles/uk-gdad-pcf".into(), me.clone(), json!({ "role_profile_pid": role })).await, "role");
        assert_eq!(chosen["role_label"], format!("OWN role {tag}"));
        assert_eq!(put("/api/me/framework-roles/no-such".into(), me.clone(), json!({ "role_profile_pid": role })).await.status_code(), 422);
        let saved = ok(put("/api/me/framework-roles/uk-gdad-pcf/skills".into(), me.clone(), selected).await, "role skills");
        assert_eq!(saved["declared"], 1);
        ok(post("/api/me/framework-roles/uk-gdad-pcf/past".into(), me.clone(),
            json!({ "role_profile_pid": role, "started_on": "2019-01-01", "ended_on": "2019-12-31" })).await, "past role");
        ok(post("/api/me/skill-history/past".into(), me.clone(),
            json!({ "skill_pid": skill, "proficiency": 2, "started_on": "2020-01-01", "ended_on": "2020-12-31" })).await, "past skill");
        delete("/api/me/framework-roles/uk-gdad-pcf".into(), me.clone()).await.assert_status_ok();
        let roles = ok(get(format!("/api/workers/{w1}/role-history"), me.clone()).await, "role history");
        let roles = roles.as_array().unwrap();
        assert_eq!(roles.len(), 2);
        assert!(roles.iter().all(|r| r["on_behalf"] == false && r["current"] == false), "{roles:?}");

        // ── Aspirations: private unless shared, and nobody else's to touch ──────────────────────────────
        let idea = pid_of(&ok(post("/api/me/aspirations".into(), me.clone(), goal).await, "aspiration"));
        assert_eq!(put(format!("/api/me/aspirations/{idea}"), neighbour.clone(), json!({ "visibility": "everyone" })).await.status_code(), 404);
        assert_eq!(delete(format!("/api/me/aspirations/{idea}"), neighbour.clone()).await.status_code(), 404);
        assert_eq!(put(format!("/api/aspirations/{idea}"), me.clone(), json!({ "status": "active" })).await.status_code(), 403, "HR's route");
        let shared = ok(put(format!("/api/me/aspirations/{idea}"), me.clone(), json!({ "visibility": "manager" })).await, "share");
        assert_eq!(shared["visibility"], "manager");
        delete(format!("/api/me/aspirations/{idea}"), me.clone()).await.assert_status_ok();

        // ── Backups ─────────────────────────────────────────────────────────────────────────────────────
        let backup = pid_of(&ok(post("/api/me/backups".into(), me.clone(), cover).await, "backup"));
        assert_eq!(put(format!("/api/me/backups/{backup}"), neighbour.clone(), json!({ "note": "x" })).await.status_code(), 404);
        assert_eq!(delete(format!("/api/me/backups/{backup}"), neighbour.clone()).await.status_code(), 404);
        let noted = ok(put(format!("/api/me/backups/{backup}"), me.clone(), json!({ "note": "knows the rota" })).await, "note");
        assert_eq!(noted["note"], "knows the rota");
        delete(format!("/api/me/backups/{backup}"), me.clone()).await.assert_status_ok();

        // ── Groups: a member, never a self-made lead; a lead HR named stays one ─────────────────────────
        let group = pid_of(&ok(post("/api/groups".into(), svc.clone(), json!({ "organization_ref": org, "name": format!("Guild {tag}"), "kind": "practice" })).await, "group"));
        assert_eq!(post(format!("/api/groups/{group}/members"), me.clone(), json!({ "worker_pid": w1, "role": "lead" })).await.status_code(), 403, "HR's route");
        let joined = ok(post(format!("/api/me/groups/{group}/membership"), me.clone(), json!({ "role": "lead" })).await, "join");
        assert_eq!(joined["role"], "member", "asking to lead is not a way to lead");
        ok(post(format!("/api/groups/{group}/members"), svc.clone(), json!({ "worker_pid": w1, "role": "lead" })).await, "HR names a lead");
        let again = ok(post(format!("/api/me/groups/{group}/membership"), me.clone(), json!({})).await, "join again");
        assert_eq!(again["role"], "lead");
        assert_eq!(delete(format!("/api/me/groups/{group}/membership"), neighbour.clone()).await.status_code(), 404, "not a member");
        delete(format!("/api/me/groups/{group}/membership"), me.clone()).await.assert_status_ok();

        // ── Qualifications: declared by the person, verified only by HR ─────────────────────────────────
        let held = pid_of(&ok(post("/api/me/qualifications".into(), me.clone(), award).await, "qualification"));
        let list = ok(get("/api/me/qualifications".into(), me.clone()).await, "my qualifications");
        assert_eq!(list["qualifications"][0]["status"], "declared");
        assert_eq!(ok(get("/api/me/qualifications".into(), neighbour.clone()).await, "theirs")["qualifications"], json!([]));
        assert_eq!(post(format!("/api/qualifications/{held}/verify"), me.clone(), json!({ "evidence_ref": "x" })).await.status_code(), 403);
        assert_eq!(delete(format!("/api/me/qualifications/{held}"), neighbour.clone()).await.status_code(), 404);
        ok(delete(format!("/api/me/qualifications/{held}"), me.clone()).await, "remove");

        // ── Rota swaps: each side answers for itself ────────────────────────────────────────────────────
        let today = workforce_planning_management::dates::today();
        let day = |n: i64| (today + workforce_planning_management::dates::days(n)).to_string();
        let rota = pid_of(&ok(post("/api/rotas".into(), svc.clone(), json!({
            "organization_ref": org, "name": format!("Own {tag}"), "period_days": 7,
            "starts_on": today.to_string(), "members": [w1, w2] })).await, "rota"));
        let ask = |from: i64, to: i64| json!({ "taker_pid": w2, "starts_on": day(from), "ends_on": day(to) });
        // The neighbour is not on call this week, and cannot ask in another's name.
        let posing = json!({ "requester_pid": w1, "taker_pid": w1, "starts_on": day(0), "ends_on": day(6) });
        assert_eq!(post(format!("/api/me/rotas/{rota}/swap-requests"), neighbour.clone(), posing).await.status_code(), 422);
        let first = pid_of(&ok(post(format!("/api/me/rotas/{rota}/swap-requests"), me.clone(), ask(0, 6)).await, "ask"));
        for answer in ["accept", "decline"] {
            assert_eq!(post(format!("/api/me/swap-requests/{first}/{answer}"), me.clone(), json!({})).await.status_code(), 404, "the asker cannot {answer}");
        }
        assert_eq!(post(format!("/api/me/swap-requests/{first}/cancel"), neighbour.clone(), json!({})).await.status_code(), 404, "the colleague cannot cancel");
        ok(post(format!("/api/me/swap-requests/{first}/decline"), neighbour.clone(), json!({})).await, "decline");
        let second = pid_of(&ok(post(format!("/api/me/rotas/{rota}/swap-requests"), me.clone(), ask(0, 6)).await, "ask again"));
        ok(post(format!("/api/me/swap-requests/{second}/cancel"), me.clone(), json!({})).await, "cancel");
        let third = pid_of(&ok(post(format!("/api/me/rotas/{rota}/swap-requests"), me.clone(), ask(0, 6)).await, "ask a third time"));
        let taken = ok(post(format!("/api/me/swap-requests/{third}/accept"), neighbour.clone(), json!({})).await, "accept");
        assert_eq!(taken["status"], "accepted");
    })
    .await;
}

/// Threat model T34 / WPM-R208: `POST /api/bridges/overlap` is restricted to HR; an ordinary
/// signed-in employee is refused with 403 while HR succeeds.
#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test --test enforcement -- --ignored`"]
async fn a_caller_who_is_not_hr_is_refused_on_the_bridge_overlap_check() {
    let (keys, kid) = keys_and_kid();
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
    let emp_person = uuid::Uuid::new_v4();
    let hr_person = uuid::Uuid::new_v4();
    let employee = format!("Bearer {}", sign_as(&kid, &emp_person.to_string(), &[]));
    let hr = format!(
        "Bearer {}",
        sign_as(&kid, &hr_person.to_string(), &[("hr", &["true"])])
    );
    let svc = format!(
        "Bearer {}",
        sign_as(&kid, "svc-user", &[("svc", &["true"])])
    );
    let org = format!("organization:{}", uuid::Uuid::new_v4());
    let person = format!("person:{}", uuid::Uuid::new_v4());

    request::<App, _, _>(|request, _ctx| async move {
        // Put both callers in the organization: employee as member (non-HR), hr as hr_admin.
        for (p, role) in [(emp_person, "member"), (hr_person, "hr_admin")] {
            let r = request
                .post("/api/organization-memberships")
                .add_header("authorization", svc.clone())
                .json(&json!({
                    "organization_ref": org,
                    "person_ref": format!("person:{p}"),
                    "role": role,
                    "starts_on": "2026-01-01",
                }))
                .await;
            assert_eq!(r.status_code(), 200, "{role}: {}", r.text());
        }

        let body = json!({ "organization_ref": org, "person_refs": [person] });
        let refused = request
            .post("/api/bridges/overlap")
            .add_header("authorization", employee)
            .json(&body)
            .await;
        assert_eq!(
            refused.status_code(),
            403,
            "non-HR must be refused: {}",
            refused.text()
        );

        let allowed = request
            .post("/api/bridges/overlap")
            .add_header("authorization", hr)
            .json(&body)
            .await;
        assert_eq!(
            allowed.status_code(),
            200,
            "HR must be allowed: {}",
            allowed.text()
        );
    })
    .await;
}
