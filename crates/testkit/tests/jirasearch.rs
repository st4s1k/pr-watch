use std::ptr;

use serde_json::{json, Value};
use testkit::JiraSearch;

const STORY_ONE: &str =
    r#"{"fields":{"assignee":{"accountId":"me-id"},"summary":"first story"},"key":"S-1"}"#;
const TASK_ONE: &str = r#"{"fields":{"assignee":{"accountId":"me-id"},"parent":{"key":"S-1"},"summary":"first task"},"key":"T-1"}"#;
const OTHERS: &str =
    r#"{"fields":{"assignee":{"accountId":"other-id"},"summary":"not mine"},"key":"O-1"}"#;
const TASK_TWO: &str = r#"{"fields":{"assignee":{"accountId":"me-id"},"parent":{"key":"S-1"},"summary":"second task"},"key":"T-2"}"#;
const STORY_TWO: &str =
    r#"{"fields":{"assignee":{"accountId":"me-id"},"summary":"second story"},"key":"S-2"}"#;
const TASK_THREE: &str = r#"{"fields":{"assignee":{"accountId":"me-id"},"parent":{"key":"S-2"},"summary":"third task"},"key":"T-3"}"#;
const TASK_FOUR: &str = r#"{"fields":{"assignee":{"accountId":"me-id"},"parent":{"key":"S-2"},"summary":"fourth task"},"key":"T-4"}"#;

const MINE: &str = "assignee = currentUser() ORDER BY updated DESC";
const BY_KEY: &str = "key in (O-1, S-2, X-9)";
const BY_PARENT: &str = "parent in (S-2,S-1)";

fn issues() -> Vec<Value> {
    [
        STORY_ONE, TASK_ONE, OTHERS, TASK_TWO, STORY_TWO, TASK_THREE, TASK_FOUR,
    ]
    .iter()
    .map(|text| serde_json::from_str(text).unwrap_or_else(|why| panic!("{text}: {why}")))
    .collect()
}

fn search() -> JiraSearch {
    JiraSearch::of("POST /rest/api/3/search/jql", issues(), "me-id", 3)
}

fn asked(search: &JiraSearch, body: &Value) -> String {
    search.answer(&body.to_string())
}

#[test]
fn the_search_answer_is_the_same_text() {
    let search = search();
    assert_eq!(
        asked(&search, &json!({"jql": MINE, "maxResults": 2})),
        format!(r#"{{"isLast":false,"issues":[{STORY_ONE},{TASK_ONE}],"nextPageToken":"2"}}"#)
    );
    assert_eq!(
        asked(
            &search,
            &json!({"jql": MINE, "maxResults": 2, "nextPageToken": "2"})
        ),
        format!(r#"{{"isLast":false,"issues":[{TASK_TWO},{STORY_TWO}],"nextPageToken":"4"}}"#)
    );
    assert_eq!(
        asked(
            &search,
            &json!({"jql": MINE, "maxResults": 2, "nextPageToken": "4"})
        ),
        format!(r#"{{"isLast":true,"issues":[{TASK_THREE},{TASK_FOUR}]}}"#)
    );
    assert_eq!(
        asked(&search, &json!({"jql": BY_KEY})),
        format!(r#"{{"isLast":true,"issues":[{OTHERS},{STORY_TWO}]}}"#)
    );
    assert_eq!(
        asked(&search, &json!({"jql": "key in (X-9)"})),
        r#"{"isLast":true,"issues":[]}"#
    );
    let heavy = json!({"jql": BY_PARENT, "maxResults": 10, "fields": ["summary", "description"]});
    assert_eq!(
        asked(&search, &heavy),
        concat!(
            r#"{"isLast":false,"issues":["#,
            r#"{"fields":{"summary":"first task"},"key":"T-1"},"#,
            r#"{"fields":{"summary":"second task"},"key":"T-2"},"#,
            r#"{"fields":{"summary":"third task"},"key":"T-3"}"#,
            r#"],"nextPageToken":"3"}"#
        )
    );
    let mut next = heavy;
    next["nextPageToken"] = json!("3");
    assert_eq!(
        asked(&search, &next),
        r#"{"isLast":true,"issues":[{"fields":{"summary":"fourth task"},"key":"T-4"}]}"#
    );
}

#[test]
fn a_search_copies_no_issue() {
    let issues = issues();
    let held = issues.as_ptr_range();
    let search = JiraSearch::of("POST /rest/api/3/search/jql", issues, "me-id", 3);
    for (jql, count) in [(MINE, 6), (BY_KEY, 2), (BY_PARENT, 4)] {
        let found: Vec<&Value> = search.matching(jql);
        assert_eq!(found.len(), count, "{jql}");
        assert!(
            found.iter().all(|one| held.contains(&ptr::from_ref(*one))),
            "{jql}"
        );
    }
}

const FULL_ONE: &str = r#"{"fields":{"comment":{"comments":[],"total":0},"description":"the first long text","status":{"name":"Open"},"summary":"first full"},"id":"101","key":"F-1"}"#;
const FULL_TWO: &str = r#"{"fields":{"comment":{"comments":[],"total":0},"description":"the second long text","status":{"name":"Open"},"summary":"second full"},"id":"102","key":"F-2"}"#;
const FULL_THREE: &str = r#"{"fields":{"comment":{"comments":[],"total":0},"description":"the third long text","status":{"name":"Done"},"summary":"third full"},"id":"103","key":"F-3"}"#;
const FULL_FOUR: &str = r#"{"fields":{"comment":{"comments":[],"total":0},"description":"the fourth long text","status":{"name":"Done"},"summary":"fourth full"},"id":"104","key":"F-4"}"#;
const ALL_FULL: &str = "key in (F-1, F-2, F-3, F-4)";

fn full_search() -> JiraSearch {
    let issues = [FULL_ONE, FULL_TWO, FULL_THREE, FULL_FOUR]
        .iter()
        .map(|text| serde_json::from_str(text).unwrap_or_else(|why| panic!("{text}: {why}")))
        .collect();
    JiraSearch::of("POST /rest/api/3/search/jql", issues, "me-id", 3)
}

fn answered(body: &Value) -> Value {
    let text = asked(&full_search(), body);
    serde_json::from_str(&text).unwrap_or_else(|why| panic!("{text}: {why}"))
}

#[test]
fn a_search_for_some_fields_answers_only_those_fields() {
    let page = answered(&json!({"jql": "key in (F-1)", "fields": ["summary", "status"]}));

    assert_eq!(
        page["issues"],
        json!([{
            "id": "101",
            "key": "F-1",
            "fields": {"summary": "first full", "status": {"name": "Open"}}
        }])
    );
}

#[test]
fn a_search_for_descriptions_answers_only_them_on_the_heavy_page() {
    let page = answered(&json!({"jql": ALL_FULL, "maxResults": 10, "fields": ["description"]}));

    assert_eq!(
        page,
        json!({
            "isLast": false,
            "nextPageToken": "3",
            "issues": [
                {"id": "101", "key": "F-1", "fields": {"description": "the first long text"}},
                {"id": "102", "key": "F-2", "fields": {"description": "the second long text"}},
                {"id": "103", "key": "F-3", "fields": {"description": "the third long text"}}
            ]
        })
    );
}

#[test]
fn a_search_for_no_fields_or_all_of_them_answers_every_field() {
    let search = full_search();
    let whole =
        format!(r#"{{"isLast":true,"issues":[{FULL_ONE},{FULL_TWO},{FULL_THREE},{FULL_FOUR}]}}"#);

    assert_eq!(asked(&search, &json!({"jql": ALL_FULL})), whole);
    assert_eq!(
        asked(&search, &json!({"jql": ALL_FULL, "fields": ["*all"]})),
        whole
    );
}

#[test]
fn a_field_the_issue_does_not_hold_is_left_out() {
    let page = answered(&json!({"jql": "key in (F-2)", "fields": ["summary", "customfield_1"]}));

    assert_eq!(
        page["issues"],
        json!([{"id": "102", "key": "F-2", "fields": {"summary": "second full"}}])
    );
}
