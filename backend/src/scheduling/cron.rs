use chinese_holiday::{Ymd, chinese_holiday};
use chrono::{DateTime, Datelike, NaiveDate, TimeZone, Timelike, Utc};
use chrono_tz::Asia::Shanghai;

const FIELD_RANGES: [(u32, u32); 5] = [(0, 59), (0, 23), (1, 31), (1, 12), (0, 7)];
pub const WEEKLY_CALENDAR_MODE: &str = "weekly";
pub const CHINA_WORKDAY_CALENDAR_MODE: &str = "china_workday";

// China abolished DST after 1991; all timestamps >= 1992-01-01T00:00:00Z use fixed UTC+8.
const FIXED_UTC8_START_MS: i64 = 694_224_000_000;
const SHANGHAI_OFFSET_MS: i64 = 8 * 60 * 60 * 1000;
const MS_PER_MINUTE: i64 = 60_000;
const SEARCH_MINUTES: i64 = 366 * 24 * 60;

const SUPPORTED_HOLIDAY_START: NaiveDate = NaiveDate::from_ymd_opt(2004, 1, 1).unwrap();
// chinese_holiday 2026.0.1 embeds official adjustment data through 2026-12-25.
// Keep a weekday fallback outside that range until the annual crate data is updated.
const SUPPORTED_HOLIDAY_END: NaiveDate = NaiveDate::from_ymd_opt(2026, 12, 25).unwrap();

#[inline]
fn is_ascii_ws(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c)
}

#[inline]
fn split_five_fields(expression: &str) -> Option<[&str; 5]> {
    if !expression.is_ascii() {
        let mut fields = expression.split_whitespace();
        let arr = [
            fields.next()?,
            fields.next()?,
            fields.next()?,
            fields.next()?,
            fields.next()?,
        ];
        return fields.next().is_none().then_some(arr);
    }

    let bytes = expression.as_bytes();
    let len = bytes.len();
    let mut i = 0;
    let mut out = [""; 5];
    for slot in &mut out {
        while i < len && is_ascii_ws(bytes[i]) {
            i += 1;
        }
        let start = i;
        while i < len && !is_ascii_ws(bytes[i]) {
            i += 1;
        }
        if start == i {
            return None;
        }
        *slot = &expression[start..i];
    }
    while i < len && is_ascii_ws(bytes[i]) {
        i += 1;
    }
    (i == len).then_some(out)
}

pub fn normalize(expression: &str) -> Option<String> {
    let [f0, f1, f2, f3, f4] = split_five_fields(expression)?;
    CronMask::compile_fields([f0, f1, f2, f3, f4])?;
    let mut normalized =
        String::with_capacity(f0.len() + f1.len() + f2.len() + f3.len() + f4.len() + 4);
    normalized.push_str(f0);
    normalized.push(' ');
    normalized.push_str(f1);
    normalized.push(' ');
    normalized.push_str(f2);
    normalized.push(' ');
    normalized.push_str(f3);
    normalized.push(' ');
    normalized.push_str(f4);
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

    let prefix_end = normalized.rfind(' ')?;
    let mut out = String::with_capacity(prefix_end + 2);
    out.push_str(&normalized[..prefix_end]);
    out.push_str(" *");
    Some(out)
}

pub fn is_valid_calendar_mode(calendar_mode: &str) -> bool {
    matches!(
        calendar_mode,
        WEEKLY_CALENDAR_MODE | CHINA_WORKDAY_CALENDAR_MODE
    )
}

pub fn matches(expression: &str, timestamp_ms: i64) -> bool {
    let Some(mask) = CronMask::compile(expression) else {
        return false;
    };
    let Some((date, hour, minute)) = shanghai_parts(timestamp_ms) else {
        return false;
    };
    mask.matches_parts(date, hour, minute)
}

pub fn matches_schedule(expression: &str, calendar_mode: &str, timestamp_ms: i64) -> bool {
    let Some(mask) = CronMask::compile(expression) else {
        return false;
    };
    let Some((date, hour, minute)) = shanghai_parts(timestamp_ms) else {
        return false;
    };
    if !mask.matches_parts(date, hour, minute) {
        return false;
    }
    match calendar_mode {
        WEEKLY_CALENDAR_MODE => true,
        CHINA_WORKDAY_CALENDAR_MODE => is_china_workday_date(date),
        _ => false,
    }
}

#[derive(Clone, Copy)]
struct CronMask {
    minutes: u64,
    hours: u32,
    days: u32,
    months: u16,
    weekdays: u8,
}

impl CronMask {
    #[inline]
    fn compile(expression: &str) -> Option<Self> {
        Self::compile_fields(split_five_fields(expression)?)
    }

    #[inline]
    fn compile_fields(fields: [&str; 5]) -> Option<Self> {
        Some(Self {
            minutes: parse_field_bits(fields[0].as_bytes(), FIELD_RANGES[0], false)?,
            hours: parse_field_bits(fields[1].as_bytes(), FIELD_RANGES[1], false)? as u32,
            days: parse_field_bits(fields[2].as_bytes(), FIELD_RANGES[2], false)? as u32,
            months: parse_field_bits(fields[3].as_bytes(), FIELD_RANGES[3], false)? as u16,
            weekdays: parse_field_bits(fields[4].as_bytes(), FIELD_RANGES[4], true)? as u8,
        })
    }

    #[inline]
    fn matches_parts(&self, date: NaiveDate, hour: u32, minute: u32) -> bool {
        (self.minutes & (1_u64 << minute)) != 0
            && (self.hours & (1_u32 << hour)) != 0
            && (self.days & (1_u32 << date.day())) != 0
            && (self.months & (1_u16 << date.month())) != 0
            && (self.weekdays & (1_u8 << date.weekday().num_days_from_sunday())) != 0
    }

    #[inline]
    fn first_minute(&self) -> u32 {
        self.minutes.trailing_zeros()
    }

    #[inline]
    fn next_minute_from(&self, minute: u32) -> Option<u32> {
        let masked = self.minutes & (!0_u64 << minute);
        (masked != 0).then(|| masked.trailing_zeros())
    }

    #[inline]
    fn first_hour(&self) -> u32 {
        self.hours.trailing_zeros()
    }

    #[inline]
    fn next_hour_from(&self, hour: u32) -> Option<u32> {
        if hour >= 24 {
            return None;
        }
        let masked = self.hours & (!0_u32 << hour);
        (masked != 0).then(|| masked.trailing_zeros())
    }

    #[inline]
    fn next_day_after(&self, day: u32) -> Option<u32> {
        if day >= 31 {
            return None;
        }
        let masked = self.days & (!0_u32 << (day + 1));
        (masked != 0).then(|| masked.trailing_zeros())
    }

    #[inline]
    fn next_month_after(&self, month: u32) -> Option<u32> {
        if month >= 12 {
            return None;
        }
        let masked = self.months & (!0_u16 << (month + 1));
        (masked != 0).then(|| masked.trailing_zeros())
    }

    #[inline]
    fn first_month(&self) -> u32 {
        self.months.trailing_zeros()
    }
}

#[inline]
fn parse_u32_bytes(bytes: &[u8]) -> Option<u32> {
    if bytes.is_empty() {
        return None;
    }
    let mut value = 0_u32;
    for &b in bytes {
        let d = b.wrapping_sub(b'0');
        if d > 9 {
            return None;
        }
        value = value.checked_mul(10)?.checked_add(u32::from(d))?;
    }
    Some(value)
}

#[inline]
fn parse_field_bits(bytes: &[u8], (min, max): (u32, u32), is_weekday: bool) -> Option<u64> {
    if bytes.is_empty() {
        return None;
    }
    let upper = if is_weekday { 6 } else { max };
    if bytes == b"*" {
        let count = upper - min + 1;
        return Some(((1_u64 << count) - 1) << min);
    }

    let mut bits = 0_u64;
    let mut start_idx = 0;
    let len = bytes.len();
    loop {
        let mut end_idx = start_idx;
        let mut dash_idx = None;
        while end_idx < len && bytes[end_idx] != b',' {
            if bytes[end_idx] == b'-' && dash_idx.is_none() {
                dash_idx = Some(end_idx);
            }
            end_idx += 1;
        }
        let part = &bytes[start_idx..end_idx];
        if part.is_empty() {
            return None;
        }
        if part == b"*" {
            let count = upper - min + 1;
            bits |= ((1_u64 << count) - 1) << min;
        } else if part.len() >= 2 && part[0] == b'*' && part[1] == b'/' {
            let step = parse_u32_bytes(&part[2..])?;
            if step == 0 {
                return None;
            }
            let mut value = if min == 0 {
                0
            } else {
                min.div_ceil(step) * step
            };
            while value <= upper {
                bits |= 1_u64 << value;
                value += step;
            }
        } else if let Some(d) = dash_idx {
            let start = parse_u32_bytes(&bytes[start_idx..d])?;
            let end = parse_u32_bytes(&bytes[d + 1..end_idx])?;
            if start > end || start < min || end > max {
                return None;
            }
            let count = end - start + 1;
            let raw = ((1_u64 << count) - 1) << start;
            bits |= if is_weekday {
                (raw & 0x7f) | ((raw >> 7) & 1)
            } else {
                raw
            };
        } else {
            let value = parse_u32_bytes(part)?;
            if value < min || value > max {
                return None;
            }
            let slot = if is_weekday { value % 7 } else { value };
            bits |= 1_u64 << slot;
        }

        if end_idx == len {
            break;
        }
        start_idx = end_idx + 1;
    }
    (bits != 0).then_some(bits)
}

pub fn at_most_once_per_day(expression: &str) -> bool {
    let Some(mask) = CronMask::compile(expression) else {
        return false;
    };
    mask.minutes.count_ones() == 1 && mask.hours.count_ones() == 1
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
    let start_ms = after_ms
        .checked_sub(after_ms.rem_euclid(MS_PER_MINUTE))?
        .checked_add(MS_PER_MINUTE)?;
    let last_ms = start_ms.checked_add((SEARCH_MINUTES - 1) * MS_PER_MINUTE)?;

    if start_ms >= FIXED_UTC8_START_MS {
        return next_occurrence_fixed_utc8(&mask, calendar_mode, start_ms, last_ms);
    }

    let start = DateTime::<Utc>::from_timestamp_millis(start_ms)?;
    let mut cursor = start.with_timezone(&Shanghai);
    loop {
        let cursor_ms = cursor.timestamp_millis();
        if cursor_ms > last_ms {
            return None;
        }
        if (mask.months & (1_u16 << cursor.month())) == 0 {
            let (year, month) = if let Some(m) = mask.next_month_after(cursor.month()) {
                (cursor.year(), m)
            } else {
                (cursor.year() + 1, mask.first_month())
            };
            cursor = Shanghai
                .with_ymd_and_hms(year, month, 1, 0, 0, 0)
                .single()?;
            continue;
        }
        let local_date = cursor.date_naive();
        let weekday = cursor.weekday().num_days_from_sunday();
        let date_matches =
            (mask.days & (1_u32 << cursor.day())) != 0 && (mask.weekdays & (1_u8 << weekday)) != 0;
        let workday_matches =
            calendar_mode != CHINA_WORKDAY_CALENDAR_MODE || is_china_workday_date(local_date);
        if !date_matches || !workday_matches {
            let next = local_date.succ_opt()?;
            cursor = Shanghai
                .with_ymd_and_hms(next.year(), next.month(), next.day(), 0, 0, 0)
                .single()?;
            continue;
        }
        let Some(hour) = mask.next_hour_from(cursor.hour()) else {
            let next = local_date.succ_opt()?;
            cursor = Shanghai
                .with_ymd_and_hms(next.year(), next.month(), next.day(), 0, 0, 0)
                .single()?;
            continue;
        };
        let minute = if hour == cursor.hour() {
            match mask.next_minute_from(cursor.minute()) {
                Some(minute) => minute,
                None => match mask.next_hour_from(hour + 1) {
                    Some(next_hour) => {
                        cursor = Shanghai
                            .with_ymd_and_hms(
                                local_date.year(),
                                local_date.month(),
                                local_date.day(),
                                next_hour,
                                mask.first_minute(),
                                0,
                            )
                            .single()?;
                        continue;
                    }
                    None => {
                        let next = local_date.succ_opt()?;
                        cursor = Shanghai
                            .with_ymd_and_hms(next.year(), next.month(), next.day(), 0, 0, 0)
                            .single()?;
                        continue;
                    }
                },
            }
        } else {
            mask.first_minute()
        };
        let candidate = Shanghai
            .with_ymd_and_hms(
                local_date.year(),
                local_date.month(),
                local_date.day(),
                hour,
                minute,
                0,
            )
            .single()?;
        let candidate_ms = candidate.timestamp_millis();
        return (candidate_ms <= last_ms).then_some(candidate_ms);
    }
}

#[inline]
fn next_occurrence_fixed_utc8(
    mask: &CronMask,
    calendar_mode: &str,
    start_ms: i64,
    last_ms: i64,
) -> Option<i64> {
    let (mut date, mut hour, mut minute) = shanghai_parts_fixed(start_ms)?;
    let (last_date, _, _) = shanghai_parts_fixed(last_ms)?;
    let check_workday = calendar_mode == CHINA_WORKDAY_CALENDAR_MODE;

    loop {
        if date > last_date {
            return None;
        }
        let month = date.month();
        if (mask.months & (1_u16 << month)) == 0 {
            let (next_year, next_month) = if let Some(m) = mask.next_month_after(month) {
                (date.year(), m)
            } else {
                (date.year() + 1, mask.first_month())
            };
            date = NaiveDate::from_ymd_opt(next_year, next_month, 1)?;
            hour = mask.first_hour();
            minute = mask.first_minute();
            continue;
        }

        let day = date.day();
        if (mask.days & (1_u32 << day)) == 0 {
            if let Some(next_day) = mask.next_day_after(day)
                && let Some(candidate_date) = NaiveDate::from_ymd_opt(date.year(), month, next_day)
            {
                date = candidate_date;
            } else {
                let (next_year, next_month) = if let Some(m) = mask.next_month_after(month) {
                    (date.year(), m)
                } else {
                    (date.year() + 1, mask.first_month())
                };
                date = NaiveDate::from_ymd_opt(next_year, next_month, 1)?;
            }
            hour = mask.first_hour();
            minute = mask.first_minute();
            continue;
        }

        let weekday = date.weekday().num_days_from_sunday();
        if (mask.weekdays & (1_u8 << weekday)) == 0
            || (check_workday && !is_china_workday_date(date))
        {
            date = date.succ_opt()?;
            hour = mask.first_hour();
            minute = mask.first_minute();
            continue;
        }

        let Some(matched_hour) = mask.next_hour_from(hour) else {
            date = date.succ_opt()?;
            hour = mask.first_hour();
            minute = mask.first_minute();
            continue;
        };

        let (final_hour, final_minute) = if matched_hour == hour {
            match mask.next_minute_from(minute) {
                Some(m) => (matched_hour, m),
                None => match mask.next_hour_from(matched_hour + 1) {
                    Some(h) => (h, mask.first_minute()),
                    None => {
                        date = date.succ_opt()?;
                        hour = mask.first_hour();
                        minute = mask.first_minute();
                        continue;
                    }
                },
            }
        } else {
            (matched_hour, mask.first_minute())
        };

        let dt = date.and_hms_opt(final_hour, final_minute, 0)?;
        let candidate_ms = dt.and_utc().timestamp_millis() - SHANGHAI_OFFSET_MS;
        return (candidate_ms <= last_ms).then_some(candidate_ms);
    }
}

#[inline]
fn shanghai_parts(timestamp_ms: i64) -> Option<(NaiveDate, u32, u32)> {
    if timestamp_ms >= FIXED_UTC8_START_MS {
        return shanghai_parts_fixed(timestamp_ms);
    }
    let date = DateTime::<Utc>::from_timestamp_millis(timestamp_ms)?;
    let local = date.with_timezone(&Shanghai);
    Some((local.date_naive(), local.hour(), local.minute()))
}

#[inline]
fn shanghai_parts_fixed(timestamp_ms: i64) -> Option<(NaiveDate, u32, u32)> {
    let shanghai_ms = timestamp_ms.checked_add(SHANGHAI_OFFSET_MS)?;
    let dt = DateTime::<Utc>::from_timestamp_millis(shanghai_ms)?;
    Some((dt.date_naive(), dt.hour(), dt.minute()))
}

#[inline]
fn is_china_workday_date(local_date: NaiveDate) -> bool {
    if local_date < SUPPORTED_HOLIDAY_START || local_date > SUPPORTED_HOLIDAY_END {
        return local_date.weekday().number_from_monday() <= 5;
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
mod tests;
