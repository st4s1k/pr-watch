use prw_dev::held::World;
use serde_json::{json, Value};

struct Temp(World, std::path::PathBuf);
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

fn world(name: &str) -> Temp {
    let dir =
        std::env::temp_dir().join(format!("dev-guard-held-test-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let guard = "grep -q 'TMPDIR\\|prw repo' && { echo 'outside its folders' >&2; exit 2; }; exit 0 # guard ";
    let settings = json!({"hooks": {"PreToolUse": [{"hooks": [{"command": guard}]}]}}).to_string();
    let sessions = json!({"sessions": [{"id": "plan-PRJ-1843", "command": ["claude", "--settings", settings]}]}).to_string();
    Temp(
        World {
            held_dir: dir.join("held"),
            sessions,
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
    let guard = "in=$(cat); echo r >> \"$PRW_STATE_DIR/errors.log\"; case \"$in\" in *'prw repo'*|*'<path>'*) echo no >&2; exit 2;; esac; exit 0 # guard ";
    let settings = json!({"hooks": {"PreToolUse": [{"hooks": [{"command": guard}]}]}}).to_string();
    let sessions = json!({"sessions": [{"id": "plan-PRJ-1843", "command": ["claude", "--settings", settings]}]}).to_string();
    let w = World {
        held_dir: w.held_dir.clone(),
        sessions,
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
