//! Expand on My tickets (`ui/ticketside/ticketside.js`, `ui/viewdialog/viewdialog.js`, `ui/mytickets/mytickets.js`,
//! `ui/ticketmenu/ticketmenu.js`, `ui/jiracomments/jiracomments.js`): the side column's Expand and the row's ⋯ line "Expand"
//! open the whole ticket in the big dialog, closed by Escape with the focus back; a reply sits under its first comment in
//! the column and in the dialog, and an orphan reply draws top level. `ui/sessionview/sessionview.js` shares the dialog
//! (its own test: `session_view.rs`). Runs in headless Chrome against the real server.
use crate::common;

use common::browser;
use common::server::Server;
use common::PRW;
use serde_json::json;
use testkit::Sandbox;

const CONFIG: &str = r#"{"me": "me", "repos": [{"repo": "acme/api", "name": "api"}]}"#;

#[test]
fn expand_opens_the_ticket_in_a_dialog_with_replies_under_their_first_comment() {
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    let server = Server::start(&s, &[]);
    let later = browser::body_of(server.api("GET", "/api/later?name=mytickets", &json!({})));
    let script = format!(
        r#"
  const LATER = {later}, real0 = window.fetch.bind(window);
  window.fetch = async (url, options = {{}}) => String(url).split('?')[0].endsWith('/api/later') ? Response.json(LATER) : real0(url, options);
  await later('mytickets');
  const doc = text => ({{type: 'doc', version: 1, content: [{{type: 'paragraph', content: [{{type: 'text', text}}]}}]}});
  const comment = (id, who, parent) => Object.assign({{key: 'API-1', id, who, ago: '', full: '2026-11-0' + id, url: '#', body: doc('said by ' + who)}}, parent ? {{parent}} : {{}});
  const readComments = async () => ({{ok: true, rows: [comment('1', 'Root'), comment('2', 'Reply', '1'), comment('3', 'Orphan', '9')]}});
  const row = {{key: 'API-1', title: 'A ticket', url: '#', status: 'In Progress', tone: 'prog', points: '', priority: '= Medium', ptone: 'medium',
    hover: '', now: null, button: null, menu: [], jira: null, side: {{type: 'Story', decisions: null}}, subtasks: []}};
  const answer = {{login: true, lastRead: '', note: '', stale: false, refused: false, count: 1, points: true, flow: {{plan: true}},
    groups: [{{id: 'open', title: '', note: '', rows: [row], fold: false}}]}};
  document.querySelector('.grid').classList.add('wide');
  myTickets.draw(document.getElementById('prs'), {{answer, local: true, readComments}});
  await sleep(100);
  ticketSide.choose('API-1');
  const wait = async what => {{ for (let i = 0; i < 60 && !what(); i++) await sleep(50); }};
  const who = (root, name) => [...root.querySelectorAll('.cm')].find(c => c.querySelector('b').textContent === name);
  const under = (root, name) => !!(who(root, name) && who(root, name).closest('.jcreplies'));
  const out = {{}};
  const side = document.getElementById('ticketSide');
  await wait(() => who(side, 'Reply'));
  out.sideReply = under(side, 'Reply'); out.sideRoot = !under(side, 'Root'); out.sideOrphan = !under(side, 'Orphan');
  const button = side.querySelector('.tsexpand');
  button.focus(); button.click();
  const view = document.getElementById('ticketView');
  await wait(() => view && view.classList.contains('open') && who(view, 'Reply'));
  out.opened = !!view && view.classList.contains('open');
  out.key = !!view.querySelector('.svhead a'); out.noHead = !view.querySelector('.tshead');
  out.viewReply = under(view, 'Reply'); out.viewOrphan = !under(view, 'Orphan'); out.sideStays = !side.hidden && !!side.querySelector('.tstitle');
  window.dispatchEvent(new KeyboardEvent('keydown', {{key: 'Escape', bubbles: true}}));
  out.closed = !view.classList.contains('open'); out.focusBack = document.activeElement === button;
  document.querySelector('.cbmorebtn').click();
  await wait(() => document.querySelector('.cbmenu'));
  [...document.querySelectorAll('.cbmenu button')].find(b => b.textContent === 'Expand').click();
  await wait(() => view.classList.contains('open'));
  out.menuOpens = view.classList.contains('open');
  window.dispatchEvent(new KeyboardEvent('keydown', {{key: 'Escape', bubbles: true}}));
  out.menuFocusBack = document.activeElement === document.querySelector('.cbmorebtn');
  const other = viewDialog.made('otherView', () => viewDialog.card('<b>Other</b>'));
  viewDialog.open(other, null);
  ticketSide.hide();
  out.otherStays = other.classList.contains('open');
  return out;"#
    );
    let Some(got) = browser::run(&server, "/", &script) else {
        return;
    };
    for field in [
        "sideReply",
        "sideRoot",
        "sideOrphan",
        "opened",
        "key",
        "noHead",
        "viewReply",
        "viewOrphan",
        "sideStays",
        "closed",
        "focusBack",
        "menuOpens",
        "menuFocusBack",
        "otherStays",
    ] {
        assert_eq!(got[field], true, "{field}: {got}");
    }
}
