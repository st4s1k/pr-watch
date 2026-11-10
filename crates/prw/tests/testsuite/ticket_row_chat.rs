//! Chat on the opened My tickets row (`ui/ticketside/ticketside.js`, `ui/ticketchat/ticketchat.js`): every ticket's side
//! column has it, it opens the Ticket chat with its box on while the chat has not ended, and Send posts the message
//! (the server starts the session). Runs in headless Chrome against the real server, the chat's calls answered by the test.
use crate::common;

use common::browser;
use common::server::Server;
use common::PRW;
use serde_json::json;
use testkit::Sandbox;

const CONFIG: &str = r#"{"me": "me", "repos": [{"repo": "acme/api", "name": "api"}]}"#;

#[test]
fn chat_on_the_opened_row_opens_the_ticket_chat_and_send_posts_to_a_stopped_chat() {
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    let server = Server::start(&s, &[]);
    let later = browser::body_of(server.api("GET", "/api/later?name=mytickets", &json!({})));
    let script = format!(
        r#"
  const LATER = {later}, real0 = window.fetch.bind(window);
  window.fetch = async (url, options = {{}}) => String(url).split('?')[0].endsWith('/api/later') ? Response.json(LATER) : real0(url, options);
  await later('mytickets');
  let state = 'stopped', hold = '';
  const sends = [], real = window.fetch.bind(window);
  window.fetch = async (url, options = {{}}) => {{
    const path = String(url).split('?')[0];
    if (path.endsWith('/api/chat/open')) return Response.json({{ok: true, chat: {{id: 'c1'}}}});
    if (path.endsWith('/api/chat/send')) {{ sends.push(JSON.parse(options.body)); return Response.json({{ok: true}}); }}
    if (path.endsWith('/api/chat/seen')) return Response.json({{ok: true}});
    if (path.endsWith('/api/ticketchat')) return Response.json({{ok: true, chats: {{}}}});
    if (path.endsWith('/api/chat')) return Response.json({{ok: true, chat: {{id: 'c1', spec: 'Ticket', state, hold, view: '', settles: [], buttons: {{}}}}, messages: [], live: null, noAnswer: false, seen: 0}});
    return real(url, options);
  }};
  const row = (key, status, now) => ({{key, title: 'A ticket ' + key, url: '#', status, tone: 'prog', priority: '= Medium', ptone: 'medium', onPrs: now ? '#my-prs' : '',
    side: {{type: 'Story', decisions: null}}, subtasks: []}});
  const rows = [row('API-1', 'In Progress', true), row('API-2', 'In Progress', false), row('API-3', 'Testing', false)];
  document.querySelector('.grid').classList.add('wide');
  ticketSide.place(document.getElementById('prs'), {{groups: [{{rows}}], login: true, again() {{}}, onDecide: async () => ({{ok: true}}), stamp: '', readComments: async () => ({{ok: true, rows: []}})}});
  const out = {{shows: {{}}}};
  const wait = async what => {{ for (let i = 0; i < 60 && !what(); i++) await sleep(50); }};
  const box = () => document.querySelector('#sideChat textarea');
  const openIt = async key => {{ ticketSide.choose(key); await sleep(20); const b = document.querySelector('#ticketSide .tschat'); out.shows[key] = !!b; if (b) b.click(); await wait(box); await sleep(150); }};
  for (const key of ['API-1', 'API-2', 'API-3']) {{ await openIt(key); out.shows[key + 'box'] = box() ? !box().disabled : null; ticketSide.choose('API-1'); ticketSide.choose(key); sideChat.close(); }}
  await openIt('API-2');
  const area = box(); area.value = 'hello'; area.dispatchEvent(new Event('input', {{bubbles: true}})); await sleep(50);
  document.querySelector('#sideChat .cht-send').click(); await sleep(200);
  out.sends = sends;
  ticketSide.choose('API-3'); await sleep(50);
  out.closedByAnother = !document.getElementById('sideChat') || document.getElementById('sideChat').hidden;
  state = 'ended'; await openIt('API-3'); await sleep(100); out.endedBox = !!box();
  ticketSide.choose('API-1'); state = 'stopped'; hold = 'moving'; await openIt('API-1'); await wait(() => box() && box().disabled); out.moving = [!!box() && box().disabled, box() && box().placeholder];
  return out;"#
    );
    let Some(got) = browser::run(&server, "/", &script) else {
        return;
    };
    let shows = &got["shows"];
    for key in ["API-1", "API-2", "API-3"] {
        assert_eq!(shows[key], true, "Chat shows for {key}: {got}");
        assert_eq!(shows[format!("{key}box")], true, "its box is on: {got}");
    }
    assert_eq!(got["sends"].as_array().map(Vec::len), Some(1), "{got}");
    assert_eq!(got["sends"][0]["id"], "c1", "{got}");
    assert_eq!(got["sends"][0]["text"], "hello", "{got}");
    assert_eq!(got["closedByAnother"], true, "{got}");
    assert_eq!(got["endedBox"], false, "an ended chat has no box: {got}");
    assert_eq!(
        got["moving"],
        json!([true, "Its session starts in the new repo"]),
        "{got}"
    );
}

/// The side pane (`ui/sidechat/sidechat.js`) keeps an open chat while the address stays on My tickets or My PRs, and
/// closes it when the address leaves both.
#[test]
fn an_open_chat_stays_on_my_tickets_and_closes_on_another_tab() {
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    let server = Server::start(&s, &[]);
    let later = browser::body_of(server.api("GET", "/api/later?name=mytickets", &json!({})));
    let script = r#"
  const LATER = __LATER__, real = window.fetch.bind(window);
  window.fetch = async (url, options = {}) => {
    const path = String(url).split('?')[0];
    if (path.endsWith('/api/later')) return Response.json(LATER);
    if (path.endsWith('/api/chat/open')) return Response.json({ok: true, chat: {id: 'c1'}});
    if (path.endsWith('/api/chat/seen')) return Response.json({ok: true});
    if (path.endsWith('/api/ticketchat')) return Response.json({ok: true, chats: {}});
    if (path.endsWith('/api/chat')) return Response.json({ok: true, chat: {id: 'c1', spec: 'Ticket', state: 'stopped', hold: '', view: '', settles: [], buttons: {}}, messages: [], live: null, noAnswer: false, seen: 0});
    return real(url, options);
  };
  await later('mytickets');
  const out = {};
  const at = async hash => { if (!sideChat.openKey()) sideChat.open('API-2'); location.hash = hash; await sleep(300); return sideChat.openKey(); };
  out.tickets = await at('#my-tickets');
  out.prs = await at('#my-prs');
  out.other = await at('#recent');
  return out;"#
        .replace("__LATER__", &later);
    let Some(got) = browser::run(&server, "/", &script) else {
        return;
    };
    assert_eq!(got["tickets"], "API-2", "it stays on My tickets: {got}");
    assert_eq!(got["prs"], "API-2", "it stays on My PRs: {got}");
    assert_eq!(got["other"], "", "another tab closes it: {got}");
}
