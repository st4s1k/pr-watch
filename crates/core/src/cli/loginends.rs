use prw_types::clock;

const DAY: i64 = 86_400;
const WARN_DAYS: i64 = 7;
const EARLIEST_DAYS: i64 = 3;

pub struct LoginEnds;

impl LoginEnds {
    pub fn words(end: i64, now: i64) -> Option<String> {
        if end <= now || now < end - WARN_DAYS * DAY {
            return None;
        }
        let earliest = end - EARLIEST_DAYS * DAY;
        let first = Self::local_date(earliest, now)?;
        let last = Self::local_date(end, now)?;
        Some(format!(
            "Claude Code's sign-in ends between {first} and {last}"
        ))
    }

    fn local_date(at: i64, now: i64) -> Option<String> {
        let local = at + clock::local_offset(at);
        clock::short_date(&clock::stamp(local), now)
    }
}
