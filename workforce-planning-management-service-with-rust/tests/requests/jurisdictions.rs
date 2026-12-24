//! Jurisdiction profiles (WPM-D144, WPM-T380): codes, append-only parameter rows, the worker's `work_jurisdiction`, and the
//! working-time view resolving each worker's limits from them. The codes are ISO 3166 user-assigned ones, so no country is named.

use serde_json::{Value, json};
use serial_test::serial;

use super::{activate, an_org, seed_worker, working_time_profile};
use sqlx::Row;

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
async fn a_profile_is_recorded_append_only_and_refuses_what_does_not_fit() {
    crate::requests::request_open(|request, ctx| async move {
        let org = an_org();
        let code = |code: &str, layer: &str, parent: Option<&str>| {
            json!({ "organization_ref": org, "code": code, "layer": layer, "parent_code": parent })
        };
        for body in [
            code("QZ", "supranational", None),
            code("XA", "national", Some("QZ")),
            code("XA-01", "subnational", Some("XA")),
        ] {
            request.post("/api/jurisdictions").json(&body).await.assert_status_ok();
        }
        for (body, why) in [
            (code("xa", "national", None), "lower case"),
            (code("XA-01", "national", None), "a subdivision is subnational"),
            (code("XB", "subnational", None), "a country is not subnational"),
            (code("XB", "regional", None), "no such layer"),
            (code("XB", "national", Some("XB")), "its own parent"),
            (code("QZ", "supranational", Some("XA-01")), "a bloc under a state"),
            (code("XA", "national", Some("XA")), "a cycle of one"),
            (json!({ "organization_ref": org, "code": "XC", "layer": "national", "name": "x".repeat(101) }), "a name over 100 characters"),
        ] {
            assert_eq!(request.post("/api/jurisdictions").json(&body).await.status_code(), 422, "{why}");
        }
        let row = |key: &str, value: Value, status: &str| {
            json!({ "organization_ref": org, "code": "XA", "key": key, "value": value,
                    "effective_from": "2026-01-01", "source": "synthetic", "status": status })
        };
        let added: Value = request
            .post("/api/jurisdiction-parameters")
            .json(&row("holidays.weekend_days", json!([6, 5]), "unverified"))
            .await
            .json();
        assert_eq!(added["value"], json!([5, 6]), "stored sorted");
        for (body, why) in [
            (row("no.such", json!(1), "example"), "not in the registry"),
            (row("overtime.bands", json!(["day:eight:15000"]), "example"), "a band that cannot be read (WPM-T823)"),
            (row("working_time.reference_weeks", json!(0), "example"), "out of range"),
            (row("working_time.reference_weeks", json!(17), "read"), "read without checked_on"),
            (row("working_time.reference_weeks", json!(17), "verified"), "no such status"),
            (json!({ "organization_ref": org, "code": "not a code", "key": "working_time.reference_weeks", "value": 17,
                     "effective_from": "2026-01-01", "source": "synthetic", "status": "example" }), "a code that is not a jurisdiction"),
        ] {
            assert_eq!(request.post("/api/jurisdiction-parameters").json(&body).await.status_code(), 422, "{why}");
        }
        let mut backwards = row("working_time.reference_weeks", json!(17), "example");
        backwards["effective_to"] = json!("2025-12-31");
        assert_eq!(request.post("/api/jurisdiction-parameters").json(&backwards).await.status_code(), 422);
        let mut unsourced = row("working_time.reference_weeks", json!(17), "example");
        unsourced["source"] = json!("  ");
        assert_eq!(request.post("/api/jurisdiction-parameters").json(&unsourced).await.status_code(), 422);
        let mut read = row("working_time.reference_weeks", json!(17), "read");
        read["checked_on"] = json!("2026-10-31");
        request.post("/api/jurisdiction-parameters").json(&read).await.assert_status_ok();

        let profile: Value = request.get(&format!("/api/jurisdiction-profiles?organization={org}")).await.json();
        assert_eq!(profile["jurisdictions"].as_array().unwrap().len(), 3);
        assert_eq!(profile["parameters"].as_array().unwrap().len(), 2);
        assert!(profile["registry"].as_array().unwrap().iter().any(|e| e["key"] == "working_time.reference_weeks"));
        assert_eq!(request.get("/api/jurisdiction-profiles?organization=nope").await.status_code(), 422);

        // Append-only: the database refuses to change or remove a row.
        let pid = added["pid"].as_str().unwrap();
        for sql in [
            format!("UPDATE jurisdiction_parameters SET source = 'x' WHERE pid = '{pid}'"),
            format!("DELETE FROM jurisdiction_parameters WHERE pid = '{pid}'"),
        ] {
            assert!(sqlx::raw_sql(sqlx::AssertSqlSafe(&*sql)).execute(workforce_planning_management::db::pool(&ctx)).await.is_err(), "{sql}");
        }
        // The audit names the code and the key, not the value.
        let audit = serde_json::to_string(&request.get(&format!("/api/audits/{pid}")).await.json::<Value>()).unwrap();
        assert!(audit.contains("jurisdiction_parameter_added") && audit.contains("holidays.weekend_days"), "{audit}");
        assert!(!audit.contains("[5,6]"), "{audit}");

        // Where the work is done: a code, or blank to clear.
        let worker = seed_worker!(&request, &org, "JU-1", None).await;
        let set = |value: &str| json!({ "work_jurisdiction": value });
        assert_eq!(request.put(&format!("/api/workers/{worker}")).json(&set("x-1")).await.status_code(), 422);
        let row: Value = request.put(&format!("/api/workers/{worker}")).json(&set("XA-01")).await.json();
        assert_eq!(row["work_jurisdiction"], "XA-01");
        let row: Value = request.put(&format!("/api/workers/{worker}")).json(&set(" ")).await.json();
        assert_eq!(row["work_jurisdiction"], Value::Null);
    })
    .await;
}

/// Two profiles of a different shape in one organization (D143's equity test), and a worker with none: the same recorded
/// minutes are over one worker's limit and not the other's, and the worker with no place of work is counted as not configured,
/// never flagged and never passed.
#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
async fn working_time_follows_each_workers_profile() {
    crate::requests::request_open(|request, _ctx| async move {
        let org = an_org();
        let (short, long, none) = (
            seed_worker!(&request, &org, "JU-S", None).await,
            seed_worker!(&request, &org, "JU-L", None).await,
            seed_worker!(&request, &org, "JU-N", None).await,
        );
        for who in [&short, &long, &none] {
            activate!(&request, who).await;
        }
        // A federal chain: the state's rest floor, the country's window, the bloc's lower ceiling.
        for body in [
            json!({ "organization_ref": org, "code": "QZ", "layer": "supranational" }),
            json!({ "organization_ref": org, "code": "XA", "layer": "national", "parent_code": "QZ" }),
            json!({ "organization_ref": org, "code": "XA-01", "layer": "subnational", "parent_code": "XA" }),
        ] {
            request.post("/api/jurisdictions").json(&body).await.assert_status_ok();
        }
        for (code, key, value) in [
            ("XA", "working_time.reference_weeks", 4),
            ("XA", "working_time.max_average_weekly_minutes", 2_880),
            ("QZ", "working_time.max_average_weekly_minutes", 2_400),
            ("XA-01", "working_time.min_daily_rest_minutes", 720),
        ] {
            request
                .post("/api/jurisdiction-parameters")
                .json(&json!({ "organization_ref": org, "code": code, "key": key, "value": value,
                               "effective_from": "2000-01-01", "source": "synthetic", "status": "example" }))
                .await
                .assert_status_ok();
        }
        request
            .put(&format!("/api/workers/{short}"))
            .json(&json!({ "work_jurisdiction": "XA-01" }))
            .await
            .assert_status_ok();
        working_time_profile(&request, &org, "XB", (17, 2_880, 660), &[&long]).await;

        // 10 000 minutes in the 28 days to 2026-07-10, for each of the three.
        for who in [&short, &long, &none] {
            let mut day = workforce_planning_management::dates::ymd(2026, 6, 20).unwrap();
            for _ in 0..10 {
                request
                    .post(&format!("/api/workers/{who}/time-entries"))
                    .json(&json!({ "worked_on": day, "minutes": 1000 }))
                    .await
                    .assert_status_ok();
                day += workforce_planning_management::dates::days(1);
            }
        }
        let signals: Value = request.get("/api/workforce/working-time?as_of=2026-07-10").await.json();
        let find = |who: &str| signals["flagged"].as_array().unwrap().iter().find(|f| f["worker_pid"] == who).cloned();
        let row = find(&short).expect("10 000 over 4 weeks is over 2 400 a week");
        assert_eq!(row["average_weekly"]["denominator_weeks"], 4);
        assert_eq!(row["limits"]["max_average_weekly_minutes"]["value"], 2_400);
        assert_eq!(row["limits"]["max_average_weekly_minutes"]["from"][0]["code"], "QZ", "the bloc's lower ceiling");
        assert_eq!(row["limits"]["reference_weeks"]["from"][0]["code"], "XA");
        assert_eq!(row["limits"]["min_daily_rest_minutes"]["value"], 720);
        assert!(find(&long).is_none(), "10 000 over 17 weeks is under 2 880 a week");
        assert!(find(&none).is_none(), "no limit configured is not a flag");
        assert!(signals["not_configured"]["average"].as_u64().unwrap() >= 1);
        assert!(signals["not_configured"]["no_work_jurisdiction"].as_u64().unwrap() >= 1);
        assert!(!signals.to_string().contains("over_48h"));
    })
    .await;
}

/// The holiday rules' weekend is the profile's `holidays.weekend_days` for the region (WPM-T379), else the pack's own example
/// weekend, and the answer says which. New Year's Day 2027 is a Friday: a working day under a Saturday and Sunday weekend, a
/// weekend day (moved to the Sunday) under a Friday and Saturday one.
#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
async fn holiday_substitutes_follow_the_profiles_weekend() {
    crate::requests::request_open(|request, _ctx| async move {
        let generate = |org: String, region: &'static str| {
            let request = &request;
            async move {
                request
                    .post("/api/holidays/generate")
                    .json(&json!({ "organization_ref": org, "region": region, "year": 2027 }))
                    .await
                    .json::<Value>()
            }
        };
        let new_year = |org: String| {
            let request = &request;
            async move {
                let list: Value = request
                    .get(&format!("/api/holidays?organization={org}&region=GB-ENG&year=2027"))
                    .await
                    .json();
                list["holidays"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|h| h["name"] == "New Year's Day")
                    .map(|h| h["observed_on"].as_str().unwrap().to_string())
                    .unwrap()
            }
        };
        let plain = an_org();
        let answer = generate(plain.clone(), "GB-ENG").await;
        assert_eq!(answer["weekend_days"], json!([6, 7]));
        assert_eq!(answer["weekend_from"]["state"], "pack_example");
        assert_eq!(new_year(plain).await, "2027-01-01");

        let configured = an_org();
        request
            .post("/api/jurisdiction-parameters")
            .json(&json!({ "organization_ref": configured, "code": "GB-ENG", "key": "holidays.weekend_days",
                           "value": [5, 6], "effective_from": "2000-01-01", "source": "synthetic", "status": "example" }))
            .await
            .assert_status_ok();
        let answer = generate(configured.clone(), "GB-ENG").await;
        assert_eq!(answer["weekend_days"], json!([5, 6]));
        assert_eq!(answer["weekend_from"]["state"], "resolved");
        assert_eq!(answer["weekend_from"]["from"][0]["code"], "GB-ENG");
        assert_eq!(new_year(configured).await, "2027-01-03");

        // The pack of another shape: its own Friday and Saturday weekend, and tabular Islamic days.
        let other = an_org();
        let answer = generate(other.clone(), "SA").await;
        assert_eq!(answer["weekend_days"], json!([5, 6]));
        assert_eq!(answer["verified"], false);
        let list: Value = request.get(&format!("/api/holidays?organization={other}&region=SA&year=2027")).await.json();
        assert!(list["holidays"].as_array().unwrap().iter().any(|h| h["name"] == "Eid al-Fitr"), "{list}");
    })
    .await;
}

/// The organization's home jurisdiction (WPM-D153): HR sets it to a code, clears it with `null` or blank, and is refused a
/// malformed code or a chain that cannot be built; the profile shows it and the audit names the code, no person.
#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
async fn the_home_jurisdiction_is_set_cleared_and_audited() {
    crate::requests::request_open(|request, ctx| async move {
        let org = an_org();
        let home = |value: Value| json!({ "organization_ref": org, "home_jurisdiction": value });
        let profile = || {
            let (request, org) = (&request, org.clone());
            async move {
                request
                    .get(&format!("/api/jurisdiction-profiles?organization={org}"))
                    .await
                    .json::<Value>()
            }
        };
        assert_eq!(
            profile().await["home_jurisdiction"],
            Value::Null,
            "unset is null, never a guess"
        );
        for (value, why) in [
            (json!("xa"), "lower case"),
            (json!("XA-"), "an empty subdivision"),
            (json!("XAAA"), "too long"),
        ] {
            assert_eq!(
                request
                    .put("/api/home-jurisdiction")
                    .json(&home(value))
                    .await
                    .status_code(),
                422,
                "{why}"
            );
        }
        let bad_org = json!({ "organization_ref": "nope", "home_jurisdiction": "XA" });
        assert_eq!(
            request
                .put("/api/home-jurisdiction")
                .json(&bad_org)
                .await
                .status_code(),
            422
        );
        let set: Value = request
            .put("/api/home-jurisdiction")
            .json(&home(json!("XA")))
            .await
            .json();
        assert_eq!(set["home_jurisdiction"], "XA");
        assert_eq!(profile().await["home_jurisdiction"], "XA");
        // A cycle recorded behind HR's back (the API refuses one) makes the chain unbuildable: the setter refuses it.
        sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
            "INSERT INTO jurisdictions (organization_ref, code, layer, parent_code) VALUES \
                 ('{org}', 'XB', 'national', 'QY'), ('{org}', 'QY', 'supranational', 'XB')"
        )))
        .execute(workforce_planning_management::db::pool(&ctx))
        .await
        .unwrap();
        assert_eq!(
            request
                .put("/api/home-jurisdiction")
                .json(&home(json!("XB")))
                .await
                .status_code(),
            422
        );
        assert_eq!(
            profile().await["home_jurisdiction"],
            "XA",
            "a refusal changes nothing"
        );
        for clear in [Value::Null, json!("  ")] {
            let cleared: Value = request
                .put("/api/home-jurisdiction")
                .json(&home(clear))
                .await
                .json();
            assert_eq!(cleared["home_jurisdiction"], Value::Null);
        }
        let audits = sqlx::query(sqlx::AssertSqlSafe(format!(
            "SELECT snapshot::text AS s FROM audit_logs WHERE action = 'home_jurisdiction_set' \
                     AND snapshot->>'organization_ref' = '{org}' ORDER BY id"
        )))
        .fetch_all(workforce_planning_management::db::pool(&ctx))
        .await
        .unwrap();
        let snapshots: Vec<Value> = audits
            .iter()
            .map(|row| serde_json::from_str(&row.try_get::<String, _>("s").unwrap()).unwrap())
            .collect();
        assert_eq!(snapshots.len(), 3, "set, cleared, cleared");
        assert_eq!(snapshots[0]["to"], "XA");
        assert_eq!(snapshots[1]["from"], "XA");
        assert_eq!(snapshots[1]["to"], Value::Null);
    })
    .await;
}
