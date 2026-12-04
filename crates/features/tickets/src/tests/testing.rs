use std::fs;
use std::sync::{Arc, Mutex};

use prw_core::jirarest::MockJiraRest;
use prw_core::store;

use super::*;
use crate::read::Read;

#[test]
fn a_status_is_testing_by_its_words_or_by_settings() {
    let extra = vec!["Verify".to_string()];
    for yes in ["In Testing", "Ready for QA", "QA", "verify", " Verify "] {
        assert!(Testing(extra.clone()).named(yes), "{yes}");
    }
    for no in ["", "In Progress", "Aqaba", "Done"] {
        assert!(!Testing(extra.clone()).named(no), "{no}");
    }
}

#[test]
fn the_search_adds_the_testing_statuses_quoted() {
    assert_eq!(
        Testing(vec![]).jql(),
        "assignee = currentUser() ORDER BY Rank ASC"
    );
    assert_eq!(
            Testing(vec!["In Testing".into(), "Say \"hi\"".into()]).jql(),
            "assignee = currentUser() OR (assignee was currentUser() AND status in (\"In Testing\", \"Say \\\"hi\\\"\")) ORDER BY Rank ASC"
        );
}

#[test]
fn a_ticket_in_a_testing_status_stays_yours_with_a_tester_and_the_search_asks_for_it() {
    let dir = std::env::temp_dir().join(format!("prw-testing-read-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let state_dir = StateDir::new(&dir);
    fs::write(
        state_dir.config(),
        json!({"tickets": {"testing_statuses": "Verify, Nowhere"}}).to_string(),
    )
    .unwrap();
    let mut conn = store::open(std::path::Path::new(":memory:")).unwrap();

    let queries = Arc::new(Mutex::new(Vec::<String>::new()));
    let q_ref = Arc::clone(&queries);
    let mut jira = MockJiraRest::new();
    jira.expect_site()
        .return_const("https://j.test".to_string());
    jira.expect_get().returning(|path| {
        Ok(match path {
            "/rest/api/3/status" => json!([
                {"name": "To Do"},
                {"name": "In Testing"},
                {"name": "Verify"},
                {"name": "Ready for QA"},
                {"name": "Closed"},
            ]),
            "/rest/api/3/myself" => json!({"accountId": "me-id", "displayName": "Me"}),
            "/rest/api/3/field" => json!([]),
            _ => Value::Null,
        })
    });
    jira.expect_search().returning(move |body| {
        let jql = body["jql"].as_str().unwrap_or("").to_string();
        q_ref.lock().unwrap().push(jql.clone());
        if jql.starts_with("parent in") {
            return Ok(json!({"issues": [], "isLast": true}));
        }
        Ok(json!({"issues": [
            {"key": "PRJ-1", "fields": {
                "summary": "One",
                "status": {"name": "Verify", "statusCategory": {"key": "indeterminate"}},
                "issuetype": {"name": "Story", "subtask": false},
                "assignee": {"accountId": "tess-id", "displayName": "Tess"},
            }},
            {"key": "PRJ-2", "fields": {
                "summary": "Two",
                "status": {"name": "In Review", "statusCategory": {"key": "indeterminate"}},
                "issuetype": {"name": "Story", "subtask": false},
                "assignee": {"accountId": "tess-id", "displayName": "Tess"},
            }},
        ], "isLast": true}))
    });

    let testing = Testing::read(&state_dir, &mut conn, &jira);
    let data = Read::fetch(&jira, &Value::Null, 1_762_074_000, &testing).unwrap();
    let asked = queries.lock().unwrap().join("\n");
    assert!(
        asked.contains("assignee = currentUser() OR (assignee was currentUser() AND status in (\"In Testing\", \"Verify\", \"Ready for QA\")) ORDER BY Rank ASC"),
        "{asked}"
    );
    let rows = data["rows"].as_array().unwrap();
    assert_eq!(rows[0]["mine"], json!(true));
    assert_eq!(rows[1]["mine"], json!(false));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn without_a_testing_status_the_search_is_plain() {
    let dir = std::env::temp_dir().join(format!("prw-testing-plain-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let state_dir = StateDir::new(&dir);
    let mut conn = store::open(std::path::Path::new(":memory:")).unwrap();

    let mut jira = MockJiraRest::new();
    jira.expect_site()
        .return_const("https://j.test".to_string());
    jira.expect_get().returning(|path| {
        Ok(match path {
            "/rest/api/3/status" => json!([{"name": "To Do"}, {"name": "Closed"}]),
            "/rest/api/3/myself" => json!({"accountId": "me-id", "displayName": "Me"}),
            "/rest/api/3/field" => json!([]),
            _ => Value::Null,
        })
    });
    let queries = Arc::new(Mutex::new(Vec::<String>::new()));
    let q_ref = Arc::clone(&queries);
    jira.expect_search().returning(move |body| {
        q_ref
            .lock()
            .unwrap()
            .push(body["jql"].as_str().unwrap_or("").to_string());
        Ok(json!({"issues": [], "isLast": true}))
    });

    let testing = Testing::read(&state_dir, &mut conn, &jira);
    Read::fetch(&jira, &Value::Null, 1_762_074_000, &testing).unwrap();
    assert_eq!(
        queries.lock().unwrap()[0],
        "assignee = currentUser() ORDER BY Rank ASC"
    );
    let _ = fs::remove_dir_all(&dir);
}
