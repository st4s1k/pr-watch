use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::SyncSender;
use std::time::{Duration, Instant};

pub struct Frames {
    base: Instant,
    last: AtomicU64,
    seen_for: u64,
    wake: SyncSender<()>,
}

impl Frames {
    pub fn new(seen_for: Duration, wake: SyncSender<()>) -> Frames {
        Frames {
            base: Instant::now(),
            last: AtomicU64::new(0),
            seen_for: u64::try_from(seen_for.as_millis()).unwrap_or(u64::MAX),
            wake,
        }
    }

    fn now(&self) -> u64 {
        u64::try_from(self.base.elapsed().as_millis()).unwrap_or(u64::MAX)
    }

    pub fn mark(&self) {
        let before = self.last.swap(self.now(), Ordering::Relaxed);
        if self.now().saturating_sub(before) > self.seen_for {
            let _ = self.wake.try_send(());
        }
    }

    pub fn is_seen(&self) -> bool {
        self.now().saturating_sub(self.last.load(Ordering::Relaxed)) <= self.seen_for
    }
}
