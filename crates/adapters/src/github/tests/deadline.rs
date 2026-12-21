use std::time::{Duration, Instant};

use prw_core::HostError;

use super::Deadline;

fn ago(secs: u64) -> Instant {
    Instant::now()
        .checked_sub(Duration::from_secs(secs))
        .expect("a start in the past")
}

#[test]
fn eight_seconds_begun_three_ago_leave_about_five() {
    let left = Deadline::since(ago(3), Duration::from_secs(8)).left();
    assert!(left <= Duration::from_secs(5), "{left:?}");
    assert!(left > Duration::from_millis(4_900), "{left:?}");
}

#[test]
fn past_the_limit_nothing_is_left_and_the_next_call_times_out() {
    let deadline = Deadline::since(ago(9), Duration::from_secs(8));
    assert_eq!(deadline.left(), Duration::ZERO);
    assert!(matches!(deadline.next_call(), Err(HostError::TimedOut)));
}

#[test]
fn time_left_is_the_next_calls_limit() {
    let deadline = Deadline::since(ago(3), Duration::from_secs(8));
    let limit = deadline.next_call().expect("time left");
    assert!(limit > Duration::from_millis(4_900), "{limit:?}");
}
