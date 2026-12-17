use proptest::prelude::*;
use sqlx::sqlite::SqlitePoolOptions;

use crate::storage::db::apply_legacy_compatible_migrations;

use super::check;

proptest! {
    #![proptest_config(ProptestConfig::with_cases(32))]

    // Historical bug: 529d219 (rate limiting quota, remaining count, and window reset)
    #[test]
    fn prop_rate_limit_enforces_exact_quota_and_resets_after_window(
        max_requests in 1..=8_i64,
        window_ms in 1_000..=3_600_000_i64,
        t0 in 1_700_000_000_000_i64..1_800_000_000_000_i64,
    ) {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        runtime.block_on(async {
            let pool = SqlitePoolOptions::new()
                .max_connections(1)
                .connect("sqlite::memory:")
                .await
                .unwrap();
            apply_legacy_compatible_migrations(&pool).await.unwrap();

            for i in 1..=max_requests {
                let res = check(&pool, "login:1.2.3.4", max_requests, window_ms, t0 + i - 1)
                    .await
                    .unwrap();
                assert!(res.allowed);
                assert_eq!(res.remaining, max_requests - i);
                assert_eq!(res.reset_at, t0 + window_ms);
            }

            let blocked = check(&pool, "login:1.2.3.4", max_requests, window_ms, t0 + window_ms - 1)
                .await
                .unwrap();
            assert!(!blocked.allowed);
            assert_eq!(blocked.remaining, 0);

            let reset = check(&pool, "login:1.2.3.4", max_requests, window_ms, t0 + window_ms)
                .await
                .unwrap();
            assert!(reset.allowed);
            assert_eq!(reset.remaining, max_requests - 1);
            assert_eq!(reset.reset_at, t0 + 2 * window_ms);
        });
    }
}
