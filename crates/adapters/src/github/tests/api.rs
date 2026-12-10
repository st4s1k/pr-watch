use std::time::Duration;

use prw_core::process::Failed;
use prw_core::HostError;
use reqwest::header::{HeaderMap, HeaderValue};
use serde_json::json;

use super::{Answer, Api};

const LIMIT: Duration = Duration::from_secs(5);

fn asked(world: &serde_json::Value) -> (testkit::Sandbox, Result<String, Failed>) {
    let s = testkit::Sandbox::answering(world);
    let api = Api::new().expect("the client");
    let result = api.graphql(
        "github.com",
        "query($owner: String!) { viewer { login } }",
        &json!({"owner": "acme", "number": 7}),
        LIMIT,
    );
    (s, result)
}

#[test]
fn graphql_sends_the_query_variables_and_token() {
    let (s, result) = asked(&json!([{
        "call": "POST graphql",
        "has": ["authorization: Bearer test-token", "owner=acme", "number=7", "query=query("],
        "body": {"data": {"viewer": {"login": "me"}}}
    }]));

    assert!(result.expect("answered").contains("\"login\":\"me\""));
    assert!(s.github_seen()[0].starts_with("POST graphql "));
}

#[test]
fn graphql_errors_fail_the_call() {
    let (_s, result) = asked(&json!([{
        "call": "POST graphql",
        "body": {"errors": [{"message": "Could not resolve to a node with the global id of 'x'"}]}
    }]));

    let error = HostError::from_failed(result.expect_err("failed"));
    assert!(matches!(error, HostError::NoNode(_)), "{error:?}");
}

#[test]
fn a_refused_graphql_call_says_why_and_its_status() {
    let (_s, result) = asked(&json!([{
        "call": "POST graphql", "status": 401, "body": {"message": "Bad credentials"}
    }]));

    let Err(Failed::Said(said)) = result else {
        panic!("a refusal");
    };
    assert_eq!(said, "Bad credentials (HTTP 401)");
}

#[test]
fn a_dropped_answer_is_a_network_failure() {
    let (_s, result) = asked(&json!([{"call": "POST graphql", "drop": true}]));

    assert!(result.expect_err("dropped").is_network());
}

#[test]
fn a_slow_answer_times_out() {
    std::env::set_var("PRW_GH_LIMIT_MS", "50");
    let (_s, result) = asked(&json!([{"call": "POST graphql", "sleep_ms": 400, "body": {}}]));

    assert!(matches!(result, Err(Failed::TimedOut)));
}

#[test]
fn graphql_address_per_host() {
    assert_eq!(
        Api::graphql_url("github.com"),
        "https://api.github.com/graphql"
    );
    assert_eq!(Api::graphql_url(""), "https://api.github.com/graphql");
    assert_eq!(
        Api::graphql_url("ghe.example.com"),
        "https://ghe.example.com/api/graphql"
    );
}

#[test]
fn pages_follow_the_next_link() {
    let s = testkit::Sandbox::answering(&json!([
        {"call": "GET user/teams?per_page=100&page=2", "body": [{"slug": "ops"}]},
        {
            "call": "GET user/teams?per_page=100",
            "headers": {"Link": "</user/teams?per_page=100&page=2>; rel=\"next\", </user/teams?per_page=100&page=2>; rel=\"last\""},
            "body": [{"slug": "core"}]
        }
    ]));
    let api = Api::new().expect("the client");
    let pages = api
        .pages("github.com", "user/teams?per_page=100", LIMIT)
        .expect("the pages");
    let slugs: Vec<&str> = pages
        .iter()
        .filter_map(|one| one["slug"].as_str())
        .collect();
    assert_eq!(slugs, ["core", "ops"]);
    assert_eq!(s.github_seen().len(), 2);
}

#[test]
fn read_with_replaces_the_default_accept_header() {
    let _s = testkit::Sandbox::answering(&json!([
        {"call": "GET repos/acme/orders/pulls/167", "has": ["vnd.github+json"], "status": 500, "body": {"message": "default accept still sent"}},
        {"call": "GET repos/acme/orders/pulls/167", "has": ["accept: application/vnd.github.v3.diff"], "body": "+diff\n"}
    ]));
    let api = Api::new().expect("the client");
    let answer = api
        .read_with(
            "github.com",
            "repos/acme/orders/pulls/167",
            &[("Accept", "application/vnd.github.v3.diff")],
            LIMIT,
        )
        .expect("the diff");
    assert_eq!(answer.body, "+diff\n");
}

#[test]
fn answer_reads_etag_and_next_link() {
    let mut headers = HeaderMap::new();
    headers.insert("etag", HeaderValue::from_static("W/\"v2\""));
    headers.insert(
        "link",
        HeaderValue::from_static(
            "<https://a.test/p?page=2>; rel=\"next\", <https://a.test/p?page=5>; rel=\"last\"",
        ),
    );
    let answer = Answer {
        status: 200,
        headers,
        body: String::new(),
    };
    assert_eq!(answer.etag().as_deref(), Some("W/\"v2\""));
    assert_eq!(
        answer.next_link().as_deref(),
        Some("https://a.test/p?page=2")
    );

    let mut unquoted = HeaderMap::new();
    unquoted.insert("link", HeaderValue::from_static("</p?page=3>; rel=next"));
    let answer = Answer {
        status: 200,
        headers: unquoted,
        body: String::new(),
    };
    assert_eq!(answer.next_link().as_deref(), Some("/p?page=3"));

    let mut prev = HeaderMap::new();
    prev.insert(
        "link",
        HeaderValue::from_static("<https://a.test/p?page=1>; rel=\"prev\""),
    );
    let answer = Answer {
        status: 200,
        headers: prev,
        body: String::new(),
    };
    assert_eq!(answer.next_link(), None);
    assert_eq!(answer.etag(), None);
}

#[test]
fn next_link_keeps_commas_inside_angle_brackets_and_ignores_missing_brackets() {
    let mut headers = HeaderMap::new();
    headers.insert(
        "link",
        HeaderValue::from_static(
            "<https://api.github.com/user/repos?per_page=100&sort=pushed&affiliation=owner,collaborator,organization_member&page=2>; rel=\"next\", <https://api.github.com/user/repos?per_page=100&sort=pushed&affiliation=owner,collaborator,organization_member&page=5>; rel=\"last\"",
        ),
    );
    let answer = Answer {
        status: 200,
        headers,
        body: String::new(),
    };
    assert_eq!(
        answer.next_link().as_deref(),
        Some("https://api.github.com/user/repos?per_page=100&sort=pushed&affiliation=owner,collaborator,organization_member&page=2")
    );

    let mut second = HeaderMap::new();
    second.insert(
        "link",
        HeaderValue::from_static(
            "<https://api.github.com/user/repos?affiliation=owner,collaborator&page=1>; rel=\"prev\", <https://api.github.com/user/repos?affiliation=owner,collaborator&page=3>; rel=\"next\"",
        ),
    );
    let answer = Answer {
        status: 200,
        headers: second,
        body: String::new(),
    };
    assert_eq!(
        answer.next_link().as_deref(),
        Some("https://api.github.com/user/repos?affiliation=owner,collaborator&page=3")
    );

    let mut unbracketed = HeaderMap::new();
    unbracketed.insert(
        "link",
        HeaderValue::from_static("https://a.test/p?page=2; rel=\"next\""),
    );
    let answer = Answer {
        status: 200,
        headers: unbracketed,
        body: String::new(),
    };
    assert_eq!(answer.next_link(), None);

    let mut unclosed = HeaderMap::new();
    unclosed.insert(
        "link",
        HeaderValue::from_static("<https://a.test/p?page=2; rel=\"next\""),
    );
    let answer = Answer {
        status: 200,
        headers: unclosed,
        body: String::new(),
    };
    assert_eq!(answer.next_link(), None);
}

#[test]
fn pages_follow_a_next_link_with_commas_in_the_query() {
    let s = testkit::Sandbox::answering(&json!([
        {"call": "GET user/repos?per_page=100&sort=pushed&affiliation=owner,collaborator,organization_member&page=2", "body": [{"full_name": "acme/two"}]},
        {
            "call": "GET user/repos?per_page=100&sort=pushed&affiliation=owner,collaborator,organization_member",
            "headers": {"Link": "</user/repos?per_page=100&sort=pushed&affiliation=owner,collaborator,organization_member&page=2>; rel=\"next\""},
            "body": [{"full_name": "acme/one"}]
        }
    ]));
    let api = Api::new().expect("the client");
    let pages = api
        .pages(
            "github.com",
            "user/repos?per_page=100&sort=pushed&affiliation=owner,collaborator,organization_member",
            LIMIT,
        )
        .expect("the pages");
    let names: Vec<&str> = pages
        .iter()
        .filter_map(|one| one["full_name"].as_str())
        .collect();
    assert_eq!(names, ["acme/one", "acme/two"]);
    assert_eq!(s.github_seen().len(), 2);
}
