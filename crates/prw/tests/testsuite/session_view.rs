//! The page watches a session, part 2 (sessionlink.js, sessionview.js, sessions.js's rows, sidechat.js's pane): the one session link (`ui/sessionlink/`) opens the one viewer
//! (`ui/sessionview/`) in the side column where the chat opens, a bottom sheet under 820 px; the Sessions sheet's rows
//! are links; the page loads htmx for the card's refresh. The page is a local file in the test's Chrome, so the page's
//! own requests are stood in for with what the server answers to the same asks.
use crate::common::browser;
use crate::common::server::Server;
use crate::common::wait;

use serde_json::json;
use testkit::Sandbox;

const LIVE: &str = "t1";
const OVER: &str = "t2";

fn host(s: &Sandbox, id: &str) {
    let tty = s.fake("fake-tty");
    let started = s.prw(&["host", id, "--job", "fix", "--", tty.to_str().unwrap()]);
    assert_eq!(started.code, 0, "{}", started.err);
}

/// The card once its screen shows `word`.
fn card_with(server: &Server, id: &str, word: &str) -> String {
    let path = format!("/session/{id}/screen?t={}", server.token);
    let mut last = String::new();
    assert!(
        wait(|| {
            last = server.ask("GET", &path, &[("HX-Request", "true")], "").body;
            last.contains(word)
        }),
        "no {word:?} in the card: {last}"
    );
    last
}

/// Ends the sessions' programs when a failing test leaves them behind.
struct Cleanup<'a>(&'a Sandbox);

impl Drop for Cleanup<'_> {
    fn drop(&mut self) {
        self.0.prw(&["send", LIVE, "quit"]);
        self.0.prw(&["send", OVER, "quit"]);
    }
}

/// What the page asks the server for, answered as the server answers it.
const STAND_IN: &str = r#"
  const real = window.fetch.bind(window);
  window.fetch = async (url, options = {}) => {
    const path = String(url).split('?')[0], card = path.match(/\/session\/([^/]+)\/screen$/);
    if (path.endsWith('/api/sessions')) return Response.json(SHEET);
    if (card) return new Response(CARDS[card[1]] || NONE, {status: CARDS[card[1]] ? 200 : 404, headers: {'Content-Type': 'text/html'}});
    return real(url, options);
  };
  const until = async (test, what) => { for (let i = 0; i < 100; i++) { const got = test(); if (got) return got; await sleep(30); } throw new Error('no ' + what); };
  const view = () => document.getElementById('sessionView');
  const grid = document.querySelector('.grid');
"#;

const OPEN: &str = r#"
  const out = {};
  sessionSheet.open();
  await until(() => document.querySelector('#sesList .srow'), 'row');
  const link = document.querySelector('#sesList .srow [data-session-view="t1"]');
  out.linkClass = link && link.className;
  out.rowName = link && link.closest('.sname').textContent;
  link.click();
  await until(() => view() && view().querySelector('.screen'), 'screen');
  out.sheetOpen = document.getElementById('sessionsPanel').classList.contains('open');
  out.hidden = view().hidden;
  out.viewing = grid.classList.contains('viewing');
  out.sideShown = getComputedStyle(document.querySelector('.grid > .side')).display !== 'none';
  out.head = view().querySelector('.svhead').innerText.replace(/\s+/g, ' ').trim();
  out.foot = view().querySelector('.svfoot').innerText.trim();
  out.text = view().querySelector('pre').innerText;
  out.typing = view().querySelectorAll('input, textarea, [contenteditable]').length;
  out.loaded = [...document.scripts].some(s => /vendor\/htmx\.js/.test(s.src));
  out.placed = getComputedStyle(view()).position;

  // another session's link switches the viewer to it; an ended one is greyed and says so
  const other = document.createElement('a');
  other.className = 'seslink'; other.dataset.sessionView = 't2'; other.innerHTML = '<span class="slname">Old one</span>';
  document.body.append(other);
  other.click();
  await until(() => view().querySelector('.screen.ended'), 'ended screen');
  out.endedHead = view().querySelector('.svhead').innerText.replace(/\s+/g, ' ').trim();
  out.endedFoot = view().querySelector('.svfoot').innerText.trim();
  out.endedText = view().querySelector('.screen-note').textContent;
  out.endedGrey = getComputedStyle(view().querySelector('.screen-text')).opacity;
  out.stillOne = document.querySelectorAll('#sessionView').length;

  // a session with no screen says so
  const none = document.createElement('a');
  none.className = 'seslink'; none.dataset.sessionView = 'zz'; none.innerHTML = '<span class="slname">Nothing</span>';
  document.body.append(none); none.click();
  await until(() => view().querySelector('.screen.none'), 'no screen');
  out.none = view().querySelector('.screen.none').textContent;

  // × closes it, and so does Escape
  view().querySelector('.svx').click();
  out.closedByX = view().hidden && !grid.classList.contains('viewing');
  const mine = document.createElement('a');
  mine.className = 'seslink'; mine.dataset.sessionView = 't1'; mine.innerHTML = '<span class="slname">One</span>';
  document.body.append(mine);
  mine.click(); await until(() => !view().hidden, 'reopened');
  press(document.body, 'Escape');
  out.closedByEsc = view().hidden && !grid.classList.contains('viewing');
  mine.click(); await until(() => !view().hidden, 'reopened again');
  mine.click();                                          // the same link again closes it, as the chat's button does
  out.closedBySame = view().hidden;
  return out;
"#;

fn setup() -> (Sandbox, Server, String) {
    let s = Sandbox::new(env!("CARGO_BIN_EXE_prw"));
    host(&s, LIVE);
    host(&s, OVER);
    let server = Server::start(&s, &[]);
    let live = card_with(&server, LIVE, "ready");
    s.prw(&["send", OVER, "hello"]);
    card_with(&server, OVER, "got: hello");
    s.prw(&["send", OVER, "quit"]);
    let over = card_with(&server, OVER, "last screen");
    let sheet = browser::body_of(server.api("GET", "/api/sessions", &json!({})));
    let esc = |text: &str| serde_json::to_string(text).unwrap().replace("</", "<\\/");
    let none = server
        .ask(
            "GET",
            &format!("/session/zz/screen?t={}", server.token),
            &[("HX-Request", "true")],
            "",
        )
        .body;
    let script = format!(
        "const SHEET = {sheet}, CARDS = {{{LIVE:?}: {live}, {OVER:?}: {over}}}, NONE = {none};{STAND_IN}",
        live = esc(&live),
        over = esc(&over),
        none = esc(&none),
    );
    (s, server, script)
}

#[test]
fn the_sessions_sheets_rows_open_the_viewer_in_the_side_column() {
    let (s, server, stand_in) = setup();
    let _cleanup = Cleanup(&s);
    let Some(got) = browser::run(&server, "/", &format!("{stand_in}{OPEN}")) else {
        return;
    };
    assert_eq!(
        got["linkClass"], "seslink",
        "the row's name is the one part: {got}"
    );
    assert!(
        got["rowName"].as_str().unwrap_or("").contains(LIVE),
        "{got}"
    );
    assert_eq!(
        got["sheetOpen"], false,
        "the sheet gives way to the viewer: {got}"
    );
    assert_eq!(got["hidden"], false);
    assert_eq!(
        got["viewing"], true,
        "the side column's place is the viewer's"
    );
    assert_eq!(got["sideShown"], false);
    assert_eq!(got["placed"], "sticky", "beside the card, like the chat");
    assert!(
        got["head"].as_str().unwrap().contains("View only · live"),
        "{got}"
    );
    assert!(got["head"].as_str().unwrap().contains(LIVE), "{got}");
    assert_eq!(got["foot"], "Keys are not sent. Every 2 s while open.");
    assert!(
        got["text"].as_str().unwrap().contains("ready"),
        "its screen: {got}"
    );
    assert_eq!(got["typing"], 0, "no typing in the page");
    assert_eq!(got["loaded"], true, "the page loads htmx");
}

#[test]
fn another_link_switches_it_an_ended_session_is_greyed_and_x_and_esc_close_it() {
    let (s, server, stand_in) = setup();
    let _cleanup = Cleanup(&s);
    let Some(got) = browser::run(&server, "/", &format!("{stand_in}{OPEN}")) else {
        return;
    };
    assert!(
        got["endedHead"].as_str().unwrap().contains("Old one"),
        "{got}"
    );
    assert!(
        got["endedHead"]
            .as_str()
            .unwrap()
            .contains("View only · ended"),
        "{got}"
    );
    assert!(
        got["endedFoot"].as_str().unwrap().contains("last screen"),
        "{got}"
    );
    assert!(
        got["endedText"].as_str().unwrap().contains("Ended "),
        "{got}"
    );
    assert_eq!(got["endedGrey"], "0.55", "the last screen is greyed");
    assert_eq!(got["stillOne"], 1, "one viewer for the whole page");
    assert_eq!(got["none"], "No screen for this session.");
    assert_eq!(got["closedByX"], true, "{got}");
    assert_eq!(got["closedByEsc"], true, "{got}");
    assert_eq!(got["closedBySame"], true, "{got}");
}

#[test]
fn under_820_px_the_viewer_is_a_bottom_sheet() {
    let (s, server, stand_in) = setup();
    let _cleanup = Cleanup(&s);
    let script = format!(
        r#"{stand_in}
  const link = document.createElement('a');
  link.className = 'seslink'; link.dataset.sessionView = 't1'; link.innerHTML = '<span class="slname">One</span>';
  document.body.append(link); link.click();
  await until(() => view() && view().querySelector('.screen'), 'screen');
  const css = getComputedStyle(view()), box = view().getBoundingClientRect();
  return {{position: css.position, sheet: document.body.classList.contains('viewsheet'),
    bottom: Math.round(box.bottom), height: innerHeight, wide: Math.round(box.width), room: innerWidth,
    sideways: getComputedStyle(view().querySelector('.screen')).overflowX}};"#
    );
    let Some(got) = browser::run_at(&server, "/", 700, &script) else {
        return;
    };
    assert_eq!(got["position"], "fixed", "{got}");
    assert_eq!(got["sheet"], true, "the page makes room above it: {got}");
    assert_eq!(got["bottom"], got["height"], "it sits at the bottom: {got}");
    assert_eq!(got["wide"], got["room"], "the whole width: {got}");
    assert_eq!(
        got["sideways"], "auto",
        "the screen scrolls sideways: {got}"
    );
}

#[test]
fn the_page_loads_htmx_from_its_own_address_for_the_viewer() {
    let s = Sandbox::new(env!("CARGO_BIN_EXE_prw"));
    let server = Server::start(&s, &[]);
    let page = server.page("/");
    assert!(page.body.contains("/vendor/htmx.js"), "the page names htmx");
    let script = server.api("GET", "/vendor/htmx.js", &json!({}));
    assert_eq!(script.code, 200);
    assert!(
        script
            .head
            .to_ascii_lowercase()
            .contains("content-type: text/javascript"),
        "{}",
        script.head
    );
    assert!(script.body.contains("htmx"), "the vendored file");
}
