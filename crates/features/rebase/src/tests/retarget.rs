use prw_core::githost::Wrote;
use prw_core::HostError;
use prw_pr::pr::Pr;
use prw_types::prkey::PrKey;

use crate::world::{picture, Mocks, World, KEY, NOW, UPSTREAM};

use super::*;

const PARENT: &str = "ORD-4-the-parent";

fn stacked(name: &str, state: Pr) -> World {
    let mut world = World::new(name);
    let mut above = picture("0000111");
    above.base = PARENT.into();
    above.main_diff.conflicts = state == Pr::ConflictsWithMain;
    world.pr(KEY, state, above);
    world
}

fn under_a_merged_pr(found: Option<(u64, &'static str)>) -> Mocks {
    let mut mocks = Mocks::default();
    mocks.signed_in("me");
    mocks.checked_out("0000111");
    mocks
        .git
        .expect_head()
        .returning(|_| Ok("0000111".parse().unwrap()));
    mocks.git.expect_files().returning(|_, _| Ok(Vec::new()));
    mocks
        .host
        .expect_merged_under()
        .withf(|_, branch, default| branch == PARENT && default == "main")
        .returning(move |_, _, _| {
            Ok(found
                .map(|(number, head)| (prw_types::PrNumber::new(number), head.parse().unwrap())))
        });
    mocks
}

fn base_set_to_main(mocks: &mut Mocks) {
    mocks
        .host
        .expect_set_base()
        .withf(|_, number, base| *number == prw_types::PrNumber::new(167) && base == "main")
        .times(1)
        .returning(|_, _, _| Wrote::Done(String::new()));
}

fn looked<T>(world: &mut World, mocks: &Mocks, look: impl FnOnce(&mut Ctx, &Rebase) -> T) -> T {
    let state_dir = world.state_dir.clone();
    let repo = world.repo();
    let pr: PrKey = KEY.parse().unwrap();
    let picture = world.pictured(KEY);
    let folder = world.worktree();
    let rebase = Rebase {
        rebases: mocks.rebases(&state_dir),
        repo: &repo,
        pr: &pr,
        folder: &folder,
        picture: &picture,
    };
    look(&mut world.ctx(NOW), &rebase)
}

#[test]
fn a_pr_on_the_branch_of_a_merged_pr_of_yours_gets_main_as_its_base() {
    let mut world = stacked("retargeted", Pr::BehindMain);
    let mut mocks = under_a_merged_pr(Some((166, "aaaa166")));
    mocks.git.expect_remote_head().returning(|_, _| Ok(None));
    base_set_to_main(&mut mocks);
    let found = looked(&mut world, &mocks, Under::stranded)
        .unwrap()
        .unwrap();
    assert_eq!(
        (found.number, found.head.as_str(), found.base_set),
        (prw_types::PrNumber::new(166), "aaaa166", true)
    );
    assert_eq!(world.pictured(KEY).base, "main");
}

#[test]
fn find_sets_main_as_the_base_of_a_pr_in_conflicts_under_a_merged_pr() {
    let mut world = stacked("find-conflicts", Pr::ConflictsWithMain);
    world.worktree();
    let mut mocks = under_a_merged_pr(Some((166, "aaaa166")));
    mocks.git.expect_files().returning(|_, _| Ok(Vec::new()));
    mocks.git.expect_remote_head().returning(|_, _| Ok(None));
    base_set_to_main(&mut mocks);
    let state_dir = world.state_dir.clone();
    let found = Under::find(&mut world.ctx(NOW), mocks.rebases(&state_dir), KEY).unwrap();
    assert_eq!(
        found.map(|under| under.number),
        Some(prw_types::PrNumber::new(166))
    );
}

#[test]
fn a_base_with_no_merged_pr_of_yours_is_never_changed() {
    let mut world = stacked("untouched", Pr::BehindMain);
    let mut mocks = under_a_merged_pr(None);
    mocks.git.expect_remote_head().returning(|_, _| Ok(None));
    mocks.host.expect_set_base().never();
    let found = looked(&mut world, &mocks, Under::stranded).unwrap();
    assert!(found.is_none());
    assert_eq!(world.pictured(KEY).base, PARENT);
}

#[test]
fn a_squash_merged_parent_is_found_in_the_history() {
    let mut world = World::behind("squashed");
    let mut mocks = Mocks::default();
    mocks.checked_out("0000111");
    mocks.host.expect_merged_into().returning(|_, _| {
        Ok(vec![
            (prw_types::PrNumber::new(167), "1111167".parse().unwrap()),
            (prw_types::PrNumber::new(165), "1111165".parse().unwrap()),
            (prw_types::PrNumber::new(166), "1111166".parse().unwrap()),
        ])
    });
    mocks
        .git
        .expect_is_ancestor()
        .returning(|_, old, new| match (old, new) {
            ("1111167", _) => panic!("its own merge is not looked at"),
            ("1111165", _) => true,
            (_, new) => new != UPSTREAM,
        });
    let found = looked(&mut world, &mocks, |_, rebase| Under::squashed(rebase))
        .unwrap()
        .unwrap();
    assert_eq!(
        (found.number, found.default.as_str(), found.base_set),
        (prw_types::PrNumber::new(166), "main", false)
    );
}

#[test]
fn a_failed_list_of_merged_prs_is_named() {
    let mut world = World::behind("no-list");
    world.worktree();
    let mut mocks = Mocks::default();
    mocks.signed_in("me");
    mocks.checked_out("0000111");
    mocks
        .git
        .expect_head()
        .returning(|_| Ok("0000111".parse().unwrap()));
    mocks.git.expect_files().returning(|_, _| Ok(Vec::new()));
    mocks
        .host
        .expect_merged_into()
        .returning(|_, _| Err(HostError::NotJson));
    let state_dir = world.state_dir.clone();
    let why = Under::in_history_in(
        &DirectCtx::on(&mut world.ctx(NOW)),
        mocks.rebases(&state_dir),
        KEY,
    )
    .err()
    .unwrap();
    assert!(
        why.line.contains("no answer about merged PRs"),
        "{}",
        why.line
    );
}

#[test]
fn a_base_branch_that_lives_on_after_its_pr_merged_is_kept() {
    let mut world = stacked("lives-on", Pr::BehindMain);
    let mut mocks = under_a_merged_pr(Some((166, "aaaa166")));
    mocks
        .git
        .expect_remote_head()
        .withf(|_, branch| branch == PARENT)
        .returning(|_, _| Ok("aaaa166".parse().ok()));
    mocks
        .host
        .expect_set_base()
        .returning(|_, _, _| Wrote::Done(String::new()));
    let found = looked(&mut world, &mocks, Under::stranded).unwrap();
    assert_eq!(world.pictured(KEY).base, PARENT);
    assert!(found.is_none());
}

#[test]
fn a_failed_remote_head_keeps_the_base_until_the_next_check_answers() {
    let mut world = stacked("remote-head-err", Pr::BehindMain);
    let mut first = under_a_merged_pr(Some((166, "aaaa166")));
    first
        .git
        .expect_remote_head()
        .withf(|_, branch| branch == PARENT)
        .returning(|_, _| Err(prw_core::git::Failed::Said("network".into())));
    first.host.expect_set_base().never();
    let why = looked(&mut world, &first, Under::stranded).err().unwrap();
    assert!(why.line.contains("no answer about"), "{}", why.line);
    assert_eq!(world.pictured(KEY).base, PARENT);

    let mut second = under_a_merged_pr(Some((166, "aaaa166")));
    second.git.expect_remote_head().returning(|_, _| Ok(None));
    base_set_to_main(&mut second);
    let found = looked(&mut world, &second, Under::stranded)
        .unwrap()
        .unwrap();
    assert_eq!(found.number, prw_types::PrNumber::new(166));
    assert_eq!(world.pictured(KEY).base, "main");
}

#[test]
fn stranded_in_stale_does_not_set_base() {
    let mut world = stacked("stale-stranded", Pr::BehindMain);
    let mut mocks = under_a_merged_pr(Some((166, "aaaa166")));
    mocks.git.expect_remote_head().returning(|_, _| Ok(None));
    mocks.host.expect_set_base().never();
    let version = prw_pr::request::PullRequest::load(&world.ctx(NOW), KEY)
        .unwrap()
        .version();
    prw_pr::request::PullRequest::load(&world.ctx(NOW), KEY)
        .unwrap()
        .enter(
            &mut world.ctx(NOW),
            Pr::ConflictsWithMain,
            prw_core::table::Who::App,
            "moved",
        )
        .unwrap();
    let err = looked(&mut world, &mocks, |ctx, rebase| {
        Under::stranded_in(&DirectCtx::on(ctx), rebase, Some(version))
    })
    .err()
    .unwrap();
    assert!(err.is_stale(), "{}", err.line);
    assert_eq!(world.pictured(KEY).base, PARENT);
}
