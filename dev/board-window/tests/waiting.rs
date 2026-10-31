// The Waiting card, read by the window from real files in a made-up tools folder: the inbox's items to apply, the
// groom's asks whose item is still there, the docs sweep (and "No sweep yet"), a groom.json that is no JSON in red, and
// a time said as pr-watch says it.
mod common;
use board_window::reader::waiting::{self, Docs, Waiting};
use board_window::reader::when::said;
use board_window::reader::{overlay, Kept};
use board_window::{saved, Board};
use common::{drawn_from, texts_and_dots, Tools, WIDE};
use egui_kittest::kittest::Queryable;
use serde_json::json;

fn waiting_in(t: &Tools) -> Waiting {
    waiting::read(&mut Kept::default(), t.path())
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
    assert_eq!(waiting_in(&t).groom, Ok(vec!["Title of kept".to_string()]));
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
    let h = drawn(&t);
    h.get_by_label("1 not read");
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
