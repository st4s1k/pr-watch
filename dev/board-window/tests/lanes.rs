use crate::common;
use common::saved;
use common::{card, painted, settle, texts_and_dots, Text, H};

use eframe::egui::{self, vec2, Rect};
use egui_kittest::kittest::{By, Queryable};
use egui_kittest::Harness;
use prw_dev::reader::flight::{Flight, InFlight};
use prw_dev::reader::items::{Kind, Priority, Size};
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
        after: after.iter().map(std::string::ToString::to_string).collect(),
        window_pct: Some(0.5),
        minutes: Some(10.0),
        ..QueueRow::default()
    }
}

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

fn board(read: Value, high: f32) -> H {
    let mut b = Board::new(read);
    for k in [
        "RUNNERS", "JOBS", "SOURCES", "USAGE", "RELEASED", "FEATURES", "BUGS", "TESTS",
    ] {
        b.folded.insert(k.to_string());
    }
    b.folded.remove("TOOLS");
    let mut h = Harness::builder()
        .with_size(vec2(700.0, high))
        .with_pixels_per_point(2.0)
        .with_render_cursor(false)
        .build_ui_state(|ui, b: &mut Board| b.ui(ui), b);
    settle(&mut h);
    h
}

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
        settle(h);
    }
    assert!(card(h, key).frame.min.y < 0.0, "the board did not scroll");
}

fn pictures(h: &H) -> Vec<(Rect, egui::TextureId)> {
    fn walk(shape: &egui::Shape, out: &mut Vec<(Rect, egui::TextureId)>) {
        match shape {
            egui::Shape::Mesh(m) => out.push((m.calc_bounds(), m.texture_id)),
            egui::Shape::Rect(r) if r.fill_texture_id() != egui::TextureId::default() => {
                out.push((r.rect, r.fill_texture_id()));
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
    let guide = painted(&h)
        .1
        .into_iter()
        .find(|(p, w)| {
            (*w - 1.0).abs() < f32::EPSILON
                && (p[0].x - p[1].x).abs() < f32::EPSILON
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
    let gap = card(&h, "REFACTOR").frame.min.y - lane.frame.max.y;
    assert!(gap >= 10.0 + 6.0, "{gap} pt between two lanes");
}

#[test]
fn each_lane_has_its_own_icon() {
    let mut h = board(world(true), 1500.0);
    for _ in 0..10 {
        std::thread::sleep(std::time::Duration::from_millis(20));
        settle(&mut h);
    }
    let mut seen = vec![];
    for (key, name) in [
        ("FEATURES", "App features"),
        ("BUGS", "App bugs"),
        ("TESTS", "Tests"),
        ("TOOLS", "Tools"),
        ("REFACTOR", "Refactor"),
    ] {
        let frame = card(&h, key).frame;
        let title = words(&h, name)
            .into_iter()
            .find(|t| frame.contains(t.rect.center()))
            .expect("the lane's name");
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
    scroll_past(&mut h, "REFACTOR QUEUE", 20.0 + 26.0 + 3.0 * 22.0 - 40.0);
    let lane = on_top(&h, "Refactor", 60.0);
    let top = lane.rect.center().y - 13.0;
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
    scroll_past(&mut h, "TOOLS PARKED", 16.0);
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
    let queue = card(&h, "REFACTOR QUEUE").frame;
    let title_left = words(&h, "Title of rust-serve")[0].rect.left();
    let hash_bottom = texts_and_dots(&h)
        .0
        .into_iter()
        .find(|t| t.words == "#" && queue.contains(t.rect.center()))
        .expect("# header")
        .rect
        .bottom();
    let mut cells: Vec<(f32, String)> = texts_and_dots(&h)
        .0
        .into_iter()
        .filter(|t| {
            t.rect.right() <= title_left
                && t.rect.top() > hash_bottom
                && t.rect.bottom() <= queue.max.y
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
    let grey = prw_ui::theme::SPRING_NIGHT.faint;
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
        opens: prw_dev::reader::stagelog::Opens::default(),
        agy: false,
        live: std::path::PathBuf::new(),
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
        priority: prw_dev::reader::items::Priority::Medium,
        earlier: String::new(),
        source: None,
        estimate: None,
    };
    common::flight(&mut r, "refactor", |f| {
        *f = InFlight::Item(Box::new(flight));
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

#[test]
fn urgent_and_high_rows_have_a_bar_and_a_tint() {
    use prw_ui::theme::SPRING_NIGHT;
    let violet = SPRING_NIGHT.violet;
    let mut r = world(false);
    common::queue(&mut r, "refactor", |q| {
        q.rows
            .iter_mut()
            .take(2)
            .for_each(|x| x.priority = Priority::High);
    });
    let mut h = board(r, 2200.0);
    let frame = card(&h, "REFACTOR QUEUE").frame;
    for sorted in [false, true] {
        if sorted {
            common::click_in(&mut h, "REFACTOR QUEUE", "Title");
        }
        assert!(
            words(&h, "High · 2").is_empty(),
            "no label row (sorted: {sorted})"
        );
        let (marked, plain) = (
            words(&h, "Title of rust-serve").remove(0),
            words(&h, "Title of rust-chat").remove(0),
        );
        let bars: Vec<Rect> = fills(&h, violet)
            .into_iter()
            .filter(|r| r.width() < 3.0 && frame.contains_rect(*r))
            .collect();
        assert_eq!(
            bars.len(),
            2,
            "one bar for each high row (sorted: {sorted})"
        );
        let on = |rs: &[Rect], t: &Text| rs.iter().any(|r| r.y_range().contains(t.rect.center().y));
        assert!(
            on(&bars, &marked) && !on(&bars, &plain),
            "the bar is on the high rows only (sorted: {sorted})"
        );
        assert!(
            bars.iter()
                .all(|r| (r.height() - 22.0).abs() < 1.0 && r.left() < marked.rect.left()),
            "a bar is a row high"
        );
        let tints = fills(&h, violet.gamma_multiply(0.10));
        assert!(
            on(&tints, &marked) && !on(&tints, &plain),
            "the tint is on the high rows only (sorted: {sorted})"
        );
        assert_eq!(
            marked.rect.left(),
            plain.rect.left(),
            "a high title stands where a plain one does"
        );
    }
    let in_queue = |w: &str| {
        words(&h, w)
            .into_iter()
            .filter(|t| frame.contains_rect(t.rect))
            .collect::<Vec<_>>()
    };
    assert_eq!(in_queue("high").len(), 1, "the head says high once");
    assert_eq!(in_queue("High").len(), 2, "a pill on each high row");
    assert!(
        in_queue("2").iter().any(|t| t.colour == violet),
        "its count is violet"
    );
    common::picture(&mut h, "priority-bar-and-tint", Some(frame));
}

fn on_a_size_row(h: &H, tag: &Text) -> bool {
    words(h, "Size")
        .iter()
        .any(|size| (size.rect.center().y - tag.rect.center().y).abs() < 3.0)
}

fn running(priority: Priority) -> H {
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
        opens: prw_dev::reader::stagelog::Opens::default(),
        agy: false,
        live: std::path::PathBuf::new(),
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
        priority,
        earlier: String::new(),
        source: None,
        estimate: None,
    };
    common::flight(&mut r, "refactor", |f| {
        *f = InFlight::Item(Box::new(flight));
    });
    board(r, 2200.0)
}

#[test]
fn a_high_item_in_flight_has_a_tag_and_a_violet_bar() {
    use prw_ui::theme::SPRING_NIGHT;
    for priority in [Priority::High, Priority::Medium] {
        let mut h = running(priority);
        let frame = card(&h, "REFACTOR IN FLIGHT").frame;
        let bar = |c| {
            fills(&h, c)
                .into_iter()
                .filter(|r| r.height() < 5.0 && r.height() > 3.0 && frame.contains_rect(*r))
                .count()
        };
        let tags: Vec<Text> = words(&h, "High")
            .into_iter()
            .filter(|t| frame.contains_rect(t.rect))
            .collect();
        let title = words(&h, "Running")
            .into_iter()
            .find(|t| frame.contains_rect(t.rect))
            .expect("the title");
        if priority == Priority::High {
            assert_eq!(tags.len(), 1, "one High tag in In flight");
            assert!(
                tags[0].rect.top() >= title.rect.bottom() - 1.0 && on_a_size_row(&h, &tags[0]),
                "the tag is in the Size row, not on the title line"
            );
            assert_eq!(
                (bar(SPRING_NIGHT.violet), bar(SPRING_NIGHT.green)),
                (1, 0),
                "the bar is violet"
            );
            common::picture(&mut h, "high-in-flight", Some(frame));
        } else {
            assert!(tags.is_empty(), "no tag on a medium item");
            assert_eq!(
                (bar(SPRING_NIGHT.violet), bar(SPRING_NIGHT.green)),
                (0, 1),
                "the bar is green"
            );
        }
    }
}

#[test]
fn a_high_item_being_built_in_parts_shows_its_tag_in_flight_and_on_the_building_line() {
    use prw_ui::theme::SPRING_NIGHT;
    let case = common::Case::new("lanes");
    let title = "My tickets in Rust: Start and the plan as the old app did them";
    case.tools.item(
        "refactor",
        "my-tickets",
        json!({"title": title, "size": "L"}),
    );
    case.tools.file("queue/items/my-tickets.md", "Why: x.\nBuilt in 8 parts. Part 7 built 2026-11-05: the sessions.\nNext, part 8: sessions in other repos named by the plan.\n");
    case.tools.priority("refactor", "my-tickets", "high");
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
    let tags: Vec<Text> = words(&h, "High")
        .into_iter()
        .filter(|t| frame.contains_rect(t.rect))
        .collect();
    let part = texts_and_dots(&h)
        .0
        .into_iter()
        .find(|t| {
            t.words.starts_with("My tickets in Rust, part 8 of 8") && frame.contains_rect(t.rect)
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
        "a High tag on the flight and one on the Building line"
    );
    assert!(
        tags.iter()
            .all(|t| on_a_size_row(&h, t) && t.rect.top() >= part.rect.bottom() - 1.0)
            && tags
                .iter()
                .any(|t| t.rect.top() >= full.rect.bottom() - 1.0),
        "each tag sits in a Size row, the Building line's under its title"
    );
    let bar = |c| {
        fills(&h, c)
            .into_iter()
            .filter(|r| r.height() < 5.0 && r.height() > 3.0 && frame.contains_rect(*r))
            .count()
    };
    assert_eq!(
        (bar(SPRING_NIGHT.violet), bar(SPRING_NIGHT.green)),
        (1, 0),
        "the bar is violet"
    );
    common::picture(&mut h, "high-in-flight-real", Some(frame));
}

#[test]
fn the_head_counts_no_high_while_no_row_is_high() {
    let h = board(world(false), 2200.0);
    let frame = card(&h, "REFACTOR QUEUE").frame;
    assert!(words(&h, "high")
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
        q.rows = vec![bug, item("rust-feat", 2, &[])];
    });
    let h = board(r, 2200.0);
    let frame = card(&h, "REFACTOR QUEUE").frame;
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
    let mut r = saved();
    for key in ["queue", "bugs", "testfix", "tools", "refactor"] {
        common::queue(&mut r, key, |q| {
            q.rows = vec![item(&format!("{key}-one"), 1, &[])];
        });
        r["done"][key] = json!({"Ok": [{"day": "10-30 12:00", "title": format!("{key} done"), "sha": "abc1234"}]});
        r["parked"][key] = json!({"rows": [{"id": "p", "day": "10-30 00:32", "title": format!("{key} parked"), "why": "waits"}]});
        r["later"][key] = json!({"rows": [{"id": "l", "day": "10-30 00:32", "title": format!("{key} later"), "valuable": "kept"}]});
    }
    let mut b = Board::new(r);
    b.folded.remove("TOOLS");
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
        let head = prw_dev::snapshot::Snapshot::lanes_of(&saved())
            .into_iter()
            .find(|l| l.key == lane)
            .unwrap();
        assert_eq!(name, head.name, "the Runners row of {lane}");
    }
}

#[test]
fn a_zero_count_and_its_word_draw_in_the_dim_grey() {
    let mut r = world(true);
    for key in ["queue", "bugs", "testfix", "tools", "refactor"] {
        r["parked"][key] = json!({"rows": []});
        r["later"][key] = json!({"rows": []});
    }
    let h = board(r, 2200.0);
    for word in ["parked", "blocked", "later"] {
        let found = words(&h, word);
        assert!(!found.is_empty(), "a lane head says {word}");
        assert!(
            found
                .iter()
                .all(|t| t.colour == prw_ui::theme::SPRING_NIGHT.faint),
            "a 0 {word}: its word is dim"
        );
    }
}

#[test]
fn done_table_shows_real_cost_without_tilde_and_fallback_estimate_quiet() {
    use prw_dev::reader::buildcosts::Built;
    use prw_dev::reader::done::{self, DoneRow};
    use prw_dev::reader::itemcosts::{Costs, ItemCost};
    use prw_dev::reader::queue::Prices;
    use prw_dev::reader::settings::Settings;
    use prw_dev::reader::sources::Step;

    let set = Settings::default();
    let mut items = Costs::new();
    items.insert(
        "real-one".into(),
        ItemCost {
            source: "subscription".into(),
            size: "S".into(),
            kind: "bug".into(),
            lane: "app".into(),
            real_units: Some(4.0),
            real_pct: Some(0.4),
            ..ItemCost::default()
        },
    );
    let built_rows = [
        Built {
            units: 4.0,
            size: "S".into(),
            kind: "bug".into(),
            ready: "abc1234 Real item".into(),
            model: "sonnet".into(),
            effort: "low".into(),
            source: Step::Subscription,
            ..Built::default()
        },
        Built {
            units: 12.0,
            size: "XL".into(),
            kind: "feature".into(),
            ready: "zzz9999 Another XL".into(),
            model: "opus".into(),
            effort: "high".into(),
            source: Step::Subscription,
            ..Built::default()
        },
    ];
    let mut lanes = vec![(
        "queue",
        Ok(vec![
            DoneRow {
                day: "12-03 10:00".into(),
                title: "Real item".into(),
                sha: "abc1234".into(),
                md: String::new(),
                size: "S".into(),
                priority: Priority::Medium,
                id: "real-one".into(),
                kind: "bug".into(),
                model: None,
                effort: None,
                cost: None,
                cost_is_estimate: false,
                cost_hover: None,
                unknown_why: None,
            },
            DoneRow {
                day: "12-03 09:00".into(),
                title: "Missing log item".into(),
                sha: "def5678".into(),
                md: String::new(),
                size: "XL".into(),
                priority: Priority::Medium,
                id: "no-log".into(),
                kind: "feature".into(),
                model: None,
                effort: None,
                cost: None,
                cost_is_estimate: false,
                cost_hover: None,
                unknown_why: None,
            },
        ]),
    )];
    let prices = Prices {
        built: &built_rows,
        items: &items,
        usual: &[],
        unit: Some(10.0),
        tools_ran: None,
        tools_spent: None,
        settings: Some(&set),
        log: &[],
    };
    done::price(&mut lanes, &prices, common::at("2026-12-03 12:00"));
    let done_rows = lanes[0].1.as_ref().unwrap();
    assert_eq!(done_rows[0].model.as_deref(), Some("sonnet"));
    assert_eq!(done_rows[0].effort.as_deref(), Some("low"));
    assert!(!done_rows[0].cost_is_estimate);
    assert_eq!(done_rows[0].cost_hover.as_deref(), Some("4.00 M units"));
    assert_eq!(done_rows[1].model.as_deref(), Some("opus"));
    assert_eq!(done_rows[1].effort.as_deref(), Some("high"));
    assert!(done_rows[1].cost_is_estimate);
    assert_eq!(
        done_rows[1].cost_hover.as_deref(),
        Some("estimate, the log has no real cost")
    );

    let mut read = saved();
    read["done"]["queue"] = json!({"Ok": done_rows});
    let mut h = common::drawn_from(Board::new(read), common::WIDE);
    let frame = card(&h, "FEATURES DONE").frame;
    for label in ["Used", "sonnet", "low", "0.4 %", "opus", "high", "~1.2 %"] {
        assert!(
            h.query_all_by_label(label)
                .any(|n| frame.contains(n.rect().center())),
            "missing {label} in FEATURES DONE"
        );
    }
    let est_text = words(&h, "~1.2 %")
        .into_iter()
        .find(|t| frame.contains(t.rect.center()))
        .expect("estimated Used cell");
    assert_eq!(est_text.colour, prw_ui::theme::SPRING_NIGHT.faint);
    h.hover_at(est_text.rect.center());
    settle(&mut h);
    assert!(
        h.query_all_by_label("estimate, the log has no real cost")
            .next()
            .is_some(),
        "fallback estimate shows its hover"
    );
}

#[test]
fn parked_table_shows_model_effort_est_and_title_keeps_remaining_width() {
    use prw_dev::reader::buildcosts::Built;
    use prw_dev::reader::itemcosts::Costs;
    use prw_dev::reader::items::Listed;
    use prw_dev::reader::parked::{self, ParkedRow};
    use prw_dev::reader::queue::Prices;
    use prw_dev::reader::settings::Settings;
    use prw_dev::reader::sources::Step;

    let set = Settings::default();
    let built_rows = [Built {
        units: 5.0,
        size: "M".into(),
        kind: "feature".into(),
        model: "sonnet".into(),
        effort: "medium".into(),
        source: Step::Subscription,
        ..Built::default()
    }];
    let empty = Costs::new();
    let prices = Prices {
        built: &built_rows,
        items: &empty,
        usual: &[],
        unit: Some(10.0),
        tools_ran: None,
        tools_spent: None,
        settings: Some(&set),
        log: &[],
    };
    let mut lanes = vec![(
        "queue",
        Listed {
            rows: vec![
                ParkedRow {
                    title: "Parked with size".into(),
                    day: "12-03 10:00".into(),
                    why: "waits for your answer".into(),
                    file: "parked/app/p1.json".into(),
                    md: String::new(),
                    cut: None,
                    size: Some(Size::M),
                    kind: Some(Kind::Feature),
                    model: None,
                    effort: None,
                    estimate: None,
                    unknown_why: None,
                },
                ParkedRow {
                    title: "Parked without size".into(),
                    day: "12-03 09:00".into(),
                    why: "waits for your answer".into(),
                    file: "parked/app/p2.json".into(),
                    md: String::new(),
                    cut: None,
                    size: None,
                    kind: Some(Kind::Feature),
                    model: None,
                    effort: None,
                    estimate: None,
                    unknown_why: None,
                },
            ],
            bad: vec![],
        },
    )];
    parked::price(&mut lanes, &prices, common::at("2026-12-03 12:00"));
    assert_eq!(lanes[0].1.rows[0].model.as_deref(), Some("sonnet"));
    assert_eq!(lanes[0].1.rows[0].effort.as_deref(), Some("medium"));
    assert_eq!(
        lanes[0].1.rows[1].unknown_why.as_deref(),
        Some("No size on this item.")
    );

    let mut read = saved();
    read["parked"]["queue"] = json!({"rows": lanes[0].1.rows, "bad": []});
    let h = common::drawn_from(Board::new(read), common::WIDE);
    let frame = card(&h, "FEATURES PARKED").frame;
    for label in [
        "Model", "Effort", "Est.", "sonnet", "medium", "~0.5 %", "unknown",
    ] {
        assert!(
            h.query_all_by_label(label)
                .any(|n| frame.contains(n.rect().center())),
            "missing {label} in FEATURES PARKED"
        );
    }
    let title_head = h
        .query_all(By::new().label("Title").role(egui::accesskit::Role::Button))
        .find(|n| frame.contains(n.rect().center()))
        .expect("Title header in Parked")
        .rect();
    let model_head = h
        .query_all(By::new().label("Model").role(egui::accesskit::Role::Button))
        .find(|n| frame.contains(n.rect().center()))
        .expect("Model header in Parked")
        .rect();
    assert!(
        model_head.min.x - title_head.min.x > 160.0,
        "Title keeps remaining width: {} to {}",
        title_head.min.x,
        model_head.min.x
    );
}

#[test]
fn auto_scale_on_shows_auto_count_and_draining_and_off_shows_quiet_stepper() {
    use egui_kittest::kittest::NodeT;

    let mut r = saved();
    r["settings"]["auto_scale_workers"] = json!(true);
    r["settings"]["lanes"]["bugs"]["workers"] = json!(2);
    let mut up = r["runners"]["bugs"].clone();
    up["Ok"]["running"] = json!(true);
    r["runners"]["bugs"] = up.clone();
    r["runners"]["bugs2"] = up.clone();
    r["runners"]["bugs3"] = up;
    let h = common::drawn_from(Board::new(r), common::WIDE);
    let bugs = card(&h, "BUGS").frame;
    let auto_plus = h
        .query_all_by_label("Add a worker")
        .find(|n| bugs.contains(n.rect().center()))
        .expect("Add a worker in BUGS while Auto-scale is on");
    let auto_minus = h
        .query_all_by_label("Remove a worker")
        .find(|n| bugs.contains(n.rect().center()))
        .expect("Remove a worker in BUGS while Auto-scale is on");
    assert!(!auto_plus.accesskit_node().is_disabled());
    assert!(!auto_minus.accesskit_node().is_disabled());
    assert!(
        words(&h, "Workers Auto · 2")
            .iter()
            .any(|t| bugs.contains(t.rect.center())),
        "expected Workers Auto · 2 in BUGS"
    );
    assert!(
        words(&h, "· 3 running")
            .iter()
            .any(|t| bugs.contains(t.rect.center())),
        "expected draining count in BUGS"
    );

    let mut off = saved();
    off["settings"]["auto_scale_workers"] = json!(false);
    off["settings"]["lanes"]["bugs"]["workers"] = json!(1);
    let h = common::drawn_from(Board::new(off), common::WIDE);
    let bugs = card(&h, "BUGS").frame;
    let plus = h
        .query_all_by_label("Add a worker")
        .find(|n| bugs.contains(n.rect().center()))
        .expect("Add a worker in BUGS");
    let minus = h
        .query_all_by_label("Remove a worker")
        .find(|n| bugs.contains(n.rect().center()))
        .expect("Remove a worker in BUGS");
    assert!(minus.accesskit_node().is_disabled());
    assert!(!plus.accesskit_node().is_disabled());
    assert_eq!(plus.rect().size(), minus.rect().size());
}

#[test]
fn next_release_strip_collapsed_above_estimates() {
    let mut r = saved();
    r["next_release"] = json!({
        "latest_tag": "v1.429.0",
        "next_tag": "v1.429.1",
        "changes": [
            "Fixed slow window frames in dev panes",
            "Full wait steps in Your go rows",
            "Refused writes log as info",
        ],
        "bugs": [
            {"id": "b1", "title": "Retry backoff skips stale lock", "state": "building"},
            {"id": "b2", "title": "Table column drag drops focus", "state": "queued"},
        ],
        "suite_blockers": [],
        "suite_running": null,
        "suite_passed": false,
        "cutting_minutes": null,
        "failed_log": null,
    });
    let h = common::drawn_from(Board::new(r), common::WIDE);
    let strip = card(&h, "NEXT RELEASE").frame;
    let estimates = card(&h, "ESTIMATES").frame;
    assert!(
        strip.max.y <= estimates.min.y,
        "Next release strip should sit above Estimates: {} vs {}",
        strip.max.y,
        estimates.min.y
    );
    for text in [
        "Next release",
        "v1.429.1",
        "3 changes",
        "✓ Changes",
        "● 2 bugs left",
        "○ Suite",
        "○ Publish",
    ] {
        assert!(
            words(&h, text)
                .iter()
                .any(|t| strip.contains(t.rect.center())),
            "missing {text} in NEXT RELEASE strip"
        );
    }
    assert!(
        h.query_by_label("Next release: 1 of 4 done").is_some(),
        "missing 4-segment step_bar"
    );
}

#[test]
fn next_release_strip_active_cut_state() {
    let mut r = saved();
    r["next_release"] = json!({
        "latest_tag": "v1.429.0",
        "next_tag": "v1.429.1",
        "changes": ["One fix"],
        "bugs": [],
        "suite_blockers": [],
        "suite_running": null,
        "suite_passed": true,
        "cutting_minutes": 4,
        "failed_log": null,
    });
    let h = common::drawn_from(Board::new(r), common::WIDE);
    let strip = card(&h, "NEXT RELEASE").frame;
    for text in [
        "Next release",
        "v1.429.1",
        "Cutting DMG · 4 min",
        "✓ Changes",
        "✓ Bugs",
        "✓ Suite",
        "↻ Publish 4 min",
    ] {
        assert!(
            words(&h, text)
                .iter()
                .any(|t| strip.contains(t.rect.center())),
            "missing {text} in active cut strip"
        );
    }
    assert!(
        h.query_by_label("Next release: 3 of 4 done").is_some(),
        "expected step_bar Done/Done/Done/Now"
    );
}

#[test]
fn next_release_strip_up_to_date_single_line() {
    let mut r = saved();
    r["next_release"] = json!({
        "latest_tag": "v1.429.1",
        "next_tag": "",
        "changes": [],
        "bugs": [],
        "suite_blockers": [],
        "suite_running": null,
        "suite_passed": false,
        "cutting_minutes": null,
        "failed_log": null,
    });
    let h = common::drawn_from(Board::new(r), common::WIDE);
    let strip = card(&h, "NEXT RELEASE").frame;
    assert!(
        strip.height() <= 36.0,
        "up-to-date strip should be 1 quiet line, got {} pt",
        strip.height()
    );
    for text in ["Release", "v1.429.1", "Up to date · no unreleased changes"] {
        assert!(
            words(&h, text)
                .iter()
                .any(|t| strip.contains(t.rect.center())),
            "missing {text} in up-to-date strip"
        );
    }
    assert!(
        h.query_all_by_label_contains("Next release:").count() == 0,
        "up-to-date strip should have no step_bar"
    );
}

fn opened_next_release(goes_out_by: Option<i64>) -> Harness<'static, Board> {
    let mut r = saved();
    r["next_release"] = json!({
        "latest_tag": "v1.429.0",
        "next_tag": "v1.429.1",
        "changes": [
            "Fixed slow window frames in dev panes",
            "Full wait steps in Your go rows",
            "Refused writes log as info",
        ],
        "bugs": [
            {"id": "b1", "title": "Retry backoff skips stale lock", "state": "building"},
            {"id": "b2", "title": "Table column drag drops focus", "state": "queued"},
            {"id": "b3", "title": "Parked lock choice", "state": "parked"},
        ],
        "suite_blockers": [],
        "suite_running": null,
        "suite_passed": false,
        "cutting_minutes": null,
        "failed_log": null,
    });
    if let Some(end) = goes_out_by {
        r["next_release"]["goes_out_by"] = json!(end);
    }
    let mut h = common::drawn_from(Board::new(r), common::WIDE);
    h.get(
        By::new()
            .label("Next release")
            .role(egui::accesskit::Role::Button),
    )
    .click();
    settle(&mut h);
    h
}

#[test]
fn next_release_strip_click_expands_two_column_drawer() {
    let h = opened_next_release(None);
    let strip = card(&h, "NEXT RELEASE").frame;
    let changes_head = words(&h, "Changes (3)")
        .into_iter()
        .find(|t| strip.contains(t.rect.center()))
        .expect("Changes (3) header in drawer");
    let bugs_head = words(&h, "Blocking bugs (3 frozen from v1.429.0)")
        .into_iter()
        .find(|t| strip.contains(t.rect.center()))
        .expect("Blocking bugs header in drawer");
    assert!(
        changes_head.rect.center().x < bugs_head.rect.center().x,
        "drawer should be two columns side by side"
    );
    for text in [
        "Fixed slow window frames in dev panes",
        "Full wait steps in Your go rows",
        "Refused writes log as info",
        "Retry backoff skips stale lock",
        "Table column drag drops focus",
        "Parked lock choice",
        "building",
        "queued",
        "parked",
    ] {
        assert!(
            words(&h, text)
                .iter()
                .any(|t| strip.contains(t.rect.center())),
            "missing {text} in expanded drawer"
        );
    }
}

#[test]
fn next_release_strip_says_when_the_wait_for_listed_bugs_ends() {
    let end = jiff::civil::date(2100, 12, 23)
        .at(16, 30, 0, 0)
        .to_zoned(jiff::tz::TimeZone::system())
        .unwrap()
        .timestamp()
        .as_second();
    for (goes_out_by, said) in [
        (
            Some(end),
            Some("The release goes out at 12-23 16:30 at the latest"),
        ),
        (Some(0), Some("The release goes out at the next look")),
        (None, None),
    ] {
        let h = opened_next_release(goes_out_by);
        let count = h
            .query_all_by_label_contains("The release goes out")
            .count();
        assert_eq!(count, usize::from(said.is_some()));
        let Some(said) = said else {
            continue;
        };
        let rect_of = |text: &str| h.get_by_label(text).rect();
        let line = rect_of(said);
        assert!(card(&h, "NEXT RELEASE").frame.contains_rect(line));
        assert!(rect_of("Blocking bugs (3 frozen from v1.429.0)").max.y <= line.min.y);
        assert!(line.max.y <= rect_of("Retry backoff skips stale lock").min.y);
    }
}

#[test]
fn next_release_strip_scan_stopped_shows_stopped_row() {
    let mut r = saved();
    r["next_release"] = json!({
        "latest_tag": "v1.429.0",
        "next_tag": "v1.429.1",
        "changes": ["One fix"],
        "bugs": [],
        "suite_blockers": [],
        "suite_running": null,
        "suite_passed": true,
        "cutting_minutes": null,
        "failed_log": "/t/sessions/release-v1.429.1-failed-1539.log",
        "scan_stopped": "STOP: found token",
    });
    let h = common::drawn_from(Board::new(r), common::WIDE);
    let strip = card(&h, "NEXT RELEASE").frame;
    for text in [
        "Next release",
        "v1.429.1",
        "Stopped by the file scan",
        "● Publish",
    ] {
        assert!(
            words(&h, text)
                .iter()
                .any(|t| strip.contains(t.rect.center())),
            "missing {text} in scan-stopped strip"
        );
    }
}
