use super::*;

#[test]
fn kept_gives_one_name_once() {
    assert!(std::ptr::eq(
        LaneBuilder::kept("a-2".into()),
        LaneBuilder::kept("a-2".into())
    ));
    assert_eq!(
        LaneBuilder::name("the bug runner", 3),
        "builder 3 of the bug runner"
    );
}

#[test]
fn builders_of_reads_any_lane() {
    let j = r#"{"bugs":{"builders":3}}"#;
    assert_eq!(
        (
            LaneBuilder::builders_of(j, "bugs"),
            LaneBuilder::builders_of(j, "app")
        ),
        (3, 1)
    );
    for bad in [
        r#"{"bugs":{"builders":0}}"#,
        r#"{"bugs":{"builders":"x"}}"#,
        "not json",
        "",
    ] {
        assert_eq!(LaneBuilder::builders_of(bad, "bugs"), 1, "{bad}");
    }
}

#[test]
fn of_key_reads_a_builders_key() {
    for (key, lane, n) in [
        ("refactor2", "refactor", 2),
        ("queue3", "app", 3),
        ("testfix2", "tests", 2),
        ("tools2", "tools", 2),
    ] {
        let b = LaneBuilder::of_key(key).unwrap();
        assert_eq!((b.row.0, b.n), (lane, n), "{key}");
    }
    for none in ["bugs1", "bugs"] {
        assert!(LaneBuilder::of_key(none).is_none(), "{none}");
    }
}

#[test]
fn one_rule_names_builder_n() {
    assert_eq!(
        LaneBuilder::tmux("pr-watch-refactor", 2),
        "pr-watch-refactor-2"
    );
    assert_eq!(LaneBuilder::tag("refactor", 2), "[refactor 2] ");
    assert_eq!(LaneBuilder::marks("refactor", "refactor", 2), "refactor2");
    assert_eq!(
        LaneBuilder::folders("refactor", 2),
        ("refactor-2".to_string(), "refactor-2-fix".to_string())
    );
    assert_eq!(LaneBuilder::tmux("pr-watch-queue", 3), "pr-watch-queue-3");
    assert_eq!(LaneBuilder::tag("queue", 3), "[queue 3] ");
    assert_eq!(LaneBuilder::marks("", "queue", 3), "queue3");
    assert_eq!(
        LaneBuilder::folders("dev", 3),
        ("dev-3".to_string(), "dev-3-fix".to_string())
    );
    for (name, lane, n) in [
        ("pr-watch-refactor-2", "refactor", 2),
        ("pr-watch-queue-3", "app", 3),
        ("pr-watch-bugs", "bugs", 1),
    ] {
        let b = LaneBuilder::of_tmux(name).unwrap();
        assert_eq!((b.row.0, b.n), (lane, n), "{name}");
    }
    assert!(
        LaneBuilder::of_tmux("pr-watch-testfix").is_some_and(|b| b.row.0 == "tests" && b.n == 1)
    );
    assert!(LaneBuilder::of_tmux("pr-watch-tests-2").is_none());
    assert!(LaneBuilder::of_tmux("pr-watch-tools-runner-2")
        .is_some_and(|b| b.row.0 == "tools" && b.n == 2));
    assert!(LaneBuilder::of_tmux("pr-watch-bugs-1").is_none());
}
