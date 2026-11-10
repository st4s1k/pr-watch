//! Settings' switches in a group as IntelliJ-style checkboxes, one column at every width (the maintainer, 2026-11-07:
//! "what if we replace toggles with checkboxes and make vertical spacing between labels smaller, tighter, like in
//! intellij"; quiz pick "1: checkboxes, one column"). The group's title has a 1 px line running right from it; under
//! it the rows are 29 px high, inset 20 px: a checkbox, the label, and the help line under the row. A click on the label
//! flips the checkbox, a click on the help line does not. Its border is one thin neutral line, ticked or empty (the maintainer,
//! 2026-11-07: "can checkbox border not be colored and thinner?"), the row under the pointer has a faint wash that covers
//! only what clicks, and "Read my plan's usage" is a box row like the rest, its numbers under it. Each runs in headless Chrome against the real server (`common/browser.rs`).
use crate::common;

use common::browser;
use common::server::Server;
use common::PRW;
use serde_json::json;
use testkit::Sandbox;

const CONFIG: &str = r#"{"me": "me", "repos": [{"repo": "acme/api", "name": "api"}]}"#;

fn started() -> (Sandbox, Server) {
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    let server = Server::start(&s, &[]);
    (s, server)
}

/// What the group of Automation with five switches ("Your PRs") looks like at this width.
const SCRIPT: &str = r#"
  const head = [...document.querySelectorAll('.agroup')].find(h => h.textContent === 'Your PRs');
  const cells = [];
  for (let e = head.nextElementSibling; e && (e.classList.contains('swf') || e.classList.contains('fhelp')); e = e.nextElementSibling) if (e.classList.contains('swf')) cells.push(e);
  const box = cells.map(c => c.getBoundingClientRect());
  const input = c => c.querySelector('input[type=checkbox]');
  const out = {};
  out.main = Math.round(document.querySelector('.cfgmain').getBoundingClientRect().width);
  out.order = cells.map(c => c.dataset.name);
  out.checkboxes = cells.every(c => input(c) && !c.querySelector('.track, .switch'));
  out.height = box.map(b => Math.round(b.height));
  out.lines = cells.map(c => c.nextElementSibling.matches('.fhelp'));
  out.oneColumn = box.every(b => Math.abs(b.left - box[0].left) < 1);
  const sideLeft = head.getBoundingClientRect().left;
  out.inset = Math.round(input(cells[0]).getBoundingClientRect().left - sideLeft);
  const at = cells.map(c => [input(c), c.querySelector('.name')].map(e => e.getBoundingClientRect()));
  out.parts = at.every(([i, n]) => i.right <= n.left && i.width >= 13);
  out.weight = getComputedStyle(cells[0].querySelector('.name')).fontWeight;
  const line = getComputedStyle(head, '::after'), title = head.getBoundingClientRect();
  out.line = [line.height, line.backgroundColor !== 'rgba(0, 0, 0, 0)', Math.round(parseFloat(line.width)) > 100,
    Math.abs(title.right - document.querySelector('.cfgsec').getBoundingClientRect().right) < 1];
  const flat = list => list.flatMap(r => r.cssRules ? [r, ...flat([...r.cssRules])] : [r]);
  const colour = name => { const probe = document.createElement('i'); probe.style.color = `var(${name})`; document.body.append(probe); return getComputedStyle(probe).color; };
  const on = input(cells[0]), off = input(cells[1]); on.checked = true; off.checked = false;
  const green = colour('--primary-ink'), neutral = colour('--field-line'), onStyle = getComputedStyle(on), offStyle = getComputedStyle(off);
  out.box = {
    tick: getComputedStyle(on, '::after').borderRightColor === green,
    line: onStyle.borderTopColor === neutral && offStyle.borderTopColor === neutral,
    thin: flat([...document.styleSheets].flatMap(s => [...s.cssRules])).filter(r => ['.cb', '.cb:checked'].includes(r.selectorText)).every(r => /border[^;]*1px/.test(r.cssText) && !r.cssText.includes('1.5px')),
    darkFill: onStyle.backgroundColor === offStyle.backgroundColor && onStyle.backgroundColor !== green,
    emptyHasNoTick: getComputedStyle(off, '::after').content === 'none',
  };
  input(cells[1]).focus(); await sleep(30);
  const ring = getComputedStyle(input(cells[1]));
  out.ring = [ring.outlineStyle, ring.outlineWidth];
  const same = input(cells[2]), flipped = same.checked;
  cells[2].querySelector('.name').click();
  out.label = {flips: same.checked !== flipped, forAttr: cells[2].querySelector('label.name').htmlFor === same.id};
  const other = input(cells[3]), kept = other.checked;
  const help = cells[3].nextElementSibling, r = help.getBoundingClientRect();
  document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2).click();
  out.help = other.checked === kept;
  out.every = [...document.querySelectorAll('.field.swf')].map(c => [c.dataset.name, c.firstElementChild.classList.contains('controls') && !!c.querySelector('input.cb')]);
  return out;"#;

fn check(width: u32) {
    let (_s, server) = started();
    let Some(got) = browser::run_at(&server, "/settings/automation", width, SCRIPT) else {
        return;
    };
    assert_eq!(got["checkboxes"], true, "a real checkbox, no switch: {got}");
    assert_eq!(
        got["order"],
        json!([
            "Private review",
            "Auto-fix",
            "Auto-push",
            "Auto-rebase",
            "Auto-merge"
        ]),
        "{got}"
    );
    assert_eq!(
        got["height"],
        json!([29, 29, 29, 29, 29]),
        "rows 29 px high: {got}"
    );
    assert_eq!(
        got["lines"],
        json!([true, true, true, true, true]),
        "each row has its help line right under it, never inside it: {got}"
    );
    assert_eq!(got["oneColumn"], true, "one column at {width} px: {got}");
    assert_eq!(got["inset"], 20, "rows inset 20 px under the title: {got}");
    assert_eq!(got["parts"], true, "checkbox, then label: {got}");
    assert_eq!(got["weight"], "400", "the label is regular weight: {got}");
    assert_eq!(
        got["line"],
        json!(["1px", true, true, true]),
        "a 1 px line runs right from the title to the content edge: {got}"
    );
    assert_eq!(
        got["box"],
        json!({"tick": true, "line": true, "thin": true, "darkFill": true, "emptyHasNoTick": true}),
        "a box, ticked or empty, has one thin neutral line (--field-line); the tick stays green: {got}"
    );
    assert_ne!(
        got["ring"][0], "none",
        "the focused checkbox has a ring: {got}"
    );
    assert_eq!(got["ring"], json!(["solid", "2px"]), "{got}");
    assert_eq!(
        got["label"],
        json!({"flips": true, "forAttr": true}),
        "a click on the label flips its checkbox: {got}"
    );
    assert_eq!(
        got["help"], true,
        "a click on the help line leaves the box as it was: {got}"
    );
    assert_eq!(
        got["every"],
        json!([
            ["Private review", true],
            ["Auto-fix", true],
            ["Auto-push", true],
            ["Auto-rebase", true],
            ["Auto-merge", true],
            ["Automatic review", true],
            ["Approve when clear", true],
            ["Ask for reviewers", true],
            ["Post every reply", true],
            ["Ask again after fixes", true],
            ["Solve conflicts by itself", true],
            ["Suggest conflict fixes", true],
            ["Look into failing checks", true],
        ]),
        "every toggle is a checkbox row, a lone one too: {got}"
    );
}

#[test]
fn a_groups_switches_are_checkboxes_in_one_column_on_a_wide_page() {
    check(1240);
}

#[test]
fn a_groups_switches_are_checkboxes_in_one_column_on_a_narrow_page() {
    check(720);
}

/// No section keeps a switch: the toggle in a row, a repo, the phone box and the Claude Code tools are checkboxes.
#[test]
fn no_settings_section_keeps_a_switch() {
    let (_s, server) = started();
    let script = r#"return {page: !!document.querySelector('.cfgsec'), switches: document.querySelectorAll('.switch, .track').length,
      boxes: document.querySelectorAll('input.cb').length, bare: [...document.querySelectorAll('.cfgsec input[type=checkbox]:not(.cb)')].map(i => i.name || i.id)};"#;
    for section in [
        "general",
        "github",
        "checking",
        "automation",
        "reviews",
        "usage",
        "tickets",
        "repos",
        "jira",
        "updates",
        "claude",
        "phone",
    ] {
        let Some(got) = browser::run_at(&server, &format!("/settings/{section}"), 1240, script)
        else {
            return;
        };
        assert_eq!(got["page"], true, "{section}: {got}");
        assert_eq!(got["switches"], 0, "{section} still has a switch: {got}");
        assert_eq!(
            got["bare"].as_array().map(Vec::len),
            Some(0),
            "{section}: {got}"
        );
    }
}

/// The rules a stylesheet has for `selector` that are :hover rules, as `[selectorText, cssText]`.
const HOVER_RULES: &str = r#"
  const flat = list => list.flatMap(r => r.cssRules ? [r, ...flat([...r.cssRules])] : [r]);
  const rules = flat([...document.styleSheets].flatMap(s => [...s.cssRules])).filter(r => r.selectorText);
  const hover = word => rules.filter(r => r.selectorText.includes(':hover') && r.selectorText.includes(word));
  const wash = r => /color-mix\(in srgb, var\(--text\) 5%, transparent\)/.test(r.style.backgroundColor + r.style.background);
"#;

/// The row under the pointer has a faint wash (the text colour at 5 %, as My PRs' rows) and the hand. On a checkbox row
/// the wash covers only the box and the label, not the help line under it or the empty width; on a repo row the whole row.
#[test]
fn the_row_under_the_pointer_gets_a_faint_wash_and_the_hand() {
    let (_s, server) = started();
    let script = format!(
        r#"{HOVER_RULES}
  const head = [...document.querySelectorAll('.agroup')].find(h => h.textContent === 'Your PRs');
  const row = head.nextElementSibling, r = row.getBoundingClientRect(), box = row.querySelector('input.cb').getBoundingClientRect();
  const group = document.querySelector('.cfgsec').getBoundingClientRect();
  const hand = el => getComputedStyle(el).cursor;
  return {{rowWash: hover('.swf').some(wash), fits: r.width < group.width / 2 && r.left <= box.left,
    hand: [hand(row.querySelector('.name')), hand(row.querySelector('input.cb'))]}};"#
    );
    let Some(got) = browser::run_at(&server, "/settings/automation", 1240, &script) else {
        return;
    };
    assert_eq!(
        got["rowWash"], true,
        "a checkbox row has a faint wash on hover: {got}"
    );
    assert_eq!(
        got["fits"], true,
        "the wash covers the box and label only: {got}"
    );
    assert_eq!(
        got["hand"],
        json!(["pointer", "pointer"]),
        "the pointer hand: {got}"
    );

    let script = format!(
        r#"{HOVER_RULES}
  const row = document.querySelector('.repo-row'), r = row.getBoundingClientRect(), list = document.getElementById('repo-list').getBoundingClientRect();
  return {{rowWash: hover('.repo-row').some(wash), whole: Math.abs(r.width - list.width) < 3, hand: getComputedStyle(row.querySelector('summary.rhead')).cursor}};"#
    );
    let got = browser::run_at(&server, "/settings/repos", 1240, &script).expect("a browser");
    assert_eq!(
        got["rowWash"], true,
        "a repo row has the same wash on hover: {got}"
    );
    assert_eq!(got["whole"], true, "the whole row: {got}");
    assert_eq!(got["hand"], "pointer", "the row opens the repo: {got}");
}

/// "Read my plan's usage" is a box row like every other: its box left of its own title, on the one left edge of the
/// rows, the numbers under it. Key, name of the field and its off value stay (`usage.read`, a hidden 0 before it).
#[test]
fn read_my_plans_usage_is_a_box_row_with_the_numbers_under_it() {
    let (_s, server) = started();
    let script = r#"
  const row = document.getElementById('read-my-plan-s-usage'), box = row.querySelector('input.cb'), name = row.querySelector('.name');
  const b = box.getBoundingClientRect(), n = name.getBoundingClientRect();
  const numbers = document.getElementById('usage-numbers').getBoundingClientRect();
  const edges = [...document.querySelectorAll('.field.swf input.cb')].map(i => Math.round(i.getBoundingClientRect().left));
  return {box: [row.classList.contains('swf'), box.name, box.type, row.querySelector('input[type=hidden]').name, name.tagName],
    left: b.right <= n.left && Math.abs((b.top + b.bottom) / 2 - (n.top + n.bottom) / 2) < 3,
    under: numbers.top >= n.bottom && numbers.left >= b.left,
    edge: edges.every(e => e === edges[0]), alone: row.querySelectorAll('.cb').length === 1, help: row.nextElementSibling.matches('.fhelp')};"#;
    let Some(got) = browser::run_at(&server, "/settings/usage", 1240, script) else {
        return;
    };
    assert_eq!(
        got["box"],
        json!([true, "usage.read", "checkbox", "usage.read", "LABEL"]),
        "{got}"
    );
    assert_eq!(got["left"], true, "the box is left of its own title: {got}");
    assert_eq!(got["under"], true, "the numbers sit under it: {got}");
    assert_eq!(got["edge"], true, "one left edge for every box: {got}");
    assert_eq!(got["alone"], true, "{got}");
    assert_eq!(got["help"], true, "its help line stays under it: {got}");
}
