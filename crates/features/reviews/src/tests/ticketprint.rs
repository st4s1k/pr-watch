use super::*;
use crate::sessionworld::{World, KEY};
use prw_core::jira::ticket::{Person, Ticket};
use prw_core::ticketboard::{BatchItem, MockTicketBoard};
use prw_pr::picture::Picture;

#[test]
fn ticketprint_shell_takes_finishes_and_watches_edits_once() {
    let mut world = World::new("print-edited");
    world.picture(&Picture {
        key: KEY.into(),
        head: "abc1230".parse().ok(),
        ticket: Some("ORD-5".parse().unwrap()),
        ..Picture::default()
    });
    let mut seq = mockall::Sequence::new();
    let mut board = MockTicketBoard::new();
    board.expect_me().returning(|| {
        Ok(Person {
            account_id: "me-id".parse().ok(),
            ..Person::default()
        })
    });
    board
        .expect_read_tickets()
        .times(1)
        .in_sequence(&mut seq)
        .withf(|_, scope| *scope == TicketScope::Print)
        .returning(|_, _| {
            vec![BatchItem {
                key: "ORD-5".parse().unwrap(),
                result: Ok(Some(Ticket {
                    summary: "Add the thing".into(),
                    description: Value::Null,
                    comment_total: Some(0),
                    ..Ticket::stub("ORD-5".parse().unwrap())
                })),
            }]
        });
    board
        .expect_read_tickets()
        .times(1)
        .in_sequence(&mut seq)
        .withf(|_, scope| *scope == TicketScope::Print)
        .returning(|_, _| {
            vec![BatchItem {
                key: "ORD-5".parse().unwrap(),
                result: Ok(Some(Ticket {
                    summary: "Add the thing, with a flag".into(),
                    description: Value::Null,
                    comment_total: Some(0),
                    ..Ticket::stub("ORD-5".parse().unwrap())
                })),
            }]
        });
    world.ctx(|_, _, _, ctx| {
        TicketPrint::of(Some(&board))
            .take(ctx, KEY, "ORD-5", false)
            .unwrap();
        TicketPrint::finish(ctx, KEY).unwrap();
        PrivateHead::set(ctx.conn, KEY, "abc1230").unwrap();
    });
    world.ctx(|_, _, _, ctx| TicketPrint::of(Some(&board)).watch(ctx).unwrap());
    assert_eq!(
        TicketPrint::marked(&world.conn, KEY).as_deref(),
        Some("ORD-5 edited")
    );
    assert_eq!(PrivateHead::get(&world.conn, KEY).unwrap(), None);
    world.ctx(|_, _, _, ctx| TicketPrint::of(Some(&board)).watch(ctx).unwrap());
    assert_eq!(
        TicketPrint::marked(&world.conn, KEY).as_deref(),
        Some("ORD-5 edited")
    );
}
