use super::*;

#[test]
fn no_empty_status_fold() {
    let rows: Vec<Value> = ["API-1", "API-2"]
        .iter()
        .map(|key| {
            json!({"key": key, "status": "Pending", "category": "indeterminate", "mine": true,
                    "sprint": {"id": 42, "name": "Sprint 42", "state": "active"}})
        })
        .collect();
    let units: Vec<Unit> = rows
        .iter()
        .map(|head| Unit {
            head,
            subtasks: vec![],
        })
        .collect();
    let lines: HashMap<String, Value> = rows
        .iter()
        .map(|row| {
            (
                row["key"].as_str().unwrap().to_string(),
                json!({"key": row["key"]}),
            )
        })
        .collect();
    let read = json!({"sprints": true, "rows": rows});
    let shown = groups(&units, &lines, &read, &Folds::none());
    let ids: Vec<&str> = shown.iter().filter_map(|g| g["id"].as_str()).collect();
    assert_eq!(ids, ["active:42", "status:42:pending"]);
    assert_eq!(shown[1]["rows"].as_array().unwrap().len(), 2);
    assert_eq!(shown[1]["open"], true);
}

fn pr(number: &str, merged: bool) -> Pr {
    Pr {
        repo: "trading".into(),
        number: number.into(),
        merged,
        closed: false,
    }
}

#[test]
fn a_merged_pr_has_no_on_my_prs_line() {
    assert_eq!(on_my_prs(&[pr("300", true)]), None);
}

#[test]
fn an_open_pr_has_an_on_my_prs_line() {
    let line = on_my_prs(&[pr("299", true), pr("300", false)]).unwrap();
    assert_eq!(line["text"], "PR #300 · on My PRs");
    assert_eq!(line["href"], "#my-prs/trading/300");
}
