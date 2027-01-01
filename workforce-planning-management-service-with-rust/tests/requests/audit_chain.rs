//! The audit trail is append-only and hash-chained (WPM-R115, WPM-D72): the database refuses to
//! change or remove an entry, and a break in the chain is found.

use serde_json::{Value, json};
use serial_test::serial;

use super::{activate, an_org, seed_worker};
use sqlx::Row;

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
async fn the_audit_trail_cannot_be_changed_and_a_tamper_is_found() {
    crate::requests::request_open(|request, ctx| async move {
        let org = an_org();
        // Some real activity, so there are entries written by the application.
        for n in 0..3 {
            let worker = seed_worker!(&request, &org, format!("AC-{n}"), Some(1_000_000)).await;
            activate!(&request, &worker).await;
        }
        let report: Value = request.get("/api/audits/verify").await.json();
        assert_eq!(report["ok"], true, "{report}");
        let entries = report["entries"].as_i64().unwrap();
        assert!(entries >= 6, "entries: {entries}");
        let head = report["head_hash"].as_str().unwrap().to_string();
        assert_eq!(head.len(), 64);

        // The sequence is gapless and each entry names the one before it.
        let rows = sqlx::query(
            "SELECT chain_seq, prev_hash, entry_hash FROM audit_logs ORDER BY chain_seq",
        )
        .fetch_all(workforce_planning_management::db::pool(&ctx))
        .await
        .unwrap();
        let mut previous = "0".repeat(64);
        for (i, row) in rows.iter().enumerate() {
            assert_eq!(
                row.try_get::<i64, _>("chain_seq").unwrap(),
                i64::try_from(i + 1).unwrap()
            );
            assert_eq!(row.try_get::<String, _>("prev_hash").unwrap(), previous);
            previous = row.try_get::<String, _>("entry_hash").unwrap();
        }
        assert_eq!(previous, head);

        // The database refuses to change or remove an entry, even for a connection that could.
        let update =
            sqlx::raw_sql("UPDATE audit_logs SET action = 'nothing happened' WHERE chain_seq = 1")
                .execute(workforce_planning_management::db::pool(&ctx))
                .await;
        assert!(update.is_err(), "UPDATE must be refused");
        assert!(update.unwrap_err().to_string().contains("append-only"));
        let delete = sqlx::raw_sql("DELETE FROM audit_logs WHERE chain_seq = 2")
            .execute(workforce_planning_management::db::pool(&ctx))
            .await;
        assert!(delete.is_err(), "DELETE must be refused");

        // A person with the rights to switch the protection off still leaves a trace.
        // 1. Rewrite an entry.
        sqlx::raw_sql("ALTER TABLE audit_logs DISABLE TRIGGER audit_logs_immutable")
            .execute(workforce_planning_management::db::pool(&ctx))
            .await
            .unwrap();
        sqlx::raw_sql("UPDATE audit_logs SET action = 'nothing happened' WHERE chain_seq = 3")
            .execute(workforce_planning_management::db::pool(&ctx))
            .await
            .unwrap();
        let tampered: Value = request.get("/api/audits/verify").await.json();
        assert_eq!(tampered["ok"], false);
        assert_eq!(
            tampered["first_break"], 3,
            "the rewritten entry is the first break"
        );
        sqlx::raw_sql("ALTER TABLE audit_logs ENABLE TRIGGER audit_logs_immutable")
            .execute(workforce_planning_management::db::pool(&ctx))
            .await
            .unwrap();
    })
    .await;
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
async fn removing_an_entry_from_the_middle_is_found_and_the_tail_is_not() {
    crate::requests::request_open(|request, ctx| async move {
        let org = an_org();
        for n in 0..3 {
            let worker = seed_worker!(&request, &org, format!("AD-{n}"), None).await;
            activate!(&request, &worker).await;
        }
        let before: Value = request.get("/api/audits/verify").await.json();
        assert_eq!(before["ok"], true);
        let entries = before["entries"].as_i64().unwrap();
        let middle = entries / 2;
        sqlx::raw_sql("ALTER TABLE audit_logs DISABLE TRIGGER audit_logs_immutable")
            .execute(workforce_planning_management::db::pool(&ctx))
            .await
            .unwrap();
        sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
            "DELETE FROM audit_logs WHERE chain_seq = {middle}"
        )))
        .execute(workforce_planning_management::db::pool(&ctx))
        .await
        .unwrap();
        let removed: Value = request.get("/api/audits/verify").await.json();
        assert_eq!(removed["ok"], false);
        assert_eq!(
            removed["first_break"],
            middle + 1,
            "the entry after the gap names a predecessor that is gone"
        );
        // Cutting entries off the end leaves a chain that still holds; only the head hash recorded
        // elsewhere shows it, which is why the report carries one.
        sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
            "DELETE FROM audit_logs WHERE chain_seq >= {middle}"
        )))
        .execute(workforce_planning_management::db::pool(&ctx))
        .await
        .unwrap();
        let cut: Value = request.get("/api/audits/verify").await.json();
        assert_eq!(
            cut["ok"], true,
            "a truncated tail is not visible from inside"
        );
        assert_ne!(
            cut["head_hash"], before["head_hash"],
            "but the head hash differs from the recorded one"
        );
        assert!(cut["entries"].as_i64().unwrap() < entries);
        sqlx::raw_sql("ALTER TABLE audit_logs ENABLE TRIGGER audit_logs_immutable")
            .execute(workforce_planning_management::db::pool(&ctx))
            .await
            .unwrap();
    })
    .await;
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
// Entries written at the same moment by different transactions still form one gapless chain.
async fn concurrent_writers_make_one_chain() {
    use workforce_planning_management::db;
    crate::requests::request_open(|request, ctx| async move {
        // The application's test pool holds one connection, so the writers would queue; open a
        // pool of their own so they genuinely overlap.
        let url = std::env::var("DATABASE_URL").expect("DATABASE_URL");
        let pool = sqlx::postgres::PgPoolOptions::new()
            .max_connections(16)
            .connect(&url)
            .await
            .expect("a second pool");
        let mut handles = Vec::new();
        for n in 0..16 {
            let pool = pool.clone();
            handles.push(tokio::spawn(async move {
                let mut tx = pool.begin().await.unwrap();
                db::audit(
                    &mut tx,
                    "probe",
                    uuid::Uuid::new_v4(),
                    "created",
                    Some("tester"),
                    Some(json!({ "n": n })),
                )
                .await
                .unwrap();
                // Hold the transaction open so the writers genuinely overlap.
                #[expect(clippy::disallowed_methods, reason = "WPM-D240 named exception: the hold is the test, it makes the writers overlap")]
                let nap = tokio::time::sleep(std::time::Duration::from_millis(20));
                nap.await;
                db::audit(
                    &mut tx,
                    "probe",
                    uuid::Uuid::new_v4(),
                    "second",
                    Some("tester"),
                    None,
                )
                .await
                .unwrap();
                tx.commit().await.unwrap();
            }));
        }
        for handle in handles {
            handle.await.expect("writer finished");
        }
        let report: Value = request.get("/api/audits/verify").await.json();
        assert_eq!(report["ok"], true, "{report}");
        let distinct: i64 =
            sqlx::query("SELECT count(DISTINCT chain_seq)::bigint AS n FROM audit_logs")
                .fetch_optional(workforce_planning_management::db::pool(&ctx))
                .await
                .unwrap()
                .unwrap()
                .try_get("n")
                .unwrap();
        assert_eq!(distinct, report["entries"].as_i64().unwrap());
        assert!(distinct >= 32);
    })
    .await;
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
async fn a_change_whose_audit_row_fails_is_not_kept() {
    crate::requests::request_open(|request, ctx| async move {
        let tag = uuid::Uuid::new_v4().simple().to_string();
        // The audit insert fails for anything named with this test's tag, and only that (WPM-T250).
        crate::requests::ddl(&ctx, &format!(
                "CREATE FUNCTION refuse_atom_{tag}() RETURNS trigger LANGUAGE plpgsql AS $$
                 BEGIN
                   IF NEW.entity = 'skill' AND EXISTS (SELECT 1 FROM skills WHERE pid = NEW.entity_pid AND name LIKE 'ATOM{tag}%')
                      OR NEW.entity = 'skill_course' AND EXISTS (SELECT 1 FROM skill_courses WHERE pid = NEW.entity_pid AND title LIKE 'ATOM{tag}%')
                   THEN RAISE EXCEPTION 'audit refused for the test';
                   END IF;
                   RETURN NEW;
                 END $$;
                 CREATE TRIGGER refuse_atom_{tag} BEFORE INSERT ON audit_logs
                   FOR EACH ROW EXECUTE FUNCTION refuse_atom_{tag}();"
            )).await;

        // A new skill whose audit row fails is not created.
        let refused = request
            .post("/api/skills")
            .json(&json!({ "name": format!("ATOM{tag}-skill"), "category": "technical" }))
            .await;
        assert!(refused.status_code().is_server_error(), "{}", refused.status_code());
        let skills: Value = request.get("/api/skills").await.json();
        assert!(
            !skills.to_string().contains(&format!("ATOM{tag}-skill")),
            "the skill was kept without its audit row"
        );

        // A catalogue course whose audit row fails is not added.
        let skill: Value = request
            .post("/api/skills")
            .json(&json!({ "name": format!("Plain{tag}"), "category": "technical" }))
            .await
            .json();
        let courses = format!("/api/skills/{}/courses", skill["pid"].as_str().unwrap());
        let refused = request
            .post(&courses)
            .json(&json!({
                "course_ref": "course:11111111-1111-4111-8111-1111111111c1",
                "title": format!("ATOM{tag}-course"),
                "hours": 5,
            }))
            .await;
        assert!(refused.status_code().is_server_error(), "{}", refused.status_code());
        let listed: Value = request.get(&courses).await.json();
        assert_eq!(listed["courses"].as_array().unwrap().len(), 0, "the course was kept without its audit row");

        crate::requests::ddl(&ctx, &format!(
                "DROP TRIGGER refuse_atom_{tag} ON audit_logs; DROP FUNCTION refuse_atom_{tag}();"
            )).await;
    })
    .await;
}

/// A long chain is checked in ranges (WPM-T789): the size of a range changes nothing in the report, and a break on the edge
/// between two ranges is found like any other.
#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
async fn a_chain_checked_in_ranges_reports_the_same() {
    use workforce_planning_management::controllers::audits::verify_chain_by;
    use workforce_planning_management::db;
    crate::requests::request_open(|_request, ctx| async move {
        let empty = verify_chain_by(&ctx, 2).await.unwrap();
        let had = empty.entries;
        // One statement for many entries, in the order given.
        let rows: Vec<_> = (0..6)
            .map(|n| {
                (
                    uuid::Uuid::from_u128(n),
                    (n % 2 == 0).then(|| json!({ "n": n })),
                )
            })
            .collect();
        let mut connection = db::pool(&ctx).acquire().await.unwrap();
        db::audit_many(&mut connection, "probe", "read", Some("tester"), &rows)
            .await
            .unwrap();
        db::audit_many(&mut connection, "probe", "read", None, &[])
            .await
            .unwrap();
        drop(connection);
        let written: Vec<(uuid::Uuid, Option<Value>)> = sqlx::query_as(
            "SELECT entity_pid, snapshot FROM audit_logs WHERE entity = 'probe' ORDER BY chain_seq",
        )
        .fetch_all(db::pool(&ctx))
        .await
        .unwrap();
        assert_eq!(written, rows);

        let whole = verify_chain_by(&ctx, 1000).await.unwrap();
        assert!(whole.ok);
        assert_eq!(whole.entries, had + 6);
        for size in 1..=7 {
            let report = verify_chain_by(&ctx, size).await.unwrap();
            assert_eq!(
                (
                    report.ok,
                    report.entries,
                    report.head_hash,
                    report.first_break
                ),
                (true, whole.entries, whole.head_hash.clone(), None),
                "in ranges of {size}"
            );
        }
        // The service's own role cannot do this (scripts/verify-db-roles.sh): the schema's owner can, and the check finds it.
        let gone = had + 3;
        crate::requests::ddl(
            &ctx,
            &format!(
                "ALTER TABLE audit_logs DISABLE TRIGGER audit_logs_immutable;
                 DELETE FROM audit_logs WHERE chain_seq = {gone};
                 ALTER TABLE audit_logs ENABLE TRIGGER audit_logs_immutable;"
            ),
        )
        .await;
        for size in 1..=7 {
            let report = verify_chain_by(&ctx, size).await.unwrap();
            assert_eq!(
                (report.ok, report.entries, report.first_break),
                (false, had + 5, Some(gone + 1)),
                "in ranges of {size}"
            );
        }
    })
    .await;
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
async fn external_anchor_detects_tail_truncation_and_owner_rewrite_with_recomputed_hashes() {
    use workforce_planning_management::controllers::audits::{
        current_head, verify_chain_against_anchor,
    };
    use workforce_planning_management::rules::audit_anchor::{AnchorVerdict, sign_anchor};

    crate::requests::request_open(|request, ctx| async move {
        let org = an_org();
        let w1 = seed_worker!(&request, &org, "ANC-1", None).await;
        activate!(&request, &w1).await;

        let (anchor_seq, anchor_hash) = current_head(&ctx).await.unwrap().expect("non-empty chain");
        let external_key = b"external-siem-key-never-in-postgres";
        let anchored_at = jiff::Timestamp::now();
        let anchor = sign_anchor(anchor_seq, &anchor_hash, anchored_at, "siem-k1", external_key)
            .expect("signed anchor");

        // 1. Consistent right after anchoring, and still consistent after new entries arrive.
        let ok_now = verify_chain_against_anchor(&ctx, &anchor, external_key)
            .await
            .unwrap();
        assert!(ok_now.chain.ok);
        assert_eq!(
            ok_now.anchor,
            AnchorVerdict::Consistent {
                anchored_seq: anchor_seq,
                head_seq: anchor_seq,
            }
        );

        let w2 = seed_worker!(&request, &org, "ANC-2", None).await;
        activate!(&request, &w2).await;
        let ok_later = verify_chain_against_anchor(&ctx, &anchor, external_key)
            .await
            .unwrap();
        assert!(ok_later.chain.ok);
        assert!(matches!(
            ok_later.anchor,
            AnchorVerdict::Consistent { anchored_seq, head_seq }
                if anchored_seq == anchor_seq && head_seq > anchor_seq
        ));

        // 2. DB owner disables trigger and cuts the tail past the anchor:
        // internal verify_chain still says ok=true, but the external anchor catches `Truncated`.
        crate::requests::ddl(
            &ctx,
            &format!(
                "ALTER TABLE audit_logs DISABLE TRIGGER audit_logs_immutable;
                 DELETE FROM audit_logs WHERE chain_seq >= {anchor_seq};
                 ALTER TABLE audit_logs ENABLE TRIGGER audit_logs_immutable;"
            ),
        )
        .await;
        let truncated = verify_chain_against_anchor(&ctx, &anchor, external_key)
            .await
            .unwrap();
        assert!(
            truncated.chain.ok,
            "without an external anchor the shorter chain still verifies internally"
        );
        assert_eq!(
            truncated.anchor,
            AnchorVerdict::Truncated {
                anchor_seq,
                current_head_seq: anchor_seq - 1,
            }
        );

        // 3. DB owner writes a forged replacement entry at anchor_seq with a valid recomputed hash:
        // internal verify_chain says ok=true, but the external anchor catches `Rewritten`.
        let prev_hash: String = sqlx::query_scalar(
            "SELECT entry_hash FROM audit_logs WHERE chain_seq = $1",
        )
        .bind(anchor_seq - 1)
        .fetch_one(workforce_planning_management::db::pool(&ctx))
        .await
        .unwrap();
        crate::requests::ddl(
            &ctx,
            &format!(
                "ALTER TABLE audit_logs DISABLE TRIGGER audit_logs_immutable;
                 INSERT INTO audit_logs (entity, entity_pid, action, actor, snapshot, chain_seq, prev_hash, entry_hash, created_at, updated_at)
                 VALUES (
                     'worker',
                     '00000000-0000-4000-8000-000000000000'::uuid,
                     'forged_action',
                     'owner',
                     NULL,
                     {anchor_seq},
                     '{prev_hash}',
                     audit_entry_hash('{prev_hash}', {anchor_seq}, 'worker', '00000000-0000-4000-8000-000000000000'::uuid, 'forged_action', 'owner', NULL, '2026-12-30T09:00:00Z'::timestamptz),
                     '2026-12-30T09:00:00Z'::timestamptz,
                     '2026-12-30T09:00:00Z'::timestamptz
                 );
                 ALTER TABLE audit_logs ENABLE TRIGGER audit_logs_immutable;"
            ),
        )
        .await;
        let rewritten = verify_chain_against_anchor(&ctx, &anchor, external_key)
            .await
            .unwrap();
        assert!(
            rewritten.chain.ok,
            "the forged chain is internally hash-consistent"
        );
        assert!(matches!(
            rewritten.anchor,
            AnchorVerdict::Rewritten { anchor_seq: s, ref expected_hash, ref actual_hash }
                if s == anchor_seq && expected_hash == &anchor_hash && actual_hash != &anchor_hash && actual_hash.len() == 64
        ));
    })
    .await;
}
