use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use prw_core::git::{Failed, Files, MockGit};
use prw_core::githost::{PrState, Wrote};
use prw_pr::pr::Pr;
use prw_sessions::testhelp::TestSessions;
use prw_types::prkey::PrKey;

use crate::world::{picture, Mocks, Solved, World, BRANCH, KEY, NOW, PARENT_BRANCH, UPSTREAM};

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
    mocks.stands_on_the_merged_head();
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
    assert_eq!(said, "solved as before and pushed");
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
    mocks.stands_on_the_merged_head();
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
    let said = solve_refused_with_no_git_calls(&mut world);
    assert!(
        said.contains("its branch lives in a fork: solve it there"),
        "{said}"
    );
}

fn solve_refused_with_no_git_calls(world: &mut World) -> String {
    let mocks = Mocks::default();
    let state_dir = world.state_dir.clone();
    let mut ctx = world.ctx(NOW);
    let lane = prw_pr::lane::DirectCtx::on(&mut ctx);
    let (ok, said) = ConflictJob::press_in(&lane, Ok(mocks.rebases(&state_dir)), &key());
    assert!(!ok, "{said}");
    said
}

#[test]
fn solve_press_on_a_state_it_cannot_read_says_so() {
    let mut world = solving("solve-unread-state");
    world.damage_state(KEY);
    let said = solve_refused_with_no_git_calls(&mut world);
    assert!(said.starts_with("orders #167: "), "{said}");
    assert!(said.contains("no_such_state"), "{said}");
    assert!(!said.contains("not one of your open PRs"), "{said}");
}

#[test]
fn solve_press_on_a_picture_it_cannot_read_says_so() {
    let mut world = solving("solve-unread-picture");
    world.damage_picture(KEY);
    let why = world.ctx(NOW).picture(KEY).unwrap_err().line;
    let said = solve_refused_with_no_git_calls(&mut world);
    assert_eq!(said, format!("orders #167: {why}"));
}

#[test]
fn solve_press_on_an_unknown_pr_says_it_is_not_yours() {
    let mut world = World::new("solve-unknown");
    let said = solve_refused_with_no_git_calls(&mut world);
    assert_eq!(said, "orders #167 is not one of your open PRs");
}

#[test]
fn a_conflict_your_session_is_already_rebasing_starts_no_session_and_fetches_nothing() {
    let mut world = solving("yours-rebases");
    TestSessions::yours(&world.folder, "by hand").unwrap();
    let mut mocks = Mocks::default();
    mocks
        .git
        .expect_expanded_url()
        .return_const(Some("git@github.com:acme/orders.git".to_string()));
    mocks.git.expect_current_branch().return_const(None);
    mocks
        .git
        .expect_rebasing_branches()
        .returning(|_| Ok(vec![format!("refs/heads/{BRANCH}")]));
    mocks.git.expect_fetch().never();
    mocks.git.expect_rebase_onto().never();

    let why = started(&mut world, &mocks).unwrap_err();

    assert!(matches!(why, Error::Held(_)), "{why}");
    assert!(
        why.to_string()
            .contains("orders#167 is held by your session by hand in /w"),
        "{why}"
    );
    assert_eq!(world.sessions(), 0);
    assert_eq!(world.state(KEY), Pr::ConflictsWithMain);
}

fn solved_but_not_pushed(name: &str) -> World {
    let mut world = solving(name);
    world.conflict_session();
    world.solved_at("bbbb222");
    world
}

fn started(world: &mut World, mocks: &Mocks) -> Result<String, Error> {
    let state_dir = world.state_dir.clone();
    let job = ConflictJob {
        rebases: mocks.rebases(&state_dir),
    };
    job.start(&mut world.ctx(NOW), KEY)
}

#[test]
fn a_solved_conflict_that_was_not_pushed_goes_out_while_its_session_still_lives() {
    let mut world = solved_but_not_pushed("unpushed");
    let mut mocks = Mocks::default();
    mocks.solved_in(&Solved::default());
    mocks.checked_out("0000111");
    mocks.pushes_the_solved_conflict_once();

    let said = started(&mut world, &mocks).unwrap();

    assert_eq!(said, "the solved conflict was still to push: solved");
    assert_eq!(world.state(KEY), Pr::InReview);
    assert_eq!(world.sessions(), 1);
    assert_eq!(world.note("rebase-start", KEY), None);
}

#[test]
fn a_solved_conflict_keeps_the_head_its_rebase_ended_at_before_anything_can_fail() {
    let mut world = solving("solved-kept");
    world.started();
    let mut mocks = Mocks::default();
    mocks.signed_in("me");
    mocks.git.expect_rebasing().returning(|_| true);
    mocks.git.expect_rebase_open().returning(|_| Ok(false));
    mocks
        .git
        .expect_head()
        .returning(|_| Ok("bbbb222".parse().unwrap()));
    mocks
        .git
        .expect_fetch()
        .returning(|_, _| Err(prw_core::git::Failed::Said("no network".into())));
    mocks
        .git
        .expect_expanded_url()
        .returning(|_| Some("https://github.com/acme/orders.git".into()));
    mocks.git.expect_push_leased().never();
    let state_dir = world.state_dir.clone();
    let job = ConflictJob {
        rebases: mocks.rebases(&state_dir),
    };

    let said = job.solved(&mut world.ctx(NOW), &key(), None);

    assert!(said.is_err());
    assert_eq!(
        world.note("rebase-start", KEY),
        Some(format!("0000111 aaaa111 {UPSTREAM} bbbb222"))
    );
}

#[test]
fn a_folder_that_holds_no_solved_conflict_is_never_pushed() {
    type Before = fn(&mut World);
    let nothing: Before = |_| {};
    let whole = Solved::default;
    let at = |head| Solved { head, ..whole() };
    let rebase_open = Solved {
        rebase_open: true,
        ..whole()
    };
    let cases: [(&str, Solved, Before); 9] = [
        ("another commit over the base", at("cccc333"), nothing),
        ("at the base itself", at("aaaa111"), nothing),
        ("still at the old head", at("0000111"), nothing),
        ("a note of three words", whole(), World::started),
        ("no start note", whole(), |world| {
            Start::clear(&mut world.ctx(NOW), KEY).unwrap();
        }),
        ("no folder", whole(), |world| {
            std::fs::remove_dir_all(world.worktree()).unwrap();
        }),
        ("another head in the note", whole(), |world| {
            let note = format!("0000222 aaaa111 {UPSTREAM} bbbb222");
            world.keep_note("rebase-start", KEY, &note);
        }),
        ("rebase open", rebase_open, nothing),
        ("skipped at this head and base", whole(), |world| {
            let skipped = r#"{"state": "skipped", "head": "0000111", "main": "aaaa111"}"#;
            world.keep_note("rebase-result", KEY, skipped);
        }),
    ];
    let mut pushed = Vec::new();
    for (name, folder, before) in cases {
        let mut world = solved_but_not_pushed("not-unpushed");
        let mut card = picture("0000111");
        card.main_diff.conflicts = true;
        card.tip = "aaaa111".parse().ok();
        world.picture(KEY, card);
        before(&mut world);
        let mut mocks = Mocks::default();
        mocks.solved_in(&folder);
        mocks.checked_out("0000111");
        mocks.git.expect_push_leased().returning(|_, _, _| Ok(()));

        let said = started(&mut world, &mocks).unwrap();

        if said != "conflict167 holds it already" || world.state(KEY) != Pr::ConflictsWithMain {
            pushed.push(name);
        }
        assert_eq!(world.sessions(), 1, "{name}");
    }
    assert_eq!(pushed, Vec::<&str>::new());
}

#[test]
fn a_solve_press_whose_push_fails_again_names_the_pr_once() {
    let mut world = solved_but_not_pushed("press-unpushed");
    let mut mocks = Mocks::default();
    mocks.solved_in(&Solved::default());
    mocks.checked_out("0000111");
    mocks.push_fails_once();
    let state_dir = world.state_dir.clone();
    let mut ctx = world.ctx(NOW);
    let lane = DirectCtx::on(&mut ctx);

    let (ok, said) = ConflictJob::press_in(&lane, Ok(mocks.rebases(&state_dir)), &key());

    assert!(!ok, "{said}");
    assert_eq!(
        said,
        "orders #167: its solved conflict is not pushed yet: the push failed, the next check tries again: no network"
    );
}

#[test]
fn an_unpushed_conflict_waits_for_the_rebase_of_another_pr_and_then_goes_out() {
    let mut world = solved_but_not_pushed("unpushed-turn");
    let mut mocks = Mocks::default();
    mocks.solved_in(&Solved::default());
    mocks.checked_out("0000111");
    mocks.pushes_the_solved_conflict_once();
    let another = Turn::take(&world.state_dir, "orders#168", By::Job).unwrap();

    let said = started(&mut world, &mocks).unwrap();
    assert_eq!(said, "another rebase runs");
    assert_eq!(world.state(KEY), Pr::ConflictsWithMain);

    drop(another);
    started(&mut world, &mocks).unwrap();
    assert_eq!(world.state(KEY), Pr::InReview);
}

#[test]
fn an_unpushed_conflict_whose_base_moved_pushes_nothing_and_is_rebased_again() {
    let mut world = solved_but_not_pushed("unpushed-moved");
    let mut mocks = Mocks::default();
    mocks.solved_in(&Solved::default());
    mocks
        .git
        .expect_fetch()
        .withf(|_, refs| refs == [format!("+refs/heads/main:{UPSTREAM}")])
        .times(1)
        .returning(|_, _| Ok(()));
    mocks
        .git
        .expect_resolve()
        .returning(|_, _| "aaaa222".parse().ok());
    mocks
        .git
        .expect_default_branch()
        .returning(|_| "main".into());
    mocks.git.expect_push_leased().never();

    let said = started(&mut world, &mocks).unwrap();

    assert!(said.contains("base moved"), "{said}");
    assert_eq!(world.state(KEY), Pr::InReview);
    assert_eq!(world.note("rebase-start", KEY), None);
}

const PARENT_UPSTREAM: &str = "refs/remotes/origin/ORD-4-the-parent";

fn solved_on_the_parent(name: &str, base_now: &str) -> World {
    let mut world = World::new(name);
    let mut card = picture("0000111");
    card.main_diff.conflicts = true;
    card.base = base_now.into();
    world.pr(KEY, Pr::ConflictsWithMain, card);
    world.worktree();
    let note = format!("0000111 aaaa111 {PARENT_UPSTREAM} bbbb222");
    world.keep_note("rebase-start", KEY, &note);
    world
}

fn parent_deleted_and_rebased_onto_main_once(since: Option<&'static str>) -> Mocks {
    let mut mocks = Mocks::default();
    mocks.host.expect_state().return_const(PrState::Open);
    mocks.signed_in("me");
    let git = &mut mocks.git;
    git.expect_fetch()
        .withf(|_, refs| refs.iter().any(|spec| spec.contains(PARENT_BRANCH)))
        .returning(|_, _| {
            let said = format!("couldn't find remote ref refs/heads/{PARENT_BRANCH}");
            Err(Failed::Said(said))
        });
    git.expect_expanded_url()
        .returning(|_| Some("https://github.com/acme/orders.git".into()));
    git.expect_remote_head()
        .withf(|_, branch| branch == PARENT_BRANCH)
        .returning(|_, _| Ok(None));
    git.expect_head()
        .returning(|_| Ok("bbbb222".parse().unwrap()));
    git.expect_files().returning(|_, _| Ok(Vec::new()));
    git.expect_detach().returning(|_, _| Ok(()));
    git.expect_is_ancestor()
        .returning(|_, old, new| old == "aaaa166" && new == "0000111");
    git.expect_merge_base()
        .returning(|_, _, _| Ok("aaaa166".parse().unwrap()));
    git.expect_rebase_onto()
        .withf(move |_, upstream, from| upstream == UPSTREAM && from.as_deref() == since)
        .times(1)
        .returning(|_, _, _| Ok(()));
    mocks.checked_out("0000111");
    mocks.pushes_the_solved_conflict_once();
    mocks
}

#[test]
fn a_conflict_solved_on_a_branch_the_pr_left_is_rebased_onto_the_base_it_has_now() {
    let mut world = solved_on_the_parent("solved-base-changed", "main");
    let mut mocks = parent_deleted_and_rebased_onto_main_once(None);
    mocks
        .host
        .expect_merged_into()
        .returning(|_, _| Ok(Vec::new()));
    mocks.stands_on_the_merged_head();

    let said = started(&mut world, &mocks).unwrap();

    assert_eq!(said, "solved as before and pushed");
    assert_eq!(world.state(KEY), Pr::InReview);
}

#[test]
fn a_conflict_solved_on_a_merged_and_deleted_branch_is_rebased_onto_main() {
    let mut world = solved_on_the_parent("solved-base-deleted", PARENT_BRANCH);
    let mut mocks = parent_deleted_and_rebased_onto_main_once(Some("aaaa166"));
    mocks.host.expect_merged_under().returning(|_, _, _| {
        let head = "aaaa166".parse().unwrap();
        Ok(Some((prw_types::PrNumber::new(166), head)))
    });
    mocks
        .host
        .expect_set_base()
        .withf(|_, _, base| base == "main")
        .times(1)
        .returning(|_, _, _| Wrote::Done(String::new()));

    let said = started(&mut world, &mocks).unwrap();

    assert_eq!(said, "solved as before and pushed");
    assert_eq!(world.pictured(KEY).base, "main");
    assert_eq!(world.state(KEY), Pr::InReview);
}

#[test]
fn a_conflict_solved_on_a_branch_nobody_can_reach_now_is_kept_and_goes_out_once_it_answers() {
    let mut world = solved_on_the_parent("solved-base-unread", PARENT_BRANCH);
    let mut mocks = Mocks::default();
    mocks.solved_in(&Solved::default());
    let git = &mut mocks.git;
    git.expect_expanded_url()
        .returning(|_| Some("https://github.com/acme/orders.git".into()));
    git.expect_resolve()
        .withf(|_, name| name == PARENT_UPSTREAM)
        .returning(|_, _| "aaaa111".parse().ok());
    let offline = Arc::new(AtomicBool::new(true));
    let reached = move |offline: &AtomicBool| {
        if offline.load(Ordering::SeqCst) {
            Err(Failed::Said("no network".into()))
        } else {
            Ok(())
        }
    };
    let seen = Arc::clone(&offline);
    git.expect_remote_head()
        .returning(move |_, _| reached(&seen).map(|()| "aaaa111".parse().ok()));
    let seen = Arc::clone(&offline);
    git.expect_fetch().returning(move |_, _| reached(&seen));
    mocks.checked_out("0000111");
    mocks.pushes_the_solved_conflict_once();

    let why = started(&mut world, &mocks).unwrap_err();
    assert!(matches!(why, Error::NotPushed(_)), "{why}");
    assert_eq!(world.state(KEY), Pr::ConflictsWithMain);

    offline.store(false, Ordering::SeqCst);
    let said = started(&mut world, &mocks).unwrap();
    assert_eq!(said, "the solved conflict was still to push: solved");
    assert_eq!(world.state(KEY), Pr::InReview);
}

fn waits_for_an_answer(name: &str) -> World {
    let mut world = solving(name);
    world.solved_at("bbbb222");
    world
}

fn kept_while_a_question_fails(world: &mut World, mocks: &Mocks, why: &str) {
    let note = format!("0000111 aaaa111 {UPSTREAM} bbbb222");

    let said = started(world, mocks).unwrap_err();

    assert!(matches!(said, Error::NotPushed(_)), "{said}");
    assert!(said.to_string().contains(why), "{said}");
    assert_eq!(world.sessions(), 0);
    assert_eq!(world.state(KEY), Pr::ConflictsWithMain);
    let kept = world.text_of_note("rebase-start", KEY);
    assert_eq!(kept, note);
}

fn goes_out_once_git_answers(world: &mut World, mocks: &Mocks) {
    let said = started(world, mocks).unwrap();
    assert_eq!(said, "the solved conflict was still to push: solved");
    assert_eq!(world.state(KEY), Pr::InReview);
}

fn pushes_once_after(fails_once: impl FnOnce(&mut MockGit)) -> Mocks {
    let mut mocks = Mocks::default();
    fails_once(&mut mocks.git);
    mocks.solved_in(&Solved::default());
    mocks.checked_out("0000111");
    mocks.pushes_the_solved_conflict_once();
    mocks
}

#[test]
fn a_solved_conflict_is_kept_when_git_cannot_say_its_head_and_goes_out_at_the_next_try() {
    let mut world = waits_for_an_answer("head-unread");
    let mocks = pushes_once_after(|git| {
        git.expect_head()
            .times(1)
            .returning(|_| Err(Failed::Said("index.lock exists".into())));
    });
    kept_while_a_question_fails(&mut world, &mocks, "index.lock exists");
    goes_out_once_git_answers(&mut world, &mocks);
}

#[test]
fn a_solved_conflict_is_kept_when_git_cannot_say_whether_a_rebase_is_open() {
    let mut world = waits_for_an_answer("open-unread");
    let mocks = pushes_once_after(|git| {
        git.expect_rebase_open()
            .times(1)
            .returning(|_| Err(Failed::Said("git did not start".into())));
    });
    kept_while_a_question_fails(&mut world, &mocks, "git did not start");
    goes_out_once_git_answers(&mut world, &mocks);
}

#[test]
fn a_solved_conflict_is_kept_while_the_last_result_or_its_note_cannot_be_read() {
    for unread in ["rebase-result", "rebase-start"] {
        let mut world = waits_for_an_answer("note-unread");
        world.keep_note("rebase-result", KEY, r#"{"state": "rebased"}"#);
        world.break_note(unread, KEY);
        let mocks = pushes_once_after(|_| {});
        kept_while_a_question_fails(&mut world, &mocks, "Invalid column type");
        world.mend_note(unread, KEY);
        goes_out_once_git_answers(&mut world, &mocks);
    }
}

fn parent_gone_with_no_merged_pr() -> Mocks {
    let mut mocks = Mocks::default();
    mocks.host.expect_state().return_const(PrState::Open);
    mocks.signed_in("me");
    mocks
        .host
        .expect_merged_under()
        .withf(|_, branch, _| branch == PARENT_BRANCH)
        .returning(|_, _, _| Ok(None));
    mocks
        .host
        .expect_merged_into()
        .returning(|_, _| Ok(Vec::new()));
    let git = &mut mocks.git;
    git.expect_fetch()
        .withf(|_, refs| refs.iter().any(|spec| spec.contains(PARENT_BRANCH)))
        .returning(|_, refs| panic!("the missing branch is fetched: {refs:?}"));
    git.expect_commits_between()
        .withf(|_, main, _| main == UPSTREAM)
        .returning(|_, _, _| Ok(vec!["0000111".parse().unwrap()]));
    git.expect_remote_head()
        .withf(|_, branch| branch == PARENT_BRANCH)
        .returning(|_, _| Ok(None));
    git.expect_head()
        .returning(|_| Ok("0000111".parse().unwrap()));
    git.expect_files().returning(|_, _| Ok(Vec::new()));
    mocks
}

#[test]
fn a_conflict_on_a_base_that_is_gone_says_what_to_do_and_is_rebased_once_the_pr_has_another() {
    let mut world = World::new("base-gone");
    let mut card = picture("0000111");
    card.main_diff.conflicts = true;
    card.base = PARENT_BRANCH.into();
    world.pr(KEY, Pr::ConflictsWithMain, card.clone());
    world.worktree();
    let mut mocks = parent_gone_with_no_merged_pr();
    mocks
        .git
        .expect_rebase_onto()
        .withf(|_, upstream, _| upstream == UPSTREAM)
        .times(1)
        .returning(|_, _, _| Ok(()));
    mocks.checked_out("0000111");
    mocks.pushes_the_solved_conflict_once();
    let sentence =
        "its base ORD-4-the-parent is gone from GitHub, and no merged PR of yours into main had it: \
        set another base on the PR's page";

    let said = started(&mut world, &mocks).unwrap();

    assert_eq!(said, sentence);
    let last = Last::read(&world.ctx(NOW), KEY).unwrap().unwrap();
    assert_eq!(last.state, "skipped");
    assert_eq!(last.text, format!("not rebased: {sentence}"));
    assert_eq!(world.note("rebase-start", KEY), None);
    assert_eq!(world.sessions(), 0);

    card.base = "main".into();
    world.picture(KEY, card);
    let said = started(&mut world, &mocks).unwrap();
    assert_eq!(said, "solved as before and pushed");
    assert_eq!(world.state(KEY), Pr::InReview);
}
