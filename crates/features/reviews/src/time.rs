//! The time math of a pass: when the working hours begin again, when the day's limit resets, which day a start counts
//! for, and how many passes started today. Local time comes from the clock (`PRW_ZONE_OFFSET_MINUTES` fixes the zone
//! for tests).
use prw_core::clock;
use prw_core::keep;
use prw_core::settings;
use prw_core::store::Connection;
use prw_core::wire::Failure;

const MINUTE: i64 = 60;
const DAY_MINUTES: i64 = 24 * 60;
const STARTED_KIND: &str = "started-day";

/// The local day a pass counts for.
pub struct Day;

impl Day {
    /// Seconds since the local midnight at `now`.
    fn into_day(now: i64) -> i64 {
        i64::from(clock::local_minutes(now)) * MINUTE + now.rem_euclid(MINUTE)
    }

    /// The start of the next local day: when the day's limit resets.
    pub(crate) fn midnight(now: i64) -> i64 {
        now - Self::into_day(now) + clock::DAY
    }

    /// The day a start counts for: the local day `now` is in, named by its last second (`YYYY-MM-DD` of that instant).
    pub(crate) fn name(now: i64) -> String {
        clock::day(Self::midnight(now) - 1)
    }

    /// When the working hours `hours` next begin; `None` while `now` is inside them (or they are off).
    pub(crate) fn hours_begin(hours: Option<(u32, u32)>, now: i64) -> Option<i64> {
        let (from, _) = hours?;
        if settings::within(hours, clock::local_minutes(now)) {
            return None;
        }
        let ahead =
            (i64::from(from) - i64::from(clock::local_minutes(now))).rem_euclid(DAY_MINUTES);
        Some(now - now.rem_euclid(MINUTE) + ahead * MINUTE)
    }

    /// How many passes started today (the local day `now` is in): Automatic review's count against its daily limit.
    pub fn started(conn: &Connection, now: i64) -> Result<u32, Failure> {
        Ok(keep::Keep::on(conn)
            .note_get(STARTED_KIND, &Self::name(now))?
            .and_then(|text| text.parse().ok())
            .unwrap_or(0))
    }

    /// One more pass started today.
    pub(crate) fn count_start(conn: &mut Connection, now: i64) -> Result<(), Failure> {
        let day = Self::name(now);
        let was = Self::started(conn, now)?;
        keep::Keep::on(conn).note_put(STARTED_KIND, &day, &(was + 1).to_string())
    }
}

#[cfg(test)]
#[path = "tests/time.rs"]
mod tests;
