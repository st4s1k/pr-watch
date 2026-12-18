use std::sync::{Arc, Mutex};

use prw_core::git::{Failed, MockGit};
use prw_core::githost::{MockGitHost, PrState};
use prw_core::programs::MockPrograms;
use prw_core::session::{ClientError, Kind};
use prw_core::sessions::MockSessions;
use prw_core::table::Who;
use prw_pr::item::ItemEvent;
use prw_pr::items::{PrItem, SAID};
use prw_pr::picture::Picture;
use prw_pr::pr::Pr;
use prw_push::push::{Outcome as Pushed, Push};
use prw_sessions::record::Record;
use prw_store::keep::{self, SayEvent, SayMove};
use prw_types::prkey::PrKey;
use prw_types::SessionId;

use crate::act::Act;
use crate::settled::{Close, Outcome, Place};
use crate::world::{commented, Mocks, World, BRANCH, KEY, NOW};

fn one_comment() -> Picture {
    Picture {
        teammate_comments: 1,
        ..commented()
    }
}

fn startable(world: &World, starts: usize) -> Mocks {
    let pr: PrKey = KEY.parse().unwrap();
    let place = world.state_dir.pr_worktree(&pr);
    let clone = world.state_dir.checkouts().join(".repos").join("orders");
    std::fs::create_dir_all(place.join(".git")).unwrap();
    std::fs::create_dir_all(clone.join(".git")).unwrap();
    let live: Arc<Mutex<Vec<SessionId>>> = Arc::new(Mutex::new(
        world
            .sessions()
            .into_iter()
            .filter(|one| one.state != "ended")
            .map(|one| one.id)
            .collect(),
    ));
    let started = Arc::clone(&live);
    let listed = Arc::clone(&live);
    let probed = Arc::clone(&live);
    let mut mocks = Mocks::default();
    mocks.git.expect_rebasing().returning(|_| false);
    mocks.git.expect_rebasing_from().returning(|_| None);
    mocks.git.expect_fetch().returning(|_, _| Ok(()));
    mocks.git.expect_has_commit().returning(|_, _| true);
    mocks
        .git
        .expect_resolve()
        .returning(|_, _| "aaaa111".parse().ok());
    mocks
        .git
        .expect_head()
        .returning(|_| Ok("aaaa111".parse().unwrap()));
    mocks.git.expect_files().returning(|_, _| Ok(Vec::new()));
    mocks.git.expect_detach().returning(|_, _| Ok(()));
    mocks
        .sessions
        .expect_start()
        .times(starts)
        .returning(move |id, _, _, _| {
            started.lock().unwrap().push(id.clone());
            Ok(())
        });
    mocks.sessions.expect_list().returning(move || {
        listed
            .lock()
            .unwrap()
            .iter()
            .map(|id| serde_json::json!({"id": id.as_str()}))
            .collect()
    });
    mocks.sessions.expect_info().returning(move |id| {
        if probed.lock().unwrap().iter().any(|one| one == id) {
            Ok(serde_json::json!({}))
        } else {
            Err(ClientError::NotRunning(id.to_string()))
        }
    });
    mocks
        .sessions
        .expect_screen()
        .returning(|_| Ok(serde_json::json!({})));
    mocks
}

fn checked(world: &mut World, mocks: &Mocks) {
    let state_dir = world.state_dir.clone();
    Act::each(&mut world.ctx(NOW), mocks.fixes(&state_dir)).unwrap();
}

fn says_fixed(world: &mut World, ids: &str, reply: Option<&str>) {
    let diff = world.folder.join("the-fix.diff");
    std::fs::write(&diff, "the fix\n").unwrap();
    let pr: PrKey = KEY.parse().unwrap();
    let state_dir = world.state_dir.clone();
    let git = MockGit::new();
    Close {
        outcome: Outcome::Fixed,
        why: "renamed",
        reply,
        message: None,
        place: Place::Diff(diff.to_str().unwrap()),
        git: &git,
    }
    .settle(&mut world.ctx(NOW), &state_dir, &pr, ids)
    .unwrap();
}

fn pushed(world: &mut World, wanted: &Pushed) {
    world.enter(Pr::Pushing, "set up");
    let staged = keep::Staged {
        folder: world.folder.to_string_lossy().into_owned(),
        head: "aaaa111".parse().ok(),
        read: "aaaa111".parse().ok(),
    };
    keep::Keep::on(&world.conn)
        .put_staged(KEY, &staged, NOW)
        .unwrap();
    let mut git = MockGit::new();
    git.expect_staged().returning(|_| Ok(true));
    git.expect_amend().returning(|_, _| Ok(()));
    let lost = *wanted == Pushed::LeaseLost;
    git.expect_push_leased().times(1).returning(move |_, _, _| {
        if lost {
            Err(Failed::Said("! [rejected] stale info".into()))
        } else {
            Ok(())
        }
    });
    git.expect_resolve().returning(|_, _| None);
    git.expect_worktrees().returning(|_| Vec::new());
    git.expect_remote_head()
        .returning(|_, _| Ok("cccc333".parse().ok()));
    git.expect_head()
        .returning(|_| Ok("bbbb222".parse().unwrap()));
    let mut host = MockGitHost::new();
    host.expect_state().times(1).return_const(PrState::Open);
    let (sessions, programs) = (MockSessions::new(), MockPrograms::new());
    let push = Push::of(prw_push::PushParts {
        git: &git,
        host: &host,
        sessions: &sessions,
        programs: &programs,
        resolve_login: false,
    });
    let job = world.job();
    let state_dir = world.state_dir.clone();
    let (outcome, _) = push
        .run(&mut world.ctx(NOW), &state_dir, KEY, &job)
        .unwrap();
    assert_eq!(outcome, *wanted);
    assert_eq!(world.state(), Pr::InReview);
}

fn fix_session(world: &mut World) {
    let id: SessionId = "fix-1".parse().unwrap();
    let record = Record {
        kind: Kind::Fix,
        pr: KEY.into(),
        host: Some(id.clone()),
        ..Record::new(id)
    };
    Record::claim(&mut world.conn, &record, false).unwrap();
    world
        .conn
        .write(|tx| {
            tx.exec(
                "UPDATE sessions SET state = 'idle', event_at = ?1 WHERE id = 'fix-1'",
                [prw_types::clock::now()],
            )
        })
        .unwrap();
}

fn session_ends(world: &World) {
    world
        .conn
        .write(|tx| tx.exec("UPDATE sessions SET state = 'ended' WHERE id = 'fix-1'", []))
        .unwrap();
}

#[test]
fn control_an_unanswered_comment_starts_a_fix_session() {
    let mut world = World::holding("said-control", Pr::Fixing, one_comment());
    world.auto_fix();
    let mocks = startable(&world, 1);
    checked(&mut world, &mocks);
    assert_eq!(world.sessions().len(), 1);
}

#[test]
fn a_comment_whose_fix_was_lost_with_the_lease_gets_a_fix_session_again() {
    let mut world = World::holding("said-lease", Pr::Fixing, one_comment());
    world.auto_fix();
    says_fixed(&mut world, "t-1", Some("Renamed."));
    pushed(&mut world, &Pushed::LeaseLost);
    world.enter(Pr::Fixing, "the comment is open");

    let mocks = startable(&world, 1);
    for _ in 0..3 {
        checked(&mut world, &mocks);
    }
    assert_eq!(
        (world.sessions().len(), world.state()),
        (1, Pr::Fixing),
        "why: {}",
        world.why()
    );
}

#[test]
fn a_comment_said_fixed_by_a_session_that_ended_before_it_staged_gets_a_session_again() {
    let mut world = World::holding("said-ended-comment", Pr::Fixing, one_comment());
    world.auto_fix();
    fix_session(&mut world);
    says_fixed(&mut world, "t-1", Some("Renamed."));
    session_ends(&world);

    let mocks = startable(&world, 1);
    for _ in 0..3 {
        checked(&mut world, &mocks);
    }
    assert!(
        world.sessions().iter().any(|one| one.state != "ended"),
        "expected a live session: {:?}",
        world.state()
    );
    assert!(keep::Replies::on(&world.conn)
        .written(KEY)
        .unwrap()
        .is_empty());
}

#[test]
fn a_conversation_comment_fixed_and_pushed_with_no_reply_does_not_leave_the_pr_in_fixing() {
    let mut comment = one_comment();
    comment.threads[0].kind = "conversation".into();
    let mut world = World::holding("said-no-reply", Pr::Fixing, comment);
    world.auto_fix();
    fix_session(&mut world);
    says_fixed(&mut world, "t-1", None);
    session_ends(&world);
    pushed(&mut world, &Pushed::Pushed);
    world.enter(Pr::Fixing, "the comment has no answer");

    let mocks = startable(&world, 1);
    for _ in 0..3 {
        checked(&mut world, &mocks);
    }
    assert!(
        world.sessions().iter().any(|one| one.state != "ended"),
        "expected a live session: {:?}",
        world.state()
    );
}

#[test]
fn a_finding_fixed_locally_by_a_session_that_ended_before_it_staged_gets_a_session_again() {
    let picture = Picture {
        findings: 1,
        ..crate::world::picture()
    };
    let mut world = World::holding("said-ended-finding", Pr::Fixing, picture);
    world.auto_fix();
    world.found("f1");
    fix_session(&mut world);
    says_fixed(&mut world, "f1", None);
    assert_eq!(world.item_state("f1"), "fixed_locally");
    session_ends(&world);

    let mocks = startable(&world, 1);
    for _ in 0..3 {
        checked(&mut world, &mocks);
    }
    assert_eq!(world.item_state("f1"), "open");
    assert!(
        world.sessions().iter().any(|one| one.state != "ended"),
        "expected a live session: {:?}",
        world.state()
    );
}

#[test]
fn lost_lease_with_a_live_idle_fix_session_reopens_work_and_tells_it_once() {
    let picture = Picture {
        findings: 1,
        teammate_comments: 1,
        ..commented()
    };
    let mut world = World::holding("said-lease-live", Pr::Fixing, picture);
    world.auto_fix();
    world.found("f1");
    fix_session(&mut world);

    let mut first = startable(&world, 0);
    first
        .sessions
        .expect_send()
        .times(1)
        .returning(|_, _| Ok(()));
    checked(&mut world, &first);
    first.sessions.checkpoint();

    crate::items::Items::ack(&mut world.ctx(NOW), KEY, &["f1", "t-1"]).unwrap();
    says_fixed(&mut world, "f1", None);
    says_fixed(&mut world, "t-1", Some("Renamed."));
    let job = world.job();
    PrItem::of(KEY, "f1")
        .advance(
            &mut world.ctx(NOW),
            ItemEvent::Stage,
            Who::Session(&job),
            &job,
        )
        .unwrap();
    pushed(&mut world, &Pushed::LeaseLost);
    world.enter(Pr::Fixing, "the fix was lost");

    let mut after = startable(&world, 0);
    after
        .sessions
        .expect_send()
        .times(1)
        .withf(|_, text| text.contains("f1") && text.contains("t-1"))
        .returning(|_, _| Ok(()));
    for _ in 0..3 {
        checked(&mut world, &after);
    }
    assert_eq!(world.item_state("f1"), "open");
    assert_eq!(world.said("t-1"), None);
    assert_eq!(world.sessions().len(), 1);
}

#[test]
fn words_that_void_again_and_again_stop_after_two_starts_in_your_call() {
    let mut world = World::holding("said-bounds", Pr::Fixing, one_comment());
    world.auto_fix();

    for _ in 0..2 {
        says_fixed(&mut world, "t-1", Some("Renamed."));
        let mocks = startable(&world, 1);
        checked(&mut world, &mocks);
        world
            .conn
            .write(|tx| tx.exec("UPDATE sessions SET state = 'ended'", []))
            .unwrap();
    }

    says_fixed(&mut world, "t-1", Some("Renamed."));
    let mocks = startable(&world, 0);
    checked(&mut world, &mocks);
    assert_eq!(world.state(), Pr::YourCall);
}

#[test]
fn must_not_void_when_a_fix_session_lives() {
    let mut world = World::holding("said-keep-live", Pr::Fixing, one_comment());
    world.auto_fix();
    fix_session(&mut world);
    says_fixed(&mut world, "t-1", Some("Renamed."));

    let mocks = startable(&world, 0);
    checked(&mut world, &mocks);
    assert!(world.said("t-1").is_some());
    assert_eq!(
        keep::Replies::on(&world.conn).written(KEY).unwrap().len(),
        1
    );
}

#[test]
fn must_not_void_when_fixes_are_staged() {
    let mut world = World::holding("said-keep-staged", Pr::Fixing, one_comment());
    world.auto_fix();
    says_fixed(&mut world, "t-1", Some("Renamed."));
    let staged = keep::Staged {
        folder: world.folder.to_string_lossy().into_owned(),
        head: "aaaa111".parse().ok(),
        read: "aaaa111".parse().ok(),
    };
    keep::Keep::on(&world.conn)
        .put_staged(KEY, &staged, NOW)
        .unwrap();

    let mocks = startable(&world, 0);
    checked(&mut world, &mocks);
    assert!(world.said("t-1").is_some());
}

#[test]
fn must_not_void_when_a_reply_is_due() {
    let mut world = World::holding("said-keep-due", Pr::Fixing, one_comment());
    world.auto_fix();
    says_fixed(&mut world, "t-1", Some("Renamed."));
    let due = SayMove {
        event: SayEvent::Due,
        who: Who::App,
        why: "the push carried it",
    };
    {
        let ctx = world.ctx(NOW);
        keep::Replies::on(ctx.conn)
            .move_written(ctx.reg, KEY, &due, NOW)
            .unwrap();
    }

    let mocks = startable(&world, 0);
    checked(&mut world, &mocks);
    assert!(world.said("t-1").is_some());
}

#[test]
fn must_not_void_a_your_call_word() {
    let mut world = World::holding("said-keep-call", Pr::Fixing, one_comment());
    world.auto_fix();
    keep::Keep::on(&world.conn)
        .note_put(SAID, &format!("{KEY}/t-1"), "your call: pick one")
        .unwrap();

    let mocks = startable(&world, 0);
    checked(&mut world, &mocks);
    assert_eq!(world.state(), Pr::YourCall);
    assert_eq!(world.said("t-1").as_deref(), Some("your call: pick one"));
}

#[test]
fn must_not_void_when_held_by_your_own_session() {
    let mut world = World::holding("said-keep-held", Pr::Fixing, one_comment());
    world.auto_fix();
    says_fixed(&mut world, "t-1", Some("Renamed."));

    let sessions_dir = world.folder.join("sessions");
    std::fs::create_dir_all(&sessions_dir).unwrap();
    let listed = serde_json::json!({
        "pid": std::process::id(),
        "sessionId": "hand-1",
        "cwd": "/w",
        "name": "hand"
    });
    std::fs::write(sessions_dir.join("1.json"), listed.to_string()).unwrap();

    let mut mocks = startable(&world, 0);
    mocks
        .git
        .expect_expanded_url()
        .return_const(Some("git@github.com:acme/orders.git".to_string()));
    mocks
        .git
        .expect_current_branch()
        .return_const(Some(BRANCH.to_string()));
    checked(&mut world, &mocks);
    assert!(world.said("t-1").is_some());

    std::fs::remove_file(sessions_dir.join("1.json")).unwrap();
    let after = startable(&world, 1);
    checked(&mut world, &after);
    assert_eq!(world.said("t-1"), None);
}
