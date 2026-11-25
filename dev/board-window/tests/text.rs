// Long text stays inside its card (the maintainer, 2026-10-30): a session row keeps `>_` first and End last with its
// state in view, and an opened row shows its whole title, wrapped. Read from the saved read, at 560 and 1400 pt.
mod common;
use common::saved;
use common::*;
use eframe::egui::{accesskit::Role, Rect};
use egui_kittest::kittest::{By, NodeT, Queryable};
use prw_dev::Board;
use serde_json::{json, Value};

const PATH: &str =
    "~/.pr-watch/checkouts/.dev/some-very-long-folder-name/another-long-folder-name/yet-another-folder/web-API-5127";

fn long(lane: &str) -> String {
    let mut t: Vec<String> = (0..30).map(|i| format!("{lane}{i}")).collect();
    t.push("LASTWORD".into());
    t.join(" ")
}

/// The saved read with long paths on the other Claude sessions and long titles in every lane's tables
fn world() -> Value {
    let mut r = saved();
    for x in r["sessions"]["away"].as_array_mut().unwrap() {
        x["folder"] = json!(PATH);
    }
    common::queue(&mut r, "queue", |q| q.rows[2].title = long("queue"));
    r["done"]["queue"]["Ok"][0]["title"] = json!(long("done"));
    r["parked"]["queue"]["rows"][0]["title"] = json!(long("parked"));
    r["later"] = json!({"queue": {"rows": [{"title": long("later"), "day": "10-22 23:24", "valuable": "kept", "id": "later-item"}]}});
    common::item(&mut r, "testfix", |f| f.item = long("flight"));
    r
}

fn sessions_open(read: Value, width: f32) -> H {
    let away = read["sessions"]["away"].as_array().unwrap().len();
    let mut h = drawn_from(Board::new(read), width);
    fold(&mut h, "Sessions");
    fold(&mut h, &format!("{away} other Claude sessions on this Mac"));
    h
}

fn age(min: i64) -> String {
    match min {
        m if m < 60 => format!("{m} min"),
        m if m < 24 * 60 => format!("{} h", m / 60),
        m => format!("{} d", m / (24 * 60)),
    }
}

/// The state words of every session row, as the card shows them
fn states(r: &Value) -> Vec<String> {
    let s = &r["sessions"];
    let min = |x: &Value| x["minutes"].as_i64().unwrap();
    let mut v: Vec<String> = s["runner"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| format!("busy {} min", min(x)))
        .collect();
    for k in ["other", "away"] {
        v.extend(
            s[k].as_array()
                .unwrap()
                .iter()
                .map(|x| format!("{}, {}", x["state"].as_str().unwrap(), age(min(x)))),
        );
    }
    v
}

fn rect_of(h: &H, label: &str) -> Rect {
    h.get_by_label(label).rect()
}

/// The lowest label called `label`: an open row's title shows twice, cut on its first line and whole under it
fn lowest(h: &H, label: &str) -> Rect {
    rects_of(h, label)
        .into_iter()
        .max_by(|a, b| a.min.y.total_cmp(&b.min.y))
        .expect("a label")
}

/// Every label called `label` (rows share a state's words)
fn rects_of(h: &H, label: &str) -> Vec<Rect> {
    h.query_all(By::new().label(label))
        .map(|n| n.rect())
        .collect()
}

fn buttons(h: &H, name: &str) -> Vec<Rect> {
    let frame = card(h, "SESSIONS").frame;
    h.query_all(By::new().label(name).role(Role::Button))
        .map(|n| n.rect())
        .filter(|r| r.center().y > frame.min.y && r.center().y < frame.max.y)
        .collect()
}

/// Within the card, and the card within the window (a card grows past the window when a row will not shrink)
fn inside(r: Rect, frame: Rect, width: f32) -> bool {
    r.min.x >= frame.min.x - 0.5 && r.max.x <= frame.max.x + 0.5 && frame.max.x <= width
}

#[test]
fn session_rows_keep_state_and_buttons_in_the_card() {
    for width in [560.0, 1400.0] {
        let read = world();
        let h = sessions_open(read.clone(), width);
        let frame = card(&h, "SESSIONS").frame;
        for r in buttons(&h, "Session").into_iter().chain(buttons(&h, "End")) {
            assert!(
                inside(r, frame, width),
                "a button leaves the card at {width}: {r:?} not in {frame:?}"
            );
        }
        for s in states(&read) {
            let all = rects_of(&h, &s);
            assert!(!all.is_empty(), "no {s} label");
            for r in all {
                assert!(
                    inside(r, frame, width),
                    "{s} leaves the card at {width}: {r:?} not in {frame:?}"
                );
            }
        }
    }
}

#[test]
fn session_first_end_last_at_one_edge() {
    for width in [560.0, 1400.0] {
        let h = sessions_open(world(), width);
        let (sessions, ends) = (buttons(&h, "Session"), buttons(&h, "End"));
        let mid = card(&h, "SESSIONS").frame.center().x;
        for e in &ends {
            let row: Vec<&Rect> = sessions
                .iter()
                .filter(|s| (s.center().y - e.center().y).abs() < 3.0 && s.max.x <= e.min.x)
                .collect();
            let s = row
                .iter()
                .max_by(|a, b| a.min.x.total_cmp(&b.min.x))
                .expect("a Session before End");
            // `>_` is the row's first control: no other button sits left of it in the same column
            assert!(
                !sessions
                    .iter()
                    .any(|o| (o.center().y - e.center().y).abs() < 3.0
                        && (o.center().x < mid) == (e.center().x < mid)
                        && o.min.x < s.min.x),
                "a button before Session at {width}"
            );
        }
        // no row draws an End button: End is every row's right-click menu
        assert!(ends.is_empty(), "an End button is drawn at {width}");
        // in the other Claude sessions' rows the name, then the state, follow `>_`
        let read = world();
        for x in read["sessions"]["away"].as_array().unwrap().iter().take(6) {
            // the list scrolls past six
            let name = rect_of(&h, x["name"].as_str().unwrap());
            let state_words = format!(
                "{}, {}",
                x["state"].as_str().unwrap(),
                age(x["minutes"].as_i64().unwrap())
            );
            let state = *rects_of(&h, &state_words)
                .iter()
                .find(|s| (s.center().y - name.center().y).abs() < 3.0)
                .expect("the row's state");
            let session = sessions
                .iter()
                .find(|s| (s.center().y - name.center().y).abs() < 3.0)
                .unwrap();
            assert!(
                session.max.x <= name.min.x + 0.5 && name.max.x <= state.min.x + 0.5,
                "row out of order at {width}: {session:?} {name:?} {state:?}"
            );
        }
    }
}

/// The runner 0 row's name, state and tail (where it runs, on which model, what it cost) rectangles
fn runner_line(h: &H, read: &Value) -> (Rect, Rect, Rect) {
    let x = &read["sessions"]["runner"][0];
    let state = rect_of(h, &format!("busy {} min", x["minutes"]));
    let name = rect_of(
        h,
        &prw_dev::runners::session_name(x["lane"].as_str().unwrap(), x["label"].as_str().unwrap()),
    );
    let tail = h.get_by_label_contains("M units so far").rect();
    (name, state, tail)
}

#[test]
fn a_runner_row_keeps_its_tail_on_its_line_when_it_fits() {
    // the maintainer, 2026-10-30: the runner's units share its line; they wrap only by measured room. 2026-10-31: the tail
    // says where it runs and on which model, and the pid is in the hover
    let read = world();
    let mut h = sessions_open(read.clone(), 1400.0);
    let (_, state, tail) = runner_line(&h, &read);
    assert!(
        (tail.center().y - state.center().y).abs() < 3.0,
        "the tail is not on the state's line: {tail:?} {state:?}"
    );
    assert!(h
        .query_by_label_contains("Claude · Opus 5.5 high · 0.15 M units so far")
        .is_some());
    assert!(
        h.query_by_label_contains("pid 403").is_none(),
        "the pid is not in the row"
    );
    h.get_by_label_contains(&format!(
        "busy {} min",
        read["sessions"]["runner"][0]["minutes"]
    ))
    .hover();
    h.run_steps(4);
    assert!(
        h.query_by_label_contains("pid 403").is_some(),
        "the pid shows on hover"
    );

    // at 560 a long name leaves no room for the tail: it goes under the row, inside the card
    let mut read = read;
    let label = read["sessions"]["runner"][0]["label"]
        .as_str()
        .unwrap()
        .to_string();
    read["sessions"]["runner"][0]["label"] = json!(format!("{label} {}", "w".repeat(26)));
    let h = sessions_open(read.clone(), 560.0);
    let (name, state, tail) = runner_line(&h, &read);
    println!("560: name {name:?} state {state:?} tail {tail:?}");
    let frame = card(&h, "SESSIONS").frame;
    assert!(
        tail.min.y >= state.max.y - 0.5,
        "the tail is not under the state: {tail:?} {state:?}"
    );
    assert!(
        inside(tail, frame, 560.0) && tail.max.y <= frame.max.y,
        "the tail leaves the card: {tail:?} {frame:?}"
    );
}

#[test]
fn a_long_path_is_cut_in_the_middle() {
    let mut h = sessions_open(world(), 800.0);
    let cut = h
        .query_all(By::new().label_contains("…"))
        .map(|n| n.accesskit_node().value().unwrap_or_default().to_string())
        .find(|l| l.starts_with("~/.pr-watch/") && l.ends_with("/web-API-5127"))
        .expect("a path cut in the middle");
    assert_ne!(cut, PATH);
    h.query_all(By::new().label(cut.as_str()))
        .next()
        .expect("the cut path")
        .hover();
    h.run_steps(4);
    assert!(
        h.query_by_label(PATH).is_some(),
        "the whole path shows on hover"
    );
}

#[test]
fn a_long_name_is_cut_at_560() {
    let name = "n".repeat(80);
    let mut read = world();
    read["sessions"]["away"][0]["name"] = json!(name);
    let h = sessions_open(read.clone(), 560.0);
    let frame = card(&h, "SESSIONS").frame;
    let n = rect_of(&h, &name);
    assert!(n.width() < 80.0 * 5.0, "the name is not cut: {n:?}");
    let state = &states(&read)[read["sessions"]["runner"].as_array().unwrap().len()
        + read["sessions"]["other"].as_array().unwrap().len()];
    let row = rects_of(&h, state)
        .into_iter()
        .find(|s| (s.center().y - n.center().y).abs() < 3.0)
        .expect("the row's state");
    assert!(inside(row, frame, 560.0));
    for r in buttons(&h, "Session").into_iter().chain(buttons(&h, "End")) {
        assert!(inside(r, frame, 560.0));
    }
}

#[test]
fn an_open_row_wraps_its_whole_title() {
    for width in [560.0, 1400.0] {
        for (key, later) in [
            ("FEATURES QUEUE", false),
            ("FEATURES DONE", false),
            ("FEATURES PARKED", false),
            ("FEATURES LATER", true),
        ] {
            let title = long(&key["FEATURES ".len()..].to_lowercase());
            let mut h = drawn_from(Board::new(world()), width);
            if later {
                fold(&mut h, "Later");
            }
            h.state_mut().opened = Some((key.to_string(), title.clone()));
            settle(&mut h);
            let (frame, t) = (card(&h, key).frame, lowest(&h, &title));
            assert!(
                t.height() > 20.0,
                "{key} at {width}: the title is one line: {t:?}"
            );
            assert!(
                t.max.y <= frame.max.y && inside(t, frame, width),
                "{key} at {width}: title {t:?} leaves {frame:?}"
            );
        }
        let h = drawn_from(Board::new(world()), width);
        let (frame, t) = (
            card(&h, "TESTS IN FLIGHT").frame,
            rect_of(&h, &long("flight")),
        );
        assert!(
            t.height() > 20.0,
            "In flight at {width}: the title is one line: {t:?}"
        );
        assert!(
            t.max.y <= frame.max.y && inside(t, frame, width),
            "In flight at {width}: title {t:?} leaves {frame:?}"
        );
    }
}

#[test]
fn a_closed_rows_cut_title_ends_in_an_ellipsis() {
    let title = long("queue");
    let mut h = drawn_from(Board::new(world()), 560.0);
    let t = rect_of(&h, &title);
    assert!(
        t.height() < 1.5 * 22.0 && t.width() < 600.0,
        "a closed title is not cut: {t:?}"
    );
    h.get_by_label(&title).hover();
    h.run_steps(4);
    assert!(
        h.query_all(By::new().label(title.as_str())).count() >= 2,
        "the whole title shows on hover"
    );
}

#[test]
fn a_cut_text_ending_in_a_time_is_one_line_high() {
    // a stage's detail too long for its column, ending in "since 10:14", takes one line as any cut text does
    let drawn = |detail: &str| {
        let mut r = saved();
        common::item(&mut r, "tools", |f| {
            let stage = f.stages.first_mut().expect("a stage");
            stage.state = prw_dev::reader::shipping::StageState::Running;
            stage.detail = detail.to_string();
        });
        let mut b = Board::new(r);
        b.folded.remove("TOOLS"); // folded at first
        drawn_from(b, 560.0)
    };
    let timed = drawn("cargo runs the whole suite now · since 10:14");
    let plain = drawn("cargo runs the whole suite now");
    let (a, b) = (
        card(&timed, "TOOLS IN FLIGHT").frame.height(),
        card(&plain, "TOOLS IN FLIGHT").frame.height(),
    );
    assert!(
        (a - b).abs() < 0.5,
        "the timed detail makes the card {a} high, the plain one {b}"
    );
    let (texts, _) = texts_and_dots(&timed);
    let line = texts
        .iter()
        .find(|t| t.words.contains("10:14"))
        .expect("the timed detail is painted");
    assert!(
        line.rect.height() < 1.5 * 14.0,
        "the detail is {} high",
        line.rect.height()
    );
}

/// A Later read of the given rows: (title, valuable, md)
fn later_world(rows: &[(&str, &str, &str)]) -> Value {
    let mut r = saved();
    let rows: Vec<Value> = rows
        .iter()
        .enumerate()
        .map(|(i, (t, v, md))| json!({"title": t, "day": "10-31 21:40", "valuable": v, "md": md, "id": format!("later-{i}")}))
        .collect();
    r["later"] = json!({"queue": {"rows": rows}});
    r
}

#[test]
fn an_opened_later_row_uses_the_tables_width() {
    // the maintainer, 2026-11-03, variant A: an opened row's text goes under it, from the Title column's left edge to the
    // table's right edge; its title shows once, whole in its Title cell (2026-11-14, "Yes, one item")
    let (title, valuable) = (
        "The open row keeps its place when the board reads again",
        "Every read closes the row you are reading, and a table that keeps its open row by id helps every list on the board; small once the id is kept",
    );
    let md = "Why: a read closes the row you are reading.\n\nExpected:\n\n- one\n- two\n- three\n- four\n\nRecord id: later-0\n\nSpec: https://example.com/spec";
    let mut h = drawn_from(Board::new(later_world(&[(title, valuable, md)])), 1100.0);
    fold(&mut h, "Later");
    let before = card(&h, "FEATURES LATER").frame.height();
    h.state_mut().opened = Some(("FEATURES LATER".to_string(), title.to_string()));
    settle(&mut h);
    let grew = card(&h, "FEATURES LATER").frame.height() - before;
    assert!((240.0..=320.0).contains(&grew), "the card grew by {grew}");
    let found = rects_of(&h, valuable);
    assert_eq!(
        found.len(),
        1,
        "the valuable line shows once, whole: {found:?}"
    );
    let titles = rects_of(&h, title);
    assert_eq!(titles.len(), 1, "the title shows once: {titles:?}");
    assert!(
        (found[0].min.x - titles[0].min.x).abs() <= 1.0,
        "the text starts at the Title column: {found:?} {titles:?}"
    );
    assert!(
        found[0].min.y > titles[0].max.y,
        "the valuable line is under the title"
    );
}

#[test]
fn hovering_a_later_row_does_not_move_its_line() {
    let mut h = drawn_from(
        Board::new(later_world(&[
            ("First later", "kept one", ""),
            ("Second later", "kept two", ""),
        ])),
        1100.0,
    );
    fold(&mut h, "Later");
    let before = rect_of(&h, "Second later");
    hover(&mut h, "Second later");
    let after = rect_of(&h, "Second later");
    assert!(
        (before.min - after.min).length() < 0.5 && (before.width() - after.width()).abs() < 0.5,
        "{before:?} {after:?}"
    );
    assert!(
        h.query_all(By::new().label("Queue it")).count() > 0,
        "Queue it shows"
    );
}
