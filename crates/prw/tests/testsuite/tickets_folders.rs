//! The folders a ticket's plan and build sessions work in, end to end: Start launches the plan session, and the guard
//! hook it was launched with (run as Claude Code runs it) lets it write the ticket's folder (`$WORK`) and read the
//! skills, and nothing else outside its worktree and the temp folder.
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

use crate::common;
use crate::common::ticketworld::{post, prompt, serve, setup, ticket};
use serde_json::{json, Value};

/// The hook command of the plan session's launch (the `--settings` it got).
fn hook_of(w: &common::World) -> String {
    let launched = w.launches("work", 1).remove(0);
    let args: Vec<&str> = launched["args"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(Value::as_str)
        .collect();
    let at = args.iter().position(|arg| *arg == "--settings").unwrap();
    let settings: Value = serde_json::from_str(args[at + 1]).unwrap();
    settings["hooks"]["PreToolUse"][0]["hooks"][0]["command"]
        .as_str()
        .unwrap()
        .to_string()
}

/// Whether the hook lets `tool` on `path` run: exit 0, else 2.
fn allowed(w: &common::World, hook: &str, folder: &str, tool: &str, path: &Path) -> bool {
    let call = json!({"tool_name": tool, "tool_input": {"file_path": path}, "cwd": folder});
    let mut child = Command::new("sh")
        .args(["-c", hook])
        .env("HOME", w.s.home())
        // the temp folder is elsewhere: the sandbox's home is in it, and every session may use it
        .env("TMPDIR", "/var/empty")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(call.to_string().as_bytes())
        .unwrap();
    child.wait().unwrap().code() == Some(0)
}

#[test]
fn a_plan_session_writes_its_ticket_folder_and_reads_the_skills_and_nothing_else() {
    let (w, _jira) = setup(&[ticket("API-5121", "Add the void flag to orders")]);
    // a skill linked from PR Watch's own folder, as the installed ones are
    let skill = w.s.home().join(".pr-watch/skills/code-style-rules");
    std::fs::create_dir_all(skill.join("tests")).unwrap();
    std::fs::write(skill.join("tests/rules.md"), "rules\n").unwrap();
    let skills = w.s.home().join(".claude/skills");
    std::fs::create_dir_all(&skills).unwrap();
    std::os::unix::fs::symlink(&skill, skills.join("code-style-rules")).unwrap();
    std::fs::write(w.s.home().join(".claude/settings.json"), "{}").unwrap();
    let server = serve(&w, "work");
    let started = post(&server, "/api/tickets/start", &json!({"key": "API-5121"}));
    assert_eq!(started["ok"], true, "{started}");

    let work = w.s.state().join("tickets/API-5121");
    let first = prompt(&w, "work", 0);
    assert!(
        first.contains(&format!("($WORK): {}", work.display())),
        "{first}"
    );
    let folder = w.session("API-5121-orders-plan").unwrap()["folder"]
        .as_str()
        .unwrap()
        .to_string();
    let hook = hook_of(&w);
    let ok = |tool: &str, path: &Path| allowed(&w, &hook, &folder, tool, path);

    // $WORK is writable, the user's own tickets folder and the state folder beside it are not
    assert!(ok("Write", &work.join("plan.md")));
    assert!(!ok("Write", &w.s.home().join("tickets/API-5121/plan.md")));
    assert!(!ok("Write", &w.s.state().join("tickets/API-5122/plan.md")));
    assert!(!ok("Write", &w.s.state().join("config.json")));

    // the skills are readable through their links, never writable; the rest of ~/.claude is not readable
    let rules = skills.join("code-style-rules/tests/rules.md");
    assert!(ok("Read", &rules));
    assert!(!ok("Write", &rules));
    assert!(!ok("Read", &w.s.home().join(".claude/settings.json")));
    server.stop();
}
