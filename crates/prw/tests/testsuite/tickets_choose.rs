//! A ticket's card, end to end: the question dialog Claude Code opens in the session's window (read from its transcript)
//! is answered by a click on a choice, which presses the keys a person would; and a question that names a draft lists
//! the draft on the card, cut to its file name.
use crate::common;

use common::ticketworld::{post, row, say, serve, setup, ticket};
use serde_json::{json, Value};

const KEY: &str = "API-5121";
const ID: &str = "API-5121-orders-plan";

fn asking(id: &str, multi: bool) -> String {
    json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "id": id, "name": "AskUserQuestion",
        "input": {"questions": [{"question": "Which branch should the PR target?", "header": "Base",
            "multiSelect": multi, "options": [{"label": "main"}, {"label": "release/2.4"}]}]}}]}})
    .to_string()
}

fn answered(id: &str) -> String {
    json!({"type": "user", "message": {"content": [{"type": "tool_result", "tool_use_id": id, "content": "main"}]}})
        .to_string()
}

fn choice(id: &str, question: u32, choice: Value) -> Value {
    json!({"key": KEY, "id": id, "question": question, "choice": choice})
}

#[test]
fn a_click_on_a_choice_of_the_dialog_presses_its_keys_in_the_window() {
    let (w, _jira) = setup(&[ticket(KEY, "Add the void flag to orders")]);
    let server = serve(&w, "choose");
    let started = post(&server, "/api/tickets/start", &json!({"key": KEY}));
    assert_eq!(started["ok"], true, "{started}");
    let claude = w.session(ID).unwrap()["claude"]
        .as_str()
        .unwrap()
        .to_string();
    let folder = w.s.home().join(".claude/projects/acme");
    std::fs::create_dir_all(&folder).unwrap();
    let log = folder.join(format!("{claude}.jsonl"));
    let typed = || std::fs::read_to_string(w.log("choose")).unwrap_or_default();

    // no dialog open: the card has none, and a click is refused
    assert_eq!(row(&w, KEY)["card"]["dialog"], json!(null));
    let none = post(
        &server,
        "/api/tickets/choose",
        &choice("toolu_1", 0, json!(1)),
    );
    assert_eq!(none["ok"], false, "{none}");

    // the dialog opens: the card holds its question and choices
    std::fs::write(&log, asking("toolu_1", false) + "\n").unwrap();
    let dialog = row(&w, KEY)["card"]["dialog"].clone();
    assert_eq!(dialog["id"], "toolu_1", "{dialog}");
    assert_eq!(dialog["text"], "Which branch should the PR target?");
    assert_eq!(dialog["choices"], json!(["main", "release/2.4"]));
    assert_eq!((&dialog["n"], &dialog["of"]), (&json!(0), &json!(1)));
    assert_eq!(dialog["multi"], false);

    // refused, and nothing is pressed: another dialog, a choice that is not there, a choice that is no number
    for body in [
        choice("toolu_9", 0, json!(1)),
        choice("toolu_1", 3, json!(1)),
        choice("toolu_1", 0, json!(2)),
        choice("toolu_1", 0, json!("1")),
    ] {
        let refused = post(&server, "/api/tickets/choose", &body);
        assert_eq!(refused["ok"], false, "{body}: {refused}");
    }
    assert!(typed().is_empty(), "{:?}", typed());

    // the second choice: Down, then Enter
    let sent = post(
        &server,
        "/api/tickets/choose",
        &choice("toolu_1", 0, json!(1)),
    );
    assert_eq!(sent["ok"], true, "{sent}");
    assert!(
        common::wait(|| typed().contains("\u{1b}[B")),
        "{:?}",
        typed()
    );
    // answered in the window at once: the same click again is refused until the dialog is answered there
    assert_eq!(row(&w, KEY)["card"]["dialog"], json!(null));
    let again = post(
        &server,
        "/api/tickets/choose",
        &choice("toolu_1", 0, json!(0)),
    );
    assert_eq!(again["ok"], false, "{again}");

    // a dialog of several choices is answered in its window
    let lines = [
        asking("toolu_1", false),
        answered("toolu_1"),
        asking("toolu_2", true),
    ];
    std::fs::write(&log, lines.join("\n") + "\n").unwrap();
    assert_eq!(row(&w, KEY)["card"]["dialog"]["multi"], true);
    let several = post(
        &server,
        "/api/tickets/choose",
        &choice("toolu_2", 0, json!(0)),
    );
    assert_eq!(several["ok"], false, "{several}");
    assert!(several["message"].as_str().unwrap().contains("window"));
    server.stop();
}

#[test]
fn a_question_that_names_a_draft_lists_it_by_its_file_name() {
    let (w, _jira) = setup(&[ticket(KEY, "Add the void flag to orders")]);
    let server = serve(&w, "drafts");
    let started = post(&server, "/api/tickets/start", &json!({"key": KEY}));
    assert_eq!(started["ok"], true, "{started}");
    let folder = w.s.state().join("tickets").join(KEY);
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("notes.md"), "my notes\n").unwrap();
    let path = folder.join("jira-comment-API-5121.md");
    let text = format!(
        "I wrote {} for the other team and read notes.md and README.md: post it?",
        path.display()
    );
    let asked = say(&w, (ID, "drafts"), &["ask", KEY, &text]);
    assert_eq!(asked.code, 0, "{}", asked.err);

    let question = row(&w, KEY)["card"]["questions"][0].clone();
    assert_eq!(question["key"], KEY, "{question}");
    assert_eq!(question["answer"], json!(null));
    assert_eq!(
        question["text"],
        "I wrote jira-comment-API-5121.md for the other team and read notes.md and README.md: post it?"
    );
    // the comment's draft and the ticket's own notes; a README of a repo is none
    assert_eq!(
        question["drafts"],
        json!([{"key": KEY, "name": "jira-comment-API-5121.md"}, {"key": KEY, "name": "notes.md"}])
    );

    // a question with no draft has no list
    let plain = say(&w, (ID, "drafts"), &["unask", KEY, "answered elsewhere"]);
    assert_eq!(plain.code, 0, "{}", plain.err);
    let asked = say(&w, (ID, "drafts"), &["ask", KEY, "Use the main branch?"]);
    assert_eq!(asked.code, 0, "{}", asked.err);
    let question = row(&w, KEY)["card"]["questions"][0].clone();
    assert_eq!(question["drafts"], json!(null), "{question}");
    server.stop();
}

#[test]
fn a_round_that_names_a_draft_lists_it_under_its_question() {
    let (w, _jira) = setup(&[ticket(KEY, "Add the void flag to orders")]);
    let server = serve(&w, "rounddrafts");
    let started = post(&server, "/api/tickets/start", &json!({"key": KEY}));
    assert_eq!(started["ok"], true, "{started}");
    let draft = json!({"key": KEY, "name": "jira-comment-ABC-9.md"});

    // one question with a recommended answer is a round: the draft by its name, never its path
    let folder = w.s.state().join("tickets").join(KEY);
    let text = format!("Post {}?", folder.join("jira-comment-ABC-9.md").display());
    let asked = say(
        &w,
        (ID, "rounddrafts"),
        &["ask", KEY, &text, "--recommended", "Yes"],
    );
    assert_eq!(asked.code, 0, "{}", asked.err);
    let question = row(&w, KEY)["card"]["questions"][0].clone();
    assert_eq!(
        question["text"], "Post jira-comment-ABC-9.md?",
        "{question}"
    );
    assert_eq!(question["drafts"], json!([draft]), "{question}");
    assert_eq!(question["round"][0]["text"], "Post jira-comment-ABC-9.md?");
    assert_eq!(question["round"][0]["drafts"], json!([draft]));

    // a round of two questions lists each draft once, under the first question that names it
    let gone = say(&w, (ID, "rounddrafts"), &["unask", KEY, "asked again"]);
    assert_eq!(gone.code, 0, "{}", gone.err);
    let asked = say(
        &w,
        (ID, "rounddrafts"),
        &[
            "ask",
            KEY,
            "Post jira-comment-ABC-9.md?",
            "--recommended",
            "Yes",
            "Is jira-comment-ABC-9.md short enough, and jira-comment-ABC-10.md?",
        ],
    );
    assert_eq!(asked.code, 0, "{}", asked.err);
    let question = row(&w, KEY)["card"]["questions"][0].clone();
    let other = json!({"key": KEY, "name": "jira-comment-ABC-10.md"});
    assert_eq!(question["drafts"], json!([draft, other]), "{question}");
    assert_eq!(question["round"][0]["drafts"], json!([draft]));
    assert_eq!(question["round"][1]["drafts"], json!([other]));
    server.stop();
}
