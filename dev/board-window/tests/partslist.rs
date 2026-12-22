use crate::common;
use crate::tableslot::{all_shown, lanes};
use common::*;

use eframe::egui;
use egui_kittest::kittest::Queryable;
use prw_dev::reader::parts::{PartLine, PartMark};
use prw_dev::reader::partsrow::PartsRow;
use prw_dev::reader::runner::State;
use prw_dev::reader::shipping::StageState;
use prw_dev::reader::stages::{Stage, StageName};
use prw_dev::Recorder;

fn line(n: u32, mark: PartMark, when: &str, commit: &str, words: &str) -> PartLine {
    PartLine {
        n,
        mark,
        when: when.into(),
        commit: commit.into(),
        words: words.into(),
        size: String::new(),
        at: 0,
    }
}

fn parts(total: u32) -> PartsRow {
    let hand = total - 1;
    let list = (1..=total)
        .map(|n| match n {
            n if n < hand => line(
                n,
                PartMark::Done,
                "11-12 11:56",
                "a841eb4",
                &format!("the oak leg {n}"),
            ),
            n if n == hand => line(n, PartMark::Hand, "", "", "Goal: the oak top is sanded."),
            n => line(n, PartMark::ToCome, "", "", "the oak drawer"),
        })
        .collect();
    PartsRow {
        part: hand,
        total: Some(total),
        pushes: 14,
        last_push: Some(("14:23".into(), "374afa6".into())),
        id: "oak-table".into(),
        since: "14:26".into(),
        list,
        unread: None,
        queued: false,
        last: 0,
        ended: vec![],
    }
}

fn read_of(parts: Option<PartsRow>) -> serde_json::Value {
    let mut r = saved();
    common::item(&mut r, "tools", |f| {
        f.item = "The oak table is sanded before the elm chairs".into();
        f.since = "14:26".into();
        f.stages = vec![
            Stage::new(
                StageName::Build,
                StageState::Running,
                "9",
                "min",
                "building",
                6.0,
            )
            .fraction(0.5),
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
    assert!(
        says(&h, "Part 37 of 38") && !says(&h, "the oak drawer"),
        "the list is not folded at first"
    );
    let frame = card(&h, "TOOLS IN FLIGHT").frame;
    picture(&mut h, "parts-foldout-folded", Some(frame));
    fold(&mut h, "Part 37 of 38");
    assert!(says(&h, "the oak drawer"));
    let frame = card(&h, "TOOLS IN FLIGHT").frame;
    picture(&mut h, "parts-foldout-open", Some(frame));
    fold(&mut h, "Part 37 of 38");
    assert!(
        !says(&h, "the oak drawer"),
        "a second press does not shut the list"
    );
}

#[test]
fn a_long_parts_list_shows_every_row_without_a_pager() {
    let mut h = building(Some(parts(38)));
    fold(&mut h, "Part 37 of 38");
    assert!(says(&h, "the oak leg 1") && says(&h, "the oak drawer"));
    assert!(h.query_all_by_label("Next page").next().is_none());
    assert!(h.query_all_by_label("Previous page").next().is_none());
}

#[test]
fn the_three_kinds_of_line_read_so() {
    let mut h = building(Some(parts(4)));
    fold(&mut h, "Part 3 of 4");
    for words in [
        "the oak leg 1",
        "a841eb4",
        "11-12 11:56",
        "in hand since 14:26",
        "Goal: the oak top is sanded.",
        "to come",
        "the oak drawer",
    ] {
        assert!(says(&h, words), "the list does not say \"{words}\"");
    }
    let frame = card(&h, "TOOLS IN FLIGHT").frame;
    picture(&mut h, "parts-foldout-kinds", Some(frame));
}

fn narrow_list(width: f32) -> H {
    let mut h = lanes(width, |read| {
        let flight = common::flight_of(&read_of(Some(parts(4))), "tools");
        common::flight(read, "queue", |f| *f = flight.expect("a flight"));
    });
    fold(&mut h, "Part 3 of 4");
    h
}

#[test]
fn a_narrow_list_keeps_what_it_says_of_a_part_whole() {
    for width in [360.0, 480.0, 600.0] {
        let h = narrow_list(width);
        let all = all_shown(&h);
        for whole in ["11-12 11:56", "in hand since 14:26", "to come"] {
            let drawn = all.iter().any(|s| s.words == whole && !s.cut);
            assert!(drawn, "{whole} is not whole at {width}");
        }
    }
}

#[test]
fn a_list_too_narrow_for_its_columns_scrolls_sideways() {
    let mut h = narrow_list(360.0);
    let left = |h: &H| {
        h.query_all_by_label("a841eb4")
            .next()
            .unwrap()
            .rect()
            .left()
    };
    let before = left(&h);
    let row = h.query_all_by_label("to come").next().unwrap().rect();
    h.hover_at(row.center());
    h.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(-60.0, 0.0),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
        modifiers: egui::Modifiers::NONE,
    });
    h.run_steps(20);
    assert!(left(&h) < before, "the list does not scroll");
}

#[test]
fn a_part_with_no_title_draws_an_empty_cell() {
    let mut p = parts(4);
    p.list[3].words = String::new();
    let mut h = building(Some(p));
    fold(&mut h, "Part 3 of 4");
    assert!(
        !says(&h, "no title in the item's text"),
        "an empty Part cell says nothing"
    );
    assert!(
        says(&h, "to come") && !says(&h, "the oak drawer"),
        "the row stays, its Part cell is empty"
    );
}

#[test]
fn an_item_with_no_parts_has_no_caret() {
    let h = building(None);
    assert!(h.query_all_by_label_contains("fold Part").next().is_none());
}

fn app_building(parts: Option<PartsRow>) -> H {
    let mut r = read_of(parts);
    let flight = common::flight_of(&r, "tools").expect("a flight");
    common::flight(&mut r, "queue", |f| *f = flight);
    let mut h = running(r, &Recorder::new(), WIDE);
    h.state_mut().web = "https://example.test/oak".into();
    h
}

#[test]
fn the_app_lane_card_shows_the_parts_row() {
    let mut p = parts(6);
    p.part = 5;
    let mut h = app_building(Some(p));
    assert!(says(&h, "Part 5 of 6"), "the app card has no Parts row");
    fold(&mut h, "Part 5 of 6");
    assert!(says(&h, "the oak drawer"));
    let frame = card(&h, "FEATURES IN FLIGHT").frame;
    picture(&mut h, "parts-foldout-app", Some(frame));
}

fn queued_row(total: u32, built: u32) -> (String, PartsRow) {
    let list = (1..=total)
        .map(|n| match n {
            n if n <= built => line(
                n,
                PartMark::Done,
                "11-12 11:56",
                "a841eb4",
                &format!("the oak leg {n}"),
            ),
            n if n == built + 1 => line(n, PartMark::Hand, "", "", "the oak top is sanded"),
            n => line(n, PartMark::ToCome, "", "", "the oak drawer"),
        })
        .collect();
    let last = (built > 0).then(|| ("11-12 11:56".to_string(), "a841eb4".to_string()));
    let row = PartsRow {
        part: built + 1,
        total: Some(total),
        last_push: last,
        id: "oak-bench".into(),
        list,
        queued: true,
        ..PartsRow::default()
    };
    ("The oak bench is sanded before the elm shelf".into(), row)
}

fn queueing(total: u32, built: u32, open: bool) -> H {
    let (title, parts) = queued_row(total, built);
    queueing_as(title, parts, open)
}

fn queueing_as(title: String, parts: PartsRow, open: bool) -> H {
    let mut r = saved();
    common::queue(&mut r, "queue", |q| {
        q.rows.insert(
            0,
            prw_dev::reader::queue::QueueRow {
                n: 1,
                id: "oak-bench".into(),
                title: title.clone(),
                parts: Some(parts),
                ..Default::default()
            },
        );
    });
    let mut h = running(r, &Recorder::new(), WIDE);
    h.state_mut().web = "https://example.test/oak".into();
    if open {
        h.state_mut().opened = Some(("FEATURES QUEUE".into(), title));
        settle(&mut h);
    }
    h
}

#[test]
fn an_open_queue_row_says_part_3_of_6_next_and_its_list() {
    let h = queueing(6, 2, false);
    assert!(
        h.query_all_by_label_contains("Part 3 of 6 next")
            .next()
            .is_some(),
        "the closed row has no count"
    );
    assert!(!says(&h, "the oak drawer"));
    let mut h = queueing(6, 2, true);
    for words in ["next", "the oak drawer", "the oak leg 2"] {
        assert!(says(&h, words), "the open row does not say \"{words}\"");
    }
    let frame = card(&h, "FEATURES QUEUE").frame;
    picture(&mut h, "parts-foldout-queue", Some(frame));
}

#[test]
fn an_open_queue_row_draws_its_backticks_as_code_like_the_closed_one() {
    let title = "The `oak` bench is sanded";
    for open in [false, true] {
        let (_, parts) = queued_row(6, 2);
        let h = queueing_as(title.into(), parts, open);
        assert!(
            h.query_all_by_label("The oak bench is sanded")
                .next()
                .is_some(),
            "open: {open}: the title shows its marks"
        );
    }
}

#[test]
fn an_item_not_started_says_none_built_yet() {
    let h = queueing(4, 0, false);
    assert!(
        h.query_all_by_label_contains("4 parts").next().is_some(),
        "the closed row does not say \"4 parts\""
    );
    let mut h = queueing(4, 0, true);
    assert!(h
        .query_all_by_label_contains("none built yet")
        .next()
        .is_some());
    let frame = card(&h, "FEATURES QUEUE").frame;
    picture(&mut h, "parts-foldout-queue-none", Some(frame));
}

#[test]
fn a_part_row_in_a_queue_row_does_not_close_it() {
    let mut h = queueing(6, 2, true);
    let was = h.state().opened.clone();
    assert!(was.is_some());
    for _ in 0..2 {
        h.query_all_by_label("the oak drawer")
            .next()
            .expect("a part row")
            .click();
        settle(&mut h);
    }
    assert_eq!(
        h.state().opened,
        was,
        "a press on a part closed the Queue row"
    );
}

#[test]
fn a_press_in_the_list_of_a_queue_row_selects_the_list() {
    let mut h = queueing(6, 2, true);
    h.query_all_by_label("the oak drawer")
        .next()
        .expect("a part row")
        .click();
    settle(&mut h);
    let on = h.state().selected.clone().unwrap_or_default();
    assert!(
        on.ends_with(" LIST"),
        "the Queue row took the press, selected is \"{on}\""
    );
}

#[test]
fn an_item_in_flight_and_queued_folds_each_place_alone() {
    let mut r = read_of(Some(parts(6)));
    let flight = common::flight_of(&r, "tools").expect("a flight");
    common::flight(&mut r, "queue", |f| *f = flight);
    let (title, mut queued) = queued_row(6, 2);
    queued.id = "oak-table".into();
    common::queue(&mut r, "queue", |q| {
        q.rows.insert(
            0,
            prw_dev::reader::queue::QueueRow {
                n: 1,
                id: "oak-table".into(),
                title: title.clone(),
                parts: Some(queued),
                ..Default::default()
            },
        );
    });
    let mut h = running(r, &Recorder::new(), WIDE);
    h.state_mut().opened = Some(("FEATURES QUEUE".into(), title));
    settle(&mut h);
    let drawers = h.query_all_by_label("the oak drawer").count();
    assert_eq!(
        drawers, 3,
        "the card is closed at first and the Queue row open: {drawers} parts show"
    );
}

fn when_from_hash(h: &H, key: &str) -> f32 {
    let frame = card(h, key).frame;
    let hash = h
        .query_all_by_label("#")
        .map(|n| n.rect())
        .filter(|r| frame.contains(r.center()))
        .max_by(|a, b| a.min.y.total_cmp(&b.min.y))
        .expect("no # head");
    let when = h
        .query_all_by_label("When")
        .map(|n| n.rect())
        .find(|r| (r.min.y - hash.min.y).abs() < 3.0 && frame.contains(r.center()))
        .expect("no When head on its line");
    when.min.x - hash.min.x
}

#[test]
fn when_stands_as_far_from_hash_in_flight_as_in_a_queue_row() {
    let mut flight = building(Some(parts(4)));
    fold(&mut flight, "Part 3 of 4");
    let queue = queueing(4, 2, true);
    let (a, b) = (
        when_from_hash(&flight, "TOOLS IN FLIGHT"),
        when_from_hash(&queue, "FEATURES QUEUE"),
    );
    assert!(
        (a - b).abs() < 0.5,
        "When stands {a} pt from # in flight and {b} pt in a queue row"
    );
}

#[test]
fn each_part_shows_the_size_its_plan_gave_it() {
    let mut p = parts(4);
    p.list[0].size = "XL".into();
    p.list[2].size = "M".into();
    let mut h = building(Some(p));
    fold(&mut h, "Part 3 of 4");
    assert!(
        says(&h, "XL") && says(&h, "M"),
        "the list does not say the sizes"
    );
}

#[test]
fn the_branch_parts_draw_done_and_in_their_check() {
    let mut p = parts(5);
    p.list[2].mark = PartMark::Check;
    p.list[2].commit = "b0c1d2e".into();
    p.list[3].mark = PartMark::Hand;
    p.part = 3;
    let mut h = building(Some(p));
    fold(&mut h, "Part 3 of 5");
    assert!(says(&h, "in its check") && says(&h, "b0c1d2e"));
    let frame = card(&h, "TOOLS IN FLIGHT").frame;
    picture(&mut h, "parts-foldout-check", Some(frame));
}
