use serde_json::json;

use crate::facts::Review;

#[test]
fn githubs_graphql_answer_as_plain_facts() {
    let raw = json!({"data": {"repository": {"pullRequest": {
        "author": {"login": "dev-one"}, "reviewDecision": "CHANGES_REQUESTED",
        "latestOpinionatedReviews": {"nodes": [{"state": "APPROVED", "author": {"login": "rev-a"}},
            {"state": "CHANGES_REQUESTED", "author": {"login": "rev-b"}}]},
        "reviewThreads": {"nodes": [
            {"isResolved": false, "comments": {"nodes": [{"author": {"login": "rev-b"}}]}},
            {"isResolved": false, "comments": {"nodes": [{"author": {"login": "dev-one"}}]}},
            {"isResolved": true, "comments": {"nodes": [{"author": {"login": "rev-a"}}]}}]},
        "commits": {"nodes": [{"commit": {"statusCheckRollup": {"contexts": {"nodes": [
            {"__typename": "CheckRun", "name": "test", "status": "COMPLETED", "conclusion": "FAILURE", "isRequired": true},
            {"__typename": "CheckRun", "name": "scan", "status": "IN_PROGRESS", "conclusion": null, "isRequired": false},
            {"__typename": "CheckRun", "name": "old", "status": "COMPLETED", "conclusion": "CANCELLED", "isRequired": false},
            {"__typename": "StatusContext", "context": "stale-main", "state": "SUCCESS", "isRequired": true}]}}}}]},
    }}}});
    let info = Review::of(&raw);
    let checks: Vec<(&str, &str, bool)> = info
        .checks
        .iter()
        .map(|c| (c.name.as_str(), c.bucket.as_str(), c.required))
        .collect();
    assert_eq!(
        checks,
        [
            ("test", "fail", true),
            ("scan", "pending", false),
            ("old", "cancel", false),
            ("stale-main", "pass", true)
        ]
    );
    assert_eq!(
        (
            info.decision.as_str(),
            info.approvals,
            info.changes,
            info.threads,
            info.comments
        ),
        ("CHANGES_REQUESTED", 1, 1, 2, 1)
    );
    assert_eq!(Review::of(&json!({"errors": ["no"]})), Review::default());
}

#[test]
fn the_head_is_the_checks_own_commit_each_check_keeps_its_link_and_a_status_its_words_skipped_has_its_own_bucket(
) {
    const MOVED: &str = "main moved to c275aab: update this branch so the checks run on it";
    let head = format!("1edced6{}", "a".repeat(33));
    let run = |name: &str, conclusion: &str, required: bool, status: &str| {
        json!({"__typename": "CheckRun", "name": name, "status": status, "conclusion": conclusion,
            "detailsUrl": format!("https://github.example/job/{name}"), "isRequired": required})
    };
    let status = |context: &str, state: &str, description: &str| {
        json!({"__typename": "StatusContext", "context": context, "state": state, "description": description,
            "targetUrl": format!("https://github.example/status/{context}"), "isRequired": true})
    };
    let nodes = [
        run("test", "FAILURE", true, "COMPLETED"),
        run("build", "SKIPPED", true, "COMPLETED"),
        run("lint", "CANCELLED", false, "COMPLETED"),
        run("scan", "SUCCESS", false, "IN_PROGRESS"),
        status("Stale main", "FAILURE", MOVED),
        status("ok", "SUCCESS", ""),
        status("wait", "EXPECTED", ""),
    ];
    let raw = json!({"data": {"repository": {"pullRequest": {"author": {"login": "dev-one", "__typename": "User"},
        "commits": {"nodes": [{"commit": {"oid": head, "statusCheckRollup": {"contexts": {"nodes": nodes}}}}]}}}}});
    let got = Review::of(&raw);
    assert_eq!(got.head, head);
    let checks: Vec<(&str, &str, bool, &str, &str)> = got
        .checks
        .iter()
        .map(|c| {
            (
                c.name.as_str(),
                c.bucket.as_str(),
                c.required,
                c.url.as_str(),
                c.note.as_str(),
            )
        })
        .collect();
    assert_eq!(
        checks,
        [
            ("test", "fail", true, "https://github.example/job/test", ""),
            (
                "build",
                "skipping",
                true,
                "https://github.example/job/build",
                ""
            ),
            (
                "lint",
                "cancel",
                false,
                "https://github.example/job/lint",
                ""
            ),
            (
                "scan",
                "pending",
                false,
                "https://github.example/job/scan",
                ""
            ),
            (
                "Stale main",
                "fail",
                true,
                "https://github.example/status/Stale main",
                MOVED
            ),
            ("ok", "pass", true, "https://github.example/status/ok", ""),
            (
                "wait",
                "pending",
                true,
                "https://github.example/status/wait",
                ""
            ),
        ]
    );
    assert_eq!(Review::of(&json!({})).head, "");
}
