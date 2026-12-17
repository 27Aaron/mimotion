use std::net::{IpAddr, Ipv4Addr};

use proptest::prelude::*;

use super::{
    PushMessage, escape_markdown, format_telegram_message, is_public_address, is_safe_bark_target,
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

fn is_markdown_v2_special(ch: char) -> bool {
    matches!(
        ch,
        '\\' | '_'
            | '*'
            | '['
            | ']'
            | '('
            | ')'
            | '~'
            | '>'
            | '#'
            | '+'
            | '-'
            | '='
            | '|'
            | '{'
            | '}'
            | '.'
            | '!'
            | '`'
    )
}

proptest! {
    // Historical bug: b24c54e (SSRF protection) & #96 (IPv4-mapped IPv6 bypass)
    #[test]
    fn prop_ipv4_mapped_ipv6_matches_ipv4_public_policy(a in 0..=255_u8, b in 0..=255_u8, c in 0..=255_u8, d in 0..=255_u8) {
        let v4 = Ipv4Addr::new(a, b, c, d);
        let mapped_v6 = v4.to_ipv6_mapped();
        prop_assert_eq!(is_public_address(IpAddr::V6(mapped_v6)), is_public_address(IpAddr::V4(v4)));

        // Non-public IPv4 families must always be rejected in both forms.
        let is_known_non_public = a == 0
            || a == 10
            || a == 127
            || a >= 224
            || (a == 100 && (64..=127).contains(&b))
            || (a == 169 && b == 254)
            || (a == 172 && (16..=31).contains(&b))
            || (a == 192 && b == 168)
            || (a == 198 && (18..=19).contains(&b))
            || (a == 198 && b == 51 && c == 100)
            || (a == 203 && b == 0 && c == 113);
        if is_known_non_public {
            prop_assert!(!is_public_address(IpAddr::V4(v4)));
            prop_assert!(!is_public_address(IpAddr::V6(mapped_v6)));
        }
    }

    // Historical bug: 89e1394 (Telegram line breaks) & #96 (MarkdownV2 backslash escaping)
    #[test]
    fn prop_telegram_escaping_neutralizes_all_reserved_chars(
        title in ".{0,40}",
        subtitle in proptest::option::of(".{0,40}"),
        body in ".{0,80}",
    ) {
        let escaped_body = escape_markdown(&body);
        let mut chars = escaped_body.chars();
        while let Some(ch) = chars.next() {
            if ch == '\\' {
                let next = chars.next();
                prop_assert!(next.is_some_and(is_markdown_v2_special));
            } else {
                prop_assert!(!is_markdown_v2_special(ch));
            }
        }

        let message = PushMessage {
            title: &title,
            body: &body,
            subtitle: subtitle.as_deref(),
        };
        let formatted = format_telegram_message(&message);
        let expected_newlines = 1
            + usize::from(subtitle.is_some())
            + title.matches('\n').count()
            + subtitle.as_deref().map_or(0, |s| s.matches('\n').count())
            + body.matches('\n').count();
        prop_assert_eq!(formatted.matches('\n').count(), expected_newlines);
    }

    // Historical bug: #96 (Telegram bot token URL path/fragment injection)
    #[test]
    fn prop_telegram_bot_token_validation(
        bot_id in "[0-9]{1,12}",
        secret in "[A-Za-z0-9_-]{1,40}",
        bad_char in prop_oneof![Just('/'), Just('?'), Just('#'), Just(' '), Just('@'), Just('\\')],
    ) {
        let valid = format!("{bot_id}:{secret}");
        prop_assert!(is_valid_telegram_bot_token(&valid));
        let injected = format!("{bot_id}:{secret}{bad_char}extra");
        prop_assert!(!is_valid_telegram_bot_token(&injected));
    }
}
