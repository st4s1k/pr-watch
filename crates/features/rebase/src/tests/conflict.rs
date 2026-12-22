use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use prw_core::git::{Files, MockGit};
use prw_core::githost::PrState;
use prw_pr::pr::Pr;
use prw_types::prkey::PrKey;

use crate::world::{picture, Mocks, World, BRANCH, KEY, NOW, UPSTREAM};

use super::*;

fn solving(name: &str) -> World {
    let mut world = World::new(name);
    let mut card = picture("0000111");
    card.main_diff.conflicts = true;
    world.pr(KEY, Pr::ConflictsWithMain, card);
    world.worktree();
    world
}

fn key() -> PrKey {
    KEY.parse().unwrap()
}

fn solved(world: &mut World, mocks: &Mocks) -> String {
    let state_dir = world.state_dir.clone();
    let job = ConflictJob {
        rebases: mocks.rebases(&state_dir),
    };
    job.solved(&mut world.ctx(NOW), &key(), None).unwrap()
}

#[test]
fn a_conflict_can_be_your_call() {
    let mut world = solving("call");
    let mut git = MockGit::new();
    git.expect_rebasing().returning(|_| true);
    git.expect_rebase_abort().times(1).returning(|_| Ok(()));
    let state_dir = world.state_dir.clone();
    let said = ConflictJob::call(
        &mut world.ctx(NOW),
        &state_dir,
        &git,
        &key(),
        "Which side wins?",
        None,
    )
    .unwrap();
    assert_eq!(said.lines().count(), 1, "{said}");
    assert_eq!(world.state(KEY), Pr::YourCall);
}

#[test]
fn a_conflict_solved_after_main_moved_pushes_nothing() {
    let mut world = solving("main-moved");
    world.started();
    let fetched = Arc::new(AtomicBool::new(false));
    let seen = Arc::clone(&fetched);
    let mut mocks = Mocks::default();
    mocks.signed_in("me");
    let rebasing = &mut mocks.git;
    rebasing.expect_rebasing().times(1).returning(|_| true);
    rebasing.expect_rebasing().returning(|_| false);
    rebasing.expect_rebase_open().returning(|_| Ok(false));
    mocks
        .git
        .expect_fetch()
        .withf(|_, refs| refs == [format!("+refs/heads/main:{UPSTREAM}")])
        .times(1)
        .returning(move |_, _| {
            fetched.store(true, Ordering::SeqCst);
            Ok(())
        });
    mocks.git.expect_resolve().returning(move |_, _| {
        let moved = seen.load(Ordering::SeqCst);
        if moved { "aaaa222" } else { "aaaa111" }.parse().ok()
    });
    mocks
        .git
        .expect_head()
        .returning(|_| Ok("bbbb222".parse().unwrap()));
    mocks.git.expect_push_leased().never();
    let said = solved(&mut world, &mocks);
    assert!(said.contains("the base moved"), "{said}");
    assert_eq!(world.state(KEY), Pr::InReview);
}

#[test]
fn a_conflict_still_unsolved_names_its_files_and_pushes_nothing() {
    let mut world = solving("unsolved");
    world.started();
    let mut mocks = Mocks::default();
    mocks.signed_in("me");
    mocks.git.expect_rebasing().returning(|_| true);
    mocks.git.expect_rebase_open().returning(|_| Ok(true));
    mocks
        .git
        .expect_files()
        .withf(|_, which| *which == Files::Unmerged)
        .returning(|_, _| Ok(vec!["b.txt".into()]));
    mocks.git.expect_push_leased().never();
    let said = solved(&mut world, &mocks);
    assert!(said.contains("b.txt"), "{said}");
    assert_eq!(world.state(KEY), Pr::ConflictsWithMain);
}

#[test]
fn a_solved_conflict_holds_the_rebase_turn_while_it_goes_on() {
    let mut world = solving("solved-turn");
    world.started();
    let mut mocks = Mocks::default();
    mocks.signed_in("me");
    mocks.git.expect_rebasing().returning(|_| true);
    mocks.git.expect_rebase_open().returning(|_| Ok(true));
    let state_dir = world.state_dir.clone();
    mocks.git.expect_files().times(1).returning(move |_, _| {
        let turn = Turn::take(&state_dir, "orders#168", By::Check).unwrap();
        assert!(turn.is_none(), "another rebase takes the turn meanwhile");
        Ok(vec!["b.txt".into()])
    });
    solved(&mut world, &mocks);
    let turn = Turn::take(&world.state_dir, "orders#168", By::Check).unwrap();
    assert!(turn.is_some(), "the turn is free again");
}

#[test]
fn a_solved_conflict_whose_start_cannot_be_read_fetches_and_pushes_nothing_and_says_why() {
    let mut world = solving("solved-start-unread");
    world.started();
    world.break_note("rebase-start", KEY);
    let mut mocks = Mocks::default();
    mocks.signed_in("me");
    mocks.git.expect_rebasing().returning(|_| true);
    mocks.git.expect_rebase_open().returning(|_| Ok(false));
    mocks.git.expect_fetch().never();
    mocks.git.expect_push_leased().never();
    let state_dir = world.state_dir.clone();
    let job = ConflictJob {
        rebases: mocks.rebases(&state_dir),
    };

    let (said, lines) =
        prw_core::log::captured(|| job.solved(&mut world.ctx(NOW), &key(), None).map(|_| ()));

    assert!(said.is_err(), "{lines:?}");
    assert!(
        lines
            .iter()
            .any(|line| line.contains("base is not fetched")),
        "{lines:?}"
    );
    assert_eq!(world.state(KEY), Pr::ConflictsWithMain);
    world.mend_note("rebase-start", KEY);
    assert!(world.note("rebase-start", KEY).is_some());
}

#[test]
fn a_stopped_conflict_whose_start_cannot_be_read_starts_no_session() {
    let mut world = solving("solve-start-unread");
    world.started();
    world.break_note("rebase-start", KEY);
    let mut mocks = Mocks::default();
    mocks.signed_in("me");
    mocks.git.expect_rebasing().returning(|_| true);
    mocks
        .git
        .expect_files()
        .returning(|_, _| Ok(vec!["b.txt".into()]));
    let state_dir = world.state_dir.clone();
    let job = ConflictJob {
        rebases: mocks.rebases(&state_dir),
    };

    let why = job.start(&mut world.ctx(NOW), KEY).unwrap_err().to_string();

    assert!(why.contains("Invalid column type"), "{why}");
    assert_eq!(world.sessions(), 0);
    assert_eq!(world.state(KEY), Pr::ConflictsWithMain);
}

#[test]
fn a_conflict_git_replays_clean_ends_with_no_session() {
    let mut world = solving("replayed");
    let mut mocks = Mocks::default();
    mocks.host.expect_state().return_const(PrState::Open);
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
        .returning(|_, _| Ok(Vec::new()));
    mocks
        .git
        .expect_rebase_onto()
        .withf(|_, upstream, since| upstream == UPSTREAM && since.is_none())
        .times(1)
        .returning(|_, _, _| Ok(()));
    mocks
        .git
        .expect_push_leased()
        .withf(|_, branch, read| branch == BRANCH && read.as_str() == "0000111")
        .times(1)
        .returning(|_, _, _| Ok(()));
    let state_dir = world.state_dir.clone();
    let job = ConflictJob {
        rebases: mocks.rebases(&state_dir),
    };
    let said = job.start(&mut world.ctx(NOW), KEY).unwrap();
    assert_eq!(said, "git replayed the resolution: solved");
    assert_eq!(world.sessions(), 0);
    assert_eq!(world.state(KEY), Pr::InReview);
}

#[test]
fn solve_on_a_conflicted_pr_whose_parent_squash_merged_moves_only_its_own_commits_with_no_session()
{
    let mut world = solving("squashed-solve");
    let mut mocks = Mocks::default();
    mocks.host.expect_state().return_const(PrState::Open);
    mocks.signed_in("me");
    mocks.checked_out("0000111");
    mocks
        .git
        .expect_head()
        .returning(|_| Ok("0000111".parse().unwrap()));
    mocks.git.expect_files().returning(|_, _| Ok(Vec::new()));
    mocks.squash_merged();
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
        .withf(|_, upstream, since| upstream == UPSTREAM && since.as_deref() == Some("aaaa166"))
        .times(1)
        .returning(|_, _, _| Ok(()));
    mocks
        .git
        .expect_push_leased()
        .withf(|_, branch, read| branch == BRANCH && read.as_str() == "0000111")
        .times(1)
        .returning(|_, _, _| Ok(()));
    let state_dir = world.state_dir.clone();
    let mut ctx = world.ctx(NOW);
    let lane = prw_pr::lane::DirectCtx::on(&mut ctx);
    let (ok, said) = ConflictJob::press_in(&lane, Ok(mocks.rebases(&state_dir)), &key());
    assert!(ok, "{said}");
    assert!(said.contains("solved"), "{said}");
    assert_eq!(world.sessions(), 0);
    assert_eq!(world.state(KEY), Pr::InReview);
}

#[test]
fn solve_press_refuses_a_fork_with_no_git_calls() {
    let mut world = World::new("fork-solve");
    let mut card = picture("0000111");
    card.main_diff.conflicts = true;
    card.branch_state.fork = true;
    world.pr(KEY, Pr::ConflictsWithMain, card);
    let mocks = Mocks::default();
    let state_dir = world.state_dir.clone();
    let mut ctx = world.ctx(NOW);
    let lane = prw_pr::lane::DirectCtx::on(&mut ctx);
    let (ok, said) = ConflictJob::press_in(&lane, Ok(mocks.rebases(&state_dir)), &key());
    assert!(!ok, "{said}");
    assert!(
        said.contains("its branch lives in a fork: solve it there"),
        "{said}"
    );
}
