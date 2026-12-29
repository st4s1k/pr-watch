use std::collections::HashMap;
use std::sync::Mutex;

use prw_core::jira::ticket::TicketParent;
use prw_types::TicketKey;

use super::*;
use crate::read::{description_copies, reset_description_copies};

const SITE: &str = "https://j.test";
const T1: &str = "2026-12-10T10:00:00Z";
const T2: &str = "2026-12-10T12:00:00Z";
const NOW: i64 = 1_762_074_000;
const NOW_STAMP: &str = "2025-11-02T09:00:00Z";

fn doc(text: &str) -> Value {
    json!({
        "type": "doc",
        "content": [{"type": "paragraph", "content": [{"type": "text", "text": text}]}]
    })
}

fn story(key: &str, updated: &str) -> Ticket {
    Ticket {
        summary: format!("Title of {key}"),
        status: TicketStatus {
            name: "To Do".into(),
            category: "new".into(),
        },
        issue_type: IssueType {
            name: "Story".into(),
            subtask: false,
        },
        updated: updated.into(),
        ..Ticket::stub(key.parse().unwrap())
    }
}

fn subtask(key: &str, story_key: &str, updated: &str) -> Ticket {
    Ticket {
        issue_type: IssueType {
            name: "Sub-task".into(),
            subtask: true,
        },
        parent: Some(TicketParent {
            key: story_key.parse().unwrap(),
            summary: format!("Title of {story_key}"),
        }),
        ..story(key, updated)
    }
}

fn story_row(key: &str, updated: &str, description: &Value) -> Value {
    json!({
        "key": key,
        "title": format!("Title of {key}"),
        "url": format!("https://j.test/browse/{key}"),
        "status": "To Do",
        "category": "new",
        "type": "Story",
        "subtask": false,
        "priority": "",
        "points": null,
        "assignee": "",
        "updated": updated,
        "mine": false,
        "flagged": false,
        "components": null,
        "parent": null,
        "sprint": null,
        "past": null,
        "blockedBy": [],
        "descriptionDoc": description
    })
}

fn with(mut row: Value, field: &str, value: Value) -> Value {
    row[field] = value;
    row
}

fn subtask_row(key: &str, story_key: &str, updated: &str, description: &Value) -> Value {
    let row = with(
        story_row(key, updated, description),
        "type",
        json!("Sub-task"),
    );
    let row = with(row, "subtask", json!(true));
    let parent = json!({"key": story_key, "title": format!("Title of {story_key}")});
    with(row, "parent", parent)
}

fn first_row() -> Value {
    story_row("PRJ-1", T1, &doc("one"))
}

fn second_row() -> Value {
    story_row("PRJ-2", T1, &doc("two"))
}

fn child_row() -> Value {
    subtask_row("PRJ-3", "PRJ-1", T1, &doc("three"))
}

fn kept_read(rows: &[Value]) -> Value {
    json!({
        "site": SITE,
        "at": "2025-11-02T08:55:00Z",
        "me": "Me",
        "meId": "me",
        "sprints": false,
        "rows": rows,
        "family": [child_row()]
    })
}

struct Round {
    name: &'static str,
    kept: Value,
    found: Vec<Ticket>,
    answers: Vec<(&'static str, Value)>,
    rows: Vec<Value>,
    held: bool,
    in_place: bool,
}

impl Round {
    fn unmoved(name: &'static str) -> Self {
        Self {
            name,
            kept: kept_read(&[first_row(), second_row()]),
            found: vec![story("PRJ-1", T1), story("PRJ-2", T1)],
            answers: Vec::new(),
            rows: vec![first_row(), second_row()],
            held: false,
            in_place: true,
        }
    }

    fn moved(name: &'static str) -> Self {
        Self {
            in_place: false,
            ..Self::unmoved(name)
        }
    }

    fn served(&self) -> Value {
        json!({
            "site": SITE,
            "at": NOW_STAMP,
            "me": "Me",
            "meId": "me",
            "sprints": false,
            "rows": self.rows,
            "family": [child_row()]
        })
    }

    fn board(&self, asked: &Arc<Mutex<Vec<String>>>) -> MockTicketBoard {
        let mut board = mock_board();
        board.expect_check_login().returning(|| Ok(()));
        board.expect_site().return_const(SITE.to_string());
        board.expect_all_statuses().returning(|| Ok(Vec::new()));
        board.expect_me().returning(|| {
            Ok(Person {
                account_id: "me".parse().ok(),
                display_name: "Me".into(),
                ..Person::default()
            })
        });
        let found = self.found.clone();
        board.expect_my_tickets().returning(move |_| {
            Ok(TicketList {
                tickets: found.clone(),
                ..TicketList::default()
            })
        });
        board.expect_comments().returning(|_| Ok(Vec::new()));
        board
            .expect_subtasks_of()
            .returning(|_| Ok(vec![subtask("PRJ-3", "PRJ-1", T1)]));
        let answers: HashMap<TicketKey, Value> = self
            .answers
            .iter()
            .map(|(key, answer)| (key.parse().unwrap(), answer.clone()))
            .collect();
        let asked = Arc::clone(asked);
        board.expect_descriptions().returning(move |keys| {
            asked
                .lock()
                .unwrap()
                .extend(keys.iter().map(|key| key.as_str().to_string()));
            Ok(keys
                .iter()
                .filter_map(|key| Some((key.clone(), answers.get(key)?.clone())))
                .collect())
        });
        board
    }

    fn check(&self) {
        let name = self.name;
        let dir = fresh_dir("prw-check-unmoved");
        let state_dir = StateDir::new(&dir);
        std::fs::write(state_dir.config(), json!({"me": "me"}).to_string()).unwrap();
        let mut conn = prw_store::store::open(&state_dir.db()).unwrap();
        let mut reg = Registry::default();
        prw_pr::register(&mut reg);
        crate::register(&mut reg);
        Read::keep(&mut conn, Arc::new(self.kept.clone()));
        let address = Arc::as_ptr(&Read::kept(&conn));
        let holder = self.held.then(|| Read::kept(&conn));
        let asked = Arc::new(Mutex::new(Vec::new()));
        let board = self.board(&asked);

        reset_description_copies();
        let step = with_check_sessions(
            &state_dir,
            NOW,
            |sessions| {
                sessions.expect_list().returning(Vec::new);
            },
            |check| run_as_the_app_does(check, &reg, &mut conn, &board),
        );

        assert_eq!(step.state, "done", "{name}");
        let served = Read::kept(&conn);
        assert_eq!(*served, self.served(), "{name}");
        let expected: Vec<&str> = self.answers.iter().map(|(key, _)| *key).collect();
        assert_eq!(*asked.lock().unwrap(), expected, "{name}: asked from Jira");
        if self.in_place {
            assert_eq!(description_copies(), 0, "{name}: copies");
            assert_eq!(Arc::as_ptr(&served), address, "{name}: the same tree");
        }
        if let Some(holder) = holder {
            assert_eq!(*holder, self.kept, "{name}: the holder's read");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn a_round_that_finds_the_same_tickets_copies_no_description() {
    Round::unmoved("nothing moved").check();
}

#[test]
fn a_round_serves_the_same_read_whether_or_not_it_kept_the_tree() {
    let elsewhere = with(
        kept_read(&[first_row(), second_row()]),
        "site",
        json!("https://old.example"),
    );
    let failed = with(
        kept_read(&[first_row(), second_row()]),
        "failedAt",
        json!("2025-11-02T08:58:00Z"),
    );
    let mut no_family = kept_read(&[first_row(), second_row()]);
    no_family.as_object_mut().unwrap().remove("family");
    let empty_row = with(
        story_row("PRJ-2", T1, &Value::Null),
        "descriptionEmpty",
        json!(true),
    );
    let titled = Ticket {
        summary: "A new title".into(),
        ..story("PRJ-2", T1)
    };
    let described = |text: &str| Ticket {
        description: doc(text),
        ..story("PRJ-2", T1)
    };
    let rounds = [
        Round {
            found: vec![story("PRJ-1", T1), story("PRJ-2", T2)],
            answers: vec![("PRJ-2", doc("two again"))],
            rows: vec![first_row(), story_row("PRJ-2", T2, &doc("two again"))],
            ..Round::moved("one updated moved")
        },
        Round {
            found: vec![story("PRJ-1", T1), story("PRJ-2", T1), story("PRJ-4", T1)],
            answers: vec![("PRJ-4", doc("four"))],
            rows: vec![
                first_row(),
                second_row(),
                story_row("PRJ-4", T1, &doc("four")),
            ],
            ..Round::moved("a row added")
        },
        Round {
            found: vec![story("PRJ-1", T1)],
            rows: vec![first_row()],
            ..Round::moved("a row removed")
        },
        Round {
            found: vec![story("PRJ-2", T1), story("PRJ-1", T1)],
            rows: vec![second_row(), first_row()],
            ..Round::moved("two rows swapped")
        },
        Round {
            found: vec![story("PRJ-1", T1), titled],
            rows: vec![
                first_row(),
                with(second_row(), "title", json!("A new title")),
            ],
            ..Round::moved("a title changed with updated the same")
        },
        Round {
            kept: kept_read(&[first_row(), story_row("PRJ-2", T1, &Value::Null)]),
            answers: vec![("PRJ-2", doc("two"))],
            ..Round::moved("a kept description never read")
        },
        Round {
            kept: kept_read(&[first_row(), empty_row.clone()]),
            rows: vec![first_row(), empty_row],
            ..Round::unmoved("a kept description that is empty")
        },
        Round {
            kept: kept_read(&[first_row(), story_row("PRJ-1", T1, &doc("other"))]),
            found: vec![story("PRJ-1", T1), story("PRJ-1", T1)],
            rows: vec![first_row(), first_row()],
            ..Round::moved("a key that stands twice")
        },
        Round {
            found: vec![story("PRJ-1", T1), described("two")],
            ..Round::unmoved("a row that carries the description it had")
        },
        Round {
            found: vec![story("PRJ-1", T1), described("two again")],
            rows: vec![first_row(), story_row("PRJ-2", T1, &doc("two again"))],
            ..Round::moved("a row that carries a new description")
        },
        Round {
            kept: kept_read(&[
                first_row(),
                with(second_row(), "descriptionEmpty", json!(true)),
            ]),
            ..Round::moved("a kept description marked empty that is not")
        },
        Round {
            kept: no_family,
            answers: vec![("PRJ-3", doc("three"))],
            ..Round::moved("a kept read with no family")
        },
        Round {
            kept: elsewhere,
            answers: vec![
                ("PRJ-1", doc("one")),
                ("PRJ-2", doc("two")),
                ("PRJ-3", doc("three")),
            ],
            ..Round::moved("another site")
        },
        Round {
            kept: failed,
            ..Round::unmoved("a kept read whose last round failed")
        },
        Round {
            held: true,
            ..Round::moved("a second holder of the kept read")
        },
    ];
    for round in &rounds {
        round.check();
    }
}
