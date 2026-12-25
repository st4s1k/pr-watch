use proptest::prelude::*;
use serde_json::{json, Value};
use testkit::Whole;

use super::Node;
use crate::latercommits::{LaterCommit, LaterCommits};
use crate::picture::{AskEvent, Picture};
use prw_core::githost::remotepr::RemotePr;

type Read = (Picture, Option<(prw_types::GitLogin, String)>);

fn node() -> Value {
    Whole::pr()
}

fn whole() -> Whole {
    Whole::of(node())
}

fn read(text: &str) -> Option<Read> {
    let node = serde_json::from_str::<Value>(text).ok()?;
    let pull = RemotePr::read(&node).ok()?;
    Some(Node::of("acme/orders", "me", &pull).picture())
}

fn read_without(pointer: &str, key: &str) -> Option<Read> {
    let mut node = node();
    node.pointer_mut(pointer)
        .and_then(Value::as_object_mut)
        .expect("a place")
        .remove(key)
        .expect("the key");
    read(&node.to_string())
}

proptest! {
    #[test]
    fn broken_nodes_are_an_error_or_the_whole_picture(text in whole().broken()) {
        let truth = read(whole().text());
        let given = read(&text);
        prop_assert!(given.is_none() || given == truth, "{given:?} from {text}");
    }
}

#[test]
fn the_whole_node_gives_its_picture() {
    let (picture, who) = read(whole().text()).expect("the picture");
    assert_eq!(picture.requested, ["cy", "orders-team"]);
    assert_eq!(picture.reviews.len(), 3);
    assert_eq!((picture.findings, picture.unanswered), (1, 1));
    assert_eq!(picture.resolved_threads.len(), 1);
    assert_eq!(picture.checks.failing, 1);
    assert_eq!(picture.stale_main.expect("stale").state, "pending");
    assert_eq!(who, Some(("me".parse().unwrap(), "Mel Example".into())));
}

#[test]
fn an_emptied_review_list_is_an_error_not_no_reviews() {
    let mut node = node();
    node["reviews"]["nodes"] = json!([]);
    assert!(read(&node.to_string()).is_none());
}

#[test]
fn a_node_with_no_merged_key_is_an_error_not_open() {
    assert!(read_without("", "merged").is_none());
}

#[test]
fn a_user_with_no_name_key_is_an_error() {
    assert!(read_without("/author", "name").is_none());
}

#[test]
fn a_comment_with_no_minimized_key_is_an_error_not_shown() {
    assert!(read_without("/comments/nodes/1", "isMinimized").is_none());
}

#[test]
fn a_thread_with_no_comments_key_is_an_error_not_a_thread_by_nobody() {
    assert!(read_without("/reviewThreads/nodes/1", "comments").is_none());
}

#[test]
fn a_teammates_thread_and_its_comments_show_the_time_they_were_sent() {
    let sent = "2026-11-01T18:00:00Z";
    let mut node = node();
    for list in ["comments", "last"] {
        node["reviewThreads"]["nodes"][1][list]["nodes"][0]["publishedAt"] = json!(sent);
    }
    let (picture, _) = read(&node.to_string()).expect("the picture");
    let thread = &picture.resolved_threads[0];
    assert_eq!(thread.at, sent);
    assert_eq!(thread.comments[0].at, sent);
}

#[test]
fn an_emptied_comment_list_is_an_error_not_no_comments() {
    let mut node = node();
    node["comments"]["nodes"] = json!([]);
    assert!(read(&node.to_string()).is_none());
}

fn pushed_after(merged: bool) -> Picture {
    let mut node = node();
    node["merged"] = json!(merged);
    node["headRefOid"] = json!("a1b2c3d4e5f6");
    node["headRef"]["target"] = json!({"oid": "b2c3d4e5f6a7", "history": {"nodes": [
        {"oid": "b2c3d4e5f6a7", "messageHeadline": "Fix the typo"},
        {"oid": "a1b2c3d4e5f6", "messageHeadline": "The change"},
    ]}});
    read(&node.to_string()).expect("the picture").0
}

#[test]
fn a_merged_pr_keeps_its_branch_s_tip_and_the_commits_pushed_after_the_merge() {
    let branch = pushed_after(true).branch_state;
    assert_eq!(branch.branch_tip, "b2c3d4e5f6a7".parse().ok());
    assert_eq!(
        branch.later,
        LaterCommits {
            new_commits: vec![LaterCommit {
                sha: "b2c3d4e".parse().unwrap(),
                title: "Fix the typo".into(),
            }],
            more_commits: false,
        }
    );
}

#[test]
fn an_open_pr_has_no_commit_pushed_after_a_merge() {
    assert_eq!(
        pushed_after(false).branch_state.later,
        LaterCommits::default()
    );
}

#[test]
fn a_branch_with_no_history_is_an_error_not_a_branch_with_no_later_commit() {
    assert!(read_without("/headRef/target", "history").is_none());
}

#[test]
fn a_picture_kept_before_the_tip_was_read_still_reads() {
    let kept: Picture =
        serde_json::from_str(r#"{"merged": true, "branch_there": true}"#).expect("a kept picture");
    assert!(kept.branch_state.branch_there);
    assert_eq!(kept.branch_state.branch_tip, None);
    assert_eq!(kept.branch_state.later, LaterCommits::default());
}

#[test]
fn timeline_requests_become_asks() {
    let mut node = node();
    let cy = json!({"__typename": "User", "login": "cy"});
    node["timelineItems"]["nodes"] = json!([
        {"__typename": "ReviewRequestedEvent", "createdAt": "2026-11-01T10:00:00Z", "requestedReviewer": cy},
        {"__typename": "ReviewRequestRemovedEvent", "createdAt": "2026-11-01T11:00:00Z", "requestedReviewer": cy},
    ]);
    let (picture, _) = read(&node.to_string()).expect("the picture");
    let ask = |at: &str, removed| AskEvent {
        login: "cy".into(),
        at: at.into(),
        removed,
    };
    assert_eq!(
        picture.asks,
        [
            ask("2026-11-01T10:00:00Z", false),
            ask("2026-11-01T11:00:00Z", true)
        ]
    );
}

#[test]
fn a_null_review_time_given_the_wrong_type_is_an_error() {
    let mut node = node();
    let time = &mut node["reviews"]["nodes"][2]["submittedAt"];
    assert!(time.is_null());
    *time = json!({});
    assert!(read(&node.to_string()).is_none());
}

mod random_texts {
    use proptest::prelude::*;
    use testkit::Texts;

    use super::super::keys;

    proptest! {
        #[test]
        fn ticket_keys_are_picked_out_of_any_text_without_stopping(
            text in Texts::new()
                .pieces(&["PRJ-12", "prj-12", "feature/", "/", "-", "_", "ORD_1-3", "\u{e9}", "PRJ-", "-12"])
                .samples(&["feature/prj-12-retry and ORD-3", "Fix PRJ-12\u{2014}ORD-7"])
                .strategy(),
            branch in any::<bool>()
        ) {
            let found = keys(&text, branch);
            prop_assert!(found.iter().all(|key| key.is_ascii()));
        }
    }
}

#[test]
fn only_an_approval_of_a_person_with_a_role_in_the_repo_is_by_a_person() {
    let by_a_person = |kind: &str, login: &str, role: &str, body: &str| {
        let mut node = node();
        node["reviewDecision"] = json!("APPROVED");
        let review = &mut node["reviews"]["nodes"][0];
        review["state"] = json!("APPROVED");
        review["body"] = json!(body);
        review["authorAssociation"] = json!(role);
        review["author"] = json!({"__typename": kind, "login": login, "name": null});
        let (picture, _) = read(&node.to_string()).expect("the picture");
        assert_eq!(picture.merge_facts.review_decision, "APPROVED");
        picture.reviews[0].by_a_person
    };
    for role in ["OWNER", "MEMBER", "COLLABORATOR"] {
        assert!(by_a_person("User", "ann", role, ""), "{role}");
    }
    for stranger in ["NONE", "CONTRIBUTOR", ""] {
        assert!(!by_a_person("User", "ann", stranger, ""), "{stranger}");
    }
    assert!(!by_a_person("Bot", "helper", "MEMBER", ""));
    assert!(!by_a_person("User", "helper[bot]", "MEMBER", ""));
    assert!(!by_a_person("User", "me", "OWNER", ""));
    let footer = prw_types::footer::Footer::Short.add("Looks good");
    assert!(!by_a_person("User", "ann", "MEMBER", &footer));
}

#[test]
fn a_null_review_decision_is_no_decision() {
    let mut node = node();
    node["reviewDecision"] = Value::Null;
    let (picture, _) = read(&node.to_string()).expect("the picture");
    assert_eq!(picture.merge_facts.review_decision, "");
}

fn run(name: &str, status: &str, conclusion: Option<&str>, required: bool) -> Value {
    json!({
        "__typename": "CheckRun", "name": name, "detailsUrl": null, "startedAt": null, "completedAt": null,
        "status": status, "conclusion": conclusion, "isRequired": required
    })
}

fn status(name: &str, state: &str, required: bool) -> Value {
    json!({
        "__typename": "StatusContext", "context": name, "targetUrl": null, "description": null,
        "createdAt": null, "state": state, "isRequired": required
    })
}

fn checks_of(contexts: Vec<Value>) -> crate::picture::Checks {
    let mut node = node();
    let contexts_node = &mut node["commits"]["nodes"][0]["commit"]["statusCheckRollup"]["contexts"];
    contexts_node["totalCount"] = json!(contexts.len());
    contexts_node["nodes"] = Value::Array(contexts);
    read(&node.to_string()).expect("the picture").0.checks
}

#[test]
fn the_required_checks_still_running_are_named() {
    let checks = checks_of(vec![
        run("test", "IN_PROGRESS", None, true),
        run("lint", "IN_PROGRESS", None, false),
        run("orchard", "COMPLETED", Some("SUCCESS"), true),
    ]);
    assert_eq!(checks.running, ["test"]);
    assert_eq!((checks.pending, checks.passed), (1, 1));
}

#[test]
fn a_required_status_still_pending_or_expected_is_named() {
    let checks = checks_of(vec![
        status("test", "PENDING", true),
        status("orchard", "EXPECTED", true),
        status("lint", "PENDING", false),
    ]);
    assert_eq!(checks.running, ["test", "orchard"]);
    assert_eq!(checks.pending, 2);
}

#[test]
fn a_required_unnamed_check_still_running_is_counted_with_no_name() {
    let checks = checks_of(vec![run("", "QUEUED", None, true)]);
    assert_eq!(checks.running, [""]);
    assert_eq!(checks.pending, 1);
}

#[test]
fn a_picture_stored_before_running_checks_loads_with_none() {
    let picture: Picture = serde_json::from_value(json!({"checks": {"pending": 1}})).unwrap();
    assert_eq!(picture.checks.pending, 1);
    assert_eq!(picture.checks.running, Vec::<String>::new());
}

mod changes_requested {
    use serde_json::{json, Value};

    use super::{node, read};
    use crate::lockline::Heading;

    fn review(by: &str, body: &str, id: u32) -> Value {
        json!({
            "id": format!("X{id}"),
            "url": format!("https://x/pull/301#pullrequestreview-{id}"),
            "state": "CHANGES_REQUESTED",
            "body": body,
            "submittedAt": format!("2026-11-02T1{id}:00:00Z"),
            "createdAt": format!("2026-11-02T1{id}:00:00Z"),
            "author": {"login": by, "__typename": "User", "name": null},
            "authorAssociation": "MEMBER",
            "commit": {"oid": "h301"}
        })
    }

    fn asked(reviews: Vec<Value>) -> (String, Vec<String>) {
        let mut node = node();
        node["reviews"]["totalCount"] = json!(reviews.len());
        node["reviews"]["nodes"] = Value::Array(reviews);
        let (picture, _) = read(&node.to_string()).expect("the picture");
        (picture.changes_url, picture.waits)
    }

    #[test]
    fn my_own_lock_is_not_a_change_request_in_any_heading() {
        let bodies = [
            Heading::stopped(3),
            format!("{} · step 3 of 6", Heading::running()),
            Heading::finished("h301"),
        ];
        for body in bodies {
            let (url, waits) = asked(vec![review("me", &body, 1)]);
            assert_eq!((url.as_str(), waits.len()), ("", 0), "{body}");
        }
    }

    #[test]
    fn my_own_change_request_without_a_lock_heading_still_counts() {
        let (url, waits) = asked(vec![review("me", "Please rename it first.", 1)]);
        assert_eq!(url, "https://x/pull/301#pullrequestreview-1");
        assert_eq!(waits, ["changes requested"]);
    }

    #[test]
    fn a_teammates_change_request_counts_beside_my_lock() {
        let (url, waits) = asked(vec![
            review("bo", "Please rename it first.", 1),
            review("me", &Heading::stopped(3), 2),
        ]);
        assert_eq!(url, "https://x/pull/301#pullrequestreview-1");
        assert_eq!(waits, ["changes requested"]);
    }

    #[test]
    fn a_teammates_running_lock_is_not_a_change_request_and_names_them_as_reviewing() {
        let body = format!("{} · step 3 of 6", Heading::running());
        let (url, waits) = asked(vec![review("bo", &body, 1)]);
        assert_eq!(url, "");
        assert_eq!(waits, ["bo is reviewing"]);
    }

    #[test]
    fn a_teammates_stopped_lock_is_not_a_change_request_and_says_it_blocks_merge() {
        let (url, waits) = asked(vec![review("cy", &Heading::stopped(3), 1)]);
        assert_eq!(url, "");
        assert_eq!(
            waits,
            ["cy's review stopped · blocks merge until finished or dismissed"]
        );
    }

    #[test]
    fn a_teammates_undismissed_finished_lock_blocks_merge_until_dismissed() {
        let (url, waits) = asked(vec![review("cy", &Heading::finished("h301"), 1)]);
        assert_eq!(url, "");
        assert_eq!(
            waits,
            ["cy's review stopped · blocks merge until finished or dismissed"]
        );
        let mut dismissed = review("cy", &Heading::finished("h301"), 2);
        dismissed["state"] = json!("DISMISSED");
        let (url, waits) = asked(vec![dismissed]);
        assert_eq!(url, "");
        assert_eq!(waits, Vec::<String>::new());
    }

    #[test]
    fn a_teammates_plain_change_request_still_counts_beside_another_teammates_lock() {
        let running = format!("{} · step 2 of 6", Heading::running());
        let (url, waits) = asked(vec![
            review("ann", "Please rename it first.", 1),
            review("bo", &running, 2),
        ]);
        assert_eq!(url, "https://x/pull/301#pullrequestreview-1");
        assert_eq!(waits, ["changes requested", "bo is reviewing"]);
    }
}
