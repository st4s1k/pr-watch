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
        u.gate.mode = Mode::of(mode).expect("a choice of the gate")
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
        ("calendar", &[5.0, 3.0, 2.0, 1.0]),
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
            modifiers: Default::default(),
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
        assert_eq!(found.colour, prw_dev::theme::RED);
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
    c.write("state", "gate.json", json!({"mode": "workdays"}));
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
    h.query_all(By::new().label("Follow the week's line").role(Role::Switch))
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
    h.query_all(By::new().label("Follow the week's line").role(Role::Switch))
        .next()
        .unwrap()
        .click();
    common::wait_for(&mut h, &rec, 1);
    assert_eq!(rec.calls(), [r#"gate-set {"follow_line":false}"#]);
}
