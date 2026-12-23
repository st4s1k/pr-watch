use prw_core::githost::{Why, Wrote};
use prw_core::session::ClientError;
use prw_pr::engine::{PrivateHead, APP_DRAFT};
use prw_pr::picture::{MergeFacts, Picture, PrFlags, Review};
use prw_pr::pr::Pr;
use prw_sessions::testhelp::TestSessions;
use prw_store::keep::Keep;
use prw_store::store::params;
use prw_types::SessionId;

use crate::world::{commented, picture, Mocks, World, KEY, NOW};

use super::*;

fn drafted(base: Picture) -> Picture {
    Picture {
        flags: PrFlags {
            draft: true,
            ..base.flags
        },
        ..base
    }
}

fn world(name: &str, state: Pr, marked: bool, card: Picture) -> World {
    let world = World::holding(name, state, drafted(card));
    PrivateHead::set(&world.conn, KEY, "aaaa111").unwrap();
    let kept = Keep::on(&world.conn);
    if marked {
        kept.note_put(APP_DRAFT, KEY, "1").unwrap();
    }
    world
}

fn run(world: &mut World, mocks: &Mocks) {
    let state_dir = world.state_dir.clone();
    DraftReady::run(&mut world.ctx(NOW), mocks.fixes(&state_dir)).unwrap();
}

fn mocks_with_ready(times: usize) -> Mocks {
    let mut mocks = Mocks::default();
    mocks
        .host
        .expect_ready()
        .times(times)
        .returning(|_, _| Wrote::Done(String::new()));
    mocks
}

#[test]
fn nothing_left_marks_the_draft_ready_once() {
    let mut world = world("ready-once", Pr::WaitsForApproval, true, picture());
    let mocks = mocks_with_ready(1);

    run(&mut world, &mocks);
    run(&mut world, &mocks);

    assert!(!world.picture().flags.draft);
    assert!(!world.picture().by_app());
}

#[test]
fn an_unreviewed_app_draft_with_auto_private_review_off_is_marked_ready() {
    let mut world = World::holding(
        "unreviewed-auto-off",
        Pr::WaitsForApproval,
        drafted(picture()),
    );
    Keep::on(&world.conn).note_put(APP_DRAFT, KEY, "1").unwrap();
    Keep::on(&world.conn)
        .put_switch(KEY, prw_store::keep::AUTO_REVIEW, false)
        .unwrap();

    run(&mut world, &mocks_with_ready(1));

    assert!(!world.picture().flags.draft);
    assert!(!world.picture().by_app());
}

#[test]
fn an_unreviewed_app_draft_waiting_for_auto_private_review_stays_draft() {
    let mut world = World::holding(
        "unreviewed-auto-on",
        Pr::WaitsForApproval,
        drafted(picture()),
    );
    Keep::on(&world.conn).note_put(APP_DRAFT, KEY, "1").unwrap();

    run(&mut world, &mocks_with_ready(0));

    assert!(world.picture().flags.draft);
    assert!(world.picture().by_app());
}

#[test]
fn an_approved_draft_is_marked_ready_though_its_merge_still_waits_for_that() {
    let approved = Picture {
        reviews: vec![Review {
            by: "ann".into(),
            state: "APPROVED".into(),
            head: "aaaa111".parse().ok(),
            by_a_person: true,
            ..Review::default()
        }],
        merge_facts: MergeFacts {
            review_decision: "APPROVED".into(),
            ..MergeFacts::default()
        },
        mine: true,
        ..picture()
    };
    let mut world = world("ready-approved", Pr::WaitsForApproval, true, approved);

    run(&mut world, &mocks_with_ready(1));

    assert!(!world.picture().flags.draft);
}

#[test]
fn an_open_finding_marks_nothing() {
    let mut world = world(
        "open-finding",
        Pr::WaitsForApproval,
        true,
        Picture {
            teammate_comments: 1,
            ..commented()
        },
    );

    run(&mut world, &mocks_with_ready(0));

    assert!(world.picture().flags.draft);
    assert!(world.picture().by_app());
}

#[test]
fn a_hand_draft_is_never_marked_ready() {
    let mut world = world("hand-draft", Pr::WaitsForApproval, false, picture());

    run(&mut world, &mocks_with_ready(0));

    assert!(world.picture().flags.draft);
}

#[test]
fn a_marked_draft_in_your_call_is_not_marked_ready() {
    let mut world = world("your-call", Pr::YourCall, true, picture());

    run(&mut world, &mocks_with_ready(0));

    assert!(world.picture().flags.draft);
    assert!(world.picture().by_app());
}

#[test]
fn a_refused_ready_keeps_the_mark_and_is_tried_again() {
    let mut world = world("refused", Pr::WaitsForApproval, true, picture());
    let mut mocks = Mocks::default();
    let mut tries = 0;
    mocks.host.expect_ready().times(2).returning(move |_, _| {
        tries += 1;
        if tries == 1 {
            Wrote::Refused(Why("not allowed".into()))
        } else {
            Wrote::Done(String::new())
        }
    });

    run(&mut world, &mocks);
    assert!(world.picture().flags.draft);
    assert!(world.picture().by_app());

    run(&mut world, &mocks);
    assert!(!world.picture().flags.draft);
}

#[test]
fn no_session_for_the_ready_word_is_no_error() {
    let mut world = world("no-session", Pr::WaitsForApproval, true, picture());

    run(&mut world, &mocks_with_ready(1));

    assert!(!still_marked(&world) && !ready_word_error(&world));
}

#[test]
fn a_mark_that_ended_by_hand_still_takes_the_ready_word_off() {
    let mut world = world("by-hand", Pr::WaitsForApproval, false, picture());
    let ready = Picture {
        key: KEY.into(),
        mine: true,
        ..picture()
    };
    Keep::on(&world.conn)
        .put_picture(
            prw_pr::engine::PR,
            KEY,
            NOW,
            &serde_json::to_string(&ready).unwrap(),
        )
        .unwrap();
    Keep::on(&world.conn)
        .note_put(prw_pr::engine::APP_READY, KEY, "1")
        .unwrap();

    run(&mut world, &mocks_with_ready(0));

    assert!(!still_marked(&world) && !ready_word_error(&world));
}

fn on_ticket(name: &str) -> World {
    let mut pic = picture();
    pic.ticket = Some("ORD-5".parse().unwrap());
    world(name, Pr::WaitsForApproval, true, pic)
}

fn ended_chat(world: &mut World, id: &str, began: i64) {
    let id: SessionId = id.parse().unwrap();
    let record = Record {
        kind: Kind::Chat,
        key: SessionKey::parse("ORD-5@orders"),
        state: "idle".into(),
        folder: world.folder.to_string_lossy().into(),
        conversation: Some("conv-1".parse().unwrap()),
        began,
        ..Record::new(id.clone())
    };
    Record::claim(&mut world.conn, &record, false).unwrap();
    Record::end_as(&mut world.conn, &id, "idle too long").unwrap();
    world
        .conn
        .write(|tx| {
            tx.exec(
                "UPDATE sessions SET began = ?2 WHERE id = ?1",
                params![id, began],
            )
        })
        .unwrap();
}

fn damaged(world: &mut World, change: &'static str) {
    let id: SessionId = "damaged".parse().unwrap();
    TestSessions::damaged_ended(&mut world.conn, &id).unwrap();
    world.conn.write(|tx| tx.exec(change, [id])).unwrap();
}

fn one_session_woken() -> Mocks {
    let mut mocks = mocks_with_ready(1);
    mocks
        .sessions
        .expect_info()
        .returning(|id| Err(ClientError::NotRunning(id.to_string())));
    mocks
        .sessions
        .expect_start()
        .times(1)
        .returning(|_, _, _, _| Ok(()));
    mocks.sessions.expect_send().returning(|_, _| Ok(()));
    mocks
}

fn is_woken(world: &World, id: &str) -> bool {
    let session = Record::get(&world.conn, &id.parse().unwrap());
    session.unwrap().unwrap().state != "ended"
}

#[test]
fn an_ended_ticket_session_is_resumed_with_the_ready_word() {
    let mut world = on_ticket("ended-session");
    ended_chat(&mut world, "ORD-5-orders-ticket-chat", NOW);

    run(&mut world, &one_session_woken());

    assert!(!ready_word_error(&world));
    assert!(is_woken(&world, "ORD-5-orders-ticket-chat"));
}

#[test]
fn a_damaged_session_that_is_not_the_prs_stops_no_ready_word() {
    for (name, change) in [
        (
            "damaged-other-ticket",
            "UPDATE sessions SET key = 'ORD-6' WHERE id = ?1",
        ),
        (
            "damaged-other-repo",
            "UPDATE sessions SET key = 'ORD-5@shop' WHERE id = ?1",
        ),
        (
            "damaged-other-kind",
            "UPDATE sessions SET key = 'ORD-5', kind = 'review', claude = x'00' WHERE id = ?1",
        ),
        (
            "damaged-no-key",
            "UPDATE sessions SET key = x'00', pr = '' WHERE id = ?1",
        ),
    ] {
        let mut world = on_ticket(name);
        ended_chat(&mut world, "ORD-5-orders-ticket-chat", NOW);
        damaged(&mut world, change);
        assert!(Record::all(&world.conn).is_err(), "{name}");

        run(&mut world, &one_session_woken());

        assert!(
            !still_marked(&world) && !ready_word_error(&world),
            "{name}: {:?}",
            Errors::list(&world.conn, true).unwrap()
        );
        assert!(is_woken(&world, "ORD-5-orders-ticket-chat"), "{name}");
    }
}

#[test]
fn a_damaged_session_of_the_prs_ticket_keeps_the_ready_word_and_is_named() {
    for (name, change) in [
        (
            "damaged-own-ticket",
            "UPDATE sessions SET key = 'ORD-5' WHERE id = ?1",
        ),
        (
            "damaged-own-chat",
            "UPDATE sessions SET key = 'ORD-5@orders', kind = 'chat', claude = x'00' WHERE id = ?1",
        ),
    ] {
        let mut world = on_ticket(name);
        ended_chat(&mut world, "ORD-5-orders-ticket-chat", NOW);
        damaged(&mut world, change);

        run(&mut world, &mocks_with_ready(1));

        assert!(still_marked(&world) && ready_word_error(&world), "{name}");
        let said = ready_word_said(&world);
        assert!(
            said.starts_with(&format!("{KEY}: the ready word was not sent: "))
                && said.contains("its session damaged could not be read"),
            "{said}"
        );
        assert!(!is_woken(&world, "ORD-5-orders-ticket-chat"), "{name}");
    }
}

#[test]
fn of_two_ended_sessions_the_one_begun_last_hears_the_ready_word_and_a_tie_goes_by_name() {
    for (name, a_began, b_began, woken) in [
        ("ended-newest", NOW - 10, NOW, "ORD-5-b"),
        ("ended-tie", NOW, NOW, "ORD-5-a"),
    ] {
        let mut world = on_ticket(name);
        ended_chat(&mut world, "ORD-5-b", b_began);
        ended_chat(&mut world, "ORD-5-a", a_began);

        run(&mut world, &one_session_woken());

        for id in ["ORD-5-a", "ORD-5-b"] {
            assert_eq!(is_woken(&world, id), id == woken, "{name}: {id}");
        }
    }
}

fn ready_marked(name: &str, state: Pr, session_state: &str) -> World {
    let mut pic = picture();
    pic.ticket = Some("ORD-5".parse().unwrap());
    let mut world = world(name, state, false, pic.clone());
    let ready = Picture {
        key: KEY.into(),
        mine: true,
        ..pic
    };
    Keep::on(&world.conn)
        .put_picture(
            prw_pr::engine::PR,
            KEY,
            NOW,
            &serde_json::to_string(&ready).unwrap(),
        )
        .unwrap();
    Keep::on(&world.conn)
        .note_put(prw_pr::engine::APP_READY, KEY, "1")
        .unwrap();
    let id: SessionId = "fix-orders-167".parse().unwrap();
    let record = Record {
        kind: Kind::Plan,
        event_at: prw_types::clock::now(),
        key: SessionKey::parse("ORD-5"),
        host: Some(id.clone()),
        state: session_state.into(),
        ..Record::new(id)
    };
    Record::claim(&mut world.conn, &record, false).unwrap();
    world
        .conn
        .write(|tx| tx.exec("UPDATE sessions SET state = ?1", params![session_state]))
        .unwrap();
    world
}

fn still_marked(world: &World) -> bool {
    Keep::on(&world.conn)
        .note_get(prw_pr::engine::APP_READY, KEY)
        .unwrap()
        .is_some()
}

fn ready_word_error(world: &World) -> bool {
    Errors::list(&world.conn, true)
        .unwrap()
        .iter()
        .any(|error| error.source == format!("ready-word:{KEY}") && !error.resolved())
}

#[test]
fn a_ready_word_that_failed_is_sent_at_the_next_check_and_its_error_clears() {
    let mut world = ready_marked("word-fails", Pr::WaitsForApproval, "idle");
    let mut mocks = Mocks::default();
    mocks
        .sessions
        .expect_info()
        .returning(|_| Ok(serde_json::json!({})));
    let mut tries = 0;
    mocks
        .sessions
        .expect_send()
        .times(2)
        .returning(move |host, _| {
            tries += 1;
            if tries == 1 {
                Err(ClientError::NotRunning(host.to_string()))
            } else {
                Ok(())
            }
        });

    run(&mut world, &mocks);
    assert!(still_marked(&world) && ready_word_error(&world));
    run(&mut world, &mocks);

    assert!(!still_marked(&world) && !ready_word_error(&world));
}

#[test]
fn a_ready_word_at_a_prompt_stays_marked_without_an_error_and_goes_once_after() {
    let mut world = ready_marked("word-prompt", Pr::WaitsForApproval, "waits_for_approval");
    let mut held = Mocks::default();
    held.sessions
        .expect_info()
        .returning(|_| Ok(serde_json::json!({})));
    held.sessions.expect_send().never();
    run(&mut world, &held);
    assert!(still_marked(&world) && !ready_word_error(&world));

    world
        .conn
        .write(|tx| {
            tx.exec(
                "UPDATE sessions SET state = 'idle', event_at = ?1",
                [prw_types::clock::now()],
            )
        })
        .unwrap();
    let mut after = Mocks::default();
    after
        .sessions
        .expect_info()
        .returning(|_| Ok(serde_json::json!({})));
    after
        .sessions
        .expect_send()
        .times(1)
        .returning(|_, _| Ok(()));
    run(&mut world, &after);
    run(&mut world, &after);

    assert!(!still_marked(&world));
}

#[test]
fn a_ready_word_for_a_pr_merged_meanwhile_is_dropped_and_not_sent() {
    let mut world = ready_marked("word-merged", Pr::Merging, "idle");
    world.enter(Pr::Merged, "merged");
    let mut mocks = Mocks::default();
    mocks.sessions.expect_send().never();

    run(&mut world, &mocks);

    assert!(!still_marked(&world) && !ready_word_error(&world));
}

fn one_word_sent() -> Mocks {
    let mut mocks = Mocks::default();
    mocks
        .sessions
        .expect_info()
        .returning(|_| Ok(serde_json::json!({})));
    mocks
        .sessions
        .expect_send()
        .times(1)
        .returning(|_, _| Ok(()));
    mocks
}

fn no_word_sent() -> Mocks {
    let mut mocks = Mocks::default();
    mocks.sessions.expect_send().never();
    mocks
}

fn ready_word_said(world: &World) -> String {
    Errors::list(&world.conn, true)
        .unwrap()
        .iter()
        .find(|error| error.source == format!("ready-word:{KEY}"))
        .unwrap()
        .message
        .clone()
}

fn set(world: &World, change: &'static str) {
    world.conn.write(|tx| tx.exec(change, [KEY])).unwrap();
}

#[test]
fn a_ready_word_whose_session_cannot_be_read_stays_and_is_sent_once_after() {
    let mut world = ready_marked("word-session-unread", Pr::WaitsForApproval, "idle");
    let db = world.state_dir.db();
    prw_store::testhelp::TestDb::rename_table(&db, "sessions", "sessions_gone").unwrap();

    run(&mut world, &no_word_sent());

    prw_store::testhelp::TestDb::rename_table(&db, "sessions_gone", "sessions").unwrap();
    assert!(still_marked(&world) && ready_word_error(&world));
    let said = ready_word_said(&world);
    assert!(
        said.starts_with(&format!("{KEY}: the ready word was not sent: "))
            && said.contains("no such table"),
        "{said}"
    );

    let mocks = one_word_sent();
    run(&mut world, &mocks);
    run(&mut world, &mocks);
    assert!(!still_marked(&world) && !ready_word_error(&world));
}

#[test]
fn a_ready_word_whose_pr_cannot_be_read_stays_and_is_sent_once_after() {
    for (name, table, unread, back) in [
        (
            "word-picture-unread",
            "pictures",
            "UPDATE pictures SET facts = '{' || facts WHERE key = ?1",
            "UPDATE pictures SET facts = substr(facts, 2) WHERE key = ?1",
        ),
        (
            "word-row-unread",
            "states",
            "UPDATE states SET state = state || '_gone' WHERE tbl = 'pr' AND key = ?1",
            "UPDATE states SET state = replace(state, '_gone', '') WHERE tbl = 'pr' AND key = ?1",
        ),
    ] {
        let mut world = ready_marked(name, Pr::WaitsForApproval, "idle");
        set(&world, unread);

        run(&mut world, &no_word_sent());

        assert!(
            still_marked(&world) && ready_word_error(&world),
            "{table} unread"
        );
        let said = ready_word_said(&world);
        assert!(
            said.starts_with(&format!("{KEY}: the ready word was not sent: ")),
            "{said}"
        );

        set(&world, back);
        let mocks = one_word_sent();
        run(&mut world, &mocks);
        assert!(
            !still_marked(&world) && !ready_word_error(&world),
            "{table} read again"
        );
    }
}

#[test]
fn a_ready_word_for_a_pr_that_is_a_draft_again_is_dropped_and_not_sent() {
    let mut world = ready_marked("word-draft-again", Pr::WaitsForApproval, "idle");
    let draft = drafted(world.picture());
    Keep::on(&world.conn)
        .put_picture(
            prw_pr::engine::PR,
            KEY,
            NOW,
            &serde_json::to_string(&draft).unwrap(),
        )
        .unwrap();

    run(&mut world, &no_word_sent());

    assert!(!still_marked(&world) && !ready_word_error(&world));
}
