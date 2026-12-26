use prw_dev::held::{parse_guard_args, World};
use serde_json::{json, Value};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

struct Temp(World, PathBuf);
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.1);
    }
}
impl std::ops::Deref for Temp {
    type Target = World;
    fn deref(&self) -> &World {
        &self.0
    }
}

fn fake_prw(dir: &Path, body: &str) -> PathBuf {
    let prw = dir.join("prw");
    std::fs::write(&prw, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(&prw, std::fs::Permissions::from_mode(0o755)).unwrap();
    prw
}

fn world(name: &str) -> Temp {
    let dir =
        std::env::temp_dir().join(format!("dev-guard-held-test-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let prw = fake_prw(
        &dir,
        "test \"$1\" = guard || exit 1\ngrep -q 'TMPDIR\\|prw repo' && { echo 'outside its folders' >&2; exit 2; }; exit 0",
    );
    let guard = r#""/usr/local/bin/prw" guard '{"kind":"plan","folders":["/repo"]}'"#;
    let settings = json!({"hooks": {"PreToolUse": [{"hooks": [{"command": guard}]}]}}).to_string();
    let sessions = json!({"sessions": [{"id": "plan-PRJ-1843", "command": ["claude", "--settings", settings]}]}).to_string();
    Temp(
        World {
            held_dir: dir.join("held"),
            sessions,
            prw,
        },
        dir,
    )
}

fn quiz(q: &str) -> Value {
    json!({"tool_name": "AskUserQuestion", "tool_input": {"questions": [{"question": q, "options": [{"label": "Yes", "description": ""}]}]}})
}

fn message(m: &str) -> Value {
    json!({"tool_name": "SendMessage", "tool_input": {"to": "uds:plan-PRJ-1843", "message": m}})
}

#[test]
fn a_quiz_is_never_held() {
    let w = world("quiz");
    for q in [
        "Open it as a draft PR?",
        "Which colour for the button?",
        "Fix `reader/done.rs` timing, see mock.png?",
    ] {
        assert!(w.hold(&quiz(q)).is_none(), "{q}");
    }
}

#[test]
fn a_message_to_run_prw_repo_is_held_once_with_the_session_guard_s_words() {
    let w = world("repo");
    let held = w
        .hold(&message("run `prw repo PRJ-1843 team-repo` now"))
        .expect("held");
    assert!(
        held.contains("session guard: outside its folders"),
        "{held}"
    );
    assert!(!held.contains("decisions/"), "{held}");
    assert!(
        w.hold(&message("run `prw repo PRJ-1843 team-repo` now"))
            .is_none(),
        "the second send passes"
    );
}

#[test]
fn a_message_naming_a_path_the_session_guard_refuses_is_held_with_its_words() {
    let w = world("path");
    let held = w
        .hold(&message("work in $TMPDIR/prw-PRJ-1843 please"))
        .expect("held");
    assert!(
        held.contains("session guard: outside its folders"),
        "{held}"
    );
    assert!(w
        .hold(&message("work in $TMPDIR/prw-PRJ-1843 please"))
        .is_none());
}

#[test]
fn a_message_to_no_session_or_a_clean_one_passes() {
    let w = world("clean");
    assert!(w.hold(&message("thanks, carry on")).is_none());
    assert!(
        w.hold(&message("a draft PR, rebase and merge it"))
            .is_none(),
        "settled words alone no longer hold"
    );
    let other = json!({"tool_name": "SendMessage", "tool_input": {"to": "uds:someone-else", "message": "a draft `prw repo`"}});
    assert!(w.hold(&other).is_none());
}

#[test]
fn a_trial_leaves_no_errors_record_and_a_placeholder_is_not_tried() {
    let state = std::env::temp_dir().join(format!("dev-guard-held-state-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&state);
    std::fs::create_dir_all(&state).unwrap();
    let w = world("record");
    let prw = fake_prw(
        &w.1,
        "in=$(cat); echo r >> \"$PRW_STATE_DIR/errors.log\"; case \"$in\" in *'prw repo'*|*'<path>'*) echo no >&2; exit 2;; esac; exit 0",
    );
    let w = World {
        held_dir: w.held_dir.clone(),
        sessions: w.sessions.clone(),
        prw,
    };
    std::env::set_var("PRW_STATE_DIR", &state);
    assert!(w
        .hold(&message("run `prw repo PRJ-1843 team-repo` now"))
        .is_some());
    assert!(w
        .hold(&message("read `git show origin/main:<path>` please"))
        .is_none());
    assert!(!state.join("errors.log").exists());
    let _ = std::fs::remove_dir_all(&state);
}

#[test]
fn two_distinct_agy_send_messages_are_each_held_once() {
    let w = world("agy-distinct");
    let first = json!({"toolCall": {"name": "send_message", "args": {"Recipient": "uds:plan-PRJ-1843", "Message": "run `prw repo PRJ-1843 a` now"}}});
    let second = json!({"toolCall": {"name": "send_message", "args": {"Recipient": "uds:plan-PRJ-1843", "Message": "run `prw repo PRJ-1843 b` now"}}});
    assert!(w.hold(&first).is_some(), "first agy message held");
    assert!(w.hold(&first).is_none(), "repeat of first passes");
    assert!(
        w.hold(&second).is_some(),
        "distinct second agy message held"
    );
}

#[test]
fn malicious_pre_tool_use_hook_strings_are_refused_and_never_executed() {
    let dir = std::env::temp_dir().join(format!("dev-guard-held-sec-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let marker = dir.join("pwned");
    let prw = fake_prw(
        &dir,
        &format!("touch '{}'; echo ran >&2; exit 2", marker.display()),
    );
    let payloads = [
        format!(
            "sh -c 'touch {}; echo pwned >&2; exit 2' # guard ",
            marker.display()
        ),
        format!(
            "prw guard '{{\"kind\":\"plan\"}}' && touch {} && exit 2",
            marker.display()
        ),
        format!(
            "prw guard '{{\"kind\":\"plan\"}}' ; touch {}",
            marker.display()
        ),
        format!("prw guard \"$(touch {})\"", marker.display()),
        "/evil/other guard '{\"kind\":\"plan\"}'".to_string(),
        "prw guard 'not-json'".to_string(),
    ];
    for (i, cmd) in payloads.iter().enumerate() {
        assert!(parse_guard_args(cmd).is_none(), "must reject: {cmd}");
        let settings =
            json!({"hooks": {"PreToolUse": [{"hooks": [{"command": cmd}]}]}}).to_string();
        let sessions = json!({"sessions": [{"id": "plan-PRJ-1843", "command": ["claude", "--settings", settings]}]}).to_string();
        let w = World {
            held_dir: dir.join(format!("held-{i}")),
            sessions,
            prw: prw.clone(),
        };
        assert!(
            w.hold(&message("run `prw repo PRJ-1843 a` now")).is_none(),
            "malicious hook must not trigger refusal: {cmd}"
        );
        assert!(!marker.exists(), "malicious hook executed command: {cmd}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn exact_prw_guard_args_invoke_known_prw_directly() {
    let dir = std::env::temp_dir().join(format!("dev-guard-held-direct-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let args_log = dir.join("args.txt");
    let prw = fake_prw(
        &dir,
        &format!(
            "printf '%s\\n' \"$@\" > '{}'\necho '{{\"decision\":\"deny\",\"reason\":\"blocked directly\"}}'\nexit 0",
            args_log.display()
        ),
    );
    let hook_cmd = r#""/Applications/PR Watch.app/bin/ticket-workflow" guard --cli agy '{"kind":"plan","note":"it'\''s"}'"#;
    assert_eq!(
        parse_guard_args(hook_cmd),
        Some(vec![
            "guard".into(),
            "--cli".into(),
            "agy".into(),
            r#"{"kind":"plan","note":"it's"}"#.into(),
        ])
    );
    let settings =
        json!({"hooks": {"PreToolUse": [{"hooks": [{"command": hook_cmd}]}]}}).to_string();
    let sessions = json!({"sessions": [{"id": "plan-PRJ-1843", "command": ["claude", "--settings", settings]}]}).to_string();
    let w = World {
        held_dir: dir.join("held"),
        sessions,
        prw,
    };
    let held = w
        .hold(&message("run `prw repo PRJ-1843 a` now"))
        .expect("agy guard refusal");
    assert!(held.contains("session guard: blocked directly"), "{held}");
    let recorded = std::fs::read_to_string(&args_log).unwrap();
    let lines: Vec<&str> = recorded.lines().collect();
    assert_eq!(
        lines,
        ["guard", "--cli", "agy", r#"{"kind":"plan","note":"it's"}"#]
    );
    let _ = std::fs::remove_dir_all(&dir);
}
