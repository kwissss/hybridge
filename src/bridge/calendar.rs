use std::time::{Duration, SystemTime, UNIX_EPOCH};

use super::cards::unix;

// The dates are counted in years that start in March, so that the leap day comes last, as in
// Howard Hinnant's civil calendar algorithms.
const DAY: u64 = 86_400;
// Days from 0000-03-01 to 1970-01-01.
const TO_EPOCH: u64 = 719_468;
// Days in 400 years.
const ERA: u64 = 146_097;

pub(super) fn is_leap(year: u64) -> bool {
    year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
}

pub(super) fn days_in_month(year: u64, month: u64) -> u64 {
    match month {
        2 if is_leap(year) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

// Year, month, and day.
pub(super) fn date(time: SystemTime) -> (u64, u64, u64) {
    let days = unix(time) / DAY + TO_EPOCH;
    let (era, day_of_era) = (days / ERA, days % ERA);
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_from_march = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_from_march + 2) / 5 + 1;
    let month = if month_from_march < 10 {
        month_from_march + 3
    } else {
        month_from_march - 9
    };
    let year = era * 400 + year_of_era + u64::from(month <= 2);
    (year, month, day)
}

// The date, hour, and minute, such as 2026-12-24 18:00 UTC.
pub(super) fn date_and_time(time: SystemTime) -> String {
    let (year, month, day) = date(time);
    let minutes = unix(time) % DAY / 60;
    let (hour, minute) = (minutes / 60, minutes % 60);
    format!("{year}-{month:02}-{day:02} {hour:02}:{minute:02} UTC")
}

// The start of a valid date from 1970 on, in UTC.
pub(super) fn midnight(year: u64, month: u64, day: u64) -> SystemTime {
    let year = if month <= 2 { year - 1 } else { year };
    let (era, year_of_era) = (year / 400, year % 400);
    let day_of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    let days = era * ERA + day_of_era - TO_EPOCH;
    UNIX_EPOCH + Duration::from_secs(days * DAY)
}

// The start of a date such as 2026-12-24, in UTC.
pub(super) fn midnight_of(date: &str) -> Option<SystemTime> {
    let [year, month, day] = numbers(date, '-')?;
    let valid = year >= 1970
        && (1..=12).contains(&month)
        && (1..=days_in_month(year, month)).contains(&day);
    valid.then(|| midnight(year, month, day))
}

// A time as Hypixel writes it in the game, such as 2025-03-27 18:14 GMT.
pub(super) fn game_time(text: &str) -> Option<SystemTime> {
    let (date, time) = text.strip_suffix(" GMT")?.split_once(' ')?;
    timestamp(&format!("{date}T{time}:00Z"))
}

// A day as Hypixel writes it in the game, such as Dec 31 2026.
pub(super) fn named_date(text: &str) -> Option<SystemTime> {
    let parts: Vec<&str> = text.split(' ').collect();
    let [month, day, year] = parts.try_into().ok()?;
    let month = MONTHS.iter().position(|name| *name == month)? + 1;
    timestamp(&format!("{year}-{month:02}-{day:0>2}T00:00:00Z"))
}

// An RFC 3339 time, such as 2026-12-08T08:00:00.000-05:00.
pub(super) fn timestamp(text: &str) -> Option<SystemTime> {
    let (date, rest) = text.split_once('T')?;
    // A year with more digits can be too large for the clock.
    if date.len() != 10 {
        return None;
    }
    let (time, offset) = rest.split_at(rest.find(['Z', '+', '-'])?);
    let time = time.split_once('.').map_or(time, |(seconds, _)| seconds);
    let [hour, minute, second] = numbers(time, ':')?;
    let (offset_hours, offset_minutes) = match offset {
        "Z" => (0, 0),
        _ => numbers(&offset[1..], ':')?.into(),
    };
    if hour >= 24 || minute >= 60 || second > 60 || offset_hours >= 24 || offset_minutes >= 60 {
        return None;
    }
    let local = midnight_of(date)? + Duration::from_secs(hour * 3600 + minute * 60 + second);
    let offset_length = Duration::from_secs(offset_hours * 3600 + offset_minutes * 60);
    Some(if offset.starts_with('-') {
        local + offset_length
    } else {
        local - offset_length
    })
}

const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

// The time of an RSS feed, such as Wed, 16 Dec 2026 00:43:02 +0000.
pub(super) fn mail_date(text: &str) -> Option<SystemTime> {
    let (_, date) = text.split_once(',')?;
    let parts: Vec<&str> = date.split_whitespace().collect();
    let [day, month, year, time, offset] = parts.try_into().ok()?;
    let month = MONTHS.iter().position(|name| *name == month)? + 1;
    let (hours, minutes) = offset.split_at_checked(3)?;
    timestamp(&format!(
        "{year}-{month:02}-{day:0>2}T{time}{hours}:{minutes}"
    ))
}

pub(super) fn numbers<const N: usize>(text: &str, separator: char) -> Option<[u64; N]> {
    let numbers: Option<Vec<u64>> = text
        .split(separator)
        .map(|part| {
            let digits = !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit());
            digits.then(|| part.parse().ok()).flatten()
        })
        .collect();
    numbers?.try_into().ok()
}
