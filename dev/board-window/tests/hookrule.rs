// run-queue.sh's rules: it hands every command to the Rust program (`prw-dev run <words>`) and builds it first. The
// hook-like commands (screenguard, session-size-reminder, changelog-merge, ratchet-merge) run on every prompt, command or
// replay, so they never build a program that is there; with no program and a build that fails they exit 1, never 2 (2 from
// the screenguard hook refuses every Bash call of every runner session). A made-up tools folder, a fake program and a fake
// cargo: nothing real is built or started.
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

const PROGRAM: &str = "board-window/target/release/prw-dev";
const HOOKS: [&str; 4] = ["screenguard", "session-size-reminder", "changelog-merge", "ratchet-merge"];

fn script(path: &Path, body: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, format!("#!/bin/sh\n{body}\n")).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

/// A tools folder holding run-queue.sh alone, and a home whose cargo is `cargo`
fn world(name: &str, cargo: &str) -> (PathBuf, PathBuf) {
    let top = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("hookrule-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&top);
    let (tools, home) = (top.join("tools"), top.join("home"));
    let real = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    fs::create_dir_all(&tools).unwrap();
    fs::copy(real.join("run-queue.sh"), tools.join("run-queue.sh")).unwrap();
    script(&home.join(".cargo/bin/cargo"), cargo);
    (tools, home)
}

/// run-queue.sh with one word: its exit status, what it printed and what it said
fn run(tools: &Path, home: &Path, word: &str) -> (Option<i32>, String, String) {
    let out = Command::new("/bin/bash").arg(tools.join("run-queue.sh")).arg(word).env("HOME", home).output().unwrap();
    (out.status.code(), String::from_utf8_lossy(&out.stdout).trim().to_string(), String::from_utf8_lossy(&out.stderr).to_string())
}

fn build_log(tools: &Path) -> String {
    fs::read_to_string(tools.join("state/prw-dev.log")).unwrap_or_default()
}

#[test]
fn a_hook_never_builds_a_program_that_is_there() {
    let (tools, home) = world("there", "echo built; exit 1");
    script(&tools.join(PROGRAM), "echo \"ran $*\"; exit 7");
    let (code, printed, said) = run(&tools, &home, "screenguard");
    assert_eq!(code, Some(7), "{said}");
    assert_eq!(printed, "ran run screenguard");
    assert_eq!(build_log(&tools), "", "no build ran");
}

#[test]
fn a_hook_with_no_program_and_a_failed_build_exits_1_never_2() {
    let (tools, home) = world("none", "exit 1");
    for word in HOOKS {
        let (code, _, said) = run(&tools, &home, word);
        assert_eq!(code, Some(1), "{word}: {said}");
        assert!(said.contains("did not build"), "{word}: {said}");
    }
}

#[test]
fn any_other_name_builds_first_and_runs_the_program() {
    let (tools, home) = world("other", "echo cargo ran");
    script(&tools.join(PROGRAM), "echo \"ran $* in $PR_WATCH_TOOLS\"; exit 7");
    let (code, printed, said) = run(&tools, &home, "loop");
    assert_eq!(code, Some(7), "{said}");
    assert_eq!(printed, format!("ran run loop in {}", tools.display()));
    assert_eq!(build_log(&tools), "cargo ran\n");
}

#[test]
fn a_failed_build_still_runs_the_program_that_is_there_and_exits_1_with_none() {
    let (tools, home) = world("broken", "exit 1");
    let (code, _, said) = run(&tools, &home, "loop");
    assert_eq!(code, Some(1), "no program: {said}");
    script(&tools.join(PROGRAM), "echo \"ran $*\"; exit 7");
    let (code, printed, said) = run(&tools, &home, "loop"); // a commit that does not compile stops no runner
    assert_eq!((code, printed.as_str()), (Some(7), "ran run loop"), "{said}");
    assert!(said.contains("did not build"), "{said}");
}
