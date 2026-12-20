use std::sync::Arc;

use prw_core::filelock::FileLock;
use prw_core::git::MockGit;
use prw_pr::pr::Pr;
use prw_store::prjob::MockJobSpawning;

use crate::pushworld::{no_local_branch, picture, quiet_thread, Mocks, World, KEY, NOW};

use super::*;

#[test]
fn the_check_leaves_a_push_another_runner_holds() {
    let mut world = World::new("held-elsewhere");
    world.pr(KEY, Pr::Pushing, picture("aaaa111"));
    world.staged(KEY, "aaaa111", "aaaa111");
    let _held = FileLock::wait(&world.state_dir.push_lock()).unwrap();
    let state_dir = world.state_dir.clone();
    let mocks = Mocks::default();
    let push = mocks.parts().push();

    Act::pushes(&mut world.ctx(NOW), &state_dir, &push).unwrap();

    assert_eq!(world.state(KEY), Pr::Pushing);
    assert!(world.staged_heads(KEY).is_some());
}

#[test]
fn a_due_reply_is_posted_in_its_own_repo_when_two_repos_are_watched() {
    let mut world = World::new("due-reply-own-repo");
    std::fs::write(
        world.state_dir.config(),
        serde_json::json!({
            "me": "me",
            "notifications": false,
            "repos": [
                {"repo": "acme/gadgets", "name": "gadgets", "folder": world.folder},
                {"repo": "acme/widgets", "name": "widgets", "folder": world.folder}
            ]
        })
        .to_string(),
    )
    .unwrap();
    let settings = Settings::of(&world.state_dir);
    let repos = vec![
        settings.repo(&"gadgets".parse().unwrap()).unwrap(),
        settings.repo(&"widgets".parse().unwrap()).unwrap(),
    ];

    world.pr("widgets#7", Pr::InReview, picture("aaaa111"));
    world.pr("gadgets#7", Pr::InReview, picture("bbbb222"));
    world.reply("widgets#7", "t-1", "Fixed in widgets.");
    let reply_id = world.written("widgets#7")[0].id;
    world.move_reply(reply_id, prw_store::keep::SayEvent::Due);

    PushNote::keep_for(&mut world.ctx(NOW), "widgets#7", "Pushed widgets fix.").unwrap();
    let due_note = prw_store::keep::SayMove {
        event: prw_store::keep::SayEvent::Due,
        who: prw_core::table::Who::App,
        why: "set up",
    };
    {
        let ctx = world.ctx(NOW);
        due_note
            .send(
                ctx.conn,
                ctx.reg,
                &prw_store::keep::Say::note_key("widgets#7"),
                NOW,
            )
            .unwrap();
    }

    let mut host = quiet_thread();
    host.expect_reply()
        .withf(|repo, number, thread, _| {
            repo.repo.as_str() == "acme/widgets"
                && *number == prw_types::PrNumber::new(7)
                && thread == "t-1"
        })
        .times(1)
        .returning(|_, _, _, _| prw_core::githost::Wrote::Done(String::new()));
    host.expect_comment_once()
        .withf(|repo, number, _| {
            repo.repo.as_str() == "acme/widgets" && *number == prw_types::PrNumber::new(7)
        })
        .times(1)
        .returning(|_, _, _| prw_core::githost::Wrote::Done(String::new()));

    let state_dir = world.state_dir.clone();
    let mocks = Mocks {
        host,
        ..Mocks::default()
    };
    let parts = mocks.parts();
    let post = parts.post();
    Act::replies(parts, &mut world.ctx(NOW), &state_dir, &repos, post).unwrap();
    Act::notes(&mut world.ctx(NOW), &state_dir, &repos, post).unwrap();
}

#[test]
fn a_held_word_to_a_session_stays_kept_while_a_job_of_its_pr_runs() {
    let mut world = World::new("held-word-job");
    world.pr(KEY, Pr::InReview, picture("aaaa111"));
    world.session("fix-1", prw_core::session::Kind::Fix);
    world.keep_note("settle-held", KEY, "aaaa111\n");
    world.reg.run_jobs_on(Arc::new(MockJobSpawning::runs(KEY)));
    let state_dir = world.state_dir.clone();
    let mocks = Mocks::default();

    Act::held_words(mocks.parts(), &mut world.ctx(NOW), &state_dir).unwrap();

    assert_eq!(world.note("settle-held", KEY).as_deref(), Some("aaaa111\n"));
}

#[test]
fn a_check_hands_a_due_push_to_its_job_and_leaves_a_pr_whose_job_runs() {
    for (name, jobs) in [
        ("handed", MockJobSpawning::starts_once(KEY, PrWork::Push)),
        ("runs", MockJobSpawning::runs(KEY)),
    ] {
        let mut world = World::new(name);
        world.pr(KEY, Pr::Pushing, picture("aaaa111"));
        world.staged(KEY, "aaaa111", "aaaa111");
        world.reg.run_jobs_on(Arc::new(jobs));
        let mut git = MockGit::new();
        no_local_branch(&mut git);
        git.expect_push_leased().never();
        let state_dir = world.state_dir.clone();
        let mocks = Mocks {
            git,
            ..Mocks::default()
        };
        let push = mocks.parts().push();

        Act::pushes(&mut world.ctx(NOW), &state_dir, &push).unwrap();

        assert_eq!(world.state(KEY), Pr::Pushing, "{name}");
        assert!(world.staged_heads(KEY).is_some(), "{name}");
    }
}

#[test]
fn one_pushes_a_staged_pr() {
    let mut world = World::new("one-pushes");
    world.pr(KEY, Pr::Pushing, picture("aaaa111"));
    world.staged(KEY, "aaaa111", "aaaa111");
    let folder = world.worktree();
    let mut mocks = Mocks {
        host: quiet_thread(),
        ..Mocks::default()
    };
    mocks.git.expect_staged().returning(|_| Ok(true));
    mocks.git.expect_amend().times(1).returning(|_, _| Ok(()));
    no_local_branch(&mut mocks.git);
    mocks
        .git
        .expect_push_leased()
        .withf(move |at, branch, read| {
            at == folder && branch == crate::pushworld::BRANCH && read.as_str() == "aaaa111"
        })
        .times(1)
        .returning(|_, _, _| Ok(()));
    mocks
        .git
        .expect_head()
        .returning(|_| Ok("bbbb222".parse().unwrap()));

    Act {
        parts: Some(mocks.parts()),
    }
    .one(&mut world.ctx(NOW), KEY)
    .unwrap();

    assert_eq!(world.state(KEY), Pr::InReview);
    let kept = prw_store::pushoutcome::PushOutcome::of(&world.conn, KEY).expect("PushOutcome kept");
    assert_eq!(kept.word, "pushed");
    assert_eq!(kept.head, "bbbb222");
}
