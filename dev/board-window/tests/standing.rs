use crate::common;
use common::{at, Tools};
use jiff::Timestamp;
use prw_dev::live;
use prw_dev::reader::flight::By;
use prw_dev::reader::hang::Usual;
use prw_dev::reader::stages::StageName;
use prw_dev::reader::{tools, Kept};
use prw_dev::standing::{
    self, CheckKind, Stage, Standing, Stop, ToolsMeta, Verdict, WaitWhy, SCHEMA_VERSION,
};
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
