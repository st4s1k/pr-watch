use crate::common;
use common::saved;
use common::Tools;
use prw_dev::reader::holds::{self, By, Holds, How};
use prw_dev::reader::{stuck, Kept};
use serde_json::json;

fn read_in(t: &Tools) -> Holds {
    holds::read(&mut Kept::default(), &t.path().join("state"))
}

fn at(stamp: &str) -> String {
    stamp.to_string()
}

#[test]
fn a_paused_entry_that_is_no_time_is_red() {
    let t = Tools::new("holds-bad");
    t.file(
        "state/holds.json",
        r#"{"paused": {"bugs": "yesterday-ish", "tools": "2026-10-30T05:30:00"}}"#,
    );
    let h = read_in(&t);
    let why = h.lanes["bugs"].clone().unwrap_err();
    assert!(why.starts_with("state/holds.json"), "{why}");
    assert!(why.contains("\"yesterday-ish\""), "{why}");
    assert_eq!(h.lanes["tools"], Ok(at("10-30 05:30")));
}

#[test]
fn the_files_of_before_hold_nothing() {
    let t = Tools::new("holds-old-files");
    t.file("state/holds.json", "{}");
    t.file("state/PAUSED", "2026-10-30T05:30:00\n");
    t.file("state/STOP-bugs", "");
    t.file("state/.off-pr-watch-errors", "");
    let h = read_in(&t);
    assert_eq!(h.pause, None, "nothing paused on top");
    assert!(h.lanes.is_empty(), "no lane paused: {:?}", h.lanes);
    assert!(h.stops.is_empty(), "nothing stopped: {:?}", h.stops);
    assert!(h.stop_by_you.is_empty(), "{:?}", h.stop_by_you);
    assert!(h.off.is_empty(), "nothing off: {:?}", h.off);
}

#[test]
fn a_holds_json_that_is_no_json_is_red_not_nothing_paused() {
    let t = Tools::new("holds-nojson");
    t.file("state/holds.json", "{ bad");
    let h = read_in(&t);
    assert!(
        h.lanes.is_empty() && h.bad[0].starts_with("state/holds.json does not parse"),
        "{:?}",
        h.bad
    );
    assert!(h.unread()[0].starts_with("Runners: state/holds.json"));
    t.file("state/holds.json", r#"{"paused": {"bugs": 5}}"#);
    assert!(read_in(&t).bad[0].contains("bugs 5"));
}

#[test]
fn a_health_json_older_than_5_min_pauses_nothing() {
    let t = Tools::new("holds-health");
    let stamp = |ago: i64| {
        let at = jiff::Timestamp::now() - jiff::SignedDuration::from_secs(ago);
        at.to_zoned(jiff::tz::TimeZone::system())
            .strftime("%Y-%m-%dT%H:%M:%S")
            .to_string()
    };
    let red = |ago| {
        json!({"green": false, "at": stamp(ago), "failing": ["GitHub"], "red_since": "2026-10-30T06:10:00"}).to_string()
    };
    t.file("state/health.json", &red(900));
    assert_eq!(read_in(&t).pause, None);
    t.file("state/health.json", &red(10));
    let pause = read_in(&t).pause.expect("a red check pauses");
    assert_eq!(
        (pause.by, pause.since, pause.waiting_for),
        (By::Network, Ok(at("06:10")), vec!["GitHub".to_string()])
    );
}

#[test]
fn a_jobs_pause_reads_by_its_job_key() {
    let t = Tools::new("holds-jobs");
    t.file(
        "state/holds.json",
        r#"{"paused": {"errors": "2026-10-30T05:30:00", "groom": "soon"}}"#,
    );
    let h = read_in(&t);
    assert_eq!(
        h.jobs["triage"],
        Ok(at("10-30 05:30")),
        "the errors hold is the triage's row"
    );
    assert!(h.lanes.is_empty(), "a job is no runner: {:?}", h.lanes);
    assert_eq!(h.job_paused("triage"), Some(&Ok(at("10-30 05:30"))));
    assert_eq!(h.job_paused("doctor"), None);
    assert!(
        h.unread().iter().any(|why| why.contains("\"soon\"")),
        "a job's time it cannot read is red: {:?}",
        h.unread()
    );
    t.file(
        "state/holds.json",
        r#"{"paused": {"all": "2026-10-30T06:00:00", "groom": "2026-10-30T05:30:00"}}"#,
    );
    let h = read_in(&t);
    assert_eq!(
        h.job_paused("doctor"),
        Some(&Ok(at("10-30 06:00"))),
        "the top Pause holds every job"
    );
    assert_eq!(
        h.job_paused("groom"),
        Some(&Ok(at("10-30 05:30"))),
        "its own time first"
    );
}

#[test]
fn the_stop_reads_its_first_waits_and_ended_lines() {
    let t = Tools::new("holds-stop");
    assert_eq!(read_in(&t).stop, None);
    t.file(
        "state/STOPPED",
        "2026-10-30T06:17 after\nwaits: bugs\nwaits: the tests job\n",
    );
    let stop = read_in(&t).stop.unwrap();
    assert_eq!(
        (
            stop.how,
            stop.since.as_str(),
            stop.waits.as_str(),
            stop.ended.as_str()
        ),
        (How::After, "06:17", "the tests job", "")
    );
    t.file(
        "state/STOPPED",
        "2026-10-30T06:17 now\nended 2026-10-30T06:30\n",
    );
    let stop = read_in(&t).stop.unwrap();
    assert_eq!(
        (stop.how, stop.waits.as_str(), stop.ended.as_str()),
        (How::Now, "", "06:30")
    );
}

#[test]
fn pause_resume_and_pause_here_show_at_once() {
    use prw_dev::{cmd, Board, Recorder};
    use std::sync::Arc;
    let mut r = saved();
    let mut held = Holds::default();
    held.lanes.insert("tools".into(), Ok(at("08:15")));
    held.pause = Some(holds::Pause {
        by: By::You,
        since: Ok(at("09:00")),
        waiting_for: vec![],
        why: String::new(),
    });
    r["holds"] = json!(held);
    let rec = Recorder::new();
    let mut b = Board::running(r, Arc::new(rec.clone()));
    let lanes = |b: &Board| b.snap.holds.as_ref().clone();
    b.press("resume tools", cmd(&["resume", "tools"]));
    let h = lanes(&b);
    assert!(h.pause.is_none(), "the top Pause ends");
    assert!(!h.lanes.contains_key("tools"), "tools runs again");
    assert_eq!(
        h.lanes.keys().collect::<Vec<_>>(),
        ["bugs", "queue", "refactor", "testfix"],
        "the other four keep the top Pause's time"
    );
    b.press("pause-at", cmd(&["pause-at", "bugs", "A title"]));
    assert_eq!(lanes(&b).here["bugs"], "A title");
    b.press("unpause-at", cmd(&["pause-at", "bugs"]));
    assert!(!lanes(&b).here.contains_key("bugs"));
}

#[test]
fn a_lane_or_the_watchdog_you_switched_off_is_in_off_by_holds_json() {
    let t = Tools::new("holds-off");
    t.file("state/holds.json", r#"{"waiting": {"suite": "switched off: start turns it on", "bugs": "Build waits for room", "watchdog": "switched off: start turns it on"}}"#);
    assert_eq!(
        read_in(&t).off,
        ["suite", "watchdog"],
        "another wait is no switch"
    );
    let none = Tools::new("holds-off-none");
    assert_eq!(read_in(&none).off, Vec::<String>::new());
}

#[test]
fn only_the_bugs_queues_first_row_past_its_list_carries_the_release_mark() {
    let t = Tools::new("holds-release-mark");
    t.file("state/lane-bugs.json", r#"{"freeze": ["a"]}"#);
    t.file("state/lane-refactor.json", r#"{"freeze": ["a"]}"#);
    let h = read_in(&t);
    assert_eq!(h.left_out("bugs", &["a", "b"]), Some(1));
    assert_eq!(h.left_out("refactor", &["a", "b"]), None);
}

#[test]
fn paused_and_here_reasons_and_old_bare_time() {
    let t = Tools::new("holds-reasons");
    t.file(
        "state/holds.json",
        r#"{"paused": {"bugs": "2026-10-30T05:30:00", "tools": {"at": "2026-10-30T06:00:00", "why": "usage"}, "all": {"at": "2026-10-30T07:00:00", "why": "a restart on new code"}}}"#,
    );
    t.file(
        "state/lane-bugs.json",
        r#"{"pause-here": {"at": "bug-item", "why": "usage"}}"#,
    );
    t.file("state/lane-tools.json", r#"{"pause-here": "tool-item"}"#);
    let h = read_in(&t);
    assert_eq!(h.lanes["bugs"], Ok(at("10-30 05:30")));
    assert_eq!(h.why_by_you("bugs"), "");
    assert_eq!(h.lanes["tools"], Ok(at("10-30 06:00")));
    assert_eq!(h.why_by_you("tools"), "usage");
    assert_eq!(h.why_by_you("queue"), "a restart on new code");
    assert_eq!(h.here["bugs"], "bug-item");
    assert_eq!(h.here_why("bugs"), "usage");
    assert_eq!(h.here["tools"], "tool-item");
    assert_eq!(h.here_why("tools"), "");
}

#[test]
fn the_watchdogs_pause_holds_every_lane_and_is_not_said_as_yours() {
    let t = Tools::new("holds-crowded");
    t.file(
        "state/holds.json",
        r#"{"paused": {"all": {"at": "2026-10-30T05:30:00", "why": "process count high"}}}"#,
    );
    let h = read_in(&t);
    assert_eq!(h.pause.as_ref().map(|p| p.by), Some(By::Watchdog));
    assert!(h.by_you("bugs").is_some());
    assert_eq!(h.who("bugs"), "the watchdog");
    assert!(h
        .paused_line()
        .is_some_and(|line| line.contains("paused by the watchdog")));
    let row = stuck::crowded(&h).expect("the board raises it");
    assert_eq!(row.since, "10-30 05:30");
    assert!(row.what.starts_with("process count high"), "{}", row.what);
    t.file(
        "state/holds.json",
        r#"{"paused": {"all": {"at": "2026-10-30T05:30:00", "why": "mine"}}}"#,
    );
    let mine = read_in(&t);
    assert_eq!(mine.who("bugs"), "you");
    assert!(stuck::crowded(&mine).is_none());
}

#[test]
fn control_holds_read_and_bars_cover_missing_empty_paused_and_broken_files() {
    use prw_dev::control::holds::Holds as ControlHolds;
    use std::fs;

    enum Input {
        Missing,
        Bytes(&'static [u8]),
    }

    let cases: &[(&str, Input, &str, bool, Option<&str>)] = &[
        ("missing", Input::Missing, "bugs", true, None),
        ("empty", Input::Bytes(b"  \n"), "bugs", true, None),
        (
            "paused own id",
            Input::Bytes(br#"{"paused":{"bugs":"2026-12-22T05:00:00"}}"#),
            "bugs",
            true,
            Some("paused by you"),
        ),
        (
            "paused all",
            Input::Bytes(br#"{"paused":{"all":"2026-12-22T05:00:00"}}"#),
            "bugs",
            true,
            Some("paused by you"),
        ),
        (
            "paused all does not bar optimizer",
            Input::Bytes(br#"{"paused":{"all":"2026-12-22T05:00:00"}}"#),
            "optimizer",
            true,
            None,
        ),
        (
            "paused all does not bar finder",
            Input::Bytes(br#"{"paused":{"all":"2026-12-22T05:00:00"}}"#),
            "finder",
            true,
            None,
        ),
        (
            "paused another id",
            Input::Bytes(br#"{"paused":{"tools":"2026-12-22T05:00:00"}}"#),
            "bugs",
            true,
            None,
        ),
        (
            "cut json",
            Input::Bytes(b"{ cut"),
            "bugs",
            false,
            Some("state/holds.json does not parse"),
        ),
        (
            "array not object",
            Input::Bytes(b"[]"),
            "bugs",
            false,
            Some("state/holds.json does not parse"),
        ),
        (
            "not utf-8",
            Input::Bytes(&[0xff, 0xfe, 0x00]),
            "bugs",
            false,
            Some("state/holds.json"),
        ),
    ];

    for (i, (label, input, id, ok, expected_bar)) in cases.iter().enumerate() {
        let t = Tools::new(&format!("control-holds-{i}"));
        let state = t.path().join("state");
        fs::create_dir_all(&state).unwrap();
        if let Input::Bytes(bytes) = input {
            fs::write(state.join("holds.json"), bytes).unwrap();
        }
        let read = ControlHolds::read(&state);
        assert_eq!(read.is_ok(), *ok, "{label}: {read:?}");
        if let Err(err) = &read {
            let msg = err.to_string();
            assert!(msg.contains("state/holds.json"), "{label}: {msg}");
            assert!(msg.contains("fix or delete it"), "{label}: {msg}");
        }
        let bar = ControlHolds::bars(&state, id);
        match expected_bar {
            None => assert_eq!(bar, None, "{label}"),
            Some(part) => {
                let got = bar.unwrap_or_else(|| panic!("{label}: expected bar containing {part}"));
                assert!(got.contains(part), "{label}: {got}");
            }
        }
    }
}

#[test]
fn looping_jobs_treat_a_broken_holds_file_as_paused() {
    use prw_dev::cmds::groomrun::{self, GroomWorld};
    use prw_dev::cmds::optimizer::{self, engine::OptimizerWorld};
    use prw_dev::cmds::refactorfind::{self, FinderWorld};
    use prw_dev::errors::world::Real as ErrorsReal;
    use prw_dev::errors::ErrorsWorld;
    use prw_dev::testsjob::world::Real as TestsReal;
    use prw_dev::testsjob::TestsWorld;
    use std::fs;

    let t = Tools::new("jobs-broken-holds");
    let tools = t.path();
    let state = tools.join("state");
    fs::create_dir_all(&state).unwrap();

    for (label, bytes) in [
        ("cut json", b"{ cut".as_slice()),
        ("not utf-8", &[0xff, 0xfe, 0x00]),
    ] {
        fs::write(state.join("holds.json"), bytes).unwrap();
        assert!(ErrorsReal::at(tools).paused(), "{label}: errors");
        assert!(TestsReal::at(tools).paused(), "{label}: tests");
        assert!(groomrun::real(tools, "all").paused(), "{label}: groom");
        assert!(optimizer::Real::at(tools).paused(), "{label}: optimizer");
        assert!(refactorfind::real(tools).paused(), "{label}: finder");
    }

    fs::write(state.join("holds.json"), "{}").unwrap();
    assert!(!ErrorsReal::at(tools).paused());
    assert!(!TestsReal::at(tools).paused());
    assert!(!groomrun::real(tools, "all").paused());
    assert!(!optimizer::Real::at(tools).paused());
    assert!(!refactorfind::real(tools).paused());
}

#[test]
fn an_unreadable_holds_or_stopped_file_is_red_not_empty() {
    let t = Tools::new("holds-unread-bytes");
    let state = t.path().join("state");
    std::fs::create_dir_all(&state).unwrap();
    let empty = read_in(&t);
    assert!(empty.bad.is_empty() && empty.stop.is_none());

    for (file, want) in [
        ("holds.json", "state/holds.json cannot be read"),
        ("STOPPED", "state/STOPPED cannot be read"),
    ] {
        let path = state.join(file);
        std::fs::write(&path, [0xff, 0xfe]).unwrap();
        let h = read_in(&t);
        assert!(h.bad.iter().any(|b| b == want), "{file}: {:?}", h.bad);
        assert!(
            h.unread().iter().any(|u| u == &format!("Runners: {want}")),
            "{file}: {:?}",
            h.unread()
        );
        std::fs::remove_file(&path).unwrap();
    }
}
