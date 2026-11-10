//! `Github`'s writes that end a PR's review (its merge, the reviewers asked, a failed run run again, a branch
//! deleted): the fake gh sees the arguments each has always sent, and a branch gone already is `Already`.
use prw_core::github::{Github, Wrote};
use serde_json::json;

use crate::github_owner::{repo, sandbox, seen};

#[test]
fn a_merge_names_its_method_and_the_head_it_read() {
    let s = sandbox(json!([{"args": ["pr", "merge"], "stdout": ""}]));
    let github = Github::find().expect("the fake gh");
    let wrote = github.pr(&repo(), 167).merge("squash", "h167");
    assert_eq!(wrote, Wrote::Done(String::new()));
    assert_eq!(
        seen(&s),
        ["pr merge 167 -R acme/orders --squash --match-head-commit h167"]
    );
}

#[test]
fn reviewers_are_asked_in_one_post() {
    let s = sandbox(json!([{"args": ["api"], "stdout": "{}"}]));
    let github = Github::find().expect("the fake gh");
    assert!(matches!(
        github.pr(&repo(), 167).request_reviewers(&["ann"]),
        Wrote::Done(_)
    ));
    assert!(matches!(
        github.pr(&repo(), 167).request_reviewers(&["ann", "bob"]),
        Wrote::Done(_)
    ));
    assert_eq!(
        seen(&s),
        [
            "pr view 167 --repo acme/orders --json state,mergeCommit,reviewRequests",
            "api -X POST repos/acme/orders/pulls/167/requested_reviewers -f reviewers[]=ann",
            "pr view 167 --repo acme/orders --json state,mergeCommit,reviewRequests",
            "api -X POST repos/acme/orders/pulls/167/requested_reviewers -f reviewers[]=ann -f reviewers[]=bob"
        ]
    );
}

#[test]
fn a_request_github_refuses_is_a_refusal_and_one_never_sent_is_not() {
    let _s =
        sandbox(json!([{"args": ["api"], "stderr": "HTTP 422: not a collaborator", "code": 1}]));
    let github = Github::find().expect("the fake gh");
    assert!(matches!(
        github.pr(&repo(), 167).request_reviewers(&["ann"]),
        Wrote::Refused(_)
    ));
    let _s = sandbox(json!([{"args": ["api"], "stderr": "HTTP 502: Bad Gateway", "code": 1}]));
    assert!(matches!(
        github.pr(&repo(), 167).request_reviewers(&["ann"]),
        Wrote::Unreached(_)
    ));
}

#[test]
fn a_failed_run_is_listed_by_its_head_and_run_again_by_its_id() {
    let s = sandbox(json!([
        {"args": ["run", "list"], "stdout": "11\n12\n"},
        {"args": ["run", "rerun"], "stdout": ""}
    ]));
    let github = Github::find().expect("the fake gh");
    assert_eq!(
        github.failed_runs(&repo(), "h167"),
        Ok(vec!["11".to_string(), "12".to_string()])
    );
    assert_eq!(
        github.rerun_failed(&repo(), "11"),
        Wrote::Done(String::new())
    );
    assert_eq!(
        seen(&s),
        [
            "run list -R acme/orders --commit h167 --status failure --json databaseId --jq .[].databaseId",
            "run rerun 11 -R acme/orders --failed"
        ]
    );
}

#[test]
fn the_open_prs_on_a_branch_are_those_based_on_it_and_those_opened_from_it() {
    let s = sandbox(json!([
        {"args": ["api"], "has": ["base="], "stdout": "5\n"},
        {"args": ["api"], "stdout": "5\n9\n"}
    ]));
    let github = Github::find().expect("the fake gh");
    assert_eq!(
        github.open_prs_on(&repo(), "feature/x y"),
        Ok(vec!["5".to_string(), "9".to_string()])
    );
    assert_eq!(
        seen(&s),
        [
            "api repos/acme/orders/pulls?state=open&base=feature%2Fx%20y&per_page=10 --jq .[].number",
            "api repos/acme/orders/pulls?state=open&head=acme:feature%2Fx%20y&per_page=10 --jq .[].number"
        ]
    );
}

#[test]
fn a_branch_is_deleted_and_one_gone_already_is_already() {
    let s = sandbox(json!([{"args": ["api"], "stdout": ""}]));
    let github = Github::find().expect("the fake gh");
    assert_eq!(
        github.delete_branch(&repo(), "feature/x"),
        Wrote::Done(String::new())
    );
    assert_eq!(
        seen(&s),
        ["api -X DELETE repos/acme/orders/git/refs/heads/feature/x"]
    );
    let _s = sandbox(
        json!([{"args": ["api"], "stderr": "HTTP 422: Reference does not exist", "code": 1}]),
    );
    assert_eq!(github.delete_branch(&repo(), "feature/x"), Wrote::Already);
    let _s = sandbox(json!([{"args": ["api"], "stderr": "HTTP 403: Forbidden", "code": 1}]));
    assert!(matches!(
        github.delete_branch(&repo(), "feature/x"),
        Wrote::Refused(_)
    ));
}
