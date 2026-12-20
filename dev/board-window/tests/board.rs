use eframe::egui::accesskit::Role;
use eframe::egui::{self, Rect};
use egui_kittest::kittest::{By, NodeT, Queryable};
use egui_kittest::Harness;
use prw_dev::reader::errors::Status;
use prw_dev::reader::gaterule::Mode;
use prw_dev::reader::items::Priority;
use prw_dev::reader::testsjob::JobState;
use prw_dev::{drawn, Board, Drawn};

use crate::common;
use common::{
    board, card, click, click_in, fold, hover, painted, picture, running, settle, tall, wait_for,
    WIDE,
};
use common::{next, saved};
use prw_dev::Recorder;
use std::time::Duration;

const CARDS: [&str; 40] = [
    "USAGE",
    "WEEK CHART",
    "RUNNERS",
    "SETTINGS",
    "JOBS",
    "JOBSET",
    "SOURCES",
    "NOTIFICATIONS",
    "ERRORS",
    "SESSIONS",
    "RELEASED",
    "QUEUES",
    "NEXT RELEASE",
    "ESTIMATES",
    "FEATURES",
    "FEATURES IN FLIGHT",
    "FEATURES DONE",
    "FEATURES QUEUE",
    "FEATURES PARKED",
    "FEATURES LATER",
    "BUGS",
    "BUGS IN FLIGHT",
    "BUGS DONE",
    "BUGS QUEUE",
    "BUGS PARKED",
    "BUGS LATER",
    "TESTS",
    "TESTS IN FLIGHT",
    "TESTS TEST RUNS",
    "TESTS DONE",
    "TESTS QUEUE",
    "TESTS PARKED",
    "TESTS LATER",
    "TOOLS",
    "REFACTOR",
    "REFACTOR IN FLIGHT",
    "REFACTOR DONE",
    "REFACTOR QUEUE",
    "REFACTOR PARKED",
    "REFACTOR LATER",
];

const SECTIONS: [&str; 11] = [
    "RUNNERS",
    "NOTIFICATIONS",
    "ERRORS",
    "USAGE",
    "SESSIONS",
    "RELEASED",
    "FEATURES",
    "BUGS",
    "TESTS",
    "TOOLS",
    "REFACTOR",
];

const BUTTONS: [(&str, usize); 10] = [
    ("Pause", 5),
    ("Pause runner", 4),
    ("Pause job", 1),
    ("Pause all", 1),
    ("Stop all", 1),
    ("Log", 2),
    ("Clean up", 1),
    ("Mark all seen", 3),
    ("Previous page", 1),
    ("Next page", 1),
];

const SESSIONS_RUNNING: usize = 2;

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

const LANES: [&str; 5] = ["App features", "App bugs", "Tests", "Tools", "Refactor"];

const FOLDED: [&str; 6] = [
    "Settings",
    "Jobs settings",
    "Notifications",
    "Errors",
    "Sessions",
    "Tools",
];

const GLYPHS: [&str; 19] = [
    "▾", "▸", "●", "○", "◐", "◌", "✓", "┃", "│", "─", "◆", "›", "→", "↗", "[", "]", "▲", "▼", "×",
];

const MODES: [&str; 3] = ["whole", "workdays", "calendar"];

fn all_open(mode: &str) -> Harness<'static, Board> {
    let mut read = saved();
    common::usage(&mut read, |u| {
        u.gate.mode = Mode::of(mode).expect("a choice of the gate");
    });
    let mut h = common::drawn_from(Board::new(read), WIDE);
    for title in FOLDED {
        fold(&mut h, title);
    }
    tall(&mut h);
    h
}

fn away_title() -> String {
    let n = saved()["sessions"]["away"].as_array().unwrap().len();
    format!(
        "{n} other session{} on this Mac",
        if n == 1 { "" } else { "s" }
    )
}

#[test]
fn every_folds_line_sits_under_its_chevrons_centre() {
    let mut h = board(WIDE);
    let away = away_title();
    fold(&mut h, "Sessions");
    fold(&mut h, &away);
    tall(&mut h);
    let (_, lines) = painted(&h);
    for title in ["Lanes", "Tests", away.as_str()] {
        let gx = h.get_by_label(&format!("fold {title}")).rect().center().x;
        assert!(
            lines.iter().any(|(p, w)| (*w - 1.0).abs() < f32::EPSILON
                && (p[0].x - p[1].x).abs() < f32::EPSILON
                && (p[0].x - gx).abs() < 0.5
                && p[0].y < p[1].y),
            "no guide line under {title}'s chevron centre at {gx}"
        );
    }
}

#[test]
fn a_fold_of_only_folds_gets_half_a_column() {
    let mut h = board(WIDE);
    let away = away_title();
    fold(&mut h, "Sessions");
    fold(&mut h, &away);
    tall(&mut h);
    let c = h.get_by_label("fold Lanes").rect();
    assert!((card(&h, "FEATURES").frame.min.x - (c.min.x + c.width() / 2.0 + 4.0)).abs() < 0.5);
    let c = h.get_by_label("fold Tests").rect();
    assert!((card(&h, "TESTS QUEUE").frame.min.x - (c.min.x + c.width() + 4.0)).abs() < 0.5);
    let c = h.get_by_label(&format!("fold {away}")).rect();
    assert!((card(&h, "OTHER SESSIONS").content.min.x - (c.min.x + c.width() + 4.0)).abs() < 0.5);
}

#[test]
fn no_line_inside_a_tree_touches_its_guide_line() {
    let h = board(WIDE);
    let (_, lines) = painted(&h);
    for title in ["Lanes", "Tests"] {
        let gx = h.get_by_label(&format!("fold {title}")).rect().center().x;
        let guide = lines
            .iter()
            .find(|(p, w)| {
                (*w - 1.0).abs() < f32::EPSILON
                    && (p[0].x - p[1].x).abs() < f32::EPSILON
                    && (p[0].x - gx).abs() < 0.5
                    && p[0].y < p[1].y
            })
            .unwrap_or_else(|| panic!("no guide line under {title}"))
            .0;
        let inside: Vec<_> = lines
            .iter()
            .filter(|(p, _)| {
                (p[0].y - p[1].y).abs() < f32::EPSILON && p[0].y > guide[0].y && p[0].y < guide[1].y
            })
            .collect();
        assert!(!inside.is_empty(), "no line inside {title}");
        for (p, _) in inside {
            let left = p[0].x.min(p[1].x);
            assert!(
                left > gx + 0.5,
                "a line at y {} starts at {left}, on {title}'s guide line at {gx}",
                p[0].y
            );
        }
    }
    let tests = card(&h, "TESTS").frame;
    let chevron = h.get_by_label("fold Tests").rect().min.x;
    let above = lines
        .iter()
        .find(|(p, _)| {
            (p[0].y - p[1].y).abs() < f32::EPSILON
                && p[0].y < tests.min.y
                && p[0].y > tests.min.y - 4.0
        })
        .expect("no line above Tests")
        .0;
    assert!(
        above[0].x.min(above[1].x) >= chevron - 0.5,
        "the line above Tests starts left of its chevron at {chevron}"
    );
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
    let group = h.get_by_label("fold Lanes").rect();
    for lane in LANES {
        let x = h.get_by_label(&format!("fold {lane}")).rect().min.x;
        assert!(
            (x - (group.min.x + group.width() / 2.0 + 4.0)).abs() < 0.5,
            "{lane} is not half a column in under Lanes: {x} vs {group:?}"
        );
    }
    assert!(
        h.query_all_by_label("Waits for room until 17:35").count() > 0,
        "no callout for the gate's hold"
    );
    assert!(h.query_by_label("Status").is_some(), "no Status button");
    assert!(h.query_by_label("Lanes").is_some(), "no Lanes title");
    assert!(
        h.query_all_by_label_contains("Waits for room").count() > 0,
        "no pause mark in a queue"
    );
    picture(&mut h, "board", None);
    for (title, label, folded) in [
        ("Settings", "workflows runner", 0),
        ("Notifications", "Mark all seen", 4),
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
    for title in ["Runners", "App features", "App bugs", "Tests", "Tools"] {
        fold(&mut h, title);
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
            card(&h, "SESSIONS").frame.max.x,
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
    let tip = h.get_all_by_label("Week used").last().unwrap().rect();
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
    let read = saved();
    let rows = read["queues"]["queue"]["rows"].as_array().unwrap();
    let start = |x: &serde_json::Value| {
        x["title"]
            .as_str()
            .unwrap()
            .chars()
            .take(30)
            .collect::<String>()
    };
    let mut by_size: Vec<&serde_json::Value> = rows.iter().collect();
    by_size.sort_by(|a, b| b["size"].as_str().cmp(&a["size"].as_str()));
    let comes_up = by_size[..4]
        .iter()
        .find(|x| !rows[..4].contains(x))
        .expect("a row the sort brings into view");
    let mut h = board(WIDE);
    assert!(h.query_by_label_contains(&start(comes_up)).is_none());
    h.state_mut().selected = Some("FEATURES QUEUE".into());
    for _ in 0..2 {
        click_in(&mut h, "FEATURES QUEUE", "Size");
    }
    assert_eq!(
        h.state().sorts.get("FEATURES QUEUE"),
        Some(&(4, false)),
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
fn a_queue_goes_back_to_queue_order() {
    let mut h = board(WIDE);
    h.state_mut().selected = Some("FEATURES QUEUE".into());
    click_in(&mut h, "FEATURES QUEUE", "Size");
    assert!(h.state().sorts.contains_key("FEATURES QUEUE"));
    click_in(&mut h, "FEATURES QUEUE", "#");
    assert!(
        h.state().sorts.is_empty(),
        "a click on # does not give queue order"
    );
    for _ in 0..3 {
        click_in(&mut h, "FEATURES QUEUE", "Size");
    }
    assert!(
        h.state().sorts.is_empty(),
        "the third click does not give queue order"
    );
}

#[test]
fn the_pointer_on_a_row_s_words_lights_the_row() {
    let mut h = board(WIDE);
    let read = saved();
    let title: String = next(&read, "queue", 2)["title"]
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
    h.state_mut().selected = Some("FEATURES QUEUE".into());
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
    let mut h = board(WIDE);
    let read = saved();
    let title: String = next(&read, "queue", 0)["title"]
        .as_str()
        .unwrap()
        .chars()
        .take(30)
        .collect();
    let row = h.get_by_label_contains(&title).rect();
    let row_zero_bottom = egui::pos2(row.center().x, row.center().y + 10.5);
    h.hover_at(row_zero_bottom);
    settle(&mut h);
    settle(&mut h);
    assert_eq!(
        prw_dev::hovered_row(&h.ctx, "FEATURES QUEUE"),
        Some(0),
        "the bottom of row 0 does not light it"
    );
    let row_one_top = egui::pos2(row.center().x, row.center().y + 11.5);
    h.hover_at(row_one_top);
    settle(&mut h);
    settle(&mut h);
    assert_eq!(
        prw_dev::hovered_row(&h.ctx, "FEATURES QUEUE"),
        Some(1),
        "the touching stripe below enters row 1"
    );
}

#[test]
fn a_click_opens_a_row_in_place_and_a_second_folds_it() {
    let mut read = saved();
    common::queue(&mut read, "queue", |q| q.rows[0].md.clear());
    let next = read["queues"]["queue"]["rows"].as_array().unwrap();
    let start = |i: usize| -> String {
        next[i]["title"]
            .as_str()
            .unwrap()
            .chars()
            .take(30)
            .collect()
    };
    let (long, below) = (start(0), start(1));
    let mut h = common::drawn_from(prw_dev::Board::new(read.clone()), WIDE);
    let windows = |h: &Harness<'static, Board>| h.query_all(By::new().role(Role::Window)).count();
    let at = |h: &Harness<'static, Board>, words: &str| {
        h.query_all_by_label_contains(words)
            .map(|n| n.rect())
            .max_by(|a, b| a.min.y.total_cmp(&b.min.y))
            .expect("a label")
    };
    let shown = |h: &Harness<'static, Board>| {
        h.query_all_by_label_contains("Its build takes about")
            .count()
    };
    let (windows0, title0, below0) = (windows(&h), at(&h, &long), at(&h, &below));
    assert_eq!(shown(&h), 0, "a row shows its details before it opens");

    h.state_mut().selected = Some("FEATURES QUEUE".into());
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

    h.get_by_label_contains(&below).click();
    settle(&mut h);
    assert!(
        (at(&h, &long).height() - title0.height()).abs() < 0.5,
        "the first row stays open while another opens"
    );
    assert_eq!(shown(&h), 1, "two rows are open");

    h.query_all_by_label_contains(&below)
        .min_by(|a, b| a.rect().min.y.total_cmp(&b.rect().min.y))
        .expect("the open row's first line")
        .click();
    settle(&mut h);
    assert_eq!(shown(&h), 0, "a second click does not fold the row");
    assert!(h.state().opened.is_none());
    assert!(
        (at(&h, &below).min.y - below0.min.y).abs() < 0.5,
        "the rows do not move back once it folds"
    );
}

#[test]
fn a_high_row_offers_the_four_priorities_in_its_menu() {
    let read = saved();
    let queue = common::queue_of(&read, "tools");
    let high = queue
        .rows
        .iter()
        .find(|x| x.priority == Priority::High)
        .expect("a high item in the read's Tools queue");
    let title: String = high.title.chars().take(30).collect();
    let mut h = board(WIDE);
    fold(&mut h, "Tools");
    tall(&mut h);
    common::open_priority(&mut h, &title);
    for level in ["Urgent", "High", "Medium", "Low"] {
        assert!(
            h.query_all(By::new().label(level).role(Role::Button))
                .count()
                >= 1,
            "no {level} in the submenu"
        );
    }
}

fn words(h: &Harness<'static, Board>) -> Vec<String> {
    h.query_all(By::new())
        .filter_map(|n| {
            let a = n.accesskit_node();
            a.value().or(a.label())
        })
        .collect()
}

#[test]
fn no_glyph_stands_in_for_a_control() {
    let read = saved().to_string();
    for mode in MODES {
        let h = all_open(mode);
        for w in words(&h)
            .into_iter()
            .filter(|w| !read.contains(w.trim_end_matches('…')))
        {
            for g in GLYPHS {
                assert!(
                    !w.contains(g),
                    "{g} stands in for a control in {w:?} ({mode})"
                );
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
            let name = n.accesskit_node().label().unwrap_or_default();
            let inner_arrow = name.ends_with(" up") || name.ends_with(" down");
            let header_button = r.width() > 22.5
                && matches!(
                    name.as_str(),
                    "Pause runner" | "Resume runner" | "Start job" | "Pause job" | "Resume job"
                );
            let want = if header_button { 20.0 } else { 22.0 };
            assert!(
                inner_arrow || (r.height() - want).abs() <= 0.5,
                "{name} is {} tall, not {want} ({mode})",
                r.height()
            );
            if [
                "Previous page",
                "Next page",
                "Dismiss",
                "Close",
                "Close log",
            ]
            .contains(&name.as_str())
            {
                assert!(
                    (r.width() - 22.0).abs() <= 0.5,
                    "{name} is not 22 wide ({mode})"
                );
            }
        }
    }
}

#[test]
fn settings_show_the_read_s_source() {
    let mut h = board(WIDE);
    fold(&mut h, "Settings");
    let sources = |h: &Harness<'static, Board>| -> Vec<String> {
        h.query_all(By::new().label_contains("source ").role(Role::ComboBox))
            .map(|n| n.accesskit_node().value().unwrap_or_default())
            .collect()
    };
    assert_eq!(
        sources(&h),
        vec!["Auto"; 5],
        "Auto is not each runner's source"
    );
    assert_eq!(
        prw_dev::sources::Sources::ALL[0].1,
        "order",
        "saved word stays order"
    );
    h.get_by_label("source tools").click();
    settle(&mut h);
    h.query_all(By::new().label("Claude subscription"))
        .find(|n| n.accesskit_node().role() != Role::Label)
        .expect("Subscription in the Source dropdown")
        .click();
    settle(&mut h);
    assert!(
        h.state()
            .presses
            .iter()
            .any(|p| p == "source tools: Claude subscription"),
        "the pick was not recorded: {:?}",
        h.state().presses
    );
    assert_eq!(
        sources(&h)[3],
        "Claude subscription",
        "the tools runner's Source does not show Claude subscription"
    );
    let settings = card(&h, "SETTINGS").frame;
    h.set_size(egui::vec2(WIDE, settings.max.y + 32.0));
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
            .click();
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
    let mut h = board(WIDE);
    let runners = card(&h, "RUNNERS").frame;
    let name = h
        .query_all_by_label("App bugs")
        .map(|n| n.rect())
        .find(|r| runners.contains(r.center()))
        .unwrap();
    let jobs_top = ["Groom", "Docs sweep, release", "Doctors", "Errors triage"]
        .iter()
        .flat_map(|n| {
            h.query_all(By::new().label(n).role(Role::Label))
                .map(|x| x.rect().center().y)
        })
        .fold(f32::MAX, f32::min)
        - 11.0;
    let in_rows = |h: &Harness<'static, Board>, label: &str| -> Vec<(Rect, bool)> {
        h.query_all(By::new().label(label).role(Role::Button))
            .filter(|n| {
                n.rect().max.y <= jobs_top
                    && (n.rect().center().y - name.center().y).abs() < 200.0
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
    let read = saved();
    let mut states = vec![("an empty read", json!({})), ("no read yet", json!(null))];
    let with = |f: &dyn Fn(&mut serde_json::Value)| {
        let mut r = read.clone();
        f(&mut r);
        r
    };
    states.push((
        "everything paused by you",
        with(&|r| {
            common::set_top_pause(r, "09:00");
            common::set_lane_pauses(
                r,
                &[
                    ("queue", "09:00"),
                    ("bugs", "09:00"),
                    ("testfix", "09:00"),
                    ("tools", "09:00"),
                    ("refactor", "09:00"),
                    ("tests", "09:00"),
                ],
            );
        }),
    ));
    states.push((
        "stopped",
        with(&|r| common::set_stop(r, prw_dev::reader::holds::How::After)),
    ));
    states.push((
        "no runner runs",
        with(&|r| {
            for k in ["queue", "bugs", "testfix", "tools", "refactor"] {
                common::runner(r, k, |x| x.running = false);
            }
        }),
    ));
    states.push((
        "the tests job off",
        with(&|r| common::tests_job(r, |j| j.state = JobState::Off)),
    ));
    states.push(("later items in every lane", with(&|r| {
        let one = json!({"rows": [{"title": "A later item", "day": "10-22 23:24", "valuable": "kept", "id": "later-item"}]});
        r["later"] = json!({"queue": one, "bugs": one, "testfix": one, "tools": one, "refactor": one});
    })));
    states.push((
        "no session, no cleanup, no chart",
        with(&|r| {
            r["sessions"] = json!({});
            common::usage(r, |u| u.chart = json!(null));
        }),
    ));
    for (name, read) in states {
        let mut h = common::running(read, &prw_dev::Recorder::new(), WIDE);
        for title in [
            "Settings",
            "Jobs settings",
            "Notifications",
            "Errors",
            "Sessions",
            "Tools",
        ] {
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
    let mut read = saved();
    common::queue(&mut read, "queue", |q| {
        q.rows[0].md = "## Heading\n\n- one\n- two\n\nWhy: first\nExpected: second\n\n```\nlet code = 1;\n```\n".into();
    });
    let title: String = next(&read, "queue", 0)["title"]
        .as_str()
        .unwrap()
        .chars()
        .take(30)
        .collect();
    let rec = prw_dev::Recorder::new();
    let mut h = common::drawn_with_boxes(Board::running(read, std::sync::Arc::new(rec)), WIDE);
    h.state_mut().selected = Some("FEATURES QUEUE".into());
    h.get_by_label_contains(&title).click();
    settle(&mut h);
    let heading = h.get_by_label("Heading").rect();
    let one = h.get_by_label("one").rect();
    let two = h.get_by_label("two").rect();
    assert!(
        h.query_all_by_value("let code = 1;").count() > 0,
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
        heading.width() / 7.0 > one.width() / 3.0,
        "the heading is not bigger than a list line: {heading:?} {one:?}"
    );
    assert_eq!(
        h.query_all_by_label_contains("Why: first\nExpected: second")
            .count(),
        1,
        "single line breaks run together"
    );
    assert!(
        two.min.y > one.min.y && (two.min.x - one.min.x).abs() < f32::EPSILON,
        "the list items are not one under the other"
    );
    assert_eq!(
        h.query_all_by_label_contains("text is in the item").count(),
        0,
        "the row says where its text is, though it shows it"
    );
}

fn whole_width(h: &Harness<'static, Board>, words: &str) -> f32 {
    h.ctx.fonts_mut(|f| {
        f.layout_no_wrap(
            words.into(),
            egui::FontId::proportional(13.0),
            egui::Color32::WHITE,
        )
        .size()
        .x
    })
}

#[test]
fn a_column_is_as_wide_as_its_widest_cell() {
    let mut read = saved();
    common::released(&mut read, |x| x.rows[0].when = "00:14".into());
    let mut h = common::running(read.clone(), &prw_dev::Recorder::new(), WIDE);
    common::released(&mut read, |x| x.rows[0].when = "yesterday 23:52".into());
    h.state_mut().snap = std::sync::Arc::new(prw_dev::snapshot::Snapshot::of(&read));
    settle(&mut h);
    let when = h.get_by_label("yesterday 23:52").rect().min.x;
    let row = h.get_by_label("yesterday 23:52").rect().center().y;
    let what = h
        .query_all(By::new().label_contains(""))
        .filter(|n| {
            egui_kittest::kittest::NodeT::accesskit_node(n)
                .bounding_box()
                .is_some()
        })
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
    let mut read = saved();
    read["done"]["queue"] = serde_json::json!({"Ok": [
        {"day": "10-29 12:00", "title": "Bump the zip crate", "sha": "abc1234", "md": "Why: the old zip is slow."},
        {"day": "10-29 11:00", "title": "Gone item", "sha": "def5678"},
    ]});
    let mut h = common::running(read, &prw_dev::Recorder::new(), WIDE);
    tall(&mut h);
    h.state_mut().selected = Some("FEATURES DONE".into());
    h.get_by_label_contains("Bump the zip crate").click();
    settle(&mut h);
    assert_eq!(
        h.query_all_by_label_contains("Why: the old zip is slow.")
            .count(),
        1
    );
    assert_eq!(
        h.query_all_by_label_contains("text is in the item").count(),
        0
    );
    h.get_by_label_contains("Gone item").click();
    settle(&mut h);
    assert_eq!(
        h.query_all_by_label_contains("No text kept for this item.")
            .count(),
        1
    );
}

#[test]
fn pause_here_and_clear_show_at_once_and_a_failed_one_comes_back() {
    let mut read = saved();
    common::errors(&mut read, |e| e.rows[0].status = Status::Done);
    let errors = common::errors_of(&read).unwrap().rows.len();
    let row = common::first(&next(&read, "queue", 2));
    let id = common::errors_of(&read).unwrap().rows[0]
        .message
        .chars()
        .take(30)
        .collect::<String>();
    let rec = Recorder::new();
    rec.takes(Duration::from_secs(2));
    let mut h = running(read.clone(), &rec, WIDE);
    common::right_click(&mut h, &row);
    click(&mut h, "Pause here", 0);
    h.get_by_label("usage").click();
    settle(&mut h);
    assert!(
        h.state().snap.holds.here.contains_key("queue"),
        "the mark shows before the answer"
    );
    fold(&mut h, "Errors");
    tall(&mut h);
    hover(&mut h, &id);
    click_in(&mut h, "ERRORS", "Clear");
    assert_eq!(
        h.state().snap.errors.as_ref().as_ref().unwrap().rows.len(),
        errors - 1
    );

    let rec = Recorder::new();
    rec.answers(Err("it broke"));
    let mut h = running(read, &rec, WIDE);
    fold(&mut h, "Notifications");
    common::right_click(&mut h, &row);
    click(&mut h, "Pause here", 0);
    h.get_by_label("usage").click();
    settle(&mut h);
    wait_for(&mut h, &rec, 1);
    assert!(
        !h.state().snap.holds.here.contains_key("queue"),
        "the row is back"
    );
    assert!(
        h.state()
            .failed
            .iter()
            .any(|f| f.words.starts_with("Pause here") && f.words.ends_with("failed: it broke")),
        "{:?}",
        h.state().failed
    );
}

#[test]
fn each_running_worker_has_its_own_in_flight_card_and_an_off_one_none() {
    let mut r = saved();
    for (key, running) in [("bugs2", true), ("bugs3", false)] {
        r["runners"][key] = r["runners"]["bugs"].clone();
        r["runners"][key]["Ok"]["running"] = running.into();
        r["flights"][key] = serde_json::json!({"Ok": "Nothing"});
    }
    let mut h = common::running(r, &Recorder::new(), WIDE);
    tall(&mut h);
    let keys: Vec<String> = drawn(&h.ctx).into_iter().map(|d| d.key).collect();
    assert!(
        keys.contains(&"BUGS 2 IN FLIGHT".to_string()),
        "no card for the running worker 2: {keys:?}"
    );
    assert!(
        !keys.contains(&"BUGS 3 IN FLIGHT".to_string()),
        "a card for worker 3 that is off"
    );
    assert!(
        h.query_by_label("In flight, worker 2").is_some(),
        "no head naming worker 2"
    );
}

#[test]
fn a_queue_table_reaches_the_lane_edge_after_the_window_widens() {
    let mut h = common::board(640.0);
    h.set_size(egui::vec2(1400.0, 900.0));
    settle(&mut h);
    tall(&mut h);
    let frame = card(&h, "FEATURES QUEUE").frame;
    let kind = h
        .query_all_by_label("Kind")
        .map(|n| n.rect())
        .find(|r| frame.contains(r.center()))
        .expect("the queue table has a Kind column");
    assert!(
        frame.max.x - kind.max.x < 120.0,
        "Kind ends {} pt before the card's edge",
        frame.max.x - kind.max.x
    );
}

#[test]
fn check_now_hides_when_errors_is_folded_and_sends_command_when_open() {
    let rec = Recorder::new();
    let mut h = running(saved(), &rec, WIDE);
    assert!(
        h.query_all_by_label("Check now").next().is_none(),
        "Check now does not appear while Errors is folded"
    );
    fold(&mut h, "Errors");
    tall(&mut h);
    click_in(&mut h, "ERRORS", "Check now");
    wait_for(&mut h, &rec, 1);
    assert_eq!(rec.calls()[0], "errorwatch --check-now");
}

#[test]
fn full_jobs_channel_keeps_every_press_without_blocking() {
    use prw_dev::{Error, Runner};
    use std::sync::{Arc, Mutex};
    use std::time::Instant;

    struct SlowRunner {
        entered: std::sync::mpsc::SyncSender<()>,
        release: Mutex<std::sync::mpsc::Receiver<()>>,
        seen: Mutex<Vec<String>>,
    }

    impl Runner for SlowRunner {
        fn run(&self, args: &[String]) -> Result<String, Error> {
            if args.first().map(String::as_str) == Some("gate") {
                let _ = self.entered.try_send(());
                let _ = self
                    .release
                    .lock()
                    .unwrap()
                    .recv_timeout(Duration::from_secs(5));
            }
            self.seen.lock().unwrap().push(args.join(" "));
            Ok(String::new())
        }
    }

    let (entered_tx, entered_rx) = std::sync::mpsc::sync_channel(1);
    let (release_tx, release_rx) = std::sync::mpsc::sync_channel(1);
    let runner = Arc::new(SlowRunner {
        entered: entered_tx,
        release: Mutex::new(release_rx),
        seen: Mutex::new(Vec::new()),
    });
    let mut board = Board::running(saved(), Arc::clone(&runner) as Arc<_>);
    board.press("gate", vec![vec!["gate".into()]]);
    entered_rx.recv_timeout(Duration::from_secs(5)).unwrap();

    let total = 80usize;
    let started = Instant::now();
    for i in 0..total {
        board.press(format!("p{i}"), vec![vec![format!("cmd-{i}")]]);
    }
    assert!(
        started.elapsed() < Duration::from_secs(1),
        "press() must not block when jobs channel is full"
    );

    let _ = release_tx.send(());
    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
        board.take();
        if runner.seen.lock().unwrap().len() == total + 1 {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }

    let mut expected = vec!["gate".to_string()];
    expected.extend((0..total).map(|i| format!("cmd-{i}")));
    assert_eq!(*runner.seen.lock().unwrap(), expected);
}

#[test]
fn opened_row_with_long_unbroken_path_stays_inside_table_and_border() {
    use prw_ui::theme::SPRING_NIGHT;

    fn selection_borders(h: &Harness<'static, Board>) -> Vec<Rect> {
        fn walk(s: &egui::Shape, out: &mut Vec<Rect>) {
            match s {
                egui::Shape::Rect(r)
                    if r.stroke.color == SPRING_NIGHT.blue
                        && (r.stroke.width - 1.0).abs() < f32::EPSILON
                        && r.fill.a() == 0 =>
                {
                    out.push(r.rect);
                }
                egui::Shape::Vec(all) => all.iter().for_each(|s| walk(s, out)),
                _ => {}
            }
        }
        let mut out = Vec::new();
        h.output()
            .shapes
            .iter()
            .for_each(|c| walk(&c.shape, &mut out));
        out
    }

    let long_path = "dev/board-window/src/{lanebutton,header,tables,markdown,wheel,pages,widths,cells,panes,controls,rowmenu,dragrow,parts,cards}.rs";
    assert!(long_path.len() >= 120);
    for width in [640.0, 420.0] {
        let mut read = saved();
        common::queue(&mut read, "queue", |q| {
            q.rows[0].md =
                format!("Path: {long_path}\n\nCode: `{long_path}`\n\n```\n{long_path}\n```\n");
        });
        let title: String = next(&read, "queue", 0)["title"]
            .as_str()
            .unwrap()
            .chars()
            .take(30)
            .collect();
        let mut h = common::drawn_with_boxes(Board::new(read), width);
        h.state_mut().selected = Some("FEATURES QUEUE".into());
        settle(&mut h);
        h.get_by_label_contains(&title).click();
        settle(&mut h);
        assert!(h.state().opened.is_some());

        let queue = card(&h, "FEATURES QUEUE");
        let screen = h.ctx.content_rect();
        assert!(
            queue.content.max.x <= queue.frame.max.x + 0.5,
            "width {width}: drawer pushed card content past frame: content={:?} frame={:?}",
            queue.content,
            queue.frame
        );
        assert!(
            queue.frame.max.x <= screen.max.x + 0.5,
            "width {width}: card ran past narrow window: frame={:?} screen={:?}",
            queue.frame,
            screen
        );

        let borders = selection_borders(&h);
        assert_eq!(
            borders.len(),
            1,
            "width {width}: expected 1 selection border"
        );
        let border = borders[0];
        assert!(
            border.min.x >= queue.frame.min.x - 3.0 && border.max.x <= queue.frame.max.x + 3.0,
            "width {width}: selection border jumped outside table: border={border:?} frame={:?}",
            queue.frame
        );

        let drawer_rects: Vec<Rect> = h
            .output()
            .shapes
            .iter()
            .flat_map(|c| {
                fn walk(s: &egui::Shape, out: &mut Vec<Rect>) {
                    match s {
                        egui::Shape::Rect(r) if r.fill == SPRING_NIGHT.head => out.push(r.rect),
                        egui::Shape::Vec(all) => all.iter().for_each(|s| walk(s, out)),
                        _ => {}
                    }
                }
                let mut out = Vec::new();
                walk(&c.shape, &mut out);
                out
            })
            .filter(|r| queue.frame.intersects(*r) && r.height() > 30.0)
            .collect();
        assert!(
            !drawer_rects.is_empty(),
            "width {width}: expected opened drawer background"
        );
        for rect in drawer_rects {
            assert!(
                rect.min.x >= queue.frame.min.x - 1.0 && rect.max.x <= queue.frame.max.x + 1.0,
                "width {width}: drawer background overflowed table: drawer={rect:?} frame={:?}",
                queue.frame
            );
        }
    }
}

#[test]
fn opened_row_blocks_table_wheel_paging() {
    use prw_dev::reader::queue::QueueRow;

    let mut read = saved();
    let rows = (1..=19)
        .map(|n| QueueRow {
            id: format!("r{n}"),
            title: format!("Row {n:02}"),
            md: "Line 1\nLine 2\nLine 3\nLine 4\n".into(),
            n,
            ..QueueRow::default()
        })
        .collect();
    common::queue(&mut read, "refactor", |q| q.rows = rows);
    let mut b = Board::new(read);
    for k in [
        "RUNNERS", "JOBS", "SOURCES", "USAGE", "RELEASED", "FEATURES", "BUGS", "TESTS",
    ] {
        b.folded.insert(k.to_string());
    }
    b.selected = Some("REFACTOR QUEUE".into());
    b.opened = Some(("REFACTOR QUEUE".into(), "Row 01".into()));
    let mut h = Harness::builder()
        .with_size(egui::vec2(700.0, 1003.0))
        .with_pixels_per_point(2.0)
        .with_render_cursor(false)
        .build_ui_state(|ui, b: &mut Board| b.ui(ui), b);
    settle(&mut h);

    let top_before = card(&h, "REFACTOR QUEUE").frame.min.y;
    let screen = h.ctx.content_rect();
    let at = common::texts_and_dots(&h)
        .0
        .into_iter()
        .find(|t| t.words == "Row 01" && screen.contains(t.rect.center()))
        .expect("Row 01 on screen")
        .rect
        .center();
    h.hover_at(at);
    h.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, -66.0),
        modifiers: egui::Modifiers::NONE,
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
    });
    for _ in 0..8 {
        settle(&mut h);
    }

    assert_eq!(
        h.state().pages.get("REFACTOR QUEUE").copied().unwrap_or(0),
        0,
        "wheel paging must not flip page while a row is open"
    );
    assert!(
        card(&h, "REFACTOR QUEUE").frame.min.y < top_before,
        "outer board must scroll when wheel is used over an open row"
    );
}

#[test]
fn opened_row_closes_on_page_rows_and_activity_tab_change() {
    use prw_dev::panes::{ActivityTab, DevCard};

    let mut h = board(WIDE);
    let read = saved();
    let title0: String = next(&read, "queue", 0)["title"]
        .as_str()
        .unwrap()
        .chars()
        .take(30)
        .collect();
    h.state_mut().selected = Some("FEATURES QUEUE".into());
    settle(&mut h);
    h.get_by_label_contains(&title0).click();
    settle(&mut h);
    assert!(h.state().opened.is_some());

    click_in(&mut h, "FEATURES QUEUE", "Next page");
    assert!(
        h.state().opened.is_none(),
        "Next page must close opened row"
    );
    click_in(&mut h, "FEATURES QUEUE", "Previous page");
    assert!(
        h.state().opened.is_none(),
        "returning to page 1 must leave row closed"
    );

    click_in(&mut h, "FEATURES QUEUE", "Next page");
    let title4: String = next(&read, "queue", 4)["title"]
        .as_str()
        .unwrap()
        .chars()
        .take(30)
        .collect();
    h.get_by_label_contains(&title4).click();
    settle(&mut h);
    assert!(h.state().opened.is_some());
    click_in(&mut h, "FEATURES QUEUE", "Previous page");
    assert!(
        h.state().opened.is_none(),
        "Previous page must close opened row"
    );

    h.get_by_label_contains(&title0).click();
    settle(&mut h);
    assert!(h.state().opened.is_some());
    h.get_by_label("FEATURES QUEUE rows").click();
    settle(&mut h);
    h.query_all(By::new().label("6"))
        .find(|n| n.accesskit_node().role() != Role::Label)
        .expect("6 in Rows dropdown")
        .click();
    settle(&mut h);
    assert!(
        h.state().opened.is_none(),
        "Rows dropdown change must close opened row"
    );

    let mut b = Board::new(saved());
    b.activity_tab = ActivityTab::Released;
    b.opened = Some(("RELEASED".into(), "Some release".into()));
    let mut set_up = false;
    let mut act = Harness::builder()
        .with_size(egui::vec2(700.0, 500.0))
        .with_pixels_per_point(2.0)
        .build_ui_state(
            move |ui, b: &mut Board| {
                if !set_up {
                    prw_ui::theme::install(ui.ctx(), &prw_ui::theme::SPRING_NIGHT);
                    prw_dev::fonts::Fonts::install(ui.ctx());
                    set_up = true;
                }
                b.logic(ui.ctx());
                DevCard::BuildActivity.draw(ui, b);
            },
            b,
        );
    settle(&mut act);
    act.get_by_label("Runners").click();
    settle(&mut act);
    assert!(
        act.state().opened.is_none(),
        "switching ActivityTab must close opened row"
    );
}
