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
    let root = std::env::temp_dir().join(format!("prw-branches-look-{}", std::process::id()));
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
    let root = std::env::temp_dir().join(format!("prw-branches-name-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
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

#[test]
fn look_with_prefetched_queries_only_new_keys() {
    use prw_types::TicketKey;
    use std::collections::HashMap;

    let root = std::env::temp_dir().join(format!("prw-branches-pref-{}", std::process::id()));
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
    let k1: TicketKey = "PRJ-1".parse().unwrap();
    let k2: TicketKey = "PRJ-2".parse().unwrap();

    let mut by_repo = HashMap::new();
    by_repo.insert("orders".to_string(), vec!["feat/PRJ-1".into()]);
    by_repo.insert("billing".to_string(), vec!["main".into()]);

    let mut none_needed = MockGitHost::new();
    none_needed.expect_branches().times(0);
    let pref = super::PrefetchedBranches {
        asked: &[k1.clone(), k2.clone()],
        by_repo: &by_repo,
    };
    let (lines, _) = Branches {
        state_dir: &dir,
        branches: Some(&none_needed),
    }
    .look_with(&mut conn, &data, Some(&pref));
    assert!(lines.is_empty(), "{lines:?}");
    assert_eq!(
        Branches::kept_for(&conn, "PRJ-1"),
        vec!["orders: feat/PRJ-1"]
    );

    let mut one_new = MockGitHost::new();
    let expected_k2 = k2.clone();
    one_new
        .expect_branches()
        .withf(move |_, keys| keys == [expected_k2.clone()])
        .times(2)
        .returning(|repo, _| {
            Ok(if repo.name.as_str() == "billing" {
                vec!["fix/PRJ-2".into()]
            } else {
                Vec::new()
            })
        });
    let partial = super::PrefetchedBranches {
        asked: &[k1],
        by_repo: &by_repo,
    };
    let (lines, _) = Branches {
        state_dir: &dir,
        branches: Some(&one_new),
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
