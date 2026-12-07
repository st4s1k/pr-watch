use prw_store::keep;
use prw_store::store::Connection;
use prw_types::clock;
use prw_types::failure::Failure;
use prw_types::settings;

const MINUTE: i64 = 60;
const DAY_MINUTES: i64 = 24 * 60;
const STARTED_KIND: &str = "started-day";

pub struct Day;

impl Day {
    fn into_day(now: i64) -> i64 {
        i64::from(clock::local_minutes(now)) * MINUTE + now.rem_euclid(MINUTE)
    }

    pub(crate) fn midnight(now: i64) -> i64 {
        now - Self::into_day(now) + clock::DAY
    }

    pub(crate) fn name(now: i64) -> String {
        clock::day(Self::midnight(now) - 1)
    }

    pub(crate) fn hours_begin(hours: Option<(u32, u32)>, now: i64) -> Option<i64> {
        let (from, _) = hours?;
        if settings::within(hours, clock::local_minutes(now)) {
            return None;
        }
        let ahead =
            (i64::from(from) - i64::from(clock::local_minutes(now))).rem_euclid(DAY_MINUTES);
        Some(now - now.rem_euclid(MINUTE) + ahead * MINUTE)
    }

    pub fn started(conn: &Connection, now: i64) -> Result<u32, Failure> {
        Ok(keep::Keep::on(conn)
            .note_get(STARTED_KIND, &Self::name(now))?
            .and_then(|text| text.parse().ok())
            .unwrap_or(0))
    }

    pub(crate) fn count_start(conn: &mut Connection, now: i64) -> Result<(), Failure> {
        let day = Self::name(now);
        let was = Self::started(conn, now)?;
        keep::Keep::on(conn).note_put(STARTED_KIND, &day, &(was + 1).to_string())
    }
}

#[cfg(test)]
#[path = "tests/time.rs"]
mod tests;
