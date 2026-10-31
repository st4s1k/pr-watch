// The Waiting card, read by the window from real files in a made-up tools folder: the inbox's items to apply, the
// groom's asks whose item is still there, the docs sweep (and "No sweep yet"), a groom.json that is no JSON in red, and
// a time said as pr-watch says it.
mod common;
use board_window::reader::parked;
use board_window::reader::waiting::{self, Docs, Need, Waiting};
use board_window::reader::when::said;
use board_window::reader::{overlay, Kept};
use board_window::{saved, Board};
use common::{drawn_from, texts_and_dots, Tools, WIDE};
use egui_kittest::kittest::Queryable;
use serde_json::json;

fn waiting_in(t: &Tools) -> Waiting {
    let mut kept = Kept::default();
    let parked = parked::read(&mut kept, t.path());
    waiting::read(&mut kept, t.path(), &parked)
}

/// The saved read with the Waiting card and the header's count made from `t`'s files
fn drawn(t: &Tools) -> common::H {
    let mut made = json!({});
    overlay(&mut Kept::default(), t.path(), &mut made);
    let mut r = saved();
    r["waiting"] = made["waiting"].clone();
    let own = made["unread"].as_array().unwrap().iter().filter(|x| x.as_str().unwrap().starts_with("Waiting"));
    r["unread"] = json!(own.collect::<Vec<_>>());
    drawn_from(Board::new(r), WIDE)
}

#[test]
fn a_groom_ask_whose_item_is_gone_is_not_shown() {
    let t = Tools::new("groom");
    t.item("tools", "kept", json!({"title": "Title of kept and more."}));
    let asks = json!({"at": "2026-10-31T01:12:49", "asks": [
        {"list": "tools", "title": "Title of kept", "why": "w"},
        {"list": "tools", "title": "Gone item", "why": "w"},
    ]});
    t.file("state/groom.json", &asks.to_string());
    let asks = waiting_in(&t).groom.unwrap();
    assert_eq!(asks.iter().map(|a| a.title.as_str()).collect::<Vec<_>>(), ["Title of kept"]);
    assert_eq!((asks[0].list.as_str(), asks[0].why.as_str()), ("tools", "w"));
}

#[test]
fn no_docs_sweep_says_no_sweep_yet() {
    let t = Tools::new("nosweep");
    assert_eq!(waiting_in(&t).docs, Ok(None));
    let h = drawn(&t);
    h.get_by_label_contains("No sweep yet");
}

#[test]
fn a_docs_sweep_says_its_count_and_when() {
    let t = Tools::new("sweep");
    let now = jiff::Zoned::now();
    t.file("state/docsweep.json", &json!({"at": now.strftime("%Y-%m-%dT%H:%M:%S").to_string(), "queued": ["a", "b"]}).to_string());
    let hm = now.strftime("%H:%M").to_string();
    assert_eq!(waiting_in(&t).docs, Ok(Some(Docs { queued: 2, when: hm.clone() })));
    let h = drawn(&t);
    h.get_by_label_contains(&format!("Queued, last {hm}"));
}

#[test]
fn a_groom_json_that_is_no_json_is_red() {
    let t = Tools::new("badgroom");
    t.file("state/groom.json", "{ not json");
    let w = waiting_in(&t);
    assert!(w.groom.as_ref().unwrap_err().starts_with("state/groom.json does not parse"), "{:?}", w.groom);
    let mut h = drawn(&t);
    assert_eq!(common::read_row(&mut h), "2 read problems");
}

#[test]
fn two_inbox_items_read_two_to_apply() {
    let t = Tools::new("inbox");
    t.file("inbox/a.item", "**A.**\n");
    t.file("inbox/b.item", "**B.**\n");
    t.file("inbox/.c.item", "hidden");
    t.file("inbox/d.txt", "not an item");
    assert_eq!(waiting_in(&t).inbox, Ok(2));
    let h = drawn(&t);
    h.get_by_label_contains("To apply");
}

#[test]
fn when_says_a_time_as_pr_watch_does() {
    let now = jiff::civil::date(2026, 10, 31).at(18, 0, 0, 0).in_tz("UTC").unwrap(); // a Saturday
    let at = |m, d| jiff::civil::date(2026, m, d).at(14, 41, 0, 0).in_tz("UTC").unwrap().timestamp();
    assert_eq!(said(at(10, 31), &now), "14:41");
    assert_eq!(said(at(10, 30), &now), "yesterday 14:41");
    assert_eq!(said(at(10, 28), &now), "Wed 14:41");
    assert_eq!(said(at(9, 26), &now), "26 Sept 14:41");
}

/// The painted texts that hold `words`: each with its words, how wide it is drawn and how wide it would be whole
fn painted(h: &common::H, words: &str) -> Vec<(String, f32, f32)> {
    let font = board_window::theme::regular(board_window::theme::BODY);
    let (texts, _) = texts_and_dots(h);
    let mut seen = vec![];
    for t in texts.iter().filter(|t| t.words.contains(words)) {
        let whole = h.ctx.fonts_mut(|f| f.layout_no_wrap(t.words.clone(), font.clone(), t.colour).size().x);
        seen.push((t.words.clone(), t.rect.width(), whole));
    }
    seen
}

/// The time is the part that stays: "Queued, last 14:41" gives way in its words before it, a note with no time ends in …
#[test]
fn the_queued_time_is_never_cut() {
    let t = Tools::new("queuedtime");
    let now = jiff::Zoned::now();
    t.file("state/docsweep.json", &json!({"at": now.strftime("%Y-%m-%dT%H:%M:%S").to_string(), "queued": ["a", "b"]}).to_string());
    let hm = now.strftime("%H:%M").to_string();
    for width in [560.0] {
        let mut h = drawn(&t);
        h.set_size(eframe::egui::vec2(width, 3000.0));
        h.run_steps(4);
        let time: Vec<_> = painted(&h, &hm).into_iter().filter(|(w, _, _)| w.ends_with(&hm)).collect();
        assert!(!time.is_empty(), "no text ends in {hm} at {width}");
        for (words, drawn, whole) in time {
            assert!(drawn >= whole - 0.5, "{words:?} is cut at {width}: {drawn} of {whole}");
        }
    }
    t.file("state/groom.json", "{ not json at all, and a long word after it to be cut somewhere in the middle of the line");
    let mut h = drawn(&t);
    h.set_size(eframe::egui::vec2(560.0, 3000.0));
    h.run_steps(4);
    let (texts, _) = texts_and_dots(&h);
    let note = texts.iter().find(|t| t.words.starts_with("state/groom.json")).expect("the groom note");
    let font = board_window::theme::regular(board_window::theme::BODY);
    let whole = h.ctx.fonts_mut(|f| f.layout_no_wrap(note.words.clone(), font, note.colour).size().x);
    assert!(note.rect.width() < whole, "a note with no time is cut as today");
}

/// A parked item of `lane` (its queue folder) whose why is `why`, with `extra` fields over it
fn parked_item(t: &Tools, lane: &str, id: &str, at: &str, why: &str) {
    t.item(&format!("parked/{lane}"), id, json!({"parked": {"at": at, "why": why}}));
}

/// What `needs` lists: (is an ask, lane, title)
fn needs_of(t: &Tools) -> Vec<(bool, String, String)> {
    let list = waiting_in(t).needs.unwrap();
    list.into_iter().map(|Need { ask, lane, title, .. }| (ask, lane, title)).collect()
}

fn rows_of(t: &Tools, key: &str) -> Vec<String> {
    let all = parked::read(&mut Kept::default(), t.path());
    all.iter().find(|(k, _)| *k == key).unwrap().1.rows.iter().map(|r| r.title.clone()).collect()
}

#[test]
fn switch_and_item_waits_are_parked_only() {
    let t = Tools::new("needs-switch");
    let whys = [
        ("a", "after the switch: a page look"),
        ("b", "After the switch: a capital"),
        ("c", "waits for tools/rust-lane"),
        ("d", "waits for the app's Rust switch (rust-switch done): the page"),
    ];
    for (id, why) in whys {
        parked_item(&t, "tools", id, "2026-10-30 10:00", why);
    }
    assert_eq!(rows_of(&t, "tools").len(), 4, "all four stay under Parked, with their why");
    assert_eq!(needs_of(&t), vec![], "none waits on you");
}

#[test]
fn the_maintainer_and_nobody_waits_are_in_needs() {
    let t = Tools::new("needs-yours");
    parked_item(&t, "tools", "a", "2026-10-30 10:00", "waits for the maintainer: a look");
    parked_item(&t, "tools", "b", "2026-10-30 11:00", "with the session's exact environment docker reaches the daemon");
    let got = needs_of(&t);
    assert_eq!(got.iter().map(|n| n.2.as_str()).collect::<Vec<_>>(), ["Title of b", "Title of a"], "newest first");
    assert!(got.iter().all(|n| !n.0 && n.1 == "tools"));
    assert_eq!(rows_of(&t, "tools").len(), 2);
}

#[test]
fn a_groom_ask_comes_first_and_its_item_once() {
    let t = Tools::new("needs-groom");
    parked_item(&t, "tools", "asked", "2026-10-30 10:00", "someday");
    parked_item(&t, "tools", "other", "2026-10-30 09:00", "waits for the maintainer: x");
    t.item("tools", "queued", json!({"title": "Queued thing and more."}));
    t.file("state/groom.json", &json!({"at": "2026-10-31T01:12:49", "asks": [
        {"list": "tools", "title": "Queued thing", "why": "old"},
        {"list": "tools", "title": "Title of asked", "why": "dead"},
    ]}).to_string());
    let got = needs_of(&t);
    assert_eq!(got, vec![
        (true, "tools".to_string(), "Queued thing".to_string()),
        (true, "tools".to_string(), "Title of asked".to_string()),
        (false, "tools".to_string(), "Title of other".to_string()),
    ], "the asks first, its parked item only once, as its ask");
    // an ask on the other list does not hide a tools row
    t.file("state/groom.json", &json!({"at": "2026-10-31T01:12:49", "asks": [{"list": "waiting", "title": "Title of asked", "why": "w"}]}).to_string());
    assert!(needs_of(&t).iter().any(|n| !n.0 && n.2 == "Title of asked"));
}

#[test]
fn a_cut_item_is_not_in_needs() {
    let t = Tools::new("needs-cut");
    t.item("parked/tools", "gone", json!({"cut": {"at": "2026-10-30 10:00", "why": "not wanted"}}));
    assert_eq!(rows_of(&t, "tools"), ["Title of gone"], "it stays under Parked, as cut");
    assert_eq!(needs_of(&t), vec![]);
}

#[test]
fn a_waits_tail_is_judged_on_the_start() {
    let t = Tools::new("needs-tail");
    // the tail "waits: state machine step 3" is no "waits for"; the start decides
    t.item("parked/tools", "a", json!({"parked": {"at": "2026-10-30 10:00", "why": "waits for tools/rust-lane"}, "waits": ["state machine step 3"]}));
    t.item("parked/tools", "b", json!({"parked": {"at": "2026-10-30 09:00", "why": "a question for you"}, "waits": ["state machine step 3"]}));
    t.item("parked/tools", "c", json!({"parked": {"at": "2026-10-30 08:00", "why": "after the switch"}, "waits": ["somewhere else"]}));
    let got: Vec<_> = needs_of(&t).into_iter().map(|n| n.2).collect();
    assert_eq!(got, ["Title of b"]);
    assert_eq!(rows_of(&t, "tools").len(), 3);
    assert!(parked::waits_on_you("a question for you · waits: state machine step 3"));
    assert!(!parked::waits_on_you("after the switch · can't check 'x'"));
    assert!(parked::waits_on_you("waits for the maintainer"));
}

#[test]
fn lanes_in_order_newest_first() {
    let t = Tools::new("needs-order");
    parked_item(&t, "rust", "r", "2026-10-30 10:00", "q");
    parked_item(&t, "tools", "t1", "2026-10-30 09:00", "q");
    parked_item(&t, "tools", "t2", "2026-10-30 12:00", "q");
    parked_item(&t, "bugs", "b", "2026-10-29 10:00", "q");
    parked_item(&t, "app", "a", "2026-10-28 10:00", "q");
    parked_item(&t, "tests", "x", "2026-10-27 10:00", "q");
    let got: Vec<_> = needs_of(&t).into_iter().map(|n| (n.1, n.2)).collect();
    let want = [("queue", "a"), ("bugs", "b"), ("testfix", "x"), ("tools", "t2"), ("tools", "t1"), ("rust", "r")];
    assert_eq!(got, want.map(|(l, id)| (l.to_string(), format!("Title of {id}"))));
}

#[test]
fn a_groom_json_that_is_no_json_makes_needs_red() {
    let t = Tools::new("needs-badgroom");
    t.file("state/groom.json", "{ not json");
    let w = waiting_in(&t);
    assert!(w.needs.as_ref().unwrap_err().starts_with("state/groom.json does not parse"), "{:?}", w.needs);
    assert_eq!(w.needs.as_ref().unwrap_err(), w.groom.as_ref().unwrap_err());
    assert!(w.unread().iter().any(|l| l.starts_with("Waiting's Needs: ")));
}
