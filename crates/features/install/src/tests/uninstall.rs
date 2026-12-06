use super::*;
use mockall::predicate::eq;
use prw_core::session::ClientError;
use prw_core::sessions::MockSessions;
use serde_json::json;
use std::path::{Path, PathBuf};

fn home(name: &str) -> (PathBuf, StateDir) {
    let home = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(format!("../../../target/{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&home);
    let state = StateDir::new(home.join("state"));
    fs::create_dir_all(home.join(".claude")).unwrap();
    fs::create_dir_all(&state).unwrap();
    std::env::set_var("HOME", &home);
    std::env::set_var("CLAUDE_CONFIG_DIR", home.join(".claude"));
    (home, state)
}

fn listing(ids: &[&str]) -> Vec<serde_json::Value> {
    ids.iter().map(|id| json!({"id": id})).collect()
}

#[test]
fn a_dry_run_names_each_live_session_and_ends_none() {
    let (home, state) = home("uninstall-dry");
    let mut sessions = MockSessions::new();
    sessions.expect_list().returning(|| listing(&["s1"]));
    sessions.expect_end().never();
    let ask = Ask {
        keep: true,
        dry: true,
        leave_app: false,
    };

    let done = Uninstall::new(&state, &sessions, &ask).run().unwrap();

    assert_eq!(done.lines[0], "would end the session s1");
    assert_eq!(done.left, Vec::<String>::new());
    let _ = fs::remove_dir_all(home);
}

#[test]
fn each_live_session_is_ended_once_and_one_that_stays_is_left() {
    let (home, state) = home("uninstall-end");
    let mut sessions = MockSessions::new();
    let mut lists = vec![listing(&["s2"]), listing(&["s1", "s2"])];
    sessions
        .expect_list()
        .times(2)
        .returning(move || lists.pop().unwrap_or_default());
    let s1: SessionId = "s1".parse().unwrap();
    let s2: SessionId = "s2".parse().unwrap();
    sessions
        .expect_end()
        .with(eq(s1))
        .times(1)
        .returning(|_| Ok(()));
    sessions
        .expect_end()
        .with(eq(s2))
        .times(1)
        .returning(|id| Err(ClientError::NoAnswer(id.to_string())));
    let ask = Ask {
        keep: true,
        dry: false,
        leave_app: false,
    };

    let done = Uninstall::new(&state, &sessions, &ask).run().unwrap();

    assert_eq!(done.lines[0], "ended the session s1");
    assert!(
        done.lines[1].starts_with("the session s2 did not end: "),
        "{:?}",
        done.lines
    );
    assert_eq!(done.left, ["session s2: it did not end"]);
    assert!(state.exists(), "keep leaves the state folder");
    let _ = fs::remove_dir_all(home);
}
