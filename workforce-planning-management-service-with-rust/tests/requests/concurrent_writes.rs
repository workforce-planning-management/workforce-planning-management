//! Two requests at once on one record: one wins (WPM-R304, WPM-D244). Each test is checked by removing the lock it
//! covers, which must make it fail.

use serde_json::json;
use serial_test::serial;

use super::{activate, an_org, seed_worker};

/// `join` of two requests, the statuses sorted.
macro_rules! race {
    ($first:expr, $second:expr) => {{
        let (a, b) = tokio::join!($first, $second);
        let mut codes = [a.status_code().as_u16(), b.status_code().as_u16()];
        codes.sort_unstable();
        codes
    }};
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
// Both requests ask for the one move out of `onboarding`; the second must see it already made.
async fn two_status_changes_at_once_make_one_move() {
    crate::requests::request_open(|request, _ctx| async move {
        let worker = seed_worker!(&request, &an_org(), "CW-1", None).await;
        let url = format!("/api/workers/{worker}/status");
        let codes = race!(
            request.post(&url).json(&json!({ "to": "active" })),
            request.post(&url).json(&json!({ "to": "active" }))
        );
        assert_eq!(codes[0], 200, "one succeeds: {codes:?}");
        assert_eq!(codes[1], 422, "the other finds it already moved: {codes:?}");
    })
    .await;
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
// A is set under B while B is set under A: either alone is fine, both close a cycle. A single race can be missed by
// luck of timing, so many pairs race and none may end in a cycle.
async fn two_manager_changes_at_once_cannot_close_a_cycle() {
    crate::requests::request_open(|request, _ctx| async move {
        let org = an_org();
        let mut both = 0;
        for round in 0..30 {
            let a = seed_worker!(&request, &org, format!("CW-2A{round}"), None).await;
            let b = seed_worker!(&request, &org, format!("CW-2B{round}"), None).await;
            let codes = race!(
                request
                    .put(&format!("/api/workers/{a}"))
                    .json(&json!({ "manager_pid": b })),
                request
                    .put(&format!("/api/workers/{b}"))
                    .json(&json!({ "manager_pid": a }))
            );
            both += usize::from(codes == [200, 200]);
        }
        assert_eq!(
            both, 0,
            "no pair of requests may both succeed and close a cycle"
        );
    })
    .await;
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
// Two entries of 13 hours on one day: the 24-hour cap lets one in. Many days race, and none may take both.
async fn two_time_entries_at_once_cannot_pass_the_daily_cap() {
    crate::requests::request_open(|request, _ctx| async move {
        let worker = seed_worker!(&request, &an_org(), "CW-3", None).await;
        activate!(&request, &worker).await;
        let url = format!("/api/workers/{worker}/time-entries");
        let mut both = 0;
        for day in 1..=28 {
            let entry = json!({ "worked_on": format!("2026-07-{day:02}"), "minutes": 780 });
            let codes = race!(
                request.post(&url).json(&entry),
                request.post(&url).json(&entry)
            );
            both += usize::from(codes == [200, 200]);
        }
        assert_eq!(both, 0, "no day may take both entries (26 hours)");
    })
    .await;
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
// Two overlapping shifts assigned to one worker at once: many days race, and none may book both (WPM-R6).
async fn two_overlapping_shifts_at_once_cannot_double_book_a_worker() {
    crate::requests::request_open(|request, _ctx| async move {
        let worker = seed_worker!(&request, &an_org(), "CW-4", None).await;
        activate!(&request, &worker).await;
        let mut both = 0;
        for day in 1..=28 {
            let mut shifts = Vec::new();
            for (from, to) in [("08:00", "16:00"), ("15:00", "23:00")] {
                let shift: serde_json::Value = request
                    .post("/api/shifts")
                    .json(&json!({
                        "department": "engineering",
                        "starts_at": format!("2026-08-{day:02}T{from}:00Z"),
                        "ends_at": format!("2026-08-{day:02}T{to}:00Z"),
                    }))
                    .await
                    .json();
                shifts.push(shift["pid"].as_str().unwrap().to_string());
            }
            let assign = |shift: &str| {
                request
                    .post(&format!("/api/shifts/{shift}/assignments"))
                    .json(&json!({ "worker_pid": worker }))
            };
            let codes = race!(assign(&shifts[0]), assign(&shifts[1]));
            both += usize::from(codes == [200, 200]);
        }
        assert_eq!(both, 0, "no day may book both overlapping shifts");
    })
    .await;
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
// Two enrolments of one worker in one path at once: one is made and the other is refused cleanly (`422`). The table's unique key
// already stops a duplicate, so without the lock the loser would be a `500` from the key, which this test refuses.
async fn two_enrolments_at_once_make_one_and_refuse_the_other_cleanly() {
    crate::requests::request_open(|request, _ctx| async move {
        let org = an_org();
        for round in 0..20 {
            let worker = seed_worker!(&request, &org, format!("CW-5{round}"), None).await;
            let path: serde_json::Value = request
                .post("/api/learning-paths")
                .json(&json!({
                    "name": format!("Race path {round}"),
                    "steps": [{ "course_ref": "course:11111111-1111-4111-8111-111111111111", "title": "Intro" }],
                }))
                .await
                .json();
            let url = format!("/api/learning-paths/{}/enrollments", path["pid"].as_str().unwrap());
            let enrol = || request.post(&url).json(&json!({ "worker_pid": worker }));
            let codes = race!(enrol(), enrol());
            assert_eq!(codes, [200, 422], "round {round}");
        }
    })
    .await;
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
// Two requests of five days each against a five-day balance, approved at once: the balance is checked under the lock, so
// one is approved and the other would overdraw (WPM-R5).
async fn two_approvals_at_once_cannot_overdraw_annual_leave() {
    crate::requests::request_open(|request, _ctx| async move {
        let org = an_org();
        let mut both = 0;
        for round in 0..20 {
            let worker = seed_worker!(&request, &org, format!("CW-6{round}"), None).await;
            activate!(&request, &worker).await;
            request
                .post(&format!("/api/workers/{worker}/leave-entitlements"))
                .json(&json!({ "kind": "annual", "year": 2026, "entitled_days": 5 }))
                .await
                .assert_status_ok();
            let mut requests = Vec::new();
            for (from, to) in [("2026-08-03", "2026-08-07"), ("2026-08-10", "2026-08-14")] {
                let made: serde_json::Value = request
                    .post(&format!("/api/workers/{worker}/leave-requests"))
                    .json(&json!({ "kind": "annual", "start_on": from, "end_on": to }))
                    .await
                    .json();
                requests.push(made["pid"].as_str().expect("leave request pid").to_string());
            }
            let approve = |pid: &str| request.post(&format!("/api/leave-requests/{pid}/approve"));
            let codes = race!(approve(&requests[0]), approve(&requests[1]));
            both += usize::from(codes == [200, 200]);
        }
        assert_eq!(
            both, 0,
            "no worker may be approved for ten days on a balance of five"
        );
    })
    .await;
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
// One claim submitted twice at once: the status is read under the claim's lock, so the second finds it already submitted.
async fn two_submissions_of_one_expense_claim_at_once_make_one() {
    crate::requests::request_open(|request, _ctx| async move {
        let org = an_org();
        let worker = seed_worker!(&request, &org, "CW-7", None).await;
        activate!(&request, &worker).await;
        let day = (workforce_planning_management::dates::today()
            - workforce_planning_management::dates::days(2))
        .to_string();
        for round in 0..20 {
            let claim: serde_json::Value = request
                .post(&format!("/api/workers/{worker}/expense-claims"))
                .json(&json!({ "title": format!("Race {round}"), "currency": "GBP" }))
                .await
                .json();
            let pid = claim["pid"].as_str().unwrap().to_string();
            request
                .post(&format!("/api/expense-claims/{pid}/items"))
                .json(&json!({ "incurred_on": day, "category": "travel", "amount_minor": 1_000 }))
                .await
                .assert_status_ok();
            let submit = || request.post(&format!("/api/expense-claims/{pid}/submit"));
            let codes = race!(submit(), submit());
            assert_eq!(codes, [200, 422], "round {round}");
        }
    })
    .await;
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
// A swap request accepted twice at once: the request is locked and moved once, so only one set of overrides is made (WPM-R304).
async fn two_acceptances_of_one_swap_request_at_once_make_one() {
    crate::requests::request_open(|request, _ctx| async move {
        let org = an_org();
        let tag = uuid::Uuid::new_v4().simple().to_string();
        let mut pids = Vec::new();
        for n in ["A", "B", "C"] {
            let pid = seed_worker!(&request, &org, format!("CW8-{tag}-{n}"), None).await;
            activate!(&request, &pid).await;
            pids.push(pid);
        }
        let today = workforce_planning_management::dates::today();
        let day = |n: i64| (today + workforce_planning_management::dates::days(n)).to_string();
        let rota: serde_json::Value = request
            .post("/api/rotas")
            .json(&json!({ "organization_ref": org, "name": format!("Race {tag}"), "period_days": 7,
                           "starts_on": today.to_string(), "members": [&pids[0], &pids[1], &pids[2]] }))
            .await
            .json();
        let url = format!("/api/rotas/{}/swap-requests", rota["pid"].as_str().unwrap());
        let asked: serde_json::Value = request
            .post(&url)
            .json(&json!({ "requester_pid": &pids[0], "taker_pid": &pids[1], "starts_on": day(0), "ends_on": day(6) }))
            .await
            .json();
        let accept = format!("/api/rota-swap-requests/{}/accept", asked["pid"].as_str().unwrap());
        let codes = race!(request.post(&accept), request.post(&accept));
        assert_eq!(codes, [200, 422], "one accepts, the other finds it decided");
    })
    .await;
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
// One run calculated twice at once: the run row is locked, so the payslips are made once, not twice.
async fn two_calculations_of_one_payroll_run_at_once_make_one_set_of_payslips() {
    crate::requests::request_open(|request, _ctx| async move {
        let org = an_org();
        for (number, salary) in [("CW9-1", 3_600_000), ("CW9-2", 4_800_000)] {
            let pid = seed_worker!(&request, &org, number, Some(salary)).await;
            activate!(&request, &pid).await;
        }
        for round in 0..10 {
            let run: serde_json::Value = request
                .post("/api/payroll-runs")
                .json(&json!({ "organization_ref": org, "period_start": format!("2026-{:02}-01", round + 1), "period_end": format!("2026-{:02}-28", round + 1) }))
                .await
                .json();
            let pid = run["pid"].as_str().unwrap().to_string();
            let calculate = || request.post(&format!("/api/payroll-runs/{pid}/calculate"));
            let (a, b) = tokio::join!(calculate(), calculate());
            assert!(a.status_code() == 200 || b.status_code() == 200, "round {round}: one calculation succeeds");
            let slips: serde_json::Value = request.get(&format!("/api/payroll-runs/{pid}/payslips")).await.json();
            assert_eq!(slips.as_array().unwrap().len(), 2, "round {round}: one payslip per worker, however many calculations ran");
        }
    })
    .await;
}
