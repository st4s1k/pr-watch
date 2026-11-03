//! Parity check, part 2 (dev/specs/rust-parity.md): the team comments and the wait marks of the pushes group, settled
//! by running prw with the fake gh (and the fake Jira for the story).
use crate::common;

use common::ghworld::{node, open_prs};
use common::gitworld::{remote, stage, TITLE};
use common::server::Server;
use common::ticketworld::{
    check as tickets_check, github as tickets_github, jira_of, sub, world, T0,
};
use common::World;
use serde_json::{json, Value};

const CONFIG: &str =
    r#"{"me": "me", "check_interval": 0, "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;

fn comment(id: u32, by: &str, body: &str) -> Value {
    json!({"author": {"login": by, "name": by}, "body": body,
        "url": format!("https://github.com/acme/orders/pull/167#r{id}"), "createdAt": "2026-11-02T09:00:00Z"})
}

fn thread(id: &str, resolved: bool, comments: Vec<Value>) -> Value {
    let last = comments.last().cloned().into_iter().collect::<Vec<_>>();
    json!({"id": id, "isResolved": resolved, "isOutdated": false, "path": "b.txt", "line": 1,
        "comments": {"nodes": comments}, "last": {"nodes": last}})
}

/// GitHub's world: PR 167 of yours at `head` with these review threads.
fn github(w: &World, head: &str, threads: Vec<Value>) {
    let fields = json!({"headRefOid": head, "reviewThreads": {"nodes": threads}});
    open_prs(&w.s, &[(167, node(167, "me", TITLE, fields))]);
}

fn check(w: &World) {
    let run = w.run(&[], "", &["check", "--once"]);
    assert_eq!(run.code, 0, "{}", run.err);
}

fn card(server: &Server, number: u64) -> Value {
    let status = server.api("GET", "/api/status", &json!({})).json();
    status["myPrs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|one| one["number"] == number)
        .cloned()
        .unwrap_or_else(|| panic!("no card {number} in {status:#}"))
}

fn thread_of(card: &Value, id: &str) -> Value {
    card["fromReviewers"]["threads"]
        .as_array()
        .unwrap()
        .iter()
        .find(|one| one["id"] == id)
        .cloned()
        .unwrap_or_else(|| panic!("no thread {id} in {}", card["fromReviewers"]))
}

#[test]
#[ignore = "gap, item rust-parity-team-comments-2: the card holds only the first comment of a thread, not its last three"]
fn a_thread_on_the_card_shows_its_last_three_comments() {
    let w = World::new(CONFIG);
    let says = vec![
        comment(1, "ann", "c1"),
        comment(2, "me", "c2"),
        comment(3, "ann", "c3"),
        comment(4, "ann", "c4"),
    ];
    github(&w, "h167", vec![thread("t-1", false, says)]);
    check(&w);
    let server = Server::start(&w.s, &[]);
    let one = thread_of(&card(&server, 167), "t-1");
    let bodies: Vec<&str> = one["comments"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|c| c["body"].as_str())
        .collect();
    assert_eq!(bodies, ["c2", "c3", "c4"], "the card's comments");
}

#[test]
#[ignore = "gap, item rust-parity-team-comments-2: a thread resolved on GitHub is dropped from the card, not shown muted as resolved"]
fn a_thread_resolved_on_github_shows_muted_and_is_not_counted() {
    let w = World::new(CONFIG);
    let open = thread("t-1", false, vec![comment(1, "ann", "why?")]);
    let done = thread("t-2", true, vec![comment(2, "bob", "and this?")]);
    github(&w, "h167", vec![open, done]);
    check(&w);
    let server = Server::start(&w.s, &[]);
    let from = card(&server, 167)["fromReviewers"].clone();
    assert_eq!(from["count"], 1, "the resolved one is not counted: {from}");
    let one = thread_of(&card(&server, 167), "t-2");
    assert_eq!(one["resolved"], true);
}

#[test]
#[ignore = "gap, item rust-parity-team-comments-2: the session's word on a comment (fixed, your call, not changed) is kept but the card's thread carries no `said` for the page to draw"]
fn a_word_on_a_comment_shows_under_it_on_the_card() {
    let w = World::new(CONFIG);
    let remote = remote(&w.s);
    let ids = ["t-1", "t-2", "t-3"];
    let threads = ids
        .iter()
        .enumerate()
        .map(|(n, id)| thread(id, false, vec![comment(n as u32 + 1, "ann", "why?")]))
        .collect();
    github(&w, &remote.head, threads);
    check(&w);
    let folder = stage(&w.s, "fix.txt", "the fix\n");
    let folder = folder.to_str().unwrap();
    let words: [&[&str]; 3] = [
        &["t-1", "fixed", "renamed", "--folder", folder],
        &["t-2", "your call", "which one?"],
        &["t-3", "not changed", "outside the ticket"],
    ];
    for word in words {
        let mut args = vec!["comment", "orders", "167"];
        args.extend_from_slice(word);
        let run = w.run(&[], "", &args);
        assert_eq!(run.code, 0, "{args:?}: {}{}", run.out, run.err);
    }
    let server = Server::start(&w.s, &[]);
    let shown = card(&server, 167);
    for (id, state, why) in [
        ("t-1", "fixed", "renamed"),
        ("t-2", "your call", "which one?"),
        ("t-3", "not changed", "outside the ticket"),
    ] {
        let said = &thread_of(&shown, id)["said"];
        assert_eq!(said["state"], state, "{id}: {said}");
        assert_eq!(said["why"], why, "{id}: {said}");
    }
}

fn set_mark(w: &World, who: &str) {
    let run = w.run(&[], "", &["wait", "orders", "167", who, "the answer"]);
    assert_eq!(run.code, 0, "{}{}", run.out, run.err);
}

#[test]
#[ignore = "gap, item rust-parity-waits: only the word \"you\" makes a mark yours; your login, your GitHub name and its first word hold the merge for someone else"]
fn a_mark_on_you_is_yours_by_login_by_name_and_by_first_word() {
    let w = World::new(CONFIG);
    github(&w, "h167", vec![]);
    check(&w);
    let server = Server::start(&w.s, &[]);
    set_mark(&w, "you");
    assert_eq!(card(&server, 167)["merge"]["text"], "held: your go");
    // the login of the config, the GitHub name the card read (Name of me), and its first word
    for who in ["me", "Name of me", "Name"] {
        set_mark(&w, who);
        assert_eq!(
            card(&server, 167)["merge"]["text"],
            "held: your go",
            "a mark on {who:?}"
        );
    }
}

#[test]
#[ignore = "gap, item rust-parity-waits: a mark stays after its PR is no longer open (and one on a story after its last open PR)"]
fn a_mark_goes_when_its_pr_is_no_longer_open() {
    let w = World::new(CONFIG);
    github(&w, "h167", vec![]);
    check(&w);
    set_mark(&w, "Lena");
    let merged = json!({"merged": true, "closed": true});
    open_prs(&w.s, &[(167, node(167, "me", TITLE, merged))]);
    check(&w);
    let run = w.run(&[], "", &["unwait", "orders", "167"]);
    assert_eq!(run.code, 0, "{}", run.err);
    assert!(
        run.out.contains("had no wait mark"),
        "the mark of a merged PR was still there: {}",
        run.out
    );
}

#[test]
#[ignore = "gap, item rust-parity-waits: a mark on the whole story is kept under the PR's own ticket, so a sibling subtask's PR is not held; the old app keyed it by the story"]
fn a_mark_on_the_whole_story_holds_the_pr_of_a_sibling_subtask() {
    let jira = jira_of(&[
        sub("ORD-5", ("To Do", "new"), "ORD-1"),
        sub("ORD-6", ("To Do", "new"), "ORD-1"),
    ]);
    let w = world(&jira);
    tickets_github(&w, &[(167, "ORD-5", "open"), (168, "ORD-6", "open")]);
    tickets_check(&w, T0);
    let run = w.run(
        &[],
        "",
        &["wait", "orders", "167", "Lena", "the answer", "--story"],
    );
    assert_eq!(run.code, 0, "{}{}", run.out, run.err);
    let server = Server::start(&w.s, &[]);
    assert_eq!(card(&server, 167)["merge"]["text"], "held: waits for Lena");
    assert_eq!(
        card(&server, 168)["merge"]["text"],
        "held: waits for Lena",
        "the sibling's PR of the same story"
    );
}
