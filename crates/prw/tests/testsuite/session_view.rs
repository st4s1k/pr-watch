//! The page watches a session, part 2 (sessionlink.js, sessionview.js, sessions.js's rows): the one session link
//! (`ui/sessionlink/`) opens the one viewer (`ui/sessionview/`) in a big dialog over the dimmed page, a bottom sheet
//! under 820 px; the side column and the ticket chat stay; the Sessions sheet's rows are links; the page loads htmx for
//! the card's refresh. The page is a local file in the test's Chrome, so the page's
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
  const until = async (test, what) => { for (let i = 0; i < 650; i++) { const got = test(); if (got) return got; await sleep(30); } throw new Error('no ' + what); };
  const view = () => document.getElementById('sessionView');
  const shut = () => !view() || !view().classList.contains('open');
  const grid = document.querySelector('.grid');
"#;

const OPEN: &str = r#"
  const out = {};
  let closes = 0;                                        // a stand-in for the chat, which loads on the My PRs tab: it must not be closed
  window.sideChat = {close: () => { closes++; }};
  sessionSheet.open();
  await until(() => document.querySelector('#sesList .srow'), 'row');
  const link = document.querySelector('#sesList .srow [data-session-view="t1"]');
  out.linkClass = link && link.className;
  out.rowName = link && link.closest('.sname').textContent;
  link.click();
  await until(() => view() && view().querySelector('.screen'), 'screen');
  out.sheetOpen = document.getElementById('sessionsPanel').classList.contains('open');
  out.open = !shut();
  out.viewing = grid.classList.contains('viewing');
  out.sideShown = getComputedStyle(document.querySelector('.grid > .side')).display !== 'none';
  out.chatClosed = closes;
  const box = view().querySelector('.sview').getBoundingClientRect();
  out.role = view().querySelector('.sview').getAttribute('role');
  out.modal = view().querySelector('.sview').getAttribute('aria-modal');
  out.veil = {position: getComputedStyle(view()).position, dim: getComputedStyle(view()).backgroundColor,
    wide: box.width / innerWidth, high: box.height / innerHeight, centre: Math.abs(box.left + box.width / 2 - innerWidth / 2)};
  out.head = view().querySelector('.svhead').innerText.replace(/\s+/g, ' ').trim();
  out.foot = view().querySelector('.svfoot').innerText.trim();
  out.text = view().querySelector('pre').innerText;
  out.typing = view().querySelectorAll('input, textarea, [contenteditable]').length;
  out.loaded = [...document.scripts].some(s => /vendor\/htmx\.js/.test(s.src));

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

  // × closes it, and so do Escape and a press on the dim area, but not one inside the dialog
  view().querySelector('.svx').click();
  out.closedByX = shut();
  const mine = document.createElement('button');
  mine.type = 'button'; mine.className = 'seslink'; mine.dataset.sessionView = 't1'; mine.innerHTML = '<span class="slname">One</span>';
  document.body.append(mine);
  mine.click(); await until(() => !shut(), 'reopened');
  out.focusIn = view().contains(document.activeElement);
  press(document.body, 'Escape');
  out.closedByEsc = shut();
  out.focusBack = document.activeElement === mine;
  mine.click(); await until(() => !shut(), 'reopened again');
  view().querySelector('.svscreen').click();
  out.stayedInside = !shut();
  view().click();
  out.closedByDim = shut();
  out.focusBackDim = document.activeElement === mine;
  mine.click(); await until(() => !shut(), 'reopened a third time');
  mine.click();                                          // the same link again closes it, as the chat's button does
  out.closedBySame = shut();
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
fn the_sessions_sheets_rows_open_the_viewer_in_a_big_dialog() {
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
    assert_eq!(got["open"], true);
    assert_eq!(
        got["viewing"], false,
        "no grid class: the side column stays"
    );
    assert_eq!(got["sideShown"], true, "the side column stays: {got}");
    assert_eq!(got["chatClosed"], 0, "the ticket chat stays: {got}");
    assert_eq!(got["role"], "dialog", "{got}");
    assert_eq!(got["modal"], "true", "{got}");
    let veil = &got["veil"];
    assert_eq!(veil["position"], "fixed", "over the page: {got}");
    assert_ne!(veil["dim"], "rgba(0, 0, 0, 0)", "the page is dimmed: {got}");
    let near = |key: &str| (veil[key].as_f64().unwrap() - 0.8).abs() < 0.02;
    assert!(
        near("wide") && near("high"),
        "about 80% of the window: {got}"
    );
    assert!(
        veil["centre"].as_f64().unwrap() < 2.0,
        "in the middle: {got}"
    );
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
fn another_link_switches_it_an_ended_session_is_greyed_and_x_esc_and_the_dim_area_close_it() {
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
    assert_eq!(
        got["stayedInside"], true,
        "a press in the dialog keeps it: {got}"
    );
    assert_eq!(got["closedByDim"], true, "{got}");
    assert_eq!(got["closedBySame"], true, "{got}");
    assert_eq!(got["focusIn"], true, "focus goes into the dialog: {got}");
    assert_eq!(
        got["focusBack"], true,
        "Escape: focus back on the link: {got}"
    );
    assert_eq!(
        got["focusBackDim"], true,
        "the dim area: focus back on the link: {got}"
    );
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
  const css = getComputedStyle(view().querySelector('.sview')), box = view().querySelector('.sview').getBoundingClientRect();
  return {{position: css.position, veil: getComputedStyle(view()).display, sheet: document.body.classList.contains('viewsheet'),
    bottom: Math.round(box.bottom), height: innerHeight, wide: Math.round(box.width), room: innerWidth,
    sideways: getComputedStyle(view().querySelector('.screen')).overflowX}};"#
    );
    let Some(got) = browser::run_at(&server, "/", 700, &script) else {
        return;
    };
    assert_eq!(got["position"], "fixed", "{got}");
    assert_eq!(got["veil"], "contents", "no dim area on a phone: {got}");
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
