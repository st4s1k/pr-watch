use prw_core::account::MockAccount;
use prw_core::gh::Failed;
use prw_core::statedir::StateDir;

use super::Remote;

fn problems(name: &str, repos: &str, account: MockAccount) -> Vec<(String, String)> {
    let folder = std::env::temp_dir().join(format!("prw-health-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("a folder");
    let state_dir = StateDir::new(&folder);
    let config = format!(r#"{{"me": "me", "repos": {repos}}}"#);
    std::fs::write(state_dir.config(), config).expect("a config");
    let found = Remote {
        state_dir: &state_dir,
        account: &account,
    }
    .problems();
    let _ = std::fs::remove_dir_all(&folder);
    found.into_iter().map(|one| (one.id, one.text)).collect()
}

fn problem(id: &str, text: &str) -> (String, String) {
    (id.into(), text.into())
}

const ORDERS: &str = r#"[{"repo": "acme/orders", "name": "orders"}]"#;

fn signed_in() -> MockAccount {
    let mut account = MockAccount::new();
    account
        .expect_quick_login()
        .returning(|_| Ok("me\n".into()));
    account
}

#[test]
fn an_empty_login_says_gh_is_not_logged_in() {
    let mut account = MockAccount::new();
    account.expect_quick_login().returning(|_| Ok("\n".into()));
    account
        .expect_quick_repo()
        .returning(|_, _| Err(Failed::Said("read".into())));

    assert_eq!(
        problems("empty", ORDERS, account),
        [problem(
            "login:github.com",
            "gh is not logged in on github.com"
        )]
    );
}

#[test]
fn a_network_failure_at_the_login_is_no_problem() {
    let mut account = MockAccount::new();
    account
        .expect_quick_login()
        .returning(|_| Err(Failed::TimedOut));

    assert_eq!(problems("network", ORDERS, account), []);
}

#[test]
fn a_refused_login_says_why_on_one_line_and_reads_no_repo() {
    let mut account = MockAccount::new();
    account
        .expect_quick_login()
        .returning(|_| Err(Failed::Said("HTTP 401:\n  Bad credentials\n".into())));
    account
        .expect_quick_repo()
        .returning(|_, _| Err(Failed::Said("read".into())));

    assert_eq!(
        problems("refused", ORDERS, account),
        [problem(
            "login:github.com",
            "gh cannot sign in on github.com: HTTP 401: Bad credentials"
        )]
    );
}

#[test]
fn a_repo_that_cannot_be_read_is_named_with_why() {
    let mut account = signed_in();
    account
        .expect_quick_repo()
        .returning(|_, _| Err(Failed::Said("HTTP 404".into())));

    assert_eq!(
        problems("unread", ORDERS, account),
        [problem(
            "repo:orders",
            "orders: cannot read acme/orders (HTTP 404)"
        )]
    );
}

#[test]
fn with_no_repos_github_com_is_checked() {
    let mut account = MockAccount::new();
    account
        .expect_quick_login()
        .returning(|_| Ok(String::new()));

    assert_eq!(
        problems("norepos", "[]", account),
        [problem(
            "login:github.com",
            "gh is not logged in on github.com"
        )]
    );
}
