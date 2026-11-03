// The window's Restart to update, the parts that need no window: which built commit is older than main's newest
// program commit (a temp git repo, no network), the pid file only its own window removes, and the place a restart hands
// over. No window opens.
use board_window::restart::{due, handed, let_go, Restart};
use board_window::stamp::older;
use eframe::egui::{pos2, vec2};
use std::path::Path;
use std::process::Command;

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@t"])
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .expect("git runs");
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// Commits `file` with `text` in `dir`; the commit's id
fn commit(dir: &Path, file: &str, text: &str) -> String {
    let path = dir.join(file);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, text).unwrap();
    git(dir, &["add", "."]);
    git(dir, &["commit", "-q", "-m", file]);
    git(dir, &["rev-parse", "HEAD"])
}

#[test]
fn the_built_commit_is_older_only_when_main_has_newer_program_code() {
    let dir = std::env::temp_dir().join(format!("restart-stamp-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "-q", "-b", "main"]);
    let a = commit(&dir, "src/a.rs", "a");
    assert!(!older(&dir, Some(&a)), "main's newest is the built one");
    let b = commit(&dir, "src/a.rs", "b");
    assert!(older(&dir, Some(&a)), "main has newer program code");
    assert!(!older(&dir, Some(&b)));
    commit(&dir, "tests/x.rs", "x");
    assert!(!older(&dir, Some(&b)), "a commit that only changes tests offers no restart");
    assert!(older(&dir, Some(&a)));
    git(&dir, &["checkout", "-q", "-b", "side", &b]);
    let d = commit(&dir, "src/a.rs", "d");
    git(&dir, &["checkout", "-q", "main"]);
    assert!(!older(&dir, Some(&d)), "a commit off main is not older");
    assert!(!older(&dir, None), "no stamp, no button");
    assert!(!older(&dir, Some(&"0".repeat(40))), "a commit git cannot place, no button");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn let_go_keeps_another_windows_pid() {
    let dir = std::env::temp_dir().join(format!("restart-pid-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("board-window.pid");
    std::fs::write(&file, "222").unwrap();
    let_go(&file, 111);
    assert!(file.exists(), "another window's pid was removed");
    let_go(&file, 222);
    assert!(!file.exists(), "its own pid stayed");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn handed_reads_size_and_place() {
    assert_eq!(handed(Some("10,20,1100,900")), Some((pos2(10.0, 20.0), vec2(1100.0, 900.0))));
    assert_eq!(handed(Some("x")), None);
    assert_eq!(handed(None), None);
}

#[test]
fn the_restart_starts_only_on_newer_code_with_no_popup_open() {
    let fresh = Restart::default();
    assert!(due(true, &fresh, false));
    assert!(!due(true, &fresh, true), "a popup is open");
    assert!(!due(false, &fresh, false), "the code is not newer");
    assert!(!due(true, &Restart { building: true, ..Default::default() }, false));
    assert!(!due(true, &Restart { closed: true, ..Default::default() }, false));
    assert!(!due(true, &Restart { tried: true, ..Default::default() }, false), "once per window");
}
