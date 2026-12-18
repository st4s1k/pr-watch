use prw_types::clock;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Barrier};

use super::*;

#[test]
fn wait_enter_acquires_once_holder_drops() {
    let inflight = InFlight::new();
    let held = inflight.try_enter("chat:a").unwrap();
    let freed = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(50));
        drop(held);
    });

    let waited = inflight.wait_enter("chat:a", Duration::from_secs(5));

    freed.join().unwrap();
    assert!(waited.is_some());
    assert!(inflight.try_enter("chat:a").is_none());
}

#[test]
fn wait_enter_returns_none_after_timeout() {
    let inflight = InFlight::new();
    let _held = inflight.try_enter("chat:a").unwrap();
    let began = clock::begin();

    let waited = inflight.wait_enter("chat:a", Duration::from_millis(50));

    assert!(waited.is_none());
    assert!(clock::elapsed(began) >= 0.04);
    assert!(inflight.is_active("chat:a"));
}

#[test]
fn wait_enter_does_not_block_other_keys() {
    let inflight = InFlight::new();
    let _held = inflight.try_enter("chat:a").unwrap();
    let began = clock::begin();

    let other = inflight.wait_enter("chat:b", Duration::from_secs(5));

    assert!(other.is_some());
    assert!(clock::elapsed(began) < 1.0);
}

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
