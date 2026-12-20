use prw_core::githost::MockGitHost;
use prw_core::process::Failed;
use prw_types::gitlogin::GitLogin;
use prw_types::statedir::StateDir;

use super::Remote;

fn problems(name: &str, repos: &str, account: &MockGitHost) -> Vec<(String, String)> {
    let folder = std::env::temp_dir().join(format!("prw-health-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("a folder");
    let state_dir = StateDir::new(&folder);
    let config = format!(r#"{{"me": "me", "repos": {repos}}}"#);
    std::fs::write(state_dir.config(), config).expect("a config");
    let found = Remote {
        state_dir: &state_dir,
        account,
    }
    .problems();
    let _ = std::fs::remove_dir_all(&folder);
    found.into_iter().map(|one| (one.id, one.text)).collect()
}

fn problem(id: &str, text: &str) -> (String, String) {
    (id.into(), text.into())
}

const ORDERS: &str = r#"[{"repo": "acme/orders", "name": "orders"}]"#;

fn host_login(
    answer: impl Fn(&str) -> Result<Option<GitLogin>, Failed> + Send + Sync + 'static,
) -> MockGitHost {
    let mut account = MockGitHost::new();
    account.expect_quick_login().returning(answer);
    account
}

fn signed_in() -> MockGitHost {
    host_login(|_| Ok("me".parse().ok()))
}

#[test]
fn an_empty_login_says_the_host_is_not_signed_in() {
    let mut account = host_login(|_| Ok(None));
    account
        .expect_quick_repo()
        .returning(|_, _| Err(Failed::Said("read".into())));

    assert_eq!(
        problems("empty", ORDERS, &account),
        [problem("login:github.com", "Not signed in on github.com")]
    );
}

#[test]
fn a_network_failure_at_the_login_is_no_problem() {
    let account = host_login(|_| Err(Failed::TimedOut));

    assert_eq!(problems("network", ORDERS, &account), []);
}

#[test]
fn a_refused_login_says_why_on_one_line_and_reads_no_repo() {
    let mut account = host_login(|_| Err(Failed::Said("HTTP 401:\n  Bad credentials\n".into())));
    account
        .expect_quick_repo()
        .returning(|_, _| Err(Failed::Said("read".into())));

    assert_eq!(
        problems("refused", ORDERS, &account),
        [problem(
            "login:github.com",
            "GitHub refused the token on github.com: HTTP 401: Bad credentials"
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
        problems("unread", ORDERS, &account),
        [problem(
            "repo:orders",
            "orders: cannot read acme/orders (HTTP 404)"
        )]
    );
}

#[test]
fn with_no_repos_github_com_is_checked() {
    let account = host_login(|_| Ok(None));

    assert_eq!(
        problems("norepos", "[]", &account),
        [problem("login:github.com", "Not signed in on github.com")]
    );
}

fn check_json(name: &str, repos: &str, account: &MockGitHost) -> serde_json::Value {
    let folder = std::env::temp_dir().join(format!("prw-health-gh-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("a folder");
    let state_dir = StateDir::new(&folder);
    let config = format!(r#"{{"me": "me", "repos": {repos}, "auto_review": {{"on": false}}}}"#);
    std::fs::write(state_dir.config(), config).expect("a config");
    let mut sessions = prw_core::sessions::MockSessions::new();
    sessions.expect_list().returning(Vec::new);
    let json = crate::health::Health::check(
        &state_dir,
        &prw_store::registry::Registry::default(),
        Ok(account),
        &sessions,
        |_| None,
    )
    .json();
    let _ = std::fs::remove_dir_all(&folder);
    json
}

fn row<'a>(json: &'a serde_json::Value, id: &str) -> &'a serde_json::Value {
    json["checks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["id"] == id)
        .unwrap_or_else(|| panic!("missing row {id} in {json}"))
}

#[test]
fn network_failures_show_amber_not_reached_rows_without_token_fix() {
    let offline = host_login(|_| Err(Failed::TimedOut));
    let json = check_json("offline", ORDERS, &offline);
    for id in ["login:github.com", "repo:orders"] {
        let r = row(&json, id);
        assert_eq!(r["level"], "amber", "{id}: {r}");
        assert_eq!(r["text"], "not reached", "{id}: {r}");
        assert_eq!(
            r["fix"], "Check your network or VPN, then press Check again.",
            "{id}: {r}"
        );
    }
    assert_eq!(json["green"], true);

    let two = r#"[{"repo": "acme/orders", "name": "orders"}, {"repo": "acme/billing", "name": "billing"}]"#;
    let mut one_timeout = signed_in();
    one_timeout.expect_quick_repo().returning(|_, repo| {
        if repo.as_str() == "acme/orders" {
            Err(Failed::TimedOut)
        } else {
            Ok(())
        }
    });
    let json = check_json("one-timeout", two, &one_timeout);
    assert_eq!(row(&json, "repo:orders")["level"], "amber");
    assert_eq!(row(&json, "repo:orders")["text"], "not reached");
    assert_eq!(row(&json, "repo:billing")["level"], "green");

    let mut not_found = signed_in();
    not_found
        .expect_quick_repo()
        .returning(|_, _| Err(Failed::Said("HTTP 404".into())));
    let json = check_json("404", ORDERS, &not_found);
    assert_eq!(row(&json, "repo:orders")["level"], "red");

    let signed_out = host_login(|_| Ok(None));
    let json = check_json("signed-out", ORDERS, &signed_out);
    assert_eq!(row(&json, "login:github.com")["level"], "red");
}
