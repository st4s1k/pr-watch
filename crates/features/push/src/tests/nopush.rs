use prw_core::git::{Failed, MockGit};
use prw_core::githost::Wrote;
use prw_core::prreads::MockPrReads;
use prw_core::prwrites::MockPrWrites;
use prw_pr::item::ItemEvent;
use prw_pr::pr::Pr;

use crate::pushworld::{picture, quiet_thread, World, KEY, NOW};

use super::*;

const SAID: &str = "Done in the notes.";

fn fixing(name: &str) -> World {
    let mut world = World::new(name);
    world.pr(KEY, Pr::Fixing, picture("head"));
    world
}

fn fixed(world: &mut World, id: &str, diff_of: &str) {
    let events = [ItemEvent::Found, ItemEvent::Agree, ItemEvent::Fixed];
    world.item(KEY, id, &events);
    let diff = world.folder.join(format!("{id}.diff"));
    let text = format!("--- /dev/null\n+++ b/{diff_of}\n@@ -0,0 +1 @@\n+x\n");
    std::fs::write(&diff, text).unwrap();
    world.keep_note(FIXED_AT, &format!("{KEY}/{id}"), &diff.to_string_lossy());
}

fn fixed_outside_the_repo(world: &mut World) {
    let notes = world.folder.join("notes.md");
    std::fs::write(&notes, "the plan\n").unwrap();
    fixed(world, "f1", notes.to_string_lossy().trim_start_matches('/'));
    world.reply(KEY, "t-1", SAID);
}

fn replying(times: usize) -> MockPrWrites {
    let mut writes = MockPrWrites::new();
    writes
        .expect_reply()
        .withf(|_, number, thread, body| {
            *number == prw_types::PrNumber::new(167) && thread == "t-1" && !body.is_empty()
        })
        .times(times)
        .returning(|_, _, _, _| Wrote::Done(String::new()));
    writes
}

fn run(world: &mut World, writes: &MockPrWrites, reads: &MockPrReads) -> Result<Staged, Failure> {
    let mut git = MockGit::new();
    git.expect_clean().returning(|_| false);
    git.expect_head().returning(|_| Err(Failed::TimedOut));
    let no_push = NoPush {
        git: &git,
        post: Post {
            writes,
            reads,
            account: None,
        },
    };
    let state_dir = world.state_dir.clone();
    let folder = world.folder.join("checkouts");
    let job = world.job(KEY);
    no_push.run(&mut world.ctx(NOW), &state_dir, KEY, &job, &folder)
}

#[test]
fn a_fix_outside_the_repo_with_nothing_staged_keeps_posting_its_replies_once() {
    let mut world = fixing("outside");
    fixed_outside_the_repo(&mut world);
    let (writes, reads) = (replying(1), quiet_thread());
    assert_eq!(run(&mut world, &writes, &reads).unwrap().outcome, NO_PUSH);
    assert_eq!(world.item_state(KEY, "f1"), "done");
    let post = Post {
        writes: &writes,
        reads: &reads,
        account: None,
    };
    let repo = world.repo();
    assert_eq!(post.due(&mut world.ctx(NOW), &repo, KEY), 0);
}

#[test]
fn a_fix_in_the_repo_with_nothing_staged_is_still_refused() {
    let mut world = fixing("in-repo");
    fixed_outside_the_repo(&mut world);
    fixed(&mut world, "f2", "a.txt");
    let why = run(&mut world, &MockPrWrites::new(), &MockPrReads::new());
    let why = why.err().unwrap().line;
    assert!(why.contains("nothing is staged"), "{why}");
    assert_eq!(world.item_state(KEY, "f1"), "fixed_locally");
    assert!(world.due(KEY).is_empty());
}

#[test]
fn a_reply_that_speaks_of_a_change_with_nothing_staged_in_the_worktree_is_refused() {
    let mut world = fixing("speaks");
    world.reply(KEY, "t-1", "Fair point, added.");
    let why = run(&mut world, &MockPrWrites::new(), &MockPrReads::new());
    let why = why.err().unwrap().line;
    assert!(why.contains("speaks of a change"), "{why}");
    assert!(why.contains("checkouts"), "{why}");
    assert!(world.due(KEY).is_empty());
}

#[test]
fn a_not_changed_reply_with_nothing_staged_is_posted_and_pushes_nothing() {
    let mut world = fixing("not-changed");
    let word = format!("{}: the test needs it", Thread::UNCHANGED);
    world.keep_note(items::SAID, &format!("{KEY}/t-1"), &word);
    world.reply(KEY, "t-1", "Left as it is.");
    let staged = run(&mut world, &replying(1), &quiet_thread()).unwrap();
    assert_eq!(staged.outcome, NO_PUSH);
    assert!(world.written(KEY).is_empty());
}
