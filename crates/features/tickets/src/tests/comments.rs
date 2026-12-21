use prw_core::jira::ticket::{Comment, Person};
use prw_core::jira::Fail;
use prw_core::ticketboard::MockTicketBoard;
use prw_store::store;
use std::sync::Arc;

use super::*;

#[test]
fn a_reply_carries_its_parent_and_a_first_comment_none() {
    let reply = Comments::row(
        "https://j",
        "A-1",
        &Comment::from_rest(&json!({"id": "8", "parentId": "7"})),
    );
    assert_eq!(reply["parent"], "7");
    let numeric = Comments::row(
        "https://j",
        "A-1",
        &Comment::from_rest(&json!({"id": "8", "parentId": 7})),
    );
    assert_eq!(numeric["parent"], "7");
    let first = Comments::row("https://j", "A-1", &Comment::from_rest(&json!({"id": "7"})));
    assert!(first.get("parent").is_none());
}

#[test]
fn listed_validates_key_handles_no_login_and_sorts_story_and_subtask_comments() {
    let mut conn = store::open(std::path::Path::new(":memory:")).unwrap();
    let (code, body) = Comments {
        key: "bad",
        board: None,
    }
    .listed(&conn);
    assert_eq!((code, body["ok"].clone()), (400, json!(false)));

    let (code, body) = Comments {
        key: "PRJ-1",
        board: None,
    }
    .listed(&conn);
    assert_eq!((code, body["ok"].clone()), (200, json!(false)));
    assert!(body["message"].as_str().unwrap().contains("no Jira login"));

    Read::keep(
        &mut conn,
        Arc::new(json!({"rows": [
            {"key": "PRJ-1"},
            {"key": "PRJ-2", "parent": {"key": "PRJ-1"}},
        ]})),
    );
    let mut board = MockTicketBoard::new();
    board
        .expect_site()
        .return_const("https://j.test".to_string());
    board.expect_comments().returning(|key| {
        if key.as_str() == "PRJ-1" {
            Ok(vec![Comment {
                id: "2".into(),
                created: "2026-11-02T10:00:00Z".into(),
                author: Person {
                    display_name: "Ana".into(),
                    ..Person::default()
                },
                body: json!({}),
                ..Comment::default()
            }])
        } else {
            Ok(vec![Comment {
                id: "1".into(),
                created: "2026-11-02T09:00:00Z".into(),
                author: Person {
                    display_name: "Bob".into(),
                    ..Person::default()
                },
                body: json!({}),
                ..Comment::default()
            }])
        }
    });
    let (code, body) = Comments {
        key: "PRJ-1",
        board: Some(&board),
    }
    .listed(&conn);
    assert_eq!((code, body["ok"].clone()), (200, json!(true)));
    assert_eq!(body["rows"][0]["id"], "1");
    assert_eq!(body["rows"][1]["id"], "2");

    let mut failing = MockTicketBoard::new();
    failing
        .expect_site()
        .return_const("https://j.test".to_string());
    failing
        .expect_comments()
        .returning(|_| Err(Fail::Refused("401".into())));
    let (code, body) = Comments {
        key: "PRJ-1",
        board: Some(&failing),
    }
    .listed(&conn);
    assert_eq!((code, body["ok"].clone()), (200, json!(false)));
    assert!(body["message"].as_str().unwrap().contains("401"));
}
