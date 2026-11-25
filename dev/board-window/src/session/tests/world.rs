use super::*;

#[test]
fn a_held_lock_given_by_the_caller_takes_no_runner_pause() {
    let tools = Path::new("/t/dev"); // a made-up folder: nothing is read there
    let lock = "/t/state/.ship.lock";
    let w = Real::at(
        tools,
        tools,
        Flags {
            held: Some(lock.to_string()),
            ..Flags::default()
        },
    );
    assert_eq!((w.held.as_str(), w.pauses.as_str()), (lock, "")); // it finishes first: its runner's own Pause does not hold it
}
