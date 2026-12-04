use std::fs;
use std::sync::atomic::{AtomicU32, Ordering};

use prw_core::jirarest::MockJiraRest;
use prw_core::statedir::StateDir;
use prw_core::store::{self, Connection};
use serde_json::json;

use super::Left;

static RUN: AtomicU32 = AtomicU32::new(0);

fn world(name: &str) -> (StateDir, Connection) {
    let dir = std::env::temp_dir().join(format!(
        "prw-left-{}-{}-{name}",
        std::process::id(),
        RUN.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let state_dir = StateDir::new(dir);
    let conn = store::open(&state_dir.db()).unwrap();
    (state_dir, conn)
}

#[test]
fn no_jira_or_yours_in_active_sprint_gives_no_stop() {
    let (state_dir, mut conn) = world("ok");
    Left::keep_sprint(
        &mut conn,
        &json!({"key": "PRJ-1", "sprint": {"name": "Sprint 5", "state": "active"}}),
    );
    assert_eq!(
        Left {
            state_dir: &state_dir,
            jira: None
        }
        .stop(&conn, "PRJ-1"),
        None
    );

    let mut jira = MockJiraRest::new();
    jira.expect_get().returning(|path| {
        Ok(match path {
            "/rest/api/3/myself" => json!({"accountId": "me"}),
            "/rest/api/3/field" => json!([{"id": "customfield_1", "name": "Sprint"}]),
            _ => json!({"fields": {
                "assignee": {"accountId": "me"},
                "status": {"name": "In Progress", "statusCategory": {"key": "indeterminate"}},
                "customfield_1": [{"name": "Sprint 5", "state": "active"}],
            }}),
        })
    });
    assert_eq!(
        Left {
            state_dir: &state_dir,
            jira: Some(&jira)
        }
        .stop(&conn, "PRJ-1"),
        None
    );
    let _ = fs::remove_dir_all(&state_dir);
}

#[test]
fn reassigned_done_or_out_of_sprint_stops_with_why() {
    let (state_dir, mut conn) = world("stops");
    Left::keep_sprint(
        &mut conn,
        &json!({"key": "PRJ-1", "sprint": {"name": "Sprint 5", "state": "active"}}),
    );

    let mut reassigned = MockJiraRest::new();
    reassigned.expect_get().returning(|path| {
        Ok(match path {
            "/rest/api/3/myself" => json!({"accountId": "me"}),
            "/rest/api/3/field" => json!([]),
            _ => json!({"fields": {
                "assignee": {"accountId": "other"},
                "status": {"name": "In Progress", "statusCategory": {"key": "indeterminate"}},
            }}),
        })
    });
    let line = Left {
        state_dir: &state_dir,
        jira: Some(&reassigned),
    }
    .stop(&conn, "PRJ-1")
    .unwrap();
    assert!(line.contains("not yours in Jira any more"), "{line}");

    let mut done = MockJiraRest::new();
    done.expect_get().returning(|path| {
        Ok(match path {
            "/rest/api/3/myself" => json!({"accountId": "me"}),
            "/rest/api/3/field" => json!([]),
            _ => json!({"fields": {
                "assignee": {"accountId": "me"},
                "status": {"name": "Closed", "statusCategory": {"key": "done"}},
            }}),
        })
    });
    let line = Left {
        state_dir: &state_dir,
        jira: Some(&done),
    }
    .stop(&conn, "PRJ-1")
    .unwrap();
    assert!(line.contains("Done in Jira"), "{line}");

    let mut out = MockJiraRest::new();
    out.expect_get().returning(|path| {
        Ok(match path {
            "/rest/api/3/myself" => json!({"accountId": "me"}),
            "/rest/api/3/field" => json!([{"id": "customfield_1", "name": "Sprint"}]),
            _ => json!({"fields": {
                "assignee": {"accountId": "me"},
                "status": {"name": "In Progress", "statusCategory": {"key": "indeterminate"}},
                "customfield_1": [{"name": "Sprint 6", "state": "future"}],
            }}),
        })
    });
    let line = Left {
        state_dir: &state_dir,
        jira: Some(&out),
    }
    .stop(&conn, "PRJ-1")
    .unwrap();
    assert!(line.contains("out of Sprint 5 in Jira"), "{line}");
    let _ = fs::remove_dir_all(&state_dir);
}
