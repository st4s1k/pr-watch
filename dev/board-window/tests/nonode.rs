// The window's read starts no node (the item "/progress is a Rust command", part 15): with node taken off the PATH, the read of the
// saved state folder of a normal day (tests/progress/day) is a board, with its runners, queues and usage. Its own file: it
// changes the PATH of its process.
mod common;
use common::Case;
use prw_dev::live;
use prw_dev::reader::Kept;
use std::process::Command;

#[test]
fn the_window_reads_the_board_with_no_node() {
    let case = Case::new("day");
    for (name, value) in case.env() {
        std::env::set_var(name, value); // the clock, ps, tmux's panes and Claude's home stand in for the Mac
    }
    std::env::remove_var("CLAUDE_CONFIG_DIR");
    std::env::set_var("PATH", "/usr/bin:/bin"); // git, ps and bash; no node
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
