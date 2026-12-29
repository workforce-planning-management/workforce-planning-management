//! Two requests at once on one record: one wins (WPM-R304, WPM-D244). Each test is checked by removing the lock it
//! covers, which must make it fail.

use serde_json::json;
use serial_test::serial;

use super::{activate, an_org, seed_worker};
use crate::while_locked::while_locked;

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
                .json(&json!({ "organization_ref": org, "period_start": format!("2026-{:02}-01", round + 1),
                                // A run is one whole calendar month (WPM-T670).
                                "period_end": jiff::civil::date(2026, round + 1, 1).last_of_month().to_string() }))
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

// ── The locks a join cannot catch by luck ───────────────────────────────────────────────────────────────────────────
//
// For these the test holds the row's lock itself: it takes the lock, sends the request, changes the row's status in
// its own transaction and commits. A handler that locks waits for that commit, then sees the new status and refuses; one
// that does not lock answers at once on the status it read before. So each test asserts the request waited and was refused,
// and each is checked by removing the lock it covers.

/// A draft claim with one item, for the worker: (claim pid, item pid).
async fn a_draft_claim(
    request: &axa_test::TestServer,
    org: &str,
    number: &str,
) -> (String, String) {
    let worker = seed_worker!(request, org, number, None).await;
    activate!(request, &worker).await;
    let day = (workforce_planning_management::dates::today()
        - workforce_planning_management::dates::days(2))
    .to_string();
    let claim: serde_json::Value = request
        .post(&format!("/api/workers/{worker}/expense-claims"))
        .json(&json!({ "title": "Held lock", "currency": "GBP" }))
        .await
        .json();
    let pid = claim["pid"].as_str().expect("a pid").to_string();
    let item: serde_json::Value = request
        .post(&format!("/api/expense-claims/{pid}/items"))
        .json(&json!({ "incurred_on": day, "category": "travel", "amount_minor": 1_000 }))
        .await
        .json();
    (pid, item["pid"].as_str().expect("an item pid").to_string())
}

const CLAIM_LOCK: &str = "SELECT 1 FROM expense_claims WHERE pid = $1 FOR UPDATE";
const CLAIM_SUBMITTED: &str = "UPDATE expense_claims SET status = 'submitted' WHERE pid = $1";

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
// An item added to a claim that is submitted while the add waits for the claim's lock is refused (`add_item` re-reads the
// status under the lock).
async fn an_item_added_as_the_claim_is_submitted_is_refused() {
    crate::requests::request_open(|request, ctx| async move {
        let (claim, _item) = a_draft_claim(&request, &an_org(), "CW-10").await;
        let day = (workforce_planning_management::dates::today()
            - workforce_planning_management::dates::days(2))
        .to_string();
        let response = while_locked(
            &ctx,
            &claim,
            CLAIM_LOCK,
            CLAIM_SUBMITTED,
            request
                .post(&format!("/api/expense-claims/{claim}/items"))
                .json(&json!({ "incurred_on": day, "category": "travel", "amount_minor": 500 })),
        )
        .await;
        assert_eq!(response.status_code(), 422, "{}", response.text());
        let items: serde_json::Value = request
            .get(&format!("/api/expense-claims/{claim}"))
            .await
            .json();
        assert_eq!(
            items["items"].as_array().map_or(1, Vec::len),
            1,
            "no item was added to the submitted claim"
        );
    })
    .await;
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
// An item removed from a claim that is submitted while the removal waits for the lock is refused, and stays.
async fn an_item_removed_as_the_claim_is_submitted_is_refused() {
    crate::requests::request_open(|request, ctx| async move {
        let (claim, item) = a_draft_claim(&request, &an_org(), "CW-11").await;
        let response = while_locked(
            &ctx,
            &claim,
            CLAIM_LOCK,
            CLAIM_SUBMITTED,
            request.delete(&format!("/api/expense-items/{item}")),
        )
        .await;
        assert_eq!(response.status_code(), 422, "{}", response.text());
        let count: i64 = sqlx::query_scalar("SELECT count(*) FROM expense_items WHERE pid = $1")
            .bind(item.parse::<uuid::Uuid>().expect("a pid"))
            .fetch_one(workforce_planning_management::db::pool(&ctx))
            .await
            .expect("count");
        assert_eq!(count, 1, "the item of a submitted claim is still there");
    })
    .await;
}

/// A rota of three, with one swap request from the first to the second for the coming week; returns the swap's pid.
async fn a_swap_request(request: &axa_test::TestServer, org: &str) -> String {
    let tag = uuid::Uuid::new_v4().simple().to_string();
    let mut pids = Vec::new();
    for n in ["A", "B", "C"] {
        let pid = seed_worker!(request, org, format!("CW12-{tag}-{n}"), None).await;
        activate!(request, &pid).await;
        pids.push(pid);
    }
    let today = workforce_planning_management::dates::today();
    let day = |n: i64| (today + workforce_planning_management::dates::days(n)).to_string();
    let rota: serde_json::Value = request
        .post("/api/rotas")
        .json(
            &json!({ "organization_ref": org, "name": format!("Held {tag}"), "period_days": 7,
                       "starts_on": today.to_string(), "members": [&pids[0], &pids[1], &pids[2]] }),
        )
        .await
        .json();
    let asked: serde_json::Value = request
        .post(&format!("/api/rotas/{}/swap-requests", rota["pid"].as_str().expect("a pid")))
        .json(&json!({ "requester_pid": &pids[0], "taker_pid": &pids[1], "starts_on": day(0), "ends_on": day(6) }))
        .await
        .json();
    asked["pid"].as_str().expect("a swap pid").to_string()
}

const SWAP_LOCK: &str = "SELECT 1 FROM rota_swap_requests WHERE pid = $1 FOR UPDATE";

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
// A swap accepted as it is cancelled makes no overrides (accept's lock), and one cancelled as it is accepted is refused
// (`decide`'s lock): whichever commits first decides, once.
async fn a_swap_accepted_as_it_is_cancelled_and_cancelled_as_it_is_accepted_is_decided_once() {
    crate::requests::request_open(|request, ctx| async move {
        let org = an_org();
        let swap = a_swap_request(&request, &org).await;
        let accept = while_locked(
            &ctx, &swap, SWAP_LOCK, "UPDATE rota_swap_requests SET status = 'cancelled' WHERE pid = $1",
            request.post(&format!("/api/rota-swap-requests/{swap}/accept")),
        )
        .await;
        assert_eq!(accept.status_code(), 422, "{}", accept.text());
        let overrides: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM rota_overrides o JOIN rota_swap_requests s ON s.rota_pid = o.rota_pid WHERE s.pid = $1",
        )
        .bind(swap.parse::<uuid::Uuid>().expect("a pid"))
        .fetch_one(workforce_planning_management::db::pool(&ctx))
        .await
        .expect("count");
        assert_eq!(overrides, 0, "a cancelled swap made no overrides");

        let swap = a_swap_request(&request, &org).await;
        let cancel = while_locked(
            &ctx, &swap, SWAP_LOCK, "UPDATE rota_swap_requests SET status = 'accepted' WHERE pid = $1",
            request.post(&format!("/api/rota-swap-requests/{swap}/cancel")),
        )
        .await;
        assert_eq!(cancel.status_code(), 422, "{}", cancel.text());
    })
    .await;
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
// WPM-R329: a run approved with a reviewed payroll-revision while another move makes it approved is refused, not approved twice (`run_transition`'s lock).
async fn a_payroll_run_approved_as_it_is_approved_elsewhere_is_refused() {
    crate::requests::request_open(|request, ctx| async move {
        let org = an_org();
        let worker = seed_worker!(&request, &org, "CW-13", Some(3_600_000)).await;
        activate!(&request, &worker).await;
        let run: serde_json::Value = request
            .post("/api/payroll-runs")
            .json(&json!({ "organization_ref": org, "period_start": "2026-02-01", "period_end": "2026-02-28" }))
            .await
            .json();
        let pid = run["pid"].as_str().expect("a pid").to_string();
        request.post(&format!("/api/payroll-runs/{pid}/calculate")).await.assert_status_ok();
        let revision = request.get(&format!("/api/payroll-runs/{pid}/payslips")).await.header("payroll-revision").to_str().unwrap().to_owned();
        let response = while_locked(
            &ctx, &pid, "SELECT 1 FROM payroll_runs WHERE pid = $1 FOR UPDATE",
            "UPDATE payroll_runs SET status = 'approved' WHERE pid = $1",
            request.post(&format!("/api/payroll-runs/{pid}/approve?revision={revision}")),
        )
        .await;
        assert_eq!(response.status_code(), 422, "{}", response.text());
    })
    .await;
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
// Competing approve/reopen calls with distinct idempotency keys serialize under the run lock
// (one legal transition, one audit row, one event), and an overlapping calculation cannot replace approved slips (WPM-T667).
async fn competing_approve_and_reopen_serialize_and_calculate_cannot_replace_approved_slips() {
    crate::requests::request_open(|request, ctx| async move {
        const LOCK: &str = "SELECT 1 FROM payroll_runs WHERE pid = $1 FOR UPDATE";
        let org = an_org();
        let worker = seed_worker!(&request, &org, "CW-667", Some(3_600_000)).await;
        activate!(&request, &worker).await;
        let pool = workforce_planning_management::db::pool(&ctx);

        // 1. Competing reopen while approve commits first -> reopen waits and sees `approved`, returning 422.
        let run1: serde_json::Value = request
            .post("/api/payroll-runs")
            .json(&json!({ "organization_ref": org, "period_start": "2026-03-01", "period_end": "2026-03-31" }))
            .await
            .json();
        let pid1 = run1["pid"].as_str().expect("a pid").to_string();
        let pid1_uuid: uuid::Uuid = pid1.parse().unwrap();
        request.post(&format!("/api/payroll-runs/{pid1}/calculate")).await.assert_status_ok();
        let events_for = |target: &str| {
            workforce_planning_management::streaming::recent(500)
                .into_iter()
                .filter(|e| e.pid == target)
                .map(|e| (e.seq, e.kind))
                .collect::<Vec<_>>()
        };
        let events_before = events_for(&pid1);
        let reopen_res = while_locked(
            &ctx,
            &pid1,
            LOCK,
            "UPDATE payroll_runs SET status = 'approved' WHERE pid = $1",
            request
                .post(&format!("/api/payroll-runs/{pid1}/reopen"))
                .add_header("Idempotency-Key", "concurrent-reopen-key-0001"),
        )
        .await;
        assert_eq!(reopen_res.status_code(), 422, "{}", reopen_res.text());
        let status1: String = sqlx::query_scalar("SELECT status FROM payroll_runs WHERE pid = $1")
            .bind(pid1_uuid)
            .fetch_one(pool)
            .await
            .unwrap();
        assert_eq!(status1, "approved");
        let reopen_audits: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM audit_logs WHERE entity_pid = $1 AND action IN ('payroll_run_approved', 'payroll_run_draft')",
        )
        .bind(pid1_uuid)
        .fetch_one(pool)
        .await
        .unwrap();
        assert_eq!(reopen_audits, 0, "the refused reopen wrote no transition audit entry");
        assert_eq!(
            events_for(&pid1),
            events_before,
            "the refused reopen emitted no event"
        );

        // 2. Concurrent approve and reopen on a calculated run with distinct idempotency keys:
        // exactly one legal transition commits, producing one transition audit entry and one transition event.
        let run2: serde_json::Value = request
            .post("/api/payroll-runs")
            .json(&json!({ "organization_ref": org, "period_start": "2026-04-01", "period_end": "2026-04-30" }))
            .await
            .json();
        let pid2 = run2["pid"].as_str().expect("a pid").to_string();
        let pid2_uuid: uuid::Uuid = pid2.parse().unwrap();
        request.post(&format!("/api/payroll-runs/{pid2}/calculate")).await.assert_status_ok();
        let events_before_race = events_for(&pid2);
        let revision = request.get(&format!("/api/payroll-runs/{pid2}/payslips")).await.header("payroll-revision").to_str().unwrap().to_owned();
        let (approve_r, reopen_r) = tokio::join!(
            request
                .post(&format!("/api/payroll-runs/{pid2}/approve?revision={revision}"))
                .add_header("Idempotency-Key", "concurrent-race-approve-0002"),
            request
                .post(&format!("/api/payroll-runs/{pid2}/reopen"))
                .add_header("Idempotency-Key", "concurrent-race-reopen-0002"),
        );
        let mut statuses = [approve_r.status_code().as_u16(), reopen_r.status_code().as_u16()];
        statuses.sort_unstable();
        assert_eq!(statuses, [200, 422], "only one transition may win");
        let transition_audits: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM audit_logs WHERE entity_pid = $1 AND action IN ('payroll_run_approved', 'payroll_run_draft')",
        )
        .bind(pid2_uuid)
        .fetch_one(pool)
        .await
        .unwrap();
        assert_eq!(transition_audits, 1, "one transition audit entry");
        let events_after_race = events_for(&pid2);
        assert_eq!(
            events_after_race.len(),
            events_before_race.len() + 1,
            "one transition event"
        );

        // 3. Overlapping calculation blocked while run is approved cannot replace approved payslips.
        let run3: serde_json::Value = request
            .post("/api/payroll-runs")
            .json(&json!({ "organization_ref": org, "period_start": "2026-05-01", "period_end": "2026-05-31" }))
            .await
            .json();
        let pid3 = run3["pid"].as_str().expect("a pid").to_string();
        request.post(&format!("/api/payroll-runs/{pid3}/calculate")).await.assert_status_ok();
        let before_slips: serde_json::Value = request.get(&format!("/api/payroll-runs/{pid3}/payslips")).await.json();
        let orig_slip_pid = before_slips[0]["pid"].as_str().unwrap().to_string();
        let orig_net = before_slips[0]["net_minor"].as_i64().unwrap();
        // Reopen into `draft` (so calculate enters the row lock) and change worker salary so any
        // recalculation that bypassed the lock check would alter net pay and payslip pid.
        request.post(&format!("/api/payroll-runs/{pid3}/reopen")).await.assert_status_ok();
        request
            .put(&format!("/api/workers/{worker}"))
            .json(&json!({ "salary_minor": 4_800_000 }))
            .await
            .assert_status_ok();
        let calc_res = while_locked(
            &ctx,
            &pid3,
            LOCK,
            "UPDATE payroll_runs SET status = 'approved' WHERE pid = $1",
            request
                .post(&format!("/api/payroll-runs/{pid3}/calculate"))
                .add_header("Idempotency-Key", "concurrent-calculate-key-0003"),
        )
        .await;
        assert_eq!(calc_res.status_code(), 422, "{}", calc_res.text());
        let after_slips: serde_json::Value = request.get(&format!("/api/payroll-runs/{pid3}/payslips")).await.json();
        assert_eq!(after_slips[0]["pid"].as_str().unwrap(), orig_slip_pid);
        assert_eq!(after_slips[0]["net_minor"].as_i64().unwrap(), orig_net);
    })
    .await;
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
// A time entry approved while another approval lands is refused, not approved twice.
async fn a_time_entry_approved_as_it_is_approved_elsewhere_is_refused() {
    crate::requests::request_open(|request, ctx| async move {
        let worker = seed_worker!(&request, &an_org(), "CW-14", None).await;
        activate!(&request, &worker).await;
        let entry: serde_json::Value = request
            .post(&format!("/api/workers/{worker}/time-entries"))
            .json(&json!({ "worked_on": "2026-07-06", "minutes": 60 }))
            .await
            .json();
        let pid = entry["pid"].as_str().expect("a pid").to_string();
        let response = while_locked(
            &ctx,
            &pid,
            "SELECT 1 FROM time_entries WHERE pid = $1 FOR UPDATE",
            "UPDATE time_entries SET status = 'approved' WHERE pid = $1",
            request.post(&format!("/api/time-entries/{pid}/approve")),
        )
        .await;
        assert_eq!(response.status_code(), 422, "{}", response.text());
    })
    .await;
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
// Placement hours logged while other hours land add to them; a placement moved elsewhere is not moved again.
async fn placement_hours_and_moves_read_the_placement_under_its_lock() {
    crate::requests::request_open(|request, ctx| async move {
        const LOCK: &str = "SELECT 1 FROM program_placements WHERE pid = $1 FOR UPDATE";
        let org = an_org();
        let worker = seed_worker!(&request, &org, "CW-15A", None).await;
        activate!(&request, &worker).await;
        let supervisor = seed_worker!(&request, &org, "CW-15B", None).await;
        activate!(&request, &supervisor).await;
        let program: serde_json::Value = request
            .post("/api/early-career-programs")
            .json(&json!({ "name": "Held lock", "kind": "apprenticeship", "level": 4,
                           "duration_months": 18, "min_off_the_job_hours": 100 }))
            .await
            .json();
        let placement: serde_json::Value = request
            .post(&format!(
                "/api/early-career-programs/{}/placements",
                program["pid"].as_str().expect("a program pid")
            ))
            .json(&json!({ "worker_pid": worker, "supervisor_pid": supervisor, "started_on": "2026-02-02" }))
            .await
            .json();
        let pid = placement["pid"].as_str().expect("a pid").to_string();
        let status = format!("/api/program-placements/{pid}/status");
        let moved = while_locked(
            &ctx,
            &pid,
            LOCK,
            "UPDATE program_placements SET status = 'active' WHERE pid = $1",
            request.post(&status).json(&json!({ "to": "active" })),
        )
        .await;
        assert_eq!(moved.status_code(), 422, "{}", moved.text());
        let logged = while_locked(
            &ctx,
            &pid,
            LOCK,
            "UPDATE program_placements SET off_the_job_hours = off_the_job_hours + 5 WHERE pid = $1",
            request
                .post(&format!("/api/program-placements/{pid}/hours"))
                .json(&json!({ "hours": 3 })),
        )
        .await;
        assert_eq!(logged.status_code(), 200, "{}", logged.text());
        assert_eq!(
            logged.json::<serde_json::Value>()["off_the_job_hours"],
            8,
            "neither lot of hours is lost"
        );
    })
    .await;
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
// A position moved while the same move lands elsewhere is refused, so its history holds the move once.
async fn a_position_moved_as_it_is_moved_elsewhere_is_refused() {
    crate::requests::request_open(|request, ctx| async move {
        let seat: serde_json::Value = request
            .post("/api/positions")
            .json(
                &json!({ "organization_ref": an_org(), "cost_centre": "CC-CW", "title": "Engineer",
                           "budget_fte_percent": 100, "funding_kind": "core" }),
            )
            .await
            .json();
        let pid = seat["pid"].as_str().expect("a pid").to_string();
        let response = while_locked(
            &ctx,
            &pid,
            "SELECT 1 FROM positions WHERE pid = $1 FOR UPDATE",
            "UPDATE positions SET state = 'approved' WHERE pid = $1",
            request
                .post(&format!("/api/positions/{pid}/status"))
                .json(&json!({ "to": "approved" })),
        )
        .await;
        assert_eq!(response.status_code(), 422, "{}", response.text());
    })
    .await;
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
// A report handed to a new manager while that manager is being put below the report waits for the manager graph's lock,
// then refuses: either change alone is fine, both close a cycle.
async fn a_handover_cannot_close_a_manager_cycle_with_a_concurrent_change() {
    crate::requests::request_open(|request, ctx| async move {
        let org = an_org();
        let mut pids = Vec::new();
        for number in ["CW-HO-L", "CW-HO-R", "CW-HO-N"] {
            let pid = seed_worker!(&request, &org, number, None).await;
            activate!(&request, &pid).await;
            pids.push(pid);
        }
        let (leaver, report, next) = (&pids[0], &pids[1], &pids[2]);
        request
            .put(&format!("/api/workers/{report}"))
            .json(&json!({ "manager_pid": leaver }))
            .await
            .assert_status_ok();
        let last_day = (workforce_planning_management::dates::today()
            + workforce_planning_management::dates::days(14))
        .to_string();
        let movement: serde_json::Value = request
            .post(&format!("/api/workers/{leaver}/movements"))
            .json(&json!({ "kind": "leaver", "effective_on": last_day, "reason": "resignation" }))
            .await
            .json();
        let handover = format!(
            "/api/movements/{}/handover",
            movement["pid"].as_str().expect("a movement pid")
        );
        let response = while_locked(
            &ctx,
            next,
            "SELECT pg_advisory_xact_lock(hashtext('workers_manager_graph')), $1::uuid",
            "UPDATE workers SET manager_pid = (SELECT r.pid FROM workers r WHERE r.worker_number = 'CW-HO-R'
                    AND r.organization_ref = workers.organization_ref)
              WHERE pid = $1",
            request
                .post(&handover)
                .json(&json!({ "kind": "direct_report", "subject_pid": report, "to_worker_pid": next })),
        )
        .await;
        assert_eq!(response.status_code(), 422, "{}", response.text());
    })
    .await;
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
// A decision needs one connection at a time (WPM-R304): with every other connection taken it still goes through, so many
// decisions at once cannot each hold one and wait for another.
async fn a_leave_decision_needs_one_connection() {
    crate::requests::request_open(|request, ctx| async move {
        let worker = seed_worker!(&request, &an_org(), "CW-9", None).await;
        activate!(&request, &worker).await;
        let made: serde_json::Value = request
            .post(&format!("/api/workers/{worker}/leave-requests"))
            .json(&json!({ "kind": "sick", "start_on": "2026-08-03", "end_on": "2026-08-04" }))
            .await
            .json();
        let leave = made["pid"].as_str().unwrap();
        let pool = workforce_planning_management::db::pool(&ctx);
        let mut taken = Vec::new();
        for _ in 1..pool.options().get_max_connections() {
            taken.push(pool.acquire().await.unwrap());
        }
        let decided = request
            .post(&format!("/api/leave-requests/{leave}/approve"))
            .await;
        assert_eq!(decided.status_code(), 200, "{}", decided.text());
        drop(taken);
    })
    .await;
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
// The same days asked for twice at once, as a repeated tap does: the other request is looked for under the lock (WPM-R325).
async fn two_requests_for_the_same_days_at_once_make_one() {
    crate::requests::request_open(|request, _ctx| async move {
        let worker = seed_worker!(&request, &an_org(), "CW-770", None).await;
        activate!(&request, &worker).await;
        let url = format!("/api/workers/{worker}/leave-requests");
        for day in 1..=28 {
            let on = format!("2026-07-{day:02}");
            let ask = || {
                request
                    .post(&url)
                    .json(&json!({ "kind": "sick", "start_on": on, "end_on": on }))
            };
            assert_eq!(race!(ask(), ask()), [200, 422], "{on}");
        }
    })
    .await;
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
// A flexible working request withdrawn as it is being decided is not decided, and nobody is told of an answer (WPM-T771).
async fn a_flexible_working_request_withdrawn_as_it_is_decided_gets_no_answer() {
    crate::requests::request_open(|request, ctx| async move {
        let worker = seed_worker!(&request, &an_org(), "CW-771A", None).await;
        activate!(&request, &worker).await;
        let asked: uuid::Uuid = sqlx::query_scalar(
            "INSERT INTO flexible_working_requests (pid, worker_pid, kind, requested_on, proposed_start, decide_by)
             VALUES (gen_random_uuid(), $1::uuid, 'hours', '2026-07-01', '2026-10-01', '2026-09-01') RETURNING pid",
        )
        .bind(&worker)
        .fetch_one(workforce_planning_management::db::pool(&ctx))
        .await
        .unwrap();
        let pid = asked.to_string();
        let response = while_locked(
            &ctx,
            &pid,
            "SELECT 1 FROM flexible_working_requests WHERE pid = $1 FOR UPDATE",
            "UPDATE flexible_working_requests SET status = 'withdrawn' WHERE pid = $1",
            request
                .post(&format!("/api/flexible-working/{pid}/decide"))
                .json(&json!({ "outcome": "approve" })),
        )
        .await;
        assert_eq!(response.status_code(), 422, "{}", response.text());
        let told: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM notifications WHERE kind = 'flexible_working_decided'",
        )
        .fetch_one(workforce_planning_management::db::pool(&ctx))
        .await
        .unwrap();
        assert_eq!(told, 0);
    })
    .await;
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
// A resignation withdrawn as HR accepts it is not accepted, and opens no leaver record (WPM-T771).
async fn a_resignation_withdrawn_as_it_is_accepted_opens_no_leaver_record() {
    crate::requests::request_open(|request, ctx| async move {
        let worker = seed_worker!(&request, &an_org(), "CW-771B", None).await;
        activate!(&request, &worker).await;
        let logged: uuid::Uuid = sqlx::query_scalar(
            "INSERT INTO resignations (pid, worker_pid, logged_on, proposed_last_day)
             VALUES (gen_random_uuid(), $1::uuid, '2026-07-01', '2026-10-01') RETURNING pid",
        )
        .bind(&worker)
        .fetch_one(workforce_planning_management::db::pool(&ctx))
        .await
        .unwrap();
        let pid = logged.to_string();
        let response = while_locked(
            &ctx,
            &pid,
            "SELECT 1 FROM resignations WHERE pid = $1 FOR UPDATE",
            "UPDATE resignations SET status = 'withdrawn' WHERE pid = $1",
            request
                .post(&format!("/api/resignations/{pid}/accept"))
                .json(&json!({})),
        )
        .await;
        assert_eq!(response.status_code(), 422, "{}", response.text());
        let leavers: i64 =
            sqlx::query_scalar("SELECT count(*) FROM movements WHERE kind = 'leaver'")
                .fetch_one(workforce_planning_management::db::pool(&ctx))
                .await
                .unwrap();
        assert_eq!(leavers, 0);
    })
    .await;
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
// A position abolished as it is given a holder gets none, and one opened as its requisition is taken away keeps it (WPM-T771).
async fn a_position_is_linked_as_it_is_under_its_lock() {
    crate::requests::request_open(|request, ctx| async move {
        const LOCK: &str = "SELECT 1 FROM positions WHERE pid = $1 FOR UPDATE";
        let org = an_org();
        let worker = seed_worker!(&request, &org, "CW-771C", None).await;
        activate!(&request, &worker).await;
        let mut seats = Vec::new();
        for _ in 0..2 {
            let seat: serde_json::Value = request
                .post("/api/positions")
                .json(
                    &json!({ "organization_ref": org, "cost_centre": "CC-CW", "title": "Engineer",
                             "budget_fte_percent": 100, "funding_kind": "core" }),
                )
                .await
                .json();
            let pid = seat["pid"].as_str().expect("a pid").to_string();
            request
                .post(&format!("/api/positions/{pid}/status"))
                .json(&json!({ "to": "approved" }))
                .await
                .assert_status_ok();
            seats.push(pid);
        }
        let held = while_locked(
            &ctx,
            &seats[0],
            LOCK,
            "UPDATE positions SET state = 'abolished' WHERE pid = $1",
            request
                .put(&format!("/api/positions/{}/holder", seats[0]))
                .json(&json!({ "worker_pid": worker })),
        )
        .await;
        assert_eq!(held.status_code(), 422, "{}", held.text());
        let unlinked = while_locked(
            &ctx,
            &seats[1],
            LOCK,
            "UPDATE positions SET state = 'open', requisition_pid = gen_random_uuid() WHERE pid = $1",
            request
                .put(&format!("/api/positions/{}/requisition", seats[1]))
                .json(&json!({ "requisition_pid": null })),
        )
        .await;
        assert_eq!(unlinked.status_code(), 422, "{}", unlinked.text());
    })
    .await;
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
// Feedback that arrives as a review is shared is refused: what the person was shown does not change afterwards (WPM-T771).
async fn feedback_arriving_as_a_review_is_shared_is_refused() {
    crate::requests::request_open(|request, ctx| async move {
        let org = an_org();
        let worker = seed_worker!(&request, &org, "CW-771D", None).await;
        let cycle: serde_json::Value = request
            .post("/api/review-cycles")
            .json(&json!({ "name": "H1", "period_start": "2026-01-01", "period_end": "2026-06-30", "organization_ref": org }))
            .await
            .json();
        let review: serde_json::Value = request
            .post(&format!(
                "/api/review-cycles/{}/reviews",
                cycle["pid"].as_str().expect("a cycle pid")
            ))
            .json(&json!({ "worker_pid": worker, "reviewer_ref": format!("worker:{worker}") }))
            .await
            .json();
        let pid = review["pid"].as_str().expect("a pid").to_string();
        let response = while_locked(
            &ctx,
            &pid,
            "SELECT 1 FROM reviews WHERE pid = $1 FOR UPDATE",
            "UPDATE reviews SET status = 'shared' WHERE pid = $1",
            request
                .post(&format!("/api/reviews/{pid}/feedback"))
                .json(&json!({ "author_ref": format!("worker:{worker}"), "content": "Late" })),
        )
        .await;
        assert_eq!(response.status_code(), 422, "{}", response.text());
    })
    .await;
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
// Planning records changed as they are changed elsewhere (WPM-T821): each is refused rather than written over.
async fn plans_escalations_engagements_and_allocations_are_changed_as_they_were_read() {
    crate::requests::request_open(|request, ctx| async move {
        let org = an_org();
        let pool = workforce_planning_management::db::pool(&ctx);
        let today = workforce_planning_management::dates::today();
        let ends = (today + workforce_planning_management::dates::days(60)).to_string();
        let later = (today + workforce_planning_management::dates::days(90)).to_string();
        let one = |sql: String| async move {
            sqlx::query_scalar::<_, uuid::Uuid>(sqlx::AssertSqlSafe(sql))
                .fetch_one(pool)
                .await
                .unwrap()
                .to_string()
        };
        let plan = |status: &str| {
            one(format!(
                "INSERT INTO workforce_plans (pid, name, organization_ref, horizon_start, horizon_end, status)
                 VALUES (gen_random_uuid(), 'Race {status}', '{org}', '2026-01-01', '2027-12-31', '{status}') RETURNING pid"
            ))
        };
        // Another plan becomes the active one meanwhile; and the plan itself moves on.
        let (first, second) = (plan("draft").await, plan("draft").await);
        let refused = while_locked(
            &ctx,
            &second,
            "SELECT 1 FROM workforce_plans WHERE pid = $1 FOR UPDATE",
            "UPDATE workforce_plans SET status = 'active' WHERE pid = $1",
            request.post(&format!("/api/workforce-plans/{first}/status")).json(&json!({ "to": "active" })),
        )
        .await;
        assert_eq!(refused.status_code(), 422, "one active plan: {}", refused.text());
        let refused = while_locked(
            &ctx,
            &second,
            "SELECT 1 FROM workforce_plans WHERE pid = $1 FOR UPDATE",
            "UPDATE workforce_plans SET status = 'draft' WHERE pid = $1",
            request.post(&format!("/api/workforce-plans/{second}/status")).json(&json!({ "to": "archived" })),
        )
        .await;
        assert_eq!(refused.status_code(), 409, "{}", refused.text());

        // An escalation decided as its level is raised, and as it is decided.
        for (path, body) in [
            ("raise-level", json!({})),
            ("decide", json!({ "decision": "stop", "note": "Synthetic" })),
        ] {
            let escalation = one(format!(
                "INSERT INTO plan_escalations (pid, plan_pid, dimension, level, status, raised_on, level_raised_on, rag_at_raise, limit_at_raise)
                 VALUES (gen_random_uuid(), '{first}', 'time', 1, 'open', '2026-07-01', '2026-07-01', 'red', 10) RETURNING pid"
            ))
            .await;
            let refused = while_locked(
                &ctx,
                &escalation,
                "SELECT 1 FROM plan_escalations WHERE pid = $1 FOR UPDATE",
                "UPDATE plan_escalations SET status = 'decided', decision = 'accept_deviation' WHERE pid = $1",
                request.post(&format!("/api/escalations/{escalation}/{path}")).json(&body),
            )
            .await;
            assert_eq!(refused.status_code(), 409, "{path}: {}", refused.text());
        }

        // An engagement extended as it is extended, and as a decision about its end is recorded.
        let engaged = |number: &str| {
            let (request, body) = (
                &request,
                json!({
                    "person_ref": super::a_person(), "organization_ref": org, "worker_number": number,
                    "display_name": "Race Contractor", "employment_type": "contractor", "department": "engineering",
                    "job_title": "Engineer", "hired_on": "2026-01-05", "engagement_ends_on": ends,
                }),
            );
            async move {
                let made: serde_json::Value = request.post("/api/workers").json(&body).await.json();
                made["pid"].as_str().unwrap().to_string()
            }
        };
        for (number, path, body) in [
            ("CW-821A", "extensions", json!({ "new_end": later })),
            ("CW-821B", "decision", json!({ "decision": "end" })),
        ] {
            let worker = engaged(number).await;
            let refused = while_locked(
                &ctx,
                &worker,
                "SELECT 1 FROM workers WHERE pid = $1 FOR UPDATE",
                "UPDATE workers SET engagement_ends_on = engagement_ends_on + 45 WHERE pid = $1",
                request.post(&format!("/api/workers/{worker}/engagement/{path}")).json(&body),
            )
            .await;
            assert_eq!(refused.status_code(), 409, "{path}: {}", refused.text());
        }

        // A conversion plan carried out as it is dropped.
        let worker = engaged("CW-821C").await;
        let conversion = one(format!(
            "INSERT INTO conversion_plans (pid, worker_pid, intent, target_on, status)
             VALUES (gen_random_uuid(), '{worker}', 'convert', '{ends}', 'approved') RETURNING pid"
        ))
        .await;
        let refused = while_locked(
            &ctx,
            &conversion,
            "SELECT 1 FROM conversion_plans WHERE pid = $1 FOR UPDATE",
            "UPDATE conversion_plans SET status = 'done' WHERE pid = $1",
            request.post(&format!("/api/conversion-plans/{conversion}/abandon")),
        )
        .await;
        assert_eq!(refused.status_code(), 422, "{}", refused.text());

        // An allocation ended as it is changed, confirmed and removed.
        let worker = seed_worker!(&request, &org, "CW-821D", None).await;
        activate!(&request, &worker).await;
        let assignments: serde_json::Value = request.get(&format!("/api/workers/{worker}/assignments")).await.json();
        let assignment = assignments["assignments"][0]["pid"].as_str().unwrap().to_string();
        for step in ["change", "status", "remove"] {
            let made: serde_json::Value = request
                .post(&format!("/api/workers/{worker}/allocations"))
                .json(&json!({
                    "assignment_pid": assignment, "source_ref": "thing:programme-race",
                    "from_month": "2027-01-01", "to_month": "2027-03-01", "fte_centi": 10,
                }))
                .await
                .json();
            let allocation = made["pid"].as_str().unwrap().to_string();
            let url = format!("/api/allocations/{allocation}");
            let sent = match step {
                "change" => request.put(&url).json(&json!({ "fte_centi": 20 })),
                "status" => request.post(&format!("{url}/status")).json(&json!({ "to": "confirmed" })),
                _ => request.delete(&url),
            };
            let refused = while_locked(
                &ctx,
                &allocation,
                "SELECT 1 FROM allocations WHERE pid = $1 FOR UPDATE",
                "UPDATE allocations SET status = 'ended', updated_at = clock_timestamp() WHERE pid = $1",
                sent,
            )
            .await;
            assert_eq!(refused.status_code(), 409, "{step}: {}", refused.text());
        }
    })
    .await;
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
/// WPM-T823: a joiner or leaver record that was closed while a request waited is not closed again, and takes no more items.
async fn a_movement_closed_meanwhile_is_refused() {
    crate::requests::request_open(|request, ctx| async move {
        let org = an_org();
        let last_day = (workforce_planning_management::dates::today()
            + workforce_planning_management::dates::days(14))
        .to_string();
        for (n, path) in ["complete", "cancel", "items"].into_iter().enumerate() {
            let worker = seed_worker!(&request, &org, format!("CW-MV-{n}"), None).await;
            activate!(&request, &worker).await;
            let made: serde_json::Value = request
                .post(&format!("/api/workers/{worker}/movements"))
                .json(
                    &json!({ "kind": "leaver", "effective_on": last_day, "reason": "resignation" }),
                )
                .await
                .json();
            let pid = made["pid"].as_str().expect("a movement pid");
            sqlx::query("DELETE FROM movement_items WHERE movement_pid = $1::uuid")
                .bind(pid)
                .execute(workforce_planning_management::db::pool(&ctx))
                .await
                .unwrap();
            let response = while_locked(
                &ctx,
                pid,
                "SELECT id FROM movements WHERE pid = $1 FOR UPDATE",
                "UPDATE movements SET status = 'cancelled' WHERE pid = $1",
                request
                    .post(&format!("/api/movements/{pid}/{path}"))
                    .json(&json!({ "title": "Badge", "due_on": last_day })),
            )
            .await;
            assert_eq!(response.status_code(), 422, "{path}: {}", response.text());
        }
    })
    .await;
}
