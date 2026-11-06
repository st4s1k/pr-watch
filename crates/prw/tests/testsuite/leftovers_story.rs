//! The old `storystatus` and `storyfooter` (dev/specs/rust-parity.md): a ticket's own session shows its PRs' state in
//! a status line at the bottom of its window and hears it under every message, written by code, no Claude turn. Each
//! check writes `<ticket folder>/prs-status.txt`, one line per PR of the ticket; the session's launch settings name a
//! status line and a prompt hook that print it (`prw event <id> status|prompt`). `prw` runs as a program with the
//! fake gh and Jira. The old files' tests: tests/test_storystatus.py, tests/test_storyfooter.py.
use crate::common::ghworld::{answer, node, open_prs_with};
use crate::common::server::Server;
use crate::common::ticketworld::{check_with, post, say, serve, setup, ticket};
use crate::common::{wait, World};
use serde_json::{json, Value};

const KEY: &str = "API-6004";
const ID: (&str, &str) = ("plan-API-6004", "story");
const HEAD: &str = "Your story's PRs now:";

fn at(minute: u32) -> String {
    format!("2026-11-02T09:{minute:02}:00Z")
}

/// GitHub's world: these PRs of yours are named for the ticket; `(number, branch, base, open threads, merged)`.
fn github(w: &World, prs: &[(u32, &str, &str, usize, bool)]) {
    let nodes: Vec<(u32, Value)> = prs
        .iter()
        .map(|(number, branch, base, threads, merged)| {
            let thread = json!({"id": "t", "isResolved": false, "isOutdated": false, "path": "a.rs", "line": 1,
                "comments": {"nodes": [{"author": {"login": "me"}, "body": "Rename it."}]}});
            let extra = json!({"headRefName": branch, "baseRefName": base, "merged": merged, "closed": *merged,
                "reviewThreads": {"nodes": vec![thread; *threads]}});
            (*number, node(*number, "me", &format!("{KEY} Do the thing"), extra))
        })
        .collect();
    let none = answer(
        &["api", "graphql"],
        &["refPrefix"],
        json!({"data": {"repository": {"refs": {"nodes": []}}}}).to_string(),
    );
    open_prs_with(&w.s, &nodes, vec![none]);
}

fn started() -> (World, Server) {
    let (w, _jira) = setup(&[ticket(KEY, "Add the void flag")]);
    let server = serve(&w, "story");
    assert_eq!(
        post(&server, "/api/tickets/start", &json!({"key": KEY}))["ok"],
        true
    );
    w.launches("story", 1);
    assert_eq!(say(&w, ID, &["step", KEY, "plan"]).code, 0);
    (w, server)
}

fn file(w: &World) -> String {
    std::fs::read_to_string(w.s.state().join("tickets").join(KEY).join("prs-status.txt"))
        .unwrap_or_default()
}

#[test]
fn each_check_writes_the_state_of_the_tickets_prs_and_a_merged_one_reads_merged() {
    let (w, server) = started();
    github(
        &w,
        &[
            (167, "feature/a", "main", 2, false),
            (168, "feature/b", "feature/a", 0, false),
            (169, "feature/c", "main", 0, false),
        ],
    );
    check_with(&w, &at(1), "story");
    assert_eq!(
        file(&w),
        "#167 2 findings\n#168 waits on #167\n#169 nothing open\n"
    );

    // #169 merged, #167 has one thread left
    github(
        &w,
        &[
            (167, "feature/a", "main", 1, false),
            (168, "feature/b", "feature/a", 0, false),
            (169, "feature/c", "main", 0, true),
        ],
    );
    check_with(&w, &at(2), "story");
    assert_eq!(
        file(&w),
        "#167 1 finding\n#168 waits on #167\n#169 merged\n"
    );
    server.stop();
}

#[test]
fn the_status_line_and_the_prompt_hook_print_the_file_and_a_story_with_none_prints_nothing() {
    let (w, server) = started();
    let settings = w.launched("story")["args"]
        .as_array()
        .unwrap()
        .iter()
        .position(|arg| arg == "--settings")
        .map(|at| {
            w.launched("story")["args"][at + 1]
                .as_str()
                .unwrap()
                .to_string()
        })
        .expect("--settings");
    let settings: Value = serde_json::from_str(&settings).unwrap();
    assert!(
        settings["statusLine"]["command"]
            .as_str()
            .unwrap()
            .ends_with(&format!("event {} status", ID.0)),
        "{settings}"
    );
    assert!(
        settings["hooks"]["UserPromptSubmit"]
            .to_string()
            .contains(&format!("event {} prompt", ID.0)),
        "{settings}"
    );

    // no check yet: no file, nothing added
    assert_eq!(w.event("story", ID.0, "prompt", "").out, "");
    assert_eq!(w.event("story", ID.0, "status", "").out, "");

    github(&w, &[(167, "feature/a", "main", 1, false)]);
    check_with(&w, &at(1), "story");
    assert_eq!(
        w.event("story", ID.0, "status", "").out.trim(),
        "#167 1 finding"
    );
    assert_eq!(
        w.event("story", ID.0, "prompt", "").out.trim(),
        format!("{HEAD}\n#167 1 finding")
    );
    server.stop();
}

#[test]
fn a_message_pr_watch_sends_the_session_carries_the_lines_under_it() {
    let (w, server) = started();
    github(&w, &[(167, "feature/a", "main", 1, false)]);
    check_with(&w, &at(0), "story");
    *w.now.borrow_mut() = at(1);
    assert_eq!(w.event("story", ID.0, "stop", "").code, 0);
    check_with(&w, &at(4), "story");
    let log = w.log("story");
    let heard = || std::fs::read_to_string(&log).unwrap_or_default();
    assert!(
        wait(|| heard().contains("still has open items")),
        "{}",
        heard()
    );
    assert!(
        heard().contains(&format!("{HEAD}\n#167 1 finding")),
        "{}",
        heard()
    );
    server.stop();
}
