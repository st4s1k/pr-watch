use crate::common;
use common::saved;
use common::*;
use eframe::egui::{accesskit::Role, Color32, Rect};
use egui_kittest::kittest::{By, NodeT, Queryable};
use prw_dev::reader::holds::How;
use prw_dev::reader::runner::{self, State};
use prw_dev::Error;
use prw_dev::{Board, Recorder};
use prw_ui::theme::{Tone, SPRING_NIGHT};
use serde_json::{json, Value};

const GREEN: Color32 = SPRING_NIGHT.green;
const AMBER: Color32 = SPRING_NIGHT.amber;
const TEXT2: Color32 = SPRING_NIGHT.muted;

const LANES: [&str; 5] = ["queue", "bugs", "testfix", "tools", "refactor"];
const NAMES: [&str; 5] = ["App features", "App bugs", "Tests", "Tools", "Refactor"];

fn read() -> Value {
    saved()
}

struct Row {
    words: String,
    colour: Color32,
    dot: Color32,
    state: Rect,
}

fn row(h: &H, name: &str) -> Row {
    let (texts, dots) = texts_and_dots(h);
    let card = card(h, "RUNNERS").frame;
    let at = texts
        .iter()
        .find(|t| t.words == name && card.contains(t.rect.center()))
        .unwrap_or_else(|| panic!("no {name} row"));
    let y = at.rect.center().y;
    let same = |t: &&Text| (t.rect.center().y - y).abs() < 3.0 && t.rect.min.x > at.rect.max.x;
    let state = texts
        .iter()
        .filter(same)
        .min_by(|a, b| a.rect.min.x.total_cmp(&b.rect.min.x))
        .unwrap_or_else(|| panic!("no state for {name}"));
    let dot = dots
        .iter()
        .filter(|(c, r, _)| {
            (*r - 3.0).abs() < f32::EPSILON && c.x < at.rect.min.x && (c.y - y).abs() < 3.0
        })
        .max_by(|a, b| a.0.x.total_cmp(&b.0.x))
        .unwrap_or_else(|| panic!("no dot for {name}"));
    Row {
        words: state.words.clone(),
        colour: state.colour,
        dot: dot.2,
        state: state.rect,
    }
}

fn rows(read: Value, width: f32) -> H {
    drawn_from(Board::new(read), width)
}

fn says(h: &H, name: &str, words: &str, colour: Color32) {
    let r = row(h, name);
    assert_eq!(r.words, words, "{name}'s state");
    assert_eq!(r.colour, colour, "{name}'s words, {words}");
    assert_eq!(r.dot, colour, "{name}'s dot, {words}");
}

#[test]
fn the_maintainers_case_reads_paused_by_you_in_amber() {
    let mut r = read();
    set_lane_pauses(
        &mut r,
        &[("queue", "17:48"), ("bugs", "00:37"), ("testfix", "00:37")],
    );
    for lane in ["queue", "bugs", "testfix"] {
        common::runner(&mut r, lane, |x| {
            (x.state, x.paused) = (State::Stopping, None);
        });
    }
    let h = rows(r, WIDE);
    says(&h, "App features", "Paused by you · 17:48", AMBER);
    says(&h, "App bugs", "Paused by you · 00:37", AMBER);
    says(&h, "Tests", "Paused by you · 00:37", AMBER);
    assert!(h.query_by_label("Waiting for an item").is_none());
    assert!(h.query_by_label("Stopping").is_none());
}

#[test]
fn without_its_pause_a_stopping_runner_reads_stopping() {
    let mut r = read();
    common::runner(&mut r, "bugs", |x| x.state = State::Stopping);
    common::runner(&mut r, "queue", |x| {
        (x.state, x.paused) = (State::Stopping, None);
    });
    let h = rows(r, WIDE);
    says(&h, "App bugs", "Stopping", AMBER);
    says(&h, "App features", "Stopping", AMBER);
}

#[test]
fn the_top_pause_pauses_every_row_and_a_rows_own_time_wins() {
    let mut r = read();
    set_top_pause(&mut r, "09:00");
    set_lane_pauses(&mut r, &[("tools", "08:15")]);
    let h = rows(r, WIDE);
    for name in ["App features", "App bugs", "Tests", "Refactor"] {
        says(&h, name, "Paused by you · 09:00", AMBER);
    }
    says(&h, "Tools", "Paused by you · 08:15", AMBER);
    let frame = card(&h, "RUNNERS").frame;
    let count = |label: &str| {
        h.query_all(By::new().label(label).role(Role::Button))
            .filter(|n| frame.contains(n.rect().center()))
            .count()
    };
    assert_eq!(count("Resume"), 5, "a Resume on every row");
    assert_eq!(count("Resume all"), 1);
}

#[test]
fn each_state_has_one_colour() {
    let cases = [
        (State::Building, "Building", GREEN),
        (State::Shipping, "Shipping", GREEN),
        (State::Running, "Running", GREEN),
        (State::Waiting, "Waiting", TEXT2),
        (State::Stopping, "Stopping", AMBER),
        (State::Restarting, "Restarting", AMBER),
    ];
    for (state, words, colour) in cases {
        let mut r = read();
        common::runner(&mut r, "bugs", |x| (x.state, x.paused) = (state, None));
        says(&rows(r, WIDE), "App bugs", words, colour);
    }
    let mut r = read();
    common::runner(&mut r, "bugs", |x| x.state = State::Paused);
    says(&rows(r, WIDE), "App bugs", "Paused", TEXT2);
    let mut r = read();
    common::runner(&mut r, "queue", |x| {
        (x.state, x.paused) = (State::Waiting, None);
    });
    says(&rows(r, WIDE), "App features", "Waiting for an item", TEXT2);
    says(&rows(read(), WIDE), "App features", "Paused", TEXT2);
    let mut r = read();
    common::runner(&mut r, "queue", |x| {
        (x.state, x.paused) = (State::Restarting, None);
    });
    says(&rows(r, WIDE), "App features", "Restarting", AMBER);
    let mut r = read();
    common::runner(&mut r, "bugs", |x| x.running = false);
    says(&rows(r, WIDE), "App bugs", "Not running", AMBER);
    let mut r = read();
    set_lane_pauses(&mut r, &[("bugs", "10:00")]);
    says(&rows(r, WIDE), "App bugs", "Paused by you · 10:00", AMBER);
}

#[test]
fn a_runner_that_could_not_be_read_shows_why_in_red_and_the_header_counts_it() {
    let red = Tone::Red.colour(&SPRING_NIGHT);
    let why = "ps: exit 1: operation not permitted";
    let mut r = read();
    for lane in LANES {
        r["runners"][lane] = json!({ "Err": why });
    }
    let all: Vec<(&'static str, Result<runner::Runner, Error>)> = LANES
        .iter()
        .map(|l| (*l, Err(Error::Failed(why.to_string()))))
        .collect();
    r["unread"] = json!(runner::unread(&all));
    let mut h = rows(r, WIDE);
    for name in NAMES {
        says(&h, name, why, red);
    }
    assert!(
        h.query_by_label("Not running").is_none(),
        "not five 'Not running'"
    );
    assert_eq!(common::read_row(&mut h), "5 read problems");
    let mut r = read();
    r["runners"]["refactor"] = json!({ "Err": "state/queue.log is not there" });
    let h = rows(r, WIDE);
    says(&h, "Refactor", "state/queue.log is not there", red);
    says(&h, "App bugs", "Paused", TEXT2);
    h.get_by_label_contains("Not read");
}

#[test]
fn unrunnable_tmux_shows_red_on_every_runner_and_never_not_running() {
    let red = Tone::Red.colour(&SPRING_NIGHT);
    let why = "tmux: No such file or directory (os error 2)";
    let mut r = read();
    for lane in LANES {
        r["runners"][lane] = json!({ "Err": why });
    }
    let all: Vec<(&'static str, Result<runner::Runner, Error>)> = LANES
        .iter()
        .map(|l| (*l, Err(Error::Failed(why.to_string()))))
        .collect();
    r["unread"] = json!(runner::unread(&all));
    let mut h = rows(r, WIDE);
    for name in NAMES {
        says(&h, name, why, red);
    }
    assert!(
        h.query_by_label("Not running").is_none(),
        "unrunnable tmux must not show Not running"
    );
    assert_eq!(common::read_row(&mut h), "5 read problems");
}

#[test]
fn unread_runner_disables_row_buttons_with_tooltip() {
    let mut r = read();
    r["runners"]["refactor"] = json!({ "Err": "state/queue.log is not there" });
    let mut h = rows(r.clone(), WIDE);
    let start_btns: Vec<_> = h.query_all_by_label("Start").collect();
    let refactor_y = row(&h, "Refactor").state.center().y;
    let refactor_start = start_btns
        .iter()
        .find(|n| (n.rect().center().y - refactor_y).abs() < 4.0)
        .expect("Refactor Start button");
    assert!(
        refactor_start.accesskit_node().is_disabled(),
        "unread runner Start button must be disabled"
    );
    let center = refactor_start.rect().center();
    h.hover_at(center);
    h.run_steps(6);
    assert!(
        h.query_all_by_label_contains("State not read yet")
            .next()
            .is_some(),
        "unread Start button hover must say State not read yet"
    );

    let mut r_ok = read();
    common::runner(&mut r_ok, "refactor", |x| x.running = false);
    let h_ok = rows(r_ok, WIDE);
    let refactor_y_ok = row(&h_ok, "Refactor").state.center().y;
    let ok_start = h_ok
        .query_all_by_label("Start")
        .find(|n| (n.rect().center().y - refactor_y_ok).abs() < 4.0)
        .expect("read Refactor Start button");
    assert!(
        !ok_start.accesskit_node().is_disabled(),
        "read stopped runner Start button must be enabled"
    );

    let mut r_paused = read();
    set_lane_pauses(&mut r_paused, &[("refactor", "09:00")]);
    let h_paused = rows(r_paused, WIDE);
    let refactor_y_p = row(&h_paused, "Refactor").state.center().y;
    let resume = h_paused
        .query_all_by_label("Resume")
        .find(|n| (n.rect().center().y - refactor_y_p).abs() < 4.0)
        .expect("paused Refactor Resume button");
    assert!(
        !resume.accesskit_node().is_disabled(),
        "read paused runner Resume button must be enabled"
    );
}

#[test]
fn the_header_names_what_it_acts_on() {
    let has = |h: &H, label: &str| h.query_by_label(label).is_some();
    let h = rows(read(), WIDE);
    assert!(has(&h, "Pause all") && has(&h, "Stop all"));
    assert!(!has(&h, "Resume all") && !has(&h, "Start all"));

    let mut r = read();
    set_lane_pauses(&mut r, &[("bugs", "10:00")]);
    let h = rows(r, WIDE);
    assert!(
        has(&h, "Pause all") && !has(&h, "Resume all"),
        "one runner paused still gives Pause all"
    );

    let mut r = read();
    set_lane_pauses(
        &mut r,
        &[
            ("queue", "1"),
            ("bugs", "1"),
            ("testfix", "1"),
            ("tools", "1"),
            ("refactor", "1"),
        ],
    );
    let h = rows(r, WIDE);
    assert!(
        has(&h, "Resume all") && !has(&h, "Pause all"),
        "all five paused on their own"
    );

    let mut r = read();
    set_top_pause(&mut r, "09:00");
    let h = rows(r, WIDE);
    assert!(
        has(&h, "Resume all") && !has(&h, "Pause all"),
        "the top pause"
    );

    let mut r = read();
    set_stop(&mut r, How::Now);
    let h = rows(r, WIDE);
    assert!(has(&h, "Start all") && !has(&h, "Stop all"));
}

#[test]
fn the_header_runs_its_calls() {
    let press = |r: Value, button: &str, n: usize| -> Vec<String> {
        let rec = Recorder::new();
        let mut h = running(r, &rec, WIDE);
        click(&mut h, button, 0);
        wait_for(&mut h, &rec, n);
        rec.calls()
    };
    let rec = Recorder::new();
    let mut h = running(read(), &rec, WIDE);
    click(&mut h, "Pause all", 0);
    h.get_by_label("usage").click();
    settle(&mut h);
    wait_for(&mut h, &rec, 1);
    assert_eq!(rec.calls(), ["pause all usage"]);

    let mut r = read();
    set_top_pause(&mut r, "09:00");
    assert_eq!(press(r, "Resume all", 1), ["resume"]);

    let mut r = read();
    set_lane_pauses(
        &mut r,
        &[
            ("queue", "1"),
            ("bugs", "1"),
            ("testfix", "1"),
            ("tools", "1"),
            ("refactor", "1"),
        ],
    );
    assert_eq!(
        press(r, "Resume all", 5),
        [
            "resume queue",
            "resume bugs",
            "resume testfix",
            "resume tools",
            "resume refactor"
        ]
    );

    let mut r = read();
    set_stop(&mut r, How::Now);
    assert_eq!(press(r, "Start all", 1), ["start"]);
}

#[test]
fn a_press_shows_its_time() {
    let minute = || jiff::Zoned::now().strftime("%H:%M").to_string();
    let rec = Recorder::new();
    let before = minute();
    let mut h = running(read(), &rec, WIDE);
    click(&mut h, "Pause", 2);
    h.get_by_label("usage").click();
    settle(&mut h);
    wait_for(&mut h, &rec, 1);
    let after = minute();
    assert_eq!(rec.calls(), ["pause testfix usage"]);
    let words = row(&h, "Tests").words;
    assert!(
        [before, after]
            .iter()
            .any(|t| words == format!("Paused by you · {t} · usage")),
        "the row reads {words}"
    );
}

#[test]
fn waits_in_lane_headings_are_grey() {
    let colour_of = |h: &H, words: &str| {
        let (texts, _) = texts_and_dots(h);
        texts
            .iter()
            .find(|t| t.words == words)
            .unwrap_or_else(|| panic!("no {words}"))
            .colour
    };
    let mut r = read();
    common::runner(&mut r, "bugs", |x| x.paused = None);
    common::runner(&mut r, "testfix", |x| {
        (x.bugs_wait, x.state, x.paused) = (3, State::Waiting, None);
    });
    common::flight(&mut r, "testfix", |f| {
        *f = prw_dev::reader::flight::InFlight::Nothing;
    });
    let h = rows(r, WIDE);
    assert_eq!(colour_of(&h, "Waits for App bugs"), TEXT2);
    let h = rows(read(), WIDE);
    assert_eq!(colour_of(&h, "Paused"), TEXT2);
}

#[test]
fn paused_rows_fit_the_least_width() {
    let mut r = read();
    set_top_pause(&mut r, "23:59");
    for width in [640.0, 1100.0] {
        let h = drawn_from(Board::new(r.clone()), width);
        let frame = card(&h, "RUNNERS").frame;
        let (texts, _) = texts_and_dots(&h);
        for name in NAMES {
            let s = row(&h, name);
            assert_eq!(s.words, "Paused by you · 23:59");
            assert!(
                s.state.min.x >= frame.min.x - 0.5
                    && s.state.max.x <= frame.max.x + 0.5
                    && frame.max.x <= width,
                "{name}'s state leaves the card at {width}: {:?} not in {frame:?}",
                s.state
            );
            let y = s.state.center().y;
            let share = texts
                .iter()
                .find(|t| t.words.ends_with('%') && (t.rect.center().y - y).abs() < 3.0)
                .unwrap_or_else(|| panic!("no share words for {name}"));
            assert!(
                s.state.max.x < share.rect.min.x && share.rect.max.x <= frame.max.x + 0.5,
                "{name}'s state {:?} and share {:?} meet at {width}, card {frame:?}",
                s.state,
                share.rect
            );
        }
    }
}

#[test]
fn a_rows_resume_under_the_top_pause_shows_the_others_paused_on_their_own() {
    let rec = Recorder::new();
    let mut r = read();
    set_top_pause(&mut r, "09:00");
    set_lane_pauses(&mut r, &[("tools", "08:15")]);
    let mut h = running(r, &rec, WIDE);
    click(&mut h, "Resume", 1);
    wait_for(&mut h, &rec, 1);
    assert_eq!(rec.calls(), ["resume bugs"]);
    says(&h, "App bugs", "Paused", TEXT2);
    says(&h, "Tests", "Paused by you · 09:00", AMBER);
    says(&h, "Tools", "Paused by you · 08:15", AMBER);
}

#[test]
fn pause_and_stop_reasons_show_on_runner_card() {
    let mut r = read();
    set_lane_pauses(&mut r, &[("queue", "09:00"), ("bugs", "09:00")]);
    common::hold(&mut r, |h| {
        h.lane_why.insert("queue".into(), "usage".into());
        h.stops.insert("tools".into(), "usage".into());
        h.stop_by_you.push("tools".into());
    });
    common::runner(&mut r, "tools", |x| x.running = false);
    let h = rows(r, WIDE);
    says(&h, "App features", "Paused by you · 09:00 · usage", AMBER);
    says(&h, "App bugs", "Paused by you · 09:00", AMBER);
    says(&h, "Tools", "Not running · usage", AMBER);
}

#[test]
fn a_long_reason_is_cut_on_the_runner_card_and_hover_says_it_whole() {
    let mut r = read();
    set_lane_pauses(&mut r, &[("queue", "09:00")]);
    common::hold(&mut r, |h| {
        h.lane_why.insert("queue".into(), LONG_WHY.into());
        h.stops.insert("tools".into(), LONG_WHY.into());
        h.stop_by_you.push("tools".into());
    });
    common::runner(&mut r, "tools", |x| x.running = false);
    let mut h = rows(r, WIDE);
    for (name, lead) in [
        ("App features", "Paused by you · 09:00"),
        ("Tools", "Not running"),
    ] {
        says(&h, name, &format!("{lead} · {LONG_WHY_CUT}"), AMBER);
        h.hover_at(row(&h, name).state.center());
        h.run_steps(8);
        assert!(
            h.query_by_label(&format!("{lead} · {LONG_WHY}")).is_some(),
            "no hover with {name}'s whole reason"
        );
    }
}
