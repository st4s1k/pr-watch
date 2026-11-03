//! Parity check, part 2 (dev/specs/rust-parity.md): the conflict replay, the failing-check pass of others' PRs and the
//! session's grants of the pushes group, settled by running prw.
use crate::common;

use common::ghworld::{mine, node, open_prs};
use common::gitworld::{git, kept, remote, BRANCH};
use common::reviewsworld::{prw as at, CONFIG as REVIEWING, T1};
use common::ticketworld::{
    check as tickets_check, github as tickets_github, jira_of, sub, world, T0,
};
use common::{flag, World};
use serde_json::{json, Value};

const ON: &str = r#"{"me": "me", "check_interval": 0, "repos": [{"repo": "acme/orders", "name": "orders"}],
    "auto_rebase": {"on": true}}"#;
const OTHER: &str = "feature/z-169";

#[test]
fn a_conflict_solved_once_is_replayed_when_the_same_conflict_comes_again() {
    let w = World::new(ON);
    let s = &w.s;
    let remote = remote(s);
    // a second PR adds the same b.txt as the first, cut from main before main changes it
    git(
        s,
        &remote.teammate,
        &["checkout", "-q", "-b", OTHER, "main"],
    );
    std::fs::write(remote.teammate.join("b.txt"), "the thing\n").unwrap();
    git(s, &remote.teammate, &["add", "b.txt"]);
    git(
        s,
        &remote.teammate,
        &["commit", "-q", "-m", "ORD-5 same thing"],
    );
    git(s, &remote.teammate, &["push", "-q", "origin", OTHER]);
    let other = git(s, &remote.teammate, &["rev-parse", "HEAD"]);
    git(s, &remote.teammate, &["checkout", "-q", BRANCH]);
    remote.main_moves(s, "b.txt", "main's version\n");

    // the first conflict is solved by the session's words
    open_prs(s, &[mine(167, (&remote.head, BRANCH, "main"), "conflict")]);
    assert_eq!(s.prw(&["check", "--once"]).code, 0);
    assert_eq!(kept(s, "orders#167")["state"], "conflicts_with_main");
    let folder = s.state().join("checkouts").join("orders-167");
    std::fs::write(folder.join("b.txt"), "both\n").unwrap();
    git(s, &folder, &["add", "b.txt"]);
    let solved = s.prw(&["conflicts-solved", "orders", "167"]);
    assert_eq!(solved.code, 0, "{}", solved.err);
    assert_eq!(remote.file(s, "b.txt"), "both");

    // the same conflict on the other PR: the resolution seen before is replayed, no session is asked
    open_prs(s, &[mine(169, (&other, OTHER, "main"), "conflict")]);
    assert_eq!(s.prw(&["check", "--once"]).code, 0);
    assert_eq!(
        remote.file_of(s, OTHER, "b.txt"),
        "both",
        "the branch was pushed with the replayed resolution; its state is {}",
        kept(s, "orders#169")["state"]
    );
    assert_eq!(kept(s, "orders#169")["state"], "in_review");
}

#[test]
#[ignore = "gap, item rust-parity-short-passes: a failing required check of someone else's PR starts no investigation pass, only the review"]
fn a_failing_required_check_of_anothers_pr_gets_an_investigation_pass() {
    let w = World::new(REVIEWING);
    let mut pr = node(201, "ann", "Fix a thing", json!({}));
    pr["commits"] = json!({"nodes": [{"commit": {"statusCheckRollup": {"contexts": {"nodes": [
        {"__typename": "CheckRun", "status": "COMPLETED", "conclusion": "FAILURE", "isRequired": true}]}}}}]});
    open_prs(&w.s, &[(201, pr)]);
    let run = at(&w, T1, &["check", "--once"]);
    assert_eq!(run.code, 0, "{}", run.err);
    let sessions = w.sessions();
    let kinds: Vec<String> = sessions
        .iter()
        .map(|one| format!("{} {}", one["kind"], one["id"]))
        .collect();
    assert!(
        sessions
            .iter()
            .any(|one| one["pr"] == "orders#201" && one["kind"] != "review"),
        "the sessions on orders#201: {kinds:?}"
    );
}

#[test]
#[ignore = "gap, item rust-parity-fix-sessions: a ticket's session may write Jira only on its own key; its subtasks read at a later check are not added"]
fn a_ticket_session_may_comment_on_a_subtask_read_after_it_started() {
    let jira = jira_of(&[sub("ORD-6", ("To Do", "new"), "ORD-5")]);
    let w = world(&jira);
    tickets_github(&w, &[(167, "ORD-6", "open")]);
    let folder = w.folder("plan");
    let flags = [
        "--repo",
        "orders",
        "--ticket",
        "ORD-5",
        "--folder",
        folder.to_str().unwrap(),
    ];
    assert_eq!(w.start("plan", "plan", &flags)["result"], "started");
    tickets_check(&w, T0);

    // the guard as the session's launch settings name it, called with a Jira comment on each key
    let launched = w.launched("plan");
    let args = launched["args"].as_array().unwrap();
    let settings: Value = serde_json::from_str(flag(args, "--settings")).unwrap();
    let hook = settings["hooks"]["PreToolUse"][0]["hooks"][0]["command"]
        .as_str()
        .unwrap();
    let limits = hook
        .split_once(" guard '")
        .unwrap()
        .1
        .trim_end_matches('\'');
    let comment = |key: &str| {
        let call = json!({"tool_name": "Bash", "cwd": folder,
            "tool_input": {"command": format!("prw jira comment {key} note.md")}});
        w.s.prw_with(&[], &call.to_string(), &["guard", limits])
            .code
    };
    assert_eq!(comment("ORD-5"), 0, "its own ticket is allowed");
    assert_eq!(
        comment("ORD-6"),
        0,
        "its subtask, read at the check, is refused"
    );
}
