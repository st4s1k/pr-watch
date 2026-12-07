use std::time::Instant;

use prw_types::clocks::Clock;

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
    pub fn begin(since: i64, place: Place, clock: &dyn Clock) -> Pause {
        Pause {
            since,
            place,
            began: clock.begin(),
            told: false,
        }
    }

    pub fn shown(&self, clock: &dyn Clock) -> bool {
        shown(clock.elapsed(self.began))
    }

    pub fn tell_now(&mut self, clock: &dyn Clock) -> bool {
        let tell = self.shown(clock) && !self.told;
        self.told |= tell;
        tell
    }

    pub fn seen(&self, clock: &dyn Clock) -> Option<(i64, Place)> {
        self.shown(clock).then_some((self.since, self.place))
    }
}

#[cfg(test)]
#[path = "tests/pause.rs"]
mod tests;
