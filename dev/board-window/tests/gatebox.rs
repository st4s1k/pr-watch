// "Builds may use" on the Usage card: the picked choice's number boxes (the maintainer, 2026-10-30: "usage modes are
// not configurable I think, there are no inputs which were previously in the claude mod version"). Each choice shows
// the numbers the read holds; a pick shows the new choice's boxes at once.
mod common;
use common::saved;
use common::{card, choose, picture, running, settle, H, WIDE};

use eframe::egui::accesskit::Role;
use egui_kittest::kittest::{By, NodeT, Queryable};
use prw_dev::reader::gateheld::GatePause;
use prw_dev::reader::gaterule::Mode;
use prw_dev::Recorder;
use serde_json::Value;

fn read_in(mode: &str) -> Value {
    let mut r = saved();
    common::usage(&mut r, |u| {
        u.gate.mode = Mode::of(mode).expect("a choice of the gate")
    });
    r
}

/// The numbers in the Usage card's fields and sliders, top to bottom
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
    let want: [(&str, &[f64]); 8] = [
        ("auto", &[5.0, 20.0, 1.0]),
        ("auto-daily", &[25.0]),
        ("whole", &[]),
        ("workdays", &[8.0]),
        ("share", &[1.5]),
        ("calendar", &[5.0, 3.0, 2.0, 1.0]),
        ("budget", &[40.0]),
        ("rate", &[0.0, 10.0]),
    ];
    for (mode, numbers) in want {
        let mut h = running(read_in(mode), &Recorder::new(), WIDE);
        assert_eq!(boxes(&h), numbers, "the controls of {mode}");
        if mode == "auto" {
            let on: Vec<_> = h
                .query_all(By::new().role(Role::Button))
                .filter(|n| {
                    n.accesskit_node()
                        .label()
                        .is_some_and(|l| l.starts_with("Free from "))
                })
                .filter(|n| {
                    n.accesskit_node()
                        .toggled()
                        .is_some_and(|t| t != eframe::egui::accesskit::Toggled::False)
                })
                .map(|n| n.accesskit_node().label().unwrap_or_default().to_string())
                .collect();
            assert_eq!(on, ["Free from Fri"], "the lit day");
            let hour = h.get_by_label("no limit at");
            assert_eq!(
                hour.accesskit_node().value().as_deref(),
                Some("17:00"),
                "the hour"
            );
        }
        if mode == "calendar" {
            let usage = card(&h, "USAGE").frame;
            picture(&mut h, "usage-calendar", Some(usage));
        }
    }
}

#[test]
fn each_row_has_its_hover_text() {
    let rows: [(&str, &[(&str, &str)]); 2] = [
        (
            "auto",
            &[
                ("At first, a day", "How much of the week the builds may use each day at first, before the calendar sets the pace."),
                ("Under the calendar", "How far under the calendar's line the builds are kept."),
                ("Corner", "How the curve turns where it meets the calendar: 0 is sharp, 1 is soft."),
                ("Free from", "Builds are free from this day of the week on."),
                ("No limit at", "From this hour on that day the builds have no limit."),
            ],
        ),
        (
            "workdays",
            &[("Kept for each work day left", "For each work day left, this share of the week stays yours.")],
        ),
    ];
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

/// Every label and name on the board, a no-break space as a space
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

const NAMES: [(&str, &str); 8] = [
    ("auto", "auto"),
    ("auto-daily", "auto (daily)"),
    ("whole", "the whole week"),
    ("workdays", "all but my work days"),
    ("share", "all but a fixed share"),
    ("calendar", "up to the calendar"),
    ("budget", "their own budget"),
    ("rate", "their own rate"),
];

const NOTES: [&str; 8] = [
    "5 % a day at first, then 20 % under the calendar; no limit from Fri 17:00",
    "keeps your 8 % a work day and 8 % a weekend day, the rest evenly",
    "they never wait",
    "8 % a work day: stop at 100 % now",
    "1.5 % kept: stop at 98.5 % now",
    "5 % ahead at most: pause at 81.9 %",
    "40 % of the week, spread evenly",
    "starts at 0 %, then 10 % a day",
];

/// The menu's rows, each its name and its note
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
    // the maintainer, 2026-10-30: "the menu says what each choice does now", whatever is picked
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
    let at = eframe::egui::pos2(row.right() - 4.0, row.center().y); // on the note's side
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
    let lines: [(&str, &[&str]); 8] = [
        ("auto", &["No limit until Mon 07:00."]),
        ("auto-daily", &["You use about 8.0 % a work day and 8.0 % a weekend day, and 16 % stays yours. Builds get 20 % until Mon 07:00, evenly."]),
        ("whole", &["Builds never wait."]),
        ("workdays", &["No work day left: builds may use it all."]),
        ("share", &["Builds stop at 98.5 % of the week."]),
        ("calendar", &["Pause at 81.9 %."]),
        ("budget", &["Builds used 36 %; their share by now is 31 %,", "5 % over it."]),
        ("rate", &["Builds used 36 %; their line now is 54 %,", "18 % under it."]),
    ];
    for (mode, want) in lines {
        let mut r = read_in(mode);
        common::usage(&mut r, |u| {
            (u.gate.budget, u.held) = (40.0, None); // the budget the gate holds while it is the choice
            u.pieces = vec![prw_dev::reader::usage::Piece {
                at: "2026-10-29T07:00:00".into(),
                y0: 6.6,
                per_day: 5.04,
            }]; // 4 days to the reset
        });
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
    for (mode, over) in [("workdays", 101.0), ("share", 99.0)] {
        let mut r = read_in(mode);
        let h = running(r.clone(), &Recorder::new(), WIDE);
        assert!(!says(&h, "They wait now."), "{mode} waits at 80 %");
        common::line(&mut r, |l| l.week_used = Some(over));
        let h = running(r, &Recorder::new(), WIDE);
        assert!(
            says(&h, "They wait now."),
            "{mode} does not wait at {over} %"
        );
    }
    let mut r = read_in("auto");
    common::usage(&mut r, |u| u.held = Some(GatePause::default()));
    assert!(
        says(&running(r, &Recorder::new(), WIDE), "They wait now."),
        "auto does not wait while held"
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
    // the reason for the points sits at the points' row, the mode's under the dropdown, above the rows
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
fn the_daily_sentence_says_the_room_of_the_lines_last_piece() {
    let mut r = read_in("auto-daily");
    common::usage(&mut r, |u| {
        u.pieces = vec![prw_dev::reader::usage::Piece {
            at: "2026-10-29T07:00:00".into(),
            y0: 6.6,
            per_day: 5.04,
        }]; // 4 days to the reset
    });
    let h = running(r, &Recorder::new(), WIDE);
    let near: Vec<_> = said(&h)
        .into_iter()
        .filter(|w| w.starts_with("You use"))
        .collect();
    assert!(says(&h, "You use about 8.0 % a work day and 8.0 % a weekend day, and 16 % stays yours. Builds get 20 % until Mon 07:00, evenly."), "said {near:?}");
}
