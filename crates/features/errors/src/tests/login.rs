use prw_core::config::Settings;
use prw_core::githost::MockGitHost;
use prw_core::login::LoginCache;
use prw_store::store;
use prw_types::fresh_dir;

use super::*;
use crate::report::tests::kept_notices;

fn confirmed_as(state_dir: &StateDir, login: &'static str) -> bool {
    let mut account = MockGitHost::new();
    account
        .expect_login()
        .returning(move |_| Ok(login.parse().unwrap()));
    LoginCache::clear();
    let repos = Settings::of(state_dir).watched();
    Login {
        state_dir,
        repo: &repos[0],
        account: &account,
    }
    .confirmed()
}

fn open_records(state_dir: &StateDir) -> Vec<Record> {
    Record::list(&store::open(&state_dir.db()).unwrap(), false).unwrap()
}

#[test]
fn someone_elses_login_is_told_with_notifications_off_and_closed_once_it_is_yours() {
    let state_dir = StateDir::new(fresh_dir("prw-login-other"));
    std::fs::write(
        state_dir.config(),
        r#"{"notifications": {"on": false}, "repos": [{"repo": "acme/orders", "me": "alice"}]}"#,
    )
    .unwrap();
    let notices = kept_notices();

    assert!(!confirmed_as(&state_dir, "bob"));
    assert_eq!(
        notices.messages(),
        ["orders: GitHub is signed in as bob, not as alice: nothing is written there"]
    );
    assert_eq!(open_records(&state_dir)[0].severity, "critical");

    assert!(confirmed_as(&state_dir, "alice"));
    assert!(open_records(&state_dir).is_empty());
    let _ = std::fs::remove_dir_all(&state_dir);
}
