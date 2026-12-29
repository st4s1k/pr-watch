use std::sync::Arc;

use prw_core::config::Settings;
use prw_pr::picture::Picture;
use prw_pr::pr::Pr;
use prw_sessions::record::Record;
use prw_sessions::testhelp::TestSessions;
use prw_store::prjob::MockJobSpawning;
use serde_json::json;

use crate::turn::Turn;
use crate::world::{letters, picture, Mocks, Solved, World, KEY, NOW, PARENT_BRANCH};

use super::*;

const DAY_BEGAN: i64 = 20_000 * 86_400;

fn auto_rebasing(world: &World) {
    Settings::put(&world.state_dir, &["auto_rebase"], json!({"on": true})).unwrap();
}

fn acted(world: &mut World, mocks: &Mocks, now: i64) {
    let state_dir = world.state_dir.clone();
    Act::each(&mut world.ctx(now), mocks.rebases(&state_dir)).unwrap();
}

fn behind(name: &str, state: Pr) -> World {
    let mut world = World::new(name);
    let mut card = picture("0000111");
    card.main_diff.behind_main = true;
    world.pr(KEY, state, card);
    world.worktree();
    world
}

fn pushes_nothing() -> Mocks {
    let mut mocks = Mocks::default();
    mocks.git.expect_push_leased().never();
    mocks
}

#[test]
fn nothing_is_rebased_outside_the_working_hours_and_inside_it_is() {
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    let mut world = behind("hours", Pr::BehindMain);
    auto_rebasing(&world);
    let hours = json!({"on": true, "from": "08:00", "to": "19:00"});
    Settings::put(&world.state_dir, &["working_hours"], hours).unwrap();

    acted(&mut world, &pushes_nothing(), DAY_BEGAN + 22 * 3600);
    assert_eq!(world.state(KEY), Pr::BehindMain);

    let mut mocks = Mocks::default();
    mocks.rebases_and_lands(None, "Rebased on main");
    acted(&mut world, &mocks, DAY_BEGAN + 10 * 3600);
    assert_eq!(world.state(KEY), Pr::InReview);
}

#[test]
fn a_pr_that_cannot_be_read_stops_no_rebase_of_another() {
    let mut world = behind("act-unread", Pr::BehindMain);
    auto_rebasing(&world);
    let unread = "orders#100";
    world.pr(unread, Pr::BehindMain, picture("eeee555"));
    world.damage_picture(unread);
    let mut mocks = Mocks::default();
    mocks.rebases_and_lands(None, "Rebased on main");

    let ((), said) = log::captured(|| acted(&mut world, &mocks, NOW));

    assert_eq!(world.state(KEY), Pr::InReview);
    assert!(said[1].starts_with(&format!("{unread}: ")), "{said:?}");
}

#[test]
fn auto_rebase_clears_cached_behind_main_and_behind_by() {
    let mut world = World::new("clears-behind");
    let mut card = picture("0000111");
    card.main_diff.behind_main = true;
    card.behind_by = 3;
    world.pr(KEY, Pr::BehindMain, card);
    world.worktree();
    auto_rebasing(&world);
    let mut mocks = Mocks::default();
    mocks.rebases_and_lands(None, "Rebased on main");
    acted(&mut world, &mocks, NOW);
    assert_eq!(world.state(KEY), Pr::InReview);
    let kept = prw_pr::picture::Picture::kept(&world.conn, KEY).unwrap();
    assert!(!kept.main_diff.behind_main);
    assert_eq!(kept.behind_by, 0);
    assert_ne!(kept.head_str(), "0000111");
}

#[test]
fn behind_main_waits_for_its_switch() {
    let mut world = behind("switch-off", Pr::BehindMain);
    let mocks = pushes_nothing();
    acted(&mut world, &mocks, NOW);
    acted(&mut world, &mocks, NOW);
    assert_eq!(world.state(KEY), Pr::BehindMain);
}

#[test]
fn auto_rebase_leaves_a_pr_in_your_call_alone() {
    let mut world = behind("your-call", Pr::YourCall);
    auto_rebasing(&world);
    acted(&mut world, &pushes_nothing(), NOW);
    assert_eq!(world.state(KEY), Pr::YourCall);
}

#[test]
fn auto_rebase_moves_a_pr_whose_parent_squash_merged_onto_main() {
    let mut world = World::new("squashed-check");
    let mut conflicted = picture("0000111");
    conflicted.main_diff.conflicts = true;
    world.pr(KEY, Pr::ConflictsWithMain, conflicted);
    world.worktree();
    auto_rebasing(&world);
    let mut mocks = Mocks::default();
    mocks.rebases_and_lands(Some("aaaa166"), "#166 merged; rebased on main");
    mocks.squash_merged();
    mocks.stands_on_the_merged_head();
    acted(&mut world, &mocks, NOW);
    assert_eq!(world.state(KEY), Pr::InReview);
    assert_eq!(world.sessions(), 0);
}

#[test]
fn a_fixing_pr_behind_main_with_no_session_falls_behind() {
    let mut world = behind("fixing-alone", Pr::Fixing);
    acted(&mut world, &pushes_nothing(), NOW);
    assert_eq!(world.state(KEY), Pr::BehindMain);
}

#[test]
fn a_check_hands_a_rebase_to_its_job_and_leaves_a_pr_whose_job_runs() {
    for (name, jobs) in [
        ("handed", MockJobSpawning::starts_once(KEY, PrWork::Rebase)),
        ("runs", MockJobSpawning::runs(KEY)),
    ] {
        let mut world = behind(name, Pr::BehindMain);
        auto_rebasing(&world);
        world.reg.run_jobs_on(Arc::new(jobs));
        acted(&mut world, &pushes_nothing(), NOW);
        assert_eq!(world.state(KEY), Pr::BehindMain, "{name}");
    }
}

#[test]
fn a_check_hands_a_conflict_to_its_job() {
    let mut world = World::new("conflict-handed");
    let mut card = picture("0000111");
    card.main_diff.conflicts = true;
    world.pr(KEY, Pr::ConflictsWithMain, card);
    let jobs = MockJobSpawning::starts_once(KEY, PrWork::Conflict);
    world.reg.run_jobs_on(Arc::new(jobs));
    acted(&mut world, &pushes_nothing(), NOW);
    assert_eq!(world.state(KEY), Pr::ConflictsWithMain);
    assert_eq!(world.sessions(), 0);
}

fn solved_but_not_pushed(name: &str) -> (World, Mocks) {
    let mut world = World::new(name);
    let mut card = picture("0000111");
    card.main_diff.conflicts = true;
    world.pr(KEY, Pr::ConflictsWithMain, card);
    world.conflict_session();
    world.solved_at("bbbb222");
    let mut mocks = Mocks::default();
    mocks.solved_in(&Solved::default());
    mocks.checked_out("0000111");
    (world, mocks)
}

#[test]
fn a_check_hands_a_solved_conflict_that_was_not_pushed_to_its_job() {
    let (mut world, mut mocks) = solved_but_not_pushed("unpushed-handed");
    mocks.git.expect_push_leased().never();
    let jobs = MockJobSpawning::starts_once(KEY, PrWork::ConflictPush);
    world.reg.run_jobs_on(Arc::new(jobs));
    let ((), lines) = prw_core::log::captured(|| acted(&mut world, &mocks, NOW));
    assert_eq!(
        lines,
        [format!("{KEY}: push of the solved conflict started")]
    );
    assert_eq!(world.state(KEY), Pr::ConflictsWithMain);
}

#[test]
fn a_solved_conflict_whose_push_fails_again_says_so_and_goes_out_at_the_check_after() {
    let (mut world, mut mocks) = solved_but_not_pushed("unpushed-again");
    mocks.push_fails_once();
    mocks.pushes_the_solved_conflict_once();

    let ((), lines) = prw_core::log::captured(|| acted(&mut world, &mocks, NOW));
    let said = format!("{KEY}: its solved conflict is not pushed yet: the push failed, the next check tries again: no network");
    assert_eq!(lines.last(), Some(&said), "{lines:?}");
    assert_eq!(world.state(KEY), Pr::ConflictsWithMain);

    acted(&mut world, &mocks, NOW + 120);
    assert_eq!(world.state(KEY), Pr::InReview);
}

#[test]
fn auto_rebase_pushes_a_solved_conflict_whose_session_ended_and_never_solves_it_again() {
    for solve_conflicts in [true, false] {
        let (mut world, mut mocks) = solved_but_not_pushed("unpushed-auto-rebase");
        Record::remove(&mut world.conn, &"conflict167".parse().unwrap()).unwrap();
        auto_rebasing(&world);
        let solve = json!({"on": solve_conflicts});
        Settings::put(&world.state_dir, &["solve_conflicts"], solve).unwrap();
        mocks.git.expect_files().returning(|_, _| Ok(Vec::new()));
        mocks.pushes_the_solved_conflict_once();

        acted(&mut world, &mocks, NOW);

        assert_eq!(world.state(KEY), Pr::InReview, "Solve: {solve_conflicts}");
    }
}

fn solved_and_git_fails_once(name: &str) -> (World, Mocks) {
    let mut mocks = Mocks::default();
    mocks
        .git
        .expect_head()
        .times(1)
        .returning(|_| Err(prw_core::git::Failed::Said("index.lock exists".into())));
    let (mut world, _) = solved_but_not_pushed(name);
    Record::remove(&mut world.conn, &"conflict167".parse().unwrap()).unwrap();
    mocks.solved_in(&Solved::default());
    mocks.checked_out("0000111");
    mocks.git.expect_push_leased().never();
    (world, mocks)
}

const NOT_ANSWERED: &str = "orders#167: its solved conflict is not pushed yet: index.lock exists";

#[test]
fn a_solved_conflict_git_gives_no_answer_about_is_left_alone_and_the_next_pr_gets_its_turn() {
    let next = "orders#168";
    let (mut world, mocks) = solved_and_git_fails_once("unanswered");
    auto_rebasing(&world);
    let mut card = picture("0000222");
    card.main_diff.behind_main = true;
    world.pr(next, Pr::BehindMain, card);
    let jobs = MockJobSpawning::starts_once(next, PrWork::Rebase);
    world.reg.run_jobs_on(Arc::new(jobs));

    let ((), lines) = log::captured(|| acted(&mut world, &mocks, NOW));

    assert_eq!(
        lines,
        [NOT_ANSWERED.to_string(), format!("{next}: rebase started")]
    );
    assert_eq!(world.state(KEY), Pr::ConflictsWithMain);
}

#[test]
fn a_solved_conflict_git_gives_no_answer_about_is_handed_to_no_job() {
    let (mut world, mocks) = solved_and_git_fails_once("unanswered-job");
    world
        .reg
        .run_jobs_on(Arc::new(MockJobSpawning::starts_none()));

    let ((), lines) = log::captured(|| acted(&mut world, &mocks, NOW));

    assert_eq!(lines, [NOT_ANSWERED]);
}

#[test]
fn a_pr_whose_base_is_gone_says_so_on_its_card_and_is_asked_about_again_at_each_check() {
    for (name, state) in [
        ("gone-behind", Pr::BehindMain),
        ("gone-conflict", Pr::ConflictsWithMain),
    ] {
        let mut world = World::new(name);
        let mut card = Picture {
            base: PARENT_BRANCH.into(),
            tip: "aaaa111".parse().ok(),
            ..picture("0000111")
        };
        card.main_diff.conflicts = state == Pr::ConflictsWithMain;
        world.pr(KEY, state, card);
        world.worktree();
        auto_rebasing(&world);
        let mut mocks = pushes_nothing();
        mocks.signed_in("me");
        mocks.host.expect_commits().returning(|_, _| Ok(vec![]));
        mocks
            .host
            .expect_merged_under()
            .times(2)
            .returning(|_, _, _| Ok(None));
        mocks.git.expect_remote_head().returning(|_, _| Ok(None));
        mocks
            .git
            .expect_head()
            .returning(|_| Ok("0000111".parse().unwrap()));
        mocks.git.expect_files().returning(|_, _| Ok(vec![]));
        mocks.git.expect_rebase_onto().never();
        mocks.checked_out("0000111");

        acted(&mut world, &mocks, NOW);
        acted(&mut world, &mocks, NOW + 120);

        assert_eq!(world.state(KEY), state, "{name}");
        let last = Last::read(&world.ctx(NOW), KEY).unwrap().unwrap();
        assert_eq!(
            last.text,
            "not rebased: its base ORD-4-the-parent is gone from GitHub, and no merged PR of yours into main had it: \
             set another base on the PR's page",
            "{name}"
        );
    }
}

#[test]
fn a_rebase_job_waits_for_the_rebase_of_another_pr_and_then_lands() {
    let mut world = behind("turn-wait", Pr::BehindMain);
    auto_rebasing(&world);
    let mut mocks = Mocks::default();
    mocks.rebases_and_lands(None, "Rebased on main");
    let state_dir = world.state_dir.clone();
    let another = Turn::take(&state_dir, "orders#168", By::Job).unwrap();
    let (told, hears) = std::sync::mpsc::sync_channel(1);
    std::thread::scope(|scope| {
        let job = scope.spawn(|| {
            told.send(()).unwrap();
            Act::one(&mut world.ctx(NOW), mocks.rebases(&state_dir), KEY).unwrap();
        });
        hears.recv().unwrap();
        drop(another);
        job.join().unwrap();
    });
    assert_eq!(world.state(KEY), Pr::InReview);
}

#[test]
fn a_rebase_job_of_a_pr_moved_by_hand_meanwhile_does_nothing() {
    let mut world = behind("by-hand", Pr::YourCall);
    auto_rebasing(&world);
    let state_dir = world.state_dir.clone();
    let mocks = pushes_nothing();
    Act::one(&mut world.ctx(NOW), mocks.rebases(&state_dir), KEY).unwrap();
    assert_eq!(world.state(KEY), Pr::YourCall);
}

#[test]
fn a_check_leaves_the_folder_of_a_live_conflict_session_alone() {
    let mut world = World::new("live-conflict");
    let mut card = picture("0000111");
    card.main_diff.conflicts = true;
    world.pr(KEY, Pr::ConflictsWithMain, card);
    world.conflict_session();
    let mut mocks = pushes_nothing();
    mocks.signed_in("me");
    mocks.checked_out("0000111");
    mocks
        .git
        .expect_head()
        .returning(|_| Ok("cccc333".parse().unwrap()));
    mocks.git.expect_files().returning(|_, _| Ok(vec![]));
    let moved = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let seen = std::sync::Arc::clone(&moved);
    mocks.git.expect_detach().returning(move |_, _| {
        seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        Err(prw_core::git::Failed::Said("the test ends here".into()))
    });
    acted(&mut world, &mocks, NOW);
    assert_eq!(
        moved.load(std::sync::atomic::Ordering::SeqCst),
        0,
        "the solved commits left the folder while their push still ran"
    );
}

#[test]
fn staged_files_at_the_prs_own_head_ask_you_at_once() {
    let mut world = behind("staged-at-head", Pr::BehindMain);
    auto_rebasing(&world);
    let mut mocks = pushes_nothing();
    mocks.signed_in("me");
    mocks.checked_out("0000111");
    mocks
        .git
        .expect_head()
        .returning(|_| Ok("0000111".parse().unwrap()));
    mocks
        .git
        .expect_files()
        .returning(|_, _| Ok(vec!["src/a.rs".into()]));
    mocks.git.expect_rebasing_from().returning(|_| None);
    mocks.host.expect_commits().returning(|_, _| Ok(vec![]));
    mocks.git.expect_rebase_onto().returning(|_, _, _| {
        Err(prw_core::git::Failed::Said(
            "error: cannot rebase: Your index contains uncommitted changes.".into(),
        ))
    });
    acted(&mut world, &mocks, NOW);
    acted(&mut world, &mocks, NOW + 120);
    assert_eq!(world.state(KEY), Pr::YourCall);
}

#[test]
fn staged_files_at_the_prs_own_head_never_call_rebase_onto_and_stay_your_call() {
    let mut world = behind("staged-at-head-no-loop", Pr::BehindMain);
    auto_rebasing(&world);
    let mut mocks = pushes_nothing();
    mocks.signed_in("me");
    mocks.checked_out("0000111");
    mocks
        .git
        .expect_head()
        .returning(|_| Ok("0000111".parse().unwrap()));
    mocks
        .git
        .expect_files()
        .returning(|_, _| Ok(vec!["src/a.rs".into()]));
    mocks.git.expect_rebasing_from().returning(|_| None);
    mocks.git.expect_rebase_onto().never();
    acted(&mut world, &mocks, NOW);
    assert_eq!(world.state(KEY), Pr::YourCall);
    acted(&mut world, &mocks, NOW + 120);
    assert_eq!(world.state(KEY), Pr::YourCall);
}

fn said_by_a_check(world: &mut World) -> Vec<String> {
    let mocks = pushes_nothing();
    log::captured(|| acted(world, &mocks, NOW)).1
}

const UNREAD: &str = "PR Watch cannot read its sessions right now: ";

#[test]
fn a_pr_your_session_may_hold_is_left_alone_while_the_sessions_cannot_be_read() {
    let on_ticket = |conflicts: bool| {
        let mut card = Picture {
            ticket: "ORD-5".parse().ok(),
            ..picture("0000111")
        };
        card.main_diff.behind_main = !conflicts;
        card.main_diff.conflicts = conflicts;
        card
    };
    for (name, state, conflicts) in [
        ("behind-unread", Pr::BehindMain, false),
        ("conflict-unread", Pr::ConflictsWithMain, true),
    ] {
        let mut world = World::new(name);
        world.pr(KEY, state, on_ticket(conflicts));
        auto_rebasing(&world);
        world
            .reg
            .run_jobs_on(Arc::new(MockJobSpawning::starts_none()));
        TestSessions::yours(&world.folder, "ORD-5 by hand").unwrap();
        let damaged = "fix-shop-9".parse().unwrap();
        TestSessions::damaged_running(&mut world.conn, &damaged).unwrap();

        let said = said_by_a_check(&mut world);
        assert_eq!(world.state(KEY), state, "{name}");
        assert!(
            said.len() == 1 && said[0].starts_with(&format!("{KEY}: {UNREAD}")),
            "{name}: {said:?}"
        );

        Record::remove(&mut world.conn, &damaged).unwrap();
        let said = said_by_a_check(&mut world);
        assert!(
            said.iter()
                .any(|line| line.contains("ORD-5 is held by your session ORD-5 by hand")),
            "{name}: {said:?}"
        );
    }
}

#[test]
fn a_pr_whose_holder_cannot_be_read_takes_no_turn_from_the_other_prs() {
    let other = "orders#168";
    let mut world = behind("unread-others", Pr::BehindMain);
    let mut card = picture("0000222");
    card.main_diff.behind_main = true;
    world.pr(other, Pr::BehindMain, card);
    auto_rebasing(&world);
    world.keep_note(prw_pr::autofix::CLAIMED, other, "a terminal");
    TestSessions::damaged_running(&mut world.conn, &"fix-shop-9".parse().unwrap()).unwrap();

    let said = said_by_a_check(&mut world);

    assert_eq!(said.len(), 3, "{said:?}");
    for (line, begins) in said.iter().zip([
        format!("{KEY}: {UNREAD}"),
        format!("{other}: your session was not told: {UNREAD}"),
        format!("{other}: left alone: {other} is claimed by a terminal"),
    ]) {
        assert!(line.starts_with(&begins), "{line}");
    }
}

#[test]
fn a_damaged_session_that_ended_stops_no_rebase() {
    let mut world = behind("ended-unread", Pr::BehindMain);
    auto_rebasing(&world);
    TestSessions::damaged_ended(&mut world.conn, &"fix-shop-9".parse().unwrap()).unwrap();
    let mut mocks = Mocks::default();
    mocks.rebases_and_lands(None, "Rebased on main");

    acted(&mut world, &mocks, NOW);

    assert_eq!(world.state(KEY), Pr::InReview);
}

#[test]
fn a_pr_your_session_holds_is_left_alone_beside_a_damaged_session_that_ended() {
    let mut world = World::new("ended-unread-held");
    let mut card = Picture {
        ticket: "ORD-5".parse().ok(),
        ..picture("0000111")
    };
    card.main_diff.behind_main = true;
    world.pr(KEY, Pr::BehindMain, card);
    auto_rebasing(&world);
    TestSessions::yours(&world.folder, "ORD-5 by hand").unwrap();
    TestSessions::damaged_ended(&mut world.conn, &"fix-shop-9".parse().unwrap()).unwrap();

    let said = said_by_a_check(&mut world);

    assert_eq!(world.state(KEY), Pr::BehindMain);
    assert!(
        said.iter()
            .any(|line| line.contains("ORD-5 is held by your session ORD-5 by hand")),
        "{said:?}"
    );
}

#[test]
fn your_session_is_told_of_a_plain_rebase_when_its_pr_goes_into_main() {
    for (state, text) in [
        (
            Pr::BehindMain,
            "orders#167 is Behind main: origin/main moved on. Your session holds it, so PR Watch does not rebase it. \
             Rebase `ORD-5-the-thing` onto origin/main and push it.",
        ),
        (
            Pr::ConflictsWithMain,
            "orders#167 conflicts with main at aaaa111. Your session holds it, so PR Watch starts no rebase. Rebase \
             `ORD-5-the-thing` onto origin/main, solve each file, run the tests, `git add` your fixes, then run \
             `ticket-workflow fixes-staged orders 167 --folder <your folder>`. PR Watch pushes it with a lease on \
             origin's head.",
        ),
    ] {
        let mut world = World::new("told-into-main");
        let card = Picture {
            ticket: "ORD-5".parse().ok(),
            tip: "aaaa111".parse().ok(),
            ..picture("0000111")
        };
        world.pr(KEY, state, card);
        auto_rebasing(&world);
        world.your_session("ORD-5 by hand");
        let mut mocks = pushes_nothing();
        let heard = mocks.hears();
        if state == Pr::ConflictsWithMain {
            world.worktree();
            mocks.signed_in("me");
            mocks.checked_out("0000111");
            mocks
                .git
                .expect_head()
                .returning(|_| Ok("0000111".parse().unwrap()));
            mocks.git.expect_files().returning(|_, _| Ok(vec![]));
            mocks
                .host
                .expect_merged_into()
                .times(1)
                .returning(|_, _| Ok(vec![]));
            mocks
                .git
                .expect_commits_between()
                .returning(|_, _, _| Ok(vec![]));
        }

        acted(&mut world, &mocks, NOW);

        assert_eq!(letters(&heard), [text]);
    }
}

#[test]
fn your_session_is_told_to_rebase_onto_main_from_merged_bases_old_head() {
    let mut world = World::new("told-merged-base");
    let mut card = Picture {
        ticket: "ORD-5".parse().ok(),
        tip: "aaaa111".parse().ok(),
        ..picture("0000111")
    };
    card.main_diff.conflicts = true;
    world.pr(KEY, Pr::ConflictsWithMain, card);
    world.worktree();
    auto_rebasing(&world);
    world.your_session("ORD-5 by hand");
    prw_push::rebasedfrom::RebasedFrom::add(&world.conn, "orders#166", "1111aaa").unwrap();
    let mut mocks = pushes_nothing();
    let heard = mocks.hears();
    mocks.signed_in("me");
    mocks.checked_out("0000111");
    mocks
        .git
        .expect_head()
        .returning(|_| Ok("0000111".parse().unwrap()));
    mocks.git.expect_files().returning(|_, _| Ok(vec![]));
    mocks.host.expect_set_base().never();
    mocks.host.expect_merged_into().times(1).returning(|_, _| {
        Ok(vec![(
            prw_types::PrNumber::new(166),
            "aaaa166".parse().unwrap(),
        )])
    });
    mocks.git.expect_commits_between().returning(|_, _, _| {
        Ok(["0000111", "1111aaa"]
            .map(|sha| sha.parse().unwrap())
            .into())
    });
    mocks
        .git
        .expect_merge_base()
        .returning(|_, _, _| Ok("1111aaa".parse().unwrap()));
    mocks.git.expect_is_ancestor().returning(|_, _, _| true);

    acted(&mut world, &mocks, NOW);
    acted(&mut world, &mocks, NOW + 120);

    let sent = letters(&heard);
    assert_eq!(sent.len(), 1, "{sent:?}");
    assert!(
        sent[0].contains("git rebase --onto origin/main 1111aaa"),
        "{sent:?}"
    );
}

#[test]
fn your_session_is_told_to_rebase_onto_main_when_its_deleted_base_merged() {
    let mut world = World::new("told-deleted-base");
    let mut card = Picture {
        base: PARENT_BRANCH.into(),
        ticket: "ORD-5".parse().ok(),
        tip: "aaaa111".parse().ok(),
        ..picture("0000111")
    };
    card.main_diff.conflicts = true;
    world.pr(KEY, Pr::ConflictsWithMain, card);
    world.worktree();
    auto_rebasing(&world);
    world.your_session("ORD-5 by hand");
    prw_push::rebasedfrom::RebasedFrom::add(&world.conn, "orders#166", "1111aaa").unwrap();
    let mut mocks = pushes_nothing();
    let heard = mocks.hears();
    mocks.signed_in("me");
    mocks.checked_out("0000111");
    mocks
        .git
        .expect_head()
        .returning(|_| Ok("0000111".parse().unwrap()));
    mocks.git.expect_files().returning(|_, _| Ok(vec![]));
    mocks.host.expect_set_base().never();
    mocks.git.expect_remote_head().returning(|_, _| Ok(None));
    mocks
        .host
        .expect_merged_under()
        .times(1)
        .returning(|_, _, _| {
            Ok(Some((
                prw_types::PrNumber::new(166),
                "aaaa166".parse().unwrap(),
            )))
        });
    mocks
        .git
        .expect_is_ancestor()
        .returning(|_, old, new| old == "1111aaa" && new == "0000111");
    mocks
        .git
        .expect_merge_base()
        .returning(|_, _, _| Ok("1111aaa".parse().unwrap()));

    acted(&mut world, &mocks, NOW);
    acted(&mut world, &mocks, NOW + 120);

    let sent = letters(&heard);
    assert_eq!(sent.len(), 1, "{sent:?}");
    assert!(
        sent[0].contains("git rebase --onto origin/main 1111aaa"),
        "{sent:?}"
    );
    assert!(
        !sent[0].contains(&format!("origin/{PARENT_BRANCH}")),
        "{sent:?}"
    );
}

#[test]
fn an_unreadable_sessions_table_stops_rebase_at_once() {
    let mut world = World::new("rebase-sessions-gone");
    auto_rebasing(&world);
    for key in ["orders#101", "orders#102", "orders#103"] {
        let mut card = picture("0000111");
        card.main_diff.behind_main = true;
        world.pr(key, Pr::BehindMain, card);
    }
    prw_store::testhelp::TestDb::rename_table(&world.state_dir.db(), "sessions", "sessions_gone")
        .unwrap();
    let mocks = pushes_nothing();
    let state_dir = world.state_dir.clone();

    let (done, said) = log::captured(|| Act::each(&mut world.ctx(NOW), mocks.rebases(&state_dir)));

    let why = done.expect_err("store error must stop the step");
    assert!(why.store, "{why:?}");
    assert!(said.is_empty(), "{said:?}");
}

#[test]
fn gate_reopen_skips_conflicts_when_conflict_is_resolved() {
    use prw_core::plan::Plan;
    use prw_pr::engine::PrGate;
    use prw_pr::picture::Review;

    let mut world = World::new("rebase-gate-reopen-resolved");
    let reopen = NOW + 3600;
    std::env::set_var("PRW_NOW", prw_types::clock::stamp(NOW));
    std::fs::write(
        world.state_dir.config(),
        serde_json::json!({
            "me": "me",
            "repos": [{"repo": "acme/orders", "name": "orders"}],
            "auto_rebase": {"on": true},
            "solve_conflicts": {"on": true},
            "sessions": {"cli": "claude", "usage_fallback": false},
            "usage": {"read": true, "stop_window": 90}
        })
        .to_string(),
    )
    .unwrap();
    let mut conflicted = picture("0000111");
    conflicted.main_diff.conflicts = true;
    world.pr(KEY, Pr::ConflictsWithMain, conflicted);
    {
        let mut ctx = world.ctx(NOW);
        let pr = PullRequest::load(&ctx, KEY).unwrap();
        pr.hold_for_gate(&mut ctx, Pr::ConflictsWithMain, "5 h stop", reopen)
            .unwrap();
    }
    let mut resolved = picture("0000111");
    resolved.reviews.push(Review {
        mine: true,
        head: "0000111".parse().ok(),
        ..Review::default()
    });
    prw_store::keep::Keep::on(&world.conn)
        .put_picture(
            prw_pr::engine::PR,
            KEY,
            NOW + 30,
            &serde_json::to_string(&resolved).unwrap(),
        )
        .unwrap();

    let mut mocks = pushes_nothing();
    mocks.claude.expect_plan().returning(move || {
        Ok(Plan {
            week: 10.0,
            week_reset: prw_types::clock::stamp(reopen),
            window: Some(10.0),
            window_reset: Some(prw_types::clock::stamp(reopen)),
            kind: None,
        })
    });
    mocks.sessions.expect_start().never();
    acted(&mut world, &mocks, NOW + 60);

    assert_eq!(world.state(KEY), Pr::WaitsForApproval);
    assert_eq!(PrGate::read(&world.conn, KEY).unwrap(), None);
    std::env::remove_var("PRW_NOW");
}
