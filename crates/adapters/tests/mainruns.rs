use std::time::Duration;

use prw_adapters::github::GithubApi;
use prw_core::githost::{CheckRun, GitHost, RepoDocument};
use prw_core::HostError;
use prw_types::PrNumber;
use serde_json::{json, Value};

use crate::github::github_owner::repo;

const OID: &str = "bbbb111122223333444455556666777788889999";

fn node(
    name: &str,
    workflow: &str,
    started: &str,
    status: &str,
    conclusion: Option<&str>,
) -> Value {
    json!({
        "__typename": "CheckRun",
        "name": name,
        "detailsUrl": format!("https://ci.test/{workflow}/{name}"),
        "startedAt": (!started.is_empty()).then_some(started),
        "completedAt": (status == "COMPLETED").then_some("2026-12-18T10:30:00Z"),
        "status": status,
        "conclusion": conclusion,
        "checkSuite": {"app": {"slug": "github-actions"}, "workflowRun": {"workflow": {"name": workflow}}}
    })
}

fn done(name: &str, workflow: &str, started: &str, conclusion: &str) -> Value {
    node(name, workflow, started, "COMPLETED", Some(conclusion))
}

fn contexts(total: usize, next: Option<&str>, nodes: &[Value]) -> Value {
    json!({
        "totalCount": total,
        "pageInfo": {"hasNextPage": next.is_some(), "endCursor": next},
        "nodes": nodes
    })
}

fn main_runs(contexts: &Value) -> Value {
    json!({"target": {"oid": OID, "statusCheckRollup": {"contexts": contexts}}})
}

fn document(main_runs: &Value) -> Value {
    json!({"call": "POST graphql", "has": ["pullRequests(states: [OPEN]"],
    "body": {"data": {"repository": {
        "defaultBranchRef": {"name": "main", "target": {"oid": OID}},
        "pullRequests": {"pageInfo": {"hasNextPage": false, "endCursor": null}, "nodes": []},
        "mainRuns": main_runs
    }}}})
}

fn read(entries: &[Value]) -> (RepoDocument, Vec<String>) {
    let s = testkit::Sandbox::answering(&Value::Array(entries.to_vec()));
    let github = GithubApi::new();
    let host: &dyn GitHost = &github;
    let doc = host
        .repo_document(&repo(), &[] as &[PrNumber], &[], Duration::from_secs(30))
        .expect("the document");
    (doc, s.github_seen())
}

fn runs(doc: RepoDocument) -> Vec<CheckRun> {
    doc.main_runs.0.expect("the runs")
}

#[test]
fn a_job_run_again_counts_once_by_its_newest_attempt() {
    let (doc, _) = read(&[document(&main_runs(&contexts(
        2,
        None,
        &[
            done("build", "ci", "2026-12-18T10:00:00Z", "FAILURE"),
            done("build", "ci", "2026-12-18T10:20:00Z", "SUCCESS"),
        ],
    )))]);
    let runs = runs(doc);
    assert_eq!(runs.len(), 1, "{runs:?}");
    assert_eq!(runs[0].conclusion, "SUCCESS");
    assert_eq!(runs[0].sha, OID);
    assert_eq!(runs[0].name.as_deref(), Some("build"));
    assert_eq!(runs[0].url.as_deref(), Some("https://ci.test/ci/build"));
}

#[test]
fn a_run_that_has_not_started_is_the_newest_attempt() {
    let (doc, _) = read(&[document(&main_runs(&contexts(
        2,
        None,
        &[
            node("build", "ci", "", "QUEUED", None),
            done("build", "ci", "2026-12-18T10:20:00Z", "FAILURE"),
        ],
    )))]);
    let runs = runs(doc);
    assert_eq!(runs.len(), 1, "{runs:?}");
    assert_eq!(runs[0].status, "QUEUED");
}

#[test]
fn the_same_job_name_in_two_workflows_stays_two_runs() {
    let (doc, _) = read(&[document(&main_runs(&contexts(
        2,
        None,
        &[
            done("build", "ci", "2026-12-18T10:20:00Z", "SUCCESS"),
            done("build", "nightly", "2026-12-18T10:10:00Z", "FAILURE"),
        ],
    )))]);
    let runs = runs(doc);
    assert_eq!(runs.len(), 2, "{runs:?}");
    assert!(runs.iter().any(|run| run.conclusion == "FAILURE"));
}

#[test]
fn over_a_hundred_checks_the_next_page_is_asked_by_commit_and_cursor() {
    let first: Vec<Value> = (0..100)
        .map(|at| done(&format!("job{at}"), "ci", "2026-12-18T10:00:00Z", "SUCCESS"))
        .collect();
    let rest: Vec<Value> = (100..130)
        .map(|at| {
            let conclusion = if at == 120 { "FAILURE" } else { "SUCCESS" };
            done(
                &format!("job{at}"),
                "ci",
                "2026-12-18T10:00:00Z",
                conclusion,
            )
        })
        .collect();
    let page_two = json!({"call": "POST graphql", "has": ["object(oid:"],
    "body": {"data": {"repository": {"object": {"statusCheckRollup": {
        "contexts": contexts(130, None, &rest)
    }}}}}});
    let (doc, seen) = read(&[
        page_two,
        document(&main_runs(&contexts(130, Some("c1"), &first))),
    ]);
    let runs = runs(doc);
    assert_eq!(runs.len(), 130);
    assert!(runs.iter().any(|run| run.conclusion == "FAILURE"));
    assert_eq!(seen.len(), 2, "{seen:?}");
    assert!(
        seen[1].contains(&format!(r#"object(oid: \"{OID}\")"#)),
        "{}",
        seen[1]
    );
    assert!(seen[1].contains(r#""after":"c1""#), "{}", seen[1]);
}

#[test]
fn a_refused_second_page_leaves_the_document_read_and_the_runs_unread() {
    let first: Vec<Value> = (0..100)
        .map(|at| done(&format!("job{at}"), "ci", "2026-12-18T10:00:00Z", "SUCCESS"))
        .collect();
    let refused =
        json!({"call": "POST graphql", "has": ["object(oid:"], "status": 502, "body": {}});
    let (doc, _) = read(&[
        refused,
        document(&main_runs(&contexts(130, Some("c1"), &first))),
    ]);
    assert!(doc.main_runs.0.is_err());
    assert_eq!(doc.batch.main, "main");
}

#[test]
fn a_second_page_past_the_documents_time_is_not_asked_and_the_runs_time_out() {
    std::env::set_var("PRW_GITHUB_LIMIT_MS", "5000");
    let first: Vec<Value> = (0..100)
        .map(|at| done(&format!("job{at}"), "ci", "2026-12-18T10:00:00Z", "SUCCESS"))
        .collect();
    let rest = [done("job100", "ci", "2026-12-18T10:00:00Z", "SUCCESS")];
    let page_two = json!({"call": "POST graphql", "has": ["object(oid:"],
    "body": {"data": {"repository": {"object": {"statusCheckRollup": {
        "contexts": contexts(101, None, &rest)
    }}}}}});
    let mut slow = document(&main_runs(&contexts(101, Some("c1"), &first)));
    slow["sleep_ms"] = json!(400);
    let s = testkit::Sandbox::answering(&json!([page_two, slow]));
    let github = GithubApi::new();
    let host: &dyn GitHost = &github;
    let doc = host
        .repo_document(&repo(), &[] as &[PrNumber], &[], Duration::from_millis(200))
        .expect("the document");
    assert!(
        matches!(doc.main_runs.0, Err(HostError::TimedOut)),
        "{:?}",
        doc.main_runs.0.map(|runs| runs.len())
    );
    assert_eq!(doc.batch.main, "main");
    let seen = s.github_seen();
    assert_eq!(seen.len(), 1, "{seen:?}");
}

#[test]
fn a_main_without_a_branch_is_unread_and_a_rollup_of_nothing_is_no_runs() {
    let (doc, _) = read(&[document(&Value::Null)]);
    assert!(doc.main_runs.0.is_err());
    let (doc, _) = read(&[document(
        &json!({"target": {"oid": OID, "statusCheckRollup": null}}),
    )]);
    assert_eq!(runs(doc), []);
}

#[test]
fn a_status_context_alone_is_no_run() {
    let status = json!({"__typename": "StatusContext", "context": "ci/old", "state": "FAILURE"});
    let (doc, _) = read(&[document(&main_runs(&contexts(1, None, &[status])))]);
    assert_eq!(runs(doc), []);
}
