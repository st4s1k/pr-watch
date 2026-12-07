use prw_core::account::MockAccount;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use super::Ask;

#[test]
fn start_writes_per_repo_host_without_top_level_github_host_or_me() {
    let dir = std::env::temp_dir().join(format!("prw-firstrun-start-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let state_dir = StateDir::new(&dir);

    let mut account = MockAccount::new();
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
