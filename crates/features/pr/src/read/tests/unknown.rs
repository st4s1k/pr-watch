use serde_json::json;

use super::node::Node;
use super::Repos;

/// The picture read of a node whose `mergeable` is `answer`, after a read that saw a conflict.
fn conflicts_after(answer: &str) -> bool {
    let node = json!({"number": 301, "mergeable": answer});
    let (picture, _) = Node::of("orders", "me", &node).picture();
    let mut earlier = picture.clone();
    earlier.conflicts = true;
    let mut repos = Repos::default();
    repos.before.insert(picture.key.clone(), earlier);
    repos.found.push(picture);
    repos.keep_conflicts();
    repos.found[0].conflicts
}

#[test]
fn unknown_after_conflicting_keeps_the_conflict() {
    assert!(conflicts_after("UNKNOWN"));
}

#[test]
fn mergeable_after_conflicting_ends_the_conflict() {
    assert!(!conflicts_after("MERGEABLE"));
}
