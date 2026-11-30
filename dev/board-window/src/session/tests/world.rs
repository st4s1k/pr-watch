use super::*;

#[test]
fn a_lane_given_by_the_caller_asks_its_plan_settings() {
    let tools = Path::new("/t/dev");
    let w = Real::at(
        tools,
        tools,
        Flags {
            lane: Some("bugs".to_string()),
            pauses: Some(String::new()),
            ..Flags::default()
        },
    );
    let asked = w.asked("plan", &["--stage", "plan", "--size", "M"]);
    assert_eq!((asked[0].as_str(), w.pauses.as_str()), ("bugs", ""));
}

#[test]
fn a_held_lock_given_by_the_caller_takes_no_runner_pause() {
    let tools = Path::new("/t/dev");
    let lock = "/t/state/.ship.lock";
    let w = Real::at(
        tools,
        tools,
        Flags {
            held: Some(lock.to_string()),
            ..Flags::default()
        },
    );
    assert_eq!((w.held.as_str(), w.pauses.as_str()), (lock, ""));
}
