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

/// The guard as the launch's settings name it, called with a Jira comment on `key`: its exit code.
fn comment(w: &World, launched: &Value, key: &str) -> i32 {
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
    let folder = serde_json::from_str::<Value>(limits).unwrap()["folders"][0].clone();
    let call = json!({"tool_name": "Bash", "cwd": folder,
        "tool_input": {"command": format!("prw jira comment {key} note.md")}});
    w.s.prw_with(&[], &call.to_string(), &["guard", limits])
        .code
}

#[test]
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

    let launched = w.launched("plan");
    let comment = |key: &str| comment(&w, &launched, key);
    assert_eq!(comment("ORD-5"), 0, "its own ticket is allowed");
    assert_eq!(
        comment("ORD-6"),
        0,
        "its subtask, read at the check, is allowed"
    );
}

#[test]
fn a_ticket_session_may_comment_on_its_story_from_its_start_and_when_taken_up_again() {
    let jira = jira_of(&[sub("ORD-6", ("In Progress", "indeterminate"), "ORD-5")]);
    let w = world(&jira);
    tickets_check(&w, T0);
    let folder = w.folder("build");
    let flags = ["--ticket", "ORD-6", "--folder", folder.to_str().unwrap()];
    let id = w.start("build", "build", &flags)["id"]
        .as_str()
        .unwrap()
        .to_string();
    let first = w.launched("build");
    assert_eq!(comment(&w, &first, "ORD-5"), 0, "no check since its start");

    // it ends, and the next check removes its keys
    w.s.prw(&["send", &id, "quit"]);
    assert!(common::wait(|| w.session(&id).is_none()), "it ended");
    tickets_check(&w, "2026-11-02T09:05:00Z");
    let starts = std::fs::read_to_string(w.log("build-args"))
        .unwrap()
        .lines()
        .count();

    // told the merge, it goes on, and writes on its story before any check
    let (args, log) = (w.log("build-args"), w.log("build"));
    let told = w.run(
        &common::tag_env(&args, &log),
        "",
        &["sessions", "restart", &id, "merged"],
    );
    assert_eq!(told.code, 0, "{}", told.err);
    let again = w.launches("build", starts + 1).remove(starts);
    assert_eq!(
        flag(again["args"].as_array().unwrap(), "--resume"),
        flag(first["args"].as_array().unwrap(), "--session-id"),
        "the same conversation"
    );
    assert_eq!(comment(&w, &again, "ORD-5"), 0, "no check since it went on");
    assert_eq!(
        comment(&w, &again, "ORD-9"),
        2,
        "another story stays refused"
    );
}
