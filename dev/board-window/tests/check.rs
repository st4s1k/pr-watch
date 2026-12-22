use prw_dev::cmds::check::Check;
use prw_dev::ship::process::Process;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime};

const NPM: &str = r#"#!/bin/bash
echo "npm $*" >> "$CALLS"
case "$1" in
  view) [ -n "${OFFLINE:-}" ] && exit 1; echo "$LATEST" ;;
  install) echo "${3#typescript@}" > "$BIN/version" ;;
esac
"#;
const TSC: &str = r#"#!/bin/bash
echo "tsc $*" >> "$CALLS"
[ "$1" = --version ] && { echo "Version $(cat "$BIN/version")"; exit 0; }
[ -n "${TYPE_ERROR:-}" ] && [[ "$*" == *"$TYPE_ERROR"* ]] && { echo "hooks/x.ts(1,1): error TS2322: no"; exit 1; }
exit 0
"#;
const CLAUDE: &str = r#"#!/bin/bash
echo "claude $*" >> "$CALLS"
if [ -n "${LEAVE:-}" ]; then
  (cd "$TMPDIR" && exec sleep 60) >/dev/null 2>&1 &
  echo $! >> "$LEAVE"
  [ -p "$TMPDIR/loop" ] || mkfifo "$TMPDIR/loop"
  /bin/bash -c 'read -t 60 _ <> "$0"' "$TMPDIR/loop" >/dev/null 2>&1 &
  echo $! >> "$LEAVE"
  sleep 0.3
fi
[ -n "${LEAVE_DIR:-}" ] && { mkdir -p "$TMPDIR/left-x"; : > "$TMPDIR/left-x/state.json"; }
[ -n "${NODE_CACHE:-}" ] && { mkdir -p "$TMPDIR/node-compile-cache"; : > "$TMPDIR/node-compile-cache/x"; }
exit 0
"#;
const CARGO: &str = r#"#!/bin/bash
echo "cargo $*" >> "$CALLS"
[ -d "$HOME/.cargo/prw-test.lock" ] && echo held >> "$CALLS.slot"
if [ -n "${FAIL_GUARD:-}" ]; then
  case "$*" in
    *"-p codeguard"*) echo "guard failed"; exit 1 ;;
  esac
fi
if [ -n "${ZERO_GUARD:-}" ]; then
  case "$*" in
    *"-p codeguard"*) echo "no tests to run"; exit 4 ;;
  esac
fi
if [ -n "${FAIL_TICKETBOARD:-}" ]; then
  case "$*" in
    *"ticketboard/crates/ticketboard/Cargo.toml"*) echo "ticketboard failed"; exit 1 ;;
  esac
fi
if [ -n "${LINT:-}" ] && [ "$1" = clippy ]; then echo "$LINT"; exit 0; fi
if [ -n "${DAY_FIXTURE:-}" ] && [ "$1" = nextest ]; then : > "$TMPDIR/prw-day-fixture-123.json"; fi
if [ -n "${DAY_REPO:-}" ] && [ "$1" = nextest ]; then mkdir -p "$TMPDIR/prw-day-repo-123"; fi
[ -n "${FLAKE:-}" ] || exit 0
case "$*" in
  *--doc*) exit 0 ;;
  *" -E "*) echo "$*" >> "$FLAKE"; [ -z "${AGAIN:-}" ] && exit 0 ;;
esac
echo "        FAIL [   0.1s] prw-dev::live a_flake"
exit 1
"#;

fn write(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_default()
}

fn names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

fn alive(pid: i32) -> bool {
    unsafe { libc::kill(pid, 0) == 0 }
}

struct Made {
    root: PathBuf,
    settle: PathBuf,
    ticketboard: PathBuf,
    bin: PathBuf,
    tmp: PathBuf,
    calls: PathBuf,
    mark: PathBuf,
    flaky: PathBuf,
}

struct Ran {
    code: Option<i32>,
    out: String,
    calls: Vec<String>,
}

fn made(name: &str) -> Made {
    let top =
        Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("check-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&top);
    let root = top.join("dev");
    let m = Made {
        settle: root.join("settle-mod"),
        ticketboard: root.join("ticketboard/ticketboard"),
        bin: root.join("bin"),
        tmp: top.join("tmp"),
        calls: root.join("calls.log"),
        mark: root.join("state/.tsc-updated"),
        flaky: top.join("flaky.log"),
        root,
    };
    write(&top.join("strings.txt"), "zorblax\n");
    let init = Command::new("git")
        .arg("-C")
        .arg(&top)
        .args(["init", "-q"])
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .status()
        .unwrap();
    assert!(init.success());
    for (name, text) in [
        ("npm", NPM),
        ("tsc", TSC),
        ("claude", CLAUDE),
        ("cargo", CARGO),
    ] {
        write(&m.bin.join(name), text);
    }
    for script in [
        m.bin.join("npm"),
        m.bin.join("tsc"),
        m.bin.join("claude"),
        m.bin.join("cargo"),
    ] {
        fs::set_permissions(script, fs::Permissions::from_mode(0o755)).unwrap();
    }
    write(&m.bin.join("version"), "7.0.2\n");
    fs::create_dir_all(&m.tmp).unwrap();
    m
}

impl Made {
    fn run(&self, args: &[&str], env: &[(&str, &str)]) -> Ran {
        let _ = fs::remove_file(&self.calls);
        let mut check = Command::new(env!("CARGO_BIN_EXE_prw-dev"));
        for (key, _) in std::env::vars().filter(|(key, _)| key.starts_with("GIT_")) {
            check.env_remove(key);
        }
        let path = format!(
            "{}:{}",
            self.bin.display(),
            std::env::var("PATH").unwrap_or_default()
        );
        check
            .args(["run", "check"])
            .args(args)
            .env("PR_WATCH_TOOLS", &self.root)
            .env("PATH", path)
            .env("BIN", &self.bin);
        check.env("PRW_STRINGS_FILE", self.root.join("../strings.txt"));
        check
            .env("CALLS", &self.calls)
            .env("LATEST", "7.0.2")
            .env("TMPDIR", &self.tmp)
            .env("CARGO", self.bin.join("cargo"));
        check
            .env("PRW_FLAKY_LOG", &self.flaky)
            .env("GIT_CEILING_DIRECTORIES", env!("CARGO_TARGET_TMPDIR"));
        check
            .env("HOME", self.root.join("../home"))
            .env_remove("CARGO_HOME")
            .env_remove("PR_WATCH_DEV_HOME")
            .env_remove(Process::SLOT_HELD);
        let out = check.envs(env.iter().copied()).output().unwrap();
        Ran {
            code: out.status.code(),
            out: String::from_utf8_lossy(&out.stdout).into_owned()
                + &String::from_utf8_lossy(&out.stderr),
            calls: read(&self.calls).lines().map(str::to_string).collect(),
        }
    }

    fn typed(&self) -> [String; 2] {
        [&self.settle, &self.ticketboard]
            .map(|folder| format!("tsc -p {} --noEmit", folder.display()))
    }
}

#[test]
fn every_part_runs_unless_some_are_named() {
    let m = made("parts");
    committed(&m, "dev/scripts/x.sh");
    let root = m.root.display().to_string();
    let [settle_typed, ticketboard_typed] = m.typed();
    let r = m.run(&["--no-update"], &[]);
    assert_eq!(r.code, Some(0), "{}", r.out);
    let calls: Vec<&String> = r
        .calls
        .iter()
        .filter(|line| !line.starts_with("tsc --version"))
        .collect();
    assert_eq!(
        calls,
        [
            &format!("claude plugin test {root}/settle-mod"),
            &settle_typed,
            &ticketboard_typed,
            &format!("claude plugin validate {root}/settle-mod"),
            &format!("cargo test --doc --manifest-path {root}/board-window/Cargo.toml"),
            &format!("cargo nextest run --manifest-path {root}/board-window/Cargo.toml"),
        ]
    );
    assert!(
        r.out.contains("ok    readers\n")
            && r.out
                .ends_with("ALL BOARD CHECKS PASSED (TypeScript 7.0.2)\n"),
        "{}",
        r.out
    );

    let r = m.run(&["--no-update", "runner"], &[]);
    assert_eq!(r.code, Some(2), "{}", r.out);
    assert!(
        r.calls.is_empty() && r.out.starts_with("usage: "),
        "{}",
        r.out
    );
}

#[test]
fn a_type_error_names_its_mod_and_both_mods_are_checked() {
    let m = made("type-error");
    let error = "      hooks/x.ts(1,1): error TS2322: no\n";
    let (settle, ticketboard) = (
        format!("      dev/settle-mod:\n{error}"),
        format!("      dev/ticketboard/ticketboard:\n{error}"),
    );
    let failed = "FAIL  types (TypeScript 7.0.2)\n";
    for (wrong_in, lines) in [
        ("settle-mod", settle.clone()),
        ("ticketboard/ticketboard", ticketboard.clone()),
        ("--noEmit", format!("{settle}{ticketboard}")),
    ] {
        let r = m.run(&["--no-update", "types"], &[("TYPE_ERROR", wrong_in)]);
        assert_eq!(r.code, Some(1), "{}", r.out);
        assert_eq!(r.out, format!("{failed}{lines}FAILED: types\n"));
        assert_eq!(r.calls[..2], m.typed(), "{wrong_in}");
    }
}

#[test]
fn tsc_is_updated_once_a_day_and_never_offline() {
    let m = made("tsc");
    let [typed, _] = m.typed();
    let place = |r: &Ran, call: &str| r.calls.iter().position(|line| line == call);
    let npm = |r: &Ran, start: &str| r.calls.iter().any(|line| line.starts_with(start));

    let r = m.run(&["types"], &[("OFFLINE", "1")]);
    assert_eq!(r.code, Some(0), "{}", r.out);
    assert!(
        !npm(&r, "npm install") && !m.mark.exists(),
        "offline: nothing installed, and the next run looks again"
    );
    assert!(place(&r, &typed).is_some(), "the checks run all the same");

    let r = m.run(&["types"], &[("LATEST", "7.1.0")]);
    assert!(r.out.contains("tsc updated: 7.0.2 -> 7.1.0\n"), "{}", r.out);
    let installed = place(&r, "npm install -g typescript@7.1.0 --silent");
    assert!(
        installed.is_some() && installed < place(&r, &typed),
        "installed before the checks: {:?}",
        r.calls
    );
    assert!(
        r.out
            .ends_with("ALL BOARD CHECKS PASSED (TypeScript 7.1.0)\n"),
        "{}",
        r.out
    );

    let r = m.run(&["types"], &[("LATEST", "7.2.0")]);
    assert!(!npm(&r, "npm"), "{:?}", r.calls);

    let old = SystemTime::now() - Duration::from_hours(48);
    fs::File::options()
        .append(true)
        .open(&m.mark)
        .unwrap()
        .set_modified(old)
        .unwrap();
    let r = m.run(&["types"], &[("LATEST", "7.1.0")]);
    assert!(
        place(
            &r,
            "npm view typescript version --fetch-timeout=10000 --fetch-retries=0"
        )
        .is_some(),
        "{:?}",
        r.calls
    );
    assert!(!npm(&r, "npm install"), "{:?}", r.calls);
    assert!(
        fs::metadata(&m.mark).unwrap().modified().unwrap() > old + Duration::from_hours(24),
        "the mark is new again"
    );
}

#[test]
fn a_folder_left_in_a_parts_temp_folder_fails_the_run() {
    let m = made("leftdir");
    let r = m.run(&["--no-update", "tests"], &[("LEAVE_DIR", "1")]);
    assert_eq!(r.code, Some(1), "{}", r.out);
    assert!(
        r.out.contains("ok    tests\n"),
        "the tests themselves passed: {}",
        r.out
    );
    assert!(
        r.out.contains(
            "FAIL  tests left behind\n      left in its temp folder: left-x (state.json)\n"
        ),
        "{}",
        r.out
    );
    assert!(r.out.ends_with("FAILED: tests-left-behind\n"), "{}", r.out);
    assert!(
        names(&m.tmp).is_empty(),
        "deleted all the same: {:?}",
        names(&m.tmp)
    );

    let r = m.run(&["--no-update", "tests"], &[("NODE_CACHE", "1")]);
    assert_eq!(r.code, Some(0), "{}", r.out);
    assert!(!r.out.contains("left behind"), "{}", r.out);
    assert!(names(&m.tmp).is_empty(), "{:?}", names(&m.tmp));
}

#[test]
#[cfg_attr(
    not(target_os = "macos"),
    ignore = "macOS only: it reads the process table as the Mac shows it"
)]
fn a_process_left_fails_the_run_and_is_stopped() {
    let m = made("leftproc");
    let pids = m.root.join("left.pids");
    let r = m.run(
        &["--no-update", "tests"],
        &[("LEAVE", pids.to_str().unwrap())],
    );
    let left: Vec<i32> = read(&pids)
        .split_whitespace()
        .map(|pid| pid.parse().unwrap())
        .collect();
    let gone = || left.iter().all(|pid| !alive(*pid));
    for _ in 0..40 {
        if gone() {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let still: Vec<i32> = left.iter().copied().filter(|pid| alive(*pid)).collect();
    for pid in &still {
        unsafe { libc::kill(*pid, libc::SIGKILL) };
    }
    assert_eq!(r.code, Some(1), "{}", r.out);
    assert_eq!(left.len(), 2, "two for the one claude call");
    assert!(r.out.contains("FAIL  tests left behind\n"), "{}", r.out);
    assert!(
        r.out.contains("      a process, stopped now: sleep 60\n"),
        "it works in the folder: {}",
        r.out
    );
    let named = regex::Regex::new(r#"\n {6}a process, stopped now: bash -c read -t 60 _ <> "\$0" \S+/devboard-check\.\d+/tests/loop\n"#).unwrap();
    assert!(named.is_match(&r.out), "it names the folder: {}", r.out);
    assert!(r.out.ends_with("FAILED: tests-left-behind\n"), "{}", r.out);
    assert!(still.is_empty(), "still running: {still:?}");
    assert!(names(&m.tmp).is_empty(), "{:?}", names(&m.tmp));
}

#[test]
fn a_clone_with_no_types_gets_the_repos_copy() {
    let m = made("types");
    write(&m.settle.join("plugin-types/tsconfig.json"), "{}\n");
    write(
        &m.settle.join("plugin-types/claude-code/index.d.ts"),
        "// Written by Claude Code 2.1.296.\n",
    );
    let r = m.run(&["--no-update", "types"], &[]);
    assert_eq!(r.code, Some(0), "{}", r.out);
    let unignored = Command::new("git")
        .arg("-C")
        .arg(&m.root)
        .args(["status", "--porcelain", "--untracked-files=all"])
        .output()
        .unwrap();
    let unignored = String::from_utf8(unignored.stdout).unwrap();
    assert!(
        unignored.contains("plugin-types/") && !unignored.contains(".claude-plugin"),
        "{unignored}"
    );
    for (folder, name) in [
        (&m.settle, "dev/settle-mod"),
        (&m.ticketboard, "dev/ticketboard/ticketboard"),
    ] {
        let types = folder.join(".claude-plugin/types");
        assert!(types.join("claude-code/index.d.ts").exists());
        assert!(
            r.out.contains(&format!(
                "      types: none from Claude Code in {name}; the repo's copy, from Claude Code 2.1.296\n"
            )),
            "{}",
            r.out
        );
        fs::remove_dir_all(&types).unwrap();
        write(&types.join("tsconfig.json"), "mine\n");
    }

    let r = m.run(&["--no-update", "types"], &[]);
    assert_eq!(r.code, Some(0), "{}", r.out);
    assert!(!r.out.contains("the repo's copy"), "{}", r.out);
    for folder in [&m.settle, &m.ticketboard] {
        let types = folder.join(".claude-plugin/types");
        assert_eq!(
            (names(&types), read(&types.join("tsconfig.json")).as_str()),
            (vec!["tsconfig.json".to_string()], "mine\n")
        );
    }
}

#[test]
fn types_that_cannot_be_copied_fail_their_mod_alone() {
    let m = made("types-uncopied");
    write(&m.settle.join("plugin-types/tsconfig.json"), "{}\n");
    write(
        &m.settle.join("plugin-types/claude-code/index.d.ts"),
        "// Written by Claude Code 2.1.296.\n",
    );
    write(&m.ticketboard.join(".claude-plugin/types"), "a file\n");
    let r = m.run(&["--no-update", "types"], &[]);
    assert_eq!(r.code, Some(1), "{}", r.out);
    assert!(
        r.out.contains(
            "      dev/ticketboard/ticketboard:\n      the repo's copy of the types could not be written: "
        ) && !r.out.contains("      dev/settle-mod:"),
        "{}",
        r.out
    );
}

#[test]
fn a_test_that_fails_then_passes_alone_is_named_in_flaky_log() {
    let m = made("flaky");
    committed(&m, "dev/scripts/x.sh");
    let asked = m.root.join("asked");
    let r = m.run(
        &["--no-update", "window"],
        &[("FLAKE", asked.to_str().unwrap())],
    );
    assert_eq!(r.code, Some(0), "{}", r.out);
    assert!(
        read(&asked).contains(
            "--no-fail-fast -E package(=prw-dev) & (test(=live::a_flake) | test(=a_flake))\n"
        ),
        "{}",
        read(&asked)
    );
    let line =
        regex::Regex::new(r"^\d{4}-\d\d-\d\d \d\d:\d\d [0-9a-f]{7} prw-dev::live::a_flake\n$")
            .unwrap();
    assert!(line.is_match(&read(&m.flaky)), "{}", read(&m.flaky));
    assert!(
        r.calls
            .iter()
            .any(|call| call.starts_with("cargo test --doc ")),
        "the doctests run after: {:?}",
        r.calls
    );
}

#[test]
fn a_test_that_fails_again_alone_fails_the_window() {
    let m = made("again");
    let asked = m.root.join("asked");
    let r = m.run(
        &["--no-update", "window"],
        &[("FLAKE", asked.to_str().unwrap()), ("AGAIN", "1")],
    );
    assert_eq!(r.code, Some(1), "{}", r.out);
    assert!(
        r.out.contains("FAIL  window\n") && r.out.ends_with("FAILED: window\n"),
        "{}",
        r.out
    );
    assert!(!m.flaky.exists(), "nothing is named");
}

#[test]
fn the_strings_part_fails_on_a_hit_and_with_no_words_file() {
    let m = made("strings");
    write(&m.root.join("../notes.md"), "a zorblax here\n");
    assert!(Command::new("git")
        .arg("-C")
        .arg(m.root.join(".."))
        .args(["add", "notes.md"])
        .status()
        .unwrap()
        .success());
    let r = m.run(&["--no-update", "strings"], &[]);
    assert_eq!(r.code, Some(1), "{}", r.out);
    assert!(
        r.out.contains("FAIL  strings") && r.out.contains("notes.md:1:a zorblax here"),
        "{}",
        r.out
    );
    let r = m.run(
        &["--no-update", "strings"],
        &[("PRW_STRINGS_FILE", "/no/such/words.txt")],
    );
    assert_eq!(r.code, Some(1), "{}", r.out);
    assert!(r.out.contains("make /no/such/words.txt"), "{}", r.out);
}

fn committed(m: &Made, file: &str) {
    let top = m.root.join("..");
    let git = |args: &[&str]| {
        let out = Command::new("git")
            .arg("-C")
            .arg(&top)
            .args([
                "-c",
                "user.name=t",
                "-c",
                "user.email=t@t",
                "-c",
                "commit.gpgsign=false",
            ])
            .args(args)
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE")
            .env_remove("GIT_INDEX_FILE")
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
    };
    write(&top.join("first"), "1\n");
    git(&["add", "first"]);
    git(&["commit", "-qm", "first"]);
    git(&["update-ref", "refs/remotes/origin/main", "HEAD"]);
    write(&top.join(file), "2\n");
    git(&["add", file]);
    git(&["commit", "-qm", "second"]);
}

fn guard_call(root: &Path) -> String {
    format!(
        "cargo nextest run --no-fail-fast --manifest-path {}/../Cargo.toml -p codeguard",
        root.display()
    )
}

#[test]
fn a_commit_that_changes_the_windows_code_runs_the_guard_tests_once() {
    let m = made("shape");
    committed(&m, "dev/board-window/src/x.rs");
    let r = m.run(&["--no-update", "window"], &[]);
    assert_eq!(r.code, Some(0), "{}", r.out);
    let guard = guard_call(&m.root);
    let ran = r.calls.iter().filter(|call| **call == guard).count();
    assert_eq!(ran, 1, "{:?}", r.calls);

    let bad = m.run(&["--no-update", "window"], &[("FAIL_GUARD", "1")]);
    assert_eq!(bad.code, Some(1), "{}", bad.out);
    assert!(bad.out.contains("FAIL  window\n"), "{}", bad.out);
}

#[test]
fn a_guard_with_zero_tests_fails_the_window_check() {
    let m = made("zero-guard");
    committed(&m, "dev/board-window/src/x.rs");
    let bad = m.run(&["--no-update", "window"], &[("ZERO_GUARD", "1")]);
    assert_eq!(bad.code, Some(1), "{}", bad.out);
    assert!(bad.out.contains("FAIL  window\n"), "{}", bad.out);
}

#[test]
fn a_dev_rust_commit_runs_the_code_guard_tests() {
    for (i, path) in [
        "dev/board-window/tests/x.rs",
        "dev/ticketboard/crates/ticketboard/src/y.rs",
        "dev/other/src/z.rs",
    ]
    .iter()
    .enumerate()
    {
        let m = made(&format!("baseline-{i}"));
        committed(&m, path);
        let r = m.run(&["--no-update", "window"], &[]);
        assert_eq!(r.code, Some(0), "{path}: {}", r.out);
        assert!(
            r.calls.contains(&guard_call(&m.root)),
            "{path}: {:?}",
            r.calls
        );
    }
}

#[test]
fn a_commit_that_changes_only_scripts_does_not() {
    let m = made("noshape");
    committed(&m, "dev/scripts/x.sh");
    let r = m.run(&["--no-update", "window"], &[]);
    assert_eq!(r.code, Some(0), "{}", r.out);
    assert!(!r.calls.contains(&guard_call(&m.root)), "{:?}", r.calls);
    assert!(
        !r.calls.iter().any(|call| call.contains("ticketboard")),
        "{:?}",
        r.calls
    );
}

#[test]
fn a_clone_where_git_cannot_list_the_changed_files_runs_every_step_and_says_so() {
    let m = made("unlisted");
    committed(&m, "dev/scripts/x.sh");
    let gone = Command::new("git")
        .arg("-C")
        .arg(m.root.join(".."))
        .args(["update-ref", "-d", "refs/remotes/origin/main"])
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .status()
        .unwrap();
    assert!(gone.success());
    let r = m.run(&["--no-update", "window"], &[]);
    assert_eq!(r.code, Some(0), "{}", r.out);
    let root = m.root.display();
    let mut wanted = vec![
        guard_call(&m.root),
        format!("cargo nextest run --no-fail-fast --manifest-path {root}/../Cargo.toml -p prw-window --features dev --test all -E test(/^devpanes::/)"),
        format!("cargo nextest run --manifest-path {root}/ticketboard/crates/ticketboard/Cargo.toml"),
    ];
    for dir in [
        "dev/board-window",
        "dev/ticketboard/crates/ticketboard",
        "dev/cargo-slot",
    ] {
        wanted.push(format!(
            "cargo fmt --check --manifest-path {root}/../{dir}/Cargo.toml"
        ));
        wanted.push(format!(
            "cargo clippy --all-targets --message-format=json --manifest-path {root}/../{dir}/Cargo.toml"
        ));
    }
    for call in &wanted {
        assert!(r.calls.contains(call), "{call}\n{:?}", r.calls);
    }
    assert_eq!(
        r.out
            .matches("      git could not list the changed files: every step runs\n")
            .count(),
        1,
        "{}",
        r.out
    );

    let bad = m.run(&["--no-update", "window"], &[("FAIL_TICKETBOARD", "1")]);
    assert_eq!(bad.code, Some(1), "{}", bad.out);
    assert!(
        bad.out.contains("FAIL  window\n") && bad.out.contains("ticketboard failed"),
        "{}",
        bad.out
    );
}

#[test]
fn a_commit_that_changes_the_ticket_board_runs_its_tests_and_a_failure_fails_the_window() {
    let m = made("ticketboard");
    committed(&m, "dev/ticketboard/crates/ticketboard/src/x.rs");
    let r = m.run(&["--no-update", "window"], &[]);
    assert_eq!(r.code, Some(0), "{}", r.out);
    let board = format!(
        "cargo nextest run --manifest-path {}/ticketboard/crates/ticketboard/Cargo.toml",
        m.root.display()
    );
    assert!(r.calls.contains(&board), "{:?}", r.calls);

    let bad = m.run(&["--no-update", "window"], &[("FAIL_TICKETBOARD", "1")]);
    assert_eq!(bad.code, Some(1), "{}", bad.out);
    assert!(
        bad.out.contains("FAIL  window\n") && bad.out.contains("ticketboard failed"),
        "{}",
        bad.out
    );
}

#[test]
fn a_devboard_commit_with_a_new_warning_fails_the_window_and_names_it() {
    let m = made("lint");
    committed(&m, "dev/board-window/src/x.rs");
    let warning = r#"{"reason":"compiler-message","message":{"level":"warning","code":{"code":"clippy::a"},"spans":[{"is_primary":true,"file_name":"src/x.rs","line_start":7,"column_start":1}]}}"#;
    let bad = m.run(&["--no-update", "window"], &[("LINT", warning)]);
    assert_eq!(bad.code, Some(1), "{}", bad.out);
    assert!(
        bad.out.contains("warning: clippy::a src/x.rs:7") && bad.out.ends_with("FAILED: window\n"),
        "{}",
        bad.out
    );
}

#[test]
fn the_window_part_holds_a_cargo_slot_while_cargo_runs_and_lets_it_go() {
    let m = made("slot");
    let r = m.run(&["--no-update", "window"], &[]);
    assert_eq!(r.code, Some(0), "{}", r.out);
    assert!(
        r.out.contains("window waits for the cargo lock"),
        "{}",
        r.out
    );
    let held = read(&m.root.join("calls.log.slot")).lines().count();
    let cargos = r
        .calls
        .iter()
        .filter(|call| call.starts_with("cargo "))
        .count();
    assert_eq!(
        held, cargos,
        "every cargo call ran under the slot: {:?}",
        r.calls
    );
    assert!(
        !m.root.join("../home/.cargo/prw-test.lock").exists(),
        "the slot is let go"
    );
}

#[test]
fn a_window_part_whose_caller_holds_a_slot_takes_none() {
    let m = made("slot-held");
    let r = m.run(&["--no-update", "window"], &[(Process::SLOT_HELD, "1")]);
    assert_eq!(r.code, Some(0), "{}", r.out);
    assert!(!r.out.contains("waits for the cargo lock"), "{}", r.out);
    assert_eq!(read(&m.root.join("calls.log.slot")), "");
}

#[test]
fn tests_and_plugin_skip_when_claude_is_not_installed() {
    let m = made("no-claude");
    fs::remove_file(m.bin.join("claude")).unwrap();
    let path = format!("{}:/usr/bin:/bin", m.bin.display());
    let r = m.run(
        &["--no-update", "tests", "plugin", "readers"],
        &[("PATH", &path), ("PRW_PLACES", "")],
    );
    assert_eq!(r.code, Some(0), "{}", r.out);
    assert!(
        r.out.contains("skip  tests (Claude Code is not installed)")
            && r.out
                .contains("skip  plugin (Claude Code is not installed)")
            && r.out.contains("ok    readers"),
        "{}",
        r.out
    );
}

#[test]
fn the_window_part_cleans_day_fixtures_and_still_catches_other_leftovers() {
    let m = made("day-fixture");
    committed(&m, "dev/scripts/x.sh");
    let r = m.run(&["--no-update", "window"], &[("DAY_FIXTURE", "1")]);
    assert_eq!(r.code, Some(0), "{}", r.out);
    assert!(!r.out.contains("left behind"), "{}", r.out);
    assert!(names(&m.tmp).is_empty(), "{:?}", names(&m.tmp));

    let bad = m.run(&["--no-update", "window"], &[("DAY_REPO", "1")]);
    assert_eq!(bad.code, Some(1), "{}", bad.out);
    assert!(
        bad.out.contains(
            "FAIL  window left behind\n      left in its temp folder: prw-day-repo-123\n"
        ),
        "{}",
        bad.out
    );
    assert!(
        bad.out.ends_with("FAILED: window-left-behind\n"),
        "{}",
        bad.out
    );
}

#[test]
fn a_long_command_keeps_its_program_and_its_end() {
    let command = format!("/opt/bin/prog {} end-folder/tests/loop", "x".repeat(280));
    let shown = Check::shown(&command);
    assert!(shown.starts_with("prog xxx"), "{shown}");
    assert!(shown.contains('…'), "{shown}");
    assert!(shown.ends_with(&command[command.len() - 99..]), "{shown}");
    assert!(shown.chars().count() <= 200, "{shown}");
}

#[test]
fn a_short_command_comes_back_unchanged() {
    let command = format!("/opt/bin/prog {}", "y".repeat(137));
    assert_eq!(Check::shown(&command), command["/opt/bin/".len()..]);
}

#[test]
fn a_tracked_python_file_fails_the_readers_part() {
    let m = made("readers-python");
    committed(&m, "dev/x.py");
    let r = m.run(&["--no-update", "readers"], &[]);
    assert_eq!(r.code, Some(1), "{}", r.out);
    assert!(
        r.out.contains(
            "new Python in dev/: write it in Rust (DECISIONS: Rust for everything but UI):"
        ),
        "{}",
        r.out
    );
    assert!(r.out.contains("dev/x.py"), "{}", r.out);
}
