use proptest::prelude::*;

use super::valid_step_range;

proptest! {
    // Historical bug: 0113847 (step range validation 1..=200_000 and min <= max)
    #[test]
    fn prop_valid_step_range_iff_bounded_and_ordered(min in -1000..=300_000_i64, max in -1000..=300_000_i64) {
        let expected = (1..=200_000).contains(&min) && (1..=200_000).contains(&max) && min <= max;
        prop_assert_eq!(valid_step_range(min, max), expected);
    }
}
