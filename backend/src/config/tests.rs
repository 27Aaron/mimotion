use proptest::prelude::*;

use super::is_hex_64;

#[test]
fn accepts_only_32_byte_hex_keys() {
    assert!(is_hex_64(&"a".repeat(64)));
    assert!(!is_hex_64(&"a".repeat(63)));
    assert!(!is_hex_64(&format!("{}z", "a".repeat(63))));
}

proptest! {
    // Historical bug: b24c54e (ENCRYPTION_KEY must decode to exactly 32 bytes)
    #[test]
    fn prop_is_hex_64_iff_decodes_to_32_bytes(input in "[0-9a-fA-Fg-zG-Z]{0,80}") {
        let valid = is_hex_64(&input);
        let decodes_32 = input.len() == 64 && hex::decode(&input).is_ok_and(|bytes| bytes.len() == 32);
        prop_assert_eq!(valid, decodes_32);
    }
}
