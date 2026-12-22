use prw_core::githost::Wrote;
use prw_core::HostError;
use prw_pr::pr::Pr;
use prw_types::prkey::PrKey;

use crate::world::{picture, Mocks, World, KEY, NOW, UPSTREAM};

use super::*;

const PARENT: &str = "ORD-4-the-parent";
const LAST: &str = "aaaa166";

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

fn on_the_last_head_of_the_merged_pr() -> Mocks {
    let mut mocks = under_a_merged_pr(Some((166, LAST)));
    mocks
        .git
        .expect_is_ancestor()
        .returning(|_, old, new| old == LAST && new == "0000111");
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

fn commits(shas: &[&str]) -> Vec<prw_types::CommitSha> {
    shas.iter().map(|sha| sha.parse().unwrap()).collect()
}

fn merged(found: BaseNow) -> Under {
    match found {
        BaseNow::Merged(under) => under,
        BaseNow::Stands => panic!("the base stands"),
        BaseNow::Gone(skip) => panic!("{}", skip.text),
    }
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
    let mut mocks = on_the_last_head_of_the_merged_pr();
    mocks.git.expect_remote_head().returning(|_, _| Ok(None));
    base_set_to_main(&mut mocks);
    let found = merged(looked(&mut world, &mocks, Under::stranded).unwrap());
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
    let mut mocks = on_the_last_head_of_the_merged_pr();
    mocks.git.expect_files().returning(|_, _| Ok(Vec::new()));
    mocks.git.expect_remote_head().returning(|_, _| Ok(None));
    base_set_to_main(&mut mocks);
    let state_dir = world.state_dir.clone();
    let found = Under::find(&mut world.ctx(NOW), mocks.rebases(&state_dir), KEY).unwrap();
    assert_eq!(merged(found).number, prw_types::PrNumber::new(166));
}

#[test]
fn a_gone_base_with_no_merged_pr_of_yours_is_never_changed_and_asks_for_another() {
    let mut world = stacked("untouched", Pr::BehindMain);
    let mut mocks = under_a_merged_pr(None);
    mocks.git.expect_remote_head().returning(|_, _| Ok(None));
    mocks.host.expect_set_base().never();
    let found = looked(&mut world, &mocks, Under::stranded).unwrap();
    let BaseNow::Gone(skip) = found else {
        panic!("the base is gone and nobody says so");
    };
    assert_eq!(
        skip.text,
        "its base ORD-4-the-parent is gone from GitHub, and no merged PR of yours into main had it: \
         set another base on the PR's page"
    );
    assert_eq!(world.pictured(KEY).base, PARENT);
}

#[test]
fn a_gone_base_is_not_called_nobodys_while_github_did_not_say_who_you_are() {
    let mut world = stacked("no-login", Pr::BehindMain);
    let mut mocks = under_a_merged_pr(None);
    mocks.git.expect_remote_head().returning(|_, _| Ok(None));
    let found = looked(&mut world, &mocks, |ctx, rebase| {
        let mut nobody = rebase.repo.clone();
        nobody.me = None;
        let rebase = Rebase {
            rebases: rebase.rebases,
            repo: &nobody,
            pr: rebase.pr,
            folder: rebase.folder,
            picture: rebase.picture,
        };
        Under::stranded(ctx, &rebase)
    });
    let Err(why) = found else {
        panic!("an answer without knowing who you are");
    };
    assert_eq!(
        why.line,
        "orders#167: no answer about ORD-4-the-parent: GitHub did not say who you are"
    );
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
        .expect_commits_between()
        .withf(|_, main, head| main == UPSTREAM && head == "0000111")
        .times(1)
        .returning(|_, _, _| Ok(commits(&["0000111", "1111167", "1111166"])));
    let found = looked(&mut world, &mocks, |ctx, rebase| {
        Under::squashed_in(&DirectCtx::on(ctx), rebase)
    })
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
    let mut mocks = on_the_last_head_of_the_merged_pr();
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
    assert!(matches!(found, BaseNow::Stands));
}

#[test]
fn a_failed_remote_head_keeps_the_base_until_the_next_check_answers() {
    let mut world = stacked("remote-head-err", Pr::BehindMain);
    let mut first = on_the_last_head_of_the_merged_pr();
    first
        .git
        .expect_remote_head()
        .withf(|_, branch| branch == PARENT)
        .returning(|_, _| Err(prw_core::git::Failed::Said("network".into())));
    first.host.expect_set_base().never();
    let why = looked(&mut world, &first, Under::stranded).err().unwrap();
    assert!(why.line.contains("no answer about"), "{}", why.line);
    assert_eq!(world.pictured(KEY).base, PARENT);

    let mut second = on_the_last_head_of_the_merged_pr();
    second.git.expect_remote_head().returning(|_, _| Ok(None));
    base_set_to_main(&mut second);
    let found = merged(looked(&mut world, &second, Under::stranded).unwrap());
    assert_eq!(found.number, prw_types::PrNumber::new(166));
    assert_eq!(world.pictured(KEY).base, "main");
}

#[test]
fn a_pr_that_moved_meanwhile_gets_no_new_base_and_no_word_of_a_gone_one() {
    for found in [Some((166, "aaaa166")), None] {
        let mut world = stacked("stale-stranded", Pr::BehindMain);
        let mut mocks = under_a_merged_pr(found);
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
}

const FROM: &str = RebasedFrom::NOTE;
const BELOW: &str = "orders#166";

#[derive(Clone, Copy, Debug)]
enum Base {
    TheGoneBranch,
    Main,
}

struct Standing {
    old_heads: &'static str,
    own_history: &'static [&'static str],
    shared: &'static str,
}

impl Standing {
    fn world(&self, name: &str, base: Base) -> World {
        let mut world = World::new(name);
        let mut above = picture("0000111");
        above.main_diff.conflicts = true;
        if matches!(base, Base::TheGoneBranch) {
            above.base = PARENT.into();
        }
        world.pr(KEY, Pr::BehindMain, above);
        if !self.old_heads.is_empty() {
            world.keep_note(FROM, BELOW, self.old_heads);
        }
        world
    }

    fn mocks(&self, base: Base) -> Mocks {
        let mut mocks = under_a_merged_pr(Some((166, LAST)));
        mocks.squash_merged();
        mocks.git.expect_remote_head().returning(|_, _| Ok(None));
        if matches!(base, Base::TheGoneBranch) {
            base_set_to_main(&mut mocks);
        }
        let (history, shared) = (self.own_history, self.shared);
        mocks
            .git
            .expect_commits_between()
            .returning(move |_, _, _| Ok(commits(history)));
        mocks
            .git
            .expect_merge_base()
            .returning(move |_, _, _| Ok(shared.parse().unwrap()));
        mocks
            .git
            .expect_is_ancestor()
            .returning(move |_, old, new| {
                let depth = |sha: &str| history.iter().position(|one| *one == sha);
                old == new
                    || match (depth(old), depth(new)) {
                        (Some(old), Some(new)) => old > new,
                        _ => false,
                    }
            });
        mocks
    }

    fn target(&self, name: &str, base: Base) -> crate::rebase::Target {
        let mut world = self.world(name, base);
        looked(&mut world, &self.mocks(base), |ctx, rebase| {
            rebase.target_in(&DirectCtx::on(ctx), None, None, None)
        })
        .unwrap()
        .unwrap()
    }

    fn starts_from(&self, name: &str, start: &str) {
        for base in [Base::TheGoneBranch, Base::Main] {
            let target = self.target(name, base);
            assert_eq!(target.base, "main", "{base:?}");
            assert_eq!(target.since.as_deref(), Some(start), "{base:?}");
        }
    }
}

#[test]
fn a_pr_on_the_old_head_of_a_merged_pr_starts_from_that_old_head() {
    Standing {
        old_heads: "0ddd001",
        own_history: &["0000111", "0ddd001", "0ddd000"],
        shared: "aaaa000",
    }
    .starts_from("on-old-head", "0ddd001");
}

#[test]
fn a_pr_on_the_older_of_two_old_heads_starts_from_the_older_one() {
    Standing {
        old_heads: "0ddd002 0ddd001",
        own_history: &["0000111", "0ddd001"],
        shared: "aaaa000",
    }
    .starts_from("on-older-head", "0ddd001");
}

#[test]
fn a_pr_on_the_last_head_of_a_merged_pr_starts_from_the_last_head() {
    Standing {
        old_heads: "0ddd001",
        own_history: &["0000111", LAST, "0ddd001"],
        shared: LAST,
    }
    .starts_from("on-last-head", LAST);
}

#[test]
fn an_old_head_below_the_shared_commit_leaves_the_shared_commit_as_the_start() {
    Standing {
        old_heads: "0ddd001",
        own_history: &["0000111", "5555aaa", "0ddd001"],
        shared: "5555aaa",
    }
    .starts_from("old-head-below", "5555aaa");
}

#[test]
fn a_pr_that_holds_no_head_of_the_merged_pr_starts_as_if_none_was_kept() {
    let none_held = Standing {
        old_heads: "0ddd001",
        own_history: &["0000111"],
        shared: "aaaa000",
    };
    let stranded = none_held.target("no-head-stranded", Base::TheGoneBranch);
    assert_eq!(stranded.since.as_deref(), Some("aaaa000"));
    let on_main = none_held.target("no-head-on-main", Base::Main);
    assert!(on_main.under.is_none());
    assert_eq!(on_main.since, None);
}

#[test]
fn old_heads_that_cannot_be_read_stop_the_move_before_anything_changes() {
    for base in [Base::TheGoneBranch, Base::Main] {
        let on_old_head = Standing {
            old_heads: "0ddd001",
            own_history: &["0000111", "0ddd001"],
            shared: "aaaa000",
        };
        let mut world = on_old_head.world("unread-old-heads", base);
        world.break_note(FROM, BELOW);
        let before = world.pictured(KEY).base;
        let mut mocks = under_a_merged_pr(Some((166, LAST)));
        mocks.squash_merged();
        mocks.git.expect_remote_head().returning(|_, _| Ok(None));
        mocks.host.expect_set_base().never();
        let why = looked(&mut world, &mocks, |ctx, rebase| {
            rebase.target_in(&DirectCtx::on(ctx), None, None, None)
        })
        .err()
        .unwrap();
        let said = format!("{KEY}: no answer about ");
        assert!(why.line.starts_with(&said), "{base:?}: {}", why.line);
        assert_eq!(world.pictured(KEY).base, before, "{base:?}");
    }
}

#[test]
fn commits_git_cannot_list_are_no_answer_not_no_merged_pr() {
    let mut world = World::behind("no-commits");
    let mut mocks = Mocks::default();
    mocks.checked_out("0000111");
    mocks.squash_merged();
    mocks
        .git
        .expect_commits_between()
        .returning(|_, _, _| Err(prw_core::git::Failed::TimedOut));
    let why = looked(&mut world, &mocks, |ctx, rebase| {
        Under::squashed_in(&DirectCtx::on(ctx), rebase)
    })
    .err()
    .unwrap();
    let said = "no answer about merged PRs under it";
    assert!(why.line.contains(said), "{}", why.line);
}

#[test]
fn a_pr_looked_at_before_old_heads_counted_is_looked_at_again_once() {
    let on_old_head = Standing {
        old_heads: "",
        own_history: &["0000111"],
        shared: "aaaa000",
    };
    let mut world = on_old_head.world("looked-before", Base::Main);
    world.worktree();
    world.keep_note(NONE, KEY, "0000111 aaaa111");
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
        .times(1)
        .returning(|_, _| Ok(Vec::new()));
    mocks
        .git
        .expect_commits_between()
        .returning(|_, _, _| Ok(commits(&["0000111"])));
    let state_dir = world.state_dir.clone();
    for _ in 0..2 {
        let found = Under::find(&mut world.ctx(NOW), mocks.rebases(&state_dir), KEY).unwrap();
        assert!(matches!(found, BaseNow::Stands));
    }
}
