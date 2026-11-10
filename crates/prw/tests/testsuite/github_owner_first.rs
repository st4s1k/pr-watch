//! `Github` reads the target before it writes, and writes nothing when what a person did by hand, or an earlier write of
//! ours, already did the job: a note, a request for reviewers, a dismissal and an approval (DECISIONS "No outbox").
use prw_core::github::{Github, Wrote};
use serde_json::json;

use crate::github_owner::{repo, sandbox, seen};

const NOTE: &str = "<!-- pr-watch:rebase -->\nRebased on main";

fn view(fields: serde_json::Value) -> serde_json::Value {
    json!({"args": ["pr", "view"], "stdout": fields.to_string()})
}

fn comments(author: &str, body: &str) -> serde_json::Value {
    let nodes = json!({"data": {"repository": {"pullRequest": {
        "reviews": {"nodes": []},
        "comments": {"nodes": [{"author": {"login": author}, "body": body}]}
    }}}});
    json!({"args": ["api", "graphql"], "stdout": nodes.to_string()})
}

fn posts(s: &testkit::Sandbox) -> usize {
    crate::github_owner::seen(s)
        .iter()
        .filter(|call| {
            call.contains("-f body=")
                || call.contains("-X POST")
                || call.contains("event=DISMISS")
                || call.contains("--input -")
        })
        .count()
}

#[test]
fn a_note_on_a_merged_pr_is_not_posted() {
    let s = sandbox(json!([view(json!({"state": "MERGED"}))]));
    let github = Github::find().expect("the fake gh");
    assert_eq!(github.pr(&repo(), 167).comment_once(NOTE), Wrote::Already);
    assert_eq!(posts(&s), 0);
}

#[test]
fn a_note_whose_words_are_there_is_not_posted_twice() {
    let s = sandbox(json!([
        view(json!({"state": "OPEN"})),
        comments("me", NOTE)
    ]));
    let github = Github::find().expect("the fake gh");
    assert_eq!(github.pr(&repo(), 167).comment_once(NOTE), Wrote::Already);
    assert_eq!(posts(&s), 0);
}

#[test]
fn a_note_goes_up_when_the_pr_is_open_and_the_words_are_not_there() {
    let s = sandbox(json!([
        view(json!({"state": "OPEN"})),
        comments("me", "<!-- pr-watch:rebase -->\nRebased on main, earlier"),
        {"args": ["api", "repos/acme/orders/issues/167/comments"], "stdout": "7001\n"}
    ]));
    let github = Github::find().expect("the fake gh");
    assert_eq!(
        github.pr(&repo(), 167).comment_once(NOTE),
        Wrote::Done("7001".into())
    );
    assert_eq!(posts(&s), 1);
}

#[test]
fn a_note_of_someone_else_with_the_same_words_does_not_count() {
    let s = sandbox(json!([
        view(json!({"state": "OPEN"})),
        comments("ann", NOTE),
        {"args": ["api", "repos/acme/orders/issues/167/comments"], "stdout": "7002\n"}
    ]));
    let github = Github::find().expect("the fake gh");
    assert!(matches!(
        github.pr(&repo(), 167).comment_once(NOTE),
        Wrote::Done(_)
    ));
    assert_eq!(posts(&s), 1);
}

fn asked(fields: serde_json::Value) -> Wrote {
    let post = json!({"args": ["api", "-X", "POST"], "stdout": "{}"});
    let _s = sandbox(json!([view(fields), post]));
    Github::find()
        .expect("the fake gh")
        .pr(&repo(), 167)
        .request_reviewers(&["ann"])
}

#[test]
fn no_reviewer_is_asked_on_a_merged_or_closed_pr() {
    assert_eq!(asked(json!({"state": "MERGED"})), Wrote::Already);
    assert_eq!(asked(json!({"state": "CLOSED"})), Wrote::Already);
}

#[test]
fn a_reviewer_already_asked_is_not_asked_again() {
    let wrote = asked(json!({"state": "OPEN", "reviewRequests": [{"login": "Ann"}]}));
    assert_eq!(wrote, Wrote::Already);
}

#[test]
fn a_reviewer_is_asked_on_an_open_pr_where_someone_else_is_asked() {
    let wrote = asked(json!({"state": "OPEN", "reviewRequests": [{"login": "bob"}]}));
    assert!(matches!(wrote, Wrote::Done(_)));
}

fn dismissed(standing: &str, pr: &str) -> (Wrote, Vec<String>) {
    let s = sandbox(json!([
        {"args": ["api", "repos/acme/orders/pulls/167/reviews/55", "--jq", ".state"], "stdout": standing},
        {"args": ["api", "repos/acme/orders/pulls/167"], "stdout": pr},
        {"args": ["api", "repos/acme/orders/pulls/167/reviews/55/dismissals"], "stdout": "{}"}
    ]));
    let github = Github::find().expect("the fake gh");
    let wrote = github.pr(&repo(), 167).dismiss("55", "released");
    (wrote, seen(&s))
}

#[test]
fn a_review_dismissed_by_hand_is_not_dismissed_again() {
    let (wrote, calls) = dismissed("DISMISSED\n", "open\tabc\tann\tmain\n");
    assert_eq!(wrote, Wrote::Already);
    assert!(calls.iter().all(|call| !call.contains("dismissals")));
}

#[test]
fn a_review_on_a_closed_pr_is_not_dismissed() {
    let (wrote, calls) = dismissed("CHANGES_REQUESTED\n", "closed\tabc\tann\tmain\n");
    assert_eq!(wrote, Wrote::Already);
    assert!(calls.iter().all(|call| !call.contains("dismissals")));
}

#[test]
fn an_active_review_on_an_open_pr_is_dismissed_once() {
    let (wrote, calls) = dismissed("CHANGES_REQUESTED\n", "open\tabc\tann\tmain\n");
    assert!(matches!(wrote, Wrote::Done(_)));
    assert_eq!(
        calls
            .iter()
            .filter(|call| call.contains("dismissals"))
            .count(),
        1
    );
}

fn approved(facts: &str, reviews: serde_json::Value) -> (Wrote, usize) {
    let s = sandbox(json!([
        {"args": ["api", "repos/acme/orders/pulls/167", "--jq"], "stdout": facts},
        {"args": ["api", "repos/acme/orders/pulls/167/reviews?per_page=100"], "stdout": reviews.to_string()},
        {"args": ["api", "repos/acme/orders/pulls/167/reviews", "--jq", ".id"], "stdout": "81\n"}
    ]));
    let github = Github::find().expect("the fake gh");
    let wrote = github.pr(&repo(), 167).approve("abc");
    (wrote, posts(&s))
}

#[test]
fn an_approval_at_the_head_is_not_given_twice() {
    let reviews = json!([{"user": {"login": "me"}, "state": "APPROVED", "commit_id": "abc"}]);
    assert_eq!(
        approved("open\tabc\tann\tmain\n", reviews),
        (Wrote::Already, 0)
    );
}

#[test]
fn an_approval_is_not_given_on_a_head_that_moved_or_a_pr_that_ended() {
    let none = json!([]);
    let (moved, posted) = approved("open\tdef\tann\tmain\n", none.clone());
    assert!(matches!(moved, Wrote::Refused(_)) && posted == 0);
    let (ended, posted) = approved("closed\tabc\tann\tmain\n", none);
    assert!(matches!(ended, Wrote::Refused(_)) && posted == 0);
}

#[test]
fn an_approval_is_given_at_the_head_when_none_of_yours_is_there() {
    let reviews = json!([
        {"user": {"login": "me"}, "state": "APPROVED", "commit_id": "old"},
        {"user": {"login": "ann"}, "state": "APPROVED", "commit_id": "abc"}
    ]);
    let (wrote, posted) = approved("open\tabc\tann\tmain\n", reviews);
    assert_eq!(wrote, Wrote::Done("81".into()));
    assert_eq!(posted, 1);
}

#[test]
fn a_first_note_goes_up_even_when_the_same_words_are_there() {
    let s = sandbox(json!([
        view(json!({"state": "OPEN"})),
        comments("me", NOTE),
        {"args": ["api", "repos/acme/orders/issues/167/comments"], "stdout": "7003\n"}
    ]));
    let github = Github::find().expect("the fake gh");
    assert_eq!(
        github.pr(&repo(), 167).comment_open(NOTE),
        Wrote::Done("7003".into())
    );
    assert_eq!(posts(&s), 1);
}

#[test]
fn a_first_note_on_a_merged_pr_is_not_posted() {
    let s = sandbox(json!([view(json!({"state": "CLOSED"}))]));
    let github = Github::find().expect("the fake gh");
    assert_eq!(github.pr(&repo(), 167).comment_open(NOTE), Wrote::Already);
    assert_eq!(posts(&s), 0);
}

#[test]
fn an_approval_goes_up_when_github_does_not_answer_the_reads() {
    let s = sandbox(json!([
        {"args": ["api", "repos/acme/orders/pulls/167/reviews", "--jq", ".id"], "stdout": "82\n"}
    ]));
    let github = Github::find().expect("the fake gh");
    assert_eq!(
        github.pr(&repo(), 167).approve("abc"),
        Wrote::Done("82".into())
    );
    assert_eq!(posts(&s), 1);
}
