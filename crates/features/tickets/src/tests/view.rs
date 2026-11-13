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
