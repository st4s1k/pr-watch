#![allow(clippy::disallowed_methods)]

use std::net::TcpListener;

use prw_adapters::slack::RestSlack;
use prw_core::slack::{Fail, Kind, Slack, SlackTs};
use prw_types::fresh_dir;
use prw_types::statedir::StateDir;
use testkit::FakeJira;

fn slack_with(fake: &FakeJira, token: &'static str) -> RestSlack {
    RestSlack::with(&fake.url, move || Some(token.to_string()))
}

#[test]
fn seven_read_methods_send_bearer_and_parse_answers() {
    let fake = FakeJira::start(&[
        (
            "POST /auth.test",
            r#"{"ok":true,"url":"https://example.slack.com/","user_id":"U0TEST01","user":"alex","team_id":"T0TEST01","team":"Example Team"}"#,
        ),
        (
            "GET /conversations.list",
            r#"{"ok":true,"channels":[
                {"id":"C0TEST01","name":"build","is_channel":true,"is_private":false,"is_im":false,"is_mpim":false},
                {"id":"G0TEST01","name":"secret","is_private":true,"is_im":false,"is_mpim":false},
                {"id":"D0TEST01","is_im":true,"user":"U0TEST02"},
                {"id":"G0TEST02","name":"mpdm-a-b","is_mpim":true,"is_private":true}
            ],"response_metadata":{"next_cursor":""}}"#,
        ),
        (
            "GET /conversations.history",
            r#"{"ok":true,"messages":[
                {"type":"message","user":"U0TEST02","text":"second","ts":"1766300002.000000","thread_ts":"1766300001.000000","reply_count":2},
                {"type":"message","user":"U0TEST01","text":"first","ts":"1766300001.000000"}
            ],"has_more":false}"#,
        ),
        (
            "GET /conversations.replies",
            r#"{"ok":true,"messages":[
                {"type":"message","user":"U0TEST01","text":"root","ts":"1766300001.000000","thread_ts":"1766300001.000000"},
                {"type":"message","user":"U0TEST02","text":"reply","ts":"1766300003.000000","thread_ts":"1766300001.000000"}
            ],"has_more":false}"#,
        ),
        (
            "GET /search.messages",
            r#"{"ok":true,"messages":{"matches":[
                {"channel":{"id":"C0TEST01","name":"build"},"ts":"1766300005.000000","text":"hi <@U0TEST01>","user":"U0TEST02","permalink":"https://example.slack.com/archives/C0TEST01/p1766300005000000"}
            ],"paging":{"count":100,"page":1,"pages":1,"total":1}}}"#,
        ),
        (
            "GET /users.info",
            r#"{"ok":true,"user":{"id":"U0TEST02","name":"sam","real_name":"Sam Builder","profile":{"display_name":"samb"}}}"#,
        ),
    ]);
    let client = slack_with(&fake, "xoxp-test");

    let checked = client.check("xoxp-check").unwrap();
    assert_eq!(checked.user_id, "U0TEST01");
    assert_eq!(checked.team, "Example Team");

    let who = client.who().unwrap();
    assert_eq!(who.user, "alex");
    assert_eq!(who.url, "https://example.slack.com/");

    let channels = client.channels().unwrap();
    assert_eq!(channels.len(), 4);
    assert_eq!(channels[0].kind, Kind::Public);
    assert_eq!(channels[1].kind, Kind::Private);
    assert_eq!(channels[2].kind, Kind::Direct);
    assert_eq!(channels[2].name, "");
    assert_eq!(channels[2].user, "U0TEST02");
    assert_eq!(channels[3].kind, Kind::Group);

    let history = client.history("C0TEST01", "1766300000.000000").unwrap();
    assert_eq!(history.len(), 2);
    assert_eq!(history[0].ts, "1766300001.000000");
    assert_eq!(
        history[0].link,
        "https://example.slack.com/archives/C0TEST01/p1766300001000000"
    );
    assert_eq!(history[1].ts, "1766300002.000000");
    assert_eq!(history[1].replies, 2);

    let replies = client.replies("C0TEST01", "1766300001.000000", "").unwrap();
    assert_eq!(replies.len(), 2);
    assert_eq!(replies[1].text, "reply");
    assert_eq!(
        replies[1].link,
        "https://example.slack.com/archives/C0TEST01/p1766300003000000?thread_ts=1766300001.000000&cid=C0TEST01"
    );

    let matches = client.search("<@U0TEST01>", "1766300000.000000").unwrap();
    assert_eq!(matches.len(), 1);
    assert_eq!(matches[0].channel, "C0TEST01");
    assert_eq!(
        matches[0].link,
        "https://example.slack.com/archives/C0TEST01/p1766300005000000"
    );

    let person = client.person("U0TEST02").unwrap();
    assert_eq!(person.name, "sam");
    assert_eq!(person.shown, "samb");

    let seen = fake.seen();
    assert_eq!(seen.len(), 7);
    assert_eq!(seen[0].header("authorization"), Some("Bearer xoxp-check"));
    for req in &seen[1..] {
        assert_eq!(req.header("authorization"), Some("Bearer xoxp-test"));
    }
    assert_eq!(
        (seen[0].method.as_str(), seen[0].path.as_str()),
        ("POST", "/auth.test")
    );
    assert_eq!(
        (seen[1].method.as_str(), seen[1].path.as_str()),
        ("POST", "/auth.test")
    );
    assert!(seen[2].path.starts_with("/conversations.list?"));
    assert!(seen[2].path.contains("exclude_archived=true"));
    assert!(seen[3].path.contains("channel=C0TEST01"));
    assert!(seen[3].path.contains("oldest=1766300000.000000"));
    assert!(seen[4].path.contains("ts=1766300001.000000"));
    assert!(seen[5].path.contains("sort=timestamp"));
    assert!(seen[5].path.contains("sort_dir=desc"));
    assert!(seen[6].path.contains("user=U0TEST02"));
}

#[test]
fn history_and_channels_follow_next_cursor_oldest_first() {
    let fake = FakeJira::start(&[
        (
            "GET /conversations.history",
            r#"{"ok":true,"messages":[{"ts":"1766300004.000000","user":"U1","text":"d"},{"ts":"1766300003.000000","user":"U1","text":"c"}],"has_more":true,"response_metadata":{"next_cursor":"CUR2"}}"#,
        ),
        (
            "GET /conversations.history",
            r#"{"ok":true,"messages":[{"ts":"1766300002.000000","user":"U1","text":"b"},{"ts":"1766300001.000000","user":"U1","text":"a"}],"has_more":false,"response_metadata":{"next_cursor":""}}"#,
        ),
        (
            "GET /conversations.list",
            r#"{"ok":true,"channels":[{"id":"C1","name":"one"}],"response_metadata":{"next_cursor":"LIST2"}}"#,
        ),
        (
            "GET /conversations.list",
            r#"{"ok":true,"channels":[{"id":"C2","name":"two"}],"response_metadata":{"next_cursor":""}}"#,
        ),
    ]);
    let client = slack_with(&fake, "xoxp-test");
    let msgs = client.history("C1", "").unwrap();
    let ts: Vec<&str> = msgs.iter().map(|m| m.ts.as_str()).collect();
    assert_eq!(
        ts,
        [
            "1766300001.000000",
            "1766300002.000000",
            "1766300003.000000",
            "1766300004.000000",
        ]
    );
    let chans = client.channels().unwrap();
    let ids: Vec<&str> = chans.iter().map(|c| c.id.as_str()).collect();
    assert_eq!(ids, ["C1", "C2"]);
    let seen = fake.seen();
    assert!(seen[1].path.contains("cursor=CUR2"));
    assert!(seen[3].path.contains("cursor=LIST2"));
}

#[test]
fn search_stops_at_oldest_and_respects_page_count() {
    let fake = FakeJira::start(&[
        (
            "GET /search.messages",
            r#"{"ok":true,"messages":{"matches":[
                {"channel":{"id":"C1"},"ts":"1766300005.000000","text":"new","user":"U1","permalink":"https://example.slack.com/p5"},
                {"channel":{"id":"C1"},"ts":"1766300002.000000","text":"old","user":"U1","permalink":"https://example.slack.com/p2"}
            ],"paging":{"count":100,"page":1,"pages":3,"total":6}}}"#,
        ),
        (
            "GET /search.messages",
            r#"{"ok":true,"messages":{"matches":[
                {"channel":{"id":"C1"},"ts":"1766300001.000000","text":"older","user":"U1","permalink":"https://example.slack.com/p1"}
            ],"paging":{"count":100,"page":2,"pages":3,"total":6}}}"#,
        ),
    ]);
    let client = slack_with(&fake, "xoxp-test");
    let stopped = client.search("<@U1>", "1766300002.000000").unwrap();
    assert_eq!(stopped.len(), 1);
    assert_eq!(stopped[0].ts, "1766300005.000000");
    assert_eq!(fake.seen().len(), 1);

    let paged = FakeJira::start(&[
        (
            "GET /search.messages",
            r#"{"ok":true,"messages":{"matches":[
                {"channel":{"id":"C1"},"ts":"1766300006.000000","text":"two","user":"U1","permalink":"https://example.slack.com/p6"}
            ],"paging":{"count":100,"page":1,"pages":2,"total":2}}}"#,
        ),
        (
            "GET /search.messages",
            r#"{"ok":true,"messages":{"matches":[
                {"channel":{"id":"C1"},"ts":"1766300004.000000","text":"one","user":"U1","permalink":"https://example.slack.com/p4"}
            ],"paging":{"count":100,"page":2,"pages":2,"total":2}}}"#,
        ),
    ]);
    let all = slack_with(&paged, "xoxp-test")
        .search("<@U1>", "1766300000.000000")
        .unwrap();
    let ts: Vec<&str> = all.iter().map(|m| m.ts.as_str()).collect();
    assert_eq!(ts, ["1766300004.000000", "1766300006.000000"]);
    assert_eq!(paged.seen().len(), 2);
}

#[test]
fn maps_429_refused_scope_failed_bad_json_and_network() {
    let limited_30 = FakeJira::start(&[(
        "POST /auth.test",
        r#"header Retry-After:30 429 {"ok":false,"error":"ratelimited"}"#,
    )]);
    assert!(matches!(
        slack_with(&limited_30, "xoxp-test").who(),
        Err(Fail::Limited { wait: 30, .. })
    ));

    let limited_default = FakeJira::start(&[(
        "POST /auth.test",
        r#"429 {"ok":false,"error":"ratelimited"}"#,
    )]);
    assert!(matches!(
        slack_with(&limited_default, "xoxp-test").who(),
        Err(Fail::Limited { wait: 60, .. })
    ));

    let refused = FakeJira::start(&[("POST /auth.test", r#"{"ok":false,"error":"invalid_auth"}"#)]);
    match slack_with(&refused, "xoxp-test").who() {
        Err(Fail::Refused(line)) => assert!(line.contains("invalid_auth"), "{line}"),
        other => panic!("expected Refused, got {other:?}"),
    }

    let scope = FakeJira::start(&[(
        "GET /search.messages",
        r#"{"ok":false,"error":"missing_scope","needed":"search:read"}"#,
    )]);
    match slack_with(&scope, "xoxp-test").search("<@U1>", "") {
        Err(Fail::Scope(line)) => assert!(line.contains("search:read"), "{line}"),
        other => panic!("expected Scope, got {other:?}"),
    }

    let missing = FakeJira::start(&[(
        "GET /conversations.history",
        r#"{"ok":false,"error":"channel_not_found"}"#,
    )]);
    match slack_with(&missing, "xoxp-test").history("C0BAD", "") {
        Err(Fail::Failed { code, .. }) => assert_eq!(code, "channel_not_found"),
        other => panic!("expected Failed, got {other:?}"),
    }

    let garbled = FakeJira::start(&[("POST /auth.test", "not json")]);
    assert!(matches!(
        slack_with(&garbled, "xoxp-test").who(),
        Err(Fail::Failed { ref code, .. }) if code.is_empty()
    ));

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let closed_url = format!("http://{}", listener.local_addr().unwrap());
    drop(listener);
    let client = RestSlack::with(&closed_url, || Some("xoxp-test".into()));
    assert!(matches!(client.who(), Err(Fail::Network { .. })));
}

#[test]
fn missing_token_sends_no_request_and_check_uses_typed_token() {
    let fake = FakeJira::start(&[(
        "POST /auth.test",
        r#"{"ok":true,"user_id":"U1","user":"alex","team_id":"T1","team":"Example Team"}"#,
    )]);
    let empty = RestSlack::with(&fake.url, || None);
    assert!(matches!(empty.who(), Err(Fail::NoToken(_))));
    assert!(fake.seen().is_empty());

    let saved = RestSlack::with(&fake.url, || Some("xoxp-saved".into()));
    let who = saved.check("xoxp-typed").unwrap();
    assert_eq!(who.user_id, "U1");
    let seen = fake.seen();
    assert_eq!(seen.len(), 1);
    assert_eq!(seen[0].header("authorization"), Some("Bearer xoxp-typed"));
}

#[test]
fn token_never_appears_in_failure_or_span() {
    let secret = "xoxp-secret-9999999999";
    let fake = FakeJira::start(&[("POST /auth.test", r#"{"ok":false,"error":"invalid_auth"}"#)]);
    let client = RestSlack::with(&fake.url, move || Some(secret.to_string()));
    let dir = fresh_dir("prw-slack-span");
    let state = StateDir::new(&dir);
    let (res, lines) = prw_core::spans::Spans::caught(&state, || client.who());
    let err = res.unwrap_err().to_string();
    assert!(!err.contains(secret), "{err}");
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0]["span"], "slack.call");
    assert_eq!(lines[0]["kind"], "auth.test");
    assert_eq!(lines[0]["ok"], false);
    let serialized = serde_json::to_string(&lines[0]).unwrap();
    assert!(!serialized.contains(secret), "{serialized}");
}

#[test]
fn timestamps_order_as_whole_seconds_and_micros() {
    assert!(SlackTs::is_after("1766300000.001000", "1766300000.000900"));
    assert!(!SlackTs::is_after("1766300000.000900", "1766300000.001000"));
    assert!(SlackTs::is_after("1766300000.000000", "999999999.000001"));
    assert!(!SlackTs::is_after("999999999.000001", "1766300000.000000"));
}
