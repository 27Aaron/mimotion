use chrono::{TimeZone, Utc};
use serde_json::json;

use super::{ZeppErrorCode, build_set_steps_request, classify_vendor_failure};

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
