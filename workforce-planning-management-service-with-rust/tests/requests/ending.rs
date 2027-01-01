//! Ending employment has a last day, and settles in one transaction what is still open: shifts, benefit enrolments and posts (WPM-R323).
use serde_json::{Value, json};
use serial_test::serial;
use workforce_planning_management::dates::{days, today};

use super::{activate, an_org, seed_worker};

/// One text or count from the database.
async fn one(ctx: &axa::AppContext, sql: String) -> String {
    sqlx::query_scalar::<_, String>(sqlx::AssertSqlSafe(format!(
        "SELECT COALESCE(({sql})::text, '')"
    )))
    .fetch_one(workforce_planning_management::db::pool(ctx))
    .await
    .unwrap()
}

async fn set(ctx: &axa::AppContext, sql: String) {
    sqlx::raw_sql(sqlx::AssertSqlSafe(sql))
        .execute(workforce_planning_management::db::pool(ctx))
        .await
        .unwrap();
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
async fn ending_employment_settles_what_is_open_from_the_day_after_the_last() {
    crate::requests::request_open(|request, ctx| async move {
        let org = an_org();
        let leaver = seed_worker!(&request, &org, "END-1", None).await;
        activate!(&request, &leaver).await;
        let last_day = today() - days(3);
        let post = |path: String, body: Value| {
            let request = &request;
            async move {
                let answer = request.post(&path).json(&body).await;
                (answer.status_code().as_u16(), answer.text())
            }
        };
        let pid = |answer: (u16, String)| {
            assert_eq!(answer.0, 200, "{}", answer.1);
            serde_json::from_str::<Value>(&answer.1).unwrap()["pid"].as_str().unwrap().to_string()
        };

        // A shift that starts on the last day and ends on the next, one that starts the next day, and one still to come.
        let mut assigned = Vec::new();
        let mut shifts = Vec::new();
        for (start, from, end, to) in [
            (last_day, "22:00", last_day + days(1), "06:00"),
            (last_day + days(1), "08:00", last_day + days(1), "16:00"),
            (today() + days(9), "08:00", today() + days(9), "16:00"),
        ] {
            let shift = pid(post("/api/shifts".into(), json!({ "department": "engineering", "starts_at": format!("{start}T{from}:00Z"), "ends_at": format!("{end}T{to}:00Z") })).await);
            assigned.push(pid(post(format!("/api/shifts/{shift}/assignments"), json!({ "worker_pid": leaver })).await));
            shifts.push(shift);
        }
        // An enrolment with no end, one that ended before, and one not begun.
        let mut enrolled = Vec::new();
        let mut plans = Vec::new();
        for (name, starts_on, ends_on) in [
            ("Pension", "2026-01-05".to_string(), None),
            ("Gym", "2026-01-05".to_string(), Some("2026-02-01")),
            ("Health", (today() + days(5)).to_string(), None),
        ] {
            let plan = pid(post("/api/benefit-plans".into(), json!({ "name": name, "kind": "health", "provider": "Test", "currency": "GBP", "worker_cost_minor": 0, "employer_cost_minor": 0 })).await);
            enrolled.push(pid(post(format!("/api/workers/{leaver}/benefit-enrollments"), json!({ "plan_pid": plan, "starts_on": starts_on, "ends_on": ends_on })).await));
            plans.push(plan);
        }
        // Two posts: one approved, and one filled.
        let mut posts = Vec::new();
        for _ in 0..2 {
            let seat = pid(post("/api/positions".into(), json!({ "organization_ref": org, "cost_centre": "CC-END", "title": "Engineer", "budget_fte_percent": 100, "funding_kind": "core" })).await);
            assert_eq!(post(format!("/api/positions/{seat}/status"), json!({ "to": "approved" })).await.0, 200);
            // Held since the first day: the API would date it today, after the last day.
            set(&ctx, format!("UPDATE positions SET holder_worker_pid = '{leaver}' WHERE pid = '{seat}'")).await;
            set(&ctx, format!("INSERT INTO position_holders (position_pid, organization_ref, worker_pid, started_on) VALUES ('{seat}', '{org}', '{leaver}', '2026-01-05')")).await;
            posts.push(seat);
        }
        set(&ctx, format!("UPDATE positions SET state = 'filled' WHERE pid = '{}'", posts[1])).await;

        // The leaver record says the last day.
        assert_eq!(post(format!("/api/workers/{leaver}/movements"), json!({ "kind": "leaver", "effective_on": last_day, "reason": "resignation" })).await.0, 200);
        let status = |body: Value| post(format!("/api/workers/{leaver}/status"), body);
        let (code, text) = status(json!({ "to": "offboarding", "last_day": last_day })).await;
        assert_eq!(code, 422, "only an ending has a last day: {text}");
        assert_eq!(status(json!({ "to": "offboarding" })).await.0, 200);

        // Refused, and nothing is settled: a day still to come, and one before the first day.
        for (day, why) in [(today() + days(1), "still to come"), (jiff::civil::date(2026, 1, 4), "before the first day")] {
            let (code, text) = status(json!({ "to": "terminated", "last_day": day })).await;
            assert_eq!(code, 422, "{text}");
            assert!(text.contains(why), "{text}");
        }
        let live = |table: &str| format!("SELECT count(*) FROM {table} WHERE worker_pid = '{leaver}' AND deleted_at IS NULL");
        assert_eq!(one(&ctx, live("shift_assignments")).await, "3");
        assert_eq!(one(&ctx, live("benefit_enrollments")).await, "3");
        assert_eq!(one(&ctx, format!("SELECT status FROM workers WHERE pid = '{leaver}'")).await, "offboarding");

        let (code, text) = status(json!({ "to": "terminated" })).await;
        assert_eq!(code, 200, "{text}");
        let ended: Value = serde_json::from_str(&text).unwrap();
        let out_from = last_day + days(1);
        assert_eq!(ended["terminated_on"], out_from.to_string(), "the first day out of work is the day after the last");

        let kept = format!("SELECT string_agg(pid::text, ',') FROM shift_assignments WHERE worker_pid = '{leaver}' AND deleted_at IS NULL");
        assert_eq!(one(&ctx, kept).await, assigned[0], "only the shift that began on the last day is kept");
        let ends = |n: usize| format!("SELECT COALESCE(ends_on::text, 'none') || ' ' || (deleted_at IS NULL) FROM benefit_enrollments WHERE pid = '{}'", enrolled[n]);
        assert_eq!(one(&ctx, ends(0)).await, format!("{last_day} true"));
        assert_eq!(one(&ctx, ends(1)).await, "2026-02-01 true", "one that had ended is left as it was");
        assert_eq!(one(&ctx, ends(2)).await, "none false", "one that never began is removed");
        for (seat, from) in posts.iter().zip(["approved", "filled"]) {
            let now = format!("SELECT state || ' ' || (holder_worker_pid IS NULL) FROM positions WHERE pid = '{seat}'");
            assert_eq!(one(&ctx, now).await, "approved true");
            let tenure = format!("SELECT ended_on FROM position_holders WHERE position_pid = '{seat}'");
            assert_eq!(one(&ctx, tenure).await, out_from.to_string());
            let moved = format!("SELECT from_state || ' ' || to_state || ' ' || moved_on || ' ' || holder_left FROM position_state_moves WHERE position_pid = '{seat}' ORDER BY id DESC LIMIT 1");
            assert_eq!(one(&ctx, moved).await, format!("{from} approved {out_from} {}", from == "approved"));
        }
        // Each change is audited on its own record, and the ending says how many.
        let audited = "SELECT string_agg(entity || ' ' || action || ' ' || n, ', ' ORDER BY entity, action) FROM (SELECT entity, action, count(*) AS n FROM audit_logs WHERE snapshot->>'reason' = 'employment_ended' GROUP BY 1, 2) a";
        assert_eq!(
            one(&ctx, audited.into()).await,
            "benefit_enrollment deleted 1, benefit_enrollment ended 1, position position_holder_set 2, shift_assignment deleted 2"
        );
        let said = format!("SELECT snapshot->'settled' FROM audit_logs WHERE entity_pid = '{leaver}' AND action = 'worker_terminated'");
        let said: Value = serde_json::from_str(&one(&ctx, said).await).unwrap();
        assert_eq!(said, json!({ "shifts_cancelled": 2, "enrollments_ended": 2, "positions_released": 2 }));

        // Nothing is opened again for somebody who has left, but a period inside their employment can still be recorded.
        assert_eq!(post(format!("/api/shifts/{}/assignments", shifts[2]), json!({ "worker_pid": leaver })).await.0, 422);
        let again = |ends_on: Option<&str>| post(format!("/api/workers/{leaver}/benefit-enrollments"), json!({ "plan_pid": plans[2], "starts_on": "2026-01-05", "ends_on": ends_on }));
        assert_eq!(again(None).await.0, 422);
        assert_eq!(again(Some("2026-01-31")).await.0, 200);
        let holder = request.put(&format!("/api/positions/{}/holder", posts[0])).json(&json!({ "worker_pid": leaver })).await;
        assert_eq!(holder.status_code(), 422, "{}", holder.text());
    })
    .await;
}

/// A stated last day stands before the leaver record's; a record that was cancelled is not read; with neither, the worker is out from today.
#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
async fn the_last_day_is_the_one_stated_then_the_leaver_records_then_none() {
    crate::requests::request_open(|request, ctx| async move {
        let org = an_org();
        let day = |n: i64| today() - days(n);
        for (number, record, cancelled, stated, expected) in [
            ("END-STATED", Some(day(9)), false, Some(day(4)), day(3)),
            ("END-RECORD", Some(day(9)), false, None, day(8)),
            ("END-CANCEL", Some(day(9)), true, None, today()),
            ("END-NONE", None, false, None, today()),
            ("END-TODAY", None, false, Some(today()), today() + days(1)),
        ] {
            let worker = seed_worker!(&request, &org, number, None).await;
            activate!(&request, &worker).await;
            if let Some(on) = record {
                let made = request
                    .post(&format!("/api/workers/{worker}/movements"))
                    .json(&json!({ "kind": "leaver", "effective_on": on, "reason": "resignation" }))
                    .await;
                assert_eq!(made.status_code(), 200, "{}", made.text());
                if cancelled {
                    let movement = made.json::<Value>()["pid"].as_str().unwrap().to_string();
                    set(&ctx, format!("UPDATE movements SET status = 'cancelled' WHERE pid = '{movement}'")).await;
                }
            }
            let to = |body: Value| request.post(&format!("/api/workers/{worker}/status")).json(&body);
            to(json!({ "to": "offboarding" })).await.assert_status_ok();
            let mut body = json!({ "to": "retired" });
            if let Some(on) = stated {
                body["last_day"] = json!(on);
            }
            let ended = to(body).await;
            assert_eq!(ended.status_code(), 200, "{number}: {}", ended.text());
            assert_eq!(ended.json::<Value>()["terminated_on"], expected.to_string(), "{number}");
        }

        // A leaver record whose last day is still to come: they are employed, and paid, until then.
        let staying = seed_worker!(&request, &org, "END-LATER", None).await;
        activate!(&request, &staying).await;
        let later = json!({ "kind": "leaver", "effective_on": today() + days(20), "reason": "resignation" });
        request.post(&format!("/api/workers/{staying}/movements")).json(&later).await.assert_status_ok();
        let status = |body: Value| request.post(&format!("/api/workers/{staying}/status")).json(&body);
        status(json!({ "to": "offboarding" })).await.assert_status_ok();
        assert_eq!(status(json!({ "to": "terminated" })).await.status_code(), 422);
        let sooner = status(json!({ "to": "terminated", "last_day": today() })).await;
        assert_eq!(sooner.status_code(), 200, "{}", sooner.text());
    })
    .await;
}

/// A notice withdrawn takes its leaver record with it, a recorded day is not believed over time worked after it, and somebody who never
/// started has no day of employment.
#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
async fn an_old_record_never_dates_a_later_ending_and_a_never_starter_has_no_days() {
    crate::requests::request_open(|request, ctx| async move {
        let org = an_org();
        let day = |n: i64| today() - days(n);
        let status = |worker: String, body: Value| {
            let request = &request;
            async move {
                request
                    .post(&format!("/api/workers/{worker}/status"))
                    .json(&body)
                    .await
            }
        };
        let leaver_record = |worker: String, on: jiff::civil::Date| {
            let request = &request;
            async move {
                let body = json!({ "kind": "leaver", "effective_on": on, "reason": "resignation" });
                let made = request.post(&format!("/api/workers/{worker}/movements")).json(&body).await;
                assert_eq!(made.status_code(), 200, "{}", made.text());
            }
        };

        // Notice given months ago and withdrawn; they leave today.
        let back = seed_worker!(&request, &org, "END-BACK", None).await;
        activate!(&request, &back).await;
        leaver_record(back.clone(), day(90)).await;
        status(back.clone(), json!({ "to": "offboarding" })).await.assert_status_ok();
        status(back.clone(), json!({ "to": "active" })).await.assert_status_ok();
        assert_eq!(one(&ctx, format!("SELECT status FROM movements WHERE worker_pid = '{back}'")).await, "cancelled");
        status(back.clone(), json!({ "to": "offboarding" })).await.assert_status_ok();
        let ended = status(back.clone(), json!({ "to": "terminated" })).await;
        assert_eq!(ended.status_code(), 200, "{}", ended.text());
        assert_eq!(ended.json::<Value>()["terminated_on"], today().to_string());

        // A record from before the change, with work after it: the day is asked for, and nothing is settled.
        let worked = seed_worker!(&request, &org, "END-WORKED", None).await;
        activate!(&request, &worked).await;
        leaver_record(worked.clone(), day(9)).await;
        set(&ctx, format!("INSERT INTO time_entries (pid, worker_pid, worked_on, minutes, kind, status) VALUES (gen_random_uuid(), '{worked}', '{}', 450, 'regular', 'approved')", day(2))).await;
        status(worked.clone(), json!({ "to": "offboarding" })).await.assert_status_ok();
        let refused = status(worked.clone(), json!({ "to": "terminated" })).await;
        assert_eq!(refused.status_code(), 422, "{}", refused.text());
        assert!(refused.text().contains("state last_day"), "{}", refused.text());
        let stated = status(worked.clone(), json!({ "to": "terminated", "last_day": day(2) })).await;
        assert_eq!(stated.status_code(), 200, "{}", stated.text());

        // Ended before starting: out from the hire date, whether that is past or still to come.
        for number in ["END-NOSTART", "END-NOSTART-LATER"] {
            let never = seed_worker!(&request, &org, number, None).await;
            let hired = if number == "END-NOSTART" { day(20) } else { today() + days(20) };
            set(&ctx, format!("UPDATE workers SET hired_on = '{hired}' WHERE pid = '{never}'")).await;
            let ended = status(never.clone(), json!({ "to": "terminated" })).await;
            assert_eq!(ended.status_code(), 200, "{}", ended.text());
            assert_eq!(ended.json::<Value>()["terminated_on"], hired.to_string(), "{number}");
        }
    })
    .await;
}

/// An ending entered after the snapshot of its period was taken is counted by the next snapshot, once.
#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
async fn a_leaver_recorded_late_is_counted_by_the_next_snapshot_once() {
    use workforce_planning_management::tasks::snapshot::run_snapshot;
    crate::requests::request_open(|request, ctx| async move {
        let org = an_org();
        let day = |n: i64| today() - days(n);
        let worker = seed_worker!(&request, &org, "END-LATE", None).await;
        activate!(&request, &worker).await;
        set(&ctx, format!("UPDATE workers SET hired_on = '{}' WHERE pid = '{worker}'", day(400))).await;
        let pool = workforce_planning_management::db::pool(&ctx);
        run_snapshot(pool, day(10)).await.unwrap();
        for body in [
            json!({ "to": "offboarding" }),
            json!({ "to": "terminated", "last_day": day(20) }),
        ] {
            request
                .post(&format!("/api/workers/{worker}/status"))
                .json(&body)
                .await
                .assert_status_ok();
        }
        run_snapshot(pool, day(2)).await.unwrap();
        run_snapshot(pool, day(1)).await.unwrap();
        let leavers = |on: jiff::civil::Date| {
            one(&ctx, format!("SELECT sum(leavers) FROM headcount_snapshots WHERE organization_ref = '{org}' AND as_of = '{on}'"))
        };
        assert_eq!(leavers(day(2)).await, "1");
        assert_eq!(leavers(day(1)).await, "", "no row for a department with nobody left and nothing new");
    })
    .await;
}

/// An ending takes its row locks before it writes an audit entry, so a change that holds a post while it writes its own entry is
/// waited for and not deadlocked with.
#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
async fn ending_waits_for_a_post_being_changed_without_deadlock() {
    crate::requests::request_open(|request, ctx| async move {
        let org = an_org();
        let leaver = seed_worker!(&request, &org, "END-LOCK", None).await;
        activate!(&request, &leaver).await;
        let shift: Value = request
            .post("/api/shifts")
            .json(&json!({ "department": "engineering", "starts_at": format!("{}T08:00:00Z", today() + days(9)), "ends_at": format!("{}T16:00:00Z", today() + days(9)) }))
            .await
            .json();
        request
            .post(&format!("/api/shifts/{}/assignments", shift["pid"].as_str().unwrap()))
            .json(&json!({ "worker_pid": leaver }))
            .await
            .assert_status_ok();
        let seat: Value = request
            .post("/api/positions")
            .json(&json!({ "organization_ref": org, "cost_centre": "CC-LOCK", "title": "Engineer", "budget_fte_percent": 100, "funding_kind": "core" }))
            .await
            .json();
        let seat = seat["pid"].as_str().unwrap().to_string();
        request
            .post(&format!("/api/positions/{seat}/status"))
            .json(&json!({ "to": "approved" }))
            .await
            .assert_status_ok();
        request
            .put(&format!("/api/positions/{seat}/holder"))
            .json(&json!({ "worker_pid": leaver }))
            .await
            .assert_status_ok();
        request
            .post(&format!("/api/workers/{leaver}/status"))
            .json(&json!({ "to": "offboarding" }))
            .await
            .assert_status_ok();
        let ended = crate::while_locked::while_locked(
            &ctx,
            &seat,
            "SELECT 1 FROM positions WHERE pid = $1 FOR UPDATE",
            "INSERT INTO audit_logs (entity, entity_pid, action) VALUES ('position', $1, 'position_updated')",
            request
                .post(&format!("/api/workers/{leaver}/status"))
                .json(&json!({ "to": "terminated" })),
        )
        .await;
        assert_eq!(ended.status_code(), 200, "{}", ended.text());
    })
    .await;
}
