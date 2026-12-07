use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use prw_pr::pr::Pr;
use prw_store::checkouts::UNSAVED;
use prw_types::prkey::PrKey;

use crate::world::{picture, Mocks, World, KEY, NOW};

use super::*;

fn in_your_call(name: &str) -> World {
    let mut world = World::holding(name, Pr::Fixing, picture());
    world.enter(
        Pr::YourCall,
        &format!("{FIX_STOPPED} 3 times: {UNSAVED} in the folder"),
    );
    let pr: PrKey = KEY.parse().unwrap();
    let place = world.state_dir.pr_worktree(&pr);
    let clone = world.state_dir.checkouts().join(".repos").join("orders");
    std::fs::create_dir_all(place.join(".git")).unwrap();
    std::fs::create_dir_all(clone.join(".git")).unwrap();
    world
}

fn sent_on(world: &mut World, mocks: &Mocks) {
    let state_dir = world.state_dir.clone();
    let blocked = Blocked {
        state_dir: &state_dir,
        git: &mocks.git,
        branches: &mocks.branches,
    };
    blocked.send_on(&mut world.ctx(NOW)).unwrap();
}

#[test]
fn a_your_call_that_only_a_stopped_rebase_caused_is_back_in_fixing_once() {
    let mut world = in_your_call("stopped");
    let mut mocks = Mocks::default();
    let given_up = Arc::new(AtomicBool::new(false));
    let seen = Arc::clone(&given_up);
    mocks
        .git
        .expect_rebasing()
        .returning(move |_| !seen.load(Ordering::SeqCst));
    mocks
        .git
        .expect_rebase_abort()
        .times(1)
        .returning(move |_| {
            given_up.store(true, Ordering::SeqCst);
            Ok(())
        });
    mocks.git.expect_fetch().returning(|_, _| Ok(()));
    mocks.git.expect_has_commit().returning(|_, _| true);
    mocks
        .git
        .expect_head()
        .returning(|_| Ok("aaaa111".parse().unwrap()));
    mocks
        .git
        .expect_resolve()
        .returning(|_, _| "aaaa111".parse().ok());

    sent_on(&mut world, &mocks);
    sent_on(&mut world, &mocks);

    assert_eq!(world.state(), Pr::Fixing);
    let events = world.events_of(prw_pr::engine::PR, KEY);
    assert_eq!(events.iter().filter(|e| *e == "fix_again").count(), 1);
}

#[test]
fn a_your_call_for_real_leftover_files_is_left_alone_by_the_check() {
    let mut world = in_your_call("leftovers");
    let mut mocks = Mocks::default();
    mocks.git.expect_rebasing().returning(|_| false);
    mocks.git.expect_rebase_abort().never();

    sent_on(&mut world, &mocks);

    assert_eq!(world.state(), Pr::YourCall);
}

#[test]
fn a_your_call_that_only_a_stopped_rebase_caused_is_left_at_the_next_check_with_no_press() {
    let mut world = World::holding("left-and-starts", Pr::Fixing, picture());
    world.found("f1");
    world.auto_fix();
    world.enter(
        Pr::YourCall,
        &format!("{FIX_STOPPED} 3 times: {UNSAVED} in the folder"),
    );
    let pr: PrKey = KEY.parse().unwrap();
    let place = world.state_dir.pr_worktree(&pr);
    let clone = world.state_dir.checkouts().join(".repos").join("orders");
    std::fs::create_dir_all(place.join(".git")).unwrap();
    std::fs::create_dir_all(clone.join(".git")).unwrap();
    let mut mocks = Mocks::default();
    let given_up = Arc::new(AtomicBool::new(false));
    let seen = Arc::clone(&given_up);
    mocks
        .git
        .expect_rebasing()
        .returning(move |_| !seen.load(Ordering::SeqCst));
    mocks
        .git
        .expect_rebase_abort()
        .times(1)
        .returning(move |_| {
            given_up.store(true, Ordering::SeqCst);
            Ok(())
        });
    mocks.git.expect_fetch().returning(|_, _| Ok(()));
    mocks.git.expect_has_commit().returning(|_, _| true);
    mocks
        .git
        .expect_head()
        .returning(|_| Ok("aaaa111".parse().unwrap()));
    mocks.git.expect_files().returning(|_, _| Ok(Vec::new()));
    mocks
        .git
        .expect_resolve()
        .returning(|_, _| "aaaa111".parse().ok());
    mocks
        .sessions
        .expect_start()
        .times(1)
        .returning(|_, _, _, _| Ok(()));
    mocks
        .sessions
        .expect_info()
        .returning(|_| Ok(serde_json::json!({"alive": true})));
    mocks
        .sessions
        .expect_screen()
        .returning(|_| Ok(serde_json::json!({"text": ""})));
    mocks.sessions.expect_list().returning(Vec::new);

    sent_on(&mut world, &mocks);
    assert_eq!(world.state(), Pr::Fixing);

    let state_dir = world.state_dir.clone();
    crate::act::Act::each(&mut world.ctx(NOW), mocks.fixes(&state_dir)).unwrap();
    crate::act::Act::each(&mut world.ctx(NOW + 60), mocks.fixes(&state_dir)).unwrap();

    assert_eq!(world.state(), Pr::Fixing);
    assert_eq!(world.sessions().len(), 1);
}
