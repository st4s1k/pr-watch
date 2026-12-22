use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use arc_swap::ArcSwap;

use crate::slices::Slices;

#[derive(Debug, Default)]
pub struct OwedRead {
    changes: AtomicU64,
    begun: AtomicU64,
    kept: AtomicU64,
}

impl OwedRead {
    pub fn owe(&self) {
        self.changes.fetch_add(1, Ordering::SeqCst);
    }

    pub fn began(&self) {
        self.begun.store(self.changes(), Ordering::SeqCst);
    }

    pub fn kept(&self) {
        self.kept
            .store(self.begun.load(Ordering::SeqCst), Ordering::SeqCst);
    }

    pub fn waits_for_a_read(&self) -> bool {
        self.begun.load(Ordering::SeqCst) != self.changes()
    }

    pub fn fresh(&self, slices: &ArcSwap<Slices>) -> Option<Arc<Slices>> {
        let owed = self.kept.load(Ordering::SeqCst) != self.changes();
        (!owed).then(|| slices.load_full())
    }

    fn changes(&self) -> u64 {
        self.changes.load(Ordering::SeqCst)
    }
}
