// The window's Restart to update, the parts that need no window: which built commit is older than main's newest
// program commit (a temp git repo, no network), the pid file only its own window removes, and the place a restart hands
// over. No window opens.
use prw_dev::restart::{can_update, due, handed, let_go, rebuild, Restart};
use prw_dev::stamp::Stamp;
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
    assert!(!Stamp::older(&dir, Some(&a)), "main's newest is the built one");
    let b = commit(&dir, "src/a.rs", "b");
    assert!(Stamp::older(&dir, Some(&a)), "main has newer program code");
    assert!(!Stamp::older(&dir, Some(&b)));
    commit(&dir, "tests/x.rs", "x");
    assert!(!Stamp::older(&dir, Some(&b)), "a commit that only changes tests offers no restart");
    assert!(Stamp::older(&dir, Some(&a)));
    git(&dir, &["checkout", "-q", "-b", "side", &b]);
    let d = commit(&dir, "src/a.rs", "d");
    git(&dir, &["checkout", "-q", "main"]);
    assert!(!Stamp::older(&dir, Some(&d)), "a commit off main is not older");
    assert!(!Stamp::older(&dir, None), "no stamp, no button");
    assert!(!Stamp::older(&dir, Some(&"0".repeat(40))), "a commit git cannot place, no button");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_built_commit_rebased_off_main_is_older() {
    let dir = std::env::temp_dir().join(format!("restart-rebased-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "-q", "-b", "main"]);
    let a = commit(&dir, "src/a.rs", "a");
    let built = commit(&dir, "src/b.rs", "b");
    git(&dir, &["checkout", "-q", "-B", "main", &a]);
    commit(&dir, "src/c.rs", "c");
    git(&dir, &["cherry-pick", &built]);
    assert!(Stamp::older(&dir, Some(&built)), "a rebased-away build offered no restart");
    commit(&dir, "src/a.rs", "again");
    assert!(Stamp::older(&dir, Some(&built)));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn let_go_keeps_another_windows_pid() {
    let dir = std::env::temp_dir().join(format!("restart-pid-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("prw-dev.pid");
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
    assert!(due(true, true, &fresh, false));
    assert!(!due(true, true, &fresh, true), "a popup is open");
    assert!(!due(false, true, &fresh, false), "the code is not newer");
    assert!(!due(true, false, &fresh, false), "Auto-update is off");
    assert!(!due(true, true, &Restart { building: true, ..Default::default() }, false));
    assert!(!due(true, true, &Restart { closed: true, ..Default::default() }, false));
    assert!(!due(true, true, &Restart { tried: true, ..Default::default() }, false), "once per window");
}

/// A repo shaped as the real one (the crate in dev/board-window); its crate folder
fn repo(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "-q", "-b", "main"]);
    dir
}

/// Commits all of `files` at once, each under the crate folder unless it starts with "/"
fn commit_all(dir: &Path, files: &[&str]) -> String {
    for f in files {
        let path = dir.join(f.trim_start_matches('/'));
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let old = std::fs::read_to_string(&path).unwrap_or_default();
        std::fs::write(&path, format!("{old}x")).unwrap();
    }
    git(dir, &["add", "."]);
    git(dir, &["commit", "-q", "-m", &files.join(" ")]);
    git(dir, &["rev-parse", "HEAD"])
}

const CRATE: &str = "dev/board-window";

#[test]
fn a_commit_of_only_dev_commands_offers_no_restart() {
    let dir = repo("restart-quiet");
    let krate = dir.join(CRATE);
    let built = commit_all(&dir, &["dev/board-window/src/lib.rs", "dev/board-window/src/notes.rs"]);
    // e750b1079: the topics command, its test, the setup script, its test and a decision
    commit_all(&dir, &[
        "DECISIONS.md",
        "dev/board-window/src/topics.rs",
        "dev/board-window/tests/topics.rs",
        "dev/runner/ts/tests/setup.test.mjs",
        "dev/setup.sh",
    ]);
    assert!(!Stamp::older(&krate, Some(&built)), "a topics-only commit offered a restart");
    // each other command-only file: the guard and its hooks, away, a moved command, the groom check
    for file in [
        "src/guard.rs", "src/away.rs", "src/held.rs", "src/settle.rs",
        "src/bin/dev-guard.rs", "src/cmds/endsession.rs", "src/cmds/gateset.rs",
        "src/cmds/lanemark.rs", "src/cmds/overlap.rs", "src/cmds/setsetting.rs", "src/cmds/switches.rs",
        "src/cmds/groomcheck/checks.rs", "src/cmds/devsetup/mod.rs",
    ] {
        commit_all(&dir, &[&format!("{CRATE}/{file}")]);
        assert!(!Stamp::older(&krate, Some(&built)), "{file} offered a restart");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_commit_of_window_code_still_offers_a_restart() {
    let dir = repo("restart-window");
    let krate = dir.join(CRATE);
    let mut built = commit_all(&dir, &["dev/board-window/src/lib.rs"]);
    for file in [
        "src/notes.rs", "src/reader/usage.rs", "src/cmds/mod.rs", "src/cmds/files.rs", "src/cmds/usage/figures.rs",
        "src/cmds/restart.rs", "src/stamp.rs", "src/main.rs", "assets/a.png", "fixtures/a.json", "Cargo.toml", "Cargo.lock",
    ] {
        commit_all(&dir, &[&format!("{CRATE}/{file}")]);
        assert!(Stamp::older(&krate, Some(&built)), "{file} offered no restart");
        built = git(&dir, &["rev-parse", "HEAD"]);
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_command_only_commit_builds_quietly_once_and_a_window_one_leaves_the_build_to_the_restart() {
    let dir = repo("restart-rebuild");
    let krate = dir.join(CRATE);
    let built = commit_all(&dir, &["dev/board-window/src/lib.rs"]);
    let mut last = None;
    let mut builds = 0;
    let mut go = |last: &mut Option<String>, newer: bool| rebuild(&krate, newer, last, || { builds += 1; Ok(()) });
    assert_eq!(go(&mut last, false), None);
    assert_eq!(last.as_deref(), Some(built.as_str()), "the first check builds, as a window start finds the program stale");
    assert_eq!(go(&mut last, false), None);
    let topics = commit_all(&dir, &["dev/board-window/src/topics.rs"]);
    go(&mut last, false);
    assert_eq!(last.as_deref(), Some(topics.as_str()));
    go(&mut last, false);
    commit_all(&dir, &["dev/board-window/src/notes.rs"]);
    go(&mut last, true);
    assert_eq!(last.as_deref(), Some(topics.as_str()), "a window with newer code built; the restart builds");
    assert_eq!(builds, 2, "one build for the first check, one for the topics commit");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_failed_quiet_build_is_told_once_and_not_repeated_for_the_same_commit() {
    let dir = repo("restart-rebuild-fail");
    let krate = dir.join(CRATE);
    let built = commit_all(&dir, &["dev/board-window/src/lib.rs"]);
    let mut last = None;
    let said = rebuild(&krate, false, &mut last, || Err(prw_dev::Error::Failed("error: no".into())));
    assert_eq!(said.as_deref(), Some("error: no"));
    assert_eq!(last.as_deref(), Some(built.as_str()));
    assert_eq!(rebuild(&krate, false, &mut last, || panic!("built the same commit again")), None);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_update_button_works_only_when_it_should() {
    let fresh = Restart::default();
    let failed = Restart { failed: true, ..Default::default() };
    assert!(!can_update(true, true, &fresh), "ticked with newer code: it restarts by itself");
    assert!(can_update(true, true, &failed), "ticked after a failed build");
    assert!(can_update(true, false, &fresh), "unticked with newer code");
    assert!(!can_update(false, true, &fresh), "nothing waiting, ticked");
    assert!(!can_update(false, false, &fresh), "nothing waiting, unticked");
    assert!(!can_update(true, false, &Restart { building: true, ..Default::default() }), "it builds");
}
