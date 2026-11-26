use prw_dev::reader::jobclock::{JobClock, EVENT};
use prw_dev::reader::settings::{JOBS, TIMERS};

#[test]
fn a_start_of_0_is_never() {
    assert_eq!(JobClock::stamp(0), None);
    assert_eq!(JobClock::stamp(-5), None);
    assert!(JobClock::stamp(1).is_some());
}

#[test]
fn the_rules_name_every_job() {
    for key in JOBS.iter().map(|j| j.0).chain(TIMERS.iter().map(|t| t.0)) {
        assert!(
            !JobClock::event(key).is_empty(),
            "{key} has no rule in words"
        );
    }
    assert_eq!(EVENT.len(), JOBS.len() + TIMERS.len());
}
