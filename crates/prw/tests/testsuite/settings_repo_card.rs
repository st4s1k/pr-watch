//! A watched repo's card in Settings › Repos & rules, in headless Chrome: the whole head row opens it (a chevron on the
//! left, no "..." button), the Auto review switch is its own control and never opens it, and Stop watching is a red
//! button on one line. Without Google Chrome these tests say so and pass.
use crate::common;

use common::browser;
use common::server::Server;
use common::PRW;
use serde_json::json;
use testkit::Sandbox;

const CONFIG: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}, {"repo": "acme/billing", "name": "billing"}], "check_interval": 90}"#;

fn started() -> (Sandbox, Server) {
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    s.world(&json!({"answers": [{"args": ["api", "user"], "stdout": "me\n"}]}).to_string());
    let server = Server::start(&s, &[]);
    (s, server)
}

#[test]
fn the_whole_head_row_opens_the_card_and_the_switch_never_does() {
    let (_s, server) = started();
    let script = r#"
  const row = document.querySelector('.repo-row');
  const card = row.querySelector('details');
  const head = card.querySelector('summary');
  const box = head.getBoundingClientRect();
  const at = (x) => document.elementFromPoint(x, box.top + box.height / 2);
  const out = {};
  out.moreButton = !!row.querySelector('.rmore');
  out.inputInHead = head.querySelectorAll('input, button, label').length;
  out.chevron = getComputedStyle(head, '::before').display;
  out.start = [...card.children].map((c) => c.tagName)[0];
  // a point in the empty middle of the head row
  const middle = at(box.left + box.width * 0.55);
  out.middleIsHead = head.contains(middle);
  middle.click();
  out.afterOneClick = card.open;
  at(box.left + box.width * 0.55).click();
  out.afterTwoClicks = card.open;
  // the name and the chevron open it too
  head.querySelector('.rname').click();
  out.afterName = card.open;
  head.querySelector('.rname').click();
  // the Auto review switch is its own control, outside the summary
  const sw = row.querySelector('.rsw input[type=checkbox]');
  const label = sw.closest('label');
  const lbox = label.getBoundingClientRect();
  const hit = document.elementFromPoint(lbox.left + lbox.width / 2, lbox.top + lbox.height / 2);
  out.switchHit = label.contains(hit) && !head.contains(hit);
  const was = sw.checked;
  hit.click();
  out.switchFlipped = sw.checked !== was;
  out.openAfterSwitch = card.open;
  // the name never runs under the switch
  out.noOverlap = head.querySelector('.rid').getBoundingClientRect().right <= lbox.left;
  return out;"#;
    let Some(got) = browser::run(&server, "/settings/repos", script) else {
        return;
    };
    assert_eq!(got["moreButton"], false, "the ... button is gone: {got}");
    assert_eq!(got["inputInHead"], 0, "the head holds no control: {got}");
    assert_ne!(got["chevron"], "none", "the shared caret shows: {got}");
    assert_eq!(got["middleIsHead"], true, "{got}");
    assert_eq!(
        got["afterOneClick"], true,
        "a click on the row opens it: {got}"
    );
    assert_eq!(
        got["afterTwoClicks"], false,
        "a second click closes it: {got}"
    );
    assert_eq!(got["afterName"], true, "{got}");
    assert_eq!(got["switchHit"], true, "{got}");
    assert_eq!(got["switchFlipped"], true, "{got}");
    assert_eq!(
        got["openAfterSwitch"], false,
        "the switch never opens it: {got}"
    );
    assert_eq!(
        got["noOverlap"], true,
        "the name stays clear of the switch: {got}"
    );
    server.stop();
}

#[test]
fn stop_watching_is_a_red_button_on_one_line_that_waits_for_save() {
    let (_s, server) = started();
    let script = r#"
  const row = document.querySelector('.repo-row');
  const card = row.querySelector('details');
  card.open = true;
  const stop = row.querySelector('[data-stop-repo]');
  const out = {};
  out.text = stop.textContent.trim();
  out.danger = stop.classList.contains('danger');
  out.oneLine = stop.getBoundingClientRect().height < 40;
  out.inValueColumn = stop.getBoundingClientRect().left >= row.querySelector('input[name="repos.name"]').getBoundingClientRect().left - 1;
  // a new repo says its own name
  document.getElementById('repo-find').value = 'acme/ledger';
  document.getElementById('repo-add').click();
  const rows = document.querySelectorAll('#repo-list .repo-row');
  out.added = rows[rows.length - 1].querySelector('[data-stop-repo]').textContent.trim();
  // pressing it greys the row, closes the card and asks nothing
  stop.click();
  out.stopped = row.classList.contains('stopped');
  out.closed = !card.open;
  out.undo = !!row.querySelector('[data-undo-stop]');
  out.headInert = getComputedStyle(row.querySelector('summary')).pointerEvents;
  return out;"#;
    let Some(got) = browser::run(&server, "/settings/repos", script) else {
        return;
    };
    assert_eq!(got["text"], "Stop watching orders", "{got}");
    assert_eq!(got["danger"], true, "{got}");
    assert_eq!(got["oneLine"], true, "{got}");
    assert_eq!(got["inValueColumn"], true, "{got}");
    assert_eq!(got["added"], "Stop watching ledger", "{got}");
    assert_eq!(got["stopped"], true, "{got}");
    assert_eq!(got["closed"], true, "{got}");
    assert_eq!(got["undo"], true, "{got}");
    assert_eq!(
        got["headInert"], "none",
        "a stopped row's head is inert: {got}"
    );
    server.stop();
}

#[test]
fn a_phone_card_has_no_sideways_scroll_with_the_switch_on_its_own_line() {
    let (_s, server) = started();
    let script = r#"
  const row = document.querySelector('.repo-row');
  row.querySelector('details').open = true;
  const sw = row.querySelector('.rsw');
  const head = row.querySelector('summary').getBoundingClientRect();
  return {scroll: document.documentElement.scrollWidth <= document.documentElement.clientWidth,
    below: sw.getBoundingClientRect().top >= head.bottom - 1, position: getComputedStyle(sw).position};"#;
    let Some(got) = browser::run_at(&server, "/settings/repos", 390, script) else {
        return;
    };
    assert_eq!(got["scroll"], true, "{got}");
    assert_eq!(got["position"], "static", "{got}");
    assert_eq!(got["below"], true, "{got}");
    server.stop();
}

#[test]
fn every_label_in_the_card_stays_on_one_line() {
    let (_s, server) = started();
    let script = r#"
  const card = document.querySelector('.repo-row details');
  card.open = true;
  return [...card.querySelectorAll('.rfields > label')].map((label) => {
    const range = document.createRange();
    range.selectNodeContents(label.firstChild);
    return [label.firstChild.textContent.trim(), range.getClientRects().length];
  });"#;
    let Some(got) = browser::run(&server, "/settings/repos", script) else {
        return;
    };
    let labels = got.as_array().unwrap();
    assert_eq!(labels.len(), 4, "{got}");
    for one in labels {
        assert_eq!(one[1], 1, "{} wraps: {got}", one[0]);
    }
    server.stop();
}

/// The Auto review box in a repo row is the same box as every other Settings checkbox (`.cb`): not the browser's own.
#[test]
fn the_repo_rows_checkbox_looks_like_the_checkboxes_of_a_group() {
    let (_s, server) = started();
    let script = r#"
  const box = [...document.querySelectorAll('input.cb:checked')][0];
  const look = getComputedStyle(box);
  const after = getComputedStyle(box, '::after');
  return {found: !!box, look: ['appearance', 'width', 'height', 'borderTopWidth', 'borderTopColor', 'borderRadius', 'backgroundColor']
    .map((key) => look[key]), tick: [after.content, after.borderRightColor, after.transform]};"#;
    let (Some(row), Some(group)) = (
        browser::run(&server, "/settings/repos", script),
        browser::run(&server, "/settings/automation", script),
    ) else {
        return;
    };
    assert_eq!(row["found"], true, "{row}");
    assert_eq!(group["found"], true, "{group}");
    assert_eq!(row["look"][0], "none", "not the browser's own box: {row}");
    assert_eq!(row["look"], group["look"], "{row} / {group}");
    assert_eq!(row["tick"], group["tick"], "{row} / {group}");
    server.stop();
}
