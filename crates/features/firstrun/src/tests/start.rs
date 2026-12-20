use prw_core::githost::MockGitHost;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use super::Ask;

#[test]
fn start_writes_per_repo_host_without_top_level_github_host_or_me() {
    let dir = std::env::temp_dir().join(format!("prw-firstrun-start-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let state_dir = StateDir::new(&dir);

    let mut account = MockGitHost::new();
    account
        .expect_login()
        .withf(|host| host == "ghe.acme.test")
        .returning(|_| Ok("octo".parse().unwrap()));
    account
        .expect_unreadable()
        .withf(|host, repo| host == "ghe.acme.test" && repo.as_str() == "acme/api")
        .returning(|_, _| None);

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
