//! Sessions in prw, part 4 end to end, on the page and in the sessions you open: prw serve lists the sessions and
//! opens a session's terminal in the page (its keys reach the program), and `prw session-start` is the hook of a
//! Claude you open yourself. The program in the host is the testkit's fake tty, installed as `claude`.
use crate::common;

use std::path::Path;
use std::process::Command;

use common::server::Server;
use common::{wait, World};
use serde_json::{json, Value};

pub(crate) const T0: &str = "2026-11-02T10:00:00Z";
const ID: &str = "API-1-orders-121-fix";
pub(crate) const CONFIG: &str =
    r#"{"repos": [{"repo": "acme/orders"}], "me": "me", "session_list": true}"#;

fn sessions(server: &Server) -> Vec<Value> {
    let answer = server.get(&format!("/api/sessions?t={}", server.token));
    assert_eq!(answer.code, 200, "{}", answer.body);
    answer.json()["rows"].as_array().unwrap().clone()
}

fn one(server: &Server, id: &str) -> Option<Value> {
    sessions(server).into_iter().find(|one| one["tmux"] == id)
}

fn action(server: &Server, what: &str, id: &str) -> u16 {
    server
        .api("POST", "/api/action", &json!({"action": what, "id": id}))
        .code
}

#[test]
fn the_page_lists_the_sessions_and_opens_a_terminal_that_reaches_the_program() {
    let w = World::new(CONFIG);
    let folder = w.folder("orders-121");
    let flags = [
        "--repo",
        "orders",
        "--pr",
        "121",
        "--ticket",
        "API-1",
        "--folder",
        folder.to_str().unwrap(),
    ];
    assert_eq!(w.start("a", "fix", &flags)["id"], ID);

    // An event while prw serve is down is kept; serve takes it at its start.
    assert_eq!(w.event("a", ID, "approval", "").code, 0);
    let (args, log) = (w.log("page-args"), w.log("page"));
    let env = [
        ("FAKE_TTY_ARGS", args.to_str().unwrap()),
        ("FAKE_TTY_LOG", log.to_str().unwrap()),
    ];
    let server = Server::start(&w.s, &env);
    let mine = one(&server, ID).expect("the session is listed");
    assert_eq!(
        mine["state"], "running",
        "it waits for an approval, and its row runs"
    );
    assert_eq!(
        (mine["repo"].as_str(), mine["pr"].as_u64()),
        (Some("orders"), Some(121))
    );
    assert_eq!(mine["rogue"], "");

    // The terminal streams the host's screen at once; keys and the window's size reach the program.
    let open = json!({"repo": "orders", "pr": 121, "cols": 100, "rows": 30});
    let mut term = server.stream("/api/terminal/open", &open);
    assert!(term.head.starts_with("HTTP/1.1 200"), "{}", term.head);
    assert_eq!(term.header("x-terminal-session").as_deref(), Some(ID));
    assert_eq!(term.header("x-terminal-reopened").as_deref(), Some("0"));
    let id = term.header("x-terminal-id").expect("its id");
    assert!(term.sees("ready", 5), "the screen at open: {}", term.text());
    let input = |data: &str| {
        server.api(
            "POST",
            "/api/terminal/input",
            &json!({"id": id, "data": data}),
        )
    };
    assert_eq!(input("hello\r").code, 200);
    assert!(term.sees("got: hello", 5), "typed in: {}", term.text());
    let size = json!({"id": id, "cols": 120, "rows": 40});
    assert_eq!(server.api("POST", "/api/terminal/resize", &size).code, 200);
    std::thread::sleep(std::time::Duration::from_millis(600));
    input("size\r");
    assert!(term.sees("size 120x40", 5), "resized: {}", term.text());

    // Closing the terminal detaches; the program goes on. A closed terminal takes no more keys.
    let close = server.api("POST", "/api/terminal/close", &json!({"id": id}));
    assert_eq!(close.json()["ok"], true);
    assert!(wait(|| w
        .session(ID)
        .is_some_and(|one| one["attached"] == false)));
    assert_eq!(input("late\r").code, 404);

    // A host no record knows is rogue; End it ends it. A host with a live record is never called rogue.
    assert_eq!(w.s.prw(&["host", "rogue1", "--", "claude"]).code, 0);
    assert_ne!(one(&server, "rogue1").unwrap()["rogue"], "");
    assert_eq!(one(&server, ID).unwrap()["rogue"], "");
    assert_eq!(action(&server, "end-rogue", ID), 409);
    assert_eq!(action(&server, "end-rogue", "rogue1"), 200);
    assert!(wait(|| one(&server, "rogue1").is_none()), "ended");

    // The Claude log as Markdown.
    w.plant_turns(ID);
    let export = json!({"repo": "orders", "pr": 121, "session": ID});
    let exported = server.api("POST", "/api/terminal/export", &export);
    assert_eq!(exported.code, 200, "{}", exported.body);
    let text = std::fs::read_to_string(exported.json()["path"].as_str().unwrap()).unwrap();
    assert!(
        text.contains("Fix the thing") && text.contains("Done."),
        "{text}"
    );

    // A session whose host ended is resumed first.
    w.s.prw(&["send", ID, "quit"]);
    assert!(wait(|| w.sessions().is_empty()));
    assert_eq!(w.event("a", ID, "end", "").code, 0); // started again by the hook
    w.s.prw(&["send", ID, "quit"]);
    assert!(wait(|| w.sessions().is_empty()));
    assert_eq!(w.event("a", ID, "end", "").code, 0);
    assert_eq!(w.state_of(ID), "ended");
    let mut again = server.stream("/api/terminal/open", &open);
    assert_eq!(
        again.header("x-terminal-reopened").as_deref(),
        Some("1"),
        "{}",
        again.head
    );
    assert!(again.sees("ready", 5), "{}", again.text());
    let claude = w.session(ID).unwrap()["claude"]
        .as_str()
        .unwrap()
        .to_string();
    assert_eq!(
        common::flag(
            w.launches("page", 1)[0]["args"].as_array().unwrap(),
            "--resume"
        ),
        claude
    );
    server.stop();
}

pub(crate) fn git(folder: &Path, args: &[&str]) {
    let run = Command::new("git")
        .arg("-C")
        .arg(folder)
        .args(args)
        .output()
        .unwrap();
    assert!(
        run.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&run.stderr)
    );
}

pub(crate) fn clone_of(w: &World, name: &str, branch: &str) -> String {
    let folder = w.folder(name);
    git(&folder, &["init", "-q", "-b", branch]);
    git(
        &folder,
        &[
            "remote",
            "add",
            "origin",
            "https://github.com/acme/orders.git",
        ],
    );
    folder.to_str().unwrap().to_string()
}

pub(crate) fn hook(w: &World, event: &str, session: &str, folder: &str, flags: &[&str]) -> String {
    let input = json!({"hook_event_name": event, "session_id": session, "cwd": folder}).to_string();
    let mut words = vec!["session-start"];
    words.extend_from_slice(flags);
    let run = w.run(&[], &input, &words);
    assert_eq!(run.code, 0, "{}", run.err);
    run.out
}

pub(crate) fn picture(w: &World, key: &str, facts: Value) {
    let mut one = json!({"key": key, "head": "h1", "base": "main", "title": "Fix the name", "author": "ann",
        "reviews": [{"by": "me", "state": "COMMENTED", "head": "h1", "mine": true}]});
    for (name, value) in facts.as_object().unwrap() {
        one[name] = value.clone();
    }
    let body = json!({"pictures": [one]}).to_string();
    let run = w.run(&[], &body, &["state", "pictures", "--json"]);
    assert_eq!(run.code, 0, "{}", run.err);
}

#[test]
fn the_hook_of_a_session_you_open_tells_what_waits_and_the_findings_once_per_head() {
    let w = World::new(CONFIG);
    *w.now.borrow_mut() = T0.into();
    let mine = clone_of(&w, "orders", "feat-x");
    let elsewhere = w.folder("notes").to_str().unwrap().to_string();
    picture(
        &w,
        "orders#12",
        json!({"mine": true, "draft": true, "reviews": []}),
    );

    // In a clone of a watched repo, it lists the PRs whose move is yours; anywhere else, nothing.
    let said = hook(&w, "SessionStart", "s1", &mine, &["--watched-only"]);
    assert!(
        said.contains("orders#12") && said.contains("Draft"),
        "{said}"
    );
    assert_eq!(
        hook(&w, "SessionStart", "s1", &elsewhere, &["--watched-only"]),
        ""
    );
    // A session PR Watch started needs none of it.
    let run = w.run(
        &[("PR_WATCH_BACKGROUND", "orders-1-fix")],
        &json!({"hook_event_name": "SessionStart", "cwd": mine}).to_string(),
        &["session-start"],
    );
    assert_eq!(run.out, "");

    // At each prompt: the open findings of the PR on this branch, once per head.
    picture(
        &w,
        "orders#13",
        json!({"mine": true, "branch": "feat-x", "title": "Rename it", "findings": 1}),
    );
    let found = w.s.prw(&[
        "state",
        "item",
        "orders#13",
        "f1",
        "found",
        "--by",
        "session:review",
        "--kind",
        "finding",
        "--job",
        "fix-orders#13-2",
    ]);
    assert_eq!(found.code, 0, "{}", found.err);
    let told = hook(&w, "UserPromptSubmit", "s1", &mine, &[]);
    assert!(told.contains("orders#13") && told.contains("f1"), "{told}");
    assert_eq!(
        hook(&w, "UserPromptSubmit", "s1", &mine, &[]),
        "",
        "told already"
    );
    assert!(
        hook(&w, "UserPromptSubmit", "s2", &mine, &[]).contains("f1"),
        "another session"
    );
    picture(
        &w,
        "orders#13",
        json!({"mine": true, "branch": "feat-x", "title": "Rename it", "findings": 1, "head": "h2"}),
    );
    assert!(
        hook(&w, "UserPromptSubmit", "s1", &mine, &[]).contains("f1"),
        "a new head"
    );
    assert_eq!(hook(&w, "UserPromptSubmit", "s1", &elsewhere, &[]), "");

    // Setting it up writes the hook into the settings of Claude, once.
    for _ in 0..2 {
        assert_eq!(w.s.prw(&["session-start", "--install"]).code, 0);
    }
    let settings: Value = serde_json::from_str(
        &std::fs::read_to_string(w.s.home().join(".claude/settings.json")).unwrap(),
    )
    .unwrap();
    for name in ["SessionStart", "UserPromptSubmit"] {
        let hooks = settings["hooks"][name].as_array().unwrap();
        assert_eq!(hooks.len(), 1, "{name}: {hooks:?}");
        let command = hooks[0]["hooks"][0]["command"].as_str().unwrap();
        assert!(
            command.contains("session-start") && command.contains("--watched-only"),
            "{command}"
        );
    }
}

#[test]
fn a_session_host_starts_claude_with_telemetry_off() {
    let w = World::new(CONFIG);
    let folder = w.folder("orders-121");
    let flags = [
        "--repo",
        "orders",
        "--pr",
        "121",
        "--ticket",
        "API-1",
        "--folder",
        folder.to_str().unwrap(),
    ];
    assert_eq!(w.start("a", "fix", &flags)["id"], ID);
    let seen = wait(|| common::quiet_starts(&w.s) >= 1);
    assert!(seen, "the host started claude");
}
