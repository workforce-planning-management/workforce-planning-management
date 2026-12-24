//! One request held at a row's lock while that row changes, for the tests of the re-read under the lock (WPM-R304, WPM-D244).

/// Send `request` while a transaction holds the lock on one row. The test waits on state, not a clock (WPM-D240): it
/// polls until the database reports a backend waiting for a lock, which proves the request is blocked on the row, and
/// only then runs `change_sql` in the holding transaction and commits. A handler that does not lock never waits, so the
/// poll times out and the test fails.
pub async fn while_locked<T>(
    ctx: &axa::AppContext,
    pid: &str,
    lock_sql: &'static str,
    change_sql: &'static str,
    request: impl std::future::IntoFuture<Output = T>,
) -> T {
    let pool = workforce_planning_management::db::pool(ctx);
    let pid: uuid::Uuid = pid.parse().expect("a pid");
    let mut tx = pool.begin().await.expect("begin");
    sqlx::query(lock_sql)
        .bind(pid)
        .execute(&mut *tx)
        .await
        .expect("lock the row");
    let (response, ()) = tokio::join!(async { request.await }, async {
        tokio::time::timeout(std::time::Duration::from_secs(10), async {
            loop {
                let waiting: i64 = sqlx::query_scalar(
                    "SELECT count(*) FROM pg_stat_activity WHERE datname = current_database() AND wait_event_type = 'Lock'",
                )
                .fetch_one(pool)
                .await
                .expect("count the waiters");
                if waiting > 0 {
                    break;
                }
                tokio::task::yield_now().await;
            }
        })
        .await
        .expect("a request waited for the row's lock: a handler that does not lock never does");
        sqlx::query(change_sql)
            .bind(pid)
            .execute(&mut *tx)
            .await
            .expect("change the row");
        tx.commit().await.expect("commit");
    });
    response
}
