use prw_core::githost::{PrState, Wrote};
use prw_pr::pr::Pr;

use crate::world::{picture, Mocks, World, BRANCH, KEY, NOW, UPSTREAM};

use super::*;

#[test]
fn a_stacked_pr_waits_for_its_base() {
    let mut world = World::behind("stacked");
    let mut above = picture("dddd444");
    above.base = BRANCH.into();
    above.branch = "ORD-6-on-top".into();
    world.pr("orders#168", Pr::BehindMain, above);
    let mocks = Mocks::default();
    let state_dir = world.state_dir.clone();
    let ran = mocks
        .rebases(&state_dir)
        .run(&mut world.ctx(NOW), "orders#168", By::Check)
        .unwrap();
    assert!(
        matches!(&ran, Ran::Waits(why) if why == "orders#168 is built on orders#167, which is behind main first")
    );
}

#[test]
fn a_pr_whose_parent_squash_merged_moves_only_its_own_commits() {
    let mut world = World::new("squashed-run");
    let mut conflicted = picture("0000111");
    conflicted.main_diff.conflicts = true;
    world.pr(KEY, Pr::BehindMain, conflicted);
    let place = world.worktree();
    let mut mocks = Mocks::default();
    mocks.reads.expect_state().return_const(PrState::Open);
    mocks.signed_in("me");
    mocks
        .git
        .expect_head()
        .times(1)
        .returning(|_| Ok("0000111".parse().unwrap()));
    mocks
        .git
        .expect_head()
        .returning(|_| Ok("bbbb222".parse().unwrap()));
    mocks.checked_out("0000111");
    mocks.git.expect_files().returning(|_, _| Ok(Vec::new()));
    mocks.reads.expect_commits().returning(|_, _| {
        Ok(vec![prw_core::githost::CommitAuthor {
            login: "me".parse().ok(),
            email: "me@example.test".into(),
        }])
    });
    mocks.branches.expect_merged_into().returning(|_, _| {
        Ok(vec![(
            prw_types::PrNumber::new(166),
            "aaaa166".parse().unwrap(),
        )])
    });
    mocks
        .git
        .expect_is_ancestor()
        .returning(|_, old, new| old == "aaaa166" && new == "0000111");
    mocks
        .git
        .expect_merge_base()
        .returning(|_, _, _| Ok("aaaa166".parse().unwrap()));
    mocks
        .git
        .expect_rebase_onto()
        .withf(move |at, upstream, since| {
            at == place && upstream == UPSTREAM && since.as_deref() == Some("aaaa166")
        })
        .times(1)
        .returning(|_, _, _| Ok(()));
    mocks
        .git
        .expect_range_diff()
        .returning(|_, _, _, _, _| Err(prw_core::git::Failed::Said("no pairs".into())));
    mocks
        .git
        .expect_push_leased()
        .times(1)
        .returning(|_, _, _| Ok(()));
    mocks
        .writes
        .expect_comment_once()
        .withf(|_, number, body| {
            *number == prw_types::PrNumber::new(167)
                && body.contains("#166 merged; rebased on main")
        })
        .times(1)
        .returning(|_, _, _| Wrote::Done(String::new()));
    mocks.writes.expect_set_base().never();
    let state_dir = world.state_dir.clone();
    let ran = mocks
        .rebases(&state_dir)
        .run(&mut world.ctx(NOW), KEY, By::Check)
        .unwrap();
    assert!(matches!(ran, Ran::Done(_, "rebased")));
    assert_eq!(world.state(KEY), Pr::InReview);
}

#[test]
fn a_rebase_succeeds_without_me_in_config() {
    let mut world = World::behind("no-me");
    std::fs::write(
        world.state_dir.config(),
        serde_json::json!({
            "notifications": false,
            "repos": [{"repo": "acme/orders", "name": "orders"}]
        })
        .to_string(),
    )
    .unwrap();
    let place = world.worktree();
    let mut mocks = Mocks::default();
    mocks.reads.expect_state().return_const(PrState::Open);
    mocks.signed_in("me");
    mocks
        .git
        .expect_head()
        .times(1)
        .returning(|_| Ok("0000111".parse().unwrap()));
    mocks
        .git
        .expect_head()
        .returning(|_| Ok("bbbb222".parse().unwrap()));
    mocks.checked_out("0000111");
    mocks.git.expect_files().returning(|_, _| Ok(Vec::new()));
    mocks.reads.expect_commits().returning(|_, _| {
        Ok(vec![prw_core::githost::CommitAuthor {
            login: "me".parse().ok(),
            email: "me@example.test".into(),
        }])
    });
    mocks
        .git
        .expect_merge_base()
        .returning(|_, _, _| Ok("aaaa000".parse().unwrap()));
    mocks
        .git
        .expect_rebase_onto()
        .withf(move |at, upstream, _| at == place && upstream == UPSTREAM)
        .times(1)
        .returning(|_, _, _| Ok(()));
    mocks
        .git
        .expect_range_diff()
        .returning(|_, _, _, _, _| Err(prw_core::git::Failed::Said("no pairs".into())));
    mocks
        .git
        .expect_push_leased()
        .times(1)
        .returning(|_, _, _| Ok(()));
    mocks
        .writes
        .expect_comment_once()
        .returning(|_, _, _| Wrote::Done(String::new()));
    let state_dir = world.state_dir.clone();
    let ran = mocks
        .rebases(&state_dir)
        .run(&mut world.ctx(NOW), KEY, By::Check)
        .unwrap();
    assert!(matches!(ran, Ran::Done(_, "rebased")));
    assert_eq!(world.state(KEY), Pr::InReview);
}
