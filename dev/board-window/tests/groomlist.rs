// The Groom row of "Waiting on the side": its count, how many items they are about, and a fold that opens one line per
// item, its title then its reasons in plain words (the maintainer, 2026-11-06 12:50 asked "what is this" of the row that
// joined the titles with ";" and showed one item three times).
mod common;
use common::{drawn_from, Tools, WIDE};
use egui_kittest::kittest::Queryable;
use prw_dev::reader::{overlay, Kept};
use prw_dev::Board;
use serde_json::json;

fn board(t: &Tools) -> common::H {
    let mut made = json!({});
    overlay(&mut Kept::default(), t.path(), &mut made);
    let mut r = common::saved();
    r["waiting"] = made["waiting"].clone();
    drawn_from(Board::new(r), WIDE)
}

fn asked() -> Tools {
    let t = Tools::new("groomlist");
    for id in ["one", "two", "three"] {
        t.item("refactor", id, json!({}));
    }
    let ask = |title: &str, why: &str| json!({"list": "refactor", "title": title, "why": why, "by": "check"});
    let asks = json!({"at": "2026-11-06T12:00:00", "asks": [
        ask("Title of one", "parked, and its needs are all done: is it still waiting?"),
        ask("Title of one", "names a file git deleted: bin/old.py"),
        ask("Title of one", "names a file git deleted: bin/old.py"),
        ask("Title of two", "a DECISIONS quote that is no heading: Shipping never waits"),
        ask("Title of three", "same files as Title of two: a.rs, b.rs"),
    ]});
    t.file("state/groom.json", &asks.to_string());
    t
}

#[test]
fn the_row_counts_the_flags_then_the_items_and_joins_no_titles() {
    let h = board(&asked());
    h.get_by_label("5");
    h.get_by_label_contains("· 3 items");
    assert!(h.query_by_label_contains("Asks:").is_none(), "the joined titles are gone");
    assert!(h.query_by_label_contains("Title of two").is_none(), "the list is shut at first");
}

#[test]
fn its_fold_opens_one_line_per_item_with_its_reasons_once_each() {
    let mut h = board(&asked());
    common::fold(&mut h, "Groom");
    h.get_by_label("Title of one");
    h.get_by_label("parked, and its needs are all done: is it still waiting?; names a file git deleted: bin/old.py");
    h.get_by_label("Title of two");
    h.get_by_label("a DECISIONS quote that is no heading: Shipping never waits");
    h.get_by_label("same files as Title of two: a.rs, b.rs");
    let y = |words: &str| h.get_by_label(words).rect().center().y;
    let waiting = common::card(&h, "WAITING").frame;
    let groom = h
        .query_all_by_label("Groom")
        .find(|n| waiting.contains(n.rect().center()))
        .unwrap()
        .rect()
        .center()
        .y;
    for t in ["Title of one", "Title of two", "Title of three"] {
        assert!(groom < y(t) && y(t) < waiting.max.y, "{t} is not under the Groom row in Waiting");
    }
    assert!(y("Title of one") < y("Title of two") && y("Title of two") < y("Title of three"), "the items keep their order");
    let (words, fold) = (h.get_by_label_contains("3 items").rect(), h.get_by_label("fold Groom").rect());
    assert!(fold.min.x > words.min.x, "the fold is after the words: 5 · 3 items");
    assert_eq!(h.query_all_by_label("Title of one").count(), 1, "an item with several flags is one line");
    common::fold(&mut h, "Groom");
    assert!(h.query_by_label("Title of two").is_none(), "the fold shuts it again");
}

#[test]
fn one_item_is_not_items() {
    let t = Tools::new("groomlist-one");
    t.item("refactor", "one", json!({}));
    t.file("state/groom.json", &json!({"at": "2026-11-06T12:00:00", "asks": [{"list": "refactor", "title": "Title of one", "why": "w"}]}).to_string());
    board(&t).get_by_label_contains("· 1 item");
}

#[test]
fn no_ask_says_nothing_asked_and_has_no_fold() {
    let t = Tools::new("groomlist-none");
    let h = board(&t);
    h.get_by_label_contains("Nothing asked");
    assert!(h.query_by_label("fold Groom").is_none());
}

/// A picture for looking at, with BOARD_PICTURES: the row shut, then the list open
#[test]
fn a_picture_of_the_opened_list() {
    let mut h = board(&asked());
    let key = common::card(&h, "WAITING").frame;
    common::picture(&mut h, "groom-row-shut", Some(key));
    common::fold(&mut h, "Groom");
    h.hover_at(eframe::egui::pos2(1.0, 1.0)); // the pointer off the chevron, so the picture shows it
    common::settle(&mut h);
    let key = common::card(&h, "WAITING").frame;
    common::picture(&mut h, "groom-list-open", Some(key));
}
