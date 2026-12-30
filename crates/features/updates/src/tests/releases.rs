use std::path::Path;

use prw_core::releasefeed::MockReleaseFeed;
use prw_store::store;
use prw_types::statedir::StateDir;
use serde_json::json;

use super::{Edition, Release};
use crate::migration::Migration;
use crate::system::System;
use prw_types::fresh_dir;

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
fn app_edition_picks_app_zip_when_plus_zip_is_present() {
    let entries = [release_entry(
        "v1.0.0",
        &[
            "PR-Watch-v1.0.0.zip",
            "PR-Watch-v1.0.0.zip.sha256",
            "PR-Watch-Plus-v1.0.0.zip",
            "PR-Watch-Plus-v1.0.0.zip.sha256",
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
        ],
    )];

    let found = Release::updates(&entries, Edition::Plus, System::Mac);

    assert_eq!(found.len(), 1);
    assert_eq!(found[0].archive, "PR-Watch-Plus-v1.0.0.zip");
    assert_eq!(found[0].sha, "PR-Watch-Plus-v1.0.0.zip.sha256");
    assert_eq!(Edition::Plus.dmg_name("v1.0.0"), "PR-Watch-Plus-v1.0.0.dmg");
    assert_eq!(Edition::App.dmg_name("v1.0.0"), "PR-Watch-v1.0.0.dmg");
}

#[test]
fn each_edition_skips_releases_without_its_own_zip() {
    let app_only = [release_entry(
        "v1.0.0",
        &["PR-Watch-v1.0.0.zip", "PR-Watch-v1.0.0.zip.sha256"],
    )];
    let plus_only = [release_entry(
        "v1.0.0",
        &[
            "PR-Watch-Plus-v1.0.0.zip",
            "PR-Watch-Plus-v1.0.0.zip.sha256",
        ],
    )];

    assert!(Release::updates(&app_only, Edition::Plus, System::Mac).is_empty());
    assert!(Release::updates(&plus_only, Edition::App, System::Mac).is_empty());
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
            "PR-Watch-v1.2.0-linux-x86_64.tar.gz",
            "PR-Watch-v1.2.0-linux-x86_64.tar.gz.sha256",
            "PR-Watch-Plus-v1.2.0-linux-x86_64.tar.gz",
            "PR-Watch-Plus-v1.2.0-linux-x86_64.tar.gz.sha256",
            "PR-Watch-v1.2.0-windows-x86_64.zip",
            "PR-Watch-v1.2.0-windows-x86_64.zip.sha256",
            "PR-Watch-Plus-v1.2.0-windows-x86_64.zip",
            "PR-Watch-Plus-v1.2.0-windows-x86_64.zip.sha256",
        ],
    )];

    let mac_app = Release::updates(&entries, Edition::App, System::Mac);
    assert_eq!(mac_app.len(), 1);
    assert_eq!(mac_app[0].archive, "PR-Watch-v1.2.0.zip");

    let mac_plus = Release::updates(&entries, Edition::Plus, System::Mac);
    assert_eq!(mac_plus.len(), 1);
    assert_eq!(mac_plus[0].archive, "PR-Watch-Plus-v1.2.0.zip");

    for (edition, prefix) in [(Edition::App, "PR-Watch"), (Edition::Plus, "PR-Watch-Plus")] {
        let linux = Release::updates(&entries, edition, System::Linux);
        assert_eq!(linux.len(), 1);
        assert_eq!(
            linux[0].archive,
            format!("{prefix}-v1.2.0-linux-x86_64.tar.gz")
        );
        assert_eq!(
            linux[0].sha,
            format!("{prefix}-v1.2.0-linux-x86_64.tar.gz.sha256")
        );

        let windows = Release::updates(&entries, edition, System::Windows);
        assert_eq!(windows.len(), 1);
        assert_eq!(
            windows[0].archive,
            format!("{prefix}-v1.2.0-windows-x86_64.zip")
        );
        assert_eq!(
            windows[0].sha,
            format!("{prefix}-v1.2.0-windows-x86_64.zip.sha256")
        );
    }
}

#[test]
fn linux_and_windows_skip_releases_without_their_own_edition() {
    let plain_only = [release_entry(
        "v1.2.0",
        &[
            "PR-Watch-v1.2.0-linux-x86_64.tar.gz",
            "PR-Watch-v1.2.0-linux-x86_64.tar.gz.sha256",
            "PR-Watch-v1.2.0-windows-x86_64.zip",
            "PR-Watch-v1.2.0-windows-x86_64.zip.sha256",
        ],
    )];
    let plus_only = [release_entry(
        "v1.2.0",
        &[
            "PR-Watch-Plus-v1.2.0-linux-x86_64.tar.gz",
            "PR-Watch-Plus-v1.2.0-linux-x86_64.tar.gz.sha256",
            "PR-Watch-Plus-v1.2.0-windows-x86_64.zip",
            "PR-Watch-Plus-v1.2.0-windows-x86_64.zip.sha256",
        ],
    )];

    for system in [System::Linux, System::Windows] {
        assert!(Release::updates(&plain_only, Edition::Plus, system).is_empty());
        assert!(Release::updates(&plus_only, Edition::App, system).is_empty());
        assert_eq!(Release::updates(&plain_only, Edition::App, system).len(), 1);
        assert_eq!(Release::updates(&plus_only, Edition::Plus, system).len(), 1);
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

#[cfg(feature = "plus")]
#[test]
fn the_folder_of_a_full_app_says_which_archive_it_takes() {
    let edition = |app: Option<&str>| Edition::for_app(app.map(Path::new));

    assert_eq!(edition(Some("/Apps/PR Watch.app")), Edition::App);
    assert_eq!(edition(Some("/Apps/PR Watch Plus.app")), Edition::Plus);
    assert_eq!(
        edition(Some("/opt/PR-Watch-Plus-v1.0.0-linux-x86_64")),
        Edition::Plus
    );
    assert_eq!(
        edition(Some("/opt/PR-Watch-v1.0.0-linux-x86_64")),
        Edition::Plus
    );
    assert_eq!(edition(Some("/opt/pr-watch")), Edition::Plus);
    assert_eq!(edition(None), Edition::Plus);
}

#[cfg(not(feature = "plus"))]
#[test]
fn a_reviews_only_build_always_picks_the_app_edition() {
    let edition = |app: Option<&str>| Edition::for_app(app.map(Path::new));

    assert_eq!(edition(Some("/Apps/PR Watch.app")), Edition::App);
    assert_eq!(edition(Some("/Apps/PR Watch Plus.app")), Edition::App);
    assert_eq!(
        edition(Some("/opt/PR-Watch-Plus-v1.0.0-linux-x86_64")),
        Edition::App
    );
    assert_eq!(
        edition(Some("/opt/PR-Watch-v1.0.0-linux-x86_64")),
        Edition::App
    );
    assert_eq!(edition(None), Edition::App);
}

#[test]
fn uses_plus_features_true_on_config_and_db() {
    let root = fresh_dir("prw-uses-plus");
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
    let root = fresh_dir("prw-clean-plus");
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

#[test]
fn updates_record_detached_signature_asset_when_present_and_round_trip_json() {
    let entries = [
        release_entry(
            "v1.2.0",
            &[
                "PR-Watch-v1.2.0.zip",
                "PR-Watch-v1.2.0.zip.sha256",
                "PR-Watch-v1.2.0.zip.sha256.sig",
            ],
        ),
        release_entry(
            "v1.1.0",
            &["PR-Watch-v1.1.0.zip", "PR-Watch-v1.1.0.zip.sha256"],
        ),
    ];

    let found = Release::updates(&entries, Edition::App, System::Mac);

    assert_eq!(found.len(), 2);
    assert_eq!(
        found[0].sig.as_deref(),
        Some("PR-Watch-v1.2.0.zip.sha256.sig")
    );
    assert_eq!(found[1].sig, None);

    let round_trip = Release::from_json(&found[0].to_json()).expect("round trip");
    assert_eq!(
        round_trip.sig.as_deref(),
        Some("PR-Watch-v1.2.0.zip.sha256.sig")
    );
    let legacy = Release::from_json(&json!({
        "version": "v1.1.0",
        "archive": "PR-Watch-v1.1.0.zip",
        "sha": "PR-Watch-v1.1.0.zip.sha256"
    }))
    .expect("legacy json without sig");
    assert_eq!(legacy.sig, None);
}
