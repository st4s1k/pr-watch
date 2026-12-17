use prw_core::git::{Failed, MockGit};
use prw_core::githost::MockGitHost;
use prw_pr::pr::Pr;
use prw_store::pushoutcome::PushOutcome;

use crate::post::Post;
use crate::pushworld::{picture, World, BRANCH, KEY, NOW};
use crate::reword::Reword;

use super::*;

fn fixing(name: &str) -> World {
    let mut world = World::new(name);
    world.pr(KEY, Pr::Fixing, picture("aaaa111"));
    world
}

fn rebased(range: &'static str) -> MockGit {
    let mut git = MockGit::new();
    git.expect_head()
        .returning(|_| Ok("dddd444".parse().unwrap()));
    git.expect_staged().returning(|_| true);
    git.expect_fetch().returning(|_, _| Ok(()));
    git.expect_merge_base().returning(|_, one, _| {
        let base = if one == "dddd444" {
            "1111111"
        } else {
            "2222222"
        };
        Ok(base.parse().unwrap())
    });
    git.expect_range_diff()
        .returning(move |_, _, _, _, _| Ok(range.into()));
    git.expect_cherry()
        .returning(|_, _, _, _| Err(Failed::TimedOut));
    git.expect_changed().returning(|_, _, _| Ok(Vec::new()));
    git.expect_has_merge().returning(|_, _, _| Ok(false));
    git.expect_commit_lines()
        .returning(|_, _, _| Ok(vec!["me\t1\tone".into(), "me\t2\ttwo".into()]));
    git
}

fn stage(world: &mut World, git: &MockGit) -> Result<Staged, Failure> {
    let (writes, reads, branches) = (
        MockGitHost::new(),
        MockGitHost::new(),
        prw_core::githost::MockGitHost::new(),
    );
    let (sessions, programs) = (
        prw_core::sessions::MockSessions::new(),
        prw_core::programs::MockPrograms::new(),
    );
    let post = Post {
        writes: &writes,
        reads: &reads,
        account: None,
    };
    let stage = Stage {
        git,
        push: Push {
            git,
            branches: &branches,
            post,
            sessions: &sessions,
            programs: &programs,
            jira: None,
        },
    };
    let state_dir = world.state_dir.clone();
    let folder = world.worktree().to_string_lossy().into_owned();
    let pr: PrKey = KEY.parse().unwrap();
    stage.run(
        &mut world.ctx(NOW),
        &state_dir,
        &pr,
        Some(&folder),
        None,
        false,
    )
}

fn diverged(world: &mut World, range: &'static str) {
    let why = stage(world, &rebased(range)).err().unwrap().line;
    assert!(
        why.contains("your branch and origin have diverged"),
        "{why}"
    );
    assert!(why.contains(&format!("origin/{BRANCH}")), "{why}");
    assert_eq!(world.staged_heads(KEY), None);
}

#[test]
fn a_branch_rebased_from_origin_is_staged_with_origins_head_as_its_read() {
    let mut world = fixing("rebased");
    let git = rebased("1:  aaaaaaa = 1:  ccccccc one\n2:  bbbbbbb = 2:  ddddddd two\n");
    assert_eq!(stage(&mut world, &git).unwrap().outcome, "staged");
    let heads = ("dddd444".to_string(), "aaaa111".to_string());
    assert_eq!(world.staged_heads(KEY), Some(heads));
}

#[test]
fn a_branch_whose_patches_differ_on_the_new_base_is_diverged() {
    let mut world = fixing("swapped");
    let range = "1:  aaaaaaa < -:  ------- one\n-:  ------- > 1:  ccccccc other\n";
    diverged(&mut world, range);
}

#[test]
fn a_branch_with_a_patch_origin_lacks_is_diverged() {
    let mut world = fixing("lacks");
    let range = "1:  aaaaaaa = 1:  aaaaaaa one\n-:  ------- > 2:  ddddddd a patch origin lacks\n";
    diverged(&mut world, range);
}

#[test]
fn a_staged_fix_on_a_branch_diverged_from_origin_pushes_nothing_and_keeps_the_reply() {
    let mut world = fixing("diverged");
    world.reply(KEY, "t-1", "Fixed: renamed it.");
    diverged(&mut world, "1:  aaaaaaa < -:  ------- one\n");
    assert_eq!(world.written(KEY).len(), 1);
    assert!(world.due(KEY).is_empty());
}

#[test]
fn a_staged_message_with_nothing_else_staged_is_staged_not_no_push() {
    let mut world = fixing("message-only");
    Reword(KEY)
        .keep(&mut world.ctx(NOW), "True subject")
        .unwrap();
    let mut git = MockGit::new();
    git.expect_head()
        .returning(|_| Ok("aaaa111".parse().unwrap()));
    git.expect_staged().returning(|_| false);
    let staged = stage(&mut world, &git).unwrap();
    assert_ne!(staged.outcome, "no_push");
    assert!(world.staged_heads(KEY).is_some());
}

#[test]
fn a_stage_refused_before_the_push_keeps_it_as_the_push_outcome() {
    let mut world = World::new("stage-no-job");
    world.pr(KEY, Pr::InReview, picture("aaaa111"));
    let mut git = MockGit::new();
    git.expect_expanded_url().returning(|_| None);
    let why = stage(&mut world, &git).err().unwrap().line;
    assert!(why.starts_with("no fix job runs on orders#167"), "{why}");
    let kept = PushOutcome::of(world.ctx(NOW).conn, KEY).map(|one| (one.word, one.why));
    assert_eq!(kept, Some(("push_refused".to_string(), why)));
}

#[test]
fn staging_from_a_fix_session_takes_the_pr_back_from_ready_to_merge() {
    for (name, from) in [
        ("fix-from-ready", Pr::ReadyToMerge),
        ("fix-from-checks", Pr::ChecksRunning),
        ("fix-from-approval", Pr::WaitsForApproval),
    ] {
        let mut world = World::new(name);
        world.pr(KEY, from, picture("aaaa111"));
        world.session("fix-1", prw_core::session::Kind::Fix);
        FixSession(KEY)
            .takes(
                &mut world.ctx(NOW),
                &[Pr::ChecksRunning, Pr::WaitsForApproval, Pr::ReadyToMerge],
            )
            .unwrap();
        assert_eq!(world.state(KEY), Pr::Fixing, "{name}");
    }

    let mut world = World::new("stage-from-ready");
    world.pr(KEY, Pr::ReadyToMerge, picture("aaaa111"));
    world.session("fix-1", prw_core::session::Kind::Fix);
    let mut git = MockGit::new();
    git.expect_head()
        .returning(|_| Ok("aaaa111".parse().unwrap()));
    git.expect_staged().returning(|_| true);
    let staged = stage(&mut world, &git).unwrap();
    assert_eq!(staged.outcome, "staged");
    assert_ne!(world.state(KEY), Pr::ReadyToMerge);
}

#[test]
fn a_stage_held_by_your_checkout_keeps_no_push_outcome() {
    let mut world = fixing("stage-held");
    prw_store::keep::Keep::on(&world.conn)
        .put_switch(KEY, "auto_push", true)
        .unwrap();
    let mut git = MockGit::new();
    git.expect_head()
        .returning(|_| Ok("aaaa111".parse().unwrap()));
    git.expect_staged().returning(|_| true);
    git.expect_resolve().returning(|_, _| None);
    git.expect_worktrees()
        .returning(|dir| vec![(dir.into(), Some(format!("refs/heads/{BRANCH}")))]);
    git.expect_rebasing_branch().returning(|_| None);
    git.expect_clean().returning(|_| false);
    assert_eq!(stage(&mut world, &git).unwrap().outcome, "held");
    assert_eq!(PushOutcome::of(world.ctx(NOW).conn, KEY), None);
}
