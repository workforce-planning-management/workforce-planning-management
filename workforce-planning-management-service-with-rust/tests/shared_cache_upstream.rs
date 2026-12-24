//! Name lookups through the shared cache, against a stub sibling service over real HTTP (WPM-D78).
//!
//! Its own test binary: the upstream mode is read once per process. It needs no database.
//! Organization and course names may enter the cache every instance shares; a person's name must
//! not, and a sibling that is down is a plain miss.

use std::str::FromStr;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use axum::{Json, Router, extract::Path, routing::get};
use entity_ref::EntityRef;
use serde_json::json;
use workforce_planning_management::clients;
use workforce_planning_management::shared_cache::{self as cache, Namespace};

#[tokio::test]
async fn organization_names_are_shared_and_person_names_are_not() {
    let hits = Arc::new(AtomicUsize::new(0));
    let counter = hits.clone();
    let person_hits = Arc::new(AtomicUsize::new(0));
    let person_counter = person_hits.clone();
    let app = Router::new()
        .route(
            "/api/organizations/{id}",
            get(move |Path(_): Path<String>| {
                let counter = counter.clone();
                async move {
                    counter.fetch_add(1, Ordering::SeqCst);
                    Json(json!({ "name": "Acme Health" }))
                }
            }),
        )
        .route(
            "/api/persons/{id}",
            get(move |Path(_): Path<String>| {
                let counter = person_counter.clone();
                async move {
                    counter.fetch_add(1, Ordering::SeqCst);
                    Json(json!({ "name": "Ada Lovelace", "birth_date": "1990-05-04" }))
                }
            }),
        );
    // A worker service that answers its first request with an error whose body has a `title`, and then with the name.
    let refusals = Arc::new(AtomicUsize::new(0));
    let refused = refusals.clone();
    let app = app.route(
        "/api/workers/{id}",
        get(move |Path(_): Path<String>| {
            let refused = refused.clone();
            async move {
                if refused.fetch_add(1, Ordering::SeqCst) == 0 {
                    (
                        axum::http::StatusCode::NOT_FOUND,
                        Json(json!({ "title": "Not Found" })),
                    )
                } else {
                    (
                        axum::http::StatusCode::OK,
                        Json(json!({ "name": "Grace Hopper" })),
                    )
                }
            }
        }),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    unsafe {
        std::env::set_var("WORKFORCE_PLANNING_MANAGEMENT_UPSTREAM_MODE", "http");
        std::env::set_var(
            "WORKFORCE_PLANNING_MANAGEMENT_ORGANIZATION_SERVICE_URL",
            &base,
        );
        std::env::set_var("WORKFORCE_PLANNING_MANAGEMENT_PERSON_SERVICE_URL", &base);
        std::env::set_var("WORKFORCE_PLANNING_MANAGEMENT_WORKER_SERVICE_URL", &base);
        std::env::set_var(
            "WORKFORCE_PLANNING_MANAGEMENT_COURSE_SERVICE_URL",
            "http://127.0.0.1:1",
        );
    }
    let provider = cache::Cache::memory(1024 * 1024);
    cache::install(Arc::new(provider));

    // An organization: fetched once, and its name is now in the shared cache.
    let org = format!("organization:{}", uuid::Uuid::new_v4());
    let org_ref = EntityRef::from_str(&org).unwrap();
    assert_eq!(
        clients::display_name(&org_ref).await.as_deref(),
        Some("Acme Health")
    );
    assert_eq!(hits.load(Ordering::SeqCst), 1);
    assert_eq!(
        cache::get(Namespace::OrganizationName, &org)
            .await
            .as_deref(),
        Some("Acme Health"),
        "an organization's name is shared"
    );

    // An organization another instance already cached is answered without calling the sibling.
    let other = format!("organization:{}", uuid::Uuid::new_v4());
    cache::put(Namespace::OrganizationName, &other, "Cached Elsewhere").await;
    let before = hits.load(Ordering::SeqCst);
    assert_eq!(
        clients::display_name(&EntityRef::from_str(&other).unwrap())
            .await
            .as_deref(),
        Some("Cached Elsewhere")
    );
    assert_eq!(
        hits.load(Ordering::SeqCst),
        before,
        "no call to the sibling"
    );

    // A person: fetched, kept in this process, and found in no shared namespace.
    let person = format!("person:{}", uuid::Uuid::new_v4());
    assert_eq!(
        clients::display_name(&EntityRef::from_str(&person).unwrap())
            .await
            .as_deref(),
        Some("Ada Lovelace")
    );
    for namespace in Namespace::ALL {
        assert_eq!(cache::get(namespace, &person).await, None, "{namespace:?}");
    }

    // The same person's birth date is read from the person service, then answered from this process's own cache; it
    // never enters a shared namespace either.
    let person_ref = EntityRef::from_str(&person).unwrap();
    let born = jiff::civil::date(1990, 5, 4);
    let before = person_hits.load(Ordering::SeqCst);
    assert_eq!(clients::birth_date(&person_ref).await, Some(born));
    assert_eq!(
        person_hits.load(Ordering::SeqCst),
        before + 1,
        "fetched once"
    );
    assert_eq!(clients::birth_date(&person_ref).await, Some(born));
    assert_eq!(
        person_hits.load(Ordering::SeqCst),
        before + 1,
        "the second answer is from the process cache"
    );
    for namespace in Namespace::ALL {
        assert_eq!(cache::get(namespace, &person).await, None, "{namespace:?}");
    }

    // An error is not a name, and is not remembered: the next lookup asks again (WPM-T787).
    let worker = EntityRef::from_str(&format!("worker:{}", uuid::Uuid::new_v4())).unwrap();
    assert_eq!(clients::display_name(&worker).await, None);
    assert_eq!(
        clients::display_name(&worker).await.as_deref(),
        Some("Grace Hopper")
    );
    assert_eq!(refusals.load(Ordering::SeqCst), 2);

    // A sibling that is down is a plain miss, and nothing is cached for it.
    let course = format!("course:{}", uuid::Uuid::new_v4());
    assert_eq!(
        clients::display_name(&EntityRef::from_str(&course).unwrap()).await,
        None
    );
    assert_eq!(cache::get(Namespace::CourseName, &course).await, None);
}
