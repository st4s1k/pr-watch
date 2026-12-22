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

const GOOD: &str = "widgets#7";
const BAD: &str = "gadgets#9";

fn two_repos(name: &str) -> (World, Vec<prw_types::settings::Repo>) {
    let world = World::new(name);
    std::fs::write(
        world.state_dir.config(),
        serde_json::json!({
            "me": "me",
            "notifications": false,
            "post_every_reply": {"on": true},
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
    (world, repos)
}

fn due_note(world: &mut World, key: &str) {
    PushNote::keep_for(&mut world.ctx(NOW), key, "Pushed a fix.").unwrap();
    let due = prw_store::keep::SayMove {
        event: prw_store::keep::SayEvent::Due,
        who: prw_core::table::Who::App,
        why: "set up",
    };
    let ctx = world.ctx(NOW);
    let note = prw_store::keep::Say::note_key(key);
    due.send(ctx.conn, ctx.reg, &note, NOW).unwrap();
}

fn pr_with_a_due_note_and_reply(world: &mut World, key: &str, head: &str, thread: &str) -> i64 {
    world.pr(key, Pr::InReview, picture(head));
    world.reply(key, thread, "Fixed.");
    let reply_id = world.written(key)[0].id;
    world.move_reply(reply_id, prw_store::keep::SayEvent::Due);
    due_note(world, key);
    reply_id
}

fn good_pr_with_a_due_note_and_reply(world: &mut World) {
    pr_with_a_due_note_and_reply(world, GOOD, "aaaa111", "t-1");
}

fn bad_pr_with_a_due_note_and_reply(world: &mut World) -> i64 {
    pr_with_a_due_note_and_reply(world, BAD, "cccc333", "t-9")
}

fn host_posts_the_note_and_reply_once(
    slug: &'static str,
    number: u64,
    in_thread: &'static str,
) -> prw_core::githost::MockGitHost {
    let number = prw_types::PrNumber::new(number);
    let mut host = quiet_thread();
    host.expect_reply()
        .withf(move |repo, at, thread, _| {
            repo.repo.as_str() == slug && *at == number && thread == in_thread
        })
        .times(1)
        .returning(|_, _, _, _| prw_core::githost::Wrote::Done(String::new()));
    host.expect_comment_once()
        .withf(move |repo, at, _| repo.repo.as_str() == slug && *at == number)
        .times(1)
        .returning(|_, _, _| prw_core::githost::Wrote::Done(String::new()));
    host
}

fn host_posts_the_good_prs_note_and_reply_once() -> prw_core::githost::MockGitHost {
    host_posts_the_note_and_reply_once("acme/widgets", 7, "t-1")
}

fn host_posts_the_bad_prs_note_and_reply_once() -> prw_core::githost::MockGitHost {
    host_posts_the_note_and_reply_once("acme/gadgets", 9, "t-9")
}

fn write_row(world: &World, key: &str, column: &str, value: &str) {
    world
        .conn
        .write(|tx| {
            tx.exec(
                &format!("UPDATE states SET {column} = ?2 WHERE tbl = 'pr' AND key = ?1"),
                [key, value],
            )
        })
        .unwrap();
}

fn log_of_the_replies_and_notes(
    world: &mut World,
    repos: &[prw_types::settings::Repo],
    host: prw_core::githost::MockGitHost,
) -> Vec<String> {
    let state_dir = world.state_dir.clone();
    let mocks = Mocks {
        host,
        ..Mocks::default()
    };
    let parts = mocks.parts();
    let post = parts.post();
    prw_core::log::captured(|| {
        Act::replies(parts, &mut world.ctx(NOW), &state_dir, repos, post).unwrap();
        Act::notes(&mut world.ctx(NOW), &state_dir, repos, post).unwrap();
    })
    .1
}

fn log_of_a_run(
    world: &mut World,
    repos: &[prw_types::settings::Repo],
    mocks: &Mocks,
) -> Vec<String> {
    let act = Act {
        parts: Some(mocks.parts()),
    };
    let mut ctx = world.ctx(NOW);
    let mut found = Vec::new();
    let mut round = ctx.round(repos, &[], &mut found);
    prw_core::log::captured(|| act.run(&mut round)).1
}

#[test]
fn a_due_reply_is_posted_in_its_own_repo_when_two_repos_are_watched() {
    let (mut world, repos) = two_repos("due-reply-own-repo");
    good_pr_with_a_due_note_and_reply(&mut world);
    world.pr("gadgets#7", Pr::InReview, picture("bbbb222"));

    let host = host_posts_the_good_prs_note_and_reply_once();
    log_of_the_replies_and_notes(&mut world, &repos, host);
}

#[test]
fn a_due_note_and_reply_wait_while_the_row_of_their_pr_cannot_be_read() {
    for (column, damage) in [("version", "unreadable"), ("state", "no-such-state")] {
        let (mut world, repos) = two_repos(&format!("unread-{column}-waits"));
        good_pr_with_a_due_note_and_reply(&mut world);
        let reply_id = bad_pr_with_a_due_note_and_reply(&mut world);
        write_row(&world, BAD, column, damage);

        let host = host_posts_the_good_prs_note_and_reply_once();
        let log = log_of_the_replies_and_notes(&mut world, &repos, host);

        let kept = prw_store::keep::Replies::on(&world.conn);
        let reply = kept.state(reply_id).unwrap();
        assert_eq!(reply, Some(prw_store::keep::Say::Due), "{column}");
        assert_eq!(kept.notes_due().unwrap(), [BAD], "{column}");
        let waits = "gadgets#9: a reply or note waits: ";
        let named: Vec<&String> = log.iter().filter(|line| line.contains(BAD)).collect();
        assert_eq!(named.len(), 2, "{column}: {log:?}");
        assert!(named.iter().all(|line| line.starts_with(waits)), "{log:?}");
    }
}

#[test]
fn a_note_and_reply_that_waited_go_out_once_when_the_row_of_their_pr_is_read_again() {
    let (mut world, repos) = two_repos("row-read-again");
    bad_pr_with_a_due_note_and_reply(&mut world);
    let version = PullRequest::load(&world.ctx(NOW), BAD).unwrap().version();
    write_row(&world, BAD, "version", "unreadable");
    log_of_the_replies_and_notes(&mut world, &repos, quiet_thread());

    write_row(&world, BAD, "version", &version.to_string());
    let host = host_posts_the_bad_prs_note_and_reply_once();
    log_of_the_replies_and_notes(&mut world, &repos, host);

    log_of_the_replies_and_notes(&mut world, &repos, quiet_thread());
}

#[test]
fn a_pr_whose_job_runs_gets_no_line_about_its_unread_row() {
    let (mut world, repos) = two_repos("unread-row-job");
    bad_pr_with_a_due_note_and_reply(&mut world);
    write_row(&world, BAD, "version", "unreadable");
    world.reg.run_jobs_on(Arc::new(MockJobSpawning::runs(BAD)));

    let log = log_of_the_replies_and_notes(&mut world, &repos, quiet_thread());

    assert_eq!(log, Vec::<String>::new());
}

#[test]
fn a_pr_whose_picture_cannot_be_read_does_not_stop_the_note_and_reply_of_another() {
    let (mut world, repos) = two_repos("bad-picture");
    good_pr_with_a_due_note_and_reply(&mut world);
    world.pr(BAD, Pr::InReview, picture("cccc333"));
    world.reply(BAD, "t-9", "Not changed.");
    prw_store::keep::Keep::on(&world.conn)
        .put_picture(prw_pr::engine::PR, BAD, NOW, "not a picture")
        .unwrap();
    let mocks = Mocks {
        host: host_posts_the_good_prs_note_and_reply_once(),
        ..Mocks::default()
    };

    let log = log_of_a_run(&mut world, &repos, &mocks);

    let named: Vec<&String> = log.iter().filter(|line| line.contains(BAD)).collect();
    assert_eq!(named.len(), 2, "{log:?}");
    assert!(
        named[0].starts_with("the stored picture of gadgets#9 is not readable: "),
        "{log:?}"
    );
    assert!(
        named[1].starts_with("gadgets#9: PR Watch cannot read what it stored about gadgets#9"),
        "{log:?}"
    );
}

#[test]
fn a_failed_sweep_stops_no_other_part_and_posts_nothing_on_an_ended_pr() {
    let (mut world, repos) = two_repos("failed-sweep");
    good_pr_with_a_due_note_and_reply(&mut world);
    world.pr("widgets#8", Pr::InReview, picture("dddd444"));
    {
        let mut ctx = world.ctx(NOW);
        let ended = PullRequest::load(&ctx, "widgets#8").unwrap();
        ended
            .enter(
                &mut ctx,
                Pr::Merged,
                prw_core::table::Who::Check,
                "merged on GitHub",
            )
            .unwrap();
    }
    due_note(&mut world, "widgets#8");
    world.pr(BAD, Pr::InReview, picture("cccc333"));
    world.reply(BAD, "t-9", "Not changed.");
    write_row(&world, BAD, "version", "unreadable");
    let mocks = Mocks {
        host: host_posts_the_good_prs_note_and_reply_once(),
        ..Mocks::default()
    };

    let log = log_of_a_run(&mut world, &repos, &mocks);

    for part in ["unsent", "pushes", "held words", "not changed"] {
        let start = format!("push: {part}: ");
        let lines = log.iter().filter(|line| line.starts_with(&start)).count();
        assert_eq!(lines, 1, "{part}: {log:?}");
    }
}

#[test]
fn a_pr_whose_row_cannot_be_read_does_not_stop_the_push_of_the_next() {
    let next = "orders#168";
    let mut world = World::new("bad-row");
    world.pr(KEY, Pr::Pushing, picture("aaaa111"));
    world.staged(KEY, "aaaa111", "aaaa111");
    let of_next = prw_pr::picture::Picture {
        branch: "ORD-6-the-next".into(),
        ..picture("cccc333")
    };
    world.pr(next, Pr::Pushing, of_next);
    world.staged(next, "cccc333", "cccc333");
    let state_dir = world.state_dir.clone();
    let mut mocks = Mocks {
        host: quiet_thread(),
        ..Mocks::default()
    };
    let db = state_dir.db();
    mocks.git.expect_resolve().returning(move |_, _| {
        prw_store::store::open(&db)
            .unwrap()
            .write(|tx| {
                tx.exec(
                    "UPDATE states SET state = 'no-such-state' WHERE tbl = 'pr' AND key = ?1",
                    [KEY],
                )
            })
            .unwrap();
        None
    });
    mocks.git.expect_worktrees().returning(|_| Ok(Vec::new()));
    mocks.git.expect_staged().returning(|_| Ok(true));
    mocks.git.expect_amend().times(1).returning(|_, _| Ok(()));
    mocks
        .git
        .expect_push_leased()
        .withf(|_, branch, read| branch == "ORD-6-the-next" && read.as_str() == "cccc333")
        .times(1)
        .returning(|_, _, _| Ok(()));
    mocks
        .git
        .expect_head()
        .returning(|_| Ok("eeee555".parse().unwrap()));
    let push = mocks.parts().push();

    let (done, log) = prw_core::log::captured(|| {
        Act::pushes(&mut world.ctx(NOW), &state_dir, &push).map_err(|why| why.line)
    });

    assert_eq!(done, Ok(()));
    assert_eq!(world.state(next), Pr::InReview);
    let named = log.iter().filter(|line| line.starts_with("orders#167: "));
    assert_eq!(named.count(), 1, "{log:?}");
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

fn ended_with_a_worktree(name: &str) -> (World, std::path::PathBuf) {
    let mut world = World::new(name);
    world.pr(KEY, Pr::InReview, picture("aaaa111"));
    {
        let mut ctx = world.ctx(NOW);
        let pr = PullRequest::load(&ctx, KEY).unwrap();
        pr.enter(&mut ctx, Pr::Closed, prw_core::table::Who::Check, "set up")
            .unwrap();
    }
    let pr: PrKey = KEY.parse().unwrap();
    let clone = world.state_dir.checkouts().join(".repos").join("orders");
    let place = world.state_dir.pr_worktree(&pr);
    std::fs::create_dir_all(clone.join(".git")).unwrap();
    std::fs::create_dir_all(place.join(".git")).unwrap();
    (world, place)
}

fn swept(world: &mut World, removals: usize) -> Vec<String> {
    let mut mocks = Mocks::default();
    mocks
        .git
        .expect_stashes()
        .times(removals)
        .returning(|_| Ok(Vec::new()));
    mocks
        .git
        .expect_remove_worktree()
        .times(removals)
        .returning(|_, _| Ok(()));
    let state_dir = world.state_dir.clone();
    let checkouts = Checkouts::new(&state_dir, &mocks.git, &mocks.host);
    log::captured(|| Act::worktrees(&world.ctx(NOW), &state_dir, &checkouts)).1
}

#[test]
fn an_ended_prs_worktree_no_session_works_in_is_removed() {
    let (mut world, _) = ended_with_a_worktree("swept");
    let lines = swept(&mut world, 1);
    assert_eq!(lines, [format!("{KEY}: its worktree is removed")]);
}

#[test]
fn no_worktree_is_removed_when_the_sessions_cannot_be_read() {
    let (mut world, place) = ended_with_a_worktree("not-swept");
    world.sessions_unreadable();
    let lines = swept(&mut world, 0);
    assert!(place.exists());
    assert!(
        matches!(&lines[..], [line] if line.starts_with("push: worktrees not swept: ")),
        "{lines:?}"
    );
}
