use prw_core::jira::Fail;
use prw_core::jirarest::MockJiraRest;
use prw_core::store;

use super::*;

#[test]
fn a_reply_carries_its_parent_and_a_first_comment_none() {
    let reply = Comments::row("https://j", "A-1", &json!({"id": "8", "parentId": "7"}));
    assert_eq!(reply["parent"], "7");
    let numeric = Comments::row("https://j", "A-1", &json!({"id": "8", "parentId": 7}));
    assert_eq!(numeric["parent"], "7");
    let first = Comments::row("https://j", "A-1", &json!({"id": "7"}));
    assert!(first.get("parent").is_none());
}

#[test]
fn listed_validates_key_handles_no_login_and_sorts_story_and_subtask_comments() {
    let mut conn = store::open(std::path::Path::new(":memory:")).unwrap();
    let (code, body) = Comments {
        key: "bad",
        jira: None,
    }
    .listed(&conn);
    assert_eq!((code, body["ok"].clone()), (400, json!(false)));

    let (code, body) = Comments {
        key: "PRJ-1",
        jira: None,
    }
    .listed(&conn);
    assert_eq!((code, body["ok"].clone()), (200, json!(false)));
    assert!(body["message"].as_str().unwrap().contains("no Jira login"));

    Read::keep(
        &mut conn,
        &json!({"rows": [
            {"key": "PRJ-1"},
            {"key": "PRJ-2", "parent": {"key": "PRJ-1"}},
        ]}),
    );
    let mut jira = MockJiraRest::new();
    jira.expect_site()
        .return_const("https://j.test".to_string());
    jira.expect_get().returning(|path| {
        if path.contains("PRJ-1") {
            Ok(json!({"total": 1, "comments": [{"id": "2", "created": "2026-11-02T10:00:00Z", "author": {"displayName": "Ana"}, "body": {}}]}))
        } else {
            Ok(json!({"total": 1, "comments": [{"id": "1", "created": "2026-11-02T09:00:00Z", "author": {"displayName": "Bob"}, "body": {}}]}))
        }
    });
    let (code, body) = Comments {
        key: "PRJ-1",
        jira: Some(&jira),
    }
    .listed(&conn);
    assert_eq!((code, body["ok"].clone()), (200, json!(true)));
    assert_eq!(body["rows"][0]["id"], "1");
    assert_eq!(body["rows"][1]["id"], "2");

    let mut failing = MockJiraRest::new();
    failing
        .expect_get()
        .returning(|_| Err(Fail::Refused("401".into())));
    let (code, body) = Comments {
        key: "PRJ-1",
        jira: Some(&failing),
    }
    .listed(&conn);
    assert_eq!((code, body["ok"].clone()), (200, json!(false)));
    assert!(body["message"].as_str().unwrap().contains("401"));
}
