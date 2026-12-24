//! The sign-in keys come from the address the authentication service publishes them at, and a key it rotates in is found without a
//! restart (WPM-R300, WPM-D239, WPM-T802). Its own process: the key set and the refetch gate are each set once.
//!
//! `#[ignore]`d: it needs PostgreSQL. `cargo test --test enforcement_key_rotation -- --ignored`.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use axa_test::prelude::*;
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use ed25519_dalek::SigningKey;
use rusty_paseto::core::{Footer, Key, Paseto, PasetoAsymmetricPrivateKey, Payload, Public, V4};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use workforce_planning_management::app::App;

/// Throwaway Ed25519 seeds — they mint test tokens only, never a secret.
const FIRST: [u8; 32] = [21; 32];
const SECOND: [u8; 32] = [22; 32];
const NEVER_PUBLISHED: [u8; 32] = [23; 32];

fn public(seed: [u8; 32]) -> ([u8; 32], String) {
    let public = SigningKey::from_bytes(&seed).verifying_key().to_bytes();
    (public, URL_SAFE_NO_PAD.encode(Sha256::digest(public)))
}

fn key_set(seeds: &[[u8; 32]]) -> Value {
    let keys: Vec<Value> = seeds
        .iter()
        .map(|seed| {
            let (public, kid) = public(*seed);
            json!({ "kty": "OKP", "crv": "Ed25519", "use": "sig", "kid": kid, "x": URL_SAFE_NO_PAD.encode(public) })
        })
        .collect();
    json!({ "keys": keys })
}

fn bearer(seed: [u8; 32]) -> String {
    let iat = jiff::Timestamp::now().as_second();
    let payload = json!({
        "sub": uuid::Uuid::new_v4(), "email": "person@example.com", "name": "Test Person",
        "iss": "authentication-service", "aud": "main-x-service", "exp": iat + 3_600, "iat": iat,
        "sid": "test-sid", "attrs": {},
    })
    .to_string();
    let key = Key::<64>::from(SigningKey::from_bytes(&seed).to_keypair_bytes());
    let private = PasetoAsymmetricPrivateKey::<V4, Public>::from(&key);
    let footer = format!(r#"{{"kid":"{}"}}"#, public(seed).1);
    let mut builder = Paseto::<V4, Public>::builder();
    builder.set_payload(Payload::from(payload.as_str()));
    builder.set_footer(Footer::from(footer.as_str()));
    format!("Bearer {}", builder.try_sign(&private).expect("sign"))
}

#[tokio::test]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test --test enforcement_key_rotation -- --ignored`"]
async fn a_rotated_key_is_found_once_and_an_empty_answer_changes_nothing() {
    let published = Arc::new(Mutex::new(key_set(&[FIRST])));
    let asked = Arc::new(AtomicUsize::new(0));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind");
    let address = listener.local_addr().expect("address");
    let (answer, count) = (published.clone(), asked.clone());
    let provider = axum::Router::new().route(
        "/keys",
        axum::routing::get(move || {
            count.fetch_add(1, Ordering::SeqCst);
            let keys = answer.lock().expect("keys").clone();
            async move { axum::Json(keys) }
        }),
    );
    tokio::spawn(async move { axum::serve(listener, provider).await.expect("serve") });
    unsafe {
        std::env::set_var("WORKFORCE_PLANNING_MANAGEMENT_REQUIRE_AUTH", "1");
        std::env::set_var(
            "WORKFORCE_PLANNING_MANAGEMENT_PASETO_KEYS_URL",
            format!("http://{address}/keys"),
        );
        std::env::remove_var("WORKFORCE_PLANNING_MANAGEMENT_PASETO_KEYS");
        std::env::remove_var("WORKFORCE_PLANNING_MANAGEMENT_ABAC_POLICY");
        std::env::remove_var("WORKFORCE_PLANNING_MANAGEMENT_ABAC_POLICY_FILE");
    }

    request::<App, _, _>(|request, _ctx| async move {
        let status = |seed: [u8; 32]| {
            let request = &request;
            async move {
                request
                    .get("/api/me/organizations")
                    .add_header("authorization", bearer(seed))
                    .await
                    .status_code()
                    .as_u16()
            }
        };
        // The start read the published keys: nothing else set any.
        assert_eq!(asked.load(Ordering::SeqCst), 1);
        assert_eq!(status(FIRST).await, 200);

        // The service rotates its key. The first token under the new one makes this service ask again, and is accepted.
        *published.lock().expect("keys") = key_set(&[SECOND]);
        assert_eq!(status(SECOND).await, 200);
        assert_eq!(asked.load(Ordering::SeqCst), 2);
        assert_eq!(
            status(FIRST).await,
            401,
            "a key that is no longer published"
        );

        // Tokens under unknown keys cannot make it ask again and again.
        for _ in 0_i32..3_i32 {
            assert_eq!(status(NEVER_PUBLISHED).await, 401);
        }
        assert_eq!(asked.load(Ordering::SeqCst), 2);

        // An empty key set is a fault at the other end, and signs nobody out.
        *published.lock().expect("keys") = key_set(&[]);
        workforce_planning_management::auth::refetch_keys().await;
        assert_eq!(asked.load(Ordering::SeqCst), 3);
        assert_eq!(status(SECOND).await, 200);
    })
    .await;
}
