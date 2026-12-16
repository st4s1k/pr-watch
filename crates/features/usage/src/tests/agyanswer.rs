use std::sync::atomic::{AtomicUsize, Ordering};

use prw_store::store;

use super::*;

struct CountingEmpty(AtomicUsize);

impl AgyUsage for CountingEmpty {
    fn groups(&self, _state_dir: &StateDir) -> Vec<UsageGroup> {
        self.0.fetch_add(1, Ordering::SeqCst);
        Vec::new()
    }
}

struct Behind;

impl AgyUsage for Behind {
    fn groups(&self, _state_dir: &StateDir) -> Vec<UsageGroup> {
        panic!("a saved answer must never make the caller ask")
    }

    fn renew(&self, _state_dir: &StateDir, _now: i64) {}
}

fn state(name: &str) -> StateDir {
    let dir = std::env::temp_dir().join(format!("prw-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    StateDir::new(&dir)
}

#[test]
fn an_empty_agy_answer_is_kept_within_the_window() {
    let state_dir = state("agy-empty");
    let mut conn = store::open(&state_dir.db()).unwrap();
    let agy = CountingEmpty(AtomicUsize::new(0));
    let now = 1_700_000_000;

    AgyAnswer::last(&mut conn, &state_dir, &agy, now).unwrap();
    AgyAnswer::last(&mut conn, &state_dir, &agy, now + 60).unwrap();
    assert_eq!(agy.0.load(Ordering::SeqCst), 1);

    AgyAnswer::last(&mut conn, &state_dir, &agy, now + KEPT).unwrap();
    assert_eq!(agy.0.load(Ordering::SeqCst), 2);
    let _ = std::fs::remove_dir_all(state_dir.db().parent().unwrap());
}

#[test]
fn a_stale_agy_answer_is_given_at_once_while_it_is_renewed() {
    let state_dir = state("agy-stale");
    let mut conn = store::open(&state_dir.db()).unwrap();
    let now = 1_700_000_000;
    AgyAnswer::last(
        &mut conn,
        &state_dir,
        &CountingEmpty(AtomicUsize::new(0)),
        now,
    )
    .unwrap();

    let got = AgyAnswer::last(&mut conn, &state_dir, &Behind, now + KEPT).unwrap();
    assert_eq!(got.at, now);
    let _ = std::fs::remove_dir_all(state_dir.db().parent().unwrap());
}
