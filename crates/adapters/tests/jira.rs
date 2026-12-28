#![allow(clippy::disallowed_methods)]

use prw_adapters::jira::RestBoard;
use prw_core::jira::{Fail, WorklogEntry, Wrote};
use prw_core::reach::Reach;
use prw_core::ticketboard::{TicketBoard, TicketScope};
use prw_types::fresh_dir;
use prw_types::TicketKey;
use serde_json::{json, Value};
use testkit::FakeJira;

fn tk(raw: &str) -> TicketKey {
    raw.parse().unwrap()
}

const WORKLOGS: &str = "GET /rest/api/3/issue/PRJ-1/worklog";
const LOG: &str = "POST /rest/api/3/issue/PRJ-1/worklog";

fn board(jira: &FakeJira) -> RestBoard {
    RestBoard::with(&jira.url, "me@example.test", "secret")
}

fn body(text: &str) -> Value {
    serde_json::from_str(text).expect("a JSON body")
}

#[test]
fn rest_board_adds_and_edits_comments_once() {
    let jira = FakeJira::start(&[
        ("POST /rest/api/3/issue/PRJ-1/comment", r#"{"id": "77"}"#),
        ("PUT /rest/api/3/issue/PRJ-1/comment/77", r#"{"id": "77"}"#),
    ]);
    let rest = board(&jira);
    let made = rest
        .add_comment(&tk("PRJ-1"), &json!({"type": "doc"}).into(), None)
        .expect("posted");
    assert_eq!(made.id, "77");
    rest.edit_comment(
        &tk("PRJ-1"),
        "77",
        &json!({"type": "doc", "version": 1}).into(),
    )
    .expect("put");
    let writes = jira.writes();
    assert_eq!(writes.len(), 2);
    assert_eq!(
        (writes[0].method.as_str(), body(&writes[0].body)),
        ("POST", json!({"body": {"type": "doc"}}))
    );
    assert_eq!(
        (writes[1].method.as_str(), body(&writes[1].body)),
        ("PUT", json!({"body": {"type": "doc", "version": 1}}))
    );
}

#[test]
fn a_jira_call_writes_one_span() {
    let jira = FakeJira::start(&[("POST /rest/api/3/issue/PRJ-1/comment", r#"{"id": "77"}"#)]);
    let rest = board(&jira);
    let dir = fresh_dir("prw-jira-span");
    let state = prw_types::statedir::StateDir::new(&dir);
    let (_, lines) = prw_core::spans::Spans::caught(&state, || {
        rest.add_comment(&tk("PRJ-1"), &json!({"type": "doc"}).into(), None)
            .expect("posted")
    });
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0]["span"], "jira.call");
    assert_eq!(lines[0]["ok"], true);
}

#[test]
fn rest_board_reads_every_page_of_comments() {
    let fake = FakeJira::start(&[
        (
            "GET /rest/api/3/issue/PRJ-1/comment?startAt=0&maxResults=100&orderBy=-created",
            r#"{"comments":[{"id":"1"}],"total":2}"#,
        ),
        (
            "GET /rest/api/3/issue/PRJ-1/comment?startAt=1&maxResults=100&orderBy=-created",
            r#"{"comments":[{"id":"2"}],"total":2}"#,
        ),
    ]);
    let found = board(&fake).comments(&tk("PRJ-1")).expect("comments");
    let ids: Vec<&str> = found.iter().map(|comment| comment.id.as_str()).collect();
    assert_eq!(ids, ["1", "2"]);
}

#[test]
fn a_small_copy_of_an_attachment_is_asked_at_its_size_with_no_stand_in() {
    let fake = FakeJira::start(&[(
        "GET /rest/api/3/attachment/thumbnail/10001?width=480&height=240&fallbackToDefault=false",
        "the small copy",
    )]);
    let found = board(&fake).attachment_thumb("10001", 480, 240);
    assert_eq!(found.expect("the small copy"), b"the small copy");
}

#[test]
fn rest_board_move_sends_transition_id_once() {
    let fake = FakeJira::start(&[("POST /rest/api/3/issue/PRJ-1/transitions", "")]);
    board(&fake).move_ticket(&tk("PRJ-1"), "31").expect("moved");
    let writes = fake.writes();
    assert_eq!(writes.len(), 1);
    assert_eq!(
        (writes[0].method.as_str(), body(&writes[0].body)),
        ("POST", json!({"transition": {"id": "31"}}))
    );
}

#[test]
fn rest_board_move_refused_with_400_names_needed_fields() {
    let fake = FakeJira::start(&[
        ("POST /rest/api/3/issue/PRJ-1/transitions", "400 {}"),
        (
            "GET /rest/api/3/issue/PRJ-1/transitions?transitionId=21&expand=transitions.fields",
            r#"{"transitions":[{"id":"21","fields":{"timetracking":{"required":true,"name":"Time spent"},"comment":{"required":false,"name":"Comment"}}}]}"#,
        ),
    ]);
    let refused = board(&fake).move_ticket(&tk("PRJ-1"), "21").unwrap_err();
    assert_eq!(refused.to_string(), "HTTP 400; the move needs: Time spent");
}

fn listed(started: &str) -> String {
    let work = WorklogEntry::with_text(5400, 0, "Corrected by hand");
    let comment = work.body()["comment"].clone();
    json!({"worklogs": [{"id": "900", "started": started, "comment": comment}]}).to_string()
}

fn logged(jira: &FakeJira, began: i64) -> Wrote {
    let work = WorklogEntry::with_text(5400, began, "Corrected by hand");
    board(jira).log_work(&tk("PRJ-1"), &work).expect("logged")
}

const NINE: i64 = 1_793_782_800;

#[test]
fn a_worklog_jira_already_has_is_not_posted_again() {
    let there = listed("2026-11-04T10:00:00.000+0100");
    let jira = FakeJira::start(&[
        (WORKLOGS, r#"{"worklogs": []}"#),
        (WORKLOGS, &there),
        (LOG, r#"{"id": "900"}"#),
    ]);
    assert!(matches!(logged(&jira, NINE), Wrote::Posted(id) if id == "900"));
    assert!(matches!(logged(&jira, NINE), Wrote::AlreadyThere(id) if id == "900"));
    let writes = jira.writes();
    assert_eq!(writes.len(), 1, "the repeat posts nothing");
    assert_eq!(
        body(&writes[0].body)["started"],
        "2026-11-04T09:00:00.000+0000"
    );
}

#[test]
fn a_worklog_of_another_start_is_posted() {
    let there = listed("2026-11-04T09:00:00.000+0000");
    let jira = FakeJira::start(&[(WORKLOGS, &there), (LOG, r#"{"id": "901"}"#)]);
    assert!(matches!(logged(&jira, NINE + 7200), Wrote::Posted(id) if id == "901"));
    assert_eq!(jira.writes().len(), 1);
}

#[test]
fn rest_board_batches_100_keys_in_one_search_call() {
    let issues: Vec<Value> = (1..=100)
        .map(|n| {
            json!({
                "key": format!("PRJ-{n}"),
                "fields": {
                    "summary": format!("S{n}"),
                    "description": null,
                    "comment": {"comments": [], "total": 0},
                    "issuetype": {"subtask": false}
                }
            })
        })
        .collect();
    let page = json!({"issues": issues}).to_string();
    let fake = FakeJira::start(&[("POST /rest/api/3/search/jql", &page)]);
    let board = RestBoard::with(&fake.url, "me@example.test", "secret");
    let keys: Vec<TicketKey> = (1..=100).map(|n| tk(&format!("PRJ-{n}"))).collect();
    let batch = board.read_tickets(&keys, TicketScope::Print);
    assert_eq!(batch.len(), 100);
    for (idx, item) in batch.iter().enumerate() {
        let want = tk(&format!("PRJ-{}", idx + 1));
        assert_eq!(item.key, want);
        assert_eq!(
            item.result.as_ref().unwrap().as_ref().unwrap().summary,
            format!("S{}", idx + 1)
        );
    }
    let seen = fake.seen();
    assert_eq!(seen.len(), 1);
    assert_eq!(seen[0].method, "POST");
    assert_eq!(seen[0].path, "/rest/api/3/search/jql");
}

#[test]
fn rest_board_retries_single_keys_on_batch_400() {
    let prj1 = json!({
        "key": "PRJ-1",
        "fields": {
            "summary": "Alive",
            "description": null,
            "comment": {"comments": [], "total": 0},
            "issuetype": {"subtask": false}
        }
    })
    .to_string();
    let fake = FakeJira::start(&[
        (
            "POST /rest/api/3/search/jql",
            "400 {\"errorMessages\":[\"PRJ-2 invalid\"]}",
        ),
        ("GET /rest/api/3/issue/PRJ-1", &prj1),
        (
            "GET /rest/api/3/issue/PRJ-2",
            "404 {\"errorMessages\":[\"Issue does not exist\"]}",
        ),
    ]);
    let board = RestBoard::with(&fake.url, "me@example.test", "secret");
    let keys = vec![tk("PRJ-1"), tk("PRJ-2")];
    let batch = board.read_tickets(&keys, TicketScope::Print);
    assert_eq!(batch.len(), 2);
    assert_eq!(
        batch[0].result.as_ref().unwrap().as_ref().unwrap().summary,
        "Alive"
    );
    assert!(batch[1].result.as_ref().unwrap().is_none());
}

#[test]
fn rest_board_batches_changes_in_one_post_search_call() {
    let found = json!({
        "issues": [{
            "key": "PRJ-1",
            "fields": {
                "updated": "2026-11-04T09:00:00.000+0000",
                "summary": "Changed",
                "status": {"name": "In Progress"}
            }
        }]
    })
    .to_string();
    let fake = FakeJira::start(&[("POST /rest/api/3/search/jql", &found)]);
    let board = RestBoard::with(&fake.url, "me@example.test", "secret");
    let keys = vec![tk("PRJ-1"), tk("PRJ-2")];
    let batch = board.read_tickets(&keys, TicketScope::Changes);
    assert_eq!(batch.len(), 2);
    assert_eq!(
        batch[0].result.as_ref().unwrap().as_ref().unwrap().summary,
        "Changed"
    );
    assert!(batch[1].result.as_ref().unwrap().is_none());
    assert_eq!(fake.seen().len(), 1);
}

#[test]
fn rest_board_changes_retries_single_keys_on_batch_400() {
    let prj1 = json!({
        "key": "PRJ-1",
        "fields": {
            "updated": "2026-11-04T09:00:00.000+0000",
            "summary": "Alive",
            "status": {"name": "In Progress"}
        }
    })
    .to_string();
    let fake = FakeJira::start(&[
        (
            "POST /rest/api/3/search/jql",
            "400 {\"errorMessages\":[\"PRJ-2 invalid\"]}",
        ),
        ("GET /rest/api/3/issue/PRJ-1", &prj1),
        (
            "GET /rest/api/3/issue/PRJ-2",
            "404 {\"errorMessages\":[\"Issue does not exist\"]}",
        ),
    ]);
    let board = RestBoard::with(&fake.url, "me@example.test", "secret");
    let keys = vec![tk("PRJ-1"), tk("PRJ-2")];
    let batch = board.read_tickets(&keys, TicketScope::Changes);
    assert_eq!(batch.len(), 2);
    assert_eq!(
        batch[0].result.as_ref().unwrap().as_ref().unwrap().summary,
        "Alive"
    );
    assert!(batch[1].result.as_ref().unwrap().is_none());
}

#[test]
fn rest_board_batches_keep_duplicate_keys_as_ok() {
    let print_page = json!({
        "issues": [{
            "key": "PRJ-1",
            "fields": {
                "summary": "One",
                "description": null,
                "comment": {"comments": [], "total": 0},
                "issuetype": {"subtask": false}
            }
        }]
    })
    .to_string();
    let changes_page = json!({
        "issues": [{
            "key": "PRJ-1",
            "fields": {
                "updated": "2026-11-04T09:00:00.000+0000",
                "summary": "One",
                "status": {"name": "In Progress"}
            }
        }]
    })
    .to_string();
    let fake = FakeJira::start(&[
        ("POST /rest/api/3/search/jql", &print_page),
        ("POST /rest/api/3/search/jql", &changes_page),
    ]);
    let board = RestBoard::with(&fake.url, "me@example.test", "secret");
    let keys = vec![tk("PRJ-1"), tk("PRJ-1")];
    for scope in [TicketScope::Print, TicketScope::Changes] {
        let batch = board.read_tickets(&keys, scope);
        assert_eq!(batch.len(), 2);
        assert_eq!(
            batch[0].result.as_ref().unwrap().as_ref().unwrap().summary,
            "One"
        );
        assert_eq!(
            batch[1].result.as_ref().unwrap().as_ref().unwrap().summary,
            "One"
        );
    }
}

#[test]
fn rest_board_retries_batch_400_concurrently() {
    use std::io::{Read, Write};
    use std::net::{TcpListener, TcpStream};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Condvar, Mutex};
    use std::thread;
    use std::time::Duration;

    let listener = TcpListener::bind("127.0.0.1:0").expect("free port");
    let addr = listener.local_addr().expect("addr");
    let url = format!("http://{addr}");
    let stop = Arc::new(AtomicBool::new(false));
    let gate = Arc::new((Mutex::new((0usize, 0usize)), Condvar::new()));
    let server = {
        let (stop, gate) = (Arc::clone(&stop), Arc::clone(&gate));
        thread::spawn(move || {
            let mut handlers = Vec::new();
            for stream in listener.incoming().flatten() {
                if stop.load(Ordering::SeqCst) {
                    break;
                }
                let gate = Arc::clone(&gate);
                handlers.push(thread::spawn(move || {
                    let mut stream = stream;
                    let mut data = Vec::new();
                    let mut buf = [0u8; 4096];
                    let head_end = loop {
                        let Ok(read) = stream.read(&mut buf) else {
                            return;
                        };
                        if read == 0 {
                            return;
                        }
                        data.extend_from_slice(&buf[..read]);
                        if let Some(at) = data.windows(4).position(|w| w == b"\r\n\r\n") {
                            break at + 4;
                        }
                    };
                    let head = String::from_utf8_lossy(&data[..head_end]).into_owned();
                    let length: usize = head
                        .lines()
                        .find_map(|line| {
                            let (name, value) = line.split_once(':')?;
                            name.eq_ignore_ascii_case("content-length")
                                .then(|| value.trim().parse().ok())?
                        })
                        .unwrap_or(0);
                    while data.len() < head_end + length {
                        let Ok(read) = stream.read(&mut buf) else {
                            break;
                        };
                        if read == 0 {
                            break;
                        }
                        data.extend_from_slice(&buf[..read]);
                    }
                    let first = head.lines().next().unwrap_or_default();
                    if first.starts_with("POST /rest/api/3/search/jql") {
                        let reply = "HTTP/1.1 400 Bad Request\r\nContent-Type: application/json\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}";
                        let _ = stream.write_all(reply.as_bytes());
                        return;
                    }
                    let key = first
                        .split(' ')
                        .nth(1)
                        .and_then(|path| path.split('?').next())
                        .and_then(|path| path.rsplit('/').next())
                        .unwrap_or("PRJ-1");
                    let (lock, cond) = &*gate;
                    let mut state = lock.lock().unwrap();
                    state.0 += 1;
                    state.1 = state.1.max(state.0);
                    cond.notify_all();
                    let (mut state, _) = cond
                        .wait_timeout_while(state, Duration::from_millis(250), |s| s.1 < 2)
                        .unwrap();
                    state.0 -= 1;
                    drop(state);
                    let body = json!({
                        "key": key,
                        "fields": {
                            "summary": "Alive",
                            "description": null,
                            "comment": {"comments": [], "total": 0},
                            "issuetype": {"subtask": false}
                        }
                    })
                    .to_string();
                    let reply = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                        body.len()
                    );
                    let _ = stream.write_all(reply.as_bytes());
                }));
            }
            for handler in handlers {
                let _ = handler.join();
            }
        })
    };

    let board = RestBoard::with(&url, "me@example.test", "secret");
    let keys = vec![tk("PRJ-1"), tk("PRJ-2")];
    let batch = board.read_tickets(&keys, TicketScope::Print);
    stop.store(true, Ordering::SeqCst);
    let _ = TcpStream::connect(addr);
    let _ = server.join();

    assert_eq!(batch.len(), 2);
    assert_eq!(
        batch[0].result.as_ref().unwrap().as_ref().unwrap().summary,
        "Alive"
    );
    assert_eq!(
        batch[1].result.as_ref().unwrap().as_ref().unwrap().summary,
        "Alive"
    );
    let peak = gate.0.lock().unwrap().1;
    assert!(peak >= 2, "expected concurrent retry, peak={peak}");
}

#[test]
fn rest_board_reuses_http_client_connections_across_calls() {
    use std::io::{Read, Write};
    use std::net::{TcpListener, TcpStream};
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::sync::Arc;
    use std::thread;
    use std::time::Duration;

    let listener = TcpListener::bind("127.0.0.1:0").expect("free port");
    let addr = listener.local_addr().expect("addr");
    let url = format!("http://{addr}");
    let stop = Arc::new(AtomicBool::new(false));
    let connections = Arc::new(AtomicUsize::new(0));
    let requests = Arc::new(AtomicUsize::new(0));
    let server = {
        let (stop, connections, requests) = (
            Arc::clone(&stop),
            Arc::clone(&connections),
            Arc::clone(&requests),
        );
        thread::spawn(move || {
            let mut handlers = Vec::new();
            for stream in listener.incoming().flatten() {
                if stop.load(Ordering::SeqCst) {
                    break;
                }
                connections.fetch_add(1, Ordering::SeqCst);
                let requests = Arc::clone(&requests);
                handlers.push(thread::spawn(move || {
                    let mut stream = stream;
                    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
                    let body = r#"{"accountId":"me","displayName":"Ada"}"#;
                    let mut buf = [0u8; 4096];
                    loop {
                        let mut data = Vec::new();
                        let got_head = loop {
                            let Ok(read) = stream.read(&mut buf) else {
                                break false;
                            };
                            if read == 0 {
                                break false;
                            }
                            data.extend_from_slice(&buf[..read]);
                            if data.windows(4).any(|w| w == b"\r\n\r\n") {
                                break true;
                            }
                        };
                        if !got_head {
                            break;
                        }
                        requests.fetch_add(1, Ordering::SeqCst);
                        let reply = format!(
                            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
                            body.len()
                        );
                        if stream.write_all(reply.as_bytes()).is_err() {
                            break;
                        }
                    }
                }));
            }
            for handler in handlers {
                let _ = handler.join();
            }
        })
    };

    let rest = RestBoard::with(&url, "me@example.test", "secret");
    rest.check_login().expect("login ok");
    assert_eq!(
        rest.me()
            .expect("first")
            .account_id
            .as_ref()
            .map(prw_types::AccountId::as_str),
        Some("me")
    );
    assert_eq!(
        rest.me()
            .expect("second")
            .account_id
            .as_ref()
            .map(prw_types::AccountId::as_str),
        Some("me")
    );
    drop(rest);

    stop.store(true, Ordering::SeqCst);
    let _ = TcpStream::connect(addr);
    let _ = server.join();

    assert_eq!(requests.load(Ordering::SeqCst), 2);
    assert_eq!(connections.load(Ordering::SeqCst), 1);
}

#[test]
fn rest_board_my_tickets_formats_jql_and_errors_without_issues_list() {
    let fake = FakeJira::start(&[
        ("GET /rest/api/3/field", "[]"),
        ("POST /rest/api/3/search/jql", "{}"),
    ]);
    let rest = RestBoard::with(&fake.url, "me@example.test", "secret");
    let err = rest
        .my_tickets(&["In Testing".into(), "Say \"hi\"".into()])
        .unwrap_err();
    assert!(err.to_string().contains("no list of issues"), "{err}");
    let search = fake
        .seen()
        .into_iter()
        .find(|one| one.method == "POST" && one.path == "/rest/api/3/search/jql")
        .expect("search call");
    assert_eq!(
        body(&search.body)["jql"],
        "assignee = currentUser() OR (assignee was currentUser() AND status in (\"In Testing\", \"Say \\\"hi\\\"\")) ORDER BY Rank ASC"
    );
}

#[test]
fn rest_board_search_text_keeps_quotes_and_backslashes_inside_one_phrase() {
    let fake = FakeJira::start(&[("POST /rest/api/3/search/jql", r#"{"issues":[]}"#)]);
    let rest = RestBoard::with(&fake.url, "me@example.test", "secret");
    let found = rest.search_text(r#"a" OR key = "X\"#, 10).unwrap();
    assert!(found.is_empty(), "{found:?}");
    let seen = fake.seen();
    assert_eq!(seen.len(), 1);
    let asked = body(&seen[0].body);
    assert_eq!(asked["jql"], r#"text ~ "\"a\\\" OR key = \\\"X\\\\\"""#);
    assert_eq!(asked["maxResults"], 10);
}

#[test]
fn rest_board_recent_created_looks_back_the_minutes_asked_oldest_first() {
    let fake = FakeJira::start(&[("POST /rest/api/3/search/jql", r#"{"issues":[]}"#)]);
    let rest = RestBoard::with(&fake.url, "me@example.test", "secret");

    rest.recent_created("PRJ", None, 40).unwrap();
    rest.recent_created("PRJ", "PRJ-7".parse().ok(), 40)
        .unwrap();

    let asked: Vec<_> = fake
        .seen()
        .iter()
        .map(|one| body(&one.body)["jql"].clone())
        .collect();
    assert_eq!(
        asked,
        [
            "project = PRJ AND creator = currentUser() AND created >= -40m ORDER BY created ASC",
            "parent = PRJ-7 AND creator = currentUser() AND created >= -40m ORDER BY created ASC",
        ]
    );
}

#[test]
fn rest_board_recent_created_says_when_each_ticket_was_made() {
    let made = "2026-11-01T14:05:02.000+0000";
    let page =
        json!({"issues": [{"key": "PRJ-8", "fields": {"summary": "A task", "created": made}}]});
    let fake = FakeJira::start(&[("POST /rest/api/3/search/jql", &page.to_string())]);
    let rest = RestBoard::with(&fake.url, "me@example.test", "secret");

    let found = rest.recent_created("PRJ", None, 40).unwrap();

    assert_eq!(found[0].created, made);
    assert_eq!(
        body(&fake.seen()[0].body)["fields"],
        json!(["summary", "parent", "created"])
    );
}

#[test]
fn rest_board_batches_sprints_in_hundreds_with_active_and_closed_sprints() {
    let fields_resp = json!([{"id": "customfield_10020", "name": "Sprint"}]).to_string();
    let issues: Vec<serde_json::Value> = (1..=150)
        .map(|n| {
            json!({
                "key": format!("KIT-{n}"),
                "fields": {
                    "customfield_10020": [
                        {
                            "id": 21,
                            "name": "Sprint 21",
                            "state": "closed",
                            "startDate": "2026-10-21T09:00:00.000Z",
                            "endDate": "2026-11-03T09:00:00.000Z",
                            "completeDate": "2026-11-03T17:00:00.000Z"
                        },
                        {
                            "id": 22,
                            "name": "Sprint 22",
                            "state": "active",
                            "startDate": "2026-11-04T09:00:00.000Z",
                            "endDate": "2026-11-17T09:00:00.000Z"
                        }
                    ],
                    "issuetype": {"subtask": true},
                    "parent": {"key": "KIT-10", "fields": {"summary": "Parent story"}}
                }
            })
        })
        .collect();
    let page = json!({"issues": issues}).to_string();
    let fake = FakeJira::start(&[
        ("GET /rest/api/3/field", &fields_resp),
        ("POST /rest/api/3/search/jql", &page),
    ]);
    let board = RestBoard::with(&fake.url, "me@example.test", "secret");
    let keys: Vec<TicketKey> = (1..=150).map(|n| tk(&format!("KIT-{n}"))).collect();

    let batch = board.read_tickets(&keys, TicketScope::Sprints);
    assert_eq!(batch.len(), 150);
    let first = batch[0].result.as_ref().unwrap().as_ref().unwrap();
    let sprints = first.sprints.as_ref().expect("sprints parsed");
    assert_eq!(sprints.len(), 2);
    assert_eq!(sprints[0].state, "closed");
    assert_eq!(sprints[1].state, "active");
    assert_eq!(first.parent.as_ref().unwrap().key, tk("KIT-10"));

    let searches: Vec<_> = fake
        .seen()
        .into_iter()
        .filter(|one| one.method == "POST" && one.path == "/rest/api/3/search/jql")
        .collect();
    assert_eq!(searches.len(), 2);
    let first_body = body(&searches[0].body);
    let second_body = body(&searches[1].body);
    assert!(first_body["jql"]
        .as_str()
        .unwrap()
        .starts_with("key in (KIT-1, KIT-2, "));
    assert!(first_body["jql"].as_str().unwrap().ends_with("KIT-100)"));
    assert!(second_body["jql"]
        .as_str()
        .unwrap()
        .starts_with("key in (KIT-101, KIT-102, "));
    assert!(second_body["jql"].as_str().unwrap().ends_with("KIT-150)"));
    let asked_fields = first_body["fields"].as_array().unwrap();
    assert!(asked_fields.iter().any(|f| f == "customfield_10020"));
}

#[test]
fn rest_board_reads_a_confluence_page_with_its_version_date_and_adf_text() {
    let adf = json!({
        "type": "doc",
        "version": 1,
        "content": [
            {"type": "paragraph", "content": [{"type": "text", "text": "Use v2 events."}]}
        ]
    });
    let page = json!({
        "id": "551122",
        "title": "Event guidelines",
        "version": {"number": 12, "createdAt": "2026-11-03T09:15:00.000Z"},
        "body": {"atlas_doc_format": {"representation": "atlas_doc_format", "value": adf.to_string()}}
    });
    let fake = FakeJira::start(&[(
        "GET /wiki/api/v2/pages/551122?body-format=atlas_doc_format",
        &page.to_string(),
    )]);
    let got = board(&fake).confluence_page("551122").expect("page");
    assert_eq!(got.id, "551122");
    assert_eq!(got.title, "Event guidelines");
    assert_eq!(got.version, 12);
    assert_eq!(got.updated, "2026-11-03");
    assert_eq!(got.text, "Use v2 events.\n");
}

#[test]
fn rest_board_confluence_page_401_returns_refused_and_403_returns_failed() {
    let fake = FakeJira::start(&[(
        "GET /wiki/api/v2/pages/551122?body-format=atlas_doc_format",
        "401 {\"message\":\"denied\"}",
    )]);
    let err = board(&fake).confluence_page("551122").unwrap_err();
    assert!(matches!(err, prw_core::jira::Fail::Refused(_)), "{err:?}");

    let fake = FakeJira::start(&[(
        "GET /wiki/api/v2/pages/551122?body-format=atlas_doc_format",
        "403 {\"message\":\"denied\"}",
    )]);
    let err = board(&fake).confluence_page("551122").unwrap_err();
    assert!(
        matches!(
            err,
            prw_core::jira::Fail::Failed {
                status: Some(403),
                ..
            }
        ),
        "{err:?}"
    );
}

#[test]
fn a_create_whose_answer_is_lost_says_so_after_one_post() {
    let jira = FakeJira::start(&[("POST /rest/api/3/issue", "drop")]);
    let lost = board(&jira)
        .create_ticket(&json!({"summary": "A task"}).into())
        .expect_err("no answer came");
    assert!(
        matches!(
            &lost,
            Fail::Network {
                reach: Reach::Lost,
                ..
            }
        ),
        "{lost:?}"
    );
    assert_eq!(jira.writes().len(), 1);
}

#[test]
fn jira_rejects_non_loopback_http_and_allows_https_and_loopback() {
    for refused in [
        "http://jira.example.com",
        "http://jira.example.com:8080",
        "http://127.0.0.1.evil.com",
        "http://localhost.evil.com",
        "http://192.168.1.5:8080",
        "ftp://jira.example.com",
    ] {
        let board = RestBoard::with(refused, "me@example.test", "secret");
        assert!(
            board.check_login().is_err(),
            "{refused} must be refused by check_login"
        );
        assert!(board.me().is_err(), "{refused} must be refused by me");
        assert!(
            board
                .test_login(refused, "me@example.test", "secret")
                .is_err(),
            "{refused} must be refused by test_login"
        );
    }

    for allowed in [
        "https://jira.example.com",
        "https://jira.example.com:8443",
        "http://127.0.0.1:8080",
        "http://localhost:8080",
        "http://[::1]:8080",
    ] {
        let board = RestBoard::with(allowed, "me@example.test", "secret");
        assert!(
            board.check_login().is_ok(),
            "{allowed} must be allowed by check_login"
        );
    }
}

fn adf_doc(text: &str) -> prw_core::ticketboard::richtext::RichText {
    json!({
        "type": "doc",
        "version": 1,
        "content": [{
            "type": "paragraph",
            "content": [{"type": "text", "text": text}]
        }]
    })
    .into()
}

#[test]
fn jira_writes_refuse_tool_and_ai_mentions_without_sending_requests() {
    let jira = FakeJira::start(&[
        ("POST /rest/api/3/issue/PRJ-1/comment", r#"{"id": "1"}"#),
        ("PUT /rest/api/3/issue/PRJ-1/comment/1", r#"{"id": "1"}"#),
        ("POST /rest/api/3/issue", r#"{"key": "PRJ-2"}"#),
        ("PUT /rest/api/3/issue/PRJ-1", ""),
        (WORKLOGS, r#"{"worklogs": []}"#),
        (LOG, r#"{"id": "9"}"#),
    ]);
    let rest = board(&jira);
    let key = tk("PRJ-1");

    for (text, phrase) in [
        (
            "Approved this scope on PR Watch before planning.",
            "PR Watch",
        ),
        (
            "Synced via ticket-workflow after rebase.",
            "ticket-workflow",
        ),
        ("Reviewed by Claude before handover.", "Claude"),
        ("Generated with Claude Code locally.", "Claude Code"),
        ("Drafted in Antigravity session.", "Antigravity"),
        (
            "Co-Authored-By: Helper <helper@example.test>",
            "Co-Authored-By",
        ),
        ("Checked in pr-watch CLI.", "pr-watch"),
    ] {
        let doc = adf_doc(text);
        for err in [
            rest.add_comment(&key, &doc, None).unwrap_err(),
            rest.edit_comment(&key, "1", &doc).unwrap_err(),
            rest.edit_comment_quietly(&key, "1", &doc).unwrap_err(),
            rest.create_ticket(&json!({"summary": text}).into())
                .unwrap_err(),
            rest.edit_ticket(&key, &json!({"description": doc}).into())
                .unwrap_err(),
            rest.log_work(&key, &WorklogEntry::with_text(600, NINE, text))
                .unwrap_err(),
        ] {
            assert!(err.refuses_the_words(), "{phrase}: {err:?}");
            assert!(
                err.to_string().contains(phrase),
                "expected {phrase} in {err}"
            );
        }
    }

    let split_adf = json!({
        "type": "doc",
        "version": 1,
        "content": [{
            "type": "paragraph",
            "content": [
                {"type": "text", "text": "Approved on PR"},
                {"type": "text", "text": " Watch today."}
            ]
        }]
    })
    .into();
    let split_err = rest.add_comment(&key, &split_adf, None).unwrap_err();
    assert!(split_err.to_string().contains("PR Watch"), "{split_err}");

    assert!(jira.writes().is_empty(), "{:?}", jira.writes());
}

#[test]
fn jira_writes_allow_normal_engineering_text() {
    let jira = FakeJira::start(&[
        ("POST /rest/api/3/issue/PRJ-1/comment", r#"{"id": "1"}"#),
        ("PUT /rest/api/3/issue/PRJ-1/comment/1", r#"{"id": "1"}"#),
        ("POST /rest/api/3/issue", r#"{"key": "PRJ-2"}"#),
        ("PUT /rest/api/3/issue/PRJ-1", ""),
    ]);
    let rest = board(&jira);
    let key = tk("PRJ-1");
    let clean = adf_doc("Fixed retry timeout on order checks. Claudette verified staging.");

    rest.add_comment(&key, &clean, None).expect("add_comment");
    rest.edit_comment(&key, "1", &clean).expect("edit_comment");
    rest.create_ticket(&json!({"summary": "Fix retry timeout", "description": clean}).into())
        .expect("create_ticket");
    rest.edit_ticket(&key, &json!({"description": clean}).into())
        .expect("edit_ticket");

    assert_eq!(jira.writes().len(), 4);
}
