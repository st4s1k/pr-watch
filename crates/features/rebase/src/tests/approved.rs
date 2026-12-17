use std::collections::HashMap;

use prw_core::git::{Failed, MockGit};
use prw_core::githost::MockGitHost;
use prw_pr::picture::{MergeFacts, Review};
use prw_types::CommitSha;

use crate::world::{picture, World, KEY};

use super::*;

const OLD: &str = "aaaa001";
const NEW: &str = "bbbb002";

fn approved_at(head: &str) -> Picture {
    Picture {
        key: KEY.into(),
        mine: true,
        reviews: vec![Review {
            by: "ann".into(),
            state: "APPROVED".into(),
            head: head.parse().ok(),
            by_a_person: true,
            ..Review::default()
        }],
        merge_facts: MergeFacts {
            review_decision: "APPROVED".into(),
            ..MergeFacts::default()
        },
        ..picture(NEW)
    }
}

fn rebased() -> MockGit {
    let mut git = MockGit::new();
    git.expect_has_commit().returning(|_, _| true);
    git.expect_is_ancestor().returning(|_, _, _| false);
    git.expect_merge_base().returning(|_, head, _| {
        let base = if head == OLD { "cccc003" } else { "dddd004" };
        Ok(base.parse().unwrap())
    });
    git.expect_cherry().returning(|_, _, _, _| Ok(Vec::new()));
    git.expect_changed().returning(|_, _, _| Ok(Vec::new()));
    git.expect_has_merge().returning(|_, _, _| Ok(false));
    git
}

fn compared(world: &World, git: &MockGit, picture: &Picture) -> bool {
    let (branches, main_shas) = (MockGitHost::new(), HashMap::<String, CommitSha>::new());
    let trial = Trial {
        state_dir: &world.state_dir,
        git,
        branches: &branches,
        main_shas: &main_shas,
    };
    let approved = Approved {
        trial: &trial,
        conn: &world.conn,
    };
    let settings = Settings::of(&world.state_dir);
    approved.compare(&settings, picture).unwrap();
    let same = Picture::same_heads_of(&world.conn, KEY, NEW).unwrap();
    let read = Picture {
        same_heads: same,
        ..picture.clone()
    };
    read.approved()
}

#[test]
fn an_approval_counts_after_a_hand_rebase_that_changed_no_patch_compared_once() {
    let world = World::new("hand-same");
    let mut git = rebased();
    git.expect_range_diff()
        .times(1)
        .returning(|_, _, _, _, _| Ok("1:  aaaa001 = 1:  bbbb002 Add the field".into()));
    let picture = approved_at(OLD);
    assert!(!picture.approved());
    assert!(compared(&world, &git, &picture));
    assert!(compared(&world, &git, &picture));
}

#[test]
fn a_hand_push_that_changed_a_patch_waits_for_a_new_approval_compared_once() {
    let world = World::new("hand-changed");
    let mut git = rebased();
    git.expect_range_diff()
        .times(1)
        .returning(|_, _, _, _, _| Ok("1:  aaaa001 ! 1:  bbbb002 Add the field".into()));
    let picture = approved_at(OLD);
    assert!(!compared(&world, &git, &picture));
    assert!(!compared(&world, &git, &picture));
}

#[test]
fn new_commits_on_the_approved_head_wait_for_a_new_approval_with_no_compare() {
    let world = World::new("hand-more");
    let mut git = MockGit::new();
    git.expect_has_commit().returning(|_, _| true);
    git.expect_is_ancestor().returning(|_, _, _| true);
    assert!(!compared(&world, &git, &approved_at(OLD)));
}

#[test]
fn a_failed_compare_waits_and_is_tried_at_the_next_check() {
    let world = World::new("hand-failed");
    let mut failing = rebased();
    failing
        .expect_range_diff()
        .times(1)
        .returning(|_, _, _, _, _| Err(Failed::TimedOut));
    let picture = approved_at(OLD);
    assert!(!compared(&world, &failing, &picture));
    let mut git = rebased();
    git.expect_range_diff()
        .times(1)
        .returning(|_, _, _, _, _| Ok("1:  aaaa001 = 1:  bbbb002 Add the field".into()));
    assert!(compared(&world, &git, &picture));
}

#[test]
fn an_approval_at_the_head_or_no_github_approval_asks_git_nothing() {
    let world = World::new("hand-none");
    let git = MockGit::new();
    assert!(compared(&world, &git, &approved_at(NEW)));
    let mut waiting = approved_at(OLD);
    waiting.merge_facts.review_decision = "REVIEW_REQUIRED".into();
    assert!(!compared(&world, &git, &waiting));
}
