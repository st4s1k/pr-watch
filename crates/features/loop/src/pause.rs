use std::time::Instant;

use prw_core::clock;

use crate::net::Place;

const SHOWN_AFTER: f64 = 60.0;

pub struct Pause {
    pub since: i64,
    pub place: Place,
    began: Instant,
    told: bool,
}

fn shown(age: f64) -> bool {
    age >= SHOWN_AFTER
}

impl Pause {
    #[allow(clippy::disallowed_methods)]
    pub fn begin(since: i64, place: Place) -> Pause {
        Pause {
            since,
            place,
            began: Instant::now(),
            told: false,
        }
    }

    pub fn shown(&self) -> bool {
        shown(clock::elapsed(self.began))
    }

    pub fn tell_now(&mut self) -> bool {
        let tell = self.shown() && !self.told;
        self.told |= tell;
        tell
    }

    pub fn seen(&self) -> Option<(i64, Place)> {
        self.shown().then_some((self.since, self.place))
    }
}

#[cfg(test)]
#[path = "tests/pause.rs"]
mod tests;
