// Draws the board from the saved read, as the window does: every card and button of the terminal board
// (dev/specs/devboard.md) is there, in reading order, and no text runs past its box or widens the cards; the pointer
// on a cut line or on a chart point shows it whole; a click folds a card and sorts a table; the hovered queue row shows
// Park and VIP. Every control is egui's own, one look per kind: no text glyph stands in for one.
// With BOARD_PICTURES=<folder> each test also saves its picture there, at 144 dpi.
use board_window::{drawn, Board, Drawn};
use eframe::egui::accesskit::Role;
use eframe::egui::{self, Rect};
use egui_kittest::kittest::{By, NodeT, Queryable};
use egui_kittest::Harness;

mod common;
use common::{board, card, click_in, fold, hover, picture, running, settle, tall, wait_for, READ, WIDE};
use board_window::Recorder;
use std::time::Duration;

/// The cards in reading order, with the first folds (Settings, Notifications, Errors and Sessions folded to their
/// header, the Tools lane too): Usage before Notifications and Errors, which run full width under the top; a lane's
/// header comes before its parts, and an empty Done or Parked is not drawn (Rust's)
const CARDS: [&str; 28] = [
    "RUNNERS",
    "SETTINGS",
    "USAGE",
    "WEEK CHART",
    "NOTIFICATIONS",
    "ERRORS",
    "WAITING",
    "SESSIONS",
    "RELEASED",
    "FEATURES",
    "FEATURES IN FLIGHT",
    "FEATURES QUEUE",
    "FEATURES DONE",
    "FEATURES PARKED",
    "BUGS",
    "BUGS IN FLIGHT",
    "BUGS QUEUE",
    "BUGS DONE",
    "BUGS PARKED",
    "TESTS",
    "TESTS IN FLIGHT",
    "TESTS QUEUE",
    "TESTS DONE",
    "TESTS PARKED",
    "TOOLS",
    "RUST",
    "RUST IN FLIGHT",
    "RUST QUEUE",
];

/// The sections and the lanes: each a card as wide as the others
const SECTIONS: [&str; 12] = [
    "RUNNERS",
    "NOTIFICATIONS",
    "ERRORS",
    "USAGE",
    "WAITING",
    "SESSIONS",
    "RELEASED",
    "FEATURES",
    "BUGS",
    "TESTS",
    "TOOLS",
    "RUST",
];

/// Each button's face and how many the board has at least: Pause all and Stop all on Runners, Pause on each runner's row (5), on each open
/// lane's In flight (4, Tools folded) and on the Tests lane's header; Watch on each In flight; a page's arrows under a
/// long table
const BUTTONS: [(&str, usize); 9] = [
    ("Pause", 10),
    ("Pause all", 1),
    ("Stop all", 1),
    ("Watch", 4),
    ("Log", 2),
    ("Clean up", 1),
    ("Mark all seen", 3),
    ("Previous page", 1),
    ("Next page", 1),
];

/// Session can be pressed only where a session runs: the building Tools runner's row and the Tests lane's In flight
const SESSIONS_RUNNING: usize = 2;

/// The cards in reading order: the top's left column (Runners), then its right one (Usage, when the window is wide
/// enough for two), then the cards under both (Notifications and the rest), each top to bottom
fn reading(h: &Harness<'static, Board>) -> Vec<Drawn> {
    let mut cards = drawn(&h.ctx);
    let (under, left) = (
        card(h, "NOTIFICATIONS").frame.min.y,
        card(h, "RUNNERS").frame.max.x,
    );
    let key = |d: &Drawn| {
        (
            d.frame.min.y >= under - 0.5,
            d.frame.min.x > left,
            d.frame.min.y,
        )
    };
    cards.sort_by(|a, b| key(a).partial_cmp(&key(b)).unwrap());
    cards
}

const LANES: [&str; 5] = ["Features", "Bugs", "Tests", "Tools", "Rust"];

/// The cards folded at first (lib.rs's FOLDED), by their titles
const FOLDED: [&str; 5] = ["Settings", "Notifications", "Errors", "Sessions", "Tools"];

/// The text marks the terminal board drew for its controls and rules; the window draws egui's own instead
const GLYPHS: [&str; 19] = [
    "▾", "▸", "●", "○", "◐", "◌", "✓", "┃", "│", "─", "◆", "›", "→", "↗", "[", "]", "▲", "▼", "×",
];

/// The gate's eight choices, each with its own boxes under "Builds may use"
const MODES: [&str; 8] = ["auto", "auto-daily", "whole", "workdays", "share", "calendar", "budget", "rate"];

/// The board with every folded card open, the gate on `mode`
fn all_open(mode: &str) -> Harness<'static, Board> {
    let mut read = board_window::saved();
    read["usage"]["gate_mode"] = serde_json::json!(mode);
    let mut h = common::drawn_from(Board::new(read), WIDE);
    for title in FOLDED {
        fold(&mut h, title);
    }
    tall(&mut h);
    h
}

#[test]
fn every_card_is_drawn_in_reading_order() {
    let mut h = board(WIDE);
    let cards = reading(&h);
    let order: Vec<&str> = cards.iter().map(|d| d.key.as_str()).collect();
    assert_eq!(order, CARDS);
    for (label, least) in BUTTONS {
        assert!(
            h.query_all_by_label(label).count() >= least,
            "fewer than {least} {label} buttons"
        );
    }
    assert_eq!(
        h.query_all_by_label("Session")
            .filter(|n| !n.accesskit_node().is_disabled())
            .count(),
        SESSIONS_RUNNING,
        "Session can be pressed where no session runs"
    );
    for lane in LANES {
        assert!(
            h.query_by_label(&format!("fold {lane}")).is_some(),
            "no {lane} lane"
        );
    }
    assert!(
        h.query_by_label("Builds wait for room").is_some(),
        "no callout for the gate's hold"
    );
    assert!(h.query_by_label("Nothing stuck").is_some(), "no Stuck line");
    assert!(h.query_by_label("Queues").is_some(), "no Queues title");
    assert!(
        h.query_all_by_label_contains("Builds pause here").count() > 0,
        "no pause row in a queue"
    );
    picture(&mut h, "board", None);
    // a folded card shows none of its actions, open it does (each lane's Done has a Mark all seen of its own)
    for (title, label, folded) in [
        ("Settings", "workflows runner", 0),
        ("Notifications", "Mark all seen", 3),
        ("Errors", "Clear done", 0),
    ] {
        let shown = |h: &Harness<'static, Board>| h.query_all_by_label(label).count();
        assert_eq!(shown(&h), folded, "{label} shows on a folded card");
        fold(&mut h, title);
        assert_eq!(shown(&h), folded + 1, "no {label} once {title} opens");
    }
    assert!(
        h.query_all_by_label("Dismiss").count() > 0,
        "no Dismiss on a notification"
    );
    assert!(
        h.query_by_label("What happened").is_some(),
        "Errors is not a table"
    );
    assert!(
        h.query_all_by_label_contains("Bug queued: ").count() > 0,
        "no triage line under an error"
    );
    for title in ["Runners", "Features", "Bugs", "Tests", "Tools"] {
        fold(&mut h, title); // the rest folded: the picture stays in one texture
    }
    tall(&mut h);
    assert!(
        drawn(&h.ctx).iter().any(|d| d.key == "TOOLS IN FLIGHT"),
        "the Tools lane does not open"
    );
    h.remove_cursor();
    settle(&mut h);
    let tools = drawn(&h.ctx)
        .into_iter()
        .filter(|d| d.key.starts_with("TOOLS"))
        .fold(Rect::NOTHING, |r, d| r.union(d.frame));
    picture(&mut h, "tools-lane-open", Some(tools));
}

#[test]
fn no_text_runs_past_its_box_or_widens_the_cards() {
    for width in [WIDE, 640.0] {
        let h = board(width);
        let screen = h.ctx.content_rect();
        let (left, full) = (
            card(&h, "RUNNERS").frame.max.x,
            card(&h, "WAITING").frame.max.x,
        );
        for d in drawn(&h.ctx) {
            let over = |a: f32, b: f32| a > b + 0.5;
            assert!(
                !over(d.content.max.x, d.frame.max.x),
                "{width}: {}'s words run past its frame",
                d.key
            );
            assert!(
                !over(d.frame.max.x, screen.max.x),
                "{width}: {} runs past the window",
                d.key
            );
            // a line that runs past its card widens every card under it (Usage's gate line did at 640)
            if SECTIONS.contains(&d.key.as_str()) {
                let edge = if d.key == "RUNNERS" { left } else { full };
                assert!(
                    (d.frame.max.x - edge).abs() <= 0.5,
                    "{width}: {} is not as wide as its column",
                    d.key
                );
            }
        }
    }
}

#[test]
fn a_cut_line_shows_whole_on_hover() {
    let mut h = board(640.0);
    let whole = "Linux in Docker as its machines";
    let before = h.query_all_by_label_contains(whole).count();
    let at = h.get_by_label_contains("Every Rust item builds").rect();
    h.hover_at(at.center());
    settle(&mut h);
    assert!(
        h.query_all_by_label_contains(whole).count() > before,
        "the cut release title does not show whole"
    );
    picture(
        &mut h,
        "hover-cut-line",
        Some(at.expand2(egui::vec2(0.0, 60.0))),
    );
}

#[test]
fn a_chart_point_shows_its_values_on_hover() {
    let mut h = board(WIDE);
    let legend = h.query_all_by_label("PR Watch").count();
    let chart = card(&h, "WEEK CHART").frame;
    h.hover_at(chart.lerp_inside(egui::vec2(0.3, 0.5)));
    settle(&mut h);
    assert!(
        h.query_all_by_label("PR Watch").count() > legend,
        "the point's tooltip lacks PR Watch's share"
    );
    let tip = h.get_all_by_label("Week used").last().unwrap().rect(); // the legend's comes first
    picture(&mut h, "hover-chart-point", Some(chart.union(tip)));
}

#[test]
fn a_card_folds_on_its_title_and_opens_again() {
    let mut h = board(WIDE);
    let title = By::new().label("Usage").role(Role::Label);
    assert!(h.query_by_label_contains("5-hour window").is_some());
    h.get(title.clone()).click();
    settle(&mut h);
    assert!(
        h.query_by_label_contains("5-hour window").is_none(),
        "Usage did not fold"
    );
    let folded = card(&h, "USAGE").frame;
    picture(
        &mut h,
        "card-folded",
        Some(folded.expand2(egui::vec2(0.0, 40.0))),
    );
    h.get(title).click();
    settle(&mut h);
    assert!(
        h.query_by_label_contains("5-hour window").is_some(),
        "Usage did not open again"
    );
}

#[test]
fn a_queue_sorts_by_a_column() {
    let read: serde_json::Value = serde_json::from_str(READ).unwrap();
    let rows = read["queue"]["next"].as_array().unwrap();
    let start = |x: &serde_json::Value| {
        x["title"]
            .as_str()
            .unwrap()
            .chars()
            .take(30)
            .collect::<String>()
    };
    let mut by_size: Vec<&serde_json::Value> = rows.iter().collect();
    by_size.sort_by(|a, b| b["size"].as_str().cmp(&a["size"].as_str())); // the second click: the other way
    let comes_up = by_size[..4]
        .iter()
        .find(|x| !rows[..4].contains(x))
        .expect("a row the sort brings into view");
    let mut h = board(WIDE);
    assert!(h.query_by_label_contains(&start(comes_up)).is_none());
    for _ in 0..2 {
        h.get_all_by_label("Size").next().unwrap().click(); // the first table's: Features' queue
        settle(&mut h);
    }
    assert_eq!(
        h.state().sorts.get("FEATURES QUEUE"),
        Some(&(2, false)),
        "the second click does not sort by size the other way"
    );
    assert!(
        h.query_by_label_contains(&start(comes_up)).is_some(),
        "the sort by size does not show its rows"
    );
    let queue = card(&h, "FEATURES QUEUE").frame;
    picture(&mut h, "queue-sorted", Some(queue));
}

#[test]
fn the_hovered_queue_row_shows_park_and_vip() {
    let mut h = board(WIDE);
    assert!(h.query_by_label("Park").is_none());
    let read: serde_json::Value = serde_json::from_str(READ).unwrap();
    let first: String = read["queue"]["next"][0]["title"]
        .as_str()
        .unwrap()
        .chars()
        .take(30)
        .collect();
    let at = h.get_by_label_contains(&first).rect();
    h.hover_at(at.center());
    settle(&mut h);
    settle(&mut h);
    let button = |h: &Harness<'static, Board>, name: &str| {
        h.query_all(By::new().label(name).role(Role::Button))
            .next()
            .map(|n| n.rect())
    };
    let park = button(&h, "Park").expect("no Park on the hovered row");
    let vip = button(&h, "VIP").expect("no VIP on the hovered row");
    assert!(
        (park.center().y - vip.center().y).abs() < 1.0,
        "Park and VIP are not on one row"
    );
    assert!(
        vip.max.x <= card(&h, "FEATURES QUEUE").frame.max.x,
        "VIP runs past its card"
    );
    h.get_by_label("Park").click();
    settle(&mut h);
    assert!(
        h.state().presses.iter().any(|p| p.starts_with("Park ")),
        "Park did not record its press"
    );
    let queue = card(&h, "FEATURES QUEUE").frame;
    picture(&mut h, "row-hovered", Some(queue));
}

#[test]
fn the_pointer_on_a_row_s_words_lights_the_row() {
    // the maintainer, 2026-10-29, on the first round-3 window: "when I hover on an item in the list, on text
    // specifically, it shows the text selection cursor and doesn't trigger the hover highlight". A label that can be
    // selected took the pointer from the row under it, and its clicks: no light, and the item did not open. The light
    // itself follows the pointer anywhere on the row (tables.rs), as Park and VIP do
    let mut h = board(WIDE);
    let read: serde_json::Value = serde_json::from_str(READ).unwrap();
    let title: String = read["queue"]["next"][1]["title"]
        .as_str()
        .unwrap()
        .chars()
        .take(30)
        .collect();
    let at = h.get_by_label_contains(&title).rect();
    h.hover_at(at.center());
    settle(&mut h);
    assert_ne!(
        h.output().platform_output.cursor_icon,
        egui::CursorIcon::Text,
        "the row's words take the pointer as text to select"
    );
    h.get_by_label_contains(&title).click();
    settle(&mut h);
    assert!(
        h.state()
            .opened
            .as_ref()
            .is_some_and(|(_, t)| t.starts_with(&title)),
        "a click on the row's words does not open its item"
    );
}

#[test]
fn the_strip_between_two_rows_lights_the_row_above_it() {
    // the maintainer, 2026-10-30: "there's a space between queue lines ... that is not highlighting the row on mouse
    // hover, even though it looks like there is no gap". The strip under a row (the item spacing) is part of the row
    let mut h = board(WIDE);
    let read: serde_json::Value = serde_json::from_str(READ).unwrap();
    let title: String = read["queue"]["next"][0]["title"]
        .as_str()
        .unwrap()
        .chars()
        .take(30)
        .collect();
    let at = h.get_by_label_contains(&title).rect();
    h.hover_at(at.center());
    settle(&mut h);
    settle(&mut h);
    let park = |h: &Harness<'static, Board>| {
        h.query_all(By::new().label("Park").role(Role::Button))
            .next()
            .map(|n| n.rect())
    };
    let row = park(&h).expect("no Park on the hovered row");
    // the row's bottom edge is half a control under the button's centre; the strip starts there
    let strip = egui::pos2(row.center().x - 60.0, row.center().y + 11.0 + 1.5);
    h.hover_at(strip);
    settle(&mut h);
    settle(&mut h);
    assert!(
        park(&h).is_some_and(|p| (p.center().y - row.center().y).abs() < 1.0),
        "the strip under the row does not light it"
    );
}

#[test]
fn a_click_opens_a_row_in_place_and_a_second_folds_it() {
    // the maintainer, 2026-10-29, on round 3's live window, where a row opened a window over the rows around it: "why
    // not expand the row on click?", then quiz "Expand in place": its whole text under its title, one row open at a
    // time, no window
    let read: serde_json::Value = serde_json::from_str(READ).unwrap();
    let next = read["queue"]["next"].as_array().unwrap();
    let start = |i: usize| -> String {
        next[i]["title"]
            .as_str()
            .unwrap()
            .chars()
            .take(30)
            .collect()
    };
    let (long, below) = (start(2), start(3)); // the first page's longest title, cut on its row, and the row under it
    let mut h = board(WIDE);
    let windows = |h: &Harness<'static, Board>| h.query_all(By::new().role(Role::Window)).count();
    let at = |h: &Harness<'static, Board>, words: &str| h.get_by_label_contains(words).rect();
    let shown = |h: &Harness<'static, Board>| {
        h.query_all_by_label_contains("Its build takes about")
            .count()
    };
    let (windows0, title0, below0) = (windows(&h), at(&h, &long), at(&h, &below));
    assert_eq!(shown(&h), 0, "a row shows its details before it opens");

    h.get_by_label_contains(&long).click();
    settle(&mut h);
    assert_eq!(windows(&h), windows0, "a window opened over the board");
    let (title1, below1) = (at(&h, &long), at(&h, &below));
    assert!(
        title1.height() > 1.5 * title0.height(),
        "the open row's title is cut, not whole"
    );
    assert!(
        below1.min.y - below0.min.y > title1.height() - title0.height(),
        "the rows under the open row do not move down to make room"
    );
    assert_eq!(shown(&h), 1, "the open row does not show what the read has");
    assert!(
        h.query_all_by_label_contains("text is in the item").count() == 1,
        "the open row does not say where the item's text goes"
    );
    let queue = card(&h, "FEATURES QUEUE").frame;
    picture(&mut h, "row-open", Some(queue));

    // another row opens: the first folds, one open at a time
    h.get_by_label_contains(&below).click();
    settle(&mut h);
    assert!(
        (at(&h, &long).height() - title0.height()).abs() < 0.5,
        "the first row stays open while another opens"
    );
    assert_eq!(shown(&h), 1, "two rows are open");

    // a second click folds it
    h.get_by_label_contains(&below).click();
    settle(&mut h);
    assert_eq!(shown(&h), 0, "a second click does not fold the row");
    assert!(h.state().opened.is_none());
    assert!(
        (at(&h, &below).min.y - below0.min.y).abs() < 0.5,
        "the rows do not move back once it folds"
    );
}

#[test]
fn a_vip_row_offers_un_vip() {
    // the maintainer, 2026-10-29: "VIP item has a VIP button?"; the terminal board's VIP row says un-VIP (2026-10-27)
    let read: serde_json::Value = serde_json::from_str(READ).unwrap();
    let vip = read["tools"]["queue"]["next"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["vip"] == true)
        .expect("a VIP item in the read's Tools queue");
    let title: String = vip["title"].as_str().unwrap().chars().take(30).collect();
    let mut h = board(WIDE);
    fold(&mut h, "Tools");
    tall(&mut h);
    let at = h.get_all_by_label_contains(&title).next().unwrap().rect();
    h.hover_at(at.center());
    settle(&mut h);
    settle(&mut h);
    let buttons = |h: &Harness<'static, Board>, name: &str| {
        h.query_all(By::new().label(name).role(Role::Button))
            .count()
    };
    assert_eq!(buttons(&h, "VIP"), 0, "a VIP row offers VIP again");
    assert_eq!(buttons(&h, "un-VIP"), 1, "a VIP row does not offer un-VIP");
}

/// Every words of the board: a label's value or a widget's name
fn words(h: &Harness<'static, Board>) -> Vec<String> {
    h.query_all(By::new())
        .filter_map(|n| {
            let a = n.accesskit_node();
            a.value().or(a.label()).map(|w| w.to_string())
        })
        .collect()
}

#[test]
fn no_glyph_stands_in_for_a_control() {
    for mode in MODES {
        let h = all_open(mode);
        for w in words(&h)
            .into_iter()
            .filter(|w| !READ.contains(w.trim_end_matches('…')))
        {
            // the read's own words (an item's title) may hold any mark; the board's own words may not
            for g in GLYPHS {
                assert!(!w.contains(g), "{g} stands in for a control in {w:?} ({mode})");
            }
        }
    }
}

#[test]
fn one_look_per_kind() {
    for mode in MODES {
        let h = all_open(mode);
        let buttons: Vec<_> = h.query_all(By::new().role(Role::Button)).collect();
        assert!(buttons.len() > 20, "too few buttons");
        for n in buttons {
            let r = n.rect();
            let name = n.accesskit_node().label().unwrap_or_default().to_string();
            let inner_arrow = name.ends_with(" up") || name.ends_with(" down"); // a field's arrows are 11 tall by design
            assert!(
                inner_arrow || (r.height() - 22.0).abs() <= 0.5,
                "{name} is {} tall, not 22 ({mode})",
                r.height()
            );
            if ["Previous page", "Next page", "Dismiss"].contains(&name.as_str()) {
                assert!((r.width() - 22.0).abs() <= 0.5, "{name} is not 22 wide ({mode})");
            }
        }
    }
}

#[test]
fn settings_show_the_read_s_source() {
    let mut h = board(WIDE);
    fold(&mut h, "Settings");
    // each runner's Source dropdown, its value what its face shows
    let sources = |h: &Harness<'static, Board>| -> Vec<String> {
        h.query_all(By::new().label_contains("source ").role(Role::ComboBox))
            .map(|n| n.accesskit_node().value().unwrap_or_default().to_string())
            .collect()
    };
    assert_eq!(
        sources(&h),
        vec!["API credit"; 5],
        "API credit is not each runner's source"
    );
    h.get_by_label("source tools").click();
    settle(&mut h);
    h.query_all(By::new().label("Cloud"))
        .find(|n| n.accesskit_node().role() != Role::Label) // the dropdown's, not the cloud switch's name
        .expect("Cloud in the Source dropdown")
        .click();
    settle(&mut h);
    assert!(
        h.state().presses.iter().any(|p| p == "source tools: Cloud"),
        "the pick was not recorded: {:?}",
        h.state().presses
    );
    assert_eq!(
        sources(&h)[3],
        "Cloud",
        "the tools runner's Source does not show Cloud"
    );
    let settings = card(&h, "SETTINGS").frame;
    h.set_size(egui::vec2(WIDE, settings.max.y + 32.0)); // the whole board open is past what one texture holds
    h.remove_cursor();
    settle(&mut h);
    picture(&mut h, "settings-open", Some(settings));
}

#[test]
fn a_switch_flips_and_records() {
    let mut h = board(WIDE);
    fold(&mut h, "Settings");
    h.query_all(By::new().label("workflows runner").role(Role::Switch))
        .next()
        .expect("a workflows switch")
        .click();
    settle(&mut h);
    assert_eq!(h.state().switches.get("workflows runner"), Some(&true));
    assert!(
        h.state()
            .presses
            .iter()
            .any(|p| p == "workflows runner: on"),
        "the switch was not recorded"
    );
}

#[test]
fn the_small_controls_keep_and_record() {
    let mut h = board(WIDE);
    let first = |h: &Harness<'static, Board>, name: &str| {
        h.query_all(By::new().label(name).role(Role::Button))
            .next()
            .unwrap_or_else(|| panic!("no {name} button"))
            .click()
    };
    first(&h, "Next page");
    settle(&mut h);
    assert!(
        h.state()
            .presses
            .iter()
            .any(|p| p.starts_with("Next page ")),
        "Next page did not record its press"
    );
    fold(&mut h, "Notifications");
    first(&h, "Dismiss");
    settle(&mut h);
    assert!(
        h.state().presses.iter().any(|p| p.starts_with("Dismiss ")),
        "Dismiss did not record its press"
    );
    h.get_by_label("builds may use").click();
    settle(&mut h);
    h.get_by_label("the whole week").click();
    settle(&mut h);
    assert_eq!(
        h.state().picks.get("builds may use").map(String::as_str),
        Some("the whole week"),
        "the dropdown did not keep its pick"
    );
    fold(&mut h, "Usage");
    assert!(
        h.query_by_label_contains("5-hour window").is_none(),
        "the fold mark did not fold Usage"
    );
}

#[test]
fn each_runner_s_pause_and_session_are_icons_at_its_row_s_start() {
    // the maintainer, 2026-10-29: "if we remove text from pause/session buttons, and move those buttons to the start
    // of the row, with some disabled depending on the case"
    let mut h = board(WIDE);
    let name = h.get_by_label("Bug runner").rect();
    let in_rows = |h: &Harness<'static, Board>, label: &str| -> Vec<(Rect, bool)> {
        h.query_all(By::new().label(label).role(Role::Button))
            .filter(|n| {
                (n.rect().center().y - name.center().y).abs() < 200.0
                    && n.rect().max.x <= name.min.x
            })
            .map(|n| (n.rect(), !n.accesskit_node().is_disabled()))
            .collect()
    };
    let (pauses, sessions) = (in_rows(&h, "Pause"), in_rows(&h, "Session"));
    assert_eq!(pauses.len(), 5, "no Pause before each runner's name");
    assert_eq!(
        sessions.len(),
        5,
        "no Session before each runner's name, greyed when nothing builds"
    );
    for (r, _) in pauses.iter().chain(&sessions) {
        assert!(
            (r.width() - 22.0).abs() <= 0.5 && (r.height() - 22.0).abs() <= 0.5,
            "a runner's icon is {r:?}"
        );
    }
    assert_eq!(
        sessions.iter().filter(|s| s.1).count(),
        1,
        "Session can be pressed on a runner that builds nothing"
    );
    let greyed = sessions.iter().find(|s| !s.1).expect("a greyed Session").0;
    h.hover_at(greyed.center());
    settle(&mut h);
    settle(&mut h);
    assert!(
        h.query_all_by_label_contains("Nothing builds").count() > 0,
        "a greyed Session does not say why on hover"
    );
    let runners = card(&h, "RUNNERS").frame;
    picture(&mut h, "runner-icons", Some(runners));
}

#[test]
fn every_state_the_read_can_be_in_draws_without_a_panic() {
    use serde_json::json;
    let read: serde_json::Value = serde_json::from_str(READ).unwrap();
    let mut states = vec![("an empty read", json!({})), ("no read yet", json!(null))];
    let with = |f: &dyn Fn(&mut serde_json::Value)| {
        let mut r = read.clone();
        f(&mut r);
        r
    };
    states.push(("everything paused by you", with(&|r| {
        r["pause"] = json!({"by": "you", "since": "09:00", "waiting_for": []});
        r["lane_pauses"] = json!({"queue": "09:00", "bugs": "09:00", "testfix": "09:00", "tools": "09:00", "rust": "09:00", "tests": "09:00"});
    })));
    states.push(("stopped", with(&|r| r["stop"] = json!({"how": "after", "since": "09:00", "waits": "", "ended": ""}))));
    states.push(("no runner runs", with(&|r| {
        for k in ["bugs", "testfix", "tools", "rust"] {
            r[k]["runner"]["running"] = json!(false);
        }
        r["runner"]["running"] = json!(false);
    })));
    states.push(("the tests job off", with(&|r| r["tests_job"]["state"] = json!("off"))));
    states.push(("later items in every lane", with(&|r| {
        let one = json!([{"title": "A later item", "day": "10-22 23:24", "valuable": "kept", "id": "later-item"}]);
        r["later"] = json!({"queue": one, "bugs": one, "testfix": one, "tools": one, "rust": one});
    })));
    states.push(("no session, no cleanup, no chart", with(&|r| {
        r["sessions"] = json!({});
        r["usage"]["chart"] = json!(null);
    })));
    for (name, read) in states {
        let mut h = common::running(read, &board_window::Recorder::new(), WIDE);
        for title in ["Settings", "Notifications", "Errors", "Sessions", "Tools"] {
            if h.query_by_label(&format!("fold {title}")).is_some() {
                fold(&mut h, title);
            }
        }
        settle(&mut h);
        assert!(h.ctx.content_rect().width() > 0.0, "{name}");
    }
}

#[test]
fn an_open_rows_markdown_draws_formatted() {
    // the maintainer, 2026-10-29, "yes to all five and the split": an item's text shows as formatted Markdown
    let mut read = board_window::saved();
    read["queue"]["next"][0]["md"] =
        "## Heading\n\n- one\n- two\n\nWhy: first\nExpected: second\n\n```\nlet code = 1;\n```\n".into();
    let title: String = read["queue"]["next"][0]["title"]
        .as_str()
        .unwrap()
        .chars()
        .take(30)
        .collect();
    let rec = board_window::Recorder::new();
    let mut h = common::drawn_with_boxes(Board::running(read, std::sync::Arc::new(rec)), WIDE);
    h.get_by_label_contains(&title).click();
    settle(&mut h);
    let heading = h.get_by_label("Heading").rect();
    let one = h.get_by_label("one").rect();
    let two = h.get_by_label("two").rect();
    assert!(
        h.query_all_by_value("let code = 1;").count() > 0, // a code block is a read-only text box
        "the code block does not show"
    );
    for raw in ["## ", "- one", "```"] {
        assert_eq!(
            h.query_all_by_label_contains(raw).count(),
            0,
            "the Markdown shows raw: {raw}"
        );
    }
    assert!(
        heading.width() / 7.0 > one.width() / 3.0, // a letter of the heading is wider than one of the list
        "the heading is not bigger than a list line: {heading:?} {one:?}"
    );
    let (why, expected) = (
        h.get_by_label_contains("Why: first").rect(),
        h.get_by_label_contains("Expected: second").rect(),
    );
    assert!(expected.min.y > why.min.y + 4.0, "single line breaks run together");
    assert!(
        two.min.y > one.min.y && two.min.x == one.min.x,
        "the list items are not one under the other"
    );
    assert_eq!(
        h.query_all_by_label_contains("text is in the item").count(),
        0,
        "the row says where its text is, though it shows it"
    );
}

/// The width a text takes on one line, in the time column's font
fn whole_width(h: &Harness<'static, Board>, words: &str) -> f32 {
    h.ctx.fonts_mut(|f| {
        f.layout_no_wrap(words.into(), egui::FontId::proportional(13.0), egui::Color32::WHITE)
            .size()
            .x
    })
}

#[test]
fn a_column_is_as_wide_as_its_widest_cell() {
    let mut read: serde_json::Value = serde_json::from_str(READ).unwrap();
    read["releases"][0]["when"] = "00:14".into();
    let mut h = common::running(read.clone(), &board_window::Recorder::new(), WIDE);
    read["releases"][0]["when"] = "yesterday 23:52".into(); // a later read, with a wider cell
    h.state_mut().read = std::sync::Arc::new(read);
    settle(&mut h);
    let when = h.get_by_label("yesterday 23:52").rect().min.x;
    let row = h.get_by_label("yesterday 23:52").rect().center().y;
    let what = h // the nearest words to its right on the same row: the title
        .query_all(By::new().label_contains(""))
        .map(|n| n.rect())
        .filter(|r| (r.center().y - row).abs() < 4.0 && r.min.x > when + 5.0)
        .map(|r| r.min.x)
        .fold(f32::MAX, f32::min);
    assert!(
        what - when >= whole_width(&h, "yesterday 23:52"),
        "the When column is cut at {}",
        what - when
    );
}

#[test]
fn an_opened_done_row_shows_its_items_text_or_says_none_is_kept() {
    // the maintainer, 2026-10-29, quiz "Done rows show their text"
    let mut read: serde_json::Value = serde_json::from_str(READ).unwrap();
    read["done"]["queue"] = serde_json::json!([
        {"day": "10-29 12:00", "title": "Bump the zip crate", "sonar": "clean", "sha": "abc1234", "md": "Why: the old zip is slow."},
        {"day": "10-29 11:00", "title": "Gone item", "sonar": "clean", "sha": "def5678"},
    ]);
    let mut h = common::running(read, &board_window::Recorder::new(), WIDE);
    tall(&mut h);
    h.get_by_label_contains("Bump the zip crate").click();
    settle(&mut h);
    assert_eq!(h.query_all_by_label_contains("Why: the old zip is slow.").count(), 1);
    assert_eq!(h.query_all_by_label_contains("text is in the item").count(), 0);
    h.get_by_label_contains("Gone item").click();
    settle(&mut h);
    assert_eq!(h.query_all_by_label_contains("No text kept for this item.").count(), 1);
}

#[test]
fn a_pause_here_stands_right_before_its_item_and_names_its_place() {
    let mut read: serde_json::Value = serde_json::from_str(READ).unwrap();
    let next = &read["queue"]["next"];
    let (before, after) = (common::first(&next[1]), common::first(&next[2]));
    let place = next[2]["n"].as_i64().unwrap();
    read["pause_at"] = serde_json::json!({"queue": next[2]["title"]});
    let h = common::drawn_from(Board::new(read), WIDE);
    let words = format!("Paused here by you: the runner stops before {place}");
    let at = h.get_by_label_contains(&words).rect();
    assert!(h.get_by_label_contains(&before).rect().max.y <= at.min.y + 1.0, "after the row before it");
    assert!(at.max.y <= h.get_by_label_contains(&after).rect().min.y + 1.0, "before its item");
}

#[test]
fn pause_here_and_clear_show_at_once_and_a_failed_one_comes_back() {
    let mut read: serde_json::Value = serde_json::from_str(READ).unwrap();
    read["errors"][0]["done"] = serde_json::json!(true);
    let errors = read["errors"].as_array().unwrap().len();
    let row = common::first(&read["queue"]["next"][2]);
    let id = common::title(&read["errors"][0]["message"]).chars().take(30).collect::<String>();
    let rec = Recorder::new();
    rec.takes(Duration::from_secs(2));
    let mut h = running(read.clone(), &rec, WIDE);
    hover(&mut h, &row);
    click_in(&mut h, "FEATURES QUEUE", "Pause here");
    assert!(h.state().read["pause_at"]["queue"].is_string(), "the mark shows before the answer");
    fold(&mut h, "Errors");
    tall(&mut h);
    hover(&mut h, &id);
    click_in(&mut h, "ERRORS", "Clear");
    assert_eq!(h.state().read["errors"].as_array().unwrap().len(), errors - 1);

    let rec = Recorder::new();
    rec.answers(Err("it broke"));
    let mut h = running(read, &rec, WIDE);
    fold(&mut h, "Notifications");
    hover(&mut h, &row);
    click_in(&mut h, "FEATURES QUEUE", "Pause here");
    wait_for(&mut h, &rec, 1);
    assert!(!h.state().read["pause_at"]["queue"].is_string(), "the row is back");
    assert!(h.state().failed.iter().any(|f| f.starts_with("Pause here") && f.ends_with("failed: it broke")), "{:?}", h.state().failed);
}
