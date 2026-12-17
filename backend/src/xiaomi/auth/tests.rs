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
