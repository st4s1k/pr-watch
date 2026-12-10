use serde_json::json;

use super::PrList;

fn list() -> PrList<'static> {
    PrList {
        states: "OPEN, CLOSED, MERGED",
        head: Some("feature/x"),
        first: 10,
    }
}

#[test]
fn the_query_asks_the_states_the_head_and_the_count() {
    let query = list().query();
    assert!(query.contains("states: [OPEN, CLOSED, MERGED]"));
    assert!(query.contains("headRefName: $head"));
    assert!(query.contains("first: 10"));
    assert_eq!(list().variables()["head"], "feature/x");
}

#[test]
fn a_list_with_no_head_sends_a_null_head() {
    let all = PrList {
        head: None,
        ..list()
    };
    assert!(all.variables()["head"].is_null());
}

#[test]
fn the_nodes_are_the_pull_requests_and_a_search_has_its_own_nodes() {
    let listed = json!({"data": {"repository": {"pullRequests": {"nodes": [{"number": 5}]}}}});
    let found = json!({"data": {"search": {"nodes": [{"number": 6}, {"number": 7}]}}});
    assert_eq!(PrList::nodes(&listed.to_string()).unwrap().len(), 1);
    assert_eq!(PrList::found(&found.to_string()).unwrap().len(), 2);
    assert_eq!(
        PrList::nodes("{}").unwrap(),
        Vec::<serde_json::Value>::new()
    );
    assert!(PrList::nodes("not json").is_err());
}
