// The dev session's guard (src/guard.rs): per rule the past mistake is refused and a clean input is allowed.
use prw_dev::guard::{refusal, refusal_with_load};
use serde_json::{json, Value};
use std::io::Write;
use std::process::{Command, Stdio};

fn bash(cmd: &str) -> Value {
    json!({"tool_name": "Bash", "tool_input": {"command": cmd}})
}

#[test]
fn stash_pop_is_refused_and_a_named_push_or_list_is_allowed() {
    assert!(refusal(&bash("git stash pop")).is_some());
    assert!(refusal(&bash("git -C x stash")).is_some());
    assert!(refusal(&bash("git stash push -u")).is_some());
    assert!(refusal(&bash("git stash push -m x")).is_none());
    assert!(refusal(&bash("git stash list")).is_none());
    assert!(refusal(&bash("git commit -m 'never git stash pop'")).is_none());
}

#[test]
fn pkill_that_matches_itself_is_refused() {
    assert!(refusal(&bash("pkill -f board-window/target/release/prw-dev")).is_some());
    assert!(refusal(&bash("pkill -f '[b]oard-window/target/release/prw-dev'")).is_none());
}

#[test]
fn the_airport_check_is_refused_and_the_curl_line_allowed() {
    assert!(refusal(&bash("networksetup -getairportnetwork en0")).is_some());
    assert!(refusal(&bash("curl -sS -m 8 -o /dev/null -w \"%{http_code}\" https://h/api/v3/")).is_none());
}

#[test]
fn a_wide_glob_over_the_workspace_is_refused() {
    let home = std::env::var("HOME").unwrap();
    let wide = json!({"tool_name": "Glob", "tool_input": {"path": format!("{home}/Workspace/"), "pattern": "**/cargo-check*.log"}});
    assert!(refusal(&wide).is_some());
    let narrow = json!({"tool_name": "Glob", "tool_input": {"path": format!("{home}/Workspace/pr-watch/dev/sessions"), "pattern": "**/*.log"}});
    assert!(refusal(&narrow).is_none());
    assert!(refusal(&bash("ls ~/Workspace/**/x.log")).is_some());
}

#[test]
fn an_edit_of_a_queue_file_is_refused() {
    let edit = |p: &str| json!({"tool_name": "Edit", "tool_input": {"file_path": p}});
    assert!(refusal(&edit("/x/pr-watch/dev/queue/tools/a.json")).is_some());
    assert!(refusal(&edit("/x/pr-watch/dev/README.md")).is_none());
}

#[test]
fn an_agent_without_a_model_is_refused() {
    let agent = |i: Value| json!({"tool_name": "Agent", "tool_input": i});
    assert!(refusal(&agent(json!({"subagent_type": "general-purpose"}))).is_some());
    assert!(refusal(&agent(json!({"prompt": "x"}))).is_some());
    assert!(refusal(&agent(json!({"subagent_type": "general-purpose", "model": "sonnet"}))).is_none());
    assert!(refusal(&agent(json!({"subagent_type": "fork"}))).is_none());
}

#[test]
fn the_binary_exits_2_with_the_reason_and_lists_twelve_rules() {
    let exe = env!("CARGO_BIN_EXE_dev-guard");
    let mut child = Command::new(exe).stdin(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    child.stdin.take().unwrap().write_all(bash("git stash pop").to_string().as_bytes()).unwrap();
    let out = child.wait_with_output().unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("stash"));
    let list = Command::new(exe).arg("--list").output().unwrap();
    assert_eq!(String::from_utf8_lossy(&list.stdout).lines().count(), 12);
    assert!(String::from_utf8_lossy(&list.stdout).contains("build-load"));
}

fn agent_of(kind: &str) -> Value {
    json!({"tool_name": "Agent", "tool_input": {"subagent_type": kind, "model": "sonnet"}})
}

fn now() -> jiff::civil::DateTime {
    jiff::civil::date(2026, 11, 7).at(12, 0, 0, 0)
}

#[test]
fn a_build_agent_is_refused_above_twice_the_cores_and_other_types_are_allowed() {
    let at = |kind: &str, load: Option<(f64, usize)>| refusal_with_load(&agent_of(kind), now(), load);
    let said = at("build", Some((218.0, 10))).expect("build at load 218 is refused");
    assert!(said.starts_with("build-load: the load is 218 on 10 cores, above the runners' hold of 20."), "{said}");
    assert!(said.contains("One build agent at a time"));
    assert!(at("narrow-session (build)", Some((218.0, 10))).is_some());
    assert!(at("dig", Some((218.0, 10))).is_none());
    assert!(at("queue-edit", Some((218.0, 10))).is_none());
    assert!(at("narrow-session (mock)", Some((218.0, 10))).is_none());
    assert!(at("build", Some((12.0, 10))).is_none());
    assert!(at("build", Some((20.0, 10))).is_none());
    assert!(at("build", None).is_none());
}
