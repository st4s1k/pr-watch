use prw_dev::session::cloudstart::{CloudStart, StartEnd};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

fn stub(name: &str, body: &str) -> (PathBuf, PathBuf) {
    let dir = std::env::temp_dir().join(format!("cloudstart-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let claude = dir.join("claude");
    std::fs::write(&claude, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(&claude, std::fs::Permissions::from_mode(0o755)).unwrap();
    (dir, claude)
}

fn run(name: &str, body: &str, limit: Duration) -> CloudStart {
    let (dir, claude) = stub(name, body);
    let start = CloudStart::run(&claude, "TASK", &dir, limit);
    std::fs::remove_dir_all(&dir).unwrap();
    start
}

const NEEDS_TTY: &str = r"if [ -t 1 ]; then printf '\033[?25hCreated cloud session: Ready\r\nView: https://claude.ai/code/session_01AB?from=cli&m=0\r\n\033[?25h'; else echo 'Error: --cloud requires an interactive terminal.' >&2; exit 1; fi";

#[test]
#[cfg_attr(
    not(target_os = "macos"),
    ignore = "macOS only: script is the BSD one, claude --cloud runs only on the Mac"
)]
fn the_start_runs_claude_on_a_terminal_and_keeps_its_words_without_escapes() {
    let start = run("tty", NEEDS_TTY, Duration::from_secs(20));
    assert_eq!(start.ended, StartEnd::Exit(0));
    assert_eq!(
        start.said,
        "Created cloud session: Ready\nView: https://claude.ai/code/session_01AB?from=cli&m=0\n"
    );
}

#[test]
#[cfg_attr(
    not(target_os = "macos"),
    ignore = "macOS only: script is the BSD one, claude --cloud runs only on the Mac"
)]
fn a_failed_start_keeps_the_exit_and_both_streams() {
    let start = run(
        "fail",
        "echo out; echo problem >&2; exit 3",
        Duration::from_secs(20),
    );
    assert_eq!(start.ended, StartEnd::Exit(3));
    assert_eq!(start.words(), "out / problem (exit 3)");
}

#[test]
#[cfg_attr(
    not(target_os = "macos"),
    ignore = "macOS only: script is the BSD one, claude --cloud runs only on the Mac"
)]
fn a_start_over_the_limit_is_killed_and_says_it_timed_out() {
    let start = run("slow", "sleep 30", Duration::from_secs(1));
    assert_eq!(start.ended, StartEnd::TimedOut(1));
    assert_eq!(start.words(), "timed out after 1 s, no output");
}

#[test]
#[cfg_attr(
    not(target_os = "macos"),
    ignore = "macOS only: script is the BSD one, claude --cloud runs only on the Mac"
)]
fn a_program_that_cannot_run_says_why() {
    let start = CloudStart::run(
        Path::new("/nonexistent/claude"),
        "TASK",
        Path::new("/tmp"),
        Duration::from_secs(5),
    );
    assert_eq!(start.ended, StartEnd::Exit(1));
    assert!(
        start.words().contains("/nonexistent/claude"),
        "{}",
        start.words()
    );
}

#[test]
fn the_words_are_the_first_lines_trimmed_and_cut() {
    let long = format!("a\n\n  b  \nc\nd\n{}", "x".repeat(400));
    let start = CloudStart::said(&long);
    assert_eq!(start.words(), "a / b / c");
    let wide = CloudStart::said(&"y".repeat(400)).words();
    assert_eq!(wide.chars().count(), 300);
}

#[test]
fn only_an_output_naming_the_github_app_asks_for_it() {
    assert!(CloudStart::said("the Claude GitHub App is missing").names_app());
    assert!(!CloudStart::said("Uploading a bundle").names_app());
    assert!(!CloudStart::said("").names_app());
}
