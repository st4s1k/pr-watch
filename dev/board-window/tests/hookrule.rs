// run-queue.sh's rule for the hook-like commands (screenguard, session-size-reminder, changelog-merge, ratchet-merge): a
// program that lacks them, with a build that fails, says so and exits 1, never 2 (2 from the screenguard hook refuses every
// Bash call of every runner session); a program that has them runs them as they are. A name the program hands back is refused
// with 75, never sent to node; groom, docsweep and queue-propose whole, the verbs that start a session too, and the two checks a
// build runs (sonar-check, linux-test), the two daily jobs (systems-day, refactor-find), the tests job (tests), the errors loop
// (errors) and the error watch (errorwatch). A made-up tools folder, a fake program and a fake cargo:
// nothing real is built or started.
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

fn script(path: &Path, body: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, format!("#!/bin/sh\n{body}\n")).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

/// A tools folder holding run-queue.sh, a fake release program (its text `program`) and a fake cargo that fails
fn world(name: &str, program: &str) -> (PathBuf, PathBuf) {
    let top = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("hookrule-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&top);
    let (tools, home) = (top.join("tools"), top.join("home"));
    let real = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    fs::create_dir_all(tools.join("runner")).unwrap();
    fs::copy(real.join("run-queue.sh"), tools.join("run-queue.sh")).unwrap();
    fs::copy(real.join("runner/ts.sh"), tools.join("runner/ts.sh")).unwrap();
    script(&tools.join("board-window/target/release/prw-dev"), program);
    script(&home.join(".cargo/bin/cargo"), "exit 1");
    (tools, home)
}

fn run(tools: &Path, home: &Path, word: &str) -> (Option<i32>, String) {
    let out = Command::new("/bin/bash").arg(tools.join("run-queue.sh")).arg(word).env("HOME", home).env_remove("PRW_DEV_RUN").output().unwrap();
    (out.status.code(), String::from_utf8_lossy(&out.stderr).to_string())
}

#[test]
fn a_program_without_the_hooks_exits_1_never_2() {
    let (tools, home) = world("old", "exit 2"); // an old program: it would hand the command back, and node would say 2
    for word in ["screenguard", "session-size-reminder", "changelog-merge", "ratchet-merge"] {
        let (code, said) = run(&tools, &home, word);
        assert_eq!(code, Some(1), "{word}: {said}");
        assert!(said.contains(&format!("no {word} yet")), "{word}: {said}");
    }
}

#[test]
fn a_program_with_the_hooks_runs_them_without_a_build() {
    let (tools, home) = world("new", "# knows ratchet-merge\necho \"ran $*\"; exit 7");
    let out = Command::new("/bin/bash").arg(tools.join("run-queue.sh")).arg("screenguard").env("HOME", &home).env_remove("PRW_DEV_RUN").output().unwrap();
    assert_eq!(out.status.code(), Some(7));
    assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "ran run screenguard");
    assert!(!tools.join("state/prw-dev.log").exists() || fs::read_to_string(tools.join("state/prw-dev.log")).unwrap().is_empty(), "no build ran");
}

#[test]
fn a_name_handed_back_is_refused_with_75_and_never_sent_to_node() {
    let (tools, home) = world("back", "exit 2");
    for word in ["tools-flight", "live", "pause", "start-bugs"] {
        let out = Command::new("/bin/bash").arg(tools.join("run-queue.sh")).arg(word).env("HOME", &home).env("PRW_DEV_RUN", "1").output().unwrap();
        assert_eq!(out.status.code(), Some(75), "{word}");
        assert!(String::from_utf8_lossy(&out.stderr).contains(&format!("no {word} yet")), "{word}: {}", String::from_utf8_lossy(&out.stderr));
    }
}

/// run-queue.sh with the words, as the program hands a command back: its exit status and what it said
fn handed_back(tools: &Path, home: &Path, words: &[&str]) -> (Option<i32>, String) {
    let out = Command::new("/bin/bash").arg(tools.join("run-queue.sh")).args(words).env("HOME", home).env("PRW_DEV_RUN", "1").output().unwrap();
    (out.status.code(), format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)))
}

#[test]
fn groom_docsweep_and_queue_propose_are_refused_whole() {
    let (tools, home) = world("verbs", "exit 2");
    made_up_node(&tools);
    let verbs = [["groom", "turn"], ["groom", "begin"], ["groom", "drop"], ["groom", "move"], ["groom", "words"], ["groom", "summary"], ["docsweep", "begin"], ["docsweep", "drift"], ["docsweep", "picture"], ["docsweep", "queue"]];
    let starts = [["groom", "sweep"], ["groom", "queues"], ["groom", "tools"], ["docsweep", "run"], ["docsweep", "start"], ["queue-propose", "app"], ["tools-land", "settle"]]; // the verbs that start a session run in Rust too
    for words in verbs.iter().chain(&starts) {
        let (code, said) = handed_back(&tools, &home, words);
        assert_eq!(code, Some(75), "{words:?}: {said}"); // an old program is built once and asked again, never a loop through node
        assert!(said.contains(&format!("no {} {} yet", words[0], words[1])) && !said.contains("node ran"), "{words:?}: {said}");
    }
    let (code, said) = handed_back(&tools, &home, &["tools-loop"]); // the tools runner's loop: no word after it
    assert_eq!(code, Some(75), "{said}");
    assert!(said.contains("no tools-loop yet") && !said.contains("node ran"), "{said}");
    let (code, said) = handed_back(&tools, &home, &["loop"]); // every runner's loop: an old program never sends it back to node
    assert_eq!(code, Some(75), "{said}");
    assert!(said.contains("no loop yet") && !said.contains("node ran"), "{said}");
    let (code, said) = handed_back(&tools, &home, &["gate-ask"]); // the usage gate's ask: no word after it either
    assert_eq!(code, Some(75), "{said}");
    assert!(said.contains("no gate-ask yet") && !said.contains("node ran"), "{said}");
    let (code, said) = handed_back(&tools, &home, &["tests"]); // the tests job: run-queue.sh tests stays its command line in tmux
    assert_eq!(code, Some(75), "{said}");
    assert!(said.contains("no tests yet") && !said.contains("node ran"), "{said}");
    let (code, said) = handed_back(&tools, &home, &["watch"]); // the watchdog: run-queue.sh watch stays its command line in tmux
    assert_eq!(code, Some(75), "{said}");
    assert!(said.contains("no watch yet") && !said.contains("node ran"), "{said}");
    for words in [&["errors"][..], &["errorwatch", "--outcome"]] {
        // the errors loop, and the error watch the triage session calls: an old program is built once, never a loop through node
        let (code, said) = handed_back(&tools, &home, words);
        assert_eq!(code, Some(75), "{words:?}: {said}");
        assert!(said.contains(&format!("no {} yet", words.join(" "))) && !said.contains("node ran"), "{words:?}: {said}");
    }
}

/// Node's side, made up: it says "node ran" when a command reaches it
fn made_up_node(tools: &Path) {
    fs::create_dir_all(tools.join("runner/ts")).unwrap();
    fs::write(tools.join("runner/ts/cli.mjs"), "console.log('node ran ' + process.argv.slice(2).join(' '))\n").unwrap();
}

#[test]
fn the_two_checks_and_the_two_daily_jobs_are_refused_with_75_and_never_reach_node() {
    let (tools, home) = world("checks", "exit 2");
    made_up_node(&tools);
    for word in ["sonar-check", "linux-test", "systems-day", "refactor-find"] {
        let (code, said) = handed_back(&tools, &home, &[word, "../x"]);
        assert_eq!(code, Some(75), "{word}: {said}");
        assert!(said.contains(&format!("no {word} yet")) && !said.contains("node ran"), "{word}: {said}");
    }
}
