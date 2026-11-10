//! A box that gates content greys it while it is off (the maintainer, 2026-11-07: "if a checkbox and text controls some
//! content underneath, if checkbox is off, content is grayed out, for exaple for read my plan's usage"; quiz pick "B, hint
//! stays bright (Recommended)"): everything the box controls (numbers, words, pickers, clock fields) is at half strength
//! and takes no click, the rule a disabled box already has. The parts keep `disabled` for the keyboard, More stays
//! live, and "Turn on the read to see your plan and this in %." stays bright. The boxes: "Read my plan's usage",
//! "Working hours", and Resume with its Gap and "Outside the hours", which the same rule fits. Each runs in headless Chrome
//! against the real server (`common/browser.rs`).
use crate::common;

use common::browser;
use common::server::Server;
use common::PRW;
use serde_json::json;
use testkit::Sandbox;

const OFF: &str = r#"{"me": "me", "repos": [{"repo": "acme/api", "name": "api"}],
 "usage": {"read": false, "resume": false}, "working_hours": {"on": false, "from": "08:30", "to": "16:00"}}"#;
const ON: &str = r#"{"me": "me", "repos": [{"repo": "acme/api", "name": "api"}],
 "usage": {"read": true, "resume": true, "gap": 30}, "working_hours": {"on": true, "from": "08:30", "to": "16:00"}}"#;

fn started(config: &str) -> (Sandbox, Server) {
    let s = Sandbox::new(PRW);
    s.config(config);
    let server = Server::start(&s, &[]);
    (s, server)
}

/// How a script reads an element: its strength, whether a click reaches it, and whether its parts are `disabled`.
const READ: &str = r#"
  const dim = el => { const s = getComputedStyle(el); return [s.opacity, s.pointerEvents]; };
  const live = el => dim(el).join(' ') === '1 auto';
  const half = el => dim(el).join(' ') === '0.5 none';
  const shut = el => [...el.querySelectorAll('[data-gate]')].every(p => p.disabled);
  document.querySelectorAll('details').forEach(d => { d.open = true; });
"#;

/// The numbers part as the page's own script would swap it in (the reply is chunked, its framing is cut away).
fn numbers_of(server: &Server) -> String {
    let body = server.page("/settings/usage/numbers").body;
    let from = body
        .find("<div id=\"usage-numbers\"")
        .expect("the numbers part");
    let to = body.rfind("</div>").expect("its end") + "</div>".len();
    body[from..to].to_string()
}

fn usage_script(numbers: &str) -> String {
    let numbers = serde_json::to_string(numbers).unwrap();
    format!(
        r#"{READ}
  document.getElementById('usage-numbers').outerHTML = {numbers};
  const box = document.getElementById('f-usage_read'), grid = document.querySelector('.ugrid');
  const lines = [...document.querySelectorAll('.unums > div')];
  const hint = lines.find(l => l.textContent.startsWith('Turn on the read'));
  const out = {{}};
  out.grid = [dim(grid), shut(grid)];
  out.keyboard = [...grid.querySelectorAll('select')].map(s => s.disabled);
  out.help = [...grid.querySelectorAll('.fhelp .more')].map(h => getComputedStyle(h).pointerEvents);
  out.words = [...grid.querySelectorAll('.uname, .uhead, .wp')].map(e => dim(e)[1]);
  out.numbers = lines.filter(l => l !== hint).map(l => dim(l)[0]);
  out.hint = hint ? dim(hint) : null;
  out.boxRow = dim(document.getElementById('read-my-plan-s-usage'));
  box.checked = !box.checked; box.dispatchEvent(new Event('change', {{bubbles: true}})); await sleep(60);
  out.flipped = [dim(grid), grid.querySelector('select').disabled, lines.filter(l => l !== hint).map(l => dim(l)[0])];
  return out;"#
    )
}

#[test]
fn usage_with_its_box_off_greys_its_numbers_and_pickers_but_not_the_hint_and_the_help_stays_live() {
    let (_s, server) = started(OFF);
    let numbers = numbers_of(&server);
    let Some(got) = browser::run(&server, "/settings/usage", &usage_script(&numbers)) else {
        return;
    };
    assert_eq!(
        got["grid"],
        json!([["0.5", "none"], true]),
        "the four pickers, their names and heads at half strength, no click, still disabled: {got}"
    );
    assert_eq!(got["keyboard"], json!([true, true, true, true]), "{got}");
    assert_eq!(
        got["help"],
        json!(["auto", "auto"]),
        "More still opens the rest of the help: {got}"
    );
    assert!(
        got["words"].as_array().unwrap().iter().all(|p| p == "none"),
        "{got}"
    );
    assert_eq!(
        got["numbers"],
        json!(["0.5"]),
        "the figures are at half strength: {got}"
    );
    assert_eq!(
        got["hint"],
        json!(["1", "auto"]),
        "the hint stays bright: {got}"
    );
    assert_eq!(
        got["boxRow"],
        json!(["1", "auto"]),
        "the box and its title stay bright: {got}"
    );
    assert_eq!(
        got["flipped"],
        json!([["1", "auto"], false, ["1"]]),
        "ticking the box wakes the pickers and the figures at once: {got}"
    );
}

#[test]
fn usage_with_its_box_on_is_all_bright_and_live() {
    let (_s, server) = started(ON);
    let numbers = numbers_of(&server);
    let Some(got) = browser::run(&server, "/settings/usage", &usage_script(&numbers)) else {
        return;
    };
    assert_eq!(got["grid"], json!([["1", "auto"], false]), "{got}");
    assert!(
        got["numbers"].as_array().unwrap().iter().all(|o| o == "1"),
        "{got}"
    );
}

#[test]
fn working_hours_greys_from_and_to_with_the_box_off_and_the_title_stays_bright() {
    let (_s, server) = started(OFF);
    let script = format!(
        r#"{READ}
  const f = document.getElementById('working-hours'), controls = [...f.querySelectorAll('.control')];
  const out = {{}};
  out.parts = controls.map(c => dim(c).join(' '));
  out.title = dim(f.querySelector('.top'));
  out.disabled = [...f.querySelectorAll('input.clock')].map(i => i.disabled);
  out.help = getComputedStyle(f.querySelector('.fhelp .more')).pointerEvents;
  const clock = f.querySelector('input.clock'), self = getComputedStyle(clock).opacity;
  out.once = self;
  const box = f.querySelector('input.cb'); box.checked = true; box.dispatchEvent(new Event('change', {{bubbles: true}})); await sleep(60);
  out.flipped = [controls.map(c => dim(c).join(' ')), f.querySelector('input.clock').disabled];
  return out;"#
    );
    let Some(got) = browser::run(&server, "/settings/checking", &script) else {
        return;
    };
    assert_eq!(
        got["parts"],
        json!(["1 auto", "0.5 none", "0.5 none"]),
        "the box stays, From and to go grey: {got}"
    );
    assert_eq!(got["title"], json!(["1", "auto"]), "{got}");
    assert_eq!(
        got["disabled"],
        json!([true, true]),
        "the fields keep `disabled`: {got}"
    );
    assert_eq!(got["help"], "auto", "{got}");
    assert_eq!(
        got["once"], "1",
        "a field is dimmed once, with its box, not twice: {got}"
    );
    assert_eq!(
        got["flipped"],
        json!([["1 auto", "1 auto", "1 auto"], false]),
        "{got}"
    );
}

#[test]
fn outside_the_hours_is_grey_as_a_row_while_working_hours_is_off() {
    let (_s, server) = started(OFF);
    let script = format!(
        r#"{READ}
  const out = {{}};
  const after = document.getElementById('outside-the-hours');
  out.row = [dim(after).join(' '), shut(after), after.querySelectorAll('[data-gate="working_hours.on"]').length];
  out.words = [...after.querySelectorAll('.wp')].map(w => getComputedStyle(w).opacity);
  out.help = getComputedStyle(after.querySelector('.fhelp .more')).pointerEvents;
  const hours = document.getElementById('f-working_hours_on');
  hours.checked = true; hours.dispatchEvent(new Event('change', {{bubbles: true}})); await sleep(60);
  out.flipped = [dim(after).join(' '), shut(after)];
  return out;"#
    );
    let Some(got) = browser::run(&server, "/settings/checking", &script) else {
        return;
    };
    // the preset, the number and the unit are three parts of the row, each `disabled` while the hours are off
    assert_eq!(
        got["row"],
        json!(["0.5 none", true, 3]),
        "the row, its name and its three controls: {got}"
    );
    assert_eq!(
        got["words"],
        json!(["1", "1"]),
        "a word is dimmed once, with its row: {got}"
    );
    assert_eq!(got["help"], "auto", "{got}");
    assert_eq!(got["flipped"], json!(["1 auto", false]), "{got}");
}

#[test]
fn the_gap_is_grey_while_resume_is_off_and_resume_stays_bright() {
    let (_s, server) = started(OFF);
    let script = format!(
        r#"{READ}
  const out = {{}};
  const gap = document.getElementById('resume-and-its-gap'), controls = [...gap.querySelectorAll('.control')];
  const number = gap.querySelector('input[type=number]');
  out.parts = controls.map(c => dim(c).join(' '));
  out.gap = [number.disabled, number.dataset.gate, getComputedStyle(number).opacity];
  out.title = dim(gap.querySelector('.top'));
  const resume = document.getElementById('f-usage_resume');
  resume.checked = true; resume.dispatchEvent(new Event('change', {{bubbles: true}})); await sleep(60);
  out.flipped = [controls.map(c => dim(c).join(' ')), number.disabled];
  return out;"#
    );
    let Some(got) = browser::run(&server, "/settings/usage", &script) else {
        return;
    };
    assert_eq!(
        got["parts"],
        json!(["1 auto", "0.5 none"]),
        "the box stays, the Gap goes grey: {got}"
    );
    assert_eq!(
        got["gap"],
        json!([true, "usage.resume", "1"]),
        "the Gap is gated by Resume, `disabled`, dimmed once: {got}"
    );
    assert_eq!(got["title"], json!(["1", "auto"]), "{got}");
    assert_eq!(
        got["flipped"],
        json!([["1 auto", "1 auto"], false]),
        "{got}"
    );
}
