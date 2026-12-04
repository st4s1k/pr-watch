use super::*;
use crate::sessionworld::{World, KEY};
use prw_core::jirarest::MockJiraRest;
use prw_pr::picture::Picture;

fn reading(summary: &'static str) -> MockJiraRest {
    let mut jira = MockJiraRest::new();
    jira.expect_get()
        .withf(|path| path == "/rest/api/3/myself")
        .returning(|_| Ok(json!({"accountId": "me-id"})));
    jira.expect_search().returning(move |_| {
        Ok(json!({"issues": [{"key": "ORD-5", "fields": {
            "summary": summary, "description": null,
            "comment": {"comments": [], "total": 0}, "issuetype": {"subtask": false}}}]}))
    });
    jira
}

fn reviewed(name: &str, jira: Option<&MockJiraRest>) -> World {
    let mut world = World::new(name);
    world.picture(&Picture {
        key: KEY.into(),
        head: "abc123".into(),
        ticket: "ORD-5".into(),
        ..Picture::default()
    });
    world.ctx(|_, _, _, ctx| {
        TicketPrint::of(jira.map(|jira| jira as &dyn JiraRest))
            .take(ctx, KEY, "ORD-5")
            .unwrap();
        keep::Keep::on(ctx.conn)
            .note_put(PRIVATE, KEY, "abc123")
            .unwrap();
    });
    world
}

fn watch(world: &mut World, jira: &MockJiraRest) {
    world.ctx(|_, _, _, ctx| TicketPrint::of(Some(jira)).watch(ctx).unwrap());
}

#[test]
fn a_ticket_edited_after_the_review_marks_it_once() {
    let mut world = reviewed("print-edited", Some(&reading("Add the thing")));
    watch(&mut world, &reading("Add the thing, with a flag"));
    assert_eq!(
        TicketPrint::marked(&world.conn, KEY).as_deref(),
        Some("ORD-5 edited")
    );
    assert_eq!(
        keep::Keep::on(&world.conn).note_get(PRIVATE, KEY).unwrap(),
        None
    );
    watch(&mut world, &MockJiraRest::new());
    assert_eq!(
        TicketPrint::marked(&world.conn, KEY).as_deref(),
        Some("ORD-5 edited")
    );
}

#[test]
fn a_ticket_as_it_was_read_marks_nothing() {
    let mut world = reviewed("print-same", Some(&reading("Add the thing")));
    watch(&mut world, &reading("Add the thing"));
    assert_eq!(TicketPrint::marked(&world.conn, KEY), None);
}

#[test]
fn with_no_jira_the_review_keeps_no_print_and_reads_nothing_later() {
    let mut world = reviewed("print-no-jira", None);
    watch(&mut world, &MockJiraRest::new());
    assert_eq!(TicketPrint::marked(&world.conn, KEY), None);
}
