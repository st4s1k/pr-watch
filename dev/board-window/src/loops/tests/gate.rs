use super::GateAsk;
use crate::cmds::devhome::DevHome;
use crate::loops::pass::Pass;
use crate::Error;
use serde_json::json;
use std::fs;

#[test]
fn a_waits_words_reach_queue_log_and_give_the_loop_its_room_time() {
    let tools = std::env::temp_dir().join(format!("prw-gate-wait-{}", std::process::id()));
    fs::create_dir_all(DevHome::of(&tools).join("state")).unwrap();
    let before = "2026-11-12 02:10 [bugs] started\n";
    fs::write(DevHome::of(&tools).join("state/queue.log"), before).unwrap();
    let why = "Build waits for room: the week is 91% used. Room about 11:31";
    GateAsk::log_wait(&tools, why);
    let log = fs::read(DevHome::of(&tools).join("state/queue.log")).unwrap();
    assert_eq!(String::from_utf8_lossy(&log), format!("{before}{why}\n"));
    assert_eq!(Pass::room_of(why), "11:31");
    fs::remove_dir_all(&tools).unwrap();
}

#[test]
fn two_quiet_looks_while_shut_write_no_wait_line() {
    let tools = std::env::temp_dir().join(format!("prw-gate-quiet-{}", std::process::id()));
    let state = DevHome::of(&tools).join("state");
    fs::create_dir_all(&state).unwrap();
    fs::write(state.join("gate.json"), r#"{"mode":"week"}"#).unwrap();
    fs::write(state.join("gate-held.json"), r#"{"until":"4102444800"}"#).unwrap();
    for _ in 0..2 {
        assert!(!GateAsk::has_room_quiet_with(
            &tools,
            "dig",
            &mut |_| {},
            &|_| json!({}),
            &|_, _| Err(Error::Failed(
                "Build waits for room: the week is 91% used. Room about 11:31".into()
            )),
        ));
    }
    let log = fs::read_to_string(state.join("queue.log")).unwrap_or_default();
    assert!(!log.contains("Build waits for room"), "{log}");
    fs::remove_dir_all(&tools).unwrap();
}
