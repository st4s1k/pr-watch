use crate::common;
use common::saved;
use common::{card, choose, picture, running, settle, H, WIDE};

use crate::usagecase::{now, Case, DAY};
use eframe::egui::accesskit::Role;
use egui_kittest::kittest::{By, NodeT, Queryable};
use jiff::tz::TimeZone;
use prw_dev::cmds::usage::workday::Reserve;
use prw_dev::gatewords::GateWords;
use prw_dev::reader::gaterule::Mode;
use prw_dev::reader::usage::Usage;
use prw_dev::{Board, Recorder};
use serde_json::{json, Value};
use std::sync::Arc;

fn read_in(mode: &str) -> Value {
    let mut r = saved();
    common::usage(&mut r, |u| {
        u.gate.mode = Mode::of(mode).expect("a choice of the gate");
    });
    r
}

fn reserve(kept: f64) -> Reserve {
    Reserve {
        per_day: 10.0,
        days_left: 4.7,
        kept,
        keep_day: 8.0,
        measured: true,
        end: None,
        pool: false,
    }
}

fn boxes(h: &H) -> Vec<f64> {
    let usage = card(h, "USAGE").frame;
    let mut found: Vec<_> = h
        .query_all(By::new())
        .filter(|n| [Role::SpinButton, Role::Slider].contains(&n.accesskit_node().role()))
        .filter(|n| usage.contains(n.rect().center()))
        .map(|n| {
            (
                n.rect().min.y,
                n.accesskit_node().numeric_value().expect("a number"),
            )
        })
        .collect();
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    found.into_iter().map(|(_, v)| v).collect()
}

#[test]
fn each_choice_shows_its_controls_with_the_reads_numbers() {
    let want: [(&str, &[f64]); 3] = [
        ("whole", &[]),
        ("workdays", &[8.0]),
        ("calendar", &[5.0, 0.0, 3.0, 2.0, 1.0]),
    ];
    for (mode, numbers) in want {
        let mut h = running(read_in(mode), &Recorder::new(), WIDE);
        assert_eq!(boxes(&h), numbers, "the controls of {mode}");
        if mode == "calendar" {
            let usage = card(&h, "USAGE").frame;
            picture(&mut h, "usage-calendar", Some(usage));
        }
    }
}

#[test]
fn each_row_has_its_hover_text() {
    let rows: [(&str, &[(&str, &str)]); 1] = [(
        "workdays",
        &[(
            "Kept for each work day left",
            "Kept a work day only until this week has own use to measure.",
        )],
    )];
    for (mode, rows) in rows {
        let mut h = running(read_in(mode), &Recorder::new(), WIDE);
        for (label, hover) in rows {
            let at = h
                .query_all(By::new().label(label).role(Role::Label))
                .next()
                .expect("the label")
                .rect();
            h.hover_at(at.center());
            for _ in 0..8 {
                h.step();
                std::thread::sleep(std::time::Duration::from_millis(60));
            }
            assert!(
                said(&h).iter().any(|w| w == hover),
                "{mode} {label}: no hover text {hover:?}"
            );
            h.hover_at(eframe::egui::pos2(1.0, 1.0));
            settle(&mut h);
        }
    }
}

#[test]
fn a_pick_shows_the_new_choices_boxes_at_once() {
    let mut h = running(read_in("whole"), &Recorder::new(), WIDE);
    assert!(boxes(&h).is_empty(), "the whole week has a box");
    choose(&mut h, "builds may use", "all but my work days");
    assert_eq!(
        boxes(&h),
        [8.0],
        "the pick's box is not there before any read"
    );
    settle(&mut h);
}

fn said(h: &H) -> Vec<String> {
    h.query_all(By::new())
        .filter_map(|n| {
            let a = n.accesskit_node();
            a.value().or(a.label()).map(|w| w.replace('\u{a0}', " "))
        })
        .collect()
}

fn says(h: &H, words: &str) -> bool {
    said(h).iter().any(|w| w == words)
}

const NAMES: [(&str, &str); 3] = [
    ("whole", "the whole week"),
    ("workdays", "all but my work days"),
    ("calendar", "up to the calendar"),
];

const NOTES: [&str; 3] = [
    "they never wait",
    "8 % a work day",
    "5 % ahead at most: pause at 81.9 %",
];

fn rows(h: &H) -> Vec<(String, String)> {
    h.query_all(By::new().role(Role::Button))
        .filter(|n| {
            NAMES
                .iter()
                .any(|(_, name)| n.accesskit_node().label().as_deref() == Some(name))
        })
        .map(|n| {
            let a = n.accesskit_node();
            (
                a.label().unwrap_or_default(),
                a.description().unwrap_or_default().replace('\u{a0}', " "),
            )
        })
        .collect()
}

#[test]
fn the_menu_says_each_choices_effect_now() {
    let mut h = running(read_in("whole"), &Recorder::new(), WIDE);
    h.get_by_label("builds may use").click();
    settle(&mut h);
    let rows = rows(&h);
    for ((_, name), note) in NAMES.iter().zip(NOTES) {
        assert!(
            rows.iter().any(|(n, d)| n == name && d == note),
            "no row {name}: {note}; rows {rows:?}"
        );
    }
}

#[test]
fn a_press_on_a_rows_note_picks_it() {
    let mut h = running(read_in("whole"), &Recorder::new(), WIDE);
    h.get_by_label("builds may use").click();
    settle(&mut h);
    let row = h
        .query_all(By::new().label("all but my work days").role(Role::Button))
        .next()
        .expect("the row")
        .rect();
    let at = eframe::egui::pos2(row.right() - 4.0, row.center().y);
    h.hover_at(at);
    for pressed in [true, false] {
        h.event(eframe::egui::Event::PointerButton {
            pos: at,
            button: eframe::egui::PointerButton::Primary,
            pressed,
            modifiers: eframe::egui::Modifiers::default(),
        });
        h.step();
    }
    settle(&mut h);
    assert_eq!(
        boxes(&h),
        [8.0],
        "the press on the note did not pick the row"
    );
}

#[test]
fn the_line_under_the_dropdown_follows_each_pick() {
    let lines: [(&str, &[&str]); 3] = [
        ("whole", &["Builds never wait."]),
        ("workdays", &["Reserve: not read."]),
        ("calendar", &["Pause at 81.9 %."]),
    ];
    for (mode, want) in lines {
        let mut r = read_in(mode);
        common::usage(&mut r, |u| u.held = None);
        let h = running(r, &Recorder::new(), WIDE);
        for words in want {
            let near: Vec<_> = said(&h)
                .into_iter()
                .filter(|w| {
                    w.starts_with("Builds") || w.contains("under it") || w.contains("over it")
                })
                .collect();
            assert!(says(&h, words), "{mode}: no {words:?}; said {near:?}");
        }
        assert!(
            !says(&h, "They wait now."),
            "{mode} waits in the saved week"
        );
    }
}

#[test]
fn they_wait_now_only_past_the_line() {
    let mut r = read_in("workdays");
    common::line(&mut r, |l| l.reserve = Some(reserve(10.0)));
    let h = running(r.clone(), &Recorder::new(), WIDE);
    assert!(!says(&h, "They wait now."), "workdays waits at 80 %");
    common::line(&mut r, |l| l.week_used = Some(101.0));
    let h = running(r, &Recorder::new(), WIDE);
    assert!(
        says(&h, "They wait now."),
        "workdays does not wait at 101 %"
    );
}

#[test]
fn a_number_gate_json_holds_wrongly_is_red_at_its_control_and_a_mode_it_does_not_know_under_the_dropdown(
) {
    let mut r = read_in("calendar");
    let points = r#"state/gate.json: "points" is "x", not a number"#;
    let mode = r#"state/gate.json: "mode" is "banana", not one of the gate's choices"#;
    common::usage(&mut r, |u| {
        u.gate.bad.insert("points".into(), points.into());
        u.gate.bad.insert("mode".into(), mode.into());
    });
    let h = running(r, &Recorder::new(), WIDE);
    let usage = card(&h, "USAGE").frame;
    let words: Vec<_> = common::texts_and_dots(&h)
        .0
        .into_iter()
        .filter(|x| usage.contains(x.rect.center()))
        .collect();
    for why in [points, mode] {
        let found = words
            .iter()
            .find(|x| x.words == why)
            .unwrap_or_else(|| panic!("{why} is not drawn"));
        assert_eq!(found.colour, prw_ui::theme::SPRING_NIGHT.red);
    }
    let (row, under) = (
        words.iter().find(|x| x.words == points).unwrap(),
        words.iter().find(|x| x.words == mode).unwrap(),
    );
    assert!(
        under.rect.center().y < row.rect.center().y,
        "the mode's reason is above the rows"
    );
    assert!(
        words.iter().any(|x| x.words.starts_with("Ahead at most")),
        "the row still has its label"
    );
}

#[test]
fn the_status_line_and_the_devboard_say_the_same_reserve() {
    let c = Case::new("gatebox-reserve");
    let reset = now() + 7 * DAY / 2;
    c.write("state", "gate.json", &json!({"mode": "workdays"}));
    c.reading(60.0, reset, Value::Null);
    let (code, words) = c.gate(&[]);
    assert_eq!(code, 2);
    let figures = c.figures(now());
    let reserve: Reserve = serde_json::from_value(figures["Ok"]["reserve"].clone()).unwrap();
    assert!(words.contains(&reserve.words()), "the status line: {words}");
    let mut u = Usage::default();
    u.gate.mode = Mode::Workdays;
    u.line = Ok(serde_json::from_value(figures["Ok"].clone()).unwrap());
    let board: Vec<String> = GateWords::now_line(Mode::Workdays, &u, &TimeZone::UTC)
        .into_iter()
        .map(|(words, _)| words)
        .collect();
    assert!(
        board.iter().any(|w| w.contains(&reserve.words())),
        "the devboard: {board:?}"
    );
}

fn pick_workdays(day: bool) -> Vec<String> {
    let rec = Recorder::new();
    let mut b = Board::running(read_in("calendar"), Arc::new(rec.clone()));
    if day {
        b.picks.insert("chart".into(), "Day".into());
    }
    let mut h = common::drawn_from(b, WIDE);
    choose(&mut h, "builds may use", "all but my work days");
    common::wait_for(&mut h, &rec, 1);
    rec.calls()
}

#[test]
fn the_day_view_has_the_mode_pick_and_it_sets_the_gate() {
    let day = pick_workdays(true);
    assert_eq!(day, [r#"gate-set {"mode":"workdays"}"#]);
    assert_eq!(day, pick_workdays(false), "the same as in the week view");
}

fn follow_toggles(h: &H) -> usize {
    h.query_all(By::new().label("Follow pace to reset").role(Role::Switch))
        .count()
}

#[test]
fn the_follow_toggle_shows_in_calendar_only_and_hides_three_rows() {
    for (mode, shows) in [("whole", 0), ("workdays", 0), ("calendar", 1)] {
        let h = running(read_in(mode), &Recorder::new(), WIDE);
        assert_eq!(follow_toggles(&h), shows, "{mode}");
    }
    let mut r = read_in("calendar");
    common::usage(&mut r, |u| u.gate.follow_line = true);
    let rec = Recorder::new();
    let mut h = running(r, &rec, WIDE);
    assert_eq!(boxes(&h), [3.0], "only Lower to go on is left");
    h.query_all(By::new().label("Follow pace to reset").role(Role::Switch))
        .next()
        .unwrap()
        .click();
    common::wait_for(&mut h, &rec, 1);
    assert_eq!(rec.calls(), [r#"gate-set {"follow_line":false}"#]);
}

fn spend_read(
    spend: f64,
    until: &str,
    at: Option<i64>,
    end: Option<i64>,
    tools_items: usize,
) -> Value {
    let mut r = read_in("calendar");
    let rows: Vec<Value> = (0..tools_items)
        .map(|i| {
            json!({
                "n": i + 1,
                "id": format!("item-{i}"),
                "title": format!("Item {i}"),
                "cost": 1.0
            })
        })
        .collect();
    r["queues"]["tools"] = json!({ "rows": rows, "bad": [] });
    common::usage(&mut r, |u| {
        u.gate.points = 5.0;
        u.gate.spend = spend;
        u.gate.spend_until = until.into();
        u.gate.spend_at = at;
        u.gate.spend_end = end;
    });
    prw_dev::chart::Chart::fill(&mut r);
    r
}

#[test]
fn spend_now_panels_and_pictures() {
    let off = spend_read(0.0, "tools", None, None, 7);
    assert!(off["usage"]["chart"]["limits"]["spend"].is_null());
    let h_off = running(off, &Recorder::new(), WIDE);
    assert_eq!(
        said(&h_off).iter().filter(|w| *w == "Spend now").count(),
        1,
        "only the row label when off, no legend swatch"
    );
    assert!(!said(&h_off).iter().any(|w| w.starts_with("was ")));

    let active = spend_read(4.0, "tools", None, None, 7);
    assert!(!active["usage"]["chart"]["limits"]["spend"].is_null());
    let mut h = running(active, &Recorder::new(), WIDE);
    let words = said(&h);
    assert_eq!(
        words.iter().filter(|w| *w == "Spend now").count(),
        2,
        "legend swatch plus row label when active: {words:?}"
    );
    assert!(
        words.iter().any(|w| w.contains("7 items left")),
        "lane count: {words:?}"
    );
    let usage = card(&h, "USAGE").frame;
    picture(&mut h, "usage-spend-now-dark", Some(usage));
    h.ctx.set_visuals(eframe::egui::Visuals::light());
    settle(&mut h);
    let usage = card(&h, "USAGE").frame;
    picture(&mut h, "usage-spend-now-light", Some(usage));

    let u = prw_dev::snapshot::Snapshot::usage_of(&read_in("calendar"));
    let now_t = u
        .pace_line
        .as_ref()
        .and_then(|p| p.now.parse::<jiff::civil::DateTime>().ok())
        .and_then(|dt| dt.to_zoned(TimeZone::system()).ok())
        .map_or_else(now, |z| z.timestamp().as_millisecond());
    let timed = spend_read(4.0, "time", Some(now_t + 21 * 3600 * 1000), None, 7);
    let h_time = running(timed, &Recorder::new(), WIDE);
    assert!(
        said(&h_time).iter().any(|w| w == "in 21 h"),
        "{:?}",
        said(&h_time)
    );

    let sloping = spend_read(4.0, "tools", None, Some(now_t - 4 * 3600 * 1000), 0);
    let h_slope = running(sloping, &Recorder::new(), WIDE);
    assert!(
        said(&h_slope)
            .iter()
            .any(|w| w.starts_with("sloping back, gone at ")),
        "{:?}",
        said(&h_slope)
    );
    assert_eq!(boxes(&h_slope).len(), 4, "read-only while sloping");

    let empty = spend_read(0.0, "tools", None, None, 0);
    let rec = Recorder::new();
    let mut h_empty = running(empty, &rec, WIDE);
    h_empty.get_by_label("Spend now up").click();
    settle(&mut h_empty);
    assert!(
        says(&h_empty, "The tools lane is empty now."),
        "{:?}",
        said(&h_empty)
    );
    assert!(rec.calls().is_empty(), "no command on empty lane");

    let mut h_menu = running(
        spend_read(0.0, "tools", None, None, 7),
        &Recorder::new(),
        WIDE,
    );
    h_menu.get_by_label("spend until").click();
    settle(&mut h_menu);
    let menu: Vec<String> = h_menu
        .query_all(By::new().role(Role::Button))
        .filter_map(|n| n.accesskit_node().label())
        .filter(|l| {
            [
                "the tools lane is empty",
                "the app lane is empty",
                "the bugs lane is empty",
                "the tests lane is empty",
                "a time",
            ]
            .contains(&l.as_str())
        })
        .collect();
    assert_eq!(
        menu,
        [
            "the tools lane is empty",
            "the app lane is empty",
            "the bugs lane is empty",
            "the tests lane is empty",
            "a time"
        ]
    );
}

type Dots = Vec<(eframe::egui::Pos2, f32, eframe::egui::Color32)>;

fn status_line(h: &H, needle: &str) -> (common::Text, Dots) {
    let (texts, dots) = common::texts_and_dots(h);
    let found = texts
        .into_iter()
        .find(|t| t.words.contains(needle))
        .unwrap_or_else(|| panic!("no text with {needle:?}"));
    (found, dots)
}

fn assert_amber_line_under_controls(h: &H, needle: &str) -> String {
    use prw_ui::theme::SPRING_NIGHT as T;
    let (line, dots) = status_line(h, needle);
    assert_eq!(line.colour, T.amber, "{}", line.words);
    let label = common::texts_and_dots(h)
        .0
        .into_iter()
        .find(|t| t.words == "Spend now")
        .expect("the row label");
    assert!(
        line.rect.center().y > label.rect.center().y + 10.0,
        "{:?} is not under the controls {:?}",
        line.rect,
        label.rect
    );
    assert!(
        dots.iter().any(|(c, _, fill)| *fill == T.mark(T.amber)
            && c.x < line.rect.left()
            && line.rect.left() - c.x < 16.0
            && (c.y - line.rect.center().y).abs() < 4.0),
        "no amber dot before {:?}: {dots:?}",
        line.words
    );
    line.words
}

fn pace_now(now_t: Option<i64>) -> i64 {
    let _ = now_t;
    let u = prw_dev::snapshot::Snapshot::usage_of(&read_in("calendar"));
    u.pace_line
        .as_ref()
        .and_then(|p| p.now.parse::<jiff::civil::DateTime>().ok())
        .and_then(|dt| dt.to_zoned(TimeZone::system()).ok())
        .map_or_else(now, |z| z.timestamp().as_millisecond())
}

#[test]
fn the_lane_status_sits_under_the_spend_row_in_amber_with_a_dot() {
    let h = running(
        spend_read(4.0, "tools", None, None, 7),
        &Recorder::new(),
        WIDE,
    );
    let words = assert_amber_line_under_controls(&h, "7 items left");
    assert!(
        words == "7 items left"
            || (words.starts_with("Lane empty about ") && words.ends_with(", 7 items left")),
        "{words}"
    );
    assert!(
        !said(&h).iter().any(|w| w.contains("7 left")),
        "{:?}",
        said(&h)
    );
}

#[test]
fn the_sloping_status_takes_the_same_amber_line() {
    let at = pace_now(None) - 4 * 3600 * 1000;
    let h = running(
        spend_read(4.0, "tools", None, Some(at), 0),
        &Recorder::new(),
        WIDE,
    );
    let words = assert_amber_line_under_controls(&h, "sloping back, gone at ");
    assert!(words.starts_with("sloping back, gone at "), "{words}");
}

#[test]
fn the_refusal_stays_red_and_the_chart_end_mark_carries_no_text() {
    use prw_ui::theme::SPRING_NIGHT as T;
    let mut h = running(
        spend_read(0.0, "tools", None, None, 0),
        &Recorder::new(),
        WIDE,
    );
    h.get_by_label("Spend now up").click();
    settle(&mut h);
    let (line, _) = status_line(&h, "The tools lane is empty now.");
    assert_eq!(line.colour, T.red);

    let timed = spend_read(
        4.0,
        "time",
        Some(pace_now(None) + 21 * 3600 * 1000),
        None,
        7,
    );
    assert!(
        timed["usage"]["chart"]["limits"]["spend"]["end"]
            .as_f64()
            .is_some(),
        "the time case keeps its end line, no text"
    );
    let lane = spend_read(4.0, "tools", None, None, 7);
    let spend = &lane["usage"]["chart"]["limits"]["spend"];
    let first_x = spend["top"][0][0].as_f64().expect("the lift's first x");
    let end = spend["end"]
        .as_f64()
        .expect("the lane case shows its expected-empty mark");
    assert!(
        end > first_x && end <= 100.0,
        "lane end {end} outside ({first_x}, 100]"
    );
}

#[test]
fn pending_spend_picks_survive_live_reading_while_off() {
    let mut h = running(
        spend_read(0.0, "tools", None, None, 7),
        &Recorder::new(),
        WIDE,
    );
    choose(&mut h, "spend until", "a time");
    let shown_day = h
        .get_by_label("spend day")
        .accesskit_node()
        .value()
        .unwrap_or_default();
    let days = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
    let next_day = days
        .iter()
        .position(|d| *d == shown_day)
        .map_or("Sat", |i| days[(i + 1) % days.len()]);
    choose(&mut h, "spend day", next_day);
    assert_eq!(
        h.state().picks.get("spend until").map(String::as_str),
        Some("time")
    );
    let chosen_at = h
        .state()
        .picks
        .get("spend at")
        .cloned()
        .expect("spend at picked");

    h.state_mut()
        .reading(Ok(std::sync::Arc::new(prw_dev::snapshot::Snapshot::of(
            &spend_read(0.0, "tools", None, None, 7),
        ))));
    settle(&mut h);
    assert_eq!(
        h.state().picks.get("spend until").map(String::as_str),
        Some("time"),
        "pending spend until survives live tick while Spend now is 0"
    );
    assert_eq!(
        h.state().picks.get("spend at").map(String::as_str),
        Some(chosen_at.as_str()),
        "pending spend at survives live tick while Spend now is 0"
    );

    h.state_mut()
        .reading(Ok(std::sync::Arc::new(prw_dev::snapshot::Snapshot::of(
            &spend_read(4.0, "bugs", None, None, 7),
        ))));
    settle(&mut h);
    assert!(
        !h.state().picks.contains_key("spend until"),
        "live active spend clears draft pick so gate.json rules"
    );
    assert!(
        !h.state().picks.contains_key("spend at"),
        "live active spend clears draft spend at"
    );
}

#[test]
fn refused_empty_lane_clears_when_live_tick_reverts_active_spend() {
    let mut active = spend_read(4.0, "tools", None, None, 7);
    active["queues"]["bugs"] = json!({ "rows": [], "bad": [] });
    let mut h = running(active.clone(), &Recorder::new(), WIDE);
    choose(&mut h, "spend until", "the bugs lane is empty");
    assert!(
        says(&h, "The bugs lane is empty now."),
        "empty lane refusal shown immediately: {:?}",
        said(&h)
    );
    h.state_mut()
        .reading(Ok(std::sync::Arc::new(prw_dev::snapshot::Snapshot::of(
            &active,
        ))));
    settle(&mut h);
    assert_eq!(
        h.get_by_label("spend until")
            .accesskit_node()
            .value()
            .as_deref(),
        Some("the tools lane is empty"),
        "dropdown reverts to active lane on live tick"
    );
    assert!(
        !says(&h, "The bugs lane is empty now."),
        "stale refusal for another lane must clear when dropdown reverts: {:?}",
        said(&h)
    );
    assert!(
        said(&h).iter().any(|w| w.contains("7 items left")),
        "active lane status returns once stale refusal clears: {:?}",
        said(&h)
    );
}

fn in_usage(h: &H) -> Vec<common::Text> {
    let usage = card(h, "USAGE").frame;
    common::texts_and_dots(h)
        .0
        .into_iter()
        .filter(|x| usage.contains(x.rect.center()))
        .collect()
}

#[test]
fn the_spend_label_lines_up_with_its_field_under_the_amber_line() {
    let h = running(
        spend_read(4.0, "tools", None, None, 7),
        &Recorder::new(),
        WIDE,
    );
    assert_amber_line_under_controls(&h, "7 items left");
    let words = in_usage(&h);
    let centre = |w: &str| {
        words
            .iter()
            .rfind(|t| t.words == w)
            .unwrap_or_else(|| panic!("no text {w:?}"))
            .rect
            .center()
            .y
    };
    let drift = (centre("Spend now") - centre("until")).abs();
    assert!(drift <= 2.0, "label is {drift} px off its field");
}

#[test]
fn a_gate_label_lines_up_with_its_field_over_a_red_line_that_wraps() {
    let mut r = read_in("calendar");
    let why = format!(
        r#"state/gate.json: "points" is "x", not a number {}"#,
        "and this reason runs on so long that it wraps under the control ".repeat(6)
    );
    common::usage(&mut r, |u| {
        u.gate.bad.insert("points".into(), why.clone());
    });
    let h = running(r, &Recorder::new(), WIDE);
    let words = in_usage(&h);
    let label = words
        .iter()
        .find(|t| t.words.starts_with("Ahead at most"))
        .expect("the row label");
    let red = words
        .iter()
        .find(|t| t.words.starts_with("state/gate.json: \"points\""))
        .expect("the red line");
    assert!(
        label.rect.center().y < red.rect.top() + 12.0,
        "label {:?} is not above the red line {:?}",
        label.rect,
        red.rect
    );
}

fn card_at(width: f32, read: Value) -> egui_kittest::Harness<'static> {
    let mut board = Board::new(read);
    let mut h =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, prw_dev::fonts::Fonts::install)
            .with_size(eframe::egui::vec2(width, 1200.0))
            .build_ui(move |ui| prw_dev::usage::UsageCard::body(ui, &mut board));
    h.run_steps(4);
    h
}

#[test]
fn a_name_and_its_control_go_to_the_next_row_together() {
    for width in [360.0, 380.0, 460.0, 900.0] {
        let h = card_at(width, spend_read(4.0, "tools", None, None, 7));
        for (name, control) in [
            (
                "Follow pace to reset",
                (Role::Switch, "Follow pace to reset"),
            ),
            ("until", (Role::ComboBox, "spend until")),
        ] {
            let name = h.get_by_role_and_label(Role::Label, name).rect();
            let control = h.get_by_role_and_label(control.0, control.1).rect();
            assert!(
                (name.center().y - control.center().y).abs() < 4.0
                    && name.right() <= control.left(),
                "{width}: {name:?} beside {control:?}"
            );
        }
    }
}

#[test]
fn one_item_left_is_said_as_one() {
    let h = running(
        spend_read(4.0, "tools", None, None, 1),
        &Recorder::new(),
        WIDE,
    );
    let words = assert_amber_line_under_controls(&h, "1 item");
    assert!(words.ends_with("1 item left"), "{words}");
}
