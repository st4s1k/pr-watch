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

    let err = result.expect_err("dropped");
    assert!(err.is_network());
    assert_eq!(err.reach(), prw_core::reach::Reach::Lost);
}

#[test]
fn a_refused_connection_is_offline() {
    let _s = testkit::Sandbox::answering(&json!([]));
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("port");
    let addr = listener.local_addr().expect("addr");
    drop(listener);
    std::env::set_var("PRW_GITHUB_API", format!("http://{addr}"));
    let result = Api::new()
        .expect("the client")
        .read("github.com", "user", LIMIT);
    let err = result.expect_err("refused");
    assert!(err.is_network());
    assert_eq!(err.reach(), prw_core::reach::Reach::Offline);
}

#[test]
fn a_slow_answer_times_out() {
    std::env::set_var("PRW_GITHUB_LIMIT_MS", "50");
    let (_s, result) = asked(&json!([{"call": "POST graphql", "sleep_ms": 400, "body": {}}]));

    assert!(matches!(result, Err(Failed::TimedOut)));
}

#[test]
fn an_unreachable_host_fails_fast_as_offline() {
    let _s = testkit::Sandbox::answering(&json!([]));
    std::env::set_var("PRW_GITHUB_API", "http://192.0.2.1:81");
    let started = std::time::Instant::now();
    let result = Api::with_connect_timeout(Duration::from_millis(50))
        .expect("the client")
        .read("ghe.example.com", "user", Duration::from_secs(5));
    let elapsed = started.elapsed();
    let err = result.expect_err("unreachable");
    assert!(elapsed < Duration::from_secs(2), "took {elapsed:?}");
    assert!(err.is_network(), "{err:?}");
    assert_eq!(err.reach(), prw_core::reach::Reach::Offline, "{err:?}");
    let Failed::Said(said) = err else {
        panic!("expected connect failure, got {err:?}");
    };
    assert!(
        said.contains("could not reach ghe.example.com")
            || said.contains("error connecting to ghe.example.com"),
        "{said}"
    );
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

#[test]
fn write_sends_method_json_and_token() {
    let s = testkit::Sandbox::answering(&json!([
        {
            "call": "PATCH repos/acme/orders/issues/comments/9",
            "has": ["authorization: Bearer test-token", "body=edited"],
            "body": {"id": 9}
        },
        {
            "call": "DELETE repos/acme/orders/issues/comments/9",
            "has": ["authorization: Bearer test-token"],
            "body": ""
        }
    ]));
    let api = Api::new().expect("the client");
    let patched = api
        .write(
            "github.com",
            "PATCH",
            "repos/acme/orders/issues/comments/9",
            Some(json!({"body": "edited"})),
            LIMIT,
        )
        .expect("patched");
    assert!(patched.contains("\"id\":9"), "{patched}");
    let deleted = api
        .write(
            "github.com",
            "DELETE",
            "repos/acme/orders/issues/comments/9",
            None,
            LIMIT,
        )
        .expect("deleted");
    assert_eq!(deleted, "");
    assert_eq!(s.github_seen().len(), 2);
}

#[test]
fn read_bytes_returns_raw_bytes_and_sends_headers() {
    let s = testkit::Sandbox::answering(&json!([]));
    let file = s.root().join("asset.bin");
    std::fs::write(&file, [0u8, 1, 2, 255]).expect("asset");
    s.world(
        &json!({"answers": [{
            "call": "GET repos/acme/pr-watch/releases/assets/42",
            "has": ["accept: application/octet-stream"],
            "file": file.to_string_lossy()
        }]})
        .to_string(),
    );
    let api = Api::new().expect("the client");
    let bytes = api
        .read_bytes(
            "github.com",
            "repos/acme/pr-watch/releases/assets/42",
            &[("Accept", "application/octet-stream")],
            LIMIT,
        )
        .expect("bytes");
    assert_eq!(bytes, [0u8, 1, 2, 255]);
}

#[test]
fn read_bytes_records_a_download_span_not_a_github_call() {
    let s = testkit::Sandbox::answering(&json!([]));
    let file = s.root().join("asset.bin");
    std::fs::write(&file, [0u8, 1, 2, 255]).expect("asset");
    s.world(
        &json!({"answers": [{
            "call": "GET repos/acme/pr-watch/releases/assets/42",
            "has": ["accept: application/octet-stream"],
            "file": file.to_string_lossy()
        }]})
        .to_string(),
    );
    let api = Api::new().expect("the client");
    let state = prw_types::statedir::StateDir::new(s.state());
    let (result, lines) = prw_core::spans::Spans::caught(&state, || {
        api.read_bytes(
            "github.com",
            "repos/acme/pr-watch/releases/assets/42",
            &[("Accept", "application/octet-stream")],
            LIMIT,
        )
    });
    assert!(result.is_ok(), "{result:?}");
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0]["span"], "github.download");
    assert_eq!(lines[0]["ok"], true);
}

#[test]
fn github_call_span_records_status_ok_and_why() {
    use prw_core::spans::Spans;
    use prw_types::statedir::StateDir;

    let s = testkit::Sandbox::answering(&json!([
        {"call": "GET user", "status": 500, "body": {"message": "server error"}},
        {"call": "POST graphql", "body": {"errors": [{"message": "bad node"}]}},
        {"call": "GET releases", "status": 304, "body": ""}
    ]));
    let state = StateDir::new(s.state());
    let api = Api::new().expect("the client");

    let (_, lines) = Spans::caught(&state, || {
        let _ = api.get("github.com", "user", LIMIT);
        let _ = api.graphql(
            "github.com",
            "query { viewer { login } }",
            &json!({}),
            LIMIT,
        );
        let _ = api.get("github.com", "releases", LIMIT);
    });
    assert_eq!(lines.len(), 3, "{lines:?}");
    assert_eq!(lines[0]["span"], "github.call");
    assert_eq!(lines[0]["status"], 500);
    assert_eq!(lines[0]["ok"], false);
    assert_eq!(lines[0]["why"], "http");

    assert_eq!(lines[1]["span"], "github.call");
    assert_eq!(lines[1]["status"], 200);
    assert_eq!(lines[1]["ok"], false);
    assert_eq!(lines[1]["why"], "graphql");

    assert_eq!(lines[2]["span"], "github.call");
    assert_eq!(lines[2]["status"], 304);
    assert_eq!(lines[2]["ok"], true);
    assert!(lines[2].get("why").is_none(), "{:?}", lines[2]);

    let raw = serde_json::to_string(&lines).unwrap();
    assert!(!raw.contains("test-token"), "{raw}");

    let s2 = testkit::Sandbox::answering(&json!([
        {"call": "POST graphql", "sleep_ms": 200, "body": {}}
    ]));
    let state2 = StateDir::new(s2.state());
    std::env::set_var("PRW_GITHUB_LIMIT_MS", "50");
    let (_, timeout_lines2) = Spans::caught(&state2, || {
        let _ = api.graphql(
            "github.com",
            "query { viewer { login } }",
            &json!({}),
            LIMIT,
        );
    });
    std::env::remove_var("PRW_GITHUB_LIMIT_MS");
    assert_eq!(timeout_lines2.len(), 1, "{timeout_lines2:?}");
    assert!(
        timeout_lines2[0].get("status").is_none(),
        "{timeout_lines2:?}"
    );
    assert_eq!(timeout_lines2[0]["ok"], false);
    assert_eq!(timeout_lines2[0]["why"], "timeout");

    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("port");
    let addr = listener.local_addr().expect("addr");
    drop(listener);
    std::env::set_var("PRW_GITHUB_API", format!("http://{addr}"));
    let (_, connect_lines) = Spans::caught(&state2, || {
        let _ = api.read("github.com", "user", LIMIT);
    });
    let last = connect_lines.last().expect("connect span");
    assert!(last.get("status").is_none(), "{last:?}");
    assert_eq!(last["ok"], false);
    assert_eq!(last["why"], "connect");
}
