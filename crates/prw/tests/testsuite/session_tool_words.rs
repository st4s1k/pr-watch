//! What a card says a session does right now, end to end: a tool call is shown as the old app's short words ("editing
//! OutboxPurgeJob.java", "reading the code", "running tests"), never as a path or a command, and a live line that is
//! too long for a row is cut. `prw` runs as a program with the fake claude; the hook is the one Claude Code runs.
use crate::common;

use common::server::Server;
use common::World;
use serde_json::{json, Value};

const CONFIG: &str =
    r#"{"repos": [{"repo": "acme/orders", "name": "orders", "auto_review": false}], "me": "me"}"#;
const ID: &str = "API-1-orders-121-fix";
const JAVA: &str = "/Users/me/.pr-watch/checkouts/accounts-171/src/OutboxPurgeJob.java";

fn fix(w: &World) {
    let folder = w.folder("orders-121");
    let flags = ["--repo", "orders", "--pr", "121", "--ticket", "API-1"];
    let flags = [&flags[..], &["--folder", folder.to_str().unwrap()]].concat();
    assert_eq!(w.start("a", "fix", &flags)["id"], ID);
}

/// The words the card shows for the call `tool` with `input`.
fn shown(w: &World, tool: &str, input: Value) -> String {
    let hook = json!({"tool_name": tool, "tool_input": input}).to_string();
    let run = w.event("a", ID, "tool", &hook);
    assert_eq!(run.code, 0, "{tool} {hook}: {}", run.err);
    w.session(ID).unwrap()["tool"].as_str().unwrap().into()
}

#[test]
fn a_tool_call_shows_as_the_old_apps_short_words_and_one_no_row_knows_shows_nothing() {
    let w = World::new(CONFIG);
    fix(&w);
    let cases = [
        // each row of the old table, one case: the first row that holds speaks
        (
            "Bash",
            json!({"command": "python3 bin/buildwait.py --limit 600"}),
            "waits for a build slot",
        ),
        (
            "Bash",
            json!({"command": "git push origin HEAD"}),
            "pushing",
        ),
        (
            "Bash",
            json!({"command": "git -C /x -c a=b rebase main"}),
            "rebasing",
        ),
        (
            "Bash",
            json!({"command": "cargo test -p prw"}),
            "running tests",
        ),
        (
            "Edit",
            json!({"file_path": JAVA}),
            "editing OutboxPurgeJob.java",
        ),
        (
            "Write",
            json!({"file_path": "/a/b/notes.md"}),
            "editing notes.md",
        ),
        (
            "MultiEdit",
            json!({"file_path": "/a/b/lib.rs"}),
            "editing lib.rs",
        ),
        (
            "NotebookEdit",
            json!({"notebook_path": "/a/b/c.ipynb"}),
            "editing c.ipynb",
        ),
        ("Read", json!({"file_path": JAVA}), "reading the code"),
        ("Grep", json!({"pattern": "Outbox"}), "reading the code"),
        ("Glob", json!({"pattern": "**/*.java"}), "reading the code"),
        (
            "Agent",
            json!({"prompt": "Find where the card is drawn"}),
            "waiting for a helper: Find where the card is drawn",
        ),
        // the parts of a command line, and the variables set before a command
        (
            "Bash",
            json!({"command": "echo go && A=1 B=x mvn -q test"}),
            "running tests",
        ),
        (
            "Bash",
            json!({"command": "ls | cargo build"}),
            "running tests",
        ),
        ("Edit", json!({}), "editing a file"),
        // the call's own description comes first; a call no row knows shows nothing, not its command or its path
        (
            "Bash",
            json!({"command": "cargo test", "description": "Run the tests"}),
            "Run the tests",
        ),
        ("Bash", json!({"command": "cat /etc/hosts"}), ""),
        ("Bash", json!({"command": "git status"}), ""),
        ("Agent", json!({}), ""),
        ("WebFetch", json!({"url": "https://example.com/a"}), ""),
    ];
    for (tool, input, words) in cases {
        assert_eq!(shown(&w, tool, input.clone()), words, "{tool} {input}");
    }
}

#[test]
fn a_live_line_longer_than_a_row_is_cut_at_about_60_characters_with_dots() {
    let w = World::new(CONFIG);
    fix(&w);
    let long = "x".repeat(160);
    let said = json!({"last_assistant_message": long}).to_string();
    assert_eq!(w.event("a", ID, "stop", &said).code, 0);
    shown(&w, "Bash", json!({"command": "ls", "description": long}));
    // the card of the PR: a live line for the session working on it
    w.run(
        &[],
        &json!({"pictures": [{"key": "orders#121", "mine": true, "head": "h1", "base": "main",
            "title": "Fix the name", "author": "me"}]})
        .to_string(),
        &["state", "pictures", "--json"],
    );
    let server = Server::start(&w.s, &[]);
    let state = server.api("GET", "/api/status", &json!({})).json();
    let card = state["myPrs"][0]["live"][0].clone();
    for field in ["doing", "now"] {
        let text = card[field].as_str().unwrap();
        assert!(
            text.ends_with('…') && (60..=61).contains(&text.chars().count()),
            "{field}: {text}"
        );
    }
    // a line that fits stays whole
    shown(&w, "Edit", json!({"file_path": JAVA}));
    let state = server.api("GET", "/api/status", &json!({})).json();
    assert_eq!(
        state["myPrs"][0]["live"][0]["now"],
        "editing OutboxPurgeJob.java"
    );
    server.stop();
}
