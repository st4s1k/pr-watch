//! A repo whose branches on origin cannot be read is in the Errors panel, with the repo named, until a later check
//! reads it; the branches it had are kept meanwhile.
use crate::common;

use common::ghworld::{answer, open_prs_with};
use common::ticketworld::{check, row, setup, ticket};
use serde_json::{json, Value};

fn refs(names: &[&str]) -> String {
    json!({"data": {"repository": {"refs": {"nodes": names.iter().map(|name| json!({"name": name})).collect::<Vec<_>>(),
        "pageInfo": {"hasNextPage": false, "endCursor": null}}}}})
    .to_string()
}

fn world(w: &common::World, ops: Value) {
    open_prs_with(
        &w.s,
        &[] as &[(u32, Value)],
        vec![
            answer(
                &["api", "graphql"],
                &["name=orders", "refPrefix"],
                refs(&["feature/api-2-void"]),
            ),
            ops,
        ],
    );
}

fn listed(w: &common::World) -> Vec<Value> {
    w.s.prw(&["errors", "--json"]).json()["errors"]
        .as_array()
        .cloned()
        .unwrap_or_default()
}

#[test]
fn a_repo_whose_branches_cannot_be_read_is_in_errors_until_a_check_reads_it() {
    let (w, _jira) = setup(&[ticket("API-2", "Working on orders")]);
    let broken = json!({"args": ["api", "graphql"], "has": ["name=ops", "refPrefix"], "stdout": "",
        "stderr": "HTTP 502", "code": 1});
    world(&w, broken);
    check(&w, "2026-11-02T09:10:00Z");
    let errors = listed(&w);
    let ours: Vec<&Value> = errors
        .iter()
        .filter(|one| {
            one["message"]
                .as_str()
                .is_some_and(|text| text.contains("ops: its branches on origin cannot be read"))
        })
        .collect();
    assert_eq!(ours.len(), 1, "{errors:?}");
    assert!(ours[0]["recovered_at"].is_null(), "{ours:?}");
    assert_eq!(
        row(&w, "API-2")["now"]["text"],
        "Branch feature/api-2-void on origin",
        "orders was read"
    );

    world(
        &w,
        answer(&["api", "graphql"], &["name=ops", "refPrefix"], refs(&[])),
    );
    check(&w, "2026-11-02T09:11:00Z");
    let errors = listed(&w);
    assert!(
        !errors
            .iter()
            .any(|one| one.to_string().contains("ops: its branches")),
        "fixed: gone from the panel: {errors:?}"
    );
}
