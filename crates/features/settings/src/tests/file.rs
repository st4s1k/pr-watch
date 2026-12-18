use std::fs;

use prw_core::githost::{MockGitHost, Unread};
use prw_core::reach::Reach;
use prw_types::statedir::StateDir;
use serde_json::json;

use super::ConfigFile;

fn world(name: &str, config: &serde_json::Value) -> StateDir {
    let dir = std::env::temp_dir().join(format!("prw-file-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let state_dir = StateDir::new(&dir);
    fs::write(state_dir.config(), config.to_string()).unwrap();
    state_dir
}

#[test]
fn me_returns_host_login_when_config_omits_me() {
    let state_dir = world(
        "me-host",
        &json!({
            "repos": [{"repo": "acme/api", "host": "ghe.acme.test"}]
        }),
    );
    let mut account = MockGitHost::new();
    account
        .expect_login()
        .withf(|host| host == "ghe.acme.test")
        .returning(|_| Ok("octo".parse().unwrap()));

    let got = ConfigFile::of(&state_dir)
        .get("me", Some(&account))
        .unwrap();
    assert_eq!(got, "octo\n");
}

#[test]
fn me_falls_back_to_signed_in_host() {
    let state_dir = world(
        "me-fallback",
        &json!({
            "repos": [
                {"repo": "acme/api", "host": "a.acme.test"},
                {"repo": "acme/web", "host": "b.acme.test"}
            ]
        }),
    );
    let mut account = MockGitHost::new();
    account.expect_login().returning(|host| match host {
        "b.acme.test" => Ok("work-octo".parse().unwrap()),
        _ => Err(Unread {
            why: "Not signed in".into(),
            reach: Reach::Answered,
        }),
    });

    let got = ConfigFile::of(&state_dir)
        .get("me", Some(&account))
        .unwrap();
    assert_eq!(got, "work-octo\n");
}

#[test]
fn me_keeps_legacy_config_me_when_present() {
    let state_dir = world("me-legacy", &json!({"me": "legacy-octo"}));
    let got = ConfigFile::of(&state_dir).get("me", None).unwrap();
    assert_eq!(got, "legacy-octo\n");
}

#[test]
fn a_config_that_does_not_parse_is_a_problem_with_or_without_its_backup() {
    let state_dir = world("problem", &json!({"repos": []}));
    assert!(ConfigFile::of(&state_dir).problem().is_null());

    fs::write(
        state_dir.config(),
        "{\"repos\": [\n  {\"repo\": \"acme/api\"\n  {}]}",
    )
    .unwrap();
    let problem = ConfigFile::of(&state_dir).problem();
    assert!(
        problem["text"].as_str().unwrap().contains("parse"),
        "{problem}"
    );
    assert_eq!(problem["hasBackup"], false);
    assert_eq!(problem["path"], json!(state_dir.config()));

    fs::write(state_dir.config().with_extension("json.bak"), "{}").unwrap();
    assert_eq!(ConfigFile::of(&state_dir).problem()["hasBackup"], true);

    fs::write(state_dir.config(), "{}").unwrap();
    assert!(
        ConfigFile::of(&state_dir).problem().is_null(),
        "a fixed file: no bar"
    );
}
