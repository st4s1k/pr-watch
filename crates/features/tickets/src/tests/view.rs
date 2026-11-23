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
    assert_eq!(waiting(&shown), 0);
}

fn ticket(key: &str, sprint: Value) -> Value {
    json!({"key": key, "status": "Pending", "category": "new", "mine": true, "sprint": sprint})
}

fn active(key: &str) -> Value {
    ticket(
        key,
        json!({"id": 42, "name": "Sprint 42", "state": "active"}),
    )
}

fn future(key: &str) -> Value {
    ticket(
        key,
        json!({"id": 43, "name": "Sprint 43", "state": "future"}),
    )
}

/// The groups of `rows` read with sprints (or without), where the tickets named in `waits` have an owner line of tone
/// "you".
fn shown_with(rows: &[Value], waits: &[&str], sprints: bool) -> Vec<Value> {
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
            let key = row["key"].as_str().unwrap();
            let tone = if waits.contains(&key) { "you" } else { "run" };
            (
                key.to_string(),
                json!({"key": key, "now": {"tone": tone, "label": "You:", "text": "decide"}}),
            )
        })
        .collect();
    let read = json!({"sprints": sprints, "rows": rows});
    groups(&units, &lines, &read, &Folds::none())
}

fn ids(shown: &[Value]) -> Vec<&str> {
    shown.iter().filter_map(|g| g["id"].as_str()).collect()
}

fn keys_of(group: &Value) -> Vec<&str> {
    group["rows"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|row| row["key"].as_str())
        .collect()
}

#[test]
fn a_row_that_waits_for_you_leaves_its_sprint_for_the_band() {
    let rows = [active("API-1"), active("API-2")];
    let shown = shown_with(&rows, &["API-1"], true);
    assert_eq!(ids(&shown), ["waiting", "active:42", "status:42:pending"]);
    assert_eq!(keys_of(&shown[0]), ["API-1"]);
    assert_eq!(shown[0]["note"], "1");
    assert_eq!(shown[0]["title"], "Waiting for you");
    assert_eq!(shown[0]["fold"], false);
    assert_eq!(shown[1]["note"], "1");
    assert_eq!(keys_of(&shown[2]), ["API-2"]);
    assert_eq!(waiting(&shown), 1);
}

#[test]
fn the_band_keeps_sprint_order() {
    let rows = [future("API-3"), active("API-1"), active("API-2")];
    let shown = shown_with(&rows, &["API-3", "API-1"], true);
    assert_eq!(keys_of(&shown[0]), ["API-1", "API-3"]);
    assert_eq!(waiting(&shown), 2);
}

#[test]
fn a_sprint_whose_rows_all_wait_is_not_drawn() {
    let rows = [active("API-1")];
    let shown = shown_with(&rows, &["API-1"], true);
    assert_eq!(ids(&shown), ["waiting"]);
}

#[test]
fn a_project_without_sprints_has_the_band_first() {
    let rows = [ticket("API-1", Value::Null), ticket("API-2", Value::Null)];
    let shown = shown_with(&rows, &["API-2"], false);
    assert_eq!(ids(&shown), ["waiting", "open"]);
    assert_eq!(keys_of(&shown[0]), ["API-2"]);
    assert_eq!(keys_of(&shown[1]), ["API-1"]);
}

#[test]
fn nothing_waiting_gives_no_band() {
    let rows = [active("API-1")];
    let shown = shown_with(&rows, &[], true);
    assert_eq!(ids(&shown), ["active:42", "status:42:pending"]);
    assert_eq!(waiting(&shown), 0);
}

/// The groups of `rows` where `now` is null, as `line` leaves it for a started ticket with no PR, and the card of each key
/// in `cards` says its tone.
fn shown_with_cards(rows: &[Value], cards: &[(&str, &str)]) -> Vec<Value> {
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
            let key = row["key"].as_str().unwrap();
            let card = cards.iter().find(|(card_key, _)| *card_key == key).map_or(
                Value::Null,
                |(_, tone)| json!({"say": "its plan is ready.", "owner": "You:", "tone": tone}),
            );
            (
                key.to_string(),
                json!({"key": key, "now": Value::Null, "card": card}),
            )
        })
        .collect();
    let read = json!({"sprints": true, "rows": rows});
    groups(&units, &lines, &read, &Folds::none())
}

#[test]
fn a_started_ticket_whose_card_says_you_goes_to_the_band() {
    let rows = [active("API-1"), active("API-2"), active("API-3")];
    let shown = shown_with_cards(&rows, &[("API-2", "you"), ("API-3", "run")]);
    assert_eq!(ids(&shown), ["waiting", "active:42", "status:42:pending"]);
    assert_eq!(keys_of(&shown[0]), ["API-2"]);
    assert_eq!(waiting(&shown), 1);
    assert_eq!(shown[1]["note"], "2");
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
