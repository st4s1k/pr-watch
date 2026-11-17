use super::*;

#[test]
fn a_day_is_expired_past_the_keep_days() {
    let now = clock::parse("2026-11-09").unwrap();
    assert!(!expired("2026-11-02", now, 7), "7 days old is kept");
    assert!(expired("2026-11-01", now, 7), "8 days old goes");
    assert!(!expired("not a day", now, 7));
}

#[test]
fn only_the_app_s_own_events_are_logged() {
    let state =
        StateDir::new(std::env::temp_dir().join(format!("prw-log-own-{}", std::process::id())));
    let _ = std::fs::remove_dir_all(state.join(""));
    std::fs::create_dir_all(state.join("")).unwrap();
    let subscriber = tracing_subscriber::registry().with(Logs::new(&state).layer());
    tracing::subscriber::with_default(subscriber, || {
        tracing::debug!(target: "hyper_util::client::legacy::pool", "take?");
        tracing::info!(target: "prw_review::press", "a");
        action("b");
        event("c");
        tracing::info!(target: "state-machine", "d");
    });
    let read = |name: &str| std::fs::read_to_string(state.log(name)).unwrap_or_default();
    let lines: Vec<String> = read(ACTIONS)
        .lines()
        .map(|line| line.split_once(' ').unwrap().1.to_string())
        .collect();
    assert_eq!(lines, ["a", "b"]);
    assert!(read(EVENTS).trim_end().ends_with(" c"));
    assert!(read(STATE_MACHINE).trim_end().ends_with(" d"));
}
