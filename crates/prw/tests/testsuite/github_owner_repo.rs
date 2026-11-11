//! `Github`'s reads and writes of a repo and an account: a PR created, a note with its footer, the branches paged, the
//! reviews and comments of a PR as GraphQL lists them, and a refusal that is not "already". The fake gh sees the
//! arguments each has always sent.
use prw_core::github::{Github, Wrote};
use prw_core::reach::Reach;
use serde_json::json;

use crate::github_owner::{repo, sandbox, seen};

#[test]
fn a_pr_is_created_ready_for_review_and_answers_its_address() {
    let s = sandbox(json!([{"args": ["pr", "create"], "stdout": "warning\nhttps://x/pull/9\n"}]));
    let github = Github::find().expect("the fake gh");
    let wrote = github.create_pr(
        &repo(),
        "API-1",
        "main",
        "API-1: title",
        std::path::Path::new("body.md"),
    );
    assert_eq!(wrote, Wrote::Done("https://x/pull/9".into()));
    assert_eq!(
        seen(&s),
        ["pr create --repo acme/orders --base main --head API-1 --title API-1: title --body-file body.md"]
    );
}

#[test]
fn the_branches_of_a_repo_are_paged_by_graphql() {
    let page = |after: bool, name: &str| {
        json!({"data": {"repository": {"refs": {
            "pageInfo": {"hasNextPage": after, "endCursor": "C1"}, "nodes": [{"name": name}]}}}})
        .to_string()
    };
    let s = sandbox(json!([
        {"args": ["api", "graphql"], "has": ["after=C1"], "stdout": page(false, "two")},
        {"args": ["api", "graphql"], "stdout": page(true, "one")}
    ]));
    let github = Github::find().expect("the fake gh");
    assert_eq!(
        github.branches(&repo()),
        Ok(vec!["one".to_string(), "two".to_string()])
    );
    assert_eq!(seen(&s).len(), 2);
    let named = json!({"data": {"repository": {"refs": {"nodes": [{"name": "API-1-x"}]}}}});
    let _s = sandbox(json!([{"args": ["api", "graphql"], "stdout": named.to_string()}]));
    assert_eq!(
        github.branches_named(&repo(), "API-1"),
        Ok(vec!["API-1-x".to_string()])
    );
}

#[test]
fn an_account_is_asked_by_host() {
    let s = sandbox(json!([
        {"args": ["api", "user"], "stdout": "me\n"},
        {"args": ["api", "repos/acme/orders"], "stderr": "HTTP 404", "code": 1},
        {"args": ["api", "repos/acme/away"], "stderr": "error connecting to git.x.com", "code": 1},
        {"args": ["api", "search/issues"], "stdout": "u\t2026-11-01\n"},
        {"args": ["api"], "has": ["user/repos"], "stdout": "acme/orders\ttrue\n"}
    ]));
    let github = Github::find().expect("the fake gh");
    assert_eq!(github.login("git.x.com"), Ok("me".to_string()));
    let refused = github.unreadable("git.x.com", "acme/orders").expect("a no");
    assert_eq!(refused.why, "HTTP 404");
    assert_eq!(refused.reach, Reach::Answered);
    let away = github
        .unreadable("git.x.com", "acme/away")
        .expect("no answer");
    assert_eq!(away.reach, Reach::Offline);
    assert_eq!(
        github.searched("git.x.com", "is:pr", "created_at"),
        Ok("u\t2026-11-01\n".to_string())
    );
    assert_eq!(
        github.visible("git.x.com"),
        Ok("acme/orders\ttrue\n".to_string())
    );
    let calls = seen(&s);
    assert_eq!(calls[0], "api user --jq .login --hostname git.x.com");
    assert!(calls[3].starts_with("api search/issues --paginate -X GET -f q=is:pr"));
}

#[test]
fn a_note_is_a_comment_with_the_footer_on_it() {
    let s = sandbox(json!([{"args": ["api"], "stdout": "7001\n"}]));
    let github = Github::find().expect("the fake gh");
    let wrote = github.pr(&repo(), 167).note("the words");
    assert_eq!(wrote, Wrote::Done("7001".into()));
    let call = seen(&s).remove(0);
    assert!(
        call.starts_with("api repos/acme/orders/issues/167/comments --jq .id -f body=the words"),
        "{call}"
    );
    assert!(
        call.len() > "api repos/acme/orders/issues/167/comments --jq .id -f body=the words".len()
    );
}

#[test]
fn the_reviews_and_comments_of_a_pr_are_one_graphql_read() {
    let nodes = json!({"data": {"repository": {"pullRequest": {
        "reviews": {"nodes": [{"id": "R1"}]}, "comments": {"nodes": []}}}}});
    let s = sandbox(json!([{"args": ["api", "graphql"], "stdout": nodes.to_string()}]));
    let github = Github::find().expect("the fake gh");
    let found = github.pr(&repo(), 167).nodes().expect("the nodes");
    assert_eq!(found["reviews"]["nodes"][0]["id"], "R1");
    assert!(seen(&s)[0].ends_with("-f owner=acme -f name=orders -F number=167"));
}

#[test]
fn a_refusal_that_is_not_already_stays_a_refusal() {
    let _s = sandbox(json!([{"args": ["api"], "stderr": "HTTP 403: forbidden", "code": 1}]));
    let github = Github::find().expect("the fake gh");
    assert!(matches!(
        github.pr(&repo(), 167).dismiss("55", "released"),
        Wrote::Refused(_)
    ));
    assert!(matches!(
        github.delete_comment(&repo(), "9"),
        Wrote::Refused(_)
    ));
}
