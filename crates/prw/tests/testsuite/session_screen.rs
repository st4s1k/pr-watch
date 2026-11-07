//! The page watches a session, part 1, end to end: `prw serve` answers a session's screen card (the host's screen as
//! HTML with its colors and styles, refreshed by htmx every 2 s), an ended session's card shows its last screen
//! greyed, and the phone's address gets the card and no way to type. The program in the host is the testkit's fake tty.
use crate::common::browser;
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
fn the_card_draws_every_color_and_style_of_the_screen() {
    let s = Sandbox::new(env!("CARGO_BIN_EXE_prw"));
    host(&s, ID);
    let _cleanup = Cleanup(&s);
    let server = Server::start(&s, &[]);
    card_with(&server, ID, "ready");
    s.prw(&["send", ID, "paint"]);
    let html = card_with(&server, ID, "inverse");

    // the 16 colors, as classes the dashboard's tokens give a color to
    assert!(html.contains(r#"<span class="fg1">red</span>"#), "{html}");
    assert!(html.contains(r#"<span class="fg10">bright-green</span>"#));
    assert!(html.contains(r#"<span class="bg4">blue-ground</span>"#));
    // the 256 colors and RGB, as their own value
    assert!(html.contains(r##"<span style="color:#ff8700">orange256</span>"##));
    assert!(html.contains(r##"<span style="color:#010203">rgb</span>"##));
    assert!(html.contains(r##"<span style="background:#faf0e6">rgb-ground</span>"##));
    // the styles
    assert!(html.contains(r#"<span class="bold">bold</span>"#));
    assert!(html.contains(r#"<span class="dim">dim</span>"#));
    assert!(html.contains(r#"<span class="italic">italic</span>"#));
    assert!(html.contains(r#"<span class="under">under</span>"#));
    // inverse swaps the two sides, the default ones included
    assert!(html.contains(r#"<span class="fg-ground bg-text">inverse</span>"#));
    assert!(html.contains(r#"<span class="fg-ground bg1 bold">red-inverse</span>"#));
    // text is text, never markup
    s.prw(&["send", ID, "<b>&</b>"]);
    let html = card_with(&server, ID, "got: ");
    assert!(
        html.contains("got: &lt;b&gt;&amp;&lt;&#x2f;b&gt;"),
        "escaped: {html}"
    );
}

#[test]
fn the_card_asks_for_itself_again_every_two_seconds_and_shows_the_new_lines() {
    let s = Sandbox::new(env!("CARGO_BIN_EXE_prw"));
    host(&s, ID);
    let _cleanup = Cleanup(&s);
    let server = Server::start(&s, &[]);
    let first = card_with(&server, ID, "ready");
    assert!(first.contains(&format!(
        r#"hx-get="/session/{ID}/screen?t={}""#,
        server.token
    )));
    assert!(first.contains(r#"hx-trigger="every 2s [!document.hidden]""#));
    assert!(first.contains(r#"hx-swap="outerHTML""#));
    assert!(!first.contains("got: hello"));

    s.prw(&["send", ID, "hello"]);
    let next = card_with(&server, ID, "got: hello");
    assert!(next.contains("ready"), "the earlier lines stay: {next}");
}

#[test]
fn an_ended_session_shows_its_last_screen_greyed() {
    let s = Sandbox::new(env!("CARGO_BIN_EXE_prw"));
    host(&s, ID);
    let _cleanup = Cleanup(&s);
    let server = Server::start(&s, &[]);
    card_with(&server, ID, "ready");
    s.prw(&["send", ID, "hello"]);
    let live = card_with(&server, ID, "got: hello");
    assert!(live.contains(r#"class="screen""#) && !live.contains("last screen"));

    s.prw(&["send", ID, "quit"]);
    let ended = card_with(&server, ID, "last screen");
    assert!(ended.contains(r#"class="screen ended""#), "{ended}");
    assert!(ended.contains("Ended "), "when it ended: {ended}");
    assert!(ended.contains("got: hello"), "its last lines: {ended}");
    assert!(
        !ended.contains("hx-trigger"),
        "an ended screen is not asked again"
    );

    // the file stays after the host is gone, so a later ask still shows it
    assert!(card(&server, ID).body.contains("last screen"));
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

#[test]
fn in_the_browser_the_card_shows_the_lines_the_colors_and_the_new_lines() {
    let s = Sandbox::new(env!("CARGO_BIN_EXE_prw"));
    host(&s, ID);
    let _cleanup = Cleanup(&s);
    let server = Server::start(&s, &[]);
    card_with(&server, ID, "ready");
    s.prw(&["send", ID, "paint"]);
    let before = card_with(&server, ID, "inverse");
    s.prw(&["send", ID, "later"]);
    let after = card_with(&server, ID, "got: later");

    let script = format!(
        r#"const before = {before}, after = {after};
  const holder = document.createElement('div'); holder.id = 'holder';
  holder.innerHTML = before; document.body.append(holder);
  const css = el => getComputedStyle(el);
  const word = text => [...holder.querySelectorAll('span')].find(el => el.textContent === text);
  const root = css(document.documentElement);
  const redToken = root.getPropertyValue('--red').trim();
  const out = {{
    lines: holder.querySelector('pre').innerText.split('\n').slice(0, 5),
    red: css(word('red')).color, orange: css(word('orange256')).color, bold: css(word('bold')).fontWeight,
    italic: css(word('italic')).fontStyle, under: css(word('under')).textDecorationLine.includes('underline'),
    rgbGround: css(word('rgb-ground')).backgroundColor, scrolls: css(holder.querySelector('.screen')).overflowX,
    token: redToken, hasLater: holder.innerText.includes('got: later'),
  }};
  const probe = document.createElement('span'); probe.style.color = redToken; document.body.append(probe);
  out.redIsTheToken = out.red === css(probe).color;
  holder.firstElementChild.outerHTML = after;       // what htmx does with the next card
  out.nowHasLater = holder.innerText.includes('got: later');
  return out;"#,
        before = serde_json::to_string(&before)
            .unwrap()
            .replace("</", "<\\/"),
        after = serde_json::to_string(&after).unwrap().replace("</", "<\\/"),
    );
    let Some(got) = browser::run(&server, "/settings/checking", &script) else {
        return;
    };
    assert!(
        got["lines"].to_string().contains("red bright-green"),
        "the lines: {got}"
    );
    assert_eq!(
        got["redIsTheToken"], true,
        "the 16 colors are the tokens: {got}"
    );
    assert_eq!(got["orange"], "rgb(255, 135, 0)");
    assert_eq!(got["rgbGround"], "rgb(250, 240, 230)");
    assert_eq!(got["italic"], "italic");
    assert_eq!(got["under"], true);
    assert!(
        matches!(got["bold"].as_str(), Some("700" | "bold")),
        "bold: {got}"
    );
    assert_eq!(got["scrolls"], "auto", "a narrow window scrolls sideways");
    assert_eq!(got["hasLater"], false, "before the change");
    assert_eq!(got["nowHasLater"], true, "after the next card");
}
