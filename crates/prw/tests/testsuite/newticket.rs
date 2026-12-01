use crate::common;
use crate::common::session_id;
use prw_core::session::Kind;

use common::chatworld::{
    chat, get, jira_with_create, of_kind, open_started, serve_at, story, thread,
};
use common::ticketworld::{post, say, stage, world_of, T0};
use common::World;
use serde_json::{json, Value};
use testkit::FakeJira;

const BODY: &str = "# Add the retry flag\n\nOne paragraph.\n\nSecond paragraph.\n\n## Acceptance criteria\n\n1. Given a retry, when it fails, then it stops.\n";

pub(crate) fn setup_new() -> (World, FakeJira) {
    let mine = [
        story("PRJ-2121", "Add the void flag to orders"),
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
    let id = open_started(&server, "Chat", json!({"about": "retry"}));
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

    let stale = post(
        &server,
        "/api/newticket/create",
        &json!({"chat": id, "version": 1}),
    );
    assert_eq!(stale["ok"], false, "{stale}");
    assert!(jira.writes().is_empty());

    let made = post(
        &server,
        "/api/newticket/create",
        &json!({"chat": id, "version": draft["version"]}),
    );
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
    let again = post(&server, "/api/newticket/create", &json!({"chat": id}));
    assert_eq!(again["ok"], false);
    assert_eq!(jira.writes().len(), 1, "never a second create");
    server.stop();
}

#[test]
fn a_field_jira_requires_is_asked_never_guessed() {
    let (w, jira) = setup_new();
    let server = serve_at(&w, "nt", T0);
    let id = open_started(&server, "Chat", json!({"about": "a task"}));
    let session = session_id(Kind::Chat, &id, "", "");
    let run = |words: &[&str]| say(&w, (session, "nt"), words);
    assert_eq!(
        run(&[
            "ticket-draft",
            &id,
            "set",
            "type=Task",
            "project=PRJ",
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
fn a_chat_on_a_ticket_edits_any_ticket_with_no_guard_and_jira_changes_on_your_press() {
    let (w, jira) = setup_new();
    let server = serve_at(&w, "nt", T0);
    let id = open_started(&server, "Chat", json!({"key": "PRJ-2121"}));
    let session = session_id(Kind::Chat, "PRJ-2121", "", "");
    let run = |words: &[&str]| say(&w, (session, "nt"), words);

    assert_eq!(
        run(&["ticket-draft", &id, "edit", "PRJ-2122"]).code,
        0,
        "another story's key is no refusal: a chat has no guard"
    );
    assert_eq!(run(&["ticket-draft", &id, "set", "type=Task"]).code, 0);
    assert_eq!(run(&["ticket-draft", &id, "edit", "PRJ-2121"]).code, 0);
    assert_eq!(
        run(&[
            "ticket-draft",
            &id,
            "body",
            "# Add the void flag\n\nThe new words.\n"
        ])
        .code,
        0
    );
    let draft = get(&server, &format!("/api/newticket/draft?chat={id}"));
    assert_eq!(draft["mode"], "edit");
    assert_eq!(draft["before"]["body"], "The old words.");
    assert_eq!(draft["diff"]["head"], "Description · 1 changed", "{draft}");
    assert_eq!(draft["diff"]["rows"][0]["parts"][1]["text"], "old");
    assert!(jira.writes().is_empty(), "{:?}", jira.writes());

    let updated = post(
        &server,
        "/api/newticket/update",
        &json!({"chat": id, "version": draft["version"]}),
    );
    assert_eq!(updated["ok"], true, "{updated}");
    assert_eq!(jira.writes().len(), 1);
    assert_eq!(jira.writes()[0].method, "PUT");
    assert_eq!(jira.writes()[0].path, "/rest/api/3/issue/PRJ-2121");
    assert!(sent(&jira, 0)["fields"]["description"]
        .to_string()
        .contains("The new words."));
    assert_ne!(
        chat(&server, &id)["chat"]["state"],
        "ended",
        "the chat stays"
    );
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
    let started = post(&server, "/api/tickets/start", &json!({"key": "PRJ-2121"}));
    assert_eq!(started["ok"], true, "{started}");
    let plan = session_id(Kind::Plan, "PRJ-2121", "orders", "");
    let ask = asked(&w, plan, "Add the audit line");
    let opened = post(
        &server,
        "/api/newticket/needed/open",
        &json!({"id": ask, "how": "open"}),
    );
    assert_eq!(opened["ok"], true, "{opened}");
    let chat_id = opened["chat"]["id"].as_str().unwrap().to_string();
    let first = common::ticketworld::prompt(&w, "nt", 1);
    assert!(first.contains("What: Add the audit line"), "{first}");
    assert!(
        first.contains("started on a ticket that a session says is needed"),
        "{first}"
    );

    let stopped = post(&server, "/api/chat/stop", &json!({"id": chat_id}));
    assert_eq!(stopped["ok"], true, "{stopped}");
    let sent = post(
        &server,
        "/api/chat/send",
        &json!({"id": chat_id, "text": "go on"}),
    );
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
    let started = post(&server, "/api/tickets/start", &json!({"key": "PRJ-2121"}));
    assert_eq!(started["ok"], true, "{started}");
    let session = session_id(Kind::Plan, "PRJ-2121", "orders", "");
    let first = asked(&w, session, "Add the audit line");
    let second = asked(&w, session, "Add the export");
    assert_eq!(stage(&w, "PRJ-2121")["needed"], "Add the audit line");
    let listed = get(&server, "/api/newticket/needed");
    assert_eq!(listed["asks"].as_array().unwrap().len(), 2, "{listed}");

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
    assert!(draft["lines"].to_string().contains("PRJ-2121"), "{draft}");

    for id in [&first, &second] {
        let gone = post(&server, "/api/newticket/needed/dismiss", &json!({"id": id}));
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
fn a_body_given_as_a_file_goes_in_whole_and_a_file_that_cannot_be_taken_is_named_and_changes_nothing(
) {
    let (w, _jira) = setup_new();
    let server = serve_at(&w, "nt", T0);
    let id = open_started(&server, "Chat", json!({"about": "retry"}));
    let session = session_id(Kind::Chat, &id, "", "");
    let run = |words: &[&str]| say(&w, (session, "nt"), words);
    let given = |name: &str, text: &str| {
        let path = w.s.home().join(name);
        std::fs::write(&path, text).expect("the body's file");
        format!("@{}", path.display())
    };
    let kept = || get(&server, &format!("/api/newticket/draft?chat={id}"))["body"].clone();
    let text = "Run `make` with $HOME and $(x).\nThe user's `flag` isn't set, kept as \\n here.";

    let body = run(&["ticket-draft", &id, "body", &given("body.md", text)]);
    assert_eq!(body.code, 0, "{}", body.err);
    assert_eq!(kept(), text);
    let changed = of_kind(&server, &id, "changed");
    assert_eq!(changed.len(), 1, "{changed:?}");
    assert!(changed[0]["fields"]["undo"].is_string());
    let shown = run(&["ticket-draft", &id, "show"]);
    assert!(shown.out.contains("body: 2 lines"), "{}", shown.out);

    let missing = format!("@{}", w.s.home().join("none.md").display());
    let large = given("large.md", &"x".repeat((1 << 20) + 1));
    for path in [missing, large] {
        let refused = run(&["ticket-draft", &id, "body", &path]);
        assert_eq!(refused.code, 2, "{path}: {}", refused.out);
        assert!(refused.err.contains(&path), "{path}: {}", refused.err);
        assert_eq!(kept(), text, "{path}");
    }
    server.stop();
}

#[test]
fn a_ticket_chat_that_edits_its_ticket_hears_the_line_of_a_wrong_show_and_a_wrong_body() {
    let (w, _jira) = setup_new();
    let server = serve_at(&w, "nt", T0);
    let id = open_started(&server, "Chat", json!({"key": "PRJ-2121"}));
    let session = session_id(Kind::Chat, "PRJ-2121", "", "");
    let run = |words: &[&str]| say(&w, (session, "nt"), words);

    assert_eq!(run(&["ticket-draft", &id, "edit", "PRJ-2121"]).code, 0);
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
    let mine = [story("PRJ-2121", "Add the void flag to orders")];
    let all: Vec<(&str, &str)> = first.iter().chain(PEOPLE.iter()).copied().collect();
    let jira = common::chatworld::jira_with_create_and(&mine, &all);
    let w = world_of(&jira, &[("acme/orders", "orders")]);
    let _remote = common::gitworld::remote(&w.s);
    common::ticketworld::check(&w, T0);
    (w, jira)
}

#[test]
fn an_assignee_named_once_in_jira_keeps_its_id_and_shows_its_name() {
    let (w, jira) = setup_people(&[]);
    let server = serve_at(&w, "nt", T0);
    let id = open_started(&server, "Chat", json!({"about": "x"}));
    let session = session_id(Kind::Chat, &id, "", "");
    let run = |words: &[&str]| say(&w, (session, "nt"), words);
    let set = run(&[
        "ticket-draft",
        &id,
        "set",
        "type=Sub-task",
        "project=PRJ",
        "parent=PRJ-2121",
        "summary=A subtask",
        "assignee=me",
    ]);
    assert_eq!(set.code, 0, "{}", set.err);
    assert!(
        !jira
            .seen()
            .iter()
            .any(|one| one.path.contains("user/search")),
        "me is not looked up"
    );
    let named = run(&["ticket-draft", &id, "set", "assignee=Dora Kay"]);
    assert_eq!(named.code, 0, "{}", named.err);
    let draft = get(&server, &format!("/api/newticket/draft?chat={id}"));
    assert_eq!(draft["assignee"], "Dora Kay", "{draft}");
    let made = post(&server, "/api/newticket/create", &json!({"chat": id}));
    assert_eq!(made["ok"], true, "{made}");
    assert_eq!(sent(&jira, 0)["fields"]["assignee"]["accountId"], "d-1");
    server.stop();
}

#[test]
fn an_assignee_jira_has_twice_or_never_is_refused_with_names() {
    let (w, _jira) = setup_people(&[]);
    let server = serve_at(&w, "nt", T0);
    let id = open_started(&server, "Chat", json!({"about": "x"}));
    let session = session_id(Kind::Chat, &id, "", "");
    let run = |words: &[&str]| say(&w, (session, "nt"), words);
    assert_eq!(run(&["ticket-draft", &id, "set", "summary=x"]).code, 0);
    let twice = run(&["ticket-draft", &id, "set", "assignee=Ann Lee"]);
    assert_eq!(twice.code, 2, "{}", twice.err);
    assert!(
        twice.err.contains("a-1") && twice.err.contains("a-2"),
        "{}",
        twice.err
    );
    let never = run(&["ticket-draft", &id, "set", "assignee=Zed"]);
    assert_eq!(never.code, 2, "{}", never.err);
    assert!(never.err.contains("Zed Bo"), "{}", never.err);
    let draft = get(&server, &format!("/api/newticket/draft?chat={id}"));
    assert_eq!(draft["assignee"], "", "{draft}");
    assert_eq!(
        of_kind(&server, &id, "changed").len(),
        1,
        "only the summary"
    );
    server.stop();
}

#[test]
fn a_set_that_changes_only_the_id_says_changed_and_moves_the_version() {
    let (w, _jira) = setup_people(&[]);
    let server = serve_at(&w, "nt", T0);
    let id = open_started(&server, "Chat", json!({"about": "x"}));
    let session = session_id(Kind::Chat, &id, "", "");
    let run = |words: &[&str]| say(&w, (session, "nt"), words);
    assert_eq!(
        run(&["ticket-draft", &id, "set", "assignee=a-1 (Ann Lee)"]).code,
        0
    );
    let before = get(&server, &format!("/api/newticket/draft?chat={id}"))["version"]
        .as_i64()
        .unwrap();
    let second = run(&["ticket-draft", &id, "set", "assignee=a-2 (Ann Lee)"]);
    assert_eq!(second.code, 0, "{}", second.err);
    assert!(second.out.contains("kept changed"), "{}", second.out);
    let after = get(&server, &format!("/api/newticket/draft?chat={id}"))["version"]
        .as_i64()
        .unwrap();
    assert_eq!(after, before + 1);
    assert_eq!(of_kind(&server, &id, "changed").len(), 2);
    server.stop();
}

#[test]
fn show_prints_each_field_and_what_is_missing() {
    let (w, _jira) = setup_new();
    let server = serve_at(&w, "nt", T0);
    let id = open_started(&server, "Chat", json!({"about": "a task"}));
    let session = session_id(Kind::Chat, &id, "", "");
    let run = |words: &[&str]| say(&w, (session, "nt"), words);
    assert_eq!(
        run(&[
            "ticket-draft",
            &id,
            "set",
            "type=Task",
            "project=PRJ",
            "summary=A task"
        ])
        .code,
        0
    );
    let shown = run(&["ticket-draft", &id, "show"]);
    assert_eq!(shown.code, 0, "{}", shown.err);
    for line in ["project: PRJ", "summary: A task", "missing: Team"] {
        assert!(shown.out.contains(line), "{line} in {}", shown.out);
    }
    server.stop();
}

#[test]
fn a_second_show_of_one_version_adds_no_row() {
    let (w, _jira) = setup_new();
    let server = serve_at(&w, "nt", T0);
    let id = open_started(&server, "Chat", json!({"about": "a task"}));
    let session = session_id(Kind::Chat, &id, "", "");
    let run = |words: &[&str]| say(&w, (session, "nt"), words);
    assert_eq!(
        run(&["ticket-draft", &id, "set", "project=PRJ", "summary=A task"]).code,
        0
    );
    assert_eq!(run(&["ticket-draft", &id, "show"]).code, 0);
    let again = run(&["ticket-draft", &id, "show"]);
    assert!(again.out.contains("already in the chat"), "{}", again.out);
    assert_eq!(of_kind(&server, &id, "draft").len(), 1);
    assert_eq!(
        run(&["ticket-draft", &id, "set", "summary=Another"]).code,
        0
    );
    assert_eq!(run(&["ticket-draft", &id, "show"]).code, 0);
    assert_eq!(of_kind(&server, &id, "draft").len(), 2);
    server.stop();
}

#[test]
fn a_failed_create_ends_in_one_dot() {
    let (w, _jira) = setup_people(&[(
        "POST /rest/api/3/issue",
        r#"400 {"errors":{"assignee":"Please select a valid user."}}"#,
    )]);
    let server = serve_at(&w, "nt", T0);
    let id = open_started(&server, "Chat", json!({"about": "x"}));
    let session = session_id(Kind::Chat, &id, "", "");
    let run = |words: &[&str]| say(&w, (session, "nt"), words);
    assert_eq!(
        run(&[
            "ticket-draft",
            &id,
            "set",
            "type=Sub-task",
            "project=PRJ",
            "parent=PRJ-2121",
            "summary=A subtask",
            "assignee=Dora Kay"
        ])
        .code,
        0
    );
    let made = post(&server, "/api/newticket/create", &json!({"chat": id}));
    assert_eq!(made["ok"], false, "{made}");
    assert_eq!(
        made["message"],
        "Jira refused the assignee Dora Kay. Ask in the chat for another one."
    );
    server.stop();
}

#[test]
fn a_refused_field_keeps_jiras_words() {
    let (w, _jira) = setup_people(&[(
        "POST /rest/api/3/issue",
        r#"400 {"errors":{"components":"Component is required."}}"#,
    )]);
    let server = serve_at(&w, "nt", T0);
    let id = open_started(&server, "Chat", json!({"about": "x"}));
    let session = session_id(Kind::Chat, &id, "", "");
    let run = |words: &[&str]| say(&w, (session, "nt"), words);
    let set = run(&[
        "ticket-draft",
        &id,
        "set",
        "type=Sub-task",
        "project=PRJ",
        "parent=PRJ-2121",
        "summary=A subtask",
    ]);
    assert_eq!(set.code, 0, "{}", set.err);
    let made = post(&server, "/api/newticket/create", &json!({"chat": id}));
    assert_eq!(made["ok"], false, "{made}");
    assert_eq!(
        made["message"],
        "Jira did not accept it: HTTP 400: components: Component is required. Ask in the chat to change it."
    );
    server.stop();
}

#[test]
fn an_assignee_refused_with_another_field_keeps_both() {
    let (w, _jira) = setup_people(&[(
        "POST /rest/api/3/issue",
        r#"400 {"errors":{"assignee":"Please select a valid user.","components":"Component is required."}}"#,
    )]);
    let server = serve_at(&w, "nt", T0);
    let id = open_started(&server, "Chat", json!({"about": "x"}));
    let session = session_id(Kind::Chat, &id, "", "");
    let run = |words: &[&str]| say(&w, (session, "nt"), words);
    let set = run(&[
        "ticket-draft",
        &id,
        "set",
        "type=Sub-task",
        "project=PRJ",
        "parent=PRJ-2121",
        "summary=A subtask",
        "assignee=Dora Kay",
    ]);
    assert_eq!(set.code, 0, "{}", set.err);
    let made = post(&server, "/api/newticket/create", &json!({"chat": id}));
    assert_eq!(made["ok"], false, "{made}");
    assert_eq!(
        made["message"],
        "Jira did not accept it: HTTP 400: assignee: Please select a valid user.; components: Component is required. Ask in the chat to change it."
    );
    server.stop();
}

#[test]
fn a_refused_assignee_without_a_name_keeps_jiras_words() {
    let (w, _jira) = setup_people(&[(
        "POST /rest/api/3/issue",
        r#"400 {"errors":{"assignee":"Please select a valid user."}}"#,
    )]);
    let server = serve_at(&w, "nt", T0);
    let id = open_started(&server, "Chat", json!({"about": "x"}));
    let session = session_id(Kind::Chat, &id, "", "");
    let run = |words: &[&str]| say(&w, (session, "nt"), words);
    let set = run(&[
        "ticket-draft",
        &id,
        "set",
        "type=Sub-task",
        "project=PRJ",
        "parent=PRJ-2121",
        "summary=A subtask",
        "assignee=me",
    ]);
    assert_eq!(set.code, 0, "{}", set.err);
    let made = post(&server, "/api/newticket/create", &json!({"chat": id}));
    assert_eq!(made["ok"], false, "{made}");
    assert_eq!(
        made["message"],
        "Jira did not accept it: HTTP 400: assignee: Please select a valid user. Ask in the chat to change it."
    );
    server.stop();
}

#[test]
fn the_criteria_reach_jira_in_order_with_their_numbers() {
    let (w, jira) = setup_new();
    let server = serve_at(&w, "nt", T0);
    let id = open_started(&server, "Chat", json!({"about": "x"}));
    let session = session_id(Kind::Chat, &id, "", "");
    let run = |words: &[&str]| say(&w, (session, "nt"), words);
    let set = run(&[
        "ticket-draft",
        &id,
        "set",
        "type=Sub-task",
        "project=PRJ",
        "parent=PRJ-2121",
        "summary=Void orders",
    ]);
    assert_eq!(set.code, 0, "{}", set.err);
    let body = "## Acceptance criteria\n\n1. **Void a paid order**  \n   **Given** a paid order  \n   **Then** it is voided\n\n2. **Void a free order**  \n   **Given** a free order  \n   **Then** it is voided\n";
    assert_eq!(run(&["ticket-draft", &id, "body", body]).code, 0);
    let made = post(&server, "/api/newticket/create", &json!({"chat": id}));
    assert_eq!(made["ok"], true, "{made}");
    let sent = sent(&jira, 0);
    let lists: Vec<&Value> = sent["fields"]["description"]["content"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|one| one["type"] == "orderedList")
        .collect();
    let orders: Vec<i64> = lists
        .iter()
        .map(|one| one["attrs"]["order"].as_i64().unwrap())
        .collect();
    assert_eq!(orders, [1, 2], "{sent}");
    for (list, title) in lists.iter().zip(["Void a paid order", "Void a free order"]) {
        let text = list.to_string();
        assert!(text.contains(title), "{title} in {text}");
    }
    server.stop();
}

#[test]
fn a_show_after_your_message_adds_a_row_with_a_button() {
    let (w, _jira) = setup_new();
    let server = serve_at(&w, "nt", T0);
    let id = open_started(&server, "Chat", json!({"about": "a task"}));
    let session = session_id(Kind::Chat, &id, "", "");
    let run = |words: &[&str]| say(&w, (session, "nt"), words);
    assert_eq!(
        run(&["ticket-draft", &id, "set", "project=PRJ", "summary=A task"]).code,
        0
    );
    assert_eq!(run(&["ticket-draft", &id, "show"]).code, 0);
    let sent = post(
        &server,
        "/api/chat/send",
        &json!({"id": id, "text": "looks good"}),
    );
    assert_eq!(sent["ok"], true, "{sent}");
    assert_eq!(run(&["ticket-draft", &id, "show"]).code, 0);
    assert_eq!(of_kind(&server, &id, "draft").len(), 2);
    assert_eq!(run(&["ticket-draft", &id, "show"]).code, 0);
    assert_eq!(of_kind(&server, &id, "draft").len(), 2);
    server.stop();
}

#[test]
fn a_name_ending_in_a_bracket_is_looked_up_and_me_is_not_printed_as_an_id() {
    let (w, _jira) = setup_people(&[(
        "GET /rest/api/3/user/search?query=Ann",
        r#"[{"accountId":"a-1","displayName":"Ann Lee","active":true}]"#,
    )]);
    let server = serve_at(&w, "nt", T0);
    let id = open_started(&server, "Chat", json!({"about": "x"}));
    let session = session_id(Kind::Chat, &id, "", "");
    let run = |words: &[&str]| say(&w, (session, "nt"), words);
    assert_eq!(
        run(&["ticket-draft", &id, "set", "project=PRJ", "summary=A task"]).code,
        0
    );
    let named = run(&["ticket-draft", &id, "set", "assignee=Ann Lee (External)"]);
    assert_eq!(named.code, 2, "looked up, not kept: {}", named.out);
    assert!(named.err.contains("Ann Lee"), "{}", named.err);
    assert_eq!(run(&["ticket-draft", &id, "set", "assignee=me"]).code, 0);
    let shown = run(&["ticket-draft", &id, "show"]);
    assert!(!shown.out.contains("\"me\""), "{}", shown.out);
    server.stop();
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
    let started = post(&server, "/api/tickets/start", &json!({"key": "PRJ-2121"}));
    assert_eq!(started["ok"], true, "{started}");
    let plan = session_id(Kind::Plan, "PRJ-2121", "orders", "");
    let ask = asked(&w, plan, "Add the audit line");
    w.s.prw(&["send", plan, "quit"]);
    assert!(common::wait(|| w
        .sessions()
        .iter()
        .all(|one| one["id"] != plan)));
    let ended = w.event("nt", plan, "end", "");
    assert_eq!(ended.code, 0, "{}", ended.err);

    let opened = post(
        &server,
        "/api/newticket/needed/open",
        &json!({"id": ask, "how": "open"}),
    );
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
    let made = post(&server, "/api/newticket/create", &json!({"chat": chat_id}));
    assert_eq!(made["ok"], true, "{made}");
    let needle = "is created for your ask";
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
    let started = post(&server, "/api/tickets/start", &json!({"key": "PRJ-2121"}));
    assert_eq!(started["ok"], true, "{started}");
    let plan = session_id(Kind::Plan, "PRJ-2121", "orders", "");
    let ask = asked(&w, plan, "Add the audit line");
    let stopped = post(&server, "/api/tickets/stop", &json!({"key": "PRJ-2121"}));
    assert_eq!(stopped["ok"], true, "{stopped}");
    let opened = post(
        &server,
        "/api/newticket/needed/open",
        &json!({"id": ask, "how": "open"}),
    );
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
    let made = post(&server, "/api/newticket/create", &json!({"chat": chat_id}));
    assert_eq!(made["ok"], true, "{made}");
    let needle = "is created for your ask";
    assert_eq!(typed_lines(&w, needle), 0, "no session runs to hear it");

    let again = post(&server, "/api/tickets/start", &json!({"key": "PRJ-2121"}));
    assert_eq!(again["ok"], true, "{again}");
    common::ticketworld::check(&w, T0);
    assert_eq!(typed_lines(&w, needle), 1, "the next check tells it");
    common::ticketworld::check(&w, T0);
    assert_eq!(typed_lines(&w, needle), 1, "and only once");
    server.stop();
}

#[test]
fn the_draft_read_names_its_fields_and_its_newest_change() {
    let (w, _jira) = setup_new();
    let server = serve_at(&w, "nt", T0);
    let id = open_started(&server, "Chat", json!({"about": "retry"}));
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
    ]);
    assert_eq!(set.code, 0, "{}", set.err);
    assert_eq!(run(&["ticket-draft", &id, "body", BODY]).code, 0);
    let draft = get(&server, &format!("/api/newticket/draft?chat={id}"));
    assert_eq!(draft["parent"], "PRJ-2121", "{draft}");
    assert_eq!(draft["like"], "PRJ-2121", "{draft}");
    assert!(draft["copied"].is_array(), "{draft}");
    assert_eq!(draft["empty"], json!(["Assignee", "Sprint"]), "{draft}");
    assert_eq!(
        draft["ready"],
        json!(!of_kind(&server, &id, "draft").is_empty()),
        "ready is: the session posted the draft card: {draft}"
    );
    let newest = of_kind(&server, &id, "changed").pop().expect("a change");
    assert_eq!(draft["change"]["n"], newest["n"], "{draft}");
    assert_eq!(draft["change"]["text"], newest["text"], "{draft}");
    server.stop();
}

#[test]
fn a_title_typed_in_the_view_is_one_changed_line_undone_from_the_chat() {
    let (w, jira) = setup_new();
    let server = serve_at(&w, "nt", T0);
    let id = open_started(&server, "Chat", json!({"about": "retry"}));
    let session = session_id(Kind::Chat, &id, "", "");
    let set = say(
        &w,
        (session, "nt"),
        &["ticket-draft", &id, "set", "summary=Add the retry flag"],
    );
    assert_eq!(set.code, 0, "{}", set.err);
    let path = format!("/api/newticket/draft?chat={id}");
    let before = get(&server, &path);
    let empty = post(
        &server,
        "/api/newticket/title",
        &json!({"chat": id, "summary": "  "}),
    );
    assert_eq!(empty["ok"], false, "{empty}");
    let typed = post(
        &server,
        "/api/newticket/title",
        &json!({"chat": id, "summary": "Add the retry flag, capped"}),
    );
    assert_eq!(typed["ok"], true, "{typed}");
    let after = get(&server, &path);
    assert_eq!(
        after["version"].as_i64(),
        Some(before["version"].as_i64().unwrap() + 1)
    );
    assert_eq!(after["summary"], "Add the retry flag, capped");
    let changed = of_kind(&server, &id, "changed");
    assert_eq!(changed.len(), 2, "{changed:?}");
    let last = changed.last().unwrap();
    assert!(last["fields"]["undo"].is_string(), "{last}");
    let undone = post(
        &server,
        "/api/chat/undo",
        &json!({"id": id, "n": last["n"]}),
    );
    assert_eq!(undone["ok"], true, "{undone}");
    assert_eq!(get(&server, &path)["summary"], "Add the retry flag");
    assert!(jira.writes().is_empty(), "{:?}", jira.writes());
    server.stop();
}

pub(crate) fn started_chat(w: &World, server: &common::server::Server) -> (String, &'static str) {
    let id = open_started(server, "Chat", json!({"about": "retry"}));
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

    let made = post(&server, "/api/newticket/create", &json!({"chat": id}));
    assert_eq!(made["ok"], true, "{made}");
    let needle = format!("{} is created in Jira", made["key"].as_str().unwrap());
    assert!(common::wait(|| typed_lines(&w, &needle) == 1));

    let again = post(&server, "/api/newticket/create", &json!({"chat": id}));
    assert_eq!(again["ok"], false, "{again}");
    common::ticketworld::check(&w, T0);
    assert_eq!(typed_lines(&w, &needle), 1, "one press, one message");
    server.stop();
}

#[test]
fn a_key_the_session_did_not_take_is_said_in_the_chat_and_sent_once_later() {
    let (w, _jira) = setup_new();
    let server = serve_at(&w, "nt", T0);
    let (id, session) = started_chat(&w, &server);
    titled_draft(&w, &id, session);
    let hosts = w.s.state().join("sessions");
    let away = w.s.state().join("sessions.away");
    std::fs::rename(&hosts, &away).unwrap();

    let made = post(&server, "/api/newticket/create", &json!({"chat": id}));
    std::fs::rename(&away, &hosts).unwrap();
    assert_eq!(made["ok"], true, "{made}");
    let key = made["key"].as_str().unwrap();
    let said = format!("Its session did not take the key {key}");
    assert!(
        of_kind(&server, &id, "status")
            .iter()
            .any(|row| row["text"].as_str().unwrap().starts_with(&said)),
        "{:?}",
        of_kind(&server, &id, "status")
    );

    let needle = format!("{key} is created in Jira");
    common::ticketworld::check(&w, T0);
    assert!(common::wait(|| typed_lines(&w, &needle) == 1));
    common::ticketworld::check(&w, T0);
    assert_eq!(typed_lines(&w, &needle), 1, "and only once");
    server.stop();
}

#[test]
fn a_failed_create_tells_the_session_nothing() {
    let (w, _jira) = setup_people(&[("POST /rest/api/3/issue", r#"400 {"errors":{}}"#)]);
    let server = serve_at(&w, "nt", T0);
    let (id, session) = started_chat(&w, &server);
    titled_draft(&w, &id, session);

    let made = post(&server, "/api/newticket/create", &json!({"chat": id}));
    assert_eq!(made["ok"], false, "{made}");
    assert_eq!(typed_lines(&w, "is created in Jira"), 0);
    server.stop();
}

#[test]
fn create_with_no_live_session_still_creates() {
    let (w, _jira) = setup_new();
    let server = serve_at(&w, "nt", T0);
    let (id, session) = started_chat(&w, &server);
    titled_draft(&w, &id, session);
    let stopped = post(&server, "/api/chat/stop", &json!({"id": id}));
    assert_eq!(stopped["ok"], true, "{stopped}");

    let made = post(&server, "/api/newticket/create", &json!({"chat": id}));
    assert_eq!(made["ok"], true, "{made}");
    assert_eq!(typed_lines(&w, "is created in Jira"), 0);
    server.stop();
}

#[test]
fn a_show_after_create_adds_no_draft_row() {
    let (w, _jira) = setup_new();
    let server = serve_at(&w, "nt", T0);
    let (id, session) = started_chat(&w, &server);
    titled_draft(&w, &id, session);
    let made = post(&server, "/api/newticket/create", &json!({"chat": id}));
    assert_eq!(made["ok"], true, "{made}");

    let shown = say(&w, (session, "nt"), &["ticket-draft", &id, "show"]);
    assert_eq!(shown.code, 0, "{}", shown.err);
    assert!(shown.out.contains("no draft to show"), "{}", shown.out);
    assert_eq!(of_kind(&server, &id, "draft").len(), 1);
    let read = get(&server, &format!("/api/newticket/draft?chat={id}"));
    assert_eq!(read["ok"], false, "no draft is made by looking: {read}");

    titled_draft(&w, &id, session);
    assert_eq!(
        of_kind(&server, &id, "draft").len(),
        2,
        "the next draft gets its own row, though it counts from 1 again"
    );
    server.stop();
}

#[test]
fn draft_is_ready_once_shown_and_hidden_while_edited() {
    let (w, _jira) = setup_new();
    let server = serve_at(&w, "nt", T0);
    let (id, session) = started_chat(&w, &server);
    let run = |words: &[&str]| say(&w, (session, "nt"), words);
    let event = |kind: &str| {
        let out = w.s.prw(&["event", session, kind]);
        assert_eq!(out.code, 0, "{}", out.err);
    };
    let path = format!("/api/newticket/draft?chat={id}");
    let ready = || get(&server, &path)["ready"].clone();

    assert_eq!(run(&["ticket-draft", &id, "set", "type=Task"]).code, 0);
    assert_eq!(run(&["ticket-draft", &id, "show"]).code, 0);
    event("idle");
    assert_eq!(ready(), false, "empty title is not ready");

    event("prompt");
    titled_draft(&w, &id, session);
    assert_eq!(ready(), true, "shown, and the session works on other work");
    event("idle");
    assert_eq!(ready(), true, "shown and idle");

    event("prompt");
    assert_eq!(
        run(&["ticket-draft", &id, "set", "summary=Another"]).code,
        0
    );
    assert_eq!(ready(), false, "edited, not yet shown");
    event("idle");
    assert_eq!(ready(), true, "a session that is not working");
    assert!(
        chat(&server, &id)["chat"]["buttons"]["draft"].is_null(),
        "{}",
        chat(&server, &id)
    );
    server.stop();
}

mod body_diff {
    use prw_newticket::bodydiff::BodyDiff;
    use serde_json::{json, Value};

    const BEFORE: &str = "# Retry\nA timeout drops a request.\nIt retries on a timeout.\nIt keeps the order.\nThe retry stops after three tries.\nEach try waits longer.\nIt logs each try.\nIt never retries a refusal.\nSee the ticket.\nThat is all.";

    fn kinds(rows: &Value) -> Vec<String> {
        rows.as_array()
            .unwrap()
            .iter()
            .map(|row| row["kind"].as_str().unwrap().to_string())
            .collect()
    }

    #[test]
    fn one_line_reworded_and_four_added_say_4_added_1_changed_with_the_marked_words_and_the_folds()
    {
        let after = BEFORE.replace("three tries", "five tries").replace(
            "It never retries a refusal.\n",
            "It never retries a refusal.\nA retry keeps its first request id.\nIt sends no mail.\nIt shows no banner.\nIt adds no setting.\n",
        );
        let diff = BodyDiff::new(BEFORE, &after).value();
        assert_eq!(
            diff["head"],
            "Description · 4 added, 1 changed · 9 lines unchanged"
        );
        assert_eq!(
            kinds(&diff["rows"]),
            [
                "fold", "context", "removed", "added", "context", "context", "context", "added",
                "added", "added", "added", "context", "context"
            ]
        );
        assert_eq!(diff["rows"][0]["text"], "3 lines unchanged");
        assert_eq!(diff["rows"][0]["n"], 3);
        assert_eq!(
            diff["rows"][0]["lines"],
            json!([
                "# Retry",
                "A timeout drops a request.",
                "It retries on a timeout."
            ])
        );
        assert_eq!(diff["rows"][1]["text"], "It keeps the order.");
        let piece = |text: &str, marked: bool| json!({"text": text, "marked": marked});
        assert_eq!(
            diff["rows"][2]["parts"],
            json!([
                piece("The retry stops after ", false),
                piece("three", true),
                piece(" tries.", false)
            ])
        );
        assert_eq!(
            diff["rows"][3]["parts"],
            json!([
                piece("The retry stops after ", false),
                piece("five", true),
                piece(" tries.", false)
            ])
        );
        assert_eq!(
            diff["rows"][7]["parts"],
            json!([piece("A retry keeps its first request id.", false)])
        );
    }

    #[test]
    fn a_body_with_no_change_says_no_change_and_shows_no_lines() {
        let diff = BodyDiff::new(BEFORE, &format!("{BEFORE}\n")).value();
        assert_eq!(diff["head"], "Description · no change");
        assert_eq!(diff["same"], true);
        assert_eq!(diff["rows"], json!([]));
    }

    #[test]
    fn a_long_run_of_unchanged_lines_between_two_changes_is_one_fold_with_a_line_of_context_each_side(
    ) {
        let before = "one\ntwo\nthree\nfour\nfive\nsix\nseven";
        let after = "one first\ntwo\nthree\nfour\nfive\nsix\nseven last";
        let diff = BodyDiff::new(before, after).value();
        assert_eq!(diff["head"], "Description · 2 changed · 5 lines unchanged");
        assert_eq!(
            kinds(&diff["rows"]),
            ["removed", "added", "context", "fold", "context", "removed", "added"]
        );
        assert_eq!(diff["rows"][3]["text"], "3 lines unchanged");
    }

    #[test]
    fn a_removed_line_and_one_unchanged_line_count_and_a_run_of_one_line_is_shown_not_folded() {
        let diff = BodyDiff::new("keep\ngone\nsame", "keep\nsame").value();
        assert_eq!(diff["head"], "Description · 1 removed · 2 lines unchanged");
        assert_eq!(kinds(&diff["rows"]), ["context", "removed", "context"]);
        let one = BodyDiff::new("only", "only\nnew").value();
        assert_eq!(one["head"], "Description · 1 added · 1 line unchanged");
    }
}
