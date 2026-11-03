// The lanes read as a tree with an icon each, their titles stay pinned while you scroll, and a row that waits says
// "after <item>" (the maintainer, 2026-10-30: "Queue C2"; "hard to distinguish which queue is which quickly visually").
mod common;
use common::{card, painted, settle, texts_and_dots, Text, H};

use board_window::reader::items::{Kind, Size};
use board_window::reader::queue::QueueRow;
use board_window::{heads, saved, Board};
use eframe::egui::{self, vec2, Rect};
use egui_kittest::kittest::{By, Queryable};
use egui_kittest::Harness;
use serde_json::{json, Value};

const STEP: f32 = 20.0;

fn item(id: &str, n: usize, after: &[&str]) -> QueueRow {
    QueueRow {
        id: id.into(),
        title: format!("Title of {id}"),
        size: Some(Size::M),
        kind: Some(Kind::Feature),
        n,
        after: after.iter().map(|a| a.to_string()).collect(),
        window_pct: Some(0.5),
        minutes: Some(10.0),
        ..QueueRow::default()
    }
}

/// The saved read with Rust's queue a chain (old-files waits for the switch, which comes last) and Tools with three
/// parked rows
fn world(after: bool) -> Value {
    let mut r = saved();
    let at = |ids: &[&'static str]| if after { ids.to_vec() } else { vec![] };
    let mut next = vec![
        item("rust-old-files", 1, &at(&["rust-switch"])),
        item("rust-serve", 2, &[]),
        item("rust-sessions", 3, &at(&["rust-serve"])),
        item("rust-pr", 4, &at(&["rust-sessions"])),
        item("rust-chat", 5, &[]),
        item("rust-settings", 6, &[]),
        item("rust-install", 7, &[]),
        item("rust-switch", 8, &[]),
    ];
    next.extend((9..20).map(|n| item(&format!("rust-more-{n}"), n, &[])));
    common::queue(&mut r, "rust", |q| q.rows = next);
    r["parked"]["tools"] = json!({"rows": [
        {"id": "p1", "day": "10-30 00:32", "title": "First parked one", "why": "waits for the switch"},
        {"id": "p2", "day": "10-30 00:33", "title": "Second parked one", "why": "waits for the switch"},
        {"id": "p3", "day": "10-30 00:34", "title": "Third parked one", "why": "waits for the switch"},
    ]});
    r
}

/// The board in a 700 wide window `high` tall, the top cards and the first three lanes folded, Rust's queue whole
fn board(read: Value, high: f32) -> H {
    let mut b = Board::new(read);
    for k in ["RUNNERS", "USAGE", "WAITING", "RELEASED", "FEATURES", "BUGS", "TESTS"] {
        b.folded.insert(k.to_string());
    }
    b.folded.remove("TOOLS");
    b.rows.insert("RUST QUEUE".into(), usize::MAX);
    let mut h = Harness::builder()
        .with_size(vec2(700.0, high))
        .with_pixels_per_point(2.0)
        .with_render_cursor(false)
        .build_ui_state(|ui, b: &mut Board| b.ui(ui), b);
    settle(&mut h);
    h
}

/// Scrolls the board until `key`'s card has gone `past` points above the place it had (the wheel, as a hand)
fn scroll_past(h: &mut H, key: &str, past: f32) {
    let top = card(h, key).frame.min.y;
    h.hover_at(egui::pos2(10.0, 200.0));
    h.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: vec2(0.0, -(top + past)),
        modifiers: egui::Modifiers::NONE,
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
    });
    for _ in 0..12 {
        settle(h); // the scroll glides over a few frames
    }
    assert!(card(h, key).frame.min.y < 0.0, "the board did not scroll");
}

/// Each picture the last frame painted: its place and its texture
fn pictures(h: &H) -> Vec<(Rect, egui::TextureId)> {
    fn walk(shape: &egui::Shape, out: &mut Vec<(Rect, egui::TextureId)>) {
        match shape {
            egui::Shape::Mesh(m) => out.push((m.calc_bounds(), m.texture_id)),
            egui::Shape::Rect(r) if r.fill_texture_id() != egui::TextureId::default() => out.push((r.rect, r.fill_texture_id())),
            egui::Shape::Vec(all) => all.iter().for_each(|s| walk(s, out)),
            _ => {}
        }
    }
    let mut out = vec![];
    for clipped in &h.output().shapes {
        walk(&clipped.shape, &mut out);
    }
    out
}

/// The place cell of the row titled `title`: the first text on the row's line, left of the title
fn place(h: &H, title: &str) -> String {
    let at = words(h, title).into_iter().next().unwrap_or_else(|| panic!("no row {title}")).rect;
    let mut cells: Vec<Text> = texts_and_dots(h)
        .0
        .into_iter()
        .filter(|t| (t.rect.center().y - at.center().y).abs() < 3.0 && t.rect.right() <= at.left())
        .collect();
    cells.sort_by(|a, b| a.rect.left().total_cmp(&b.rect.left()));
    cells.into_iter().next().map(|t| t.words).unwrap_or_default()
}

fn words(h: &H, w: &str) -> Vec<Text> {
    texts_and_dots(h).0.into_iter().filter(|t| t.words == w).collect()
}

/// The text `w` that is drawn in the top `limit` points of the window
fn on_top(h: &H, w: &str, limit: f32) -> Text {
    words(h, w)
        .into_iter()
        .find(|t| t.rect.center().y > 0.0 && t.rect.center().y < limit)
        .unwrap_or_else(|| panic!("no pinned {w} in the top {limit} points"))
}

#[test]
fn sections_sit_one_step_in_with_a_guide() {
    let h = board(world(true), 1500.0);
    let (lane, queue) = (card(&h, "TOOLS"), card(&h, "TOOLS QUEUE"));
    assert_eq!(queue.frame.min.x - lane.frame.min.x, STEP, "a part sits one step in");
    // a 1 pt line down from under the fold arrow (8 pt in) to the lane's last part
    let guide = painted(&h)
        .1
        .into_iter()
        .find(|(p, w)| *w == 1.0 && p[0].x == p[1].x && (p[0].x - (lane.frame.min.x + 8.0)).abs() < 0.5 && p[0].y < p[1].y)
        .expect("no guide line")
        .0;
    let last = ["TOOLS IN FLIGHT", "TOOLS QUEUE", "TOOLS PARKED"].iter().map(|k| card(&h, k).frame.max.y).fold(0.0, f32::max);
    assert!(guide[0].y > lane.frame.min.y && guide[0].y < queue.frame.min.y, "it starts under the header");
    assert!(guide[1].y >= last - 4.0, "it ends at the lane's last part");
    // the gap between two lanes: the tree's 10 pt over today's
    let gap = card(&h, "RUST").frame.min.y - lane.frame.max.y;
    assert!(gap >= 10.0 + 6.0, "{gap} pt between two lanes");
}

#[test]
fn each_lane_has_its_own_icon() {
    let mut h = board(world(true), 1500.0);
    for _ in 0..10 {
        std::thread::sleep(std::time::Duration::from_millis(20)); // the pictures load on threads of their own
        settle(&mut h);
    }
    let mut seen = vec![];
    for (key, name) in [("FEATURES", "Features"), ("BUGS", "Bugs"), ("TESTS", "Tests"), ("TOOLS", "Tools"), ("RUST", "Rust")] {
        let frame = card(&h, key).frame;
        let title = words(&h, name).into_iter().find(|t| frame.contains(t.rect.center())).expect("the lane's name");
        // the picture nearest to the name, on its left
        let (rect, id) = pictures(&h)
            .into_iter()
            .filter(|(r, _)| (r.center().y - title.rect.center().y).abs() < 3.0 && r.right() <= title.rect.left() && frame.contains(r.center()))
            .max_by(|a, b| a.0.right().total_cmp(&b.0.right()))
            .unwrap_or_else(|| panic!("no icon before {name}"));
        assert_eq!(rect.size(), vec2(16.0, 16.0), "{name}'s icon is 16 pt");
        assert!(!seen.contains(&id), "{name}'s icon is another lane's");
        seen.push(id);
    }
}

#[test]
fn the_stack_pins_lane_section_columns() {
    let mut h = board(world(true), 400.0);
    // Rust's queue, scrolled about three rows in
    scroll_past(&mut h, "RUST QUEUE", 20.0 + 26.0 + 3.0 * 22.0 - 40.0);
    let lane = on_top(&h, "Rust", 60.0);
    let top = lane.rect.center().y - 13.0; // the pinned header row is 26 high
    let part = on_top(&h, "Queue", 120.0);
    let column = on_top(&h, "Title", 120.0);
    assert!(lane.rect.center().y < part.rect.center().y && part.rect.center().y < column.rect.center().y);
    assert!(column.rect.center().y < top + 26.0 + 26.0 + 20.0, "the stack is lane, part, column row");
    let name = heads(&h.ctx, "RUST QUEUE").into_iter().find(|(n, _)| n == "Title").expect("the table's Title").1;
    assert!((column.rect.min.x - name.min.x).abs() <= 0.5, "pinned x {} against {}", column.rect.min.x, name.min.x);
    for (n, at) in heads(&h.ctx, "RUST QUEUE") {
        let pinned = on_top(&h, &n, 120.0);
        assert!((pinned.rect.min.x - at.min.x).abs() <= 0.5, "{n}: pinned x {} against {}", pinned.rect.min.x, at.min.x);
    }
}

#[test]
fn the_stack_pins_a_parked_table_too() {
    let mut h = board(world(true), 400.0);
    scroll_past(&mut h, "TOOLS PARKED", 20.0 + 26.0 + 22.0 - 40.0);
    let lane = on_top(&h, "Tools", 60.0);
    let part = on_top(&h, "Parked", 120.0);
    assert!(lane.rect.center().y < part.rect.center().y);
    for (n, at) in heads(&h.ctx, "TOOLS PARKED") {
        let pinned = on_top(&h, &n, 120.0);
        assert!((pinned.rect.min.x - at.min.x).abs() <= 0.5, "{n}: pinned x {} against {}", pinned.rect.min.x, at.min.x);
    }
}

#[test]
fn the_pinned_header_folds_its_lane() {
    let mut h = board(world(true), 400.0);
    scroll_past(&mut h, "RUST QUEUE", 20.0 + 26.0 + 3.0 * 22.0 - 40.0);
    on_top(&h, "Queue", 120.0);
    // the pinned header folds its lane
    h.query_all(By::new().label("fold Rust"))
        .find(|n| n.rect().center().y > 0.0 && n.rect().center().y < 60.0)
        .expect("the pinned fold arrow")
        .click();
    for _ in 0..12 {
        settle(&mut h);
    }
    let rust = card(&h, "RUST").frame;
    assert!(rust.height() < 40.0, "Rust is folded: {} pt", rust.height());
}

#[test]
fn a_waiting_row_says_after_its_need() {
    let h = board(world(true), 1500.0);
    let y = |w: &str| h.get_by_label_contains(w).rect().center().y;
    let after = |w: &str| words(&h, w).into_iter().next().map(|t| t.rect.center().y).unwrap_or_else(|| panic!("no {w}"));
    assert!(after("after rust-serve") > y("Title of rust-serve"), "it sits below the item it waits for");
    assert!(after("after rust-switch") > y("Title of rust-switch"));
    assert!(y("Title of rust-old-files") > y("Title of rust-switch"), "old-files comes after the switch");
    assert_eq!(place(&h, "Title of rust-serve"), "2", "a row that waits for nothing keeps its place number");
    assert_eq!(place(&h, "Title of rust-old-files"), "after rust-switch");
    let h = board(world(false), 1500.0);
    assert_eq!(place(&h, "Title of rust-old-files"), "1", "old-files reads its number again");
}

#[test]
fn a_need_in_another_lane_does_not_move_the_row() {
    let mut r = saved();
    // b waits for a, which is in this queue; a waits for x, which is not: a stands first, b right after it
    let next = vec![item("rust-b", 1, &["rust-a"]), item("rust-a", 2, &["x"])];
    common::queue(&mut r, "rust", |q| q.rows = next);
    let h = board(r, 1500.0);
    let y = |w: &str| h.get_by_label_contains(w).rect().center().y;
    assert!(y("Title of rust-a") < y("Title of rust-b"));
    assert_eq!(place(&h, "Title of rust-a"), "after x");
    assert_eq!(place(&h, "Title of rust-b"), "after rust-a");
}

#[test]
fn all_five_lanes_show_the_same_four_headings() {
    // the maintainer, 2026-10-30: "make sure all queues have all sections"
    let mut r = saved();
    for key in ["queue", "bugs", "testfix", "tools", "rust"] {
        common::queue(&mut r, key, |q| q.rows = vec![item(&format!("{key}-one"), 1, &[])]);
        r["done"][key] = json!({"Ok": [{"day": "10-30 12:00", "title": format!("{key} done"), "sha": "abc1234"}]});
        r["parked"][key] = json!({"rows": [{"id": "p", "day": "10-30 00:32", "title": format!("{key} parked"), "why": "waits"}]});
        r["later"][key] = json!({"rows": [{"id": "l", "day": "10-30 00:32", "title": format!("{key} later"), "valuable": "kept"}]});
    }
    let mut b = Board::new(r);
    b.folded.remove("TOOLS"); // folded at first
    let h = common::drawn_from(b, common::WIDE);
    for lane in ["FEATURES", "BUGS", "TESTS", "TOOLS", "RUST"] {
        for part in ["QUEUE", "DONE", "PARKED", "LATER"] {
            common::card(&h, &format!("{lane} {part}"));
        }
    }
}

#[test]
fn the_tests_lane_has_a_runner_and_a_test_runs_part() {
    let h = common::drawn_from(Board::new(saved()), common::WIDE);
    let lane = card(&h, "TESTS").frame;
    let (flight, runs, queue) = (card(&h, "TESTS IN FLIGHT").frame, card(&h, "TESTS TEST RUNS").frame, card(&h, "TESTS QUEUE").frame);
    assert!(flight.max.y <= runs.min.y + 0.5 && runs.max.y <= queue.min.y + 0.5, "In flight, Test runs, Queue, top down");
    let at = |label: &str| h.query_all_by_label(label).map(|n| n.rect()).filter(|r| lane.contains(r.center())).collect::<Vec<_>>();
    let last = at("Last run");
    assert!(last.iter().any(|r| runs.contains(r.center())), "Last run is in Test runs");
    assert!(last.iter().all(|r| !flight.contains(r.center())), "Last run is not in In flight");
    for label in ["Pause", "Pause job", "Pause runner", "Resume", "Start"] {
        assert!(at(label).iter().all(|r| r.center().y >= flight.min.y), "{label} sits in the Tests lane's title row");
    }
}
