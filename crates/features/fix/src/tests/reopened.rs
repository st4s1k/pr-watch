use prw_core::session::Kind;
use prw_core::table::Who;
use prw_pr::item::ItemEvent;
use prw_pr::items::PrItem;
use prw_pr::picture::Picture;
use prw_pr::pr::Pr;
use prw_sessions::record::Record;
use prw_sessions::tell::Tell;
use prw_types::prkey::PrKey;
use prw_types::SessionId;

use crate::act::Act;
use crate::message::Open;
use crate::world::{Mocks, World, KEY, NOW};

fn startable(world: &World, starts: usize) -> Mocks {
    let pr: PrKey = KEY.parse().unwrap();
    let place = world.state_dir.pr_worktree(&pr);
    let clone = world.state_dir.checkouts().join(".repos").join("orders");
    std::fs::create_dir_all(place.join(".git")).unwrap();
    std::fs::create_dir_all(clone.join(".git")).unwrap();
    let mut mocks = Mocks::default();
    mocks.git.expect_rebasing().returning(|_| false);
    mocks.git.expect_rebasing_from().returning(|_| None);
    mocks.git.expect_fetch().returning(|_, _| Ok(()));
    mocks.git.expect_has_commit().returning(|_, _| true);
    mocks
        .git
        .expect_resolve()
        .returning(|_, _| "aaaa111".parse().ok());
    mocks
        .git
        .expect_head()
        .returning(|_| Ok("aaaa111".parse().unwrap()));
    mocks.git.expect_files().returning(|_, _| Ok(Vec::new()));
    mocks.git.expect_detach().returning(|_, _| Ok(()));
    mocks
        .sessions
        .expect_start()
        .times(starts)
        .returning(|_, _, _, _| Ok(()));
    mocks.sessions.expect_list().returning(Vec::new);
    mocks
        .sessions
        .expect_info()
        .returning(|_| Ok(serde_json::json!({})));
    mocks
}

fn checked(world: &mut World, mocks: &Mocks) {
    checked_at(world, mocks, NOW);
}

fn checked_at(world: &mut World, mocks: &Mocks, now: i64) {
    let state_dir = world.state_dir.clone();
    Act::each(&mut world.ctx(now), mocks.fixes(&state_dir)).unwrap();
}

fn fix_session(world: &mut World) {
    let id: SessionId = "fix-1".parse().unwrap();
    let record = Record {
        kind: Kind::Fix,
        pr: KEY.into(),
        host: Some(id.clone()),
        ..Record::new(id)
    };
    Record::claim(&mut world.conn, &record, false).unwrap();
    world
        .conn
        .write(|tx| {
            tx.exec(
                "UPDATE sessions SET state = 'idle', event_at = ?1 WHERE id = 'fix-1'",
                [prw_types::clock::now()],
            )
        })
        .unwrap();
}

#[test]
fn a_live_session_hears_of_a_finding_you_opened_again() {
    let picture = Picture {
        findings: 1,
        ..crate::world::picture()
    };
    let mut world = World::holding("reopened-live", Pr::Fixing, picture);
    world.auto_fix();
    world.found("f1");
    fix_session(&mut world);
    let mut first = startable(&world, 0);
    first
        .sessions
        .expect_send()
        .times(1)
        .returning(|_, _| Ok(()));
    checked(&mut world, &first);
    first.sessions.checkpoint();
    crate::items::Items::ack(&mut world.ctx(NOW), KEY, &["f1"]).unwrap();
    for event in [ItemEvent::MarkDone, ItemEvent::Reopen] {
        PrItem::of(KEY, "f1")
            .advance(&mut world.ctx(NOW), event, Who::You, "")
            .unwrap();
    }
    assert_eq!(world.item_state("f1"), "open");

    let mut again = startable(&world, 0);
    again
        .sessions
        .expect_send()
        .times(1)
        .returning(|_, _| Ok(()));
    for later in [60, 120, 180] {
        checked_at(&mut world, &again, NOW + later);
    }
}

#[test]
fn a_reopened_finding_acked_in_its_first_opening_is_reminded_when_not_answered() {
    let picture = Picture {
        findings: 1,
        ..crate::world::picture()
    };
    let mut world = World::holding("reopened-nudge", Pr::Fixing, picture);
    world.auto_fix();
    world.found("f1");
    fix_session(&mut world);

    let mut first = startable(&world, 0);
    first
        .sessions
        .expect_send()
        .times(1)
        .returning(|_, _| Ok(()));
    checked(&mut world, &first);
    first.sessions.checkpoint();
    crate::items::Items::ack(&mut world.ctx(NOW), KEY, &["f1"]).unwrap();

    for event in [ItemEvent::MarkDone, ItemEvent::Reopen] {
        PrItem::of(KEY, "f1")
            .advance(&mut world.ctx(NOW), event, Who::You, "")
            .unwrap();
    }

    let mut told = startable(&world, 0);
    told.sessions
        .expect_send()
        .times(1)
        .withf(|_, text| text.contains("Findings: f1"))
        .returning(|_, _| Ok(()));
    checked_at(&mut world, &told, NOW + 60);
    told.sessions.checkpoint();

    let mut nudged = startable(&world, 0);
    nudged
        .sessions
        .expect_send()
        .times(1)
        .withf(|_, text| text.contains("f1 waits for your answer") && !text.contains("f1@"))
        .returning(|_, _| Ok(()));
    checked_at(&mut world, &nudged, NOW + 3600);
    checked_at(&mut world, &nudged, NOW + 24 * 3600);
}

#[test]
fn first_opening_keeps_bare_id_so_existing_told_note_sends_nothing() {
    let picture = Picture {
        findings: 1,
        ..crate::world::picture()
    };
    let mut world = World::holding("reopened-first", Pr::Fixing, picture);
    world.auto_fix();
    world.found("f1");
    fix_session(&mut world);

    let pic = world.picture();
    let open = Open::read(&world.ctx(NOW), KEY, &pic).unwrap();
    assert_eq!(open.marks(), vec!["f1".to_string()]);
    assert_eq!(open.heard(), "f1");

    Tell::of("fix-1", KEY)
        .heard(&mut world.conn, "f1", NOW)
        .unwrap();
    let mut mocks = startable(&world, 0);
    mocks.sessions.expect_send().never();
    checked_at(&mut world, &mocks, NOW + 60);
}
