//! The network pause as the loop keeps it. It begins at the first failed look; what shows (the header line, Health, the
//! line in actions.log) waits until it is a minute old, so a short drop shows nothing (the maintainer, 2026-10-15:
//! "AGAIN I just got my laptop out of the backpack").
use std::time::Instant;

use prw_core::clock;

use crate::net::Place;

/// A drop shorter than this many seconds of the clock shows nothing.
const SHOWN_AFTER: f64 = 60.0;

/// Since when, and for what, a place cannot be reached.
pub struct Pause {
    pub since: i64,
    pub place: Place,
    began: Instant,
    told: bool,
}

/// True once a pause `age` seconds old shows.
fn shown(age: f64) -> bool {
    age >= SHOWN_AFTER
}

impl Pause {
    #[allow(clippy::disallowed_methods)] // stray until app-root
    pub fn begin(since: i64, place: Place) -> Pause {
        Pause {
            since,
            place,
            began: Instant::now(),
            told: false,
        }
    }

    /// True once the pause is a minute old, awake: a Mac asleep does not age it.
    pub fn shown(&self) -> bool {
        shown(clock::elapsed(self.began))
    }

    /// True once, the first time it is asked after the pause shows: the log says it then.
    pub fn tell_now(&mut self) -> bool {
        let tell = self.shown() && !self.told;
        self.told |= tell;
        tell
    }

    /// What the page and the chip read: only a pause that shows.
    pub fn seen(&self) -> Option<(i64, Place)> {
        self.shown().then_some((self.since, self.place))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_drop_shows_once_it_is_a_minute_old() {
        assert!(!shown(0.0) && !shown(59.9));
        assert!(shown(60.0) && shown(600.0));
    }
}
