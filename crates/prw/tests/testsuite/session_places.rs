//! The page watches a session, part 3 (sessionlink.js, telling.js, minemove.js, readyfold.js, mineowners.js, owner.js,
//! minestrip.js, findings.js, sessions.js, sessionview.js): every place of a My PRs card that names a session draws it through the one
//! link part, and a name's menu is a small ⌄ beside it. The gallery draws the parts; Chrome reads them.
use crate::common::browser;
use crate::common::server::Server;

use serde_json::Value;
use testkit::Sandbox;

/// The gallery of `path` in headless Chrome, `script` run in it; None where there is no Chrome.
fn gallery(path: &str, script: &str) -> Option<Value> {
    let s = Sandbox::new(env!("CARGO_BIN_EXE_prw"));
    s.config(r#"{"me": "me", "repos": [{"repo": "acme/api", "name": "api"}]}"#);
    let server = Server::start(&s, &[]);
    let got = browser::run(&server, path, script);
    server.stop();
    got
}

#[test]
fn no_session_name_is_drawn_outside_the_link_part() {
    let Some(got) = gallery(
        "/gallery",
        r#"const NAME = /\b(?=[\w-]*\d)\w+(?:-\w+)+-(?:review|fix|conflict|check|plan|build|chat|mine)\b/;
        const out = {loose: [], without: []};
        const walk = document.createTreeWalker(document.getElementById('gallery'), NodeFilter.SHOW_TEXT);
        // .svname: the viewer's own header names what is open, beside the link that opened it; .ddbox: a menu's choice names a session (out of scope)
        for (let node = walk.nextNode(); node; node = walk.nextNode()) {
          const hit = node.textContent.match(NAME);
          if (!hit || node.parentElement.closest('.seslink, .svname, .ddbox, figcaption, a, select, option')) continue;
          const figure = node.parentElement.closest('figure');
          out.loose.push(`${(figure && figure.dataset.state) || '?'}: ${hit[0]}`);
        }
        for (const part of ['owner', 'minemove', 'minestrip', 'sessions', 'sessionlink', 'sessionview'])
          if (!document.querySelector(`section[data-part="${part}"] [data-session-view]`)) out.without.push(part);
        return out;"#,
    ) else {
        return;
    };
    assert_eq!(
        got["loose"],
        serde_json::json!([]),
        "names outside the part: {got}"
    );
    assert_eq!(
        got["without"],
        serde_json::json!([]),
        "parts with no link: {got}"
    );
}

#[test]
fn the_name_menu_is_a_small_caret_beside_it() {
    let Some(got) = gallery(
        "/gallery",
        r#"const one = document.querySelector('section[data-part="minemove"] figure[data-state="three owners"]');
        const name = one.querySelector('.seslink[data-session-view="ABC-123-api-195-fix"]');
        const caret = name && name.nextElementSibling;
        return {name: !!name, caret: !!caret && caret.matches('.tpick.tcaret'), text: caret ? caret.textContent : null,
          labels: caret ? JSON.parse(caret.dataset.choices).map(c => c.label) : []};"#,
    ) else {
        return;
    };
    assert_eq!(got["name"], true, "the name is the link: {got}");
    assert_eq!(got["caret"], true, "its menu follows it: {got}");
    assert_eq!(got["text"], "", "a caret has no words: {got}");
    assert_eq!(
        got["labels"],
        serde_json::json!(["Switch to:", "api-195-mine", "Stop telling"]),
        "{got}"
    );
}

#[test]
fn the_phone_gets_the_link_and_no_caret() {
    let Some(got) = gallery(
        "/gallery",
        r#"const t = {state: 'telling', session: 'ABC-123-api-195-fix', name: 'ABC-123-api-195-fix',
          menu: [{session: 'api-195-mine', name: 'api-195-mine'}]};
        const el = document.createElement('div'); document.body.append(el);
        htmPreact.render(tellingUi.picker(t, false, () => {})({name: 'ABC-123-api-195-fix', id: 'ABC-123-api-195-fix'}), el);
        return {links: el.querySelectorAll('.seslink').length, menus: el.querySelectorAll('.tpick').length};"#,
    ) else {
        return;
    };
    assert_eq!(got["links"], 1, "{got}");
    assert_eq!(got["menus"], 0, "the phone cannot switch: {got}");
}

#[test]
fn the_gallery_shows_a_session_mid_step() {
    let Some(got) = gallery(
        "/gallery",
        r#"const one = state => document.querySelector(`figure[data-state="${state}"]`);
        const live = one('a session mid-step'), ended = one('an ended session');
        const text = el => el.innerText.replace(/\s+/g, ' ').trim();
        const run = live.querySelector('.fg2');
        const probe = document.createElement('i'); probe.style.color = 'var(--green)'; document.body.append(probe);
        return {head: text(live.querySelector('.svhead')), foot: text(live.querySelector('.svfoot')),
          lines: live.querySelector('pre').innerText, green: !!run && getComputedStyle(run).color === getComputedStyle(probe).color,
          endedCard: !!ended.querySelector('.screen.ended'), note: text(ended.querySelector('.screen-note')),
          grey: getComputedStyle(ended.querySelector('.screen-text')).filter,
          typing: document.querySelectorAll('section[data-part="sessionview"] input, section[data-part="sessionview"] textarea').length};"#,
    ) else {
        return;
    };
    assert!(
        got["head"].as_str().unwrap().contains("View only · live"),
        "{got}"
    );
    assert_eq!(got["foot"], "Keys are not sent. Every 2 s while open.");
    assert!(
        got["lines"].as_str().unwrap().contains("running tests"),
        "{got}"
    );
    assert_eq!(got["green"], true, "an fg2 run has --green's colour: {got}");
    assert_eq!(got["endedCard"], true, "{got}");
    assert!(
        got["note"]
            .as_str()
            .unwrap()
            .contains("Ended 14:02 · last screen"),
        "{got}"
    );
    assert!(got["grey"].as_str().unwrap().contains("grayscale"), "{got}");
    assert_eq!(got["typing"], 0, "no typing in the page: {got}");
}

#[test]
fn every_sessions_sheet_row_names_its_session_as_the_link() {
    let Some(got) = gallery(
        "/gallery",
        r#"const sheet = document.querySelector('section[data-part="sessions"] figure[data-state="live and ended"]');
        const rows = [...sheet.querySelectorAll('.srow')];
        return {rows: rows.length, linked: rows.filter(r => r.querySelector('.sname .seslink[data-session-view="api-212-review"]')).length};"#,
    ) else {
        return;
    };
    assert!(got["rows"].as_u64().unwrap() >= 5, "{got}");
    assert_eq!(
        got["linked"], got["rows"],
        "a sheet row with no id has no link: {got}"
    );
}
