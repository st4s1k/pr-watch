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
use prw_dev::watchdog::look::{Look, StopHit};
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

fn waiting_on_hold(name: &str, now: i64) -> PathBuf {
    let path = dir(name).join("standing-queue.json");
    let mut s = Standing::new("queue", "queue", Stage::Build, now);
    s.item = "The item.".to_string();
    s.set_wait(WaitWhy::Hold, None, now);
    s.write(&path).unwrap();
    path
}

#[test]
fn the_same_wait_said_again_leaves_the_file_until_it_is_five_minutes_old() {
    let began = at("2026-12-18 10:00").as_second();
    let path = waiting_on_hold("same-wait", began);
    let first = fs::read_to_string(&path).unwrap();
    let say_again = |now| {
        Standing::update(&path, None, now, |s, now| {
            s.set_wait(WaitWhy::Hold, None, now);
        })
        .unwrap();
    };

    for after in [30, 299] {
        say_again(began + after);
        assert_eq!(fs::read_to_string(&path).unwrap(), first, "{after} s later");
    }

    say_again(began + 300);
    let said = Standing::read(&path).unwrap();
    assert_eq!(said.at, began + 300);
    assert_eq!(said.waits.unwrap().since, began);
}

#[test]
fn a_change_of_anything_but_the_time_is_on_the_file_at_once() {
    type Change = fn(&mut Standing, i64);
    let began = at("2026-12-18 10:00").as_second();
    let changes: [(&str, Change); 6] = [
        ("reason", |s, now| s.set_wait(WaitWhy::Room, None, now)),
        ("wait's end", |s, now| {
            s.set_wait(WaitWhy::Hold, Some(now + 60), now);
        }),
        ("item", |s, now| {
            s.set_stage(Stage::Build, "Another item.", now);
        }),
        ("stage", |s, now| s.set_stage(Stage::Review, "", now)),
        ("cleared wait", Standing::clear_wait),
        ("stop", |s, now| s.set_stop(Stop::ByYou, now)),
    ];
    for (what, change) in changes {
        let path = waiting_on_hold("changes", began);
        let mut expected = Standing::read(&path).unwrap();
        change(&mut expected, began + 1);

        Standing::update(&path, None, began + 1, change).unwrap();

        let said = Standing::read(&path).unwrap();
        assert_eq!(said, expected, "{what}");
        assert_eq!(said.at, began + 1, "{what}");
    }
}

#[test]
fn a_missing_file_is_written_only_when_the_caller_brings_its_first_standing() {
    let now = at("2026-12-18 10:00").as_second();
    let path = dir("missing").join("standing-queue.json");

    Standing::update(&path, None, now, |s, now| s.set_stage(Stage::Idle, "", now)).unwrap();
    assert!(!path.exists());

    let first = Standing::new("queue", "queue", Stage::Idle, now);
    Standing::update(&path, Some(first.clone()), now, |s, now| {
        s.set_stage(Stage::Idle, "", now);
    })
    .unwrap();
    assert_eq!(Standing::read(&path), Some(first));
}

#[test]
fn a_standing_from_just_before_its_started_line_is_usable_once_said_again() {
    let started = at("2026-12-18 10:01");
    let began = started.as_second() - 9;
    let path = waiting_on_hold("before-started", began);
    assert_eq!(
        Standing::usable(Standing::read(&path).as_ref(), Some(started)),
        None
    );

    Standing::update(&path, None, began + 300, |s, now| {
        s.set_wait(WaitWhy::Hold, None, now);
    })
    .unwrap();
    assert!(Standing::usable(Standing::read(&path).as_ref(), Some(started)).is_some());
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
        "state/.standing-queue.json.123.0.tmp"
    )));
    assert!(!live::wakes(&[PathBuf::from(
        "state/.standing-queue.json.123.0.tmp"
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
    let now = standing::now_seconds();
    Standing::update(&file, None, now, |s, now| {
        s.set_wait(WaitWhy::Paused, None, now);
    })
    .unwrap();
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
        WaitWhy::PushRetry,
        WaitWhy::Paused,
        WaitWhy::Hold,
        WaitWhy::DiskFull,
        WaitWhy::Login,
        WaitWhy::Network,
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
    n6581d964d_linux_ci.set_wait(WaitWhy::MergeTrain, None, t0.as_second());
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
    assert!(look_stop.stop_for(0, None).is_none());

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
fn standing_judge_matches_expected_verdicts() {
    let now = at("2026-10-30 12:00");
    let usual = Usual {
        check: 10.0,
        push: 5.0,
        ..Usual::default()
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

    assert_eq!(judge_new(&normal, true), "Runs");
    assert_eq!(judge_new(&reworded_wait, true), "Waits");
    assert_eq!(judge_new(&linux_ci, true), "Runs");
    assert_eq!(judge_new(&lock_reset, true), "Runs");
    assert_eq!(judge_new(&killed, false), "Stopped");
}

#[test]
fn stop_for_handles_real_and_synthesized_stop_lines() {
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
    let stop_for = |lines: &[String], standing: &Standing, from: usize, seen_stop: Option<i64>| {
        Look {
            lines,
            log: lines,
            now,
            table: &[],
            tree: HashSet::new(),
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
        .stop_for(from, seen_stop)
    };
    let s_at = at("2026-10-30 10:05").as_second();
    let hit = |line_idx: Option<usize>, line: &str| StopHit {
        at: s_at,
        line_idx,
        line: line.to_string(),
    };
    assert_eq!(stop_for(&lines, &s, 0, None), Some(hit(Some(1), &lines[1])));
    assert_eq!(stop_for(&lines, &s, 0, Some(s_at)), None);
    assert_eq!(
        stop_for(&lines, &s, lines.len(), None),
        Some(hit(None, "0000-00-00 00:00 stopping: error"))
    );

    let same_minute_before = vec![
        "2026-10-30 10:05 release check ok".to_string(),
        "2026-10-30 10:05 stopping on error".to_string(),
    ];
    assert_eq!(
        stop_for(&same_minute_before, &s, 1, None),
        Some(hit(Some(1), &same_minute_before[1]))
    );

    let with_tail = vec![
        "2026-10-30 10:00 started: runner".to_string(),
        "2026-10-30 10:05 stopping on error".to_string(),
        "2026-10-30 10:05 cleaned up".to_string(),
    ];
    assert_eq!(stop_for(&with_tail, &s, 2, Some(s_at)), None);

    let indented_only = vec![
        "2026-10-30 10:00 started: runner".to_string(),
        "2026-10-30 10:05   indented detail".to_string(),
    ];
    assert_eq!(
        stop_for(&indented_only, &s, 0, None),
        Some(hit(None, "0000-00-00 00:00 stopping: error"))
    );

    assert_eq!(
        stop_for(&[], &s, 0, None),
        Some(hit(None, "0000-00-00 00:00 stopping: error"))
    );
    assert_eq!(stop_for(&[], &s, 0, Some(s_at)), None);

    let mut no_prog = s.clone();
    no_prog.set_stop(Stop::NoProgress, s_at);
    assert_eq!(
        stop_for(&[], &no_prog, 0, None),
        Some(hit(None, "0000-00-00 00:00 no progress twice: stopping"))
    );

    for maintainer_stop in [Stop::ByYou, Stop::Done, Stop::Restart] {
        let mut ignored = s.clone();
        ignored.set_stop(maintainer_stop, s_at);
        assert_eq!(
            stop_for(&lines, &ignored, 0, None),
            None,
            "{maintainer_stop:?}"
        );
    }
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
fn tools_card_shows_live_ship_stage_and_ignores_dead_ship() {
    use prw_dev::reader::stages::StageName;
    use prw_dev::reader::tools::record_for;
    use prw_dev::reader::Kept;

    let dir = std::env::temp_dir().join(format!("prw-tools-ship-card-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let live_pid = i32::try_from(std::process::id()).unwrap();

    let mut lane = Standing::new("tools", "tools", Stage::Build, 100);
    lane.item = "Tools item.".into();
    lane.pid = live_pid;
    lane.tools = Some(ToolsMeta {
        note: "building".into(),
        ..Default::default()
    });
    lane.write(&dir.join("standing-tools.json")).unwrap();

    for (ship_stage, expected, expected_note) in [
        (Stage::Check, StageName::Check, ""),
        (Stage::Fix, StageName::Check, "a fix session works on it"),
        (Stage::Push, StageName::Merge, ""),
    ] {
        let mut ship = Standing::new("tools", "tools", ship_stage, 200);
        ship.item = "Tools item".into();
        ship.pid = live_pid;
        ship.write(&dir.join("standing-tools-ship.json")).unwrap();

        let mut kept = Kept::default();
        let rec = record_for(&mut kept, &dir, 1).unwrap().unwrap();
        assert_eq!(rec.stage, expected, "ship stage {ship_stage:?}");
        assert_eq!(rec.note, expected_note, "ship stage {ship_stage:?}");
    }

    let mut dead = Standing::new("tools", "tools", Stage::Push, 300);
    dead.item = "Tools item".into();
    dead.pid = 999_999;
    dead.write(&dir.join("standing-tools-ship.json")).unwrap();

    let mut kept = Kept::default();
    let rec = record_for(&mut kept, &dir, 1).unwrap().unwrap();
    assert_eq!(rec.stage, StageName::Build, "dead ship standing is ignored");
    assert_eq!(rec.note, "building");

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn healthy_tools_ship_does_not_flag_old_build_standing_as_stuck() {
    let table = ps_lines(
        "  400     1    120:00 /x/dev/board-window/target/release/prw-dev run loop\n  410   400     1:00 /x/dev/board-window/target/release/prw-dev run ship abc1234 /tmp/ans Item\n",
    );
    let tree: HashSet<String> = ["400", "410"].into_iter().map(String::from).collect();
    let now = at("2026-10-30 12:00");
    let mut build = Standing::new(
        "tools",
        "tools",
        Stage::Build,
        at("2026-10-30 09:00").as_second(),
    );
    build.pid = 400;
    let mut ship = Standing::new(
        "tools",
        "tools",
        Stage::Check,
        at("2026-10-30 11:59").as_second(),
    );
    ship.pid = 410;
    let lines = vec![];
    let look = Look {
        lines: &lines,
        log: &lines,
        now,
        table: &table,
        tree,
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
        standing: Some(&build),
        ship_standing: Some(&ship),
    };
    let tools_lane = Lane {
        key: "tools",
        name: "the tools runner",
        tmux: "pr-watch-tools-runner",
        runner: true,
        pause: Some("tools"),
    };
    assert_eq!(look.stuck_in(&tools_lane), None);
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
    assert_eq!(look.stop_for(0, None), None);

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

#[test]
fn session_aim_env_strips_standing_file() {
    let t = Tools::new("aim-env-standing");
    let real = prw_dev::session::world::Real::at(
        t.path(),
        t.path(),
        prw_dev::session::flags::Flags::default(),
    );
    let mut cmd = std::process::Command::new("true");
    cmd.env(standing::ENV_FILE, "/tmp/standing-tools.json");
    real.aim_env(&mut cmd, "build", true, None);
    assert!(cmd
        .get_envs()
        .any(|(key, value)| key == standing::ENV_FILE && value.is_none()));
}

#[test]
fn dev_day_fixture_clears_standing_file_in_nextest_env() {
    let root = dir("fixture-env");
    let env_file = root.join("nextest.env");
    let status = std::process::Command::new(env!("CARGO_BIN_EXE_dev-day-fixture"))
        .arg(&root)
        .env("NEXTEST_ENV", &env_file)
        .status()
        .unwrap();
    assert!(status.success());
    let text = fs::read_to_string(&env_file).unwrap();
    let expected = format!("{}=", standing::ENV_FILE);
    assert!(
        text.lines().any(|line| line == expected),
        "missing {expected} in {text}"
    );
}

#[test]
fn standing_test_guard_panics_on_real_dev_home() {
    let Some(real_home) = prw_dev::cmds::devhome::DevHome::real_user_home() else {
        return;
    };
    let real_standing = real_home.join(".pr-watch-dev/state/standing-tools.json");
    let s = Standing::new("tools", "tools", Stage::Idle, 1_700_000_000);
    assert!(std::panic::catch_unwind(|| {
        let _ = s.write(&real_standing);
    })
    .is_err());
    assert!(std::panic::catch_unwind(|| {
        let _ = Standing::update(&real_standing, None, 1_700_000_000, |_, _| {});
    })
    .is_err());
    assert!(std::panic::catch_unwind(|| {
        let _guard = standing::scope(real_standing.clone(), false);
        let _ = standing::current_path();
    })
    .is_err());
}

#[test]
fn unknown_wait_word_parses_as_none() {
    let mut s = Standing::new("queue", "queue", Stage::Build, 1_700_000_000);
    s.set_wait(WaitWhy::Hold, None, 1_700_000_000);
    let json = serde_json::to_string(&s).unwrap();
    assert!(Standing::parse(&json).is_some());
    let unknown = json.replace("\"hold\"", "\"mac_asleep\"");
    assert_eq!(Standing::parse(&unknown), None);
}
