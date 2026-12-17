use super::UpdateSettingsRequest;

#[test]
fn distinguishes_omitted_and_null_push_fields() {
    let omitted: UpdateSettingsRequest = serde_json::from_str("{}").unwrap();
    assert_eq!(omitted.bark_url, None);
    assert_eq!(omitted.telegram_bot_token, None);
    assert_eq!(omitted.telegram_chat_id, None);

    let cleared: UpdateSettingsRequest = serde_json::from_str(
        r#"{"barkUrl": null, "telegramBotToken": null, "telegramChatId": null}"#,
    )
    .unwrap();
    assert_eq!(cleared.bark_url, Some(None));
    assert_eq!(cleared.telegram_bot_token, Some(None));
    assert_eq!(cleared.telegram_chat_id, Some(None));

    let populated: UpdateSettingsRequest = serde_json::from_str(
        r#"{"barkUrl": "https://api.day.app/key", "telegramBotToken": "123:abc", "telegramChatId": "456"}"#,
    )
    .unwrap();
    assert_eq!(
        populated.bark_url,
        Some(Some("https://api.day.app/key".to_owned()))
    );
    assert_eq!(
        populated.telegram_bot_token,
        Some(Some("123:abc".to_owned()))
    );
    assert_eq!(populated.telegram_chat_id, Some(Some("456".to_owned())));
}
