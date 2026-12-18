use chrono::{DateTime, TimeZone, Utc};
use chrono_tz::Asia::Shanghai;
use proptest::prelude::*;
use serde_json::json;

use super::{DEFAULT_DEVICE_ID, ZeppErrorCode, build_set_steps_request, classify_vendor_failure};

#[test]
fn builds_the_same_wire_shape_as_the_legacy_client() {
    let now = Utc.with_ymd_and_hms(2026, 8, 31, 1, 0, 0).unwrap();
    let (url, body) = build_set_steps_request("device", "user", 12345, now, "request-id");
    assert!(url.contains("t=1788138000000"));
    assert!(body.contains("userid=user"));
    assert!(body.contains("%5C%22ttl%5C%22%3A12345"));
    assert!(body.contains("%22date%22%3A%222026-08-31%22"));
}

#[test]
fn url_encodes_user_and_device_fields() {
    let now = Utc.with_ymd_and_hms(2026, 8, 31, 1, 0, 0).unwrap();
    let (_, body) = build_set_steps_request("dev&x=1", "usr&injected=2", 1000, now, "req-id");
    assert!(body.contains("userid=usr%26injected%3D2&"));
    assert!(body.contains("last_deviceid=dev%26x%3D1&"));
}

#[test]
fn classifies_code_0104_as_token_expired_even_without_keyword_in_message() {
    let result = classify_vendor_failure(Some("failed"), &json!({ "code": "0104" }));
    assert_eq!(result.error_code, Some(ZeppErrorCode::TokenExpired));
    assert!(!result.retryable);
}

proptest! {
    // Historical bugs: 5b6d4f1 (exact ttl replacement, Shanghai date, last_sync_data_time) & #96 (URL encoding)
    #[test]
    fn prop_build_set_steps_request_invariants(
        device_id in "[a-zA-Z0-9&=%+_ -]{0,24}",
        user_id in "[a-zA-Z0-9&=%+_ -]{1,24}",
        steps in 1..=200_000_i64,
        ts_secs in 1_577_836_800_i64..2_051_222_400_i64,
        request_id in "[a-zA-Z0-9-]{1,36}",
    ) {
        let now = DateTime::<Utc>::from_timestamp(ts_secs, 0).unwrap();
        let (url, body) = build_set_steps_request(&device_id, &user_id, steps, now, &request_id);

        let expected_ts = format!("t={}", now.timestamp_millis());
        prop_assert!(url.contains(&expected_ts));

        // Form pairs must decode cleanly without parameter injection.
        let pairs: std::collections::HashMap<String, String> =
            url::form_urlencoded::parse(body.as_bytes())
                .into_owned()
                .collect();
        prop_assert_eq!(pairs.get("userid").map(String::as_str), Some(user_id.as_str()));
        let expected_device = if device_id.is_empty() { DEFAULT_DEVICE_ID } else { device_id.as_str() };
        prop_assert_eq!(pairs.get("last_deviceid").map(String::as_str), Some(expected_device));
        let expected_sync = (now.timestamp() - 120).to_string();
        prop_assert_eq!(
            pairs.get("last_sync_data_time").map(String::as_str),
            Some(expected_sync.as_str())
        );

        // Exact step count and Shanghai date must appear in data_json.
        let data_json = body
            .split_once("&data_json=")
            .map(|(_, value)| value)
            .expect("body must contain data_json");
        let expected_date = now.with_timezone(&Shanghai).format("%Y-%m-%d").to_string();
        let expected_steps = format!("%5C%22ttl%5C%22%3A{steps}");
        let expected_date_token = format!("%22date%22%3A%22{expected_date}%22");
        prop_assert!(data_json.contains(&expected_steps));
        prop_assert!(data_json.contains(&expected_date_token));
        prop_assert_eq!(
            data_json.contains("2021-08-07"),
            expected_date == "2021-08-07"
        );
    }
}

#[test]
fn handles_template_placeholder_date_in_shanghai_timezone() {
    // 2021-08-06 16:00:00 UTC == 2021-08-07 00:00:00 Asia/Shanghai
    let now = DateTime::<Utc>::from_timestamp(1_628_265_600, 0).unwrap();
    let (_, body) = build_set_steps_request("", "2021-08-07", 1, now, "0");
    let data_json = body
        .split_once("&data_json=")
        .map(|(_, value)| value)
        .expect("body must contain data_json");
    assert!(data_json.contains("%22date%22%3A%222021-08-07%22"));
    assert_eq!(data_json.matches("2021-08-07").count(), 1);
}
