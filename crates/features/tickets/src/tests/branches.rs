use super::{at_once, names, Branches, Listing};
use prw_core::githost::MockGitHost;
use prw_core::HostError;
use prw_errors::Record;
use prw_store::store;
use prw_types::statedir::StateDir;
use serde_json::json;

#[test]
fn a_key_stands_alone_in_any_case() {
    assert!(names("PRJ-12-void", "PRJ-12"));
    assert!(names("feature/prj-12", "PRJ-12"));
    assert!(!names("PRJ-120-void", "PRJ-12"));
    assert!(!names("XPRJ-12", "PRJ-12"));
    assert!(names("a-PRJ-120-PRJ-12", "PRJ-12"));
}

#[test]
fn look_records_one_branch_error_keeps_old_branches_and_recovers_when_readable() {
    let root = prw_types::fresh_dir("prw-branches-look");
    let dir = StateDir::new(&root);
    std::fs::write(
        dir.config(),
        json!({
            "repos": [
                {"repo": "acme/orders", "name": "orders"},
                {"repo": "acme/billing", "name": "billing"}
            ]
        })
        .to_string(),
    )
    .unwrap();
    let mut conn = store::open(&dir.db()).unwrap();
    let data = json!({"rows": [{"key": "PRJ-12", "category": "new"}]});
    prw_errors::Report::new(
        "tickets:branches:orders",
        "warning",
        "orders: its branches on origin cannot be read",
    )
    .send(&dir)
    .unwrap();

    let mut ok_branches = MockGitHost::new();
    ok_branches.expect_branches().returning(|repo, _| {
        Ok(if repo.name.as_str() == "orders" {
            vec!["feat/PRJ-12".into(), "feat/PRJ-120".into()]
        } else {
            vec!["main".into()]
        })
    });
    let (lines, listing) = Branches {
        state_dir: &dir,
        branches: Some(&ok_branches),
    }
    .look_with(&mut conn, &data, None);
    assert!(lines.is_empty(), "{lines:?}");
    assert_eq!(
        Branches::kept_for(&conn, "PRJ-12"),
        vec!["orders: feat/PRJ-12"]
    );
    assert_eq!(
        listing,
        Listing::Read {
            named: [(
                "PRJ-12".to_string(),
                vec!["orders: feat/PRJ-12".to_string()]
            )]
            .into(),
            failed: Vec::new(),
        }
    );

    let mut failing = MockGitHost::new();
    failing
        .expect_branches()
        .returning(|_, _| Err(HostError::Said("down".into())));
    let (lines, listing) = Branches {
        state_dir: &dir,
        branches: Some(&failing),
    }
    .look_with(&mut conn, &data, None);
    assert!(
        lines[0].contains("origin cannot be read for 2 repos"),
        "{lines:?}"
    );
    assert_eq!(
        Branches::kept_for(&conn, "PRJ-12"),
        vec!["orders: feat/PRJ-12"],
        "previous branches stay on failure"
    );
    let Listing::Read { named, failed } = &listing else {
        panic!("the check read the listing: {listing:?}");
    };
    assert_eq!(
        named.get("PRJ-12"),
        Some(&Branches::kept_for(&conn, "PRJ-12"))
    );
    assert_eq!(failed.len(), 2, "{failed:?}");
    assert!(failed[0].starts_with("orders: "), "{failed:?}");
    assert!(failed[1].starts_with("billing: "), "{failed:?}");
    assert_eq!(Record::list(&conn, false).unwrap().len(), 1);

    let lines = Branches {
        state_dir: &dir,
        branches: Some(&ok_branches),
    }
    .look(&mut conn, &data);
    assert!(lines.is_empty(), "{lines:?}");
    assert_eq!(Record::list(&conn, false).unwrap().len(), 0);

    drop(conn);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn naming_filters_branches_by_whole_key_and_fails_without_gh() {
    let root = prw_types::fresh_dir("prw-branches-name");
    let dir = StateDir::new(&root);
    std::fs::write(
        dir.config(),
        json!({"repos": [{"repo": "acme/orders", "name": "orders"}]}).to_string(),
    )
    .unwrap();

    let mut mock = MockGitHost::new();
    mock.expect_branches_named()
        .times(1)
        .returning(|_, _| Ok(vec!["PRJ-12-work".into(), "PRJ-120-other".into()]));
    let found = Branches {
        state_dir: &dir,
        branches: Some(&mock),
    }
    .naming("PRJ-12")
    .unwrap();
    assert_eq!(found, vec!["orders: PRJ-12-work"]);

    assert!(Branches {
        state_dir: &dir,
        branches: None,
    }
    .naming("PRJ-12")
    .is_err());

    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn look_lists_all_repos_at_once() {
    let repos: Vec<prw_types::settings::Repo> = ["orders", "billing"]
        .iter()
        .map(|name| prw_types::settings::Repo {
            repo: format!("acme/{name}").parse().unwrap(),
            name: name.parse().unwrap(),
            host: String::new(),
            me: None,
            folder: String::new(),
        })
        .collect();
    let started = prw_types::clock::begin();
    let listed = at_once(&repos, |repo| {
        std::thread::sleep(std::time::Duration::from_secs(1));
        Ok(repo.name.as_str().to_string())
    });
    assert!(prw_types::clock::elapsed(started) < 1.5);
    let names: Vec<String> = listed.into_iter().map(Result::unwrap).collect();
    assert_eq!(names, ["orders", "billing"]);
}

fn asked_for(
    keys: Vec<prw_types::TicketKey>,
    times: usize,
    found: fn(&prw_types::settings::Repo) -> Vec<String>,
) -> MockGitHost {
    let mut host = MockGitHost::new();
    host.expect_branches()
        .withf(move |_, asked| asked == keys.as_slice())
        .times(times)
        .returning(move |repo, _| Ok(found(repo)));
    host
}

#[test]
fn look_with_prefetched_queries_only_new_keys() {
    use prw_types::TicketKey;
    use std::collections::HashMap;

    let root = prw_types::fresh_dir("prw-branches-pref");
    let dir = StateDir::new(&root);
    std::fs::write(
        dir.config(),
        json!({
            "repos": [
                {"repo": "acme/orders", "name": "orders"},
                {"repo": "acme/billing", "name": "billing"}
            ]
        })
        .to_string(),
    )
    .unwrap();
    let mut conn = store::open(&dir.db()).unwrap();
    let data = json!({"rows": [
        {"key": "PRJ-1", "category": "new"},
        {"key": "PRJ-2", "category": "new"}
    ]});
    let k1: TicketKey = "PRJ-1".parse().unwrap();
    let k2: TicketKey = "PRJ-2".parse().unwrap();

    let mut by_repo = HashMap::new();
    by_repo.insert("orders".to_string(), vec!["feat/PRJ-1".into()]);
    by_repo.insert("billing".to_string(), vec!["main".into()]);

    let host = asked_for(vec![k2.clone()], 2, |repo| {
        if repo.name.as_str() == "billing" {
            vec!["fix/PRJ-2".into()]
        } else {
            Vec::new()
        }
    });
    let pref = super::PrefetchedBranches {
        asked: &[k1.clone(), k2.clone()],
        by_repo: &by_repo,
        cut: &HashMap::new(),
    };
    let (lines, _) = Branches {
        state_dir: &dir,
        branches: Some(&host),
    }
    .look_with(&mut conn, &data, Some(&pref));
    assert!(lines.is_empty(), "{lines:?}");
    assert_eq!(
        Branches::kept_for(&conn, "PRJ-1"),
        vec!["orders: feat/PRJ-1"]
    );

    let partial = super::PrefetchedBranches {
        asked: &[k1],
        by_repo: &by_repo,
        cut: &HashMap::new(),
    };
    let (lines, _) = Branches {
        state_dir: &dir,
        branches: Some(&host),
    }
    .look_with(&mut conn, &data, Some(&partial));
    assert!(lines.is_empty(), "{lines:?}");
    assert_eq!(
        Branches::kept_for(&conn, "PRJ-1"),
        vec!["orders: feat/PRJ-1"]
    );
    assert_eq!(
        Branches::kept_for(&conn, "PRJ-2"),
        vec!["billing: fix/PRJ-2"]
    );

    drop(conn);
    let _ = std::fs::remove_dir_all(root);
}

fn lines_of(pairs: &[(&str, &[&str])]) -> std::collections::BTreeMap<String, Vec<String>> {
    pairs
        .iter()
        .map(|(key, lines)| {
            (
                (*key).to_string(),
                lines.iter().map(|line| (*line).to_string()).collect(),
            )
        })
        .collect()
}

#[test]
fn a_repo_the_checks_read_missed_is_not_asked_again_and_keeps_its_last_branches() {
    use prw_types::TicketKey;
    use std::collections::HashMap;

    let root = std::env::temp_dir().join(format!("prw-branches-unread-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let dir = StateDir::new(&root);
    std::fs::write(
        dir.config(),
        json!({
            "repos": [
                {"repo": "acme/orders", "name": "orders"},
                {"repo": "acme/billing", "name": "billing"}
            ]
        })
        .to_string(),
    )
    .unwrap();
    let mut conn = store::open(&dir.db()).unwrap();
    let data = json!({"rows": [
        {"key": "PRJ-1", "category": "new"},
        {"key": "PRJ-2", "category": "new"}
    ]});
    let asked: Vec<TicketKey> = vec!["PRJ-1".parse().unwrap(), "PRJ-2".parse().unwrap()];
    let mut host = MockGitHost::new();
    for (name, branch) in [("orders", "feat/PRJ-1"), ("billing", "fix/PRJ-2")] {
        host.expect_branches()
            .withf(move |repo, _| repo.name.as_str() == name)
            .times(1)
            .returning(move |_, _| Ok(vec![branch.to_string()]));
    }
    let branches = Branches {
        state_dir: &dir,
        branches: Some(&host),
    };

    let (lines, listing) = branches.look_with(&mut conn, &data, None);
    assert!(lines.is_empty(), "{lines:?}");
    assert_eq!(
        listing,
        Listing::Read {
            named: lines_of(&[
                ("PRJ-1", &["orders: feat/PRJ-1"]),
                ("PRJ-2", &["billing: fix/PRJ-2"]),
            ]),
            failed: Vec::new(),
        },
        "without the check's read every repo is asked once"
    );

    let mut by_repo = HashMap::new();
    by_repo.insert(
        "orders".to_string(),
        vec!["feat/PRJ-1".to_string(), "feat/PRJ-2".to_string()],
    );
    let only_orders = super::PrefetchedBranches {
        asked: &asked,
        by_repo: &by_repo,
        cut: &HashMap::new(),
    };
    let (lines, listing) = branches.look_with(&mut conn, &data, Some(&only_orders));
    assert_eq!(
        listing,
        Listing::Read {
            named: lines_of(&[
                ("PRJ-1", &["orders: feat/PRJ-1"]),
                ("PRJ-2", &["orders: feat/PRJ-2", "billing: fix/PRJ-2"]),
            ]),
            failed: vec!["billing: this check could not read the repo".into()],
        },
        "billing is not asked again: it keeps its branches and is named as not read"
    );
    assert!(
        lines.is_empty(),
        "a repo the check could not read opens no warning: {lines:?}"
    );
    assert_eq!(Record::list(&conn, false).unwrap().len(), 0, "no warning");

    by_repo.insert("billing".to_string(), vec!["fix/PRJ-2-retry".to_string()]);
    let both = super::PrefetchedBranches {
        asked: &asked,
        by_repo: &by_repo,
        cut: &HashMap::new(),
    };
    let (lines, listing) = branches.look_with(&mut conn, &data, Some(&both));
    assert!(lines.is_empty(), "{lines:?}");
    assert_eq!(
        listing,
        Listing::Read {
            named: lines_of(&[
                ("PRJ-1", &["orders: feat/PRJ-1"]),
                ("PRJ-2", &["orders: feat/PRJ-2", "billing: fix/PRJ-2-retry"]),
            ]),
            failed: Vec::new(),
        },
        "billing read again by the check replaces its kept branches"
    );
    assert_eq!(Record::list(&conn, false).unwrap().len(), 0);

    drop(conn);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_repo_whose_branch_list_was_cut_keeps_its_last_branches_and_says_why() {
    use prw_types::TicketKey;
    use std::collections::HashMap;

    let root = prw_types::fresh_dir("prw-branches-cut");
    let dir = StateDir::new(&root);
    std::fs::write(
        dir.config(),
        json!({"repos": [{"repo": "acme/orders", "name": "orders"}]}).to_string(),
    )
    .unwrap();
    let mut conn = store::open(&dir.db()).unwrap();
    let named = lines_of(&[("PRJ-1", &["orders: feat/PRJ-1"])]);
    prw_store::keep::Keep::on(&conn)
        .note_put("ticket-branches", "all", &json!(named).to_string())
        .unwrap();
    let data = json!({"rows": [{"key": "PRJ-1", "category": "new"}]});
    let asked: Vec<TicketKey> = vec!["PRJ-1".parse().unwrap()];
    let by_repo = HashMap::from([("orders".to_string(), vec!["main".to_string()])]);
    let cut = HashMap::from([("orders".to_string(), "HTTP 502".to_string())]);
    let host = asked_for(asked.clone(), 0, |_| Vec::new());

    let (lines, listing) = Branches {
        state_dir: &dir,
        branches: Some(&host),
    }
    .look_with(
        &mut conn,
        &data,
        Some(&super::PrefetchedBranches {
            asked: &asked,
            by_repo: &by_repo,
            cut: &cut,
        }),
    );

    assert_eq!(
        listing,
        Listing::Read {
            named,
            failed: vec!["orders: HTTP 502".into()],
        },
        "the old list does not count as read"
    );
    assert_eq!(
        Branches::kept_for(&conn, "PRJ-1"),
        vec!["orders: feat/PRJ-1"]
    );
    assert_eq!(
        lines,
        ["origin cannot be read for 1 repo: orders: HTTP 502"]
    );
    assert_eq!(Record::list(&conn, false).unwrap().len(), 1, "one warning");

    drop(conn);
    let _ = std::fs::remove_dir_all(root);
}

struct ManyRepos {
    root: std::path::PathBuf,
    dir: StateDir,
    keys: Vec<prw_types::TicketKey>,
    by_repo: std::collections::HashMap<String, Vec<String>>,
}

impl ManyRepos {
    fn new(name: &str, repos: usize, tickets: usize) -> ManyRepos {
        let root = prw_types::fresh_dir(name);
        let dir = StateDir::new(&root);
        let names: Vec<String> = (0..repos).map(|at| format!("repo{at}")).collect();
        let listed: Vec<_> = names
            .iter()
            .map(|name| json!({"repo": format!("acme/{name}"), "name": name}))
            .collect();
        std::fs::write(dir.config(), json!({ "repos": listed }).to_string()).unwrap();
        let keys = (0..tickets)
            .map(|at| format!("PRJ-{}", (at * 37) % 1000 + 1).parse().unwrap())
            .collect();
        let by_repo = names
            .into_iter()
            .map(|name| (name, vec!["main".to_string()]))
            .collect();
        ManyRepos {
            root,
            dir,
            keys,
            by_repo,
        }
    }

    fn data(&self) -> serde_json::Value {
        let rows: Vec<_> = self
            .keys
            .iter()
            .map(|key| json!({"key": key.to_string(), "category": "new"}))
            .collect();
        json!({ "rows": rows })
    }

    fn look(&self, host: Option<&MockGitHost>, asked: &[prw_types::TicketKey]) -> Vec<String> {
        let mut conn = store::open(&self.dir.db()).unwrap();
        let pref = super::PrefetchedBranches {
            asked,
            by_repo: &self.by_repo,
            cut: &std::collections::HashMap::new(),
        };
        Branches {
            state_dir: &self.dir,
            branches: host.map(|host| host as &dyn prw_core::githost::GitHost),
        }
        .look_with(&mut conn, &self.data(), Some(&pref))
        .0
    }
}

impl Drop for ManyRepos {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

#[test]
fn the_asked_keys_are_compared_once_per_ticket_whatever_the_repos() {
    let world = ManyRepos::new("prw-branches-once", 50, 200);

    let lines = world.look(None, &world.keys);

    assert!(lines.is_empty(), "{lines:?}");
    assert_eq!(super::asked_checks(&world.dir), 200);
}

#[test]
fn every_repo_is_asked_once_for_the_tickets_not_asked_before_in_the_read_order() {
    let world = ManyRepos::new("prw-branches-once-new", 50, 200);
    let fresh: Vec<prw_types::TicketKey> = [
        world.keys[150].clone(),
        world.keys[7].clone(),
        world.keys[42].clone(),
    ]
    .into_iter()
    .collect();
    let asked: Vec<prw_types::TicketKey> = world
        .keys
        .iter()
        .filter(|key| !fresh.contains(key))
        .cloned()
        .collect();
    let in_read_order = vec![
        world.keys[7].clone(),
        world.keys[42].clone(),
        world.keys[150].clone(),
    ];
    let three_new = asked_for(in_read_order, 50, |_| Vec::new());

    let lines = world.look(Some(&three_new), &asked);

    assert!(lines.is_empty(), "{lines:?}");
    assert_eq!(super::asked_checks(&world.dir), 200);
}

mod random_texts {
    use proptest::prelude::*;
    use testkit::Texts;

    use super::super::names;

    proptest! {
        #[test]
        fn a_branch_name_is_searched_for_a_key_without_stopping(
            branch in Texts::new()
                .pieces(&["PRJ-12", "prj-12", "feature/", "-", "\u{130}", "\u{df}", "\u{e9}"])
                .samples(&["feature/prj-12-retry", "\u{130}PRJ-12\u{130}"])
                .strategy()
        ) {
            let _ = names(&branch, "PRJ-12");
            let _ = names(&branch, &branch);
        }
    }
}
