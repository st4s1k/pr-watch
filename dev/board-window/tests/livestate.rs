// The dev chat's Stop hook (src/livestate.rs): a press told on a job PR or ticket with no live read goes back once.
use prw_dev::livestate::LiveState;
use serde_json::json;

fn said(text: &str) -> String {
    json!({"type": "assistant", "message": {"content": [{"type": "text", "text": text}]}})
        .to_string()
}
fn ran(cmd: &str) -> String {
    json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "name": "Bash", "input": {"command": cmd}}]}}).to_string()
}
fn user() -> String {
    json!({"type": "user", "message": {"content": "go"}}).to_string()
}

#[test]
fn the_two_past_cases_go_back() {
    let recap = [
        user(),
        ran("cat plan.md"),
        said("Press Approve on PRJ-2110."),
    ]
    .join("\n");
    let r = LiveState::block(&json!({}), &recap).unwrap();
    assert!(r.contains("on PRJ-2110 and read no live state"));
    let code = [
        user(),
        ran("grep -rn aside src"),
        said("Press Set aside on orders #195."),
    ]
    .join("\n");
    assert!(LiveState::block(&json!({}), &code)
        .unwrap()
        .contains("orders #195"));
    assert!(LiveState::block(
        &json!({}),
        &[user(), said("Press Set aside on orders#195.")].join("\n")
    )
    .unwrap()
    .contains("orders #195"));
}

#[test]
fn a_live_read_in_the_turn_passes() {
    for cmd in [
        "gh pr view 195 --repo x/orders",
        "gh pr checks 195",
        "git -C ~/.pr-watch/checkouts/orders status",
        "prw status",
        "sqlite3 ~/.pr-watch/pr-watch.db 'select 1'",
    ] {
        let t = [user(), ran(cmd), said("Press Set aside on orders #195.")].join("\n");
        assert!(LiveState::block(&json!({}), &t).is_none(), "{cmd}");
    }
}

#[test]
fn a_read_of_an_earlier_turn_does_not_count_and_no_press_passes() {
    let old = [
        user(),
        ran("gh pr view 195"),
        user(),
        said("Press Set aside on orders #195."),
    ]
    .join("\n");
    assert!(LiveState::block(&json!({}), &old).is_some());
    assert!(LiveState::block(
        &json!({}),
        &[user(), said("Orders #195 is merged.")].join("\n")
    )
    .is_none());
}

#[test]
fn the_second_stop_passes() {
    let t = [user(), said("Press Set aside on orders #195.")].join("\n");
    assert!(LiveState::block(&json!({"stop_hook_active": true}), &t).is_none());
}

/// The hook's binary run in a HOME whose dev-mode.json says `mode`: its exit code
fn stop_in(mode: &str) -> Option<i32> {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let home = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("livestate-{mode}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(home.join(".pr-watch")).unwrap();
    std::fs::write(
        home.join(".pr-watch/dev-mode.json"),
        json!({"mode": mode}).to_string(),
    )
    .unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_dev-live-state"))
        .env("HOME", &home)
        .stdin(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let hook = json!({"session_title": "pr-watch-dev", "last_assistant_message": "Press Set aside on orders #195."});
    child
        .stdin
        .take()
        .unwrap()
        .write_all(hook.to_string().as_bytes())
        .unwrap();
    let code = child.wait().unwrap().code();
    let _ = std::fs::remove_dir_all(&home);
    code
}

#[test]
fn mode_remote_still_goes_back() {
    assert_eq!(stop_in("remote"), Some(2));
    assert_eq!(stop_in("away"), Some(2));
}
