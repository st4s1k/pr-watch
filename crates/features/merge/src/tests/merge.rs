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

#[test]
fn merge_shell_merges_once_and_again_moves_refused_to_merging() {
    let mut world = World::new("merged-shell");
    world.pr(KEY, Pr::Merging, approved("a000167"));
    let mut host = MockGitHost::new();
    host.expect_login().returning(|_| Ok("me".parse().unwrap()));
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
    let mut host = MockGitHost::new();
    host.expect_login().returning(|_| Ok("me".parse().unwrap()));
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
