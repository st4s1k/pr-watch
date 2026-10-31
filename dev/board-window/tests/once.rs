// One devboard window at a time: the lock in state/ is held while a window runs. A second start opens nothing and asks
// the open one to come to the front; a lock nobody holds is taken; a restart's new window waits for the old one. The
// library only, never the program, so no window opens.
use board_window::once::{start, Start, ALREADY};
use std::path::{Path, PathBuf};
use std::time::Duration;

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("once-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("state")).unwrap();
    dir
}

fn opened(s: Start) -> Option<std::fs::File> {
    match s {
        Start::Open(file) => file,
        Start::Front => panic!("a window should open"),
    }
}

fn front(tools: &Path) -> PathBuf {
    tools.join("state").join("board-window.front")
}

#[test]
fn a_second_start_while_one_runs_opens_nothing() {
    let t = folder("second");
    let _first = opened(start(&t, false));
    assert!(!front(&t).exists());
    assert!(matches!(start(&t, false), Start::Front));
    assert!(front(&t).exists(), "the open window was not asked to come forward");
    assert_eq!(ALREADY, "The devboard is already open: brought it to the front.");
    let _ = std::fs::remove_dir_all(&t);
}

#[test]
fn a_start_after_the_first_ended_opens() {
    let t = folder("after");
    drop(opened(start(&t, false)));
    let _again = opened(start(&t, false));
    let _ = std::fs::remove_dir_all(&t);
}

#[test]
fn a_stale_lock_is_taken() {
    let t = folder("stale");
    std::fs::write(t.join("state").join("board-window.lock"), "99999").unwrap();
    let _now = opened(start(&t, false));
    let _ = std::fs::remove_dir_all(&t);
}

#[test]
fn restarts_swap_ends_with_one_window() {
    let t = folder("swap");
    let old = opened(start(&t, false));
    let waiting = {
        let t = t.clone();
        std::thread::spawn(move || opened(start(&t, true)))
    };
    std::thread::sleep(Duration::from_millis(200));
    drop(old);
    let new = waiting.join().unwrap();
    assert!(matches!(start(&t, false), Start::Front), "two windows are open");
    drop(new);
    let _ = std::fs::remove_dir_all(&t);
}
