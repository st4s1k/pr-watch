//! A My PRs card in Your call says the call once (minestrip.js, mineowners.js, readyfold.js, mineopen.js, owner.js,
//! teamcomments.js) and its Fix step names who holds the ticket. The orders#182 shape with made-up names: three findings
//! settled, one reviewer comment open, two fix sessions ended. The page's own code draws the card in Chrome.
use crate::common::browser;
use crate::common::server::Server;

use serde_json::Value;
use testkit::Sandbox;

/// The card and its view, as page code; `more` changes the card's fields.
const SETUP: &str = r##"
window.ICON = window.ICON || {robot: "", spinner: ""};
window.mineState = window.mineState || (pr => ({kind: "other", word: "", colour: "amber", rank: 1, needs: true}));   // the page's own is in index.html
const view = {when: () => "17:23", seconds: () => 60, span: () => "1 min", local: true};
const thread = {id: "t1", label: "c1", path: "src/orders.rs", line: 12, by: "lena", url: "#", kind: "line",
  comments: [{by: "lena", text: "Rename it, the name lies.", at: "2026-11-08T09:00:00Z"}]};
const found = (n, said) => ({id: "f" + n, severity: "minor", problem: "A name is unclear.", file: "a.rs", line: n, mark: "done"});
const say = "2 fix sessions ended, 1 comment still open";
const card = more => Object.assign({repo: "acme-orders", number: 182, state: "your_call", current: true, calls: [], ci: {state: "green"},
  review: {reviewedAt: "2026-11-08T08:00:00Z", findings: [found(1), found(2), found(3)]}, live: [],
  fromReviewers: {threads: [thread], changesRequested: []},
  thread: {owners: {}, tell: {state: "ended", session: null, name: null, ended: {name: "fix-ORD-012-orders-182"}, also: [], menu: []}},
  ready: {ready: false, approval: false, missing: [], line: {state: "not", left: 2, checks: false, items: [
    {point: 2, kind: "comments", say: "1 comment open · you", owner: "you", n: 1},
    {point: 7, kind: "calls", say: say + " · you", owner: "you"}]}}}, more);
const held = who => ({[thread.label]: {kind: "holds", who, since: "2026-11-08T09:00:00Z"}});
const draw = pr => { const el = document.createElement("div"); el.innerHTML = readyFold.html(pr, view); return el; };
const step = pr => mineStrip.stages(pr, view).find(s => s.name === "Fix");
"##;

/// The gallery in headless Chrome with SETUP and `script`; None where there is no Chrome.
fn page(script: &str) -> Option<Value> {
    let s = Sandbox::new(env!("CARGO_BIN_EXE_prw"));
    s.config(r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}]}"#);
    let server = Server::start(&s, &[]);
    let got = browser::run(&server, "/gallery", &format!("{SETUP}{script}"));
    server.stop();
    got
}

#[test]
fn the_fix_step_says_your_call_and_no_session_is_nowhere_in_it() {
    let Some(got) = page(r#"const st = step(card()); return {fact: st.fact, state: st.state};"#)
    else {
        return;
    };
    assert_eq!(got["fact"], "3 of 4 · your call", "{got}");
    assert_eq!(got["state"], "you", "{got}");
}

#[test]
fn the_comment_is_in_the_group_you_never_no_session() {
    let Some(got) = page(
        r#"return mineOwners.groups(card(), view).map(g => ({who: g.who, ids: g.items.map(i => i.id)}));"#,
    ) else {
        return;
    };
    assert_eq!(
        got,
        serde_json::json!([{"who": "You", "ids": ["c1"]}]),
        "{got}"
    );
}

#[test]
fn one_row_says_the_call_with_start_a_fix_session_beside_the_caret_and_nothing_under_the_fold() {
    let Some(got) = page(
        r#"const el = draw(card()), rows = [...el.querySelectorAll(".moitem")];
        const text = el.innerText || el.textContent;
        return {rows: rows.map(r => r.querySelector(".motitle").textContent), who: rows.map(r => r.querySelector(".rfwho").textContent),
          start: rows.map(r => !!r.querySelector(".morow .olink[data-owner-do=start]")),
          caret: rows.map(r => !!r.querySelector(".morow .moopen")),
          waits: /Waits for your call|Answer it in its box/.test(el.innerHTML), under: !!el.querySelector("details > .owneracts"),
          begin: ownerUi.begin(card(), view)};"#,
    ) else {
        return;
    };
    assert_eq!(
        got["rows"],
        serde_json::json!(["2 fix sessions ended, 1 comment still open"]),
        "{got}"
    );
    assert!(got["who"][0].as_str().unwrap().ends_with("You"), "{got}");
    assert_eq!(got["start"], serde_json::json!([true]), "{got}");
    assert_eq!(got["caret"], serde_json::json!([true]), "{got}");
    assert_eq!(got["waits"], false, "{got}");
    assert_eq!(got["under"], false, "{got}");
    assert_eq!(
        got["begin"], "",
        "the row has it, not the line under the fold: {got}"
    );
}

#[test]
fn the_row_is_open_at_first_with_mark_and_copy_as_prompt_and_the_box_says_mark() {
    let Some(got) = page(
        r#"const el = draw(card()), body = el.querySelector(".mobody");
        return {open: !body.hidden, mark: body.innerHTML.includes("Mark"), copy: body.innerHTML.includes("Copy as prompt"),
          open_word: body.innerHTML.includes(">Open<"), text: body.textContent.includes("Rename it")};"#,
    ) else {
        return;
    };
    assert_eq!(got["open"], true, "{got}");
    assert_eq!(got["mark"], true, "{got}");
    assert_eq!(got["copy"], true, "{got}");
    assert_eq!(
        got["open_word"], false,
        "the box says Mark, not Open: {got}"
    );
    assert_eq!(got["text"], true, "the comment's text shows: {got}");
}

#[test]
fn a_card_in_your_call_with_no_comment_keeps_its_reason_row() {
    let Some(got) = page(
        r#"const pr = card({fromReviewers: {threads: [], changesRequested: []}, ready: {ready: false, approval: true, missing: [], line: {state: "not", left: 1, checks: false, items: [
          {point: 7, kind: "calls", say: "Waits for your call · you", owner: "you"}]}}});
        const el = draw(pr);
        return {rows: [...el.querySelectorAll(".moitem .motitle")].map(t => t.textContent), box: el.innerHTML.includes("Answer it in its box")};"#,
    ) else {
        return;
    };
    assert_eq!(
        got["rows"],
        serde_json::json!(["Waits for your call"]),
        "{got}"
    );
    assert_eq!(got["box"], false, "{got}");
}

#[test]
fn under_a_hold_the_fix_step_names_your_session_in_full_and_hovers_the_fix_session() {
    let Some(got) = page(
        r#"const tell = {state: "telling", session: "s1", name: "fix-ORD-012-orders-182", also: [], menu: []};
        const pr = (who, t) => card({state: "fixing", thread: {owners: held(who), tell: t}});
        const html = p => mineStrip.html(p, view);
        const hover = p => (new DOMParser().parseFromString(html(p), "text/html").querySelector(".mstage:nth-child(2) .mfact") || {}).title;
        const long = "ORD-012-orders-with-a-very-long-name";
        return {told: step(pr("ORD-012-orders", tell)).fact, hover: hover(pr("ORD-012-orders", tell)),
          none: step(pr("ORD-012-orders", null)).fact, noHover: hover(pr("ORD-012-orders", null)),
          long: step(pr(long, tell)).fact, unheld: step(card({state: "fixing", thread: {owners: {}, tell}})).fact,
          unheldHover: hover(card({state: "fixing", thread: {owners: {}, tell}}))};"#,
    ) else {
        return;
    };
    assert_eq!(got["told"], "3 of 4 · with ORD-012-orders", "{got}");
    assert_eq!(
        got["hover"], "fix-ORD-012-orders-182 waits; it starts when your session lets go",
        "{got}"
    );
    assert_eq!(got["none"], "3 of 4 · with ORD-012-orders", "{got}");
    assert!(got["noHover"].as_str().unwrap_or("").is_empty(), "{got}");
    assert_eq!(
        got["long"], "3 of 4 · with ORD-012-orders-with-a-very-long-name",
        "{got}"
    );
    assert!(
        got["unheld"]
            .as_str()
            .unwrap()
            .ends_with("with fix-ORD-012-orders-182")
            || got["unheld"].as_str().unwrap().ends_with("with 182"),
        "{got}"
    );
    assert!(
        got["unheldHover"].as_str().unwrap_or("").is_empty(),
        "{got}"
    );
}

#[test]
fn a_held_ticket_rows_stay_plain_text_with_no_name_menu() {
    let Some(got) = page(
        r#"const tell = {state: "telling", session: "s1", name: "fix-ORD-012-orders-182", also: [], menu: [{session: "s7", name: "ORD-7"}]};
        const el = draw(card({state: "fixing", thread: {owners: held("ORD-012-orders"), tell}}));
        const html = el.innerHTML;
        return {pick: html.includes("data-fold-pick"), switchTo: html.includes("Switch to"), stop: html.includes("Stop telling")};"#,
    ) else {
        return;
    };
    assert_eq!(got["pick"], false, "{got}");
    assert_eq!(got["switchTo"], false, "{got}");
    assert_eq!(got["stop"], false, "{got}");
}

#[test]
fn the_call_row_shows_the_open_comment_as_a_link_and_without_a_url_reads_as_before() {
    let Some(got) = page(
        r#"const link = {text: "Lena's comment", url: "https://github.com/acme/orders/pull/167#r1"};
        const withLink = card({ready: {ready: false, approval: false, missing: [], line: {state: "not", left: 2, checks: false, items: [
          {point: 2, kind: "comments", say: "1 comment open · you", owner: "you", n: 1},
          {point: 7, kind: "calls", say: say + " · you", owner: "you", link}]}}});
        const a = draw(withLink).querySelector(".moitem .molink"), plain = draw(card());
        return {text: a && a.textContent, href: a && a.getAttribute("href"), none: !plain.querySelector(".molink"),
          title: plain.querySelector(".moitem .motitle").textContent};"#,
    ) else {
        return;
    };
    assert_eq!(got["text"], "Lena's comment", "{got}");
    assert_eq!(
        got["href"], "https://github.com/acme/orders/pull/167#r1",
        "{got}"
    );
    assert_eq!(got["none"], true, "{got}");
    assert_eq!(
        got["title"], "2 fix sessions ended, 1 comment still open",
        "{got}"
    );
}
