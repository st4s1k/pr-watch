use mockall::predicate::eq;
use prw_core::githost::GitHost;
use prw_core::githost::MockGitHost;
use prw_core::githost::Unread;
use prw_core::process::{Failed, STOPPED};
use prw_core::reach::Reach;
use prw_types::gitlogin::GitLogin;
use prw_types::reposlug::RepoSlug;
use serde_json::{json, Value};

use super::GithubChecks;
use crate::github::{SILENT, UNCHECKED};
use crate::Error;

fn unread(why: &str, reach: Reach) -> Unread {
    Unread {
        why: why.into(),
        reach,
    }
}

fn offline() -> Unread {
    unread("error connecting to github.example.com", Reach::Offline)
}

fn orders(more: &[Value]) -> Value {
    let mut repos = vec![json!({"repo": "acme/orders", "name": "orders"})];
    repos.extend(more.iter().cloned());
    json!({"me": "me", "repos": repos})
}

fn mock_host(setup: impl FnOnce(&mut MockGitHost)) -> MockGitHost {
    let mut account = MockGitHost::new();
    setup(&mut account);
    account
}

fn readable_repos(login: fn() -> Result<Option<GitLogin>, Failed>) -> MockGitHost {
    mock_host(|account| {
        account.expect_quick_login().returning(move |_| login());
        account.expect_unreadable().returning(|_, _| None);
    })
}

fn checked(account: &dyn GitHost, clean: &Value) -> (Value, Value) {
    let asked = GithubChecks::of(Ok(account)).checks(clean);
    (Value::Object(asked.errors), Value::Object(asked.notes))
}

#[test]
fn a_login_and_a_repo_that_answer_give_no_error_and_no_note() {
    let account = mock_host(|account| {
        account
            .expect_quick_login()
            .with(eq("github.com"))
            .returning(|_| Ok("me".parse().ok()));
        account
            .expect_unreadable()
            .with(
                eq("github.com"),
                eq("acme/orders".parse::<RepoSlug>().unwrap()),
            )
            .returning(|_, _| None);
    });
    assert_eq!(checked(&account, &orders(&[])), (json!({}), json!({})));
}

#[test]
fn a_save_goes_through_while_github_does_not_answer() {
    let account = mock_host(|account| {
        account.expect_quick_login().returning(|_| {
            Err(Failed::Reach {
                reach: Reach::Offline,
                why: offline().why,
            })
        });
        account
            .expect_unreadable()
            .returning(|_, _| Some(offline()));
    });
    let (errors, notes) = checked(&account, &orders(&[]));
    assert_eq!(errors, json!({}));
    assert_eq!(notes["repos.0"], UNCHECKED);
    assert_eq!(notes["github.com"], SILENT);
}

#[test]
fn a_save_goes_through_on_a_host_not_signed_in_with_a_note() {
    let account = mock_host(|account| {
        account.expect_quick_login().returning(|_| Ok(None));
        account.expect_unreadable().never();
    });
    let (errors, notes) = checked(&account, &orders(&[]));
    assert_eq!(errors, json!({}));
    assert_eq!(
        notes,
        json!({"github.com": "GitHub is not signed in on github.com: paste a token in Settings › Accounts"})
    );
}

#[test]
fn a_login_as_someone_else_names_both() {
    let account = readable_repos(|| Ok("octo".parse().ok()));
    let (errors, _) = checked(
        &account,
        &json!({"repos": [{"repo": "acme/orders", "name": "orders", "me": "me"}]}),
    );
    assert_eq!(
        errors,
        json!({"repos.0": "GitHub is signed in as octo, not me"})
    );
    let (resolved, _) = checked(&account, &orders(&[]));
    assert_eq!(resolved, json!({}));
}

#[test]
fn a_repo_that_answers_no_refuses_while_another_gets_no_answer() {
    let mut account = MockGitHost::new();
    account
        .expect_quick_login()
        .returning(|_| Ok("me".parse().ok()));
    account
        .expect_unreadable()
        .with(
            eq("github.com"),
            eq("acme/orders".parse::<RepoSlug>().unwrap()),
        )
        .returning(|_, _| Some(offline()));
    account
        .expect_unreadable()
        .with(
            eq("github.com"),
            eq("acme/ghost".parse::<RepoSlug>().unwrap()),
        )
        .returning(|_, _| Some(unread("Not Found (HTTP 404)", Reach::Answered)));
    let ghost = json!({"repo": "acme/ghost", "name": "ghost"});
    let (errors, notes) = checked(&account, &orders(&[ghost]));
    assert_eq!(
        errors,
        json!({"repos.1": "not readable on GitHub: Not Found (HTTP 404)"})
    );
    assert_eq!(notes["repos.0"], UNCHECKED);
}

#[test]
fn a_repo_on_another_host_asks_that_hosts_login_under_its_own_field() {
    let mut account = MockGitHost::new();
    account
        .expect_quick_login()
        .with(eq("github.com"))
        .returning(|_| Ok("me".parse().ok()));
    account
        .expect_quick_login()
        .with(eq("ghe.acme.test"))
        .returning(|_| Ok("me".parse().ok()));
    account.expect_unreadable().returning(|_, _| None);
    let other = json!({"repo": "acme/ledger", "host": "ghe.acme.test", "me": "me.acme"});
    let (errors, _) = checked(&account, &orders(&[other]));
    assert_eq!(
        errors,
        json!({"repos.1": "GitHub is signed in as me, not me.acme"})
    );
}

#[test]
fn with_no_github_host_each_login_and_each_repo_names_why() {
    let asked = GithubChecks::of(Err("GitHub is not configured")).checks(&orders(&[]));
    assert_eq!(
        Value::Object(asked.errors),
        json!({
            "host:github.com": "GitHub is not configured",
            "repos.0": "not readable on GitHub: GitHub is not configured",
        })
    );
}

#[test]
fn a_login_that_could_not_be_read_says_why_and_asks_for_no_token() {
    let account = readable_repos(|| {
        Err(Failed::Reach {
            reach: Reach::Turned,
            why: "the keychain did not give the GitHub token: it is locked".into(),
        })
    });

    let (errors, notes) = checked(&account, &orders(&[]));

    assert_eq!(
        errors,
        json!({"host:github.com": "the keychain did not give the GitHub token: it is locked"})
    );
    assert_eq!(notes, json!({}));
}

#[test]
fn the_login_is_said_and_a_silent_github_is_named_so() {
    let mut account = MockGitHost::new();
    account
        .expect_login()
        .with(eq("github.com"))
        .returning(|_| Ok("me".parse().unwrap()));
    assert_eq!(
        GithubChecks::of(Ok(&account)).login_of("github.com").ok(),
        Some("me".into())
    );
    let mut silent = MockGitHost::new();
    silent.expect_login().returning(|_| Err(offline()));
    let refused = GithubChecks::of(Ok(&silent)).login_of("github.com");
    assert!(matches!(refused, Err(Error::Refused(why)) if why == SILENT));
}

#[test]
fn a_call_killed_at_its_limit_got_no_answer_and_one_stopped_with_its_check_was_never_asked() {
    let timed_out = unread("gh did not answer in time", Failed::TimedOut.reach());
    assert!(GithubChecks::silent(&timed_out));
    let stopped = format!("gh {STOPPED}");
    let said = unread(&stopped, Failed::Said(stopped.clone()).reach());
    assert!(!GithubChecks::silent(&said));
}
