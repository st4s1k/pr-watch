//! Now and stamps. `PRW_NOW` fixes the time for tests: `YYYY-MM-DDTHH:MM:SSZ` or `YYYY-MM-DD` (midnight).
//! All stamps are UTC seconds since 1970; a day is a `YYYY-MM-DD` string.
use std::time::{SystemTime, UNIX_EPOCH};

pub const DAY: i64 = 86_400;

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
fn civil(days: i64) -> (i64, i64, i64) {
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
    fn stamps_and_days_round_trip() {
        let secs = parse("2028-02-29T23:59:58Z").unwrap();
        assert_eq!(stamp(secs), "2028-02-29T23:59:58Z");
        assert_eq!(day(secs + 2), "2028-03-01");
        assert_eq!(parse("2026-13-01"), None);
    }
}
