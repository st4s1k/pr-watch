// The lanes read as a tree with an icon each, their titles stay pinned while you scroll, and a row that waits says
// "after <item>" in grey after its title (the maintainer, 2026-10-30: "Queue C2"; "hard to distinguish which queue is which quickly visually").
mod common;
use common::saved;
use common::{card, painted, settle, texts_and_dots, Text, H};

use eframe::egui::{self, vec2, Rect};
use egui_kittest::kittest::{By, Queryable};
use egui_kittest::Harness;
use prw_dev::reader::flight::{Flight, InFlight};
use prw_dev::reader::items::{Kind, Size};
use prw_dev::reader::queue::QueueRow;
use prw_dev::reader::shipping::StageState;
use prw_dev::reader::stages::{Stage, StageName};
use prw_dev::{heads, Board};
use serde_json::{json, Value};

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
    common::queue(&mut r, "refactor", |q| q.rows = next);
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
    for k in [
        "RUNNERS", "JOBS", "SOURCES", "USAGE", "RELEASED", "FEATURES", "BUGS", "TESTS",
    ] {
        b.folded.insert(k.to_string());
    }
    b.folded.remove("TOOLS");
    b.rows.insert("REFACTOR QUEUE".into(), usize::MAX);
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
            egui::Shape::Rect(r) if r.fill_texture_id() != egui::TextureId::default() => {
                out.push((r.rect, r.fill_texture_id()))
            }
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
    let at = words(h, title)
        .into_iter()
        .next()
        .unwrap_or_else(|| panic!("no row {title}"))
        .rect;
    let mut cells: Vec<Text> = texts_and_dots(h)
        .0
        .into_iter()
        .filter(|t| (t.rect.center().y - at.center().y).abs() < 3.0 && t.rect.right() <= at.left())
        .collect();
    cells.sort_by(|a, b| a.rect.left().total_cmp(&b.rect.left()));
    cells
        .into_iter()
        .next()
        .map(|t| t.words)
        .unwrap_or_default()
}

fn words(h: &H, w: &str) -> Vec<Text> {
    texts_and_dots(h)
        .0
        .into_iter()
        .filter(|t| t.words == w)
        .collect()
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
    let chevron = h.get_by_label("fold Tools").rect();
    assert_eq!(
        queue.frame.min.x - lane.frame.min.x,
        chevron.width() + 4.0,
        "a part sits one step in"
    );
    // a 1 pt line down from under the fold arrow to the lane's last part
    let guide = painted(&h)
        .1
        .into_iter()
        .find(|(p, w)| {
            *w == 1.0
                && p[0].x == p[1].x
                && (p[0].x - chevron.center().x).abs() < 0.5
                && p[0].y < p[1].y
        })
        .expect("no guide line")
        .0;
    let last = ["TOOLS IN FLIGHT", "TOOLS QUEUE", "TOOLS PARKED"]
        .iter()
        .map(|k| card(&h, k).frame.max.y)
        .fold(0.0, f32::max);
    assert!(
        guide[0].y > lane.frame.min.y && guide[0].y < queue.frame.min.y,
        "it starts under the header"
    );
    assert!(guide[1].y >= last - 4.0, "it ends at the lane's last part");
    // the gap between two lanes: the tree's 10 pt over today's
    let gap = card(&h, "REFACTOR").frame.min.y - lane.frame.max.y;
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
    for (key, name) in [
        ("FEATURES", "Features"),
        ("BUGS", "Bugs"),
        ("TESTS", "Tests"),
        ("TOOLS", "Tools"),
        ("REFACTOR", "Refactor"),
    ] {
        let frame = card(&h, key).frame;
        let title = words(&h, name)
            .into_iter()
            .find(|t| frame.contains(t.rect.center()))
            .expect("the lane's name");
        // the picture nearest to the name, on its left
        let (rect, id) = pictures(&h)
            .into_iter()
            .filter(|(r, _)| {
                (r.center().y - title.rect.center().y).abs() < 3.0
                    && r.right() <= title.rect.left()
                    && frame.contains(r.center())
            })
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
    scroll_past(&mut h, "REFACTOR QUEUE", 20.0 + 26.0 + 3.0 * 22.0 - 40.0);
    let lane = on_top(&h, "Refactor", 60.0);
    let top = lane.rect.center().y - 13.0; // the pinned header row is 26 high
    let part = on_top(&h, "Queue", 120.0);
    let column = on_top(&h, "Title", 120.0);
    assert!(
        lane.rect.center().y < part.rect.center().y
            && part.rect.center().y < column.rect.center().y
    );
    assert!(
        column.rect.center().y < top + 26.0 + 26.0 + 20.0,
        "the stack is lane, part, column row"
    );
    let name = heads(&h.ctx, "REFACTOR QUEUE")
        .into_iter()
        .find(|(n, _)| n == "Title")
        .expect("the table's Title")
        .1;
    assert!(
        (column.rect.min.x - name.min.x).abs() <= 0.5,
        "pinned x {} against {}",
        column.rect.min.x,
        name.min.x
    );
    for (n, at) in heads(&h.ctx, "REFACTOR QUEUE") {
        let pinned = on_top(&h, &n, 120.0);
        assert!(
            (pinned.rect.min.x - at.min.x).abs() <= 0.5,
            "{n}: pinned x {} against {}",
            pinned.rect.min.x,
            at.min.x
        );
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
        assert!(
            (pinned.rect.min.x - at.min.x).abs() <= 0.5,
            "{n}: pinned x {} against {}",
            pinned.rect.min.x,
            at.min.x
        );
    }
}

#[test]
fn the_pinned_header_folds_its_lane() {
    let mut h = board(world(true), 400.0);
    scroll_past(&mut h, "REFACTOR QUEUE", 20.0 + 26.0 + 3.0 * 22.0 - 40.0);
    on_top(&h, "Queue", 120.0);
    // the pinned header folds its lane
    h.query_all(By::new().label("fold Refactor"))
        .find(|n| n.rect().center().y > 0.0 && n.rect().center().y < 60.0)
        .expect("the pinned fold arrow")
        .click();
    for _ in 0..12 {
        settle(&mut h);
    }
    let refactor = card(&h, "REFACTOR").frame;
    assert!(
        refactor.height() < 40.0,
        "Refactor is folded: {} pt",
        refactor.height()
    );
}

#[test]
fn places_run_one_to_n() {
    let h = board(world(true), 2200.0);
    let left = card(&h, "REFACTOR QUEUE").frame.min.x;
    let mut cells: Vec<(f32, String)> = texts_and_dots(&h)
        .0
        .into_iter()
        .filter(|t| {
            t.rect.center().x < left + 60.0
                && t.rect.top() > card(&h, "REFACTOR QUEUE").frame.min.y
                && t.words
                    .parse::<usize>()
                    .is_ok_and(|n| (1..=19).contains(&n))
        })
        .map(|t| (t.rect.center().y, t.words))
        .collect();
    cells.sort_by(|a, b| a.0.total_cmp(&b.0));
    let shown: Vec<String> = cells.into_iter().map(|(_, w)| w).collect();
    assert_eq!(shown, (1..=19).map(|n| n.to_string()).collect::<Vec<_>>());
}

#[test]
fn a_waiting_row_has_a_place_and_a_grey_note() {
    let h = board(world(true), 2200.0);
    let y = |w: &str| h.get_by_label_contains(w).rect().center().y;
    assert!(
        y("Title of rust-old-files") > y("Title of rust-switch"),
        "old-files comes after the switch"
    );
    assert!(
        place(&h, "Title of rust-old-files")
            .parse::<usize>()
            .is_ok(),
        "a waiting row has a number too"
    );
    let title = words(&h, "Title of rust-old-files").remove(0).rect;
    let note = words(&h, "after rust-switch").remove(0);
    assert!(
        (note.rect.center().y - title.center().y).abs() < 3.0,
        "the note is on the title's line"
    );
    assert!(
        note.rect.left() >= title.right(),
        "the note is right of the title"
    );
    let grey = prw_dev::theme::TEXT3;
    assert!(
        note.colour == grey || note.colour == grey.gamma_multiply(0.55),
        "grey, faded like the rest"
    );
    let h = board(world(false), 2200.0);
    assert!(
        words(&h, "after rust-switch").is_empty(),
        "no need, no note"
    );
}

#[test]
fn a_need_in_another_lane_does_not_move_the_row() {
    let mut r = saved();
    // b waits for a, which is in this queue; a waits for x, which is not: a stands first, b right after it
    let next = vec![item("rust-b", 1, &["rust-a"]), item("rust-a", 2, &["x"])];
    common::queue(&mut r, "refactor", |q| q.rows = next);
    let h = board(r, 2200.0);
    let y = |w: &str| h.get_by_label_contains(w).rect().center().y;
    assert!(y("Title of rust-a") < y("Title of rust-b"));
    assert_eq!(
        (place(&h, "Title of rust-a"), place(&h, "Title of rust-b")),
        ("1".into(), "2".into())
    );
    assert_eq!(words(&h, "after x").len(), 1);
    assert_eq!(words(&h, "after rust-a").len(), 1);
}

#[test]
fn the_lane_line_is_below_the_top_bar() {
    let mut r = world(true);
    let stage = |name, state| Stage {
        name,
        state,
        value: String::new(),
        unit: String::new(),
        detail: String::new(),
        weight: 1.0,
        fraction: None,
        step: String::new(),
        stuck: false,
        session: String::new(),
        opens: Default::default(),
    };
    let flight = Flight {
        item: "Running".into(),
        commit: "abc1234".into(),
        pushed: None,
        size: Some(Size::M),
        kind: Some(Kind::Feature),
        units: None,
        usual: None,
        stages: vec![
            stage(StageName::Build, StageState::Done),
            stage(StageName::Check, StageState::Running),
        ],
        since: "10:00".into(),
        by: None,
        release_eta: String::new(),
        check_logs: vec![],
        parts: None,
        step: None,
        vip: false,
    };
    common::flight(&mut r, "refactor", |f| {
        *f = InFlight::Item(Box::new(flight))
    });
    let mut h = board(r, 400.0);
    scroll_past(&mut h, "REFACTOR QUEUE", 20.0 + 26.0 + 3.0 * 22.0 - 40.0);
    let bar = h
        .query_all_by_label_contains("Status")
        .map(|n| n.rect().bottom())
        .fold(0.0, f32::max);
    let (lane, waiting, part) = (
        on_top(&h, "Refactor", 60.0),
        on_top(&h, "waiting", 60.0),
        on_top(&h, "Queue", 120.0),
    );
    for t in [&lane, &waiting] {
        assert!(
            t.rect.top() >= bar,
            "{} at {} is under the top bar ending at {bar}",
            t.words,
            t.rect.top()
        );
        assert!(
            t.rect.bottom() <= part.rect.top(),
            "{} is above the pinned Queue",
            t.words
        );
    }
}

/// The place of each rectangle the last frame filled with `colour`
fn fills(h: &H, colour: egui::Color32) -> Vec<Rect> {
    fn walk(shape: &egui::Shape, colour: egui::Color32, out: &mut Vec<Rect>) {
        match shape {
            egui::Shape::Rect(r) if r.fill == colour => out.push(r.rect),
            egui::Shape::Vec(all) => all.iter().for_each(|s| walk(s, colour, out)),
            _ => {}
        }
    }
    let mut out = vec![];
    for clipped in &h.output().shapes {
        walk(&clipped.shape, colour, &mut out);
    }
    out
}

/// A VIP row has a 2 pt violet bar at its left edge and a faint violet tint, queued and sorted. A plain row has
/// neither, and no label or blank row stands between them (the maintainer, 2026-11-04: "1 Bar and tint").
#[test]
fn a_vip_row_has_a_bar_and_a_tint() {
    use prw_dev::theme::VIOLET;
    let mut r = world(false);
    common::queue(&mut r, "refactor", |q| {
        q.rows.iter_mut().take(2).for_each(|x| x.vip = true)
    });
    let mut h = board(r, 2200.0);
    let frame = card(&h, "REFACTOR QUEUE").frame;
    for sorted in [false, true] {
        if sorted {
            common::click_in(&mut h, "REFACTOR QUEUE", "Title");
        }
        assert!(
            words(&h, "VIP · 2").is_empty(),
            "no label row (sorted: {sorted})"
        );
        let (vip, plain) = (
            words(&h, "Title of rust-serve").remove(0),
            words(&h, "Title of rust-chat").remove(0),
        );
        let bars: Vec<Rect> = fills(&h, VIOLET)
            .into_iter()
            .filter(|r| r.width() < 3.0 && frame.contains_rect(*r))
            .collect();
        assert_eq!(bars.len(), 2, "one bar for each VIP row (sorted: {sorted})");
        let on = |rs: &[Rect], t: &Text| rs.iter().any(|r| r.y_range().contains(t.rect.center().y));
        assert!(
            on(&bars, &vip) && !on(&bars, &plain),
            "the bar is on the VIP row only (sorted: {sorted})"
        );
        assert!(
            bars.iter()
                .all(|r| (r.height() - 22.0).abs() < 1.0 && r.left() < vip.rect.left()),
            "a bar is a row high"
        );
        let tints = fills(&h, VIOLET.gamma_multiply(0.10));
        assert!(
            on(&tints, &vip) && !on(&tints, &plain),
            "the tint is on the VIP row only (sorted: {sorted})"
        );
        assert_eq!(
            vip.rect.left(),
            plain.rect.left(),
            "a VIP title stands where a plain one does"
        );
    }
    let in_queue = |w: &str| {
        words(&h, w)
            .into_iter()
            .filter(|t| frame.contains_rect(t.rect))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        in_queue("VIP").len(),
        1,
        "the head says VIP once, no pill on a row"
    );
    assert!(
        in_queue("2").iter().any(|t| t.colour == VIOLET),
        "its count is violet"
    );
    common::picture(&mut h, "vip-bar-and-tint", Some(frame));
}

/// The Refactor lane with "Running" in flight, VIP or not as its flight says (the reader sets that from the item's id: tests/flight.rs)
fn running(vip: bool) -> H {
    let mut r = world(false);
    let stage = |name, state| Stage {
        name,
        state,
        value: String::new(),
        unit: String::new(),
        detail: String::new(),
        weight: 1.0,
        fraction: None,
        step: String::new(),
        stuck: false,
        session: String::new(),
        opens: Default::default(),
    };
    let flight = Flight {
        item: "Running".into(),
        commit: "abc1234".into(),
        pushed: None,
        size: Some(Size::M),
        kind: Some(Kind::Feature),
        units: None,
        usual: None,
        stages: vec![
            stage(StageName::Build, StageState::Done),
            stage(StageName::Check, StageState::Running),
        ],
        since: "10:00".into(),
        by: None,
        release_eta: String::new(),
        check_logs: vec![],
        parts: None,
        step: None,
        vip,
    };
    common::flight(&mut r, "refactor", |f| {
        *f = InFlight::Item(Box::new(flight))
    });
    board(r, 2200.0)
}

/// A VIP item in flight has a VIP tag right of its title and a violet progress bar, as the Queue's VIP row has its
/// violet bar (the maintainer, 2026-11-05: "color the progress line of a vip item in vip style and add a vip tag").
/// A plain one has a green bar and no tag.
#[test]
fn a_vip_item_in_flight_has_a_tag_and_a_violet_bar() {
    use prw_dev::theme::{GREEN, VIOLET};
    for vip in [true, false] {
        let mut h = running(vip);
        let frame = card(&h, "REFACTOR IN FLIGHT").frame;
        let bar = |c| {
            fills(&h, c)
                .into_iter()
                .filter(|r| r.height() < 5.0 && r.height() > 3.0 && frame.contains_rect(*r))
                .count()
        };
        let tags: Vec<Text> = words(&h, "VIP")
            .into_iter()
            .filter(|t| frame.contains_rect(t.rect))
            .collect();
        let title = words(&h, "Running")
            .into_iter()
            .find(|t| frame.contains_rect(t.rect))
            .expect("the title");
        if vip {
            assert_eq!(tags.len(), 1, "one VIP tag in In flight");
            assert!(
                tags[0].rect.left() > title.rect.right()
                    && (tags[0].rect.center().y - title.rect.center().y).abs() < 3.0,
                "the tag is right of the title"
            );
            assert_eq!((bar(VIOLET), bar(GREEN)), (1, 0), "the bar is violet");
            common::picture(&mut h, "vip-in-flight", Some(frame));
        } else {
            assert!(tags.is_empty(), "no VIP tag on a plain item");
            assert_eq!((bar(VIOLET), bar(GREEN)), (0, 1), "the bar is green");
        }
    }
}

/// The Refactor lane read from real files by the real reader (the lanes case, with a VIP item being built in parts): In flight
/// shows the item by its part's title, with a VIP tag right of it and a violet bar, and the Building line under it, which
/// names the item's full title, has the tag too
#[test]
fn a_vip_item_being_built_in_parts_shows_its_tag_in_flight_and_on_the_building_line() {
    use prw_dev::theme::{GREEN, VIOLET};
    let case = common::Case::new("lanes");
    let title = "My tickets in Rust: Start and the plan as the old app did them";
    case.tools.item(
        "refactor",
        "my-tickets",
        json!({"title": title, "size": "L"}),
    );
    case.tools.file("queue/items/my-tickets.md", "Why: x.\nBuilt in 8 parts. Part 6 built 2026-11-05: the sessions.\nNext, part 7: sessions in other repos named by the plan.\n");
    case.tools.file(
        "state/vip-refactor.json",
        &json!([{"title": title}]).to_string(),
    );
    let log = std::fs::read_to_string(case.path().join("state/queue.log")).unwrap();
    case.tools.file(
        "state/queue.log",
        &format!("{log}2026-10-31 14:15 [refactor] start: {title}\n"),
    );
    let mut read = json!({});
    let at = prw_dev::reader::Moment::made_up(case.path(), &common::source("lanes"));
    at.overlay(&mut prw_dev::reader::Kept::default(), &mut read);
    let mut h = board(read, 2200.0);
    let frame = card(&h, "REFACTOR IN FLIGHT").frame;
    let tags: Vec<Text> = words(&h, "VIP")
        .into_iter()
        .filter(|t| frame.contains_rect(t.rect))
        .collect();
    let part = texts_and_dots(&h)
        .0
        .into_iter()
        .find(|t| {
            t.words.starts_with("My tickets in Rust, part 7 of 8") && frame.contains_rect(t.rect)
        })
        .expect("the part's title");
    let full = texts_and_dots(&h)
        .0
        .into_iter()
        .find(|t| t.words == title && frame.contains_rect(t.rect))
        .expect("the Building line's title");
    assert_eq!(
        tags.len(),
        2,
        "a VIP tag on the flight and one on the Building line"
    );
    let right_of = |tag: &Text, title: &Text| {
        tag.rect.left() > title.rect.right() - 1.0
            && (tag.rect.center().y - title.rect.center().y).abs() < 3.0
    };
    assert!(
        tags.iter().any(|t| right_of(t, &part)) && tags.iter().any(|t| right_of(t, &full)),
        "each tag is right of its title"
    );
    let bar = |c| {
        fills(&h, c)
            .into_iter()
            .filter(|r| r.height() < 5.0 && r.height() > 3.0 && frame.contains_rect(*r))
            .count()
    };
    assert_eq!((bar(VIOLET), bar(GREEN)), (1, 0), "the bar is violet");
    common::picture(&mut h, "vip-in-flight-real", Some(frame));
}

#[test]
fn the_head_shows_no_vip_while_no_row_is_vip() {
    let h = board(world(false), 2200.0);
    let frame = card(&h, "REFACTOR QUEUE").frame;
    assert!(words(&h, "VIP")
        .iter()
        .all(|t| !frame.contains_rect(t.rect)));
}

#[test]
fn the_building_item_is_under_in_flight() {
    let mut r = world(true);
    common::queue(&mut r, "refactor", |q| q.rows[0].building = true);
    common::flight(&mut r, "refactor", |f| *f = InFlight::Nothing);
    let h = board(r, 2200.0);
    let (flight, queue) = (
        card(&h, "REFACTOR IN FLIGHT").frame,
        card(&h, "REFACTOR QUEUE").frame,
    );
    let at = words(&h, "Title of rust-old-files").remove(0).rect.center();
    assert!(
        flight.contains(at) && !queue.contains(at),
        "the building item is under In flight"
    );
    assert!(words(&h, "Nothing builds or ships now.").is_empty());
    assert!(
        !words(&h, "18").is_empty(),
        "the head counts the rows that wait"
    );
}

#[test]
fn every_kind_shows() {
    let mut r = saved();
    let mut bug = item("rust-bug", 1, &[]);
    bug.kind = Some(Kind::Bug);
    common::queue(&mut r, "refactor", |q| {
        q.rows = vec![bug, item("rust-feat", 2, &[])]
    });
    let h = board(r, 2200.0);
    let frame = card(&h, "REFACTOR QUEUE").frame; // the other lanes' queues have kinds of their own
    let kind = |word: &str| {
        words(&h, word)
            .into_iter()
            .filter(|t| frame.contains_rect(t.rect))
            .count()
    };
    assert_eq!(kind("bug"), 1);
    assert_eq!(kind("feature"), 1);
}

#[test]
fn all_five_lanes_show_the_same_four_headings() {
    // the maintainer, 2026-10-30: "make sure all queues have all sections"
    let mut r = saved();
    for key in ["queue", "bugs", "testfix", "tools", "refactor"] {
        common::queue(&mut r, key, |q| {
            q.rows = vec![item(&format!("{key}-one"), 1, &[])]
        });
        r["done"][key] = json!({"Ok": [{"day": "10-30 12:00", "title": format!("{key} done"), "sha": "abc1234"}]});
        r["parked"][key] = json!({"rows": [{"id": "p", "day": "10-30 00:32", "title": format!("{key} parked"), "why": "waits"}]});
        r["later"][key] = json!({"rows": [{"id": "l", "day": "10-30 00:32", "title": format!("{key} later"), "valuable": "kept"}]});
    }
    let mut b = Board::new(r);
    b.folded.remove("TOOLS"); // folded at first
    let h = common::drawn_from(b, common::WIDE);
    for lane in ["FEATURES", "BUGS", "TESTS", "TOOLS", "REFACTOR"] {
        for part in ["QUEUE", "DONE", "PARKED", "LATER"] {
            common::card(&h, &format!("{lane} {part}"));
        }
    }
}

#[test]
fn the_tests_lane_has_a_runner_and_a_test_runs_part() {
    let h = common::drawn_from(Board::new(saved()), common::WIDE);
    let lane = card(&h, "TESTS").frame;
    let (flight, runs, queue) = (
        card(&h, "TESTS IN FLIGHT").frame,
        card(&h, "TESTS TEST RUNS").frame,
        card(&h, "TESTS QUEUE").frame,
    );
    assert!(
        flight.max.y <= runs.min.y + 0.5 && runs.max.y <= queue.min.y + 0.5,
        "In flight, Test runs, Queue, top down"
    );
    let at = |label: &str| {
        h.query_all_by_label(label)
            .map(|n| n.rect())
            .filter(|r| lane.contains(r.center()))
            .collect::<Vec<_>>()
    };
    let last = at("Last run");
    assert!(
        last.iter().any(|r| runs.contains(r.center())),
        "Last run is in Test runs"
    );
    assert!(
        last.iter().all(|r| !flight.contains(r.center())),
        "Last run is not in In flight"
    );
    for label in ["Pause", "Pause job", "Pause runner", "Resume", "Start"] {
        assert!(
            at(label).iter().all(|r| r.center().y >= flight.min.y),
            "{label} sits in the Tests lane's title row"
        );
    }
}

#[test]
fn runner_rows_read_the_lane_header_words() {
    for (key, name) in prw_dev::runners::RUNNERS {
        let lane = if key.is_empty() { "queue" } else { key };
        let head = prw_dev::read::lanes(&saved())
            .into_iter()
            .find(|l| l.key == lane)
            .unwrap();
        assert_eq!(name, head.name, "the Runners row of {lane}");
    }
}

/// A fact of 0 draws its number and its word in the dim grey, so it recedes (the maintainer, 2026-11-20: "zeroes should be dimmer")
#[test]
fn a_zero_count_and_its_word_draw_in_the_dim_grey() {
    let mut r = world(true);
    for key in ["queue", "bugs", "testfix", "tools", "refactor"] {
        r["parked"][key] = json!({"rows": []});
        r["later"][key] = json!({"rows": []});
    }
    let h = board(r, 2200.0);
    for word in ["parked", "later"] {
        let found = words(&h, word);
        assert!(!found.is_empty(), "a lane head says {word}");
        assert!(
            found.iter().all(|t| t.colour == prw_dev::theme::DIM),
            "a 0 {word}: its word is dim"
        );
    }
}
