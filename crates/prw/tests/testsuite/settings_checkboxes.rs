//! Settings' switches in a group as IntelliJ-style checkboxes, one column at every width (the maintainer, 2026-11-07:
//! "what if we replace toggles with checkboxes and make vertical spacing between labels smaller, tighter, like in
//! intellij"; quiz pick "1: checkboxes, one column"). The group's title has a 1 px line running right from it; under
//! it the rows stand 29 px apart, inset 20 px: a checkbox, the label, the "?". A click on the label flips the
//! checkbox, a click on the "?" does not. Each runs in headless Chrome against the real server (`common/browser.rs`).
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
  for (let e = head.nextElementSibling; e && e.classList.contains('swf'); e = e.nextElementSibling) cells.push(e);
  const box = cells.map(c => c.getBoundingClientRect());
  const input = c => c.querySelector('input[type=checkbox]');
  const out = {};
  out.main = Math.round(document.querySelector('.cfgmain').getBoundingClientRect().width);
  out.order = cells.map(c => c.dataset.name);
  out.checkboxes = cells.every(c => input(c) && !c.querySelector('.track, .switch'));
  out.pitch = box.slice(1).map((b, i) => Math.round(b.top - box[i].top));
  out.oneColumn = box.every(b => Math.abs(b.left - box[0].left) < 1);
  const sideLeft = head.getBoundingClientRect().left;
  out.inset = Math.round(input(cells[0]).getBoundingClientRect().left - sideLeft);
  const at = cells.map(c => [input(c), c.querySelector('.name'), c.querySelector('.swhelp')].map(e => e.getBoundingClientRect()));
  out.parts = at.every(([i, n, h]) => i.right <= n.left && n.right <= h.left && i.width >= 13);
  out.weight = getComputedStyle(cells[0].querySelector('.name')).fontWeight;
  const line = getComputedStyle(head, '::after'), title = head.getBoundingClientRect();
  out.line = [line.height, line.backgroundColor !== 'rgba(0, 0, 0, 0)', Math.round(parseFloat(line.width)) > 100,
    Math.abs(title.right - document.querySelector('.cfgsec').getBoundingClientRect().right) < 1];
  const probe = document.createElement('i'); probe.style.color = 'var(--primary-ink)'; document.body.append(probe);
  const on = input(cells[0]), off = input(cells[1]); on.checked = true; off.checked = false;
  const green = getComputedStyle(probe).color, onStyle = getComputedStyle(on), offStyle = getComputedStyle(off);
  out.box = {
    tick: getComputedStyle(on, '::after').borderRightColor === green,
    border: onStyle.borderTopColor === green,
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
  const help = cells[3].querySelector('.swhelp'), r = help.getBoundingClientRect();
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
        got["pitch"],
        json!([29, 29, 29, 29]),
        "rows 29 px apart: {got}"
    );
    assert_eq!(got["oneColumn"], true, "one column at {width} px: {got}");
    assert_eq!(got["inset"], 20, "rows inset 20 px under the title: {got}");
    assert_eq!(got["parts"], true, "checkbox, then label, then ?: {got}");
    assert_eq!(got["weight"], "400", "the label is regular weight: {got}");
    assert_eq!(
        got["line"],
        json!(["1px", true, true, true]),
        "a 1 px line runs right from the title to the content edge: {got}"
    );
    assert_eq!(
        got["box"],
        json!({"tick": true, "border": true, "darkFill": true, "emptyHasNoTick": true}),
        "a checked box keeps the dark fill of an empty one, with a green tick and border: {got}"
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
    assert_eq!(got["help"], true, "a click on the ? leaves it: {got}");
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
