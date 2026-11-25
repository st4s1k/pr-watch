// The runner sessions' screen guard (src/cmds/screenguard.rs, the twin of runner/ts/screenguard.ts): it refuses a command
// that could put something on the maintainer's screen. Each command here, and each refusal, as the node tests had them.
use prw_dev::cmds::screenguard::ScreenGuard;
use serde_json::json;
use std::io::Write;
use std::process::{Command, Stdio};

/// The guard on one tool call: its refusal, "" when it runs
fn guarded(command: &str) -> String {
    tool(command, "Bash")
}

fn tool(command: &str, name: &str) -> String {
    ScreenGuard::guard(
        &json!({ "session_id": "s1", "hook_event_name": "PreToolUse", "tool_name": name, "tool_input": { "command": command } }),
    )
}

#[test]
fn open_is_refused_wherever_it_runs() {
    for command in [
        "open -a Safari page.html",
        "open /tmp/ringprobe/shot.png",
        "open .",
        "open https://x.test",
        "cd out && open index.html",
        "ls; open a.png",
        "/usr/bin/open a.html",
        "echo $(open a.html)",
        "ls *.png | xargs open",
        "xargs -n 1 open < list",
        "if true; then open a.html; fi",
        "make\nopen a.html",
        "bash -c 'open a.html'",
        "sh -lc \"open a.html\"",
        "eval 'open a.html'",
        "X=1 open a.html",
        "env X=1 open a.html",
        "if open a.html; then :; fi",
        "! open a.html",
        "cat > a.html <<'EOF'\n<p>x</p>\nEOF\nopen a.html",
    ] {
        assert!(
            guarded(command)
                .starts_with("Refused: open can put a window or an app on the maintainer's screen"),
            "{command}"
        );
    }
}

#[test]
fn a_docker_run_or_create_is_refused_linux_test_and_a_docker_word_in_text_go_through() {
    for command in [
        "docker run --rm rust cargo test",
        "cd x && docker run -it myoung34/github-runner",
        "sudo docker create foo",
    ] {
        let said = guarded(command);
        assert!(
            said.starts_with("Refused: a build session starts no container of its own"),
            "{command}: {said}"
        );
        assert!(said.contains("prw-dev run linux-test"), "{command}");
    }
    for command in [
        "prw-dev run linux-test ../x",
        "docker ps",
        "git commit -m \"no docker run here\"",
        "grep -n docker run.sh",
    ] {
        assert_eq!(guarded(command), "", "{command}");
    }
}

#[test]
fn osascript_is_refused_where_it_runs_its_fake_as_a_file_goes_through() {
    assert!(guarded("osascript -e 'display dialog \"hi\"'")
        .starts_with("Refused: osascript can put a window"));
    assert!(guarded("/usr/bin/osascript -e 'beep'").starts_with("Refused: osascript"));
    assert!(
        guarded("cat > s.sh <<'EOF'\nx\nEOF\nbash -c 'osascript s.scpt'")
            .starts_with("Refused: osascript")
    );
    for command in [
        "git add bin/prwatch.py tests/noscreen/osascript",
        "chmod +x tests/fake-gh/osascript",
        "git diff -- tests/fake-gh/osascript",
        "grep -rn osascript tests/",
    ] {
        assert_eq!(guarded(command), "", "{command}");
    }
}

#[test]
fn naming_nswindow_or_nsapplication_is_refused_a_probe_written_by_cat_too() {
    let probe = "cat > probe.swift <<'EOF'\nimport AppKit\nlet w = NSWindow(contentRect: .zero, styleMask: [], \
backing: .buffered, defer: false)\nEOF\nswiftc probe.swift";
    assert!(guarded(probe).starts_with("Refused: this command names NSWindow"));
    assert!(guarded("swift -e 'NSApplication.shared.run()'").contains("names NSApplication"));
    assert!(guarded("grep -rn NSWindow app/").contains("use the Read, Grep and Edit tools"));
    assert!(guarded("grep -rn NSWindow app/")
        .contains("write the message with the Write tool into your scratchpad"));
}

#[test]
fn the_headless_browser_shoot_py_and_open_said_as_a_word_go_through() {
    for command in [
        "python3 tests/browser.py shot dashboard/index.html /x/shot.png",
        "/usr/bin/python3 pictures/shoot.py devboard 120",
        "gh pr list --state open",
        "git log --grep open --oneline",
        "openssl rand -hex 4",
        "git commit -m \"The Log button; open the pane\"",
        "grep -rn 'def open' runner/",
        "git commit -F - <<'EOF'\nThe board's pane\nopen a file by hand\nEOF",
        "echo hi  # open later",
        "npm run open",
        "swift build  # then open it by hand",
        "echo time open",
        "python3 -c \"import os; open('f').read()\"",
        "git -c core.pager=cat log --grep open",
    ] {
        assert_eq!(guarded(command), "", "{command}");
    }
}

/// The built program on the hook's JSON: its exit code and what it said on stderr
fn hook(input: &str) -> (Option<i32>, String) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_prw-dev"))
        .args(["run", "screenguard"])
        .env("PR_WATCH_TOOLS", env!("CARGO_TARGET_TMPDIR"))
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    (
        out.status.code(),
        String::from_utf8_lossy(&out.stderr).to_string(),
    )
}

#[test]
fn monitor_is_guarded_too_another_tool_or_input_it_cannot_read_goes_through_refused_is_exit_2() {
    assert_ne!(tool("open a.html", "Monitor"), "");
    assert_eq!(tool("open a.html", "Read"), "");
    for odd in [
        json!(null),
        json!([]),
        json!({ "tool_input": null }),
        json!({ "tool_input": "open a" }),
    ] {
        assert_eq!(ScreenGuard::guard(&odd), "", "{odd}");
    }
    let (code, said) = hook(
        &json!({ "tool_name": "Bash", "tool_input": { "command": "open a.html" } }).to_string(),
    );
    assert_eq!(code, Some(2));
    assert!(said.starts_with("Refused: open can put a window"), "{said}");
    assert_eq!(hook("not json").0, Some(0));
    assert_eq!(hook("{\"tool_input\": {\"command\": \"ls\"}}").0, Some(0));
}

#[test]
fn a_long_command_is_read_whole_not_let_through_unread() {
    let long = format!("ls {}; open a.html", "x".repeat(600_000));
    assert!(
        guarded(&long).starts_with("Refused: open"),
        "a 600 KB command"
    );
}

#[test]
fn the_prw_dev_window_is_refused_a_no_window_word_goes_through() {
    for command in [
        "prw-dev",
        "/x/target/release/prw-dev /some/folder",
        "prw-dev open",
        "prw-dev app",
        "cd x && ./prw-dev tray",
        "$HOME/Workspace/x/dev/board-window/target/release/prw-dev",
    ] {
        assert!(
            guarded(command).starts_with("Refused: a bare prw-dev"),
            "{command}"
        );
    }
    for command in [
        "prw-dev run overlap x",
        "prw-dev topics start x",
        "/x/release/prw-dev run check --no-update tests",
        "prw-dev --help",
        "prw-dev progress /x --peek",
        "cargo run -q --release --bin prw-dev -- run check",
        "echo prw-dev",
        "git commit -m \"prw-dev open\"",
        "ls dev/board-window/target/release/prw-dev-old",
    ] {
        assert_eq!(guarded(command), "", "{command}");
    }
}
