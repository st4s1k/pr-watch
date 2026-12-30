use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use super::Config;
use prw_types::fresh_dir;

#[test]
fn an_install_saved_while_a_text_is_saved_at_the_same_moment_keeps_both() {
    let dir = fresh_dir("prw-install-race");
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

#[test]
fn fresh_install_keeps_autonomous_write_flags_off_and_preserves_existing_on_reinstall() {
    let dir = fresh_dir("prw-install-defaults");
    let state_dir = StateDir::new(&dir);
    let account = crate::check::tests::signed_in();

    Config::new(&state_dir)
        .first("github.com", &["acme/api"], None, Ok(&account))
        .unwrap();
    let fresh = prw_core::config::Settings::of(&state_dir);
    assert!(!fresh.auto_fix());
    assert!(!fresh.auto_push());
    assert!(!fresh.post_every_reply());
    assert!(!fresh.solve_conflicts());
    assert!(!fresh.ask_reviewers());
    assert!(!fresh.ask_again());

    prw_settings::apply::Apply::of(&state_dir).set("auto_fix.on", &json!(true), "test");
    Config::new(&state_dir)
        .first("github.com", &["acme/api", "acme/web"], None, Ok(&account))
        .unwrap();
    let kept = prw_core::config::Settings::of(&state_dir);
    assert!(kept.auto_fix());
    assert!(!kept.auto_push());
    assert!(!kept.post_every_reply());
    assert!(!kept.solve_conflicts());
    assert!(!kept.ask_reviewers());
    assert!(!kept.ask_again());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn broken_config_propagates_parse_error_without_overwriting_file() {
    let dir = fresh_dir("prw-install-broken");
    let state_dir = StateDir::new(&dir);
    let broken = "{\"repos\": [";
    std::fs::write(state_dir.config(), broken).unwrap();
    let account = crate::check::tests::signed_in();

    let result = Config::new(&state_dir).first("github.com", &[], None, Ok(&account));
    assert!(
        matches!(
            result,
            Err(crate::Error::SettingsFile(prw_settings::Error::Config(_)))
        ),
        "{result:?}"
    );
    assert_eq!(std::fs::read_to_string(state_dir.config()).unwrap(), broken);
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn install_run_creates_private_state_dir_and_config_file() {
    use std::os::unix::fs::PermissionsExt;

    let root = fresh_dir("prw-install-private-perms");
    let state_dir = StateDir::new(root.join("state"));
    let programs = crate::check::tests::tools_found();
    let account = crate::check::tests::signed_in();

    let install = crate::install::Install {
        host: "github.com",
        repos: &["acme/api"],
        ..crate::install::Install::default()
    };
    install
        .run(&state_dir, &programs, None, Ok(&account))
        .unwrap();

    assert_eq!(
        std::fs::metadata(&*state_dir).unwrap().permissions().mode() & 0o777,
        0o700
    );
    assert_eq!(
        std::fs::metadata(state_dir.config())
            .unwrap()
            .permissions()
            .mode()
            & 0o777,
        0o600
    );
    let _ = std::fs::remove_dir_all(&root);
}
