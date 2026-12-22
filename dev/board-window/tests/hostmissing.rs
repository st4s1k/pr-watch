use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

const MISSING: &str = "pr-watch-session is missing: prw-dev run setup board installs it\n";

struct NoHost {
    top: PathBuf,
}

struct Ran {
    code: Option<i32>,
    out: String,
    err: String,
}

impl NoHost {
    fn new(name: &str) -> NoHost {
        let top = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("hostmissing-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&top);
        for dir in ["bin", "path", "home", "tools/state"] {
            fs::create_dir_all(top.join(dir)).unwrap();
        }
        fs::hard_link(env!("CARGO_BIN_EXE_prw-dev"), top.join("bin/prw-dev")).unwrap();
        let tmux = top.join("path/tmux");
        let called = top.join("tmux-called");
        fs::write(
            &tmux,
            format!("#!/bin/sh\necho \"$*\" >> '{}'\n", called.display()),
        )
        .unwrap();
        fs::set_permissions(&tmux, fs::Permissions::from_mode(0o755)).unwrap();
        NoHost { top }
    }

    fn run(&self, words: &[&str]) -> Ran {
        let out = Command::new(self.top.join("bin/prw-dev"))
            .arg("run")
            .args(words)
            .env("PR_WATCH_TOOLS", self.top.join("tools"))
            .env("HOME", self.top.join("home"))
            .env("PR_WATCH_DEV_HOME", self.top.join("home/dev"))
            .env(
                "PATH",
                format!("{}:/usr/bin:/bin", self.top.join("path").display()),
            )
            .output()
            .unwrap();
        Ran {
            code: out.status.code(),
            out: String::from_utf8(out.stdout).unwrap(),
            err: String::from_utf8(out.stderr).unwrap(),
        }
    }

    fn names_the_missing_program(&self, words: &[&str]) {
        let ran = self.run(words);
        assert_eq!(
            (ran.code, ran.out.as_str(), ran.err.as_str()),
            (Some(1), "", MISSING),
            "{words:?}"
        );
        let called = fs::read_to_string(self.top.join("tmux-called")).unwrap_or_default();
        assert_eq!(called, "", "{words:?} called tmux");
    }
}

impl Drop for NoHost {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.top);
    }
}

#[test]
fn a_command_that_needs_the_sessions_names_the_missing_host_and_calls_no_tmux() {
    let world = NoHost::new("commands");
    for words in [
        &["status"][..],
        &["start"],
        &["start-bugs"],
        &["restart"],
        &["stop"],
        &["stop-all", "now"],
        &["health"],
        &["watch"],
        &["restart-session", "pr-watch-health", "true"],
        &["groom-check", "start"],
        &["dig", "start"],
        &["docsweep", "start"],
        &["optimizer", "start"],
    ] {
        world.names_the_missing_program(words);
    }
    assert!(
        !world.top.join("tools/state/STOPPED").exists(),
        "a Stop that could not end anything leaves no mark"
    );
}

#[test]
fn a_read_of_the_sessions_is_an_error_when_the_host_is_missing() {
    let world = NoHost::new("reads");
    for words in [
        &["screen", "pr-watch-queue"][..],
        &["attach", "pr-watch-queue"],
        &["groom-check", "tick"],
        &["groom-check", "tend"],
    ] {
        world.names_the_missing_program(words);
    }
}

#[test]
fn a_test_run_that_needs_the_missing_host_is_skipped_with_its_reason() {
    let world = NoHost::new("tests");
    let folder = world.top.display().to_string();
    for (words, system) in [
        (&["linux-test", folder.as_str()][..], "Linux"),
        (&["windows-test", folder.as_str(), "test(a)"], "Windows"),
    ] {
        let ran = world.run(words);
        assert_eq!(
            (ran.code, ran.out),
            (Some(1), format!("{system}: skipped, {MISSING}")),
            "{}",
            ran.err
        );
    }
    assert!(!world.top.join("tmux-called").exists());
}

#[test]
fn a_pause_and_a_stop_of_one_runner_need_no_host() {
    let world = NoHost::new("pause");
    for (words, said) in [
        (&["pause", "bugs"][..], "the bug runner paused\n"),
        (
            &["stop-bugs"],
            "the bug runner stops after the item it runs now\n",
        ),
    ] {
        let ran = world.run(words);
        assert_eq!((ran.code, ran.out.as_str()), (Some(0), said), "{}", ran.err);
    }
}
