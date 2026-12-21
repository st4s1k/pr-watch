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
        format!(
            r#"{{"isLast":false,"issues":[{TASK_ONE},{TASK_TWO},{TASK_THREE}],"nextPageToken":"3"}}"#
        )
    );
    let mut next = heavy;
    next["nextPageToken"] = json!("3");
    assert_eq!(
        asked(&search, &next),
        format!(r#"{{"isLast":true,"issues":[{TASK_FOUR}]}}"#)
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
