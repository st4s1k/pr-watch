//! The pieces of the old Settings page that were not back after its layout was (the maintainer, 2026-11-05: "hovering on
//! a colored block here does nothing, but it did before", "groups were nothing like that", "here no theme previews as
//! before"): the theme tiles and Mode, Groups as a list, the hover of the Effective settings, Undo last save's list,
//! a new rule in its tier, the author's own list, the question on leaving, Search as you type and the cursor in the
//! field a link names. Each runs in headless Chrome against the real server (`common/browser.rs`) or reads its markup.
use crate::common;

use common::browser;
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

/// A `fetch` that keeps what the page asked of the server and answers `ok`: a page test cannot post (its origin is a
/// file's), and what it posts is the point.
const RECORD: &str = r#"
  const calls = [];
  window.fetch = (url, options = {}) => { calls.push([String(url).replace(/[?&]t=[0-9a-f]+/, ''), options.body ? String(options.body) : '']);
    return Promise.resolve({ ok: true, text: async () => '', json: async () => ({ ok: true }) }); };
  const click = el => el.dispatchEvent(new MouseEvent('click', { bubbles: true, cancelable: true }));
"#;

#[test]
fn the_theme_is_tiles_with_a_mode_and_a_pick_applies_at_once() {
    let (_s, server) = started();
    assert_eq!(
        server
            .api("POST", "/api/ui", &json!({"theme": "springnight"}))
            .json()["ok"],
        true
    );
    let html = server.page("/settings/general").body;
    assert!(!html.contains("<select id=\"f-ui_theme\""), "{html}");
    let script = format!(
        r#"{RECORD}
  const out = {{}};
  const tiles = () => [...document.querySelectorAll('.tt-tile')];
  const mode = () => [...document.querySelectorAll('.tseg label')].map(l => [l.textContent.trim(), l.classList.contains('on') ? 'on' : l.classList.contains('off') ? 'off' : '', l.title]);
  out.select = document.querySelectorAll('select[name="ui.theme"]').length;
  out.names = tiles().map(t => t.textContent.trim());
  out.swatches = tiles().map(t => [...t.querySelectorAll('.tsw i')].map(i => i.getAttribute('style')));
  out.on = tiles().filter(t => t.classList.contains('on')).map(t => t.textContent.trim());
  out.mode = mode();
  out.ring = getComputedStyle(tiles().find(t => t.classList.contains('on'))).borderColor !== getComputedStyle(tiles()[0]).borderColor;
  // Cosmic: dark only
  const pick = name => click(tiles().find(t => t.textContent.trim() === name).querySelector('input'));
  pick('Cosmic'); await sleep(20);
  out.cosmic = [document.documentElement.dataset.theme, mode(), document.querySelector('.tt-note').textContent.trim()];
  // GitHub keeps the mode in force when it has it: Dark
  pick('GitHub'); await sleep(20);
  out.github = [document.documentElement.dataset.theme, mode().map(m => m[1])];
  // a mode of the family
  click([...document.querySelectorAll('.tseg label')].find(l => l.textContent.trim() === 'Light').querySelector('input')); await sleep(20);
  out.light = document.documentElement.dataset.theme;
  click([...document.querySelectorAll('.tseg label')].find(l => l.textContent.trim() === 'Auto').querySelector('input')); await sleep(20);
  out.auto = [document.documentElement.dataset.theme, document.querySelector('.tt-note').textContent.trim()];
  out.posted = calls.map(c => c.join(' '));
  // Reduce animations: at once, no Save
  const motion = document.querySelector('input[data-look="motion"]');
  motion.checked = true; motion.dispatchEvent(new Event('change', {{ bubbles: true }}));
  await sleep(20);
  out.motion = [document.documentElement.dataset.motion, calls.at(-1).join(' '), motion.hasAttribute('name')];
  return out;"#
    );
    let Some(got) = browser::run(&server, "/settings/general", &script) else {
        return;
    };
    assert_eq!(got["select"], 0, "no theme select: {got}");
    assert_eq!(
        got["names"],
        json!([
            "Plain",
            "GitHub",
            "Spring",
            "Ocean Breeze",
            "Cosmic",
            "Steampunk"
        ]),
        "{got}"
    );
    assert!(
        got["swatches"][2].to_string().contains("var(--sw-spring)")
            && got["swatches"][2]
                .to_string()
                .contains("var(--sw-springnight)"),
        "a family's swatch shows its light and its dark: {got}"
    );
    assert_eq!(got["on"], json!(["Spring"]), "{got}");
    assert_eq!(
        got["mode"],
        json!([
            ["Light", "", "Spring"],
            ["Dark", "on", "Spring Night"],
            [
                "Auto",
                "",
                "Auto: Spring by day, Spring Night by night, as macOS"
            ]
        ]),
        "{got}"
    );
    assert_eq!(got["ring"], true, "the chosen tile is ringed: {got}");
    assert_eq!(got["cosmic"][0], "cosmic", "applied at once: {got}");
    assert_eq!(
        got["cosmic"][1],
        json!([
            ["Light", "off", "Cosmic is dark only"],
            ["Dark", "on", "Cosmic"],
            ["Auto", "off", "Cosmic is dark only"]
        ]),
        "{got}"
    );
    assert_eq!(got["cosmic"][2], "Cosmic is dark only", "{got}");
    assert_eq!(
        got["github"],
        json!(["githubdark", ["", "on", ""]]),
        "another family keeps the mode in force: {got}"
    );
    assert_eq!(got["light"], "githublight", "{got}");
    assert_eq!(
        got["auto"][1], "Auto: GitHub Light by day, GitHub Dark by night, as macOS",
        "{got}"
    );
    assert!(
        got["posted"]
            .to_string()
            .contains("/api/ui {\\\"theme\\\":\\\"cosmic\\\"}"),
        "kept with the app, no Save: {got}"
    );
    assert_eq!(got["motion"][0], "reduce", "{got}");
    assert!(
        got["motion"][1]
            .as_str()
            .unwrap()
            .contains("\"motion\":\"reduce\""),
        "{got}"
    );
    assert_eq!(got["motion"][2], false, "no Save for it: {got}");
}

#[test]
fn groups_are_a_list_with_edit_and_remove_and_still_save_as_one_text() {
    let (_s, server) = started();
    let html = server.page("/settings/repos").body;
    assert!(
        !html.contains("<textarea id=\"f-groups\""),
        "no text area for the groups: {html}"
    );
    let script = format!(
        r#"{RECORD}
  const hidden = document.querySelector('input[type=hidden][name="groups"]');
  const lines = () => [...document.querySelectorAll('#groupRows .gline')];
  const out = {{ start: hidden.value }};
  let changes = 0; document.querySelector('main form').addEventListener('change', () => changes++);
  const line = lines()[0];
  out.line = [line.querySelector('.gname').value, line.querySelector('.gwho').textContent.trim(), line.querySelector('[data-g=edit]').textContent.trim(), line.querySelector('[data-drop]').textContent.trim(), line.querySelector('.gedit').hidden];
  click(line.querySelector('[data-g=edit]'));
  out.open = [line.querySelector('.gedit').hidden, line.querySelector('[data-g=edit]').textContent.trim(), line.querySelectorAll('.members li').length, line.querySelector('.gwho').textContent.trim()];
  const add = line.querySelector('.gadd');
  add.value = 'mia'; press(add, 'Enter');
  out.added = [hidden.value, line.querySelectorAll('.members li').length];
  click(line.querySelector('.members li[data-login=bo] [data-unmember]'));
  out.removedMember = hidden.value;
  click(document.querySelector('#addGroup'));
  const fresh = lines()[1];
  out.fresh = [lines().length, fresh.classList.contains('open'), document.activeElement === fresh.querySelector('.gname')];
  fresh.querySelector('.gname').value = 'qa'; fresh.querySelector('.gname').dispatchEvent(new Event('input', {{ bubbles: true }}));
  const qadd = fresh.querySelector('.gadd'); qadd.value = 'zed, ann'; press(qadd, 'Enter');
  out.two = hidden.value;
  click(fresh.querySelector('[data-drop]'));
  out.droppedGroup = [lines().length, hidden.value];
  click(line.querySelector('[data-drop]'));
  out.none = [lines().length, hidden.value, changes > 4];
  return out;"#
    );
    let Some(got) = browser::run(&server, "/settings/repos", &script) else {
        return;
    };
    assert_eq!(got["start"], "mobile: bo, bea", "{got}");
    assert_eq!(
        got["line"],
        json!(["mobile", "bo, bea", "Edit", "Remove", true]),
        "{got}"
    );
    assert_eq!(got["open"], json!([false, "Done", 2, "2 people"]), "{got}");
    assert_eq!(got["added"], json!(["mobile: bo, bea, mia", 3]), "{got}");
    assert_eq!(got["removedMember"], "mobile: bea, mia", "{got}");
    assert_eq!(got["fresh"], json!([2, true, true]), "{got}");
    assert_eq!(got["two"], "mobile: bea, mia\nqa: zed, ann", "{got}");
    assert_eq!(got["droppedGroup"], json!([1, "mobile: bea, mia"]), "{got}");
    assert_eq!(got["none"], json!([0, "", true]), "{got}");
}

#[test]
fn a_cell_of_the_effective_settings_lights_up_and_names_the_rule_that_decided() {
    let (_s, server) = started();
    let html = server.page("/settings/repos").body;
    assert!(
        html.contains("data-decided=\""),
        "a cell carries its tip: no native title: {html}"
    );
    assert!(
        !html.contains("<td class=\"c full\" tabindex=\"0\" title="),
        "{html}"
    );
    let script = r#"
  const cells = [...document.querySelectorAll('#effective-grid td.c')];
  const out = { cells: cells.length };
  const tip = () => document.querySelector('.rgtip');
  const over = (el, kind) => el.dispatchEvent(new MouseEvent(kind, { bubbles: true, relatedTarget: document.body }));
  const web = [...document.querySelectorAll('#effective-grid tr')].find(r => r.querySelector('th')?.textContent.trim() === 'web');
  const cell = web.querySelectorAll('td.c')[0];       // the first author column: bo, in web
  over(cell, 'mouseover');
  await sleep(30);
  out.shown = [tip() && !tip().hidden, cell.classList.contains('hov'), tip() && tip().textContent.replace(/\s+/g, ' ').trim(), cell.getAttribute('aria-describedby')];
  const box = tip().getBoundingClientRect(), at = cell.getBoundingClientRect();
  out.below = box.top >= at.bottom - 1 || box.bottom <= at.top + 1;
  over(cell, 'mouseout');
  out.left = [tip().hidden, cell.classList.contains('hov')];
  const other = web.querySelectorAll('td.c')[1];
  other.focus(); await sleep(60);
  out.focused = [tip() && !tip().hidden, other.classList.contains('hov')];
  document.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
  out.esc = [tip().hidden, other.classList.contains('hov')];
  out.key = [...document.querySelectorAll('.g-key .k')].map(k => k.textContent.trim());
  return out;"#;
    let Some(got) = browser::run(&server, "/settings/repos", script) else {
        return;
    };
    assert_eq!(got["shown"][0], true, "{got}");
    assert_eq!(got["shown"][1], true, "the cell lights up: {got}");
    let said = got["shown"][2].as_str().unwrap();
    assert!(said.contains("decided by:"), "the deciding rule: {got}");
    assert!(said.contains("it wins over"), "and the one it beat: {got}");
    assert_eq!(got["shown"][3], "ruleGridTip", "{got}");
    assert_eq!(
        got["below"], true,
        "the box sits under (or over) the cell, never on it: {got}"
    );
    assert_eq!(got["left"], json!([true, false]), "{got}");
    assert_eq!(
        got["focused"],
        json!([true, true]),
        "focus does the same: {got}"
    );
    assert_eq!(got["esc"], json!([true, false]), "Esc closes it: {got}");
    assert_eq!(
        got["key"],
        json!(["Full review", "Comments only", "Not reviewed"]),
        "{got}"
    );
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
    assert!(body.contains("autofocus"), "Cancel is focused: {body}");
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

#[test]
fn a_new_rule_shows_in_its_tier_and_moves_there_as_its_words_are_picked() {
    let (_s, server) = started();
    let script = r#"
  const box = document.getElementById('rules-box');
  const out = {};
  click(document.querySelector('.rr-add'));
  const row = box.querySelector('.rr-new .ruleline');
  out.first = row.parentElement.classList.contains('rr-new');
  const repo = row.querySelector('select[name="rules.repo"]'), who = row.querySelector('input[name="rules.who"]');
  repo.value = [...repo.options].find(o => o.textContent === 'api').value;
  repo.dispatchEvent(new Event('change', { bubbles: true }));
  out.repoOnly = [row.closest('.rr-grp')?.dataset.grp, row.parentElement.dataset.rank];
  who.value = 'bo'; who.dispatchEvent(new Event('change', { bubbles: true }));
  out.pair = [row.closest('.rr-grp').dataset.grp, row.parentElement.dataset.rank, row.parentElement.classList.contains('rr-new')];
  who.value = 'mobile'; who.dispatchEvent(new Event('change', { bubbles: true }));
  out.groupPair = [row.closest('.rr-grp').dataset.grp, row.parentElement.dataset.rank];
  repo.value = ''; repo.dispatchEvent(new Event('change', { bubbles: true }));
  out.group = [row.closest('.rr-grp').dataset.grp, row.parentElement.dataset.rank];
  who.value = ''; who.dispatchEvent(new Event('change', { bubbles: true }));
  out.blank = row.parentElement.classList.contains('rr-new');
  // numbered by place, as the check swaps in what it found
  const ids = [...box.querySelectorAll('.ruleline')].map(r => r.querySelector('.rr-found').id);
  out.ids = ids.every((id, at) => id === `rf-${at}`);
  return out;"#;
    let Some(got) = browser::run(&server, "/settings/repos", &format!("{RECORD}{script}")) else {
        return;
    };
    assert_eq!(got["first"], true, "a blank new rule waits below: {got}");
    assert_eq!(got["repoOnly"], json!(["repo", "1"]), "{got}");
    assert_eq!(
        got["pair"],
        json!(["pair", "5", false]),
        "REPO + AUTHOR at the top: {got}"
    );
    assert_eq!(got["groupPair"], json!(["pair", "4"]), "{got}");
    assert_eq!(got["group"], json!(["authors", "2"]), "{got}");
    assert_eq!(got["blank"], true, "{got}");
    assert_eq!(got["ids"], true, "{got}");
}

#[test]
fn an_unsaved_new_rule_that_the_server_draws_stands_in_its_tier_not_below_everyone() {
    let (_s, server) = started();
    let origin = format!("http://127.0.0.1:{}", server.port);
    // a save refused for its blank row draws the form again, with the new rule in it
    let body = "find=&rules.new=0&rules.repo=web&rules.who=&rules.review_level=none&rules.auto_approve=&rules.suggest_conflicts=&rules.investigate_checks=\
        &rules.new=1&rules.repo=api&rules.who=bo&rules.review_level=full&rules.auto_approve=&rules.suggest_conflicts=&rules.investigate_checks=\
        &rules.new=1&rules.repo=&rules.who=&rules.review_level=full&rules.auto_approve=&rules.suggest_conflicts=&rules.investigate_checks=";
    let refused = server.ask(
        "POST",
        &format!("/settings/repos/save?t={}", server.token),
        &[
            ("Origin", origin.as_str()),
            ("HX-Request", "true"),
            ("Content-Type", "application/x-www-form-urlencoded"),
        ],
        body,
    );
    let html = refused.body;
    assert!(html.contains("pick a repo, a login or a group"), "{html}");
    let pair = html
        .split("data-grp=\"pair\"")
        .nth(1)
        .unwrap()
        .split("data-grp=\"authors\"")
        .next()
        .unwrap();
    assert!(
        pair.contains("name=\"rules.new\" value=\"1\"")
            && pair.contains("<option value=\"api\" selected>"),
        "the new rule for api and bo is in REPO + AUTHOR: {pair}"
    );
    let below = html
        .split("class=\"rr-zone rr-new\"")
        .nth(1)
        .unwrap()
        .split("rr-add")
        .next()
        .unwrap();
    assert!(
        !below.contains("<option value=\"api\" selected>"),
        "not below Everyone: {below}"
    );
}

#[test]
fn the_author_of_a_rule_is_a_typed_word_with_a_list_of_our_own() {
    let (_s, server) = started();
    let script = r#"
  const who = [...document.querySelectorAll('#rules-box input[name="rules.who"]')].find(i => i.value === '');
  const rows = () => [...document.querySelectorAll('.dd [role=option]')].map(o => o.textContent);
  const out = { native: who.hasAttribute('list'), word: who.closest('.wp') !== null };
  press(who, 'ArrowDown'); await sleep(30);
  out.opened = rows();
  who.value = 'b'; who.dispatchEvent(new Event('input', { bubbles: true })); await sleep(30);
  out.narrowed = rows();
  press(who, 'ArrowDown'); press(who, 'Enter'); await sleep(30);
  out.picked = [who.value, rows().length];
  press(who, 'ArrowDown'); await sleep(20);
  press(who, 'Escape'); out.closed = rows().length;
  return out;"#;
    let Some(got) = browser::run(&server, "/settings/repos", script) else {
        return;
    };
    assert_eq!(got["native"], false, "no datalist of the system: {got}");
    assert_eq!(got["word"], true, "a word with an underline: {got}");
    assert_eq!(got["opened"][0], "mobile", "groups first: {got}");
    assert!(!got["narrowed"].as_array().unwrap().is_empty(), "{got}");
    assert!(
        got["narrowed"]
            .as_array()
            .unwrap()
            .iter()
            .all(|r| r.as_str().unwrap().contains('b')),
        "{got}"
    );
    assert_eq!(got["picked"][1], 0, "{got}");
    assert_eq!(got["closed"], 0, "{got}");
}

#[test]
fn leaving_with_a_change_asks_save_changes_and_leaving_with_none_does_not() {
    let (_s, server) = started();
    let script = format!(
        r#"{RECORD}
  const link = document.querySelector('#sections a[data-sec="github"]');
  const dialog = () => document.querySelector('dialog#leave-dialog');
  const out = {{}};
  // nothing changed: no question
  link.addEventListener('click', e => {{ out.plain = !e.defaultPrevented; e.preventDefault(); }}, {{ once: true }});
  click(link);
  // a change
  const from = document.querySelector('[name="check_interval"]');
  const tick = document.querySelector('.timefield .tnum'); tick.value = '12'; tick.dispatchEvent(new Event('input', {{ bubbles: true }}));
  click(link); await sleep(30);
  const box = dialog();
  out.open = [!!box && box.open, box && box.querySelector('h3, h2, .dtitle').textContent.trim(), [...box.querySelectorAll('button')].map(b => b.textContent.trim()),
    document.activeElement && document.activeElement.textContent.trim(), box.querySelector('[data-leave]')?.dataset.href];
  click([...box.querySelectorAll('button')].find(b => b.textContent.trim() === 'Keep editing')); await sleep(20);
  out.kept = [box.open, tick.value];
  // Esc is Keep editing too
  click(link); await sleep(20);
  box.dispatchEvent(new Event('cancel', {{ cancelable: true }})); box.close(); await sleep(10);
  out.esc = box.open;
  // the Save button is the sheet's own
  click(link); await sleep(20);
  out.save = box.querySelector('[data-leave-save]') !== null;
  return out;"#
    );
    let Some(got) = browser::run(&server, "/settings/checking", &script) else {
        return;
    };
    assert_eq!(got["plain"], true, "no change, no question: {got}");
    assert_eq!(got["open"][0], true, "{got}");
    assert_eq!(got["open"][1], "Save changes?", "{got}");
    assert_eq!(
        got["open"][2],
        json!(["Keep editing", "Discard", "Save"]),
        "{got}"
    );
    assert_eq!(
        got["open"][3], "Keep editing",
        "the safe one is focused: {got}"
    );
    assert!(
        got["open"][4]
            .as_str()
            .unwrap()
            .starts_with("/settings/github"),
        "{got}"
    );
    assert_eq!(got["kept"], json!([false, "12"]), "{got}");
    assert_eq!(got["esc"], false, "{got}");
    assert_eq!(got["save"], true, "{got}");
}

#[test]
fn search_filters_as_you_type_and_a_link_to_a_setting_puts_the_cursor_in_it() {
    let (_s, server) = started();
    let script = r#"
  const search = document.querySelector('.cfghead input[type=search]');
  const out = {};
  window.__sent = [];
  HTMLFormElement.prototype.requestSubmit = function () { window.__sent.push(this.querySelector('[name=find]')?.value); };
  search.value = 'wor'; search.dispatchEvent(new Event('input', { bubbles: true }));
  search.value = 'work'; search.dispatchEvent(new Event('input', { bubbles: true }));
  out.at_once = window.__sent.length;
  await sleep(450);
  out.sent = window.__sent;
  // a link that names a setting
  out.found = window.prwatchReveal('check-prs-every');
  await sleep(20);
  out.focus = [document.activeElement?.closest('.field')?.id, document.activeElement?.tagName];
  window.prwatchReveal('working-hours'); await sleep(20);
  out.hours = document.activeElement?.name;
  return out;"#;
    let Some(got) = browser::run(&server, "/settings/checking", script) else {
        return;
    };
    assert_eq!(got["at_once"], 0, "waits for a pause in the typing: {got}");
    assert_eq!(
        got["sent"],
        json!(["work"]),
        "one search, of what was typed: {got}"
    );
    assert_eq!(got["found"], true, "{got}");
    assert_eq!(
        got["focus"],
        json!(["check-prs-every", "BUTTON"]),
        "the cursor is in the field: {got}"
    );
    assert!(
        got["hours"].as_str().unwrap_or("").is_empty() || got["hours"] == "working_hours.on",
        "{got}"
    );
}

#[test]
fn stopping_a_repo_greys_its_row_with_undo_and_the_auto_review_switch_says_why_it_is_off() {
    let s = Sandbox::new(PRW);
    s.config(r#"{"me": "me", "repos": [{"repo": "acme/api", "name": "api"}, {"repo": "acme/web", "name": "web"}], "auto_review": {"on": false}}"#);
    let server = Server::start(&s, &[]);
    let html = server.page("/settings/repos").body;
    assert!(
        html.contains(
            "title=\"Automatic review is off for all repos: turn it on in Settings › Automation\""
        ),
        "the switch says why: {html}"
    );
    let script = format!(
        r#"{RECORD}
  const rows = () => [...document.querySelectorAll('#repo-list .repo-row')];
  const out = {{ rows: rows().length }};
  const row = rows()[0];
  out.switch = [row.querySelector('.rsw').classList.contains('off'), row.querySelector('[type=checkbox][name="repos.auto_review"]').disabled];
  let changes = 0; document.querySelector('main form').addEventListener('change', () => changes++);
  row.querySelector('details').open = true;
  click(row.querySelector('[data-stop-repo]'));
  out.stopped = [row.classList.contains('stopped'), rows().length, [...row.querySelectorAll('input')].every(i => i.disabled), changes > 0];
  out.undo = row.querySelector('[data-undo-stop]')?.textContent.trim();
  out.sent = [...new FormData(document.querySelector('main form')).getAll('repos.repo')];
  click(row.querySelector('[data-undo-stop]'));
  out.back = [row.classList.contains('stopped'), [...new FormData(document.querySelector('main form')).getAll('repos.repo')]];
  return out;"#
    );
    let Some(got) = browser::run(&server, "/settings/repos", &script) else {
        return;
    };
    assert_eq!(
        got["switch"],
        json!([true, false]),
        "grey, never disabled: a disabled switch would save as off: {got}"
    );
    assert_eq!(got["stopped"], json!([true, 2, true, true]), "{got}");
    assert_eq!(got["undo"], "Undo", "{got}");
    assert_eq!(
        got["sent"],
        json!(["acme/web"]),
        "a stopped repo is not sent: {got}"
    );
    assert_eq!(
        got["back"],
        json!([false, ["acme/api", "acme/web"]]),
        "{got}"
    );
}
