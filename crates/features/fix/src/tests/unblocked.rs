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
        branches: &mocks.host,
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
    mocks
        .git
        .expect_head()
        .returning(|_| Ok("bbbb222".parse().unwrap()));
    mocks
        .git
        .expect_files()
        .returning(|_, _| Ok(vec!["src/a.rs".into()]));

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
    crate::act::Act::each(&mut world.ctx(NOW), mocks.fixes(&state_dir));
    crate::act::Act::each(&mut world.ctx(NOW + 60), mocks.fixes(&state_dir));

    assert_eq!(world.state(), Pr::Fixing);
    assert_eq!(world.sessions().len(), 1);
}

#[test]
fn a_your_call_for_fix_leftovers_moves_to_fixing_once_the_folder_is_clean() {
    let mut world = in_your_call("fix-clean");
    let mut mocks = Mocks::default();
    mocks.git.expect_rebasing().returning(|_| false);
    mocks.git.expect_fetch().returning(|_, _| Ok(()));
    mocks.git.expect_has_commit().returning(|_, _| true);
    mocks
        .git
        .expect_head()
        .returning(|_| Ok("bbbb222".parse().unwrap()));
    mocks.git.expect_files().returning(|_, _| Ok(Vec::new()));
    mocks
        .git
        .expect_resolve()
        .returning(|_, _| "aaaa111".parse().ok());
    mocks.git.expect_detach().returning(|_, _| Ok(()));

    sent_on(&mut world, &mocks);
    sent_on(&mut world, &mocks);

    assert_eq!(world.state(), Pr::Fixing);
    let events = world.events_of(prw_pr::engine::PR, KEY);
    assert_eq!(events.iter().filter(|e| *e == "fix_again").count(), 1);
}

#[test]
fn a_your_call_for_rebase_leftovers_moves_to_behind_main_once_the_folder_is_clean() {
    let mut world = World::holding("rebase-clean", Pr::BehindMain, picture());
    world.enter(
        Pr::YourCall,
        &format!("{REBASE_STOPPED}: {UNSAVED} in the folder"),
    );
    let pr: PrKey = KEY.parse().unwrap();
    let place = world.state_dir.pr_worktree(&pr);
    std::fs::create_dir_all(place.join(".git")).unwrap();
    let mut mocks = Mocks::default();
    mocks.git.expect_rebasing().returning(|_| false);
    mocks.git.expect_fetch().never();
    mocks.git.expect_files().returning(|_, _| Ok(Vec::new()));

    sent_on(&mut world, &mocks);

    assert_eq!(world.state(), Pr::BehindMain);
}

#[test]
fn a_your_call_for_leftovers_moves_on_after_your_own_push_to_a_new_head() {
    let mut world = in_your_call("own-push");
    let mut mocks = Mocks::default();
    mocks.git.expect_rebasing().returning(|_| false);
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

    assert_eq!(world.state(), Pr::Fixing);
}

#[test]
fn a_git_error_or_live_session_keeps_the_leftover_call() {
    let mut err_world = in_your_call("git-err");
    let mut err_mocks = Mocks::default();
    err_mocks.git.expect_rebasing().returning(|_| false);
    err_mocks
        .git
        .expect_head()
        .returning(|_| Err(prw_core::git::Failed::Said("broken".into())));
    sent_on(&mut err_world, &err_mocks);
    assert_eq!(err_world.state(), Pr::YourCall);

    let mut live_world = in_your_call("live-session");
    let pr: PrKey = KEY.parse().unwrap();
    let place = live_world.state_dir.pr_worktree(&pr);
    let sid: prw_types::SessionId = "fix-orders-167".parse().unwrap();
    let session = prw_sessions::record::Record {
        kind: prw_core::session::Kind::Fix,
        pr: KEY.into(),
        host: Some(sid.clone()),
        folder: place.to_string_lossy().into_owned(),
        ..prw_sessions::record::Record::new(sid)
    };
    prw_sessions::record::Record::claim(&mut live_world.conn, &session, false).unwrap();
    let mut live_mocks = Mocks::default();
    live_mocks.git.expect_rebasing().returning(|_| false);
    live_mocks.git.expect_files().never();
    sent_on(&mut live_world, &live_mocks);
    assert_eq!(live_world.state(), Pr::YourCall);
}

#[test]
fn a_leftover_call_stays_when_the_sessions_cannot_be_read() {
    let mut world = World::holding("sessions-unread", Pr::BehindMain, picture());
    world.enter(
        Pr::YourCall,
        &format!("{REBASE_STOPPED}: {UNSAVED} in the folder"),
    );
    let mut mocks = Mocks::default();
    mocks.git.expect_rebasing().returning(|_| false);
    mocks.git.expect_files().returning(|_, _| Ok(Vec::new()));
    let state_dir = world.state_dir.clone();
    let db = state_dir.db();
    let blocked = Blocked {
        state_dir: &state_dir,
        git: &mocks.git,
        branches: &mocks.host,
    };
    prw_store::testhelp::TestDb::rename_table(&db, "sessions", "sessions_gone").unwrap();
    let (done, lines) = prw_core::log::captured(|| blocked.send_on(&mut world.ctx(NOW)));
    prw_store::testhelp::TestDb::rename_table(&db, "sessions_gone", "sessions").unwrap();
    done.unwrap();
    assert_eq!(lines.len(), 1, "{lines:?}");
    let named = lines[0].starts_with(&format!("{KEY}: "));
    assert!(
        named && lines[0].contains("no such table: sessions"),
        "{lines:?}"
    );
    assert_eq!(world.state(), Pr::YourCall);
}
