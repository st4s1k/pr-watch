use super::reset::Reset;
use jiff::Timestamp;
use serde::Serialize;

pub const LIMIT_WAIT: u64 = 1800;
const AFTER_RESET: i64 = 60;
const LONGEST: i64 = 5 * 3600;

#[derive(Serialize, Clone, Debug, PartialEq, Default)]
pub struct LimitWait {
    pub seconds: u64,
    pub again: String,
}

impl LimitWait {
    pub fn none() -> LimitWait {
        LimitWait {
            seconds: LIMIT_WAIT,
            again: format!("again in {} min", LIMIT_WAIT / 60),
        }
    }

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
            seconds: seconds.cast_unsigned(),
            again: format!(
                "again at {} (the limit resets {})",
                reset.clock(again),
                reset.clock(reset.at)
            ),
        }
    }
}
