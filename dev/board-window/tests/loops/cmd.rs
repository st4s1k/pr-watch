use prw_dev::loops::cmd::LoopCmd;
use prw_dev::standing::{scope, Stage, Standing, Stop};
use std::panic::catch_unwind;

#[test]
fn a_panic_is_said_in_one_line() {
    let long = catch_unwind(|| panic!("{}\nmore", "x".repeat(300))).unwrap_err();
    assert_eq!(LoopCmd::panic_line(long.as_ref()), "x".repeat(200));
    let plain = catch_unwind(|| panic!("no worktree")).unwrap_err();
    assert_eq!(LoopCmd::panic_line(plain.as_ref()), "no worktree");
}

#[test]
fn a_panicking_loop_records_error_stop_in_standing() {
    let dir = std::env::temp_dir().join(format!("prw-loop-panic-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let path = dir.join("state/standing-queue.json");
    let standing = Standing::new("queue", "queue", Stage::Build, 100);
    standing.write(&path).unwrap();
    let _guard = scope(path.clone(), false);
    let code = LoopCmd::exit_of(&dir, || panic!("boom"), || {});
    assert_eq!(code, 1);
    assert_eq!(Standing::read(&path).unwrap().stop, Some(Stop::Error));
    let _ = std::fs::remove_dir_all(&dir);
}
