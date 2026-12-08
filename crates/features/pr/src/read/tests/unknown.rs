use serde_json::{json, Value};

use super::node::Node;
use super::repo::Got;
use super::{waits, Repos};
use crate::answer::Pull;
use crate::check::JiraStep;
use crate::picture::Picture;

fn node_with(mergeable: &str) -> Value {
    let mut node: Value = serde_json::from_str(include_str!("node.json")).expect("the node");
    node["mergeable"] = json!(mergeable);
    node
}

fn picture(mergeable: &str) -> Picture {
    let pull = Pull::read(&node_with(mergeable)).expect("a whole node");
    Node::of("acme-orders", "me", &pull).picture().0
}

#[test]
fn unknown_mergeable_is_unsure() {
    let read = |answer| {
        let picture = picture(answer);
        (picture.flags.unsure, picture.main_diff.conflicts)
    };
    assert_eq!(read("UNKNOWN"), (true, false));
    assert_eq!(read("MERGEABLE"), (false, false));
    assert_eq!(read("CONFLICTING"), (false, true));
}

#[test]
fn a_node_with_no_mergeable_or_no_head_is_an_error() {
    for key in ["mergeable", "headRefOid"] {
        let mut node = node_with("MERGEABLE");
        node.as_object_mut().expect("a node").remove(key);
        assert!(Pull::read(&node).is_err(), "{key}");
    }
    let mut headless = node_with("MERGEABLE");
    headless["headRefOid"] = json!("");
    assert!(Pull::read(&headless).is_err());
}

fn read_after(picture: Picture, earlier: Picture) -> Picture {
    let mut repos = Repos::default();
    repos.before.insert(picture.key.clone(), earlier);
    repos.found.push(picture);
    repos.keep_unread();
    repos.found.remove(0)
}

fn conflicts_after(answer: &str) -> bool {
    let picture = picture(answer);
    let mut earlier = picture.clone();
    earlier.main_diff.conflicts = true;
    read_after(picture, earlier).main_diff.conflicts
}

fn team_ask_after(teams: Option<&[String]>) -> bool {
    let pull = Pull::read(&node_with("MERGEABLE")).expect("a whole node");
    let picture = Node::of("acme-orders", "me", &pull)
        .with_teams(teams)
        .picture()
        .0;
    let mut earlier = picture.clone();
    earlier.team_ask.team_requested = true;
    read_after(picture, earlier).team_ask.team_requested
}

#[test]
fn a_failed_team_read_keeps_the_last_team_ask() {
    assert!(team_ask_after(None));
}

#[test]
fn a_good_team_read_ends_a_team_ask_that_is_gone() {
    assert!(!team_ask_after(Some(&[])));
}

#[test]
fn unknown_after_conflicting_keeps_the_conflict_for_the_readers_of_it() {
    assert!(conflicts_after("UNKNOWN"));
}

#[test]
fn mergeable_after_conflicting_ends_the_conflict() {
    assert!(!conflicts_after("MERGEABLE"));
}

#[test]
fn a_cut_node_is_reported_as_not_read() {
    let mut cut = node_with("MERGEABLE");
    cut.as_object_mut().expect("a node").remove("merged");
    let mut got = Got::default();
    assert!(got.pull(prw_types::PrNumber::new(7), Some(&cut)).is_none());
    let mut repos = Repos::default();
    repos.take("acme-orders", got);
    let report = repos.report(1, 0, Vec::new(), JiraStep::skipped(""));
    let unread = [(
        "acme-orders".to_string(),
        prw_types::PrNumber::new(7),
        "GitHub's read is cut (missing field `merged`)".to_string(),
    )];
    assert_eq!(report.unread, unread);
}

#[test]
fn only_a_wait_skips_a_repo_and_an_answer_of_github_fails_the_check() {
    assert!(waits("reading docs failed: gh: HTTP 502"));
    assert!(waits("reading docs failed: dial tcp: no such host"));
    assert!(!waits("reading docs failed: gh: HTTP 404"));
    assert!(!waits("reading docs failed: took too long"));
}
