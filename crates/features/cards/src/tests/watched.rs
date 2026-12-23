use prw_answers::mineparts::MainCi;
use serde_json::json;

use super::Watched;
use crate::teammate::{RepoState, TeammateCard};

#[test]
fn each_watched_repo_comes_with_its_switch_and_its_read() {
    let main_ci = json!({
        "state": "red",
        "sha": "abc1234",
        "commit": "abc1234567890",
        "failing": [{"name": "build", "url": "https://github.com/acme/orders/runs/1", "at": "2026-12-15T10:00:00Z"}],
        "running": 0,
        "going": [],
        "redSince": "2026-12-15T10:00:00Z",
        "readAt": "2026-12-15T10:05:00Z",
        "error": null
    });
    let main_ci_typed: MainCi = serde_json::from_value(main_ci.clone()).unwrap();
    let repos = [
        RepoState {
            name: "orders".into(),
            host: "github.com".into(),
            repo: "acme/orders".into(),
            branch: "main".into(),
            auto_review: true,
            waiting: false,
            error: None,
            main_ci: Some(main_ci_typed),
            prs: vec![TeammateCard::calm()],
            ..RepoState::default()
        },
        RepoState {
            name: "web".into(),
            host: "git.corp.test".into(),
            repo: "acme/web".into(),
            branch: "main".into(),
            auto_review: false,
            waiting: false,
            error: Some("dial tcp: no such host".into()),
            ..RepoState::default()
        },
        RepoState {
            name: "ledger".into(),
            repo: "acme/ledger".into(),
            auto_review: true,
            waiting: true,
            ..RepoState::default()
        },
    ];
    assert_eq!(
        Watched::of(&repos),
        json!([
            {"name": "orders", "host": "github.com", "repo": "acme/orders", "branch": "main", "autoReview": true, "waiting": false, "error": "", "mainCi": main_ci},
            {"name": "web", "host": "git.corp.test", "repo": "acme/web", "branch": "main", "autoReview": false, "waiting": false, "error": "dial tcp: no such host", "mainCi": null},
            {"name": "ledger", "host": "", "repo": "acme/ledger", "branch": "", "autoReview": true, "waiting": true, "error": "", "mainCi": null},
        ])
    );
}

#[test]
fn no_repo_watched_gives_an_empty_list() {
    assert_eq!(Watched::of(&[]), json!([]));
}
