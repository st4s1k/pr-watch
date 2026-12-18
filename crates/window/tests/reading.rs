use prw_window::reading::Reading;
use std::cell::Cell;
use std::sync::mpsc::{self, Receiver, SyncSender};

type Pending<T> = (SyncSender<Result<T, String>>, Receiver<Result<T, String>>);

fn pending<T>() -> Pending<T> {
    mpsc::sync_channel(1)
}

#[test]
fn second_ask_while_running_is_kept_and_sent_after_answer() {
    let mut reading = Reading::new("Reading History");
    let calls = Cell::new(0);
    let (tx1, rx1) = pending();
    let (tx2, rx2) = pending();
    let mut rx2 = Some(rx2);

    reading.ask(|| {
        calls.set(calls.get() + 1);
        rx1
    });
    assert!(reading.is_reading());
    assert!(!reading.has_again());
    assert_eq!(calls.get(), 1);

    reading.ask(|| {
        calls.set(calls.get() + 1);
        rx2.take().unwrap()
    });
    assert!(reading.is_reading());
    assert!(reading.has_again());
    assert_eq!(calls.get(), 1);

    assert!(reading
        .poll(|| {
            calls.set(calls.get() + 1);
            rx2.take().unwrap()
        })
        .is_none());

    tx1.send(Ok("first")).unwrap();
    let landed = reading.poll(|| {
        calls.set(calls.get() + 1);
        rx2.take().unwrap()
    });
    assert_eq!(landed, Some(&"first"));
    assert_eq!(calls.get(), 2);
    assert!(reading.is_reading());
    assert!(!reading.has_again());

    tx2.send(Ok("second")).unwrap();
    let second = reading.poll(|| panic!("no third ask"));
    assert_eq!(second, Some(&"second"));
    assert!(!reading.is_reading());
}

#[test]
fn failed_answer_keeps_last_good_answer_and_records_error() {
    let mut reading = Reading::new("Reading Usage");
    let (tx1, rx1) = pending();
    reading.ask(|| rx1);
    tx1.send(Ok(42)).unwrap();
    assert_eq!(reading.poll(|| panic!("no retry")), Some(&42));
    assert_eq!(reading.failed(), None);

    let (tx2, rx2) = pending();
    reading.ask(|| rx2);
    tx2.send(Err("boom".into())).unwrap();
    assert_eq!(reading.poll(|| panic!("no retry")), None);
    assert_eq!(reading.answer(), Some(&42));
    assert_eq!(reading.failed(), Some("boom"));
}

#[test]
fn dropped_sender_reports_ended_without_an_answer() {
    let mut reading: Reading<String> = Reading::new("Reading History");
    let (tx, rx) = pending();
    reading.ask(|| rx);
    drop(tx);
    assert_eq!(reading.poll(|| panic!("no retry")), None);
    assert_eq!(
        reading.failed(),
        Some("Reading History ended without an answer")
    );
    assert!(!reading.is_reading());
}

#[test]
fn poll_twice_returns_the_answer_only_once() {
    let mut reading = Reading::new("Reading Recent");
    let (tx, rx) = pending();
    reading.ask(|| rx);
    tx.send(Ok("hi")).unwrap();
    assert_eq!(reading.poll(|| panic!("no retry")), Some(&"hi"));
    assert_eq!(reading.poll(|| panic!("no retry")), None);
    assert_eq!(reading.answer(), Some(&"hi"));
}

#[test]
fn default_and_ask_as_update_what_and_poll_once() {
    let mut reading: Reading<String> = Reading::default();
    let (tx, rx) = pending();
    reading.ask_as("Reading Recent", || rx);
    drop(tx);
    assert!(reading.poll_once().is_none());
    assert_eq!(
        reading.failed(),
        Some("Reading Recent ended without an answer")
    );
}
