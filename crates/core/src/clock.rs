//! Now and stamps. `PRW_NOW` fixes the time for tests: `YYYY-MM-DDTHH:MM:SSZ` or `YYYY-MM-DD` (midnight).
//! All stamps are UTC seconds since 1970; a day is a `YYYY-MM-DD` string.
#![allow(clippy::disallowed_methods)] // core owns the outside world
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use chrono::{Local, Offset, TimeZone};

pub const DAY: i64 = 86_400;

/// A "reviewing" lock with no update for this long is slow, then stuck (the old server's `LOCK_SLOW`, `LOCK_STUCK`).
pub const LOCK_SLOW: i64 = 300;
pub const LOCK_STUCK: i64 = 600;
/// A card's age turns amber after this (the old server's `AGE_OLD`).
pub const AGE_OLD: i64 = 3 * 3600;

/// Seconds since 1970 now, or what `PRW_NOW` says.
pub fn now() -> i64 {
    std::env::var("PRW_NOW")
        .ok()
        .and_then(|fixed| parse(&fixed))
        .unwrap_or_else(|| {
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |since| i64::try_from(since.as_secs()).unwrap_or(0))
        })
}

/// Seconds the local zone is ahead of UTC at `secs` (the system's zone). `PRW_ZONE_OFFSET_MINUTES` fixes the zone for
/// tests, the same on all three systems.
pub fn local_offset(secs: i64) -> i64 {
    let fixed = std::env::var("PRW_ZONE_OFFSET_MINUTES")
        .ok()
        .and_then(|minutes| minutes.parse::<i64>().ok());
    fixed.map_or_else(
        || {
            Local
                .timestamp_opt(secs, 0)
                .single()
                .map_or(0, |at| i64::from(at.offset().fix().local_minus_utc()))
        },
        |minutes| minutes * 60,
    )
}

/// Minutes since midnight in local time at `secs`.
pub fn local_minutes(secs: i64) -> u32 {
    let local = (secs + local_offset(secs)).rem_euclid(DAY);
    u32::try_from(local / 60).unwrap_or(0) % (24 * 60)
}

/// The local time of day at `secs`, as `09:05`.
pub fn local_time(secs: i64) -> String {
    let minutes = local_minutes(secs);
    format!("{:02}:{:02}", minutes / 60, minutes % 60)
}

/// The real time that `secs` of the clock's time take: `PRW_TIME_SCALE=120` makes a minute half a second, so a test
/// of intervals needs no long sleep.
pub fn real(secs: f64) -> Duration {
    Duration::from_secs_f64(secs / scale())
}

/// The clock's seconds since `since` (real time times `PRW_TIME_SCALE`).
pub fn elapsed(since: Instant) -> f64 {
    since.elapsed().as_secs_f64() * scale()
}

fn scale() -> f64 {
    std::env::var("PRW_TIME_SCALE")
        .ok()
        .and_then(|scale| scale.parse::<f64>().ok())
        .filter(|scale| *scale >= 1.0)
        .unwrap_or(1.0)
}

/// `2026-10-31T09:30:00Z` for `secs`.
pub fn stamp(secs: i64) -> String {
    let (year, month, day) = civil(secs.div_euclid(DAY));
    let rest = secs.rem_euclid(DAY);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        rest / 3600,
        rest % 3600 / 60,
        rest % 60
    )
}

/// Real milliseconds since 1970, never `PRW_NOW`: the check's steps are timed on the wall clock.
pub fn wall_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| i64::try_from(since.as_millis()).unwrap_or(0))
}

/// `2026-10-31T09:30:00.123Z` for `ms`.
pub fn stamp_ms(ms: i64) -> String {
    let whole = stamp(ms.div_euclid(1000));
    format!("{}.{:03}Z", &whole[..19], ms.rem_euclid(1000))
}

/// The milliseconds of a stamp `stamp_ms` wrote (or `stamp`: whole seconds).
pub fn parse_ms(text: &str) -> Option<i64> {
    let (whole, fraction) = match text.len() {
        24 => (
            format!("{}Z", &text[..19]),
            text.get(20..23)?.parse::<i64>().ok()?,
        ),
        _ => (text.to_string(), 0),
    };
    Some(parse(&whole)? * 1000 + fraction)
}

/// `2026-10-31` for `secs`.
pub fn day(secs: i64) -> String {
    stamp(secs)[..10].to_string()
}

/// The seconds of `YYYY-MM-DDTHH:MM:SSZ` or `YYYY-MM-DD`, None for any other text.
pub fn parse(text: &str) -> Option<i64> {
    let number = |from: usize, to: usize| -> Option<i64> { text.get(from..to)?.parse().ok() };
    if text.len() != 10 && text.len() != 20 {
        return None;
    }
    let (year, month, day) = (number(0, 4)?, number(5, 7)?, number(8, 10)?);
    if text.get(4..5)? != "-" || text.get(7..8)? != "-" || !(1..=12).contains(&month) {
        return None;
    }
    if !(1..=31).contains(&day) {
        return None;
    }
    let mut secs = days_from_civil(year, month, day) * DAY;
    if text.len() == 20 {
        if text.get(10..11)? != "T" || text.get(19..20)? != "Z" {
            return None;
        }
        secs += number(11, 13)? * 3600 + number(14, 16)? * 60 + number(17, 19)?;
    }
    Some(secs)
}

/// The date of day number `days` since 1970 (Howard Hinnant's civil_from_days).
pub fn civil(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(month <= 2), month, day)
}

fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let yoe = year.rem_euclid(400);
    let doy = (153 * (if month > 2 { month - 3 } else { month + 9 }) + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_minutes_follow_the_zone() {
        let noon = parse("2026-11-02T12:30:00Z").unwrap();
        std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "-90");
        assert_eq!(local_minutes(noon), 11 * 60);
        assert_eq!(local_time(noon), "11:00");
        std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "720");
        assert_eq!(local_minutes(noon), 30);
        std::env::remove_var("PRW_ZONE_OFFSET_MINUTES");
    }

    #[test]
    fn stamps_and_days_round_trip() {
        let secs = parse("2028-02-29T23:59:58Z").unwrap();
        assert_eq!(stamp(secs), "2028-02-29T23:59:58Z");
        assert_eq!(day(secs + 2), "2028-03-01");
        assert_eq!(parse("2026-13-01"), None);
    }
}
