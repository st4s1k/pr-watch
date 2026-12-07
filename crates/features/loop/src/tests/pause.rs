use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Instant;

use prw_types::clock;
use prw_types::clocks::{Clock, Sleeping};

use super::*;

struct ElapsedClock(AtomicU32);

impl ElapsedClock {
    fn at(secs: u32) -> Self {
        Self(AtomicU32::new(secs))
    }

    fn set(&self, secs: u32) {
        self.0.store(secs, Ordering::SeqCst);
    }
}

impl Clock for ElapsedClock {
    fn now(&self) -> i64 {
        0
    }

    fn begin(&self) -> Instant {
        clock::begin()
    }

    fn elapsed(&self, _since: Instant) -> f64 {
        f64::from(self.0.load(Ordering::SeqCst))
    }

    fn sleep(&self, _secs: f64) -> Sleeping {
        Box::pin(std::future::pending())
    }
}

#[test]
fn a_drop_shows_once_it_is_a_minute_old() {
    assert!(!shown(0.0) && !shown(59.9));
    assert!(shown(60.0) && shown(600.0));
}

#[test]
fn pause_reads_its_age_from_the_clock_and_tells_once() {
    let clock = ElapsedClock::at(59);
    let mut pause = Pause::begin(1_000, Place::GitHub, &clock);
    assert!(!pause.shown(&clock));
    assert_eq!(pause.seen(&clock), None);
    assert!(!pause.tell_now(&clock));

    clock.set(60);
    assert!(pause.shown(&clock));
    assert_eq!(pause.seen(&clock), Some((1_000, Place::GitHub)));
    assert!(pause.tell_now(&clock));
    assert!(!pause.tell_now(&clock));
}
