// Every button runs a `prw-dev run` command (the item, 2026-10-29): each card's controls pressed by egui_kittest give
// their command to a recorder in place of the shell. One test per card. The words after `prw-dev run` are what the
// recorder keeps, joined by a space.
mod common;
use common::{
    choose, click, click_in, first, fold, hover, right_click, running, set, set_here,
    set_lane_pauses, set_stop, set_top_pause, settle, tall, texts_and_dots, title, wait_for, WIDE,
};
use common::{next, saved};
use eframe::egui::accesskit::Role;
use egui_kittest::kittest::{By, NodeT, Queryable};
use prw_dev::reader::errors::Status;
use prw_dev::reader::gaterule::Mode;
use prw_dev::reader::holds::How;
use prw_dev::reader::releases::Made;
use prw_dev::reader::settings::Source;
use prw_dev::reader::systems::RedSystem;
use prw_dev::reader::usage::Usage;
use prw_dev::Recorder;
use serde_json::{json, Value};
use std::time::Duration;

fn read() -> Value {
    saved()
}

#[test]
fn the_runners_card_stops_pauses_and_resumes() {
    let rec = Recorder::new();
    let mut h = running(read(), &rec, WIDE);
    click(&mut h, "Pause all", 0);
    wait_for(&mut h, &rec, 1);
    click(&mut h, "Stop all", 0);
    h.get_by_label("Stop now").click();
    settle(&mut h);
    h.get_by_label("Stop now").click(); // Stop now asks first: the question's red button
    settle(&mut h);
    wait_for(&mut h, &rec, 2);
    click(&mut h, "Stop all", 0);
    h.get_by_label("After the current items").click();
    settle(&mut h);
    wait_for(&mut h, &rec, 3);
    assert_eq!(rec.calls(), ["pause", "stop-all now", "stop-all after"]);
}

/// The maintainer, 2026-11-06 10:27: Stop now under Stop all ends every runner session and builds each item again from
/// scratch, so it asks first, naming the sessions it ends; After the current items needs none.
#[test]
fn stop_now_asks_first_naming_the_sessions_it_ends() {
    let rec = Recorder::new();
    let r = read();
    let names: Vec<String> = r["sessions"]["runner"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| {
            prw_dev::runners::session_name(
                x["lane"].as_str().unwrap(),
                x["label"].as_str().unwrap(),
            )
        })
        .collect();
    assert!(!names.is_empty(), "the saved read has runner sessions");
    let mut h = running(r, &rec, WIDE);
    click(&mut h, "Stop all", 0);
    h.get_by_label("Stop now").click();
    settle(&mut h);
    h.get_by_label("Stop all runners now?");
    common::picture(&mut h, "stop-now-asks", None);
    for n in &names {
        assert!(has(&h, n), "the question names {n}");
    }
    assert!(has(&h, "again from scratch"), "it says what is lost");
    assert!(has(&h, "Start all"), "it says how to go on");
    assert!(
        h.get_by_label("Cancel").accesskit_node().is_focused(),
        "Cancel is focused"
    );
    std::thread::sleep(Duration::from_millis(150));
    assert!(
        rec.calls().is_empty(),
        "nothing ran before the yes: {:?}",
        rec.calls()
    );
    h.get_by_label("Cancel").click();
    settle(&mut h);
    assert!(
        h.query_by_label("Stop all runners now?").is_none(),
        "Cancel closes it"
    );
    std::thread::sleep(Duration::from_millis(150));
    assert!(
        rec.calls().is_empty(),
        "Cancel runs nothing: {:?}",
        rec.calls()
    );
    click(&mut h, "Stop all", 0);
    h.get_by_label("Stop now").click();
    settle(&mut h);
    h.get_by_label("Stop now").click();
    settle(&mut h);
    wait_for(&mut h, &rec, 1);
    assert_eq!(rec.calls(), ["stop-all now"]);
    assert!(
        h.query_by_label("Stop all runners now?").is_none(),
        "the yes closes it"
    );
}

#[test]
fn the_card_resumes_what_you_paused_and_starts_what_you_stopped() {
    let rec = Recorder::new();
    let mut r = read();
    set_top_pause(&mut r, "09:00");
    set_stop(&mut r, How::Now);
    let mut h = running(r, &rec, WIDE);
    click(&mut h, "Resume all", 0);
    click(&mut h, "Start all", 0);
    wait_for(&mut h, &rec, 2);
    assert_eq!(rec.calls(), ["resume", "start"]);
}

#[test]
fn a_runners_row_pauses_resumes_starts_and_opens_its_session() {
    let rec = Recorder::new();
    let mut r = read();
    set_lane_pauses(&mut r, &[("bugs", "09:00")]);
    common::runner(&mut r, "bugs", |x| x.running = false);
    let mut h = running(r, &rec, WIDE);
    // the rows: runner, bugs, tests, tools, refactor
    click(&mut h, "Pause", 1); // the tests runner (a row's is called Pause, Resume or Start)
    click(&mut h, "Start", 0); // the bug runner does not run
    click(&mut h, "Session", 3); // the tools runner's: its session runs
    wait_for(&mut h, &rec, 2);
    assert_eq!(
        rec.calls(),
        ["pause testfix", "start-bugs"],
        "Session runs no command"
    );
    assert_eq!(
        session_of(&h),
        Some(("tools".to_string(), "build".to_string())),
        "its steps open under the lane's card"
    );
    settle(&mut h);
    settle(&mut h);
    assert!(
        h.query_all_by_label_contains("Session · build")
            .next()
            .is_some(),
        "the folded Tools card opened to show it"
    );
}

#[test]
fn a_lanes_in_flight_card_pauses_and_its_build_stage_opens_the_session() {
    let rec = Recorder::new();
    let mut h = running(read(), &rec, WIDE);
    fold(&mut h, "Tools"); // folded at first
    click_in(&mut h, "TOOLS IN FLIGHT", "Build");
    click_in(&mut h, "TOOLS IN FLIGHT", "Pause runner");
    wait_for(&mut h, &rec, 1);
    assert_eq!(rec.calls(), ["pause tools"], "Build runs no command");
    assert_eq!(
        session_of(&h),
        Some(("tools".to_string(), "build".to_string()))
    );
}

#[test]
fn the_tests_lane_pauses_runner_and_job_apart() {
    let rec = Recorder::new();
    let mut h = running(read(), &rec, WIDE);
    click_in(&mut h, "TESTS IN FLIGHT", "Pause runner");
    click_in(&mut h, "TESTS TEST RUNS", "Pause job");
    wait_for(&mut h, &rec, 2);
    assert_eq!(rec.calls(), ["pause testfix", "pause tests"]);
}

#[test]
fn a_queue_row_parks_and_marks_vip_and_a_parked_row_comes_back() {
    let rec = Recorder::new();
    let r = read();
    let queued = first(&next(&r, "queue", 0));
    let full = title(&next(&r, "queue", 0)["title"]);
    let mut h = running(r.clone(), &rec, WIDE);
    right_click(&mut h, &queued);
    click(&mut h, "VIP", 0);
    right_click(&mut h, &queued);
    click(&mut h, "Park", 0);
    wait_for(&mut h, &rec, 2);
    assert_eq!(
        rec.calls(),
        [
            format!("vip queue {full}"),
            format!("park - parked by you {full} app")
        ]
    );
    let parked = &r["parked"]["queue"]["rows"][0];
    hover(&mut h, &first(parked));
    click(&mut h, "Unpark", 0);
    wait_for(&mut h, &rec, 3);
    assert_eq!(
        rec.calls()[2],
        format!(
            "unpark app {} {}",
            title(&parked["title"]),
            title(&parked["file"])
        )
    );
}

#[test]
fn the_tools_lane_parks_and_unparks_by_queuedir_and_title() {
    let rec = Recorder::new();
    let r = read();
    let queued = &next(&r, "tools", 1); // the first is the one in flight too
    let mut h = running(r.clone(), &rec, WIDE);
    fold(&mut h, "Tools");
    tall(&mut h);
    right_click(&mut h, &first(queued));
    click(&mut h, "Park", 0);
    wait_for(&mut h, &rec, 1);
    assert_eq!(
        rec.calls(),
        [format!(
            "queuedir park tools {} parked by you",
            title(&queued["title"])
        )]
    );
}

#[test]
fn a_lanes_done_card_keeps_the_time_it_was_marked_seen() {
    let rec = Recorder::new();
    let mut h = running(read(), &rec, WIDE);
    click_in(&mut h, "FEATURES DONE", "Mark all seen");
    wait_for(&mut h, &rec, 1);
    let call = &rec.calls()[0];
    assert!(call.starts_with("lane-mark queue doneSeen 20"), "{call}");
    assert_eq!(call.split(' ').count(), 4, "{call}"); // the time alone: nothing else is kept
}

#[test]
fn clear_done_clears_the_errors_that_are_done() {
    let rec = Recorder::new();
    let mut r = read();
    common::errors(&mut r, |e| {
        e.rows
            .iter_mut()
            .enumerate()
            .for_each(|(i, x)| x.status = if i == 0 { Status::Done } else { Status::Queued })
    });
    let id = common::errors_of(&r).unwrap().rows[0].id.clone();
    let mut h = running(r, &rec, WIDE);
    fold(&mut h, "Errors");
    click(&mut h, "Clear done", 0);
    wait_for(&mut h, &rec, 1);
    assert_eq!(rec.calls(), [format!("errorwatch --clear-shown {id}")]);
}

#[test]
fn clear_done_is_greyed_while_no_error_is_done() {
    let rec = Recorder::new();
    let mut r = read();
    common::errors(&mut r, |e| {
        e.rows
            .iter_mut()
            .for_each(|row| row.status = Status::Queued)
    });
    let mut h = running(r, &rec, WIDE);
    fold(&mut h, "Errors");
    let n = h.get_by_label("Clear done");
    assert!(n.accesskit_node().is_disabled());
    says(
        &mut h,
        Some("ERRORS"),
        "Clear done",
        "No finished error to clear.",
    );
    h.get_by_label("Clear done").click();
    h.run_steps(8);
    assert!(rec.calls().is_empty());
}

#[test]
fn the_sessions_card_ends_a_runners_session_and_cleans_up_idle_ones() {
    let rec = Recorder::new();
    let mut r = read();
    common::errors(&mut r, |e| e.rows[0].status = Status::Done);
    r["sessions"]["cleanup"] = json!([{"pid": "14245", "sid": "dd289773", "name": "a"}, {"pid": "2", "sid": "x", "name": "b"}]);
    let mut h = running(r, &rec, WIDE);
    fold(&mut h, "Sessions");
    right_click(&mut h, "busy ");
    assert!(rec.calls().is_empty(), "End ran before it was confirmed");
    h.get_by_label_contains("End the build session").click();
    settle(&mut h);
    click(&mut h, "Clean up", 0);
    assert_eq!(rec.calls().len(), 1, "Clean up ran before it was confirmed");
    h.get_by_label_contains("End 2:").click();
    settle(&mut h);
    wait_for(&mut h, &rec, 2);
    assert_eq!(
        rec.calls(),
        ["endsession 403 runner", "endsession 14245 dd289773 2 x"]
    );
}

#[test]
fn each_session_row_has_session_and_the_pr_watch_ones_no_end() {
    let rec = Recorder::new();
    let mut h = running(read(), &rec, WIDE);
    fold(&mut h, "Sessions");
    let sessions = in_sessions(&h, "Session").len();
    let others = list_names(&read()["sessions"]["other"]).len();
    let runners = read()["sessions"]["runner"].as_array().unwrap().len();
    assert_eq!(sessions, runners + others, "one Session per row");
    assert_eq!(
        in_sessions(&h, "End").len(),
        0,
        "a runner's End is its right-click menu, the other sessions' have none here"
    );
    in_sessions(&h, "Session")[0].click();
    settle(&mut h);
    assert!(rec.calls().is_empty(), "Session runs no command");
    assert_eq!(
        session_of(&h),
        Some(("SESSIONS".to_string(), "build".to_string()))
    );
}

#[test]
fn the_settings_pickers_and_switches_run_set_setting_api_credit_and_antigravity() {
    let rec = Recorder::new();
    let mut h = running(read(), &rec, WIDE);
    fold(&mut h, "Settings");
    choose(&mut h, "tools plan model", "Sonnet 5.5");
    choose(&mut h, "tools build effort", "high");
    choose(&mut h, "tools build model", "Fable 5.1");
    choose(&mut h, "tools plan effort", "By size");
    choose(&mut h, "source tools", "Antigravity");
    h.query_all(By::new().label("workflows tools").role(Role::Switch))
        .next()
        .unwrap()
        .click();
    settle(&mut h);
    for name in ["API credit", "antigravity", "antigravity"] {
        h.query_all(By::new().label(name).role(Role::Switch))
            .next()
            .unwrap()
            .click();
        settle(&mut h);
    }
    wait_for(&mut h, &rec, 9);
    assert_eq!(
        rec.calls(),
        [
            "set-setting tools plan.model sonnet",
            "set-setting tools build.effort high",
            "set-setting tools build.model fable",
            "set-setting tools plan.effort by-size",
            "set-setting tools source antigravity",
            "set-setting tools workflows true",
            "api-credit on",
            "antigravity on",
            "antigravity off",
        ]
    );
}

#[test]
fn the_source_list_offers_three_and_the_foot_has_no_cloud() {
    let rec = Recorder::new();
    let mut h = running(read(), &rec, WIDE);
    fold(&mut h, "Settings");
    h.get_by_label("source tools").click();
    settle(&mut h);
    for source in ["Subscription", "API credit", "Antigravity"] {
        assert!(
            h.query_all(By::new().label(source))
                .any(|n| n.accesskit_node().role() != Role::Label),
            "no {source} in the Source list"
        );
    }
    assert!(
        h.query_all(By::new().label_contains("Cloud"))
            .next()
            .is_none(),
        "Cloud is still offered"
    );
    assert!(
        h.query_all(By::new().label("cloud").role(Role::Switch))
            .next()
            .is_none(),
        "the cloud switch is still there"
    );
}

/// The moment `ahead` seconds from now, and how the foot and the hover word it (sources.rs `back`): "at 18:41" and
/// "18:41" on today's date, "Fri 6 Nov 18:41" for both on another
fn when_in(ahead: i64) -> (i64, String, String) {
    let now = jiff::Zoned::now();
    let at = now.timestamp().as_second() + ahead;
    let end = jiff::Timestamp::from_second(at)
        .unwrap()
        .to_zoned(jiff::tz::TimeZone::system());
    let time = end.strftime("%H:%M").to_string();
    if end.date() == now.date() {
        (at, format!("at {time}"), time)
    } else {
        let date = format!("{} {time}", end.strftime("%a %-d %b"));
        (at, date.clone(), date)
    }
}

fn on_antigravity(on: bool, until: i64) -> Value {
    let mut r = read();
    set(&mut r, |s| {
        s.lanes.get_mut("tools").unwrap().source = Ok(Source::Antigravity);
        s.antigravity_on = on;
        s.antigravity_until = Ok(Some(until).filter(|u| *u != 0));
        // a wait ahead rests every pool; otherwise each pool is open, as the session reads it with the switch on and no wait
        s.pools_open = if until > jiff::Timestamp::now().as_second() {
            vec![]
        } else {
            prw_dev::session::pool::Pool::ALL.to_vec()
        };
    });
    r
}

fn has(h: &common::H, words: &str) -> bool {
    h.query_all(By::new().label_contains(words))
        .next()
        .is_some()
}

/// What a runner's Source says on hover (its accessible description), None when it says nothing
fn hover_of(h: &common::H, name: &str) -> Option<String> {
    h.get_by_label(name).accesskit_node().description()
}

#[test]
fn the_antigravity_note_shows_a_time_ahead_only() {
    let (ahead, foot, until) = when_in(3600);
    let mut h = running(on_antigravity(true, ahead), &Recorder::new(), WIDE);
    fold(&mut h, "Settings");
    h.get_by_label(&format!("Out of quota, back {foot}"));
    assert_eq!(
        h.get_by_label("source tools").value().as_deref(),
        Some("Subscription")
    );
    // the Source says why on hover, and no line under its row makes the row taller than the one before it
    assert_eq!(
        hover_of(&h, "source tools"),
        Some(format!("Your pick is Antigravity. It is out of quota, so this runner runs on the subscription until {until}."))
    );
    let y = |name: &str| h.get_by_label(name).rect().min.y;
    let (before, after) = (
        y("source tools") - y("source testfix"),
        y("source refactor") - y("source tools"),
    );
    assert!(
        (before - after).abs() < 0.5,
        "the Tools row is {after} high, the one before it {before}"
    );
    let (past, ..) = when_in(-3600);
    let mut h = running(on_antigravity(true, past), &Recorder::new(), WIDE);
    fold(&mut h, "Settings");
    assert!(!has(&h, "Out of quota"), "a time gone shows no note");
    assert_eq!(
        h.get_by_label("source tools").value().as_deref(),
        Some("Antigravity")
    );
    assert_eq!(
        hover_of(&h, "source tools"),
        None,
        "it runs as picked: nothing to say"
    );
    let mut h = running(on_antigravity(false, 0), &Recorder::new(), WIDE);
    fold(&mut h, "Settings");
    assert_eq!(
        h.get_by_label("source tools").value().as_deref(),
        Some("Subscription")
    );
    assert_eq!(
        hover_of(&h, "source tools").as_deref(),
        Some("Your pick is Antigravity. It is off for all, so this runner runs on the subscription until you turn it on.")
    );
}

#[test]
fn the_antigravity_note_names_the_day_when_the_wait_ends_on_another() {
    // a week's wait (the quota's) is never today's: its date is said, in the foot and on the hover
    let week = jiff::Timestamp::now().as_second() + 6 * 86_400;
    let date = jiff::Timestamp::from_second(week)
        .unwrap()
        .to_zoned(jiff::tz::TimeZone::system())
        .strftime("%a %-d %b %H:%M");
    let mut h = running(on_antigravity(true, week), &Recorder::new(), WIDE);
    fold(&mut h, "Settings");
    h.get_by_label(&format!("Out of quota, back {date}"));
    assert_eq!(
        hover_of(&h, "source tools"),
        Some(format!("Your pick is Antigravity. It is out of quota, so this runner runs on the subscription until {date}."))
    );
}

#[test]
fn the_gates_picker_sets_its_mode() {
    let rec = Recorder::new();
    let mut h = running(read(), &rec, WIDE);
    choose(&mut h, "builds may use", "the whole week");
    wait_for(&mut h, &rec, 1);
    assert_eq!(rec.calls(), [r#"gate-set {"mode":"whole"}"#]);
}

#[test]
fn the_tests_job_logs_pauses_resumes_and_starts() {
    // Log: the window reads the suite log of the tag's commit itself, on a thread of its own: no command runs
    let t = common::Tools::new("joblog");
    let sha = common::commit_files(&t, "First", &[("a.txt", "x")]);
    common::tag_head(&t, "v1.106.2");
    t.file(&format!("sessions/suite-{}.log", &sha[..7]), "one\ntwo\n");
    let rec = Recorder::new();
    let mut board = prw_dev::Board::running(read(), std::sync::Arc::new(rec.clone()));
    board.tools = Some(t.path().to_path_buf());
    let mut h = common::drawn_from(board, WIDE);
    click_in(&mut h, "TESTS", "Log");
    let end = std::time::Instant::now() + Duration::from_secs(3);
    while h.state().suite.is_none() && std::time::Instant::now() < end {
        std::thread::sleep(Duration::from_millis(20));
        settle(&mut h);
    }
    assert!(
        rec.calls().is_empty(),
        "the window reads the log itself: {:?}",
        rec.calls()
    );
    h.get_by_label("one"); // the log's lines open in place under the card
    h.get_by_label("two");
    click_in(&mut h, "TESTS", "Pause job");
    wait_for(&mut h, &rec, 1);
    assert_eq!(rec.calls(), ["pause tests"]);
    let mut r = read();
    set_lane_pauses(&mut r, &[("tests", "09:00")]);
    let mut h = running(r.clone(), &rec, WIDE);
    click_in(&mut h, "TESTS", "Resume job");
    common::tests_job(&mut r, |j| {
        j.state = prw_dev::reader::testsjob::JobState::Off
    });
    let mut h = running(r, &rec, WIDE);
    click_in(&mut h, "TESTS", "Start job");
    wait_for(&mut h, &rec, 3);
    assert_eq!(&rec.calls()[1..], ["resume tests", "start-tests"]);
}

#[test]
fn a_later_row_is_queued_again_by_its_id() {
    let rec = Recorder::new();
    let mut r = read();
    r["later"] = json!({"tools": {"rows": [{"title": "A later card", "day": "10-22 23:24", "valuable": "kept for a reason", "id": "later-card"}]}});
    let mut h = running(r, &rec, WIDE);
    fold(&mut h, "Tools");
    tall(&mut h);
    assert!(
        h.query_by_label_contains("A later card").is_none(),
        "Later is folded at first"
    );
    fold(&mut h, "Later");
    tall(&mut h);
    hover(&mut h, "A later card");
    click_in(&mut h, "TOOLS LATER", "Queue it");
    wait_for(&mut h, &rec, 1);
    assert_eq!(rec.calls(), ["queuedir queue-it tools later-card"]);
}

#[test]
fn a_failed_press_is_a_line_in_notifications_until_dismissed() {
    let rec = Recorder::new();
    rec.answers(Err("boom\nit broke"));
    let mut h = running(read(), &rec, WIDE);
    fold(&mut h, "Notifications");
    click(&mut h, "Pause all", 0);
    wait_for(&mut h, &rec, 1);
    h.get_by_label("Pause all failed: it broke");
    click(&mut h, "Dismiss", 0);
    assert!(h.query_by_label("Pause all failed: it broke").is_none());
}

#[test]
fn a_red_system_is_one_amber_notification_per_system_and_sha() {
    // 9cce3aaf8 (the maintainer, 2026-10-29): told on the board, no fix item queued
    let rec = Recorder::new();
    let mut r = read();
    let red = |system: &str| RedSystem {
        system: system.into(),
        sha: "a1b2c3d".into(),
        at: None,
    };
    r["systems"] = json!([red("windows"), red("linux")]);
    let mut h = running(r, &rec, WIDE);
    fold(&mut h, "Notifications"); // starts folded
    tall(&mut h);
    for system in ["windows", "linux"] {
        let said = format!("{system} fails on a1b2c3d in the check of the three systems");
        assert_eq!(h.query_all_by_label_contains(&said).count(), 1, "{said}");
    }
}

fn opened_urls(h: &egui_kittest::Harness<'static, prw_dev::Board>) -> Vec<String> {
    h.output()
        .platform_output
        .commands
        .iter()
        .filter_map(|c| match c {
            eframe::egui::OutputCommand::OpenUrl(u) => Some(u.url.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn the_other_sessions_line_folds_open_and_scrolls_past_six() {
    let rec = Recorder::new();
    let mut r = read();
    let names: Vec<String> = list_names(&r["sessions"]["away"]);
    let mut h = running(r.clone(), &rec, WIDE);
    fold(&mut h, "Sessions"); // folded at first
    assert!(
        h.query_by_label(names[0].as_str()).is_none(),
        "folded until pressed"
    );
    fold(
        &mut h,
        &format!("{} other Claude sessions on this Mac", names.len()),
    );
    for n in &names {
        assert!(
            h.query_by_label(n.as_str()).is_some(),
            "{n} shows once pressed"
        );
    }
    // each row has Session (opens it) then End (asks first)
    in_sessions(&h, "Session").last().unwrap().click();
    settle(&mut h);
    assert!(rec.calls().is_empty(), "Session runs no command");
    assert_eq!(session_of(&h).map(|s| s.0), Some("SESSIONS".to_string()));
    // with ten, the list scrolls: the rows are 22 px, six show
    let one = r["sessions"]["away"][0].clone();
    r["sessions"]["away"] = serde_json::Value::Array(
        (0..10)
            .map(|i| {
                let mut x = one.clone();
                x["name"] = json!(format!("away-{i}"));
                x
            })
            .collect(),
    );
    let mut h = running(r, &rec, WIDE);
    fold(&mut h, "Sessions");
    fold(&mut h, "10 other Claude sessions on this Mac");
    let first = h.get_by_label("away-0").rect();
    let last = h.get_by_label("away-9").rect();
    let _ = last;
    let seen = (0..10)
        .filter(|i| {
            let n = h.get_by_label(&format!("away-{i}")).rect();
            n.top() - first.top() < 6.0 * 22.0 - 1.0 // the 7th row's top is 6 rows down
        })
        .count();
    assert_eq!(seen, 6, "six rows show; the rest scroll");
}

/// The buttons called `name` inside the Sessions card
fn in_sessions<'a>(h: &'a common::H, name: &'a str) -> Vec<egui_kittest::Node<'a>> {
    let frame = common::card(h, "SESSIONS").frame;
    h.query_all(By::new().label(name).role(Role::Button))
        .filter(|n| frame.contains(n.rect().center()))
        .collect()
}

/// The card the session shows under, and its name; none while none shows
fn session_of(h: &common::H) -> Option<(String, String)> {
    h.state()
        .session
        .as_ref()
        .map(|s| (s.at.clone(), s.label.clone()))
}

fn list_names(v: &Value) -> Vec<String> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|x| x["name"].as_str().unwrap().to_string())
        .collect()
}

#[test]
fn billing_opens_its_page() {
    let mut h = common::board(WIDE);
    fold(&mut h, "Settings");
    h.query_all(By::new().label("Billing").role(Role::Link))
        .next()
        .expect("a Billing link")
        .click();
    h.step();
    assert_eq!(
        opened_urls(&h),
        ["https://platform.claude.com/settings/billing"]
    );
}

#[test]
fn no_control_only_records_a_press() {
    for f in ["controls", "side", "settings"] {
        let s = std::fs::read_to_string(format!("src/{f}.rs")).unwrap();
        assert!(
            !s.contains("fn link(") && !s.contains(" link("),
            "{f} still has link"
        );
    }
}

#[test]
fn a_press_shows_at_once_and_a_failed_one_brings_the_rows_back() {
    let rec = Recorder::new();
    rec.takes(Duration::from_secs(2));
    let mut h = running(read(), &rec, WIDE);
    let rows = read()["done"]["queue"]["Ok"].as_array().unwrap().len();
    assert!(rows > 0);
    click_in(&mut h, "FEATURES DONE", "Mark all seen");
    assert!(h.state().read["done"]["queue"]["Ok"]
        .as_array()
        .unwrap()
        .is_empty()); // the call is still running
    assert!(rec.calls().len() <= 1);

    let rec = Recorder::new();
    rec.answers(Err("it broke"));
    let mut h = running(read(), &rec, WIDE);
    fold(&mut h, "Notifications");
    click_in(&mut h, "FEATURES DONE", "Mark all seen");
    wait_for(&mut h, &rec, 1);
    assert_eq!(
        h.state().read["done"]["queue"]["Ok"]
            .as_array()
            .unwrap()
            .len(),
        rows
    );
    h.get_by_label("Mark all seen failed: it broke");
}

/// The window with the restart offered
fn offered(rec: &Recorder) -> common::H {
    let mut h = running(read(), rec, WIDE);
    h.state_mut().restart.tried = true; // it already ran by itself once: the button is the retry
    h.state_mut().restart.failed = true; // with Auto-update on, the popup's Update works only after a failed build
    h.state().restart.newer.set(true);
    settle(&mut h);
    h
}

/// The press: the item opens its popup, whose Update button runs the restart
fn press_update(h: &mut common::H) {
    click(h, "Update", 0);
    click(h, "Update", 1);
}

#[test]
fn restart_to_update_runs_once_says_building_and_closes_on_ok() {
    // the maintainer, 2026-10-30: pressing it builds, opens the new window and closes the old one
    let rec = Recorder::new();
    rec.takes(Duration::from_millis(1500)); // slower than a loaded machine's few frames, or the build ends mid-press
    let mut h = offered(&rec);
    press_update(&mut h);
    assert!(
        h.query_by_label("Building…").is_some(),
        "the button does not say it builds"
    );
    assert!(h.query_by_label("Update").is_none());
    h.get_by_label("Building…").click(); // a second press runs nothing
    settle(&mut h);
    wait_for(&mut h, &rec, 1);
    assert_eq!(rec.calls().len(), 1);
    assert!(
        rec.calls()[0].starts_with("prw-dev restart"),
        "{:?}",
        rec.calls()
    );
    let end = std::time::Instant::now() + Duration::from_secs(3);
    while !h.state().restart.closed && std::time::Instant::now() < end {
        std::thread::sleep(Duration::from_millis(50)); // the slow answer comes
        settle(&mut h);
    }
    assert!(
        h.state().restart.closed,
        "the old window stays open after a good build"
    );
}

#[test]
fn a_failed_restart_is_a_notification_and_the_button_shows_again() {
    let rec = Recorder::new();
    rec.answers(Err("warning: x\nerror: could not compile"));
    let mut h = offered(&rec);
    press_update(&mut h);
    wait_for(&mut h, &rec, 1);
    assert!(h
        .state()
        .failed
        .iter()
        .any(|f| f.words == "Restart to update failed: error: could not compile"));
    assert!(
        h.query_by_label("Update").is_some(),
        "the button does not come back"
    );
    assert!(!h.state().restart.closed);
}

/// The read in the gate's `mode`, with its usage changed by `change`
fn gate_read(mode: &str, change: impl FnOnce(&mut Usage)) -> Value {
    let mut r = read();
    common::usage(&mut r, |u| {
        u.gate.mode = Mode::of(mode).expect("a choice of the gate");
        change(u);
    });
    r
}

/// The `nth` button called `name` in the Usage card
fn step(h: &mut common::H, name: &str, nth: usize) {
    let frame = common::card(h, "USAGE").frame;
    h.query_all(By::new().label(name).role(Role::Button))
        .filter(|n| frame.contains(n.rect().center()))
        .nth(nth)
        .unwrap_or_else(|| panic!("no {nth}th {name} in Usage"))
        .click();
    settle(h);
}

/// The first number box of the Usage card: a click opens it for typing
fn type_in(h: &mut common::H, text: &str, then: eframe::egui::Key) {
    let frame = common::card(h, "USAGE").frame;
    let first = |h: &common::H| {
        h.query_all(By::new().role(Role::SpinButton))
            .find(|n| frame.contains(n.rect().center()))
            .expect("a number box")
            .rect()
    };
    let at = first(h).center();
    h.hover_at(at);
    h.get_by_role(Role::SpinButton).click();
    settle(h);
    h.get_by_role(Role::SpinButton).type_text(text); // the open box keeps the number box's role
    settle(h);
    h.key_press(then);
    settle(h);
}

#[test]
fn a_step_writes_its_one_key() {
    let cases: [(&str, &str, &str); 4] = [
        (
            "workdays",
            "Kept for each work day left up",
            r#"gate-set {"keep_day":9}"#,
        ),
        (
            "share",
            "Kept for your own work up",
            r#"gate-set {"keep":2}"#,
        ),
        ("budget", "Budget up", r#"gate-set {"budget":41}"#),
        ("rate", "A day down", r#"gate-set {"rate":9}"#),
    ];
    for (mode, button, call) in cases {
        let rec = Recorder::new();
        let mut h = running(gate_read(mode, |_| {}), &rec, WIDE);
        step(&mut h, button, 0);
        wait_for(&mut h, &rec, 1);
        assert_eq!(rec.calls(), [call], "{mode} {button}");
    }
}

#[test]
fn a_step_stops_at_the_end_of_its_range() {
    type Change = fn(&mut Usage);
    let cases: [(&str, Change, &str); 2] = [
        ("calendar", |u| u.gate.gap = 5.0, "Lower to go on up"),
        (
            "workdays",
            |u| u.gate.keep_day = 20.0,
            "Kept for each work day left up",
        ),
    ];
    for (mode, change, button) in cases {
        let rec = Recorder::new();
        let mut h = running(gate_read(mode, change), &rec, WIDE);
        step(&mut h, button, 0);
        std::thread::sleep(Duration::from_millis(100));
        assert!(
            rec.calls().is_empty(),
            "{mode} {button} went past its end: {:?}",
            rec.calls()
        );
    }
}

#[test]
fn a_drag_writes_once_when_let_go() {
    use eframe::egui::{Event, Modifiers, PointerButton};
    let rec = Recorder::new();
    let mut h = running(gate_read("workdays", |_| {}), &rec, WIDE);
    let frame = common::card(&h, "USAGE").frame;
    let at = h
        .query_all(By::new().role(Role::SpinButton))
        .find(|n| frame.contains(n.rect().center()))
        .expect("the field")
        .rect()
        .left_center()
        + eframe::egui::vec2(12.0, 0.0);
    h.hover_at(at);
    settle(&mut h);
    let button = |pos, pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    h.event(button(at, true));
    h.step();
    for i in 1..=5 {
        h.event(Event::PointerMoved(
            at + eframe::egui::vec2(6.0 * i as f32, 0.0),
        ));
        h.step();
        assert!(
            rec.calls().is_empty(),
            "the drag wrote before it was let go: {:?}",
            rec.calls()
        );
    }
    h.event(button(at + eframe::egui::vec2(30.0, 0.0), false));
    h.step();
    settle(&mut h);
    wait_for(&mut h, &rec, 1);
    std::thread::sleep(Duration::from_millis(100));
    let calls = rec.calls();
    assert_eq!(calls.len(), 1, "{calls:?}");
    let n: i64 = calls[0]
        .strip_prefix(r#"gate-set {"keep_day":"#)
        .and_then(|t| t.strip_suffix('}'))
        .expect("keep_day")
        .parse()
        .unwrap();
    assert!(n > 8 && n <= 20, "the drag gave {n}");
}

#[test]
fn the_corner_slider_snaps_to_a_tenth() {
    let rec = Recorder::new();
    let mut h = running(gate_read("auto", |u| u.gate.corner = 1.0), &rec, WIDE);
    let frame = common::card(&h, "USAGE").frame;
    let r = h
        .query_all(By::new().role(Role::Slider))
        .find(|n| frame.contains(n.rect().center()))
        .expect("the slider")
        .rect();
    let at = eframe::egui::pos2(r.left() + r.width() * 0.4, r.center().y);
    h.hover_at(at);
    settle(&mut h);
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
    wait_for(&mut h, &rec, 1);
    assert_eq!(rec.calls(), [r#"gate-set {"corner":0.4}"#]);
}

#[test]
fn the_corner_slider_writes_once_when_slid_and_let_go() {
    use eframe::egui::{pos2, Event, PointerButton};
    let rec = Recorder::new();
    let mut h = running(gate_read("auto", |u| u.gate.corner = 1.0), &rec, WIDE);
    let frame = common::card(&h, "USAGE").frame;
    let r = h
        .query_all(By::new().role(Role::Slider))
        .find(|n| frame.contains(n.rect().center()))
        .expect("slider")
        .rect();
    let at = |f: f32| pos2(r.left() + r.width() * f, r.center().y);
    let button = |pos, pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Default::default(),
    };
    h.hover_at(at(0.9));
    settle(&mut h);
    h.event(button(at(0.9), true));
    h.step();
    for f in [0.8, 0.7, 0.6, 0.5, 0.4] {
        h.event(Event::PointerMoved(at(f)));
        h.step();
        assert!(
            rec.calls().is_empty(),
            "the slide wrote before it was let go: {:?}",
            rec.calls()
        );
    }
    h.event(Event::PointerMoved(at(0.3)));
    h.event(button(at(0.3), false));
    h.step();
    settle(&mut h);
    wait_for(&mut h, &rec, 1);
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(rec.calls().len(), 1, "{:?}", rec.calls());
}

#[test]
fn a_day_click_lights_that_day_only() {
    let rec = Recorder::new();
    let mut h = running(gate_read("auto", |_| {}), &rec, WIDE);
    step(&mut h, "Free from Wed", 0);
    wait_for(&mut h, &rec, 1);
    assert_eq!(rec.calls(), [r#"gate-set {"free_day":3}"#]);
    let lit: Vec<_> = h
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
    assert_eq!(lit, ["Free from Wed"]);
}

#[test]
fn picking_an_hour_saves_it() {
    let rec = Recorder::new();
    let mut h = running(gate_read("auto", |_| {}), &rec, WIDE);
    common::choose(&mut h, "no limit at", "09:00");
    wait_for(&mut h, &rec, 1);
    assert_eq!(rec.calls(), [r#"gate-set {"free_hour":9}"#]);
}

#[test]
fn a_typed_number_is_kept_with_enter_and_dropped_with_escape() {
    use eframe::egui::Key;
    let rec = Recorder::new();
    let mut h = running(gate_read("workdays", |_| {}), &rec, WIDE);
    type_in(&mut h, "12", Key::Escape);
    std::thread::sleep(Duration::from_millis(100));
    assert!(rec.calls().is_empty(), "Escape wrote: {:?}", rec.calls());
    type_in(&mut h, "12", Key::Enter);
    wait_for(&mut h, &rec, 1);
    assert_eq!(rec.calls(), [r#"gate-set {"keep_day":12}"#]);
    type_in(&mut h, "99", Key::Enter);
    wait_for(&mut h, &rec, 2);
    assert_eq!(
        rec.calls()[1],
        r#"gate-set {"keep_day":20}"#,
        "a number over the top"
    );
}

#[test]
fn a_box_press_shows_at_once_and_a_failed_one_puts_the_number_back() {
    let rec = Recorder::new();
    rec.takes(Duration::from_secs(4)); // far longer than a loaded Mac's frames, or the failure comes before the look
    rec.answers(Err("it broke"));
    let mut h = running(gate_read("workdays", |_| {}), &rec, WIDE);
    step(&mut h, "Kept for each work day left up", 0);
    assert_eq!(
        common::usage_of(&h.state().read).gate.keep_day,
        9.0,
        "the press is not shown at once"
    );
    wait_for(&mut h, &rec, 1);
    let end = std::time::Instant::now() + Duration::from_secs(30); // the failed answer comes when the 4 s call ends
    loop {
        settle(&mut h);
        if common::usage_of(&h.state().read).gate.keep_day == 8.0 || std::time::Instant::now() > end
        {
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(
        common::usage_of(&h.state().read).gate.keep_day,
        8.0,
        "the old number did not come back"
    );
    fold(&mut h, "Notifications");
    h.get_by_label("keep_day: 9 failed: it broke");
}

#[test]
fn a_read_within_the_hold_does_not_move_the_box_back() {
    let rec = Recorder::new();
    let mut h = running(gate_read("workdays", |_| {}), &rec, WIDE);
    step(&mut h, "Kept for each work day left up", 0);
    h.state_mut().reading(Ok(read())); // a read that began before the press
    settle(&mut h);
    assert_eq!(
        common::usage_of(&h.state().read).gate.keep_day,
        9.0,
        "the read moved the box back"
    );
}

#[test]
fn drawing_the_boxes_writes_nothing_even_for_a_number_outside_its_range() {
    // the gap may not pass the points: a read with gap 5 and points 3 is drawn as it is, with no call
    let rec = Recorder::new();
    let h = running(
        gate_read("calendar", |u| (u.gate.points, u.gate.gap) = (3.0, 5.0)),
        &rec,
        WIDE,
    );
    std::thread::sleep(Duration::from_millis(200));
    assert!(rec.calls().is_empty(), "drawing wrote: {:?}", rec.calls());
    drop(h);
}

#[test]
fn a_read_after_a_slow_command_still_keeps_the_pressed_number() {
    let rec = Recorder::new();
    rec.takes(Duration::from_millis(1800));
    let mut h = running(gate_read("workdays", |_| {}), &rec, WIDE);
    step(&mut h, "Kept for each work day left up", 0);
    std::thread::sleep(Duration::from_millis(1700)); // longer than the hold, the command still runs
    h.state_mut().reading(Ok(read()));
    settle(&mut h);
    assert_eq!(
        common::usage_of(&h.state().read).gate.keep_day,
        9.0,
        "a read moved the box back while its command ran"
    );
}

#[test]
fn pause_here_on_a_tools_row_marks_it_and_remove_pause_takes_it_away() {
    let rec = Recorder::new();
    let r = read();
    let queued = &next(&r, "tools", 1); // the first is the one in flight too
    let mut h = running(r.clone(), &rec, WIDE);
    fold(&mut h, "Tools");
    tall(&mut h);
    // the title is in the In flight card too: the queue's row is the last
    h.query_all(By::new().label_contains(&first(&next(&r, "tools", 0))))
        .last()
        .unwrap()
        .click_secondary();
    settle(&mut h);
    settle(&mut h);
    assert!(
        h.query_all(By::new().label("Pause here").role(Role::Button))
            .next()
            .is_none(),
        "the building row opens no menu"
    );
    right_click(&mut h, &first(queued));
    click(&mut h, "Pause here", 0);
    wait_for(&mut h, &rec, 1);
    assert_eq!(
        rec.calls(),
        [format!("pause-at tools {}", title(&queued["title"]))]
    );

    let mut r = read();
    set_here(&mut r, "tools", &title(&queued["title"]));
    let rec = Recorder::new();
    let mut h = running(r, &rec, WIDE);
    fold(&mut h, "Tools");
    tall(&mut h);
    right_click(&mut h, &first(queued));
    click(&mut h, "Unpause", 0);
    wait_for(&mut h, &rec, 1);
    assert_eq!(rec.calls(), ["pause-at tools"]);
}

#[test]
fn clear_on_a_finished_error_and_none_on_an_unfinished_one() {
    let rec = Recorder::new();
    let mut r = read();
    common::errors(&mut r, |e| {
        e.rows
            .iter_mut()
            .enumerate()
            .for_each(|(i, x)| x.status = if i == 0 { Status::Done } else { Status::Queued })
    });
    let rows = common::errors_of(&r).unwrap().rows;
    let (id, shown, open) = (
        rows[0].id.clone(),
        rows[0].message.clone(),
        rows[1].message.clone(),
    );
    let mut h = running(r.clone(), &rec, WIDE);
    fold(&mut h, "Errors");
    tall(&mut h);
    hover(&mut h, &first(&json!({"title": shown})));
    click_in(&mut h, "ERRORS", "Clear");
    wait_for(&mut h, &rec, 1);
    assert_eq!(rec.calls(), [format!("errorwatch --clear-shown {id}")]);
    hover(&mut h, &first(&json!({"title": open})));
    assert!(
        h.query_all(By::new().label("Clear").role(Role::Button))
            .next()
            .is_none(),
        "an unfinished error has none"
    );
}

/// Opens the row with `row` in its words and presses its link called `link`
fn open_link(h: &mut common::H, row: &str, link: &str) {
    h.get_by_label_contains(row).click();
    settle(h);
    if h.query_all(By::new().label(link).role(Role::Link))
        .next()
        .is_none()
    {
        h.get_by_label_contains(row).click(); // the first click only selected its table
        settle(h);
    }
    h.query_all(By::new().label(link).role(Role::Link))
        .next()
        .unwrap_or_else(|| panic!("no {link} link"))
        .click();
    h.step();
}

#[test]
fn each_link_opens_its_page() {
    let mut r = read();
    let web = "https://github.example.com/You/pr-watch".to_string();
    let shipped = common::released_of(&r).rows;
    let sha = shipped[0].sha.clone();
    common::item(&mut r, "tools", |f| {
        (f.pushed, f.commit) = (Some("abc1234".into()), "abc1234".into())
    });
    common::queue(&mut r, "tools", |q| {
        q.rows[1].spec = "/x/specs/a b.md".into()
    });
    let queued = first(&next(&r, "tools", 1));
    let mut board = prw_dev::Board::new(r.clone());
    board.web = web.clone();
    let mut h = common::drawn_from(board, WIDE);
    fold(&mut h, "Tools");
    fold(&mut h, "Errors");
    tall(&mut h);
    open_link(
        &mut h,
        &first(&json!({"title": shipped[0].titles[0]})),
        "Its commit page",
    );
    assert_eq!(opened_urls(&h), [format!("{web}/commit/{sha}")]);
    let app = shipped
        .iter()
        .find(|x| x.made == Made::PrWatch)
        .expect("a release of PR Watch");
    open_link(
        &mut h,
        &first(&json!({"title": app.titles[0]})),
        "Its release page",
    );
    assert_eq!(opened_urls(&h), [format!("{web}/releases/tag/{}", app.tag)]);
    open_link(&mut h, &queued, "Its spec");
    assert_eq!(opened_urls(&h), ["file:///x/specs/a%20b.md"]);
    let error = common::errors_of(&r).unwrap().rows.remove(0);
    open_link(
        &mut h,
        &first(&json!({"title": error.message})),
        "Its record",
    );
    assert_eq!(opened_urls(&h), [error.link]);
    h.get_by_label("abc1234").click();
    h.step();
    assert_eq!(opened_urls(&h), [format!("{web}/commit/abc1234")]);
}

#[test]
fn both_by_size_rows_show_and_a_pick_writes_one_cell() {
    let rec = Recorder::new();
    let mut h = running(read(), &rec, WIDE);
    fold(&mut h, "Settings");
    assert!(h.query_by_label("by size plan s").is_some());
    choose(&mut h, "by size build xl", "max");
    wait_for(&mut h, &rec, 1);
    assert_eq!(rec.calls(), ["set-setting by-size build XL max"]);
}

#[test]
fn the_by_size_hover_says_the_saved_values() {
    let mut r = read();
    set(&mut r, |s| {
        s.lanes.get_mut("tools").unwrap().build.effort = Ok("by-size".into())
    });
    let mut h = running(r.clone(), &Recorder::new(), WIDE);
    fold(&mut h, "Settings");
    assert_eq!(
        hover_of(&h, "tools build effort").as_deref(),
        Some("By size: medium effort for S and M items, high for L, xhigh for XL. Set it under the table.")
    );
    set(&mut r, |s| {
        s.by_size
            .build
            .values_mut()
            .for_each(|e| *e = Ok("high".into()))
    });
    let mut h = running(r, &Recorder::new(), WIDE);
    fold(&mut h, "Settings");
    let said = hover_of(&h, "tools build effort").unwrap();
    assert!(said.contains("high effort for every item size"), "{said}");
}

/// Hovers the `nth` button called `name` (in the card `key` when given) and says whether `text` is painted once
fn says(h: &mut common::H, key: Option<&str>, name: &str, text: &str) {
    let frame = key.map(|k| common::card(h, k).frame);
    let at = h
        .query_all(By::new().label(name).role(Role::Button))
        .find(|n| frame.is_none_or(|f| f.contains(n.rect().center())))
        .unwrap_or_else(|| panic!("no {name} button"))
        .rect()
        .center();
    h.hover_at(at);
    h.run_steps(8);
    let shown = texts_and_dots(h)
        .0
        .iter()
        .filter(|t| t.words == text)
        .count();
    assert_eq!(shown, 1, "{name} on hover shows {text:?}");
}

/// The maintainer, 2026-10-30: "I want tooltips on vague buttons": each says what it does when the pointer is on it
#[test]
fn vague_buttons_say_what_they_do() {
    let mut r = read();
    r["later"] = json!({"tools": {"rows": [{"title": "A later card", "day": "10-22 23:24", "valuable": "kept", "id": "later-card"}]}});
    common::errors(&mut r, |e| e.rows[0].status = Status::Done);
    r["sessions"]["cleanup"] = json!([{"pid": "14245", "sid": "dd289773", "name": "a"}]); // its tip shows only while it is on
    let mut h = running(r.clone(), &Recorder::new(), WIDE);
    says(
        &mut h,
        None,
        "Stop all",
        "Ends every runner: now, or after the items they are on. Pause keeps their place instead.",
    );
    says(&mut h, None, "Clean up", "Ends your pr-watch sessions that sit idle and were not named by hand. It asks first, naming them; never a busy one, one you named, or pr-watch-dev.");
    says(
        &mut h,
        Some("TESTS"),
        "Log",
        "Shows the tests job's log of this release.",
    );
    says(
        &mut h,
        Some("FEATURES DONE"),
        "Mark all seen",
        "Empties this lane's Done. What finishes after this shows again.",
    );
    fold(&mut h, "Sessions");
    tall(&mut h);
    says(
        &mut h,
        Some("SESSIONS"),
        "Log",
        "Shows the runners' last log lines under this card.",
    );
    fold(&mut h, "Tools");
    tall(&mut h);
    says(
        &mut h,
        Some("TOOLS IN FLIGHT"),
        "Build",
        "Shows the session's steps under this card.",
    );
    fold(&mut h, "Later");
    tall(&mut h);
    hover(&mut h, "A later card");
    says(
        &mut h,
        Some("TOOLS LATER"),
        "Queue it",
        "Back into its lane's queue, as newly queued.",
    );
    fold(&mut h, "Errors");
    tall(&mut h);
    says(
        &mut h,
        Some("ERRORS"),
        "Clear done",
        "Takes the errors marked done off this list.",
    );
    right_click(&mut h, &first(&next(&r, "queue", 0)));
    says(
        &mut h,
        None,
        "VIP",
        "Builds first in its lane, past the Bugs wait. The usage gate and a pause still hold it.",
    );
    says(
        &mut h,
        None,
        "Pause here",
        "The runner stops before this item; the items above it still build.",
    );
    set_stop(&mut r, How::Now);
    let mut h = running(r, &Recorder::new(), WIDE);
    says(&mut h, None, "Start all", "Starts every loop that does not run: the five runners, the tests job, the watchdog, and the health and errors loops.");
}
