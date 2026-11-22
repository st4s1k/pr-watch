use serde_json::json;

use super::Watched;

#[test]
fn each_watched_repo_comes_with_its_switch_and_its_read() {
    let answer = json!({"repos": [
        {"name": "orders", "repo": "acme/orders", "autoReview": true, "waiting": false, "error": null, "prs": [{"number": 1}]},
        {"name": "web", "repo": "acme/web", "autoReview": false, "waiting": false, "error": "dial tcp: no such host"},
        {"name": "ledger", "repo": "acme/ledger", "autoReview": true, "waiting": true, "error": null},
    ]});
    assert_eq!(
        Watched::of(&answer),
        json!([
            {"name": "orders", "repo": "acme/orders", "autoReview": true, "waiting": false, "error": ""},
            {"name": "web", "repo": "acme/web", "autoReview": false, "waiting": false, "error": "dial tcp: no such host"},
            {"name": "ledger", "repo": "acme/ledger", "autoReview": true, "waiting": true, "error": ""},
        ])
    );
}

#[test]
fn no_repo_watched_gives_an_empty_list() {
    assert_eq!(Watched::of(&json!({})), json!([]));
}
