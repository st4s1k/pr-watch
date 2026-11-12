//! The My PRs band is drawn by `prw` (crates/features/cards/src/mineband.rs, `GET /my-prs`): its order, its counts,
//! each card's row and whether it is open. A fold you pressed is kept in the page's small memory until the card's
//! word changes. The page only adds the parts it still draws: mineband.js asks for the band and fills its places,
//! minecard.js puts the opened card's parts under a row, and minerow.js lost the counts and sends a row's press.
use crate::common;

use common::ghworld::{node, open_prs};
use common::server::Server;
use common::ticketworld::T0;
use common::PRW;
use prw_cards::{mineband, minestate};
use prw_core::clock;
use serde_json::{json, Value};
use testkit::Sandbox;

const NOW: &str = "2026-11-02T10:00:00Z";

/// A status with these entries of `myPrs` and `more` beside them, each entry with its state as `prw serve` adds it.
fn status(prs: Value, more: Value) -> Value {
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    let mut answer = more;
    answer["myPrs"] = prs;
    minestate::on_cards(&mut answer, now());
    answer
}

fn now() -> i64 {
    clock::parse(NOW).unwrap()
}

/// An entry of `myPrs`: `number` of orders, last moved at `active`, with `more` over it.
fn pr(number: u64, active: &str, more: Value) -> Value {
    let mut pr = json!({"repo": "orders", "number": number, "title": format!("PR {number}"), "lines": 40,
        "url": format!("https://github.example/acme/orders/pull/{number}"), "activeAt": active});
    for (key, value) in more.as_object().unwrap() {
        pr[key] = value.clone();
    }
    pr
}

/// What makes an entry's review one of its head that left `findings`.
fn reviewed(findings: Value) -> Value {
    json!({"current": true, "review": {"findings": findings, "reviewedAt": "2026-11-02T09:22:00Z"}})
}

fn band(answer: &Value) -> Value {
    mineband::band(answer, &|_| None, now())
}

fn keys(band: &Value) -> Vec<&str> {
    let cards = band["cards"].as_array().unwrap();
    cards
        .iter()
        .map(|card| card["key"].as_str().unwrap())
        .collect()
}

#[test]
fn the_band_puts_calls_first_then_rank_then_newest() {
    let call = json!({"calls": [{"key": "call:f2"}]});
    let open = reviewed(json!([{"id": "f1"}]));
    let prs = json!([
        pr(1, "2026-11-02T09:00:00Z", reviewed(json!([]))),
        pr(2, "2026-11-02T08:00:00Z", open.clone()),
        pr(3, "2026-11-02T07:00:00Z", call.clone()),
        pr(4, "2026-11-02T09:30:00Z", call),
        pr(5, "2026-11-02T09:50:00Z", open),
        pr(6, "2026-11-02T09:55:00Z", json!({"queued": {"place": 1}})),
    ]);
    let drawn = band(&status(prs.clone(), json!({})));
    assert_eq!(
        keys(&drawn),
        ["orders#4", "orders#3", "orders#5", "orders#2", "orders#6", "orders#1"],
        "your calls, newest first; then findings, the queue and the clean one"
    );
    assert_eq!(drawn["count"], 6);
    assert_eq!(
        drawn["counts"],
        json!([
            {"count": 2, "word": "need you", "strong": true},
            {"count": 1, "word": "queued", "strong": false},
            {"count": 2, "word": "not reviewed", "strong": false},
            {"count": 1, "word": "clean", "strong": false},
        ])
    );
    assert_eq!(drawn["writes"], false);
    let merging = band(&status(prs, json!({"autoMerge": {"on": true}})));
    assert_eq!(merging["writes"], true, "Auto-merge sends to GitHub");
    let none = band(&status(json!([]), json!({"autoRebase": {"on": true}})));
    assert_eq!(
        (&none["count"], &none["counts"], &none["writes"]),
        (&json!(0), &json!([]), &json!(true))
    );
}

#[test]
fn a_card_opens_by_the_rule_until_a_press_and_again_when_its_word_changes() {
    let open = reviewed(json!([{"id": "f1"}]));
    let mut called = reviewed(json!([]));
    called["calls"] = json!([{"key": "call:f2"}]);
    let answer = status(
        json!([
            pr(1, "2026-11-02T09:00:00Z", reviewed(json!([]))),
            pr(2, "2026-11-02T08:00:00Z", open),
            pr(3, "2026-11-02T07:00:00Z", called),
        ]),
        json!({}),
    );
    let opens = |answer: &Value, kept: &dyn Fn(&str) -> Option<Value>| -> Vec<(String, bool)> {
        let drawn = mineband::band(answer, kept, now());
        let cards = drawn["cards"].as_array().unwrap();
        let open = |card: &Value| {
            (
                card["key"].as_str().unwrap().to_string(),
                card["open"] == true,
            )
        };
        cards.iter().map(open).collect()
    };
    let said = |key: &str, open: bool| (key.to_string(), open);
    assert_eq!(
        opens(&answer, &|_| None),
        [
            said("orders#3", true),
            said("orders#2", true),
            said("orders#1", false)
        ],
        "a call and what needs you are open, the rest folded"
    );

    let folded = mineband::fold(&answer, "orders#2", false).unwrap();
    assert_eq!(
        folded,
        json!({"open": false, "kind": "findings 1 finding needs"})
    );
    let opened = mineband::fold(&answer, "orders#1", true).unwrap();
    assert_eq!(opened, json!({"open": true, "kind": "clean Nothing found"}));
    assert_eq!(mineband::fold(&answer, "orders#9", true), None);
    let kept = |key: &str| match key {
        "orders#2" => Some(folded.clone()),
        "orders#1" => Some(opened.clone()),
        _ => None,
    };
    assert_eq!(
        opens(&answer, &kept),
        [
            said("orders#3", true),
            said("orders#2", false),
            said("orders#1", true)
        ],
        "your press is kept"
    );
    assert_eq!(
        mineband::band(&answer, &kept, now())["stale"],
        json!([]),
        "both still hold"
    );

    let other =
        |key: &str| (key == "orders#2").then(|| json!({"open": false, "kind": "queued Queued"}));
    assert_eq!(
        opens(&answer, &other)[1],
        said("orders#2", true),
        "kept for another word: the rule again"
    );
    assert_eq!(
        mineband::band(&answer, &other, now())["stale"],
        json!(["orders#2"]),
        "and that fold is to be forgotten: it must not come back with its word"
    );

    // the minutes an item is stuck are not a new word
    let stuck = |since: &str| {
        let mut late = reviewed(json!([{"id": "f1"}]));
        late["thread"] = json!({"owners": {"f1": {"kind": "stuck", "since": since}}});
        status(json!([pr(2, "2026-11-02T08:00:00Z", late)]), json!({}))
    };
    let (before, after) = (stuck("2026-11-02T09:40:00Z"), stuck("2026-11-02T09:30:00Z"));
    let kept = mineband::fold(&before, "orders#2", false).unwrap();
    assert_eq!(kept["kind"], "findings 1 finding needs");
    assert_eq!(
        opens(&after, &|_| Some(kept.clone())),
        [said("orders#2", false)]
    );
}

#[test]
fn a_row_says_its_mark_its_fact_and_its_age() {
    let ready = |state: &str, kind: &str| json!({"line": {"state": state, "left": 2, "checks": true, "items": [{"kind": kind}]}, "missing": []});
    let mut clean = reviewed(json!([]));
    clean["ready"] = ready("not", "approval");
    clean["head"] = json!("abc1234def");
    let mark = json!({"who": "Lena", "what": "an answer", "link": "https://chat.example/1", "linkName": "Slack"});
    let mut yours = reviewed(json!([{"id": "f1"}]));
    yours["wait"] = json!({"mark": {"who": "you", "yours": true, "what": "ask QA"}});
    let prs = json!([
        pr(1, "2026-11-02T06:59:00Z", clean),
        pr(
            2,
            "2026-11-02T09:58:00Z",
            json!({"queued": {"place": 1, "pushes": true, "quietUntil": "2026-11-02T10:07:00Z"}})
        ),
        pr(3, "2026-11-02T09:00:00Z", json!({"wait": {"mark": mark}})),
        pr(
            4,
            "2026-11-02T09:00:00Z",
            json!({"background": {"phase": "reviewing", "startedAt": "2026-11-02T09:41:00Z"},
            "ready": ready("not", "reviewing"), "draft": true})
        ),
        pr(5, "2026-11-02T09:00:00Z", yours),
        pr(
            6,
            "",
            json!({"behindMain": {"branch": "main"}, "stale": true})
        ),
    ]);
    let answer = status(prs, json!({}));
    let drawn = band(&answer);
    let card = |number: u64| {
        let cards = drawn["cards"].as_array().unwrap();
        let found = cards.iter().find(|card| card["number"] == number);
        found.unwrap().clone()
    };
    let none = json!({"text": "", "link": null, "linkName": null, "ready": null, "left": null, "checks": false,
        "quiet": null});
    let fact = |more: Value| {
        let mut fact = none.clone();
        for (key, value) in more.as_object().unwrap() {
            fact[key] = value.clone();
        }
        fact
    };

    let one = card(1);
    assert_eq!(
        one,
        json!({"key": "orders#1", "id": "mine-orders-1", "repo": "orders", "number": 1, "title": "PR 1",
            "url": "https://github.example/acme/orders/pull/1", "lines": 40, "draft": false, "head7": "abc1234",
            "stale": false, "colour": "green", "word": "Nothing found", "icon": null, "tip": "", "mark": "idle",
            "calls": 0, "activeAt": "2026-11-02T06:59:00Z", "age": "3 h", "old": true, "open": false,
            "fact": fact(json!({"ready": "not", "left": 2, "checks": true}))}),
        "a folded card says how ready it is"
    );
    let two = card(2);
    assert_eq!(
        (&two["mark"], &two["age"], &two["old"]),
        (&json!("idle"), &json!("2 min"), &json!(false))
    );
    assert_eq!(
        two["fact"],
        fact(
            json!({"quiet": "2026-11-02T10:07:00Z", "text": "waits until you stop pushing · starts 10:07"})
        ),
        "the wait's end ticks on"
    );
    let three = card(3);
    assert_eq!(
        (&three["mark"], &three["colour"]),
        (&json!("you"), &json!("amber"))
    );
    assert_eq!(
        three["fact"],
        fact(json!({"text": "an answer", "link": "https://chat.example/1", "linkName": "Slack"})),
        "a wait mark's own line"
    );
    let four = card(4);
    assert_eq!(
        (&four["mark"], &four["icon"], &four["draft"]),
        (&json!("run"), &json!("spinner"), &json!(true))
    );
    assert_eq!(
        four["fact"],
        fact(json!({"text": "since 09:41"})),
        "a review that runs says it itself"
    );
    let five = card(5);
    assert_eq!(
        (&five["word"], &five["open"], &five["fact"]),
        (&json!("Your go"), &json!(true), &Value::Null),
        "your own mark's line shows only while the card is folded"
    );
    let six = card(6);
    assert_eq!(
        (
            &six["mark"],
            &six["age"],
            &six["old"],
            &six["stale"],
            &six["fact"]
        ),
        (
            &json!("fix"),
            &Value::Null,
            &json!(false),
            &json!(true),
            &Value::Null
        ),
        "no time known, and nothing to say after its number"
    );

    // open, a ready line is the fold's under the row, not the row's
    let opened = mineband::band(&answer, &|key| mineband::fold(&answer, key, true), now());
    let first = &opened["cards"].as_array().unwrap();
    let one = first.iter().find(|card| card["number"] == 1).unwrap();
    assert_eq!((&one["open"], &one["fact"]), (&json!(true), &Value::Null));
    let limit = status(
        json!([pr(1, "2026-11-02T06:59:00Z", json!({}))]),
        json!({"limits": {"ageOld": 86400}}),
    );
    assert_eq!(
        band(&limit)["cards"][0]["old"],
        false,
        "the status names the limit"
    );
}

/// A sandbox that watches orders, checked once with `prs` open.
fn watching(prs: &[(u32, Value)]) -> Sandbox {
    let s = Sandbox::new(PRW);
    s.config(
        r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}], "check_interval": 0,
        "auto_review": {"on": false}}"#,
    );
    open_prs(&s, prs);
    check(&s);
    s
}

fn check(s: &Sandbox) {
    let run = s.prw_with(&[("PRW_NOW", T0)], "", &["check", "--once", "--json"]);
    assert_eq!(run.code, 0, "{}", run.err);
}

#[test]
fn a_fold_press_is_kept_and_answers_the_band() {
    let s = watching(&[]);
    let server = Server::start(&s, &[("PRW_NOW", T0)]);
    let empty = server.page("/my-prs");
    assert_eq!(empty.code, 200, "{}", empty.body);
    assert!(
        empty.body.contains(r#"<div class="band mine">"#),
        "{}",
        empty.body
    );
    assert!(
        empty
            .body
            .contains("No open PRs of yours in the watched repos"),
        "{}",
        empty.body
    );
    server.stop();

    open_prs(&s, &[(401, node(401, "me", "Mine", json!({})))]);
    check(&s);
    let server = Server::start(&s, &[("PRW_NOW", T0)]);
    let (folded, open) = (
        r#"class="card minecard s-grey" id="mine-orders-401" data-key="orders#401""#,
        r#"class="card minecard s-grey open" id="mine-orders-401" data-key="orders#401""#,
    );
    let cards = |html: &str| html.matches("card minecard").count();
    let first = server.page("/my-prs").body;
    assert!(first.contains(folded), "{first}");
    assert!(!first.contains("No open PRs of yours"), "{first}");
    assert!(
        first.contains(r#"aria-label="Open orders #401""#),
        "{first}"
    );
    assert!(
        first.contains(r#"<span class="state grey">Not reviewed yet</span>"#),
        "{first}"
    );
    for press in 1..=2 {
        let pressed = server.form("/my-prs/fold", &[("key", "orders#401"), ("open", "1")]);
        assert_eq!(pressed.code, 200, "press {press}: {}", pressed.body);
        assert!(
            pressed.body.contains(open),
            "press {press}: {}",
            pressed.body
        );
        assert_eq!(cards(&pressed.body), 1, "press {press}: {}", pressed.body);
    }
    let later = server.page("/my-prs").body;
    assert!(later.contains(open), "{later}");
    assert!(
        later.contains(r#"aria-label="Fold orders #401""#),
        "{later}"
    );
    assert_eq!(cards(&later), 1, "{later}");
    let shut = server.form("/my-prs/fold", &[("key", "orders#401"), ("open", "0")]);
    assert!(shut.body.contains(folded), "{}", shut.body);

    // a fold kept for another word is forgotten at the next read, so it cannot come back with that word
    let memory = |value: Option<&str>| -> String {
        let db = rusqlite::Connection::open(s.state().join("pr-watch.db")).unwrap();
        let key = "fold.mine.orders#401";
        if let Some(value) = value {
            db.execute("UPDATE memory SET value = ?1 WHERE key = ?2", [value, key])
                .unwrap();
        }
        db.query_row("SELECT value FROM memory WHERE key = ?1", [key], |row| {
            row.get(0)
        })
        .unwrap()
    };
    assert_eq!(
        memory(None),
        r#"{"kind":"unreviewed Not reviewed yet","open":false}"#
    );
    memory(Some(r#"{"kind":"clean Nothing found","open":true}"#));
    let ruled = server.page("/my-prs").body;
    assert!(ruled.contains(folded), "the rule again: {ruled}");
    assert_eq!(memory(None), "", "forgotten");
    assert!(server.page("/my-prs").body.contains(folded));

    let unknown = server.form("/my-prs/fold", &[("key", "orders#999"), ("open", "1")]);
    assert_eq!(unknown.code, 404, "{}", unknown.body);
    let bad = server.form("/my-prs/fold", &[("key", "orders#401"), ("open", "yes")]);
    assert_eq!(bad.code, 400, "{}", bad.body);
    assert!(
        server.page("/my-prs").body.contains(folded),
        "a refused press keeps nothing"
    );
    server.stop();
}

/// The page keeps nothing of what `prw` now says. mineopen.js no longer points at the page's `mineOpen()`, which is
/// gone, and scrollhold.js saves only the scroll and the folds through a reload, with no `kept()` for a part's own.
#[test]
fn the_page_keeps_no_card_fold_of_its_own() {
    let dashboard = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../dashboard");
    let read = |name: &str| std::fs::read_to_string(dashboard.join(name)).unwrap();
    let page = read("index.html");
    for gone in ["mineOpen", "mineFold", "foldKind", "scrollHold.kept"] {
        assert!(!page.contains(gone), "index.html still names {gone}");
    }
    assert!(
        !read("ui/mineopen/mineopen.js").contains("mineOpen"),
        "mineopen.js names the page's mineOpen(), which is gone"
    );
    let hold = read("ui/scrollhold/scrollhold.js");
    assert!(
        hold.contains("return {keep, moved, reloadWhenStill, restore, settings};"),
        "scrollHold gives no kept()"
    );
    assert!(
        hold.contains("{at: Date.now(), y: scrollY, anchor: seen()[0] || null, open: openFolds()}"),
        "the saved view is the scroll and the folds, nothing a part hands in"
    );
}

/// The page's side of it, with `prw`'s answers handed to the page: it draws the band it asked for with its own parts
/// in the band's places. A link to a folded card posts the fold and lights the card only once it is open. A press on
/// its row posts the fold again, and each answer is drawn.
#[test]
fn a_link_opens_a_folded_card_and_a_press_on_its_row_folds_it() {
    let s = watching(&[(401, node(401, "me", "Mine", json!({})))]);
    let server = Server::start(&s, &[("PRW_NOW", T0)]);
    let status = common::browser::body_of(server.api("GET", "/api/status", &json!({})));
    let band = |reply: common::server::Reply| json!(common::browser::body_of(reply));
    let asked = format!("/my-prs?t={}", server.token);
    let folded = band(server.ask("GET", &asked, &[("HX-Request", "true")], ""));
    let open = band(server.form("/my-prs/fold", &[("key", "orders#401"), ("open", "1")]));
    let script = format!(
        r#"const sent = [];
  api.html = async path => {{ sent.push([path]); return {folded}; }};
  api.form = async (path, fields) => {{ sent.push([path, fields]); return fields.open ? {open} : {folded}; }};
  state = {status}; tab = MINE_TAB; renderPrs();
  const card = () => document.getElementById("mine-orders-401");
  const until = async ok => {{ for (let i = 0; i < 100 && !ok(); i++) await sleep(50); return !!ok(); }};
  const seen = () => ({{open: card().classList.contains("open"), parts: card().children.length,
    title: card().querySelector(".top .title").textContent, note: document.querySelector(".band.mine .bandnote").textContent,
    places: document.querySelectorAll("[data-mine-slot]").length, sw: !!document.querySelector(".band.mine h2 [data-switch]")}});
  const lit = () => ({{lit: card().classList.contains("lit"), wanted: !!cardWanted, open: card().classList.contains("open")}});
  if (!await until(card)) return {{missing: document.getElementById("prs").innerHTML}};
  const first = seen();
  renderPrs(); await sleep(50);
  const asks = sent.length;
  cardWanted = {{name: MINE_TAB, repo: "orders", pr: 401, mine: true}}; renderPrs();
  const asking = lit();
  await until(() => card().classList.contains("lit"));
  const linked = lit(), opened = seen();
  card().querySelector(".top .title").click();
  await until(() => !card().classList.contains("open"));
  const last = seen();
  mineRowUi.named(card(), {{title: "Mine", lines: 12}}, {{key: "API-7", title: "Ticket name", url: "https://jira.test/API-7"}});
  const named = {{title: card().querySelector(".top .title").textContent, pop: card().querySelector(".top .title").dataset.pop,
    key: card().querySelector(".byline .tglink").textContent}};
  return {{first, asks, asking, linked, opened, sent, last, named}};"#
    );
    let Some(got) = common::browser::run(&server, "/", &script) else {
        return;
    };
    let row_alone = json!({"open": false, "parts": 1, "title": "Mine", "places": 0, "sw": true,
        "note": "1 not reviewed · private, nothing goes to GitHub"});
    assert_eq!(
        got["first"], row_alone,
        "folded: the row alone, the page's switch in the title's place: {got}"
    );
    assert_eq!(got["asks"], 1, "the same status asks once: {got}");
    assert_eq!(
        got["asking"],
        json!({"lit": false, "wanted": true, "open": false}),
        "the link waits for the card to open: {got}"
    );
    assert_eq!(
        got["linked"],
        json!({"lit": true, "wanted": false, "open": true}),
        "{got}"
    );
    assert!(
        got["opened"]["parts"].as_u64().unwrap() > 1,
        "the page's parts are under the row: {got}"
    );
    assert_eq!(got["last"], row_alone, "the press folded it: {got}");
    assert_eq!(
        got["named"],
        json!({"title": "[API-7] Ticket name", "pop": "[API-7] Ticket name · 12 lines", "key": "API-7 ↗"}),
        "a one-PR ticket's name on the row prw drew, its tip by prrow.js as on every row: {got}"
    );
    assert_eq!(
        got["sent"],
        json!([
            ["/my-prs"],
            ["/my-prs/fold", {"key": "orders#401", "open": 1}],
            ["/my-prs/fold", {"key": "orders#401", "open": 0}]
        ]),
        "{got}"
    );
    server.stop();
}
