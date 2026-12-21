use std::path::Path;
use std::sync::{Arc, Mutex};

use prw_core::jira::ticket::{IssueType, Sprint, Ticket, TicketParent};
use prw_core::ticketboard::{BatchItem, MockTicketBoard, TicketScope};
use prw_store::claimed::Claims;
use prw_store::store;
use prw_types::ticketkey::TicketKey;
use serde_json::json;

use super::HistoryLink;
use crate::prlinks::{Link, PrLinks, NO_SPRINT};

fn tk(key: &str) -> TicketKey {
    key.parse().unwrap()
}

fn sprint(id: i64, name: &str, state: &str, start: &str, end: &str) -> Sprint {
    Sprint {
        id: Some(id),
        name: name.into(),
        state: state.into(),
        start_date: Some(start.into()),
        end_date: Some(end.into()),
        complete_date: (state == "closed").then(|| end.into()),
    }
}

#[test]
fn every_found_pr_is_linked_from_the_search() {
    let conn = store::open(Path::new(":memory:")).unwrap();
    let sprint =
        json!({"id": 23, "name": "Sprint 23", "state": "active", "end": "2026-11-25T00:00:00Z"});
    Claims(&conn)
        .keep_read(Arc::new(json!({
            "rows": [{
                "key": "KIT-143",
                "subtask": true,
                "parent": {"key": "KIT-140", "title": "Export job retries"},
                "sprint": sprint,
            }]
        })))
        .unwrap();
    let found = json!({
        "at": {"github.com": "2026-11-16T12:00:00Z"},
        "prs": [
            {"key": "acme/harbor#214", "host": "github.com", "title": "Add retry", "ticket": "KIT-143"},
            {"key": "acme/harbor#215", "host": "github.com", "title": "Tidy", "ticket": "KIT-150"},
        ]
    });

    HistoryLink {
        conn: &conn,
        board: None,
    }
    .run(&found)
    .unwrap();

    assert_eq!(
        PrLinks(&conn).all().unwrap(),
        vec![
            Link {
                pr: "acme/harbor#214".into(),
                ticket: "KIT-143".into(),
                story: "KIT-140".into(),
                sprint: sprint.to_string(),
            },
            Link {
                pr: "acme/harbor#215".into(),
                ticket: "KIT-150".into(),
                story: String::new(),
                sprint: String::new(),
            },
        ]
    );
}

#[test]
fn missing_tickets_are_fetched_in_one_batch_and_get_active_or_last_closed_sprint() {
    let conn = store::open(Path::new(":memory:")).unwrap();
    let active = sprint(
        23,
        "Sprint 23",
        "active",
        "2026-11-18T09:00:00Z",
        "2026-12-01T17:00:00Z",
    );
    let closed_old = sprint(
        21,
        "Sprint 21",
        "closed",
        "2026-10-21T09:00:00Z",
        "2026-11-03T17:00:00Z",
    );
    let closed_new = sprint(
        22,
        "Sprint 22",
        "closed",
        "2026-11-04T09:00:00Z",
        "2026-11-17T17:00:00Z",
    );
    let found = json!({
        "at": {"github.com": "2026-12-02T12:00:00Z"},
        "prs": [
            {"key": "acme/harbor#1", "host": "github.com", "title": "A", "ticket": "KIT-1"},
            {"key": "acme/harbor#2", "host": "github.com", "title": "B", "ticket": "KIT-2"},
            {"key": "acme/harbor#3", "host": "github.com", "title": "C", "ticket": "KIT-3"},
        ]
    });

    let mut board = MockTicketBoard::new();
    board
        .expect_read_tickets()
        .times(1)
        .withf(|keys, scope| {
            *scope == TicketScope::Sprints && keys == [tk("KIT-1"), tk("KIT-2"), tk("KIT-3")]
        })
        .returning(move |_, _| {
            let mut t1 = Ticket::stub(tk("KIT-1"));
            t1.sprints = Some(vec![closed_new.clone(), active.clone()]);
            let mut t2 = Ticket::stub(tk("KIT-2"));
            t2.sprints = Some(vec![closed_old.clone(), closed_new.clone()]);
            t2.issue_type = IssueType {
                name: "Sub-task".into(),
                subtask: true,
            };
            t2.parent = Some(TicketParent {
                key: tk("KIT-10"),
                summary: "Story".into(),
            });
            let mut t3 = Ticket::stub(tk("KIT-3"));
            t3.sprints = Some(Vec::new());
            vec![
                BatchItem {
                    key: tk("KIT-1"),
                    result: Ok(Some(t1)),
                },
                BatchItem {
                    key: tk("KIT-2"),
                    result: Ok(Some(t2)),
                },
                BatchItem {
                    key: tk("KIT-3"),
                    result: Ok(Some(t3)),
                },
            ]
        });

    HistoryLink {
        conn: &conn,
        board: Some(&board),
    }
    .run(&found)
    .unwrap();

    let all = PrLinks(&conn).all().unwrap();
    assert_eq!(all.len(), 3);
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&all[0].sprint).unwrap()["name"],
        "Sprint 23"
    );
    assert_eq!(all[1].story, "KIT-10");
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&all[1].sprint).unwrap()["name"],
        "Sprint 22"
    );
    assert_eq!(all[2].sprint, NO_SPRINT);
}

#[test]
fn missing_tickets_chunk_at_100_and_second_pass_makes_zero_calls() {
    let conn = store::open(Path::new(":memory:")).unwrap();
    let prs: Vec<serde_json::Value> = (1..=150)
        .map(|n| {
            json!({
                "key": format!("acme/harbor#{n:03}"),
                "host": "github.com",
                "title": format!("PR {n}"),
                "ticket": format!("KIT-{n}")
            })
        })
        .collect();
    let found = json!({"at": {"github.com": "2026-12-02T12:00:00Z"}, "prs": prs});

    let sizes: Arc<Mutex<Vec<usize>>> = Arc::new(Mutex::new(Vec::new()));
    let sizes_seen = Arc::clone(&sizes);
    let closed = sprint(
        22,
        "Sprint 22",
        "closed",
        "2026-11-04T09:00:00Z",
        "2026-11-17T17:00:00Z",
    );

    let mut board = MockTicketBoard::new();
    board
        .expect_read_tickets()
        .times(2)
        .withf(|_, scope| *scope == TicketScope::Sprints)
        .returning(move |keys, _| {
            sizes_seen.lock().unwrap().push(keys.len());
            keys.iter()
                .enumerate()
                .map(|(i, key)| {
                    let mut ticket = Ticket::stub(key.clone());
                    ticket.sprints = Some(if i % 2 == 0 {
                        vec![closed.clone()]
                    } else {
                        Vec::new()
                    });
                    BatchItem {
                        key: key.clone(),
                        result: Ok(Some(ticket)),
                    }
                })
                .collect()
        });

    HistoryLink {
        conn: &conn,
        board: Some(&board),
    }
    .run(&found)
    .unwrap();
    HistoryLink {
        conn: &conn,
        board: Some(&board),
    }
    .run(&found)
    .unwrap();

    assert_eq!(*sizes.lock().unwrap(), vec![100, 50]);
}

#[test]
fn failed_ticket_read_keeps_link_empty_and_retries_next_run() {
    let conn = store::open(Path::new(":memory:")).unwrap();
    let active = sprint(
        24,
        "Sprint 24",
        "active",
        "2026-12-01T09:00:00Z",
        "2026-12-14T17:00:00Z",
    );
    let found = json!({
        "at": {"github.com": "2026-12-02T12:00:00Z"},
        "prs": [
            {"key": "acme/harbor#9", "host": "github.com", "title": "Fix", "ticket": "KIT-9"},
        ]
    });

    let calls = Arc::new(Mutex::new(0usize));
    let calls_seen = Arc::clone(&calls);
    let mut board = MockTicketBoard::new();
    board
        .expect_read_tickets()
        .times(2)
        .withf(|keys, scope| *scope == TicketScope::Sprints && keys == [tk("KIT-9")])
        .returning(move |_, _| {
            let mut count = calls_seen.lock().unwrap();
            *count += 1;
            if *count == 1 {
                vec![BatchItem {
                    key: tk("KIT-9"),
                    result: Err(prw_core::jira::Fail::Failed {
                        status: Some(502),
                        line: "HTTP 502".into(),
                    }),
                }]
            } else {
                let mut ticket = Ticket::stub(tk("KIT-9"));
                ticket.sprints = Some(vec![active.clone()]);
                vec![BatchItem {
                    key: tk("KIT-9"),
                    result: Ok(Some(ticket)),
                }]
            }
        });

    HistoryLink {
        conn: &conn,
        board: Some(&board),
    }
    .run(&found)
    .unwrap();
    let after_first = PrLinks(&conn).all().unwrap();
    assert_eq!(after_first.len(), 1);
    assert_eq!(after_first[0].sprint, "");

    HistoryLink {
        conn: &conn,
        board: Some(&board),
    }
    .run(&found)
    .unwrap();
    let after_second = PrLinks(&conn).all().unwrap();
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&after_second[0].sprint).unwrap()["name"],
        "Sprint 24"
    );
}

fn linked(pr: &str, ticket: &str, sprint: &str) -> Link {
    Link {
        pr: pr.into(),
        ticket: ticket.into(),
        story: String::new(),
        sprint: sprint.into(),
    }
}

#[test]
fn a_view_whose_prs_all_have_a_link_with_a_sprint_writes_nothing() {
    let conn = store::open(Path::new(":memory:")).unwrap();
    let links = PrLinks(&conn);
    links
        .put(&linked("acme/harbor#1", "KIT-1", "{\"name\":\"Sprint 9\"}"))
        .unwrap();
    links.put(&linked("acme/harbor#2", "", "")).unwrap();
    let before = links.all().unwrap();
    let view = json!({
        "at": {},
        "prs": [
            {"key": "acme/harbor#1", "host": "github.com", "title": "A", "ticket": "KIT-1"},
            {"key": "acme/harbor#2", "host": "github.com", "title": "B", "ticket": ""},
        ]
    });

    let wrote = HistoryLink::sync_local(&conn, &view).unwrap();

    assert!(!wrote);
    assert_eq!(PrLinks(&conn).all().unwrap(), before);
}

#[test]
fn a_link_without_a_sprint_and_no_sprint_in_the_tickets_read_writes_nothing() {
    let conn = store::open(Path::new(":memory:")).unwrap();
    PrLinks(&conn)
        .put(&linked("acme/harbor#3", "KIT-3", ""))
        .unwrap();
    let view = json!({
        "at": {},
        "prs": [{"key": "acme/harbor#3", "host": "github.com", "title": "C", "ticket": "KIT-3"}]
    });

    assert!(!HistoryLink::sync_local(&conn, &view).unwrap());
    assert_eq!(
        PrLinks(&conn).all().unwrap(),
        vec![linked("acme/harbor#3", "KIT-3", "")]
    );
}

#[test]
fn a_view_with_a_pr_that_has_no_link_writes_the_link() {
    let conn = store::open(Path::new(":memory:")).unwrap();
    let view = json!({
        "at": {},
        "prs": [{"key": "acme/harbor#4", "host": "github.com", "title": "D", "ticket": "KIT-4"}]
    });

    let wrote = HistoryLink::sync_local(&conn, &view).unwrap();

    assert!(wrote);
    assert_eq!(
        PrLinks(&conn).all().unwrap(),
        vec![linked("acme/harbor#4", "KIT-4", "")]
    );
}

#[test]
fn a_link_without_a_sprint_is_filled_from_the_tickets_read() {
    let conn = store::open(Path::new(":memory:")).unwrap();
    let sprint =
        json!({"id": 30, "name": "Sprint 30", "state": "active", "end": "2026-12-30T00:00:00Z"});
    Claims(&conn)
        .keep_read(Arc::new(
            json!({"rows": [{"key": "KIT-5", "sprint": sprint}]}),
        ))
        .unwrap();
    PrLinks(&conn)
        .put(&linked("acme/harbor#5", "KIT-5", ""))
        .unwrap();
    let view = json!({
        "at": {},
        "prs": [{"key": "acme/harbor#5", "host": "github.com", "title": "E", "ticket": "KIT-5"}]
    });

    let wrote = HistoryLink::sync_local(&conn, &view).unwrap();

    assert!(wrote);
    assert_eq!(
        PrLinks(&conn).all().unwrap(),
        vec![linked("acme/harbor#5", "KIT-5", &sprint.to_string())]
    );
}
