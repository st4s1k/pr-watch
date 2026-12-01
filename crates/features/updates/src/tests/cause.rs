use super::*;
use serde_json::json;

#[test]
fn a_dirty_copy_says_to_commit_or_stash() {
    let found = Cause::of(&json!({"dirty": ["a.rs"], "ahead": 0}));
    assert_eq!(found, [Cause::Dirty]);
    assert_eq!(
        found[0].words(),
        "Uncommitted changes: commit or stash them first."
    );
}

#[test]
fn one_local_commit_names_the_release() {
    let found = Cause::of(&json!({"dirty": [], "ahead": 1, "newVersion": "v1.392.1"}));
    assert_eq!(
        found[0].words(),
        "1 local commit is not in v1.392.1: rebase or reset it first."
    );
}

#[test]
fn two_local_commits_use_the_plural() {
    let found = Cause::of(&json!({"dirty": [], "ahead": 2, "newVersion": "v1.392.1"}));
    assert_eq!(
        found[0].words(),
        "2 local commits are not in v1.392.1: rebase or reset them first."
    );
}

#[test]
fn a_clean_copy_has_no_cause() {
    assert_eq!(Cause::of(&json!({"dirty": [], "ahead": 0})), []);
}
