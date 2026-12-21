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
    let family = Read::family_of("https://j.test", None, &mine, found);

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
    let family = Read::family_of("https://j.test", None, &mine, found);

    assert_eq!(parents, ["PRJ-1", "PRJ-2"].map(|key| key.parse().unwrap()));
    assert_eq!(keys(&family), ["PRJ-31", "PRJ-32", "PRJ-31"]);
}

#[test]
fn fetch_builds_golden_rows_and_family_from_owned_tickets() {
    use crate::testing::Testing;
    use prw_core::jira::ticket::{
        LinkSide, Person, Sprint, TicketLink, TicketList, TicketParent, TicketStatus,
    };
    use prw_core::ticketboard::MockTicketBoard;

    let story_doc = json!({
        "type": "doc",
        "version": 1,
        "content": [{"type": "paragraph", "content": [{"type": "text", "text": "Story body"}]}]
    });
    let sub_doc = json!({
        "type": "doc",
        "version": 1,
        "content": [{"type": "paragraph", "content": [{"type": "text", "text": "Sub body"}]}]
    });
    let mut story = Ticket::stub("PRJ-10".parse().unwrap());
    story.summary = "Main story".into();
    story.status = TicketStatus {
        name: "In Progress".into(),
        category: "indeterminate".into(),
    };
    story.issue_type = IssueType {
        name: "Story".into(),
        subtask: false,
    };
    story.priority = "High".into();
    story.points = Some(5.0);
    story.assignee = Some(Person {
        account_id: "me-1".parse().ok(),
        display_name: "Ada".into(),
        active: true,
        ..Person::default()
    });
    story.sprints = Some(vec![Sprint {
        id: Some(7),
        name: "Sprint 7".into(),
        state: "active".into(),
        start_date: Some("2026-12-01".into()),
        end_date: Some("2026-12-14".into()),
        complete_date: None,
    }]);
    story.updated = "2026-12-10T09:00:00.000+0000".into();
    story.description = story_doc.clone();
    story.components = Some(vec!["api".into()]);
    story.links = vec![TicketLink {
        key: "PRJ-2".parse().unwrap(),
        side: LinkSide::Inward,
        relation: "is blocked by".into(),
        status: "Open".into(),
        status_category: "new".into(),
    }];

    let mut sub = Ticket::stub("PRJ-11".parse().unwrap());
    sub.summary = "Child task".into();
    sub.status = TicketStatus {
        name: "To Do".into(),
        category: "new".into(),
    };
    sub.issue_type = IssueType {
        name: "Sub-task".into(),
        subtask: true,
    };
    sub.parent = Some(TicketParent {
        key: "PRJ-10".parse().unwrap(),
        summary: "Main story".into(),
    });
    sub.updated = "2026-12-10T10:00:00.000+0000".into();
    sub.description = sub_doc.clone();

    let mut board = MockTicketBoard::new();
    board
        .expect_site()
        .return_const("https://j.test".to_string());
    board.expect_me().returning(|| {
        Ok(Person {
            account_id: "me-1".parse().ok(),
            display_name: "Ada".into(),
            active: true,
            ..Person::default()
        })
    });
    let story_copy = story.clone();
    board.expect_my_tickets().returning(move |_| {
        Ok(TicketList {
            tickets: vec![story_copy.clone()],
            has_sprints: true,
            has_points: true,
        })
    });
    let sub_copy = sub.clone();
    board
        .expect_subtasks_of()
        .returning(move |_| Ok(vec![sub_copy.clone()]));

    let got = Read::fetch(&board, &Value::Null, 1_762_074_000, &Testing::default()).unwrap();
    let expected_row = json!({
        "key": "PRJ-10",
        "title": "Main story",
        "url": "https://j.test/browse/PRJ-10",
        "status": "In Progress",
        "category": "indeterminate",
        "type": "Story",
        "subtask": false,
        "priority": "High",
        "points": 5.0,
        "parent": null,
        "sprint": {"id": 7, "name": "Sprint 7", "state": "active", "start": "2026-12-01", "end": "2026-12-14"},
        "past": null,
        "assignee": "Ada",
        "updated": "2026-12-10T09:00:00.000+0000",
        "mine": true,
        "blockedBy": [{"key": "PRJ-2", "word": "blocked by", "status": "Open", "url": "https://j.test/browse/PRJ-2"}],
        "descriptionDoc": story_doc,
        "components": ["api"]
    });
    let expected_family = json!({
        "key": "PRJ-11",
        "title": "Child task",
        "url": "https://j.test/browse/PRJ-11",
        "status": "To Do",
        "category": "new",
        "type": "Sub-task",
        "subtask": true,
        "priority": "",
        "points": null,
        "parent": {"key": "PRJ-10", "title": "Main story"},
        "sprint": null,
        "past": null,
        "assignee": "",
        "updated": "2026-12-10T10:00:00.000+0000",
        "mine": false,
        "blockedBy": [],
        "descriptionDoc": sub_doc,
        "components": null
    });
    assert_eq!(got["rows"], json!([expected_row]));
    assert_eq!(got["family"], json!([expected_family]));

    let owned_family = Read::family_of("https://j.test", None, &[expected_row], vec![sub]);
    assert_eq!(owned_family, vec![expected_family]);
}
