use prw_core::githost::Wrote;
use prw_pr::engine::Asked;
use prw_pr::picture::Picture;
use prw_pr::pr::Pr;
use prw_store::testhelp::TestDb;

use crate::world::{approved, Mocks, World};

use super::*;

const TO_ASK: &str = "orders#100";
const TO_ASK_NEXT: &str = "orders#101";
const APPROVED: &str = "orders#167";
const NOON: i64 = 20_000 * 86_400 + 12 * 3600;

fn merges_the_approved_one_once() -> Mocks {
    let mut mocks = Mocks::default();
    mocks
        .host
        .expect_login()
        .returning(|_| Ok("me".parse().unwrap()));
    mocks
        .host
        .expect_merge()
        .withf(|_, number, _, _| *number == prw_types::PrNumber::new(167))
        .times(1)
        .returning(|_, _, _, _| Wrote::Done(String::new()));
    mocks
        .host
        .expect_fold_notes_after_merge()
        .returning(|_, _| Ok(()));
    mocks
}

fn acted(world: &mut World, mocks: &Mocks) -> Vec<String> {
    let act = Act {
        parts: Some(mocks.merge()),
    };
    let mut found = Vec::new();
    let mut ctx = world.ctx(NOON);
    let mut round = ctx.round(&[], &[], &mut found);
    log::captured(|| act.run(&mut round)).1
}

#[test]
fn a_pr_that_cannot_be_read_stops_no_merge_of_another() {
    let mut world = World::new("act-unread");
    world.pr(TO_ASK, Pr::InReview, Picture::default());
    world.damage_picture(TO_ASK);
    world.pr(APPROVED, Pr::Merging, approved("a000167"));

    let said = acted(&mut world, &merges_the_approved_one_once());

    assert_eq!(world.state(APPROVED), Pr::Merged);
    let of_the_unread = said
        .iter()
        .filter(|line| line.starts_with(&format!("{TO_ASK}: ")))
        .count();
    assert_eq!(of_the_unread, 2, "reviewers and re-runs read it: {said:?}");
}

#[test]
fn a_database_error_ends_its_part_and_the_next_parts_still_run() {
    let mut world = World::new("act-store-error");
    world.ticket_session("ORD-5");
    for key in [TO_ASK, TO_ASK_NEXT] {
        let to_ask = Picture {
            head: "a000100".parse().ok(),
            ticket: "ORD-5".parse().ok(),
            ..Picture::default()
        };
        world.pr(key, Pr::InReview, to_ask);
    }
    world.pr(APPROVED, Pr::Merging, approved("a000167"));
    TestDb::refuse_inserts(&world.state_dir.db(), "serve", "the disk is full").unwrap();
    let mut mocks = merges_the_approved_one_once();
    mocks
        .host
        .expect_merged_reviews()
        .times(1)
        .returning(|_, _| Ok(Vec::new()));

    let said = acted(&mut world, &mocks);

    assert_eq!(world.state(APPROVED), Pr::Merged);
    assert_eq!(Asked::get(&world.conn, TO_ASK_NEXT).unwrap(), None);
    assert_eq!(said[0], "merge: reviewers: pr-watch.db: the disk is full");
}
