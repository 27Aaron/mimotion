use std::{
    net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr},
    time::Duration,
};

use anyhow::{Context, bail};
use serde::Serialize;
use sqlx::SqlitePool;
use tokio::net::lookup_host;
use url::Url;

use crate::{
    config::Config, security::crypto, storage::models::UserRow, storage::queries::find_user_by_id,
};

pub const BARK_ICON_URL: &str =
    "https://cdn.jsdelivr.net/gh/27Aaron/mimotion@main/frontend/public/icon.png?v=1";

#[derive(Debug, Clone)]
pub struct NotificationSecrets {
    pub bark_url: Option<String>,
    pub telegram_bot_token: Option<String>,
    pub telegram_chat_id: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct PushMessage<'a> {
    pub title: &'a str,
    pub body: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subtitle: Option<&'a str>,
}

pub fn decrypt_user_secrets(config: &Config, row: &UserRow) -> anyhow::Result<NotificationSecrets> {
    let bark_url = decrypt_secret(
        config,
        row.bark_url_data.as_deref(),
        row.bark_url_iv.as_deref(),
        row.bark_url.as_deref(),
    )?;
    let telegram_bot_token = decrypt_secret(
        config,
        row.telegram_bot_token_data.as_deref(),
        row.telegram_bot_token_iv.as_deref(),
        row.telegram_bot_token.as_deref(),
    )?;

    Ok(NotificationSecrets {
        bark_url,
        telegram_bot_token,
        telegram_chat_id: row.telegram_chat_id.clone(),
    })
}

pub async fn get_user_secrets(
    config: &Config,
    pool: &SqlitePool,
    user_id: &str,
) -> anyhow::Result<NotificationSecrets> {
    let row = find_user_by_id(pool, user_id)
        .await?
        .context("用户不存在")?;
    decrypt_user_secrets(config, &row)
}

const MAX_BARK_URL_LEN: usize = 2048;

pub async fn send_bark(
    _client: &reqwest::Client,
    url: &str,
    message: &PushMessage<'_>,
) -> anyhow::Result<()> {
    let Some((parsed_url, host, addrs)) = resolve_safe_bark_target(url).await else {
        bail!("Bark URL 不安全或格式无效");
    };
    let pinned_client = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(15))
        .resolve_to_addrs(&host, &addrs)
        .build()
        .context("创建 Bark HTTP 客户端失败")?;
    let response = pinned_client
        .post(parsed_url)
        .json(&serde_json::json!({
            "title": message.title,
            "subtitle": message.subtitle,
            "body": message.body,
            "sound": "fanfare",
            "group": "MiMotion",
            "icon": BARK_ICON_URL,
        }))
        .send()
        .await
        .context("Bark 推送请求失败")?;
    if !response.status().is_success() {
        bail!("Bark 推送失败: HTTP {}", response.status());
    }
    Ok(())
}

pub fn is_valid_telegram_bot_token(token: &str) -> bool {
    if token.is_empty() || token.len() > 128 {
        return false;
    }
    let Some((bot_id, secret)) = token.split_once(':') else {
        return false;
    };
    !bot_id.is_empty()
        && bot_id.bytes().all(|byte| byte.is_ascii_digit())
        && !secret.is_empty()
        && secret
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-')
}

pub async fn send_telegram(
    client: &reqwest::Client,
    bot_token: &str,
    chat_id: &str,
    message: &PushMessage<'_>,
) -> anyhow::Result<()> {
    let bot_token = bot_token.trim();
    let chat_id = chat_id.trim();
    if !is_valid_telegram_bot_token(bot_token) || chat_id.is_empty() || chat_id.len() > 64 {
        bail!("Telegram 配置无效");
    }
    let text = format_telegram_message(message);
    let response = client
        .post(format!(
            "https://api.telegram.org/bot{bot_token}/sendMessage"
        ))
        .json(&serde_json::json!({
            "chat_id": chat_id,
            "text": text,
            "parse_mode": "MarkdownV2",
        }))
        .send()
        .await
        .context("Telegram 推送请求失败")?;
    let status = response.status();
    let payload = response
        .json::<serde_json::Value>()
        .await
        .unwrap_or_default();
    if !status.is_success() || payload.get("ok").and_then(serde_json::Value::as_bool) != Some(true)
    {
        bail!(
            "Telegram 推送失败: {}",
            payload
                .get("description")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("未知错误")
        );
    }
    Ok(())
}

pub async fn is_safe_bark_target(value: &str) -> bool {
    resolve_safe_bark_target(value).await.is_some()
}

async fn resolve_safe_bark_target(value: &str) -> Option<(Url, String, Vec<SocketAddr>)> {
    if value.is_empty() || value.len() > MAX_BARK_URL_LEN {
        return None;
    }
    let url = Url::parse(value).ok()?;
    if !matches!(url.scheme(), "http" | "https")
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return None;
    }
    let host = url.host_str()?.to_owned();
    let normalized = host
        .trim_matches(['[', ']'])
        .trim_end_matches('.')
        .to_ascii_lowercase();
    if normalized.is_empty()
        || normalized == "localhost"
        || normalized.ends_with(".localhost")
        || normalized.ends_with(".local")
    {
        return None;
    }
    let port = url.port_or_known_default()?;
    if let Ok(address) = normalized.parse::<IpAddr>() {
        return is_public_address(address)
            .then(|| (url, normalized, vec![SocketAddr::new(address, port)]));
    }

    let addresses = lookup_host((normalized.as_str(), port))
        .await
        .ok()?
        .collect::<Vec<_>>();
    if addresses.is_empty() || !addresses.iter().all(|addr| is_public_address(addr.ip())) {
        return None;
    }
    Some((url, host, addresses))
}

fn decrypt_secret(
    config: &Config,
    data: Option<&str>,
    iv: Option<&str>,
    legacy: Option<&str>,
) -> anyhow::Result<Option<String>> {
    match (data, iv) {
        (Some(data), Some(iv)) => Ok(Some(crypto::decrypt(config, data, iv)?)),
        _ => Ok(legacy.map(str::to_owned)),
    }
}

fn is_public_address(address: IpAddr) -> bool {
    match address {
        IpAddr::V4(address) => is_public_v4(address),
        IpAddr::V6(address) => is_public_v6(address),
    }
}

fn is_public_v4(address: Ipv4Addr) -> bool {
    let octets = address.octets();
    octets[0] != 0
        && octets[0] < 240
        && !address.is_private()
        && !address.is_loopback()
        && !address.is_link_local()
        && !address.is_unspecified()
        && !address.is_broadcast()
        && !address.is_multicast()
        && !is_carrier_grade_v4(address)
        && !is_documentation_v4(address)
        && !is_benchmark_v4(address)
}

fn is_public_v6(address: Ipv6Addr) -> bool {
    if let Some(mapped) = address.to_ipv4_mapped() {
        return is_public_v4(mapped);
    }
    let segments = address.segments();
    let is_ipv4_compatible = segments[0..6] == [0, 0, 0, 0, 0, 0];
    let is_nat64 =
        (segments[0] == 0x0064 && segments[1] == 0xff9b && segments[2..6] == [0, 0, 0, 0])
            || (segments[0] == 0x0064 && segments[1] == 0xff9b && segments[2] == 0x0001);
    let is_discard = segments[0] == 0x0100 && segments[1..4] == [0, 0, 0];
    let is_documentation = segments[0] == 0x2001 && segments[1] == 0x0db8;
    let is_site_local = (segments[0] & 0xffc0) == 0xfec0;

    !address.is_loopback()
        && !address.is_unspecified()
        && !address.is_multicast()
        && !address.is_unique_local()
        && !address.is_unicast_link_local()
        && !is_ipv4_compatible
        && !is_nat64
        && !is_discard
        && !is_documentation
        && !is_site_local
}

fn is_carrier_grade_v4(address: Ipv4Addr) -> bool {
    let octets = address.octets();
    octets[0] == 100 && (64..=127).contains(&octets[1])
}

fn is_documentation_v4(address: Ipv4Addr) -> bool {
    let octets = address.octets();
    (octets[0] == 192 && octets[1] == 0 && (octets[2] == 0 || octets[2] == 2))
        || (octets[0] == 198 && octets[1] == 51 && octets[2] == 100)
        || (octets[0] == 203 && octets[1] == 0 && octets[2] == 113)
}

fn is_benchmark_v4(address: Ipv4Addr) -> bool {
    let octets = address.octets();
    octets[0] == 198 && (18..=19).contains(&octets[1])
}

fn escape_markdown(value: &str) -> String {
    value
        .chars()
        .flat_map(|character| {
            if matches!(
                character,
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
            ) || character == '\u{0060}'
            {
                vec!['\\', character]
            } else {
                vec![character]
            }
        })
        .collect()
}

fn format_telegram_message(message: &PushMessage<'_>) -> String {
    let subtitle = message
        .subtitle
        .map(|value| format!("\n_{}_", escape_markdown(value)))
        .unwrap_or_default();
    format!(
        "*{}*{}\n{}",
        escape_markdown(message.title),
        subtitle,
        escape_markdown(message.body)
    )
}

#[cfg(test)]
mod tests;
