use prw_core::config::Settings;
use prw_core::table::Who;
use prw_store::keep::{Keep, Staged};
use serde_json::json;

use crate::waiting::Waiting;

use super::*;

const ON_TOP_OF_IT: (&str, &str, &str, &str) = (TOP, "ORD-7-the-top", "ffff666", "9999777");

fn rebase_now_below(world: &mut World, mocks: &Mocks) {
    let state_dir = world.state_dir.clone();
    let mut ctx = world.ctx(NOW);
    let lane = DirectCtx::on(&mut ctx);
    let (ok, body) =
        crate::now::Pressed::press_in(&lane, Ok(mocks.rebases(&state_dir)), &[KEY], false);
    assert!(ok, "{body}");
}

fn fix_session_ends(world: &mut World) {
    Record::remove(&mut world.conn, &"fix168".parse().unwrap()).unwrap();
}

fn fixed_above(world: &mut World) -> Stack {
    let stack = built_on(world);
    world.enter(ABOVE, Pr::Fixing);
    world.session_on(ABOVE, Kind::Fix);
    stack
}

fn built_on(world: &mut World) -> Stack {
    stacked(world, &[ON_TOP]);
    let mut stack = stack_of(world, &[ON_TOP]);
    stack.holds.push(("0000111", "dddd444"));
    stack
}

fn waits(world: &World) -> bool {
    world.note(Waiting::NOTE, ABOVE).is_some()
}

fn pressed_and_ended(world: &mut World) -> (Mocks, Arc<Stack>) {
    let (mocks, stack) = moving(fixed_above(world));
    rebase_now_below(world, &mocks);
    assert!(waits(world));
    fix_session_ends(world);
    (mocks, stack)
}

fn follows(world: &mut World, stack: &Stack) {
    assert_eq!(pushes_above(stack), 1);
    assert_eq!(world.state(ABOVE), Pr::InReview);
    assert!(!waits(world));
}

#[test]
fn a_pr_that_waits_says_so_once_and_says_once_that_it_moved() {
    let mut world = World::new("waits-lines");
    let (mocks, _) = moving(fixed_above(&mut world));

    let ((), lines) = prw_core::log::captured(|| {
        rebase_now_below(&mut world, &mocks);
        checked(&mut world, &mocks);
        checked(&mut world, &mocks);
        fix_session_ends(&mut world);
        checked(&mut world, &mocks);
        checked(&mut world, &mocks);
    });

    let said = |line: &str| lines.iter().filter(|one| *one == line).count();
    let waits = "orders#168: cannot move now, it moves onto #167's new head once it can";
    let moved = "orders#168: moved onto #167's new head, as your Rebase now asked";
    assert_eq!((said(waits), said(moved)), (1, 1), "{lines:?}");
}

#[test]
fn a_pr_that_waits_asks_github_nothing_while_its_session_works() {
    let mut world = World::new("waits-quiet");
    let (mocks, _) = moving(fixed_above(&mut world));
    rebase_now_below(&mut world, &mocks);

    checked(&mut world, &Mocks::default());

    assert!(waits(&world));
    assert_eq!(world.state(ABOVE), Pr::Fixing);
}

#[test]
fn a_pr_that_waits_moves_outside_the_working_hours_too() {
    let mut world = World::new("waits-hours");
    let (mocks, stack) = pressed_and_ended(&mut world);
    let now = prw_types::clock::local_minutes(NOW);
    let at = |minutes: i64| {
        let minutes = minutes.rem_euclid(24 * 60);
        format!("{:02}:{:02}", minutes / 60, minutes % 60)
    };
    let from = i64::from(now) + 60;
    let hours = json!({"on": true, "from": at(from), "to": at(from + 60)});
    Settings::put(&world.state_dir, &["working_hours"], hours).unwrap();
    assert!(!Settings::of(&world.state_dir).working_at(NOW));

    checked(&mut world, &mocks);

    follows(&mut world, &stack);
}

#[test]
fn a_pr_whose_own_job_ran_at_the_press_moves_once_the_job_ended() {
    let mut world = World::new("waits-job");
    let (mocks, stack) = moving(built_on(&mut world));
    world
        .reg
        .run_jobs_on(Arc::new(MockJobSpawning::runs(ABOVE)));
    rebase_now_below(&mut world, &mocks);
    checked(&mut world, &mocks);
    assert_eq!(pushes_above(&stack), 0);

    world
        .reg
        .run_jobs_on(Arc::new(MockJobSpawning::starts_none()));
    checked(&mut world, &mocks);

    follows(&mut world, &stack);
}

#[test]
fn a_pr_whose_conflict_session_worked_at_the_press_moves_once_it_ended_with_nothing_solved() {
    let mut world = World::new("waits-conflict");
    let stack = built_on(&mut world);
    world.enter(ABOVE, Pr::ConflictsWithMain);
    world.session_on(ABOVE, Kind::Conflict);
    Settings::put(&world.state_dir, &["solve_conflicts"], json!({"on": false})).unwrap();
    let (mocks, stack) = moving(stack);
    rebase_now_below(&mut world, &mocks);
    checked(&mut world, &mocks);
    assert_eq!(world.state(ABOVE), Pr::ConflictsWithMain);
    assert_eq!(pushes_above(&stack), 0);

    Record::remove(&mut world.conn, &"conflict168".parse().unwrap()).unwrap();
    checked(&mut world, &mocks);

    follows(&mut world, &stack);
}

#[test]
fn a_pr_whose_private_review_ran_at_the_press_moves_once_the_review_ended() {
    let mut world = World::new("waits-review");
    let (mocks, stack) = moving(built_on(&mut world));
    reviewed(&mut world, RUNNING);
    rebase_now_below(&mut world, &mocks);
    checked(&mut world, &mocks);
    assert!(waits(&world));
    assert_eq!(pushes_above(&stack), 0);

    reviewed(&mut world, &[("done", "session:review")]);
    checked(&mut world, &mocks);

    follows(&mut world, &stack);
}

#[test]
fn a_pr_whose_session_put_it_on_the_new_head_itself_waits_no_more() {
    let mut world = World::new("waits-stands");
    let mut stack = fixed_above(&mut world);
    stack.holds.push(("bbbb222", "dddd444"));
    let (mocks, stack) = moving(stack);
    world.keep_note(Waiting::NOTE, ABOVE, "167");
    world.keep_note(FROM, KEY, "0000111");
    let below = Picture {
        head: "bbbb222".parse().ok(),
        ..world.pictured(KEY)
    };
    world.picture(KEY, below);
    world.enter(KEY, Pr::InReview);
    fix_session_ends(&mut world);

    checked(&mut world, &mocks);

    assert!(!waits(&world));
    assert_eq!(world.state(ABOVE), Pr::Fixing);
    assert_eq!(pushes_above(&stack), 0);
}

#[test]
fn a_pr_goes_on_waiting_when_git_cannot_say_what_it_stood_on() {
    let mut world = World::new("waits-silent");
    let (mocks, stack) = pressed_and_ended(&mut world);
    stack.silent.lock().unwrap().push(("0000111", "dddd444"));
    checked(&mut world, &mocks);
    assert!(waits(&world));
    assert_eq!(pushes_above(&stack), 0);

    stack.silent.lock().unwrap().clear();
    checked(&mut world, &mocks);

    follows(&mut world, &stack);
}

#[test]
fn a_pr_waits_no_more_once_it_or_the_pr_below_is_closed_or_merged() {
    for (name, key, end) in [
        ("waits-closed", ABOVE, Pr::Closed),
        ("waits-merged", ABOVE, Pr::Merged),
        ("waits-below-closed", KEY, Pr::Closed),
        ("waits-below-merged", KEY, Pr::Merged),
    ] {
        let mut world = World::new(name);
        let (mocks, stack) = pressed_and_ended(&mut world);
        world.enter_by(key, end, Who::Check);

        checked(&mut world, &mocks);

        assert!(!waits(&world), "{name}");
        assert_eq!(pushes_above(&stack), 0, "{name}");
    }
}

#[test]
fn a_pr_waits_no_more_once_you_press_rebase_now_on_it() {
    let mut world = World::new("waits-pressed");
    let (mocks, stack) = pressed_and_ended(&mut world);
    world.enter(ABOVE, Pr::BehindMain);
    stack.lost.lock().unwrap().push(ABOVE_BRANCH);
    let state_dir = world.state_dir.clone();

    {
        let mut ctx = world.ctx(NOW);
        let lane = DirectCtx::on(&mut ctx);
        crate::now::Pressed::press_in(&lane, Ok(mocks.rebases(&state_dir)), &[ABOVE], false);
    }

    assert_eq!(pushes_above(&stack), 1);
    assert!(!waits(&world));
}

#[test]
fn a_pr_with_fixes_to_push_waits_for_the_push() {
    let mut world = World::new("waits-staged");
    let (mocks, stack) = pressed_and_ended(&mut world);
    world.enter_by(ABOVE, Pr::Staged, Who::ANY_SESSION);
    let staged = Staged {
        folder: String::new(),
        head: "dddd444".parse().ok(),
        read: None,
    };
    Keep::on(&world.conn)
        .put_staged(ABOVE, &staged, NOW)
        .unwrap();
    checked(&mut world, &mocks);
    assert_eq!(world.state(ABOVE), Pr::Staged);
    assert_eq!(pushes_above(&stack), 0);

    Keep::on(&world.conn).clear_staged(ABOVE).unwrap();
    world.enter(ABOVE, Pr::Pushing);
    checked(&mut world, &mocks);
    assert_eq!(world.state(ABOVE), Pr::Pushing);
    assert_eq!(pushes_above(&stack), 0);

    world.enter(ABOVE, Pr::InReview);
    checked(&mut world, &mocks);

    follows(&mut world, &stack);
}

#[test]
fn a_pr_that_waits_leaves_your_call_and_stopped_to_you() {
    for (name, state, by) in [
        ("waits-call", Pr::YourCall, Who::App),
        ("waits-stopped", Pr::Stopped, Who::You),
    ] {
        let mut world = World::new(name);
        let (mocks, stack) = pressed_and_ended(&mut world);
        world.enter_by(ABOVE, state, by);

        checked(&mut world, &mocks);
        assert_eq!(world.state(ABOVE), state);
        assert!(waits(&world), "{name}");

        world.enter_by(ABOVE, Pr::Fixing, Who::You);
        checked(&mut world, &mocks);
        follows(&mut world, &stack);
    }
}

#[test]
fn a_move_that_failed_is_tried_again_only_at_a_new_head() {
    let mut world = World::new("waits-lost");
    let (mocks, stack) = moving(fixed_above(&mut world));
    rebase_now_below(&mut world, &mocks);
    let on = |world: &mut World, tip: &str| {
        let card = Picture {
            tip: tip.parse().ok(),
            ..world.pictured(ABOVE)
        };
        world.picture(ABOVE, card);
    };
    on(&mut world, "bbbb222");
    fix_session_ends(&mut world);
    stack.lost.lock().unwrap().push(ABOVE_BRANCH);
    checked(&mut world, &mocks);
    stack.lost.lock().unwrap().clear();
    let before = world.moves(ABOVE);
    checked(&mut world, &mocks);
    assert_eq!(pushes_above(&stack), 1);
    assert_eq!(world.moves(ABOVE), before);
    assert!(waits(&world));

    on(&mut world, "cccc333");
    checked(&mut world, &mocks);

    assert_eq!(pushes_above(&stack), 2);
    assert!(!waits(&world));
}

#[test]
fn a_pr_on_top_of_a_follower_waits_for_its_own_session_too() {
    for (name, lower_works) in [("waits-chain", false), ("waits-chain-both", true)] {
        let mut world = World::new(name);
        stacked(&mut world, &[ON_TOP, ON_TOP_OF_IT]);
        if lower_works {
            world.enter(ABOVE, Pr::Fixing);
            world.session_on(ABOVE, Kind::Fix);
        }
        world.enter(TOP, Pr::Fixing);
        world.session_on(TOP, Kind::Fix);
        let mut stack = stack_of(&world, &[ON_TOP, ON_TOP_OF_IT]);
        stack.holds.push(("0000111", "dddd444"));
        stack.holds.push(("dddd444", "ffff666"));
        let (mocks, stack) = moving(stack);
        rebase_now_below(&mut world, &mocks);
        if lower_works {
            fix_session_ends(&mut world);
            checked(&mut world, &mocks);
        }
        follows(&mut world, &stack);
        assert_eq!(world.state(TOP), Pr::Fixing, "{name}");
        assert_eq!(world.note(Waiting::NOTE, TOP).as_deref(), Some("168"));

        Record::remove(&mut world.conn, &"fix169".parse().unwrap()).unwrap();
        checked(&mut world, &mocks);

        assert_eq!(world.state(TOP), Pr::InReview, "{name}");
        assert_eq!(world.note(Waiting::NOTE, TOP), None);
        let pushed = stack.seen.lock().unwrap().pushed.last().cloned();
        assert_eq!(pushed.as_deref(), Some("ORD-7-the-top ffff666"), "{name}");
    }
}

#[test]
fn a_check_or_a_job_leaves_no_pr_waiting() {
    for (name, by) in [("waits-check", By::Check), ("waits-by-job", By::Job)] {
        let mut world = World::new(name);
        let (mocks, stack) = moving(fixed_above(&mut world));
        let state_dir = world.state_dir.clone();

        mocks
            .rebases(&state_dir)
            .run(&mut world.ctx(NOW), KEY, by)
            .unwrap();

        assert_eq!(world.state(ABOVE), Pr::Fixing, "{name}");
        assert_eq!(pushes_above(&stack), 0, "{name}");
        assert!(!waits(&world), "{name}");
    }
}

#[test]
fn a_pr_with_no_step_to_behind_main_at_the_press_moves_once_it_has_one() {
    let mut world = World::new("waits-no-step");
    let stack = built_on(&mut world);
    world.enter(ABOVE, Pr::Fixing);
    world.enter_by(ABOVE, Pr::Staged, Who::ANY_SESSION);
    let (mocks, stack) = moving(stack);

    rebase_now_below(&mut world, &mocks);
    assert_eq!(world.state(ABOVE), Pr::Staged);
    assert!(waits(&world));

    world.enter(ABOVE, Pr::Pushing);
    world.enter(ABOVE, Pr::InReview);
    checked(&mut world, &mocks);

    follows(&mut world, &stack);
}

#[test]
fn a_pr_whose_late_move_meets_a_conflict_waits_no_more_and_says_conflicts() {
    let mut world = World::new("waits-clash");
    let (mocks, stack) = pressed_and_ended(&mut world);
    stack.clashes.lock().unwrap().push(ABOVE);

    checked(&mut world, &mocks);

    assert_eq!(world.state(ABOVE), Pr::ConflictsWithMain);
    assert_eq!(pushes_above(&stack), 0);
    assert!(!waits(&world));
}
