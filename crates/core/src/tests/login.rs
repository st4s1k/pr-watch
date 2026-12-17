use crate::githost::MockGitHost;
use crate::githost::Unread;
use crate::reach::Reach;
use prw_types::settings::Repo;

use super::Wrong;

#[test]
fn wrong_check_accepts_signed_in_gh_when_repo_me_is_empty() {
    let repo = Repo::at("", "acme/orders".parse().unwrap());
    super::LoginCache::clear();
    let mut account = MockGitHost::new();
    account
        .expect_login()
        .withf(|host| host == "github.com")
        .times(1)
        .returning(|_| Ok("me".parse().unwrap()));

    assert_eq!(Wrong::check(&account, &repo), Ok(()));
}

#[test]
fn wrong_check_rejects_empty_gh_login_when_repo_me_is_empty() {
    let repo = Repo::at("", "acme/orders".parse().unwrap());
    super::LoginCache::clear();
    let mut account = MockGitHost::new();
    account
        .expect_login()
        .withf(|host| host == "github.com")
        .times(1)
        .returning(|_| {
            Err(Unread {
                why: "GitHub is not signed in".into(),
                reach: Reach::Offline,
            })
        });

    assert_eq!(
        Wrong::check(&account, &repo),
        Err(Wrong::Unknown("GitHub is not signed in".into()))
    );
}

#[test]
fn wrong_check_rejects_other_login_when_repo_me_is_set() {
    let mut repo = Repo::at("ghe.acme.test", "acme/orders".parse().unwrap());
    repo.me = Some("me".parse().unwrap());
    let mut account = MockGitHost::new();
    account
        .expect_login()
        .withf(|host| host == "ghe.acme.test")
        .times(1)
        .returning(|_| Ok("other".parse().unwrap()));

    assert_eq!(
        Wrong::check(&account, &repo),
        Err(Wrong::Other("other".parse().unwrap()))
    );

    super::LoginCache::clear();
    let mut failing = MockGitHost::new();
    failing.expect_login().returning(|_| {
        Err(Unread {
            why: "offline".into(),
            reach: Reach::Offline,
        })
    });
    assert_eq!(
        Wrong::check(&failing, &repo),
        Err(Wrong::Unknown("offline".into()))
    );
}

#[test]
fn login_cache_calls_github_once_for_three_repos_on_same_host_and_shares_with_resolve_login() {
    use crate::config::Settings;
    use prw_types::statedir::StateDir;
    use serde_json::json;

    super::LoginCache::clear();
    let dir = std::env::temp_dir().join(format!("prw-login-cache-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let state_dir = StateDir::new(&dir);
    std::fs::write(
        state_dir.config(),
        json!({
            "repos": [
                {"repo": "acme/one", "name": "one"},
                {"repo": "acme/two", "name": "two"},
                {"repo": "acme/three", "name": "three"}
            ]
        })
        .to_string(),
    )
    .unwrap();

    let mut account = MockGitHost::new();
    account
        .expect_login()
        .withf(|host| host == "github.com")
        .times(1)
        .returning(|_| Ok("me".parse().unwrap()));

    let repos = Settings::of(&state_dir).watched_with_logins(Some(&account));
    assert_eq!(repos.len(), 3);
    assert!(repos
        .iter()
        .all(|r| r.me.as_ref().map(prw_types::GitLogin::as_str) == Some("me")));

    let resolved =
        Settings::resolve_login(Repo::at("", "acme/four".parse().unwrap()), Some(&account));
    assert_eq!(
        resolved.me.as_ref().map(prw_types::GitLogin::as_str),
        Some("me")
    );
    let _ = std::fs::remove_dir_all(&dir);
}
