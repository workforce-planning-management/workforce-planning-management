//! Workforce flows (WPM-R4–R6): time caps + overtime, the leave
//! balance journey (+ the two-approver race), and shift conflicts.

use jiff::civil::Date;
use serde_json::{Value, json};
use serial_test::serial;

use super::{activate, an_org, seed_worker};
use sqlx::Row;

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
// Time: >24h/day refused; overtime derives beyond the FTE-scaled
// contracted day; approval flips status.
async fn time_caps_and_overtime() {
    crate::requests::request_open(|request, _ctx| async move {
        let org = an_org();
        let worker = seed_worker!(&request, &org, "E-1001", None).await;
        activate!(&request, &worker).await;
        // 20h recorded fine; +5h more the same day breaks the cap.
        let first: Value = request
            .post(&format!("/api/workers/{worker}/time-entries"))
            .json(&json!({ "worked_on": "2026-07-06", "minutes": 1200 }))
            .await
            .json();
        assert!(first["pid"].is_string());
        let over = request
            .post(&format!("/api/workers/{worker}/time-entries"))
            .json(&json!({ "worked_on": "2026-07-06", "minutes": 300 }))
            .await;
        assert_eq!(over.status_code(), 422, "day total over 24h refused");
        // Overtime: 1200 min regular vs 450 contracted ⇒ 750 overtime.
        let listed: Value = request
            .get(&format!("/api/workers/{worker}/time-entries"))
            .await
            .json();
        assert_eq!(listed["overtime"][0]["overtime_minutes"], 750);
        // Approve.
        let entry_pid = first["pid"].as_str().unwrap();
        request
            .post(&format!("/api/time-entries/{entry_pid}/approve"))
            .await
            .assert_status_ok();
        let again = request
            .post(&format!("/api/time-entries/{entry_pid}/approve"))
            .await;
        assert_eq!(again.status_code(), 422, "double approval refused");
    })
    .await;
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
// WPM-T709: the timesheet is paged, and a date the page boundary splits shows the same overtime on both pages as when
// it is asked for alone. Monday has one entry; Tuesday has 300 and 200 regular minutes and 60 of explicit overtime, so
// against the 450-minute day it is 50 + 60 = 110. A page of two cuts Tuesday after its first entry: derived from the
// rows kept, that page said Tuesday had no overtime at all.
async fn a_timesheet_page_shows_a_split_dates_whole_overtime() {
    crate::requests::request_open(|request, _ctx| async move {
        let org = an_org();
        let worker = seed_worker!(&request, &org, "E-1009", None).await;
        activate!(&request, &worker).await;
        for body in [
            json!({ "worked_on": "2026-07-06", "minutes": 400 }),
            json!({ "worked_on": "2026-07-07", "minutes": 300 }),
            json!({ "worked_on": "2026-07-07", "minutes": 200 }),
            json!({ "worked_on": "2026-07-07", "minutes": 60, "kind": "overtime" }),
        ] {
            request
                .post(&format!("/api/workers/{worker}/time-entries"))
                .json(&body)
                .await
                .assert_status_ok();
        }
        let overtime = |listed: &Value| -> Vec<(String, i64)> {
            listed["overtime"]
                .as_array()
                .unwrap()
                .iter()
                .map(|d| {
                    (
                        d["worked_on"].as_str().unwrap().to_string(),
                        d["overtime_minutes"].as_i64().unwrap(),
                    )
                })
                .collect()
        };
        let monday = ("2026-07-06".to_string(), 0);
        let tuesday = ("2026-07-07".to_string(), 110);

        // Asked for alone, and with everything on one page.
        let base = format!("/api/workers/{worker}/time-entries");
        let alone: Value = request
            .get(&format!("{base}?from=2026-07-07&to=2026-07-07"))
            .await
            .json();
        assert_eq!(overtime(&alone), vec![tuesday.clone()]);
        let whole = request.get(&base).await;
        assert!(whole.headers().get("link").is_none(), "one page: no next");
        let whole: Value = whole.json();
        assert_eq!(whole["entries"].as_array().unwrap().len(), 4);
        assert_eq!(overtime(&whole), vec![monday.clone(), tuesday.clone()]);

        // A page of two: Monday's entry and Tuesday's first. Tuesday's figure is the whole day's.
        let first = request.get(&format!("{base}?limit=2")).await;
        let link = first
            .headers()
            .get("link")
            .and_then(|l| l.to_str().ok())
            .expect("more follow, and the page says so")
            .to_string();
        let first: Value = first.json();
        assert_eq!(first["entries"].as_array().unwrap().len(), 2);
        assert_eq!(overtime(&first), vec![monday, tuesday.clone()]);

        // The next page holds the rest of Tuesday, with the same figure, and ends the list.
        let cursor = &link[link.find("cursor=").unwrap() + 7..link.find('>').unwrap()];
        let second = request
            .get(&format!("{base}?limit=2&cursor={cursor}"))
            .await;
        assert!(second.headers().get("link").is_none(), "the last page");
        let second: Value = second.json();
        assert_eq!(second["entries"].as_array().unwrap().len(), 2);
        assert_eq!(overtime(&second), vec![tuesday]);
        let mut seen: Vec<&str> = first["entries"]
            .as_array()
            .unwrap()
            .iter()
            .chain(second["entries"].as_array().unwrap())
            .map(|e| e["pid"].as_str().unwrap())
            .collect();
        seen.sort_unstable();
        seen.dedup();
        assert_eq!(seen.len(), 4, "every entry once across the pages");

        // A limit over the most one request reads is refused, not silently lowered.
        assert_eq!(
            request
                .get(&format!("{base}?limit=1000"))
                .await
                .status_code(),
            422
        );
    })
    .await;
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
// Leave: annual over-balance 422; sick goes negative flagged;
// approval decrements the balance in-tx; the second approver loses;
// cancelling an approved request restores the balance.
async fn leave_balance_journey() {
    crate::requests::request_open(|request, _ctx| async move {
        let org = an_org();
        let worker = seed_worker!(&request, &org, "E-1002", None).await;
        activate!(&request, &worker).await;
        request
            .post(&format!("/api/workers/{worker}/leave-entitlements"))
            .json(&json!({ "kind": "annual", "year": 2026, "entitled_days": 5 }))
            .await
            .assert_status_ok();
        request
            .post(&format!("/api/workers/{worker}/leave-entitlements"))
            .json(&json!({ "kind": "sick", "year": 2026, "entitled_days": 2 }))
            .await
            .assert_status_ok();
        // Annual over balance: 6 days vs 5 ⇒ 422.
        let over = request
            .post(&format!("/api/workers/{worker}/leave-requests"))
            .json(&json!({ "kind": "annual", "start_on": "2026-08-03", "end_on": "2026-08-08" }))
            .await;
        assert_eq!(over.status_code(), 422);
        // Annual within balance.
        let annual: Value = request
            .post(&format!("/api/workers/{worker}/leave-requests"))
            .json(&json!({ "kind": "annual", "start_on": "2026-08-03", "end_on": "2026-08-07" }))
            .await
            .json();
        assert_eq!(annual["days"], 5);
        assert_eq!(annual["negative_balance"], false);
        // Sick beyond balance: allowed but flagged.
        let sick: Value = request
            .post(&format!("/api/workers/{worker}/leave-requests"))
            .json(&json!({ "kind": "sick", "start_on": "2026-09-01", "end_on": "2026-09-04" }))
            .await
            .json();
        assert_eq!(sick["negative_balance"], true);
        // Approve the annual request; balance drops to 0.
        let annual_pid = annual["pid"].as_str().unwrap();
        request
            .post(&format!("/api/leave-requests/{annual_pid}/approve"))
            .await
            .assert_status_ok();
        let balances: Value = request
            .get(&format!("/api/workers/{worker}/leave-entitlements"))
            .await
            .json();
        let annual_balance = balances
            .as_array()
            .unwrap()
            .iter()
            .find(|b| b["kind"] == "annual")
            .unwrap();
        assert_eq!(annual_balance["used_days"], 5);
        // The second decision on the same request is refused (the
        // race's loser sees the decided status).
        let second = request
            .post(&format!("/api/leave-requests/{annual_pid}/reject"))
            .await;
        assert_eq!(second.status_code(), 422, "already decided");
        // Cancelling the approved request restores the balance.
        request
            .post(&format!("/api/leave-requests/{annual_pid}/cancel"))
            .await
            .assert_status_ok();
        let balances: Value = request
            .get(&format!("/api/workers/{worker}/leave-entitlements"))
            .await
            .json();
        let annual_balance = balances
            .as_array()
            .unwrap()
            .iter()
            .find(|b| b["kind"] == "annual")
            .unwrap();
        assert_eq!(
            annual_balance["used_days"], 0,
            "cancel restores the balance"
        );
    })
    .await;
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
// Shifts: double-booking refused; assignment over approved leave
// refused; back-to-back shifts are fine.
async fn shift_conflicts() {
    crate::requests::request_open(|request, _ctx| async move {
        let org = an_org();
        let worker = seed_worker!(&request, &org, "E-1003", None).await;
        activate!(&request, &worker).await;
        let early: Value = request
            .post("/api/shifts")
            .json(&json!({
                "department": "engineering",
                "starts_at": "2026-07-06T08:00:00Z", "ends_at": "2026-07-06T16:00:00Z",
            }))
            .await
            .json();
        let overlapping: Value = request
            .post("/api/shifts")
            .json(&json!({
                "department": "engineering",
                "starts_at": "2026-07-06T15:00:00Z", "ends_at": "2026-07-06T23:00:00Z",
            }))
            .await
            .json();
        let late: Value = request
            .post("/api/shifts")
            .json(&json!({
                "department": "engineering",
                "starts_at": "2026-07-06T16:00:00Z", "ends_at": "2026-07-06T23:00:00Z",
            }))
            .await
            .json();
        // Assign the early shift; the overlapping one is refused; the
        // back-to-back one is fine.
        request
            .post(&format!(
                "/api/shifts/{}/assignments",
                early["pid"].as_str().unwrap()
            ))
            .json(&json!({ "worker_pid": worker }))
            .await
            .assert_status_ok();
        let double = request
            .post(&format!(
                "/api/shifts/{}/assignments",
                overlapping["pid"].as_str().unwrap()
            ))
            .json(&json!({ "worker_pid": worker }))
            .await;
        assert_eq!(double.status_code(), 422, "double booking refused");
        request
            .post(&format!(
                "/api/shifts/{}/assignments",
                late["pid"].as_str().unwrap()
            ))
            .json(&json!({ "worker_pid": worker }))
            .await
            .assert_status_ok();
        // Approved leave blocks a same-day assignment.
        request
            .post(&format!("/api/workers/{worker}/leave-entitlements"))
            .json(&json!({ "kind": "annual", "year": 2026, "entitled_days": 10 }))
            .await
            .assert_status_ok();
        let leave: Value = request
            .post(&format!("/api/workers/{worker}/leave-requests"))
            .json(&json!({ "kind": "annual", "start_on": "2026-07-10", "end_on": "2026-07-10" }))
            .await
            .json();
        request
            .post(&format!(
                "/api/leave-requests/{}/approve",
                leave["pid"].as_str().unwrap()
            ))
            .await
            .assert_status_ok();
        let on_leave_shift: Value = request
            .post("/api/shifts")
            .json(&json!({
                "department": "engineering",
                "starts_at": "2026-07-10T08:00:00Z", "ends_at": "2026-07-10T16:00:00Z",
            }))
            .await
            .json();
        let conflicted = request
            .post(&format!(
                "/api/shifts/{}/assignments",
                on_leave_shift["pid"].as_str().unwrap()
            ))
            .json(&json!({ "worker_pid": worker }))
            .await;
        assert_eq!(
            conflicted.status_code(),
            422,
            "assignment over approved leave refused"
        );
    })
    .await;
}

/// Working-time guardrails (WPM-R27): the 17-week 48-hour average over
/// recorded minutes and the 11-hour rest gap flag — advisory only, and
/// scoped by the department filter.
#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
async fn working_time_guardrails() {
    crate::requests::request_open(|request, _ctx| async move {
        let org = an_org();
        let heavy = seed_worker!(&request, &org, "WT-1", None).await;
        activate!(&request, &heavy).await;
        let light = seed_worker!(&request, &org, "WT-2", None).await;
        activate!(&request, &light).await;

        // 35 recorded 24-hour days inside the 17-week window ending
        // 2026-07-10 — 50 400 min, over the 48 960-min ceiling. Unapproved
        // on purpose: a safety signal must not wait for approval.
        let mut day = workforce_planning_management::dates::ymd(2026, 4, 1).unwrap();
        for _ in 0..35 {
            request
                .post(&format!("/api/workers/{heavy}/time-entries"))
                .json(&json!({ "worked_on": day, "minutes": 1440 }))
                .await
                .assert_status_ok();
            day += workforce_planning_management::dates::days(1);
        }
        // The light worker records one modest day.
        request
            .post(&format!("/api/workers/{light}/time-entries"))
            .json(&json!({ "worked_on": "2026-07-01", "minutes": 480 }))
            .await
            .assert_status_ok();

        // A 10-hour turnaround: 14:00-22:00 then 08:00-16:00 next day.
        for (starts, ends) in [
            ("2026-07-05T14:00:00Z", "2026-07-05T22:00:00Z"),
            ("2026-07-06T08:00:00Z", "2026-07-06T16:00:00Z"),
        ] {
            let shift: Value = request
                .post("/api/shifts")
                .json(&json!({ "department": "engineering", "starts_at": starts,
                               "ends_at": ends, "required_headcount": 1 }))
                .await
                .json();
            let shift_pid = shift["pid"].as_str().unwrap();
            request
                .post(&format!("/api/shifts/{shift_pid}/assignments"))
                .json(&json!({ "worker_pid": heavy }))
                .await
                .assert_status_ok();
        }

        // A worker flagged for rest alone still shows their (modest) total; a turnaround more than
        // 28 days from `as_of` is outside the window and flags no one.
        let rest_only = seed_worker!(&request, &org, "WT-3", None).await;
        activate!(&request, &rest_only).await;
        request
            .post(&format!("/api/workers/{rest_only}/time-entries"))
            .json(&json!({ "worked_on": "2026-07-02", "minutes": 600 }))
            .await
            .assert_status_ok();
        let far = seed_worker!(&request, &org, "WT-4", None).await;
        activate!(&request, &far).await;
        // The four work where a 17-week, 48-hour, 11-hour profile applies (a synthetic code).
        crate::requests::working_time_profile(
            &request,
            &org,
            "XW",
            (17, 2_880, 660),
            &[&heavy, &light, &rest_only, &far],
        )
        .await;
        for (who, starts, ends) in [
            (&rest_only, "2026-07-12T14:00:00Z", "2026-07-12T22:00:00Z"),
            (&rest_only, "2026-07-13T08:00:00Z", "2026-07-13T16:00:00Z"),
            (&far, "2026-09-05T14:00:00Z", "2026-09-05T22:00:00Z"),
            (&far, "2026-09-06T08:00:00Z", "2026-09-06T16:00:00Z"),
        ] {
            let shift: Value = request
                .post("/api/shifts")
                .json(&json!({ "department": "engineering", "starts_at": starts,
                               "ends_at": ends, "required_headcount": 1 }))
                .await
                .json();
            request
                .post(&format!(
                    "/api/shifts/{}/assignments",
                    shift["pid"].as_str().unwrap()
                ))
                .json(&json!({ "worker_pid": who }))
                .await
                .assert_status_ok();
        }

        let signals: Value = request
            .get("/api/workforce/working-time?as_of=2026-07-10")
            .await
            .json();
        assert!(signals["workers_checked"].as_u64().unwrap() >= 2);
        let flagged = signals["flagged"].as_array().unwrap();
        let row = flagged
            .iter()
            .find(|f| f["worker_pid"] == heavy.as_str())
            .expect("heavy worker flagged");
        assert_eq!(row["over_average"], true);
        assert_eq!(row["work_jurisdiction"], "XW");
        assert_eq!(row["limits"]["max_average_weekly_minutes"]["value"], 2_880);
        assert_eq!(row["limits"]["reference_weeks"]["from"][0]["code"], "XW");
        assert_eq!(row["limits"]["min_daily_rest_minutes"]["status"], "example");
        assert_eq!(row["average_weekly"]["numerator_minutes"], 50_400);
        assert_eq!(row["average_weekly"]["denominator_weeks"], 17);
        assert_eq!(row["rest_breaches"].as_array().unwrap().len(), 1);
        assert_eq!(row["rest_breaches"][0]["gap_minutes"], 600);
        assert!(
            !flagged.iter().any(|f| f["worker_pid"] == light.as_str()),
            "a modest week is not flagged"
        );
        let rest = flagged
            .iter()
            .find(|f| f["worker_pid"] == rest_only.as_str())
            .expect("a rest breach alone flags");
        assert_eq!(rest["over_average"], false);
        assert_eq!(rest["average_weekly"]["numerator_minutes"], 600);
        assert_eq!(rest["rest_breaches"][0]["gap_minutes"], 600);
        assert!(
            !flagged.iter().any(|f| f["worker_pid"] == far.as_str()),
            "a turnaround outside the 28-day window is not flagged"
        );
        // The department filter scopes the check.
        let scoped: Value = request
            .get("/api/workforce/working-time?department=finance&as_of=2026-07-10")
            .await
            .json();
        assert_eq!(scoped["workers_checked"], 0);
        assert!(scoped["flagged"].as_array().unwrap().is_empty());
    })
    .await;
}

/// The flagged row for `who` in the working-time view as of 2026-07-10, if any.
async fn flagged_as_of(request: &axa_test::TestServer, who: &str) -> Option<Value> {
    let signals: Value = request
        .get("/api/workforce/working-time?as_of=2026-07-10")
        .await
        .json();
    signals["flagged"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["worker_pid"] == who)
        .cloned()
}

/// The weekly rollup behind the working-time view (WPM-D96) and the window it answers over: a total
/// exactly at the ceiling is not flagged; a minute on the day the window starts (excluded) or the day
/// after `as_of` changes nothing; a minute on `as_of` (included) flags; deleting an entry unflags.
#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
async fn working_time_window_edges_and_rollup_follow_the_entries() {
    crate::requests::request_open(|request, ctx| async move {
        let org = an_org();
        let who = seed_worker!(&request, &org, "WT-EDGE", None).await;
        activate!(&request, &who).await;
        crate::requests::working_time_profile(&request, &org, "XW", (17, 2_880, 660), &[&who]).await;
        let record = |day: Date, minutes: i32| {
            let request = &request;
            let who = &who;
            async move {
                request
                    .post(&format!("/api/workers/{who}/time-entries"))
                    .json(&json!({ "worked_on": day, "minutes": minutes }))
                    .await
                    .assert_status_ok();
            }
        };
        // as_of 2026-07-10 → the window is the 119 days 2026-03-14 ..= 2026-07-10.
        let first = workforce_planning_management::dates::ymd(2026, 3, 14).unwrap();
        for n in 0..34 {
            record(first + workforce_planning_management::dates::days(n), 1440).await; // 48 960 = the ceiling
        }
        record(first - workforce_planning_management::dates::days(1), 5).await; // the day the window starts: excluded
        record(workforce_planning_management::dates::ymd(2026, 7, 11).unwrap(), 5).await; // after as_of: excluded
        assert!(flagged_as_of(&request, &who).await.is_none(), "exactly the ceiling is not over it");
        record(workforce_planning_management::dates::ymd(2026, 7, 10).unwrap(), 1).await;
        let row = flagged_as_of(&request, &who).await.expect("one more minute on as_of flags");
        assert_eq!(row["average_weekly"]["numerator_minutes"], 48_961);

        // The rollup equals the entries after an update, a soft delete, a restore and a hard delete.
        let rollup_matches = || async {
            let rows = sqlx::query("SELECT (SELECT COALESCE(SUM(minutes), 0) FROM time_entry_weeks)::bigint AS rolled,
                            (SELECT COALESCE(SUM(minutes), 0) FROM time_entries WHERE deleted_at IS NULL)::bigint AS entered,
                            (SELECT COUNT(*) FROM (
                                 SELECT worker_pid, date_trunc('week', worked_on)::date AS w, SUM(minutes) AS m
                                   FROM time_entries WHERE deleted_at IS NULL GROUP BY 1, 2
                                 EXCEPT SELECT worker_pid, week_start, minutes FROM time_entry_weeks) x)::bigint AS missing,
                            (SELECT COUNT(*) FROM (
                                 SELECT worker_pid, week_start, minutes FROM time_entry_weeks
                                 EXCEPT SELECT worker_pid, date_trunc('week', worked_on)::date, SUM(minutes)
                                   FROM time_entries WHERE deleted_at IS NULL GROUP BY 1, 2) y)::bigint AS extra").fetch_all(workforce_planning_management::db::pool(&ctx))
                .await
                .unwrap();
            let get = |c: &str| rows[0].try_get::<i64, _>(c).unwrap();
            assert_eq!((get("missing"), get("extra")), (0, 0), "rollup rows equal the entries");
            assert_eq!(get("rolled"), get("entered"));
        };
        rollup_matches().await;
        let sql = |s: String| {
            let db = workforce_planning_management::db::pool(&ctx).clone();
            async move { sqlx::raw_sql(sqlx::AssertSqlSafe(&*s)).execute(&db).await.unwrap() }
        };
        let pid = who.clone();
        sql(format!("UPDATE time_entries SET minutes = minutes + 60, worked_on = worked_on + 9 WHERE worker_pid = '{pid}' AND minutes = 1")).await;
        rollup_matches().await;
        sql(format!("UPDATE time_entries SET deleted_at = now() WHERE worker_pid = '{pid}' AND minutes = 61")).await;
        rollup_matches().await;
        assert!(flagged_as_of(&request, &who).await.is_none(), "with the extra entry deleted the total is the ceiling again");
        sql(format!("UPDATE time_entries SET deleted_at = NULL WHERE worker_pid = '{pid}' AND minutes = 61")).await;
        rollup_matches().await;
        sql(format!("DELETE FROM time_entries WHERE worker_pid = '{pid}' AND minutes = 5")).await;
        rollup_matches().await;
    })
    .await;
}

#[tokio::test]
#[serial_test::serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
async fn an_unassigned_shift_seat_and_an_ended_benefit_enrolment_leave_their_lists() {
    use serde_json::{Value, json};

    crate::requests::request_open(|request, _ctx| async move {
        let org = super::an_org();
        let tag = uuid::Uuid::new_v4().simple().to_string();
        let worker = super::seed_worker!(&request, &org, format!("UN-{tag}"), None).await;
        super::activate!(&request, &worker).await;

        // A shift seat, then unassigned: a second delete is a 404.
        let day = workforce_planning_management::dates::today() + workforce_planning_management::dates::days(30);
        let starts = (workforce_planning_management::dates::start_of_day(day) + jiff::SignedDuration::from_hours(9)).to_string();
        let ends = (workforce_planning_management::dates::start_of_day(day) + jiff::SignedDuration::from_hours(17)).to_string();
        let shift: Value = request
            .post("/api/shifts")
            .json(&json!({ "department": "engineering", "starts_at": starts, "ends_at": ends, "required_headcount": 1 }))
            .await
            .json();
        let shift = shift["pid"].as_str().unwrap().to_string();
        let seat: Value = request
            .post(&format!("/api/shifts/{shift}/assignments"))
            .json(&json!({ "worker_pid": worker }))
            .await
            .json();
        let seat = seat["pid"].as_str().unwrap().to_string();
        request.delete(&format!("/api/shift-assignments/{seat}")).await.assert_status_ok();
        assert_eq!(request.delete(&format!("/api/shift-assignments/{seat}")).await.status_code(), 404);

        // A benefit enrolment, then ended: it leaves the worker's list.
        let plan: Value = request
            .post("/api/benefit-plans")
            .json(&json!({ "name": format!("Plan {tag}"), "kind": "pension", "provider": "Demo Provider",
                           "worker_cost_minor": 100, "employer_cost_minor": 200, "currency": "GBP" }))
            .await
            .json();
        let enrolled: Value = request
            .post(&format!("/api/workers/{worker}/benefit-enrollments"))
            .json(&json!({ "plan_pid": plan["pid"], "starts_on": "2026-01-01" }))
            .await
            .json();
        let enrolment = enrolled["pid"].as_str().unwrap().to_string();
        let listed: Vec<Value> = request.get(&format!("/api/workers/{worker}/benefit-enrollments")).await.json();
        assert!(listed.iter().any(|e| e["pid"] == enrolment.as_str()));
        request.delete(&format!("/api/benefit-enrollments/{enrolment}")).await.assert_status_ok();
        let listed: Vec<Value> = request.get(&format!("/api/workers/{worker}/benefit-enrollments")).await.json();
        assert!(!listed.iter().any(|e| e["pid"] == enrolment.as_str()));
        assert_eq!(request.delete(&format!("/api/benefit-enrollments/{enrolment}")).await.status_code(), 404);
    })
    .await;
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
// The refusals of an entitlement and a shift, a rejected request, and the rota for one day with its assignments.
async fn entitlements_shifts_and_a_rejection_are_checked() {
    crate::requests::request_open(|request, _ctx| async move {
        let org = an_org();
        let worker = seed_worker!(&request, &org, format!("WF-{}", uuid::Uuid::new_v4().simple()), None).await;
        activate!(&request, &worker).await;
        let entitlements = format!("/api/workers/{worker}/leave-entitlements");
        for (year, days, why) in [(1800, 5, "year"), (2026, 400, "days")] {
            let r = request.post(&entitlements).json(&json!({ "kind": "annual", "year": year, "entitled_days": days })).await;
            assert_eq!(r.status_code(), 422, "{why}");
        }
        let good = json!({ "kind": "annual", "year": 2026, "entitled_days": 10 });
        request.post(&entitlements).json(&good).await.assert_status_ok();
        assert_eq!(request.post(&entitlements).json(&good).await.status_code(), 422, "already exists");

        // A pending request is rejected.
        let asked: Value = request
            .post(&format!("/api/workers/{worker}/leave-requests"))
            .json(&json!({ "kind": "annual", "start_on": "2026-10-05", "end_on": "2026-10-06" }))
            .await
            .json();
        let rejected = request.post(&format!("/api/leave-requests/{}/reject", asked["pid"].as_str().unwrap())).await;
        assert_eq!(rejected.status_code(), 200, "{}", rejected.text());

        // Shifts: ending before starting, and no headcount, are refused; the day's rota lists a shift and who is on it.
        for (body, why) in [
            (json!({ "department": "engineering", "starts_at": "2026-07-07T16:00:00Z", "ends_at": "2026-07-07T08:00:00Z" }), "ends first"),
            (json!({ "department": "engineering", "starts_at": "2026-07-07T08:00:00Z", "ends_at": "2026-07-07T16:00:00Z", "required_headcount": 0 }), "no headcount"),
        ] {
            assert_eq!(request.post("/api/shifts").json(&body).await.status_code(), 422, "{why}");
        }
        let department = format!("wf-{}", uuid::Uuid::new_v4().simple());
        let shift: Value = request
            .post("/api/shifts")
            .json(&json!({ "department": department, "starts_at": "2026-07-08T08:00:00Z", "ends_at": "2026-07-08T16:00:00Z" }))
            .await
            .json();
        request
            .post(&format!("/api/shifts/{}/assignments", shift["pid"].as_str().unwrap()))
            .json(&json!({ "worker_pid": worker }))
            .await
            .assert_status_ok();
        let rota: Value = request.get(&format!("/api/shifts?department={department}&date=2026-07-08")).await.json();
        let rota = rota.as_array().unwrap();
        assert_eq!(rota.len(), 1, "{rota:?}");
        assert_eq!(rota[0]["assignments"].as_array().map(Vec::len), Some(1), "{rota:?}");
        let other_day: Value = request.get(&format!("/api/shifts?department={department}&date=2026-07-09")).await.json();
        assert_eq!(other_day.as_array().map(Vec::len), Some(0));
    })
    .await;
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
// WPM-T711: leave approved after an assignment leaves the assignment in place, and the rota shows the seat as not
// covered: the person is "not available" (never why), and the shift counts a gap. Cancelling the leave closes it.
// Sickness approval proceeds. In the other order the assignment is refused, as before. A duty that ends at midnight
// and leave from the next day are back to back.
async fn leave_approved_after_assignment_shows_as_a_gap() {
    crate::requests::request_open(|request, _ctx| async move {
        let org = an_org();
        let first = seed_worker!(&request, &org, "E-1011", None).await;
        let second = seed_worker!(&request, &org, "E-1012", None).await;
        for worker in [&first, &second] {
            activate!(&request, worker).await;
        }
        request
            .post(&format!("/api/workers/{first}/leave-entitlements"))
            .json(&json!({ "kind": "annual", "year": 2026, "entitled_days": 20 }))
            .await
            .assert_status_ok();
        let department = format!("gap-{}", uuid::Uuid::new_v4().simple());
        let shift = |starts_at: &'static str, ends_at: &'static str| {
            let (request, department) = (&request, department.clone());
            async move {
                let made: Value = request
                    .post("/api/shifts")
                    .json(&json!({ "department": department, "starts_at": starts_at, "ends_at": ends_at,
                                   "required_headcount": 2 }))
                    .await
                    .json();
                made["pid"].as_str().unwrap().to_string()
            }
        };
        let assign = |shift: String, worker: String| {
            let request = &request;
            async move {
                request
                    .post(&format!("/api/shifts/{shift}/assignments"))
                    .json(&json!({ "worker_pid": worker }))
                    .await
            }
        };
        let leave = |worker: String, kind: &'static str, start: &'static str, end: &'static str| {
            let request = &request;
            async move {
                let asked: Value = request
                    .post(&format!("/api/workers/{worker}/leave-requests"))
                    .json(&json!({ "kind": kind, "start_on": start, "end_on": end }))
                    .await
                    .json();
                asked["pid"].as_str().expect("a leave request").to_string()
            }
        };
        let rota = |date: &'static str| {
            let (request, department) = (&request, department.clone());
            async move {
                let rows: Value = request
                    .get(&format!("/api/shifts?department={department}&date={date}"))
                    .await
                    .json();
                rows.as_array().unwrap()[0].clone()
            }
        };
        let available = |row: &Value, worker: &str| {
            row["assignments"]
                .as_array()
                .unwrap()
                .iter()
                .find(|a| a["worker_pid"] == worker)
                .map(|a| a["available"].clone())
        };

        // Assignment first, then annual leave over the day: the approval goes through.
        let day_shift = shift("2026-07-14T08:00:00Z", "2026-07-14T16:00:00Z").await;
        for worker in [&first, &second] {
            assign(day_shift.clone(), worker.clone()).await.assert_status_ok();
        }
        let before = rota("2026-07-14").await;
        assert_eq!(before["cover"], json!({ "assigned": 2, "available": 2, "gap": 0 }));
        let annual = leave(first.clone(), "annual", "2026-07-14", "2026-07-15").await;
        request
            .post(&format!("/api/leave-requests/{annual}/approve"))
            .await
            .assert_status_ok();
        let after = rota("2026-07-14").await;
        assert_eq!(after["cover"], json!({ "assigned": 2, "available": 1, "gap": 1 }), "{after}");
        assert_eq!(available(&after, &first), Some(json!(false)), "the assignment is kept and says so");
        assert_eq!(available(&after, &second), Some(json!(true)));
        let text = after.to_string();
        assert!(
            !text.contains("annual") && !text.contains("kind") && !text.contains("2026-07-15"),
            "neither the kind of leave nor its dates: {text}"
        );

        // Cancelling the leave closes the gap; the assignment was never touched.
        request
            .post(&format!("/api/leave-requests/{annual}/cancel"))
            .await
            .assert_status_ok();
        let restored = rota("2026-07-14").await;
        assert_eq!(restored["cover"], json!({ "assigned": 2, "available": 2, "gap": 0 }));
        assert_eq!(
            restored["assignments"].as_array().unwrap().len(),
            before["assignments"].as_array().unwrap().len()
        );

        // Sickness reported for a day someone is on the rota is approved all the same, and the seat shows as a gap.
        let sick = leave(second.clone(), "sick", "2026-07-14", "2026-07-14").await;
        let approved = request.post(&format!("/api/leave-requests/{sick}/approve")).await;
        assert_eq!(approved.status_code(), 200, "{}", approved.text());
        let sick_day = rota("2026-07-14").await;
        assert_eq!(sick_day["cover"]["gap"], 1);
        assert_eq!(available(&sick_day, &second), Some(json!(false)));
        assert!(!sick_day.to_string().contains("sick"), "{sick_day}");

        // The other order: leave first, then the assignment is refused, without saying why.
        let later = leave(first.clone(), "annual", "2026-07-21", "2026-07-21").await;
        request
            .post(&format!("/api/leave-requests/{later}/approve"))
            .await
            .assert_status_ok();
        let on_leave_day = shift("2026-07-21T08:00:00Z", "2026-07-21T16:00:00Z").await;
        let refused = assign(on_leave_day, first.clone()).await;
        assert_eq!(refused.status_code(), 422);
        assert!(!refused.text().contains("annual"), "{}", refused.text());

        // Back to back: a duty that ends at midnight as the leave day begins is not in conflict, and its seat is covered.
        let evening = shift("2026-07-20T16:00:00Z", "2026-07-21T00:00:00Z").await;
        let allowed = assign(evening, first.clone()).await;
        assert_eq!(allowed.status_code(), 200, "{}", allowed.text());
        let evening_row = rota("2026-07-20").await;
        assert_eq!(available(&evening_row, &first), Some(json!(true)));
        assert_eq!(evening_row["cover"], json!({ "assigned": 1, "available": 1, "gap": 1 }));
    })
    .await;
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
// WPM-R6, WPM-T711. Commit sickness approval during the assignment, on either side of its leave check.
async fn concurrent_sickness_approval_never_leaves_a_seat_covered() {
    crate::requests::request_open(|request, ctx| async move {
        let worker = seed_worker!(&request, &an_org(), "E-1013", None).await;
        activate!(&request, &worker).await;
        for (day, checked) in [("2026-08-10", false), ("2026-08-11", true)] {
            let department = format!("gap-{}", uuid::Uuid::new_v4().simple());
            let shift: Value = request
                .post("/api/shifts")
                .json(&json!({
                    "department": department, "required_headcount": 1,
                    "starts_at": format!("{day}T08:00:00Z"), "ends_at": format!("{day}T16:00:00Z"),
                }))
                .await
                .json();
            let shift = shift["pid"].as_str().unwrap();
            let leave: Value = request
                .post(&format!("/api/workers/{worker}/leave-requests"))
                .json(&json!({"kind": "sick", "start_on": day, "end_on": day}))
                .await
                .json();
            let leave = leave["pid"]
                .as_str()
                .unwrap_or_else(|| panic!("expected a leave request, got {leave}"));

            let mut tx = workforce_planning_management::db::pool(&ctx)
                .begin()
                .await
                .unwrap();
            if checked {
                // Allow the availability check, but hold the INSERT that follows it.
                sqlx::query("LOCK TABLE shift_assignments IN SHARE MODE")
                    .execute(&mut *tx)
                    .await
                    .unwrap();
            } else {
                // The assignment locks the worker before it checks for leave.
                sqlx::query("SELECT id FROM workers WHERE pid = $1 FOR UPDATE")
                    .bind(worker.parse::<uuid::Uuid>().unwrap())
                    .execute(&mut *tx)
                    .await
                    .unwrap();
            }
            let assign = request
                .post(&format!("/api/shifts/{shift}/assignments"))
                .json(&json!({"worker_pid": worker}));
            let (assigned, ()) = tokio::join!(assign, async {
                super::wait_for_blocked_clients(&mut tx, 1).await;
                request
                    .post(&format!("/api/leave-requests/{leave}/approve"))
                    .await
                    .assert_status_ok();
                tx.commit().await.unwrap();
            });
            assert_eq!(
                assigned.status_code(),
                if checked { 200 } else { 422 },
                "{}",
                assigned.text()
            );
            let url = format!("/api/shifts?department={department}&date={day}");
            let board: Value = request.get(&url).await.json();
            for text in [assigned.text(), board.to_string()] {
                assert!(!text.contains("sick") && !text.contains(leave), "{text}");
            }
            let seats = usize::from(checked);
            assert_eq!(
                board[0]["cover"],
                json!({"assigned": seats, "available": 0, "gap": 1})
            );
            assert_eq!(board[0]["assignments"].as_array().unwrap().len(), seats);
            if checked {
                assert_eq!(
                    board[0]["assignments"][0]["pid"],
                    assigned.json::<Value>()["pid"]
                );
                assert_eq!(board[0]["assignments"][0]["available"], false);
            }
            request
                .post(&format!("/api/leave-requests/{leave}/cancel"))
                .await
                .assert_status_ok();
            let restored: Value = request.get(&url).await.json();
            assert_eq!(
                restored[0]["cover"],
                json!({"assigned": seats, "available": seats, "gap": usize::from(!checked)})
            );
        }
    })
    .await;
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
// WPM-T710: the rota is asked for by a window of days and read a page at a time. A night shift that began the evening
// before the window is in it; one that ended exactly as the window opens, and one that starts the day after it closes,
// are not; two shifts that start together keep their order across pages; nothing is cut off without a next link.
async fn the_rota_window_holds_every_shift_in_it_a_page_at_a_time() {
    crate::requests::request_open(|request, _ctx| async move {
        let department = format!("rota-{}", uuid::Uuid::new_v4().simple());
        let mut made = std::collections::BTreeMap::new();
        for (name, starts_at, ends_at) in [
            ("ended-at-midnight", "2026-07-09T16:00:00Z", "2026-07-10T00:00:00Z"),
            ("under-way", "2026-07-09T22:00:00Z", "2026-07-10T06:00:00Z"),
            ("day-a", "2026-07-10T08:00:00Z", "2026-07-10T16:00:00Z"),
            ("day-b", "2026-07-10T08:00:00Z", "2026-07-10T16:00:00Z"),
            ("last-minute", "2026-07-11T23:00:00Z", "2026-07-12T07:00:00Z"),
            ("day-after", "2026-07-12T00:00:00Z", "2026-07-12T08:00:00Z"),
        ] {
            let shift: Value = request
                .post("/api/shifts")
                .json(&json!({ "department": department, "starts_at": starts_at, "ends_at": ends_at }))
                .await
                .json();
            made.insert(shift["pid"].as_str().unwrap().to_string(), name);
        }
        let names = |rows: &Value| -> Vec<&str> {
            rows.as_array()
                .unwrap()
                .iter()
                .map(|row| made[row["shift"]["pid"].as_str().unwrap()])
                .collect()
        };
        let base = format!("/api/shifts?department={department}&from=2026-07-10&to=2026-07-11");
        let whole = request.get(&base).await;
        assert!(whole.headers().get("link").is_none(), "one page: no next");
        let whole: Value = whole.json();
        let in_window = names(&whole);
        assert_eq!(in_window.len(), 4, "{in_window:?}");
        assert_eq!(in_window[0], "under-way");
        assert_eq!(in_window[3], "last-minute");
        assert!(in_window[1..3].contains(&"day-a") && in_window[1..3].contains(&"day-b"), "{in_window:?}");

        // A page of one at a time, following the link: the same four, in the same order, each once.
        let mut url = format!("{base}&limit=1");
        let mut paged = Vec::new();
        loop {
            let page = request.get(&url).await;
            assert_eq!(page.status_code(), 200, "{}", page.text());
            let next = page
                .headers()
                .get("link")
                .and_then(|l| l.to_str().ok())
                .map(|link| link[link.find("cursor=").unwrap() + 7..link.find('>').unwrap()].to_string());
            let rows: Value = page.json();
            assert!(rows.as_array().unwrap().len() <= 1, "the limit holds");
            paged.extend(names(&rows).into_iter().map(str::to_string));
            match next {
                Some(cursor) => url = format!("{base}&limit=1&cursor={cursor}"),
                None => break,
            }
            assert!(paged.len() <= 6, "the pages end");
        }
        assert_eq!(paged, in_window);

        // An open-ended window, as the shift board asks: from a day on, with no end.
        let onward: Value = request
            .get(&format!("/api/shifts?department={department}&from=2026-07-12"))
            .await
            .json();
        assert_eq!(names(&onward), vec!["last-minute", "day-after"]);
        // A window that ends before it starts is refused.
        let backwards = request
            .get(&format!("/api/shifts?department={department}&from=2026-07-11&to=2026-07-10"))
            .await;
        assert_eq!(backwards.status_code(), 422);
    })
    .await;
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
// The approver's list is one call, a page at a time, with the name of who asked; a decided request leaves it (WPM-R306).
async fn pending_leave_is_one_paged_call_with_the_name() {
    crate::requests::request_open(|request, _ctx| async move {
        let org = an_org();
        let mut asked = Vec::new();
        for number in ["E-6001", "E-6002"] {
            let worker = seed_worker!(&request, &org, number, None).await;
            activate!(&request, &worker).await;
            request
                .post(&format!("/api/workers/{worker}/leave-entitlements"))
                .json(&json!({ "kind": "annual", "year": 2026, "entitled_days": 10 }))
                .await
                .assert_status_ok();
            let made: Value = request
                .post(&format!("/api/workers/{worker}/leave-requests"))
                .json(
                    &json!({ "kind": "annual", "start_on": "2026-08-03", "end_on": "2026-08-04" }),
                )
                .await
                .json();
            asked.push((worker, made["pid"].as_str().unwrap().to_string()));
        }
        // One at a time, following the link, until both are seen.
        let mut seen = Vec::new();
        let mut url = "/api/leave-requests?limit=1".to_string();
        for _ in 0..200 {
            let page = request.get(&url).await;
            assert_eq!(page.status_code(), 200, "{}", page.text());
            let rows: Vec<Value> = page.json();
            assert!(rows.len() <= 1, "the limit holds");
            for row in &rows {
                assert_eq!(row["status"], "requested");
                assert!(
                    row["worker_display_name"].is_string(),
                    "the name comes with the row"
                );
                seen.push(row["pid"].as_str().unwrap().to_string());
            }
            match page.headers().get("link").and_then(|l| l.to_str().ok()) {
                Some(link) => {
                    let cursor = &link[link.find("cursor=").unwrap() + 7..link.find('>').unwrap()];
                    url = format!("/api/leave-requests?limit=1&cursor={cursor}");
                }
                None => break,
            }
        }
        for (_, pid) in &asked {
            assert!(seen.contains(pid), "{pid} is in the list");
        }
        // A decision takes it out of the pending list and into the decided one.
        let (_, first) = &asked[0];
        request
            .post(&format!("/api/leave-requests/{first}/approve"))
            .await
            .assert_status_ok();
        let pending: Vec<Value> = request.get("/api/leave-requests?limit=500").await.json();
        assert!(pending.iter().all(|r| r["pid"] != first.as_str()));
        let approved: Vec<Value> = request
            .get("/api/leave-requests?status=approved&limit=500")
            .await
            .json();
        assert!(approved.iter().any(|r| r["pid"] == first.as_str()));
        let bad = request.get("/api/leave-requests?status=nonsense").await;
        assert_eq!(bad.status_code(), 422);
    })
    .await;
}

/// Request leave for a worker and return its id.
async fn ask_leave(request: &axa_test::TestServer, worker: &str, start: &str, end: &str) -> String {
    let asked: Value = request
        .post(&format!("/api/workers/{worker}/leave-requests"))
        .json(&json!({ "kind": "sick", "start_on": start, "end_on": end }))
        .await
        .json();
    asked["pid"].as_str().unwrap().to_string()
}

/// The days the worker's one entitlement says are used.
async fn used_days(request: &axa_test::TestServer, worker: &str) -> i64 {
    let balances: Value = request
        .get(&format!("/api/workers/{worker}/leave-entitlements"))
        .await
        .json();
    balances[0]["used_days"].as_i64().unwrap()
}

// WPM-R5 (WPM-T702): leave approved before the year's entitlement is granted is counted when it is granted, and a cancellation
// before or after the grant never leaves a balance below nothing.
#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
async fn leave_approved_before_its_grant_is_counted_and_cancels_cleanly() {
    crate::requests::request_open(|request, _ctx| async move {
        let org = an_org();
        let worker = seed_worker!(&request, &org, "E-1702", None).await;
        activate!(&request, &worker).await;
        let kept = ask_leave(&request, &worker, "2026-02-02", "2026-02-04").await;
        let dropped = ask_leave(&request, &worker, "2026-03-02", "2026-03-03").await;
        for pid in [&kept, &dropped] {
            request
                .post(&format!("/api/leave-requests/{pid}/approve"))
                .await
                .assert_status_ok();
        }
        // Cancelled before the grant: nothing to count.
        request
            .post(&format!("/api/leave-requests/{dropped}/cancel"))
            .await
            .assert_status_ok();
        request
            .post(&format!("/api/workers/{worker}/leave-entitlements"))
            .json(&json!({ "kind": "sick", "year": 2026, "entitled_days": 10 }))
            .await
            .assert_status_ok();
        assert_eq!(
            used_days(&request, &worker).await,
            3,
            "the approved days, not the cancelled ones"
        );
        let later = ask_leave(&request, &worker, "2026-04-06", "2026-04-07").await;
        request
            .post(&format!("/api/leave-requests/{later}/approve"))
            .await
            .assert_status_ok();
        assert_eq!(used_days(&request, &worker).await, 5);
        // Cancelled after the grant: the days approved before it come back too, to nothing and no further.
        for pid in [&kept, &later] {
            request
                .post(&format!("/api/leave-requests/{pid}/cancel"))
                .await
                .assert_status_ok();
        }
        assert_eq!(used_days(&request, &worker).await, 0);
    })
    .await;
}

// WPM-R5 (WPM-T703): the flag says what the balance was when the leave was approved, not when it was asked for.
#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
async fn the_negative_balance_flag_is_set_when_the_leave_is_approved() {
    crate::requests::request_open(|request, _ctx| async move {
        let org = an_org();
        let worker = seed_worker!(&request, &org, "E-1703", None).await;
        activate!(&request, &worker).await;
        request
            .post(&format!("/api/workers/{worker}/leave-entitlements"))
            .json(&json!({ "kind": "sick", "year": 2026, "entitled_days": 2 }))
            .await
            .assert_status_ok();
        // Each fits the balance when asked for; together they do not.
        let first = ask_leave(&request, &worker, "2026-05-04", "2026-05-05").await;
        let second = ask_leave(&request, &worker, "2026-06-01", "2026-06-02").await;
        let mut flags = Vec::new();
        for pid in [&first, &second] {
            let decided: Value = request
                .post(&format!("/api/leave-requests/{pid}/approve"))
                .await
                .json();
            flags.push(decided["negative_balance"].as_bool().unwrap());
        }
        assert_eq!(flags, [false, true]);
        let listed: Value = request
            .get(&format!("/api/workers/{worker}/leave-requests"))
            .await
            .json();
        let listed: Vec<bool> = listed
            .as_array()
            .unwrap()
            .iter()
            .map(|l| l["negative_balance"].as_bool().unwrap())
            .collect();
        assert_eq!(listed, [false, true], "a later list agrees");
    })
    .await;
}

// WPM-R4, WPM-R315 (WPM-T704, WPM-T729): worked time cannot be recorded before it is worked, and "today" is the date in the
// time zone the entry names, or UTC when it names none. One organization's workers may be in several zones.
#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
async fn a_future_dated_time_entry_is_refused() {
    crate::requests::request_open(|request, _ctx| async move {
        let org = an_org();
        let worker = seed_worker!(&request, &org, "E-1704", None).await;
        activate!(&request, &worker).await;
        let url = format!("/api/workers/{worker}/time-entries");
        let today_in = |zone: &str| {
            jiff::Timestamp::now()
                .to_zoned_datetime(jiff::tz::TimeZone::get(zone).unwrap())
                .date()
        };
        let tomorrow = |day: Date| day + workforce_planning_management::dates::days(1);
        // Fourteen hours ahead of UTC and twelve behind: never on the same date as each other.
        for zone in [Some("Pacific/Kiritimati"), Some("Etc/GMT+12"), None] {
            let today = today_in(zone.unwrap_or("UTC"));
            let entry = |day: Date| json!({ "worked_on": day.to_string(), "minutes": 60, "time_zone": zone });
            let refused = request.post(&url).json(&entry(tomorrow(today))).await;
            assert_eq!(refused.status_code(), 422, "tomorrow in {zone:?} is refused");
            request.post(&url).json(&entry(today)).await.assert_status_ok();
        }
        for bad in ["Mars/Olympus", "+12:00", "localtime", "Etc/Unknown", ""] {
            let refused = request
                .post(&url)
                .json(&json!({ "worked_on": "2026-07-06", "minutes": 60, "time_zone": bad }))
                .await;
            assert_eq!(refused.status_code(), 422, "{bad:?} is not a time zone");
        }
        // The zone is stored by its IANA name, whatever case it was sent in; a refusal stored nothing.
        request
            .post(&url)
            .json(&json!({ "worked_on": "2026-07-07", "minutes": 60, "time_zone": "pacific/auckland" }))
            .await
            .assert_status_ok();
        let listed: Value = request.get(&url).await.json();
        let entries = listed["entries"].as_array().unwrap();
        assert_eq!(entries.len(), 4, "the three of today and the one in July");
        assert_eq!(entries[0]["time_zone"], "Pacific/Auckland");
        let mut zones: Vec<&str> = entries.iter().map(|e| e["time_zone"].as_str().unwrap_or("-")).collect();
        zones.sort_unstable();
        assert_eq!(zones, ["-", "Etc/GMT+12", "Pacific/Auckland", "Pacific/Kiritimati"]);
    })
    .await;
}

// WPM-R283 (WPM-T737): leave reasons are bounded by 500 Unicode scalar values after trimming,
// so 500 CJK, supplementary, or combining-mark scalar values succeed while 501 fail with 422.
#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
async fn leave_reason_accepts_500_unicode_scalar_values_and_refuses_501() {
    crate::requests::request_open(|request, _ctx| async move {
        let org = an_org();
        let worker = seed_worker!(&request, &org, "E-1737", None).await;
        activate!(&request, &worker).await;
        let url = format!("/api/workers/{worker}/leave-requests");

        // A day each, because leave does not overlap (WPM-R325).
        for (day, sample) in [
            ("2026-08-03", "a".repeat(500)),
            ("2026-08-04", "界".repeat(500)),
            ("2026-08-05", "🙂".repeat(500)),
            ("2026-08-06", "e\u{0301}".repeat(250)),
        ] {
            request
                .post(&url)
                .json(&json!({
                    "kind": "unpaid",
                    "start_on": day,
                    "end_on": day,
                    "reason": format!("  {sample}  "),
                }))
                .await
                .assert_status_ok();
        }

        let over = request
            .post(&url)
            .json(&json!({
                "kind": "unpaid",
                "start_on": "2026-08-07",
                "end_on": "2026-08-07",
                "reason": "界".repeat(501),
            }))
            .await;
        assert_eq!(over.status_code(), 422, "{}", over.text());
        assert!(over.text().contains("500 characters"), "{}", over.text());
    })
    .await;
}

// WPM-R325 (WPM-T770): no day of leave is asked for, or approved, twice.
#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
async fn leave_does_not_overlap_the_same_persons_other_leave() {
    crate::requests::request_open(|request, ctx| async move {
        let org = an_org();
        let worker = seed_worker!(&request, &org, "E-1770", None).await;
        activate!(&request, &worker).await;
        let url = format!("/api/workers/{worker}/leave-requests");
        let ask = |kind: &str, from: &str, to: &str| {
            request
                .post(&url)
                .json(&json!({ "kind": kind, "start_on": from, "end_on": to }))
        };
        let first: Value = ask("sick", "2026-08-03", "2026-08-07").await.json();
        let first = first["pid"].as_str().unwrap().to_string();
        // One shared day is enough, whatever the kind; the refusal gives the dates and the request, not the kind.
        for (kind, from, to) in [
            ("sick", "2026-08-03", "2026-08-07"),
            ("unpaid", "2026-08-07", "2026-08-10"),
            ("unpaid", "2026-08-01", "2026-08-03"),
            ("unpaid", "2026-08-05", "2026-08-05"),
        ] {
            let refused = ask(kind, from, to).await;
            assert_eq!(refused.status_code(), 422, "{from} to {to}");
            let text = refused.text();
            assert!(
                text.contains("requested from 2026-08-03 to 2026-08-07") && text.contains(&first),
                "{text}"
            );
            assert!(!text.contains("sick"), "the kind is not told: {text}");
        }
        // The days before and after are free, and so are another person's.
        ask("unpaid", "2026-08-08", "2026-08-08").await.assert_status_ok();
        ask("unpaid", "2026-08-02", "2026-08-02").await.assert_status_ok();
        let other = seed_worker!(&request, &org, "E-1771", None).await;
        activate!(&request, &other).await;
        ask_leave(&request, &other, "2026-08-03", "2026-08-07").await;
        // Approved leave blocks too; rejected or cancelled leave does not.
        request
            .post(&format!("/api/leave-requests/{first}/approve"))
            .await
            .assert_status_ok();
        assert_eq!(ask("unpaid", "2026-08-05", "2026-08-05").await.status_code(), 422);
        // A pair from before the check: the second is not approved while the first stands.
        let earlier: uuid::Uuid = sqlx::query_scalar(
            "INSERT INTO leave_requests (pid, worker_pid, kind, start_on, end_on, days, status, negative_balance)
             VALUES (gen_random_uuid(), $1::uuid, 'sick', '2026-08-06', '2026-08-09', 4, 'requested', false) RETURNING pid",
        )
        .bind(&worker)
        .fetch_one(workforce_planning_management::db::pool(&ctx))
        .await
        .unwrap();
        let approve = format!("/api/leave-requests/{earlier}/approve");
        let refused = request.post(&approve).await;
        assert_eq!(refused.status_code(), 422);
        assert!(refused.text().contains("approved from 2026-08-03"), "{}", refused.text());
        request
            .post(&format!("/api/leave-requests/{first}/cancel"))
            .await
            .assert_status_ok();
        request.post(&approve).await.assert_status_ok();
        ask("unpaid", "2026-08-04", "2026-08-05").await.assert_status_ok();
    })
    .await;
}
