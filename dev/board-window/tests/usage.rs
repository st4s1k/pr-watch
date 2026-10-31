// The Usage card from the saved read and the chart's numbers the terminal board's model made from it: the gate in auto
// (daily), named so on its dropdown; "Day" over the chart opens the Day view on the day that holds now, which steps to
// the day before and back to the week; a day on the week chart shows who used how much of it, and a click opens it.
// With BOARD_PICTURES=<folder> each test also saves its picture there, at 144 dpi.
mod common;
use common::{board, card, drawn_from, picture, settle, WIDE};

use board_window::{saved, Board};
use eframe::egui::{self, accesskit::Role, PointerButton};
use egui_kittest::kittest::{By, NodeT, Queryable};
use egui_kittest::Harness;

/// The days the chart offers, from the saved chart: (its first hour in ms, where it starts and ends in % of the week)
fn days() -> Vec<(i64, f64, f64)> {
    saved()["usage"]["chart"]["days"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| {
            (
                d["start"].as_f64().unwrap() as i64,
                d["from"].as_f64().unwrap(),
                d["to"].as_f64().unwrap(),
            )
        })
        .collect()
}

fn pick(h: &mut Harness<'static, Board>, dropdown: &str, option: &str) {
    h.get_by_label(dropdown).click();
    settle(h);
    h.get_all(By::new().label(option))
        .find(|n| n.accesskit_node().role() != Role::ComboBox)
        .expect("the option")
        .click();
    settle(h);
}

fn shows(h: &Harness<'static, Board>, words: &str) -> bool {
    h.query_all_by_label_contains(words).count() > 0
}

#[test]
fn the_gate_is_named_as_the_terminal_board_names_its_mode() {
    // the maintainer, 2026-10-29, of auto (daily): "auto daily works great"; the read's mode is auto-daily
    let h = board(WIDE);
    let face = h
        .get_by_label("builds may use")
        .accesskit_node()
        .value()
        .unwrap_or_default()
        .to_string();
    assert_eq!(
        face, "auto (daily)",
        "the gate's dropdown does not name the read's mode"
    );
    for line in ["Builds' line", "Builds stop"] {
        assert!(shows(&h, line), "the week chart's legend has no {line}");
    }
    let usage = card(&h, "USAGE").frame;
    let mut h = h;
    picture(&mut h, "usage-week", Some(usage));
}

#[test]
fn builds_go_on_time_is_said_in_the_callout_and_the_usage_card() {
    // the maintainer, 2026-10-30, "yes": the lanes and Usage say when builds go on (goeson.rs has the rest)
    let h = board(WIDE);
    assert!(shows(&h, "Room about"), "the callout has no go-on time");
    assert!(shows(&h, "Next build about"), "Usage has no next build time");
    assert!(!shows(&h, "their share reaches"), "Usage still gives the share");
}

#[test]
fn day_opens_the_day_that_holds_now_and_steps_to_the_one_before() {
    let mut h = board(WIDE);
    pick(&mut h, "chart", "Day");
    assert!(
        shows(&h, "Wed 28 Oct, 07:00 to 07:00"),
        "the Day view does not open on the day that holds now (Thu 05:58 is in Wednesday's day)"
    );
    assert!(
        shows(&h, "An hour at most"),
        "no table of that day's use by who"
    );
    assert!(
        shows(&h, "The next build waits"),
        "no room for the next build on today"
    );
    assert!(
        h.query_by_label("Thu").is_none(),
        "a step to a day after the one that holds now"
    );
    h.remove_cursor();
    settle(&mut h);
    let usage = card(&h, "USAGE").frame;
    picture(&mut h, "day-today", Some(usage));

    h.get_by_label("Tue").click();
    settle(&mut h);
    assert!(
        shows(&h, "Tue 27 Oct, 07:00 to 07:00"),
        "Tue does not step to Tuesday"
    );
    assert_eq!(h.state().day, Some(days()[1].0));
    assert!(h.query_by_label("Mon").is_some() && h.query_by_label("Wed").is_some());
    assert!(
        !shows(&h, "The next build waits"),
        "a past day shows the room for the next build"
    );
    h.remove_cursor();
    settle(&mut h);
    let usage = card(&h, "USAGE").frame;
    picture(&mut h, "day-tue", Some(usage));

    h.get_by_label("Back to the week").click();
    settle(&mut h);
    assert!(
        board_window::drawn(&h.ctx)
            .iter()
            .any(|d| d.key == "WEEK CHART"),
        "Back to the week does not show the week"
    );
    assert_eq!(h.state().day, None);
}

#[test]
fn a_day_on_the_week_chart_shows_who_used_it_and_opens_on_a_click() {
    // the maintainer, 2026-10-29: "there's no hover on day to view usage split by who used what and stuff"
    let mut h = board(WIDE);
    let chart = card(&h, "WEEK CHART").frame;
    let (start, from, to) = days()[1];
    let at = chart.lerp_inside(egui::vec2(((from + to) / 2.0 / 100.0) as f32, 0.5));
    h.hover_at(at);
    settle(&mut h);
    for words in [
        "Tue 27 Oct",
        "Your sessions",
        "allowed",
        "Click to open this day",
    ] {
        assert!(
            shows(&h, words),
            "the pointer on Tuesday does not show {words:?}"
        );
    }
    let tip = h.get_by_label("Click to open this day").rect();
    picture(&mut h, "week-day-hover", Some(chart.union(tip)));

    for pressed in [true, false] {
        h.event(egui::Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        });
        h.step();
    }
    settle(&mut h);
    assert_eq!(
        h.state().day,
        Some(start),
        "the click does not open Tuesday"
    );
    assert!(
        shows(&h, "Tue 27 Oct, 07:00 to 07:00"),
        "no Day view of Tuesday after the click"
    );
}

#[test]
fn the_week_chart_lights_a_day_only_while_the_pointer_is_inside() {
    // the maintainer, 2026-10-30: the chart's cursor followed the pointer anywhere in the window
    let mut h = board(WIDE);
    settle(&mut h);
    let chart = card(&h, "WEEK CHART").frame;
    let (_, from, to) = days()[1];
    let x = chart.lerp_inside(egui::vec2(((from + to) / 2.0 / 100.0) as f32, 0.5)).x;
    // the chart asks for a frame by itself only when its lit day changes (egui asks on a pointer move, too)
    let chart_asks = |h: &mut Harness<'static, Board>| {
        (0..8)
            .filter(|_| {
                h.step();
                h.ctx.repaint_causes().iter().any(|c| c.to_string().contains("weekchart.rs"))
            })
            .count()
    };
    h.hover_at(egui::pos2(x, chart.top() - 20.0));
    assert_eq!(chart_asks(&mut h), 0, "a pointer above the chart lights a day");
    h.hover_at(egui::pos2(x, chart.center().y));
    assert!(chart_asks(&mut h) >= 1, "a pointer inside the chart lights no day");
    settle(&mut h);
    assert!(shows(&h, "Tue 27 Oct"), "a pointer on Tuesday shows no day");
}

#[test]
fn builds_held_shows_beside_the_week_pill_only_while_the_gate_holds() {
    // the maintainer, 2026-10-30: the hold shows as its own words, not as the pill's colour
    for held in [false, true] {
        let mut r = saved();
        r["usage"]["gate_held"] = serde_json::json!(held);
        let h = drawn_from(Board::new(r), WIDE);
        assert_eq!(shows(&h, "builds held"), held, "held {held}");
    }
}

/// The maintainer, 2026-10-31: the week row read "Resets Mon 07:…" with both pills beside its value. The time is whole
/// at the narrowest window that keeps two columns, at a wider one, and at 1300 pt where the card sits beside Sessions
#[test]
fn the_week_row_keeps_its_reset_whole() {
    let reset = "Resets Mon 07:00";
    let two_columns = |h: &Harness<'static, Board>| {
        let x = |name: &str| h.get_by_label(name).rect().min.x;
        x("Runs out") > x("5-hour window") + 100.0
    };
    let mut r = saved();
    r["usage"]["gate_held"] = serde_json::json!(true);
    let mut h = drawn_from(Board::new(r), WIDE);
    let mut narrow = None;
    for window in (700..1000).step_by(4) {
        h.set_size(egui::vec2(window as f32, 900.0));
        settle(&mut h);
        if two_columns(&h) {
            narrow = Some(window as f32); // the narrowest window with two columns
            break;
        }
    }
    let narrow = narrow.expect("a window with two columns");
    assert!(card(&h, "USAGE").frame.width() >= 700.0, "the card at {narrow}");
    for window in [narrow, 940.0, 1300.0] {
        h.set_size(egui::vec2(window, 900.0));
        settle(&mut h);
        assert!(two_columns(&h), "two columns at {window}: {} {} card {}", h.get_by_label("Runs out").rect().min.x, h.get_by_label("5-hour window").rect().min.x, card(&h, "USAGE").frame.width());
        assert!(shows(&h, "builds held") && shows(&h, "ahead"), "both pills at {window}");
        let label = h.get_by_label(reset).rect();
        let font = board_window::theme::regular(board_window::theme::BODY);
        let whole = h.ctx.fonts_mut(|f| f.layout_no_wrap(reset.into(), font, egui::Color32::WHITE).size().x);
        assert!(label.width() >= whole - 0.5, "{reset} is cut at {window}: {} of {whole}", label.width());
    }
}
