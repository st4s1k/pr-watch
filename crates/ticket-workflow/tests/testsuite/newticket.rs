use crate::common;
use crate::common::session_id;
use prw_core::session::Kind;

use common::chatworld::{
    chat, get, jira_with_create, of_kind, open_started, serve_at, story, thread,
};
use common::jiraworld::{issue, page, SEARCH};
use common::ticketworld::{say, stage, world_of, T0};
use common::World;
use serde_json::{json, Value};
use testkit::FakeJira;

const BODY: &str = "# Add the retry flag\n\nOne paragraph.\n\nSecond paragraph.\n\n## Acceptance criteria\n\n1. Given a retry, when it fails, then it stops.\n";

pub(crate) fn setup_new() -> (World, FakeJira) {
    let mine = [
        story("PRJ-2121", "Add the gift flag to orders"),
        story("PRJ-2122", "Another story"),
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
    let id = open_started(&server, "Chat", &json!({"about": "retry"}));
    let session = session_id(Kind::Chat, &id, "", "");
    let run = |words: &[&str]| say(&w, (session, "nt"), words);

    let set = run(&[
        "ticket-draft",
        &id,
        "set",
        "type=Sub-task",
        "project=PRJ",
        "parent=PRJ-2121",
        "summary=Add the retry flag",
        "like=PRJ-2121",
        "labels=orders",
    ]);
    assert_eq!(set.code, 0, "{}", set.err);
    let bad = run(&["ticket-draft", &id, "set", "colour=red"]);
    assert_eq!(bad.code, 2, "a field the draft lacks: {}", bad.out);
    let body = run(&["ticket-draft", &id, "body", BODY]);
    assert_eq!(body.code, 0, "{}", body.err);
    assert_eq!(run(&["ticket-draft", &id, "show"]).code, 0);

    let draft = get(&server, &format!("/api/newticket/draft?chat={id}"));
    assert_eq!(draft["ok"], true, "{draft}");
    assert_eq!(draft["type"], "Sub-task");
    assert_eq!(draft["summary"], "Add the retry flag");
    assert_eq!(draft["criteria"], 1);
    assert!(
        draft["diff"].is_null(),
        "a new ticket shows its body whole: {draft}"
    );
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

    let undone = server
        .chat_press(&prw_answers::chat::ChatPress::Undo {
            id: id.clone(),
            n: changed[1]["n"].as_i64().unwrap(),
        })
        .json();
    assert_eq!(undone["ok"], true, "{undone}");
    let back = get(&server, &format!("/api/newticket/draft?chat={id}"));
    assert_eq!(back["body"], "");
    assert_eq!(back["summary"], "Add the retry flag");
    let twice = server
        .chat_press(&prw_answers::chat::ChatPress::Undo {
            id: id.clone(),
            n: changed[1]["n"].as_i64().unwrap(),
        })
        .json();
    assert_eq!(twice["ok"], false, "{twice}");
    let again = run(&["ticket-draft", &id, "body", BODY]);
    assert_eq!(again.code, 0, "{}", again.err);
    let draft = get(&server, &format!("/api/newticket/draft?chat={id}"));
    let last = thread_len(&server, &id);
    assert_eq!(
        server
            .chat_press(&prw_answers::chat::ChatPress::Seen {
                id: id.clone(),
                n: last + 50,
            })
            .json()["seen"],
        last
    );
    assert_eq!(
        server
            .chat_press(&prw_answers::chat::ChatPress::Seen {
                id: id.clone(),
                n: 1,
            })
            .json()["seen"],
        last
    );

    let stale = server
        .draft_press(
            &id,
            Some(1),
            &prw_answers::newticket::DraftPress::Create { anyway: false },
        )
        .json();
    assert_eq!(stale["ok"], false, "{stale}");
    assert!(jira.writes().is_empty());

    let made = server
        .draft_press(
            &id,
            draft["version"].as_i64(),
            &prw_answers::newticket::DraftPress::Create { anyway: false },
        )
        .json();
    assert_eq!(made["ok"], true, "{made}");
    assert_eq!(made["key"], "PRJ-2300");
    assert_eq!(jira.writes().len(), 1, "{:?}", jira.writes());
    assert_eq!(jira.writes()[0].path, "/rest/api/3/issue");
    let fields = sent(&jira, 0)["fields"].clone();
    assert_eq!(fields["project"]["key"], "PRJ");
    assert_eq!(fields["issuetype"]["id"], "10002");
    assert_eq!(fields["summary"], "Add the retry flag");
    assert_eq!(fields["parent"]["key"], "PRJ-2121");
    assert_eq!(
        fields["assignee"]["accountId"], "me-id",
        "under your story it is yours"
    );
    assert_eq!(
        fields["labels"],
        json!(["orders"]),
        "not the sibling's team-alpha"
    );
    assert!(!fields.to_string().contains("team-alpha"));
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

    assert_eq!(chat(&server, &id)["chat"]["state"], "started");
    assert!(of_kind(&server, &id, "status")
        .iter()
        .any(|one| one["text"].as_str().unwrap().contains("PRJ-2300 created")));
    let again = server
        .draft_press(
            &id,
            None,
            &prw_answers::newticket::DraftPress::Create { anyway: false },
        )
        .json();
    assert_eq!(again["ok"], false);
    assert_eq!(jira.writes().len(), 1, "never a second create");
    server.stop();
}

fn asked(w: &World, session: &str, what: &str) -> String {
    let said = say(
        w,
        (session, "nt"),
        &[
            "ticket-needed",
            "PRJ-2121",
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
fn a_chat_begun_by_a_ticket_that_is_needed_hears_the_ask_at_every_start() {
    let (w, _jira) = setup_new();
    let server = serve_at(&w, "nt", T0);
    let started = server
        .ticket_press(
            prw_action::action::TicketWord::Start,
            &json!({"key": "PRJ-2121"}),
        )
        .json();
    assert_eq!(started["ok"], true, "{started}");
    let plan = session_id(Kind::Plan, "PRJ-2121", "orders", "");
    let ask = asked(&w, plan, "Add the audit line");
    let opened = server
        .needed_open(&ask, prw_answers::newticket::NeededHow::Open)
        .json();
    assert_eq!(opened["ok"], true, "{opened}");
    let chat_id = opened["chat"]["id"].as_str().unwrap().to_string();
    let first = common::ticketworld::prompt(&w, "nt", 1);
    assert!(first.contains("What: Add the audit line"), "{first}");
    assert!(
        first.contains("started on a ticket that a session says is needed"),
        "{first}"
    );

    let stopped = server
        .chat_press(&prw_answers::chat::ChatPress::Stop {
            id: chat_id.clone(),
        })
        .json();
    assert_eq!(stopped["ok"], true, "{stopped}");
    let sent = server
        .chat_press(&prw_answers::chat::ChatPress::Send {
            id: chat_id,
            send: prw_answers::chat::ChatSend {
                text: "go on".into(),
                ..Default::default()
            },
        })
        .json();
    assert_eq!(sent["ok"], true, "{sent}");
    let again = common::ticketworld::prompt(&w, "nt", 2);
    assert!(again.contains("What: Add the audit line"), "{again}");
    assert!(again.contains("Why: Out of scope here"), "{again}");
    server.stop();
}

#[test]
fn a_story_session_closes_its_own_ask_for_a_ticket_and_another_story_cannot() {
    let (w, jira) = setup_new();
    let server = serve_at(&w, "nt", T0);
    let started = server
        .ticket_press(
            prw_action::action::TicketWord::Start,
            &json!({"key": "PRJ-2121"}),
        )
        .json();
    assert_eq!(started["ok"], true, "{started}");
    let session = session_id(Kind::Plan, "PRJ-2121", "orders", "");
    let first = asked(&w, session, "Add the audit line");
    let second = asked(&w, session, "Add the export");
    assert_eq!(stage(&w, "PRJ-2121")["needed"], "Add the audit line");
    let listed = get(&server, "/api/newticket/needed");
    assert_eq!(listed["asks"].as_array().unwrap().len(), 2, "{listed}");

    let opened = server
        .needed_open(&second, prw_answers::newticket::NeededHow::Open)
        .json();
    assert_eq!(opened["ok"], true, "{opened}");
    let chat_id = opened["chat"]["id"].as_str().unwrap().to_string();
    let draft = get(&server, &format!("/api/newticket/draft?chat={chat_id}"));
    assert_eq!(draft["type"], "Sub-task");
    assert_eq!(draft["assignee"], "me");
    assert!(draft["lines"].to_string().contains("PRJ-2121"), "{draft}");

    for id in [&first, &second] {
        let gone = server.needed_dismiss(id).json();
        assert_eq!(gone["ok"], true, "{gone}");
    }
    assert_eq!(stage(&w, "PRJ-2121")["needed"], Value::Null);

    let third = asked(&w, session, "Add the report");
    let refused = say(
        &w,
        (session, "nt"),
        &[
            "ticket-needed-done",
            "PRJ-2122",
            &third,
            "--why",
            "mine now",
        ],
    );
    assert_eq!(refused.code, 2, "another story's ask: {}", refused.out);
    assert_eq!(stage(&w, "PRJ-2121")["needed"], "Add the report");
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
    assert_eq!(stage(&w, "PRJ-2121")["needed"], Value::Null);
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
    let id = open_started(&server, "Chat", &json!({"key": "PRJ-2121"}));
    let session = session_id(Kind::Chat, "PRJ-2121", "", "");
    let run = |words: &[&str]| say(&w, (session, "nt"), words);

    assert_eq!(run(&["ticket-draft", &id, "edit", "PRJ-2121"]).code, 0);
    for (words, line) in [
        (
            &["ticket-draft", &id, "show", "more"][..],
            "usage: ticket-workflow ticket-draft <chat> set <field>=<value>...",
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

#[test]
fn a_show_after_your_message_adds_a_row_with_a_button() {
    let (w, _jira) = setup_new();
    let server = serve_at(&w, "nt", T0);
    let id = open_started(&server, "Chat", &json!({"about": "a task"}));
    let session = session_id(Kind::Chat, &id, "", "");
    let run = |words: &[&str]| say(&w, (session, "nt"), words);
    assert_eq!(
        run(&["ticket-draft", &id, "set", "project=PRJ", "summary=A task"]).code,
        0
    );
    assert_eq!(run(&["ticket-draft", &id, "show"]).code, 0);
    let sent = server
        .chat_press(&prw_answers::chat::ChatPress::Send {
            id: id.clone(),
            send: prw_answers::chat::ChatSend {
                text: "looks good".into(),
                ..Default::default()
            },
        })
        .json();
    assert_eq!(sent["ok"], true, "{sent}");
    assert_eq!(run(&["ticket-draft", &id, "show"]).code, 0);
    assert_eq!(of_kind(&server, &id, "draft").len(), 2);
    assert_eq!(run(&["ticket-draft", &id, "show"]).code, 0);
    assert_eq!(of_kind(&server, &id, "draft").len(), 2);
    server.stop();
}

const PEOPLE: [(&str, &str); 3] = [
    (
        "GET /rest/api/3/user/search?query=Dora",
        r#"[{"accountId":"d-1","displayName":"Dora Kay","active":true}]"#,
    ),
    (
        "GET /rest/api/3/user/search?query=Ann",
        r#"[{"accountId":"a-1","displayName":"Ann Lee","active":true},{"accountId":"a-2","displayName":"Ann Lee","active":true}]"#,
    ),
    (
        "GET /rest/api/3/user/search?query=Zed",
        r#"[{"accountId":"z-1","displayName":"Zed Bo","active":true}]"#,
    ),
];

fn setup_people(first: &[(&str, &str)]) -> (World, FakeJira) {
    let mine = [story("PRJ-2121", "Add the gift flag to orders")];
    let all: Vec<(&str, &str)> = first.iter().chain(PEOPLE.iter()).copied().collect();
    let jira = common::chatworld::jira_with_create_and(&mine, &all);
    let w = world_of(&jira, &[("acme/orders", "orders")]);
    let _remote = common::gitworld::remote(&w.s);
    common::ticketworld::check(&w, T0);
    (w, jira)
}

fn typed_lines(w: &World, needle: &str) -> usize {
    std::fs::read_to_string(w.log("nt"))
        .unwrap_or_default()
        .lines()
        .filter(|line| line.contains(needle))
        .count()
}

#[test]
fn a_new_key_reaches_the_storys_running_session_once_when_the_asker_ended() {
    let (w, _jira) = setup_new();
    let server = serve_at(&w, "nt", T0);
    let started = server
        .ticket_press(
            prw_action::action::TicketWord::Start,
            &json!({"key": "PRJ-2121"}),
        )
        .json();
    assert_eq!(started["ok"], true, "{started}");
    let plan = session_id(Kind::Plan, "PRJ-2121", "orders", "");
    let ask = asked(&w, plan, "Add the audit line");
    w.crash_once("nt", plan, 120);

    let opened = server
        .needed_open(&ask, prw_answers::newticket::NeededHow::Open)
        .json();
    assert_eq!(opened["ok"], true, "{opened}");
    let chat_id = opened["chat"]["id"].as_str().unwrap().to_string();
    let drafted = say(
        &w,
        (session_id(Kind::Chat, &chat_id, "", ""), "nt"),
        &[
            "ticket-draft",
            &chat_id,
            "set",
            "summary=Add the audit line",
        ],
    );
    assert_eq!(drafted.code, 0, "{}", drafted.err);
    let made = server
        .draft_press(
            &chat_id,
            None,
            &prw_answers::newticket::DraftPress::Create { anyway: false },
        )
        .json();
    assert_eq!(made["ok"], true, "{made}");
    let needle = "is created for your ask";
    assert!(
        common::wait(|| typed_lines(&w, needle) >= 1),
        "the story's running session hears it"
    );
    assert_eq!(
        typed_lines(&w, needle),
        1,
        "the story's running session hears it"
    );

    common::ticketworld::check(&w, T0);
    assert_eq!(typed_lines(&w, needle), 1, "a check does not tell it again");
    common::ticketworld::check(&w, T0);
    assert_eq!(typed_lines(&w, needle), 1, "nor the next");
    server.stop();
}

#[test]
fn a_new_key_told_to_no_session_is_sent_once_when_one_runs_again() {
    let (w, _jira) = setup_new();
    let server = serve_at(&w, "nt", T0);
    let started = server
        .ticket_press(
            prw_action::action::TicketWord::Start,
            &json!({"key": "PRJ-2121"}),
        )
        .json();
    assert_eq!(started["ok"], true, "{started}");
    let plan = session_id(Kind::Plan, "PRJ-2121", "orders", "");
    let ask = asked(&w, plan, "Add the audit line");
    let stopped = server
        .ticket_press(
            prw_action::action::TicketWord::Stop,
            &json!({"key": "PRJ-2121"}),
        )
        .json();
    assert_eq!(stopped["ok"], true, "{stopped}");
    let opened = server
        .needed_open(&ask, prw_answers::newticket::NeededHow::Open)
        .json();
    let chat_id = opened["chat"]["id"].as_str().unwrap().to_string();
    let drafted = say(
        &w,
        (session_id(Kind::Chat, &chat_id, "", ""), "nt"),
        &[
            "ticket-draft",
            &chat_id,
            "set",
            "summary=Add the audit line",
        ],
    );
    assert_eq!(drafted.code, 0, "{}", drafted.err);
    let made = server
        .draft_press(
            &chat_id,
            None,
            &prw_answers::newticket::DraftPress::Create { anyway: false },
        )
        .json();
    assert_eq!(made["ok"], true, "{made}");
    let needle = "is created for your ask";
    assert_eq!(typed_lines(&w, needle), 0, "no session runs to hear it");

    let again = server
        .ticket_press(
            prw_action::action::TicketWord::Start,
            &json!({"key": "PRJ-2121"}),
        )
        .json();
    assert_eq!(again["ok"], true, "{again}");
    common::ticketworld::check(&w, T0);
    assert!(
        common::wait(|| typed_lines(&w, needle) >= 1),
        "the next check tells it"
    );
    assert_eq!(typed_lines(&w, needle), 1, "the next check tells it");
    common::ticketworld::check(&w, T0);
    assert_eq!(typed_lines(&w, needle), 1, "and only once");
    server.stop();
}

pub(crate) fn started_chat(w: &World, server: &common::server::Server) -> (String, &'static str) {
    let id = open_started(server, "Chat", &json!({"about": "retry"}));
    let session = session_id(Kind::Chat, &id, "", "");
    assert!(
        common::wait(|| w.session(session).is_some()),
        "chat session exists"
    );
    (id, session)
}

pub(crate) fn titled_draft(w: &World, id: &str, session: &str) {
    let run = |words: &[&str]| say(w, (session, "nt"), words);
    assert_eq!(
        run(&[
            "ticket-draft",
            id,
            "set",
            "type=Sub-task",
            "project=PRJ",
            "parent=PRJ-2121",
            "like=PRJ-2121",
            "summary=A task"
        ])
        .code,
        0
    );
    assert_eq!(run(&["ticket-draft", id, "show"]).code, 0);
}

#[test]
fn create_tells_the_chats_session_the_key_once() {
    let (w, _jira) = setup_new();
    let server = serve_at(&w, "nt", T0);
    let (id, session) = started_chat(&w, &server);
    titled_draft(&w, &id, session);

    let made = server
        .draft_press(
            &id,
            None,
            &prw_answers::newticket::DraftPress::Create { anyway: false },
        )
        .json();
    assert_eq!(made["ok"], true, "{made}");
    let needle = format!("{} is created in Jira", made["key"].as_str().unwrap());
    assert!(common::wait(|| typed_lines(&w, &needle) == 1));

    let again = server
        .draft_press(
            &id,
            None,
            &prw_answers::newticket::DraftPress::Create { anyway: false },
        )
        .json();
    assert_eq!(again["ok"], false, "{again}");
    common::ticketworld::check(&w, T0);
    assert_eq!(typed_lines(&w, &needle), 1, "one press, one message");
    server.stop();
}

#[test]
fn a_failed_create_tells_the_session_nothing() {
    let (w, _jira) = setup_people(&[("POST /rest/api/3/issue", r#"400 {"errors":{}}"#)]);
    let server = serve_at(&w, "nt", T0);
    let (id, session) = started_chat(&w, &server);
    titled_draft(&w, &id, session);

    let made = server
        .draft_press(
            &id,
            None,
            &prw_answers::newticket::DraftPress::Create { anyway: false },
        )
        .json();
    assert_eq!(made["ok"], false, "{made}");
    assert_eq!(typed_lines(&w, "is created in Jira"), 0);
    server.stop();
}

#[test]
fn create_pressed_again_after_a_lost_answer_takes_the_ticket_jira_made() {
    let mut lost_one = issue("PRJ-2290", "A task", "Sub-task", ("To Do", "new"), None);
    lost_one["fields"]["created"] = json!(T0);
    let found = page(&[lost_one]);
    let lookup = format!("{SEARCH} ~created >= -10m");
    let (w, jira) = setup_people(&[("POST /rest/api/3/issue", "drop"), (&lookup, &found)]);
    let server = serve_at(&w, "nt", T0);
    let (id, session) = started_chat(&w, &server);
    titled_draft(&w, &id, session);
    let create = prw_answers::newticket::DraftPress::Create { anyway: false };

    let lost = server.draft_press(&id, None, &create).json();
    let again = server.draft_press(&id, None, &create).json();

    assert_eq!(lost["ok"], false, "{lost}");
    assert_eq!(again["key"], "PRJ-2290", "{again}");
    let posts = jira
        .writes()
        .into_iter()
        .filter(|one| one.path == "/rest/api/3/issue");
    assert_eq!(posts.count(), 1, "never a second ticket");
    server.stop();
}

#[test]
fn create_with_no_live_session_still_creates() {
    let (w, _jira) = setup_new();
    let server = serve_at(&w, "nt", T0);
    let (id, session) = started_chat(&w, &server);
    titled_draft(&w, &id, session);
    let stopped = server
        .chat_press(&prw_answers::chat::ChatPress::Stop { id: id.clone() })
        .json();
    assert_eq!(stopped["ok"], true, "{stopped}");

    let made = server
        .draft_press(
            &id,
            None,
            &prw_answers::newticket::DraftPress::Create { anyway: false },
        )
        .json();
    assert_eq!(made["ok"], true, "{made}");
    assert_eq!(typed_lines(&w, "is created in Jira"), 0);
    server.stop();
}
