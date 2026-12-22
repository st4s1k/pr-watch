use prw_core::jira::ticket::{IssueType, Ticket};
use prw_store::store::Store;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};
use std::sync::Arc;

use super::{key_lookups, reset_key_lookups, Read};
use prw_types::fresh_dir;

#[test]
fn keep_logs_when_database_is_read_only() {
    let dir = fresh_dir("prw-ticket-read");
    let state_dir = StateDir::new(&dir);
    Store::open_app(&state_dir).unwrap();
    let mut conn = Store::open_read(&state_dir.db()).unwrap();

    let ((), lines) =
        prw_core::log::captured(|| Read::keep(&mut conn, Arc::new(json!({"rows": []}))));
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
        link_type: "Blocks".into(),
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

    let mut board = crate::check::tests::mock_board();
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
        })
    });
    let sub_copy = sub.clone();
    board
        .expect_subtasks_of()
        .returning(move |_| Ok(vec![sub_copy.clone()]));

    let got = Read::fetch(
        &board,
        std::sync::Arc::new(Value::Null),
        1_762_074_000,
        &Testing::default(),
    )
    .unwrap();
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

#[test]
fn descriptions_are_reused_when_updated_matches_and_fetched_only_for_changed_or_new_tickets() {
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex};

    use crate::testing::Testing;
    use prw_core::jira::ticket::{Person, TicketList, TicketParent, TicketStatus};
    use prw_types::TicketKey;

    let doc = |text: &str| {
        json!({
            "type": "doc",
            "version": 1,
            "content": [{"type": "paragraph", "content": [{"type": "text", "text": text}]}]
        })
    };
    let story = |key: &str, updated: &str| {
        let mut one = Ticket::stub(key.parse().unwrap());
        one.summary = format!("Story {key}");
        one.status = TicketStatus {
            name: "In Progress".into(),
            category: "indeterminate".into(),
        };
        one.issue_type = IssueType {
            name: "Story".into(),
            subtask: false,
        };
        one.updated = updated.into();
        one
    };
    let sub = |key: &str, parent: &str, updated: &str| {
        let mut one = Ticket::stub(key.parse().unwrap());
        one.summary = format!("Sub {key}");
        one.status = TicketStatus {
            name: "To Do".into(),
            category: "new".into(),
        };
        one.issue_type = IssueType {
            name: "Sub-task".into(),
            subtask: true,
        };
        one.parent = Some(TicketParent {
            key: parent.parse().unwrap(),
            summary: format!("Story {parent}"),
        });
        one.updated = updated.into();
        one
    };

    let asks: Arc<Mutex<Vec<Vec<String>>>> = Arc::new(Mutex::new(Vec::new()));
    let round = Arc::new(Mutex::new(1usize));
    let mut board = crate::check::tests::mock_board();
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
    let round_mine = Arc::clone(&round);
    board.expect_my_tickets().returning(move |_| {
        let tickets = match *round_mine.lock().unwrap() {
            1 | 2 => vec![story("PRJ-1", "2026-12-10T10:00:00Z")],
            _ => vec![
                story("PRJ-1", "2026-12-10T12:00:00Z"),
                story("PRJ-3", "2026-12-10T12:05:00Z"),
            ],
        };
        Ok(TicketList {
            tickets,
            ..TicketList::default()
        })
    });
    board
        .expect_subtasks_of()
        .returning(move |_| Ok(vec![sub("PRJ-2", "PRJ-1", "2026-12-10T10:00:00Z")]));
    let asks_ref = Arc::clone(&asks);
    let round_desc = Arc::clone(&round);
    board.expect_descriptions().returning(move |keys| {
        asks_ref
            .lock()
            .unwrap()
            .push(keys.iter().map(|one| one.as_str().to_string()).collect());
        let step = *round_desc.lock().unwrap();
        let mut map: HashMap<TicketKey, Value> = HashMap::new();
        for key in keys {
            map.insert(key.clone(), doc(&format!("{key}-v{step}")));
        }
        Ok(map)
    });

    let first = Read::fetch(&board, Arc::new(Value::Null), 1_000, &Testing::default()).unwrap();
    assert_eq!(first["rows"][0]["descriptionDoc"], doc("PRJ-1-v1"));
    assert_eq!(first["family"][0]["descriptionDoc"], doc("PRJ-2-v1"));
    assert_eq!(
        *asks.lock().unwrap(),
        vec![vec!["PRJ-1".to_string(), "PRJ-2".to_string()]]
    );

    *round.lock().unwrap() = 2;
    let second = Read::fetch(&board, Arc::new(first), 2_000, &Testing::default()).unwrap();
    assert_eq!(second["rows"][0]["descriptionDoc"], doc("PRJ-1-v1"));
    assert_eq!(second["family"][0]["descriptionDoc"], doc("PRJ-2-v1"));
    assert_eq!(asks.lock().unwrap().len(), 1);

    *round.lock().unwrap() = 3;
    let third = Read::fetch(&board, Arc::new(second), 3_000, &Testing::default()).unwrap();
    assert_eq!(third["rows"][0]["descriptionDoc"], doc("PRJ-1-v3"));
    assert_eq!(third["rows"][1]["descriptionDoc"], doc("PRJ-3-v3"));
    assert_eq!(third["family"][0]["descriptionDoc"], doc("PRJ-2-v1"));
    assert_eq!(
        asks.lock().unwrap()[1],
        vec!["PRJ-1".to_string(), "PRJ-3".to_string()]
    );
}

#[test]
fn kept_row_with_null_description_is_asked_and_description_failure_propagates() {
    use std::collections::HashMap;
    use std::sync::Arc;

    use crate::testing::Testing;
    use prw_core::jira::ticket::{Person, TicketList, TicketStatus};
    use prw_core::jira::Fail;

    let mut ticket = Ticket::stub("PRJ-9".parse().unwrap());
    ticket.status = TicketStatus {
        name: "To Do".into(),
        category: "new".into(),
    };
    ticket.issue_type = IssueType {
        name: "Story".into(),
        subtask: false,
    };
    ticket.updated = "2026-12-10T10:00:00Z".into();

    let old_kept = json!({
        "rows": [{
            "key": "PRJ-9",
            "updated": "2026-12-10T10:00:00Z",
            "descriptionDoc": null
        }],
        "family": []
    });
    let filled_doc = json!({"type": "doc", "version": 1, "content": []});

    let mut ok_board = crate::check::tests::mock_board();
    ok_board
        .expect_site()
        .return_const("https://j.test".to_string());
    ok_board.expect_me().returning(|| Ok(Person::default()));
    let ticket_ok = ticket.clone();
    ok_board.expect_my_tickets().returning(move |_| {
        Ok(TicketList {
            tickets: vec![ticket_ok.clone()],
            ..TicketList::default()
        })
    });
    ok_board.expect_subtasks_of().returning(|_| Ok(Vec::new()));
    let filled_copy = filled_doc.clone();
    ok_board
        .expect_descriptions()
        .times(1)
        .returning(move |keys| {
            let mut map = HashMap::new();
            for key in keys {
                map.insert(key.clone(), filled_copy.clone());
            }
            Ok(map)
        });

    let got = Read::fetch(
        &ok_board,
        Arc::new(old_kept.clone()),
        1_000,
        &Testing::default(),
    )
    .unwrap();
    assert_eq!(got["rows"][0]["descriptionDoc"], filled_doc);

    let mut fail_board = crate::check::tests::mock_board();
    fail_board
        .expect_site()
        .return_const("https://j.test".to_string());
    fail_board.expect_me().returning(|| Ok(Person::default()));
    fail_board.expect_my_tickets().returning(move |_| {
        Ok(TicketList {
            tickets: vec![ticket.clone()],
            ..TicketList::default()
        })
    });
    fail_board
        .expect_subtasks_of()
        .returning(|_| Ok(Vec::new()));
    fail_board.expect_descriptions().returning(|_| {
        Err(Fail::Failed {
            status: Some(503),
            line: "Jira down".into(),
        })
    });

    let err = Read::fetch(&fail_board, Arc::new(old_kept), 1_000, &Testing::default()).unwrap_err();
    assert_eq!(err.status(), Some(503));
}

const LONG_TEXT: &str = "forty letters of one description's words";

fn long_doc() -> Value {
    json!({
        "type": "doc",
        "content": [{"type": "paragraph", "content": [{"type": "text", "text": LONG_TEXT}]}]
    })
}

fn text_at(doc: &Value) -> *const u8 {
    doc["content"][0]["content"][0]["text"]
        .as_str()
        .unwrap()
        .as_ptr()
}

fn story_ticket(key: &str, updated: &str) -> Ticket {
    use prw_core::jira::ticket::TicketStatus;
    let mut one = Ticket::stub(key.parse().unwrap());
    one.status = TicketStatus {
        name: "In Progress".into(),
        category: "indeterminate".into(),
    };
    one.issue_type = IssueType {
        name: "Story".into(),
        subtask: false,
    };
    one.updated = updated.into();
    one
}

fn board_of(mine: Vec<Ticket>, family: Vec<Ticket>) -> prw_core::ticketboard::MockTicketBoard {
    use prw_core::jira::ticket::{Person, TicketList};
    let mut board = crate::check::tests::mock_board();
    board
        .expect_site()
        .return_const("https://j.test".to_string());
    board.expect_me().returning(|| Ok(Person::default()));
    board.expect_my_tickets().return_once(move |_| {
        Ok(TicketList {
            tickets: mine,
            ..TicketList::default()
        })
    });
    board.expect_subtasks_of().return_once(move |_| Ok(family));
    board.expect_descriptions().never();
    board
}

#[test]
fn a_row_holds_its_tickets_description_moved_not_copied() {
    let mut ticket = Ticket::stub("PRJ-1".parse().unwrap());
    ticket.description = long_doc();
    let before = text_at(&ticket.description);

    let one = super::row("https://j.test", ticket, None);

    assert_eq!(one["descriptionDoc"], long_doc());
    assert_eq!(text_at(&one["descriptionDoc"]), before);
}

#[test]
fn a_kept_description_reaches_the_answers_row_moved_not_copied() {
    use crate::testing::Testing;

    let updated = "2026-12-10T10:00:00Z";
    let kept = Arc::new(json!({
        "rows": [{"key": "PRJ-1", "updated": updated, "descriptionDoc": long_doc()}],
        "family": []
    }));
    let before = text_at(&kept["rows"][0]["descriptionDoc"]);
    let board = board_of(vec![story_ticket("PRJ-1", updated)], Vec::new());

    let got = Read::fetch(&board, kept, 1_000, &Testing::default()).unwrap();

    assert_eq!(got["rows"][0]["descriptionDoc"], long_doc());
    assert_eq!(text_at(&got["rows"][0]["descriptionDoc"]), before);
}

#[test]
fn a_subtasks_description_reaches_the_answers_family_moved_not_copied() {
    use crate::testing::Testing;

    let mut story = story_ticket("PRJ-1", "2026-12-10T10:00:00Z");
    story.description = json!({"type": "doc", "content": []});
    let mut child = subtask("PRJ-2");
    child.updated = "2026-12-10T10:00:00Z".into();
    child.description = long_doc();
    let before = text_at(&child.description);
    let board = board_of(vec![story], vec![child]);

    let got = Read::fetch(&board, Arc::new(Value::Null), 1_000, &Testing::default()).unwrap();

    assert_eq!(got["family"][0]["key"], "PRJ-2");
    assert_eq!(got["family"][0]["descriptionDoc"], long_doc());
    assert_eq!(text_at(&got["family"][0]["descriptionDoc"]), before);
}

fn asking_board(
    mine: Ticket,
    answered: bool,
    asks: usize,
) -> prw_core::ticketboard::MockTicketBoard {
    use prw_core::jira::ticket::{Person, TicketList};
    use std::collections::HashMap;
    let mut board = crate::check::tests::mock_board();
    board
        .expect_site()
        .return_const("https://j.test".to_string());
    board.expect_me().returning(|| Ok(Person::default()));
    board.expect_my_tickets().return_once(move |_| {
        Ok(TicketList {
            tickets: vec![mine],
            ..TicketList::default()
        })
    });
    board.expect_subtasks_of().returning(|_| Ok(Vec::new()));
    board
        .expect_descriptions()
        .times(asks)
        .returning(move |keys| {
            let mut map = HashMap::new();
            if answered {
                for key in keys {
                    map.insert(key.clone(), Value::Null);
                }
            }
            Ok(map)
        });
    board
}

#[test]
fn an_empty_description_is_asked_once_not_at_every_check() {
    use crate::testing::Testing;

    let updated = "2026-12-10T10:00:00Z";
    let ask = |kept: Arc<Value>, asks: usize| {
        let board = asking_board(story_ticket("PRJ-7", updated), true, asks);
        Read::fetch(&board, kept, 1_000, &Testing::default()).unwrap()
    };

    let first = ask(Arc::new(Value::Null), 1);
    assert_eq!(first["rows"][0]["descriptionDoc"], Value::Null);

    let second = ask(Arc::new(first.clone()), 0);
    assert_eq!(second["rows"][0]["descriptionDoc"], Value::Null);

    let third = ask(Arc::new(second), 0);
    assert_eq!(third["rows"][0]["descriptionDoc"], Value::Null);

    let shared = Arc::new(first);
    let held = Arc::clone(&shared);
    let from_shared = ask(shared, 0);
    assert_eq!(from_shared["rows"][0]["descriptionDoc"], Value::Null);
    drop(held);
}

#[test]
fn an_empty_description_is_asked_again_when_the_ticket_changed() {
    use crate::testing::Testing;

    let first_board = asking_board(story_ticket("PRJ-7", "2026-12-10T10:00:00Z"), true, 1);
    let first = Read::fetch(
        &first_board,
        Arc::new(Value::Null),
        1_000,
        &Testing::default(),
    )
    .unwrap();

    let second_board = asking_board(story_ticket("PRJ-7", "2026-12-11T09:00:00Z"), true, 1);
    let second = Read::fetch(&second_board, Arc::new(first), 2_000, &Testing::default()).unwrap();

    assert_eq!(second["rows"][0]["descriptionDoc"], Value::Null);
}

#[test]
fn a_description_jira_did_not_answer_is_asked_again() {
    use crate::testing::Testing;

    let updated = "2026-12-10T10:00:00Z";
    let first_board = asking_board(story_ticket("PRJ-7", updated), false, 1);
    let first = Read::fetch(
        &first_board,
        Arc::new(Value::Null),
        1_000,
        &Testing::default(),
    )
    .unwrap();

    let second_board = asking_board(story_ticket("PRJ-7", updated), false, 1);
    let second = Read::fetch(&second_board, Arc::new(first), 2_000, &Testing::default()).unwrap();

    assert_eq!(second["rows"][0]["descriptionDoc"], Value::Null);
}

fn board_on(site: &str, mine: Vec<Ticket>) -> prw_core::ticketboard::MockTicketBoard {
    use prw_core::jira::ticket::{Person, TicketList};
    let mut board = crate::check::tests::mock_board();
    board.expect_site().return_const(site.to_string());
    board.expect_me().returning(|| Ok(Person::default()));
    board.expect_my_tickets().return_once(move |_| {
        Ok(TicketList {
            tickets: mine,
            ..TicketList::default()
        })
    });
    board.expect_subtasks_of().returning(|_| Ok(Vec::new()));
    board
}

#[test]
fn a_kept_read_of_another_site_does_not_refuse_an_empty_answer() {
    use crate::testing::Testing;

    let kept = Arc::new(json!({"site": "https://old.example", "rows": [own("OLD-1")]}));
    let mut board = board_on("https://new.example", Vec::new());
    board.expect_descriptions().never();

    let got = Read::fetch(&board, kept, 1_000, &Testing::default()).unwrap();

    assert_eq!(got["site"], "https://new.example");
    assert_eq!(got["rows"], json!([]));
}

#[test]
fn an_empty_answer_on_the_same_site_is_still_refused() {
    use crate::testing::Testing;

    let kept = Arc::new(json!({"site": "https://new.example", "rows": [own("PRJ-1")]}));
    let mut board = board_on("https://new.example", Vec::new());
    board.expect_descriptions().never();

    let err = Read::fetch(&board, kept, 1_000, &Testing::default()).unwrap_err();

    assert!(
        err.to_string()
            .contains("Jira answered with no tickets, after a read of 1"),
        "{err}"
    );
}

#[test]
fn a_kept_description_of_another_site_is_not_reused() {
    use crate::testing::Testing;
    use prw_types::TicketKey;
    use std::collections::HashMap;

    let updated = "2026-12-10T10:00:00Z";
    let kept = Arc::new(json!({
        "site": "https://old.example",
        "rows": [{"key": "PRJ-1", "updated": updated, "descriptionDoc": long_doc()}],
        "family": []
    }));
    let new_doc = json!({"type": "doc", "content": []});
    let answer = new_doc.clone();
    let mut board = board_on("https://new.example", vec![story_ticket("PRJ-1", updated)]);
    board
        .expect_descriptions()
        .times(1)
        .withf(|keys: &[TicketKey]| keys.iter().map(TicketKey::as_str).eq(["PRJ-1"]))
        .returning(move |keys| {
            Ok(keys
                .iter()
                .map(|key| (key.clone(), answer.clone()))
                .collect::<HashMap<_, _>>())
        });

    let got = Read::fetch(&board, kept, 1_000, &Testing::default()).unwrap();

    assert_eq!(got["rows"][0]["descriptionDoc"], new_doc);
}

const NOW: i64 = 1_762_074_000;

fn answer_after_empty_answers(row: &Value) -> Result<Value, prw_core::jira::Fail> {
    let mut kept = json!({"site": "https://j.test", "rows": [own("PRJ-1")], "family": []});
    for (name, value) in row.as_object().unwrap() {
        kept[name] = value.clone();
    }
    Read::fetch(
        &board_of(Vec::new(), Vec::new()),
        Arc::new(kept),
        NOW,
        &crate::testing::Testing::default(),
    )
}

#[test]
fn the_third_empty_answer_in_a_row_is_taken_as_true_15_minutes_after_the_first() {
    let got =
        answer_after_empty_answers(&json!({"emptyReads": 2, "emptySince": NOW - 900})).unwrap();

    assert_eq!(got["rows"], json!([]));
    assert_eq!(got["family"], json!([]));
    assert!(got.get("emptyReads").is_none(), "{got}");
    assert!(got.get("emptySince").is_none(), "{got}");
}

#[test]
fn an_empty_answer_is_refused_before_the_third_or_before_15_minutes() {
    for row in [
        json!({}),
        json!({"emptyReads": 1, "emptySince": NOW - 3600}),
        json!({"emptyReads": 2, "emptySince": NOW - 899}),
        json!({"emptyReads": 2}),
        json!({"emptyReads": 2, "emptySince": NOW + 900}),
    ] {
        let err = answer_after_empty_answers(&row).unwrap_err();

        assert_eq!(
            err.to_string(),
            "Jira answered with no tickets, after a read of 1",
            "{row}"
        );
    }
}
