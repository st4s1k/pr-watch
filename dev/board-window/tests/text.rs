// Long text stays inside its card (the maintainer, 2026-10-30): a session row keeps `>_` first and End last with its
// state in view, and an opened row shows its whole title, wrapped. Read from the saved read, at 560 and 1400 pt.
mod common;
use board_window::{saved, Board};
use common::*;
use eframe::egui::{accesskit::Role, Rect};
use egui_kittest::kittest::{By, NodeT, Queryable};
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
    r["queue"]["next"][2]["title"] = json!(long("queue"));
    r["done"]["queue"][0]["title"] = json!(long("done"));
    r["parked"]["queue"][0]["title"] = json!(long("parked"));
    r["later"] = json!({"queue": [{"title": long("later"), "day": "10-22 23:24", "valuable": "kept", "id": "later-item"}]});
    r["testfix"]["flight"]["item"] = json!(long("flight"));
    r
}

fn sessions_open(read: Value, width: f32) -> H {
    let mut h = drawn_from(Board::new(read), width);
    fold(&mut h, "Sessions");
    h.get_by_label_contains("other Claude sessions on this Mac").click();
    settle(&mut h);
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
    let mut v: Vec<String> = s["runner"].as_array().unwrap().iter().map(|x| format!("busy {} min", min(x))).collect();
    for k in ["other", "away"] {
        v.extend(s[k].as_array().unwrap().iter().map(|x| format!("{}, {}", x["state"].as_str().unwrap(), age(min(x)))));
    }
    v
}

fn rect_of(h: &H, label: &str) -> Rect {
    h.get_by_label(label).rect()
}

/// Every label called `label` (rows share a state's words)
fn rects_of(h: &H, label: &str) -> Vec<Rect> {
    h.query_all(By::new().label(label)).map(|n| n.rect()).collect()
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
            assert!(inside(r, frame, width), "a button leaves the card at {width}: {r:?} not in {frame:?}");
        }
        for s in states(&read) {
            let all = rects_of(&h, &s);
            assert!(!all.is_empty(), "no {s} label");
            for r in all {
                assert!(inside(r, frame, width), "{s} leaves the card at {width}: {r:?} not in {frame:?}");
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
            let s = row.iter().max_by(|a, b| a.min.x.total_cmp(&b.min.x)).expect("a Session before End");
            // `>_` is the row's first control: no other button sits left of it in the same column
            assert!(!sessions.iter().any(|o| (o.center().y - e.center().y).abs() < 3.0
                && (o.center().x < mid) == (e.center().x < mid)
                && o.min.x < s.min.x), "a button before Session at {width}");
        }
        // only the other Claude sessions have an End button: the runners' End is their row's right-click menu
        let edges: Vec<f32> = ends.iter().map(|e| e.max.x).collect();
        assert!(!edges.is_empty() && ends.iter().all(|e| e.center().x > mid), "End on a runner row at {width}");
        assert!(edges.iter().all(|x| (x - edges[0]).abs() <= 1.0), "End edges differ at {width}: {edges:?}");
        // in the other Claude sessions' rows the name, then the state, sit between `>_` and End
        let read = world();
        for x in read["sessions"]["away"].as_array().unwrap() {
            let name = rect_of(&h, x["name"].as_str().unwrap());
            let state_words = format!("{}, {}", x["state"].as_str().unwrap(), age(x["minutes"].as_i64().unwrap()));
            let state = *rects_of(&h, &state_words)
                .iter()
                .find(|s| (s.center().y - name.center().y).abs() < 3.0)
                .expect("the row's state");
            let session = sessions.iter().find(|s| (s.center().y - name.center().y).abs() < 3.0 && s.center().x > mid).unwrap();
            let end = ends.iter().find(|e| (e.center().y - name.center().y).abs() < 3.0 && e.center().x > mid).unwrap();
            assert!(session.max.x <= name.min.x + 0.5 && name.max.x <= state.min.x + 0.5 && state.max.x <= end.min.x + 0.5,
                "row out of order at {width}: {session:?} {name:?} {state:?} {end:?}");
        }
    }
}

/// The runner 0 row's name, state and "pid" tail rectangles
fn runner_line(h: &H, read: &Value) -> (Rect, Rect, Rect) {
    let x = &read["sessions"]["runner"][0];
    let state = rect_of(h, &format!("busy {} min", x["minutes"]));
    let name = rect_of(h, &format!("{} {}", x["lane"].as_str().unwrap(), x["label"].as_str().unwrap()));
    let pid = h.get_by_label_contains(&format!("pid {}", x["pid"].as_str().unwrap())).rect();
    (name, state, pid)
}

#[test]
fn a_runner_row_keeps_pid_on_its_line_when_it_fits() {
    // the maintainer, 2026-10-30: the runner's pid and units share its line; they wrap only by measured room
    let read = world();
    let h = sessions_open(read.clone(), 1400.0);
    let (_, state, pid) = runner_line(&h, &read);
    assert!((pid.center().y - state.center().y).abs() < 3.0, "pid is not on the state's line: {pid:?} {state:?}");

    // at 560 a long name leaves no room for the tail: it goes under the row, inside the card
    let mut read = read;
    let label = read["sessions"]["runner"][0]["label"].as_str().unwrap().to_string();
    read["sessions"]["runner"][0]["label"] = json!(format!("{label} {}", "w".repeat(26)));
    let h = sessions_open(read.clone(), 560.0);
    let (name, state, pid) = runner_line(&h, &read);
    println!("560: name {name:?} state {state:?} pid {pid:?}");
    let frame = card(&h, "SESSIONS").frame;
    assert!(pid.min.y >= state.max.y - 0.5, "pid is not under the state: {pid:?} {state:?}");
    assert!(inside(pid, frame, 560.0) && pid.max.y <= frame.max.y, "pid leaves the card: {pid:?} {frame:?}");
}

#[test]
fn a_long_path_is_cut_in_the_middle() {
    let mut h = sessions_open(world(), 1400.0);
    let cut = h
        .query_all(By::new().label_contains("…"))
        .map(|n| n.accesskit_node().value().unwrap_or_default().to_string())
        .find(|l| l.starts_with("~/.pr-watch/") && l.ends_with("/web-API-5127"))
        .expect("a path cut in the middle");
    assert_ne!(cut, PATH);
    h.query_all(By::new().label(cut.as_str())).next().expect("the cut path").hover();
    h.run_steps(4);
    assert!(h.query_by_label(PATH).is_some(), "the whole path shows on hover");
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
    let state = &states(&read)[read["sessions"]["runner"].as_array().unwrap().len() + read["sessions"]["other"].as_array().unwrap().len()];
    let row = rects_of(&h, state).into_iter().find(|s| (s.center().y - n.center().y).abs() < 3.0).expect("the row's state");
    assert!(inside(row, frame, 560.0));
    for r in buttons(&h, "Session").into_iter().chain(buttons(&h, "End")) {
        assert!(inside(r, frame, 560.0));
    }
}

#[test]
fn an_open_row_wraps_its_whole_title() {
    for width in [560.0, 1400.0] {
        for (key, later) in [("FEATURES QUEUE", false), ("FEATURES DONE", false), ("FEATURES PARKED", false), ("FEATURES LATER", true)] {
            let title = long(&key["FEATURES ".len()..].to_lowercase());
            let mut h = drawn_from(Board::new(world()), width);
            if later {
                fold(&mut h, "Later");
            }
            h.state_mut().opened = Some((key.to_string(), title.clone()));
            settle(&mut h);
            let (frame, t) = (card(&h, key).frame, rect_of(&h, &title));
            assert!(t.height() > 1.5 * 22.0, "{key} at {width}: the title is one line: {t:?}");
            assert!(t.max.y <= frame.max.y && inside(t, frame, width), "{key} at {width}: title {t:?} leaves {frame:?}");
        }
        let h = drawn_from(Board::new(world()), width);
        let (frame, t) = (card(&h, "TESTS IN FLIGHT").frame, rect_of(&h, &long("flight")));
        assert!(t.height() > 20.0, "In flight at {width}: the title is one line: {t:?}");
        assert!(t.max.y <= frame.max.y && inside(t, frame, width), "In flight at {width}: title {t:?} leaves {frame:?}");
    }
}

#[test]
fn a_closed_rows_cut_title_ends_in_an_ellipsis() {
    let title = long("queue");
    let mut h = drawn_from(Board::new(world()), 560.0);
    let t = rect_of(&h, &title);
    assert!(t.height() < 1.5 * 22.0 && t.width() < 600.0, "a closed title is not cut: {t:?}");
    h.get_by_label(&title).hover();
    h.run_steps(4);
    assert!(h.query_all(By::new().label(title.as_str())).count() >= 2, "the whole title shows on hover");
}
