use std::time::Duration;

use prw_adapters::github::GithubApi;
use prw_core::githost::remotepr::RemotePr;
use prw_core::githost::{Detail, GitHost, RepoDocument};
use prw_core::HostError;
use prw_types::PrNumber;
use serde_json::{json, Value};

use crate::github::github_owner::repo;

const HEAD: &str = "aaaa111122223333444455556666777788889999";
const MOVED: &str = "cccc111122223333444455556666777788889999";

fn check(at: usize, conclusion: &str) -> Value {
    json!({
        "__typename": "CheckRun",
        "name": format!("job{at}"),
        "detailsUrl": format!("https://ci.test/job{at}"),
        "startedAt": "2026-12-18T10:00:00Z",
        "completedAt": "2026-12-18T10:30:00Z",
        "status": "COMPLETED",
        "conclusion": conclusion,
        "isRequired": true
    })
}

fn passing(count: usize) -> Vec<Value> {
    (0..count).map(|at| check(at, "SUCCESS")).collect()
}

fn contexts(total: usize, next: Option<&str>, nodes: &[Value]) -> Value {
    json!({
        "totalCount": total,
        "pageInfo": {"hasNextPage": next.is_some(), "endCursor": next},
        "nodes": nodes
    })
}

fn head(oid: &str, contexts: &Value) -> Value {
    json!({"oid": oid, "statusCheckRollup": {"contexts": contexts}})
}

fn pr(number: u64, contexts: &Value) -> Value {
    let mut node = testkit::Whole::pr();
    node["number"] = json!(number);
    node["headRefOid"] = json!(HEAD);
    node["commits"] = json!({"totalCount": 1, "nodes": [{"commit": head(HEAD, contexts)}]});
    node
}

fn document(prs: &[(u64, Value)]) -> Value {
    let mut repository = json!({
        "defaultBranchRef": {"name": "main", "target": {"oid": HEAD}},
        "pullRequests": {"pageInfo": {"hasNextPage": false, "endCursor": null}, "nodes": []},
        "mainRuns": {"target": {"oid": HEAD, "statusCheckRollup": null}}
    });
    for (number, node) in prs {
        repository[format!("pr{number}")] = node.clone();
    }
    json!({"call": "POST graphql", "has": ["pullRequests(states: [OPEN]"],
    "body": {"data": {"repository": repository}}})
}

fn checks_page(number: u64, oid: &str, contexts: &Value) -> Value {
    page_of(number, &head(oid, contexts))
}

fn page_of(number: u64, commit: &Value) -> Value {
    json!({"call": "POST graphql",
    "has": ["contexts(first: 100, after: $after)", format!("pullRequest(number: {number})")],
    "body": {"data": {"repository": {"pullRequest": {"commits": {"nodes": [{"commit": commit}]}}}}}})
}

fn read(entries: &[Value], numbers: &[u64]) -> (RepoDocument, Vec<String>) {
    let s = testkit::Sandbox::answering(&Value::Array(entries.to_vec()));
    let github = GithubApi::new();
    let host: &dyn GitHost = &github;
    let numbers: Vec<PrNumber> = numbers.iter().copied().map(PrNumber::new).collect();
    let doc = host
        .repo_document(&repo(), &numbers, &[], Duration::from_secs(30))
        .expect("the document");
    (doc, s.github_seen())
}

fn pull(doc: &RepoDocument, at: usize) -> &RemotePr {
    doc.batch.prs[at]
        .result
        .as_ref()
        .expect("the PR is read")
        .as_ref()
        .expect("the PR is there")
}

fn first_of_101() -> Value {
    pr(1, &contexts(101, Some("c1"), &passing(100)))
}

fn second_with_three() -> Value {
    pr(2, &contexts(3, None, &passing(3)))
}

#[test]
fn a_pr_with_101_checks_reads_the_failing_one_past_the_100th() {
    let last = contexts(101, None, &[check(100, "FAILURE")]);
    let (doc, seen) = read(
        &[
            checks_page(1, HEAD, &last),
            document(&[(1, first_of_101())]),
        ],
        &[1],
    );
    let contexts = pull(&doc, 0).contexts();
    assert_eq!(contexts.len(), 101);
    assert!(
        contexts
            .iter()
            .any(|one| one.name() == "job100" && one.conclusion() == "FAILURE"),
        "{contexts:?}"
    );
    assert_eq!(seen.len(), 2, "{seen:?}");
    assert!(seen[1].contains(r#""after":"c1""#), "{}", seen[1]);
}

#[test]
fn a_page_of_another_head_fails_that_pr_alone() {
    let last = contexts(101, None, &[check(100, "FAILURE")]);
    let (doc, _) = read(
        &[
            checks_page(1, MOVED, &last),
            document(&[(1, first_of_101()), (2, second_with_three())]),
        ],
        &[1, 2],
    );
    assert!(doc.batch.prs[0].result.is_err(), "{:?}", doc.batch.prs[0]);
    assert_eq!(pull(&doc, 1).contexts().len(), 3);
}

#[test]
fn a_page_call_that_fails_fails_that_pr_alone() {
    let (doc, seen) = read(
        &[document(&[(1, first_of_101()), (2, second_with_three())])],
        &[1, 2],
    );
    assert!(doc.batch.prs[0].result.is_err(), "{:?}", doc.batch.prs[0]);
    assert_eq!(pull(&doc, 1).contexts().len(), 3);
    assert_eq!(seen.len(), 2, "{seen:?}");
}

#[test]
fn a_pr_with_exactly_100_checks_takes_one_call() {
    let whole = pr(1, &contexts(100, None, &passing(100)));
    let (doc, seen) = read(&[document(&[(1, whole)])], &[1]);
    assert_eq!(pull(&doc, 0).contexts().len(), 100);
    assert_eq!(seen.len(), 1, "{seen:?}");
}

#[test]
fn a_pr_past_twenty_pages_of_checks_is_an_error_after_nineteen_more_calls() {
    let endless = contexts(5000, Some("c2"), &passing(100));
    let (doc, seen) = read(
        &[
            checks_page(1, HEAD, &endless),
            document(&[(1, pr(1, &endless))]),
        ],
        &[1],
    );
    let why = doc.batch.prs[0]
        .result
        .as_ref()
        .expect_err("more checks than are read");
    assert!(
        why.to_string()
            .contains("PR 1 has more checks than are read"),
        "{why}"
    );
    assert_eq!(seen.len(), 20, "{seen:?}");
}

#[test]
fn a_batch_read_pages_the_checks_too() {
    let last = contexts(101, None, &[check(100, "FAILURE")]);
    let batch = json!({"call": "POST graphql",
        "body": {"data": {"repository": {"defaultBranchRef": {"name": "main"}, "pr1": first_of_101()}}}});
    let s = testkit::Sandbox::answering(&json!([checks_page(1, HEAD, &last), batch]));
    let github = GithubApi::new();
    let host: &dyn GitHost = &github;
    let batch = host
        .prs(&repo(), &[PrNumber::new(1)], Duration::from_secs(30))
        .expect("the batch");
    let pull = batch.prs[0]
        .result
        .as_ref()
        .expect("the PR is read")
        .as_ref()
        .expect("the PR is there");
    assert_eq!(pull.contexts().len(), 101);
    assert_eq!(s.github_seen().len(), 2);
}

fn first_detail(contexts: &Value) -> Value {
    json!({"call": "POST graphql", "has": ["contexts(first: 100)"],
    "body": {"data": {"repository": {"again": {"commits": {"nodes": [{"commit": head(HEAD, contexts)}]}}}}}})
}

fn detail(entries: &[Value]) -> (Result<Detail, HostError>, Vec<String>) {
    let s = testkit::Sandbox::answering(&Value::Array(entries.to_vec()));
    let github = GithubApi::new();
    let host: &dyn GitHost = &github;
    let detail = host.detail(&repo(), PrNumber::new(1));
    (detail, s.github_seen())
}

#[test]
fn a_detail_with_101_checks_reads_the_failing_one_past_the_100th() {
    let last = contexts(101, None, &[check(100, "FAILURE")]);
    let (detail, seen) = detail(&[
        first_detail(&contexts(101, Some("c1"), &passing(100))),
        checks_page(1, HEAD, &last),
    ]);
    let checks = detail.expect("the detail").checks;
    assert_eq!(checks.len(), 101);
    assert_eq!(checks[100].name, "job100");
    assert_eq!(checks[100].conclusion, "FAILURE");
    assert!(checks[100].required);
    assert_eq!(seen.len(), 2, "{seen:?}");
    assert!(seen[1].contains("c1"), "{}", seen[1]);
    assert!(!seen[1].contains("files("), "{}", seen[1]);
}

#[test]
fn a_detail_whose_head_moved_between_two_pages_is_an_error() {
    let last = contexts(101, None, &[check(100, "FAILURE")]);
    let (detail, _) = detail(&[
        first_detail(&contexts(101, Some("c1"), &passing(100))),
        checks_page(1, MOVED, &last),
    ]);
    let why = detail.expect_err("another head").to_string();
    assert!(why.contains("the head moved"), "{why}");
}

#[test]
fn a_detail_whose_further_page_is_not_read_is_an_error() {
    let first = first_detail(&contexts(101, Some("c1"), &passing(100)));
    let (refused, seen) = detail(std::slice::from_ref(&first));
    assert!(refused.is_err(), "{refused:?}");
    assert_eq!(seen.len(), 2, "{seen:?}");

    let bare = json!({"oid": HEAD, "statusCheckRollup": null});
    let (empty, _) = detail(&[first, page_of(1, &bare)]);
    assert!(empty.is_err(), "{empty:?}");
}

#[test]
fn a_detail_with_exactly_100_checks_takes_one_call() {
    let (detail, seen) = detail(&[first_detail(&contexts(100, None, &passing(100)))]);
    assert_eq!(detail.expect("the detail").checks.len(), 100);
    assert_eq!(seen.len(), 1, "{seen:?}");
}

#[test]
fn a_detail_past_twenty_pages_of_checks_is_an_error_after_twenty_calls() {
    let endless = contexts(5000, Some("c2"), &passing(100));
    let (detail, seen) = detail(&[first_detail(&endless), checks_page(1, HEAD, &endless)]);
    let why = detail.expect_err("more checks than are read").to_string();
    assert!(why.contains("PR 1 has more checks than are read"), "{why}");
    assert_eq!(seen.len(), 20, "{seen:?}");
}

#[test]
fn a_detail_cut_with_no_cursor_or_short_of_the_count_is_an_error() {
    let mut no_cursor = contexts(130, None, &passing(100));
    no_cursor["pageInfo"]["hasNextPage"] = json!(true);
    let (cut, seen) = detail(&[first_detail(&no_cursor)]);
    let why = cut.expect_err("100 of 130").to_string();
    assert!(why.contains("100 of 130 checks"), "{why}");
    assert_eq!(seen.len(), 1, "{seen:?}");

    let (short, _) = detail(&[first_detail(&contexts(130, None, &passing(100)))]);
    let why = short.expect_err("100 of 130").to_string();
    assert!(why.contains("100 of 130 checks"), "{why}");
}
