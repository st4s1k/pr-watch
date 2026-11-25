// How long a runner waits after the usage limit: until one minute after the reset its message names (the maintainer, 2026-10-08,
// when a build stopped at 20:26 on "resets 8:50pm" started again at 20:56: "30 min?"). No time in it, a zone nobody knows, or a
// reset more than 5 h away: 30 min. Pure: the time comes in.
use super::reset::Reset;
use jiff::Timestamp;
use serde::Serialize;

pub const LIMIT_WAIT: u64 = 1800; // seconds when the message names no reset time
const AFTER_RESET: i64 = 60; // seconds after the reset before the session starts again
const LONGEST: i64 = 5 * 3600; // a reset further away than this: LIMIT_WAIT instead

/// The wait in seconds, and what the runner says: "again at 20:51 (the limit resets 20:50)" or "again in 30 min"
#[derive(Serialize, Clone, Debug, PartialEq, Default)]
pub struct LimitWait {
    pub seconds: u64,
    pub again: String,
}

impl LimitWait {
    /// The wait when the message names no reset time
    pub fn none() -> LimitWait {
        LimitWait {
            seconds: LIMIT_WAIT,
            again: format!("again in {} min", LIMIT_WAIT / 60),
        }
    }

    /// The wait after the limit's line `line` ("" none) at `now`
    pub fn after(line: &str, now: Timestamp) -> LimitWait {
        let Some(reset) = Reset::of(line, now) else {
            return Self::none();
        };
        let left = reset.at.as_millisecond() - now.as_millisecond();
        if left <= 0 || left > LONGEST * 1000 {
            return Self::none();
        }
        let Ok(again) = Timestamp::from_millisecond(reset.at.as_millisecond() + AFTER_RESET * 1000)
        else {
            return Self::none();
        };
        let seconds = (again.as_millisecond() - now.as_millisecond() + 999).div_euclid(1000);
        LimitWait {
            seconds: seconds as u64,
            again: format!(
                "again at {} (the limit resets {})",
                reset.clock(again),
                reset.clock(reset.at)
            ),
        }
    }
}
