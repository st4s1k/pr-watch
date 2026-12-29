use prw_core::githost::{MergedReview, Wrote};
use prw_pr::engine::Asked;
use prw_pr::picture::Picture;
use prw_pr::pr::Pr;
use prw_store::check::FailedRepo;
use prw_store::testhelp::TestDb;
use prw_types::prkey::PrKey;

use crate::world::{Mocks, World};

use super::*;

const TO_ASK: &str = "orders#100";
const TO_ASK_NEXT: &str = "orders#101";
const APPROVED: &str = "orders#167";
const NOON: i64 = 20_000 * 86_400 + 12 * 3600;

fn signed_in() -> Mocks {
    let mut mocks = Mocks::default();
    mocks
        .host
        .expect_login()
        .returning(|_| Ok("me".parse().unwrap()));
    mocks
}

fn merges_the_approved_one_once() -> Mocks {
    let mut mocks = signed_in();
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
    acted_with_cut(world, mocks, &[])
}

fn acted_with_cut(world: &mut World, mocks: &Mocks, cut_prs: &[PrKey]) -> Vec<String> {
    acted_after(world, mocks, &[], cut_prs)
}

fn acted_after(
    world: &mut World,
    mocks: &Mocks,
    failed: &[FailedRepo],
    cut_prs: &[PrKey],
) -> Vec<String> {
    let act = Act {
        parts: Some(mocks.merge()),
    };
    let mut found = Vec::new();
    let mut ctx = world.ctx(NOON);
    let mut round = ctx.round(&[], failed, &mut found);
    round.cut_prs = cut_prs;
    log::captured(|| act.run(&mut round)).1
}

#[test]
fn a_pr_that_cannot_be_read_stops_no_merge_of_another() {
    let mut world = World::new("act-unread");
    world.pr(TO_ASK, Pr::InReview, Picture::default());
    world.damage_picture(TO_ASK);
    world.pr(APPROVED, Pr::Merging, Picture::approved_at("a000167"));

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
    world.pr(APPROVED, Pr::Merging, Picture::approved_at("a000167"));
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

#[test]
fn a_pr_github_did_not_answer_for_at_this_check_asks_its_reviewer_at_the_next_one() {
    let mut world = World::new("act-ask-not-read");
    world.ticket_session("ORD-5");
    let to_ask = Picture {
        head: "a000100".parse().ok(),
        ticket: "ORD-5".parse().ok(),
        ..Picture::default()
    };
    world.pr(TO_ASK, Pr::InReview, to_ask);
    let mut mocks = signed_in();
    mocks.host.expect_merged_reviews().returning(|_, _| {
        Ok(vec![MergedReview {
            author: "carl".parse().ok(),
            reviewers: vec!["ann".parse().unwrap()],
        }])
    });
    mocks
        .host
        .expect_request_reviewers()
        .returning(|_, _, _| Wrote::Done(String::new()));
    let no_answer = FailedRepo {
        repo: "orders".into(),
        why: "no network".into(),
        network: true,
    };

    acted_with_cut(&mut world, &mocks, &[TO_ASK.parse().unwrap()]);
    assert_eq!(Asked::get(&world.conn, TO_ASK).unwrap(), None);
    acted_after(&mut world, &mocks, &[no_answer], &[]);
    assert_eq!(Asked::get(&world.conn, TO_ASK).unwrap(), None);

    acted(&mut world, &mocks);
    assert_eq!(
        Asked::get(&world.conn, TO_ASK).unwrap().as_deref(),
        Some("ann")
    );
}

const NOT_READ_WHOLE: &str = "orders#167: not merged at this check: it was not read whole";

fn says_it_was_not_read_whole(said: &[String]) -> usize {
    said.iter().filter(|line| *line == NOT_READ_WHOLE).count()
}

#[test]
fn an_approved_pr_not_read_whole_is_merged_at_the_next_check_that_reads_it() {
    let mut world = World::new("act-cut");
    world.pr(APPROVED, Pr::Merging, Picture::approved_at("a000167"));
    let mut mocks = signed_in();
    mocks.host.expect_merge().times(0);

    let said = acted_with_cut(&mut world, &mocks, &[APPROVED.parse().unwrap()]);

    assert_eq!(world.state(APPROVED), Pr::Merging);
    assert_eq!(says_it_was_not_read_whole(&said), 1, "{said:?}");

    let said = acted(&mut world, &merges_the_approved_one_once());

    assert_eq!(world.state(APPROVED), Pr::Merged);
    assert_eq!(says_it_was_not_read_whole(&said), 0, "{said:?}");
}

#[test]
fn a_pressed_pr_not_read_whole_holds_its_repo_as_one_nobody_pressed_does() {
    let mut world = World::new("act-cut-pressed");
    world.pr(APPROVED, Pr::Merging, Picture::approved_at("a000167"));
    world.enter(APPROVED, Pr::MergeRefused);
    assert!(Merge::again(&mut world.ctx(NOON), APPROVED).0);
    world.pr("orders#168", Pr::Merging, Picture::approved_at("a000168"));
    let mut mocks = signed_in();
    mocks.host.expect_merge().times(0);

    let said = acted_with_cut(&mut world, &mocks, &[APPROVED.parse().unwrap()]);

    assert_eq!(world.state(APPROVED), Pr::Merging);
    assert_eq!(world.state("orders#168"), Pr::Merging);
    assert_eq!(says_it_was_not_read_whole(&said), 1, "{said:?}");
}

#[test]
fn a_pr_not_read_whole_holds_only_the_merges_of_its_repo() {
    let mut world = World::new("act-cut-repo");
    world.watch(&["orders", "widgets"]);
    world.pr(APPROVED, Pr::Merging, Picture::approved_at("a000167"));
    world.pr("orders#168", Pr::Merging, Picture::approved_at("a000168"));
    world.pr("widgets#2", Pr::Merging, Picture::approved_at("a000002"));
    let mut mocks = signed_in();
    mocks
        .host
        .expect_merge()
        .withf(|repo, _, _, _| repo.repo.as_str() == "acme/widgets")
        .times(1)
        .returning(|_, _, _, _| Wrote::Done(String::new()));
    mocks
        .host
        .expect_fold_notes_after_merge()
        .returning(|_, _| Ok(()));

    let said = acted_with_cut(&mut world, &mocks, &[APPROVED.parse().unwrap()]);

    assert_eq!(world.state(APPROVED), Pr::Merging);
    assert_eq!(world.state("orders#168"), Pr::Merging);
    assert_eq!(world.state("widgets#2"), Pr::Merged);
    assert_eq!(says_it_was_not_read_whole(&said), 1, "{said:?}");
}

#[test]
fn act_syncs_merged_picture_into_round_found_in_the_same_round() {
    let mut world = World::new("act-sync-found");
    let mut pic = Picture::approved_at("a000167");
    pic.key = APPROVED.into();
    pic.mine = true;
    world.pr(APPROVED, Pr::Merging, pic.clone());
    let mocks = merges_the_approved_one_once();
    let act = Act {
        parts: Some(mocks.merge()),
    };
    let mut found = vec![pic];
    let mut ctx = world.ctx(NOON);
    let mut round = ctx.round(&[], &[], &mut found);

    act.run(&mut round);

    assert!(
        found[0].merged,
        "round.found picture must be marked merged in the same round"
    );
    assert_eq!(found[0].merged_by, "me");
    assert_eq!(found[0].merged_at, prw_types::clock::stamp(NOON));
}
