use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Barrier};

use super::*;

#[test]
fn two_presses_on_one_card_start_one_run() {
    let inflight = Arc::new(InFlight::new());
    let started = Arc::new(AtomicUsize::new(0));
    let entered = Arc::new(Barrier::new(2));
    let release = Arc::new(Barrier::new(2));

    let f1 = Arc::clone(&inflight);
    let s1 = Arc::clone(&started);
    let e1 = Arc::clone(&entered);
    let r1 = Arc::clone(&release);
    let first = std::thread::spawn(move || {
        let Some(_guard) = f1.try_enter("orders#1") else {
            return false;
        };
        s1.fetch_add(1, Ordering::SeqCst);
        e1.wait();
        r1.wait();
        true
    });

    entered.wait();
    assert!(inflight.is_active("orders#1"));
    assert!(inflight.try_enter("orders#1").is_none());
    let other = inflight.try_enter("other#2");
    assert!(other.is_some());
    drop(other);

    release.wait();
    assert!(first.join().unwrap());
    assert_eq!(started.load(Ordering::SeqCst), 1);
    assert!(!inflight.is_active("orders#1"));
    assert!(inflight.try_enter("orders#1").is_some());
}
