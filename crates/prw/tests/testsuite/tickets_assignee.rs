//! My tickets reads the assignee, end to end through the check's Jira read against the fake Jira: the search asks for
//! `assignee`, your issue (the accountId of `/myself`) is yours, another's shows their name, an unassigned one Nobody.
use crate::common;

use common::ticketworld::{check, jira_of, row, ticket, world, T0};
use serde_json::{json, Value};

fn assigned(key: &str, who: Option<(&str, &str)>) -> Value {
    let mut one = ticket(key, "A story");
    one["fields"]["assignee"] = match who {
        Some((id, name)) => json!({"accountId": id, "displayName": name}),
        None => Value::Null,
    };
    one
}

#[test]
fn the_search_asks_for_the_assignee_and_each_row_is_yours_theirs_or_nobodys() {
    let jira = jira_of(&[
        assigned("API-1", Some(("me-id", "Me"))),
        assigned("API-2", Some(("ann-id", "Ann"))),
        assigned("API-3", None),
    ]);
    let w = world(&jira);
    check(&w, T0);

    let searches: Vec<Value> = jira
        .seen()
        .iter()
        .filter(|one| one.path == "/rest/api/3/search/jql")
        .map(|one| serde_json::from_str(&one.body).unwrap())
        .collect();
    assert!(!searches.is_empty());
    for body in &searches {
        assert!(
            body["fields"]
                .as_array()
                .unwrap()
                .contains(&json!("assignee")),
            "the search names assignee: {body}"
        );
    }

    assert_ne!(row(&w, "API-1")["now"]["kind"], "theirs", "yours");
    let ann = row(&w, "API-2");
    assert_eq!(
        (&ann["now"]["kind"], &ann["now"]["text"]),
        (&json!("theirs"), &json!("Ann"))
    );
    assert_eq!(row(&w, "API-3")["now"]["text"], "Nobody");
}
