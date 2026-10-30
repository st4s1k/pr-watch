//! Ticket work, end to end: `prw` run as a program in the sandbox with the fake Jira, the fake claude and a real git
//! remote. Start picks the repo and makes a checkout of its own, the plan session speaks with `prw step | ask | unask |
//! question | decided | repo`, Build it goes on in the same conversation, Stop ends it and Resume brings it back with
//! the same id, and a reply to "Move to <repo>?" moves only on a yes or a repo's name.
mod common;

use common::gitworld;
use common::jiraworld::issue;
use common::server::Server;
use common::ticketworld::{check, github, jira_of, kept, row, world_of};
use common::{flag, tag_env, wait, World};
use serde_json::{json, Value};
use testkit::{FakeJira, Run};

const NOW: &str = "2026-11-02T09:00:00Z";

fn ticket(key: &str, title: &str) -> Value {
    issue(key, title, "Story", ("To Do", "new"), Some("active"))
}

/// A sandbox with two watched repos (only orders has a remote), the ticket read, and a server whose sessions log
/// under `tag`.
fn setup(tickets: &[Value]) -> (World, FakeJira) {
    let jira = jira_of(tickets);
    let w = world_of(&jira, &[("acme/ops", "ops"), ("acme/orders", "orders")]);
    let _remote = gitworld::remote(&w.s);
    check(&w, NOW);
    (w, jira)
}

fn serve(w: &World, tag: &str) -> Server {
    let (args, log) = (w.log(&format!("{tag}-args")), w.log(tag));
    Server::start(&w.s, &tag_env(&args, &log))
}

fn post(server: &Server, path: &str, body: &Value) -> Value {
    server.api("POST", path, body).json()
}

/// `prw <words>` as the session `id` runs it, a program it starts logging under `tag`.
fn say(w: &World, (id, tag): (&str, &str), words: &[&str]) -> Run {
    let (args, log) = (w.log(&format!("{tag}-args")), w.log(tag));
    let [a, b, c] = tag_env(&args, &log);
    w.run(&[("PR_WATCH_BACKGROUND", id), a, b, c], "", words)
}

fn stage(w: &World, key: &str) -> Value {
    row(w, key)["stage"].clone()
}

fn prompt(w: &World, tag: &str, start: usize) -> String {
    let launched = w.launches(tag, start + 1).remove(start);
    launched["args"]
        .as_array()
        .unwrap()
        .last()
        .unwrap()
        .as_str()
        .unwrap()
        .to_string()
}

#[test]
fn start_picks_the_repo_the_title_names_and_the_session_goes_from_plan_to_build_and_back_from_a_stop(
) {
    let (w, _jira) = setup(&[ticket("API-5121", "Add the void flag to orders")]);
    let rules = w.s.state().join("instructions");
    std::fs::create_dir_all(&rules).unwrap();
    std::fs::write(
        rules.join("list.json"),
        r#"{"items": [{"id": 1, "where": "", "kind": "text", "value": "assertj"},
            {"id": 2, "where": "ops", "kind": "text", "value": "ops-only"}]}"#,
    )
    .unwrap();
    std::fs::write(rules.join("assertj.md"), "Use AssertJ\n").unwrap();
    std::fs::write(rules.join("ops-only.md"), "Ops only\n").unwrap();
    let server = serve(&w, "work");

    // your instructions are listed as they are
    let listed = server
        .get(&format!("/api/tickets/instructions?t={}", server.token))
        .json();
    assert_eq!(listed["items"][0]["text"], "Use AssertJ\n");
    assert_eq!(listed["repos"], json!(["ops", "orders"]));

    // Start: orders, not ops; a checkout of its own; the plan session hears the ticket and your rules for that repo
    let started = post(&server, "/api/tickets/start", &json!({"key": "API-5121"}));
    assert_eq!(started["ok"], true, "{started}");
    let id = ("plan-API-5121-orders", "work");
    assert_eq!(kept(&w, "API-5121")["state"], "read");
    let session = w.session(id.0).expect("the plan session");
    let folder = session["folder"].as_str().unwrap().to_string();
    assert!(folder.contains("orders-API-5121"), "{folder}");
    assert!(
        std::path::Path::new(&folder).join("a.txt").is_file(),
        "a checkout of main"
    );
    let first = prompt(&w, "work", 0);
    assert!(
        first.contains("Ticket API-5121: Add the void flag to orders"),
        "{first}"
    );
    assert!(first.contains("Repo: orders"), "{first}");
    assert!(first.contains("Your user's rule: Use AssertJ"), "{first}");
    assert!(!first.contains("Ops only"), "{first}");
    let claude = session["claude"].clone();

    // a second Start is refused
    let again = post(&server, "/api/tickets/start", &json!({"key": "API-5121"}));
    assert_eq!(again["ok"], false);
    assert!(
        again["message"].as_str().unwrap().contains("already"),
        "{again}"
    );

    // the session's words show on its row
    assert_eq!(say(&w, id, &["step", "API-5121", "plan"]).code, 0);
    assert_eq!(stage(&w, "API-5121")["text"], "Planning · working");
    let wrong = say(&w, id, &["step", "API-5121", "build"]);
    assert_eq!(wrong.code, 2, "{}", wrong.out);
    assert_eq!(kept(&w, "API-5121")["state"], "plan", "nothing moved");
    assert_eq!(say(&w, id, &["step", "API-5121", "nonsense"]).code, 2);
    assert_eq!(
        say(&w, id, &["ask", "API-5121", "Which", "flag", "name?"]).code,
        0
    );
    assert_eq!(stage(&w, "API-5121")["asks"], "Which flag name?");
    assert_eq!(
        say(&w, id, &["ask", "API-5121", "again?"]).code,
        2,
        "one question at a time"
    );
    assert_eq!(
        say(
            &w,
            id,
            &["unask", "API-5121", "answered", "in", "the", "chat"]
        )
        .code,
        0
    );
    assert_eq!(stage(&w, "API-5121")["asks"], Value::Null);
    assert_eq!(
        say(&w, id, &["unask", "API-5121", "nothing"]).code,
        2,
        "no question is open"
    );
    let parts = w.s.home().join("q.json");
    std::fs::write(&parts, r#"{"parts": ["Is the flag nullable?"]}"#).unwrap();
    let asked = say(
        &w,
        id,
        &[
            "question",
            "API-5121",
            "--for",
            "ann",
            "--blocks",
            "none",
            "--file",
            parts.to_str().unwrap(),
        ],
    );
    assert_eq!(asked.code, 0, "{}", asked.err);
    assert!(asked.out.contains("question q1 for ann"), "{}", asked.out);
    assert!(
        say(&w, id, &["decided", "API-5121", "q1", "ann", "said", "no"])
            .out
            .contains("kept what you read of q1")
    );
    assert_eq!(say(&w, id, &["decided", "API-5121", "q9", "x"]).code, 2);

    // Build it with an old version is refused; with the right one the same conversation builds
    assert_eq!(say(&w, id, &["step", "API-5121", "planned"]).code, 0);
    let version = stage(&w, "API-5121")["version"].clone();
    let old = post(
        &server,
        "/api/tickets/build",
        &json!({"key": "API-5121", "version": "0"}),
    );
    assert_eq!(old["message"], "This ticket changed: reload");
    let built = post(
        &server,
        "/api/tickets/build",
        &json!({"key": "API-5121", "version": version}),
    );
    assert_eq!(built["ok"], true, "{built}");
    assert_eq!(kept(&w, "API-5121")["state"], "build");
    let sheet = w.sheet();
    let mine: Vec<&Value> = sheet
        .iter()
        .filter(|one| one["key"] == "API-5121")
        .collect();
    assert_eq!(mine.len(), 1, "plan and build are one record");
    assert_eq!(mine[0]["kind"], "build");
    assert_eq!(mine[0]["claude"], claude);
    assert!(wait(|| w.state_of(id.0) == "working"));
    let second = w.launches("work", 2).remove(1);
    let args = second["args"].as_array().unwrap();
    assert_eq!(flag(args, "--resume"), claude.as_str().unwrap());
    assert!(args.last().unwrap().as_str().unwrap().contains("Build it"));

    // Stop ends the session; Resume brings it back with the same id and memory
    let version = stage(&w, "API-5121")["version"].clone();
    let stopped = post(
        &server,
        "/api/tickets/stop",
        &json!({"key": "API-5121", "version": version}),
    );
    assert_eq!(stopped["ok"], true, "{stopped}");
    assert_eq!(kept(&w, "API-5121")["state"], "stopped");
    assert!(wait(|| w.state_of(id.0) == "ended"));
    let version = stage(&w, "API-5121")["version"].clone();
    let resumed = post(
        &server,
        "/api/tickets/resume",
        &json!({"key": "API-5121", "version": version}),
    );
    assert_eq!(resumed["ok"], true, "{resumed}");
    assert_eq!(kept(&w, "API-5121")["state"], "read");
    assert!(wait(|| w.state_of(id.0) == "working"));
    let third = w.launches("work", 3).remove(2);
    assert_eq!(
        flag(third["args"].as_array().unwrap(), "--resume"),
        claude.as_str().unwrap()
    );
    server.stop();
}

#[test]
fn a_reply_that_is_a_question_to_move_to_orders_moves_nothing_and_a_yes_moves_it() {
    let (w, _jira) = setup(&[ticket("API-7", "Fix the thing")]);
    let server = serve(&w, "move");
    let started = post(&server, "/api/tickets/start", &json!({"key": "API-7"}));
    assert_eq!(started["ok"], true, "{started}");
    let id = ("plan-API-7", "move");
    assert_eq!(
        stage(&w, "API-7")["repo"],
        "",
        "no repo named: the session picks"
    );
    assert!(prompt(&w, "move", 0).contains("No repo is picked yet"));

    let version = || stage(&w, "API-7")["version"].clone();
    assert_eq!(
        say(&w, id, &["ask", "API-7", "Move", "to", "orders?"]).code,
        0
    );
    let why = post(
        &server,
        "/api/tickets/answer",
        &json!({"key": "API-7", "text": "why orders?", "version": version()}),
    );
    assert_eq!(why["ok"], true, "{why}");
    assert_eq!(stage(&w, "API-7")["repo"], "", "a question moves nothing");
    assert_eq!(
        stage(&w, "API-7")["asks"],
        Value::Null,
        "it is answered, and the session asks again"
    );
    let log = std::fs::read_to_string(w.log("move")).unwrap_or_default();
    assert!(
        wait(|| std::fs::read_to_string(w.log("move"))
            .is_ok_and(|text| text.contains("Your user asks"))),
        "{log}"
    );

    assert_eq!(
        say(&w, id, &["ask", "API-7", "Move", "to", "orders?"]).code,
        0
    );
    let yes = post(
        &server,
        "/api/tickets/answer",
        &json!({"key": "API-7", "text": "yes", "version": version()}),
    );
    assert_eq!(
        yes["message"], "Moved to orders: its session starts there.",
        "{yes}"
    );
    assert_eq!(stage(&w, "API-7")["repo"], "orders");
    assert!(w.session(id.0).unwrap()["folder"]
        .as_str()
        .unwrap()
        .contains("orders-API-7"));
    w.launches("move", 2); // the session starts again there
    server.stop();
}

#[test]
fn the_session_moves_its_own_work_with_prw_repo_only_to_a_watched_other_repo() {
    let (w, _jira) = setup(&[ticket("API-8", "Fix the thing")]);
    let server = serve(&w, "repo");
    let said = post(&server, "/api/tickets/start", &json!({"key": "API-8"}));
    assert_eq!(said["ok"], true, "{said}");
    w.launches("repo", 1);
    let id = ("plan-API-8", "repo");
    let nowhere = say(&w, id, &["repo", "API-8", "nowhere"]);
    assert_eq!(nowhere.code, 2);
    assert!(
        nowhere.err.contains("not one of your repos"),
        "{}",
        nowhere.err
    );
    let moved = say(&w, id, &["repo", "API-8", "orders"]);
    assert_eq!(moved.code, 0, "{}", moved.err);
    assert_eq!(
        moved.out.trim(),
        "Moved to orders: its session starts there."
    );
    // a helper outlives the session: it closes the host and starts the conversation again in the new folder
    w.launches("repo", 2);
    assert_eq!(stage(&w, "API-8")["repo"], "orders");
    assert!(say(&w, id, &["repo", "API-8", "orders"])
        .err
        .contains("already"));
    server.stop();
}

#[test]
fn the_prs_of_a_ticket_pr_watch_started_get_auto_fix_and_auto_push_but_other_tickets_do_not() {
    let (w, _jira) = setup(&[
        ticket("API-5121", "Add the void flag to orders"),
        ticket("API-9", "Another orders thing"),
    ]);
    let server = serve(&w, "switch");
    let started = post(&server, "/api/tickets/start", &json!({"key": "API-5121"}));
    assert_eq!(started["ok"], true, "{started}");
    github(&w, &[(167, "API-5121", "open"), (168, "API-9", "open")]);
    check(&w, "2026-11-02T09:01:00Z");
    let db = rusqlite::Connection::open(w.s.state().join("pr-watch.db")).unwrap();
    let on = |pr: &str, name: &str| -> Option<i64> {
        db.query_row(
            "SELECT value FROM switches WHERE key = ?1 AND name = ?2",
            [pr, name],
            |row| row.get(0),
        )
        .ok()
    };
    assert_eq!(on("orders#167", "auto_fix"), Some(1));
    assert_eq!(on("orders#167", "auto_push"), Some(1));
    assert_eq!(
        on("orders#168", "auto_fix"),
        None,
        "a ticket you started yourself"
    );
    server.stop();
}
