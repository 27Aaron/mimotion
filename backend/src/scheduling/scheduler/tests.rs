use chrono::{TimeZone, Utc};
use proptest::prelude::*;
use sqlx::sqlite::SqlitePoolOptions;

use crate::storage::db::apply_legacy_compatible_migrations;

use super::{
    ClaimedExecution, Completion, MAX_ATTEMPTS, STALE_EXECUTION_MS, enqueue_current_minute,
    finish_success_or_failure, prune_history, random_step, recover_stale,
};

fn monday_nine_shanghai_ms() -> i64 {
    Utc.with_ymd_and_hms(2026, 8, 31, 1, 0, 0)
        .unwrap()
        .timestamp_millis()
}

async fn pool() -> sqlx::SqlitePool {
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .unwrap();
    sqlx::query("PRAGMA foreign_keys = ON")
        .execute(&pool)
        .await
        .unwrap();
    apply_legacy_compatible_migrations(&pool).await.unwrap();
    pool
}

async fn insert_schedule(
    pool: &sqlx::SqlitePool,
    schedule_id: &str,
    cron: &str,
    is_active: i64,
    next_run_at: Option<i64>,
) {
    let now = monday_nine_shanghai_ms();
    sqlx::query(
        "INSERT INTO users (id, username, password_hash, created_at, updated_at) VALUES (?, ?, 'x', ?, ?)",
    )
    .bind(format!("user-{schedule_id}"))
    .bind(format!("user-{schedule_id}"))
    .bind(now)
    .bind(now)
    .execute(pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO xiaomi_accounts (id, user_id, token_data, created_at, updated_at) VALUES (?, ?, 'token', ?, ?)",
    )
    .bind(format!("account-{schedule_id}"))
    .bind(format!("user-{schedule_id}"))
    .bind(now)
    .bind(now)
    .execute(pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO schedules (id, user_id, xiaomi_account_id, cron_expression, calendar_mode, min_step, max_step, is_active, next_run_at, created_at, updated_at) VALUES (?, ?, ?, ?, 'weekly', 1000, 1500, ?, ?, ?, ?)",
    )
    .bind(schedule_id)
    .bind(format!("user-{schedule_id}"))
    .bind(format!("account-{schedule_id}"))
    .bind(cron)
    .bind(is_active)
    .bind(next_run_at)
    .bind(now)
    .bind(now)
    .execute(pool)
    .await
    .unwrap();
}

async fn enqueued_ids(pool: &sqlx::SqlitePool) -> Vec<String> {
    let mut ids = sqlx::query_scalar::<_, String>(
        "SELECT schedule_id FROM run_executions ORDER BY schedule_id ASC",
    )
    .fetch_all(pool)
    .await
    .unwrap();
    ids.sort();
    ids
}

#[tokio::test]
async fn enqueues_a_schedule_whose_next_run_is_this_minute() {
    let pool = pool().await;
    let slot = monday_nine_shanghai_ms();
    insert_schedule(&pool, "due", "0 9 * * 1", 1, Some(slot)).await;

    let inserted = enqueue_current_minute(&pool, slot).await.unwrap();

    assert_eq!(inserted, 1);
    assert_eq!(enqueued_ids(&pool).await, vec!["due".to_owned()]);
}

#[tokio::test]
async fn skips_a_schedule_whose_next_run_is_still_in_the_future() {
    let pool = pool().await;
    let slot = monday_nine_shanghai_ms();
    insert_schedule(
        &pool,
        "future",
        "0 9 * * 1",
        1,
        Some(slot + 7 * 24 * 60 * 60 * 1000),
    )
    .await;

    let inserted = enqueue_current_minute(&pool, slot).await.unwrap();

    assert_eq!(inserted, 0);
    assert!(enqueued_ids(&pool).await.is_empty());
}

#[tokio::test]
async fn still_enqueues_a_legacy_schedule_with_no_next_run() {
    let pool = pool().await;
    let slot = monday_nine_shanghai_ms();
    insert_schedule(&pool, "legacy", "0 9 * * 1", 1, None).await;

    let inserted = enqueue_current_minute(&pool, slot).await.unwrap();

    assert_eq!(inserted, 1);
    assert_eq!(enqueued_ids(&pool).await, vec!["legacy".to_owned()]);
}

#[tokio::test]
async fn skips_an_inactive_schedule_even_when_its_next_run_is_due() {
    let pool = pool().await;
    let slot = monday_nine_shanghai_ms();
    insert_schedule(&pool, "paused", "0 9 * * 1", 0, Some(slot)).await;

    let inserted = enqueue_current_minute(&pool, slot).await.unwrap();

    assert_eq!(inserted, 0);
    assert!(enqueued_ids(&pool).await.is_empty());
}

#[tokio::test]
async fn skips_a_due_schedule_that_does_not_match_this_minute() {
    let pool = pool().await;
    let slot = monday_nine_shanghai_ms();
    insert_schedule(&pool, "other-minute", "30 10 * * 1", 1, Some(slot - 60_000)).await;

    let inserted = enqueue_current_minute(&pool, slot).await.unwrap();

    assert_eq!(inserted, 0);
    assert!(enqueued_ids(&pool).await.is_empty());
}

async fn insert_execution(
    pool: &sqlx::SqlitePool,
    id: &str,
    status: &str,
    at: i64,
    finished_at: Option<i64>,
) {
    sqlx::query(
        "INSERT INTO run_executions (id, schedule_id, xiaomi_account_id, scheduled_for, status, attempt, claimed_at, finished_at, created_at, updated_at) VALUES (?, 'keep', 'account-keep', ?, ?, 1, ?, ?, ?, ?)",
    )
    .bind(id)
    .bind(at)
    .bind(status)
    .bind(at)
    .bind(finished_at)
    .bind(at)
    .bind(at)
    .execute(pool)
    .await
    .unwrap();
}

async fn insert_log(pool: &sqlx::SqlitePool, id: &str, at: i64) {
    sqlx::query(
        "INSERT INTO run_logs (id, schedule_id, executed_at, status) VALUES (?, 'keep', ?, 'success')",
    )
    .bind(id)
    .bind(at)
    .execute(pool)
    .await
    .unwrap();
}

#[tokio::test]
async fn drops_finished_history_before_the_cutoff_and_keeps_the_rest() {
    let pool = pool().await;
    insert_schedule(&pool, "keep", "0 9 * * 1", 1, None).await;
    let cutoff = 1_000_000_i64;
    insert_execution(&pool, "old-ok", "succeeded", cutoff - 3, Some(cutoff - 3)).await;
    insert_execution(&pool, "old-failed", "failed", cutoff - 2, Some(cutoff - 2)).await;
    insert_execution(
        &pool,
        "old-discarded",
        "discarded",
        cutoff - 1,
        Some(cutoff - 1),
    )
    .await;
    insert_execution(&pool, "new-ok", "succeeded", cutoff, Some(cutoff)).await;
    insert_execution(&pool, "old-pending", "pending", cutoff - 4, None).await;
    insert_execution(&pool, "old-running", "running", cutoff - 5, None).await;
    insert_log(&pool, "old-log", cutoff - 1).await;
    insert_log(&pool, "kept-log", cutoff).await;

    let (logs, executions) = prune_history(&pool, cutoff).await.unwrap();

    assert_eq!((logs, executions), (1, 3));
    let mut execution_ids =
        sqlx::query_scalar::<_, String>("SELECT id FROM run_executions ORDER BY id ASC")
            .fetch_all(&pool)
            .await
            .unwrap();
    execution_ids.sort();
    assert_eq!(
        execution_ids,
        vec![
            "new-ok".to_owned(),
            "old-pending".to_owned(),
            "old-running".to_owned(),
        ]
    );
    let mut log_ids = sqlx::query_scalar::<_, String>("SELECT id FROM run_logs ORDER BY id ASC")
        .fetch_all(&pool)
        .await
        .unwrap();
    log_ids.sort();
    assert_eq!(log_ids, vec!["kept-log".to_owned()]);
}

#[tokio::test]
async fn stale_attempt_cannot_finalize_or_write_duplicate_logs() {
    let pool = pool().await;
    let now = monday_nine_shanghai_ms();
    insert_schedule(&pool, "race", "0 9 * * 1", 1, Some(now)).await;

    sqlx::query(
        "INSERT INTO run_executions (id, schedule_id, xiaomi_account_id, scheduled_for, status, attempt, claimed_at, started_at, created_at, updated_at) VALUES ('exec-1', 'race', 'account-race', ?, 'running', 2, ?, ?, ?, ?)",
    )
    .bind(now)
    .bind(now)
    .bind(now)
    .bind(now)
    .bind(now)
    .execute(&pool)
    .await
    .unwrap();

    let schedule = crate::storage::queries::find_schedule_by_id(&pool, "race")
        .await
        .unwrap()
        .unwrap();
    let account = crate::storage::queries::find_account_by_id(&pool, "account-race")
        .await
        .unwrap()
        .unwrap();
    let stale_execution = ClaimedExecution {
        id: "exec-1".to_owned(),
        schedule_id: "race".to_owned(),
        xiaomi_account_id: "account-race".to_owned(),
        attempt: 1,
        target_step: Some(1200),
    };

    let finalized = finish_success_or_failure(
        &pool,
        &stale_execution,
        &schedule,
        &account,
        Completion {
            status: "succeeded",
            step: 1200,
            now: now + 1000,
            next_run_at: Some(now + 7 * 24 * 60 * 60 * 1000),
            error_code: None,
            error_message: None,
        },
    )
    .await
    .unwrap();

    assert!(!finalized);
    let status =
        sqlx::query_scalar::<_, String>("SELECT status FROM run_executions WHERE id = 'exec-1'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(status, "running");
    let log_count = sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM run_logs")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(log_count, 0);
}

#[tokio::test]
async fn recover_stale_advances_next_run_and_logs_timeout_at_max_attempts() {
    let pool = pool().await;
    let slot = monday_nine_shanghai_ms();
    insert_schedule(&pool, "timeout", "0 9 * * 1", 1, Some(slot)).await;

    sqlx::query(
        "INSERT INTO run_executions (id, schedule_id, xiaomi_account_id, scheduled_for, status, attempt, claimed_at, started_at, created_at, updated_at) VALUES ('exec-timeout', 'timeout', 'account-timeout', ?, 'running', ?, ?, ?, ?, ?)",
    )
    .bind(slot)
    .bind(MAX_ATTEMPTS)
    .bind(slot)
    .bind(slot)
    .bind(slot)
    .bind(slot)
    .execute(&pool)
    .await
    .unwrap();

    let recovery_now = slot + STALE_EXECUTION_MS + 1000;
    let (requeued, failed) = recover_stale(&pool, recovery_now).await.unwrap();

    assert_eq!((requeued, failed), (0, 1));
    let log_status = sqlx::query_scalar::<_, String>(
        "SELECT status FROM run_logs WHERE schedule_id = 'timeout'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(log_status, "failed");
    let next_run_at = sqlx::query_scalar::<_, Option<i64>>(
        "SELECT next_run_at FROM schedules WHERE id = 'timeout'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(next_run_at.is_some_and(|next| next > recovery_now));
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(32))]

    // Historical bug: 0113847 (step range bounds)
    #[test]
    fn prop_random_step_always_within_inclusive_bounds(
        a in 1..=200_000_i64,
        b in 1..=200_000_i64,
    ) {
        let (min_step, max_step) = if a <= b { (a, b) } else { (b, a) };
        let step = random_step(min_step, max_step);
        prop_assert!(step >= min_step && step <= max_step);
    }

    // Historical bug: 358c5c5 (prevent duplicate schedule runs within the same minute)
    #[test]
    fn prop_enqueue_is_at_most_once_across_all_offsets_in_same_minute(
        offsets in prop::collection::vec(0..60_000_i64, 2..=6),
    ) {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        runtime.block_on(async {
            let pool = pool().await;
            let slot = monday_nine_shanghai_ms();
            insert_schedule(&pool, "once", "0 9 * * 1", 1, Some(slot)).await;

            let mut total_inserted = 0_u64;
            for offset in offsets {
                total_inserted += enqueue_current_minute(&pool, slot + offset).await.unwrap();
            }
            assert_eq!(total_inserted, 1);
            assert_eq!(enqueued_ids(&pool).await, vec!["once".to_owned()]);
        });
    }
}
