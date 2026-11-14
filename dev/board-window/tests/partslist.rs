// The Parts row of the Tools In flight card opens to the item's parts as the board's paged table of 8 rows: a mark and the
// number, when, commit, the part's words. Folded at first. A made-up item; the pictures of the folded and the paged list go
// to BOARD_PICTURES.
mod common;
use common::*;

use egui_kittest::kittest::Queryable;
use prw_dev::reader::parts::{PartLine, PartMark};
use prw_dev::reader::partsrow::PartsRow;
use prw_dev::reader::runner::State;
use prw_dev::reader::shipping::StageState;
use prw_dev::reader::stages::{Stage, StageName};
use prw_dev::Recorder;

fn line(n: u32, mark: PartMark, when: &str, commit: &str, words: &str) -> PartLine {
    PartLine { n, mark, when: when.into(), commit: commit.into(), words: words.into() }
}

/// `total` parts of an oak table: all but the last two built, the one after them in hand since 14:26
fn parts(total: u32) -> PartsRow {
    let hand = total - 1;
    let list = (1..=total)
        .map(|n| match n {
            n if n < hand => line(n, PartMark::Done, "11-12 11:56", "a841eb4", &format!("the oak leg {n}")),
            n if n == hand => line(n, PartMark::Hand, "", "", "Goal: the oak top is sanded."),
            n => line(n, PartMark::ToCome, "", "", "the oak drawer"),
        })
        .collect();
    PartsRow { part: hand, total: Some(total), pushes: 14, last_push: Some(("14:23".into(), "374afa6".into())), id: "oak-table".into(), since: "14:26".into(), list, unread: None }
}

fn read_of(parts: Option<PartsRow>) -> serde_json::Value {
    let mut r = saved();
    common::item(&mut r, "tools", |f| {
        f.item = "The oak table is sanded before the elm chairs".into();
        f.since = "14:26".into();
        f.stages = vec![
            Stage::new(StageName::Build, StageState::Running, "9", "min", "building", 6.0).fraction(0.5),
            Stage::waits(StageName::Check, "tests and the type check", 2.0),
        ];
        f.parts = parts;
    });
    common::runner(&mut r, "tools", |x| {
        x.running = true;
        x.state = State::Building;
        x.paused = None;
    });
    r
}

fn building(parts: Option<PartsRow>) -> H {
    let mut h = running(read_of(parts), &Recorder::new(), WIDE);
    h.state_mut().web = "https://example.test/oak".into();
    fold(&mut h, "Tools");
    h
}

fn says(h: &H, words: &str) -> bool {
    h.query_all_by_label(words).next().is_some()
}

#[test]
fn a_press_on_the_parts_row_opens_the_list() {
    let mut h = building(Some(parts(38)));
    assert!(says(&h, "Part 37 of 38") && !says(&h, "the oak drawer"), "the list is not folded at first");
    let frame = card(&h, "TOOLS IN FLIGHT").frame;
    picture(&mut h, "parts-foldout-folded", Some(frame));
    fold(&mut h, "Part 37 of 38");
    assert!(says(&h, "the oak drawer"));
    let frame = card(&h, "TOOLS IN FLIGHT").frame;
    picture(&mut h, "parts-foldout-open", Some(frame));
    fold(&mut h, "Part 37 of 38");
    assert!(!says(&h, "the oak drawer"), "a second press does not shut the list");
}

#[test]
fn thirty_eight_parts_show_eight_rows() {
    let mut h = building(Some(parts(38)));
    fold(&mut h, "Part 37 of 38");
    assert!(says(&h, "31–38 of 38"), "the page is not the last eight");
    assert!(says(&h, "the oak leg 31") && !says(&h, "the oak leg 30"));
}

#[test]
fn the_three_kinds_of_line_read_so() {
    let mut h = building(Some(parts(4)));
    fold(&mut h, "Part 3 of 4");
    for words in ["the oak leg 1", "a841eb4", "11-12 11:56", "in hand since 14:26", "Goal: the oak top is sanded.", "to come", "the oak drawer"] {
        assert!(says(&h, words), "the list does not say \"{words}\"");
    }
    let frame = card(&h, "TOOLS IN FLIGHT").frame;
    picture(&mut h, "parts-foldout-kinds", Some(frame));
}

#[test]
fn a_part_with_no_title_says_so() {
    let mut p = parts(4);
    p.list[3].words = String::new();
    let mut h = building(Some(p));
    fold(&mut h, "Part 3 of 4");
    assert!(says(&h, "no title in the item's text"));
}

#[test]
fn an_item_with_no_parts_has_no_caret() {
    let h = building(None);
    assert!(h.query_all_by_label_contains("fold Part").next().is_none());
}

/// The 20 parts with part `hand` in hand
fn hand_at(hand: u32) -> PartsRow {
    let mut p = parts(20);
    p.part = hand;
    for l in p.list.iter_mut() {
        l.mark = match l.n {
            n if n < hand => PartMark::Done,
            n if n == hand => PartMark::Hand,
            _ => PartMark::ToCome,
        };
    }
    p
}

#[test]
fn the_page_follows_the_part_in_hand() {
    let mut h = building(Some(hand_at(8)));
    fold(&mut h, "Part 8 of 20");
    assert!(says(&h, "1–8 of 20"));
    h.state_mut().read = std::sync::Arc::new(read_of(Some(hand_at(20))));
    settle(&mut h);
    assert!(says(&h, "13–20 of 20"), "the page did not follow the part in hand");
}
