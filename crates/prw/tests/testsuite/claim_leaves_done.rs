//! A claim on a story reaches only its subtasks at work: one in Build goes to Not yours, one that is Done stays as it
//! is, with no refused move and no park.
use crate::common;

use common::jiraworld::issue;
use common::ticketworld::{check, jira_of, kept, sub, world, T0};

#[test]
fn a_claim_on_a_story_moves_its_build_subtask_and_leaves_its_done_subtask_as_it_is() {
    let family = [
        issue(
            "API-1",
            "The story",
            "Story",
            ("In Progress", "indeterminate"),
            Some("active"),
        ),
        sub("API-2", ("Done", "done"), "API-1"),
        sub("API-3", ("In Progress", "indeterminate"), "API-1"),
    ];
    let jira = jira_of(&family);
    let w = world(&jira);
    check(&w, T0);
    let to_build = ["plan", "written", "build_it"];
    let to_done = [&to_build[..], &["test", "pr_opened", "merged", "delivered"]].concat();
    for (key, events) in [("API-2", &to_done[..]), ("API-3", &to_build[..])] {
        for event in events {
            let by = if *event == "build_it" {
                "you"
            } else {
                "session:t"
            };
            let run = w.run(&[], "", &["state", "move", "step", key, event, "--by", by]);
            assert_eq!(run.code, 0, "{key} {event}: {}", run.err);
        }
    }
    let done = kept(&w, "API-2");
    assert_eq!(done["state"], "done");
    assert_eq!(kept(&w, "API-3")["state"], "build");

    let claim = w.run(&[], "", &["claim-ticket", "API-1"]);
    assert_eq!(claim.code, 0, "{}", claim.err);

    assert_eq!(kept(&w, "API-3")["state"], "not_yours");
    let after = kept(&w, "API-2");
    assert_eq!(after, done, "the Done subtask's row is unchanged");
    assert_eq!(after["parked"], false);
    let moves = w.run(&[], "", &["state", "moves", "--json"]).json();
    let refused: Vec<_> = moves["moves"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|one| one["refused"] == true)
        .collect();
    assert!(refused.is_empty(), "no move was refused: {refused:?}");
}
