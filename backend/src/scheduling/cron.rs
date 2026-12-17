use chinese_holiday::{Ymd, chinese_holiday};
use chrono::{DateTime, Datelike, Duration, NaiveDate, TimeZone, Timelike, Utc};
use chrono_tz::Asia::Shanghai;

const FIELD_RANGES: [(u32, u32); 5] = [(0, 59), (0, 23), (1, 31), (1, 12), (0, 7)];
pub const WEEKLY_CALENDAR_MODE: &str = "weekly";
pub const CHINA_WORKDAY_CALENDAR_MODE: &str = "china_workday";

pub fn normalize(expression: &str) -> Option<String> {
    let normalized = expression.split_whitespace().collect::<Vec<_>>().join(" ");
    CronMask::compile(&normalized)?;
    Some(normalized)
}

pub fn normalize_for_calendar_mode(expression: &str, calendar_mode: &str) -> Option<String> {
    if !is_valid_calendar_mode(calendar_mode) {
        return None;
    }
    let normalized = normalize(expression)?;
    if calendar_mode != CHINA_WORKDAY_CALENDAR_MODE {
        return Some(normalized);
    }

    let mut fields = normalized
        .split_whitespace()
        .map(str::to_owned)
        .collect::<Vec<_>>();
    fields[4] = "*".to_owned();
    Some(fields.join(" "))
}

pub fn is_valid_calendar_mode(calendar_mode: &str) -> bool {
    matches!(
        calendar_mode,
        WEEKLY_CALENDAR_MODE | CHINA_WORKDAY_CALENDAR_MODE
    )
}

pub fn matches(expression: &str, timestamp_ms: i64) -> bool {
    let Some(date) = DateTime::<Utc>::from_timestamp_millis(timestamp_ms) else {
        return false;
    };
    let Some(mask) = CronMask::compile(expression) else {
        return false;
    };
    let local = date.with_timezone(&Shanghai);
    mask.minutes[local.minute() as usize]
        && mask.hours[local.hour() as usize]
        && mask.days[local.day() as usize]
        && mask.months[local.month() as usize]
        && mask.weekdays[local.weekday().num_days_from_sunday() as usize]
}

pub fn matches_schedule(expression: &str, calendar_mode: &str, timestamp_ms: i64) -> bool {
    if !matches(expression, timestamp_ms) {
        return false;
    }
    match calendar_mode {
        WEEKLY_CALENDAR_MODE => true,
        CHINA_WORKDAY_CALENDAR_MODE => is_china_workday(timestamp_ms),
        _ => false,
    }
}

const SEARCH_MINUTES: i64 = 366 * 24 * 60;

struct CronMask {
    minutes: [bool; 60],
    hours: [bool; 24],
    days: [bool; 32],
    months: [bool; 13],
    weekdays: [bool; 7],
}

impl CronMask {
    fn compile(expression: &str) -> Option<Self> {
        let fields = expression.split_whitespace().collect::<Vec<_>>();
        if fields.len() != 5 {
            return None;
        }
        Some(Self {
            minutes: parse_field_mask::<60>(fields[0], FIELD_RANGES[0], false)?,
            hours: parse_field_mask::<24>(fields[1], FIELD_RANGES[1], false)?,
            days: parse_field_mask::<32>(fields[2], FIELD_RANGES[2], false)?,
            months: parse_field_mask::<13>(fields[3], FIELD_RANGES[3], false)?,
            weekdays: parse_field_mask::<7>(fields[4], FIELD_RANGES[4], true)?,
        })
    }
}

fn parse_field_mask<const N: usize>(
    field: &str,
    (min, max): (u32, u32),
    is_weekday: bool,
) -> Option<[bool; N]> {
    if field.is_empty() {
        return None;
    }
    let mut values = [false; N];
    let mut any = false;
    for part in field.split(',') {
        if part.is_empty() {
            return None;
        }
        if part == "*" {
            let upper = if is_weekday { 6 } else { max };
            for value in min..=upper {
                values[value as usize] = true;
                any = true;
            }
            continue;
        }
        if let Some(step) = part.strip_prefix("*/") {
            let step = step.parse::<u32>().ok()?;
            if step == 0 {
                return None;
            }
            let upper = if is_weekday { 6 } else { max };
            for value in min..=upper {
                if value.is_multiple_of(step) {
                    values[value as usize] = true;
                    any = true;
                }
            }
            continue;
        }
        if let Some((start, end)) = part.split_once('-') {
            let start = start.parse::<u32>().ok()?;
            let end = end.parse::<u32>().ok()?;
            if start > end || start < min || end > max {
                return None;
            }
            for value in start..=end {
                let slot = if is_weekday { value % 7 } else { value };
                values[slot as usize] = true;
                any = true;
            }
            continue;
        }
        let value = part.parse::<u32>().ok()?;
        if value < min || value > max {
            return None;
        }
        let slot = if is_weekday { value % 7 } else { value };
        values[slot as usize] = true;
        any = true;
    }
    any.then_some(values)
}

pub fn at_most_once_per_day(expression: &str) -> bool {
    let Some(mask) = CronMask::compile(expression) else {
        return false;
    };
    mask.minutes.iter().filter(|value| **value).count() == 1
        && mask.hours.iter().filter(|value| **value).count() == 1
}

pub fn next_occurrence(expression: &str, after_ms: i64) -> Option<i64> {
    next_occurrence_for_calendar_mode(expression, WEEKLY_CALENDAR_MODE, after_ms)
}

pub fn next_occurrence_for_calendar_mode(
    expression: &str,
    calendar_mode: &str,
    after_ms: i64,
) -> Option<i64> {
    if !is_valid_calendar_mode(calendar_mode) {
        return None;
    }
    let mask = CronMask::compile(expression)?;
    let start = DateTime::<Utc>::from_timestamp_millis(after_ms)?
        .checked_add_signed(Duration::minutes(1))?
        .with_second(0)?
        .with_nanosecond(0)?;
    let last_ms = start
        .checked_add_signed(Duration::minutes(SEARCH_MINUTES - 1))?
        .timestamp_millis();
    let mut cursor = start.with_timezone(&Shanghai);

    loop {
        let cursor_ms = cursor.timestamp_millis();
        if cursor_ms > last_ms {
            return None;
        }
        if !mask.months[cursor.month() as usize] {
            cursor = next_month_start(cursor)?;
            continue;
        }
        let weekday = cursor.weekday().num_days_from_sunday() as usize;
        let date_matches = mask.days[cursor.day() as usize] && mask.weekdays[weekday];
        let workday_matches =
            calendar_mode != CHINA_WORKDAY_CALENDAR_MODE || is_china_workday(cursor_ms);
        if !date_matches || !workday_matches {
            cursor = next_day_start(cursor)?;
            continue;
        }
        if !mask.hours[cursor.hour() as usize] {
            cursor = next_hour_start(cursor, &mask)?;
            continue;
        }
        if !mask.minutes[cursor.minute() as usize] {
            cursor = next_minute(cursor, &mask)?;
            continue;
        }
        return Some(cursor_ms);
    }
}

fn next_month_start(local: DateTime<chrono_tz::Tz>) -> Option<DateTime<chrono_tz::Tz>> {
    let (year, month) = if local.month() == 12 {
        (local.year() + 1, 1)
    } else {
        (local.year(), local.month() + 1)
    };
    Shanghai.with_ymd_and_hms(year, month, 1, 0, 0, 0).single()
}

fn next_day_start(local: DateTime<chrono_tz::Tz>) -> Option<DateTime<chrono_tz::Tz>> {
    let next = local.date_naive().succ_opt()?;
    Shanghai
        .with_ymd_and_hms(next.year(), next.month(), next.day(), 0, 0, 0)
        .single()
}

fn next_hour_start(
    local: DateTime<chrono_tz::Tz>,
    mask: &CronMask,
) -> Option<DateTime<chrono_tz::Tz>> {
    let date = local.date_naive();
    for hour in (local.hour() + 1)..24 {
        if mask.hours[hour as usize] {
            return Shanghai
                .with_ymd_and_hms(date.year(), date.month(), date.day(), hour, 0, 0)
                .single();
        }
    }
    next_day_start(local)
}

fn next_minute(local: DateTime<chrono_tz::Tz>, mask: &CronMask) -> Option<DateTime<chrono_tz::Tz>> {
    let date = local.date_naive();
    let hour = local.hour();
    for minute in (local.minute() + 1)..60 {
        if mask.minutes[minute as usize] {
            return Shanghai
                .with_ymd_and_hms(date.year(), date.month(), date.day(), hour, minute, 0)
                .single();
        }
    }
    next_hour_start(local, mask)
}

fn is_china_workday(timestamp_ms: i64) -> bool {
    let Some(date) = DateTime::<Utc>::from_timestamp_millis(timestamp_ms) else {
        return false;
    };
    let local = date.with_timezone(&Shanghai);
    let local_date = local.date_naive();
    let supported_start = NaiveDate::from_ymd_opt(2004, 1, 1).expect("valid date");
    // chinese_holiday 2026.0.1 embeds official adjustment data through 2026-12-25.
    // Keep a weekday fallback outside that range until the annual crate data is updated.
    let supported_end = NaiveDate::from_ymd_opt(2026, 12, 25).expect("valid date");
    if local_date < supported_start || local_date > supported_end {
        return local.weekday().number_from_monday() <= 5;
    }
    let ymd = Ymd::new(
        local_date.year() as u16,
        local_date.month() as u8,
        local_date.day() as u8,
    );
    chinese_holiday(ymd).is_workday()
}

pub fn timestamp_to_iso(timestamp_ms: Option<i64>) -> Option<String> {
    timestamp_ms
        .and_then(DateTime::<Utc>::from_timestamp_millis)
        .map(|date| date.to_rfc3339())
}

pub fn timestamp_to_iso_or_raw(timestamp_ms: i64) -> String {
    timestamp_to_iso(Some(timestamp_ms)).unwrap_or_else(|| timestamp_ms.to_string())
}

#[cfg(test)]
mod tests {
    use chrono::{DateTime, TimeZone, Utc};
    use chrono_tz::Asia::Shanghai;

    use super::{
        CHINA_WORKDAY_CALENDAR_MODE, at_most_once_per_day, matches, matches_schedule,
        next_occurrence, next_occurrence_for_calendar_mode, normalize, normalize_for_calendar_mode,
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
}
