use std::path::Path;

use prw_core::githost::EndedPr;
use prw_core::githost::MockGitHost;
use prw_store::store;
use prw_types::clock;
use prw_types::PrNumber;
use serde_json::json;

use super::HistoryFind;

fn hosts(list: &[&str]) -> Vec<String> {
    list.iter().map(|h| (*h).to_string()).collect()
}

fn mock_host() -> MockGitHost {
    MockGitHost::new()
}

fn host_as(login: &str) -> MockGitHost {
    let login = login.to_string();
    let mut account = mock_host();
    account
        .expect_login()
        .returning(move |_| Ok(login.parse().unwrap()));
    account
}

fn node(
    repo: &str,
    n: u64,
    title: &str,
    closed: &str,
    merged: &str,
    branch: &str,
    body: &str,
) -> EndedPr {
    EndedPr {
        repo: repo.into(),
        number: PrNumber::new(n),
        title: title.into(),
        url: format!("https://github.com/{repo}/pull/{n}"),
        head: branch.into(),
        body: body.into(),
        closed: closed.into(),
        merged: (!merged.is_empty()).then(|| merged.into()),
    }
}

#[test]
fn no_search_while_history_is_closed() {
    let conn = store::open(Path::new(":memory:")).unwrap();
    let mut account = host_as("ann");
    account.expect_my_ended().times(0);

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
    let mut account = host_as("ann");
    account
        .expect_my_ended()
        .withf(|host, since| host == "github.com" && since.is_none())
        .times(1)
        .returning(|_, _| {
            Ok(vec![node(
                "acme/harbor",
                214,
                "Add retry",
                "2026-11-16T10:00:00Z",
                "2026-11-16T10:00:00Z",
                "main",
                "",
            )])
        });
    account
        .expect_my_ended()
        .withf(|host, since| host == "git.example" && since.is_none())
        .times(1)
        .returning(|_, _| Ok(vec![]));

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

    let mut account = host_as("ann");
    account
        .expect_my_ended()
        .withf(|_, since| since.is_none())
        .times(1)
        .returning(|_, _| {
            Ok(vec![node(
                "acme/harbor",
                214,
                "First",
                "2026-11-16T10:00:00Z",
                "2026-11-16T10:00:00Z",
                "main",
                "",
            )])
        });
    account
        .expect_my_ended()
        .withf(|_, since| since.as_deref() == Some("2026-11-15T12:00:00Z"))
        .times(1)
        .returning(|_, _| {
            Ok(vec![node(
                "acme/harbor",
                215,
                "Second",
                "2026-11-16T12:03:00Z",
                "",
                "main",
                "",
            )])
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

    let mut account = host_as("ann");
    account
        .expect_my_ended()
        .times(1)
        .returning(|_, _| Ok(vec![]));
    account
        .expect_my_ended()
        .times(1)
        .returning(move |_, since| {
            let since = since.as_deref().and_then(clock::parse);
            Ok(if since <= clock::parse(closed) {
                vec![node("acme/harbor", 214, "Late", closed, "", "main", "")]
            } else {
                vec![]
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

#[test]
fn a_found_pr_carries_the_ticket_its_branch_names_first() {
    let conn = store::open(Path::new(":memory:")).unwrap();
    let closed = "2026-11-16T10:00:00Z";
    let mut account = host_as("ann");
    account.expect_my_ended().times(1).returning(move |_, _| {
        Ok(vec![
            node(
                "acme/harbor",
                1,
                "PRJ-1: Add retry",
                closed,
                closed,
                "PRJ-2-retry",
                "",
            ),
            node(
                "acme/harbor",
                2,
                "Fix retry",
                closed,
                "",
                "fix-retry",
                "Closes PRJ-3",
            ),
            node("acme/harbor", 3, "Tidy", closed, "", "tidy", ""),
        ])
    });

    let found = HistoryFind {
        conn: &conn,
        account: &account,
        hosts: &hosts(&["github.com"]),
        round: 1_763_300_000,
        now: 1_763_300_000,
    }
    .run(true)
    .unwrap();

    let ticket = |key: &str| {
        found["prs"]
            .as_array()
            .unwrap()
            .iter()
            .find(|pr| pr["key"] == key)
            .map(|pr| pr["ticket"].clone())
    };
    assert_eq!(ticket("acme/harbor#1"), Some(json!("PRJ-2")));
    assert_eq!(ticket("acme/harbor#2"), Some(json!("PRJ-3")));
    assert_eq!(ticket("acme/harbor#3"), Some(json!("")));
}

#[test]
fn switching_account_on_a_host_reads_the_new_account_and_hides_the_old() {
    let conn = store::open(Path::new(":memory:")).unwrap();
    let host = "ghe.history-switch.test";
    let hosts = hosts(&[host]);
    let t1 = clock::parse("2026-11-16T12:00:00Z").unwrap();
    let t2 = clock::parse("2026-11-16T12:05:00Z").unwrap();
    let t3 = clock::parse("2026-11-16T12:10:00Z").unwrap();

    prw_core::login::LoginCache::put(host, "ann".parse().unwrap(), t1);
    let mut ann_host = mock_host();
    ann_host
        .expect_my_ended()
        .withf(move |h, since| h == host && since.is_none())
        .times(1)
        .returning(|_, _| {
            Ok(vec![
                node(
                    "acme/orders",
                    1,
                    "Ann 1",
                    "2026-11-16T10:00:00Z",
                    "2026-11-16T10:00:00Z",
                    "main",
                    "",
                ),
                node(
                    "acme/orders",
                    2,
                    "Ann 2",
                    "2026-11-16T11:00:00Z",
                    "",
                    "main",
                    "",
                ),
            ])
        });

    let first = HistoryFind {
        conn: &conn,
        account: &ann_host,
        hosts: &hosts,
        round: t1,
        now: t1,
    }
    .run(true)
    .unwrap();
    assert_eq!(first["prs"].as_array().map(Vec::len), Some(2));

    prw_core::login::LoginCache::put(host, "ben".parse().unwrap(), t2);
    let mut ben_host = mock_host();
    ben_host
        .expect_my_ended()
        .withf(move |h, since| h == host && since.is_none())
        .times(1)
        .returning(|_, _| {
            Ok(vec![node(
                "acme/billing",
                9,
                "Ben 9",
                "2026-11-16T09:00:00Z",
                "2026-11-16T09:00:00Z",
                "main",
                "",
            )])
        });

    let second = HistoryFind {
        conn: &conn,
        account: &ben_host,
        hosts: &hosts,
        round: t2,
        now: t2,
    }
    .run(true)
    .unwrap();
    let second_keys: Vec<&str> = second["prs"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|p| p["key"].as_str())
        .collect();
    assert_eq!(second_keys, vec!["acme/billing#9"]);

    let mut closed_host = mock_host();
    closed_host.expect_my_ended().times(0);
    let closed = HistoryFind {
        conn: &conn,
        account: &closed_host,
        hosts: &hosts,
        round: t2,
        now: t2,
    }
    .run(false)
    .unwrap();
    let closed_keys: Vec<&str> = closed["prs"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|p| p["key"].as_str())
        .collect();
    assert_eq!(closed_keys, vec!["acme/billing#9"]);

    prw_core::login::LoginCache::put(host, "ann".parse().unwrap(), t3);
    let mut ann_back = mock_host();
    ann_back
        .expect_my_ended()
        .withf(move |h, since| h == host && since.is_some())
        .times(1)
        .returning(|_, _| Ok(vec![]));

    let third = HistoryFind {
        conn: &conn,
        account: &ann_back,
        hosts: &hosts,
        round: t3,
        now: t3,
    }
    .run(true)
    .unwrap();
    let third_keys: Vec<&str> = third["prs"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|p| p["key"].as_str())
        .collect();
    assert_eq!(third_keys, vec!["acme/orders#2", "acme/orders#1"]);
}

#[test]
fn old_history_note_without_account_is_cleared_by_migration() {
    let conn = store::open(Path::new(":memory:")).unwrap();
    let host = "ghe.history-mig.test";
    let t1 = clock::parse("2026-11-16T12:00:00Z").unwrap();
    let old = json!({
        "at": { host: "2026-11-16T12:00:00Z" },
        "prs": [{
            "key": "acme/orders#1",
            "host": host,
            "title": "Old",
            "state": "merged",
            "day": "2026-11-16T10:00:00Z",
            "url": "https://github.com/acme/orders/pull/1",
            "ticket": ""
        }]
    });
    prw_store::keep::Keep::on(&conn)
        .serve_put(super::FOUND_KEY, &old.to_string())
        .unwrap();
    conn.write(|tx| tx.exec("DELETE FROM serve WHERE name = 'history-found'", []))
        .unwrap();

    assert_eq!(HistoryFind::kept(&conn), json!({"at": {}, "prs": []}));

    prw_core::login::LoginCache::put(host, "ann".parse().unwrap(), t1);
    let mut account = mock_host();
    account
        .expect_my_ended()
        .withf(move |h, since| h == host && since.is_none())
        .times(1)
        .returning(|_, _| Ok(vec![]));

    HistoryFind {
        conn: &conn,
        account: &account,
        hosts: &hosts(&[host]),
        round: t1,
        now: t1,
    }
    .run(true)
    .unwrap();
}
