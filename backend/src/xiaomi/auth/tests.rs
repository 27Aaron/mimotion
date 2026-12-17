use proptest::prelude::*;
use serde_json::json;

use super::{normalize_user, token_info};

#[test]
fn normalizes_emails_and_phones_without_misclassifying_plus86_emails() {
    assert_eq!(
        normalize_user("+86test@example.com"),
        ("+86test@example.com".to_owned(), false)
    );
    assert_eq!(
        normalize_user("  user@example.com "),
        ("user@example.com".to_owned(), false)
    );
    assert_eq!(
        normalize_user(" 13800138000 "),
        ("+8613800138000".to_owned(), true)
    );
    assert_eq!(
        normalize_user(" +8613800138000 "),
        ("+8613800138000".to_owned(), true)
    );
}

#[test]
fn parses_string_and_numeric_user_ids_and_rejects_empty_tokens() {
    let numeric = json!({
        "token_info": {
            "login_token": "lt",
            "app_token": "at",
            "user_id": 123456
        }
    });
    assert_eq!(
        token_info(&numeric),
        Some((
            Some("lt".to_owned()),
            Some("at".to_owned()),
            Some("123456".to_owned())
        ))
    );

    let empty = json!({
        "token_info": {
            "login_token": "",
            "app_token": "",
            "user_id": ""
        }
    });
    assert_eq!(token_info(&empty), Some((None, None, None)));
}

proptest! {
    // Historical bug: #96 (+86 emails misclassified as phone, untrimmed input)
    #[test]
    fn prop_normalize_user_separates_emails_and_phones(
        prefix in prop_oneof![Just(""), Just("+86"), Just("  +86")],
        local in "[a-zA-Z0-9._+-]{1,12}",
        domain in "[a-z]{2,8}\\.[a-z]{2,4}",
        digits in "[0-9]{11}",
    ) {
        let email = format!("{prefix}{local}@{domain} ");
        let (normalized_email, is_phone) = normalize_user(&email);
        prop_assert!(!is_phone);
        prop_assert_eq!(normalized_email, email.trim());

        let phone = format!("{prefix}{digits} ");
        let (normalized_phone, is_phone) = normalize_user(&phone);
        prop_assert!(is_phone);
        prop_assert!(normalized_phone.starts_with("+86"));
        prop_assert!(!normalized_phone.starts_with("+86+86"));
        prop_assert!(normalized_phone.ends_with(&digits));
    }
}
