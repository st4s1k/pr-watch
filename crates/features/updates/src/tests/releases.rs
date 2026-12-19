use std::path::Path;

use prw_core::here::Here;
use prw_core::releasefeed::MockReleaseFeed;
use prw_store::store;
use prw_types::statedir::StateDir;
use serde_json::json;

use super::{Edition, Release};
use crate::look::Look;
use crate::migration::Migration;
use crate::system::System;

fn release_entry(tag: &str, assets: &[&str]) -> serde_json::Value {
    let assets: Vec<_> = assets.iter().map(|name| json!({"name": name})).collect();
    json!({
        "tag_name": tag,
        "draft": false,
        "prerelease": false,
        "published_at": "2026-12-06T00:00:00Z",
        "body": "Notes",
        "html_url": format!("https://github.com/acme/pr-watch/releases/tag/{tag}"),
        "assets": assets,
    })
}

#[test]
fn app_edition_picks_app_zip_when_dev_zip_is_present() {
    let entries = [release_entry(
        "v1.0.0",
        &[
            "PR-Watch-v1.0.0.zip",
            "PR-Watch-v1.0.0.zip.sha256",
            "PR-Watch-Plus-v1.0.0.zip",
            "PR-Watch-Plus-v1.0.0.zip.sha256",
            "PR-Watch-Dev-v1.0.0.zip",
            "PR-Watch-Dev-v1.0.0.zip.sha256",
        ],
    )];

    let found = Release::updates(&entries, Edition::App, System::Mac);

    assert_eq!(found.len(), 1);
    assert_eq!(found[0].archive, "PR-Watch-v1.0.0.zip");
    assert_eq!(found[0].sha, "PR-Watch-v1.0.0.zip.sha256");
}

#[test]
fn edition_plus_assets() {
    let entries = [release_entry(
        "v1.0.0",
        &[
            "PR-Watch-v1.0.0.zip",
            "PR-Watch-v1.0.0.zip.sha256",
            "PR-Watch-Plus-v1.0.0.zip",
            "PR-Watch-Plus-v1.0.0.zip.sha256",
            "PR-Watch-Dev-v1.0.0.zip",
            "PR-Watch-Dev-v1.0.0.zip.sha256",
        ],
    )];

    let found = Release::updates(&entries, Edition::Plus, System::Mac);

    assert_eq!(found.len(), 1);
    assert_eq!(found[0].archive, "PR-Watch-Plus-v1.0.0.zip");
    assert_eq!(found[0].sha, "PR-Watch-Plus-v1.0.0.zip.sha256");
    assert_eq!(Edition::Plus.dmg_name("v1.0.0"), "PR-Watch-Plus-v1.0.0.dmg");
    assert_eq!(Edition::App.dmg_name("v1.0.0"), "PR-Watch-v1.0.0.dmg");
    assert_eq!(Edition::Dev.dmg_name("v1.0.0"), "PR-Watch-Dev-v1.0.0.dmg");
}

#[test]
fn dev_edition_picks_dev_zip_when_both_are_present() {
    let entries = [release_entry(
        "v1.0.0",
        &[
            "PR-Watch-v1.0.0.zip",
            "PR-Watch-v1.0.0.zip.sha256",
            "PR-Watch-Dev-v1.0.0.zip",
            "PR-Watch-Dev-v1.0.0.zip.sha256",
        ],
    )];

    let found = Release::updates(&entries, Edition::Dev, System::Mac);

    assert_eq!(found.len(), 1);
    assert_eq!(found[0].archive, "PR-Watch-Dev-v1.0.0.zip");
    assert_eq!(found[0].sha, "PR-Watch-Dev-v1.0.0.zip.sha256");
}

#[test]
fn each_edition_skips_releases_without_its_own_zip() {
    let app_only = [release_entry(
        "v1.0.0",
        &["PR-Watch-v1.0.0.zip", "PR-Watch-v1.0.0.zip.sha256"],
    )];
    let dev_only = [release_entry(
        "v1.0.0",
        &["PR-Watch-Dev-v1.0.0.zip", "PR-Watch-Dev-v1.0.0.zip.sha256"],
    )];

    assert!(Release::updates(&app_only, Edition::Dev, System::Mac).is_empty());
    assert!(Release::updates(&app_only, Edition::Plus, System::Mac).is_empty());
    assert!(Release::updates(&dev_only, Edition::App, System::Mac).is_empty());
    assert!(Release::updates(&dev_only, Edition::Plus, System::Mac).is_empty());
}

#[test]
fn each_system_picks_its_own_archive_from_a_mixed_release() {
    let entries = [release_entry(
        "v1.2.0",
        &[
            "PR-Watch-v1.2.0.zip",
            "PR-Watch-v1.2.0.zip.sha256",
            "PR-Watch-Plus-v1.2.0.zip",
            "PR-Watch-Plus-v1.2.0.zip.sha256",
            "PR-Watch-Dev-v1.2.0.zip",
            "PR-Watch-Dev-v1.2.0.zip.sha256",
            "PR-Watch-v1.2.0-linux-x86_64.tar.gz",
            "PR-Watch-v1.2.0-linux-x86_64.tar.gz.sha256",
            "PR-Watch-v1.2.0-windows-x86_64.zip",
            "PR-Watch-v1.2.0-windows-x86_64.zip.sha256",
        ],
    )];

    let mac = Release::updates(&entries, Edition::Plus, System::Mac);
    assert_eq!(mac.len(), 1);
    assert_eq!(mac[0].archive, "PR-Watch-Plus-v1.2.0.zip");

    for edition in [Edition::App, Edition::Plus, Edition::Dev] {
        let linux = Release::updates(&entries, edition, System::Linux);
        assert_eq!(linux.len(), 1);
        assert_eq!(linux[0].archive, "PR-Watch-v1.2.0-linux-x86_64.tar.gz");
        assert_eq!(linux[0].sha, "PR-Watch-v1.2.0-linux-x86_64.tar.gz.sha256");

        let windows = Release::updates(&entries, edition, System::Windows);
        assert_eq!(windows.len(), 1);
        assert_eq!(windows[0].archive, "PR-Watch-v1.2.0-windows-x86_64.zip");
        assert_eq!(windows[0].sha, "PR-Watch-v1.2.0-windows-x86_64.zip.sha256");
    }
}

#[test]
fn linux_and_windows_skip_releases_with_only_mac_files() {
    let mac_only = [release_entry(
        "v1.2.0",
        &[
            "PR-Watch-v1.2.0.zip",
            "PR-Watch-v1.2.0.zip.sha256",
            "PR-Watch-Plus-v1.2.0.zip",
            "PR-Watch-Plus-v1.2.0.zip.sha256",
        ],
    )];

    assert!(Release::updates(&mac_only, Edition::Plus, System::Linux).is_empty());
    assert!(Release::updates(&mac_only, Edition::Plus, System::Windows).is_empty());
}

#[test]
fn bridge_plus_user_picks_plus_zip() {
    let root = std::env::temp_dir().join(format!("prw-bridge-plus-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let state = root.join("state");
    let app = root.join("PR Watch.app");
    let dir = app.join("Contents/Resources/pr-watch");
    std::fs::create_dir_all(&state).unwrap();
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("VERSION"), "v1.0.0").unwrap();
    std::fs::write(dir.join("UPSTREAM"), "github.com/acme/pr-watch").unwrap();
    std::fs::write(
        state.join("config.json"),
        r#"{"jira_site": "https://jira.example"}"#,
    )
    .unwrap();

    let state_dir = StateDir::new(&state);
    let here = Here {
        dir,
        app: Some(app.clone()),
    };
    let mut feed = MockReleaseFeed::new();
    feed.expect_list().returning(|_, _| {
        Ok(json!([{
            "tag_name": "v1.1.0",
            "draft": false,
            "prerelease": false,
            "assets": [
                {"name": "PR-Watch-v1.1.0.zip"},
                {"name": "PR-Watch-v1.1.0.zip.sha256"},
                {"name": "PR-Watch-Plus-v1.1.0.zip"},
                {"name": "PR-Watch-Plus-v1.1.0.zip.sha256"}
            ]
        }])
        .to_string())
    });

    let mut look = Look::of(&state_dir, &here, None, Some(&feed));
    look.system = System::Mac;
    if cfg!(all(feature = "plus", not(feature = "dev"))) {
        assert_eq!(look.edition, Edition::Plus);
        assert!(look.migrate_to_plus);
        let fetched = look.fetch().unwrap();
        assert_eq!(
            fetched["releases"][0]["archive"],
            "PR-Watch-Plus-v1.1.0.zip"
        );
    } else if cfg!(feature = "dev") {
        assert_eq!(look.edition, Edition::Dev);
        assert!(!look.migrate_to_plus);
    } else {
        assert_eq!(look.edition, Edition::App);
        assert!(!look.migrate_to_plus);
        assert_eq!(
            Edition::for_app(Some(Path::new("/Apps/PR Watch.app"))),
            Edition::App
        );
    }

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn uses_plus_features_true_on_config_and_db() {
    let root = std::env::temp_dir().join(format!("prw-uses-plus-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let state_dir = StateDir::new(&root);

    for (name, cfg) in [
        (
            "jira_site",
            r#"{"jira_site": "https://acme.atlassian.net"}"#,
        ),
        ("jira_team", r#"{"jira_team": "ORD"}"#),
        ("custom_tickets_dir", r#"{"tickets_dir": "~/my-tickets"}"#),
        ("auto_rebase", r#"{"auto_rebase": {"on": true}}"#),
        ("auto_merge", r#"{"auto_merge": {"on": true}}"#),
        ("tickets", r#"{"tickets": {"auto_plan": true}}"#),
        ("open_up_to", r#"{"tickets": {"open_up_to": "In Review"}}"#),
        (
            "jira_moves",
            r#"{"tickets": {"jira_moves": {"start": {"status": "Active", "how": "auto"}}}}"#,
        ),
        ("private_review", r#"{"private_review": true}"#),
    ] {
        std::fs::write(state_dir.config(), cfg).unwrap();
        assert!(
            Migration::uses_plus_features(&state_dir, None),
            "{name} should count as Plus"
        );
    }

    std::fs::write(state_dir.config(), "{}").unwrap();
    let db = store::open(&state_dir.db()).unwrap();
    assert!(!Migration::uses_plus_features(&state_dir, Some(&db)));
    assert!(!Migration::is_dismissed(&db));
    Migration::dismiss(&db).unwrap();
    assert!(Migration::is_dismissed(&db));

    db.write(|tx| {
        tx.exec(
            "INSERT INTO states (tbl, key, state, version, since, \"by\", why) VALUES ('ticket', 'ORD-1', 'open', 1, 1, 'app', 'test')",
            [],
        )
    })
    .unwrap();
    assert!(Migration::uses_plus_features(&state_dir, Some(&db)));

    let db_links = StateDir::new(root.join("links"));
    std::fs::create_dir_all(&*db_links).unwrap();
    let conn_links = store::open(&db_links.db()).unwrap();
    conn_links
        .write(|tx| {
            tx.exec(
                "INSERT INTO pr_links (pr, ticket, story, sprint) VALUES ('api#1', 'ORD-1', 'ORD-1', '')",
                [],
            )
        })
        .unwrap();
    assert!(Migration::uses_plus_features(&db_links, Some(&conn_links)));

    let db_asks = StateDir::new(root.join("asks"));
    std::fs::create_dir_all(&*db_asks).unwrap();
    let conn_asks = store::open(&db_asks.db()).unwrap();
    conn_asks
        .write(|tx| tx.exec("INSERT INTO ticket_asks (id, data) VALUES ('a1', '{}')", []))
        .unwrap();
    assert!(Migration::uses_plus_features(&db_asks, Some(&conn_asks)));

    let db_staged = StateDir::new(root.join("staged"));
    std::fs::create_dir_all(&*db_staged).unwrap();
    let conn_staged = store::open(&db_staged.db()).unwrap();
    conn_staged
        .write(|tx| {
            tx.exec(
                "INSERT INTO staged (key, folder, head, at) VALUES ('api#2', '/tmp/x', 'abc', 1)",
                [],
            )
        })
        .unwrap();
    assert!(Migration::uses_plus_features(
        &db_staged,
        Some(&conn_staged)
    ));

    let db_replies = StateDir::new(root.join("replies"));
    std::fs::create_dir_all(&*db_replies).unwrap();
    let conn_replies = store::open(&db_replies.db()).unwrap();
    conn_replies
        .write(|tx| {
            tx.exec(
                "INSERT INTO replies (key, thread, body, at) VALUES ('api#2', 't1', 'Fixed', 1)",
                [],
            )
        })
        .unwrap();
    assert!(Migration::uses_plus_features(
        &db_replies,
        Some(&conn_replies)
    ));

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn uses_plus_features_false_on_clean() {
    let root = std::env::temp_dir().join(format!("prw-clean-plus-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let state_dir = StateDir::new(&root);
    let db = store::open(&state_dir.db()).unwrap();

    assert!(!Migration::uses_plus_features(&state_dir, Some(&db)));

    std::fs::write(
        state_dir.config(),
        json!({
            "me": "octocat",
            "jira_site": "",
            "jira_team": "",
            "tickets_dir": "~/tickets",
            "repos": [{"repo": "acme/api", "name": "api"}],
            "auto_review": {"on": true, "mine": {"on": true}},
            "auto_fix": {"on": true},
            "auto_push": {"on": true},
            "auto_rebase": {"on": false},
            "auto_merge": {"on": false, "method": "squash"},
            "tickets": {
                "auto_plan": false,
                "auto_build": false,
                "auto_full": false,
                "testing_statuses": "",
                "open_up_to": "Pending",
                "ask_reviewers": true,
                "finish_in_jira": true,
                "jira_moves": {
                    "start": {"status": "In Progress", "how": "auto"},
                    "pr": {"status": "Pending", "how": "auto"},
                    "merge": {"status": "Closed", "how": "auto"},
                    "story": {"status": "Ready to Test", "how": "ask"},
                    "hand": {"status": "Pending", "how": "auto", "subtask": "close"}
                }
            }
        })
        .to_string(),
    )
    .unwrap();
    assert!(!Migration::uses_plus_features(&state_dir, Some(&db)));

    db.write(|tx| {
        tx.exec(
            "INSERT INTO pictures (tbl, key, at, facts) VALUES ('pr', 'api#2', 1, '{\"mine\": false}')",
            [],
        )
    })
    .unwrap();
    assert!(!Migration::uses_plus_features(&state_dir, Some(&db)));

    db.write(|tx| {
        tx.exec(
            "INSERT INTO pictures (tbl, key, at, facts) VALUES ('pr', 'api#3', 1, '{\"mine\": true}')",
            [],
        )
    })
    .unwrap();
    assert!(!Migration::uses_plus_features(&state_dir, Some(&db)));

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_list_with_no_full_release_reads_the_latest_too() {
    let mut feed = MockReleaseFeed::new();
    feed.expect_list()
        .returning(|_, _| Ok(json!([{"tag_name": "v1.1.0", "prerelease": true}]).to_string()));
    feed.expect_latest()
        .returning(|_, _| Ok(json!({"tag_name": "v1.0.0"}).to_string()));

    let listed = Release::list(&feed, "github.com", "acme/pr-watch").expect("a list");

    let tags: Vec<_> = listed.iter().map(|one| &one["tag_name"]).collect();
    assert_eq!(tags, ["v1.1.0", "v1.0.0"]);
}
