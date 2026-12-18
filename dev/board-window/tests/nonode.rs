use crate::common;
use common::Case;
use prw_dev::live;
use prw_dev::reader::Kept;
use std::process::Command;

#[test]
fn the_window_reads_the_board_with_no_node() {
    let case = Case::new("day");
    for (name, value) in case.env() {
        std::env::set_var(name, value);
    }
    std::env::remove_var("CLAUDE_CONFIG_DIR");
    std::env::set_var("PATH", "/usr/bin:/bin");
    assert!(
        Command::new("node").arg("--version").output().is_err(),
        "node is on the PATH"
    );
    let read = live::read(case.path(), &mut Kept::default()).expect("a read with no node");
    for lane in ["queue", "bugs", "testfix", "tools", "refactor"] {
        let l = read.lane(lane).unwrap();
        assert!(l.runner.is_ok(), "{lane}'s runner: {:?}", l.runner);
    }
    assert!(read.lane("queue").unwrap().runner.as_ref().unwrap().running);
    assert_eq!(read.lane("bugs").unwrap().queue.rows.len(), 12);
    assert_eq!(read.now, "16:08");
    assert!(!read.usage.gate.keep_day.is_nan());
}
