use std::time::{Duration, Instant};

use prw_core::HostError as Error;

pub(super) struct Deadline {
    began: Instant,
    limit: Duration,
}

impl Deadline {
    pub(super) fn start(limit: Duration) -> Deadline {
        Deadline::since(Instant::now(), limit)
    }

    pub(super) fn since(began: Instant, limit: Duration) -> Deadline {
        Deadline { began, limit }
    }

    pub(super) fn left(&self) -> Duration {
        self.limit.saturating_sub(self.began.elapsed())
    }

    pub(super) fn next_call(&self) -> Result<Duration, Error> {
        let left = self.left();
        if left.is_zero() {
            Err(Error::TimedOut)
        } else {
            Ok(left)
        }
    }
}

#[cfg(test)]
#[path = "tests/deadline.rs"]
mod tests;
