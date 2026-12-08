use super::*;
use crate::sessionworld::{World, KEY};
use prw_core::jira::ticket::{Person, Ticket};
use prw_core::ticketboard::{BatchItem, MockTicketBoard};
use prw_pr::picture::Picture;

fn reading(summary: &'static str) -> MockTicketBoard {
    let mut board = MockTicketBoard::new();
    board.expect_me().returning(|| {
        Ok(Person {
            account_id: "me-id".parse().ok(),
            ..Person::default()
        })
    });
    board
        .expect_read_tickets()
        .withf(|_, scope| *scope == TicketScope::Print)
        .returning(move |_, _| {
            vec![BatchItem {
                key: "ORD-5".parse().unwrap(),
                result: Ok(Some(Ticket {
                    summary: summary.into(),
                    description: Value::Null,
                    comment_total: Some(0),
                    ..Ticket::stub("ORD-5".parse().unwrap())
                })),
            }]
        });
    board
}

fn reviewed(name: &str, board: Option<&MockTicketBoard>) -> World {
    let mut world = World::new(name);
    world.picture(&Picture {
        key: KEY.into(),
        head: "abc1230".parse().ok(),
        ticket: Some("ORD-5".parse().unwrap()),
        ..Picture::default()
    });
    world.ctx(|_, _, _, ctx| {
        TicketPrint::of(board.map(|board| board as &dyn TicketBoard))
            .take(ctx, KEY, "ORD-5")
            .unwrap();
        keep::Keep::on(ctx.conn)
            .note_put(PRIVATE, KEY, "abc1230")
            .unwrap();
    });
    world
}

fn watch(world: &mut World, board: &MockTicketBoard) {
    world.ctx(|_, _, _, ctx| TicketPrint::of(Some(board)).watch(ctx).unwrap());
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
    watch(&mut world, &MockTicketBoard::new());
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
    watch(&mut world, &MockTicketBoard::new());
    assert_eq!(TicketPrint::marked(&world.conn, KEY), None);
}
