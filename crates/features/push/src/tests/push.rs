use std::path::PathBuf;

use prw_core::git::{Failed, MockGit};
use prw_core::githost::{MockGitHost, PrState, ThreadTalk, Wrote};
use prw_pr::engine::{PrivateHead, PUSH_NOTE};
use prw_pr::item::ItemEvent;
use prw_pr::pr::Pr;
use prw_store::keep::{self, Say, SayEvent};
use prw_store::pushoutcome::PushOutcome;
use prw_types::footer::Footer;

use crate::note::MARKER;
use crate::post::Post;
use crate::pushworld::{
    no_local_branch, picture, quiet_thread, still, Mocks, World, BRANCH, KEY, NOW,
};
use crate::reword::Reword;

use super::*;

const NOTE: &str = "1. Renamed the helper.";
const OFFLINE: &str = "fatal: unable to access the remote: Could not resolve host: github.com";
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

fn committed() -> MockGit {
    let mut git = MockGit::new();
    git.expect_staged().returning(|_| Ok(true));
    git.expect_amend().times(1).returning(|_, _| Ok(()));
    git
}

fn lands(folder: PathBuf) -> MockGit {
    let mut git = committed();
    no_local_branch(&mut git);
    git.expect_push_leased()
        .withf(move |at, branch, read| {
            at == folder && branch == BRANCH && read.as_str() == "aaaa111"
        })
        .times(1)
        .returning(|_, _, _| Ok(()));
    git.expect_head()
        .returning(|_| Ok("bbbb222".parse().unwrap()));
    git
}

fn failing(why: &'static str, remote: Result<&'static str, &'static str>) -> MockGit {
    let mut git = committed();
    git.expect_push_leased()
        .times(1)
        .returning(move |_, _, _| Err(Failed::Said(why.into())));
    git.expect_remote_head().returning(move |_, _| {
        remote
            .map(|head| head.parse().ok())
            .map_err(|why| Failed::Said(why.into()))
    });
    git
}

fn lost() -> MockGit {
    let mut git = failing("! [rejected] stale info", Ok("cccc333"));
    git.expect_head()
        .returning(|_| Ok("bbbb222".parse().unwrap()));
    git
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
        let mut git = MockGit::new();
        git.expect_staged().returning(|_| Ok(true));
        git.expect_amend().never();
        git.expect_push_leased().never();
        let said = run(&mut world, git, still(state));
        let why = said.err().map(|why| why.line).unwrap_or_default();
        assert!(why.contains("nothing is pushed"), "{why}");
        assert_eq!(world.state(KEY), Pr::Pushing, "the check reads its end");
    }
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

fn read_by_the_review(world: &mut World) {
    let mut git = MockGit::new();
    git.expect_head()
        .returning(|_| Ok("aaaa111".parse().unwrap()));
    git.expect_unsaved().returning(|_| Ok(false));
    git.expect_write_tree().returning(|_| Ok("tree".into()));
    let ctx = world.ctx(NOW);
    TreeRead::begin(&ctx, &git, KEY, "aaaa111", true).unwrap();
    TreeRead::end(&ctx, KEY, &["f1".to_string()]).unwrap();
}

#[test]
fn a_refused_push_is_your_call_with_the_whole_line_and_keeps_the_staged_row() {
    const REFUSAL: &str = "To https://github.com/acme/orders.git ! [remote rejected] HEAD -> x \
        remote: error: refusing to update a workflow without `workflow` scope";
    let mut world = pushing("refused");
    world.reply(KEY, "t-1", "Fixed.");
    let (outcome, _) = quietly(&mut world, failing(REFUSAL, Ok("aaaa111"))).unwrap();
    assert_eq!(outcome, Outcome::Refused(REFUSAL.into()));
    assert_eq!(world.state(KEY), Pr::YourCall);
    let why = world.why(KEY);
    assert!(why.starts_with(REFUSAL) && !why.contains('\n'), "{why}");
    assert!(world.staged_heads(KEY).is_some());
}

#[test]
fn a_push_git_could_not_reach_stays_pushing_and_the_next_run_pushes() {
    let mut world = pushing("unreached");
    assert!(quietly(&mut world, failing(OFFLINE, Err(OFFLINE))).is_err());
    assert_eq!(world.state(KEY), Pr::Pushing);
    let git = lands(world.worktree());
    quietly(&mut world, git).unwrap();
    assert_eq!(world.state(KEY), Pr::InReview);
}

#[test]
fn a_staged_fix_is_amended_and_pushed_with_a_lease_on_the_head_it_read() {
    let mut world = pushing("leased");
    let git = lands(world.worktree());
    let (outcome, _) = quietly(&mut world, git).unwrap();
    assert_eq!(outcome, Outcome::Pushed);
    assert_eq!(world.state(KEY), Pr::InReview);
    assert_eq!(world.note(LOST, KEY), None);
}

#[test]
fn a_lost_lease_unstages_the_fixes_and_posts_nothing() {
    let mut world = pushing("lost");
    world.item(KEY, "f1", &STAGED);
    world.reply(KEY, "t-1", "Fixed.");
    let (outcome, _) = quietly(&mut world, lost()).unwrap();
    assert_eq!(outcome, Outcome::LeaseLost);
    assert_eq!(world.item_state(KEY, "f1"), "open");
    assert!(world.written(KEY).is_empty());
    assert_eq!(world.note(LOST, KEY).as_deref(), Some("aaaa111"));
    assert_eq!(world.staged_heads(KEY), None);
    assert_eq!(world.state(KEY), Pr::InReview);
}

#[test]
fn a_push_that_lands_posts_the_note_once_with_the_mark_of_pr_watch_first() {
    let mut world = pushing("noted");
    PushNote::keep_for(&mut world.ctx(NOW), KEY, NOTE).unwrap();
    let mut host = quiet_thread();
    expect_note(&mut host);
    let git = lands(world.worktree());
    run(&mut world, git, host).unwrap();
    let empty = MockGitHost::new();
    let note = PushNote {
        post: Post::of(&empty),
    };
    let repo = world.repo();
    note.post_kept(&mut world.ctx(NOW), &repo, KEY);
    assert_eq!(world.note(PUSH_NOTE, KEY), None);
}

#[test]
fn a_lost_lease_posts_nothing_and_keeps_the_note_for_the_push_that_does_land() {
    let mut world = pushing("note-kept");
    PushNote::keep_for(&mut world.ctx(NOW), KEY, NOTE).unwrap();
    quietly(&mut world, lost()).unwrap();
    assert_eq!(world.note(PUSH_NOTE, KEY).as_deref(), Some(NOTE));
    world.enter(KEY, Pr::Pushing);
    world.staged(KEY, "aaaa111", "aaaa111");
    let git = lands(world.worktree());
    let mut host = still(PrState::Open);
    expect_note(&mut host);
    run(&mut world, git, host).unwrap();
    assert_eq!(world.note(PUSH_NOTE, KEY), None);
}

#[test]
fn a_lost_lease_marks_nothing_and_drops_the_note() {
    let mut world = pushing("tree-lost");
    world.item(KEY, "f1", &STAGED);
    read_by_the_review(&mut world);
    assert!(world.note("read-tree", KEY).is_some());
    quietly(&mut world, lost()).unwrap();
    assert_eq!(world.note("read-tree", KEY), None);
    assert_eq!(PrivateHead::get(&world.conn, KEY).unwrap(), None);
    assert_eq!(world.item_state(KEY, "f1"), "open");
}

#[test]
fn a_push_that_failed_keeps_the_note_and_the_next_try_marks_the_head() {
    let mut world = pushing("tree-kept");
    world.item(KEY, "f1", &STAGED);
    read_by_the_review(&mut world);
    assert!(quietly(&mut world, failing(OFFLINE, Err(OFFLINE))).is_err());
    assert!(world.note("read-tree", KEY).is_some());
    assert_eq!(world.item_state(KEY, "f1"), "staged");
    let mut git = lands(world.worktree());
    git.expect_tree_of().returning(|_, _| Ok("tree".into()));
    quietly(&mut world, git).unwrap();
    assert_eq!(world.item_state(KEY, "f1"), "done");
    assert_eq!(
        PrivateHead::get(&world.conn, KEY).unwrap().as_deref(),
        Some("bbbb222")
    );
}

fn checkout(clean: bool) -> MockGit {
    let mut git = MockGit::new();
    git.expect_resolve().returning(|_, _| None);
    git.expect_worktrees()
        .returning(|dir| vec![(dir.into(), Some(format!("refs/heads/{BRANCH}")))]);
    git.expect_rebasing_branch().returning(|_| None);
    git.expect_clean().returning(move |_| clean);
    git
}

fn held(world: &mut World, git: MockGit) -> Option<String> {
    let mocks = Mocks {
        git,
        ..Mocks::default()
    };
    let state_dir = world.state_dir.clone();
    mocks
        .parts()
        .push()
        .held(&mut world.ctx(NOW), &state_dir, KEY)
        .unwrap()
}

#[test]
fn a_held_push_keeps_why_until_your_checkout_is_clear() {
    let mut world = pushing("held");
    let why = format!("your checkout of {BRANCH} has uncommitted changes");
    assert_eq!(held(&mut world, checkout(false)), Some(why.clone()));
    assert_eq!(world.note(HOLD, KEY), Some(why));
    assert_eq!(held(&mut world, checkout(true)), None);
    assert_eq!(world.note(HOLD, KEY), None);
}

const OLD_MESSAGE: &str = "Grants return GRANTED or ALREADY_GRANTED";
const NEW_MESSAGE: &str = "Grants return a boolean";

fn message_only(amends: usize) -> MockGit {
    let mut git = MockGit::new();
    git.expect_staged().returning(|_| Ok(false));
    git.expect_message()
        .withf(|_, rev| rev == "HEAD")
        .returning(|_, _| Ok(OLD_MESSAGE.into()));
    git.expect_amend()
        .withf(|_, message| message.as_deref() == Some(NEW_MESSAGE))
        .times(amends)
        .returning(|_, _| Ok(()));
    no_local_branch(&mut git);
    git.expect_head()
        .returning(|_| Ok("bbbb222".parse().unwrap()));
    git
}

fn reworded(world: &mut World, text: &str) {
    Reword(KEY).keep(&mut world.ctx(NOW), text).unwrap();
}

#[test]
fn a_staged_message_alone_is_amended_with_it_and_pushed_with_the_lease() {
    let mut world = pushing("reword-lands");
    reworded(&mut world, NEW_MESSAGE);
    let folder = world.worktree();
    let mut git = message_only(1);
    git.expect_push_leased()
        .withf(move |at, branch, read| {
            at == folder && branch == BRANCH && read.as_str() == "aaaa111"
        })
        .times(1)
        .returning(|_, _, _| Ok(()));
    let (outcome, _) = quietly(&mut world, git).unwrap();
    assert_eq!(outcome, Outcome::Pushed);
    assert_eq!(world.state(KEY), Pr::InReview);
    assert_eq!(Reword(KEY).kept(&world.ctx(NOW)).unwrap(), None);
}

#[test]
fn a_lost_lease_keeps_the_staged_message() {
    let mut world = pushing("reword-lost");
    reworded(&mut world, NEW_MESSAGE);
    let mut git = message_only(1);
    git.expect_push_leased()
        .times(1)
        .returning(|_, _, _| Err(Failed::Said("! [rejected] stale info".into())));
    git.expect_remote_head()
        .returning(|_, _| Ok("cccc333".parse().ok()));
    git.expect_head()
        .returning(|_| Ok("bbbb222".parse().unwrap()));
    let (outcome, _) = quietly(&mut world, git).unwrap();
    assert_eq!(outcome, Outcome::LeaseLost);
    assert_eq!(
        Reword(KEY).kept(&world.ctx(NOW)).unwrap().as_deref(),
        Some(NEW_MESSAGE)
    );
}

#[test]
fn a_message_the_head_already_has_is_not_amended_again() {
    let mut world = pushing("reword-twice");
    reworded(&mut world, OLD_MESSAGE);
    let folder = world.worktree();
    let mut git = message_only(0);
    git.expect_push_leased()
        .withf(move |at, _, read| at == folder && read.as_str() == "aaaa111")
        .times(1)
        .returning(|_, _, _| Ok(()));
    let (outcome, _) = quietly(&mut world, git).unwrap();
    assert_eq!(outcome, Outcome::Pushed);
}

#[test]
fn a_push_retried_after_a_crash_keeps_its_replies_and_makes_them_due() {
    let mut world = pushing("retry-after-crash");
    world.reply(KEY, "th-1", "Done.");
    let mut git = MockGit::new();
    git.expect_staged().returning(|_| Ok(false));
    git.expect_push_leased()
        .times(1)
        .returning(|_, _, _| Err(Failed::Said("! [rejected] stale info".into())));
    git.expect_remote_head()
        .returning(|_, _| Ok("bbbb222".parse().ok()));
    git.expect_head()
        .returning(|_| Ok("bbbb222".parse().unwrap()));
    no_local_branch(&mut git);
    let mut host = quiet_thread();
    host.expect_reply()
        .withf(|_, _, thread, body| thread == "th-1" && body.contains("Done."))
        .times(1)
        .returning(|_, _, _, _| Wrote::Done(String::new()));
    let (outcome, _) = run(&mut world, git, host).unwrap();
    assert_eq!(outcome, Outcome::Pushed);
    assert_eq!(world.state(KEY), Pr::InReview);
    assert!(world.written(KEY).is_empty());
}

#[test]
fn a_git_error_when_checking_staged_does_not_amend_or_push() {
    let mut world = pushing("staged-git-err");
    let mut git = MockGit::new();
    git.expect_staged()
        .returning(|_| Err(Failed::Said("index locked".into())));
    git.expect_amend().never();
    git.expect_push_leased().never();
    let said = quietly(&mut world, &git);
    let why = said.err().map(|why| why.line).unwrap_or_default();
    assert!(why.contains("index locked"), "{why}");
}

#[test]
fn a_refused_push_keeps_its_outcome_with_the_why() {
    const REFUSAL: &str = "remote: error: refusing to update a workflow";
    let mut world = pushing("outcome-refused");
    quietly(&mut world, failing(REFUSAL, Ok("aaaa111"))).unwrap();
    let kept = PushOutcome::of(world.ctx(NOW).conn, KEY);
    let expected = PushOutcome {
        at: NOW,
        word: "push_refused".into(),
        why: REFUSAL.into(),
        head: String::new(),
    };
    assert_eq!(kept, Some(expected));
}

#[test]
fn a_push_that_lands_keeps_its_outcome_with_the_head() {
    let mut world = pushing("outcome-lands");
    let git = lands(world.worktree());
    quietly(&mut world, git).unwrap();
    let kept = PushOutcome::of(world.ctx(NOW).conn, KEY);
    let expected = PushOutcome {
        at: NOW,
        word: "pushed".into(),
        why: String::new(),
        head: "bbbb222".into(),
    };
    assert_eq!(kept, Some(expected));
}

#[test]
fn a_push_whose_outcome_is_not_kept_still_ends() {
    let dir = std::env::temp_dir().join(format!("prw-push-outcome-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let state_dir = prw_types::statedir::StateDir::new(dir.clone());
    drop(prw_store::store::Store::open_app(&state_dir).unwrap());
    let mut readonly = prw_store::store::Store::open_read(&state_dir.db()).unwrap();
    let reg = prw_store::registry::Registry::default();
    let ctx = prw_pr::engine::Ctx {
        conn: &mut readonly,
        state_dir: &state_dir,
        reg: &reg,
        now: NOW,
        auto_work: prw_store::check::AutoWork {
            fix: true,
            push: true,
        },
        auto_branch: prw_store::check::AutoBranch {
            merge: false,
            rebase: false,
        },
    };
    Push::keep_outcome(&ctx, KEY, "pushed", "", "bbbb222".into());
    assert_eq!(PushOutcome::of(&readonly, KEY), None);
    drop(readonly);
    let _ = std::fs::remove_dir_all(&dir);

    let mut world = pushing("outcome-unwritten");
    let git = lands(world.worktree());
    quietly(&mut world, git).unwrap();
    assert_eq!(world.state(KEY), Pr::InReview);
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
fn a_lost_lease_and_a_refused_push_leave_the_clone_unmarked() {
    let mut world = pushing("lost-no-mark");
    cloned(&world);
    quietly(&mut world, lost()).unwrap();
    assert!(!marked(&world));
    let mut world = pushing("refused-no-mark");
    cloned(&world);
    quietly(&mut world, failing("remote: error: refused", Ok("aaaa111"))).unwrap();
    assert!(!marked(&world));
}

#[test]
fn login_resolution_follows_account_presence() {
    for (name, host_name, resolve_login) in [
        ("push-no-acc", "push-no-acc.example.test", false),
        ("push-with-acc", "push-with-acc.example.test", true),
    ] {
        let mut world = pushing(name);
        let cfg = serde_json::json!({
            "notifications": false,
            "repos": [{
                "repo": "acme/orders",
                "name": "orders",
                "host": host_name,
                "folder": world.folder
            }]
        });
        std::fs::write(world.state_dir.config(), cfg.to_string()).unwrap();
        let mut mocks = Mocks {
            git: checkout(true),
            ..Mocks::default()
        };
        if resolve_login {
            mocks
                .host
                .expect_login()
                .withf(move |h| h == host_name)
                .times(1)
                .returning(|_| Ok("me".parse().unwrap()));
        } else {
            mocks.host.expect_login().never();
        }
        let mut parts = mocks.parts();
        parts.resolve_login = resolve_login;
        let state_dir = world.state_dir.clone();
        assert_eq!(
            parts
                .push()
                .held(&mut world.ctx(NOW), &state_dir, KEY)
                .unwrap(),
            None
        );
    }
}
