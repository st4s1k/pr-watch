use crate::common;
use common::saved;
use common::{
    card, drawn_from, open_status, read_row, set_stuck, set_unread, settle, status, texts_and_dots,
    watchdog, Text, H,
};
use common::{hold, runner, set_stop, WIDE};
use eframe::egui::{Id, Rect};
use egui_kittest::kittest::Queryable;
use prw_dev::header::Header;
use prw_dev::live::Live;
use prw_dev::loadmeter::Meter;
use prw_dev::reader::stuck::{StuckRow, Tone as Row};
use prw_dev::session::masters::Masters;
use prw_dev::{summary, Board};
use prw_ui::theme::{Tone, SPRING_NIGHT};
use serde_json::{json, Value};
use std::sync::atomic::AtomicU64;
use std::sync::mpsc::sync_channel;
use std::sync::Arc;

fn row(key: &str, tone: Row, what: &str) -> StuckRow {
    StuckRow {
        key: key.into(),
        tone,
        what: what.into(),
        since: String::new(),
        lane: String::new(),
    }
}

fn three(r: &mut Value) {
    set_stuck(
        r,
        &[
            row("a", Row::Error, "First thing"),
            row("b", Row::Error, "Second thing"),
            row("c", Row::Warning, "Third thing"),
        ],
    );
}

fn calm_load(h: &mut H) {
    let calm = Meter {
        load: 3.2,
        cores: 10,
        limit: 20.0,
    };
    let now = h.ctx.input(|i| i.time);
    h.ctx
        .data_mut(|d| d.insert_temp(Id::unique("load-meter"), (now, Some(calm))));
    settle(h);
}

fn drawn(r: Value, width: f32) -> H {
    let mut h = drawn_from(Board::new(r), width);
    calm_load(&mut h);
    h
}

fn header(h: &H) -> Vec<Text> {
    let top = card(h, "USAGE").frame.min.y;
    texts_and_dots(h)
        .0
        .into_iter()
        .filter(|t| t.rect.max.y <= top)
        .collect()
}

fn find<'a>(all: &'a [Text], words: &str) -> Option<&'a Text> {
    all.iter().find(|t| t.words.contains(words))
}

#[test]
fn a_calm_read_is_a_plain_status_and_two_unread_lines_are_amber_with_a_count() {
    let h = drawn(saved(), WIDE);
    assert_eq!(status(&h), "Status");
    assert_eq!(summary(&Board::new(saved())), (0, Tone::Green));
    let word = find(&header(&h), "Status")
        .expect("no Status in the header")
        .colour;
    assert_eq!(word, SPRING_NIGHT.text, "all fine: plain words");
    assert_eq!(
        texts_and_dots(&h)
            .0
            .iter()
            .filter(|t| t.words.contains("Nothing stuck"))
            .count(),
        0,
        "the old words are gone"
    );
    let mut r = saved();
    set_unread(
        &mut r,
        &[
            "Source: antigravity is unknown",
            "Usage: week_unit is missing",
        ],
    );
    let h = drawn(r.clone(), WIDE);
    assert_eq!(status(&h), "Status 2");
    assert_eq!(summary(&Board::new(r)), (2, Tone::Amber));
    assert_eq!(
        find(&header(&h), "Status").unwrap().colour,
        SPRING_NIGHT.amber
    );
}

#[test]
fn the_watchdog_off_is_red_and_counted_once_and_plain_under_a_stop() {
    let mut r = saved();
    watchdog(&mut r, |w| w.running = Ok(false));
    let mut h = drawn(r.clone(), WIDE);
    assert_eq!(status(&h), "Status 1");
    assert_eq!(summary(&Board::new(r.clone())), (1, Tone::Red));
    assert_eq!(
        find(&header(&h), "Status").unwrap().colour,
        SPRING_NIGHT.red
    );
    open_status(&mut h);
    h.get_by_label_contains("Off: nothing finds stuck items");
    set_stop(&mut r, prw_dev::reader::holds::How::Now);
    let h = drawn(r.clone(), WIDE);
    assert_eq!(status(&h), "Status");
    assert_eq!(summary(&Board::new(r)), (0, Tone::Green));
    let mut r = saved();
    watchdog(&mut r, |w| w.running = Ok(false));
    hold(&mut r, |h| h.off = vec!["watchdog".into()]);
    assert_eq!(summary(&Board::new(r)), (0, Tone::Green));
    let mut r = saved();
    watchdog(&mut r, |w| w.running = Ok(false));
    for lane in ["queue", "bugs", "testfix", "tools", "refactor"] {
        runner(&mut r, lane, |x| x.running = false);
    }
    assert_eq!(summary(&Board::new(r)), (0, Tone::Green));
    let mut r = saved();
    watchdog(&mut r, |w| w.running = Err("ps: exit 1".into()));
    set_unread(&mut r, &["Watchdog: ps: exit 1"]);
    let mut h = drawn(r, WIDE);
    assert_eq!(status(&h), "Status 1");
    open_status(&mut h);
    assert!(
        h.query_all_by_label_contains("ps: exit 1").count() >= 1,
        "the reason is not shown"
    );
}

#[test]
fn a_node_row_shows_its_words_in_the_popup() {
    let mut r = saved();
    r["stuck"] = json!([{"key": "bugs-stopped:06:40:x", "tone": "error", "what": "bug runner stopped: x", "since": "06:40", "minutes": null}]);
    let mut h = drawn(r, WIDE);
    assert_eq!(status(&h), "Status 1");
    assert_eq!(
        texts_and_dots(&h)
            .0
            .iter()
            .filter(|t| t.words.contains("bug runner stopped: x"))
            .count(),
        0,
        "the sentence shows before the click"
    );
    open_status(&mut h);
    h.get_by_label_contains("1 stuck");
    h.get_by_label_contains("bug runner stopped: x");
    let mut r = saved();
    three(&mut r);
    let mut h = drawn(r, WIDE);
    assert_eq!(status(&h), "Status 3");
    open_status(&mut h);
    for s in ["First thing", "Second thing", "Third thing"] {
        assert_eq!(
            h.query_all_by_label_contains(s).count(),
            1,
            "{s} is not listed once"
        );
    }
}

#[test]
fn before_the_first_read_it_is_a_plain_status_never_a_red_one() {
    let b = Board::new(Value::Null);
    assert_eq!(summary(&b), (0, Tone::Green));
    let h = drawn_from(b, WIDE);
    assert_eq!(status(&h), "Status");
}

#[test]
fn the_watchdog_row_says_what_the_watchdog_is_on_hover() {
    let mut h = drawn(saved(), WIDE);
    open_status(&mut h);
    h.get_by_label_contains("On \u{b7} 1 of 3 doctors in 12 h");
    let at = h.get_by_label("Watchdog").rect();
    h.hover_at(at.center());
    for _ in 0..6 {
        settle(&mut h);
    }
    h.get_by_label_contains("The watchdog starts a doctor, a session that fixes things");
}

#[test]
fn the_watchdog_row_left_the_runners_card() {
    let h = drawn(saved(), WIDE);
    let runners = card(&h, "RUNNERS").frame;
    let in_card = texts_and_dots(&h)
        .0
        .into_iter()
        .filter(|t| runners.contains(t.rect.center()) && t.words == "Watchdog")
        .count();
    assert_eq!(in_card, 0);
}

#[test]
fn the_read_row_counts_the_unread_lines() {
    let mut r = saved();
    set_unread(&mut r, &["Done: a", "Runners: b", "Log: c"]);
    let mut h = drawn(r, WIDE);
    assert_eq!(read_row(&mut h), "3 read problems");
    h.get_by_label_contains("Runners: b");
    let mut h = drawn(saved(), WIDE);
    assert_eq!(read_row(&mut h), "Read whole");
}

#[test]
fn right_to_left_the_header_reads_live_the_load_then_status() {
    let h = drawn(saved(), WIDE);
    let head = header(&h);
    let (status, load, live) = (
        find(&head, "Status").unwrap(),
        find(&head, "Load").unwrap(),
        find(&head, "Live").unwrap(),
    );
    assert!(
        status.rect.max.x <= load.rect.min.x,
        "Status is not left of the load"
    );
    assert!(
        load.rect.min.x <= live.rect.min.x,
        "the load is not left of Live"
    );
    let number = find(&head, "3.2").expect("the number");
    let cores = find(&head, "10 cores").expect("the cores");
    assert!(
        load.rect.max.x <= number.rect.min.x,
        "the number is left of Load"
    );
    assert!(
        number.rect.max.x <= cores.rect.min.x,
        "the cores are left of the number"
    );
    let cells = common::painted(&h).0.into_iter().filter(|(r, filled, _)| {
        *filled
            && (r.width() - 3.0).abs() < f32::EPSILON
            && (r.height() - 10.0).abs() < f32::EPSILON
    });
    let first = cells.map(|(r, ..)| r.min.x).fold(f32::INFINITY, f32::min);
    assert!(first >= cores.rect.max.x, "the cells are left of the cores");
}

#[test]
fn the_header_drops_its_parts_in_order() {
    let mut before = [true; 4];
    for w in [1100.0, 700.0, 580.0, 550.0] {
        let mut r = saved();
        three(&mut r);
        let h = drawn(r, w);
        let head = header(&h);
        for words in ["pr-watch dev", "Status", "Load", "Live"] {
            assert!(find(&head, words).is_some(), "{words} is missing at {w}");
        }
        assert_eq!(status(&h), "Status 3");
        for t in &head {
            assert!(
                t.rect.min.x >= 0.0 && t.rect.max.x <= w,
                "{} is outside the window at {w}",
                t.words
            );
        }
        for (i, a) in head.iter().enumerate() {
            for b in &head[i + 1..] {
                let both = Rect::intersect(a.rect.shrink(0.5), b.rect.shrink(0.5));
                assert!(
                    both.width() <= 0.0 || both.height() <= 0.0,
                    "{} and {} overlap at {w}",
                    a.words,
                    b.words
                );
            }
        }
        let now = [
            find(&head, "16:08").is_some(),
            find(&head, "cores").is_some(),
            find(&head, "What the development flow runs").is_some(),
            find(&head, "follows changes").is_some(),
        ];
        assert!(
            now.iter().skip_while(|k| **k).all(|k| !*k),
            "{now:?} at {w} is not a prefix of the keep order"
        );
        for i in 0..4 {
            assert!(!now[i] || before[i], "part {i} is back at {w}");
        }
        if (w - 1100.0).abs() < f32::EPSILON {
            assert!(
                now[..2].iter().all(|k| *k),
                "1100 pt drops more than the subtitle and follows changes: {now:?}"
            );
        }
        before = now;
    }
}

#[test]
fn fit_drops_follows_first_then_subtitle_cores_time() {
    let parts = [40.0, 50.0, 200.0, 100.0];
    let all = 300.0 + 390.0 + 4.0 * 8.0;
    assert_eq!(Header::fit(all, 300.0, parts), [true; 4]);
    assert_eq!(
        Header::fit(all - 1.0, 300.0, parts),
        [true, true, true, false]
    );
    assert_eq!(
        Header::fit(all - 100.0 - 8.0 - 1.0, 300.0, parts),
        [true, true, false, false]
    );
    assert_eq!(Header::fit(100.0, 300.0, parts), [false; 4]);
}

#[test]
fn the_read_row_shows_the_last_reads_time() {
    let (_send, rx) = prw_dev::live::latest();
    let (wake, _woken) = sync_channel(1);
    let wake_again = wake.clone();
    let mut board = Board::new(saved());
    board.follow(Live {
        rx,
        news: wake.clone(),
        wake,
        slow: None,
        took: Arc::new(AtomicU64::new(220)),
        frames: Arc::new(prw_types::seen::Seen::clocked(
            std::time::Duration::MAX,
            Box::new(move || {
                let _ = wake_again.try_send(());
            }),
        )),
    });
    let mut h = drawn_from(board, WIDE);
    open_status(&mut h);
    assert!(
        h.query_all_by_label_contains("read 220 ms")
            .next()
            .is_some(),
        "no time on the Read row"
    );
}

#[test]
fn health_row_reads_the_saved_problems() {
    use prw_dev::status::health_check;
    let now = jiff::Zoned::now();
    let found = |source: &str, what: &str, clears: bool, who: &str| json!({"key": what, "source": source, "what": what, "since": "2026-12-03T14:00:00.000Z", "clears": clears, "who": who});
    let row = |health: Value| {
        health_check(
            &prw_dev::snapshot::Snapshot::of(&json!({"health": health})),
            &now,
        )
    };

    let none = health_check(&prw_dev::snapshot::Snapshot::empty(), &now);
    assert_eq!((none.state.as_str(), none.things), ("Not looked yet", 0));

    let clear = row(json!({"Ok": []}));
    assert_eq!(
        (clear.state.as_str(), clear.things, clear.tone),
        ("No problems", 0, Tone::Green)
    );

    let one = row(json!({"Ok": [found("Dev", "disk is 91 % full", true, "")]}));
    assert_eq!(
        (one.state.as_str(), one.tone, one.things),
        ("1 problem", Tone::Amber, 1)
    );
    assert_eq!(one.more, " \u{b7} clears by itself");
    assert!(
        one.lines[0].starts_with("disk is 91 % full \u{b7} since "),
        "{:?}",
        one.lines
    );

    let fault = row(
        json!({"Ok": [found("App", "Sessions: red", false, "the dev chat"), found("Dev", "x", true, "")]}),
    );
    assert_eq!(
        (fault.state.as_str(), fault.tone),
        ("2 problems", Tone::Red)
    );
    assert_eq!(fault.more, " \u{b7} 1 needs the dev chat");
    assert_eq!(
        fault.lines[0],
        format!(
            "App Sessions: red \u{b7} since {}",
            fault.lines[0]
                .split("since ")
                .nth(1)
                .unwrap()
                .split(" \u{b7} ")
                .next()
                .unwrap()
        ) + " \u{b7} the dev chat"
    );

    let unread = row(json!({"Err": "healthlook.json: broken"}));
    assert_eq!(
        (unread.state.as_str(), unread.tone),
        ("Not read", Tone::Red)
    );
}

fn stuck_row_of(r: Value) -> prw_dev::status::Check {
    prw_dev::status::checks(&Board::new(r))
        .into_iter()
        .find(|c| c.name == "Stuck")
        .unwrap()
}

#[test]
fn a_red_health_row_names_who_moves_next() {
    use prw_dev::status::health_check;
    let now = jiff::Zoned::now();
    let found = |what: &str, clears: bool, who: &str| json!({"key": what, "source": "Dev", "what": what, "since": "", "clears": clears, "who": who});
    let row = health_check(
        &prw_dev::snapshot::Snapshot::of(
            &json!({"health": {"Ok": [found("a", false, "you"), found("b", true, "")]}}),
        ),
        &now,
    );
    assert_eq!(row.state, "2 problems");
    assert_eq!(row.more, " \u{b7} 1 needs you");
}

#[test]
fn stuck_is_none_with_one_muted_line_for_hand_pauses() {
    let ok = json!({"Ok": "23:43"});
    let r = json!({"holds": {"lanes": {"queue": ok, "bugs": ok, "refactor": ok, "testfix": ok}, "here": {}}});
    let c = stuck_row_of(r);
    assert_eq!((c.state.as_str(), c.things), ("None", 0));
    assert_eq!(c.note, "Bugs, Refactor, App, Tests paused by you");
}

#[test]
fn one_paused_lane_gives_its_time() {
    let r = json!({"holds": {"lanes": {"bugs": {"Ok": "23:43"}}, "here": {}}});
    assert_eq!(stuck_row_of(r).note, "Bugs paused by you since 23:43");
}

#[test]
fn a_network_pause_is_not_in_the_line() {
    let r = json!({"holds": {"pause": {"by": "Network", "since": {"Ok": "23:43"}, "waiting_for": []}, "lanes": {}, "here": {}}});
    assert_eq!(stuck_row_of(r).note, "");
}

#[test]
fn a_suite_pause_is_not_a_tests_lane_pause() {
    let r = json!({"holds": {"lanes": {"suite": {"Ok": "23:43"}, "bugs": {"Ok": "23:43"}}, "here": {}}});
    assert_eq!(stuck_row_of(r).note, "Bugs paused by you since 23:43");
}

#[test]
fn source_row_names_the_active_source_and_matches_picker_notes() {
    use prw_dev::reader::settings::{Rest, Settings};
    use prw_dev::reader::sources::{Pool, Step, Way};
    use prw_dev::sources::Sources;
    use prw_dev::status::source_check;

    let ahead = jiff::Timestamp::now().as_second() + 3600;
    let csub = Step::Agy(Pool::Claude, Way::Subscription);

    let mut s = Settings {
        on: Masters::two(true, true),
        ..Settings::default()
    };
    s.agy.keys.claude = true;
    s.agy.keys.gemini = true;
    let first = source_check(&s);
    assert_eq!(first.name, "Source");
    assert_eq!(first.state, "Antigravity Claude subscription");
    assert_eq!(first.tone, Tone::Plain);
    assert_eq!(first.things, 0);

    s.rests.insert(
        csub.word().into(),
        Rest {
            until: Ok(Some(ahead)),
            why: "billing".into(),
        },
    );
    s.agy.keys.gemini = false;
    let second = source_check(&s);
    assert_eq!(second.state, "Antigravity Gemini subscription");
    assert_eq!(second.tone, Tone::Amber);
    assert_eq!(second.things, 0);
    let expected: Vec<String> = Step::ALL
        .iter()
        .map(|step| match Sources::note_of(&s, *step) {
            Some(note) => format!("{} \u{b7} {note}", step.label()),
            None => step.label().to_string(),
        })
        .collect();
    assert_eq!(second.lines, expected);

    let mut r = saved();
    r["settings"] = serde_json::to_value(&s).unwrap();
    let mut h = drawn(r, WIDE);
    open_status(&mut h);
    assert!(h.query_all_by_label("Source").next().is_some());
    assert!(h
        .query_all_by_label_contains("Gemini subscription")
        .next()
        .is_some());
    h.get_by_label_contains("Antigravity Gemini subscription \u{b7} in use");
}

#[test]
fn health_popup_with_many_problems_stays_within_viewport_and_caps_lines() {
    let mut r = saved();
    let problems: Vec<Value> = (1..=18)
        .map(|i| {
            json!({
                "key": format!("k{i}"),
                "source": "Dev",
                "what": format!("Health problem {i}"),
                "since": "2026-12-03T14:00:00.000Z",
                "clears": false,
                "who": "you"
            })
        })
        .collect();
    r["health"] = json!({"Ok": problems});
    let mut h = drawn(r, WIDE);
    open_status(&mut h);
    h.get_by_label_contains("18 problems");
    for i in 1..=5 {
        h.get_by_label_contains(&format!("Health problem {i}"));
    }
    assert_eq!(
        h.query_all_by_label_contains("Health problem 6").count(),
        0,
        "lines past the cap should not be shown inline"
    );
    h.get_by_label_contains("+ 13 more");
    let viewport = h.ctx.content_rect();
    let more_rect = h.get_by_label_contains("+ 13 more").rect();
    assert!(
        more_rect.max.y <= viewport.max.y,
        "popup overflowed viewport: {} > {}",
        more_rect.max.y,
        viewport.max.y
    );
    let source_rects: Vec<Rect> = h
        .query_all_by_label("Source")
        .map(|node| node.rect())
        .collect();
    assert!(!source_rects.is_empty(), "Source row missing");
    for rect in source_rects {
        assert!(
            rect.max.y <= viewport.max.y,
            "Source row overflowed viewport: {} > {}",
            rect.max.y,
            viewport.max.y
        );
    }
}
