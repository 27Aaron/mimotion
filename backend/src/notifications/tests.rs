use std::net::IpAddr;

use super::{
    PushMessage, format_telegram_message, is_public_address, is_safe_bark_target,
    is_valid_telegram_bot_token,
};

#[test]
fn formats_telegram_message_with_real_line_breaks() {
    let message = PushMessage {
        title: "MiMotion 测试推送",
        body: "如果你看到这条消息，说明 Telegram 推送配置成功！",
        subtitle: None,
    };

    let text = format_telegram_message(&message);

    assert_eq!(
        text,
        "*MiMotion 测试推送*\n如果你看到这条消息，说明 Telegram 推送配置成功！"
    );
    assert!(!text.contains("\\n"));
}

#[test]
fn keeps_subtitle_on_its_own_line() {
    let message = PushMessage {
        title: "Title",
        body: "Body",
        subtitle: Some("Subtitle"),
    };

    assert_eq!(
        format_telegram_message(&message),
        "*Title*\n_Subtitle_\nBody"
    );
}

#[test]
fn escapes_backslashes_and_markdown_v2_characters() {
    let message = PushMessage {
        title: "MiMotion",
        body: r"error (401) with \ backslash.",
        subtitle: Some(r"sub\"),
    };

    let text = format_telegram_message(&message);
    assert_eq!(
        text,
        r"*MiMotion*
_sub\\_
error \(401\) with \\ backslash\."
    );
}

#[test]
fn rejects_ipv4_mapped_ipv6_and_special_use_addresses() {
    for blocked in [
        "127.0.0.1",
        "10.0.0.1",
        "169.254.169.254",
        "0.0.0.1",
        "240.0.0.1",
        "198.51.100.1",
        "::1",
        "::ffff:127.0.0.1",
        "::ffff:169.254.169.254",
        "::ffff:10.0.0.1",
        "64:ff9b::7f00:1",
        "2001:db8::1",
        "fec0::1",
    ] {
        let ip: IpAddr = blocked.parse().unwrap();
        assert!(!is_public_address(ip), "expected {blocked} to be blocked");
    }

    for allowed in ["1.1.1.1", "8.8.8.8", "198.51.1.1", "2606:4700:4700::1111"] {
        let ip: IpAddr = allowed.parse().unwrap();
        assert!(is_public_address(ip), "expected {allowed} to be allowed");
    }
}

#[tokio::test]
async fn rejects_ssrf_bark_urls() {
    for target in [
        "http://[::ffff:127.0.0.1]:3000/secret",
        "http://[::ffff:169.254.169.254]/latest/meta-data/",
        "http://0.0.0.1/test",
        "http://localhost./test",
        "http://foo.local./test",
        &format!("https://1.1.1.1/{}", "a".repeat(2048)),
    ] {
        assert!(
            !is_safe_bark_target(target).await,
            "expected {target} to be rejected"
        );
    }
}

#[test]
fn validates_telegram_bot_token_against_path_injection() {
    assert!(is_valid_telegram_bot_token("123456789:ABCdef_0123-xyz"));
    for invalid in [
        "",
        "no-colon-token",
        "abc:secret",
        "123:secret/deleteWebhook#",
        "123:secret?foo=bar",
        "123:secret with space",
        "123:",
    ] {
        assert!(
            !is_valid_telegram_bot_token(invalid),
            "expected {invalid:?} to be rejected"
        );
    }
}
