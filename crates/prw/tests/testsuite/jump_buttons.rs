//! A ticket's group card on My PRs jumps to My tickets with the same button as My tickets' "My PRs" (DECISIONS
//! 2026-10-23, "My PRs and My tickets jump to each other with a button"): the small bordered button with the chevron
//! (`ui/tabjump/`), not a plain link in the meta line. Runs in headless Chrome against the real server.
use crate::common;

use common::browser;
use common::server::Server;
use common::PRW;
use serde_json::json;
use testkit::Sandbox;

#[test]
fn the_my_tickets_jump_on_a_group_card_is_the_same_button_as_my_prs_on_my_tickets() {
    let s = Sandbox::new(PRW);
    s.config(r#"{"me": "me", "repos": [{"repo": "acme/api", "name": "api"}]}"#);
    let server = Server::start(&s, &[]);
    let later =
        common::browser::body_of(server.api("GET", "/api/later?name=mytickets", &json!({})));
    let script = format!(
        r##"const LATER = {later}, real = window.fetch.bind(window);
  window.fetch = async (url, options = {{}}) => String(url).split('?')[0].endsWith('/api/later') ? Response.json(LATER) : real(url, options);
  await later('mytickets');
  const el = document.createElement('div'); document.body.append(el);
  const p = {{state: {{owner: 'Waits for you', say: '', tone: 'you'}}, prs: '', count: '', jira: '<a class="tglink" href="#">API-191 ↗</a>', local: false}};
  const group = key => groupCard.html({{key, xs: []}}, {{card: {{repo: {{name: 'api'}}, prs: {{}}, steps: []}}, title: 'A title', listed: key === 'API-191'}}, p);
  el.innerHTML = group('API-191') + '<a class="small tkbtn tabjump" href="#my-prs/API-191">My PRs</a>';
  const jump = el.querySelector('a[href="#my-tickets/API-191"]'), mine = el.querySelector('a[href="#my-prs/API-191"]');
  const out = {{found: !!jump}};
  if (jump) {{
    const a = getComputedStyle(jump), b = getComputedStyle(mine);
    out.text = jump.textContent; out.cls = jump.className;
    out.same = ['display', 'borderTopWidth', 'borderRadius', 'fontSize', 'fontWeight', 'height'].every(k => a[k] === b[k]);
    out.chevron = getComputedStyle(jump, '::after').content !== 'none';
    out.border = a.borderTopWidth;
  }}
  el.innerHTML = group('API-192');
  out.unlisted = !el.querySelector('a[href^="#my-tickets"]');
  return out;"##
    );
    let Some(got) = browser::run(&server, "/", &script) else {
        return;
    };
    assert_eq!(got["found"], true, "the card has the jump: {got}");
    assert_eq!(got["text"], "My tickets", "no › in the words: {got}");
    assert!(got["cls"].as_str().unwrap().contains("tabjump"), "{got}");
    assert_eq!(got["border"], "1px", "a bordered button: {got}");
    assert_eq!(got["chevron"], true, "the chevron comes from CSS: {got}");
    assert_eq!(got["same"], true, "the look and height of My PRs': {got}");
    assert_eq!(
        got["unlisted"], true,
        "none when the tab does not list it: {got}"
    );
}
