//! Settings' switches as boxes, two to a row when the page is wide (the maintainer, 2026-11-07: "switches with labels
//! could fit in two columns, in each group", "adaptive, go to single column when doesn't fit"; after a first pick of A,
//! a line between the columns, "I actually like this" of B). Each label-and-switch pair is a bordered box, the label and
//! its "?" at the left, the switch at the box's right edge. A group's boxes are one grid; the content column
//! (`.cfgmain`) decides: 520 px or more, two boxes to a row, less, one full-width box. Each runs in headless Chrome
//! against the real server (`common/browser.rs`).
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
  const grid = [...document.querySelectorAll('.agrid')].find(g => g.children.length === 5);
  const cells = [...grid.children];
  const box = cells.map(c => c.getBoundingClientRect()), edge = grid.getBoundingClientRect();
  const style = cells.map(c => getComputedStyle(c));
  const out = {};
  out.main = Math.round(document.querySelector('.cfgmain').getBoundingClientRect().width);
  const lone = [...document.querySelectorAll('.field.swf:not(.agrid > .field)')];
  out.lone = lone.map(c => [c.dataset.name, getComputedStyle(c).borderTopLeftRadius]);
  out.sideBySide = Math.abs(box[0].top - box[1].top) < 1 && box[1].left > box[0].left + 100;
  out.stacked = Math.abs(box[1].left - box[0].left) < 1 && box[1].top >= box[0].bottom;
  out.boxes = style.map(s => [s.borderTopWidth, s.borderRightWidth, s.borderBottomWidth, s.borderLeftWidth, s.borderTopLeftRadius].join(' '));
  out.filled = style.every(s => s.backgroundColor !== 'rgba(0, 0, 0, 0)');
  out.gaps = [Math.round(box[1].left - box[0].right), Math.round(box[2].top - box[0].bottom), Math.round(box[3].top - box[1].bottom)];
  out.stackGap = Math.round(box[1].top - box[0].bottom);
  const sw = cells.map(c => c.querySelector('.control').getBoundingClientRect()), name = cells[0].querySelector('.name').getBoundingClientRect();
  out.switchAtEdge = sw.every((s, i) => Math.abs(box[i].right - 13 - s.right) < 1.5);
  out.labelAtLeft = Math.abs(name.left - (box[0].left + 13)) < 1.5;
  out.lastWidth = [Math.round(box[4].width), Math.round(box[0].width), Math.round(edge.width)];
  out.order = cells.map(c => c.dataset.name);
  out.cursor = style[0].cursor;
  out.tint = [...document.styleSheets].some(s => [...s.cssRules].some(r => r.cssText.includes('.agrid > .field.swf:hover')));
  const reading = cells.map((c, i) => [Math.round(box[i].top), Math.round(box[i].left), c.dataset.name]).sort((a, b) => a[0] - b[0] || a[1] - b[1]).map(r => r[2]);
  out.reading = JSON.stringify(reading) === JSON.stringify(out.order);
  const boxes = [cells[2], cells[3]], boxes_at = boxes.map(c => c.getBoundingClientRect());
  const press = (c, dx) => { const r = c.getBoundingClientRect(); const hit = document.elementFromPoint(r.left + r.width * dx, r.top + r.height / 2); hit.click(); return hit; };
  const input = c => c.querySelector('input[type=checkbox]');
  const before = [input(cells[2]).checked, input(cells[3]).checked];
  const middle = press(cells[2], 0.5);
  const afterMiddle = input(cells[2]).checked;
  const hitCircle = document.elementFromPoint(...(r => [r.left + r.width / 2, r.top + r.height / 2])(cells[3].querySelector('.swhelp').getBoundingClientRect()));
  hitCircle.click();
  out.click = {middleFlips: afterMiddle !== before[0], middleHit: middle.className, circleHit: hitCircle.closest('.swhelp') !== null, circleLeavesIt: input(cells[3]).checked === before[1]};
  const circle = cells[1].querySelector('.swhelp'); circle.focus(); await sleep(50);
  const tip = circle.querySelector('.tip'), at = tip.getBoundingClientRect();
  out.tip = getComputedStyle(tip).display === 'block' && at.width > 0 && at.left >= 0 && at.right <= innerWidth;
  return out;"#;

#[test]
fn a_groups_switches_are_boxes_two_to_a_row_when_the_page_is_wide() {
    let (_s, server) = started();
    let Some(got) = browser::run_at(&server, "/settings/automation", 1240, SCRIPT) else {
        return;
    };
    assert!(got["main"].as_i64().unwrap() >= 520, "{got}");
    assert_eq!(
        got["lone"],
        json!([["Ask for reviewers", "0px"]]),
        "a switch alone in its group stays a plain row: {got}"
    );
    assert_eq!(
        got["sideBySide"], true,
        "the second box is beside the first: {got}"
    );
    assert_eq!(
        got["boxes"],
        json!(vec!["1px 1px 1px 1px 6px"; 5]),
        "each pair has its own border: {got}"
    );
    assert_eq!(got["filled"], true, "{got}");
    assert_eq!(
        got["gaps"],
        json!([8, 8, 8]),
        "8 px between boxes, no line between columns: {got}"
    );
    assert_eq!(
        got["switchAtEdge"], true,
        "the switch is at the box's right edge: {got}"
    );
    assert_eq!(
        got["labelAtLeft"], true,
        "the label starts at the box's left: {got}"
    );
    let last = got["lastWidth"].as_array().unwrap();
    assert_eq!(
        last[0], last[1],
        "an odd last box is as wide as the others, half a row: {got}"
    );
    assert!(
        last[0].as_i64().unwrap() * 2 < last[2].as_i64().unwrap() + 10,
        "{got}"
    );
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
        got["reading"], true,
        "left, then right, then the next row: the page's order is the order it happens in: {got}"
    );
    assert_eq!(got["cursor"], "pointer", "{got}");
    assert_eq!(got["tint"], true, "a box tints under the pointer: {got}");
    assert_eq!(
        got["click"],
        json!({"middleFlips": true, "middleHit": "name", "circleHit": true, "circleLeavesIt": true}),
        "a click in the box flips its switch, the ? does not: {got}"
    );
    assert_eq!(
        got["tip"], true,
        "the ? of a right-hand box opens its tip inside the window: {got}"
    );
}

#[test]
fn a_groups_switches_are_one_full_width_box_each_when_the_page_is_narrow() {
    let (_s, server) = started();
    let Some(got) = browser::run_at(&server, "/settings/automation", 720, SCRIPT) else {
        return;
    };
    assert!(got["main"].as_i64().unwrap() < 520, "{got}");
    assert_eq!(
        got["stacked"], true,
        "the second box is under the first: {got}"
    );
    assert_eq!(got["stackGap"], 8, "8 px between rows: {got}");
    let last = got["lastWidth"].as_array().unwrap();
    assert_eq!(last[0], last[2], "a box takes the whole row: {got}");
    assert_eq!(got["switchAtEdge"], true, "{got}");
}
