use prw_core::jira::ticket::{IssueType, Ticket};
use prw_store::store::Store;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use super::{key_lookups, reset_key_lookups, Read};

#[test]
fn keep_logs_when_database_is_read_only() {
    let dir = std::env::temp_dir().join(format!("prw-ticket-read-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let state_dir = StateDir::new(&dir);
    Store::of(&state_dir).open().unwrap();
    let mut conn = Store::open_read(&state_dir.db()).unwrap();

    let ((), lines) = prw_core::log::captured(|| Read::keep(&mut conn, &json!({"rows": []})));
    let _ = std::fs::remove_dir_all(&dir);

    assert!(
        lines
            .iter()
            .any(|l| l.contains("save failed (ticket read)")),
        "{lines:?}"
    );
}

fn own(key: &str) -> Value {
    json!({"key": key, "category": "new", "subtask": false})
}

fn subtask(key: &str) -> Ticket {
    Ticket {
        issue_type: IssueType {
            name: "Sub-task".into(),
            subtask: true,
        },
        ..Ticket::stub(key.parse().unwrap())
    }
}

fn keys(rows: &[Value]) -> Vec<&str> {
    rows.iter()
        .map(|one| one["key"].as_str().unwrap())
        .collect()
}

#[test]
fn the_family_is_found_by_key_with_lookups_that_grow_by_the_tickets_not_by_their_product() {
    let mine: Vec<Value> = (1..=40).map(|n| own(&format!("PRJ-{n}"))).collect();
    let found: Vec<Ticket> = (101..=150).map(|n| subtask(&format!("PRJ-{n}"))).collect();

    reset_key_lookups();
    let parents = Read::parents_of(&mine);
    let family = Read::family_of("https://j.test", None, &mine, &found);

    assert_eq!(parents.len(), 40);
    assert_eq!(family.len(), 50);
    assert!(key_lookups() <= 50 + 2 * 40, "{}", key_lookups());
}

#[test]
fn a_subtask_that_is_also_yours_stays_out_of_the_family_and_the_rest_keep_their_order() {
    let mine = vec![own("PRJ-1"), own("PRJ-2"), own("PRJ-1")];
    let found = vec![
        subtask("PRJ-31"),
        subtask("PRJ-1"),
        subtask("PRJ-32"),
        subtask("PRJ-31"),
    ];

    let parents = Read::parents_of(&mine);
    let family = Read::family_of("https://j.test", None, &mine, &found);

    assert_eq!(parents, ["PRJ-1", "PRJ-2"].map(|key| key.parse().unwrap()));
    assert_eq!(keys(&family), ["PRJ-31", "PRJ-32", "PRJ-31"]);
}
