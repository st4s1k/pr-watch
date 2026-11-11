//! Settings' controls as the old page had them (the maintainer, 2026-11-05: "check the old app, before htmx better ...
//! the inputs, the buttons, dropdowns, hovering actions etc", "would be nice to have dropdown pickers with an
//! underline, without the background"): our own list for a choice, shown as a word with an underline; an interval as
//! "preset or number unit"; the Jira moves' statuses as a pick; a model and effort that name what runs; working hours as
//! two 24 h text fields; Usage as a grid. Each runs in headless Chrome against the real server (`common/browser.rs`).
use crate::common;

use std::fs;

use common::browser;
use common::server::Server;
use common::PRW;
use serde_json::json;
use testkit::Sandbox;

const CONFIG: &str = r#"{"me": "me", "repos": [{"repo": "acme/api", "name": "api"}], "check_interval": 90, "review_level": "full",
 "working_hours": {"on": true, "from": "07:00", "to": "23:59"}}"#;

fn started(config: &str) -> (Sandbox, Server) {
    let s = Sandbox::new(PRW);
    s.config(config);
    let server = Server::start(&s, &[]);
    (s, server)
}

/// The word of a field: what stands where its select was, and the helpers every test script uses.
const WORDS: &str = r#"
  const field = name => document.querySelector(`[name="${name}"]`);
  const word = name => field(name).nextElementSibling;
  const rows = () => [...document.querySelectorAll('.dd [role=option]')].map(o => o.textContent);
  const open = async name => { word(name).querySelector('button').click(); await sleep(30); return rows(); };
"#;

#[test]
fn a_choice_is_a_word_with_an_underline_and_a_list_of_our_own_never_the_systems() {
    let (_s, server) = started(CONFIG);
    let script = format!(
        r#"{WORDS}
  const select = field('review_level'), wp = word('review_level'), button = wp.querySelector('button');
  const out = {{}};
  const style = getComputedStyle(wp);
  out.hidden = getComputedStyle(select).display === 'none';
  out.shown = wp.textContent.trim();
  out.underline = style.borderBottomStyle + ' ' + style.borderBottomWidth;
  out.box = [style.borderLeftWidth, style.borderTopWidth, style.backgroundColor];
  out.caret = getComputedStyle(wp, '::after').content;
  out.native = [...document.querySelectorAll('select')].filter(s => getComputedStyle(s).display !== 'none').length;
  out.hoverRule = [...document.styleSheets].some(s => [...s.cssRules].some(r => r.cssText.includes('.wp') && r.cssText.includes(':hover')));
  button.focus();
  out.focus = getComputedStyle(wp).borderBottomWidth + ' ' + getComputedStyle(wp).borderBottomStyle;
  let changes = 0; select.addEventListener('change', () => changes++);
  out.closed = rows();
  out.opened = await open('review_level');
  out.lit = document.querySelector('.dd .at')?.textContent;
  out.expanded = button.getAttribute('aria-expanded');
  press(button, 'ArrowDown'); out.next = document.querySelector('.dd .at')?.textContent;
  press(button, 'Escape'); await sleep(20);
  out.afterEsc = [rows().length, select.value, changes];
  press(button, 'ArrowDown'); await sleep(20);
  for (const k of 'Comm') press(button, k);
  out.narrowed = rows();
  press(button, 'Enter'); await sleep(20);
  out.picked = [select.value, wp.textContent.trim(), changes, rows().length];
  button.click(); await sleep(20);
  for (const k of 'zzz') press(button, k);
  out.none = document.querySelector('.dd-none')?.textContent;
  press(button, 'Escape');
  return out;"#
    );
    let Some(got) = browser::run(&server, "/settings/reviews", &script) else {
        return;
    };
    assert_eq!(
        got["hidden"], true,
        "the system's select is never shown: {got}"
    );
    assert_eq!(got["shown"], "Full review", "{got}");
    assert!(
        got["underline"].as_str().unwrap().starts_with("dotted 1"),
        "the value is text with a dotted underline: {got}"
    );
    assert_eq!(
        got["box"],
        json!(["0px", "0px", "rgba(0, 0, 0, 0)"]),
        "no box, no background: {got}"
    );
    assert_ne!(got["caret"], "none", "a small caret: {got}");
    assert_eq!(got["native"], 0, "no native select on the page: {got}");
    assert_eq!(got["hoverRule"], true, "hovering changes the word: {got}");
    assert_eq!(
        got["focus"], "2px dotted",
        "focus is a thicker accent line, no ring: {got}"
    );
    assert_eq!(got["closed"], json!([]), "{got}");
    assert_eq!(
        got["opened"],
        json!(["Full review", "Comments only", "Not reviewed"]),
        "{got}"
    );
    assert_eq!(
        got["lit"], "Full review",
        "the choice in force is lit: {got}"
    );
    assert_eq!(got["expanded"], "true", "{got}");
    assert_eq!(
        got["next"], "Comments only",
        "ArrowDown moves the light: {got}"
    );
    assert_eq!(
        got["afterEsc"],
        json!([0, "full", 0]),
        "Esc closes and picks nothing: {got}"
    );
    assert_eq!(
        got["narrowed"],
        json!(["Comments only"]),
        "typing narrows: {got}"
    );
    assert_eq!(
        got["picked"],
        json!(["comments", "Comments only", 1, 0]),
        "Enter picks, one change: {got}"
    );
    assert_eq!(got["none"], "No match for “zzz”", "{got}");
}

#[test]
fn an_interval_is_a_preset_or_a_number_and_a_unit_and_keeps_seconds() {
    let (_s, server) = started(CONFIG);
    let script = format!(
        r#"{WORDS}
  const tf = document.querySelector('.timefield[data-key="check_interval"]');
  const kept = () => tf.querySelector('input[name="check_interval"]');
  const out = {{}};
  out.fields = [...document.querySelectorAll('.timefield')].length;
  out.start = [kept().value, tf.querySelector('.tnum').value, tf.querySelector('.tunit').value,
    tf.querySelector('.wp button').textContent, tf.querySelector('.or').textContent];
  // a preset: its seconds, the number emptied
  tf.querySelector('.tpick').value = '300'; tf.querySelector('.tpick').dispatchEvent(new Event('change', {{bubbles: true}}));
  out.preset = [kept().value, tf.querySelector('.tnum').value, tf.querySelector('.tpick + .wp button').textContent];
  // a number in minutes: Other, in seconds
  const number = tf.querySelector('.tnum');
  number.value = '7'; number.dispatchEvent(new Event('input', {{bubbles: true}}));
  out.minutes = [kept().value, tf.querySelector('.tpick + .wp button').textContent];
  // the unit: hours
  const unit = tf.querySelector('.tunit');
  unit.value = '3600'; unit.dispatchEvent(new Event('change', {{bubbles: true}}));
  out.hours = kept().value;
  // not a number
  number.value = '';
  number.dispatchEvent(new Event('input', {{bubbles: true}}));
  out.emptied = kept().value;
  // the five fields
  out.keys = [...document.querySelectorAll('.timefield')].map(f => f.dataset.key);
  return out;"#
    );
    let Some(got) = browser::run(&server, "/settings/checking", &script) else {
        return;
    };
    assert_eq!(
        got["start"],
        json!(["90", "1.5", "60", "Other", "or"]),
        "{got}"
    );
    assert_eq!(got["preset"], json!(["300", "", "5 min"]), "{got}");
    assert_eq!(got["minutes"], json!(["420", "Other"]), "{got}");
    assert_eq!(got["hours"], "25200", "{got}");
    assert_eq!(got["emptied"], "", "{got}");
    assert_eq!(
        got["keys"],
        json!(["check_interval", "after_hours_interval"]),
        "{got}"
    );
    // the other three live in other sections
    for (path, key) in [
        ("/settings/reviews", "auto_review.max_wait"),
        ("/settings/general", "merged_keep"),
        ("/settings/updates", "update_check_interval"),
    ] {
        let html = server.page(path).body;
        assert!(
            html.contains(&format!("class=\"timefield\" data-key=\"{key}\"")),
            "{key} is a time field: {html}"
        );
    }
}

#[test]
fn working_hours_are_two_text_fields_on_one_line_that_step_with_the_arrows() {
    let (_s, server) = started(CONFIG);
    let script = format!(
        r#"{WORDS}
  const from = field('working_hours.from'), to = field('working_hours.to'), on = document.querySelector('input[type=checkbox][name="working_hours.on"]');
  const out = {{}};
  out.types = [from.type, to.type];
  out.max = [from.maxLength, to.maxLength];
  out.line = [from.getBoundingClientRect().top === to.getBoundingClientRect().top, from.getBoundingClientRect().width < 80];
  out.words = from.closest('.controls').textContent.replace(/\s+/g, ' ').trim();
  from.focus(); from.setSelectionRange(0, 0); from.click();
  out.hourPicked = [from.selectionStart, from.selectionEnd];
  let changes = 0; from.addEventListener('change', () => changes++);
  press(from, 'ArrowUp'); out.up = from.value;
  press(from, 'ArrowDown'); press(from, 'ArrowDown'); out.down = from.value;
  from.setSelectionRange(4, 4); from.click();
  press(from, 'ArrowDown'); out.minute = from.value;
  to.value = '23:59'; to.setSelectionRange(0, 0); to.click();
  press(to, 'ArrowUp'); out.wrap = to.value;
  press(from, 'Enter'); out.changes = changes;
  press(from, 'Escape'); out.escaped = from.value;
  out.enabled = [from.disabled, to.disabled];
  on.checked = false; on.dispatchEvent(new Event('change', {{bubbles: true}}));
  out.greyed = [from.disabled, to.disabled, getComputedStyle(from.closest('.control')).opacity < 1];
  return out;"#
    );
    let Some(got) = browser::run(&server, "/settings/checking", &script) else {
        return;
    };
    assert_eq!(
        got["types"],
        json!(["text", "text"]),
        "never a native time input: {got}"
    );
    assert_eq!(got["max"], json!([5, 5]), "{got}");
    assert_eq!(
        got["line"],
        json!([true, true]),
        "two compact fields on one line: {got}"
    );
    assert_eq!(got["words"], "From to", "From 07:00 to 23:59: {got}");
    assert_eq!(
        got["hourPicked"],
        json!([0, 2]),
        "a click picks the hour: {got}"
    );
    assert_eq!(got["up"], "08:00", "{got}");
    assert_eq!(got["down"], "06:00", "{got}");
    assert_eq!(
        got["minute"], "06:59",
        "the minutes step on their own: {got}"
    );
    assert_eq!(got["wrap"], "00:59", "{got}");
    assert_eq!(got["changes"], 1, "a stepped time is kept on Enter: {got}");
    assert_eq!(
        got["escaped"], "07:00",
        "Esc puts back the time in force: {got}"
    );
    assert_eq!(got["enabled"], json!([false, false]), "{got}");
    assert_eq!(
        got["greyed"],
        json!([true, true, true]),
        "grey while the switch is off: {got}"
    );
}

#[test]
fn usage_is_a_grid_of_two_columns_greyed_while_the_read_is_off() {
    let (_s, server) = started(CONFIG);
    let html = server.page("/settings/usage").body;
    assert!(html.contains("class=\"ugrid\""), "{html}");
    let script = format!(
        r#"{WORDS}
  const grid = document.querySelector('.ugrid');
  const heads = [...grid.querySelectorAll('.uhead')].map(h => h.textContent.trim());
  const rowNames = [...grid.querySelectorAll('.urow > .uname')].map(h => h.firstChild.textContent.trim());
  const top = n => word(n).getBoundingClientRect().left;
  const out = {{heads, rowNames}};
  out.aligned = top('usage.window') === top('usage.stop_window') && top('usage.week') === top('usage.stop_week');
  out.apart = top('usage.week') > top('usage.window');
  const on = document.querySelector('input[type=checkbox][name="usage.read"]');
  out.before = field('usage.window').disabled;
  on.checked = true; on.dispatchEvent(new Event('change', {{bubbles: true}}));
  out.live = [field('usage.window').disabled, field('usage.stop_week').disabled];
  on.checked = false; on.dispatchEvent(new Event('change', {{bubbles: true}}));
  out.off = [field('usage.window').disabled, getComputedStyle(grid).opacity < 1];
  return out;"#
    );
    let Some(got) = browser::run(&server, "/settings/usage", &script) else {
        return;
    };
    assert_eq!(got["heads"], json!(["5-hour window", "Week"]), "{got}");
    assert_eq!(
        got["rowNames"],
        json!(["PR Watch may use", "Stop PR Watch when I'm at"]),
        "{got}"
    );
    assert_eq!(got["aligned"], true, "one column each: {got}");
    assert_eq!(got["apart"], true, "{got}");
    assert_eq!(got["before"], true, "the read is off at first: {got}");
    assert_eq!(got["live"], json!([false, false]), "{got}");
    assert_eq!(got["off"], json!([true, true]), "{got}");
}

#[test]
fn a_model_and_an_effort_name_what_runs() {
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    let claude = s.home().join(".claude");
    fs::create_dir_all(&claude).unwrap();
    fs::write(
        claude.join("settings.json"),
        json!({"effortLevel": "high", "modelSettings": {"claude-haiku-5-5": {"effortLevel": "low"}}}).to_string(),
    )
    .unwrap();
    let server = Server::start(&s, &[]);
    let html = server.page("/settings/reviews").body;
    assert!(
        html.contains("Default · Opus 5.5"),
        "no model chosen: the table's first: {html}"
    );
    assert!(
        html.contains("Default · High"),
        "settings.json's effort: {html}"
    );
    assert!(
        !html.contains("Default (recommended)") && !html.contains("Default (Claude Code&#x27;s)"),
        "{html}"
    );
    let script = format!(
        r#"{WORDS}
  const model = field('auto_review.models.full.model'), effort = field('auto_review.models.full.effort');
  const out = {{}};
  out.start = [word(model.name).textContent.trim(), word(effort.name).textContent.trim()];
  out.models = await open(model.name); word(model.name).querySelector('button').click();
  model.value = 'haiku'; model.dispatchEvent(new Event('change', {{bubbles: true}}));
  out.haiku = [word(model.name).textContent.trim(), word(effort.name).textContent.trim()];
  return out;"#
    );
    let Some(got) = browser::run(&server, "/settings/reviews", &script) else {
        return;
    };
    assert_eq!(
        got["start"],
        json!(["Default · Opus 5.5", "Default · High"]),
        "{got}"
    );
    assert_eq!(got["models"][0], "Default · Opus 5.5", "{got}");
    assert_eq!(
        got["haiku"],
        json!(["Haiku", "Default · Low"]),
        "the effort follows the model: {got}"
    );
    server.stop();
    // Claude Code's own model, as it picks it
    let server = Server::start(&s, &[("ANTHROPIC_MODEL", "claude-sonnet-5-5")]);
    let html = server.page("/settings/reviews").body;
    assert!(html.contains("Default · Sonnet 5.5"), "{html}");
    server.stop();
    let server = Server::start(&s, &[("ANTHROPIC_MODEL", "fable")]);
    let html = server.page("/settings/reviews").body;
    assert!(html.contains("Default · Fable 5.2"), "{html}");
}

#[test]
fn the_jira_moves_statuses_are_picks_of_the_statuses_read_from_jira() {
    use common::chatworld::{jira_with_create, story};
    use common::ticketworld::{check, world_of, T0};
    let jira = jira_with_create(&[story("API-5121", "Add the void flag")]);
    let w = world_of(&jira, &[("acme/orders", "orders")]);
    check(&w, T0);
    let server = Server::start(&w.s, &[]);
    let part = common::browser::body_of(server.form("/settings/tickets/statuses/read", &[]));
    assert!(
        part.contains("data-names=\""),
        "the part carries the names for the lists: {part}"
    );
    let script = format!(
        r#"{WORDS}
  const name = 'tickets.jira_moves.start.status';
  const out = {{inputs: document.querySelectorAll(`input[name="${{name}}"]`).length}};
  const select = field(name);
  out.before = [...select.options].map(o => o.textContent);
  select.append(new Option('Old state', 'Old state')); select.value = 'Old state';   // a status the project no longer has, in force
  const box = document.createElement('div'); box.innerHTML = {part};
  document.querySelector('#jira-statuses').replaceWith(box.firstElementChild);
  await sleep(40);
  out.after = [...select.options].map(o => o.textContent);
  out.kept = [select.value, word(name).textContent.trim()];
  out.all = [...document.querySelectorAll('select[data-statuses]')].map(s => s.name);
  const options = await open(name);
  out.list = options;
  [...document.querySelectorAll('.dd [role=option]')].find(o => o.textContent === 'In Progress').click();
  await sleep(20);
  out.picked = [select.value, word(name).textContent.trim()];
  return out;"#,
        part = serde_json::to_string(&part).unwrap()
    );
    let Some(got) = browser::run(&server, "/settings/tickets", &script) else {
        return;
    };
    assert_eq!(got["inputs"], 0, "no text input for a status: {got}");
    assert_eq!(got["before"], json!(["— (no move)"]), "{got}");
    let after = got["after"].as_array().unwrap();
    for status in [
        "— (no move)",
        "To Do",
        "In Progress",
        "Pending",
        "Closed",
        "Old state · gone",
    ] {
        assert!(after.iter().any(|o| o == status), "{status}: {got}");
    }
    assert_eq!(
        got["kept"],
        json!(["Old state", "Old state · gone"]),
        "a gone status stays while in force: {got}"
    );
    assert_eq!(
        got["all"].as_array().unwrap().len(),
        4,
        "start, PR opened, merged, story done: {got}"
    );
    assert_eq!(
        got["picked"],
        json!(["In Progress", "In Progress"]),
        "{got}"
    );
}

#[test]
fn the_type_scale_has_one_size_each_and_a_name_is_never_bigger_than_its_head() {
    let (_s, server) = started(CONFIG);
    let script = r#"
  const fold = document.querySelector('details.advanced'); if (fold) fold.open = true;
  const size = (el) => { const s = getComputedStyle(el); return [parseFloat(s.fontSize), Number(s.fontWeight)]; };
  const out = {};
  out.title = size(document.querySelector('.cfgsec > h1'));
  out.heads = [...document.querySelectorAll('.agroup')].map(size);
  out.labels = [...new Set([...document.querySelectorAll('.field:not(.wide) > .top .name')].map(e => size(e).join('/')))];
  out.controls = [...new Set([...document.querySelectorAll('.field input[type=number], .field .wp-w')].map(e => size(e).join('/')))];
  out.help = [...new Set([...document.querySelectorAll('.mhead span, .secsub, .plabel')].map(e => size(e).join('/')))];
  const head = document.querySelector('.agroup'), rows = [...document.querySelectorAll('.field.mrow .name')];
  out.rowsUnder = rows.length > 0 && rows.every(r => parseFloat(getComputedStyle(r).fontSize) <= parseFloat(getComputedStyle(head).fontSize));
  return out;"#;
    let Some(got) = browser::run(&server, "/settings/reviews", script) else {
        return;
    };
    assert_eq!(got["title"], json!([15.5, 650]), "{got}");
    assert_eq!(got["heads"], json!([[14, 650]]), "{got}");
    assert_eq!(
        got["labels"],
        json!(["13/600", "13/400"]),
        "a name is 13 px bold; a checkbox's label is regular weight: {got}"
    );
    assert_eq!(got["controls"], json!(["14/400"]), "{got}");
    assert_eq!(got["help"], json!(["12.5/400"]), "{got}");
    assert_eq!(
        got["rowsUnder"], true,
        "row labels are never bigger than their section's head: {got}"
    );
}

#[test]
fn the_effort_default_names_the_effort_claude_code_runs_at_from_its_env_or_its_settings() {
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    let claude = s.home().join(".claude");
    fs::create_dir_all(&claude).unwrap();
    fs::write(
        claude.join("settings.json"),
        json!({"effortLevel": "high"}).to_string(),
    )
    .unwrap();
    let server = Server::start(&s, &[]);
    let html = server.page("/settings/reviews").body;
    assert_eq!(
        html.matches("Default · High").count(),
        10,
        "one for each kind of session: {html}"
    );
    assert!(!html.contains("Default (Claude Code"), "{html}");
    server.stop();
    // the env variable wins, as in Claude Code
    let server = Server::start(&s, &[("CLAUDE_CODE_EFFORT_LEVEL", "xhigh")]);
    let html = server.page("/settings/reviews").body;
    assert_eq!(html.matches("Default · Extra high").count(), 10, "{html}");
}
