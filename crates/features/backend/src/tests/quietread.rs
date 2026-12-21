use std::time::Duration;

use tokio::time::Instant;

use super::QuietRead;

fn ms(count: u64) -> Duration {
    Duration::from_millis(count)
}

#[test]
fn nothing_changed_is_never_due() {
    assert_eq!(QuietRead::default().due(), None);
}

#[test]
fn one_change_is_due_after_a_quarter_second_of_quiet() {
    let start = Instant::now();
    let mut quiet = QuietRead::default();
    quiet.changed(start, "change");
    assert_eq!(quiet.due(), Some(start + ms(250)));
}

#[test]
fn a_new_change_moves_the_quiet_moment_on() {
    let start = Instant::now();
    let mut quiet = QuietRead::default();
    quiet.changed(start, "change");
    quiet.changed(start + ms(100), "change");
    assert_eq!(quiet.due(), Some(start + ms(350)));
}

#[test]
fn changes_that_never_stop_are_due_two_seconds_after_the_first() {
    let start = Instant::now();
    let mut quiet = QuietRead::default();
    for step in 0..30 {
        quiet.changed(start + ms(100 * step), "change");
    }
    assert_eq!(quiet.due(), Some(start + ms(2000)));
}

#[test]
fn a_change_soon_after_a_read_waits_until_two_seconds_after_the_read() {
    let start = Instant::now();
    let mut quiet = QuietRead::default();
    let _ = quiet.read(start);
    assert_eq!(quiet.due(), None);
    quiet.changed(start + ms(500), "change");
    assert_eq!(quiet.due(), Some(start + ms(2000)));
}

#[test]
fn the_read_names_the_last_cause_of_the_changes_it_covers() {
    let start = Instant::now();
    let mut quiet = QuietRead::default();
    quiet.changed(start, "change");
    quiet.changed(start + ms(100), "news");
    assert_eq!(quiet.read(start + ms(350)), "news");
    assert_eq!(quiet.due(), None);
}

#[test]
fn a_read_by_a_press_covers_the_changes_before_it_and_keeps_the_last_read_time() {
    let start = Instant::now();
    let mut quiet = QuietRead::default();
    let _ = quiet.read(start);
    quiet.changed(start + ms(2500), "change");
    quiet.covered();
    assert_eq!(quiet.due(), None);
    quiet.changed(start + ms(2600), "change");
    assert_eq!(quiet.due(), Some(start + ms(2850)));
}
