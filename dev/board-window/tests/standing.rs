use crate::common;
use common::{at, commit_files, item_of, tag_head, Lanes, Tools, LOOPS};
use jiff::tz::TimeZone;
use jiff::Timestamp;
use prw_dev::control::health::{AgyTelemetry, Facts};
use prw_dev::control::holds::Holds;
use prw_dev::control::serving::Serving;
use prw_dev::live;
use prw_dev::reader::flight::By;
use prw_dev::reader::hang::{self, Note, Usual};
use prw_dev::reader::procs::ps_lines;
use prw_dev::reader::stages::StageName;
use prw_dev::reader::{tools, Kept};
use prw_dev::standing::{
    self, CheckKind, Stage, Standing, Stop, ToolsMeta, Verdict, WaitWhy, SCHEMA_VERSION,
};
use prw_dev::watchdog::lane::Lane;
use prw_dev::watchdog::look::{Look, TheirLocks};
use prw_dev::watchdog::stuck::Stuck;
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fs;
use std::path::PathBuf;

fn dir(name: &str) -> PathBuf {
    let p = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("standing-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&p);
    fs::create_dir_all(&p).unwrap();
    p
}

#[test]
fn writer_roundtrip_and_atomic_temp_rename_leave_no_tmp() {
    let root = dir("roundtrip");
    let path = root.join("state/standing-queue.json");
    let now = at("2026-12-18 10:00").as_second();
    let mut s = Standing::new("queue", "queue", Stage::Build, now);
    s.item = "The item.".to_string();
    s.set_check(CheckKind::Cargo, now + 5);
    s.set_wait(WaitWhy::CargoSlot, Some(now + 65), now + 10);
    s.write(&path).unwrap();

    let read = Standing::read(&path).expect("written standing parses");
    assert_eq!(read, s);
    let names: Vec<String> = fs::read_dir(path.parent().unwrap())
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    assert_eq!(names, ["standing-queue.json"]);
}

#[test]
fn killed_runner_with_dead_pid_is_stopped_and_restart_overwrites() {
    let root = dir("killed");
    let path = root.join("standing-bugs.json");
    let t0 = at("2026-12-18 09:00");
    let now = at("2026-12-18 12:00");
    let mut s = Standing::new("bugs", "bugs", Stage::Build, t0.as_second());
    s.item = "Fix the bug.".to_string();
    s.pid = 999_999;
    s.write(&path).unwrap();

    let dead = Standing::read(&path).unwrap();
    assert_eq!(
        dead.judge(&Usual::default(), &[], None, false, now),
        Verdict::Stopped
    );

    let restarted = Standing::new("bugs", "bugs", Stage::Idle, now.as_second());
    restarted.write(&path).unwrap();
    let live_s = Standing::read(&path).unwrap();
    assert_eq!(live_s.pid, i32::try_from(std::process::id()).unwrap());
    assert_eq!(
        live_s.judge(&Usual::default(), &[], None, true, now),
        Verdict::Runs
    );
}

#[test]
fn two_workers_write_two_independent_files() {
    let root = dir("workers");
    let now = at("2026-12-18 10:00").as_second();
    let f1 = root.join(Standing::worker_file(&Standing::worker_for("bugs", 1)));
    let f2 = root.join(Standing::worker_file(&Standing::worker_for("bugs", 2)));
    assert_ne!(f1, f2);
    let mut s1 = Standing::new("bugs", "bugs", Stage::Build, now);
    s1.item = "First.".to_string();
    s1.write(&f1).unwrap();
    let mut s2 = Standing::new("bugs", "bugs2", Stage::Check, now);
    s2.item = "Second.".to_string();
    s2.write(&f2).unwrap();
    assert_eq!(Standing::read(&f1).unwrap().item, "First.");
    assert_eq!(Standing::read(&f2).unwrap().item, "Second.");
}

#[test]
fn unknown_version_or_bad_json_returns_none_without_panic() {
    let newer = serde_json::json!({
        "version": SCHEMA_VERSION + 98,
        "lane": "queue",
        "worker": "queue",
        "item": "Future.",
        "stage": "telekinesis",
        "since": 1700000000,
        "pid": 1,
        "at": 1700000000
    })
    .to_string();
    assert!(Standing::parse(&newer).is_none());
    assert!(Standing::parse("{ broken json").is_none());
    assert!(Standing::usable(None, Some(Timestamp::now())).is_none());
}

#[test]
fn live_wakes_on_standing_files_and_skips_standing_tmp_files() {
    assert!(live::wakes(&[PathBuf::from("state/standing-queue.json")]));
    assert!(live::wakes(&[PathBuf::from(
        "state/standing-queue-ship.json"
    )]));
    assert!(live::wakes(&[PathBuf::from("state/standing-tools.json")]));
    assert!(live::its_own(&PathBuf::from(
        "state/.standing-queue.123.0.tmp"
    )));
    assert!(!live::wakes(&[PathBuf::from(
        "state/.standing-queue.123.0.tmp"
    )]));
}

#[test]
fn tools_flight_folds_into_standing_tools_with_dead_pid_and_legacy_fallback() {
    let t = Tools::new("standing-tools-fold");
    let state = t.path().join("state");
    let now = at("2026-12-18 10:00").as_second();

    let mut dead_build = Standing::new("tools", "tools", Stage::Build, now);
    dead_build.item = "Old dead build.".to_string();
    dead_build.pid = 999_999;
    dead_build.tools = Some(ToolsMeta {
        by: "runner".to_string(),
        ..ToolsMeta::default()
    });
    dead_build
        .write(&state.join("standing-tools.json"))
        .unwrap();
    assert_eq!(
        tools::record_for(&mut Kept::default(), &state, 1).unwrap(),
        None
    );

    let mut dead_live = Standing::new("tools", "tools", Stage::Live, now);
    dead_live.item = "Waiting live.".to_string();
    dead_live.pid = 999_999;
    dead_live.tools = Some(ToolsMeta {
        by: "runner".to_string(),
        note: "live in the clone".to_string(),
        ..ToolsMeta::default()
    });
    dead_live.write(&state.join("standing-tools.json")).unwrap();
    let live_rec = tools::record_for(&mut Kept::default(), &state, 1)
        .unwrap()
        .expect("live stays visible even if runner exited");
    assert_eq!(live_rec.stage, StageName::Live);
    assert_eq!(live_rec.by, By::Runner);

    fs::remove_file(state.join("standing-tools.json")).unwrap();
    t.file(
        "state/tools-flight.json",
        r#"{"item": "Legacy.", "stage": "check"}"#,
    );
    let legacy = tools::record_for(&mut Kept::default(), &state, 1)
        .unwrap()
        .expect("falls back to legacy tools-flight.json");
    assert_eq!(legacy.item, "Legacy");
    assert_eq!(legacy.stage, StageName::Check);

    let mut stopped = Standing::new("tools", "tools", Stage::Build, now);
    stopped.item = "Stopped.".to_string();
    stopped.set_stop(Stop::ByYou, now);
    stopped.write(&state.join("standing-tools.json")).unwrap();
    assert_eq!(
        tools::record_for(&mut Kept::default(), &state, 1).unwrap(),
        None
    );
}

#[test]
fn tools_flight_clear_resets_to_idle_and_keeps_standing_file() {
    let t = Tools::new("clear-keeps-file");
    let file = t.path().join("state/standing-tools.json");
    let f = file.display().to_string();
    assert_eq!(
        prw_dev::cmds::toolsflight::main(
            t.path(),
            &[
                "build".into(),
                "--item".into(),
                "Work.".into(),
                "--to".into(),
                f.clone()
            ]
        ),
        0
    );
    let mut owned = Standing::read(&file).unwrap();
    owned.pid = 77_777;
    owned.write(&file).unwrap();
    assert_eq!(
        prw_dev::cmds::toolsflight::main(t.path(), &["clear".into(), "--to".into(), f]),
        0
    );
    let cleared = Standing::read(&file).expect("clear keeps standing-tools.json");
    assert_eq!(cleared.stage, Stage::Idle);
    assert_eq!(cleared.item, "");
    assert_eq!(cleared.pid, 77_777);
    assert_eq!(cleared.tools, None);
    assert_eq!(
        tools::record_for(&mut Kept::default(), &t.path().join("state"), 1).unwrap(),
        None
    );
    standing::update_file(&file, |s, now| s.set_wait(WaitWhy::Paused, None, now));
    assert_eq!(
        Standing::read(&file).unwrap().waits.map(|w| w.why),
        Some(WaitWhy::Paused)
    );
}

#[test]
fn tools_flight_check_and_fix_stages() {
    let t = Tools::new("tools-check-fix");
    let file = t.path().join("state/standing-tools.json");
    let f = file.display().to_string();
    assert_eq!(
        prw_dev::cmds::toolsflight::main(
            t.path(),
            &[
                "build".into(),
                "--item".into(),
                "Check it.".into(),
                "--to".into(),
                f.clone()
            ]
        ),
        0
    );
    assert_eq!(
        prw_dev::cmds::toolsflight::main(
            t.path(),
            &[
                "check".into(),
                "--note".into(),
                "the runner's own check".into(),
                "--to".into(),
                f.clone()
            ]
        ),
        0
    );
    let checking = Standing::read(&file).unwrap();
    assert_eq!(checking.stage, Stage::Check);
    assert_eq!(checking.check_kind, Some(CheckKind::Cargo));

    for note in [
        "a fix session: fails tests",
        "a new part joins: a build session",
    ] {
        assert_eq!(
            prw_dev::cmds::toolsflight::main(
                t.path(),
                &[
                    "check".into(),
                    "--note".into(),
                    note.into(),
                    "--to".into(),
                    f.clone()
                ]
            ),
            0
        );
        let fixing = Standing::read(&file).unwrap();
        assert_eq!(fixing.stage, Stage::Fix, "{note}");
        assert_eq!(fixing.stage.session_label(), Some("fix"));
        assert_eq!(fixing.stage.tools_key(), "check");
        assert_eq!(
            tools::record_for(&mut Kept::default(), &t.path().join("state"), 1)
                .unwrap()
                .unwrap()
                .stage,
            StageName::Check
        );
    }
}

#[test]
fn plan_review_fix_stays_in_build_stage() {
    let s = Stage::from_plan_note("fixing the review's finds");
    assert_eq!(s, Stage::Build);
    assert_eq!(s.session_label(), Some("build"));
    assert_eq!(s.board_stage(), Some(StageName::Build));
}

#[test]
fn child_wait_and_tools_flight_preserve_owner_pid() {
    let t = Tools::new("preserve-pid");
    let file = t.path().join("state/standing-queue.json");
    let now = at("2026-12-18 10:00").as_second();
    let mut s = Standing::new("queue", "queue", Stage::Build, now);
    s.pid = 88_888;
    s.set_wait(WaitWhy::Room, None, now + 5);
    assert_eq!(s.pid, 88_888);
    s.clear_wait(now + 10);
    assert_eq!(s.pid, 88_888);
    s.set_stage(Stage::Check, "Item", now + 15);
    assert_eq!(s.pid, 88_888);
    s.set_check(CheckKind::Cargo, now + 20);
    assert_eq!(s.pid, 88_888);
    s.set_stop(Stop::Restart, now + 25);
    assert_eq!(s.pid, 88_888);
    s.write(&file).unwrap();

    let f = file.display().to_string();
    assert_eq!(
        prw_dev::cmds::toolsflight::main(
            t.path(),
            &[
                "build".into(),
                "--item".into(),
                "Item".into(),
                "--to".into(),
                f
            ]
        ),
        0
    );
    assert_eq!(Standing::read(&file).unwrap().pid, 88_888);
}

#[test]
fn judge_table_and_named_past_false_alarms() {
    let usual = Usual {
        plan: 5.0,
        build: 12.0,
        review: 5.0,
        check: 10.0,
        cargo: 15.0,
        tests: 10.0,
        push: 5.0,
        release: 5.0,
        fix: 10.0,
        suite: 45.0,
        triage: 10.0,
    };
    let t0 = at("2026-12-18 10:00");
    let now_short = at("2026-12-18 10:05");
    let now_long = at("2026-12-18 13:00");
    let all_stages = [
        Stage::Idle,
        Stage::Plan,
        Stage::Build,
        Stage::Review,
        Stage::Check,
        Stage::Tests,
        Stage::Push,
        Stage::Release,
        Stage::Merge,
        Stage::Live,
        Stage::Suite,
        Stage::Triage,
        Stage::HealthCheck,
        Stage::Fix,
        Stage::Rebase,
    ];
    for stage in all_stages {
        let mut s = Standing::new("queue", "queue", stage, t0.as_second());
        s.pid = 42;
        assert_eq!(
            s.judge(&usual, &[], None, true, now_short),
            Verdict::Runs,
            "{stage:?} under usual"
        );
        let expected_long = matches!(stage, Stage::Idle | Stage::Live);
        let v = s.judge(&usual, &[], None, true, now_long);
        assert_eq!(
            v == Verdict::Runs,
            expected_long,
            "{stage:?} over 3x usual: {v:?}"
        );
        assert_eq!(
            s.judge(&usual, &[], None, false, now_short),
            Verdict::Stopped,
            "{stage:?} dead pid"
        );
        let asleep_pair = [
            Note {
                at: t0.as_second(),
                slept: 0,
            },
            Note {
                at: at("2026-12-18 12:55").as_second(),
                slept: 178 * 60,
            },
        ];
        assert_eq!(
            s.judge(&usual, &asleep_pair, None, true, now_long),
            Verdict::Runs,
            "{stage:?} mostly asleep"
        );
    }

    let all_waits = [
        WaitWhy::Off,
        WaitWhy::RestingKey,
        WaitWhy::PoolEmpty,
        WaitWhy::CreditUsedUp,
        WaitWhy::WeekFull,
        WaitWhy::Gate,
        WaitWhy::PinnedOff,
        WaitWhy::Room,
        WaitWhy::Lock,
        WaitWhy::CargoSlot,
        WaitWhy::MergeTrain,
        WaitWhy::LinuxCi,
        WaitWhy::ThreeSystems,
        WaitWhy::TestsJob,
        WaitWhy::PushRetry,
        WaitWhy::Paused,
        WaitWhy::Hold,
        WaitWhy::BuildsCompact,
        WaitWhy::DiskFull,
        WaitWhy::Login,
        WaitWhy::Network,
        WaitWhy::MacAsleep,
    ];
    for why in all_waits {
        let mut s = Standing::new("queue", "queue", Stage::Build, t0.as_second());
        s.set_wait(why, None, t0.as_second());
        assert_eq!(
            s.judge(&usual, &[], None, true, now_long),
            Verdict::Waits,
            "{why:?} must wait"
        );
    }

    let mut db845b5db_fix = Standing::new("queue", "queue", Stage::Fix, t0.as_second());
    assert!(matches!(
        db845b5db_fix.judge(&usual, &[], Some(at("2026-12-18 10:02")), true, now_long),
        Verdict::Stuck { .. }
    ));
    assert_eq!(
        db845b5db_fix.judge(&usual, &[], Some(at("2026-12-18 12:59")), true, now_long),
        Verdict::Runs
    );

    let mut c2613dbfb_parse = Standing::new("queue", "queue", Stage::Check, t0.as_second());
    c2613dbfb_parse.set_check(CheckKind::Parse, t0.as_second());
    assert_eq!(
        c2613dbfb_parse.judge(&usual, &[], None, true, at("2026-12-18 10:20")),
        Verdict::Runs
    );
    c2613dbfb_parse.set_wait(WaitWhy::MergeTrain, None, t0.as_second());
    assert_eq!(
        c2613dbfb_parse.judge(&usual, &[], None, true, now_long),
        Verdict::Waits
    );

    let mut n6581d964d_linux_ci = Standing::new("queue", "queue", Stage::Check, t0.as_second());
    n6581d964d_linux_ci.set_check(CheckKind::LinuxCi, t0.as_second());
    assert_eq!(
        n6581d964d_linux_ci.judge(&usual, &[], None, true, at("2026-12-18 10:40")),
        Verdict::Runs
    );
    assert!(matches!(
        n6581d964d_linux_ci.judge(&usual, &[], None, true, now_long),
        Verdict::Stuck { usual, .. } if (usual - 15.0).abs() < 0.01
    ));
    n6581d964d_linux_ci.set_wait(WaitWhy::LinuxCi, None, t0.as_second());
    assert_eq!(
        n6581d964d_linux_ci.judge(&usual, &[], None, true, now_long),
        Verdict::Waits
    );

    let mut n57ce044d8_skip = Standing::new("queue", "queue", Stage::Build, t0.as_second());
    n57ce044d8_skip.set_wait(WaitWhy::PoolEmpty, None, t0.as_second());
    let resumed_at = at("2026-12-18 10:15");
    n57ce044d8_skip.clear_wait(resumed_at.as_second());
    assert!(matches!(
        n57ce044d8_skip.judge(&usual, &[], Some(at("2026-12-18 10:05")), true, now_long),
        Verdict::Stuck { .. }
    ));

    let mut n89c52443c_net = Standing::new("queue", "queue", Stage::Build, t0.as_second());
    n89c52443c_net.set_wait(WaitWhy::Network, None, t0.as_second());
    assert_eq!(
        n89c52443c_net.judge(&usual, &[], None, true, now_long),
        Verdict::Waits
    );

    let mut a641554a7_lock = Standing::new("queue", "queue", Stage::Push, t0.as_second());
    a641554a7_lock.set_wait(WaitWhy::Lock, None, t0.as_second());
    a641554a7_lock.clear_wait(at("2026-12-18 12:55").as_second());
    assert_eq!(
        a641554a7_lock.judge(&usual, &[], None, true, now_long),
        Verdict::Runs
    );

    let mut n8c6eb8d24_room = Standing::new("queue", "queue", Stage::Build, t0.as_second());
    n8c6eb8d24_room.set_wait(WaitWhy::Room, None, t0.as_second());
    assert_eq!(
        n8c6eb8d24_room.judge(&usual, &[], None, true, now_long),
        Verdict::Waits
    );
    n8c6eb8d24_room.clear_wait(at("2026-12-18 12:55").as_second());
    assert_eq!(
        n8c6eb8d24_room.judge(&usual, &[], None, true, now_long),
        Verdict::Runs
    );

    let mut n437ccd5fa_slots = Standing::new("tools", "tools", Stage::Check, t0.as_second());
    n437ccd5fa_slots.set_wait(WaitWhy::CargoSlot, None, t0.as_second());
    assert_eq!(
        n437ccd5fa_slots.judge(&usual, &[], None, true, now_long),
        Verdict::Waits
    );
    n437ccd5fa_slots.set_wait(WaitWhy::Lock, None, t0.as_second());
    assert_eq!(
        n437ccd5fa_slots.judge(&usual, &[], None, true, now_long),
        Verdict::Waits
    );
    db845b5db_fix.set_stop(Stop::ByYou, now_long.as_second());
    assert_eq!(
        db845b5db_fix.judge(&usual, &[], None, true, now_long),
        Verdict::Stopped
    );
}

#[test]
fn board_watchdog_and_health_agree_for_one_standing() {
    let mut w = Lanes::new("standing-agree", LOOPS);
    let sha = commit_files(
        &w.t,
        "Agree test.",
        &[
            ("a.txt", "x"),
            ("CHANGELOG.md", "# Changelog\n\n## v1.2.3\n"),
        ],
    );
    tag_head(&w.t, "v1.2.3");
    w.t.item(
        "app",
        "agree-test",
        json!({"title": "Agree test.", "size": "M", "kind": "bug"}),
    );
    w.table = ps_lines(&format!(
        "{LOOPS}  210   200     45:00 /x/board-window/target/release/prw-dev run ship {sha}\n"
    ));
    let log = [
        "09:40 start: Agree test.",
        &format!("09:45   build session: READY {} Agree test.", &sha[..7]),
        &format!("09:48   {} parses", &sha[..7]),
        &format!("09:49   {} passes its changed files' tests", &sha[..7]),
    ];
    let ship_since = at("2026-10-30 09:50").as_second();
    let mut ship_s = Standing::new("queue", "queue", Stage::Push, ship_since);
    ship_s.item = "Agree test.".to_string();
    ship_s.pid = 210;
    ship_s.at = at("2026-10-30 09:55").as_second();
    ship_s
        .write(&w.t.path().join("state/standing-queue-ship.json"))
        .unwrap();

    let flight = item_of(&w.flights(&log), "queue");
    let push = flight
        .stages
        .iter()
        .find(|s| s.name == StageName::Push)
        .unwrap();
    assert!(push.stuck, "board sees Push stuck via standing");

    let full_log = w.log(&log);
    let own = Lane::lines_by_key(&full_log);
    let lane = Lane::of("runner").unwrap();
    let look = Look {
        lines: Lane::lines_of(&own, lane.key),
        log: &full_log,
        now: w.now,
        table: &w.table,
        tree: ["200", "210"].into_iter().map(String::from).collect(),
        held: false,
        locks: TheirLocks::default(),
        lock: "",
        steps: HashMap::new(),
        report: None,
        asleep: &[],
        yields: false,
        held_at: None,
        born: None,
        waited_at: None,
        net_down: false,
        net_at: None,
        standing: None,
        ship_standing: Some(&ship_s),
    };
    let dog_stuck = look.stuck_in(&lane).expect("watchdog sees Push stuck");
    assert_eq!(dog_stuck.stage, "Push");
    let u = hang::usuals(&full_log, &full_log);
    assert_eq!(
        ship_s.judge(&u, &[], None, true, w.now),
        Verdict::Stuck {
            minutes: 40.0,
            usual: u.push
        }
    );
    assert_eq!(dog_stuck.usual, u.push);

    let mut done_stop = Standing::new("queue", "queue", Stage::Idle, ship_since);
    done_stop.set_stop(Stop::Done, at("2026-10-30 10:00").as_second());
    done_stop.pid = 0;
    let stop_lines = vec![
        "2026-10-30 09:50 started: runner".to_string(),
        "2026-10-30 10:00 done".to_string(),
    ];
    let look_stop = Look {
        lines: &stop_lines,
        standing: Some(&done_stop),
        ship_standing: None,
        ..look
    };
    assert!(look_stop.ended_for());
    assert!(look_stop.stop_for(0).is_none());

    let mut standings = BTreeMap::new();
    standings.insert("standing-queue.json".to_string(), done_stop);
    let now_zoned = w.now.to_zoned(TimeZone::system());
    let up: BTreeSet<String> = [
        "pr-watch-watchdog",
        "pr-watch-health",
        "pr-watch-bugs",
        "pr-watch-testfix",
        "pr-watch-tools-runner",
        "pr-watch-refactor",
        "pr-watch-tests",
        "pr-watch-errors",
    ]
    .into_iter()
    .map(String::from)
    .collect();
    let facts = Facts {
        now: now_zoned,
        watchdog_look: Some(w.now),
        up,
        holds: Holds::parse(""),
        stopped: false,
        restarts: BTreeSet::new(),
        lines: stop_lines,
        last_look: Some(w.now),
        health: json!({"green": true, "failing": [], "red_since": null}),
        logs_day: "2026-10-30".into(),
        folders: BTreeMap::new(),
        sessions: "{}".into(),
        board: json!({}),
        builds_mounted: true,
        builds_free_gb: Some(50.0),
        builds_waste_gb: 0.0,
        builds_compacted: None,
        builds_compact_failed: None,
        builds_compact_runs: 0,
        free_gb: 100.0,
        compiler_gone: None,
        parked: vec![],
        clone_behind: false,
        agy_telemetry: AgyTelemetry::Off,
        sources_out: None,
        serve: Serving::Answers(vec![]),
        standings,
    };
    assert!(
        facts.lanes_run().is_empty(),
        "health agrees Done is left to you"
    );
}

#[test]
fn replay_recorded_day_compares_old_and_new_verdicts() {
    let now = at("2026-10-30 12:00");
    let table = ps_lines(
        "  200     1    10:00 /x/board-window/target/release/prw-dev run loop\n  210   200     30:00 /x/board-window/target/release/prw-dev run ship abc1234\n",
    );
    let lane = Lane::of("runner").unwrap();
    let usual = Usual {
        check: 10.0,
        push: 5.0,
        ..Usual::default()
    };

    let judge_old = |lines: &[String], pid_present: bool, start_at: &str| -> &'static str {
        if !pid_present {
            return if Look::ended(lines) {
                "Stopped"
            } else {
                "Stuck"
            };
        }
        let own = Lane::lines_by_key(lines);
        let look = Look {
            lines: Lane::lines_of(&own, lane.key),
            log: lines,
            now,
            table: if pid_present { &table } else { &[] },
            tree: ["200", "210"].into_iter().map(String::from).collect(),
            held: false,
            locks: TheirLocks::default(),
            lock: "",
            steps: HashMap::new(),
            report: None,
            asleep: &[],
            yields: false,
            held_at: None,
            born: None,
            waited_at: None,
            net_down: false,
            net_at: None,
            standing: None,
            ship_standing: None,
        };
        let ship_since = at(start_at);
        let stage = hang::ship_stage(lines, ship_since, &usual);
        match stage {
            Some(r) if hang::waits(&r, false, false, false) => "Waits",
            Some(r)
                if hang::stuck(
                    now,
                    r.since,
                    look.life_of(&prw_dev::watchdog::stuck::Stuck {
                        stage: "Push",
                        since: r.since,
                        usual: r.usual,
                        sha: String::new(),
                        id: String::new(),
                        step: None,
                    }),
                    r.usual,
                    &[],
                ) =>
            {
                "Stuck"
            }
            _ => "Runs",
        }
    };

    let judge_new = |s: &Standing, pid_alive: bool| -> &'static str {
        match s.judge(&usual, &[], None, pid_alive, now) {
            Verdict::Runs => "Runs",
            Verdict::Waits => "Waits",
            Verdict::Stuck { .. } => "Stuck",
            Verdict::Stopped => "Stopped",
        }
    };

    let t_start = at("2026-10-30 11:25").as_second();
    let mut normal = Standing::new(
        "queue",
        "queue",
        Stage::Check,
        at("2026-10-30 11:55").as_second(),
    );
    normal.pid = 210;

    let mut reworded_wait = Standing::new("queue", "queue", Stage::Check, t_start);
    reworded_wait.set_check(CheckKind::Parse, t_start);
    reworded_wait.set_wait(WaitWhy::Room, None, at("2026-10-30 11:35").as_second());
    reworded_wait.pid = 210;

    let mut linux_ci = Standing::new("queue", "queue", Stage::Check, t_start);
    linux_ci.set_check(CheckKind::LinuxCi, t_start);
    linux_ci.pid = 210;

    let mut lock_reset = Standing::new("queue", "queue", Stage::Push, t_start);
    lock_reset.set_wait(WaitWhy::Lock, None, at("2026-10-30 11:26").as_second());
    lock_reset.clear_wait(at("2026-10-30 11:58").as_second());
    lock_reset.pid = 210;

    let mut killed = Standing::new("queue", "queue", Stage::Push, t_start);
    killed.pid = 999_999;

    let rows = [
        (
            "normal_check",
            judge_old(
                &["2026-10-30 11:55   abc1234 runs cargo".to_string()],
                true,
                "2026-10-30 11:55",
            ),
            judge_new(&normal, true),
        ),
        (
            "reworded_wait",
            judge_old(
                &[
                    "2026-10-30 11:25   abc1234 parses".to_string(),
                    "2026-10-30 11:26   waits for usage room".to_string(),
                ],
                true,
                "2026-10-30 11:25",
            ),
            judge_new(&reworded_wait, true),
        ),
        (
            "linux_ci",
            judge_old(
                &["2026-10-30 11:25   abc1234 ci check started".to_string()],
                true,
                "2026-10-30 11:25",
            ),
            judge_new(&linux_ci, true),
        ),
        (
            "lock_reset",
            judge_old(
                &[
                    "2026-10-30 11:25   abc1234 passes its changed files' tests".to_string(),
                    "2026-10-30 11:26   holds lock then waits".to_string(),
                ],
                true,
                "2026-10-30 11:25",
            ),
            judge_new(&lock_reset, true),
        ),
        (
            "silent_kill",
            judge_old(
                &["2026-10-30 11:25   abc1234 passes its changed files' tests".to_string()],
                false,
                "2026-10-30 11:25",
            ),
            judge_new(&killed, false),
        ),
    ];

    let diffs: Vec<(&str, &str, &str)> = rows
        .iter()
        .copied()
        .filter(|(_, old, new)| old != new)
        .collect();
    assert_eq!(
        diffs,
        vec![
            ("reworded_wait", "Stuck", "Waits"),
            ("linux_ci", "Stuck", "Runs"),
            ("lock_reset", "Stuck", "Runs"),
            ("silent_kill", "Stuck", "Stopped"),
        ]
    );
}

#[test]
fn stop_for_does_not_repeat_after_seen_advances_past_stop() {
    let now = at("2026-10-30 10:10");
    let lines = vec![
        "2026-10-30 10:00 started: runner".to_string(),
        "2026-10-30 10:05 stopping on error".to_string(),
    ];
    let mut s = Standing::new(
        "queue",
        "queue",
        Stage::Idle,
        at("2026-10-30 10:00").as_second(),
    );
    s.set_stop(Stop::Error, at("2026-10-30 10:05").as_second());
    let look = Look {
        lines: &lines,
        log: &lines,
        now,
        table: &[],
        tree: HashSet::new(),
        held: false,
        locks: TheirLocks::default(),
        lock: "",
        steps: HashMap::new(),
        report: None,
        asleep: &[],
        yields: false,
        held_at: None,
        born: None,
        waited_at: None,
        net_down: false,
        net_at: None,
        standing: Some(&s),
        ship_standing: None,
    };
    assert!(look.stop_for(0).is_some());
    assert_eq!(look.stop_for(lines.len()), None);
    let with_tail = vec![
        "2026-10-30 10:00 started: runner".to_string(),
        "2026-10-30 10:05 stopping on error".to_string(),
        "2026-10-30 10:05 cleaned up".to_string(),
    ];
    let look_tail = Look {
        lines: &with_tail,
        log: &with_tail,
        ..look
    };
    assert_eq!(look_tail.stop_for(2), None);
}

#[test]
fn worker_standing_stuck_id_includes_since_for_same_loop_pid() {
    let now = at("2026-10-30 12:00");
    let lane = Lane::of("runner").unwrap();
    let table = ps_lines("  200     1    90:00 /x/board-window/target/release/prw-dev run loop\n");
    let lines: Vec<String> = vec![];
    let mut s1 = Standing::new(
        "queue",
        "queue",
        Stage::Build,
        at("2026-10-30 10:00").as_second(),
    );
    s1.pid = 200;
    let mut s2 = Standing::new(
        "queue",
        "queue",
        Stage::Build,
        at("2026-10-30 10:30").as_second(),
    );
    s2.pid = 200;
    let make = |standing| {
        Look {
            lines: &lines,
            log: &lines,
            now,
            table: &table,
            tree: ["200"].into_iter().map(String::from).collect(),
            held: false,
            locks: TheirLocks::default(),
            lock: "",
            steps: HashMap::new(),
            report: None,
            asleep: &[],
            yields: false,
            held_at: None,
            born: None,
            waited_at: None,
            net_down: false,
            net_at: None,
            standing: Some(standing),
            ship_standing: None,
        }
        .stuck_in(&lane)
        .unwrap()
        .id
    };
    assert_ne!(make(&s1), make(&s2));
}

#[test]
fn tools_check_log_counts_as_life_for_check_stage() {
    let table = ps_lines(
        "  400     1    20:00 /x/dev/board-window/target/release/prw-dev run loop\n  410   400    15:00 /x/dev/board-window/target/release/prw-dev run tools-land land Item tools/item\n",
    );
    let tree: HashSet<String> = ["400", "410"].into_iter().map(String::from).collect();
    let files = Look::life_files(&table, &tree);
    assert!(
        files
            .iter()
            .any(|f| f.ends_with("/sessions/tools-check-*.log")),
        "{files:?}"
    );

    let report = at("2026-10-30 11:59");
    let lines = vec![];
    let look = Look {
        lines: &lines,
        log: &lines,
        now: at("2026-10-30 12:00"),
        table: &table,
        tree,
        held: false,
        locks: TheirLocks::default(),
        lock: "",
        steps: HashMap::new(),
        report: Some(report),
        asleep: &[],
        yields: false,
        held_at: None,
        born: None,
        waited_at: None,
        net_down: false,
        net_at: None,
        standing: None,
        ship_standing: None,
    };
    let stuck = Stuck {
        stage: "Check",
        since: at("2026-10-30 11:45"),
        usual: 5.0,
        sha: String::new(),
        id: "410".into(),
        step: None,
    };
    assert_eq!(look.life_of(&stuck), Some(report));
}

#[test]
fn restart_stop_is_not_maintainers_and_does_not_hide_dead_runner() {
    assert!(!Stop::Restart.is_maintainers());
    assert!(Stop::Done.is_maintainers());

    let mut s = Standing::new(
        "queue",
        "queue",
        Stage::Idle,
        at("2026-10-30 09:50").as_second(),
    );
    s.set_stop(Stop::Restart, at("2026-10-30 10:00").as_second());
    s.pid = 0;
    let lines = vec![
        "2026-10-30 09:50 started: runner".to_string(),
        "2026-10-30 10:00 restarting on new code".to_string(),
    ];
    let look = Look {
        lines: &lines,
        log: &lines,
        now: at("2026-10-30 10:15"),
        table: &[],
        tree: HashSet::new(),
        held: false,
        locks: TheirLocks::default(),
        lock: "",
        steps: HashMap::new(),
        report: None,
        asleep: &[],
        yields: false,
        held_at: None,
        born: None,
        waited_at: None,
        net_down: false,
        net_at: None,
        standing: Some(&s),
        ship_standing: None,
    };
    assert!(!look.ended_for());
    assert_eq!(look.stop_for(0), None);

    let mut standings = BTreeMap::new();
    standings.insert("standing-queue.json".to_string(), s);
    let now = at("2026-10-30 10:15");
    let up: BTreeSet<String> = [
        "pr-watch-watchdog",
        "pr-watch-health",
        "pr-watch-bugs",
        "pr-watch-testfix",
        "pr-watch-tools-runner",
        "pr-watch-refactor",
        "pr-watch-tests",
        "pr-watch-errors",
    ]
    .into_iter()
    .map(String::from)
    .collect();
    let mut facts = Facts {
        now: now.to_zoned(TimeZone::system()),
        watchdog_look: Some(now),
        up,
        holds: Holds::parse(""),
        stopped: false,
        restarts: BTreeSet::new(),
        lines,
        last_look: Some(now),
        health: json!({"green": true, "failing": [], "red_since": null}),
        logs_day: "2026-10-30".into(),
        folders: BTreeMap::new(),
        sessions: "{}".into(),
        board: json!({}),
        builds_mounted: true,
        builds_free_gb: Some(50.0),
        builds_waste_gb: 0.0,
        builds_compacted: None,
        builds_compact_failed: None,
        builds_compact_runs: 0,
        free_gb: 100.0,
        compiler_gone: None,
        parked: vec![],
        clone_behind: false,
        agy_telemetry: AgyTelemetry::Off,
        sources_out: None,
        serve: Serving::Answers(vec![]),
        standings,
    };
    assert!(
        facts
            .lanes_run()
            .iter()
            .any(|p| p.what.contains("the runner is not running")),
        "dead runner after cleared restart hold must alert"
    );
    facts.restarts.insert("pr-watch-queue".into());
    assert!(
        facts.lanes_run().is_empty(),
        "live .restart hold suppresses alert"
    );
}
