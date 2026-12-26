use std::time::Duration;

use prw_core::process::Failed;
use prw_core::reach::Reach;
use prw_core::HostError;
use reqwest::header::{HeaderMap, HeaderValue};
use serde_json::json;

use super::{Answer, Api, CONNECT_LIMIT};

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
fn github_requests_advertise_gzip_encoding() {
    let (_s, result) = asked(&json!([{
        "call": "POST graphql",
        "has": ["accept-encoding: gzip"],
        "body": {"data": {"viewer": {"login": "me"}}}
    }]));

    assert!(result.expect("answered").contains("\"login\":\"me\""));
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

fn unfinished(request: &str) -> serde_json::Value {
    let message = format!(
        "Something went wrong while executing your query. This may be the result of a timeout, \
         or it could be a GitHub bug. Please include `{request}` when reporting this issue."
    );
    json!({"errors": [{"message": message}]})
}

fn mutated(status: u16, body: &serde_json::Value) -> Failed {
    let _s = testkit::Sandbox::answering(&json!([{
        "call": "POST graphql", "status": status, "body": body
    }]));
    Api::new()
        .expect("the client")
        .mutate("github.com", "mutation { m { id } }", &json!({}), LIMIT)
        .expect_err("not finished")
}

#[test]
fn a_query_github_could_not_finish_reads_the_same_whatever_its_request_id() {
    for request in ["AB12:34CD:1", "EF56:78AB:2"] {
        let (_s, result) = asked(&json!([{
            "call": "POST graphql", "body": unfinished(request)
        }]));

        let error = result.expect_err("not finished");
        assert_eq!(error.to_string(), "GitHub could not finish the query");
        assert_eq!(error.reach(), Reach::Turned);
        assert!(!error.is_network());
    }
}

#[test]
fn a_query_github_could_not_finish_names_a_bad_status() {
    for status in [400, 502] {
        let (_s, result) = asked(&json!([{
            "call": "POST graphql", "status": status, "body": unfinished("AB12:34CD:1")
        }]));

        let error = result.expect_err("not finished");
        assert_eq!(
            error.to_string(),
            format!("GitHub could not finish the query (HTTP {status})")
        );
        assert_eq!(error.reach(), Reach::Turned);
    }
}

#[test]
fn a_change_github_could_not_finish_is_sorted_as_before_and_names_no_request_id() {
    let error = mutated(200, &unfinished("AB12:34CD:1"));
    assert_eq!(error.reach(), Reach::Answered);
    assert_eq!(
        error.to_string(),
        "GraphQL: GitHub could not finish the query"
    );

    let error = mutated(502, &unfinished("AB12:34CD:1"));
    assert_eq!(error.reach(), Reach::Turned);
    assert_eq!(
        error.to_string(),
        "GitHub could not finish the query (HTTP 502)"
    );
}

#[test]
fn a_refused_graphql_call_says_why_and_its_status() {
    let (_s, result) = asked(&json!([{
        "call": "POST graphql", "status": 401, "body": {"message": "Bad credentials"}
    }]));

    let Err(err) = result else {
        panic!("a refusal");
    };
    assert_eq!(err.to_string(), "Bad credentials (HTTP 401)");
    assert_eq!(err.reach(), prw_core::reach::Reach::Turned);
    assert!(!err.is_network());
}

#[test]
fn a_404_whose_body_says_timed_out_is_not_offline() {
    let answer = Answer {
        status: 404,
        headers: HeaderMap::new(),
        body: r#"{"message":"timed out"}"#.into(),
    };
    let Err(err) = answer.ok() else {
        panic!("404 fails");
    };
    assert!(!err.is_network(), "{err:?}");
    assert_eq!(err.reach(), prw_core::reach::Reach::Answered, "{err:?}");
}

fn sorted(status: u16, message: &str) -> HostError {
    let answer = Answer {
        status,
        headers: HeaderMap::new(),
        body: json!({ "message": message }).to_string(),
    };
    let Err(failed) = answer.ok() else {
        panic!("{status} fails");
    };
    HostError::from_failed(failed)
}

#[test]
fn only_the_status_number_says_gone_or_unchanged() {
    assert!(matches!(sorted(404, "Not Found"), HostError::Gone(_)));
    assert!(matches!(sorted(304, ""), HostError::NotModified(_)));
    let refused = sorted(403, "Resource acme/orders#404 is locked");
    assert!(matches!(refused, HostError::Said(_)), "{refused:?}");
    let broken = sorted(422, "Commit 304a1b2 is not on the branch");
    assert!(matches!(broken, HostError::Said(_)), "{broken:?}");
}

#[test]
fn a_dropped_answer_is_a_network_failure() {
    let _s = testkit::Sandbox::answering(&json!([{"call": "POST graphql", "drop": true}]));
    let api = Api::new().expect("the client").with_sleep(|_| {});
    let result = api.graphql(
        "github.com",
        "query($owner: String!) { viewer { login } }",
        &json!({"owner": "acme", "number": 7}),
        LIMIT,
    );

    let err = result.expect_err("dropped");
    assert!(err.is_network());
    assert_eq!(err.reach(), prw_core::reach::Reach::Lost);
}

#[test]
fn a_cut_answer_is_a_network_failure_for_graphql_and_downloads() {
    let _s = testkit::Sandbox::answering(&json!([
        {
            "call": "POST graphql",
            "body": {"data": {"viewer": {"login": "me"}}},
            "cut_after_bytes": 10
        },
        {
            "call": "GET repos/acme/pr-watch/releases/assets/101",
            "body": "0123456789abcdefghijklmnopqrstuvwxyz",
            "cut_after_bytes": 8
        }
    ]));
    let api = Api::new().expect("the client").with_sleep(|_| {});
    let gql = api
        .graphql(
            "github.com",
            "query($owner: String!) { viewer { login } }",
            &json!({"owner": "acme"}),
            LIMIT,
        )
        .expect_err("cut graphql");
    assert!(gql.is_network(), "{gql:?}");
    assert_eq!(gql.reach(), prw_core::reach::Reach::Lost, "{gql:?}");

    let dl = api
        .read_bytes(
            "github.com",
            "repos/acme/pr-watch/releases/assets/101",
            &[("Accept", "application/octet-stream")],
            LIMIT,
        )
        .expect_err("cut download");
    assert!(dl.is_network(), "{dl:?}");
    assert_eq!(dl.reach(), prw_core::reach::Reach::Lost, "{dl:?}");
}

#[test]
fn a_refused_connection_is_offline() {
    let _s = testkit::Sandbox::answering(&json!([]));
    std::env::set_var("PRW_GITHUB_API", "http://127.0.0.1:1");
    let result =
        Api::new()
            .expect("the client")
            .with_sleep(|_| {})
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
    std::env::set_var("PRW_GITHUB_API", "https://192.0.2.1:81");
    let started = std::time::Instant::now();
    let result = Api::with_connect_timeout(Duration::from_millis(50))
        .expect("the client")
        .with_sleep(|_| {})
        .read("ghe.example.com", "user", Duration::from_secs(5));
    let elapsed = started.elapsed();
    let err = result.expect_err("unreachable");
    assert!(elapsed < Duration::from_secs(2), "took {elapsed:?}");
    assert!(err.is_network(), "{err:?}");
    assert_eq!(err.reach(), prw_core::reach::Reach::Offline, "{err:?}");
    let said = err.to_string();
    assert!(
        said.contains("could not reach ghe.example.com")
            || said.contains("error connecting to ghe.example.com"),
        "{said}"
    );
}

#[test]
fn dead_server_with_connect_limit_and_eight_sec_call_fails_on_try_one_as_offline() {
    use std::sync::{Arc, Mutex};

    let waits = Arc::new(Mutex::new(Vec::<Duration>::new()));
    let record_waits = Arc::clone(&waits);
    let _s = testkit::Sandbox::answering(&json!([]));
    std::env::set_var("PRW_GITHUB_API", "http://127.0.0.1:1");
    let result = Api::with_connect_timeout(CONNECT_LIMIT)
        .expect("the client")
        .with_sleep(move |dur| record_waits.lock().unwrap().push(dur))
        .read("github.com", "user", Duration::from_secs(8));
    let err = result.expect_err("refused");
    assert_eq!(err.reach(), prw_core::reach::Reach::Offline, "{err:?}");
    assert!(
        waits.lock().unwrap().is_empty(),
        "connect error must not retry: {:?}",
        *waits.lock().unwrap()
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
fn a_next_link_that_is_no_address_is_an_error() {
    let _s = testkit::Sandbox::answering(&json!([
        {
            "call": "GET user/teams?per_page=100",
            "headers": {"Link": "<http://[>; rel=\"next\""},
            "body": [{"slug": "core"}]
        }
    ]));
    let pages =
        Api::new()
            .expect("the client")
            .pages("github.com", "user/teams?per_page=100", LIMIT);
    assert!(matches!(pages, Err(Failed::Said(_))), "{pages:?}");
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

    let ((), lines) = Spans::caught(&state, || {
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
    let ((), timeout_lines2) = Spans::caught(&state2, || {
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

    std::env::set_var("PRW_GITHUB_API", "http://127.0.0.1:1");
    let ((), connect_lines) = Spans::caught(&state2, || {
        let _ = api.read("github.com", "user", Duration::from_secs(5));
    });
    let last = connect_lines.last().expect("connect span");
    assert!(last.get("status").is_none(), "{last:?}");
    assert_eq!(last["ok"], false);
    assert_eq!(last["why"], "connect");
}

fn drop_then_ok(drops: usize) -> (String, std::thread::JoinHandle<usize>) {
    use std::io::{Read, Write};

    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("port");
    let addr = listener.local_addr().expect("addr");
    let handle = std::thread::spawn(move || {
        let mut seen = 0usize;
        for stream in listener.incoming().flatten() {
            seen += 1;
            let mut stream = stream;
            let mut buf = [0u8; 512];
            let _ = stream.read(&mut buf);
            if seen <= drops {
                drop(stream);
                continue;
            }
            let _ = stream.write_all(
                b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 8\r\nConnection: close\r\n\r\n{\"ok\":1}",
            );
            break;
        }
        seen
    });
    (format!("http://{addr}"), handle)
}

#[test]
fn read_retries_at_2_4_8_and_skips_4xx_graphql_and_writes() {
    use std::sync::{Arc, Mutex};

    use prw_core::spans::Spans;
    use prw_types::statedir::StateDir;

    let waits = Arc::new(Mutex::new(Vec::<Duration>::new()));
    let record_waits = Arc::clone(&waits);
    let sleeper = move |dur: Duration| {
        record_waits.lock().unwrap().push(dur);
    };

    let s = testkit::Sandbox::answering(&json!([]));
    let state = StateDir::new(s.state());
    let (url2, handle2) = drop_then_ok(2);
    std::env::set_var("PRW_GITHUB_API", &url2);
    let api = Api::new().expect("the client").with_sleep(sleeper.clone());
    let (res, lines) = Spans::caught(&state, || {
        api.read("github.com", "retry-two", Duration::from_secs(30))
    });
    assert!(res.is_ok(), "{res:?}");
    assert_eq!(handle2.join().unwrap(), 3);
    assert_eq!(
        *waits.lock().unwrap(),
        [Duration::from_secs(2), Duration::from_secs(4)]
    );
    assert_eq!(lines[0]["tries"], 3);

    waits.lock().unwrap().clear();
    let (url3, handle3) = drop_then_ok(3);
    std::env::set_var("PRW_GITHUB_API", &url3);
    let api3 = Api::new().expect("the client").with_sleep(sleeper.clone());
    let res3 = api3.read("github.com", "retry-three", Duration::from_secs(30));
    assert!(res3.is_ok(), "{res3:?}");
    assert_eq!(handle3.join().unwrap(), 4);
    assert_eq!(
        *waits.lock().unwrap(),
        [
            Duration::from_secs(2),
            Duration::from_secs(4),
            Duration::from_secs(8)
        ]
    );

    waits.lock().unwrap().clear();
    let _s4 = testkit::Sandbox::answering(&json!([
        {"call": "GET not-found", "status": 404, "body": {"message": "no"}},
        {"call": "GET unproc", "status": 422, "body": {"message": "bad"}},
        {"call": "POST graphql", "has": ["viewer"], "body": {"errors": [{"message": "nope"}]}},
        {"call": "POST repos/acme/orders/issues", "sleep_ms": 200, "body": {}},
        {"call": "POST graphql", "has": ["mutation"], "sleep_ms": 200, "body": {}}
    ]));
    let api4 = Api::new().expect("the client").with_sleep(sleeper.clone());
    assert!(api4
        .read("github.com", "not-found", Duration::from_secs(30))
        .is_err());
    assert!(api4
        .read("github.com", "unproc", Duration::from_secs(30))
        .is_err());
    assert!(api4
        .graphql(
            "github.com",
            "query { viewer { login } }",
            &json!({}),
            Duration::from_secs(30)
        )
        .is_err());
    std::env::set_var("PRW_GITHUB_LIMIT_MS", "50");
    assert!(api4
        .write(
            "github.com",
            "POST",
            "repos/acme/orders/issues",
            Some(json!({})),
            Duration::from_secs(30)
        )
        .is_err());
    assert!(api4
        .mutate(
            "github.com",
            "mutation { m { id } }",
            &json!({}),
            Duration::from_secs(30)
        )
        .is_err());
    std::env::remove_var("PRW_GITHUB_LIMIT_MS");
    assert_eq!(*waits.lock().unwrap(), Vec::<Duration>::new());

    waits.lock().unwrap().clear();
    let (url5, _handle5) = drop_then_ok(10);
    std::env::set_var("PRW_GITHUB_API", &url5);
    let api5 = Api::new().expect("the client").with_sleep(sleeper);
    let _ = api5.read("github.com", "capped", Duration::from_secs(3));
    assert_eq!(*waits.lock().unwrap(), [Duration::from_secs(2)]);
}

fn drop_all() -> (String, std::sync::Arc<std::sync::atomic::AtomicUsize>) {
    use std::io::Read;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("port");
    let addr = listener.local_addr().expect("addr");
    let seen = Arc::new(AtomicUsize::new(0));
    let count = Arc::clone(&seen);
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            count.fetch_add(1, Ordering::SeqCst);
            let mut buf = [0u8; 512];
            let _ = stream.read(&mut buf);
        }
    });
    (format!("http://{addr}"), seen)
}

fn cut_off_read(limit: Duration) -> (bool, Vec<Duration>, serde_json::Value, usize) {
    use std::sync::atomic::Ordering;
    use std::sync::{Arc, Mutex};

    use prw_core::spans::Spans;
    use prw_types::statedir::StateDir;

    let waits = Arc::new(Mutex::new(Vec::<Duration>::new()));
    let record_waits = Arc::clone(&waits);
    let s = testkit::Sandbox::answering(&json!([]));
    let state = StateDir::new(s.state());
    let (url, seen) = drop_all();
    std::env::set_var("PRW_GITHUB_API", &url);
    let api = Api::new()
        .expect("the client")
        .with_sleep(move |dur| record_waits.lock().unwrap().push(dur));
    let (res, lines) = Spans::caught(&state, || api.read("github.com", "cut-off", limit));
    let waited = waits.lock().unwrap().clone();
    (
        res.is_err(),
        waited,
        lines[0]["tries"].clone(),
        seen.load(Ordering::SeqCst),
    )
}

#[test]
fn a_read_cut_off_under_a_10_s_limit_waits_2_and_4_s_and_gives_up_after_3_tries() {
    let (failed, waits, tries, seen) = cut_off_read(Duration::from_secs(10));

    assert!(failed);
    assert_eq!(waits, [Duration::from_secs(2), Duration::from_secs(4)]);
    assert_eq!(tries, 3);
    assert_eq!(seen, 3);
}

#[test]
fn a_read_cut_off_under_the_15_s_look_limit_waits_2_4_and_8_s_and_gives_up_after_4_tries() {
    let (failed, waits, tries, seen) = cut_off_read(Duration::from_secs(15));

    assert!(failed);
    assert_eq!(
        waits,
        [
            Duration::from_secs(2),
            Duration::from_secs(4),
            Duration::from_secs(8)
        ]
    );
    assert_eq!(tries, 4);
    assert_eq!(seen, 4);
}

#[test]
fn a_host_that_is_away_gets_one_try_a_call_until_it_answers() {
    use std::sync::{Arc, Mutex};

    let waits = Arc::new(Mutex::new(Vec::<u64>::new()));
    let record_waits = Arc::clone(&waits);
    let waited = || std::mem::take(&mut *waits.lock().unwrap());
    let api = Api::new()
        .expect("the client")
        .with_sleep(move |dur| record_waits.lock().unwrap().push(dur.as_secs()));
    let read = |host: &str| api.read(host, "user", Duration::from_secs(30));

    let _s = testkit::Sandbox::answering(&json!([]));
    let (url, handle) = drop_then_ok(6);
    std::env::set_var("PRW_GITHUB_API", &url);
    assert!(read("github.com").is_err());
    assert_eq!(waited(), [2, 4, 8], "the first call tries again");
    assert!(read("").is_err());
    assert_eq!(waited(), [0u64; 0], "the next one does not");
    assert!(read("ghe.example.com").is_ok());
    assert_eq!(waited(), [2], "another host has its own tries");
    assert_eq!(handle.join().unwrap(), 7);

    let (url, handle) = drop_then_ok(0);
    std::env::set_var("PRW_GITHUB_API", &url);
    assert!(read("github.com").is_ok(), "back at the first try");
    assert_eq!(handle.join().unwrap(), 1);

    let (url, handle) = drop_then_ok(1);
    std::env::set_var("PRW_GITHUB_API", &url);
    assert!(read("github.com").is_ok());
    assert_eq!(waited(), [2], "a host that answered gets its tries back");
    assert_eq!(handle.join().unwrap(), 2);
}

mod random_texts {
    use proptest::prelude::*;
    use reqwest::header::{HeaderMap, HeaderValue};
    use testkit::Texts;

    use super::super::Answer;

    proptest! {
        #[test]
        fn a_link_header_is_read_for_its_next_page_without_stopping(
            text in Texts::new()
                .pieces(&["<", ">", ";", ",", " rel=\"next\"", "rel=next", "\"", "\\", "https://api.test/repos/a/b/pulls?page=2"])
                .samples(&[
                    "<https://api.test/x?page=2>; rel=\"next\", <https://api.test/x?page=9>; rel=\"last\"",
                    "<https://api.test/x?page=1>; title=\"a, b\\\"c\"; rel=\"prev\", <https://api.test/x?page=3>; rel=next",
                ])
                .strategy()
        ) {
            let mut headers = HeaderMap::new();
            if let Ok(value) = HeaderValue::from_str(&text) {
                headers.insert("link", value);
            }
            let answer = Answer { status: 200, headers, body: String::new() };
            let next = answer.next_link();
            prop_assert!(next.is_none() || text.contains('<'));
        }
    }
}

fn listening(answers: Vec<(String, String)>) -> (u16, std::thread::JoinHandle<Vec<String>>) {
    use std::io::{Read, Write};

    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("port");
    let port = listener.local_addr().expect("addr").port();
    let handle = std::thread::spawn(move || {
        let mut heads = Vec::new();
        for (extra, body) in answers {
            let Ok((mut stream, _)) = listener.accept() else {
                break;
            };
            let mut buf = [0u8; 4096];
            let n = stream.read(&mut buf).unwrap_or(0);
            heads.push(String::from_utf8_lossy(&buf[..n]).to_lowercase());
            let _ = stream.write_all(
                format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\n{extra}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                )
                .as_bytes(),
            );
        }
        heads
    });
    (port, handle)
}

#[test]
fn the_token_goes_only_to_the_base_address() {
    let _s = testkit::Sandbox::answering(&json!([]));
    let (own, own_seen) = listening(vec![
        (String::new(), "{}".into()),
        (String::new(), "{}".into()),
    ]);
    let (other, other_seen) = listening(vec![(String::new(), "{}".into())]);
    std::env::set_var("PRW_GITHUB_API", format!("http://127.0.0.1:{own}"));
    let api = Api::new().expect("the client");

    api.read("github.com", &format!("http://localhost:{other}/x"), LIMIT)
        .expect("other");
    api.read("github.com", &format!("http://127.0.0.1:{own}/y"), LIMIT)
        .expect("own");
    api.read("github.com", "repos/o/r", LIMIT)
        .expect("relative");

    let other_heads = other_seen.join().unwrap();
    assert!(!other_heads[0].contains("authorization"), "{other_heads:?}");
    for head in own_seen.join().unwrap() {
        assert!(head.contains("authorization: bearer test-token"), "{head}");
    }
}

#[test]
fn another_port_or_host_name_on_the_same_machine_gets_no_token() {
    let _s = testkit::Sandbox::answering(&json!([]));
    let (own, own_seen) = listening(vec![(String::new(), "{}".into())]);
    let (other, other_seen) = listening(vec![(String::new(), "{}".into())]);
    std::env::set_var("PRW_GITHUB_API", format!("http://127.0.0.1:{own}"));
    let api = Api::new().expect("the client");

    api.read("github.com", &format!("http://127.0.0.1:{other}/x"), LIMIT)
        .expect("other port");
    api.read("github.com", &format!("http://localhost:{own}/x"), LIMIT)
        .expect("other name");

    assert!(!other_seen.join().unwrap()[0].contains("authorization"));
    assert!(!own_seen.join().unwrap()[0].contains("authorization"));
}

#[test]
fn a_next_page_on_another_address_is_asked_without_the_token() {
    let _s = testkit::Sandbox::answering(&json!([]));
    let (other, other_seen) = listening(vec![(String::new(), "[{\"n\":2}]".into())]);
    let link = format!("Link: <http://localhost:{other}/p2>; rel=\"next\"\r\n");
    let (own, own_seen) = listening(vec![(link, "[{\"n\":1}]".into())]);
    std::env::set_var("PRW_GITHUB_API", format!("http://127.0.0.1:{own}"));

    let pages = Api::new()
        .expect("the client")
        .pages("github.com", "things", LIMIT)
        .expect("pages");

    assert_eq!(pages.len(), 2);
    assert!(own_seen.join().unwrap()[0].contains("authorization: bearer test-token"));
    assert!(!other_seen.join().unwrap()[0].contains("authorization"));
}

#[test]
fn the_token_goes_to_the_own_origin_only() {
    std::env::remove_var("PRW_GITHUB_API");
    let goes = |host: &str, url: &str| Api::token_goes_to(host, url);

    assert!(goes("github.com", "https://api.github.com/repos/o/r"));
    assert!(goes("", "https://api.github.com:443/repos/o/r"));
    assert!(!goes("github.com", "http://api.github.com/repos/o/r"));
    assert!(!goes("github.com", "https://api.github.com:8443/x"));
    assert!(!goes("github.com", "https://api.github.com.example.com/x"));
    assert!(!goes("github.com", "https://user@example.com/x"));
    assert!(!goes("github.com", "not an address"));
    assert!(goes("ghe.example.com", "https://ghe.example.com/api/v3/x"));
    assert!(goes(
        "ghe.example.com",
        "https://ghe.example.com/api/uploads/x"
    ));
    assert!(!goes("ghe.example.com", "https://github.com/x"));
    assert!(goes(
        "github.com",
        "https://uploads.github.com/repos/o/r/releases/1/assets"
    ));
    assert!(!goes("ghe.example.com", "https://uploads.github.com/x"));
}

fn mock_now() -> (
    std::sync::Arc<std::sync::atomic::AtomicU64>,
    impl Fn() -> std::time::Instant + Send + Sync + 'static,
) {
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::Arc;
    let base = std::time::Instant::now();
    let offset = Arc::new(AtomicU64::new(0));
    let clock = Arc::clone(&offset);
    (offset, move || {
        base + Duration::from_secs(clock.load(Ordering::Relaxed))
    })
}

#[test]
fn primary_rate_limit_pauses_until_reset_then_asks_again() {
    use std::sync::atomic::Ordering;

    prw_types::clock::fix("2026-12-17T14:21:00Z");
    let reset = prw_types::clock::parse("2026-12-17T14:41:00Z").unwrap();
    let s = testkit::Sandbox::answering(&json!([{
        "call": "GET user",
        "status": 403,
        "headers": {
            "x-ratelimit-remaining": "0",
            "x-ratelimit-reset": reset.to_string(),
            "date": "Thu, 17 Dec 2026 14:21:00 GMT"
        },
        "body": {"message": "API rate limit exceeded"}
    }]));
    let (offset, now_fn) = mock_now();
    let api = Api::new().expect("the client").with_now(now_fn);

    let first = api.read("github.com", "user", LIMIT).expect_err("limited");
    assert_eq!(
        first.to_string(),
        "GitHub's rate limit is used up until 2026-12-17T14:41:00Z"
    );
    assert_eq!(first.reach(), prw_core::reach::Reach::Turned);
    assert!(!first.is_network());

    for _ in 0..10 {
        let err = api.read("github.com", "user", LIMIT).expect_err("paused");
        assert_eq!(
            err.to_string(),
            "GitHub's rate limit is used up until 2026-12-17T14:41:00Z"
        );
        assert_eq!(err.reach(), prw_core::reach::Reach::Turned);
    }
    assert_eq!(s.github_seen().len(), 1);

    offset.store(1201, Ordering::Relaxed);
    let _ = api.read("github.com", "user", LIMIT);
    assert_eq!(s.github_seen().len(), 2);
}

fn limited_until_1441() -> serde_json::Value {
    let reset = prw_types::clock::parse("2026-12-17T14:41:00Z").unwrap();
    json!([{
        "call": "GET user",
        "status": 403,
        "headers": {
            "x-ratelimit-remaining": "0",
            "x-ratelimit-reset": reset.to_string(),
            "date": "Thu, 17 Dec 2026 14:21:00 GMT"
        },
        "body": {"message": "API rate limit exceeded"}
    }])
}

#[test]
fn a_primary_limit_whose_time_passed_while_the_computer_slept_is_over() {
    use std::sync::atomic::Ordering;

    prw_types::clock::fix("2026-12-17T14:21:00Z");
    let s = testkit::Sandbox::answering(&limited_until_1441());
    let (offset, now_fn) = mock_now();
    let api = Api::new().expect("the client").with_now(now_fn);
    api.read("github.com", "user", LIMIT).expect_err("limited");
    assert_eq!(s.github_seen().len(), 1);

    prw_types::clock::fix("2026-12-17T14:42:00Z");
    offset.store(60, Ordering::Relaxed);
    let _ = api.read("github.com", "user", LIMIT);
    assert_eq!(s.github_seen().len(), 2);
}

#[test]
fn a_retry_after_pause_whose_time_passed_while_the_computer_slept_frees_both_resources() {
    use std::sync::atomic::Ordering;

    prw_types::clock::fix("2026-12-17T14:21:00Z");
    let s = testkit::Sandbox::answering(&json!([
        {
            "call": "GET user",
            "status": 403,
            "headers": {"retry-after": "1200"},
            "body": {"message": "You have exceeded a secondary rate limit"}
        },
        {"call": "GET rate_limit", "body": {"resources": {}}},
        {"call": "POST graphql", "body": {"data": {"viewer": {"login": "me"}}}}
    ]));
    let (offset, now_fn) = mock_now();
    let api = Api::new().expect("the client").with_now(now_fn);
    let graphql = || api.graphql("github.com", "{ viewer { login } }", &json!({}), LIMIT);
    api.read("github.com", "user", LIMIT)
        .expect_err("secondary");
    api.read("github.com", "rate_limit", LIMIT)
        .expect_err("REST paused");
    graphql().expect_err("GraphQL paused");
    assert_eq!(s.github_seen().len(), 1);

    prw_types::clock::fix("2026-12-17T14:42:00Z");
    offset.store(60, Ordering::Relaxed);
    api.read("github.com", "rate_limit", LIMIT)
        .expect("REST is free again");
    graphql().expect("GraphQL is free again");
    assert_eq!(s.github_seen().len(), 3);
}

#[test]
fn a_pause_holds_through_the_whole_second_the_wall_clock_names_as_its_end() {
    use std::sync::atomic::Ordering;

    prw_types::clock::fix("2026-12-17T14:21:00Z");
    let s = testkit::Sandbox::answering(&limited_until_1441());
    let (offset, now_fn) = mock_now();
    let api = Api::new().expect("the client").with_now(now_fn);
    api.read("github.com", "user", LIMIT).expect_err("limited");

    offset.store(1199, Ordering::Relaxed);
    prw_types::clock::fix("2026-12-17T14:41:00Z");
    api.read("github.com", "user", LIMIT).expect_err("paused");
    assert_eq!(s.github_seen().len(), 1);

    prw_types::clock::fix("2026-12-17T14:41:01Z");
    let _ = api.read("github.com", "user", LIMIT);
    assert_eq!(s.github_seen().len(), 2);
}

#[test]
fn a_wall_clock_set_back_does_not_make_the_pause_longer() {
    use std::sync::atomic::Ordering;

    prw_types::clock::fix("2026-12-17T14:21:00Z");
    let s = testkit::Sandbox::answering(&limited_until_1441());
    let (offset, now_fn) = mock_now();
    let api = Api::new().expect("the client").with_now(now_fn);
    api.read("github.com", "user", LIMIT).expect_err("limited");

    prw_types::clock::fix("2026-12-17T13:42:00Z");
    offset.store(1201, Ordering::Relaxed);
    let _ = api.read("github.com", "user", LIMIT);
    assert_eq!(s.github_seen().len(), 2);
}

#[test]
fn a_pause_holds_while_both_clocks_are_before_its_end_and_notes_the_shorter_rest() {
    use prw_core::spans::Spans;
    use prw_types::statedir::StateDir;
    use std::sync::atomic::Ordering;

    prw_types::clock::fix("2026-12-17T14:21:00Z");
    let s = testkit::Sandbox::answering(&limited_until_1441());
    let state = StateDir::new(s.state());
    let (offset, now_fn) = mock_now();
    let api = Api::new().expect("the client").with_now(now_fn);
    api.read("github.com", "user", LIMIT).expect_err("limited");

    let left_at = |wall: &str, awake: u64| {
        prw_types::clock::fix(wall);
        offset.store(awake, Ordering::Relaxed);
        let (paused, lines) = Spans::caught(&state, || api.read("github.com", "user", LIMIT));
        assert_eq!(
            paused.expect_err("paused").to_string(),
            "GitHub's rate limit is used up until 2026-12-17T14:41:00Z"
        );
        lines.last().expect("the paused call's line")["left"].clone()
    };
    assert_eq!(left_at("2026-12-17T14:30:00Z", 540), 660);
    assert_eq!(left_at("2026-12-17T14:40:00Z", 540), 60);
    assert_eq!(left_at("2026-12-17T14:30:00Z", 1170), 30);
    assert_eq!(s.github_seen().len(), 1);
}

#[test]
fn graphql_and_rest_primary_limits_are_independent() {
    prw_types::clock::fix("2026-12-17T14:21:00Z");
    let reset = prw_types::clock::parse("2026-12-17T14:41:00Z").unwrap();
    let s = testkit::Sandbox::answering(&json!([
        {
            "call": "POST graphql",
            "headers": {
                "x-ratelimit-remaining": "0",
                "x-ratelimit-reset": reset.to_string(),
                "x-ratelimit-resource": "graphql",
                "date": "Thu, 17 Dec 2026 14:21:00 GMT"
            },
            "body": {"errors": [{"message": "API rate limit exceeded"}]}
        },
        {
            "call": "GET user",
            "body": {"login": "me"}
        }
    ]));
    let (_offset, now_fn) = mock_now();
    let api = Api::new().expect("the client").with_now(now_fn);

    let err = api
        .graphql("github.com", "{ viewer { login } }", &json!({}), LIMIT)
        .expect_err("graphql limited");
    assert!(err.to_string().contains("used up until"), "{err}");
    let err2 = api
        .graphql("github.com", "{ viewer { login } }", &json!({}), LIMIT)
        .expect_err("graphql paused");
    assert!(err2.to_string().contains("used up until"), "{err2}");
    let rest = api
        .read("github.com", "user", LIMIT)
        .expect("rest still works");
    assert!(rest.contains("\"login\":\"me\""));
    assert_eq!(
        s.github_seen()
            .iter()
            .filter(|line| line.starts_with("POST graphql"))
            .count(),
        1
    );
    assert_eq!(
        s.github_seen()
            .iter()
            .filter(|line| line.starts_with("GET user"))
            .count(),
        1
    );

    let s2 = testkit::Sandbox::answering(&json!([
        {
            "call": "GET user",
            "status": 403,
            "headers": {
                "x-ratelimit-remaining": "0",
                "x-ratelimit-reset": reset.to_string(),
                "x-ratelimit-resource": "core",
                "date": "Thu, 17 Dec 2026 14:21:00 GMT"
            },
            "body": {"message": "API rate limit exceeded"}
        },
        {
            "call": "POST graphql",
            "body": {"data": {"viewer": {"login": "me"}}}
        }
    ]));
    let (_offset2, now_fn2) = mock_now();
    let api2 = Api::new().expect("the client").with_now(now_fn2);
    assert!(api2.read("github.com", "user", LIMIT).is_err());
    assert!(api2.read("github.com", "user", LIMIT).is_err());
    let gql = api2
        .graphql("github.com", "{ viewer { login } }", &json!({}), LIMIT)
        .expect("graphql still works");
    assert!(gql.contains("\"login\":\"me\""));
    assert_eq!(
        s2.github_seen()
            .iter()
            .filter(|line| line.starts_with("GET user"))
            .count(),
        1
    );
}

#[test]
fn secondary_rate_limit_pauses_both_resources_from_retry_after_or_body() {
    use std::sync::atomic::Ordering;

    prw_types::clock::fix("2026-12-17T14:21:00Z");
    let s = testkit::Sandbox::answering(&json!([{
        "call": "GET user",
        "status": 403,
        "headers": {"retry-after": "90"},
        "body": {"message": "You have exceeded a secondary rate limit"}
    }]));
    let (offset, now_fn) = mock_now();
    let api = Api::new().expect("the client").with_now(now_fn);

    let err = api
        .read("github.com", "user", LIMIT)
        .expect_err("secondary");
    assert_eq!(
        err.to_string(),
        "GitHub asks for a pause until 2026-12-17T14:22:30Z"
    );
    assert_eq!(err.reach(), prw_core::reach::Reach::Turned);

    let gql = api
        .graphql("github.com", "{ viewer { login } }", &json!({}), LIMIT)
        .expect_err("graphql paused too");
    assert_eq!(
        gql.to_string(),
        "GitHub asks for a pause until 2026-12-17T14:22:30Z"
    );
    assert_eq!(s.github_seen().len(), 1);

    offset.store(91, Ordering::Relaxed);
    let _ = api.read("github.com", "user", LIMIT);
    assert_eq!(s.github_seen().len(), 2);

    let s2 = testkit::Sandbox::answering(&json!([{
        "call": "GET user",
        "status": 403,
        "body": {"message": "You have exceeded a secondary rate limit"}
    }]));
    let (offset2, now_fn2) = mock_now();
    let api2 = Api::new().expect("the client").with_now(now_fn2);
    let err2 = api2
        .read("github.com", "user", LIMIT)
        .expect_err("body secondary");
    assert_eq!(
        err2.to_string(),
        "GitHub asks for a pause until 2026-12-17T14:22:00Z"
    );
    offset2.store(59, Ordering::Relaxed);
    assert!(api2
        .graphql("github.com", "{ viewer { login } }", &json!({}), LIMIT)
        .is_err());
    assert_eq!(s2.github_seen().len(), 1);
    offset2.store(61, Ordering::Relaxed);
    let _ = api2.read("github.com", "user", LIMIT);
    assert_eq!(s2.github_seen().len(), 2);
}

#[test]
fn skewed_mac_clock_uses_date_header_delta_and_falls_back_when_missing() {
    use std::sync::atomic::Ordering;

    prw_types::clock::fix("2026-12-17T16:21:00Z");
    let reset = prw_types::clock::parse("2026-12-17T14:41:00Z").unwrap();
    let s = testkit::Sandbox::answering(&json!([{
        "call": "GET user",
        "status": 403,
        "headers": {
            "x-ratelimit-remaining": "0",
            "x-ratelimit-reset": reset.to_string(),
            "date": "Thu, 17 Dec 2026 14:21:00 GMT"
        },
        "body": {"message": "API rate limit exceeded"}
    }]));
    let (offset, now_fn) = mock_now();
    let api = Api::new().expect("the client").with_now(now_fn);

    let err = api.read("github.com", "user", LIMIT).expect_err("limited");
    assert_eq!(
        err.to_string(),
        "GitHub's rate limit is used up until 2026-12-17T16:41:00Z"
    );
    offset.store(19 * 60, Ordering::Relaxed);
    assert!(api.read("github.com", "user", LIMIT).is_err());
    assert_eq!(s.github_seen().len(), 1);
    offset.store(21 * 60, Ordering::Relaxed);
    let _ = api.read("github.com", "user", LIMIT);
    assert_eq!(s.github_seen().len(), 2);

    let mac_reset = prw_types::clock::parse("2026-12-17T16:41:00Z").unwrap();
    let s2 = testkit::Sandbox::answering(&json!([{
        "call": "GET user",
        "status": 403,
        "headers": {
            "x-ratelimit-remaining": "0",
            "x-ratelimit-reset": mac_reset.to_string()
        },
        "body": {"message": "API rate limit exceeded"}
    }]));
    let (offset2, now_fn2) = mock_now();
    let api2 = Api::new().expect("the client").with_now(now_fn2);
    let err2 = api2.read("github.com", "user", LIMIT).expect_err("limited");
    assert_eq!(
        err2.to_string(),
        "GitHub's rate limit is used up until 2026-12-17T16:41:00Z"
    );
    offset2.store(19 * 60, Ordering::Relaxed);
    assert!(api2.read("github.com", "user", LIMIT).is_err());
    assert_eq!(s2.github_seen().len(), 1);
}

#[test]
fn wait_is_capped_at_one_hour_and_floored_at_sixty_seconds() {
    use std::sync::atomic::Ordering;

    prw_types::clock::fix("2026-12-17T14:00:00Z");
    let five_hours = prw_types::clock::parse("2026-12-17T19:00:00Z").unwrap();
    let s = testkit::Sandbox::answering(&json!([{
        "call": "GET user",
        "status": 403,
        "headers": {
            "x-ratelimit-remaining": "0",
            "x-ratelimit-reset": five_hours.to_string(),
            "date": "Thu, 17 Dec 2026 14:00:00 GMT"
        },
        "body": {"message": "API rate limit exceeded"}
    }]));
    let (offset, now_fn) = mock_now();
    let api = Api::new().expect("the client").with_now(now_fn);
    let err = api.read("github.com", "user", LIMIT).expect_err("capped");
    assert_eq!(
        err.to_string(),
        "GitHub's rate limit is used up until 2026-12-17T15:00:00Z"
    );
    offset.store(3599, Ordering::Relaxed);
    assert!(api.read("github.com", "user", LIMIT).is_err());
    assert_eq!(s.github_seen().len(), 1);
    offset.store(3601, Ordering::Relaxed);
    let _ = api.read("github.com", "user", LIMIT);
    assert_eq!(s.github_seen().len(), 2);

    let past = prw_types::clock::parse("2026-12-17T13:55:00Z").unwrap();
    let s2 = testkit::Sandbox::answering(&json!([{
        "call": "GET user",
        "status": 403,
        "headers": {
            "x-ratelimit-remaining": "0",
            "x-ratelimit-reset": past.to_string(),
            "date": "Thu, 17 Dec 2026 14:00:00 GMT"
        },
        "body": {"message": "API rate limit exceeded"}
    }]));
    let (offset2, now_fn2) = mock_now();
    let api2 = Api::new().expect("the client").with_now(now_fn2);
    let err2 = api2
        .read("github.com", "user", LIMIT)
        .expect_err("past reset");
    assert_eq!(
        err2.to_string(),
        "GitHub's rate limit is used up until 2026-12-17T14:01:00Z"
    );
    offset2.store(59, Ordering::Relaxed);
    assert!(api2.read("github.com", "user", LIMIT).is_err());
    assert_eq!(s2.github_seen().len(), 1);
    offset2.store(61, Ordering::Relaxed);
    let _ = api2.read("github.com", "user", LIMIT);
    assert_eq!(s2.github_seen().len(), 2);

    let s3 = testkit::Sandbox::answering(&json!([{
        "call": "GET user",
        "status": 429,
        "headers": {"retry-after": "0"},
        "body": {"message": "slow down"}
    }]));
    let (offset3, now_fn3) = mock_now();
    let api3 = Api::new().expect("the client").with_now(now_fn3);
    let err3 = api3.read("github.com", "user", LIMIT).expect_err("retry 0");
    assert_eq!(
        err3.to_string(),
        "GitHub asks for a pause until 2026-12-17T14:01:00Z"
    );
    offset3.store(59, Ordering::Relaxed);
    assert!(api3.read("github.com", "user", LIMIT).is_err());
    assert_eq!(s3.github_seen().len(), 1);
}

#[test]
fn pause_is_per_host_and_explicit_token_bypasses_it() {
    prw_types::clock::fix("2026-12-17T14:21:00Z");
    let s = testkit::Sandbox::answering(&json!([
        {
            "call": "GET user",
            "has": ["authorization: Bearer new-token"],
            "status": 403,
            "headers": {"retry-after": "120"},
            "body": {"message": "limited on new token"}
        },
        {
            "call": "GET user",
            "status": 403,
            "headers": {"retry-after": "120"},
            "body": {"message": "limited"}
        },
        {
            "call": "GET rate_limit",
            "body": {"resources": {}}
        }
    ]));
    let (_offset, now_fn) = mock_now();
    let api = Api::new().expect("the client").with_now(now_fn);

    let explicit = api
        .fetch(
            "github.com",
            Some("new-token"),
            &super::Call::get("user", LIMIT),
        )
        .expect("explicit token reaches server and sets no pause");
    assert_eq!(explicit.status, 403);
    assert!(api.read("github.com", "rate_limit", LIMIT).is_ok());

    assert!(api.read("github.com", "user", LIMIT).is_err());
    assert!(api.read("github.com", "rate_limit", LIMIT).is_err());
    assert!(api.read("ghe.example.com", "rate_limit", LIMIT).is_ok());

    let during_pause = api
        .fetch(
            "github.com",
            Some("new-token"),
            &super::Call::get("user", LIMIT),
        )
        .expect("explicit token bypasses pause");
    assert_eq!(during_pause.status, 403);
    assert_eq!(s.github_seen().len(), 5);
}

#[test]
fn permission_403_with_remaining_quota_sets_no_pause() {
    let s = testkit::Sandbox::answering(&json!([{
        "call": "GET repos/acme/secret",
        "status": 403,
        "headers": {"x-ratelimit-remaining": "5"},
        "body": {"message": "Resource not accessible by integration"}
    }]));
    let api = Api::new().expect("the client");

    assert!(api.read("github.com", "repos/acme/secret", LIMIT).is_err());
    assert!(api.read("github.com", "repos/acme/secret", LIMIT).is_err());
    assert_eq!(s.github_seen().len(), 2);
}

#[test]
fn github_call_span_records_the_answer_size_only_when_an_answer_came() {
    use prw_core::spans::Spans;
    use prw_types::statedir::StateDir;

    let data = r#"{"data":{"viewer":{"login":"me"}}}"#;
    let refused = r#"{"errors":[{"message":"bad node"}]}"#;
    let s = testkit::Sandbox::answering(&json!([]));
    let state = StateDir::new(s.state());
    let (port, _seen) = listening(vec![
        (String::new(), data.into()),
        (String::new(), refused.into()),
    ]);
    std::env::set_var("PRW_GITHUB_API", format!("http://127.0.0.1:{port}"));
    let api = Api::new().expect("the client");
    let ((), lines) = Spans::caught(&state, || {
        let _ = api.graphql(
            "github.com",
            "query { viewer { login } }",
            &json!({}),
            LIMIT,
        );
        let _ = api.graphql(
            "github.com",
            "query { viewer { login } }",
            &json!({}),
            LIMIT,
        );
    });
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert_eq!(lines[0]["span"], "github.call");
    assert_eq!(lines[0]["ok"], true);
    assert_eq!(lines[0]["bytes"], data.len());
    assert_eq!(lines[1]["why"], "graphql");
    assert_eq!(lines[1]["bytes"], refused.len());

    std::env::set_var("PRW_GITHUB_API", "http://127.0.0.1:1");
    let api = Api::new().expect("the client").with_sleep(|_| {});
    let ((), unanswered) = Spans::caught(&state, || {
        let _ = api.graphql(
            "github.com",
            "query { viewer { login } }",
            &json!({}),
            LIMIT,
        );
    });
    std::env::remove_var("PRW_GITHUB_API");
    let last = unanswered.last().expect("the unanswered call's line");
    assert_eq!(last["span"], "github.call");
    assert_eq!(last["ok"], false);
    assert!(last.get("bytes").is_none(), "{last:?}");
}

#[test]
fn a_call_that_names_a_value_is_labelled_by_the_word_before_it() {
    use super::endpoint;
    assert_eq!(
        endpoint("repos/acme/shop/git/refs/heads/feature%2Fnew-cart"),
        "heads"
    );
    assert_eq!(
        endpoint("repos/acme/shop/compare/abc123...def456?per_page=1"),
        "compare"
    );
    assert_eq!(
        endpoint("repos/acme/shop/contents/docs/guide.md"),
        "contents"
    );
    assert_eq!(endpoint("repos/acme/shop/releases/tags/v1.2.3"), "tags");
}

#[test]
fn a_call_that_names_no_value_keeps_its_label() {
    use super::endpoint;
    assert_eq!(endpoint("repos/acme/shop/pulls/42/reviews"), "reviews");
    assert_eq!(endpoint("repos/acme/shop/issues/comments/9001"), "comments");
    assert_eq!(endpoint("repos/acme/shop/actions/jobs/314/logs"), "logs");
    assert_eq!(endpoint("repos/acme/shop/pulls"), "pulls");
    assert_eq!(endpoint("repos/acme/shop"), "repos");
    assert_eq!(endpoint("repos/acme/shop/releases/latest"), "latest");
}

#[test]
fn a_keychain_that_fails_sends_no_call_without_the_token() {
    let s = testkit::Sandbox::answering(&json!([]));
    std::env::set_var("FAKE_SECURITY_FAIL", "the keychain is locked");
    let api = Api::new().expect("the client");
    let variables = json!({"owner": "acme"});

    let refused = [
        api.read("github.com", "user", LIMIT).map(drop),
        api.read_bytes("github.com", "repos/acme/orders/zipball", &[], LIMIT)
            .map(drop),
        api.graphql(
            "github.com",
            "query { viewer { login } }",
            &variables,
            LIMIT,
        )
        .map(drop),
        api.mutate("github.com", "mutation { x }", &variables, LIMIT)
            .map(drop),
    ];

    for result in refused {
        let failed = result.expect_err("no token was read");
        assert_eq!(failed.reach(), prw_core::reach::Reach::Turned);
        assert_eq!(
            failed.to_string(),
            "the keychain did not give the GitHub token: the keychain is locked"
        );
    }
    assert_eq!(s.github_seen(), [""; 0]);
}

#[test]
fn a_keychain_that_fails_after_a_read_sends_every_call_with_the_last_token() {
    let s = testkit::Sandbox::answering(&json!([{
        "call": "POST graphql",
        "has": ["authorization: Bearer test-token"],
        "body": {"data": {}}
    }]));
    let api = Api::new().expect("the client");
    let check = || {
        ["orders", "billing", "stock"].map(|repo| {
            api.graphql("github.com", "query { x }", &json!({ "name": repo }), LIMIT)
                .is_ok()
        })
    };
    std::env::set_var("PRW_NOW", "2026-12-19T10:00:00Z");
    assert_eq!(check(), [true; 3]);

    std::env::set_var("FAKE_SECURITY_FAIL", "the keychain is locked");
    std::env::set_var("PRW_NOW", "2026-12-19T10:02:00Z");
    assert_eq!(check(), [true; 3], "calls went out without the token");
    assert_eq!(s.github_seen().len(), 6);
}

#[test]
fn github_api_opens_fresh_connection_after_sleep() {
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};

    use crate::httppool::Stamp;

    let _s = testkit::Sandbox::answering(&json!([]));
    let listener = TcpListener::bind("127.0.0.1:0").expect("port");
    let addr = listener.local_addr().expect("addr");
    let accepts = Arc::new(AtomicUsize::new(0));
    let accepts_in = Arc::clone(&accepts);
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            accepts_in.fetch_add(1, Ordering::SeqCst);
            std::thread::spawn(move || {
                let mut stream = stream;
                let mut buf = [0u8; 2048];
                let reply = b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 2\r\nConnection: keep-alive\r\n\r\n[]";
                loop {
                    let mut received = Vec::new();
                    loop {
                        match stream.read(&mut buf) {
                            Ok(0) | Err(_) => return,
                            Ok(n) => {
                                received.extend_from_slice(&buf[..n]);
                                if received.windows(4).any(|w| w == b"\r\n\r\n") {
                                    break;
                                }
                            }
                        }
                    }
                    if stream.write_all(reply).is_err() {
                        return;
                    }
                }
            });
        }
    });

    let stamp = Arc::new(Mutex::new(Stamp {
        wall: 1_000,
        awake: Duration::from_secs(100),
    }));
    let stamp_in = Arc::clone(&stamp);
    let api = Api::new()
        .expect("the client")
        .with_pool_clock(move || *stamp_in.lock().unwrap());
    let url = format!("http://{addr}/releases");

    assert_eq!(api.get("github.com", &url, LIMIT).unwrap().status, 200);
    assert_eq!(accepts.load(Ordering::SeqCst), 1);

    *stamp.lock().unwrap() = Stamp {
        wall: 1_010,
        awake: Duration::from_secs(110),
    };
    assert_eq!(api.get("github.com", &url, LIMIT).unwrap().status, 200);
    assert_eq!(accepts.load(Ordering::SeqCst), 1);

    *stamp.lock().unwrap() = Stamp {
        wall: 2_567,
        awake: Duration::from_secs(195),
    };
    assert_eq!(api.get("github.com", &url, LIMIT).unwrap().status, 200);
    assert_eq!(accepts.load(Ordering::SeqCst), 2);
}

#[test]
fn github_api_refuses_non_loopback_http() {
    let _s = testkit::Sandbox::answering(&json!([]));
    let started = std::time::Instant::now();
    let err = Api::with_connect_timeout(Duration::from_millis(600))
        .expect("the client")
        .with_sleep(|_| {})
        .read("github.com", "http://192.0.2.1:81/user", LIMIT)
        .unwrap_err();
    let elapsed = started.elapsed();
    assert!(!err.is_network(), "{err:?}");
    assert!(matches!(err, Failed::Said(_)), "{err:?}");
    assert!(elapsed < Duration::from_millis(400), "took {elapsed:?}");
}

#[test]
fn github_api_rejects_oversize_response_body() {
    use std::io::{Read, Write};
    use std::net::TcpListener;

    let _s = testkit::Sandbox::answering(&json!([]));
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/big", listener.local_addr().unwrap());
    let handle = std::thread::spawn(move || {
        if let Ok((mut stream, _)) = listener.accept() {
            let _ = stream.read(&mut [0; 2048]);
            let pad = " ".repeat(17 * 1024 * 1024);
            let total = pad.len() + 2;
            let head = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {total}\r\nConnection: close\r\n\r\n"
            );
            let _ = stream.write_all(head.as_bytes());
            let _ = stream.write_all(pad.as_bytes());
            let _ = stream.write_all(b"{}");
        }
    });

    let err = Api::new()
        .expect("the client")
        .with_sleep(|_| {})
        .read("github.com", &url, LIMIT)
        .unwrap_err();
    let _ = handle.join();
    assert!(
        matches!(err, Failed::Said(ref why) if why.contains("exceeded")),
        "{err:?}"
    );
}

#[test]
fn github_read_bytes_follows_redirect_and_rejects_oversize_download() {
    use std::io::{Read, Write};
    use std::net::TcpListener;

    let _s = testkit::Sandbox::answering(&json!([]));
    let asset = TcpListener::bind("127.0.0.1:0").unwrap();
    let asset_addr = asset.local_addr().unwrap();
    std::thread::spawn(move || {
        if let Ok((mut stream, _)) = asset.accept() {
            let _ = stream.read(&mut [0; 2048]);
            let _ = stream.write_all(
                b"HTTP/1.1 200 OK\r\nContent-Length: 4\r\nConnection: close\r\n\r\nBIN!",
            );
        }
    });

    let redirect = TcpListener::bind("127.0.0.1:0").unwrap();
    let redirect_url = format!("http://{}/asset", redirect.local_addr().unwrap());
    let location = format!("http://{asset_addr}/blob");
    std::thread::spawn(move || {
        if let Ok((mut stream, _)) = redirect.accept() {
            let _ = stream.read(&mut [0; 2048]);
            let reply = format!(
                "HTTP/1.1 302 Found\r\nLocation: {location}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
            );
            let _ = stream.write_all(reply.as_bytes());
        }
    });

    let api = Api::new().expect("the client").with_sleep(|_| {});
    let got = api
        .read_bytes("github.com", &redirect_url, &[], LIMIT)
        .unwrap();
    assert_eq!(got, b"BIN!");

    let huge = TcpListener::bind("127.0.0.1:0").unwrap();
    let huge_url = format!("http://{}/huge", huge.local_addr().unwrap());
    std::thread::spawn(move || {
        if let Ok((mut stream, _)) = huge.accept() {
            let _ = stream.read(&mut [0; 2048]);
            let _ = stream.write_all(
                b"HTTP/1.1 200 OK\r\nContent-Length: 300000000\r\nConnection: close\r\n\r\n",
            );
        }
    });
    let err = api
        .read_bytes("github.com", &huge_url, &[], LIMIT)
        .unwrap_err();
    assert!(
        matches!(err, Failed::Said(ref why) if why.contains("exceeded")),
        "{err:?}"
    );
}
