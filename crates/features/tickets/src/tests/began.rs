use std::collections::HashMap;

use prw_answers::tickets::{TicketGroup, TicketRow, Tickets};
use prw_core::log;
use prw_core::session::Kind;
use prw_pr::picture::Picture;
use prw_sessions::record::Record;
use prw_sessions::Session;
use prw_store::claimed;
use prw_store::keep::Keep;
use prw_store::testhelp::TestDb;
use prw_types::claim::{Claim, Holder};
use serde_json::{json, Value};

use super::Began;
use crate::prs::TicketPrs;
use crate::view::golden::{open, sprint, Ticket, World};

fn backlog(key: &str) -> Ticket<'_> {
    Ticket {
        sprint: Value::Null,
        ..open(key)
    }
}

fn keep_session(world: &mut World, key: &str, kind: Kind, state: Session) {
    let session = Record {
        kind,
        key: prw_sessions::SessionKey::parse(key),
        ..Record::new(format!("{key}-orders-{}", kind.word()).parse().unwrap())
    };
    Record::claim(&mut world.conn, &session, false).unwrap();
    Record::set_state(&mut world.conn, &session.id, state).unwrap();
}

fn teammates_pr() -> Picture {
    Picture {
        mine: false,
        author: "ana".into(),
        ..Picture::default()
    }
}

fn merged_pr() -> Picture {
    Picture {
        mine: true,
        merged: true,
        ..Picture::default()
    }
}

fn holds(rows: &[TicketRow], key: &str) -> bool {
    rows.iter()
        .any(|row| row.key == key || holds(&row.subtasks, key))
}

fn has(group: &TicketGroup, key: &str) -> bool {
    holds(&group.rows, key) || group.sprints.iter().any(|inner| has(inner, key))
}

fn group_of<'a>(shown: &'a Tickets, key: &str) -> &'a str {
    let mut found = shown.groups.iter().filter(|group| has(group, key));
    let first = found.next().map_or("", |group| group.id.as_str());
    assert!(found.next().is_none(), "{key} is drawn twice");
    first
}

#[test]
fn a_to_do_ticket_with_your_open_pr_in_a_future_sprint_is_started() {
    let mut world = World::new("began-pr");
    world.keep(&[Ticket {
        sprint: sprint(3, "future"),
        ..open("SHOP-1")
    }
    .row()]);
    world.pr("orders#1", "SHOP-1");

    assert_eq!(group_of(&world.typed(), "SHOP-1"), "started");
}

#[test]
fn a_to_do_ticket_that_builds_in_the_backlog_is_started() {
    let mut world = World::new("began-build");
    world.keep(&[backlog("SHOP-1").row()]);
    world.step("SHOP-1", "plan", "session:p");
    world.step("SHOP-1", "written", "session:p");
    world.step("SHOP-1", "build_it", "you");

    assert_eq!(group_of(&world.typed(), "SHOP-1"), "started");
}

#[test]
fn a_to_do_ticket_is_started_by_a_session_only_while_it_lives() {
    let kinds = [Kind::Plan, Kind::Build, Kind::Local, Kind::Mine];
    for (state, group) in [(Session::Working, "started"), (Session::Ended, "backlog")] {
        for kind in kinds {
            let mut world = World::new(&format!("began-{}-{group}", kind.word()));
            world.keep(&[backlog("SHOP-1").row()]);
            keep_session(&mut world, "SHOP-1", kind, state);

            assert_eq!(group_of(&world.typed(), "SHOP-1"), group, "{kind:?}");
        }
    }
}

#[test]
fn a_delivered_ticket_that_jira_put_back_to_to_do_stays_in_the_backlog() {
    let mut world = World::new("began-put-back");
    world.keep(&[backlog("SHOP-1").row()]);
    keep_session(&mut world, "SHOP-1", Kind::Build, Session::Ended);
    world.picture("orders#1", "SHOP-1", merged_pr());
    for (event, by) in [
        ("plan", "session:p"),
        ("pr_opened", "check"),
        ("merged", "check"),
        ("delivered", "check"),
        ("in_jira", "check"),
    ] {
        world.step("SHOP-1", event, by);
    }

    assert_eq!(group_of(&world.typed(), "SHOP-1"), "backlog");
}

#[test]
fn a_ticket_you_claimed_is_started_without_a_step() {
    let mut world = World::new("began-claim");
    world.keep(&[backlog("SHOP-1").row()]);
    let claim = Claim {
        holder: Holder::Own {
            by: "me".into(),
            why: "by hand".into(),
        },
        at: "2026-11-23T01:00:00Z".into(),
    };
    Keep::on(&world.conn)
        .note_put(claimed::NOTE, "SHOP-1", &claim.note().to_string())
        .unwrap();

    assert_eq!(group_of(&world.typed(), "SHOP-1"), "started");
}

#[test]
fn a_ticket_left_to_a_teammates_pr_stays_in_the_backlog() {
    let mut world = World::new("began-teammate");
    world.keep(&[backlog("SHOP-1").row()]);
    world.step("SHOP-1", "wait", "app");
    world.step("SHOP-1", "on_it", "check");
    world.picture("orders#1", "SHOP-1", teammates_pr());

    assert_eq!(group_of(&world.typed(), "SHOP-1"), "backlog");
}

#[test]
fn a_failed_read_of_the_sessions_moves_no_ticket() {
    let mut world = World::new("began-unread");
    world.keep(&[backlog("SHOP-1").row()]);
    TestDb::rename_table(&world.dir.db(), "sessions", "sessions_gone").unwrap();

    assert_eq!(group_of(&world.typed(), "SHOP-1"), "backlog");
    let (_, logged) = log::captured(|| {
        Began::read(&world.conn, &TicketPrs::default(), &HashMap::new()).keys(&[])
    });
    assert_eq!(logged.len(), 1, "{logged:?}");
    assert!(logged[0].contains("no such table"), "{logged:?}");
}

#[test]
fn a_to_do_ticket_without_your_work_stays_in_the_backlog() {
    let mut world = World::new("began-not");
    let keys = ["SHOP-1", "SHOP-2", "SHOP-3", "SHOP-4"];
    world.keep(&keys.map(|key| backlog(key).row()));
    world.picture("orders#1", "SHOP-1", teammates_pr());
    Keep::on(&world.conn)
        .note_put(
            "ticket-branches",
            "all",
            &json!({"SHOP-2": ["orders: SHOP-2-gift-flag"]}).to_string(),
        )
        .unwrap();
    world.step("SHOP-3", "wait", "app");
    world.picture("orders#4", "SHOP-4", merged_pr());

    let shown = world.typed();

    assert_eq!(keys.map(|key| group_of(&shown, key)), ["backlog"; 4]);
}

#[test]
fn a_story_is_started_by_the_pr_of_your_subtask_and_not_by_someone_elses() {
    for (mine, group) in [(true, "started"), (false, "backlog")] {
        let mut world = World::new(&format!("began-story-{mine}"));
        world.keep(&[
            backlog("SHOP-1").row(),
            Ticket {
                parent: Some("SHOP-1"),
                mine,
                ..backlog("SHOP-2")
            }
            .row(),
            Ticket {
                parent: Some("SHOP-1"),
                ..backlog("SHOP-3")
            }
            .row(),
        ]);
        world.pr("orders#2", "SHOP-2");

        let shown = world.typed();

        assert_eq!(
            ["SHOP-1", "SHOP-2", "SHOP-3"].map(|key| group_of(&shown, key)),
            [group; 3],
            "the subtask is yours: {mine}"
        );
    }
}

#[test]
fn your_open_pr_moves_no_ticket_out_of_the_active_sprint_or_its_past_one() {
    let mut world = World::new("began-placed");
    let mut done = Ticket {
        status: "Closed",
        category: "done",
        ..backlog("SHOP-2")
    }
    .row();
    done["past"] = sprint(1, "closed");
    world.keep(&[open("SHOP-1").row(), done]);
    world.pr("orders#1", "SHOP-1");
    world.pr("orders#2", "SHOP-2");

    let shown = world.typed();

    assert_eq!(group_of(&shown, "SHOP-1"), "active:2");
    assert_eq!(group_of(&shown, "SHOP-2"), "past:1");
}
