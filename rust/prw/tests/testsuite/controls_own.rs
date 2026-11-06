//! The controls the list (`dev/notes/controls-list.md`) once covered only by the check that `prw serve` answers them
//! (the switch, part 7): Wait for someone, the Jira comments of a story, Stop and End chat session, take a link off a
//! new ticket, the rules' check, Restore built-in presets and the Logs folder. `prw` runs as a program in the
//! sandbox; each press is made as the page makes it and read back from the page's own addresses. They cover what
//! the code already did, so none of them could fail first.
use crate::common;

use std::fs;

use common::chatworld::{chat, get, jira_with_create, open, serve_at, story};
use common::ghworld::{mine, open_prs};
use common::gitworld::{remote, BRANCH};
use common::server::Server;
use common::ticketworld::{check, post, say, setup, ticket, world_of, T0};
use common::{wait, World, PRW};
use serde_json::{json, Value};
use testkit::Sandbox;

const CONFIG: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}],
    "check_interval": 0, "auto_merge": {"on": true}}"#;

#[test]
fn wait_for_someone_holds_the_pr_and_says_who() {
    let w = World::new(CONFIG);
    let remote = remote(&w.s);
    open_prs(&w.s, &[mine(167, (&remote.head, BRANCH, "main"), "clean")]);
    assert_eq!(w.s.prw(&["check", "--once"]).code, 0);
    let server = Server::start(&w.s, &[]);
    let set = |body: Value| server.api("POST", "/api/waits/set", &body);

    let held = set(
        json!({"repo": "orders", "pr": 167, "who": "Lena", "what": "which markets count as void?", "story": true}),
    );
    assert_eq!(held.code, 200, "{}", held.body);
    assert_eq!(held.json()["ok"], true);
    let card = w.s.prw(&["cards", "--json"]).json();
    assert_eq!(card["cards"][0]["wait"]["mark"]["who"], "Lena");
    assert_eq!(card["cards"][0]["merge"]["text"], "held: waits for Lena");

    // nobody named, or no PR: refused, the mark stays
    for bad in [
        json!({"repo": "orders", "pr": 167}),
        json!({"repo": "orders", "who": "Lena"}),
    ] {
        let refused = set(bad);
        assert_eq!(refused.code, 400, "{}", refused.body);
        assert_eq!(refused.json()["ok"], false);
    }
    let card = w.s.prw(&["cards", "--json"]).json();
    assert_eq!(card["cards"][0]["wait"]["mark"]["who"], "Lena");
}

#[test]
fn a_stories_comments_are_listed_oldest_first_with_their_link() {
    let mut routes = common::jiraworld::base(&[ticket("API-1", "Add the thing")]);
    routes.push((
        "GET /rest/api/3/issue/API-1/comment?startAt=0&maxResults=100&orderBy=-created".into(),
        json!({"total": 2, "comments": [
            {"id": "8", "created": "2026-10-28T10:00:00.000+0000", "author": {"displayName": "Lena"}, "body": "second"},
            {"id": "7", "created": "2026-10-28T09:00:00.000+0000", "author": {"displayName": "Bo"}, "body": "first"}]})
        .to_string(),
    ));
    for _ in 0..common::ticketworld::CHECKS {
        routes.extend([
            (
                common::jiraworld::SEARCH.into(),
                common::jiraworld::page(&[ticket("API-1", "Add the thing")]),
            ),
            (
                common::jiraworld::SEARCH.into(),
                common::jiraworld::page(&[]),
            ),
        ]);
    }
    let jira = common::jiraworld::start(&routes);
    let w = world_of(&jira, &[("acme/orders", "orders")]);
    let _remote = remote(&w.s);
    check(&w, T0);
    let server = Server::start(&w.s, &[]);

    let listed = get(&server, "/api/tickets/comments?key=API-1");
    assert_eq!(listed["ok"], true, "{listed}");
    let rows = listed["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 2, "{listed}");
    assert_eq!(
        (rows[0]["who"].as_str(), rows[0]["id"].as_str()),
        (Some("Bo"), Some("7"))
    );
    assert_eq!(rows[1]["who"], "Lena");
    assert!(
        rows[0]["url"]
            .as_str()
            .unwrap()
            .ends_with("/browse/API-1?focusedCommentId=7"),
        "{listed}"
    );
    let bad = server.api("GET", "/api/tickets/comments?key=nope", &json!({}));
    assert_eq!(bad.code, 400, "{}", bad.body);
}

#[test]
fn stop_ends_a_chats_session_and_end_chat_session_ends_the_chat_with_its_thread_kept() {
    let (w, _jira) = setup(&[ticket("API-5121", "Add the void flag to orders")]);
    let server = serve_at(&w, "chat", T0);
    let id = open(&server, "New ticket", json!({"about": "a retry flag"}));
    let session = format!("chat-{id}");
    assert!(wait(|| w.session(&session).is_some()), "its own session");

    let stopped = post(&server, "/api/chat/stop", &json!({"id": id}));
    assert_eq!(stopped["ok"], true, "{stopped}");
    assert_eq!(stopped["chat"]["state"], "stopped");
    assert_eq!(w.state_of(&session), "ended");
    let kept = chat(&server, &id);
    assert!(
        kept["messages"]
            .as_array()
            .unwrap()
            .iter()
            .any(|one| one["text"]
                .as_str()
                .is_some_and(|text| text.starts_with("Its session stopped"))),
        "{kept}"
    );

    let closed = post(&server, "/api/chat/close", &json!({"id": id}));
    assert_eq!(closed["ok"], true, "{closed}");
    assert_eq!(closed["chat"]["state"], "ended");
    assert!(!chat(&server, &id)["messages"]
        .as_array()
        .unwrap()
        .is_empty());
    let again = post(&server, "/api/chat/close", &json!({"id": id}));
    assert_eq!(again["ok"], true, "closing twice is fine");

    let nobody = server.api("POST", "/api/chat/stop", &json!({"id": "ffffffff"}));
    assert_eq!(nobody.json()["ok"], false, "{}", nobody.body);
    server.stop();
}

#[test]
fn a_link_on_the_new_ticket_can_be_taken_off() {
    let mine = [story("API-5121", "Add the void flag to orders")];
    let jira = jira_with_create(&mine);
    let w = world_of(&jira, &[("acme/orders", "orders")]);
    let _remote = remote(&w.s);
    check(&w, T0);
    let server = serve_at(&w, "nt", T0);
    let id = open(&server, "New ticket", json!({"about": "retry"}));
    let session = format!("chat-{id}");
    let linked = say(
        &w,
        (&session, "nt"),
        &["ticket-draft", &id, "set", "link=blocks API-5121"],
    );
    assert_eq!(linked.code, 0, "{}{}", linked.out, linked.err);
    let links =
        |server: &Server| get(server, &format!("/api/newticket/draft?chat={id}"))["links"].clone();
    assert_eq!(
        links(&server).as_array().map(Vec::len),
        Some(1),
        "{}",
        links(&server)
    );

    let off = post(
        &server,
        "/api/newticket/unlink",
        &json!({"chat": id, "key": "API-5121"}),
    );
    assert_eq!(off["ok"], true, "{off}");
    assert_eq!(links(&server), json!([]));
    let gone = server.api(
        "POST",
        "/api/newticket/unlink",
        &json!({"chat": id, "key": "API-5121"}),
    );
    assert_eq!(
        gone.json()["ok"],
        false,
        "a link that is not there: {}",
        gone.body
    );
    let odd = server.api(
        "POST",
        "/api/newticket/unlink",
        &json!({"chat": id, "key": "not a key"}),
    );
    assert_eq!(odd.json()["ok"], false, "{}", odd.body);
    server.stop();
}

#[test]
fn the_rules_check_reads_the_form_and_names_a_wrong_rule() {
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    let server = Server::start(&s, &[]);
    let repos = json!([{"repo": "acme/orders", "name": "orders"}]);

    let fine = server.api(
        "POST",
        "/api/rules/check",
        &json!({"config": {"repos": repos, "rules": [{"repo": "orders", "review_level": "none"}]}}),
    );
    assert_eq!(fine.code, 200, "{}", fine.body);
    assert_eq!(fine.json()["ok"], true);
    assert_eq!(fine.json()["problem"], Value::Null, "{}", fine.body);

    let wrong = server.api(
        "POST",
        "/api/rules/check",
        &json!({"config": {"repos": repos, "rules": [{"repo": "orders", "review_level": "sometimes"}]}}),
    );
    assert_eq!(wrong.code, 200, "{}", wrong.body);
    let problem = &wrong.json()["problem"];
    assert!(
        problem["field"].is_string() && problem["text"].is_string(),
        "{}",
        wrong.body
    );

    let nothing = server.api("POST", "/api/rules/check", &json!({}));
    assert_eq!(nothing.code, 400, "{}", nothing.body);
}

#[test]
fn restore_built_in_presets_brings_back_the_ones_you_hid() {
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    let install = s.root().join("install");
    fs::create_dir_all(install.join("presets")).unwrap();
    fs::create_dir_all(install.join("dashboard")).unwrap();
    fs::write(install.join("dashboard/index.html"), "<html></html>").unwrap();
    fs::write(
        install.join("presets/default-presets.json"),
        json!({"org": "acme", "host": "github.com", "presets": [{"title": "Core", "jira_team": "CORE", "repos": [{"repo": "acme/extra", "name": "extra", "blocker": true, "auto_review": true, "evidence": "the team owns it"}], "check_interval": 120}]}).to_string(),
    )
    .unwrap();
    let dir = install.join("dashboard").to_string_lossy().into_owned();
    let server = Server::start(&s, &[("PRW_PAGE_DIR", &dir)]);
    let titles = || -> Vec<String> {
        get(&server, "/api/presets")["presets"]
            .as_array()
            .unwrap()
            .iter()
            .map(|one| one["title"].as_str().unwrap().to_string())
            .collect()
    };
    assert_eq!(titles(), ["Core"]);

    let hidden = post(&server, "/api/presets/delete", &json!({"title": "Core"}));
    assert_eq!(hidden["ok"], true, "{hidden}");
    assert!(titles().is_empty());
    let back = post(&server, "/api/presets/restore", &json!({}));
    assert_eq!(back["ok"], true, "{back}");
    assert_eq!(titles(), ["Core"]);
    server.stop();
}

#[test]
fn the_logs_folder_opens_through_the_systems_opener() {
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    let log = s.home().join("opened.log");
    let server = Server::start(&s, &[("PRW_OPEN_LOG", log.to_str().unwrap())]);
    let said = post(&server, "/api/action", &json!({"action": "reveal-logs"}));
    assert_eq!(said["ok"], true, "{said}");
    let text = fs::read_to_string(&log).expect("the opener was asked");
    let opened: Value = serde_json::from_str(text.lines().next().unwrap()).unwrap();
    assert_eq!(opened["what"], "open");
    assert_eq!(opened["path"], s.state().join("logs").to_str().unwrap());
    server.stop();
}
