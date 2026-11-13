//! The New ticket chat, end to end: `prw` run as a program in the sandbox with the fake Jira, the fake claude and the
//! fake gh. The chat's session drafts with `prw ticket-draft`; the draft shows in /api/newticket/draft; the fake Jira
//! sees nothing before your press of Create, and Create sends the body converted for Jira. A subtask under your story is
//! yours, a sibling's label is not copied, the Ticket chat may only edit its own ticket and its subtasks, and a ticket
//! a session asked for is closed by that session alone.
use crate::common;

use common::chatworld::{
    chat, get, jira_with_create, of_kind, open, open_started, serve_at, story, thread,
};
use common::ticketworld::{post, say, stage, world_of, T0};
use common::World;
use serde_json::{json, Value};
use testkit::FakeJira;

const BODY: &str = "# Add the retry flag\n\nOne paragraph.\n\nSecond paragraph.\n\n## Acceptance criteria\n\n1. Given a retry, when it fails, then it stops.\n";

fn setup_new() -> (World, FakeJira) {
    let mine = [
        story("API-8122", "Add the gift flag to orders"),
        story("API-8123", "Another story"),
    ];
    let jira = jira_with_create(&mine);
    let w = world_of(&jira, &[("acme/orders", "orders")]);
    let _remote = common::gitworld::remote(&w.s);
    common::ticketworld::check(&w, T0);
    (w, jira)
}

fn thread_len(server: &common::server::Server, id: &str) -> i64 {
    thread(server, id)
        .last()
        .map_or(0, |one| one["n"].as_i64().unwrap_or(0))
}

fn sent(jira: &FakeJira, at: usize) -> Value {
    serde_json::from_str(&jira.writes()[at].body).expect("a JSON body")
}

#[test]
fn the_draft_is_kept_and_jira_sees_nothing_until_you_press_create_which_sends_the_converted_body() {
    let (w, jira) = setup_new();
    let server = serve_at(&w, "nt", T0);
    let id = open(&server, "New ticket", json!({"about": "retry"}));
    let session = format!("{id}-chat");
    let run = |words: &[&str]| say(&w, (&session, "nt"), words);

    let set = run(&[
        "ticket-draft",
        &id,
        "set",
        "type=Sub-task",
        "project=api",
        "parent=API-8122",
        "summary=Add the retry flag",
        "like=API-8122",
        "labels=orders",
    ]);
    assert_eq!(set.code, 0, "{}", set.err);
    let bad = run(&["ticket-draft", &id, "set", "colour=red"]);
    assert_eq!(bad.code, 2, "a field the draft lacks: {}", bad.out);
    let body = run(&["ticket-draft", &id, "body", BODY]);
    assert_eq!(body.code, 0, "{}", body.err);
    assert_eq!(run(&["ticket-draft", &id, "show"]).code, 0);

    // the draft, as the page reads it: one Changed line per call, with its Undo
    let draft = get(&server, &format!("/api/newticket/draft?chat={id}"));
    assert_eq!(draft["ok"], true, "{draft}");
    assert_eq!(draft["type"], "Sub-task");
    assert_eq!(draft["summary"], "Add the retry flag");
    assert_eq!(draft["criteria"], 1);
    assert_eq!(draft["labels"], json!(["orders"]));
    assert!(draft["body"]
        .as_str()
        .unwrap()
        .contains("Second paragraph."));
    let changed = of_kind(&server, &id, "changed");
    assert_eq!(changed.len(), 2, "{changed:?}");
    assert!(changed[0]["text"]
        .as_str()
        .unwrap()
        .starts_with("Changed: "));
    assert!(changed[0]["fields"]["undo"].is_string());
    assert_eq!(of_kind(&server, &id, "draft").len(), 1);
    assert!(
        jira.writes().is_empty(),
        "drafting sends nothing: {:?}",
        jira.writes()
    );

    // Undo of the body's Changed line puts the draft back as it was; a second press finds nothing to undo
    let undone = post(
        &server,
        "/api/chat/undo",
        &json!({"id": id, "n": changed[1]["n"]}),
    );
    assert_eq!(undone["ok"], true, "{undone}");
    let back = get(&server, &format!("/api/newticket/draft?chat={id}"));
    assert_eq!(back["body"], "");
    assert_eq!(back["summary"], "Add the retry flag");
    let twice = post(
        &server,
        "/api/chat/undo",
        &json!({"id": id, "n": changed[1]["n"]}),
    );
    assert_eq!(twice["ok"], false, "{twice}");
    let again = run(&["ticket-draft", &id, "body", BODY]);
    assert_eq!(again.code, 0, "{}", again.err);
    let draft = get(&server, &format!("/api/newticket/draft?chat={id}"));
    // what you have read is kept, and it only rises
    let last = thread_len(&server, &id);
    assert_eq!(
        post(
            &server,
            "/api/chat/seen",
            &json!({"id": id, "n": last + 50})
        )["seen"],
        last
    );
    assert_eq!(
        post(&server, "/api/chat/seen", &json!({"id": id, "n": 1}))["seen"],
        last
    );

    // a press on a preview that is out of date goes nowhere
    let stale = post(
        &server,
        "/api/newticket/create",
        &json!({"chat": id, "version": 1}),
    );
    assert_eq!(stale["ok"], false, "{stale}");
    assert!(jira.writes().is_empty());

    // your press sends one create: the body converted, the parent, you as the assignee, only the labels it names
    let made = post(
        &server,
        "/api/newticket/create",
        &json!({"chat": id, "version": draft["version"]}),
    );
    assert_eq!(made["ok"], true, "{made}");
    assert_eq!(made["key"], "API-8134");
    assert_eq!(jira.writes().len(), 1, "{:?}", jira.writes());
    assert_eq!(jira.writes()[0].path, "/rest/api/3/issue");
    let fields = sent(&jira, 0)["fields"].clone();
    assert_eq!(fields["project"]["key"], "api");
    assert_eq!(fields["issuetype"]["id"], "10002");
    assert_eq!(fields["summary"], "Add the retry flag");
    assert_eq!(fields["parent"]["key"], "API-8122");
    assert_eq!(
        fields["assignee"]["accountId"], "me-id",
        "under your story it is yours"
    );
    assert_eq!(
        fields["labels"],
        json!(["orders"]),
        "not the sibling's Harbor"
    );
    assert!(!fields.to_string().contains("Harbor"));
    assert_eq!(fields["description"]["type"], "doc");
    let kinds: Vec<String> = fields["description"]["content"]
        .as_array()
        .unwrap()
        .iter()
        .map(|one| one["type"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(
        kinds,
        ["paragraph", "paragraph", "heading", "orderedList"],
        "the title is the summary, the rest is converted"
    );

    // the chat says so and ends; a second press finds the draft gone
    assert_eq!(chat(&server, &id)["chat"]["state"], "ended");
    assert!(of_kind(&server, &id, "status")
        .iter()
        .any(|one| one["text"].as_str().unwrap().contains("API-8134 created")));
    let again = post(&server, "/api/newticket/create", &json!({"chat": id}));
    assert_eq!(again["ok"], false);
    assert_eq!(jira.writes().len(), 1, "never a second create");
    server.stop();
}

#[test]
fn a_field_jira_requires_is_asked_never_guessed() {
    let (w, jira) = setup_new();
    let server = serve_at(&w, "nt", T0);
    let id = open(&server, "New ticket", json!({"about": "a task"}));
    let session = format!("{id}-chat");
    let run = |words: &[&str]| say(&w, (&session, "nt"), words);
    assert_eq!(
        run(&[
            "ticket-draft",
            &id,
            "set",
            "type=Task",
            "project=api",
            "summary=A task"
        ])
        .code,
        0
    );
    let needs = run(&["ticket-draft", &id, "needs"]);
    assert_eq!(needs.code, 0, "{}", needs.err);
    assert!(needs.out.contains("Team"), "{}", needs.out);
    assert!(needs.out.contains("Orders, Ops"), "{}", needs.out);
    let made = post(&server, "/api/newticket/create", &json!({"chat": id}));
    assert_eq!(made["ok"], false, "{made}");
    assert!(made["message"].as_str().unwrap().contains("Team"), "{made}");
    assert!(jira.writes().is_empty());
    server.stop();
}

#[test]
fn the_ticket_chat_edits_only_its_own_ticket_and_its_subtasks_and_jira_changes_on_your_press() {
    let (w, jira) = setup_new();
    let server = serve_at(&w, "nt", T0);
    let id = open_started(&server, "Ticket", json!({"key": "API-8122"}));
    let session = format!("{id}-chat");
    let run = |words: &[&str]| say(&w, (&session, "nt"), words);

    assert_eq!(
        run(&["ticket-draft", &id, "edit", "API-8123"]).code,
        2,
        "another story's key"
    );
    assert_eq!(
        run(&["ticket-draft", &id, "set", "type=Task"]).code,
        2,
        "it never creates"
    );
    assert_eq!(run(&["ticket-draft", &id, "edit", "API-8122"]).code, 0);
    assert_eq!(
        run(&[
            "ticket-draft",
            &id,
            "body",
            "# Add the gift flag\n\nThe new words.\n"
        ])
        .code,
        0
    );
    let draft = get(&server, &format!("/api/newticket/draft?chat={id}"));
    assert_eq!(draft["mode"], "edit");
    assert_eq!(draft["before"]["body"], "The old words.");
    assert!(jira.writes().is_empty(), "{:?}", jira.writes());

    let updated = post(
        &server,
        "/api/newticket/update",
        &json!({"chat": id, "version": draft["version"]}),
    );
    assert_eq!(updated["ok"], true, "{updated}");
    assert_eq!(jira.writes().len(), 1);
    assert_eq!(jira.writes()[0].method, "PUT");
    assert_eq!(jira.writes()[0].path, "/rest/api/3/issue/API-8122");
    assert!(sent(&jira, 0)["fields"]["description"]
        .to_string()
        .contains("The new words."));
    assert_ne!(
        chat(&server, &id)["chat"]["state"],
        "ended",
        "the Ticket chat stays"
    );
    server.stop();
}

fn asked(w: &World, session: &str, what: &str) -> String {
    let said = say(
        w,
        (session, "nt"),
        &[
            "ticket-needed",
            "API-8122",
            "--what",
            what,
            "--why",
            "Out of scope here",
        ],
    );
    assert_eq!(said.code, 0, "{}", said.err);
    said.out
        .split("Its id is ")
        .nth(1)
        .expect("the id")
        .trim_end_matches(['.', '\n'])
        .to_string()
}

#[test]
fn a_story_session_closes_its_own_ask_for_a_ticket_and_another_story_cannot() {
    let (w, jira) = setup_new();
    let server = serve_at(&w, "nt", T0);
    let started = post(&server, "/api/tickets/start", &json!({"key": "API-8122"}));
    assert_eq!(started["ok"], true, "{started}");
    let session = "API-8122-orders-plan";
    let first = asked(&w, session, "Add the audit line");
    let second = asked(&w, session, "Add the export");
    assert_eq!(stage(&w, "API-8122")["needed"], "Add the audit line");
    let listed = get(&server, "/api/newticket/needed");
    assert_eq!(listed["asks"].as_array().unwrap().len(), 2, "{listed}");

    // Open a ticket…: the chat of that ask drafts a subtask of the story, yours
    let opened = post(
        &server,
        "/api/newticket/needed/open",
        &json!({"id": second, "how": "open"}),
    );
    assert_eq!(opened["ok"], true, "{opened}");
    let chat_id = opened["chat"]["id"].as_str().unwrap().to_string();
    let draft = get(&server, &format!("/api/newticket/draft?chat={chat_id}"));
    assert_eq!(draft["type"], "Sub-task");
    assert_eq!(draft["assignee"], "me");
    assert!(draft["lines"].to_string().contains("API-8122"), "{draft}");

    // Not needed
    for id in [&first, &second] {
        let gone = post(&server, "/api/newticket/needed/dismiss", &json!({"id": id}));
        assert_eq!(gone["ok"], true, "{gone}");
    }
    assert_eq!(stage(&w, "API-8122")["needed"], Value::Null);

    // a third ask, taken back by its own story's session: it leaves My tickets at once
    let third = asked(&w, session, "Add the report");
    let refused = say(
        &w,
        (session, "nt"),
        &[
            "ticket-needed-done",
            "API-8123",
            &third,
            "--why",
            "mine now",
        ],
    );
    assert_eq!(refused.code, 2, "another story's ask: {}", refused.out);
    assert_eq!(stage(&w, "API-8122")["needed"], "Add the report");
    let closed = say(
        &w,
        (session, "nt"),
        &[
            "ticket-needed-done",
            &third,
            "--why",
            "I took it into my PR",
        ],
    );
    assert_eq!(closed.code, 0, "{}", closed.err);
    assert_eq!(stage(&w, "API-8122")["needed"], Value::Null);
    let left = get(&server, "/api/newticket/needed");
    assert!(
        !left["asks"].to_string().contains("Add the report"),
        "a withdrawn ask is gone: {left}"
    );
    assert!(
        jira.writes().is_empty(),
        "asking and closing never write Jira"
    );
    server.stop();
}

#[test]
fn a_ticket_chat_that_edits_its_ticket_hears_the_line_of_a_wrong_show_and_a_wrong_body() {
    let (w, _jira) = setup_new();
    let server = serve_at(&w, "nt", T0);
    let id = open_started(&server, "Ticket", json!({"key": "API-8122"}));
    let session = format!("{id}-chat");
    let run = |words: &[&str]| say(&w, (&session, "nt"), words);

    assert_eq!(run(&["ticket-draft", &id, "edit", "API-8122"]).code, 0);
    for (words, line) in [
        (
            &["ticket-draft", &id, "show", "more"][..],
            "usage: prw ticket-draft <chat> set <field>=<value>...",
        ),
        (
            &["ticket-draft", &id, "body", "one", "two"],
            "body takes the markdown in one quoted argument, or one file",
        ),
    ] {
        let wrong = run(words);
        assert_eq!(wrong.code, 2, "{words:?}: {}", wrong.err);
        assert!(wrong.err.contains(line), "{words:?}: {}", wrong.err);
    }
    server.stop();
}

mod newticket_error_words {
    #[test]
    fn the_newticket_errors_keep_their_words() {
        use prw_newticket::Error;
        let said = |error: Error| error.to_string();
        assert_eq!(
            said(Error::from(rusqlite::Error::InvalidQuery)),
            format!("pr-watch.db: {}", rusqlite::Error::InvalidQuery)
        );
        assert_eq!(
            said(Error::from(prw_core::jira::Fail::Failed {
                status: None,
                line: "Jira said no".into()
            })),
            "Jira said no"
        );
        assert_eq!(said(Error::NotANumber("x".into())), "\"x\" is not a number");
        assert_eq!(
            said(Error::NoSprintField),
            "this ticket type's create screen has no Sprint field"
        );
        assert_eq!(
            said(Error::NoTicketType {
                project: "SHOP".into(),
                type_name: "Epic".into(),
                has: "Task, Bug".into()
            }),
            "SHOP has no ticket type Epic; it has: Task, Bug"
        );
        assert_eq!(
            said(Error::NoLinkKind {
                kind: "likes".into(),
                has: "blocks".into()
            }),
            "Jira has no link called \"likes\"; it has: blocks"
        );
        assert_eq!(
            said(Error::NotNameValue("x".into())),
            "\"x\" is not name=value"
        );
        assert_eq!(
            said(Error::LinkTakes),
            "link= takes \"<kind> <KEY>\", for example \"is blocked by SHOP-12\""
        );
        assert_eq!(said(Error::UnlinkTakesKey), "unlink= takes a ticket key");
        assert_eq!(
            said(Error::NotAField {
                name: "x".into(),
                fields: "a, b".into()
            }),
            "x is not a field of the draft; its fields: a, b, link, unlink, customfield_<n>"
        );
        assert_eq!(
            said(Error::TakesKey("parent".into())),
            "parent takes a ticket key such as SHOP-12"
        );
        assert_eq!(
            said(Error::ProjectTakesKey),
            "project takes the project's key such as SHOP"
        );
        assert_eq!(
            String::from(Error::NoSprintField),
            said(Error::NoSprintField)
        );
    }
}
