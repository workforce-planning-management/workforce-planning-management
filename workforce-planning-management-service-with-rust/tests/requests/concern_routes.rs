//! Where to raise a concern: directory of routes and floored quarterly counts (WPM-R298, WPM-D232, WPM-T658).

use serde_json::{Value, json};
use serial_test::serial;

use super::an_org;

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
async fn concern_routes_directory_and_floored_quarterly_counts() {
    crate::requests::request_open(|request, _ctx| async move {
        let org = an_org();

        // Refuses invalid confidentiality or non-positive reply window.
        assert_eq!(
            request
                .post("/api/concern-routes")
                .json(&json!({
                    "organization_ref": org,
                    "name": "Bad",
                    "purpose": "Test",
                    "confidentiality": "secret",
                    "received_by": "Guardian",
                    "expected_reply_business_days": 0,
                    "contact_channel": "https://speakup.example/bad",
                }))
                .await
                .status_code(),
            422
        );

        let route_a: Value = request
            .post("/api/concern-routes")
            .json(&json!({
                "organization_ref": org,
                "name": "Freedom to Speak Up Guardian",
                "purpose": "Independent confidential route for workplace or safety concerns",
                "confidentiality": "confidential",
                "received_by": "Freedom to Speak Up Guardian",
                "expected_reply_business_days": 5,
                "contact_channel": "https://speakup.example/guardian",
            }))
            .await
            .json();
        let pid_a = route_a["pid"].as_str().unwrap().to_string();

        let route_b: Value = request
            .post("/api/concern-routes")
            .json(&json!({
                "organization_ref": org,
                "name": "External Whistleblowing Line",
                "purpose": "Anonymous external route",
                "confidentiality": "anonymous",
                "received_by": "Independent Ethics Service",
                "expected_reply_business_days": 3,
                "contact_channel": "https://speakup.example/external",
            }))
            .await
            .json();
        let pid_b = route_b["pid"].as_str().unwrap().to_string();

        // Unentered quarter reports status: "unknown" (never zero).
        let unentered: Value = request
            .get(&format!(
                "/api/concern-routes?organization={org}&quarter=2026-Q4"
            ))
            .await
            .json();
        assert_eq!(unentered["holds_concerns"], false);
        assert_eq!(unentered["routes"].as_array().unwrap().len(), 2);
        assert!(
            unentered["routes"]
                .as_array()
                .unwrap()
                .iter()
                .all(|r| r["quarterly_counts"] == json!({ "status": "unknown" }))
        );

        // Route A enters 4 received (< floor 10): withheld.
        let small: Value = request
            .put(&format!(
                "/api/concern-routes/{pid_a}/quarterly-counts/2026-Q4"
            ))
            .json(&json!({ "received": 4, "answered_in_time": 4, "led_to_change": 2 }))
            .await
            .json();
        assert_eq!(
            small["published"],
            json!({ "status": "withheld", "floor": 10 })
        );

        // Route B enters 14 received, 12 answered_in_time, 3 led_to_change: 14 is shown; 3 is a small group and so are the 2 not
        // answered in time, so both counts are withheld as null (WPM-T875).
        let shown: Value = request
            .put(&format!(
                "/api/concern-routes/{pid_b}/quarterly-counts/2026-Q4"
            ))
            .json(&json!({ "received": 14, "answered_in_time": 12, "led_to_change": 3 }))
            .await
            .json();
        assert_eq!(
            shown["published"],
            json!({
                "status": "shown",
                "received": 14,
                "answered_in_time": null,
                "led_to_change": null,
            })
        );

        // Invalid counts (answered > received) refused with 422.
        assert_eq!(
            request
                .put(&format!(
                    "/api/concern-routes/{pid_b}/quarterly-counts/2026-Q4"
                ))
                .json(&json!({ "received": 2, "answered_in_time": 5, "led_to_change": 0 }))
                .await
                .status_code(),
            422
        );

        // Listing with ?quarter=2026-Q4 reflects both withheld and shown counts.
        let listed: Value = request
            .get(&format!(
                "/api/concern-routes?organization={org}&quarter=2026-Q4"
            ))
            .await
            .json();
        let routes = listed["routes"].as_array().unwrap();
        let a = routes.iter().find(|r| r["pid"] == pid_a).unwrap();
        let b = routes.iter().find(|r| r["pid"] == pid_b).unwrap();
        assert_eq!(a["quarterly_counts"]["status"], "withheld");
        assert_eq!(b["quarterly_counts"]["status"], "shown");
        assert_eq!(b["quarterly_counts"]["received"], 14);
        assert_eq!(b["quarterly_counts"]["led_to_change"], Value::Null);
    })
    .await;
}
