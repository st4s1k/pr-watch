// Only a selected table takes the wheel (the maintainer, 2026-11-04: "scroll on tables should work only when the table is
// selected, with a highlight of some sort"). The wheel over a table that shows part of its rows moves it a row at a time, as the old terminal board did; `<` and `>`
// still move a whole window of rows, the footer follows, and at the first or last row the wheel stays in the table
// (the maintainer, 2026-11-03: "whould be nice to scroll through tables when rows is not "all"").
mod common;
use common::saved;
use common::{card, settle, texts_and_dots, H};

use eframe::egui::{self, vec2};
use egui_kittest::kittest::{By, Queryable};
use egui_kittest::Harness;
use prw_dev::reader::queue::QueueRow;
use prw_dev::theme::ACCENT;
use prw_dev::Board;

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

/// The range the table's footer reads, "1–4 of 19"
fn range(h: &H) -> String {
    let frame = card(h, KEY).frame;
    texts_and_dots(h)
        .0
        .into_iter()
        .find(|t| t.words.contains(" of 19") && frame.contains_rect(t.rect))
        .map(|t| t.words)
        .expect("the table's range")
}

fn rows(h: &H) -> Vec<String> {
    let frame = card(h, KEY).frame;
    let mut all: Vec<_> = texts_and_dots(h)
        .0
        .into_iter()
        .filter(|t| t.words.starts_with("Row ") && frame.contains_rect(t.rect))
        .collect();
    all.sort_by(|a, b| a.rect.top().total_cmp(&b.rect.top()));
    all.into_iter().map(|t| t.words).collect()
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
        settle(h); // the wheel glides over a few frames
    }
}

/// A click on the table's range text: it selects the table and opens no row
fn select(h: &mut H) {
    let frame = card(h, KEY).frame;
    let at = texts_and_dots(h)
        .0
        .into_iter()
        .find(|t| t.words.contains(" of 19") && frame.contains_rect(t.rect))
        .expect("range")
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
    settle(h);
}

/// The 1 pt accent borders the last frame painted
fn borders(h: &H) -> usize {
    fn walk(s: &egui::Shape, n: &mut usize) {
        match s {
            egui::Shape::Rect(r)
                if r.stroke.color == ACCENT && r.stroke.width == 1.0 && r.fill.a() == 0 =>
            {
                *n += 1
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

fn press(h: &mut H, name: &str) {
    h.query_all(By::new().label(name))
        .find(|n| card(h, KEY).frame.contains(n.rect().center()))
        .expect("a page button")
        .click();
    settle(h);
}

#[test]
fn the_wheel_moves_the_rows_a_row_at_a_time() {
    let mut h = board(940.0);
    select(&mut h);
    assert_eq!(range(&h), "1–4 of 19");
    let top = card(&h, KEY).frame.min.y;
    wheel(&mut h, 2.0);
    assert_eq!(range(&h), "3–6 of 19");
    assert_eq!(rows(&h), ["Row 03", "Row 04", "Row 05", "Row 06"]);
    assert_eq!(card(&h, KEY).frame.min.y, top, "the board did not scroll");
    wheel(&mut h, -1.0);
    assert_eq!(range(&h), "2–5 of 19");
}

#[test]
fn the_arrows_still_move_a_whole_window() {
    let mut h = board(940.0);
    select(&mut h);
    press(&mut h, "Next page");
    assert_eq!(range(&h), "5–8 of 19");
    wheel(&mut h, 1.0);
    assert_eq!(range(&h), "6–9 of 19");
    press(&mut h, "Previous page");
    assert_eq!(range(&h), "2–5 of 19");
}

#[test]
fn at_the_last_row_a_selected_table_keeps_the_wheel() {
    // tall enough to show the whole table under Done, short enough that the board could scroll
    let mut h = board(960.0);
    let top = card(&h, KEY).frame.min.y;
    select(&mut h);
    wheel(&mut h, 40.0);
    assert_eq!(range(&h), "16–19 of 19");
    assert_eq!(
        card(&h, KEY).frame.min.y,
        top,
        "a selected table keeps the wheel, the board does not move"
    );
    let at_end = card(&h, KEY).frame.min.y;
    wheel(&mut h, 10.0);
    assert_eq!(range(&h), "16–19 of 19");
    assert_eq!(
        card(&h, KEY).frame.min.y,
        at_end,
        "a selected table keeps the wheel at its last page"
    );
    assert!(at_end <= top);
}

#[test]
fn an_unselected_table_leaves_the_wheel_to_the_board() {
    let mut h = board(880.0);
    let top = card(&h, KEY).frame.min.y;
    wheel(&mut h, 4.0);
    assert_eq!(range(&h), "1–4 of 19");
    assert!(card(&h, KEY).frame.min.y < top, "the board did not scroll");
    assert_eq!(borders(&h), 0);
}

#[test]
fn a_click_selects_a_table_and_outside_or_escape_deselects_it() {
    let mut h = board(940.0);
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

/// A long title, a long kept-because with a line break and a long kind never widen a table past its card, and a reason
/// stays on one line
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
        q.rows[0].building = true; // its "Building" line is under In flight, with how long it has built
        q.rows[0].ran = Some(16);
    });
    common::flight(&mut r, "refactor", |f| {
        *f = prw_dev::reader::flight::InFlight::Nothing
    });
    r["later"]["refactor"] = serde_json::json!({"rows": (1..=6).map(|n| serde_json::json!({"id": format!("l{n}"), "day": "11-04 01:22", "title": format!("A later item number {n} with a long title to cut"), "valuable": long.replace("\\n", "\n")})).collect::<Vec<_>>()});
    let mut b = Board::new(r);
    for k in [
        "RUNNERS", "JOBS", "SOURCES", "USAGE", "RELEASED", "FEATURES", "BUGS", "TESTS", "TOOLS",
    ] {
        b.folded.insert(k.to_string());
    }
    b.later_seen.insert("REFACTOR LATER".into());
    b.rows.insert("REFACTOR QUEUE".into(), usize::MAX);
    b.rows.insert("REFACTOR LATER".into(), usize::MAX);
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

/// The board's scroll after a wheel over the first row on screen, with the table `rows` set to `size` rows a page
fn board_scrolls(size: usize, select_it: bool, count: usize) -> bool {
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
    b.rows.insert(KEY.into(), size);
    let mut h = Harness::builder()
        .with_size(vec2(700.0, 880.0))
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
fn a_table_of_one_page_leaves_the_wheel_to_the_board() {
    assert!(board_scrolls(usize::MAX, true, 12), "Rows all, selected");
    assert!(
        board_scrolls(usize::MAX, false, 12),
        "Rows all, not selected"
    );
    assert!(
        board_scrolls(20, true, 12),
        "fewer rows than a page, selected"
    );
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

/// The first click anywhere in an unselected table (a row, a head, a page arrow) only selects it (the maintainer, 2026-11-04
/// 02:07); the Rows menu works at once
#[test]
fn a_first_click_only_selects_the_table() {
    let mut h = board(940.0);
    assert!(h.state().selected.is_none());
    let row = centre_of(&h, "Row 01");
    click(&mut h, row);
    assert_eq!(h.state().selected.as_deref(), Some(KEY));
    assert!(h.state().opened.is_none(), "the row stays closed");
    click(&mut h, row);
    assert!(h.state().opened.is_some(), "a second click opens it");
    click(&mut h, row);
    assert!(h.state().opened.is_none());

    let mut h = board(940.0);
    let head = centre_of(&h, "Title");
    click(&mut h, head);
    assert!(h.state().sorts.is_empty(), "the head only selected");
    click(&mut h, head);
    assert!(!h.state().sorts.is_empty(), "then it sorts");

    let mut h = board(940.0);
    let frame = card(&h, KEY).frame;
    let arrow = h
        .query_all(By::new().label("Next page"))
        .find(|n| frame.contains(n.rect().center()))
        .expect("arrow")
        .rect()
        .center();
    click(&mut h, arrow);
    assert_eq!(range(&h), "1–4 of 19", "the arrow only selected");
    click(&mut h, arrow);
    assert_eq!(range(&h), "5–8 of 19");
}
