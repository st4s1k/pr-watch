use super::*;
use crate::engine::QUESTIONS;
use prw_store::keep::Keep;
use prw_store::store;
use prw_store::testhelp::TestDb;
use serde_json::json;
use std::path::{Path, PathBuf};

#[allow(clippy::disallowed_methods)]
fn state(name: &str, items: &Value, texts: &[&str]) -> (PathBuf, StateDir) {
    let path = std::env::temp_dir().join(format!("prw-forreview-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    let folder = path.join("instructions");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(
        folder.join("list.json"),
        json!({ "items": items }).to_string(),
    )
    .unwrap();
    for text in texts {
        std::fs::write(folder.join(format!("{text}.md")), format!("{text}\n")).unwrap();
    }
    let state_dir = StateDir::new(&path);
    (path, state_dir)
}

fn made_in_orders() -> Db {
    let conn = store::open(Path::new(":memory:")).unwrap();
    Keep::on(&conn)
        .note_put(
            "ticket-work",
            "ORD-5",
            &json!({"repo": "orders"}).to_string(),
        )
        .unwrap();
    conn
}

fn rules_told(name: &str, items: &Value, texts: &[&str]) -> Vec<String> {
    let (path, state_dir) = state(name, items, texts);
    let told = told_from(&state_dir);
    std::fs::remove_dir_all(&path).unwrap();
    told
}

fn told_from(state_dir: &StateDir) -> Vec<String> {
    let lines = ForReview { ticket: "ORD-5" }.start_lines(
        state_dir,
        &made_in_orders(),
        "orders",
        Cli::Claude,
    );
    lines
        .iter()
        .skip(1)
        .map(|line| line.trim().to_string())
        .collect()
}

#[test]
fn a_review_is_told_the_build_rules_that_reach_its_repo_and_no_other_steps() {
    let items = json!([
        {"id": 1, "where": "", "kind": "text", "value": "build-append", "step": "build", "mode": "append"},
        {"id": 2, "where": "", "kind": "text", "value": "build-main", "step": "build", "mode": "main"},
        {"id": 3, "where": "", "kind": "text", "value": "review-append", "step": "review", "mode": "append"},
        {"id": 4, "where": "", "kind": "text", "value": "conflict-main", "step": "conflict", "mode": "main"},
        {"id": 5, "where": "", "kind": "text", "value": "story-reach", "step": "build", "mode": "append", "reach": "story"},
        {"id": 6, "where": "web", "kind": "text", "value": "web-only", "step": "build", "mode": "append"},
    ]);
    let told = rules_told(
        "steps",
        &items,
        &[
            "build-append",
            "build-main",
            "review-append",
            "conflict-main",
            "story-reach",
            "web-only",
        ],
    );
    assert_eq!(told, ["build-append", "build-main"]);
}

#[test]
fn a_row_with_no_step_is_a_build_rule() {
    let items = json!([
        {"id": 1, "where": "", "kind": "text", "value": "from-before-steps"},
        {"id": 2, "where": "orders", "kind": "text", "value": "fix-only", "step": "fix", "mode": "append"},
    ]);
    let told = rules_told("unstepped", &items, &["from-before-steps", "fix-only"]);
    assert_eq!(told, ["from-before-steps"]);
}

const AGAINST: &str = "The story moved to two ports";

fn asked_with(conn: &mut Db) -> Result<Vec<String>, Failure> {
    let ticket: TicketKey = "ORD-5".parse().unwrap();
    let said = prw_store::story::Decision {
        text: "One port per host",
        link: "https://docs.example.test/d1",
        question: None,
        settles: None,
    };
    let story = Story::of(conn, &ticket);
    if story.standing(conn).is_empty() {
        story.decide(conn, &said, 100).unwrap();
    }
    let decision = Story::of(conn, &ticket).standing(conn)[0]["id"].clone();
    ForReview { ticket: "ORD-5" }.ask_architect(
        conn,
        "orders#7",
        &[json!({"id": decision, "verdict": "against", "says": AGAINST})],
        200,
    )
}

fn questions_kept(conn: &Db) -> Option<String> {
    Keep::on(conn).note_get(QUESTIONS, "ORD-5").unwrap()
}

#[test]
fn an_architect_question_joins_the_list_and_is_asked_once() {
    let mut conn = made_in_orders();
    Keep::on(&conn)
        .note_put(QUESTIONS, "ORD-5", r#"[{"id": "q3", "decided": null}]"#)
        .unwrap();
    assert_eq!(asked_with(&mut conn).unwrap(), ["q4"]);
    assert_eq!(asked_with(&mut conn).unwrap(), Vec::<String>::new());
    let all: Vec<Value> = serde_json::from_str(&questions_kept(&conn).unwrap()).unwrap();
    assert_eq!(all.len(), 2);
}

#[test]
fn an_architect_question_beside_an_unreadable_list_is_refused_and_the_list_stays() {
    let path = prw_types::fresh_dir("prw-forreview-unread");
    let db = path.join("pr-watch.db");
    let mut conn = store::open(&db).unwrap();
    let two = r#"[{"id":"q1"},{"id":"q2"}]"#;
    Keep::on(&conn).note_put(QUESTIONS, "ORD-5", two).unwrap();

    TestDb::hide_note(&conn, QUESTIONS, "ORD-5").unwrap();
    let refused = asked_with(&mut conn);
    TestDb::show_note(&conn, QUESTIONS, "ORD-5").unwrap();

    assert!(refused.is_err(), "{refused:?}");
    assert_eq!(questions_kept(&conn).as_deref(), Some(two));
    drop(conn);
    std::fs::remove_dir_all(path).unwrap();
}

#[test]
fn a_review_is_told_that_the_instructions_list_cannot_be_read() {
    let (path, state_dir) = state("cut", &json!([]), &[]);
    let list = path.join("instructions").join("list.json");
    std::fs::write(&list, r#"{"items": [{"id": 1, "#).unwrap();
    let told = told_from(&state_dir);
    std::fs::remove_dir_all(&path).unwrap();
    let start = format!(
        "your instructions list cannot be read: {}: ",
        list.display()
    );
    assert_eq!(told.len(), 1, "{told:?}");
    assert!(told[0].starts_with(&start), "{told:?}");
}
