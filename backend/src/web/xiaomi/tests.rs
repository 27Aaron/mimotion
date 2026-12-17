use proptest::prelude::*;

use super::truncate_utf8_bytes;

proptest! {
    // Historical bug: #96 (default nickname > 64 bytes broke partial PUT /api/xiaomi)
    #[test]
    fn prop_truncate_utf8_bytes_preserves_utf8_and_prefix_limit(
        input in ".{0,200}",
        max_bytes in 0..=128_usize,
    ) {
        let truncated = truncate_utf8_bytes(&input, max_bytes);
        prop_assert!(truncated.len() <= max_bytes);
        prop_assert!(input.starts_with(&truncated));
        if input.len() <= max_bytes {
            prop_assert_eq!(truncated, input);
        }
    }
}
