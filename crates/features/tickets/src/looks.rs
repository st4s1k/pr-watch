use std::cell::Cell;

thread_local! {
    static ROW_SCANS: Cell<usize> = const { Cell::new(0) };
    static CLAIM_READS: Cell<usize> = const { Cell::new(0) };
}

pub(crate) struct Looks;

impl Looks {
    pub(crate) fn reset() {
        ROW_SCANS.set(0);
        CLAIM_READS.set(0);
    }

    pub(crate) fn row_scan() {
        ROW_SCANS.set(ROW_SCANS.get() + 1);
    }

    pub(crate) fn claim_read() {
        CLAIM_READS.set(CLAIM_READS.get() + 1);
    }

    pub(crate) fn row_scans() -> usize {
        ROW_SCANS.get()
    }

    pub(crate) fn claim_reads() -> usize {
        CLAIM_READS.get()
    }
}

#[path = "tests/looks.rs"]
mod tests;
