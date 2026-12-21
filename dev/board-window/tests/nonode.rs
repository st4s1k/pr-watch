use crate::common;
use common::Case;
use prw_dev::live;
use prw_dev::reader::{Kept, MomentEnv};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::Command;

#[test]
fn the_window_reads_the_board_with_no_node() {
    let case = Case::new("day");
    let given: BTreeMap<&str, PathBuf> = case.env().into_iter().collect();
    for name in ["PRW_PLAN", "HOME", "PR_WATCH_WORK"] {
        std::env::set_var(name, &given[name]);
    }
    std::env::remove_var("CLAUDE_CONFIG_DIR");
    std::env::set_var("PATH", "/usr/bin:/bin");
    let env = MomentEnv {
        home: given["HOME"].clone(),
        claude: given["HOME"].join(".claude"),
        config: given["HOME"].clone(),
        ps: Some(given["PRW_PS"].clone()),
        panes: Some(given["PRW_PANES"].clone()),
        now: Some(given["PRW_NOW"].to_string_lossy().into_owned()),
    };
    assert!(
        Command::new("node").arg("--version").output().is_err(),
        "node is on the PATH"
    );
    let read =
        live::read_from(case.path(), &mut Kept::default(), &env).expect("a read with no node");
    for lane in ["queue", "bugs", "testfix", "tools", "refactor"] {
        let l = read.lane(lane).unwrap();
        assert!(l.runner.is_ok(), "{lane}'s runner: {:?}", l.runner);
    }
    assert!(read.lane("queue").unwrap().runner.as_ref().unwrap().running);
    assert_eq!(read.lane("bugs").unwrap().queue.rows.len(), 12);
    assert_eq!(read.now, "16:08");
    assert!(!read.usage.gate.keep_day.is_nan());
}
