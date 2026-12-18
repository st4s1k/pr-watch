use std::sync::{Arc, Mutex};

use prw_core::git::MockGit;
use prw_core::githost::{MockGitHost, ThreadTalk, Why, Wrote};
use prw_core::session::Kind;
use prw_core::sessions::MockSessions;
use prw_pr::items;
use prw_pr::picture::{Picture, Thread};
use prw_pr::pr::Pr;
use prw_store::check::{AutoBranch, AutoWork, Round};
use prw_store::keep::{self, Say, SayEvent};

use crate::act::Act;
use crate::parts::PushParts;
use crate::pushworld::{no_local_branch, picture, Mocks, World, KEY, NOW};

fn github(answers: bool) -> MockGitHost {
    let mut host = MockGitHost::new();
    host.expect_state()
        .return_const(prw_core::githost::PrState::Open);
    host.expect_thread_talk()
        .returning(|_, _| Ok(Some(ThreadTalk::default())));
    host.expect_reply().returning(move |_, _, _, _| {
        if answers {
            Wrote::Done(String::new())
        } else {
            Wrote::Unreached(Why("GitHub is away".into()))
        }
    });
    host
}

fn check(world: &mut World, git: &MockGit, host: &MockGitHost, sessions: &MockSessions) {
    let mut registry = prw_store::registry::Registry::default();
    prw_pr::register(&mut registry);
    let state_dir = world.state_dir.clone();
    let repos = [world.repo()];
    let mut found = ();
    let mut round = Round {
        state_dir: &state_dir,
        conn: &mut world.conn,
        registry: &registry,
        now: NOW,
        auto_work: AutoWork {
            fix: true,
            push: true,
        },
        auto_branch: AutoBranch {
            merge: false,
            rebase: false,
        },
        repos: &repos,
        failed: &[],
        main_shas: Round::no_shas(),
        jira_me: None,
        found: &mut found,
    };
    let mocks = Mocks::default();
    Act {
        parts: Some(PushParts {
            git,
            host,
            sessions,
            programs: &mocks.programs,
            resolve_login: false,
        }),
    }
    .run(&mut round);
}

fn push_world(name: &str) -> (World, i64, Arc<Mutex<Vec<String>>>, MockSessions, MockGit) {
    let mut world = World::new(name);
    world.pr(
        KEY,
        Pr::Pushing,
        Picture {
            threads: vec![Thread {
                id: "t-1".into(),
                by: "ann".into(),
                ..Thread::default()
            }],
            ..picture("aaaa111")
        },
    );
    world.staged(KEY, "aaaa111", "aaaa111");
    world.reply(KEY, "t-1", "Renamed.");
    let id = world.written(KEY)[0].id;
    world.session("fix-1", Kind::Fix);
    let heard = Arc::new(Mutex::new(Vec::<String>::new()));
    let hears = Arc::clone(&heard);
    let mut sessions = MockSessions::new();
    sessions.expect_send().returning(move |_, text| {
        hears.lock().unwrap().push(text.into());
        Ok(())
    });
    let mut git = MockGit::new();
    git.expect_staged().returning(|_| Ok(false));
    git.expect_push_leased().returning(|_, _, _| Ok(()));
    git.expect_head()
        .returning(|_| Ok("bbbb222".parse().unwrap()));
    no_local_branch(&mut git);
    (world, id, heard, sessions, git)
}

#[test]
fn a_reply_that_goes_out_a_check_after_the_push_tells_the_session_to_resolve_its_thread() {
    let (mut world, id, heard, sessions, git) = push_world("late-reply");

    check(&mut world, &git, &github(false), &sessions);
    assert_eq!(world.state(KEY), Pr::InReview);
    let said = keep::Replies::on(&world.conn).state(id).unwrap();
    assert_eq!(said, Some(Say::Due));

    check(&mut world, &git, &github(true), &sessions);
    let said = keep::Replies::on(&world.conn).state(id).unwrap();
    assert_eq!(said, Some(Say::Posted));
    let heard = heard.lock().unwrap();
    assert!(
        heard
            .iter()
            .any(|text| text.contains("with your reply and no resolve: t-1")),
        "{heard:?}"
    );
}

#[test]
fn push_word_names_due_reply_as_not_posted_and_third_check_sends_no_second_late_word() {
    let (mut world, _id, heard, sessions, git) = push_world("late-reply-once");

    check(&mut world, &git, &github(false), &sessions);
    {
        let messages = heard.lock().unwrap();
        assert_eq!(messages.len(), 1, "{messages:?}");
        assert!(
            !messages[0].contains("posted your replies"),
            "{}",
            messages[0]
        );
        assert!(messages[0].contains("t-1"), "{}", messages[0]);
    }

    check(&mut world, &git, &github(true), &sessions);
    {
        let messages = heard.lock().unwrap();
        assert_eq!(messages.len(), 2, "{messages:?}");
        assert!(!messages[1].contains("PR Watch pushed"), "{}", messages[1]);
        assert!(
            messages[1].contains("with your reply and no resolve: t-1"),
            "{}",
            messages[1]
        );
    }

    check(&mut world, &git, &github(true), &sessions);
    assert_eq!(heard.lock().unwrap().len(), 2);
}

#[test]
fn a_late_not_changed_answer_sends_no_word_and_reopens_no_closed_session() {
    let mut world = World::new("late-not-changed");
    world.pr(
        KEY,
        Pr::InReview,
        Picture {
            threads: vec![Thread {
                id: "t-1".into(),
                by: "ann".into(),
                ..Thread::default()
            }],
            ..picture("aaaa111")
        },
    );
    keep::Keep::on(&world.conn)
        .note_put(items::SAID, &format!("{KEY}/t-1"), Thread::UNCHANGED)
        .unwrap();
    world.reply(KEY, "t-1", "Kept as is.");
    let id = world.written(KEY)[0].id;
    world.move_reply(id, SayEvent::Due);
    world.session("fix-1", Kind::Fix);
    world.end("fix-1");

    let mut sessions = MockSessions::new();
    sessions.expect_send().times(0);
    sessions.expect_start().times(0);
    let git = MockGit::new();

    check(&mut world, &git, &github(true), &sessions);
    assert_eq!(
        keep::Replies::on(&world.conn).state(id).unwrap(),
        Some(Say::Posted)
    );
}
