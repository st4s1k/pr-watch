use std::path::Path;

use prw_core::githost::MockGitHost;
use prw_core::login::Wrong;
use prw_types::settings::Repo;

use crate::store;

use super::*;

const NOW: i64 = 1_800_000_000;

fn repo(me: Option<&str>) -> Repo {
    Repo {
        repo: "acme/orders".parse().unwrap(),
        name: "orders".parse().unwrap(),
        host: String::new(),
        me: me.and_then(|me| me.parse().ok()),
        folder: String::new(),
    }
}

fn me(repo: &Repo) -> Option<&str> {
    repo.me.as_ref().map(prw_types::GitLogin::as_str)
}

fn account(calls: usize, who: &'static str) -> MockGitHost {
    let mut host = MockGitHost::new();
    host.expect_login()
        .times(calls)
        .returning(move |_| Ok(who.parse().unwrap()));
    host
}

fn kept(conn: &Db, who: &str, at: i64) {
    LoginNote::on(conn).keep("github.com", &who.parse().unwrap(), at);
}

#[test]
fn a_note_under_an_hour_old_names_the_account_without_asking_github() {
    LoginCache::clear();
    let conn = store::open(Path::new(":memory:")).unwrap();
    kept(&conn, "alice", NOW - 600);
    let host = account(0, "alice");
    let found = SignedIn {
        conn: Some(&conn),
        account: Some(&host),
    }
    .named(repo(None), NOW);
    assert_eq!(me(&found), Some("alice"));
}

#[test]
fn an_old_or_missing_note_asks_github_once_and_the_next_command_finds_it_kept() {
    for (name, age) in [("old", Some(3601)), ("none", None)] {
        LoginCache::clear();
        let conn = store::open(Path::new(":memory:")).unwrap();
        if let Some(age) = age {
            kept(&conn, "old-name", NOW - age);
        }
        let host = account(1, "alice");
        let signed = SignedIn {
            conn: Some(&conn),
            account: Some(&host),
        };
        assert_eq!(me(&signed.named(repo(None), NOW)), Some("alice"), "{name}");
        assert_eq!(
            LoginNote::on(&conn).fresh("github.com", NOW),
            Some((NOW, "alice".parse().unwrap())),
            "{name}"
        );
        LoginCache::clear();
        assert_eq!(
            me(&signed.named(repo(None), NOW + 5)),
            Some("alice"),
            "{name}"
        );
    }
}

#[test]
fn a_name_in_the_config_asks_nobody() {
    LoginCache::clear();
    let conn = store::open(Path::new(":memory:")).unwrap();
    let host = account(0, "alice");
    let found = SignedIn {
        conn: Some(&conn),
        account: Some(&host),
    }
    .named(repo(Some("bob")), NOW);
    assert_eq!(me(&found), Some("bob"));
}

#[test]
fn a_store_that_cannot_be_read_asks_github() {
    LoginCache::clear();
    let host = account(1, "alice");
    let found = SignedIn {
        conn: None,
        account: Some(&host),
    }
    .named(repo(None), NOW);
    assert_eq!(me(&found), Some("alice"));
}

#[test]
fn a_write_is_still_checked_with_github_after_the_name_came_from_the_store() {
    LoginCache::clear();
    let conn = store::open(Path::new(":memory:")).unwrap();
    kept(&conn, "alice", prw_types::clock::now());
    let quiet = account(0, "alice");
    let found = SignedIn {
        conn: Some(&conn),
        account: Some(&quiet),
    }
    .named(repo(None), prw_types::clock::now());
    assert_eq!(me(&found), Some("alice"));
    assert_eq!(Wrong::check(&account(1, "alice"), &found), Ok(()));
    LoginCache::clear();
    assert_eq!(
        Wrong::check(&account(1, "carol"), &found),
        Err(Wrong::Other("carol".parse().unwrap()))
    );
}
