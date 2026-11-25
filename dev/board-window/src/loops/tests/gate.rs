use super::GateAsk;
use crate::cmds::devhome::DevHome;
use crate::loops::pass::Pass;
use std::fs;

#[test]
fn a_waits_words_reach_queue_log_as_the_loop_reads_them() {
    let tools = std::env::temp_dir().join(format!("prw-gate-wait-{}", std::process::id()));
    fs::create_dir_all(DevHome::of(&tools).join("state")).unwrap();
    let before = "2026-11-12 02:10 [bugs] started\n";
    fs::write(DevHome::of(&tools).join("state/queue.log"), before).unwrap();
    let why = "Build waits for room: the week is 91% used. Room about 11:31";
    GateAsk::log_wait(&tools, why);
    let log = fs::read(DevHome::of(&tools).join("state/queue.log")).unwrap();
    assert_eq!(String::from_utf8_lossy(&log), format!("{before}{why}\n"));
    assert_eq!(Pass::room_after(&log, before.len() as u64), "11:31");
    fs::remove_dir_all(&tools).unwrap();
}
