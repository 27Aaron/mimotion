use proptest::prelude::*;

use super::{decrypt, encrypt, key_id};
use crate::config::Config;

fn config_with_key(encryption_key: String) -> Config {
    Config {
        web_bind_address: "127.0.0.1:3000".parse().unwrap(),
        database_path: "data/test.db".into(),
        jwt_secret: "a".repeat(32),
        encryption_key,
        admin_username: "admin".into(),
        admin_password: "password".into(),
    }
}

#[test]
fn round_trip_uses_the_legacy_compatible_shape() {
    let config = config_with_key("b".repeat(64));
    let (encrypted, iv) = encrypt(&config, "秘密凭据").unwrap();
    assert!(encrypted.starts_with(&format!("v1:{}:", key_id(&config))));
    assert_eq!(decrypt(&config, &encrypted, &iv).unwrap(), "秘密凭据");
}

proptest! {
    // Historical bugs: b24c54e (64-hex key, 12-byte GCM IV) & 600141d (crypto upgrade)
    #[test]
    fn prop_aes_gcm_round_trip_case_invariance_and_tamper_detection(
        key_hex in "[0-9a-fA-F]{64}",
        other_key_hex in "[0-9a-fA-F]{64}",
        plaintext in ".{0,200}",
    ) {
        let cfg = config_with_key(key_hex.clone());
        let (encrypted, iv) = encrypt(&cfg, &plaintext).unwrap();
        let (encrypted2, iv2) = encrypt(&cfg, &plaintext).unwrap();

        prop_assert_eq!(iv.len(), 24);
        prop_assert_ne!(iv.as_str(), iv2.as_str());
        prop_assert_ne!(encrypted.as_str(), encrypted2.as_str());
        let expected_prefix = format!("v1:{}:", key_id(&cfg));
        prop_assert!(encrypted.starts_with(&expected_prefix));

        // Round-trip holds regardless of ENCRYPTION_KEY hex casing.
        let cfg_upper = config_with_key(key_hex.to_ascii_uppercase());
        let cfg_lower = config_with_key(key_hex.to_ascii_lowercase());
        prop_assert_eq!(decrypt(&cfg_upper, &encrypted, &iv).unwrap(), plaintext.clone());
        prop_assert_eq!(decrypt(&cfg_lower, &encrypted, &iv).unwrap(), plaintext);

        // Flipping a nibble in IV must fail authentication.
        let mut tampered_iv = iv.into_bytes();
        tampered_iv[0] = if tampered_iv[0] == b'0' { b'1' } else { b'0' };
        let tampered_iv = String::from_utf8(tampered_iv).unwrap();
        prop_assert!(decrypt(&cfg, &encrypted, &tampered_iv).is_err());

        // Different key must fail decryption.
        if !key_hex.eq_ignore_ascii_case(&other_key_hex) {
            let other_cfg = config_with_key(other_key_hex);
            prop_assert!(decrypt(&other_cfg, &encrypted, &iv2).is_err());
        }
    }
}
