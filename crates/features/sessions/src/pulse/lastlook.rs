use std::collections::BTreeSet;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Mutex, PoisonError};

use prw_core::log;

const EVERY: i64 = 60;

pub struct LastLook {
    at: AtomicI64,
    unread: Mutex<BTreeSet<String>>,
}

impl LastLook {
    pub const fn never() -> LastLook {
        LastLook {
            at: AtomicI64::new(i64::MIN),
            unread: Mutex::new(BTreeSet::new()),
        }
    }

    pub(super) fn begin(&self, now: i64) -> bool {
        let last = self.at.load(Ordering::Relaxed);
        if last != i64::MIN && now.saturating_sub(last) < EVERY {
            return false;
        }
        self.at.store(now, Ordering::Relaxed);
        true
    }

    pub(super) fn say_unread(&self, unread: BTreeSet<String>) {
        let mut said = self.unread.lock().unwrap_or_else(PoisonError::into_inner);
        for line in unread.difference(&said) {
            log::action(line);
        }
        *said = unread;
    }
}
