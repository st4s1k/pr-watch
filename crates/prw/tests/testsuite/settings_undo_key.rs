//! Two pieces of the Settings page that read the server's markup and need no browser (the maintainer, 2026-11-05):
//! the key of the Effective settings and Undo last save's list.
use crate::common;

use common::server::Server;
use common::PRW;
use serde_json::{json, Value};
use testkit::Sandbox;

const CONFIG: &str = r#"{"me": "me", "repos": [{"repo": "acme/api", "name": "api"}, {"repo": "acme/web", "name": "web"}],
 "groups": {"mobile": ["bo", "bea"]}, "check_interval": 300,
 "rules": [{"repo": "web", "review_level": "none"}, {"group": "mobile", "review_level": "full", "auto_approve": true}, {"author": "bo", "review_level": "comments"}]}"#;

/// gh reads the watched repos and says who you are, so a save passes its checks.
fn world(s: &Sandbox) {
    let repo = |name: &str| json!({"args": ["api", format!("repos/acme/{name}")], "stdout": "{\"n\": \"x\"}"});
    s.world(
        &json!({"answers": [{"args": ["api", "user"], "stdout": "me\n"}, repo("api"), repo("web")]}).to_string(),
    );
}

fn started() -> (Sandbox, Server) {
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    world(&s);
    let server = Server::start(&s, &[]);
    (s, server)
}

#[test]
fn the_key_of_the_effective_settings_lists_only_when_you_ask_where_a_cell_says_it() {
    let key = |config: &str| {
        let s = Sandbox::new(PRW);
        s.config(config);
        world(&s);
        let server = Server::start(&s, &[]);
        let html = server.page("/settings/repos").body;
        let key = html
            .split("class=\"g-key\"")
            .nth(1)
            .expect("the key is drawn");
        key.split("</div>").next().unwrap().to_string()
    };
    assert!(
        !key(CONFIG).contains("Only when you ask"),
        "no cell says it"
    );
    // api's Auto review switch is off: its cells say Only when you ask
    let off = CONFIG.replace(
        r#"{"repo": "acme/api", "name": "api"}"#,
        r#"{"repo": "acme/api", "name": "api", "auto_review": false}"#,
    );
    let key = key(&off);
    assert!(key.contains("Only when you ask"), "a cell says it: {key}");
    assert_eq!(key.matches("Only when you ask").count(), 1, "{key}");
}

#[test]
fn undo_last_save_lists_what_it_changes_back_and_asks_with_a_red_button() {
    let (s, server) = started();
    // nothing earlier to go back to: greyed, with why, no list
    let none = server.page("/settings/checking").body;
    assert!(
        none.contains("id=\"undo-checking\" disabled title=\"No earlier save to go back to.\""),
        "{none}"
    );
    let list = server.page("/settings/checking/undo");
    assert_eq!(list.code, 200, "{}", list.body);
    assert!(
        !list.body.contains("Undo these changes"),
        "a dialog that lists nothing is never shown: {}",
        list.body
    );
    // a save, then the list
    let origin = format!("http://127.0.0.1:{}", server.port);
    let saved = server.ask(
        "POST",
        &format!("/settings/checking/save?t={}", server.token),
        &[
            ("Origin", origin.as_str()),
            ("HX-Request", "true"),
            ("Content-Type", "application/x-www-form-urlencoded"),
        ],
        "find=&check_interval=900",
    );
    assert!(saved.body.contains("Saved."), "{}", saved.body);
    let page = server.page("/settings/checking").body;
    assert!(
        page.contains("hx-get=\"/settings/checking/undo?t="),
        "the button asks for the list first: {page}"
    );
    assert!(!page.contains("hx-confirm"), "no plain confirm: {page}");
    let list = server.page("/settings/checking/undo");
    let body = list.body;
    for needed in [
        "Undo the last save?",
        "Only these change:",
        "<b>Checking · Check PRs every</b>: 15 min → 5 min",
        "<code class=\"ukey\">check_interval</code>",
        "class=\"danger\"",
        "Undo these changes",
        "name=\"mark\"",
    ] {
        assert!(body.contains(needed), "{needed}: {body}");
    }
    assert!(
        !body.contains("Notifications"),
        "only what differs is listed: {body}"
    );
    let mark = body
        .split("name=\"mark\" value=\"")
        .nth(1)
        .unwrap()
        .split('"')
        .next()
        .unwrap()
        .to_string();
    // the file moves on after the list was shown: nothing is put back
    let config = s.state().join("config.json");
    let mut now: Value = serde_json::from_str(&std::fs::read_to_string(&config).unwrap()).unwrap();
    now["check_interval"] = json!(1800);
    std::fs::write(&config, now.to_string()).unwrap();
    let refused = server.ask(
        "POST",
        &format!("/settings/checking/undo?t={}&mark={mark}", server.token),
        &[
            ("Origin", origin.as_str()),
            ("HX-Request", "true"),
            ("Content-Type", "application/x-www-form-urlencoded"),
        ],
        "",
    );
    assert!(
        refused.body.contains("Settings changed since Undo opened"),
        "{}",
        refused.body
    );
    assert_eq!(
        serde_json::from_str::<Value>(&std::fs::read_to_string(&config).unwrap()).unwrap()
            ["check_interval"],
        1800
    );
}
