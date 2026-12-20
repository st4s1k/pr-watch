use prw_core::githost::{MergeMethod, MockGitHost, Wrote};
use prw_pr::picture::{MergeFacts, Picture, Review};
use prw_pr::pr::Pr;

use crate::world::World;

use super::*;

const KEY: &str = "orders#167";
const DAY_BEGAN: i64 = 20_000 * 86_400;
const NOON: i64 = DAY_BEGAN + 12 * 3600;

fn approved(head: &str) -> Picture {
    Picture {
        head: head.parse().ok(),
        base: "main".into(),
        main: "main".into(),
        approvals: 1,
        reviews: vec![
            Review {
                mine: true,
                head: head.parse().ok(),
                ..Default::default()
            },
            Review {
                by: "ann".into(),
                state: "APPROVED".into(),
                head: head.parse().ok(),
                by_a_person: true,
                ..Default::default()
            },
        ],
        merge_facts: MergeFacts {
            review_decision: "APPROVED".into(),
            ..Default::default()
        },
        ..Picture::default()
    }
}

fn host() -> MockGitHost {
    let mut host = MockGitHost::new();
    host.expect_login().returning(|_| Ok("me".parse().unwrap()));
    host
}

#[test]
fn merge_shell_merges_once_and_again_moves_refused_to_merging() {
    let mut world = World::new("merged-shell");
    world.pr(KEY, Pr::Merging, approved("a000167"));
    let mut host = host();
    host.expect_merge()
        .withf(|repo, number, method, head| {
            repo.repo.as_str() == "acme/orders"
                && *number == prw_types::PrNumber::new(167)
                && *method == MergeMethod::Squash
                && head.as_str() == "a000167"
        })
        .times(1)
        .returning(|_, _, _, _| Wrote::Done(String::new()));
    host.expect_fold_notes_after_merge()
        .withf(|_, number| *number == prw_types::PrNumber::new(167))
        .times(1)
        .returning(|_, _| Ok(()));
    Merge::of(&host).run(&mut world.ctx(NOON), &[]).unwrap();
    Merge::of(&host).run(&mut world.ctx(NOON), &[]).unwrap();
    assert_eq!(world.state(KEY), Pr::Merged);

    let next = "orders#168";
    world.pr(next, Pr::Merging, approved("a000168"));
    world.enter(next, Pr::MergeRefused);
    let (first, _) = Merge::again(&mut world.ctx(NOON), next);
    assert!(first);
    assert_eq!(world.state(next), Pr::Merging);
    let (second, _) = Merge::again(&mut world.ctx(NOON), next);
    assert!(!second);
}

#[test]
fn a_pause_saved_through_a_second_db_mid_step_stops_a_merge() {
    let mut world = World::new("pause-mid-step");
    world.pr(KEY, Pr::Merging, approved("a000167"));
    let mut second = prw_store::store::open(&world.state_dir.db()).unwrap();
    let mut host = host();
    host.expect_merge().times(0);

    let mut ctx = world.ctx(NOON);
    prw_store::store::Db::read_step_in(
        &mut ctx,
        |ctx| ctx.conn,
        |ctx| {
            let _ = prw_pr::request::PullRequest::read(ctx, KEY).unwrap();
            prw_store::door::ParkedLine {
                tbl: prw_pr::engine::PR,
                key: KEY,
                line: "paused by you",
            }
            .park(&mut second)
            .unwrap();
            Merge::of(&host).run(ctx, &[]).unwrap();
        },
    );
}

#[test]
fn a_merge_during_a_github_pause_waits_without_counting_a_refusal() {
    let mut world = World::new("merge-paused");
    world.pr(KEY, Pr::Merging, approved("a000167"));
    let mut host = host();
    host.expect_merge().times(1).returning(|_, _, _, _| {
        Wrote::Unreached(prw_core::githost::Why(
            "GitHub asks for a pause until 2026-12-17T14:41:00Z".into(),
        ))
    });
    let Err(err) = Merge::of(&host).one(&mut world.ctx(NOON), KEY, &[]) else {
        panic!("paused merge waits");
    };
    assert_eq!(
        err.to_string(),
        "not merged, GitHub did not answer: GitHub asks for a pause until 2026-12-17T14:41:00Z"
    );
    assert_eq!(world.state(KEY), Pr::Merging);
    assert!(Refusal::of(&world.conn, KEY).unwrap().is_none());
}

#[test]
fn picture_moved_in_push_is_seen_by_merge_in_the_same_round() {
    let mut world = World::new("moved-same-round");
    world.pr(KEY, Pr::Merging, approved("a000167"));
    let new_head: prw_types::CommitSha = "b000167".parse().unwrap();

    let mut ctx = world.ctx(NOON);
    let _ = ctx.picture(KEY).unwrap();
    let mut found = Vec::new();
    let mut round = ctx.round(&[], &[], &mut found);
    {
        let mut push_ctx = prw_pr::engine::Ctx::of(&mut round);
        Picture::moved(&mut push_ctx, KEY, &new_head, false).unwrap();
    }
    let merge_ctx = prw_pr::engine::Ctx::of(&mut round);
    let seen = merge_ctx.picture(KEY).unwrap();
    assert_eq!(seen.head.as_ref(), Some(&new_head));
}

#[test]
fn picture_written_by_another_connection_mid_round_is_seen_by_merge() {
    let mut world = World::new("fresh-mid-round");
    world.pr(KEY, Pr::Merging, approved("a000167"));
    let second = prw_store::store::open(&world.state_dir.db()).unwrap();
    let mut host = host();
    host.expect_merge()
        .withf(|_, _, _, head| head.as_str() == "b000167")
        .times(1)
        .returning(|_, _, _, _| Wrote::Done(String::new()));
    host.expect_fold_notes_after_merge()
        .times(1)
        .returning(|_, _| Ok(()));

    let mut ctx = world.ctx(NOON);
    let _ = ctx.picture(KEY).unwrap();

    let mut updated = approved("b000167");
    updated.key = KEY.into();
    updated.mine = true;
    prw_store::keep::Keep::on(&second)
        .put_picture(
            prw_pr::engine::PR,
            KEY,
            NOON + 1,
            &serde_json::to_string(&updated).unwrap(),
        )
        .unwrap();

    Merge::of(&host).run(&mut ctx, &[]).unwrap();
    assert_eq!(world.state(KEY), Pr::Merged);
}

#[test]
fn a_pr_that_turns_red_or_held_while_merging_is_not_merged() {
    let mut world = World::new("held-while-merging");
    world.pr(KEY, Pr::Merging, approved("a000167"));
    let mut host_a = host();
    host_a.expect_merge().times(0);
    let mut ctx = world.ctx(NOON);
    ctx.auto_branch.merge = false;
    Merge::of(&host_a).run(&mut ctx, &[]).unwrap();
    assert_eq!(world.state(KEY), Pr::Merging);

    let mut world = World::new("red-while-merging");
    let mut pic = approved("a000167");
    pic.approvals = 0;
    pic.merge_facts.review_decision = "CHANGES_REQUESTED".into();
    pic.reviews.clear();
    world.pr(KEY, Pr::Merging, pic);
    let mut host_b = host();
    host_b.expect_merge().times(0);
    Merge::of(&host_b).run(&mut world.ctx(NOON), &[]).unwrap();
    assert_eq!(world.state(KEY), Pr::Merging);
}
