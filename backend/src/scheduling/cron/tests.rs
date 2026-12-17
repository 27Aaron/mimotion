use chrono::{DateTime, TimeZone, Utc};
use chrono_tz::Asia::Shanghai;
use proptest::prelude::*;

use super::{
    CHINA_WORKDAY_CALENDAR_MODE, WEEKLY_CALENDAR_MODE, at_most_once_per_day, matches,
    matches_schedule, next_occurrence, next_occurrence_for_calendar_mode, normalize,
    normalize_for_calendar_mode,
};

#[test]
fn validates_the_five_field_ui_format() {
    assert_eq!(normalize(" 0 9 * * 1-5 "), Some("0 9 * * 1-5".to_owned()));
    assert!(normalize("0 9 * * 1-5/2").is_none());
    assert!(normalize("60 9 * * 1").is_none());
}

#[test]
fn evaluates_in_shanghai_time() {
    let utc = Utc.with_ymd_and_hms(2026, 8, 31, 1, 0, 0).unwrap();
    assert!(matches("0 9 * * 1", utc.timestamp_millis()));
}

#[test]
fn finds_the_next_minute() {
    let start = Utc.with_ymd_and_hms(2026, 8, 30, 0, 0, 30).unwrap();
    let next = next_occurrence("0 9 * * *", start.timestamp_millis()).unwrap();
    assert_eq!(
        DateTime::<Utc>::from_timestamp_millis(next)
            .unwrap()
            .to_rfc3339(),
        "2026-08-30T01:00:00+00:00"
    );
}

#[test]
fn normalizes_china_workday_schedules_to_all_weekdays() {
    assert_eq!(
        normalize_for_calendar_mode("0 9 * * 1-5", CHINA_WORKDAY_CALENDAR_MODE),
        Some("0 9 * * *".to_owned())
    );
}

#[test]
fn includes_makeup_workdays_and_skips_holidays() {
    let makeup_sunday = Utc.with_ymd_and_hms(2026, 1, 4, 1, 0, 0).unwrap();
    let new_year_holiday = Utc.with_ymd_and_hms(2026, 1, 1, 1, 0, 0).unwrap();
    assert!(matches_schedule(
        "0 9 * * *",
        CHINA_WORKDAY_CALENDAR_MODE,
        makeup_sunday.timestamp_millis()
    ));
    assert!(!matches_schedule(
        "0 9 * * *",
        CHINA_WORKDAY_CALENDAR_MODE,
        new_year_holiday.timestamp_millis()
    ));
}

#[test]
fn finds_the_next_china_workday() {
    let start = Utc.with_ymd_and_hms(2026, 1, 1, 1, 0, 30).unwrap();
    let next = next_occurrence_for_calendar_mode(
        "0 9 * * *",
        CHINA_WORKDAY_CALENDAR_MODE,
        start.timestamp_millis(),
    )
    .unwrap();
    assert_eq!(
        DateTime::<Utc>::from_timestamp_millis(next)
            .unwrap()
            .to_rfc3339(),
        "2026-01-04T01:00:00+00:00"
    );
}

fn shanghai(year: i32, month: u32, day: u32, hour: u32, minute: u32) -> i64 {
    Shanghai
        .with_ymd_and_hms(year, month, day, hour, minute, 0)
        .single()
        .unwrap()
        .timestamp_millis()
}

#[test]
fn starts_at_the_next_minute_when_already_on_a_match() {
    assert_eq!(
        next_occurrence("0 9 * * *", shanghai(2026, 8, 31, 9, 0)),
        Some(shanghai(2026, 9, 1, 9, 0))
    );
}

#[test]
fn jumps_to_the_next_step_inside_the_hour() {
    assert_eq!(
        next_occurrence("*/15 * * * *", shanghai(2026, 8, 31, 9, 0)),
        Some(shanghai(2026, 8, 31, 9, 15))
    );
}

#[test]
fn skips_months_that_do_not_contain_the_day() {
    assert_eq!(
        next_occurrence("0 0 31 * *", shanghai(2026, 1, 31, 0, 0)),
        Some(shanghai(2026, 3, 31, 0, 0))
    );
}

#[test]
fn returns_none_for_a_day_that_cannot_exist() {
    assert_eq!(
        next_occurrence("0 0 31 2 *", shanghai(2026, 1, 1, 0, 0)),
        None
    );
}

#[test]
fn treats_day_of_month_and_weekday_as_both_required() {
    // 2026-06-01 is a Monday, so the 15th that is also a Monday is 2026-06-15.
    assert_eq!(
        next_occurrence("0 9 15 * 1", shanghai(2026, 6, 1, 0, 0)),
        Some(shanghai(2026, 6, 15, 9, 0))
    );
}

#[test]
fn matches_sunday_as_both_zero_and_seven() {
    assert_eq!(
        next_occurrence("0 9 * * 0", shanghai(2026, 8, 29, 9, 0)),
        Some(shanghai(2026, 8, 30, 9, 0))
    );
    assert_eq!(
        next_occurrence("0 9 * * 7", shanghai(2026, 8, 29, 9, 0)),
        Some(shanghai(2026, 8, 30, 9, 0))
    );
    assert_eq!(
        next_occurrence("0 9 * * 5-7", shanghai(2026, 8, 29, 9, 0)),
        Some(shanghai(2026, 8, 30, 9, 0))
    );
    assert!(matches("0 9 * * 7", shanghai(2026, 8, 30, 9, 0)));
}

#[test]
fn includes_the_last_minute_of_the_search_window() {
    // 2028 is a leap year, so 366 days after 2027-03-01 00:00 is
    // 2028-03-01 00:00, the last minute the scanner checks.
    let start = shanghai(2027, 3, 1, 0, 0);
    assert_eq!(
        next_occurrence("0 0 1 3 *", start),
        Some(shanghai(2028, 3, 1, 0, 0))
    );
    // The next 29 February is more than 366 days away, so it is out of range.
    assert_eq!(
        next_occurrence("0 0 29 2 *", shanghai(2026, 3, 1, 0, 0)),
        None
    );
}

#[test]
fn accepts_a_single_time_of_day() {
    for expression in [
        "0 9 * * *",
        "30 18 * * 0",
        "0 9 * * 1-5",
        "0 9 1 1 *",
        "0-0 9 * * *",
    ] {
        assert!(at_most_once_per_day(expression), "{expression}");
    }
}

#[test]
fn rejects_a_schedule_that_can_fire_more_than_once_per_day() {
    for expression in [
        "* * * * *",
        "*/10 9 * * *",
        "0 * * * *",
        "0 9-17 * * *",
        "0,30 9 * * *",
        "0 9,18 * * *",
        "0 */2 * * *",
        "*,5 9 * * *",
        "*,* 9 * * *",
    ] {
        assert!(!at_most_once_per_day(expression), "{expression}");
    }
}

#[test]
fn treats_wildcard_inside_comma_list_and_empty_steps_consistently() {
    assert!(matches("*,5 9 * * *", shanghai(2026, 8, 31, 9, 17)));
    assert!(matches("*,* 9 * * *", shanghai(2026, 8, 31, 9, 17)));
    assert!(normalize("0 9 */40 * *").is_none());
}

fn field_strategy(min: u32, max: u32) -> impl Strategy<Value = String> {
    let single = (min..=max).prop_map(|v| v.to_string());
    let range = (min..=max)
        .prop_flat_map(move |start| (Just(start), start..=max))
        .prop_map(|(start, end)| format!("{start}-{end}"));
    let step = (1..=max.max(1)).prop_map(|s| format!("*/{s}"));
    let part = prop_oneof![Just("*".to_owned()), single, range, step];
    prop::collection::vec(part, 1..=3).prop_map(|parts| parts.join(","))
}

fn cron_expression_strategy() -> impl Strategy<Value = String> {
    (
        field_strategy(0, 59),
        field_strategy(0, 23),
        field_strategy(1, 31),
        field_strategy(1, 12),
        field_strategy(0, 7),
    )
        .prop_map(|(m, h, dom, mon, dow)| format!("{m} {h} {dom} {mon} {dow}"))
}

proptest! {
    // Historical bug: 1ce79a3 (sub-daily cron rejection), d8fd2fc (step syntax), #96 (comma `*`)
    #[test]
    fn prop_normalize_is_idempotent(expr in cron_expression_strategy()) {
        let normalized = normalize(&expr).expect("generated cron expression must normalize");
        let padded = format!("  {normalized}  ");
        prop_assert_eq!(normalize(&normalized), Some(normalized.clone()));
        prop_assert_eq!(normalize(&padded), Some(normalized));
    }

    // Historical bug: 1ce79a3 (reject sub-daily cron expressions) & #96 (`*,5`)
    #[test]
    fn prop_at_most_once_per_day_matches_24h_shanghai_count(
        min_field in field_strategy(0, 59),
        hour_field in field_strategy(0, 23),
    ) {
        let expr = format!("{min_field} {hour_field} * * *");
        let day_start = shanghai(2026, 8, 31, 0, 0);
        let hits = (0..1440_i64)
            .filter(|offset| matches(&expr, day_start + offset * 60_000))
            .count();
        prop_assert_eq!(at_most_once_per_day(&expr), hits == 1);
    }

    // Historical bug: 727183e (accept 7 as Sunday in cron) & #96 (5-7 range)
    #[test]
    fn prop_sunday_seven_matches_identically_to_zero(
        minute in 0..60_u32,
        hour in 0..24_u32,
        ts in shanghai(2026, 1, 1, 0, 0)..shanghai(2026, 12, 31, 23, 59),
    ) {
        let zero = format!("{minute} {hour} * * 0");
        let seven = format!("{minute} {hour} * * 7");
        prop_assert_eq!(matches(&zero, ts), matches(&seven, ts));
        prop_assert_eq!(next_occurrence(&zero, ts), next_occurrence(&seven, ts));

        let range_seven = format!("{minute} {hour} * * 5-7");
        let list_zero = format!("{minute} {hour} * * 0,5,6");
        prop_assert_eq!(matches(&range_seven, ts), matches(&list_zero, ts));
        prop_assert_eq!(next_occurrence(&range_seven, ts), next_occurrence(&list_zero, ts));
    }

    // Core invariant: next_occurrence_for_calendar_mode is strictly > after_ms,
    // aligned to a minute, matches_schedule is true, and no earlier minute matches.
    #[test]
    fn prop_next_occurrence_is_sound_and_minimal(
        minute in field_strategy(0, 59),
        hour in field_strategy(0, 23),
        dow in field_strategy(0, 7),
        china_workday in any::<bool>(),
        after_ms in shanghai(2026, 1, 1, 0, 0)..shanghai(2026, 12, 1, 0, 0),
    ) {
        let mode = if china_workday {
            CHINA_WORKDAY_CALENDAR_MODE
        } else {
            WEEKLY_CALENDAR_MODE
        };
        let raw = format!("{minute} {hour} * * {dow}");
        let expr = normalize_for_calendar_mode(&raw, mode).unwrap();
        if china_workday {
            prop_assert!(expr.ends_with(" *"));
        }
        if let Some(next) = next_occurrence_for_calendar_mode(&expr, mode, after_ms) {
            prop_assert!(next > after_ms);
            prop_assert_eq!(next.rem_euclid(60_000), 0);
            prop_assert!(matches_schedule(&expr, mode, next));

            let first_candidate = (after_ms - after_ms.rem_euclid(60_000)) + 60_000;
            // Verify minimality exhaustively up to 48 hours between first_candidate and next.
            let span_minutes = ((next - first_candidate) / 60_000).min(48 * 60);
            for offset in 0..span_minutes {
                let probe = first_candidate + offset * 60_000;
                prop_assert!(
                    !matches_schedule(&expr, mode, probe),
                    "found earlier match {probe} before {next} for {expr} ({mode})"
                );
            }
        }
    }
}
