use std::path::PathBuf;

use prw_core::git::MockGit;
use prw_core::githost::{MockGitHost, PrState, ThreadTalk, Wrote};
use prw_pr::engine::{Answer, PUSH_NOTE};
use prw_pr::item::ItemEvent;
use prw_pr::pr::Pr;
use prw_store::keep::{self, Say, SayEvent};
use prw_store::pushoutcome::PushOutcome;
use prw_types::failure::Failure;
use prw_types::footer::Footer;

use crate::note::MARKER;
use crate::post::Post;
use crate::pushworld::{
    no_local_branch, picture, quiet_thread, still, Mocks, World, BRANCH, KEY, NOW,
};

use super::*;

const NOTE: &str = "1. Renamed the helper.";
const STAGED: [ItemEvent; 4] = [
    ItemEvent::Found,
    ItemEvent::Agree,
    ItemEvent::Fixed,
    ItemEvent::Stage,
];

fn pushing(name: &str) -> World {
    let mut world = World::new(name);
    world.pr(KEY, Pr::Pushing, picture("aaaa111"));
    world.staged(KEY, "aaaa111", "aaaa111");
    world
}

fn lands_with(folder: PathBuf, on_push: impl Fn() + Send + 'static) -> MockGit {
    let mut git = MockGit::new();
    git.expect_staged().returning(|_| Ok(true));
    git.expect_amend().times(1).returning(|_, _| Ok(()));
    no_local_branch(&mut git);
    git.expect_push_leased()
        .withf(move |at, branch, read| {
            at == folder && branch == BRANCH && read.as_str() == "aaaa111"
        })
        .times(1)
        .returning(move |_, _, _| {
            on_push();
            Ok(())
        });
    git.expect_head()
        .returning(|_| Ok("bbbb222".parse().unwrap()));
    git
}

fn lands(folder: PathBuf) -> MockGit {
    lands_with(folder, || {})
}

fn never_pushes() -> MockGit {
    let mut git = MockGit::new();
    git.expect_staged().returning(|_| Ok(true));
    git.expect_amend().never();
    git.expect_push_leased().never();
    git
}

fn expect_note(host: &mut MockGitHost) {
    host.expect_comment_once()
        .withf(|_, number, body| {
            let footer = Footer::Short.text();
            *number == prw_types::PrNumber::new(167)
                && body.starts_with(&format!("{MARKER}\n{NOTE}"))
                && body.matches(footer).count() == 1
                && body.trim_end().ends_with(footer)
        })
        .times(1)
        .returning(|_, _, _| Wrote::Done(String::new()));
}

#[test]
fn push_shell_amends_pushes_with_lease_and_posts_note_once() {
    let mut world = pushing("shell-lands");
    world.item(KEY, "f1", &STAGED);
    PushNote::keep_for(&mut world.ctx(NOW), KEY, NOTE).unwrap();
    let mut host = quiet_thread();
    expect_note(&mut host);
    let git = lands(world.worktree());
    let job = world.job(KEY);
    let state_dir = world.state_dir.clone();
    let mocks = Mocks {
        git,
        host,
        ..Mocks::default()
    };
    let (outcome, _) = mocks
        .parts()
        .push()
        .run(&mut world.ctx(NOW), &state_dir, KEY, &job)
        .unwrap();
    assert_eq!(outcome, Outcome::Pushed);
    assert_eq!(world.state(KEY), Pr::InReview);
    assert_eq!(world.item_state(KEY, "f1"), "pushed");
    assert_eq!(world.note(PUSH_NOTE, KEY), None);
    let kept = PushOutcome::of(world.ctx(NOW).conn, KEY);
    assert_eq!(
        kept,
        Some(PushOutcome {
            at: NOW,
            word: "pushed".into(),
            why: String::new(),
            head: "bbbb222".into(),
        })
    );
}

#[test]
fn a_push_whose_outcome_is_not_kept_writes_nothing_to_readonly_db() {
    let dir = std::env::temp_dir().join(format!("prw-push-outcome-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let state_dir = prw_types::statedir::StateDir::new(dir.clone());
    drop(prw_store::store::Store::open_app(&state_dir).unwrap());
    let mut readonly = prw_store::store::Store::open_read(&state_dir.db()).unwrap();
    let reg = prw_store::registry::Registry::default();
    let mut ctx = prw_pr::engine::Ctx::at(&mut readonly, &reg, &state_dir, NOW);
    ctx.auto_work.fix = true;
    ctx.auto_work.push = true;
    Push::keep_outcome(&ctx, KEY, "pushed", "", "bbbb222".into());
    assert_eq!(PushOutcome::of(&readonly, KEY), None);
    drop(readonly);
    let _ = std::fs::remove_dir_all(&dir);
}

fn run(world: &mut World, git: MockGit, host: MockGitHost) -> Result<(Outcome, Answer), Failure> {
    let job = world.job(KEY);
    let state_dir = world.state_dir.clone();
    let mocks = Mocks {
        git,
        host,
        ..Mocks::default()
    };
    mocks
        .parts()
        .push()
        .run(&mut world.ctx(NOW), &state_dir, KEY, &job)
}

fn quietly(world: &mut World, git: MockGit) -> Result<(Outcome, Answer), Failure> {
    run(world, git, still(PrState::Open))
}

#[test]
fn a_pr_merged_or_closed_by_hand_meanwhile_is_not_pushed_to() {
    for (name, state) in [
        ("merged-by-hand", PrState::Merged { sha: "c1".into() }),
        ("closed-by-hand", PrState::Closed),
    ] {
        let mut world = pushing(name);
        let said = run(&mut world, never_pushes(), still(state));
        let why = said.err().map(|why| why.line).unwrap_or_default();
        assert!(why.contains("nothing is pushed"), "{why}");
        assert_eq!(world.state(KEY), Pr::Pushing, "the check reads its end");
    }
}

#[test]
fn a_pr_not_in_pushing_is_not_pushed_to() {
    let mut world = World::new("not-pushing");
    world.pr(KEY, Pr::InReview, picture("aaaa111"));
    world.staged(KEY, "aaaa111", "aaaa111");
    let err = run(&mut world, never_pushes(), still(PrState::Open)).unwrap_err();
    assert!(err.line.contains("not pushing"), "{}", err.line);
    assert_eq!(world.state(KEY), Pr::InReview);
}

#[test]
fn a_pr_that_leaves_pushing_mid_push_still_cleans_up_after_push() {
    let mut world = pushing("leaves-pushing-mid-push");
    world.item(KEY, "f1", &STAGED);
    world.reply(KEY, "t-1", "Renamed.");
    let reply_id = world.written(KEY)[0].id;
    PushNote::keep_for(&mut world.ctx(NOW), KEY, NOTE).unwrap();
    let mut host = quiet_thread();
    expect_note(&mut host);
    host.expect_reply()
        .returning(|_, _, _, _| Wrote::Done(String::new()));
    let db_path = world.state_dir.db();
    let sd = world.state_dir.clone();
    let git = lands_with(world.worktree(), move || {
        let mut conn = prw_store::store::open(&db_path).unwrap();
        let mut reg = prw_store::registry::Registry::default();
        prw_pr::register(&mut reg);
        let mut ctx = prw_pr::engine::Ctx::at(&mut conn, &reg, &sd, NOW);
        ctx.auto_work.fix = true;
        ctx.auto_work.push = true;
        PullRequest::load(&ctx, KEY)
            .unwrap()
            .enter(
                &mut ctx,
                Pr::YourCall,
                prw_core::table::Who::App,
                "moved mid-push",
            )
            .unwrap();
    });

    let (outcome, _) = run(&mut world, git, host).unwrap();
    assert_eq!(outcome, Outcome::Pushed);
    assert_eq!(world.staged_heads(KEY), None);
    let kept = PushOutcome::of(&world.conn, KEY).expect("missing PushOutcome");
    assert_eq!(kept.word, "pushed");
    assert_eq!(kept.head, "bbbb222");
    assert_eq!(world.ctx(NOW).picture(KEY).unwrap().head_str(), "bbbb222");
    assert_eq!(world.item_state(KEY, "f1"), "pushed");
    assert_eq!(
        keep::Replies::on(&world.conn).state(reply_id).unwrap(),
        Some(Say::Posted)
    );
}

#[test]
fn stale_or_refused_item_does_not_abort_post_push_cleanup() {
    let mut world = pushing("stale-item-cleanup");
    let job = world.job(KEY);
    world.item(KEY, "f1", &STAGED);
    world.item(KEY, "f2", &STAGED);
    world.reply(KEY, "t-1", "Renamed.");
    let reply_id = world.written(KEY)[0].id;
    world.keep_note(HOLD, KEY, "held before");
    world.keep_note(prw_pr::engine::STAGED_MESSAGE, KEY, "reword");
    let snap = Push::outcome_snap(
        &world.ctx(NOW),
        KEY,
        &job,
        Some("aaaa111".parse().unwrap()),
        Some("bbbb222".parse().unwrap()),
    )
    .unwrap();
    let read = ReadAt::of(Some("aaaa111".parse().unwrap()), 0, snap).unwrap();
    let decision = PushRule::decide_outcome(&read, &Outcome::Pushed, KEY, NOW);
    prw_pr::items::PrItem::of(KEY, "f1")
        .advance(
            &mut world.ctx(NOW),
            ItemEvent::Push,
            prw_core::table::Who::App,
            &job,
        )
        .unwrap();

    Push::apply_outcome_decision(&mut world.ctx(NOW), KEY, decision).unwrap();
    assert_eq!(world.item_state(KEY, "f2"), "pushed");
    assert_eq!(
        keep::Replies::on(&world.conn).state(reply_id).unwrap(),
        Some(Say::Due)
    );
    assert_eq!(world.staged_heads(KEY), None);
    let kept = PushOutcome::of(&world.conn, KEY).expect("stale PushOutcome");
    assert_eq!(kept.word, "pushed");
    assert_eq!(kept.head, "bbbb222");
    assert_eq!(world.ctx(NOW).picture(KEY).unwrap().head_str(), "bbbb222");
    assert!(world.note("pushed", KEY).is_some());
    assert_eq!(world.note(RebasedFrom::NOTE, KEY), Some("aaaa111".into()));
    assert_eq!(world.note(HOLD, KEY), None);
    assert_eq!(world.note(prw_pr::engine::STAGED_MESSAGE, KEY), None);

    let mut refused = pushing("refused-item-cleanup");
    let job = refused.job(KEY);
    prw_pr::items::PrItem::of(KEY, "f1")
        .of_kind(Some("finding"))
        .advance(
            &mut refused.ctx(NOW),
            ItemEvent::Found,
            prw_core::table::Who::App,
            &job,
        )
        .unwrap();
    prw_pr::items::PrItem::of(KEY, "f1")
        .advance(
            &mut refused.ctx(NOW),
            ItemEvent::MarkDone,
            prw_core::table::Who::You,
            "",
        )
        .unwrap();
    refused.item(KEY, "f2", &STAGED);
    refused.reply(KEY, "t-1", "Renamed.");
    let reply_id = refused.written(KEY)[0].id;
    refused.keep_note(HOLD, KEY, "held before");
    refused.keep_note(prw_pr::engine::STAGED_MESSAGE, KEY, "reword");
    let f1_version = ItemRow::list(&refused.ctx(NOW), KEY)
        .unwrap()
        .into_iter()
        .find(|row| row.item == "f1")
        .unwrap()
        .version;
    let mut snap = Push::outcome_snap(
        &refused.ctx(NOW),
        KEY,
        "push-1",
        Some("aaaa111".parse().unwrap()),
        Some("bbbb222".parse().unwrap()),
    )
    .unwrap();
    snap.staged_items.insert(
        0,
        StagedItemSnap {
            id: "f1".into(),
            version: f1_version,
        },
    );
    let read = ReadAt::of(Some("aaaa111".parse().unwrap()), 0, snap).unwrap();
    let decision = PushRule::decide_outcome(&read, &Outcome::Pushed, KEY, NOW);

    Push::apply_outcome_decision(&mut refused.ctx(NOW), KEY, decision).unwrap();
    assert_eq!(refused.item_state(KEY, "f2"), "pushed");
    assert_eq!(
        keep::Replies::on(&refused.conn).state(reply_id).unwrap(),
        Some(Say::Due)
    );
    assert_eq!(refused.staged_heads(KEY), None);
    let kept = PushOutcome::of(&refused.conn, KEY).expect("refused PushOutcome");
    assert_eq!(kept.word, "pushed");
    assert_eq!(kept.head, "bbbb222");
    assert_eq!(refused.ctx(NOW).picture(KEY).unwrap().head_str(), "bbbb222");
    assert!(refused.note("pushed", KEY).is_some());
    assert_eq!(refused.note(RebasedFrom::NOTE, KEY), Some("aaaa111".into()));
    assert_eq!(refused.note(HOLD, KEY), None);
    assert_eq!(refused.note(prw_pr::engine::STAGED_MESSAGE, KEY), None);
}

#[test]
fn a_reply_whose_marker_is_on_github_is_posted_not_sent_again() {
    let mut world = World::new("marker-there");
    world.pr(KEY, Pr::InReview, picture("aaaa111"));
    world.reply(KEY, "t-1", "Done.");
    let id = world.written(KEY)[0].id;
    world.move_reply(id, SayEvent::Due);
    let mut host = MockGitHost::new();
    host.expect_thread_talk().returning(move |_, _| {
        let body = format!("{}\nDone.", Say::marker(id));
        Ok(Some(ThreadTalk {
            resolved: false,
            said: vec![("me".into(), 1_793_613_600)],
            bodies: vec![body],
        }))
    });
    host.expect_reply().never();
    let repo = world.repo();

    let posted = Post::of(&host).due(&mut world.ctx(NOW), &repo, KEY);

    assert_eq!(posted, 1);
    let state = keep::Replies::on(&world.conn).state(id).unwrap();
    assert_eq!(state, Some(Say::Posted));
}

#[test]
fn a_stored_path_reply_is_not_sent_and_a_normal_row_beside_it_is_sent() {
    let mut world = World::new("path-reply-not-sent");
    world.pr(KEY, Pr::InReview, picture("aaaa111"));
    world.reply(KEY, "t-1", "/private/tmp/x/scratchpad/reply-r1.md");
    world.reply(KEY, "t-2", "Moved the enum.");
    let written = world.written(KEY);
    let path_id = written[0].id;
    let normal_id = written[1].id;
    world.move_reply(path_id, SayEvent::Due);
    world.move_reply(normal_id, SayEvent::Due);
    let mut host = quiet_thread();
    host.expect_reply()
        .withf(|_, _, thread, body| thread == "t-2" && body.contains("Moved the enum."))
        .times(1)
        .returning(|_, _, _, _| Wrote::Done(String::new()));
    let repo = world.repo();

    let posted = Post::of(&host).due(&mut world.ctx(NOW), &repo, KEY);

    assert_eq!(posted, 1);
    let path_state = keep::Replies::on(&world.conn).state(path_id).unwrap();
    assert_eq!(path_state, Some(Say::Due));
    let normal_state = keep::Replies::on(&world.conn).state(normal_id).unwrap();
    assert_eq!(normal_state, Some(Say::Posted));
}

fn marked(world: &World) -> bool {
    let clone = world
        .state_dir
        .checkouts()
        .join(".repos")
        .join(world.repo().name.as_str());
    clone.join(".git/prw-fetched/pushed").exists()
}

fn cloned(world: &World) {
    let clone = world
        .state_dir
        .checkouts()
        .join(".repos")
        .join(world.repo().name.as_str());
    std::fs::create_dir_all(clone.join(".git")).unwrap();
}

#[test]
fn a_push_that_lands_marks_the_clone_so_the_next_reads_fetch() {
    let mut world = pushing("marks-the-clone");
    cloned(&world);
    let git = lands(world.worktree());
    quietly(&mut world, git).unwrap();
    assert!(marked(&world));
}

#[test]
fn decide_outcome_sets_done_pr_why_only_when_non_empty() {
    let mut world = pushing("done-pr-why");
    let job = world.job(KEY);
    let snap = Push::outcome_snap(
        &world.ctx(NOW),
        KEY,
        &job,
        Some("aaaa111".parse().unwrap()),
        Some("bbbb222".parse().unwrap()),
    )
    .unwrap();
    let read = ReadAt::of(Some("aaaa111".parse().unwrap()), 0, snap).unwrap();

    let pushed = PushRule::decide_outcome(&read, &Outcome::Pushed, KEY, NOW);
    assert!(pushed.actions.iter().any(|action| matches!(
        action,
        PushAction::DonePr {
            word: "pushed",
            why: None,
            ..
        }
    )));

    let lost = PushRule::decide_outcome(&read, &Outcome::LeaseLost, KEY, NOW);
    assert!(lost.actions.iter().any(|action| matches!(
        action,
        PushAction::DonePr {
            word: "lease_lost",
            why: Some(why),
            ..
        } if !why.is_empty()
    )));
}

fn pushing_with_a_damaged_session(name: &str) -> World {
    let mut world = pushing(name);
    world.item(KEY, "f1", &STAGED);
    world.reply(KEY, "t-1", "Renamed.");
    world.session("fix-1", prw_core::session::Kind::Fix);
    world
        .conn
        .write(|tx| tx.exec("UPDATE sessions SET kind = 'unread'", []))
        .unwrap();
    world
}

#[test]
fn a_push_that_lands_while_its_session_cannot_be_read_is_recorded_and_its_replies_posted() {
    let mut world = pushing_with_a_damaged_session("lands-unread");
    let reply_id = world.written(KEY)[0].id;
    let mut host = quiet_thread();
    host.expect_reply()
        .times(1)
        .returning(|_, _, _, _| Wrote::Done(String::new()));
    let git = lands(world.worktree());

    let (done, lines) = prw_core::log::captured(|| run(&mut world, git, host));

    assert_eq!(done.unwrap().0, Outcome::Pushed);
    assert_eq!(world.state(KEY), Pr::InReview);
    assert_eq!(world.item_state(KEY, "f1"), "pushed");
    assert_eq!(world.staged_heads(KEY), None);
    assert_eq!(
        keep::Replies::on(&world.conn).state(reply_id).unwrap(),
        Some(Say::Posted)
    );
    let kept: serde_json::Value =
        serde_json::from_str(&world.note("pushed", KEY).unwrap()).unwrap();
    assert_eq!(
        kept,
        serde_json::json!({"sha": "bbbb222", "ids": ["f1"], "own": ""})
    );
    assert_eq!(
        world.note("settle-held", KEY),
        Some("bbbb222\nf1".into()),
        "the word to the session waits"
    );
    let recorded = "the push is kept with no session";
    let said = lines.iter().filter(|line| line.contains(recorded)).count();
    assert_eq!(said, 1, "{lines:?}");
}

#[test]
fn a_push_that_loses_its_lease_while_its_session_cannot_be_read_lets_go_of_the_fixes() {
    let mut world = pushing_with_a_damaged_session("lost-unread");
    let other = format!("fix-1/{KEY}9");
    for kind in ["told", "toldat"] {
        world.keep_note(kind, &format!("fix-1/{KEY}"), "7");
        world.keep_note(kind, &other, "7");
    }
    let mut git = MockGit::new();
    git.expect_staged().returning(|_| Ok(false));
    no_local_branch(&mut git);
    git.expect_push_leased().times(1).returning(|_, _, _| {
        Err(prw_core::git::Failed::from_reach(
            prw_core::reach::Reach::Answered,
            "rejected".into(),
        ))
    });
    git.expect_remote_head()
        .returning(|_, _| Ok("cccc333".parse().ok()));
    git.expect_head()
        .returning(|_| Ok("aaaa111".parse().unwrap()));

    let (outcome, _) = quietly(&mut world, git).unwrap();

    assert_eq!(outcome, Outcome::LeaseLost);
    assert_ne!(world.state(KEY), Pr::Pushing);
    assert_ne!(world.item_state(KEY, "f1"), "staged");
    assert_eq!(world.staged_heads(KEY), None);
    for kind in ["told", "toldat"] {
        assert_eq!(world.note(kind, &format!("fix-1/{KEY}")), None, "{kind}");
        assert_eq!(world.note(kind, &other), Some("7".into()), "{kind}");
    }
}
