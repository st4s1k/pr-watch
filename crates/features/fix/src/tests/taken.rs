use super::*;
use crate::world::{picture, World, KEY, NOW};
use prw_pr::autofix::TAKEN;
use prw_pr::engine::PR;
use prw_pr::picture::Picture;
use prw_store::keep;
use std::sync::Arc;

#[test]
fn a_taken_ticket_refuses_old_session_words_with_is_taken() {
    let mut world = World::new("taken-ticket");
    let pic = Picture {
        ticket: "ORD-5".parse().ok(),
        ..picture()
    };
    keep::Keep::on(&world.conn)
        .put_picture(PR, KEY, NOW, &serde_json::to_string(&pic).unwrap())
        .unwrap();
    keep::Keep::on(&world.conn)
        .note_put(TAKEN, "ORD-5", &NOW.to_string())
        .unwrap();

    let pr: PrKey = KEY.parse().unwrap();
    std::env::remove_var("PR_WATCH_BACKGROUND");
    let err = Taken(&pr).refuse_yours(&world.ctx(NOW)).unwrap_err();
    assert!(err.line.contains("is taken"), "{}", err.line);

    let mine = Record {
        kind: Kind::Mine,
        key: prw_sessions::SessionKey::parse("ORD-5"),
        state: "working".into(),
        ..Record::new("ORD-5-orders".parse().unwrap())
    };
    Record::claim(&mut world.conn, &mine, false).unwrap();
    std::env::set_var("PR_WATCH_BACKGROUND", mine.id.as_str());
    let err_mine = Taken(&pr).refuse_yours(&world.ctx(NOW)).unwrap_err();
    assert!(err_mine.line.contains("is taken"), "{}", err_mine.line);

    let conflict = Record {
        kind: prw_core::session::Kind::Conflict,
        key: prw_sessions::SessionKey::parse("ORD-5"),
        pr: KEY.into(),
        state: "working".into(),
        ..Record::new("ORD-5-orders-167-conflict".parse().unwrap())
    };
    Record::claim(&mut world.conn, &conflict, false).unwrap();
    std::env::set_var("PR_WATCH_BACKGROUND", conflict.id.as_str());
    Taken(&pr).refuse_yours(&world.ctx(NOW)).unwrap();
    std::env::remove_var("PR_WATCH_BACKGROUND");
}

#[test]
fn a_fix_session_whose_record_cannot_be_read_hears_why_and_not_that_the_pr_is_taken() {
    let mut world = World::new("taken-unread");
    let pic = Picture {
        ticket: "ORD-5".parse().ok(),
        ..picture()
    };
    keep::Keep::on(&world.conn)
        .put_picture(PR, KEY, NOW, &serde_json::to_string(&pic).unwrap())
        .unwrap();
    keep::Keep::on(&world.conn)
        .note_put(TAKEN, "ORD-5", &NOW.to_string())
        .unwrap();
    let fix = Record {
        kind: Kind::Fix,
        key: prw_sessions::SessionKey::parse("ORD-5"),
        pr: KEY.into(),
        state: "working".into(),
        ..Record::new("ORD-5-orders-167-fix".parse().unwrap())
    };
    Record::claim(&mut world.conn, &fix, false).unwrap();
    let pr: PrKey = KEY.parse().unwrap();
    std::env::set_var("PR_WATCH_BACKGROUND", fix.id.as_str());
    Taken(&pr).refuse_yours(&world.ctx(NOW)).unwrap();
    let db = world.state_dir.db();
    prw_store::testhelp::TestDb::rename_table(&db, "sessions", "sessions_gone").unwrap();

    let err = Taken(&pr).refuse_yours(&world.ctx(NOW)).unwrap_err();

    std::env::remove_var("PR_WATCH_BACKGROUND");
    assert!(
        !err.line.contains("is taken") && err.line.contains("no such table: sessions"),
        "{}",
        err.line
    );
}

#[test]
fn claiming_a_subtask_after_its_story_was_taken_allows_its_pr_words() {
    let mut world = World::new("taken-story-subtask");
    prw_store::claimed::Claims(&world.conn)
        .keep_read(Arc::new(serde_json::json!({
            "rows": [
                {"key": "STORY-1", "subtask": false},
                {"key": "SUB-2", "subtask": true, "parent": {"key": "STORY-1"}},
                {"key": "SUB-3", "subtask": true, "parent": {"key": "STORY-1"}}
            ]
        })))
        .unwrap();

    for (pr_key, ticket) in [("orders#206", "SUB-2"), ("orders#207", "SUB-3")] {
        let pic = Picture {
            ticket: ticket.parse().ok(),
            ..picture()
        };
        keep::Keep::on(&world.conn)
            .put_picture(PR, pr_key, NOW, &serde_json::to_string(&pic).unwrap())
            .unwrap();
    }

    keep::Keep::on(&world.conn)
        .note_put(TAKEN, "STORY-1", &NOW.to_string())
        .unwrap();
    keep::Keep::on(&world.conn)
        .note_put(TAKEN, "orders#207", &NOW.to_string())
        .unwrap();

    let claim = prw_types::claim::Claim {
        holder: prw_types::claim::Holder::Session("ORD-734-orders".into()),
        at: "2026-11-23T01:00:00Z".into(),
    };
    keep::Keep::on(&world.conn)
        .note_put(prw_store::claimed::NOTE, "SUB-2", &claim.note().to_string())
        .unwrap();

    std::env::remove_var("PR_WATCH_BACKGROUND");
    let sub_2: prw_types::TicketKey = "SUB-2".parse().unwrap();
    let sub_3: prw_types::TicketKey = "SUB-3".parse().unwrap();
    assert!(!prw_pr::autofix::FixOwner::took_ticket(
        &world.conn,
        Some(&sub_2)
    ));
    Taken(&"orders#206".parse().unwrap())
        .refuse_yours(&world.ctx(NOW))
        .unwrap();

    assert!(prw_pr::autofix::FixOwner::took_ticket(
        &world.conn,
        Some(&sub_3)
    ));
    let err = Taken(&"orders#207".parse().unwrap())
        .refuse_yours(&world.ctx(NOW))
        .unwrap_err();
    assert!(err.line.contains("is taken"), "{}", err.line);
}
