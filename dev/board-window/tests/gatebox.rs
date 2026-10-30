// "Builds may use" on the Usage card: the picked choice's number boxes (the maintainer, 2026-10-30: "usage modes are
// not configurable I think, there are no inputs which were previously in the claude mod version"). Each choice shows
// the numbers the read holds; a pick shows the new choice's boxes at once.
mod common;
use common::{card, choose, picture, running, settle, H, READ, WIDE};

use board_window::Recorder;
use eframe::egui::accesskit::Role;
use egui_kittest::kittest::{By, NodeT, Queryable};
use serde_json::{json, Value};

fn read_in(mode: &str) -> Value {
    let mut r: Value = serde_json::from_str(READ).unwrap();
    r["usage"]["gate_mode"] = json!(mode);
    r
}

/// The numbers in the Usage card's boxes, top to bottom
fn boxes(h: &H) -> Vec<f64> {
    let usage = card(h, "USAGE").frame;
    h.query_all(By::new().role(Role::SpinButton))
        .filter(|n| usage.contains(n.rect().center()))
        .map(|n| n.accesskit_node().numeric_value().expect("a number"))
        .collect()
}

#[test]
fn each_choice_shows_its_boxes_with_the_reads_numbers() {
    let want: [(&str, &[f64]); 8] = [
        ("auto", &[5.0, 20.0, 1.0, 5.0, 17.0]),
        ("auto-daily", &[]),
        ("whole", &[]),
        ("workdays", &[8.0]),
        ("share", &[1.5]),
        ("calendar", &[5.0, 3.0, 2.0, 1.0]),
        ("budget", &[40.0]),
        ("rate", &[10.0]),
    ];
    for (mode, numbers) in want {
        let mut h = running(read_in(mode), &Recorder::new(), WIDE);
        assert_eq!(boxes(&h), numbers, "the boxes of {mode}");
        if mode == "calendar" {
            let usage = card(&h, "USAGE").frame;
            picture(&mut h, "usage-calendar", Some(usage));
        }
    }
}

#[test]
fn a_pick_shows_the_new_choices_boxes_at_once() {
    let mut h = running(read_in("whole"), &Recorder::new(), WIDE);
    assert!(boxes(&h).is_empty(), "the whole week has a box");
    choose(&mut h, "builds may use", "all but my work days");
    assert_eq!(boxes(&h), [8.0], "the pick's box is not there before any read");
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
    "keeps your 13.2 % a work day, the rest evenly",
    "they never wait",
    "8 % a work day: stop at 84 % now",
    "1.5 % kept: stop at 98.5 % now",
    "5 % ahead at most: pause at 47.2 %",
    "40 % of the week, spread evenly",
    "10 % a day, no catching up",
];

/// The menu's rows, each its name and its note
fn rows(h: &H) -> Vec<(String, String)> {
    h.query_all(By::new().role(Role::Button))
        .filter(|n| NAMES.iter().any(|(_, name)| n.accesskit_node().label().as_deref() == Some(name)))
        .map(|n| {
            let a = n.accesskit_node();
            (a.label().unwrap_or_default(), a.description().unwrap_or_default().replace('\u{a0}', " "))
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
        assert!(rows.iter().any(|(n, d)| n == name && d == note), "no row {name}: {note}; rows {rows:?}");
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
    assert_eq!(boxes(&h), [8.0], "the press on the note did not pick the row");
}

#[test]
fn the_line_under_the_dropdown_follows_each_pick() {
    let lines: [(&str, &[&str]); 8] = [
        ("auto", &["Builds' line 22.2 % now; no limit from Fri 17:00."]),
        ("auto-daily", &["You use about 13.2 % a work day, and 26 % stays yours. Builds get 31 % until Mon 07:00, evenly."]),
        ("whole", &["Builds never wait."]),
        ("workdays", &["Thu, Fri left: 16 % stays yours. Builds stop at 84 %."]),
        ("share", &["Builds stop at 98.5 % of the week."]),
        ("calendar", &["Pause at 47.2 %."]),
        ("budget", &["Builds used 19 %; their share by now is 17 %,", "2 % over it."]),
        ("rate", &["Builds used 3 % today; their line now is 10 %,", "7 % under it."]),
    ];
    for (mode, want) in lines {
        let mut r = read_in(mode);
        r["usage"]["gate_budget"] = json!(40); // the budget the gate holds while it is the choice
        r["usage"]["gate_held"] = json!(false);
        let h = running(r, &Recorder::new(), WIDE);
        for words in want {
            let near: Vec<_> = said(&h).into_iter().filter(|w| w.starts_with("Builds") || w.contains("under it") || w.contains("over it")).collect();
            assert!(says(&h, words), "{mode}: no {words:?}; said {near:?}");
        }
        assert!(!says(&h, "They wait now."), "{mode} waits in the saved week");
    }
}

#[test]
fn they_wait_now_only_past_the_line() {
    for (mode, over) in [("workdays", 99.0), ("share", 99.0)] {
        let mut r = read_in(mode);
        let h = running(r.clone(), &Recorder::new(), WIDE);
        assert!(!says(&h, "They wait now."), "{mode} waits at 42.9 %");
        r["usage"]["week_used"] = json!(over);
        let h = running(r, &Recorder::new(), WIDE);
        assert!(says(&h, "They wait now."), "{mode} does not wait at {over} %");
    }
    let mut r = read_in("auto");
    r["usage"]["gate_held"] = json!(true);
    assert!(says(&running(r, &Recorder::new(), WIDE), "They wait now."), "auto does not wait while held");
}
