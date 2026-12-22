use prw_core::git::Failed;
use prw_core::githost::{MockGitHost, ThreadTalk, Wrote};
use prw_pr::item::ItemEvent;
use prw_pr::pr::Pr;

use crate::pushworld::{picture, Mocks, World, KEY, NOW};

use super::*;

#[test]
fn a_fix_outside_the_repo_with_nothing_staged_keeps_posting_its_replies_once() {
    let mut world = World::new("outside");
    world.pr(KEY, Pr::Fixing, picture("head"));
    world.item(
        KEY,
        "f1",
        &[ItemEvent::Found, ItemEvent::Agree, ItemEvent::Fixed],
    );
    let notes = world.folder.join("notes.md");
    std::fs::write(&notes, "the plan\n").unwrap();
    let diff = world.folder.join("f1.diff");
    let text = format!(
        "--- /dev/null\n+++ b/{}\n@@ -0,0 +1 @@\n+x\n",
        notes.to_string_lossy().trim_start_matches('/')
    );
    std::fs::write(&diff, text).unwrap();
    world.keep_note(FIXED_AT, &format!("{KEY}/f1"), &diff.to_string_lossy());
    world.reply(KEY, "t-1", "Done in the notes.");

    let mut host = MockGitHost::new();
    host.expect_thread_talk()
        .returning(|_, _| Ok(Some(ThreadTalk::default())));
    host.expect_reply()
        .times(1)
        .returning(|_, _, _, _| Wrote::Done(String::new()));
    let mut mocks = Mocks::default();
    mocks.git.expect_clean().returning(|_| false);
    mocks.git.expect_head().returning(|_| Err(Failed::TimedOut));
    let no_push = NoPush {
        git: &mocks.git,
        post: Post::of(&host),
    };
    let state_dir = world.state_dir.clone();
    let folder = world.folder.join("checkouts");
    let job = world.job(KEY);
    let staged = no_push
        .run(&mut world.ctx(NOW), &state_dir, KEY, &job, &folder)
        .unwrap();
    assert_eq!(staged.outcome, NO_PUSH);
    assert_eq!(world.item_state(KEY, "f1"), "done");
    let repo = world.repo();
    assert_eq!(Post::of(&host).due(&mut world.ctx(NOW), &repo, KEY), 0);
}

fn outside_by_its_line(world: &World, line: &str) -> bool {
    let diff = world.folder.join("line.diff");
    std::fs::write(
        &diff,
        format!("--- /dev/null\n+++ {line}\n@@ -0,0 +1 @@\n+x\n"),
    )
    .unwrap();
    NoPush::outside_repo(&diff.to_string_lossy())
}

fn a_file_outside(world: &World) -> String {
    let notes = world.folder.join("notes.md");
    std::fs::write(&notes, "the plan\n").unwrap();
    notes.to_string_lossy().into_owned()
}

#[test]
fn a_file_outside_the_repo_is_found_under_any_prefix_git_writes() {
    let world = World::new("outside-prefix");
    let whole = a_file_outside(&world);
    let path = whole.trim_start_matches('/');
    let mut refused = vec!["2/", "work/"];
    refused.retain(|prefix| !outside_by_its_line(&world, &format!("{prefix}{path}")));
    assert!(refused.is_empty(), "{refused:?}");
}

#[test]
fn a_file_outside_the_repo_is_found_by_the_default_no_and_whole_path() {
    let world = World::new("outside-plain");
    let whole = a_file_outside(&world);
    let path = whole.trim_start_matches('/');
    for line in [
        format!("b/{path}"),
        path.to_string(),
        format!("{whole}\t2026-12-22 10:00:00.000000000 +0000"),
    ] {
        assert!(outside_by_its_line(&world, &line), "{line}");
    }
}

#[test]
fn a_path_of_the_repo_is_not_outside_it_under_any_prefix() {
    let world = World::new("outside-repo-path");
    for line in ["b/src/main.rs", "2/src/orders/api/main.rs"] {
        assert!(!outside_by_its_line(&world, line), "{line}");
    }
}

#[cfg(unix)]
#[test]
fn a_whole_path_that_is_not_here_is_not_read_without_its_first_folder() {
    let world = World::new("outside-whole");
    let whole = a_file_outside(&world);
    assert!(!outside_by_its_line(&world, &format!("/absent{whole}")));
}
