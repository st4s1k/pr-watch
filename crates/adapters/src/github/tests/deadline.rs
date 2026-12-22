use std::time::{Duration, Instant};

use prw_core::HostError;

use super::Deadline;

fn ago(secs: u64) -> Instant {
    Instant::now()
        .checked_sub(Duration::from_secs(secs))
        .expect("a start in the past")
}

#[test]
fn eight_seconds_begun_three_ago_leave_five_less_what_has_passed() {
    let t0 = Instant::now();
    let deadline = Deadline::since(ago(3), Duration::from_secs(8));
    let left = deadline.left();
    let limit = deadline.next_call().expect("time left");
    let spent = t0.elapsed();
    let five = Duration::from_secs(5);
    assert!(
        left <= five && left + spent >= five,
        "left={left:?} spent={spent:?}"
    );
    assert!(
        limit <= five && limit + spent >= five,
        "limit={limit:?} spent={spent:?}"
    );
}

#[test]
fn past_the_limit_nothing_is_left_and_the_next_call_times_out() {
    let deadline = Deadline::since(ago(9), Duration::from_secs(8));
    assert_eq!(deadline.left(), Duration::ZERO);
    assert!(matches!(deadline.next_call(), Err(HostError::TimedOut)));
}
