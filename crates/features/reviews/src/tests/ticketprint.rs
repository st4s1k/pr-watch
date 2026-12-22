use super::*;
use crate::sessionworld::{World, KEY};
use prw_core::jira::ticket::{Person, Ticket};
use prw_core::jira::Fail;
use prw_core::ticketboard::{BatchItem, MockTicketBoard};
use prw_pr::picture::Picture;
use std::collections::HashMap;

fn mock_board() -> MockTicketBoard {
    MockTicketBoard::new()
}

#[test]
fn ticketprint_skips_403_keys_and_keeps_the_rest_of_the_batch() {
    let mut board = mock_board();
    board.expect_read_tickets().returning(|_, _| {
        vec![
            BatchItem {
                key: "ORD-5".parse().unwrap(),
                result: Err(Fail::Failed {
                    status: Some(403),
                    line: "HTTP 403: forbidden".into(),
                }),
            },
            BatchItem {
                key: "ORD-6".parse().unwrap(),
                result: Ok(Some(Ticket {
                    summary: "Readable".into(),
                    description: Value::Null,
                    comment_total: Some(0),
                    ..Ticket::stub("ORD-6".parse().unwrap())
                })),
            },
        ]
    });
    let world = World::new("print-403");
    let own = OwnComments::of(&world.conn, "me-id");
    let keys = vec!["ORD-5".parse().unwrap(), "ORD-6".parse().unwrap()];
    let prints = TicketPrint::prints(&board, &keys, &own).unwrap();
    assert!(!prints.contains_key("ORD-5"));
    assert!(prints.contains_key("ORD-6"));
}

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
    let mut board = mock_board();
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

#[test]
fn ticket_print_skips_unchanged_updated_and_reads_only_moved_key() {
    use std::collections::HashMap;

    let mut world = World::new("print-updated-gate");
    let other_key = "acme/orders#2";
    for (pr_key, ticket_key) in [(KEY, "ACME-12"), (other_key, "ACME-13")] {
        world.picture(&Picture {
            key: pr_key.into(),
            head: "abc1230".parse().ok(),
            ticket: Some(ticket_key.parse().unwrap()),
            ..Picture::default()
        });
    }

    let make_ticket = |key: &str, summary: &str| Ticket {
        summary: summary.into(),
        description: Value::Null,
        comment_total: Some(0),
        ..Ticket::stub(key.parse().unwrap())
    };

    let mut take_board = MockTicketBoard::default();
    take_board.expect_me().returning(|| {
        Ok(Person {
            account_id: "me-id".parse().ok(),
            ..Person::default()
        })
    });
    take_board
        .expect_read_tickets()
        .times(2)
        .returning(move |keys, _| {
            keys.iter()
                .map(|key| BatchItem {
                    key: key.clone(),
                    result: Ok(Some(make_ticket(key.as_str(), "Initial summary"))),
                })
                .collect()
        });
    world.ctx(|_, _, _, ctx| {
        for (pr_key, ticket_key) in [(KEY, "ACME-12"), (other_key, "ACME-13")] {
            TicketPrint::of(Some(&take_board))
                .take(ctx, pr_key, ticket_key, false)
                .unwrap();
            TicketPrint::finish(ctx, pr_key).unwrap();
            PrivateHead::set(ctx.conn, pr_key, "abc1230").unwrap();
        }
    });

    let round1 = RoundUpdated::new();
    round1.set(HashMap::from([
        ("ACME-12".to_string(), "2026-12-19T10:00:00Z".to_string()),
        ("ACME-13".to_string(), "2026-12-19T10:00:00Z".to_string()),
    ]));
    let mut board1 = MockTicketBoard::default();
    board1.expect_me().returning(|| {
        Ok(Person {
            account_id: "me-id".parse().ok(),
            ..Person::default()
        })
    });
    board1
        .expect_read_tickets()
        .times(1)
        .returning(move |keys, _| {
            keys.iter()
                .map(|key| BatchItem {
                    key: key.clone(),
                    result: Ok(Some(make_ticket(key.as_str(), "Initial summary"))),
                })
                .collect()
        });
    world.ctx(|_, _, _, ctx| {
        TicketPrint::of(Some(&board1))
            .with_updated(Some(&round1))
            .watch(ctx)
            .unwrap();
    });
    assert_eq!(TicketPrint::marked(&world.conn, KEY), None);
    assert_eq!(TicketPrint::marked(&world.conn, other_key), None);

    let mut board2 = MockTicketBoard::default();
    board2.expect_read_tickets().times(0);
    world.ctx(|_, _, _, ctx| {
        TicketPrint::of(Some(&board2))
            .with_updated(Some(&round1))
            .watch(ctx)
            .unwrap();
    });

    let round3 = RoundUpdated::new();
    round3.set(HashMap::from([
        ("ACME-12".to_string(), "2026-12-19T11:00:00Z".to_string()),
        ("ACME-13".to_string(), "2026-12-19T10:00:00Z".to_string()),
    ]));
    let mut board3 = MockTicketBoard::default();
    board3.expect_me().returning(|| {
        Ok(Person {
            account_id: "me-id".parse().ok(),
            ..Person::default()
        })
    });
    board3
        .expect_read_tickets()
        .times(1)
        .withf(|keys, scope| {
            *scope == TicketScope::Print && keys.len() == 1 && keys[0].as_str() == "ACME-12"
        })
        .returning(move |keys, _| {
            keys.iter()
                .map(|key| BatchItem {
                    key: key.clone(),
                    result: Ok(Some(make_ticket(key.as_str(), "Edited summary"))),
                })
                .collect()
        });
    world.ctx(|_, _, _, ctx| {
        TicketPrint::of(Some(&board3))
            .with_updated(Some(&round3))
            .watch(ctx)
            .unwrap();
    });
    assert_eq!(
        TicketPrint::marked(&world.conn, KEY).as_deref(),
        Some("ACME-12 edited")
    );
    assert_eq!(TicketPrint::marked(&world.conn, other_key), None);
}

const TWIN: &str = "acme/orders#2";
const SHARED: &str = "ACME-12";
const HEAD: &str = "abc1230";

fn board_saying(summary: &'static str, reads: usize) -> MockTicketBoard {
    let mut board = mock_board();
    board.expect_me().returning(|| {
        Ok(Person {
            account_id: "me-id".parse().ok(),
            ..Person::default()
        })
    });
    board
        .expect_read_tickets()
        .times(reads)
        .withf(|keys, _| keys.len() == 1 && keys[0].as_str() == SHARED)
        .returning(move |_, _| {
            vec![BatchItem {
                key: SHARED.parse().unwrap(),
                result: Ok(Some(Ticket {
                    summary: summary.into(),
                    comment_total: Some(0),
                    ..Ticket::stub(SHARED.parse().unwrap())
                })),
            }]
        });
    board
}

fn review_starts(world: &mut World, key: &str) {
    let board = board_saying("Initial summary", 1);
    world.ctx(|_, _, _, ctx| {
        TicketPrint::of(Some(&board))
            .take(ctx, key, SHARED, false)
            .unwrap();
    });
}

fn review_ends(world: &mut World, key: &str) {
    world.ctx(|_, _, _, ctx| {
        PrivateHead::set(ctx.conn, key, HEAD).unwrap();
        TicketPrint::finish(ctx, key).unwrap();
    });
}

fn two_reviewed_prs_of_one_ticket(name: &str) -> World {
    let mut world = World::new(name);
    for key in [KEY, TWIN] {
        world.picture(&Picture {
            key: key.into(),
            head: HEAD.parse().ok(),
            ticket: Some(SHARED.parse().unwrap()),
            ..Picture::default()
        });
        review_starts(&mut world, key);
        review_ends(&mut world, key);
    }
    world
}

fn check(world: &mut World, stamp: &str, summary: &'static str, reads: usize) {
    let board = board_saying(summary, reads);
    let updated = RoundUpdated::new();
    updated.set(HashMap::from([(SHARED.into(), stamp.into())]));
    world.ctx(|_, _, _, ctx| {
        TicketPrint::of(Some(&board))
            .with_updated(Some(&updated))
            .watch(ctx)
            .unwrap();
    });
}

fn marks(world: &World) -> [Option<String>; 2] {
    [KEY, TWIN].map(|key| TicketPrint::marked(&world.conn, key))
}

#[test]
fn an_edit_during_one_prs_review_marks_that_pr_too_once_its_review_ends() {
    let mut world = two_reviewed_prs_of_one_ticket("print-twin-reviewing");
    review_starts(&mut world, KEY);
    PrivateHead::clear(&world.conn, KEY).unwrap();

    check(&mut world, "2026-12-19T11:00:00Z", "Edited summary", 1);
    assert_eq!(marks(&world), [None, Some("ACME-12 edited".into())]);

    review_ends(&mut world, KEY);
    check(&mut world, "2026-12-19T11:00:00Z", "Edited summary", 1);
    assert_eq!(
        marks(&world),
        [Some("ACME-12 edited".into()), Some("ACME-12 edited".into())]
    );
}

#[test]
fn an_edit_compared_with_the_old_print_during_a_review_is_compared_again_with_the_new_one() {
    let mut world = two_reviewed_prs_of_one_ticket("print-reviewed-again");
    review_starts(&mut world, KEY);

    check(&mut world, "2026-12-19T11:00:00Z", "Edited summary", 1);
    review_ends(&mut world, KEY);
    assert_eq!(TicketPrint::marked(&world.conn, KEY), None);

    check(&mut world, "2026-12-19T11:00:00Z", "Edited summary", 1);
    assert_eq!(
        TicketPrint::marked(&world.conn, KEY).as_deref(),
        Some("ACME-12 edited")
    );
}

#[test]
fn a_ticket_both_prs_were_compared_with_is_not_read_again() {
    let mut world = two_reviewed_prs_of_one_ticket("print-twin-quiet");
    check(&mut world, "2026-12-19T10:00:00Z", "Initial summary", 1);
    check(&mut world, "2026-12-19T10:00:00Z", "Initial summary", 0);
    assert_eq!(marks(&world), [None, None]);
}

#[test]
fn an_edit_two_due_prs_share_is_read_once_and_marks_both() {
    let mut world = two_reviewed_prs_of_one_ticket("print-twin-due");
    check(&mut world, "2026-12-19T10:00:00Z", "Initial summary", 1);
    check(&mut world, "2026-12-19T11:00:00Z", "Edited summary", 1);
    assert_eq!(
        marks(&world),
        [Some("ACME-12 edited".into()), Some("ACME-12 edited".into())]
    );
}
