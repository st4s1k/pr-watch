use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use super::Config;

#[test]
fn an_install_saved_while_a_text_is_saved_at_the_same_moment_keeps_both() {
    let dir = std::env::temp_dir().join(format!("prw-install-race-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let state_dir = StateDir::new(&dir);
    let (paused, paused_rx) = std::sync::mpsc::sync_channel(1);
    let (go, go_rx) = std::sync::mpsc::sync_channel(1);
    let folder = dir.clone();
    let waiter = std::thread::spawn(move || {
        let state_dir = StateDir::new(folder);
        let account = crate::check::tests::signed_in();
        prw_core::configlock::ConfigLock::on_next_acquire(move || {
            paused.send(()).unwrap();
            go_rx.recv().unwrap();
        });
        Config::new(&state_dir)
            .first("github.com", &["acme/api"], None, Ok(&account))
            .unwrap();
    });
    paused_rx
        .recv_timeout(std::time::Duration::from_secs(30))
        .unwrap();
    let done =
        prw_settings::apply::Apply::of(&state_dir).set("jira_team", &json!("platform"), "test");
    assert_eq!(done["ok"], json!(true), "{done}");
    go.send(()).unwrap();
    waiter.join().unwrap();
    let saved: Value =
        serde_json::from_str(&std::fs::read_to_string(state_dir.config()).unwrap()).unwrap();
    assert_eq!(saved["repos"][0]["repo"], json!("acme/api"), "{saved}");
    assert_eq!(saved["jira_team"], json!("platform"), "{saved}");
    let _ = std::fs::remove_dir_all(&dir);
}
