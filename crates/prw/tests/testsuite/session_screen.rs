//! The page watches a session, part 1: `prw serve` answers a session's screen card, and the phone's address gets the
//! card and no way to type. The program in the host is the testkit's fake tty.
use crate::common::server::{request, Reply, Server};
use crate::common::wait;

use serde_json::json;
use testkit::Sandbox;

const ID: &str = "t1";

fn host(s: &Sandbox, id: &str) {
    let tty = s.fake("fake-tty");
    let started = s.prw(&["host", id, "--job", "fix", "--", tty.to_str().unwrap()]);
    assert_eq!(started.code, 0, "{}", started.err);
}

/// The card as htmx asks for it (the developing server adds its reload script to anything else).
fn card(server: &Server, id: &str) -> Reply {
    let path = format!("/session/{id}/screen?t={}", server.token);
    server.ask("GET", &path, &[("HX-Request", "true")], "")
}

/// The card once its screen shows `word`.
fn card_with(server: &Server, id: &str, word: &str) -> String {
    let mut last = String::new();
    assert!(
        wait(|| {
            last = card(server, id).body;
            last.contains(word)
        }),
        "no {word:?} in the card: {last}"
    );
    last
}

/// Ends the session's program when a failing test leaves it behind.
struct Cleanup<'a>(&'a Sandbox);

impl Drop for Cleanup<'_> {
    fn drop(&mut self) {
        self.0.prw(&["send", ID, "quit"]);
    }
}

#[test]
fn the_card_shows_the_screens_text_as_text_never_markup() {
    let s = Sandbox::new(env!("CARGO_BIN_EXE_prw"));
    host(&s, ID);
    let _cleanup = Cleanup(&s);
    let server = Server::start(&s, &[]);
    card_with(&server, ID, "ready");
    // text is text, never markup
    s.prw(&["send", ID, "<b>&</b>"]);
    let html = card_with(&server, ID, "got: ");
    assert!(
        html.contains("got: &lt;b&gt;&amp;&lt;&#x2f;b&gt;"),
        "escaped: {html}"
    );
}

#[test]
fn a_session_nothing_knows_has_no_screen() {
    let s = Sandbox::new(env!("CARGO_BIN_EXE_prw"));
    let server = Server::start(&s, &[]);
    let answer = card(&server, "nobody");
    assert_eq!(answer.code, 404, "{}", answer.body);
    assert!(answer.body.contains("No screen for this session."));
    // an id that is not a session's name never reaches the sockets
    assert_eq!(card(&server, "a..b%2Fc").code, 404);
}

#[test]
fn the_phone_gets_the_card_and_no_way_to_type() {
    let s = Sandbox::new(env!("CARGO_BIN_EXE_prw"));
    host(&s, ID);
    let _cleanup = Cleanup(&s);
    let network = s.state().join("network.json");
    std::fs::write(
        &network,
        r#"{"ip": "::1", "cidr": "::1/128", "kind": "Wi-Fi", "local_name": ""}"#,
    )
    .unwrap();
    let net = network.to_string_lossy().into_owned();
    let env = [
        ("PRW_NETWORK", net.as_str()),
        ("PRW_PHONE_CLIENTS", "::1/128"),
        ("PRW_PHONE_EVERY", "0.2"),
    ];
    let server = Server::start(&s, &env);
    let on = server.api("POST", "/api/phone", &json!({"on": true}));
    assert_eq!(on.code, 200, "{}", on.body);

    let to = format!("[::1]:{}", server.port);
    let path = format!("/session/{ID}/screen?t={}", server.token);
    let phone =
        |method: &str, path: &str| request(&to, &to, method, path, &[("HX-Request", "true")], "");
    card_with(&server, ID, "ready");
    let seen = phone("GET", &path);
    assert_eq!(seen.code, 200, "{}", seen.body);
    assert!(seen.body.contains("ready"), "the screen: {}", seen.body);

    // nothing in it takes a key, and no address takes one from the phone
    for typing in [
        "<input",
        "<textarea",
        "contenteditable",
        "hx-post",
        "tabindex",
    ] {
        assert!(!seen.body.contains(typing), "{typing} in the card");
    }
    let post = phone("POST", &path);
    assert_eq!(post.code, 403, "the phone posts nothing: {}", post.body);
    let own = server.api("POST", &format!("/session/{ID}/screen"), &json!({}));
    assert_eq!(own.code, 405, "the card takes no post, even here");
    let open = format!("/api/terminal/open?t={}", server.token);
    assert_eq!(phone("POST", &open).code, 403, "no terminal from the phone");
}
