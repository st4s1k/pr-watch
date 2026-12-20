use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

use prw_core::cli::providererror::ProviderError;
use prw_core::cli::usagebucket::UsageBucket;
use prw_store::store;

use super::*;
use crate::reading::ESTIMATED_FOR;

struct Scripted {
    replies: Mutex<Vec<Result<Vec<UsageGroup>, ProviderError>>>,
    asked: AtomicUsize,
}

impl Scripted {
    fn new(replies: Vec<Result<Vec<UsageGroup>, ProviderError>>) -> Self {
        Scripted {
            replies: Mutex::new(replies),
            asked: AtomicUsize::new(0),
        }
    }

    fn asked(&self) -> usize {
        self.asked.load(Ordering::SeqCst)
    }
}

impl AgyUsage for Scripted {
    fn groups(&self, _state_dir: &StateDir) -> Result<Vec<UsageGroup>, ProviderError> {
        self.asked.fetch_add(1, Ordering::SeqCst);
        self.replies.lock().unwrap().remove(0)
    }
}

struct Behind;

impl AgyUsage for Behind {
    fn groups(&self, _state_dir: &StateDir) -> Result<Vec<UsageGroup>, ProviderError> {
        panic!("a saved answer must never make the caller ask")
    }

    fn renew(&self, _state_dir: &StateDir, _now: i64) {}
}

fn pro(remaining: f64) -> Vec<UsageGroup> {
    vec![UsageGroup {
        name: "Gemini Pro".into(),
        description: String::new(),
        buckets: vec![UsageBucket {
            id: "b1".into(),
            name: "5-hour".into(),
            window: "5h".into(),
            remaining_fraction: remaining,
            reset_time: "2026-12-12T00:00:00Z".into(),
        }],
    }]
}

fn failed() -> Result<Vec<UsageGroup>, ProviderError> {
    Err(ProviderError::Failed("agy said no".into()))
}

fn state(name: &str) -> StateDir {
    let dir = std::env::temp_dir().join(format!("prw-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    StateDir::new(&dir)
}

const NOW: i64 = 1_700_000_000;

#[test]
fn an_agy_answer_is_kept_within_the_window() {
    let state_dir = state("agy-kept");
    let mut conn = store::open(&state_dir.db()).unwrap();
    let agy = Scripted::new(vec![Ok(pro(0.5)), Ok(pro(0.4))]);

    AgyAnswer::last(&mut conn, &state_dir, &agy, NOW).unwrap();
    AgyAnswer::last(&mut conn, &state_dir, &agy, NOW + 60).unwrap();
    assert_eq!(agy.asked(), 1);

    AgyAnswer::last(&mut conn, &state_dir, &agy, NOW + KEPT).unwrap();
    assert_eq!(agy.asked(), 2);
    let _ = std::fs::remove_dir_all(state_dir.db().parent().unwrap());
}

#[test]
fn a_stale_agy_answer_is_given_at_once_while_it_is_renewed() {
    let state_dir = state("agy-stale");
    let mut conn = store::open(&state_dir.db()).unwrap();
    AgyAnswer::last(
        &mut conn,
        &state_dir,
        &Scripted::new(vec![Ok(pro(0.5))]),
        NOW,
    )
    .unwrap();

    let got = AgyAnswer::last(&mut conn, &state_dir, &Behind, NOW + KEPT).unwrap();
    assert_eq!(got.at, NOW);
    assert_eq!(got.groups.len(), 1);
    let _ = std::fs::remove_dir_all(state_dir.db().parent().unwrap());
}

#[test]
fn a_failed_question_keeps_the_last_good_answer_and_its_age() {
    let state_dir = state("agy-failed-keeps");
    let mut conn = store::open(&state_dir.db()).unwrap();
    AgyAnswer::last(
        &mut conn,
        &state_dir,
        &Scripted::new(vec![Ok(pro(0.25))]),
        NOW,
    )
    .unwrap();

    AgyAnswer::ask(&Scripted::new(vec![failed()]), &state_dir, NOW + KEPT);
    let got = AgyAnswer::last(&mut conn, &state_dir, &Behind, NOW + KEPT + 1).unwrap();

    assert_eq!(got.at, NOW);
    assert_eq!(got.groups[0].buckets[0].remaining_fraction, 0.25);
    assert!(!got.cant_read);
    let _ = std::fs::remove_dir_all(state_dir.db().parent().unwrap());
}

#[test]
fn a_first_question_that_fails_gives_cant_read_and_no_meters() {
    let state_dir = state("agy-first-fails");
    let mut conn = store::open(&state_dir.db()).unwrap();

    let got = AgyAnswer::last(&mut conn, &state_dir, &Scripted::new(vec![failed()]), NOW).unwrap();

    assert!(got.cant_read);
    assert_eq!(got.groups, Vec::new());
    let _ = std::fs::remove_dir_all(state_dir.db().parent().unwrap());
}

#[test]
fn a_good_answer_older_than_an_hour_with_a_failed_question_gives_cant_read() {
    let state_dir = state("agy-too-old");
    let mut conn = store::open(&state_dir.db()).unwrap();
    AgyAnswer::last(
        &mut conn,
        &state_dir,
        &Scripted::new(vec![Ok(pro(0.25))]),
        NOW,
    )
    .unwrap();
    let later = NOW + ESTIMATED_FOR + 1;

    AgyAnswer::ask(&Scripted::new(vec![failed()]), &state_dir, later);
    let got = AgyAnswer::last(&mut conn, &state_dir, &Behind, later + 1).unwrap();

    assert!(got.cant_read);
    assert_eq!(got.groups, Vec::new());
    let _ = std::fs::remove_dir_all(state_dir.db().parent().unwrap());
}

#[test]
fn a_failed_question_is_not_asked_again_before_the_window_ends() {
    let state_dir = state("agy-failed-waits");
    let mut conn = store::open(&state_dir.db()).unwrap();
    let agy = Scripted::new(vec![failed(), failed()]);

    AgyAnswer::last(&mut conn, &state_dir, &agy, NOW).unwrap();
    AgyAnswer::last(&mut conn, &state_dir, &agy, NOW + 60).unwrap();
    assert_eq!(agy.asked(), 1);

    AgyAnswer::last(&mut conn, &state_dir, &agy, NOW + KEPT).unwrap();
    assert_eq!(agy.asked(), 2);
    let _ = std::fs::remove_dir_all(state_dir.db().parent().unwrap());
}

#[test]
fn a_panicking_ask_gives_the_asking_flag_back() {
    let guard = Asking::take().expect("free at first");
    assert!(Asking::take().is_none());
    let thread = std::thread::spawn(move || {
        let _guard = guard;
        panic!("ask failed");
    });
    assert!(thread.join().is_err());
    assert!(Asking::take().is_some());
}
