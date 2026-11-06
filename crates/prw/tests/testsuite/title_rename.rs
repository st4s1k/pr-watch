//! A double-click on the dashboard's title turns it into a field in place (the maintainer, 2026-11-06: "double click
//! from main page on the title should make it an input, editable with an underline, but keep the font style and size as
//! it was when not editable, out would be like a preview before hitting enter and saving"). The field has the title's
//! font, size, weight and colour and the solid underline of the typed fields. Enter and a click away save through
//! Settings' save (the Title setting), Escape restores, an empty title keeps the old one (the maintainer, 2026-11-06:
//! "no keep it as in finder"). Each runs in headless Chrome against the real server (`common/browser.rs`).
use crate::common;

use common::browser;
use common::server::Server;
use common::PRW;
use serde_json::json;
use testkit::Sandbox;

const CONFIG: &str = r#"{"me": "me", "title": "Team PR watch", "repos": [{"repo": "acme/api", "name": "api"}], "check_interval": 90}"#;

/// The page asks nothing of a server in a test (its origin is a file's): the saves are kept, the rest never answers.
const SCRIPT: &str = r#"
  const calls = [];
  window.fetch = (url, options = {}) => {
    if (!String(url).includes('/settings/')) return new Promise(() => {});
    calls.push([String(url).replace(/[?&]t=\w+/, ''), options.body ? String(options.body) : '']);
    return Promise.resolve({ ok: true, text: async () => '<main></main>', json: async () => ({ ok: true }) });
  };
  const h1 = document.getElementById('title');
  h1.textContent = 'Team PR watch';
  const look = el => { const s = getComputedStyle(el); return [s.fontSize, s.fontWeight, s.fontFamily, s.color, s.letterSpacing, s.lineHeight]; };
  const field = () => h1.querySelector('input');
  const open = () => h1.dispatchEvent(new MouseEvent('dblclick', { bubbles: true, cancelable: true }));
  const type = text => { const f = field(); f.value = text; f.dispatchEvent(new Event('input', { bubbles: true })); };
  const out = { hover: h1.title, before: look(h1) };

  open(); await sleep(20);
  out.field = !!field();
  const s = getComputedStyle(field());
  out.during = look(field());
  out.underline = [s.borderBottomStyle, s.borderBottomWidth, s.borderTopStyle === 'none' || s.borderTopColor === 'rgba(0, 0, 0, 0)'];
  const probe = document.createElement('i'); probe.style.color = 'var(--hl)'; document.body.append(probe);
  out.accent = [document.activeElement === field(), s.borderBottomColor === getComputedStyle(probe).color];
  out.start = field().value;
  type('Harbour PR watch'); await sleep(20);
  out.preview = [field().value, calls.length];

  press(field(), 'Enter'); await sleep(50);
  out.saved = [!!field(), h1.textContent, document.title, calls.slice()];

  open(); await sleep(20); type('Not this'); press(field(), 'Escape'); await sleep(20);
  out.escaped = [!!field(), h1.textContent, calls.length];

  open(); await sleep(20); type('   '); press(field(), 'Enter'); await sleep(20);
  out.empty = [!!field(), h1.textContent, calls.length];

  open(); await sleep(20); field().focus(); type('Away PR watch'); field().blur(); await sleep(50);
  out.away = [!!field(), h1.textContent, calls.length, calls[calls.length - 1]];
  return out;"#;

#[test]
fn a_double_click_on_the_title_edits_it_in_place_and_enter_or_a_click_away_saves() {
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    let server = Server::start(&s, &[]);
    let Some(got) = browser::run(&server, "/", SCRIPT) else {
        return;
    };
    assert_eq!(got["hover"], "Double-click to rename", "{got}");
    assert_eq!(got["field"], true, "a double-click makes a field: {got}");
    assert_eq!(
        got["during"], got["before"],
        "same font, size, weight and colour: {got}"
    );
    assert_eq!(
        got["underline"],
        json!(["solid", "1px", true]),
        "a solid underline, no box: {got}"
    );
    assert_eq!(
        got["accent"],
        json!([true, true]),
        "its line is the theme's accent while it is focused: {got}"
    );
    assert_eq!(got["start"], "Team PR watch", "{got}");
    assert_eq!(
        got["preview"],
        json!(["Harbour PR watch", 0]),
        "typing saves nothing: {got}"
    );
    let save = json!(["/settings/general/save", "title=Harbour+PR+watch"]);
    assert_eq!(
        got["saved"],
        json!([
            false,
            "Harbour PR watch",
            "Harbour PR watch",
            [save.clone()]
        ]),
        "Enter saves once and shows the title: {got}"
    );
    assert_eq!(
        got["escaped"],
        json!([false, "Harbour PR watch", 1]),
        "Escape restores: {got}"
    );
    assert_eq!(
        got["empty"],
        json!([false, "Harbour PR watch", 1]),
        "an empty title keeps the old one: {got}"
    );
    assert_eq!(
        got["away"],
        json!([
            false,
            "Away PR watch",
            2,
            ["/settings/general/save", "title=Away+PR+watch"]
        ]),
        "a click away saves: {got}"
    );
    // the request the page sent is what Settings' own save takes. A config that does not check is refused whole and the
    // answer shows its problems (the page then puts the old title back); a healthy one lands in config.json, and Undo
    // last save lists the old title
    let post = || {
        server.ask(
            "POST",
            &format!("/settings/general/save?t={}", server.token),
            &[
                ("Origin", &format!("http://127.0.0.1:{}", server.port)),
                ("Content-Type", "application/x-www-form-urlencoded"),
            ],
            "title=Harbour+PR+watch",
        )
    };
    let title = || -> String {
        let text = std::fs::read_to_string(s.state().join("config.json")).unwrap();
        serde_json::from_str::<serde_json::Value>(&text).unwrap()["title"]
            .as_str()
            .unwrap()
            .into()
    };
    let refused = post();
    assert!(
        refused.body.contains("role=\"alert\"><div>"),
        "problems shown: {}",
        refused.body
    );
    assert_eq!(title(), "Team PR watch", "a refused save writes nothing");
    s.world(
        &json!({"answers": [
            {"args": ["api", "user"], "stdout": "me\n"},
            {"args": ["api", "repos/acme/api"], "stdout": "{\"n\": \"acme/api\"}"},
        ]})
        .to_string(),
    );
    let sent = post();
    assert_eq!(sent.code, 200, "{}", sent.body);
    assert!(
        !sent.body.contains("role=\"alert\"><div>"),
        "no problems: {}",
        sent.body
    );
    assert_eq!(title(), "Harbour PR watch");
    let undo = server.page("/settings/general/undo");
    assert!(
        undo.body.contains("Team PR watch"),
        "Undo last save lists the old title: {}",
        undo.body
    );
}
