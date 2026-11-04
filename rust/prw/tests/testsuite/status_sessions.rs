//! The sessions' parts of what the page reads (the switch, part 4): the Sessions sheet as the page draws it (a row for
//! each session, live first, what it can do, the rogue ones and End it), and a card's `live` (the line of the session
//! working on it) and `past` (its review session once it has closed). `prw` runs as a program with the fake claude.
use crate::common;

use common::server::Server;
use common::shape::reads;
use common::{wait, World};
use serde_json::{json, Value};

const CONFIG: &str = r#"{"repos": [{"repo": "acme/orders", "name": "orders", "auto_review": false}], "me": "me", "session_list": true}"#;
const FIX: &str = "fix-API-1-orders-121";
const REVIEW: &str = "review-orders-122";

fn picture(w: &World, number: u32, mine: bool) {
    let one = json!({"key": format!("orders#{number}"), "mine": mine, "head": "h1", "base": "main",
        "title": "Fix the name", "author": if mine { "me" } else { "ann" }});
    let run = w.run(
        &[],
        &json!({"pictures": [one]}).to_string(),
        &["state", "pictures", "--json"],
    );
    assert_eq!(run.code, 0, "{}", run.err);
}

fn get(server: &Server, path: &str) -> Value {
    let said = server.api("GET", path, &json!({}));
    assert_eq!(said.code, 200, "{path}: {}", said.body);
    said.json()
}

fn sheet(server: &Server) -> Value {
    let sheet = get(server, "/api/sessions");
    reads(&sheet, "sessions");
    sheet
}

fn row(sheet: &Value, tmux: &str) -> Option<Value> {
    sheet["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|one| one["tmux"] == tmux)
        .cloned()
}

fn pr(state: &Value, list: &str, number: u64) -> Value {
    let all = if list == "myPrs" {
        state["myPrs"].clone()
    } else {
        state["repos"][0]["prs"].clone()
    };
    all.as_array()
        .unwrap()
        .iter()
        .find(|one| one["number"] == number)
        .cloned()
        .unwrap_or_else(|| panic!("no PR {number} in {state:#}"))
}

fn end(w: &World, id: &str) {
    // a program that ends with no done is started again once, then the session is over
    for round in 0..2 {
        w.s.prw(&["send", id, "quit"]);
        assert!(
            wait(|| w.sessions().iter().all(|one| one["id"] != id)),
            "{round}"
        );
        assert_eq!(w.event("end", id, "end", "").code, 0);
    }
    assert_eq!(w.state_of(id), "ended");
}

#[test]
fn the_sessions_sheet_and_a_cards_session_lines_as_the_page_reads_them() {
    let w = World::new(CONFIG);
    picture(&w, 121, true);
    picture(&w, 122, false);
    let (fix_folder, review_folder) = (w.folder("fix"), w.folder("review"));
    let start = |tag: &str, kind: &str, pr: &str, folder: &std::path::Path, ticket: &[&str]| {
        let mut flags = vec![
            "--repo",
            "orders",
            "--pr",
            pr,
            "--folder",
            folder.to_str().unwrap(),
        ];
        flags.extend_from_slice(ticket);
        w.start(tag, kind, &flags)
    };
    assert_eq!(
        start("fix", "fix", "121", &fix_folder, &["--ticket", "API-1"])["id"],
        FIX
    );
    assert_eq!(
        start("review", "review", "122", &review_folder, &[])["id"],
        REVIEW
    );
    // the fix session says what it does: its words at its stop, its newest tool call
    let said = json!({"last_assistant_message": "Fixing the name"}).to_string();
    assert_eq!(w.event("fix", FIX, "stop", &said).code, 0);
    let tool =
        json!({"tool_name": "Bash", "tool_input": {"description": "Run the tests"}}).to_string();
    assert_eq!(w.event("fix", FIX, "tool", &tool).code, 0);
    let server = Server::start(&w.s, &[]);

    // the sheet: a row for each session, the page's words for what it is and what its buttons do
    let sessions = sheet(&server);
    assert_eq!(
        (sessions["live"].as_u64(), sessions["rogue"].as_u64()),
        (Some(2), Some(0))
    );
    assert_eq!(
        (
            sessions["page"].as_u64(),
            sessions["pages"].as_u64(),
            sessions["total"].as_u64()
        ),
        (Some(1), Some(1), Some(2))
    );
    let (fix, review) = (
        row(&sessions, FIX).expect("the fix row"),
        row(&sessions, REVIEW).expect("the review row"),
    );
    assert_eq!(
        (
            fix["repo"].as_str(),
            fix["pr"].as_u64(),
            fix["job"].as_str()
        ),
        (Some("orders"), Some(121), Some("fix session")),
        "{fix}"
    );
    assert_eq!(
        (
            fix["state"].as_str(),
            fix["rogue"].as_str(),
            fix["own"].as_str()
        ),
        (Some("running"), Some(""), Some("")),
        "{fix}"
    );
    assert_eq!(
        fix["can"],
        json!({"term": true, "end": "", "export": true, "endIt": false}),
        "{fix}"
    );
    assert_eq!(review["job"], "review");
    assert_eq!(
        review["can"]["end"], "review-stop",
        "a running review is stopped from its row: {review}"
    );

    // a card: the line of the fix session working on it, and no past while a session of its PR runs
    let state = get(&server, "/api/status");
    reads(&state, "status");
    let (mine, other) = (pr(&state, "myPrs", 121), pr(&state, "repos", 122));
    let line = &mine["live"][0];
    assert_eq!(
        (line["fix"].as_bool(), line["who"].as_str()),
        (Some(true), Some(FIX)),
        "{mine}"
    );
    assert_eq!(
        (
            line["doing"].as_str(),
            line["now"].as_str(),
            line["busy"].as_bool()
        ),
        (Some("Fixing the name"), Some("Run the tests"), Some(true)),
        "{line}"
    );
    assert!(
        line["text"]
            .as_str()
            .is_some_and(|text| text.contains("Fixing the name")),
        "{line}"
    );
    assert_eq!(
        other["live"][0]["fix"], false,
        "the review's own line: {other}"
    );
    assert_eq!(other["past"], Value::Null, "its session still runs");

    // a review session that closed: its row is ended and cannot be opened or stopped; its card says when it was
    end(&w, REVIEW);
    let closed = row(&sheet(&server), REVIEW).expect("the ended row");
    assert_eq!(closed["state"], "ended");
    assert_eq!(closed["can"]["term"], false, "{closed}");
    assert_eq!(closed["can"]["end"], "");
    let claude = w
        .sheet()
        .into_iter()
        .find(|one| one["id"] == REVIEW)
        .unwrap()["claude"]
        .clone();
    let state = get(&server, "/api/status");
    let other = pr(&state, "repos", 122);
    assert_eq!(other["live"], json!([]));
    assert_eq!(other["past"]["session"], claude, "{other}");
    assert_eq!(other["past"]["open"], false);
    assert!(
        other["past"]["at"].is_string() && other["past"]["startedAt"].is_string(),
        "{other}"
    );

    // a host no record owns is a red row; End it names it by the window's name and ends it; a session of PR Watch is not ended so
    let rogue = w.s.prw(&["host", "rogue1", "--", "claude"]);
    assert_eq!(rogue.code, 0, "{}", rogue.err);
    let sessions = sheet(&server);
    let red = row(&sessions, "rogue1").expect("the rogue row");
    assert!(
        red["rogue"].as_str().is_some_and(|why| !why.is_empty()),
        "{red}"
    );
    assert_eq!(red["can"]["endIt"], true);
    assert_eq!(sessions["rogue"], 1);
    let end_it = |tmux: &str| {
        server
            .api(
                "POST",
                "/api/action",
                &json!({"action": "end-rogue", "tmux": tmux}),
            )
            .code
    };
    assert_eq!(end_it(FIX), 409);
    assert_eq!(end_it("rogue1"), 200);
    assert!(wait(|| row(&sheet(&server), "rogue1").is_none()), "ended");
    server.stop();
}

// ---- a conflict row names the session that solves it, and the base it conflicts with

fn conflicting(w: &World, number: u32, branch: &str, base: &str, conflicts: bool) {
    let one = json!({"key": format!("orders#{number}"), "mine": true, "head": "h1", "base": base, "branch": branch,
        "title": "Fix the name", "author": "me", "conflicts": conflicts, "behind_main": !conflicts});
    let run = w.run(
        &[],
        &json!({"pictures": [one]}).to_string(),
        &["state", "pictures", "--json"],
    );
    assert_eq!(run.code, 0, "{}", run.err);
}

fn session(w: &World, kind: &str, number: &str) -> String {
    let folder = w.folder(kind);
    let flags = [
        "--repo",
        "orders",
        "--pr",
        number,
        "--folder",
        folder.to_str().unwrap(),
        "--ticket",
        "API-4791",
    ];
    w.start(kind, kind, &flags)["id"]
        .as_str()
        .unwrap()
        .to_string()
}

fn conflict_row(card: &Value) -> Value {
    card["ready"]["line"]["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|one| one["kind"] == "conflict")
        .cloned()
        .unwrap_or_else(|| panic!("no conflict row in {card}"))
}

#[test]
fn a_conflict_row_names_its_live_session_and_the_base_it_conflicts_with() {
    let w = World::new(CONFIG);
    conflicting(&w, 172, "feature/API-4791", "main", true);
    let id = session(&w, "conflict", "172");
    assert_eq!(id, "conflict-API-4791-orders-172");
    let tool =
        json!({"tool_name": "Bash", "tool_input": {"description": "running tests"}}).to_string();
    assert_eq!(w.event("conflict", &id, "tool", &tool).code, 0);
    let server = Server::start(&w.s, &[]);

    let card = pr(&get(&server, "/api/status"), "myPrs", 172);
    assert_eq!(card["behindMain"]["branch"], "main", "{card}");
    assert_eq!(card["solve"]["who"], id, "{card}");
    assert!(card["solve"]["at"].is_string(), "{card}");
    let line = &card["live"][0];
    assert_eq!(
        (
            line["fix"].as_bool(),
            line["who"].as_str(),
            line["now"].as_str()
        ),
        (Some(true), Some(id.as_str()), Some("running tests")),
        "{line}"
    );
    let row = conflict_row(&card);
    assert_eq!(row["say"], format!("Conflicts with main · {id}"), "{row}");
    assert_eq!(row["owner"], id);
    assert_eq!(
        card["ready"]["missing"]
            .as_array()
            .unwrap()
            .iter()
            .find(|one| one["kind"] == "conflict")
            .map(|one| one["owner"].clone()),
        Some(json!(id))
    );

    // the session is over: the row keeps its old words and Solve comes back
    end(&w, &id);
    let card = pr(&get(&server, "/api/status"), "myPrs", 172);
    assert_eq!(card["solve"], Value::Null, "{card}");
    let row = conflict_row(&card);
    assert!(
        row["say"].as_str().is_some_and(
            |say| say.starts_with("Conflicts with main · ") && !say.contains("conflict-")
        ),
        "{row}"
    );
    assert_ne!(row["owner"], id);
}

#[test]
fn a_fix_session_alone_does_not_solve_a_conflict() {
    let w = World::new(CONFIG);
    conflicting(&w, 173, "feature/API-4791", "main", true);
    session(&w, "fix", "173");
    let server = Server::start(&w.s, &[]);
    let card = pr(&get(&server, "/api/status"), "myPrs", 173);
    assert_eq!(card["solve"], Value::Null, "{card}");
    assert_eq!(card["live"][0]["fix"], true);
    assert!(!conflict_row(&card)["say"]
        .as_str()
        .unwrap()
        .contains("fix-"));
}

#[test]
fn a_conflict_says_the_base_it_is_built_on() {
    let w = World::new(CONFIG);
    conflicting(&w, 174, "feature/y", "feature/x", true);
    let server = Server::start(&w.s, &[]);
    let card = pr(&get(&server, "/api/status"), "myPrs", 174);
    assert_eq!(card["behindMain"]["branch"], "feature/x", "{card}");
    assert!(
        conflict_row(&card)["say"]
            .as_str()
            .unwrap()
            .starts_with("Conflicts with feature/x · "),
        "{card}"
    );
    conflicting(&w, 175, "feature/y", "main", false);
    let card = pr(&get(&server, "/api/status"), "myPrs", 175);
    assert_eq!(card["behindMain"]["branch"], "main", "{card}");
}
