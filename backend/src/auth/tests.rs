use axum::http::{HeaderMap, HeaderValue, header};
use proptest::prelude::*;

use super::{cookie_value, create_token, expired_session_cookie, session_cookie, verify_token};
use crate::{config::Config, storage::models::UserRow};

#[test]
fn hs256_session_token_round_trips_with_configured_provider() {
    let config = Config {
        web_bind_address: "127.0.0.1:3000".parse().unwrap(),
        database_path: "data/test.db".into(),
        jwt_secret: "test-secret-with-at-least-32-bytes".into(),
        encryption_key: "b".repeat(64),
        admin_username: "admin".into(),
        admin_password: "password".into(),
    };
    let user = UserRow {
        id: "test-user".into(),
        username: "test".into(),
        password_hash: "unused".into(),
        is_admin: Some(1),
        locale: Some("zh".into()),
        bark_url: None,
        bark_url_data: None,
        bark_url_iv: None,
        telegram_bot_token: None,
        telegram_bot_token_data: None,
        telegram_bot_token_iv: None,
        telegram_chat_id: None,
    };

    let token = create_token(&config, &user).unwrap();
    let claims = verify_token(&config, &token).unwrap();
    assert_eq!(claims.user_id, user.id);
    assert_eq!(claims.username, user.username);
    assert!(claims.is_admin);
    assert!(
        verify_token(
            &Config {
                jwt_secret: "a-different-secret-with-at-least-32-bytes".into(),
                ..config
            },
            &token
        )
        .is_none()
    );
}

proptest! {
    // Historical bugs: b24c54e (JWT HS256 iss/aud & secret isolation), f165551 (Secure cookie flag)
    #[test]
    fn prop_jwt_claims_round_trip_and_reject_other_secrets(
        user_id in "[a-zA-Z0-9-]{1,36}",
        username in "[a-zA-Z0-9_]{2,32}",
        is_admin in any::<bool>(),
        secret1 in "[a-zA-Z0-9]{32,64}",
        secret2 in "[a-zA-Z0-9]{32,64}",
        secure in any::<bool>(),
    ) {
        let config1 = Config {
            web_bind_address: "127.0.0.1:3000".parse().unwrap(),
            database_path: "data/test.db".into(),
            jwt_secret: secret1.clone(),
            encryption_key: "b".repeat(64),
            admin_username: "admin".into(),
            admin_password: "password".into(),
        };
        let user = UserRow {
            id: user_id.clone(),
            username: username.clone(),
            password_hash: "unused".into(),
            is_admin: Some(i64::from(is_admin)),
            locale: Some("zh".into()),
            bark_url: None,
            bark_url_data: None,
            bark_url_iv: None,
            telegram_bot_token: None,
            telegram_bot_token_data: None,
            telegram_bot_token_iv: None,
            telegram_chat_id: None,
        };

        let token = create_token(&config1, &user).unwrap();
        let claims = verify_token(&config1, &token).unwrap();
        prop_assert_eq!(claims.user_id, user_id);
        prop_assert_eq!(claims.username, username);
        prop_assert_eq!(claims.is_admin, is_admin);

        if secret1 != secret2 {
            let config2 = Config { jwt_secret: secret2, ..config1.clone() };
            prop_assert!(verify_token(&config2, &token).is_none());
        }

        let cookie = session_cookie(&token, secure);
        prop_assert!(HeaderValue::from_str(&cookie).is_ok());
        prop_assert!(cookie.contains("HttpOnly"));
        prop_assert!(cookie.contains("SameSite=Lax"));
        prop_assert_eq!(cookie.contains("; Secure"), secure);

        let expired = expired_session_cookie(secure);
        prop_assert!(HeaderValue::from_str(&expired).is_ok());
        prop_assert!(expired.contains("Max-Age=0"));
        prop_assert_eq!(expired.contains("; Secure"), secure);

        let mut headers = HeaderMap::new();
        headers.insert(
            header::COOKIE,
            HeaderValue::from_str(&format!("NEXT_LOCALE=zh; auth_token={token}; other=1")).unwrap(),
        );
        prop_assert_eq!(cookie_value(&headers, "auth_token"), Some(token.as_str()));
    }
}
