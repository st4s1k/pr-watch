use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use super::Seen;

struct Dial {
    millis: Arc<AtomicU64>,
    woken: Arc<AtomicUsize>,
    seen: Seen,
}

impl Dial {
    fn new() -> Dial {
        let millis = Arc::new(AtomicU64::new(0));
        let woken = Arc::new(AtomicUsize::new(0));
        let read = Arc::clone(&millis);
        let count = Arc::clone(&woken);
        let seen = Seen::new(
            Duration::from_secs(2),
            Box::new(move || Duration::from_millis(read.load(Ordering::SeqCst))),
            Box::new(move || {
                count.fetch_add(1, Ordering::SeqCst);
            }),
        );
        Dial {
            millis,
            woken,
            seen,
        }
    }

    fn pass(&self, millis: u64) {
        self.millis.fetch_add(millis, Ordering::SeqCst);
    }

    fn woken(&self) -> usize {
        self.woken.load(Ordering::SeqCst)
    }
}

#[test]
fn a_new_flag_is_seen_for_its_first_span_and_not_after() {
    let dial = Dial::new();
    assert!(dial.seen.is_seen());
    dial.pass(2_001);
    assert!(!dial.seen.is_seen());
}

#[test]
fn a_mark_keeps_it_seen_for_the_span_after_it() {
    let dial = Dial::new();
    dial.pass(5_000);
    dial.seen.mark();
    dial.pass(2_000);
    assert!(dial.seen.is_seen());
    dial.pass(1);
    assert!(!dial.seen.is_seen());
}

#[test]
fn a_mark_after_a_gap_wakes_once_and_marks_inside_the_span_do_not() {
    let dial = Dial::new();
    dial.pass(5_000);
    dial.seen.mark();
    assert_eq!(dial.woken(), 1);
    dial.pass(500);
    dial.seen.mark();
    dial.pass(500);
    dial.seen.mark();
    assert_eq!(dial.woken(), 1);
    dial.pass(2_500);
    dial.seen.mark();
    assert_eq!(dial.woken(), 2);
}

#[test]
fn the_real_clock_reads_a_fresh_flag_as_seen() {
    let seen = Seen::clocked(Duration::from_secs(60), Box::new(|| {}));
    assert!(seen.is_seen());
}
