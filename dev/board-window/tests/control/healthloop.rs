use prw_dev::control::healthloop::HealthLoop;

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
