use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use reqwest::blocking::Client;

use super::{HttpPool, Stamp};

#[test]
fn httppool_reuses_while_awake_and_resets_after_sleep_or_wall_idle() {
    let builds = Arc::new(AtomicUsize::new(0));
    let stamp = Arc::new(Mutex::new(Stamp {
        wall: 1_000,
        awake: Duration::from_secs(100),
    }));

    let builds_in = Arc::clone(&builds);
    let stamp_in = Arc::clone(&stamp);
    let pool = HttpPool::new(move || {
        builds_in.fetch_add(1, Ordering::SeqCst);
        Client::builder().build()
    })
    .with_clock(move || *stamp_in.lock().unwrap());

    assert!(!pool.is_started());

    let _ = pool.client().unwrap();
    assert!(pool.is_started());
    assert_eq!(builds.load(Ordering::SeqCst), 1);

    *stamp.lock().unwrap() = Stamp {
        wall: 1_010,
        awake: Duration::from_secs(110),
    };
    let _ = pool.client().unwrap();
    assert_eq!(builds.load(Ordering::SeqCst), 1);

    *stamp.lock().unwrap() = Stamp {
        wall: 1_030,
        awake: Duration::from_secs(111),
    };
    let _ = pool.client().unwrap();
    assert_eq!(builds.load(Ordering::SeqCst), 2);

    *stamp.lock().unwrap() = Stamp {
        wall: 1_090,
        awake: Duration::from_secs(171),
    };
    let _ = pool.client().unwrap();
    assert_eq!(builds.load(Ordering::SeqCst), 3);

    pool.reset();
    assert!(!pool.is_started());
    let _ = pool.client().unwrap();
    assert_eq!(builds.load(Ordering::SeqCst), 4);
}
