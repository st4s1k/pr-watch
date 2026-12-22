use prw_dev::control::worker::LaneWorker;

#[test]
fn kept_gives_one_name_once() {
    assert!(std::ptr::eq(
        LaneWorker::kept("a-2".into()),
        LaneWorker::kept("a-2".into())
    ));
    assert_eq!(
        LaneWorker::name("the bug runner", 3),
        "worker 3 of the bug runner"
    );
}

#[test]
fn workers_of_reads_any_lane() {
    let j = r#"{"bugs":{"workers":3}}"#;
    assert_eq!(
        (
            LaneWorker::workers_of(j, "bugs"),
            LaneWorker::workers_of(j, "app")
        ),
        (3, 1)
    );
    for bad in [
        r#"{"bugs":{"workers":0}}"#,
        r#"{"bugs":{"builders":3}}"#,
        r#"{"bugs":{"workers":"x"}}"#,
        "not json",
        "",
    ] {
        assert_eq!(LaneWorker::workers_of(bad, "bugs"), 1, "{bad}");
    }
}

#[test]
fn of_key_reads_a_workers_key() {
    for (key, lane, n) in [
        ("refactor2", "refactor", 2),
        ("queue3", "app", 3),
        ("testfix2", "tests", 2),
        ("tools2", "tools", 2),
    ] {
        let b = LaneWorker::of_key(key).unwrap();
        assert_eq!((b.row.0, b.n), (lane, n), "{key}");
    }
    for none in ["bugs1", "bugs"] {
        assert!(LaneWorker::of_key(none).is_none(), "{none}");
    }
}

#[test]
fn one_rule_names_worker_n() {
    assert_eq!(
        LaneWorker::tmux("pr-watch-refactor", 2),
        "pr-watch-refactor-2"
    );
    assert_eq!(LaneWorker::tag("refactor", 2), "[refactor 2] ");
    assert_eq!(LaneWorker::marks("refactor", "refactor", 2), "refactor2");
    assert_eq!(
        LaneWorker::folders("refactor", 2),
        ("refactor-2".to_string(), "refactor-2-fix".to_string())
    );
    assert_eq!(LaneWorker::tmux("pr-watch-queue", 3), "pr-watch-queue-3");
    assert_eq!(LaneWorker::tag("queue", 3), "[queue 3] ");
    assert_eq!(LaneWorker::marks("", "queue", 3), "queue3");
    assert_eq!(
        LaneWorker::folders("dev", 3),
        ("dev-3".to_string(), "dev-3-fix".to_string())
    );
    for (name, lane, n) in [
        ("pr-watch-refactor-2", "refactor", 2),
        ("pr-watch-queue-3", "app", 3),
        ("pr-watch-bugs", "bugs", 1),
    ] {
        let b = LaneWorker::of_tmux(name).unwrap();
        assert_eq!((b.row.0, b.n), (lane, n), "{name}");
    }
    assert!(LaneWorker::of_tmux("pr-watch-testfix").is_some_and(|b| b.row.0 == "tests" && b.n == 1));
    assert!(LaneWorker::of_tmux("pr-watch-tests-2").is_none());
    assert!(LaneWorker::of_tmux("pr-watch-tools-runner-2")
        .is_some_and(|b| b.row.0 == "tools" && b.n == 2));
    assert!(LaneWorker::of_tmux("pr-watch-bugs-1").is_none());
}
