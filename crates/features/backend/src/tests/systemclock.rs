use std::time::Instant;

use prw_types::clock::{begin, elapsed, now, real};
use prw_types::clocks::{Clock, Sleeping};

pub(crate) struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> i64 {
        now()
    }

    fn begin(&self) -> Instant {
        begin()
    }

    fn elapsed(&self, since: Instant) -> f64 {
        elapsed(since)
    }

    fn sleep(&self, secs: f64) -> Sleeping {
        Box::pin(tokio::time::sleep(real(secs)))
    }
}
