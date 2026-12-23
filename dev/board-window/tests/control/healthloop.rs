use prw_dev::control::healthloop::{FailureLog, HealthLoop};

fn lanes_run(names: &[&str]) -> Option<bool> {
    HealthLoop::lanes_run(Ok(names.iter().map(ToString::to_string).collect()))
}

#[test]
fn a_list_that_failed_does_not_know_whether_a_lane_runs() {
    let refused = prw_dev::Error::Failed("ps: Resource temporarily unavailable".into());
    assert_eq!(HealthLoop::lanes_run(Err(refused)), None);
}

#[test]
fn a_list_that_was_read_knows_whether_a_lane_runs() {
    assert_eq!(
        lanes_run(&["pr-watch-health", "pr-watch-bugs-2"]),
        Some(true)
    );
    assert_eq!(
        lanes_run(&["pr-watch-health", "pr-watch-watchdog"]),
        Some(false)
    );
    assert_eq!(lanes_run(&[]), Some(false));
}

#[test]
fn failure_log_says_a_failure_once_until_it_changes_or_recovers() {
    let mut log = FailureLog::default();
    let recovered = Some("health: the sessions are listed again");
    let first = "health: could not list the sessions (eagain): the origin lock stays";
    let second = "health: could not list the sessions (enomem): the origin lock stays";

    assert_eq!(
        log.on_pass(Some(first.into()), recovered),
        Some(first.into())
    );
    assert_eq!(log.on_pass(Some(first.into()), recovered), None);
    assert_eq!(log.on_pass(Some(first.into()), recovered), None);
    assert_eq!(
        log.on_pass(Some(second.into()), recovered),
        Some(second.into())
    );
    assert_eq!(
        log.on_pass(None, recovered),
        Some("health: the sessions are listed again".into())
    );
    assert_eq!(log.on_pass(None, recovered), None);
    assert_eq!(
        log.on_pass(Some(first.into()), recovered),
        Some(first.into())
    );
}

#[test]
fn failure_log_without_recovery_line_stays_quiet_when_ok_again() {
    let mut log = FailureLog::default();
    let err = "logs: the daily step failed: disk full";

    assert_eq!(log.on_pass(Some(err.into()), None), Some(err.into()));
    assert_eq!(log.on_pass(Some(err.into()), None), None);
    assert_eq!(log.on_pass(None, None), None);
    assert_eq!(log.on_pass(Some(err.into()), None), Some(err.into()));
}
