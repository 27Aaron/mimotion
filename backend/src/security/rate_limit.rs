use std::sync::atomic::{AtomicI64, Ordering};

use sqlx::{Row, SqlitePool};

const PRUNE_INTERVAL_MS: i64 = 10 * 60 * 1000;
static LAST_PRUNE_MS: AtomicI64 = AtomicI64::new(0);

#[derive(Debug, Clone, Copy)]
pub struct RateLimit {
    pub allowed: bool,
    pub remaining: i64,
    pub reset_at: i64,
}

pub async fn check(
    pool: &SqlitePool,
    key: &str,
    max_requests: i64,
    window_ms: i64,
    now: i64,
) -> Result<RateLimit, sqlx::Error> {
    let next_reset = now + window_ms;
    let cap = max_requests.saturating_add(1);

    let row = sqlx::query(
        "INSERT INTO rate_limits (key, count, reset_at) VALUES (?1, 1, ?2) \
         ON CONFLICT(key) DO UPDATE SET \
           count = CASE \
             WHEN rate_limits.reset_at <= ?3 THEN 1 \
             WHEN rate_limits.count < ?4 THEN rate_limits.count + 1 \
             ELSE ?4 \
           END, \
           reset_at = CASE \
             WHEN rate_limits.reset_at <= ?3 THEN ?2 \
             ELSE rate_limits.reset_at \
           END \
         RETURNING count, reset_at",
    )
    .bind(key)
    .bind(next_reset)
    .bind(now)
    .bind(cap)
    .fetch_one(pool)
    .await?;

    let count: i64 = row.try_get("count")?;
    let reset_at: i64 = row.try_get("reset_at")?;

    let last_prune = LAST_PRUNE_MS.load(Ordering::Relaxed);
    if now.saturating_sub(last_prune) >= PRUNE_INTERVAL_MS
        && LAST_PRUNE_MS
            .compare_exchange(last_prune, now, Ordering::Relaxed, Ordering::Relaxed)
            .is_ok()
    {
        let _ = sqlx::query("DELETE FROM rate_limits WHERE reset_at <= ?")
            .bind(now)
            .execute(pool)
            .await;
    }

    let allowed = count <= max_requests;
    Ok(RateLimit {
        allowed,
        remaining: if allowed {
            (max_requests - count).max(0)
        } else {
            0
        },
        reset_at,
    })
}

#[cfg(test)]
mod tests;
