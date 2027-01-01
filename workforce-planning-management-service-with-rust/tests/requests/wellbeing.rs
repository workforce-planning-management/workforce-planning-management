//! The wellbeing round-trip (WPM-R25): entitlement rules → cohort
//! prompts (department + age band) → acknowledgements → the one
//! multi-dose reminder → aggregate-only uptake.

use serde_json::{Value, json};
use serial_test::serial;

use super::{activate, an_org, seed_worker};

/// More answers to a rule, so that enough people have answered for its counts to be shown (WPM-D313).
async fn also_answered(ctx: &axa::AppContext, rule: &str, response: &str, people: usize) {
    for _ in 0..people {
        sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
            "INSERT INTO entitlement_acknowledgements (pid, entitlement_pid, worker_pid, response, responded_on) \
             VALUES (gen_random_uuid(), '{rule}', gen_random_uuid(), '{response}', '2026-12-01')"
        )))
        .execute(workforce_planning_management::db::pool(ctx))
        .await
        .unwrap();
    }
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
#[allow(clippy::too_many_lines)] // one seeded cohort, the whole wellbeing surface
async fn wellbeing_round_trip() {
    crate::requests::request_open(|request, ctx| async move {
        let org = an_org();
        let engineer = seed_worker!(&request, &org, "W-1", None).await;
        activate!(&request, &engineer).await;
        let second = seed_worker!(&request, &org, "W-2", None).await;
        activate!(&request, &second).await;
        // Move the second worker out of the engineering cohort.
        request
            .put(&format!("/api/workers/{second}"))
            .json(&json!({ "department": "finance" }))
            .await
            .assert_status_ok();

        // ── Validation: bad age band, bad doses.
        assert_eq!(
            request
                .post("/api/wellbeing-entitlements")
                .json(&json!({ "name": "Bad", "description": "x", "min_age": 79, "max_age": 50 }))
                .await
                .status_code(),
            422,
            "inverted age band refused"
        );
        assert_eq!(
            request
                .post("/api/wellbeing-entitlements")
                .json(&json!({ "name": "Bad", "description": "x", "doses": 0 }))
                .await
                .status_code(),
            422,
            "zero doses refused"
        );
        for bad in ["www.nhs.uk/flu", "http://www.nhs.uk/flu", "javascript:alert(1)"] {
            assert_eq!(
                request
                    .post("/api/wellbeing-entitlements")
                    .json(&json!({ "name": "Bad", "description": "x", "info_url": bad }))
                    .await
                    .status_code(),
                422,
                "{bad} is not a page to link to"
            );
        }
        assert_eq!(
            request
                .post("/api/wellbeing-entitlements")
                .json(&json!({ "name": "Bad", "description": "x", "active_from": "2026-09-01", "active_until": "2026-06-01" }))
                .await
                .status_code(),
            422,
            "a window that ends before it starts refused"
        );

        // ── A department-scoped, two-dose rule (flu-style for frontline).
        let flu: Value = request
            .post("/api/wellbeing-entitlements")
            .json(&json!({
                "name": "Seasonal flu vaccination",
                "description": "Free NHS flu jab for frontline staff.",
                "info_url": "https://www.nhs.uk/vaccinations/flu-vaccine/",
                "departments": ["engineering"],
                "doses": 2,
            }))
            .await
            .json();
        let flu_pid = flu["pid"].as_str().unwrap().to_string();
        // ── An age-banded rule (shingles-style, 65+).
        let shingles: Value = request
            .post("/api/wellbeing-entitlements")
            .json(&json!({
                "name": "Shingles vaccination",
                "description": "Free NHS shingles vaccine from age 65.",
                "min_age": 65,
            }))
            .await
            .json();
        let shingles_pid = shingles["pid"].as_str().unwrap().to_string();

        // ── Prompts: the engineer sees flu (department match) but not
        // shingles — their birth date is unknown, and unknown age fails
        // an age-banded rule (WPM-D17 honesty).
        let prompts: Value = request
            .get(&format!("/api/workers/{engineer}/wellbeing-prompts"))
            .await
            .json();
        assert_eq!(prompts["age_known"], false);
        let names: Vec<&str> = prompts["prompts"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|p| p["name"].as_str())
            .collect();
        assert!(names.contains(&"Seasonal flu vaccination"));
        assert!(
            !names.contains(&"Shingles vaccination"),
            "unknown age is not a match"
        );
        // The finance worker is outside the flu cohort.
        let other: Value = request
            .get(&format!("/api/workers/{second}/wellbeing-prompts"))
            .await
            .json();
        assert!(other["prompts"].as_array().unwrap().is_empty());

        // ── Priming the birth date (the upstream person seam) makes the
        // age-banded rule match.
        let worker_row: Value = request
            .get(&format!("/api/workers/{engineer}"))
            .await
            .json();
        let person_urn = worker_row["person_ref"].as_str().unwrap();
        workforce_planning_management::clients::prime_birth_date(
            person_urn,
            workforce_planning_management::dates::ymd(1958, 3, 14).unwrap(),
        );
        let prompts: Value = request
            .get(&format!("/api/workers/{engineer}/wellbeing-prompts"))
            .await
            .json();
        assert_eq!(prompts["age_known"], true);
        let names: Vec<&str> = prompts["prompts"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|p| p["name"].as_str())
            .collect();
        assert!(
            names.contains(&"Shingles vaccination"),
            "68-year-old matches 65+"
        );

        // ── Acknowledgements: an unknown response token is refused.
        assert_eq!(
            request
                .post(&format!(
                    "/api/workers/{engineer}/wellbeing-acknowledgements"
                ))
                .json(&json!({ "entitlement_pid": flu_pid, "response": "maybe" }))
                .await
                .status_code(),
            422,
            "response is a closed vocabulary"
        );
        // Declining shingles removes it and never re-prompts.
        request
            .post(&format!(
                "/api/workers/{engineer}/wellbeing-acknowledgements"
            ))
            .json(&json!({ "entitlement_pid": shingles_pid, "response": "declined" }))
            .await
            .assert_status_ok();
        // Booking the two-dose flu course earns exactly one reminder.
        request
            .post(&format!(
                "/api/workers/{engineer}/wellbeing-acknowledgements"
            ))
            .json(&json!({ "entitlement_pid": flu_pid, "response": "booked" }))
            .await
            .assert_status_ok();
        let prompts: Value = request
            .get(&format!("/api/workers/{engineer}/wellbeing-prompts"))
            .await
            .json();
        let items = prompts["prompts"].as_array().unwrap();
        assert_eq!(
            items.len(),
            1,
            "declined is gone; flu comes back once as a reminder"
        );
        assert_eq!(items[0]["kind"], "reminder");
        assert_eq!(items[0]["name"], "Seasonal flu vaccination");
        // Reading changes nothing (WPM-T247): a second fetch shows the same reminder.
        let again: Value = request
            .get(&format!("/api/workers/{engineer}/wellbeing-prompts"))
            .await
            .json();
        assert_eq!(
            again["prompts"], prompts["prompts"],
            "a GET does not use up the reminder"
        );
        // Answering it uses it up: the next fetch is quiet.
        request
            .post(&format!(
                "/api/workers/{engineer}/wellbeing-acknowledgements"
            ))
            .json(&json!({ "entitlement_pid": flu_pid, "response": "booked" }))
            .await
            .assert_status_ok();
        let prompts: Value = request
            .get(&format!("/api/workers/{engineer}/wellbeing-prompts"))
            .await
            .json();
        assert!(
            prompts["prompts"].as_array().unwrap().is_empty(),
            "one reminder only"
        );

        // ── Uptake: aggregate counts only — no individual appears.
        also_answered(&ctx, &flu_pid, "booked", 4).await;
        also_answered(&ctx, &shingles_pid, "declined", 4).await;
        let uptake: Value = request.get("/api/wellbeing/uptake").await.json();
        let rows = uptake["entitlements"].as_array().unwrap();
        let flu_row = rows
            .iter()
            .find(|r| r["name"] == "Seasonal flu vaccination")
            .unwrap();
        assert_eq!(flu_row["by_response"]["booked"], 5);
        assert_eq!(flu_row["uptake_rate"]["numerator"], 5);
        assert_eq!(flu_row["uptake_rate"]["denominator"], 5);
        let shingles_row = rows
            .iter()
            .find(|r| r["name"] == "Shingles vaccination")
            .unwrap();
        assert_eq!(shingles_row["by_response"]["declined"], 5);
        assert_eq!(shingles_row["uptake_rate"]["value"], 0.0);
        let raw = serde_json::to_string(&uptake).unwrap();
        assert!(
            !raw.contains(&engineer),
            "no worker pid in the aggregate view"
        );
        assert!(
            !raw.contains(person_urn),
            "no person URN in the aggregate view"
        );

        // ── The acknowledgement is audited (who said what, never a
        // clinical fact).
        let _ = &ctx; // ctx unused beyond the harness contract
        let audits: Value = request.get("/api/audits/recent").await.json();
        let audit_raw = serde_json::to_string(&audits).unwrap();
        assert!(audit_raw.contains("entitlement_acknowledgement"));

        // ── Soft-closing a rule stops prompting the still-unacknowledged.
        request
            .delete(&format!("/api/wellbeing-entitlements/{shingles_pid}"))
            .await
            .assert_status_ok();
        let listed: Value = request.get("/api/wellbeing-entitlements").await.json();
        assert_eq!(
            listed.as_array().unwrap().len(),
            1,
            "closed rule not listed"
        );
    })
    .await;
}

/// Benefits awareness (WPM-R26): a `benefit`-kind rule signposts a
/// linked plan, goes quiet on enrolment (derived, WPM-D18), the kind
/// gate holds, and `?kind=` filters.
#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
async fn benefits_awareness_round_trip() {
    crate::requests::request_open(|request, ctx| async move {
        let org = an_org();
        let worker = seed_worker!(&request, &org, "B-1", None).await;
        activate!(&request, &worker).await;

        // A real benefit plan to signpost.
        let plan: Value = request
            .post("/api/benefit-plans")
            .json(&json!({
                "name": "Cycle to work", "kind": "wellness", "provider": "CycleCo",
                "worker_cost_minor": 0, "employer_cost_minor": 500,
                "currency": "GBP",
            }))
            .await
            .json();
        let plan_pid = plan["pid"].as_str().unwrap().to_string();

        // The kind gate: linking a plan from a health rule is refused,
        // as is an unknown kind or a dead plan.
        assert_eq!(
            request
                .post("/api/wellbeing-entitlements")
                .json(
                    &json!({ "name": "Bad", "description": "x", "kind": "health",
                               "benefit_plan_pid": plan_pid })
                )
                .await
                .status_code(),
            422,
            "benefit_plan_pid requires kind benefit"
        );
        assert_eq!(
            request
                .post("/api/wellbeing-entitlements")
                .json(&json!({ "name": "Bad", "description": "x", "kind": "voucher" }))
                .await
                .status_code(),
            422,
            "kind is a closed vocabulary"
        );
        assert_eq!(
            request
                .post("/api/wellbeing-entitlements")
                .json(
                    &json!({ "name": "Bad", "description": "x", "kind": "benefit",
                               "benefit_plan_pid": uuid::Uuid::new_v4() })
                )
                .await
                .status_code(),
            404,
            "a linked plan must exist"
        );

        // A plan-linked benefit rule, open to everyone.
        let rule: Value = request
            .post("/api/wellbeing-entitlements")
            .json(&json!({
                "name": "Cycle-to-work scheme",
                "description": "Save on a bike through salary sacrifice.",
                "kind": "benefit",
                "benefit_plan_pid": plan_pid,
            }))
            .await
            .json();
        let rule_pid = rule["pid"].as_str().unwrap().to_string();

        // The prompt carries the kind and the plan reference.
        let prompts: Value = request
            .get(&format!("/api/workers/{worker}/wellbeing-prompts"))
            .await
            .json();
        let items = prompts["prompts"].as_array().unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0]["entitlement_kind"], "benefit");
        assert_eq!(items[0]["benefit_plan_pid"], plan_pid.as_str());

        // Enrolling in the plan silences the prompt — derived, with no
        // acknowledgement ever written (WPM-D18).
        request
            .post(&format!("/api/workers/{worker}/benefit-enrollments"))
            .json(&json!({ "plan_pid": plan_pid, "starts_on": "2026-07-01" }))
            .await
            .assert_status_ok();
        let prompts: Value = request
            .get(&format!("/api/workers/{worker}/wellbeing-prompts"))
            .await
            .json();
        assert!(
            prompts["prompts"].as_array().unwrap().is_empty(),
            "enrolment quietens the plan-linked prompt"
        );

        // `?kind=` filters; the uptake row carries the kind.
        let benefit_rules: Value = request
            .get("/api/wellbeing-entitlements?kind=benefit")
            .await
            .json();
        assert_eq!(benefit_rules.as_array().unwrap().len(), 1);
        let health_rules: Value = request
            .get("/api/wellbeing-entitlements?kind=health")
            .await
            .json();
        assert!(health_rules.as_array().unwrap().is_empty());
        assert_eq!(
            request
                .get("/api/wellbeing-entitlements?kind=voucher")
                .await
                .status_code(),
            422
        );
        let uptake: Value = request.get("/api/wellbeing/uptake").await.json();
        let row = uptake["entitlements"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["entitlement_pid"] == rule_pid.as_str())
            .expect("uptake row");
        assert_eq!(row["kind"], "benefit");
        assert_eq!(row["uptake_rate"]["denominator"], 0);
        assert!(
            row["uptake_rate"]["value"].is_null(),
            "no acknowledgements ⇒ null, not 0"
        );
        assert_eq!(
            row["enrolment_conversion"]["denominator"], 0,
            "plan-linked rule carries conversion terms"
        );
        assert!(
            row["enrolment_conversion"]["value"].is_null(),
            "null, not 0"
        );

        // ── Enrolment conversion: of the acknowledgers, how many are
        // now live-enrolled in the linked plan. The enrolled worker
        // acknowledges `done`; a second worker dismisses and does
        // not enrol ⇒ 1/2. A health rule carries no conversion.
        let second = seed_worker!(&request, &org, "B-2", None).await;
        activate!(&request, &second).await;
        request
            .post(&format!("/api/workers/{worker}/wellbeing-acknowledgements"))
            .json(&json!({ "entitlement_pid": rule_pid, "response": "done" }))
            .await
            .assert_status_ok();
        request
            .post(&format!("/api/workers/{second}/wellbeing-acknowledgements"))
            .json(&json!({ "entitlement_pid": rule_pid, "response": "dismissed" }))
            .await
            .assert_status_ok();
        let health: Value = request
            .post("/api/wellbeing-entitlements")
            .json(&json!({ "name": "Flu", "description": "x" }))
            .await
            .json();
        also_answered(&ctx, &rule_pid, "dismissed", 3).await;
        let uptake: Value = request.get("/api/wellbeing/uptake").await.json();
        let rows = uptake["entitlements"].as_array().unwrap();
        let row = rows
            .iter()
            .find(|r| r["entitlement_pid"] == rule_pid.as_str())
            .expect("uptake row");
        assert_eq!(row["enrolment_conversion"]["numerator"], 1);
        assert_eq!(row["enrolment_conversion"]["denominator"], 5);
        assert_eq!(row["enrolment_conversion"]["value"], 0.2);
        let health_row = rows
            .iter()
            .find(|r| r["entitlement_pid"] == health["pid"])
            .expect("health row");
        assert!(
            health_row["enrolment_conversion"].is_null(),
            "no linked plan ⇒ no conversion"
        );
        let raw = serde_json::to_string(&uptake).unwrap();
        assert!(
            !raw.contains(&second),
            "still no worker pid in the aggregate view"
        );
    })
    .await;
}

/// The anonymous pulse (WPM-R28): submission is validated and
/// window-gated, the stored/served data carries no author (WPM-D20),
/// and the k = 5 floor suppresses small cells — count withheld.
#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
async fn pulse_round_trip() {
    crate::requests::request_open(|request, _ctx| async move {
        let org = an_org();
        // Five engineering workers (the k floor) + one in finance.
        let mut engineers = Vec::new();
        for n in 0..5 {
            let pid = seed_worker!(&request, &org, &format!("P-{n}"), None).await;
            activate!(&request, &pid).await;
            engineers.push(pid);
        }
        let accountant = seed_worker!(&request, &org, "P-9", None).await;
        activate!(&request, &accountant).await;
        request
            .put(&format!("/api/workers/{accountant}"))
            .json(&json!({ "department": "finance" }))
            .await
            .assert_status_ok();

        // A closed survey refuses submissions; an open one accepts.
        let closed: Value = request
            .post("/api/pulse-surveys")
            .json(&json!({ "name": "Last quarter", "question": "How was Q2?",
                           "active_until": "2026-06-30" }))
            .await
            .json();
        let backwards = request
            .post("/api/pulse-surveys")
            .json(&json!({ "name": "Backwards", "question": "How?", "active_from": "2026-09-01", "active_until": "2026-06-01" }))
            .await;
        assert_eq!(backwards.status_code(), 422, "{}", backwards.text());
        let open: Value = request
            .post("/api/pulse-surveys")
            .json(&json!({ "name": "July pulse", "question": "How are you doing this week?" }))
            .await
            .json();
        let closed_pid = closed["pid"].as_str().unwrap().to_string();
        let open_pid = open["pid"].as_str().unwrap().to_string();
        let listed: Value = request.get("/api/pulse-surveys").await.json();
        let open_states: Vec<bool> = listed
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|s| s["open"].as_bool())
            .collect();
        assert!(open_states.contains(&true) && open_states.contains(&false));
        assert_eq!(
            request
                .post(&format!("/api/pulse-surveys/{closed_pid}/responses"))
                .json(&json!({ "worker_pid": engineers[0], "score": 3 }))
                .await
                .status_code(),
            422,
            "a closed survey refuses"
        );
        assert_eq!(
            request
                .post(&format!("/api/pulse-surveys/{open_pid}/responses"))
                .json(&json!({ "worker_pid": engineers[0], "score": 6 }))
                .await
                .status_code(),
            422,
            "score is 1-5"
        );

        // Four engineering responses: overall AND the cell stay
        // suppressed — count withheld, not shown as a small number.
        for (worker, score) in engineers.iter().take(4).zip([2, 3, 4, 5]) {
            let response: Value = request
                .post(&format!("/api/pulse-surveys/{open_pid}/responses"))
                .json(&json!({ "worker_pid": worker, "score": score }))
                .await
                .json();
            assert_eq!(response, json!({ "submitted": true }), "no handle returned");
        }
        let results: Value = request
            .get(&format!("/api/pulse-surveys/{open_pid}/results"))
            .await
            .json();
        assert_eq!(results["overall"]["suppressed"], true);
        assert!(
            results["overall"]["count"].is_null(),
            "count withheld below the floor"
        );
        assert_eq!(results["departments"][0]["suppressed"], true);

        // The fifth engineer reaches the floor; finance (1 response)
        // stays suppressed while engineering discloses.
        request
            .post(&format!("/api/pulse-surveys/{open_pid}/responses"))
            .json(&json!({ "worker_pid": engineers[4], "score": 1 }))
            .await
            .assert_status_ok();
        request
            .post(&format!("/api/pulse-surveys/{open_pid}/responses"))
            .json(&json!({ "worker_pid": accountant, "score": 5 }))
            .await
            .assert_status_ok();
        let results: Value = request
            .get(&format!("/api/pulse-surveys/{open_pid}/results"))
            .await
            .json();
        let departments = results["departments"].as_array().unwrap();
        let engineering = departments
            .iter()
            .find(|d| d["department"] == "engineering")
            .unwrap();
        // Finance (1) is hidden, and the total is shown, so engineering would let finance be worked out by
        // subtraction: complementary suppression hides it as well (WPM-D35).
        assert_eq!(engineering["suppressed"], true);
        assert!(engineering["count"].is_null(), "the complementary cell withholds its count");
        assert!(engineering["mean"].is_null());
        let finance = departments
            .iter()
            .find(|d| d["department"] == "finance")
            .unwrap();
        assert_eq!(finance["suppressed"], true);
        assert!(finance["count"].is_null(), "small cell withholds its count");
        // 6 total responses ≥ k ⇒ the overall block discloses.
        assert_eq!(results["overall"]["suppressed"], false);
        assert_eq!(results["overall"]["count"], 6);

        // WPM-T722: the read of every survey's results gives each survey exactly what its own read gives, floored
        // survey by survey, and a survey with no response is there and suppressed, not left out.
        let all: Value = request.get("/api/pulse-surveys/results").await.json();
        let without_time = |mut v: Value| {
            v.as_object_mut().unwrap().remove("as_of");
            v
        };
        let entry = |pid: &str| {
            all.as_array()
                .unwrap()
                .iter()
                .find(|r| r["survey"]["pid"] == pid)
                .unwrap_or_else(|| panic!("{pid} not in {all}"))
                .clone()
        };
        assert_eq!(without_time(entry(&open_pid)), without_time(results.clone()));
        let closed_results = entry(&closed_pid);
        assert_eq!(closed_results["overall"], json!({ "suppressed": true }));
        assert_eq!(closed_results["departments"], json!([]));
        let listed: Value = request.get("/api/pulse-surveys").await.json();
        assert_eq!(all.as_array().unwrap().len(), listed.as_array().unwrap().len(), "one entry per survey listed");

        // No author anywhere: neither the results nor the audit trail
        // links a response to a worker.
        let raw = serde_json::to_string(&results).unwrap();
        let raw_all = serde_json::to_string(&all).unwrap();
        for worker in engineers.iter().chain([&accountant]) {
            assert!(!raw_all.contains(worker.as_str()), "no worker pid in the results of all");
        }
        for worker in engineers.iter().chain([&accountant]) {
            assert!(!raw.contains(worker.as_str()), "no worker pid in results");
        }
        let audits: Value = request.get("/api/audits/recent").await.json();
        let submissions: Vec<&Value> = audits
            .as_array()
            .unwrap()
            .iter()
            .filter(|a| a["entity"] == "pulse_response")
            .collect();
        assert!(!submissions.is_empty(), "submissions leave an audit trail");
        for entry in submissions {
            assert!(
                entry["actor"].is_null(),
                "a pulse submission's audit row is actor-less (WPM-D20)"
            );
        }
    })
    .await;
}

/// Future and ended benefit enrolments do not silence prompts or inflate uptake conversion
/// (WPM-R26, WPM-D18, WPM-T735).
#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
async fn future_and_ended_benefit_enrollments_do_not_silence_prompts_or_count_as_converted() {
    crate::requests::request_open(|request, ctx| async move {
        let org = an_org();
        let worker = seed_worker!(&request, &org, "WB-735", None).await;
        activate!(&request, &worker).await;

        let today = workforce_planning_management::dates::today();
        let yesterday = (today - workforce_planning_management::dates::days(1)).to_string();
        let tomorrow = (today + workforce_planning_management::dates::days(1)).to_string();
        let today_str = today.to_string();

        let make_plan = |name: &str| {
            let request = &request;
            let name = name.to_string();
            async move {
                let p: Value = request
                    .post("/api/benefit-plans")
                    .json(&json!({
                        "name": name, "kind": "wellness", "provider": "Co",
                        "worker_cost_minor": 0, "employer_cost_minor": 500, "currency": "GBP",
                    }))
                    .await
                    .json();
                p["pid"].as_str().unwrap().to_string()
            }
        };
        let make_rule = |name: &str, plan_pid: &str| {
            let request = &request;
            let name = name.to_string();
            let plan_pid = plan_pid.to_string();
            async move {
                let r: Value = request
                    .post("/api/wellbeing-entitlements")
                    .json(&json!({
                        "name": name, "description": "Signpost", "kind": "benefit",
                        "benefit_plan_pid": plan_pid,
                    }))
                    .await
                    .json();
                r["pid"].as_str().unwrap().to_string()
            }
        };

        let ended_plan = make_plan("Ended Plan").await;
        let ended_rule = make_rule("Ended Benefit Rule", &ended_plan).await;
        let future_plan = make_plan("Future Plan").await;
        let future_rule = make_rule("Future Benefit Rule", &future_plan).await;
        let today_plan = make_plan("Today Plan").await;
        let today_rule = make_rule("Today Benefit Rule", &today_plan).await;

        // Ended yesterday, future starting tomorrow, and one starting today (live today).
        request
            .post(&format!("/api/workers/{worker}/benefit-enrollments"))
            .json(
                &json!({ "plan_pid": ended_plan, "starts_on": "2020-01-01", "ends_on": yesterday }),
            )
            .await
            .assert_status_ok();
        request
            .post(&format!("/api/workers/{worker}/benefit-enrollments"))
            .json(&json!({ "plan_pid": future_plan, "starts_on": tomorrow }))
            .await
            .assert_status_ok();
        request
            .post(&format!("/api/workers/{worker}/benefit-enrollments"))
            .json(&json!({ "plan_pid": today_plan, "starts_on": today_str, "ends_on": today_str }))
            .await
            .assert_status_ok();

        let prompts: Value = request
            .get(&format!("/api/workers/{worker}/wellbeing-prompts"))
            .await
            .json();
        let prompted: Vec<&str> = prompts["prompts"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|p| p["entitlement_pid"].as_str())
            .collect();
        assert!(
            prompted.contains(&ended_rule.as_str()),
            "ended enrolment keeps prompt visible"
        );
        assert!(
            prompted.contains(&future_rule.as_str()),
            "future enrolment does not silence prompt"
        );
        assert!(
            !prompted.contains(&today_rule.as_str()),
            "enrolment live today silences prompt"
        );

        // Acknowledge all three rules and check uptake conversion numerators.
        for rule in [&ended_rule, &future_rule, &today_rule] {
            request
                .post(&format!("/api/workers/{worker}/wellbeing-acknowledgements"))
                .json(&json!({ "entitlement_pid": rule, "response": "done" }))
                .await
                .assert_status_ok();
            also_answered(&ctx, rule, "dismissed", 4).await;
        }
        let uptake: Value = request.get("/api/wellbeing/uptake").await.json();
        let rows = uptake["entitlements"].as_array().unwrap();
        let conv = |rule_pid: &str| {
            rows.iter()
                .find(|r| r["entitlement_pid"] == rule_pid)
                .expect("rule row")["enrolment_conversion"]["numerator"]
                .as_u64()
                .unwrap()
        };
        assert_eq!(conv(&ended_rule), 0, "ended enrolment is not converted");
        assert_eq!(
            conv(&future_rule),
            0,
            "future enrolment is not converted yet"
        );
        assert_eq!(
            conv(&today_rule),
            1,
            "enrolment covering today counts as converted"
        );
    })
    .await;
}
