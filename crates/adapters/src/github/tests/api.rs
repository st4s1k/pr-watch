use std::time::Duration;

use prw_core::process::Failed;
use prw_core::HostError;
use serde_json::json;

use super::Api;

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
