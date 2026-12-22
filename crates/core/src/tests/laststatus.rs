use std::time::Duration;

use serde_json::json;

use super::*;

#[test]
fn a_fresh_read_replaces_the_kept_one() {
    let last = LastStatus::default();
    last.keep(Instant::now(), &json!("a"));
    last.keep(Instant::now(), &json!("b"));
    assert_eq!(last.recent(), Some(json!("b")));
}

#[test]
fn a_slow_read_that_started_first_never_replaces_a_newer_one() {
    let last = LastStatus::default();
    let slow = Instant::now();
    let quick = slow + Duration::from_millis(5);
    last.keep(quick, &json!("newer"));
    last.keep(slow, &json!("older"));
    assert_eq!(last.recent(), Some(json!("newer")));
}

#[test]
fn an_answer_ten_seconds_old_is_read_again() {
    let last = LastStatus::default();
    *last.0.lock().unwrap() = Some(Kept {
        started: Instant::now().checked_sub(Duration::from_secs(11)).unwrap(),
        landed: Instant::now().checked_sub(Duration::from_secs(11)).unwrap(),
        answer: json!(1),
    });
    assert_eq!(last.recent(), None);
    assert_eq!(LastStatus::<serde_json::Value>::default().recent(), None);
}

#[test]
fn a_slow_read_counts_its_age_from_when_it_landed() {
    let last = LastStatus::default();
    let started = Instant::now().checked_sub(Duration::from_secs(12)).unwrap();
    last.keep(started, &json!("slow"));
    assert_eq!(last.recent(), Some(json!("slow")));
}
