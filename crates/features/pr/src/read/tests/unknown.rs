use serde_json::{json, Value};

use super::node::Node;
use super::Repos;

/// A node of acme-orders#301 with a head, whose `mergeable` is `answer` (`None`: GitHub gave none).
fn node_with(answer: Option<&str>) -> Value {
    let mut node = json!({"number": 301, "headRefOid": "h301"});
    if let Some(answer) = answer {
        node["mergeable"] = json!(answer);
    }
    node
}

#[test]
fn unknown_or_missing_mergeable_is_unsure() {
    let read = |answer| {
        let (picture, _) = Node::of("acme-orders", "me", &node_with(answer))
            .picture()
            .unwrap();
        (picture.unsure, picture.conflicts)
    };
    assert_eq!(read(Some("UNKNOWN")), (true, false));
    assert_eq!(read(None), (true, false));
    assert_eq!(read(Some("MERGEABLE")), (false, false));
    assert_eq!(read(Some("CONFLICTING")), (false, true));
}

#[test]
fn a_node_with_no_head_gives_no_picture() {
    let headless = json!({"number": 301, "mergeable": "MERGEABLE"});
    assert!(Node::of("acme-orders", "me", &headless).picture().is_none());
    assert!(Node::of("acme-orders", "me", &node_with(Some("MERGEABLE")))
        .picture()
        .is_some());
}

/// Whether `conflicts` is set after a read of a node whose `mergeable` is `answer`, which came after a read that saw a
/// conflict.
fn conflicts_after(answer: &str) -> bool {
    let (picture, _) = Node::of("acme-orders", "me", &node_with(Some(answer)))
        .picture()
        .unwrap();
    let mut earlier = picture.clone();
    earlier.conflicts = true;
    let mut repos = Repos::default();
    repos.before.insert(picture.key.clone(), earlier);
    repos.found.push(picture);
    repos.keep_conflicts();
    repos.found[0].conflicts
}

#[test]
fn unknown_after_conflicting_keeps_the_conflict_for_the_readers_of_it() {
    assert!(conflicts_after("UNKNOWN"));
}

#[test]
fn mergeable_after_conflicting_ends_the_conflict() {
    assert!(!conflicts_after("MERGEABLE"));
}
