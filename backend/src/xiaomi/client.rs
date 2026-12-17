use std::{sync::OnceLock, time::Duration};

use chrono::{DateTime, Datelike, Utc};
use chrono_tz::Asia::Shanghai;
use serde_json::Value;

const FIXED_UTC8_START_MS: i64 = 694_224_000_000;
const SHANGHAI_OFFSET_MS: i64 = 8 * 60 * 60 * 1000;

const DATA_JSON_TEMPLATE: &str = include_str!("data_template.txt");
const DEFAULT_DEVICE_ID: &str = "DA932FFFFE8816E7";
const DATE_MARKER: &str = "2021-08-07";
const STEP_MARKER: &str = "%5C%22ttl%5C%22%3A18272";
const STEP_PREFIX: &str = "%5C%22ttl%5C%22%3A";

struct TemplateParts {
    before_first: &'static str,
    between: &'static str,
    after_second: &'static str,
    date_first: bool,
}

fn template_parts() -> &'static TemplateParts {
    static PARTS: OnceLock<TemplateParts> = OnceLock::new();
    PARTS.get_or_init(|| {
        let trimmed = DATA_JSON_TEMPLATE.trim_end();
        let date_pos = trimmed
            .find(DATE_MARKER)
            .expect("data_template.txt must contain date marker");
        let step_pos = trimmed
            .find(STEP_MARKER)
            .expect("data_template.txt must contain step marker");
        if date_pos < step_pos {
            TemplateParts {
                before_first: &trimmed[..date_pos],
                between: &trimmed[date_pos + DATE_MARKER.len()..step_pos],
                after_second: &trimmed[step_pos + STEP_MARKER.len()..],
                date_first: true,
            }
        } else {
            TemplateParts {
                before_first: &trimmed[..step_pos],
                between: &trimmed[step_pos + STEP_MARKER.len()..date_pos],
                after_second: &trimmed[date_pos + DATE_MARKER.len()..],
                date_first: false,
            }
        }
    })
}

#[inline]
fn push_form_encoded(out: &mut String, value: &str) {
    if value
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'*'))
    {
        out.push_str(value);
    } else {
        for chunk in url::form_urlencoded::byte_serialize(value.as_bytes()) {
            out.push_str(chunk);
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ZeppErrorCode {
    TokenExpired,
    RateLimited,
    NetworkError,
    RemoteError,
    ProtocolError,
}

#[derive(Debug, Clone)]
pub struct SetStepResult {
    pub success: bool,
    pub error: Option<String>,
    pub error_code: Option<ZeppErrorCode>,
    pub retryable: bool,
}

#[inline]
fn push_i64(out: &mut String, value: i64) {
    let mut buf = [0_u8; 20];
    let mut pos = buf.len();
    let negative = value < 0;
    let mut n = value.unsigned_abs();
    loop {
        pos -= 1;
        buf[pos] = b'0' + (n % 10) as u8;
        n /= 10;
        if n == 0 {
            break;
        }
    }
    if negative {
        pos -= 1;
        buf[pos] = b'-';
    }
    // SAFETY: digits and '-' are strictly ASCII UTF-8.
    out.push_str(std::str::from_utf8(&buf[pos..]).expect("ascii digits"));
}

#[inline]
fn push_shanghai_date(out: &mut String, now: DateTime<Utc>) {
    let timestamp_ms = now.timestamp_millis();
    let (year, month, day) = if let Some(shanghai_ms) = (timestamp_ms >= FIXED_UTC8_START_MS)
        .then(|| timestamp_ms.checked_add(SHANGHAI_OFFSET_MS))
        .flatten()
        && let Some(dt) = DateTime::<Utc>::from_timestamp_millis(shanghai_ms)
    {
        (dt.year(), dt.month(), dt.day())
    } else {
        let local = now.with_timezone(&Shanghai);
        (local.year(), local.month(), local.day())
    };
    let y = year.unsigned_abs();
    let buf = [
        b'0' + ((y / 1000) % 10) as u8,
        b'0' + ((y / 100) % 10) as u8,
        b'0' + ((y / 10) % 10) as u8,
        b'0' + (y % 10) as u8,
        b'-',
        b'0' + (month / 10) as u8,
        b'0' + (month % 10) as u8,
        b'-',
        b'0' + (day / 10) as u8,
        b'0' + (day % 10) as u8,
    ];
    out.push_str(std::str::from_utf8(&buf).expect("ascii date"));
}

pub fn build_set_steps_request(
    device_id: &str,
    xiaomi_user_id: &str,
    steps: i64,
    now: DateTime<Utc>,
    request_id: &str,
) -> (String, String) {
    let timestamp = now.timestamp_millis();
    let last_sync_time = now.timestamp() - 120;
    let device_id = if device_id.is_empty() {
        DEFAULT_DEVICE_ID
    } else {
        device_id
    };

    let mut url = String::with_capacity(80 + request_id.len());
    url.push_str("https://api-mifit-cn.huami.com/v1/data/band_data.json?&t=");
    push_i64(&mut url, timestamp);
    url.push_str("&r=");
    push_form_encoded(&mut url, request_id);

    let parts = template_parts();
    let mut body = String::with_capacity(
        DATA_JSON_TEMPLATE.len() + xiaomi_user_id.len() + device_id.len() + 96,
    );
    body.push_str("userid=");
    push_form_encoded(&mut body, xiaomi_user_id);
    body.push_str("&last_sync_data_time=");
    push_i64(&mut body, last_sync_time);
    body.push_str("&device_type=0&last_deviceid=");
    push_form_encoded(&mut body, device_id);
    body.push_str("&data_json=");
    body.push_str(parts.before_first);
    if parts.date_first {
        push_shanghai_date(&mut body, now);
        body.push_str(parts.between);
        body.push_str(STEP_PREFIX);
        push_i64(&mut body, steps);
    } else {
        body.push_str(STEP_PREFIX);
        push_i64(&mut body, steps);
        body.push_str(parts.between);
        push_shanghai_date(&mut body, now);
    }
    body.push_str(parts.after_second);

    (url, body)
}

pub async fn set_steps(
    client: &reqwest::Client,
    token: &str,
    device_id: &str,
    xiaomi_user_id: &str,
    steps: i64,
) -> SetStepResult {
    let now = Utc::now();
    let request_id = uuid::Uuid::new_v4().to_string();
    let (url, body) = build_set_steps_request(device_id, xiaomi_user_id, steps, now, &request_id);
    let response = match tokio::time::timeout(
        Duration::from_secs(30),
        client
            .post(url)
            .header("apptoken", token)
            .header("Content-Type", "application/x-www-form-urlencoded")
            .body(body)
            .send(),
    )
    .await
    {
        Ok(Ok(response)) => response,
        Ok(Err(error)) => {
            return SetStepResult {
                success: false,
                error: Some(error.to_string()),
                error_code: Some(ZeppErrorCode::NetworkError),
                retryable: true,
            };
        }
        Err(_) => {
            return SetStepResult {
                success: false,
                error: Some("Zepp 请求超时".to_owned()),
                error_code: Some(ZeppErrorCode::NetworkError),
                retryable: true,
            };
        }
    };

    if response.status().as_u16() != 200 {
        let status = response.status().as_u16();
        let response_text = response.text().await.unwrap_or_default();
        return classify_http_failure(status, &response_text);
    }

    let response_data = match response.json::<Value>().await {
        Ok(value) => value,
        Err(error) => {
            let is_transport = error.is_timeout() || error.is_body();
            return SetStepResult {
                success: false,
                error: Some(if is_transport {
                    format!("读取 Zepp 响应失败: {error}")
                } else {
                    "Zepp 返回了无法解析的响应".to_owned()
                }),
                error_code: Some(if is_transport {
                    ZeppErrorCode::NetworkError
                } else {
                    ZeppErrorCode::ProtocolError
                }),
                retryable: is_transport,
            };
        }
    };
    let message = response_data
        .get("message")
        .and_then(Value::as_str)
        .map(str::to_owned);
    if message.as_deref() == Some("success") {
        return SetStepResult {
            success: true,
            error: None,
            error_code: None,
            retryable: false,
        };
    }

    classify_vendor_failure(message.as_deref(), &response_data)
}

fn classify_http_failure(status: u16, response_text: &str) -> SetStepResult {
    let excerpt = response_text.chars().take(200).collect::<String>();
    if status == 401 || status == 403 {
        return SetStepResult {
            success: false,
            error: Some(format!("Zepp 登录凭证已失效 ({status})")),
            error_code: Some(ZeppErrorCode::TokenExpired),
            retryable: false,
        };
    }
    if status == 429 {
        return SetStepResult {
            success: false,
            error: Some("Zepp 请求过于频繁".to_owned()),
            error_code: Some(ZeppErrorCode::RateLimited),
            retryable: true,
        };
    }

    SetStepResult {
        success: false,
        error: Some(if excerpt.is_empty() {
            format!("Zepp 请求异常: {status}")
        } else {
            format!("Zepp 请求异常: {status} {excerpt}")
        }),
        error_code: Some(if status >= 500 {
            ZeppErrorCode::RemoteError
        } else {
            ZeppErrorCode::ProtocolError
        }),
        retryable: status >= 500,
    }
}

fn classify_vendor_failure(message: Option<&str>, response_data: &Value) -> SetStepResult {
    let normalized = message.unwrap_or_default().to_ascii_lowercase();
    let code_is_expired = response_data.get("code").is_some_and(|code| match code {
        Value::String(s) => s.contains("0104"),
        Value::Number(n) => n.as_u64() == Some(104),
        _ => false,
    });
    let token_expired = code_is_expired
        || normalized.contains("token")
        || normalized.contains("auth")
        || normalized.contains("0104")
        || normalized.contains("登录失效");
    let fallback = serde_json::to_string(response_data).unwrap_or_default();
    let detail = message
        .map(str::to_owned)
        .unwrap_or_else(|| fallback.chars().take(200).collect());

    SetStepResult {
        success: false,
        error: Some(format!("设置步数失败: {detail}")),
        error_code: Some(if token_expired {
            ZeppErrorCode::TokenExpired
        } else {
            ZeppErrorCode::RemoteError
        }),
        retryable: !token_expired,
    }
}

#[cfg(test)]
mod tests;
