use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};

pub struct Batch;

impl Batch {
    pub const WORKERS: usize = 4;

    pub fn run<K: Sync, V: Send>(keys: &[K], read: impl Fn(&K) -> V + Sync) -> Vec<V> {
        let next = AtomicUsize::new(0);
        let results: Mutex<Vec<Option<V>>> = Mutex::new((0..keys.len()).map(|_| None).collect());
        std::thread::scope(|pool| {
            for _ in 0..keys.len().min(Self::WORKERS) {
                pool.spawn(|| loop {
                    let index = next.fetch_add(1, Ordering::Relaxed);
                    let Some(key) = keys.get(index) else {
                        break;
                    };
                    let value = read(key);
                    results.lock().unwrap_or_else(PoisonError::into_inner)[index] = Some(value);
                });
            }
        });
        results
            .into_inner()
            .unwrap_or_else(PoisonError::into_inner)
            .into_iter()
            .flatten()
            .collect()
    }
}
