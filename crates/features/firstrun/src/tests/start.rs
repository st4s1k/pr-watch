use prw_core::githost::MockGitHost;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use super::Ask;

fn signed_in_on(wanted: &'static str) -> MockGitHost {
    let mut account = MockGitHost::new();
    account
        .expect_login()
        .withf(move |host| host == wanted)
        .returning(|_| Ok("octo".parse().unwrap()));
    account
        .expect_unreadable()
        .withf(move |host, repo| host == wanted && repo.as_str() == "acme/api")
        .returning(|_, _| None);
    account
}

#[test]
fn start_writes_per_repo_host_without_top_level_github_host_or_me() {
    let dir = std::env::temp_dir().join(format!("prw-firstrun-start-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let state_dir = StateDir::new(&dir);

    let account = signed_in_on("ghe.acme.test");

    let repos = vec!["acme/api".to_string()];
    let ask = Ask {
        host: "ghe.acme.test",
        repos: &repos,
        review: true,
        preset: None,
    };
    ask.save_config(&state_dir, None, Ok(&account)).unwrap();

    let saved: Value =
        serde_json::from_str(&std::fs::read_to_string(state_dir.config()).unwrap()).unwrap();
    assert_eq!(saved["repos"][0]["host"], json!("ghe.acme.test"));
    assert!(saved.get("github_host").is_none(), "{saved}");
    assert!(saved.get("me").is_none(), "{saved}");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_watched_repo_ticked_again_keeps_its_settings_when_github_spells_it_in_capitals() {
    let repos = vec!["Acme/Orders".to_string()];
    let ask = Ask {
        host: "github.com",
        repos: &repos,
        review: true,
        preset: None,
    };
    let saved =
        json!({"repos": [{"repo": "acme/orders", "name": "orders-main", "auto_review": false}]});

    let raw = ask.compose(Some(saved));

    assert_eq!(raw["repos"].as_array().map(Vec::len), Some(1), "{raw}");
    assert_eq!(raw["repos"][0]["name"], json!("orders-main"), "{raw}");
    assert_eq!(raw["repos"][0]["auto_review"], json!(false), "{raw}");
}

#[test]
fn a_first_run_saved_while_a_usage_key_is_saved_at_the_same_moment_keeps_both() {
    let dir = std::env::temp_dir().join(format!("prw-firstrun-race-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("config.json"), json!({"me": "octo"}).to_string()).unwrap();
    let state_dir = StateDir::new(&dir);
    let (paused, paused_rx) = std::sync::mpsc::sync_channel(1);
    let (go, go_rx) = std::sync::mpsc::sync_channel(1);
    let folder = dir.clone();
    let waiter = std::thread::spawn(move || {
        let state_dir = StateDir::new(folder);
        let account = signed_in_on("github.com");
        prw_core::configlock::ConfigLock::on_next_acquire(move || {
            paused.send(()).unwrap();
            go_rx.recv().unwrap();
        });
        let repos = vec!["acme/api".to_string()];
        let ask = Ask {
            host: "github.com",
            repos: &repos,
            review: true,
            preset: None,
        };
        ask.save_config(&state_dir, None, Ok(&account)).unwrap();
    });
    paused_rx
        .recv_timeout(std::time::Duration::from_secs(30))
        .unwrap();
    let done = prw_settings::apply::Apply::of(&state_dir).set("usage.week", &json!("20"), "test");
    assert_eq!(done["ok"], json!(true), "{done}");
    go.send(()).unwrap();
    waiter.join().unwrap();
    let saved: Value =
        serde_json::from_str(&std::fs::read_to_string(state_dir.config()).unwrap()).unwrap();
    assert_eq!(saved["repos"][0]["repo"], json!("acme/api"), "{saved}");
    assert_eq!(saved["usage"]["week"], json!(20), "{saved}");
    let _ = std::fs::remove_dir_all(&dir);
}
