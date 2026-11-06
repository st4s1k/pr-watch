//! Parity check, part 2 (dev/specs/rust-parity.md): more unsure lines of the loop group: the sessions, the chat, new tickets and the phone.
use crate::common;

use common::ghworld::node;
use common::server::Server;
use common::PRW;
use serde_json::{json, Value};
use testkit::Sandbox;

use super::parity_loop::{check_once, get, log, serve, CONFIG};

#[test]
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
    let entry = common::log_entry;
    let tool =
        |name: &str, input: Value| json!([{"type": "tool_use", "name": name, "input": input}]);
    let long = (1..=9)
        .map(|n| format!("line {n}"))
        .collect::<Vec<_>>()
        .join("\n");
    let result = json!([{"type": "tool_result", "content": [{"type": "text", "text": long}]}]);
    let mut aside = entry("assistant", json!("a side chain, left out"));
    aside["isSidechain"] = json!(true);
    w.plant_log(
        &claude,
        &[
            entry("user", json!("Fix the thing")),
            entry(
                "assistant",
                tool(
                    "Bash",
                    json!({"command": "git status", "description": "Look at the tree"}),
                ),
            ),
            entry("user", result),
            aside,
            entry(
                "assistant",
                tool("Read", json!({"file_path": "src/lib.rs"})),
            ),
            entry(
                "assistant",
                json!([{"type": "text", "text": "It is fixed."}]),
            ),
            entry("user", json!("Thanks")),
        ],
    );
    let (args, log) = (w.log("page-args"), w.log("page"));
    let server = Server::start(&w.s, &common::tag_env(&args, &log));
    let ask = json!({"repo": "orders", "pr": 121, "session": id});
    let exported = server.api("POST", "/api/terminal/export", &ask);
    assert_eq!(exported.code, 200, "{}", exported.body);
    let said = exported.json();
    assert!(
        said["message"]
            .as_str()
            .unwrap()
            .starts_with(&format!("Saved {id}-")),
        "{said}"
    );
    let path = said["path"].as_str().unwrap();
    assert!(
        path.contains("/exports/") && path.ends_with(".md"),
        "{path}"
    );
    let md = std::fs::read_to_string(path).unwrap();
    // the facts, then the turns in order: PR Watch's prompt, Claude (its calls and results are one turn), you
    let order = [
        "# Fix session: orders #121",
        "https://github.com/acme/orders/pull/121",
        "## pr-watch",
        "Fix the thing",
        "## Claude",
        "**Command**: Look at the tree",
        "```sh\ngit status\n```",
        "**Result**",
        "line 6\n```",
        "_… 3 more lines_",
        "**Read** `src/lib.rs`",
        "It is fixed.",
        "## You",
        "Thanks",
    ];
    let mut from = 0;
    for part in order {
        let at = md[from..]
            .find(part)
            .unwrap_or_else(|| panic!("{part:?} is missing or out of order in:\n{md}"));
        from += at + part.len();
    }
    assert!(
        !md.contains("line 7") && !md.contains("a side chain"),
        "{md}"
    );
    assert_eq!(md.matches("## Claude").count(), 1, "one turn: {md}");
    // an earlier export stays; the file is shown on the computer itself
    let shown = w.s.open_calls();
    assert!(
        shown
            .iter()
            .any(|call| call["what"] == "reveal" && call["path"] == path),
        "{shown:?}"
    );
    // a session Claude Code has no log of has nothing to export
    std::fs::remove_dir_all(w.s.home().join(".claude/projects")).unwrap();
    let none = server.api("POST", "/api/terminal/export", &ask);
    assert_eq!(none.code, 404, "{}", none.body);
    assert!(none.body.contains("nothing to export"), "{}", none.body);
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
fn a_card_gives_the_time_its_pr_was_opened_beside_its_last_activity() {
    let s = Sandbox::new(PRW);
    s.config(r#"{"me": "me", "check_interval": 0, "repos": [{"repo": "acme/orders", "name": "orders"}]}"#);
    let opened = json!({"createdAt": "2026-11-03T08:00:00Z"});
    common::ghworld::open_prs(&s, &[(201, node(201, "ann", "Fix a thing", opened))]);
    check_once(&s);
    let server = serve(&s, &[]);
    let card = get(&server, "/api/status")["repos"][0]["prs"][0].clone();
    assert_eq!(card["createdAt"], "2026-11-03T08:00:00Z", "{card}");
    assert!(
        card["activeAt"].is_string(),
        "its last activity stays: {card}"
    );
}

#[test]
fn a_message_keeps_the_files_sent_with_it_where_the_session_can_read_them() {
    use common::chatworld::{open, serve_at};
    use common::ticketworld::{post, setup, ticket, T0};
    let (w, _jira) = setup(&[ticket("API-5121", "Add the void flag to orders")]);
    let server = serve_at(&w, "att", T0);
    let id = open(&server, "New ticket", json!({"about": "a retry flag"}));
    // base64 of "hello log", of "start\nTOKEN=Zx81QpLm92Ab\nend" and of a PNG header with a secret-looking word
    let files = json!([{"name": "run.log", "b64": "aGVsbG8gbG9n"},
        {"name": "server.log", "b64": "c3RhcnQKVE9LRU49Wng4MVFwTG05MkFiCmVuZA=="},
        {"name": "shot.png", "b64": "iVBORw0KGgpUT0tFTj1aeDgxUXBMbTkyQWI="}]);
    let texts = json!([{"name": "Jira comments", "text": "long text"}]);
    let sent = post(
        &server,
        "/api/chat/send",
        &json!({"id": id, "text": "see the log", "files": files, "texts": texts}),
    );
    assert_eq!(sent["ok"], true, "{sent}");
    let mine = sent["messages"]
        .as_array()
        .unwrap()
        .iter()
        .find(|one| one["who"] == "you")
        .unwrap()
        .clone();
    let kept = mine["fields"]["attachments"].as_array().unwrap().clone();
    let names: Vec<&str> = kept.iter().filter_map(|one| one["name"].as_str()).collect();
    assert_eq!(
        names,
        ["Jira comments", "run.log", "server.log", "shot.png"],
        "{mine}"
    );
    let read = |at: usize| std::fs::read(kept[at]["path"].as_str().unwrap()).unwrap();
    let place = format!("chats/{id}/attach/{}", mine["n"]);
    assert!(
        kept[0]["path"]
            .as_str()
            .unwrap()
            .ends_with(&format!("{place}.txt")),
        "{mine}"
    );
    assert!(
        kept[1]["path"]
            .as_str()
            .unwrap()
            .ends_with(&format!("{place}.log")),
        "{mine}"
    );
    assert!(
        kept[2]["path"]
            .as_str()
            .unwrap()
            .ends_with(&format!("{place}-2.log")),
        "{mine}"
    );
    assert_eq!(read(0), b"long text");
    assert_eq!(read(1), b"hello log");
    // a secret is cut from a text file, and a picture stays as it came
    let cut = String::from_utf8(read(2)).unwrap();
    assert!(
        cut.starts_with("start\n") && cut.ends_with("\nend") && !cut.contains("Zx81QpLm92Ab"),
        "{cut}"
    );
    assert_eq!(read(3), b"\x89PNG\r\n\x1a\nTOKEN=Zx81QpLm92Ab");
    let said = sent["messages"].to_string();
    assert_eq!(
        said.matches("Cut from what the session reads").count(),
        1,
        "{said}"
    );
    // the session is told each file by its name and where it is
    let told = |text: &str| {
        w.log("att").exists()
            && std::fs::read_to_string(w.log("att"))
                .unwrap()
                .contains(text)
    };
    for one in &kept {
        let line = format!(
            "[{}: {}]",
            one["name"].as_str().unwrap(),
            one["path"].as_str().unwrap()
        );
        assert!(
            common::wait(|| told(&line)),
            "the session was not told {line}"
        );
    }
}

#[test]
fn your_own_claude_sessions_are_listed_with_their_folder_and_name() {
    let w = common::World::new(CONFIG);
    let folder = w.folder("orders-121");
    let listed = w.s.home().join(".claude/sessions");
    std::fs::create_dir_all(&listed).unwrap();
    // a live process (this test's own) for the session of yours; PR Watch's own session, a headless run and a process
    // that is gone are not yours
    let pid = std::process::id();
    let file = |pid: u32, session: &str, name: &str, more: Value| {
        let mut one = json!({"pid": pid, "sessionId": session, "name": name, "cwd": folder,
            "status": "idle", "startedAt": 1_793_000_000_000u64, "updatedAt": 1_793_000_100_000u64});
        one.as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        std::fs::write(
            listed.join(format!("{pid}-{session}.json")),
            one.to_string(),
        )
        .unwrap();
    };
    file(pid, "abc-1", "API-5121 void flag", json!({}));
    file(
        pid,
        "abc-2",
        "a headless run",
        json!({"entrypoint": "sdk-cli"}),
    );
    file(4_000_000, "abc-3", "a process that is gone", json!({}));
    let started = w.start(
        "a",
        "fix",
        &[
            "--repo",
            "orders",
            "--pr",
            "121",
            "--ticket",
            "API-1",
            "--folder",
            folder.to_str().unwrap(),
        ],
    );
    let own = w.session(started["id"].as_str().unwrap()).unwrap()["claude"]
        .as_str()
        .unwrap()
        .to_string();
    file(pid, &own, "PR Watch's own session", json!({}));
    let server = serve(&w.s, &[]);
    let sheet = server
        .get(&format!("/api/sessions?t={}", server.token))
        .json();
    let yours: Vec<&Value> = sheet["rows"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|row| row["kind"] == "yours")
        .collect();
    assert_eq!(yours.len(), 1, "only the session you opened: {sheet}");
    let row = yours[0];
    assert_eq!(row["job"], "your session", "{row}");
    assert_eq!(row["session"], "abc-1", "{row}");
    let shown = row["own"].as_str().unwrap();
    assert!(
        shown.contains("API-5121 void flag") && shown.contains("orders-121"),
        "{shown}"
    );
    assert_eq!(row["state"], "open", "idle: it waits for you");
    assert_eq!(
        sheet["live"], 1,
        "your session is not one of PR Watch's: {sheet}"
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
