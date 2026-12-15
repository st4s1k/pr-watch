use serde_json::json;

use super::Watched;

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
    let answer = json!({"repos": [
        {"name": "orders", "host": "github.com", "repo": "acme/orders", "branch": "main", "autoReview": true, "waiting": false, "error": null, "mainCi": main_ci, "prs": [{"number": 1}]},
        {"name": "web", "host": "git.corp.test", "repo": "acme/web", "branch": "main", "autoReview": false, "waiting": false, "error": "dial tcp: no such host", "mainCi": null},
        {"name": "ledger", "repo": "acme/ledger", "autoReview": true, "waiting": true, "error": null},
    ]});
    assert_eq!(
        Watched::of(&answer),
        json!([
            {"name": "orders", "host": "github.com", "repo": "acme/orders", "branch": "main", "autoReview": true, "waiting": false, "error": "", "mainCi": main_ci},
            {"name": "web", "host": "git.corp.test", "repo": "acme/web", "branch": "main", "autoReview": false, "waiting": false, "error": "dial tcp: no such host", "mainCi": null},
            {"name": "ledger", "host": "", "repo": "acme/ledger", "branch": "", "autoReview": true, "waiting": true, "error": "", "mainCi": null},
        ])
    );
}

#[test]
fn no_repo_watched_gives_an_empty_list() {
    assert_eq!(Watched::of(&json!({})), json!([]));
}
