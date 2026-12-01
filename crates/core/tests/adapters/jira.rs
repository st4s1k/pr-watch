use prw_core::jira::{Jira, Login, Worklog, Wrote};
use prw_core::jirarest::JiraRest;
use serde_json::{json, Value};
use testkit::FakeJira;

const WORKLOGS: &str = "GET /rest/api/3/issue/PRJ-1/worklog";
const LOG: &str = "POST /rest/api/3/issue/PRJ-1/worklog";

fn client(jira: &FakeJira) -> Jira {
    let login = Login {
        email: "me@example.test".into(),
        token: "secret".into(),
    };
    Jira::with(&jira.url, login).expect("a client")
}

fn body(text: &str) -> Value {
    serde_json::from_str(text).expect("a JSON body")
}

#[test]
fn a_post_and_a_put_each_send_their_body_once() {
    let jira = FakeJira::start(&[
        ("POST /rest/api/3/issue/PRJ-1/comment", r#"{"id": "77"}"#),
        ("PUT /rest/api/3/issue/PRJ-1/comment/77", ""),
    ]);
    let rest: &dyn JiraRest = &client(&jira);
    let made = rest
        .post("/rest/api/3/issue/PRJ-1/comment", &json!({"body": 1}))
        .expect("posted");
    assert_eq!(made["id"], "77");
    rest.put("/rest/api/3/issue/PRJ-1/comment/77", &json!({"body": 2}))
        .expect("put");
    let writes = jira.writes();
    assert_eq!(writes.len(), 2);
    assert_eq!(
        (writes[0].method.as_str(), body(&writes[0].body)),
        ("POST", json!({"body": 1}))
    );
    assert_eq!(
        (writes[1].method.as_str(), body(&writes[1].body)),
        ("PUT", json!({"body": 2}))
    );
}

fn listed(started: &str) -> String {
    let work = Worklog {
        seconds: 5400,
        began: 0,
        comment: "Corrected by hand",
    };
    let comment = work.body()["comment"].clone();
    json!({"worklogs": [{"id": "900", "started": started, "comment": comment}]}).to_string()
}

fn logged(jira: &FakeJira, began: i64) -> Wrote {
    let work = Worklog {
        seconds: 5400,
        began,
        comment: "Corrected by hand",
    };
    let rest: &dyn JiraRest = &client(jira);
    rest.log_work("PRJ-1", &work).expect("logged")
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
