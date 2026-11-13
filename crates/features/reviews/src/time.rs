//! The time math of a pass: when the working hours begin again, when the day's limit resets, which day a start counts
//! for. Local time comes from the clock (`PRW_ZONE_OFFSET_MINUTES` fixes the zone for tests).
use prw_core::clock;
use prw_core::settings;

const MINUTE: i64 = 60;
const DAY_MINUTES: i64 = 24 * 60;

/// Seconds since the local midnight at `now`.
fn into_day(now: i64) -> i64 {
    i64::from(clock::local_minutes(now)) * MINUTE + now.rem_euclid(MINUTE)
}

/// The start of the next local day: when the day's limit resets.
pub fn midnight(now: i64) -> i64 {
    now - into_day(now) + clock::DAY
}

/// The day a start counts for: the local day `now` is in, named by its last second (`YYYY-MM-DD` of that instant).
pub fn day(now: i64) -> String {
    clock::day(midnight(now) - 1)
}

/// When the working hours `hours` next begin; `None` while `now` is inside them (or they are off).
pub fn hours_begin(hours: Option<(u32, u32)>, now: i64) -> Option<i64> {
    let (from, _) = hours?;
    if settings::within(hours, clock::local_minutes(now)) {
        return None;
    }
    let ahead = (i64::from(from) - i64::from(clock::local_minutes(now))).rem_euclid(DAY_MINUTES);
    Some(now - now.rem_euclid(MINUTE) + ahead * MINUTE)
}

#[cfg(test)]
#[path = "tests/time.rs"]
mod tests;
