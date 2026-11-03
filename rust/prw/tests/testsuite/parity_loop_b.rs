//! Parity check, part 2 (dev/specs/rust-parity.md): more unsure lines of the loop group: the sessions, the chat, new tickets and the phone.
use crate::common;

use common::ghworld::node;
use common::server::Server;
use common::PRW;
use serde_json::{json, Value};
use testkit::Sandbox;

use super::parity_loop::{check_once, get, log, serve, CONFIG};

#[test]
#[ignore = "gap, item rust-parity-export-log: Export writes the terminal screen, not the turns of the Claude log"]
fn a_session_is_exported_as_the_turns_of_its_claude_log() {
    let w = common::World::new(
        r#"{"repos": [{"repo": "acme/orders"}], "me": "me", "session_list": true}"#,
    );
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
    let id = w.start("a", "fix", &flags)["id"]
        .as_str()
        .unwrap()
        .to_string();
    let claude = w.session(&id).unwrap()["claude"]
        .as_str()
        .unwrap()
        .to_string();
    let logs = w.s.home().join(".claude/projects/-work");
    std::fs::create_dir_all(&logs).unwrap();
    let turn = |who: &str, content: Value| json!({"type": who, "timestamp": "2026-11-04T10:00:00.000Z", "message": {"content": content}});
    let tool = json!([{"type": "tool_use", "name": "Bash", "input": {"command": "git status", "description": "Look at the tree"}}]);
    let entries = [
        turn("user", json!("Fix the thing")),
        turn("assistant", tool),
    ];
    let text: Vec<String> = entries.iter().map(Value::to_string).collect();
    std::fs::write(logs.join(format!("{claude}.jsonl")), text.join("\n")).unwrap();
    let (args, log) = (w.log("page-args"), w.log("page"));
    let server = Server::start(&w.s, &common::tag_env(&args, &log));
    let ask = json!({"repo": "orders", "pr": 121, "session": id});
    let exported = server.api("POST", "/api/terminal/export", &ask);
    assert_eq!(exported.code, 200, "{}", exported.body);
    let md = std::fs::read_to_string(exported.json()["path"].as_str().unwrap()).unwrap();
    assert!(
        md.contains("Look at the tree") && md.contains("## Claude") && md.contains("Fix the thing"),
        "{md}"
    );
}

#[test]
#[ignore = "gap, item rust-parity-author-names: the card gives the login as the display name; the Recent list is not kept"]
fn a_card_names_the_opener_by_display_name() {
    let s = Sandbox::new(PRW);
    s.config(r#"{"me": "me", "check_interval": 0, "repos": [{"repo": "acme/orders", "name": "orders"}]}"#);
    common::ghworld::open_prs(&s, &[(201, node(201, "ann", "Fix a thing", json!({})))]);
    check_once(&s);
    let server = serve(&s, &[]);
    let card = get(&server, "/api/status")["repos"][0]["prs"][0].clone();
    assert_eq!(card["author"], "ann");
    assert_eq!(card["authorName"], "Name of ann", "{card}");
}

#[test]
#[ignore = "gap, item rust-parity-chat-attachments: the chat send takes only text; files and pasted texts are dropped"]
fn a_message_keeps_the_files_sent_with_it_where_the_session_can_read_them() {
    use common::chatworld::{open, serve_at};
    use common::ticketworld::{post, setup, ticket, T0};
    let (w, _jira) = setup(&[ticket("API-5121", "Add the void flag to orders")]);
    let server = serve_at(&w, "att", T0);
    let id = open(&server, "New ticket", json!({"about": "a retry flag"}));
    let files = json!([{"name": "run.log", "b64": "aGVsbG8gbG9n"}]);
    let sent = post(
        &server,
        "/api/chat/send",
        &json!({"id": id, "text": "see the log", "files": files}),
    );
    assert_eq!(sent["ok"], true, "{sent}");
    assert!(
        sent["messages"].to_string().contains("run.log"),
        "the message names the file: {sent}"
    );
    let kept = |dir: &std::path::Path| -> bool {
        let mut todo = vec![dir.to_path_buf()];
        while let Some(path) = todo.pop() {
            for entry in std::fs::read_dir(&path).into_iter().flatten().flatten() {
                let file = entry.path();
                if file.is_dir() {
                    todo.push(file);
                } else if std::fs::read_to_string(&file).is_ok_and(|text| text == "hello log") {
                    return true;
                }
            }
        }
        false
    };
    assert!(
        kept(&w.s.state()),
        "the file is kept under the state folder"
    );
}

#[test]
#[ignore = "gap, item rust-parity-your-sessions: prw never reads ~/.claude/sessions, so a session of yours is not listed"]
fn your_own_claude_sessions_are_listed_with_their_folder_and_name() {
    let w = common::World::new(CONFIG);
    let folder = w.folder("orders-121");
    let listed = w.s.home().join(".claude/sessions");
    std::fs::create_dir_all(&listed).unwrap();
    let pid = std::process::id();
    let mine = json!({"pid": pid, "sessionId": "abc-1", "name": "API-5121 void flag", "cwd": folder,
        "status": "idle", "startedAt": 1_793_000_000_000u64, "updatedAt": 1_793_000_100_000u64});
    std::fs::write(listed.join(format!("{pid}.json")), mine.to_string()).unwrap();
    let server = serve(&w.s, &[]);
    let rows = server
        .get(&format!("/api/sessions?t={}", server.token))
        .body;
    assert!(
        rows.contains("API-5121 void flag"),
        "a session of yours is not listed: {rows}"
    );
}

#[test]
#[ignore = "gap, item rust-parity-small-state: only spaces are replaced; a . or : in a repo name stays in the session name"]
fn a_session_name_has_no_character_tmux_refuses() {
    let w =
        common::World::new(r#"{"repos": [{"repo": "acme/api.v2", "name": "api.v2"}], "me": "me"}"#);
    let folder = w.folder("api-121");
    let flags = [
        "--repo",
        "api.v2",
        "--pr",
        "121",
        "--ticket",
        "API-1",
        "--folder",
        folder.to_str().unwrap(),
    ];
    assert_eq!(w.start("a", "fix", &flags)["id"], "fix-API-1-api-v2-121");
}

/// A New ticket chat with a complete draft: its id and the draft's version.
fn drafted(w: &common::World, server: &Server) -> (String, Value) {
    use common::chatworld::{get as read, open};
    let id = open(server, "New ticket", json!({"about": "retry"}));
    let session = format!("chat-{id}");
    let fields = [
        "ticket-draft",
        &id,
        "set",
        "type=Task",
        "project=api",
        "summary=Add the retry flag",
        "customfield_10300=1 (Orders)",
    ];
    let body = [
        "ticket-draft",
        &id,
        "body",
        "# Add the retry flag\n\nStop after three tries.\n",
    ];
    for words in [&fields[..], &body[..]] {
        assert_eq!(
            common::ticketworld::say(w, (&session, "act"), words).code,
            0
        );
    }
    let draft = read(server, &format!("/api/newticket/draft?chat={id}"));
    (id, draft["version"].clone())
}

#[test]
fn presses_of_create_at_the_same_moment_send_one_create() {
    use common::chatworld::{jira_with_create, serve_at, story};
    use common::ticketworld::{post, world_of, T0};
    let jira = jira_with_create(&[story("API-5121", "Add the void flag to orders")]);
    let w = world_of(&jira, &[("acme/orders", "orders")]);
    common::ticketworld::check(&w, T0);
    let before = jira.writes().len();
    let server = serve_at(&w, "act", T0);
    let (id, version) = drafted(&w, &server);
    let body = json!({"chat": id, "version": version, "anyway": true});
    std::thread::scope(|scope| {
        let presses: Vec<_> = (0..4)
            .map(|_| scope.spawn(|| post(&server, "/api/newticket/create", &body)))
            .collect();
        presses.into_iter().for_each(|press| drop(press.join()));
    });
    assert_eq!(jira.writes().len(), before + 1, "{:?}", jira.writes());
}

#[test]
fn a_ticket_made_by_the_new_ticket_chat_is_never_planned_by_itself() {
    use common::chatworld::{jira_with_create, serve_at, story};
    use common::ticketworld::{check, check_with, post, save_tickets, world_of, T0};
    let jira = jira_with_create(&[
        story("API-5121", "Add the void flag to orders"),
        story("API-5300", "Add the retry flag"),
    ]);
    let w = world_of(&jira, &[("acme/ops", "ops"), ("acme/orders", "orders")]);
    let _remote = common::gitworld::remote(&w.s);
    check(&w, T0);
    let server = serve_at(&w, "act", T0);
    let (id, version) = drafted(&w, &server);
    let made = post(
        &server,
        "/api/newticket/create",
        &json!({"chat": id, "version": version, "anyway": true}),
    );
    assert_eq!(made["ok"], true, "{made}");
    server.stop();
    save_tickets(&w, &jira, json!({"auto_plan": true, "at_once": 2}), None);
    check_with(&w, "2026-11-02T09:01:00Z", "auto");
    assert!(
        w.session("plan-API-5121-orders").is_some(),
        "the other story is planned by itself"
    );
    assert!(
        w.session("plan-API-5300-orders").is_none(),
        "the ticket the chat made is not"
    );
}

#[test]
#[ignore = "gap, item rust-parity-small-state: the phone switch writes no line to settings.log"]
fn the_phone_switch_is_written_to_the_settings_log() {
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    let network = s.state().join("network.json");
    std::fs::write(
        &network,
        r#"{"ip": "::1", "cidr": "::1/128", "kind": "Wi-Fi", "local_name": ""}"#,
    )
    .unwrap();
    let net = network.to_string_lossy().into_owned();
    let server = serve(
        &s,
        &[
            ("PRW_NETWORK", net.as_str()),
            ("PRW_PHONE_CLIENTS", "::1/128"),
            ("PRW_PHONE_EVERY", "0.2"),
        ],
    );
    assert_eq!(
        server.api("POST", "/api/phone", &json!({"on": true})).code,
        200
    );
    assert_eq!(
        server.api("POST", "/api/phone", &json!({"on": false})).code,
        200
    );
    let written = log(&s, "settings");
    assert!(
        written.iter().any(|line| line.contains("phone access on")),
        "{written:?}"
    );
    assert!(
        written.iter().any(|line| line.contains("phone access off")),
        "{written:?}"
    );
}
