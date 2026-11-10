//! `Github`'s reads and writes of a PR's reviews, threads, state and files, of a repo's branches and of an account: the
//! fake gh sees the arguments each has always sent, and a write answers one `Wrote`.
use prw_core::github::{Github, Inline, PrState, Standing, Wrote};
use serde_json::json;

use crate::github_owner::{repo, sandbox, seen};

#[test]
fn the_facts_of_a_pr_are_one_rest_read() {
    let s = sandbox(json!([{"args": ["api"], "stdout": "open\tabc\tann\tmain\n"}]));
    let github = Github::find().expect("the fake gh");
    let facts = github.pr(&repo(), 167).facts().expect("the facts");
    assert!(facts.open);
    assert_eq!(
        (
            facts.head.as_str(),
            facts.author.as_str(),
            facts.base.as_str()
        ),
        ("abc", "ann", "main")
    );
    assert_eq!(
        seen(&s),
        ["api repos/acme/orders/pulls/167 --jq [.state,.head.sha,.user.login,.base.ref]|@tsv"]
    );
}

#[test]
fn a_review_is_one_post_of_json_on_stdin_that_answers_its_id() {
    let s = sandbox(json!([{"args": ["api"], "stdout": "55\n"}]));
    let github = Github::find().expect("the fake gh");
    let inline = [Inline {
        path: "a.rs".into(),
        line: 4,
        body: "why".into(),
    }];
    let wrote = github
        .pr(&repo(), 167)
        .review("REQUEST_CHANGES", "abc", "words", &inline);
    assert_eq!(wrote, Wrote::Done("55".into()));
    let call = seen(&s).remove(0);
    assert!(
        call.starts_with("api repos/acme/orders/pulls/167/reviews --jq .id --input -"),
        "{call}"
    );
    for part in [
        "event=REQUEST_CHANGES",
        "commit_id=abc",
        "comments[0][path]=a.rs",
    ] {
        assert!(call.contains(part), "{part} in {call}");
    }
}

#[test]
fn a_review_of_ours_is_edited_and_stands_as_github_shows_it() {
    let s = sandbox(json!([
        {"args": ["api", "repos/acme/orders/pulls/167/reviews/55", "--jq"], "stdout": "DISMISSED\n"},
        {"args": ["api", "repos/acme/orders/pulls/167/reviews/56"], "stderr": "HTTP 404: Not Found", "code": 1},
        {"args": ["api"], "stdout": "{}"}
    ]));
    let github = Github::find().expect("the fake gh");
    let repo = repo();
    let pr = github.pr(&repo, 167);
    assert!(matches!(pr.edit_review("57", "new"), Wrote::Done(_)));
    assert_eq!(pr.standing("55"), Ok(Standing::Dismissed));
    assert_eq!(pr.standing("56"), Ok(Standing::Gone));
    let calls = seen(&s);
    assert!(
        calls[0].starts_with("api repos/acme/orders/pulls/167/reviews/57 -X PUT -f body=new"),
        "{}",
        calls[0]
    );
    assert_eq!(
        calls[1],
        "api repos/acme/orders/pulls/167/reviews/55 --jq .state"
    );
}

#[test]
fn a_dismissal_of_a_dismissed_review_is_already() {
    let s = sandbox(json!([
        {"args": ["api"], "stderr": "Can not dismiss a dismissed pull request review", "code": 1}
    ]));
    let github = Github::find().expect("the fake gh");
    let wrote = github.pr(&repo(), 167).dismiss("55", "released");
    assert_eq!(wrote, Wrote::Already);
    assert_eq!(
        seen(&s),
        [
            "api repos/acme/orders/pulls/167/reviews/55 --jq .state",
            "api repos/acme/orders/pulls/167 --jq [.state,.head.sha,.user.login,.base.ref]|@tsv",
            "api repos/acme/orders/pulls/167/reviews/55/dismissals -X PUT -f event=DISMISS -f message=released"
        ]
    );
}

#[test]
fn a_comment_gone_already_is_already_deleted() {
    let s = sandbox(json!([
        {"args": ["api"], "stderr": "HTTP 404: Not Found", "code": 1}
    ]));
    let github = Github::find().expect("the fake gh");
    assert_eq!(github.delete_comment(&repo(), "9"), Wrote::Already);
    assert_eq!(
        seen(&s),
        ["api repos/acme/orders/issues/comments/9 -X DELETE"]
    );
}

#[test]
fn the_reviews_and_how_two_heads_stand_are_rest_reads() {
    let s = sandbox(json!([
        {"args": ["api"], "has": ["compare"], "stdout": "ahead\n"},
        {"args": ["api"], "stdout": "[{\"id\": 1}]"}
    ]));
    let github = Github::find().expect("the fake gh");
    let repo = repo();
    let pr = github.pr(&repo, 167);
    assert_eq!(pr.compare("aaa", "bbb"), Ok("ahead".to_string()));
    assert_eq!(pr.reviews().expect("the reviews").len(), 1);
    assert_eq!(
        seen(&s),
        [
            "api repos/acme/orders/compare/aaa...bbb?per_page=1 --jq .status",
            "api repos/acme/orders/pulls/167/reviews?per_page=100"
        ]
    );
}

#[test]
fn the_threads_are_one_graphql_read_and_a_thread_resolves_by_its_node() {
    let nodes = json!({"data": {"repository": {"pullRequest": {"reviewThreads": {"nodes": [
        {"id": "T1", "isResolved": true, "isOutdated": false, "path": "a.rs", "line": 3,
         "resolvedBy": {"login": "ann"},
         "comments": {"nodes": [{"author": {"login": "bob"}, "body": "first\nsecond"}]}}]}}}}});
    let s = sandbox(json!([
        {"args": ["api", "graphql", "-f", "query=mutation"], "stdout": "{}"},
        {"args": ["api", "graphql"], "stdout": nodes.to_string()}
    ]));
    let github = Github::find().expect("the fake gh");
    let threads = github.pr(&repo(), 167).threads().expect("the threads");
    assert_eq!(threads[0].resolved_by.as_deref(), Some("ann"));
    assert_eq!(threads[0].place, "a.rs:3");
    assert_eq!(
        threads[0].comments,
        [("bob".to_string(), "first".to_string())]
    );
    assert!(matches!(github.resolve(&repo(), "T1"), Wrote::Done(_)));
    let calls = seen(&s);
    assert!(
        calls[0].ends_with("-f owner=acme -f name=orders -F number=167"),
        "{}",
        calls[0]
    );
    assert!(calls[1].contains("resolveReviewThread") && calls[1].ends_with("-f id=T1"));
}

#[test]
fn a_review_is_folded_by_its_node_id() {
    let s = sandbox(json!([
        {"args": ["api", "repos/acme/orders/pulls/167/reviews/55", "--jq", ".node_id"], "stdout": "PRR_1\n"},
        {"args": ["api", "graphql"], "stdout": "{}"}
    ]));
    let github = Github::find().expect("the fake gh");
    assert_eq!(github.pr(&repo(), 167).hide_review("55"), Ok(()));
    let calls = seen(&s);
    assert!(calls[1].contains("minimizeComment") && calls[1].ends_with("-f id=PRR_1"));
}

#[test]
fn a_prs_state_is_parsed_once() {
    let merged = json!({"state": "MERGED", "mergeCommit": {"oid": "1a2b3c4d"}});
    let s = sandbox(json!([{"args": ["pr", "view"], "stdout": merged.to_string()}]));
    let github = Github::find().expect("the fake gh");
    assert_eq!(
        github.pr(&repo(), 167).state(),
        PrState::Merged {
            sha: "1a2b3c4d".into()
        }
    );
    assert_eq!(
        seen(&s),
        ["pr view 167 --repo acme/orders --json state,mergeCommit"]
    );
}

#[test]
fn a_prs_state_is_unknown_when_github_does_not_answer() {
    let _s = sandbox(json!([{"args": ["pr", "view"], "stderr": "boom", "code": 1}]));
    let github = Github::find().expect("the fake gh");
    assert_eq!(github.pr(&repo(), 167).state(), PrState::Unknown);
}

#[test]
fn a_prs_fields_diff_files_and_inline_comments_are_reads() {
    let s = sandbox(json!([
        {"args": ["pr", "view"], "stdout": "{\"title\": \"T\"}"},
        {"args": ["pr", "diff"], "stdout": "+a\n"},
        {"args": ["api", "repos/acme/orders/pulls/167/files"], "stdout": "a.rs\nREADME.md\n"},
        {"args": ["api"], "stdout": "[{\"path\": \"a.rs\"}]"}
    ]));
    let github = Github::find().expect("the fake gh");
    let repo = repo();
    let pr = github.pr(&repo, 167);
    assert_eq!(pr.view("title").expect("the fields")["title"], "T");
    assert_eq!(pr.diff(), Ok("+a\n".to_string()));
    assert_eq!(
        pr.files(),
        Ok(vec!["a.rs".to_string(), "README.md".to_string()])
    );
    assert_eq!(pr.line_comments().expect("the comments").len(), 1);
    assert_eq!(
        seen(&s),
        [
            "pr view 167 --repo acme/orders --json title",
            "pr diff 167 --repo acme/orders",
            "api repos/acme/orders/pulls/167/files --jq .[].filename",
            "api repos/acme/orders/pulls/167/comments"
        ]
    );
}

#[test]
fn the_prs_of_a_repo_are_listed_and_searched_by_branch_and_by_code() {
    let s = sandbox(json!([
        {"args": ["pr", "list", "--repo", "acme/orders", "--state"], "stdout": "[{\"number\": 5}]"},
        {"args": ["pr", "list"], "stdout": "https://x/pull/6\n"},
        {"args": ["search", "code"], "stdout": "[{\"path\": \"a.rs\"}]"}
    ]));
    let github = Github::find().expect("the fake gh");
    assert_eq!(github.open_prs(&repo()).expect("the list").len(), 1);
    assert_eq!(
        github.open_pr_on(&repo(), "API-1"),
        Ok(Some("https://x/pull/6".to_string()))
    );
    assert_eq!(github.code_holds(&repo(), "Name"), Ok(true));
    let calls = seen(&s);
    assert!(calls[0].starts_with("pr list --repo acme/orders --state open --limit 100 --json"));
    assert!(calls[1].starts_with("pr list --repo acme/orders --head API-1 --state open --json url"));
    assert_eq!(
        calls[2],
        "search code Name --repo acme/orders --json path --limit 1"
    );
}
