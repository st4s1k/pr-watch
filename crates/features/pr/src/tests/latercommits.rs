use prw_core::githost::BranchCommit;

use super::LaterCommits;

const ASKED: usize = 6;
const MERGED: &str = "cccc111122223333444455556666777788889999";

fn commit(oid: &str, title: &str) -> BranchCommit {
    BranchCommit {
        oid: oid.parse().unwrap(),
        message_headline: title.into(),
    }
}

fn pushed(count: usize) -> Vec<BranchCommit> {
    (0..count)
        .map(|at| commit(&format!("{at}a1b2c3d4e5f"), &format!("Change {at}")))
        .collect()
}

fn named(later: &LaterCommits) -> Vec<(&str, &str)> {
    let commits = later.new_commits.iter();
    commits
        .map(|one| (one.sha.as_str(), one.title.as_str()))
        .collect()
}

#[test]
fn a_tip_that_is_the_merged_head_has_no_later_commit() {
    let history = [commit(MERGED, "The change"), commit("e4f5a6b7", "Older")];
    let later = LaterCommits::after(MERGED, &history, ASKED);
    assert_eq!(later, LaterCommits::default());
}

#[test]
fn two_commits_above_the_merged_head_are_both_named_newest_first() {
    let history = [
        commit("b2c3d4e5f6a7", "Add a test"),
        commit("a1b2c3d4e5f6", "Fix the typo"),
        commit(MERGED, "The change"),
        commit("e4f5a6b7", "Older"),
    ];
    let later = LaterCommits::after(MERGED, &history, ASKED);
    assert_eq!(
        named(&later),
        [("b2c3d4e", "Add a test"), ("a1b2c3d", "Fix the typo")]
    );
    assert!(!later.more_commits);
}

#[test]
fn six_commits_read_with_no_merged_head_among_them_are_named_and_there_are_more() {
    let later = LaterCommits::after(MERGED, &pushed(6), ASKED);
    assert_eq!(later.new_commits.len(), 6);
    assert!(later.more_commits);
}

#[test]
fn a_merged_head_that_is_the_last_of_the_six_leaves_five_and_no_more() {
    let mut history = pushed(5);
    history.push(commit(MERGED, "The change"));
    let later = LaterCommits::after(MERGED, &history, ASKED);
    assert_eq!(later.new_commits.len(), 5);
    assert!(!later.more_commits);
}

#[test]
fn a_rewritten_branch_of_three_commits_is_all_new_and_there_are_no_more() {
    let later = LaterCommits::after(MERGED, &pushed(3), ASKED);
    assert_eq!(later.new_commits.len(), 3);
    assert!(!later.more_commits);
}
