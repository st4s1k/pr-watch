use prw_core::jirarest::MockJiraRest;
use serde_json::{json, Value};

use super::*;

fn searched(text: &str, jql: &'static str, issues: Value) -> String {
    let mut rest = MockJiraRest::new();
    rest.expect_search()
        .withf(move |asked| asked["jql"] == jql && asked["maxResults"] == MOST)
        .times(1)
        .returning(move |_| Ok(json!({"issues": issues})));
    Search { rest: &rest, text }.found().unwrap()
}

#[test]
fn a_search_with_no_match_says_no_ticket_holds_the_words() {
    let said = searched("OPR-068", r#"text ~ "\"OPR-068\"""#, json!([]));
    assert_eq!(said.trim(), r#"no ticket in Jira holds "OPR-068""#);
}

#[test]
fn a_quote_in_the_words_stays_inside_the_one_phrase() {
    searched(
        r#"a" OR key = "X\"#,
        r#"text ~ "\"a\\\" OR key = \\\"X\\\\\"""#,
        json!([]),
    );
}
