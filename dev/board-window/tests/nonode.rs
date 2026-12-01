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
        assert!(
            read["runners"][lane]["Ok"].is_object(),
            "{lane}'s runner: {}",
            read["runners"][lane]
        );
        assert!(read["queues"][lane]["rows"].is_array(), "{lane}'s queue");
    }
    assert_eq!(read["runners"]["queue"]["Ok"]["running"], true);
    assert_eq!(
        read["queues"]["bugs"]["rows"].as_array().map(Vec::len),
        Some(12)
    );
    assert_eq!(read["now"], "16:08");
    assert!(
        read["usage"]["gate"].is_object(),
        "the usage: {}",
        read["usage"]
    );
}
