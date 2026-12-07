use std::path::Path;

use prw_core::account::MockAccount;
use prw_store::store;
use prw_types::clock;
use serde_json::json;

use super::HistoryFind;

fn hosts(list: &[&str]) -> Vec<String> {
    list.iter().map(|h| (*h).to_string()).collect()
}

fn search_line(repo: &str, n: u64, title: &str, closed: &str, merged: &str) -> String {
    format!(
        "https://github.com/repos/{repo}\t{n}\t{title}\tclosed\t{closed}\t{merged}\thttps://github.com/{repo}/pull/{n}\n"
    )
}

#[test]
fn no_search_while_history_is_closed() {
    let conn = store::open(Path::new(":memory:")).unwrap();
    let mut account = MockAccount::new();
    account.expect_searched().times(0);

    let found = HistoryFind {
        conn: &conn,
        account: &account,
        hosts: &hosts(&["github.com"]),
        round: 1_763_300_000,
        now: 1_763_300_000,
    }
    .run(false)
    .unwrap();

    assert_eq!(found, json!({"at": {}, "prs": []}));
}

#[test]
fn one_search_per_host_per_round() {
    let conn = store::open(Path::new(":memory:")).unwrap();
    let mut account = MockAccount::new();
    account
        .expect_searched()
        .withf(|host, query, _| host == "github.com" && query == "is:pr author:@me is:closed")
        .times(1)
        .returning(|_, _, _| {
            Ok(search_line(
                "acme/harbor",
                214,
                "Add retry",
                "2026-11-16T10:00:00Z",
                "2026-11-16T10:00:00Z",
            ))
        });
    account
        .expect_searched()
        .withf(|host, query, _| host == "git.example" && query == "is:pr author:@me is:closed")
        .times(1)
        .returning(|_, _, _| Ok(String::new()));

    let hosts = hosts(&["github.com", "git.example"]);
    let round = clock::parse("2026-11-16T12:00:00Z").unwrap();
    HistoryFind {
        conn: &conn,
        account: &account,
        hosts: &hosts,
        round,
        now: round,
    }
    .run(true)
    .unwrap();

    let again = HistoryFind {
        conn: &conn,
        account: &account,
        hosts: &hosts,
        round,
        now: round + 5,
    }
    .run(true)
    .unwrap();
    assert_eq!(again["prs"].as_array().map(Vec::len), Some(1));
}

#[test]
fn after_the_first_search_only_those_closed_since_a_day_before_it() {
    let conn = store::open(Path::new(":memory:")).unwrap();
    let t1 = clock::parse("2026-11-16T12:00:00Z").unwrap();
    let t2 = clock::parse("2026-11-16T12:05:00Z").unwrap();

    let mut account = MockAccount::new();
    account
        .expect_searched()
        .withf(|_, query, _| query == "is:pr author:@me is:closed")
        .times(1)
        .returning(|_, _, _| {
            Ok(search_line(
                "acme/harbor",
                214,
                "First",
                "2026-11-16T10:00:00Z",
                "2026-11-16T10:00:00Z",
            ))
        });
    account
        .expect_searched()
        .withf(|_, query, _| query == "is:pr author:@me is:closed closed:>=2026-11-15T12:00:00Z")
        .times(1)
        .returning(|_, _, _| {
            Ok(search_line(
                "acme/harbor",
                215,
                "Second",
                "2026-11-16T12:03:00Z",
                "",
            ))
        });

    let hosts = hosts(&["github.com"]);
    HistoryFind {
        conn: &conn,
        account: &account,
        hosts: &hosts,
        round: t1,
        now: t1,
    }
    .run(true)
    .unwrap();

    let second = HistoryFind {
        conn: &conn,
        account: &account,
        hosts: &hosts,
        round: t2,
        now: t2,
    }
    .run(true)
    .unwrap();
    let prs = second["prs"].as_array().unwrap();
    assert_eq!(prs.len(), 2);
    assert_eq!(prs[0]["key"], "acme/harbor#215");
    assert_eq!(prs[0]["state"], "closed");
    assert_eq!(prs[1]["key"], "acme/harbor#214");
    assert_eq!(prs[1]["state"], "merged");
}

#[test]
fn a_close_github_lists_late_is_found_by_the_next_search() {
    let conn = store::open(Path::new(":memory:")).unwrap();
    let t1 = clock::parse("2026-11-16T12:00:00Z").unwrap();
    let closed = "2026-11-16T11:59:50Z";

    let mut account = MockAccount::new();
    account
        .expect_searched()
        .times(1)
        .returning(|_, _, _| Ok(String::new()));
    account
        .expect_searched()
        .times(1)
        .returning(move |_, query, _| {
            let since = query
                .split_once("closed:>=")
                .and_then(|(_, since)| clock::parse(since));
            Ok(if since <= clock::parse(closed) {
                search_line("acme/harbor", 214, "Late", closed, "")
            } else {
                String::new()
            })
        });

    let hosts = hosts(&["github.com"]);
    let search_at = |now| {
        HistoryFind {
            conn: &conn,
            account: &account,
            hosts: &hosts,
            round: now,
            now,
        }
        .run(true)
        .unwrap()
    };
    search_at(t1);
    let found = search_at(t1 + 300);

    assert_eq!(found["prs"][0]["key"], "acme/harbor#214");
}
