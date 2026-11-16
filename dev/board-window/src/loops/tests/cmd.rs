use super::LoopCmd;
use std::panic::catch_unwind;

#[test]
fn a_panic_is_said_in_one_line() {
    let long = catch_unwind(|| panic!("{}\nmore", "x".repeat(300))).unwrap_err();
    assert_eq!(LoopCmd::panic_line(long.as_ref()), "x".repeat(200));
    let plain = catch_unwind(|| panic!("no worktree")).unwrap_err();
    assert_eq!(LoopCmd::panic_line(plain.as_ref()), "no worktree");
}
