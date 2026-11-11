//! Your instructions and a session's drafts, end to end: `prw serve` in the sandbox. Settings › Claude Code adds, edits and
//! removes your files, skills and texts and picks the skill of Start in my session, each change a line in the settings
//! log and the list after it in the answer; a session's draft is read from its ticket's folder alone.
use crate::common;

use common::server::Server;
use common::ticketworld::{serve, setup, ticket};
use serde_json::{json, Value};

const LIST: &str = "/api/tickets/instructions";

fn change(server: &Server, what: &str, body: &Value) -> (u16, Value) {
    let reply = server.api("POST", &format!("{LIST}/{what}"), body);
    (reply.code, reply.json())
}

fn skill(home: &std::path::Path, name: &str) {
    let folder = home.join(".claude/skills").join(name);
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("SKILL.md"), "---\nname: x\n---\n").unwrap();
}

#[test]
fn you_add_edit_and_remove_instructions_and_pick_your_session_skill() {
    let (w, _jira) = setup(&[ticket("API-5121", "Add the void flag to orders")]);
    let state = w.s.state();
    skill(&w.s.home(), "my-style");
    skill(&w.s.home(), "prw-pr-implement");
    let rules = w.s.home().join("rules.md");
    std::fs::write(&rules, "Be kind\n").unwrap();
    let server = serve(&w, "instructions");

    // a text: its file is named for its first words, the list comes back with it
    let (code, said) = change(
        &server,
        "add",
        &json!({"kind": "text", "where": "", "value": "Use AssertJ, never Hamcrest\n"}),
    );
    assert_eq!((code, &said["ok"]), (200, &json!(true)), "{said}");
    assert_eq!(said["items"][0]["value"], "use-assertj-never-hamcrest");
    assert_eq!(said["items"][0]["text"], "Use AssertJ, never Hamcrest\n");
    assert_eq!(
        said["skills"],
        json!(["my-style"]),
        "prw-pr-implement is no pick"
    );
    let kept = state.join("instructions/use-assertj-never-hamcrest.md");
    assert_eq!(
        std::fs::read_to_string(&kept).unwrap(),
        "Use AssertJ, never Hamcrest\n"
    );

    // a file and a skill, the file for one repo; the ids go up
    let path = rules.to_string_lossy().to_string();
    let (_, said) = change(
        &server,
        "add",
        &json!({"kind": "file", "where": "orders", "value": path}),
    );
    assert_eq!(said["items"][1]["id"], 2, "{said}");
    let (_, said) = change(
        &server,
        "add",
        &json!({"kind": "skill", "where": "", "value": "my-style"}),
    );
    assert_eq!(said["items"][2]["id"], 3, "{said}");

    // what cannot be kept is refused in Settings' words, and nothing is written
    let refused = [
        (
            json!({"kind": "file", "where": "", "value": "rules.md"}),
            "Write the file's whole path, from / or ~/",
        ),
        (
            json!({"kind": "file", "where": "", "value": "/no/such/file"}),
            "No file at /no/such/file",
        ),
        (
            json!({"kind": "skill", "where": "", "value": "prw-pr-implement"}),
            "No installed skill named prw-pr-implement",
        ),
        (
            json!({"kind": "text", "where": "billing", "value": "x"}),
            "billing is not one of your repos",
        ),
        (
            json!({"kind": "text", "where": "", "value": "  "}),
            "Write the text",
        ),
        (
            json!({"kind": "note", "where": "", "value": "x"}),
            "No kind note: file, skill, text",
        ),
    ];
    for (body, why) in refused {
        let (code, said) = change(&server, "add", &body);
        assert_eq!((code, said["message"].as_str()), (400, Some(why)), "{body}");
    }
    let listed = server.get(&format!("{LIST}?t={}", server.token)).json();
    assert_eq!(listed["items"].as_array().unwrap().len(), 3, "{listed}");

    // an edit changes the repo and the words, never the kind; the text's file is rewritten
    let (_, said) = change(
        &server,
        "edit",
        &json!({"id": 1, "where": "ops", "value": "Use AssertJ only"}),
    );
    assert_eq!(said["ok"], true, "{said}");
    assert_eq!(said["items"][0]["where"], "ops");
    assert_eq!(said["items"][0]["kind"], "text");
    assert_eq!(said["items"][0]["value"], "use-assertj-never-hamcrest");
    assert_eq!(
        std::fs::read_to_string(&kept).unwrap(),
        "Use AssertJ only\n"
    );
    let (code, said) = change(
        &server,
        "edit",
        &json!({"id": 9, "where": "", "value": "x"}),
    );
    assert_eq!(code, 400);
    assert_eq!(
        said["message"],
        "That instruction is gone already: Settings shows the list again"
    );

    // a remove takes the text's file with it
    let (_, said) = change(&server, "remove", &json!({"id": 1}));
    assert_eq!(said["items"].as_array().unwrap().len(), 2, "{said}");
    assert!(!kept.exists(), "the text's file goes with it");
    assert_eq!(said["items"][0]["id"], 2);

    // Start in my session: a skill that is installed, shown in the list
    let (code, said) = change(&server, "mine", &json!({"skill": "no-such"}));
    assert_eq!(code, 400);
    assert_eq!(said["message"], "No installed skill named no-such");
    let (_, said) = change(&server, "mine", &json!({"skill": "my-style"}));
    assert_eq!(
        said["mine"],
        json!({"skill": "my-style", "gone": ""}),
        "{said}"
    );
    std::fs::remove_dir_all(w.s.home().join(".claude/skills/my-style")).unwrap();
    let listed = server.get(&format!("{LIST}?t={}", server.token)).json();
    assert_eq!(
        listed["mine"]["gone"], "your skill is gone: my-style",
        "{listed}"
    );
    let (_, said) = change(&server, "mine", &json!({"skill": ""}));
    assert_eq!(said["mine"]["skill"], "", "{said}");

    // each change is a line in the settings log
    let log = std::fs::read_to_string(state.join("logs/settings.log")).unwrap();
    for line in [
        "config changed: your instructions: text use-assertj-never-hamcrest (Every repo) added",
        "config changed: your instructions: file ",
        "config changed: your instructions: skill my-style (Every repo) added",
        "config changed: your instructions: text use-assertj-never-hamcrest (ops) edited",
        "config changed: your instructions: text use-assertj-never-hamcrest (ops) removed",
        "config changed: Start in my session: my-style",
        "config changed: Start in my session: none",
    ] {
        assert!(log.contains(line), "{line}\n{log}");
    }
    server.stop();
}

#[test]
fn a_draft_is_read_from_its_tickets_folder_alone() {
    let (w, _jira) = setup(&[ticket("API-5121", "Add the void flag to orders")]);
    let folder = w.s.state().join("tickets/API-5121");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("jira-comment-API-5121.md"), "Done in #172\n").unwrap();
    std::fs::write(w.s.state().join("tickets/secret.md"), "not yours\n").unwrap();
    let server = serve(&w, "drafts");
    let read = |query: &str| {
        let reply = server.get(&format!("/api/tickets/draft?{query}&t={}", server.token));
        (reply.code, reply.json())
    };

    let (code, said) = read("key=API-5121&name=jira-comment-API-5121.md");
    assert_eq!(code, 200, "{said}");
    assert_eq!(said["text"], "Done in #172\n");
    assert_eq!(said["name"], "jira-comment-API-5121.md");
    let (code, said) = read("key=API-5121&name=gone.md");
    assert_eq!(
        (code, said["message"].as_str()),
        (404, Some("Draft not found: gone.md"))
    );
    for query in [
        "key=API-5121&name=..%2Fsecret.md",
        "key=..&name=secret.md",
        "key=API-5121&name=a.txt",
    ] {
        let (code, said) = read(query);
        assert_eq!(code, 400, "{query}: {said}");
        assert_eq!(
            said["message"],
            "Name a ticket's key and a draft's file name"
        );
    }
    server.stop();
}
