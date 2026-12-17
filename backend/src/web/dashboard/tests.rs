use chrono::{DateTime, TimeZone, Timelike, Utc};
use chrono_tz::Asia::Shanghai;
use proptest::prelude::*;

use super::shanghai_day_start_ms;

#[test]
fn does_not_panic_on_historical_prc_dst_spring_forward_date() {
    // 1986-05-04 00:00:00 in Asia/Shanghai was skipped due to PRC DST.
    let dst_day = Utc.with_ymd_and_hms(1986, 5, 4, 4, 0, 0).unwrap();
    let start = shanghai_day_start_ms(dst_day);
    assert!(start <= dst_day.timestamp_millis());
}

proptest! {
    // Historical bugs: ea51582 (count today's runs in Shanghai time), 56266dc (ms timestamps), #96 (no DST panic)
    #[test]
    fn prop_shanghai_day_start_bounds_every_modern_timestamp(
        ts_secs in 700_000_000_i64..4_102_444_800_i64,
    ) {
        let now = DateTime::<Utc>::from_timestamp(ts_secs, 0).unwrap();
        let start_ms = shanghai_day_start_ms(now);
        let now_ms = now.timestamp_millis();
        prop_assert!(start_ms <= now_ms);
        prop_assert!(now_ms - start_ms < 86_400_000);

        let start_local = DateTime::<Utc>::from_timestamp_millis(start_ms)
            .unwrap()
            .with_timezone(&Shanghai);
        let now_local = now.with_timezone(&Shanghai);
        prop_assert_eq!(start_local.date_naive(), now_local.date_naive());
        prop_assert_eq!((start_local.hour(), start_local.minute(), start_local.second()), (0, 0, 0));
    }
}
