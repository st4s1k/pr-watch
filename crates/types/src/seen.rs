use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

pub type Passed = Box<dyn Fn() -> Duration + Send + Sync>;
pub type Wake = Box<dyn Fn() + Send + Sync>;

pub struct Seen {
    passed: Passed,
    last: AtomicU64,
    span: u64,
    wake: Wake,
}

impl Seen {
    pub fn new(span: Duration, passed: Passed, wake: Wake) -> Seen {
        Seen {
            passed,
            last: AtomicU64::new(0),
            span: Self::millis(span),
            wake,
        }
    }

    pub fn clocked(span: Duration, wake: Wake) -> Seen {
        let base = Instant::now();
        Seen::new(span, Box::new(move || base.elapsed()), wake)
    }

    fn millis(span: Duration) -> u64 {
        u64::try_from(span.as_millis()).unwrap_or(u64::MAX)
    }

    fn now(&self) -> u64 {
        Self::millis((self.passed)())
    }

    pub fn mark(&self) {
        let before = self.last.swap(self.now(), Ordering::Relaxed);
        if self.now().saturating_sub(before) > self.span {
            (self.wake)();
        }
    }

    pub fn is_seen(&self) -> bool {
        self.now().saturating_sub(self.last.load(Ordering::Relaxed)) <= self.span
    }
}

#[cfg(test)]
#[path = "tests/seen.rs"]
mod tests;
