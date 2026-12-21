use crate::common;
use common::saved;
use common::{card, settle, texts_and_dots, H};

use eframe::egui::{self, vec2};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use prw_dev::reader::queue::QueueRow;
use prw_dev::Board;
use prw_ui::theme::SPRING_NIGHT;

const KEY: &str = "REFACTOR QUEUE";

fn board(high: f32) -> H {
    let mut r = saved();
    let rows = (1..=19)
        .map(|n| QueueRow {
            id: format!("r{n}"),
            title: format!("Row {n:02}"),
            n,
            ..QueueRow::default()
        })
        .collect();
    common::queue(&mut r, "refactor", |q| q.rows = rows);
    let mut b = Board::new(r);
    for k in [
        "RUNNERS", "JOBS", "SOURCES", "USAGE", "RELEASED", "FEATURES", "BUGS", "TESTS",
    ] {
        b.folded.insert(k.to_string());
    }
    let mut h = Harness::builder()
        .with_size(vec2(700.0, high))
        .with_pixels_per_point(2.0)
        .with_render_cursor(false)
        .build_ui_state(|ui, b: &mut Board| b.ui(ui), b);
    settle(&mut h);
    h
}

fn wheel(h: &mut H, notches: f32) {
    let screen = h.ctx.content_rect();
    let at = texts_and_dots(h)
        .0
        .into_iter()
        .find(|t| t.words.starts_with("Row ") && screen.contains(t.rect.center()))
        .expect("a row on screen")
        .rect
        .center();
    h.hover_at(at);
    h.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: vec2(0.0, -22.0 * notches),
        modifiers: egui::Modifiers::NONE,
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
    });
    for _ in 0..12 {
        settle(h);
    }
}

fn select(h: &mut H) {
    let at = centre_of(h, "Row 01");
    h.hover_at(at);
    h.event(egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: egui::Modifiers::NONE,
    });
    h.event(egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: egui::Modifiers::NONE,
    });
    settle(h);
}

fn borders(h: &H) -> usize {
    fn walk(s: &egui::Shape, n: &mut usize) {
        match s {
            egui::Shape::Rect(r)
                if r.stroke.color == SPRING_NIGHT.blue
                    && (r.stroke.width - 1.0).abs() < f32::EPSILON
                    && r.fill.a() == 0 =>
            {
                *n += 1;
            }
            egui::Shape::Vec(all) => all.iter().for_each(|s| walk(s, n)),
            _ => {}
        }
    }
    let mut n = 0;
    h.output()
        .shapes
        .iter()
        .for_each(|c| walk(&c.shape, &mut n));
    n
}

#[test]
fn all_queue_rows_show_with_no_pager() {
    let mut r = saved();
    let rows = (1..=10)
        .map(|n| QueueRow {
            id: format!("r{n}"),
            title: format!("Ten row {n:02}"),
            n,
            ..QueueRow::default()
        })
        .collect();
    common::queue(&mut r, "refactor", |q| q.rows = rows);
    let mut b = Board::new(r);
    for k in [
        "RUNNERS", "JOBS", "SOURCES", "USAGE", "RELEASED", "FEATURES", "BUGS", "TESTS",
    ] {
        b.folded.insert(k.to_string());
    }
    let mut h = Harness::builder()
        .with_size(vec2(700.0, 900.0))
        .with_pixels_per_point(2.0)
        .with_render_cursor(false)
        .build_ui_state(|ui, b: &mut Board| b.ui(ui), b);
    settle(&mut h);
    common::tall(&mut h);
    for n in 1..=10 {
        assert!(
            h.query_by_label(&format!("Ten row {n:02}")).is_some(),
            "missing Ten row {n:02}"
        );
    }
    assert!(h.query_by_label_contains("1–4 of 10").is_none());
    assert!(h.query_by_label("Next page").is_none());
    assert!(h.query_by_label("Previous page").is_none());
    assert!(h.query_by_label("Rows").is_none());
}

#[test]
fn an_unselected_table_leaves_the_wheel_to_the_board() {
    let mut h = board(1003.0);
    let top = card(&h, KEY).frame.min.y;
    wheel(&mut h, 4.0);
    assert!(card(&h, KEY).frame.min.y < top, "the board did not scroll");
    assert_eq!(borders(&h), 0);
}

#[test]
fn a_click_selects_a_table_and_outside_or_escape_deselects_it() {
    let mut h = board(1063.0);
    select(&mut h);
    assert_eq!(borders(&h), 1, "a selected table has a border");
    let frame = card(&h, KEY).frame;
    common::picture(&mut h, "table-selected", Some(frame));
    let at = egui::pos2(10.0, 10.0);
    h.hover_at(at);
    h.event(egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: egui::Modifiers::NONE,
    });
    h.event(egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: egui::Modifiers::NONE,
    });
    settle(&mut h);
    assert_eq!(borders(&h), 0, "a click outside deselects");
    select(&mut h);
    h.key_press(egui::Key::Escape);
    settle(&mut h);
    assert_eq!(borders(&h), 0, "Esc deselects");
}

fn within(h: &H, key: &str) {
    let frame = card(h, key).frame;
    for t in texts_and_dots(h).0 {
        if frame.expand(2.0).contains(t.rect.center()) {
            assert!(
                t.rect.right() <= frame.right() + 1.0,
                "{:?} runs past its card ({} > {})",
                t.words,
                t.rect.right(),
                frame.right()
            );
        }
    }
}

#[test]
fn a_table_stays_inside_its_card() {
    use prw_dev::reader::items::Kind;
    let mut r = saved();
    let long = "new work, waits until the port's 52 parity items are done and the maintainer says so\\nthen it is queued (the maintainer, 2026-11-04 01:26) and a lot more words, done 01:26)";
    let rows: Vec<_> = (1..=12)
        .map(|n| QueueRow {
            id: format!("r{n}"),
            title: format!("Row {n:02} with a title long enough to need cutting somewhere near the end of the line, and then some more"),
            n,
            kind: Some(if n == 7 { Kind::Other("a-surprisingly-long-kind-word-nobody-planned".into()) } else { Kind::Parity }),
            ..QueueRow::default()
        })
        .collect();
    common::queue(&mut r, "refactor", |q| {
        q.rows = rows;
        q.rows[0].building = true;
        q.rows[0].ran = Some(16);
    });
    common::flight(&mut r, "refactor", |f| {
        *f = prw_dev::reader::flight::InFlight::Nothing;
    });
    r["later"]["refactor"] = serde_json::json!({"rows": (1..=6).map(|n| serde_json::json!({"id": format!("l{n}"), "day": "11-04 01:22", "title": format!("A later item number {n} with a long title to cut"), "valuable": long.replace("\\n", "\n")})).collect::<Vec<_>>()});
    let mut b = Board::new(r);
    for k in [
        "RUNNERS", "JOBS", "SOURCES", "USAGE", "RELEASED", "FEATURES", "BUGS", "TESTS", "TOOLS",
    ] {
        b.folded.insert(k.to_string());
    }
    b.later_seen.insert("REFACTOR LATER".into());
    let mut h = Harness::builder()
        .with_size(vec2(700.0, 1800.0))
        .with_pixels_per_point(2.0)
        .with_render_cursor(false)
        .build_ui_state(|ui, b: &mut Board| b.ui(ui), b);
    settle(&mut h);
    within(&h, KEY);
    within(&h, "REFACTOR LATER");
    let flight = card(&h, "REFACTOR IN FLIGHT").frame;
    assert!(
        texts_and_dots(&h)
            .0
            .iter()
            .any(|t| t.words == "for 16\u{a0}min" && flight.contains_rect(t.rect)),
        "the Building line says how long, inside its card"
    );
    within(&h, "REFACTOR IN FLIGHT");
    let later = card(&h, "REFACTOR LATER").frame;
    let titles: Vec<_> = texts_and_dots(&h)
        .0
        .into_iter()
        .filter(|t| t.words.starts_with("A later item number") && later.contains_rect(t.rect))
        .collect();
    assert_eq!(titles.len(), 6);
    assert!(
        titles.iter().all(|t| t.rect.height() < 22.0),
        "a title is one line"
    );
    let frame = card(&h, KEY).frame;
    let kind = texts_and_dots(&h)
        .0
        .into_iter()
        .any(|t| t.words.starts_with("a-surpris") && frame.contains_rect(t.rect));
    assert!(kind, "a kind of any word shows");
    let frame = card(&h, KEY).frame;
    common::picture(&mut h, "table-in-card", Some(frame));
}

fn board_scrolls(select_it: bool, count: usize) -> bool {
    let mut r = saved();
    let rows = (1..=count)
        .map(|n| QueueRow {
            id: format!("r{n}"),
            title: format!("Row {n:02}"),
            n,
            ..QueueRow::default()
        })
        .collect();
    common::queue(&mut r, "refactor", |q| q.rows = rows);
    let mut b = Board::new(r);
    for k in [
        "RUNNERS", "JOBS", "SOURCES", "USAGE", "RELEASED", "FEATURES", "BUGS", "TESTS",
    ] {
        b.folded.insert(k.to_string());
    }
    let mut h = Harness::builder()
        .with_size(vec2(700.0, 1003.0))
        .with_pixels_per_point(2.0)
        .with_render_cursor(false)
        .build_ui_state(|ui, b: &mut Board| b.ui(ui), b);
    settle(&mut h);
    let top = card(&h, KEY).frame.min.y;
    if select_it {
        let frame = card(&h, KEY).frame;
        let at = texts_and_dots(&h)
            .0
            .into_iter()
            .find(|t| t.words.starts_with("Row ") && frame.contains_rect(t.rect))
            .expect("a row")
            .rect
            .center();
        h.hover_at(at);
        h.event(egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        });
        h.event(egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        });
        settle(&mut h);
    }
    wheel(&mut h, 4.0);
    card(&h, KEY).frame.min.y < top
}

#[test]
fn a_table_leaves_the_wheel_to_the_board() {
    assert!(board_scrolls(true, 12), "selected");
    assert!(board_scrolls(false, 12), "not selected");
}

fn click(h: &mut H, at: egui::Pos2) {
    h.hover_at(at);
    h.event(egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: egui::Modifiers::NONE,
    });
    h.event(egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: egui::Modifiers::NONE,
    });
    settle(h);
}

fn centre_of(h: &H, words: &str) -> egui::Pos2 {
    let frame = card(h, KEY).frame;
    texts_and_dots(h)
        .0
        .into_iter()
        .find(|t| t.words == words && frame.contains_rect(t.rect))
        .unwrap_or_else(|| panic!("{words}"))
        .rect
        .center()
}

#[test]
fn a_first_click_only_selects_the_table() {
    let mut h = board(1063.0);
    assert!(h.state().selected.is_none());
    let row = centre_of(&h, "Row 01");
    click(&mut h, row);
    assert_eq!(h.state().selected.as_deref(), Some(KEY));
    assert!(h.state().opened.is_none(), "the row stays closed");
    click(&mut h, row);
    assert!(h.state().opened.is_some(), "a second click opens it");
    click(&mut h, row);
    assert!(h.state().opened.is_none());

    let mut h = board(1063.0);
    let head = centre_of(&h, "Title");
    click(&mut h, head);
    assert!(h.state().sorts.is_empty(), "the head only selected");
    click(&mut h, head);
    assert!(!h.state().sorts.is_empty(), "then it sorts");
}
